//! `mb-wasm` — браузерные биндинги mb-engine (wasm32-unknown-unknown).
//!
//! Тот же Rust-код, что и в настольном mbSCADA: импорт файлов Modbus Poll и
//! карт mbmap, кодек регистров (все порядки байт/слов v1.15), вычислитель
//! выражений и Modbus-кодек PDU/MBAP из mb-proto. Транспортов в браузере нет —
//! обмен идёт из JS (WebSocket с бинарными MBAP-кадрами), wasm отвечает за
//! разбор, кодирование и форматирование.
//!
//! API — JSON-строки и плоские типы: glue собирается в no-modules-варианте
//! с wasm-bindgen 0.2.88, чей JS остаётся ES6 (Firefox 52 ESR, Windows XP).
//! Логика живёт в `*_impl`-функциях — их тестируют юнит-тесты на host;
//! #[wasm_bindgen]-обёртки тонкие и только переупаковывают ошибки.

use mb_engine::import::table_to_poll;
use mb_engine::mbmap::polls_from_mbmap;
use mb_engine::Fmt;
use mb_format::{parse_mbp, parse_mbw};
use mb_proto::mbap::{self, MbapFrame};
use mb_proto::pdu::{self, Request, Response};
use serde_json::json;

type Res<T> = Result<T, String>;

fn err_str(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn parse_fmt(fmt: &str) -> Result<Fmt, String> {
    serde_json::from_str::<Fmt>(&format!("\"{fmt}\"")).map_err(err_str)
}

// ------------------------------------------------------------- *_impl ----

pub fn version_impl() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Декодировать регистры в значения по формату опроса (JSON-массив чисел).
pub fn decode_regs_impl(regs: &[u16], fmt: &str) -> Res<String> {
    let fmt = parse_fmt(fmt)?;
    serde_json::to_string(&mb_engine::decode(regs, fmt)).map_err(err_str)
}

/// Форматированная строка значения с масштабом (`mult/div + offset`).
pub fn display_value_impl(raw: u16, value: f64, fmt: &str, mult: f64, div: f64, offset: f64) -> Res<String> {
    let fmt = parse_fmt(fmt)?;
    Ok(mb_engine::display(raw, value, fmt, mult, div, offset))
}

/// Импорт карты mbmap v2: JSON `MbmapPolls` (polls, bit_names, warnings,
/// параметры соединения). Индексы `bit_names` — позиции в `polls`.
pub fn import_mbmap_impl(text: &str, conn_id: &str, first_poll_id: u32) -> Res<String> {
    let m = polls_from_mbmap(text, conn_id, first_poll_id).map_err(err_str)?;
    serde_json::to_string(&m).map_err(err_str)
}

/// Импорт таблицы Modbus Poll (`.mbp`) из байтов: JSON `{poll, rows, confidence}`.
pub fn import_mbp_impl(data: &[u8], path: &str, name: &str) -> Res<String> {
    let table = parse_mbp(data, path, name).map_err(err_str)?;
    let poll = table_to_poll(&table, "c1", 1);
    serde_json::to_string(&json!({
        "poll": &poll,
        "rows": table.rows.len(),
        "confidence": table.confidence,
    }))
    .map_err(err_str)
}

/// Импорт workspace Modbus Poll (`.mbw`): JSON `{host, port, tables}` —
/// файлы таблиц читает сторона JS (в браузере нет файловой системы).
pub fn import_mbw_impl(data: &[u8], path: &str) -> Res<String> {
    let ws = parse_mbw(data, path).map_err(err_str)?;
    let tables: Vec<_> = ws
        .tables
        .iter()
        .map(|t| json!({"name": &t.name, "file": &t.file}))
        .collect();
    serde_json::to_string(&json!({"host": &ws.host, "port": ws.port, "tables": tables}))
        .map_err(err_str)
}

/// Собрать готовый MBAP-кадр чтения (FC1–4): байты уходят в WebSocket-мост.
pub fn build_read_request_impl(transaction: u16, unit: u8, func: u8, addr: u16, qty: u16) -> Res<Vec<u8>> {
    let req = match func {
        pdu::FC_READ_COILS => Request::ReadCoils { addr, qty },
        pdu::FC_READ_DISCRETE_INPUTS => Request::ReadDiscreteInputs { addr, qty },
        pdu::FC_READ_HOLDING_REGISTERS => Request::ReadHoldingRegisters { addr, qty },
        pdu::FC_READ_INPUT_REGISTERS => Request::ReadInputRegisters { addr, qty },
        _ => return Err(format!("неподдерживаемая функция чтения: {func}")),
    };
    Ok(MbapFrame {
        transaction,
        unit,
        pdu: req.encode(),
    }
    .encode())
}

/// Разобрать MBAP-кадр ответа: JSON `{transaction, unit, func, kind, regs|bits}`.
/// Исключение устройства приходит ошибкой с текстом кода.
pub fn parse_response_frame_impl(frame: &[u8]) -> Res<String> {
    let f = mbap::parse(frame).map_err(err_str)?;
    let resp = pdu::decode_response(&f.pdu).map_err(err_str)?;
    let func = f.pdu[0];
    let body = match resp {
        Response::Bits(bits) => json!({"kind": "bits", "bits": bits}),
        Response::Registers(regs) => json!({"kind": "registers", "regs": regs}),
        Response::Written { addr, qty } => json!({"kind": "written", "addr": addr, "qty": qty}),
        Response::SingleCoil { addr, on } => json!({"kind": "single_coil", "addr": addr, "on": on}),
        Response::SingleRegister { addr, value } => {
            json!({"kind": "single_register", "addr": addr, "value": value})
        }
        Response::MaskWritten { and_mask, or_mask, .. } => {
            json!({"kind": "mask_written", "and_mask": and_mask, "or_mask": or_mask})
        }
        // идентификация (FC17/FC43) в wasm-движке не запрашивается —
        // отвечаем структурой «пустой регистр», чтобы match был исчерпывающим
        Response::ReportSlaveId { data } => json!({"kind": "report_slave_id", "data": data}),
        Response::DeviceIdentification { objects, .. } => {
            json!({"kind": "device_identification", "objects": objects
                .iter().map(|(id, b)| json!({"id": id, "text": String::from_utf8_lossy(b)})).collect::<Vec<_>>()})
        }
    };
    serde_json::to_string(&json!({"transaction": f.transaction, "unit": f.unit, "func": func}).combine(body))
        .map_err(err_str)
}

trait Combine: Sized {
    fn combine(self, other: Self) -> Self;
}

impl Combine for serde_json::Value {
    fn combine(mut self, other: Self) -> Self {
        if let (Some(a), Some(b)) = (self.as_object_mut(), other.as_object()) {
            for (k, v) in b {
                a.insert(k.clone(), v.clone());
            }
        }
        self
    }
}

/// Вычислить выражение вычисляемого тега: `vars_json` — объект `{"имя": число}`.
pub fn eval_expr_impl(src: &str, vars_json: &str) -> Res<f64> {
    let vars: std::collections::HashMap<String, f64> =
        serde_json::from_str(vars_json).map_err(err_str)?;
    mb_engine::expr::eval_with_map(src, &vars).map_err(err_str)
}

// ---------------------------------------------------------- wasm-bindgen --

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn version() -> String {
    version_impl()
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn decode_regs(regs: Vec<u16>, fmt: &str) -> Result<String, wasm_bindgen::prelude::JsValue> {
    decode_regs_impl(&regs, fmt).map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn display_value(
    raw: u16,
    value: f64,
    fmt: &str,
    mult: f64,
    div: f64,
    offset: f64,
) -> Result<String, wasm_bindgen::prelude::JsValue> {
    display_value_impl(raw, value, fmt, mult, div, offset)
        .map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn import_mbmap(text: &str, conn_id: &str, first_poll_id: u32) -> Result<String, wasm_bindgen::prelude::JsValue> {
    import_mbmap_impl(text, conn_id, first_poll_id).map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn import_mbp(data: &[u8], path: &str, name: &str) -> Result<String, wasm_bindgen::prelude::JsValue> {
    import_mbp_impl(data, path, name).map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn import_mbw(data: &[u8], path: &str) -> Result<String, wasm_bindgen::prelude::JsValue> {
    import_mbw_impl(data, path).map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn build_read_request(
    transaction: u16,
    unit: u8,
    func: u8,
    addr: u16,
    qty: u16,
) -> Result<Vec<u8>, wasm_bindgen::prelude::JsValue> {
    build_read_request_impl(transaction, unit, func, addr, qty)
        .map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn parse_response_frame(frame: &[u8]) -> Result<String, wasm_bindgen::prelude::JsValue> {
    parse_response_frame_impl(frame).map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn eval_expr(src: &str, vars_json: &str) -> Result<f64, wasm_bindgen::prelude::JsValue> {
    eval_expr_impl(src, vars_json).map_err(|e| wasm_bindgen::prelude::JsValue::from_str(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mb_format::model::{Row, Table};

    #[test]
    fn decode_and_display_match_desktop() {
        // i16_swapped: 0x3412 -> 0x1234 = 4660
        assert_eq!(decode_regs_impl(&[0x3412], "i16_swapped").unwrap(), "[4660.0]");
        assert_eq!(
            display_value_impl(0x4142, 0.0, "ascii16", 1.0, 1.0, 0.0).unwrap(),
            "AB"
        );
        assert!(decode_regs_impl(&[0], "нет_такого").is_err());
    }

    #[test]
    fn mbap_request_and_response_roundtrip() {
        let frame = build_read_request_impl(7, 1, 3, 100, 2).expect("frame");
        assert_eq!(frame[0..2], [0, 7]); // transaction big-endian
        // ответ устройства: FC3, 4 байта = 0x0064 0x0001
        let answer = MbapFrame {
            transaction: 7,
            unit: 1,
            pdu: vec![3, 4, 0x00, 0x64, 0x00, 0x01],
        }
        .encode();
        let v: serde_json::Value =
            serde_json::from_str(&parse_response_frame_impl(&answer).unwrap()).unwrap();
        assert_eq!(v["transaction"], 7);
        assert_eq!(v["unit"], 1);
        assert_eq!(v["kind"], "registers");
        assert_eq!(v["regs"], serde_json::json!([100, 1]));
    }

    #[test]
    fn mbmap_import_and_bit_names() {
        let doc = r#"{"mbmap":2,"registers":[
            {"name":"Relay","area":"holding","address":100,"type":"bool","bit":3}]}"#;
        let v: serde_json::Value =
            serde_json::from_str(&import_mbmap_impl(doc, "c1", 1).unwrap()).unwrap();
        assert_eq!(v["polls"].as_array().unwrap().len(), 1);
        // bit_names — массивы кортежей [poll_idx, addr, bit, name]
        assert_eq!(v["bit_names"][0][2], 3);
        assert_eq!(v["bit_names"][0][1], 100);
        // кривой JSON приходит ошибкой
        assert!(import_mbmap_impl("не json", "c", 1).is_err());
    }

    #[test]
    fn mbmap_import_with_multibyte_unit() {
        // Регрессия: raw UTF-8 (°) в длинных строках ловил trap в рантайме
        // wasm-bindgen 0.2.88 на новом rustc; с 0.2.130 передача корректна.
        let deg = char::from_u32(0xB0).unwrap();
        let doc = format!(
            "{{\"mbmap\":2,\"registers\":[{{\"name\":\"T\",\"area\":\"holding\",\"address\":0,\"type\":\"float32\",\"unit\":\"{}C\"}},{{\"name\":\"H\",\"area\":\"holding\",\"address\":3,\"type\":\"float32\",\"unit\":\"%\"}}]}}",
            deg
        );
        let v: serde_json::Value =
            serde_json::from_str(&import_mbmap_impl(&doc, "c1", 1).unwrap()).unwrap();
        assert_eq!(v["polls"].as_array().unwrap().len(), 2);
        assert_eq!(v["polls"][0]["unit"], "°C");
    }

    #[test]
    fn mbp_roundtrip_through_bytes() {
        // write_mbp пишет в слот адреса файла t.addr; парсер читает его как
        // сырой адрес и восстанавливает нотацию (decode_addr)
        let table = Table {
            path: String::new(),
            name: "t1".into(),
            magic: 7000,
            func: 3,
            addr: 100,
            raw_addr: 100,
            qty: 2,
            period_ms: 1000,
            slave: 5,
            fmt16: 1,
            notation: "dec".into(),
            ip: String::new(),
            rows: vec![
                Row { addr: 0, alias: "Т".into() },
                Row { addr: 1, alias: "H".into() },
            ],
            confidence: 1.0,
            notes: String::new(),
        };
        let bytes = mb_format::write_mbp(&table);
        let v: serde_json::Value =
            serde_json::from_str(&import_mbp_impl(&bytes, "t.mbp", "t").unwrap()).unwrap();
        assert_eq!(v["poll"]["start"], 100);
        assert_eq!(v["poll"]["slave"], 5);
        assert_eq!(v["rows"], 2);
    }

    #[test]
    fn eval_expr_uses_engine_grammar() {
        // встроенные функции — min/max/abs/round (sin в грамматике нет)
        assert_eq!(
            eval_expr_impl("max(1, 2) + abs(-3) + p1", "{\"p1\": 7}").unwrap(),
            12.0
        );
        assert!(eval_expr_impl("1 + ", "{}").is_err());
    }
}
