//! Import of mbmap v2 register maps (<https://github.com/nobrega8/mbmap-library>).
//!
//! UI-independent: turns the registers of an `.mbmap.json` file into [`Poll`]
//! definitions. A poll has one display format, so consecutive registers of the
//! same area, slave, format, scale, offset and unit share a poll; a register
//! this engine cannot show correctly is left out and named in the warnings.
//!
//! Spec coverage (v2):
//! * §6 byte/word orders — every type maps to a display format now, including
//!   the little orders (`i16_swapped`, `u32_cdab`…, `u64_word_swap`…,
//!   `ascii16_swapped`);
//! * §4.3 `bool` with `bit` (and one-bit `uint16` fields) become named bits of
//!   the word's poll row (`MbmapPolls::bit_names`); wider fields are skipped
//!   with a warning — the engine has no per-row mask yet;
//! * §4.10 `parts` — bit-field parts of a `uint16` word become named bits, a
//!   `string` block names its rows at the part offsets; parts of 32/64-bit
//!   words are warned about;
//! * §4.9 `read_alone` / `read_group` limit how registers share a poll;
//! * §4.1 enums (named tables and inline tables) become poll `enums` — the
//!   engine shows the label and offers it when writing;
//! * §4.2 sentinels become poll `sentinels` — label instead of the number, no
//!   trend/CSV/alarm side effects;
//! * §4.5 `write_min` / `write_max` go to the poll and are enforced on writes;
//! * §4.6 `reference` and §4.7 `role` are stored per address for the
//!   "check map" command (§9);
//! * §4.8 `identify` (FC17 / FC43) and §3.2 `models` / firmware bounds are
//!   carried to the import connection (`Connection::mbmap`);
//! * `max_read_registers` / `max_read_bits` replace the fixed 125/2000 split;
//! * §3 connection defaults: `protocol`, `port`, `unit_id`, `baudrate`,
//!   `parity`, `databits`, `stopbits` go to the import connection;
//! * §4.4 scale_factor registers, string references and register-level
//!   firmware ranges are skipped and named in the warnings.

use crate::format::Fmt;
use crate::model::Poll;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// Most registers one poll asks for (Modbus limit for FC3/FC4).
const MAX_REGS: u32 = 125;
/// Most bits one poll asks for (Modbus limit for FC1/FC2).
const MAX_BITS: u32 = 2000;

/// What an mbmap file turned into.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MbmapPolls {
    pub vendor: String,
    pub model: String,
    pub unit_id: u8,
    pub port: u16,
    /// Device transport ("tcp" / "rtu" / "tcp+rtu"), default "tcp+rtu".
    pub protocol: String,
    /// RTU defaults from the file (§3), for the serial side of the connection.
    pub baud: u32,
    pub parity: String,
    pub data_bits: u8,
    pub stop_bits: u8,
    pub polls: Vec<Poll>,
    /// Named bits of a poll's rows: (index into `polls`, address, bit, name).
    /// A poll index, not an id: the caller renumbers polls on import.
    pub bit_names: Vec<(u32, u32, u8, String)>,
    /// Модели устройства (§3.2): все имена/коды карты, пусто → [model].
    pub models: Vec<String>,
    /// Границы прошивок карты (§3.2), пустые строки = без ограничения.
    pub firmware_min: String,
    pub firmware_max: String,
    /// Идентификация от устройства (§4.8), если описана в карте.
    pub identify: Option<crate::model::IdentifySpec>,
    pub warnings: Vec<String>,
}

struct Item {
    func: u8,
    addr: u32,
    qty: u32,
    fmt: Fmt,
    mult: f64,
    offset: f64,
    unit: String,
    slave: u8,
    /// Display group (`group`), only names the poll.
    group: String,
    /// Read grouping (§4.9 `read_group`): only same-group registers share a
    /// poll; empty joins as before.
    rgroup: String,
    /// §4.9 `read_alone`: read in a request of its own — never shares a poll.
    alone: bool,
    /// Lowest bit of a one-bit word field (§4.3 `bool`+`bit`, `uint16`
    /// `bit`+`bits`=1); wider fields are skipped.
    bit_at: Option<u8>,
    /// §4.10 string-block parts: (offset in registers, name) → row labels.
    parts_labels: Vec<(u32, String)>,
    /// §4.10 bit-field parts of a uint16 word: (bit, name) → named bits.
    parts_bits: Vec<(u8, String)>,
    /// §4.1 подписи значения: raw (десятичная строка) → подпись. None —
    /// у регистра нет таблицы; участвует в ключе объединения опросов.
    enums: Option<BTreeMap<String, String>>,
    /// §4.5 пределы записи в инженерных единицах (только числовые поля).
    write_min: Option<f64>,
    write_max: Option<f64>,
    /// §4.6 эталонное raw-значение (десятичная строка; bool → 0/1).
    reference: Option<String>,
    /// §4.7 роль регистра: model | firmware | serial.
    role: Option<String>,
    label: String,
}

fn little(v: Option<&Value>, file: bool) -> bool {
    match v.and_then(Value::as_str) {
        Some("little") => true,
        Some(_) => false,
        None => file,
    }
}

/// Display format for `type_name` in the given byte and word order, or the
/// reason it cannot be shown. Every spec §6 type/order combination is
/// representable now, so only an unknown type can fail.
fn format_of(type_name: &str, little_bytes: bool, little_words: bool) -> Result<Fmt, &'static str> {
    match (type_name, little_bytes, little_words) {
        ("uint16", false, _) => Ok(Fmt::U16),
        ("uint16", true, _) => Ok(Fmt::U16Swapped),
        ("int16", false, _) => Ok(Fmt::I16),
        ("int16", true, _) => Ok(Fmt::I16Swapped),
        ("float32", false, false) => Ok(Fmt::F32Abcd),
        ("float32", false, true) => Ok(Fmt::F32Cdab),
        ("float32", true, false) => Ok(Fmt::F32Badc),
        ("float32", true, true) => Ok(Fmt::F32Dcba),
        ("uint32", false, false) => Ok(Fmt::U32),
        ("uint32", false, true) => Ok(Fmt::U32Cdab),
        ("uint32", true, false) => Ok(Fmt::U32Badc),
        ("uint32", true, true) => Ok(Fmt::U32Dcba),
        ("int32", false, false) => Ok(Fmt::I32),
        ("int32", false, true) => Ok(Fmt::I32Cdab),
        ("int32", true, false) => Ok(Fmt::I32Badc),
        ("int32", true, true) => Ok(Fmt::I32Dcba),
        ("uint64", false, false) => Ok(Fmt::U64),
        ("uint64", false, true) => Ok(Fmt::U64WordSwap),
        ("uint64", true, false) => Ok(Fmt::U64ByteSwap),
        ("uint64", true, true) => Ok(Fmt::U64FullSwap),
        ("int64", false, false) => Ok(Fmt::I64),
        ("int64", false, true) => Ok(Fmt::I64WordSwap),
        ("int64", true, false) => Ok(Fmt::I64ByteSwap),
        ("int64", true, true) => Ok(Fmt::I64FullSwap),
        ("float64", false, false) => Ok(Fmt::F64),
        ("float64", false, true) => Ok(Fmt::F64WordSwap),
        ("float64", true, false) => Ok(Fmt::F64ByteSwap),
        ("float64", true, true) => Ok(Fmt::F64FullSwap),
        ("string", false, _) => Ok(Fmt::Ascii16),
        ("string", true, _) => Ok(Fmt::Ascii16Swapped),
        _ => Err("unknown type"),
    }
}

fn words_of(fmt: Fmt, string_len: u32) -> u32 {
    if matches!(fmt, Fmt::Ascii16 | Fmt::Ascii16Swapped) {
        string_len
    } else {
        fmt.regs_per_value() as u32
    }
}

/// Registers a numeric §4.10 part occupies (the part's own type).
fn part_regs(type_name: &str) -> u32 {
    match type_name {
        "uint32" | "int32" | "float32" => 2,
        "uint64" | "int64" | "float64" => 4,
        _ => 1,
    }
}

/// Parse §4.10 `parts` of one register. Returns the string-block part labels
/// (offset in registers, name), the bit-field part names of a uint16 word
/// (bit, name), or the reason the parts are not usable (register imports
/// anyway, parts are ignored).
fn parse_parts(
    parts: &[Value],
    type_name: &str,
    block_len: u32,
) -> (Vec<(u32, String)>, Vec<(u8, String)>, Option<&'static str>) {
    let mut labels = Vec::new();
    let mut bits = Vec::new();
    let mut bad: Option<&'static str> = None;
    match type_name {
        // String block: each part names its rows at the offset in registers.
        "string" => {
            for p in parts {
                let name = p.get("name").and_then(Value::as_str).unwrap_or("");
                let off = p.get("offset").and_then(Value::as_u64).unwrap_or(0) as u32;
                let plen = match p.get("type").and_then(Value::as_str) {
                    None | Some("string") => p.get("length").and_then(Value::as_u64).unwrap_or(1) as u32,
                    Some(t) => part_regs(t),
                };
                if name.is_empty() || off + plen > block_len {
                    bad = Some("parts outside the block or without a name");
                    continue;
                }
                labels.push((off, name.to_string()));
            }
        }
        // Bit-field parts of a uint16 word: each part names its lowest bit.
        "uint16" => {
            for p in parts {
                let name = p.get("name").and_then(Value::as_str).unwrap_or("");
                let bit = p.get("bit").and_then(Value::as_u64);
                let width = p.get("bits").and_then(Value::as_u64).unwrap_or(1);
                match (name, bit) {
                    ("", _) | (_, None) => bad = Some("parts without a name or a bit"),
                    (_, Some(b)) if b > 15 || width < 1 || b + width > 16 => {
                        bad = Some("parts beyond the register width")
                    }
                    (_, Some(b)) => bits.push((b as u8, name.to_string())),
                }
            }
        }
        // 32/64-bit words keep the whole number: fields cannot be named yet.
        _ => bad = Some("word parts of a 32/64-bit register"),
    }
    (labels, bits, bad)
}

/// Целое из ключа таблицы (§2.1): десятичная запись или `0x`-hex.
fn parse_int_key(k: &str) -> Option<i128> {
    if let Some(h) = k.strip_prefix("0x").or_else(|| k.strip_prefix("0X")) {
        i128::from_str_radix(h, 16).ok()
    } else {
        k.parse::<i128>().ok()
    }
}

/// Таблица перевода (§2.2): ключи — целые, значения — непустые подписи.
/// Возвращает raw (десятичная строка) → подпись и число отброшенных пар.
fn parse_table(t: &serde_json::Map<String, Value>) -> (BTreeMap<String, String>, usize) {
    let mut out = BTreeMap::new();
    let mut bad = 0;
    for (k, v) in t {
        match (parse_int_key(k), v.as_str().filter(|s| !s.is_empty())) {
            (Some(raw), Some(label)) => {
                out.insert(raw.to_string(), label.to_string());
            }
            _ => bad += 1,
        }
    }
    (out, bad)
}

fn num_of(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|f| f.is_finite())
}

/// Имя целого типа спецификации для формата отображения — по нему выбирается
/// таблица sentinel (§4.2 применяется к каждому регистру своего типа).
fn int_type_of(fmt: Fmt) -> Option<&'static str> {
    Some(match fmt {
        Fmt::U16 | Fmt::Hex | Fmt::Bin | Fmt::U16Swapped => "uint16",
        Fmt::I16 | Fmt::I16Swapped => "int16",
        Fmt::U32 | Fmt::Hex32 | Fmt::U32Cdab | Fmt::U32Badc | Fmt::U32Dcba => "uint32",
        Fmt::I32 | Fmt::I32Cdab | Fmt::I32Badc | Fmt::I32Dcba => "int32",
        Fmt::U64 | Fmt::U64WordSwap | Fmt::U64ByteSwap | Fmt::U64FullSwap => "uint64",
        Fmt::I64 | Fmt::I64WordSwap | Fmt::I64ByteSwap | Fmt::I64FullSwap => "int64",
        _ => return None,
    })
}

/// Отпечаток таблицы подписей для ключа объединения опросов: регистры с
/// разными enum не делят один опрос.
fn enum_fp(e: &Option<BTreeMap<String, String>>) -> String {
    e.as_ref()
        .map(|m| m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";"))
        .unwrap_or_default()
}

/// §4.8 identify: как читать идентификацию устройства (FC17 или FC43).
/// Поля без имени/объекта/типа отбрасываются с предупреждением.
fn parse_identify(
    v: Option<&Value>,
    named: &HashMap<String, BTreeMap<String, String>>,
    warnings: &mut Vec<String>,
) -> Option<crate::model::IdentifySpec> {
    let obj = v?.as_object()?;
    let function = obj.get("function").and_then(Value::as_i64);
    if function != Some(17) && function != Some(43) {
        warnings.push("identify: function must be 17 or 43 — ignored".into());
        return None;
    }
    let function = function.unwrap() as u8;
    let empty = Vec::new();
    let mut fields = Vec::new();
    for f in obj.get("fields").and_then(Value::as_array).unwrap_or(&empty) {
        let Some(fo) = f.as_object() else { continue };
        let Some(name) = fo.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            warnings.push("identify field without a name — skipped".into());
            continue;
        };
        let role = match fo.get("role").and_then(Value::as_str) {
            Some(rr @ ("model" | "firmware" | "serial")) => Some(rr.to_string()),
            Some(_) => {
                warnings.push(format!("identify «{name}»: unknown role — cleared"));
                None
            }
            None => None,
        };
        let enum_table = match fo.get("enum") {
            Some(Value::Object(t)) => Some(parse_table(t).0),
            Some(Value::String(n)) => named.get(n).cloned(),
            _ => None,
        };
        if function == 17 {
            let ftype = fo.get("type").and_then(Value::as_str).unwrap_or("uint8").to_string();
            if !matches!(ftype.as_str(), "uint8" | "uint16" | "string") {
                warnings.push(format!(
                    "identify «{name}»: FC17 type must be uint8/uint16/string — skipped"
                ));
                continue;
            }
            let length = fo.get("length").and_then(Value::as_u64).map(|x| x as u32);
            if ftype == "string" && length.is_none() {
                warnings.push(format!("identify «{name}»: string without length — skipped"));
                continue;
            }
            fields.push(crate::model::IdentifyField {
                name: name.to_string(),
                role,
                offset: fo.get("offset").and_then(Value::as_u64).map(|x| x as u32),
                ftype: Some(ftype),
                length,
                enum_table,
                object: None,
            });
        } else {
            let Some(object) = fo.get("object").and_then(Value::as_u64).map(|x| x as u8) else {
                warnings.push(format!(
                    "identify «{name}»: FC43 field without an object — skipped"
                ));
                continue;
            };
            fields.push(crate::model::IdentifyField {
                name: name.to_string(),
                role,
                offset: None,
                ftype: None,
                length: None,
                enum_table,
                object: Some(object),
            });
        }
    }
    if fields.is_empty() {
        None
    } else {
        Some(crate::model::IdentifySpec { function, fields })
    }
}

/// Read an mbmap v2 document into polls bound to `conn_id`.
///
/// `first_poll_id` numbers the polls it creates, in order.
pub fn polls_from_mbmap(
    text: &str,
    conn_id: &str,
    first_poll_id: u32,
) -> Result<MbmapPolls, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    match root.get("mbmap").and_then(Value::as_i64) {
        Some(2) => {}
        Some(v) => return Err(format!("mbmap версии {v}: читается только версия 2")),
        None => return Err("нет ключа mbmap: это не карта mbmap".into()),
    }
    let regs = root
        .get("registers")
        .and_then(Value::as_array)
        .ok_or("нет списка registers")?;

    let text_of = |k: &str| {
        root.get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let base: i64 = if root.get("address_base").and_then(Value::as_i64) == Some(1) {
        1
    } else {
        0
    };
    let file_lb = little(root.get("byte_order"), false);
    let file_lw = little(root.get("word_order"), false);

    // Device limits per read (§3): clamp into the Modbus ranges.
    let max_regs = root
        .get("max_read_registers")
        .and_then(Value::as_u64)
        .unwrap_or(MAX_REGS as u64)
        .clamp(1, MAX_REGS as u64) as u32;
    let max_bits = root
        .get("max_read_bits")
        .and_then(Value::as_u64)
        .unwrap_or(MAX_BITS as u64)
        .clamp(1, MAX_BITS as u64) as u32;

    let mut warnings = Vec::new();
    let mut skipped: HashMap<&'static str, Vec<String>> = HashMap::new();
    let mut items: Vec<Item> = Vec::new();

    // §4.1 именованные таблицы и §4.2 sentinel-значения (по типам)
    let mut named: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    if let Some(en) = root.get("enums").and_then(Value::as_object) {
        for (name, t) in en {
            if let Some(tbl) = t.as_object() {
                let (m, bad) = parse_table(tbl);
                if bad > 0 {
                    warnings.push(format!("enum «{name}»: {bad} bad entries ignored"));
                }
                if !m.is_empty() {
                    named.insert(name.clone(), m);
                }
            }
        }
    }
    let mut sentinels_by_type: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    if let Some(ss) = root.get("sentinels").and_then(Value::as_object) {
        for (ty, t) in ss {
            let valid = matches!(
                ty.as_str(),
                "int16" | "uint16" | "int32" | "uint32" | "int64" | "uint64"
            );
            if let (Some(tbl), true) = (t.as_object(), valid) {
                let (m, bad) = parse_table(tbl);
                if bad > 0 {
                    warnings.push(format!("sentinels {ty}: {bad} bad entries ignored"));
                }
                if !m.is_empty() {
                    sentinels_by_type.insert(ty.clone(), m);
                }
            }
        }
    }

    // §3.2 модели и границы прошивок; §4.8 identify
    let models: Vec<String> = match root.get("models").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        None => {
            let m = text_of("model");
            if m.is_empty() {
                Vec::new()
            } else {
                vec![m]
            }
        }
    };
    let firmware_min = text_of("firmware_min");
    let firmware_max = text_of("firmware_max");
    let identify = parse_identify(root.get("identify"), &named, &mut warnings);

    let slave = root
        .get("unit_id")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .min(255) as u8;

    for r in regs {
        let name = r
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut skip = |why: &'static str| skipped.entry(why).or_default().push(name.clone());
        let func = match r.get("area").and_then(Value::as_str) {
            Some("coil") => 1,
            Some("discrete") => 2,
            Some("holding") => 3,
            Some("input") => 4,
            _ => {
                skip("unknown area");
                continue;
            }
        };
        let addr = match r.get("address").and_then(Value::as_i64) {
            Some(a) if (0..=65535).contains(&(a - base)) => (a - base) as u32,
            _ => {
                skip("address outside 0-65535");
                continue;
            }
        };
        if r.get("scale_factor").is_some() {
            skip("scaled by another register (scale_factor)");
            continue;
        }
        let type_name = r.get("type").and_then(Value::as_str).unwrap_or("uint16");
        let string_len = r.get("length").and_then(Value::as_u64).unwrap_or(0) as u32;

        // §4.3 bit fields: bool in a word area needs `bit`; a uint16 field
        // needs `bit`+`bits`, and only a one-bit field reads as a bool.
        let mut bit_at: Option<u8> = None;
        if func > 2 && type_name == "bool" {
            match r.get("bit").and_then(Value::as_u64) {
                Some(b) if b <= 15 => bit_at = Some(b as u8),
                _ => {
                    skip("bool without a bit in a word area");
                    continue;
                }
            }
        } else if func > 2 && type_name == "uint16" && r.get("bits").is_some() {
            let b = r.get("bit").and_then(Value::as_u64);
            let w = r.get("bits").and_then(Value::as_u64).unwrap_or(1);
            match (b, w) {
                (Some(b), 1) if b <= 15 => bit_at = Some(b as u8),
                _ => {
                    skip("bit field wider than one bit");
                    continue;
                }
            }
        }

        // §4.10 parts: parsed with the register, applied to its poll below.
        let (parts_labels, parts_bits) = match r.get("parts").and_then(Value::as_array)
        {
            Some(pp) if !pp.is_empty() && matches!(type_name, "string" | "uint16" | "uint32" | "uint64") => {
                let (l, b, bad) = parse_parts(pp, type_name, string_len.max(1));
                if let Some(why) = bad {
                    skip(why);
                }
                (l, b)
            }
            _ => (Vec::new(), Vec::new()),
        };

        // §4.1 enum: встроенная таблица или ссылка на именованную; на
        // bool-регистрах с битом подписи уже показывает bitstrip
        let mut enums: Option<BTreeMap<String, String>> = match r.get("enum") {
            Some(Value::Object(t)) => {
                let (m, bad) = parse_table(t);
                if bad > 0 {
                    skip("enum table with bad entries");
                }
                if m.is_empty() {
                    None
                } else {
                    Some(m)
                }
            }
            Some(Value::String(n)) => match named.get(n) {
                Some(m) => Some(m.clone()),
                None => {
                    skip("unknown enum name");
                    None
                }
            },
            _ => None,
        };
        if bit_at.is_some() {
            enums = None;
        }

        // §4.5 пределы записи: только числовые не-битовые регистры,
        // доступные на запись (access по умолчанию "R")
        let access = r.get("access").and_then(Value::as_str).unwrap_or("R");
        let (write_min, write_max) = if access == "R" || bit_at.is_some() || type_name == "bool" || type_name == "string"
        {
            (None, None)
        } else {
            (num_of(r.get("write_min")), num_of(r.get("write_max")))
        };

        // §4.6 эталонное raw-значение (bool → 0/1); строки и плавающие не
        // сравниваются
        let mut reference: Option<String> = match r.get("reference") {
            Some(Value::Bool(b)) => Some(if *b { "1".into() } else { "0".into() }),
            Some(Value::String(s)) => parse_int_key(s).map(|v| v.to_string()),
            Some(Value::Number(n)) => n.as_i64().map(|v| v.to_string()),
            _ => None,
        };
        if r.get("reference").is_some() && (type_name == "string" || type_name == "float32" || type_name == "float64") {
            reference = None;
            skip("reference of a string/float register");
        }
        if reference.is_some() && access == "W" {
            reference = None; // эталон на «только запись» не прочитать (§4.6)
        }

        // §4.7 роль регистра
        let role = match r.get("role").and_then(Value::as_str) {
            Some(rr @ ("model" | "firmware" | "serial")) if access != "W" => Some(rr.to_string()),
            Some(rr @ ("model" | "firmware" | "serial")) => {
                skip("role on a write-only register");
                let _ = rr;
                None
            }
            Some(_) => {
                skip("unknown role");
                None
            }
            None => None,
        };

        let (fmt, qty) = if func <= 2 {
            (Fmt::U16, 1)
        } else if bit_at.is_some() {
            // a one-bit word field reads as the whole word (u16), the bit
            // itself becomes a named bit of the row
            (Fmt::U16, 1)
        } else if type_name == "string" {
            if !(1..=MAX_REGS).contains(&string_len) {
                skip("string without a usable length");
                continue;
            }
            let lb = little(r.get("byte_order"), file_lb);
            (
                if lb { Fmt::Ascii16Swapped } else { Fmt::Ascii16 },
                string_len,
            )
        } else {
            let lb = little(r.get("byte_order"), file_lb);
            let lw = little(r.get("word_order"), file_lw);
            match format_of(type_name, lb, lw) {
                Ok(f) => (f, words_of(f, string_len)),
                Err(why) => {
                    skip(why);
                    continue;
                }
            }
        };
        let scale = r.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
        items.push(Item {
            func,
            addr,
            qty,
            fmt,
            mult: if scale.is_finite() && scale != 0.0 {
                scale
            } else {
                1.0
            },
            offset: r
                .get("offset")
                .and_then(Value::as_f64)
                .filter(|o| o.is_finite())
                .unwrap_or(0.0),
            unit: r
                .get("unit")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            slave,
            group: r
                .get("group")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            rgroup: r
                .get("read_group")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            alone: r.get("read_alone").and_then(Value::as_bool).unwrap_or(false),
            bit_at,
            parts_labels,
            parts_bits,
            enums,
            write_min,
            write_max,
            reference,
            role,
            label: name,
        });
    }

    // Registers in address order within each area; same-shaped neighbours
    // share a poll unless read_alone / read_group / max_read limits say no.
    items.sort_by_key(|i| (i.func, i.addr));
    let model = text_of("model");
    let title = if model.is_empty() {
        "mbmap".to_string()
    } else {
        model.clone()
    };
    let mut polls: Vec<Poll> = Vec::new();
    let mut bit_names: Vec<(u32, u32, u8, String)> = Vec::new();
    let mut keys: Vec<(u8, Fmt, u64, u64, String, String, String)> = Vec::new();
    let mut open: Option<(usize, u32)> = None; // (index in polls, next address)
    let mut open_alone = false; // the open poll is a read_alone register
    for it in &items {
        let key = (
            it.func,
            it.fmt,
            it.mult.to_bits(),
            it.offset.to_bits(),
            it.unit.clone(),
            it.rgroup.clone(),
            enum_fp(&it.enums),
        );
        let limit = if it.func <= 2 { max_bits } else { max_regs };
        let joins = match open {
            Some((idx, next)) => {
                keys[idx] == key
                    && !it.alone
                    && !open_alone
                    && (next == it.addr || polls[idx].start as u32 == it.addr)
                    && (it.addr + it.qty) - polls[idx].start as u32 <= limit
            }
            None => false,
        };
        if joins {
            let (idx, _) = open.unwrap();
            // Same word (bit fields of one register): extend nothing — the
            // poll already covers it; only the names accumulate.
            if it.addr != polls[idx].start as u32 {
                polls[idx].qty += it.qty as u16;
            }
            polls[idx]
                .labels
                .entry(it.addr.to_string())
                .or_insert_with(|| it.label.clone());
            if let Some(b) = it.bit_at {
                bit_names.push((idx as u32, it.addr, b, it.label.clone()));
            }
            for (off, pname) in &it.parts_labels {
                polls[idx]
                    .labels
                    .entry((it.addr + off).to_string())
                    .or_insert_with(|| pname.clone());
            }
            for (b, pname) in &it.parts_bits {
                bit_names.push((idx as u32, it.addr, *b, pname.clone()));
            }
            if let Some(rf) = &it.reference {
                polls[idx]
                    .references
                    .entry(it.addr.to_string())
                    .or_insert_with(|| rf.clone());
            }
            if let Some(rl) = &it.role {
                polls[idx]
                    .roles
                    .entry(it.addr.to_string())
                    .or_insert_with(|| rl.clone());
            }
            open = Some((idx, it.addr + it.qty));
            open_alone = it.alone;
            continue;
        }
        let idx = polls.len();
        let id = first_poll_id + idx as u32;
        let mut labels = HashMap::new();
        labels.insert(it.addr.to_string(), it.label.clone());
        if let Some(b) = it.bit_at {
            bit_names.push((idx as u32, it.addr, b, it.label.clone()));
        }
        for (off, pname) in &it.parts_labels {
            labels
                .entry((it.addr + off).to_string())
                .or_insert_with(|| pname.clone());
        }
        let mut references = HashMap::new();
        let mut roles = HashMap::new();
        if let Some(rf) = &it.reference {
            references.insert(it.addr.to_string(), rf.clone());
        }
        if let Some(rl) = &it.role {
            roles.insert(it.addr.to_string(), rl.clone());
        }
        let name = if it.group.is_empty() {
            format!("{title} {}", it.addr)
        } else {
            format!("{title} {}", it.group)
        };
        polls.push(Poll {
            id,
            name,
            conn_id: conn_id.to_string(),
            slave: it.slave,
            func: it.func,
            start: it.addr as u16,
            raw_start: it.addr,
            qty: it.qty as u16,
            scan_ms: 1000,
            fmt: it.fmt,
            mult: it.mult,
            div: 1.0,
            offset: it.offset,
            unit: it.unit.clone(),
            enabled: true,
            base_one: base == 1,
            notation: String::new(),
            labels,
            alarms: HashMap::new(),
            source: String::new(),
            row_styles: HashMap::new(),
            enums: it.enums.clone().map(|m| m.into_iter().collect()).unwrap_or_default(),
            // sentinel-таблица своего целого типа; битовые опросы (coils и
            // одно-битовые поля) — не числовые значения, им она не нужна
            sentinels: (if it.func > 2 && it.bit_at.is_none() {
                int_type_of(it.fmt).and_then(|t| sentinels_by_type.get(t))
            } else {
                None
            })
            .cloned()
            .map(|m| m.into_iter().collect())
            .unwrap_or_default(),
            write_min: it.write_min,
            write_max: it.write_max,
            references,
            roles,
            bit_of: HashMap::new(),
        });
        for (b, pname) in &it.parts_bits {
            bit_names.push((idx as u32, it.addr, *b, pname.clone()));
        }
        keys.push(key);
        open = Some((idx, it.addr + it.qty));
        open_alone = it.alone;
    }

    let mut why: Vec<_> = skipped.into_iter().collect();
    why.sort_by_key(|(k, _)| *k);
    for (reason, names) in why {
        warnings.push(format!("не импортировано ({reason}): {}", names.join(", ")));
    }

    Ok(MbmapPolls {
        vendor: text_of("vendor"),
        model,
        unit_id: slave,
        port: root
            .get("port")
            .and_then(Value::as_u64)
            .filter(|p| (1..=65535).contains(p))
            .unwrap_or(502) as u16,
        protocol: {
            let p = text_of("protocol");
            if p.is_empty() {
                "tcp+rtu".to_string()
            } else {
                p
            }
        },
        baud: root
            .get("baudrate")
            .and_then(Value::as_u64)
            .filter(|b| (1..=11520000).contains(b))
            .unwrap_or(9600) as u32,
        parity: match root.get("parity").and_then(Value::as_str) {
            Some("N") | Some("O") => root.get("parity").and_then(Value::as_str).unwrap().to_string(),
            _ => "E".to_string(),
        },
        data_bits: match root.get("databits").and_then(Value::as_u64) {
            Some(7) => 7,
            _ => 8,
        },
        stop_bits: match root.get("stopbits").and_then(Value::as_u64) {
            Some(2) => 2,
            _ => 1,
        },
        polls,
        bit_names,
        models,
        firmware_min,
        firmware_max,
        identify,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = r#"{
      "mbmap": 2, "vendor": "Acme", "model": "T-100", "address_base": 1, "unit_id": 7, "port": 1502,
      "registers": [
        {"name": "Temp", "area": "input", "address": 1, "type": "int16", "scale": 0.1, "unit": "C"},
        {"name": "Hum", "area": "input", "address": 2, "type": "int16", "scale": 0.1, "unit": "C"},
        {"name": "Flow", "area": "input", "address": 3, "type": "float32"},
        {"name": "Serial", "area": "holding", "address": 11, "type": "string", "length": 4},
        {"name": "Run", "area": "coil", "address": 1, "type": "bool"},
        {"name": "Mode", "area": "holding", "address": 20, "type": "uint16", "bit": 0, "bits": 2},
        {"name": "Big", "area": "holding", "address": 30, "type": "uint64", "word_order": "little"},
        {"name": "Far", "area": "holding", "address": 70000, "type": "uint16"},
        {"name": "Linked", "area": "holding", "address": 40, "type": "int16", "scale_factor": "Exp"}
      ]}"#;

    #[test]
    fn registers_become_polls_by_shape() {
        let m = polls_from_mbmap(MAP, "c1", 100).unwrap();
        assert_eq!(
            (m.vendor.as_str(), m.model.as_str(), m.unit_id, m.port),
            ("Acme", "T-100", 7, 1502)
        );
        // by area and address: coil, holding string, holding u64 word-swapped,
        // input i16 pair (merged), input f32
        assert_eq!(m.polls.len(), 5);
        let coil = &m.polls[0];
        assert_eq!(
            (coil.func, coil.start, coil.qty, coil.base_one),
            (1, 0, 1, true)
        );
        let ser = &m.polls[1];
        assert_eq!(
            (ser.func, ser.start, ser.qty, ser.fmt),
            (3, 10, 4, Fmt::Ascii16)
        );
        // little word order on a 64-bit value picks the swapped format
        let big = &m.polls[2];
        assert_eq!((big.func, big.start, big.qty, big.fmt), (3, 29, 4, Fmt::U64WordSwap));
        let pair = &m.polls[3];
        assert_eq!(
            (pair.func, pair.start, pair.qty, pair.fmt),
            (4, 0, 2, Fmt::I16)
        );
        assert_eq!(
            (pair.mult, pair.unit.as_str(), pair.slave, pair.id),
            (0.1, "C", 7, 103)
        );
        assert_eq!(pair.labels.get("0").map(String::as_str), Some("Temp"));
        assert_eq!(pair.labels.get("1").map(String::as_str), Some("Hum"));
        let flt = &m.polls[4];
        assert_eq!((flt.start, flt.qty, flt.fmt), (2, 2, Fmt::F32Abcd));
        assert!(m.polls.iter().all(|p| p.conn_id == "c1"));
    }

    #[test]
    fn what_cannot_be_shown_is_reported() {
        let m = polls_from_mbmap(MAP, "c1", 1).unwrap();
        let all = m.warnings.join("\n");
        assert!(all.contains("bit field wider than one bit): Mode"));
        assert!(all.contains("(address outside 0-65535): Far"));
        assert!(all.contains("(scaled by another register (scale_factor)): Linked"));
        // 64-bit little word order imports since v1.15 — no longer a warning
        assert!(!all.contains("Big"));
    }

    #[test]
    fn word_and_byte_order_pick_the_float_layout() {
        let doc = |extra: &str| {
            format!(
                r#"{{"mbmap":2,"registers":[{{"name":"F","area":"holding","address":0,"type":"float32"{extra}}}]}}"#
            )
        };
        let fmt = |extra: &str| polls_from_mbmap(&doc(extra), "c", 1).unwrap().polls[0].fmt;
        assert_eq!(fmt(""), Fmt::F32Abcd);
        assert_eq!(fmt(r#","word_order":"little""#), Fmt::F32Cdab);
        assert_eq!(fmt(r#","byte_order":"little""#), Fmt::F32Badc);
        assert_eq!(
            fmt(r#","byte_order":"little","word_order":"little""#),
            Fmt::F32Dcba
        );
        // int16 byte order is representable now, like the 64-bit families
        let doc = |t: &str, extra: &str| {
            format!(
                r#"{{"mbmap":2,"registers":[{{"name":"V","area":"holding","address":0,"type":"{t}"{extra}}}]}}"#
            )
        };
        let fmt = |t: &str, extra: &str| polls_from_mbmap(&doc(t, extra), "c", 1).unwrap().polls[0].fmt;
        assert_eq!(fmt("int16", r#","byte_order":"little""#), Fmt::I16Swapped);
        assert_eq!(fmt("uint32", r#","word_order":"little""#), Fmt::U32Cdab);
        assert_eq!(fmt("int32", r#","byte_order":"little""#), Fmt::I32Badc);
        assert_eq!(fmt("uint64", r#","word_order":"little""#), Fmt::U64WordSwap);
        assert_eq!(fmt("float64", r#","byte_order":"little","word_order":"little""#), Fmt::F64FullSwap);
        assert_eq!(
            fmt("string", r#","byte_order":"little","length":2"#),
            Fmt::Ascii16Swapped
        );
    }

    #[test]
    fn long_runs_split_at_the_modbus_limit() {
        let regs: Vec<String> = (0..130)
            .map(|i| format!(r#"{{"name":"R{i}","area":"holding","address":{i},"type":"uint16"}}"#))
            .collect();
        let doc = format!(r#"{{"mbmap":2,"registers":[{}]}}"#, regs.join(","));
        let m = polls_from_mbmap(&doc, "c", 1).unwrap();
        assert_eq!(
            m.polls.iter().map(|p| p.qty).collect::<Vec<_>>(),
            vec![125, 5]
        );
        // the device's own per-read limit wins when it is smaller
        let doc = format!(
            r#"{{"mbmap":2,"max_read_registers":10,"registers":[{}]}}"#,
            regs.join(",")
        );
        let m = polls_from_mbmap(&doc, "c", 1).unwrap();
        assert_eq!(
            m.polls.iter().map(|p| p.qty).collect::<Vec<_>>(),
            vec![10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10]
        );
    }

    #[test]
    fn other_versions_and_other_json_are_refused() {
        assert!(polls_from_mbmap(r#"{"mbmap":1,"registers":[]}"#, "c", 1).is_err());
        assert!(polls_from_mbmap(r#"{"points":[]}"#, "c", 1).is_err());
        assert!(polls_from_mbmap(r#"{"mbmap":2}"#, "c", 1).is_err());
        assert!(polls_from_mbmap("not json", "c", 1).is_err());
    }

    #[test]
    fn bool_bits_and_one_bit_fields_name_bits() {
        // two bools of one word share the poll and name their bits
        let doc = r#"{"mbmap":2,"registers":[
            {"name":"Relay","area":"holding","address":100,"type":"bool","bit":3},
            {"name":"Door","area":"holding","address":100,"type":"bool","bit":5},
            {"name":"Ready","area":"holding","address":101,"type":"uint16","bit":0,"bits":1},
            {"name":"Wide","area":"holding","address":102,"type":"uint16","bit":2,"bits":4}
        ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        // Relay and Door share the word 100; Ready is the next word — one
        // contiguous poll covers both words, each bit named on its row
        assert_eq!(m.polls.len(), 1);
        let word = &m.polls[0];
        assert_eq!((word.start, word.qty, word.fmt), (100, 2, Fmt::U16));
        let bits: Vec<(u32, u8, &str)> = m
            .bit_names
            .iter()
            .map(|(_, a, b, n)| (*a, *b, n.as_str()))
            .collect();
        assert_eq!(
            bits,
            vec![(100, 3, "Relay"), (100, 5, "Door"), (101, 0, "Ready")]
        );
        // a wider field is still left out and named
        let all = m.warnings.join("\n");
        assert!(all.contains("bit field wider than one bit): Wide"));
    }

    #[test]
    fn parts_name_rows_and_bits() {
        // §4.10 string block with parts → row labels at the part offsets
        let doc = r#"{"mbmap":2,"registers":[
            {"name":"Add SMS","area":"holding","address":397,"type":"string","length":5,
             "parts":[{"name":"Recipient","offset":0,"length":2},{"name":"Text","offset":2,"length":3}]},
            {"name":"Control","area":"holding","address":500,"type":"uint16",
             "parts":[{"name":"Command","bit":0,"bits":4},{"name":"Ack","bit":4}]},
            {"name":"Wide word","area":"holding","address":600,"type":"uint32",
             "parts":[{"name":"Lo","bit":0,"bits":8}]}
        ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        let sms = &m.polls[0];
        assert_eq!((sms.start, sms.qty), (397, 5));
        assert_eq!(sms.labels.get("397").map(String::as_str), Some("Add SMS"));
        assert_eq!(sms.labels.get("399").map(String::as_str), Some("Text"));
        // uint16 word with bit-field parts: named bits on the word poll
        let ctrl = &m.polls[1];
        assert_eq!((ctrl.start, ctrl.qty, ctrl.fmt), (500, 1, Fmt::U16));
        let bits: Vec<(u32, u8, &str)> = m
            .bit_names
            .iter()
            .map(|(_, a, b, n)| (*a, *b, n.as_str()))
            .collect();
        assert_eq!(bits, vec![(500, 0, "Command"), (500, 4, "Ack")]);
        // 32-bit word parts: the whole number is kept, the parts are warned
        let all = m.warnings.join("\n");
        assert!(all.contains("word parts of a 32/64-bit register): Wide word"));
    }

    #[test]
    fn read_alone_and_read_group_limit_joining() {
        // read_alone breaks the run on both sides (§4.9)
        let doc = r#"{"mbmap":2,"registers":[
            {"name":"A","area":"holding","address":0,"type":"uint16"},
            {"name":"B","area":"holding","address":1,"type":"uint16","read_alone":true},
            {"name":"C","area":"holding","address":2,"type":"uint16"}
        ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        assert_eq!(
            m.polls.iter().map(|p| p.qty).collect::<Vec<_>>(),
            vec![1, 1, 1]
        );
        // same read_group may join; another group must not join them
        let doc = r#"{"mbmap":2,"registers":[
            {"name":"A","area":"holding","address":0,"type":"uint16","read_group":"status"},
            {"name":"B","area":"holding","address":1,"type":"uint16","read_group":"status"},
            {"name":"C","area":"holding","address":2,"type":"uint16","read_group":"tariff"},
            {"name":"D","area":"holding","address":3,"type":"uint16"}
        ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        assert_eq!(
            m.polls.iter().map(|p| p.qty).collect::<Vec<_>>(),
            vec![2, 1, 1]
        );
    }

    #[test]
    fn connection_defaults_from_the_file() {
        let doc = r#"{"mbmap":2,"vendor":"V","model":"M","protocol":"rtu","unit_id":3,
            "port":20000,"baudrate":19200,"parity":"E","databits":7,"stopbits":2,
            "registers":[{"name":"T","area":"holding","address":0,"type":"uint16"}]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        assert_eq!(m.protocol, "rtu");
        assert_eq!((m.baud, m.parity.as_str(), m.data_bits, m.stop_bits), (19200, "E", 7, 2));
        assert_eq!((m.unit_id, m.port), (3, 20000));
        // defaults when the keys are missing
        let m = polls_from_mbmap(
            r#"{"mbmap":2,"registers":[{"name":"T","area":"holding","address":0,"type":"uint16"}]}"#,
            "c",
            1,
        )
        .unwrap();
        assert_eq!(m.protocol, "tcp+rtu");
        assert_eq!((m.baud, m.parity.as_str(), m.data_bits, m.stop_bits), (9600, "E", 8, 1));
    }

    #[test]
    fn enums_become_poll_labels_and_split_merges() {
        let doc = r#"{"mbmap":2,
            "enums":{"run_state":{"0":"Stopped","1":"Idle","0x2":"Starting"}},
            "registers":[
                {"name":"Pump1","area":"holding","address":100,"type":"uint16","enum":"run_state"},
                {"name":"Pump2","area":"holding","address":101,"type":"uint16","enum":"run_state"},
                {"name":"Cmd","area":"holding","address":102,"type":"uint16","enum":{"0":"None","1":"Reset"}},
                {"name":"Plain","area":"holding","address":103,"type":"uint16"},
                {"name":"BadRef","area":"holding","address":104,"type":"uint16","enum":"no_such_table"}
            ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        // пара на именованной таблице сливается в один опрос; встроенная
        // таблица и регистры без подписей — отдельные опросы
        assert_eq!(m.polls.len(), 3);
        let st = &m.polls[0];
        assert_eq!((st.start, st.qty), (100, 2));
        assert_eq!(st.enums.get("0").map(String::as_str), Some("Stopped"));
        // hex-ключи канонизируются в десятичные строки
        assert_eq!(st.enums.get("2").map(String::as_str), Some("Starting"));
        assert_eq!(m.polls[1].enums.get("1").map(String::as_str), Some("Reset"));
        assert!(m.polls[2].enums.is_empty());
        let all = m.warnings.join("\n");
        assert!(all.contains("unknown enum name): BadRef"));
    }

    #[test]
    fn sentinels_follow_the_register_type() {
        let doc = r#"{"mbmap":2,
            "sentinels":{"uint16":{"0xFFFF":"Unimplemented"},"int16":{"0x7FFF":"Over range"}},
            "registers":[
                {"name":"V","area":"holding","address":0,"type":"uint16"},
                {"name":"S","area":"holding","address":1,"type":"int16"},
                {"name":"F","area":"holding","address":2,"type":"float32"},
                {"name":"C","area":"coil","address":0,"type":"bool"}
            ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        // порядок опросов: по функции и адресу — coil, uint16, int16, float32
        assert_eq!(
            m.polls[1].sentinels.get("65535").map(String::as_str),
            Some("Unimplemented")
        );
        assert_eq!(
            m.polls[2].sentinels.get("32767").map(String::as_str),
            Some("Over range")
        );
        assert!(m.polls[3].sentinels.is_empty());
        assert!(m.polls[0].sentinels.is_empty());
    }

    #[test]
    fn write_limits_only_for_writable_numeric() {
        let doc = r#"{"mbmap":2,"registers":[
            {"name":"Set","area":"holding","address":0,"type":"uint16","scale":0.1,"access":"RW","write_min":5,"write_max":30},
            {"name":"Ro","area":"holding","address":1,"type":"uint16","write_min":1},
            {"name":"B","area":"coil","address":0,"type":"bool","write_min":1,"write_max":0},
            {"name":"Bad","area":"holding","address":2,"type":"uint16","write_min":"oops"}
        ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        let set = m.polls.iter().find(|p| p.start == 0 && p.func == 3).unwrap();
        assert_eq!((set.write_min, set.write_max), (Some(5.0), Some(30.0)));
        // access по умолчанию "R": пределы бессмысленны и не переносятся
        let ro = m.polls.iter().find(|p| p.start == 1).unwrap();
        assert_eq!(ro.write_min, None);
        // bool и мусорное значение — тоже без пределов
        assert!(m.polls.iter().all(|p| p.write_min.is_none() || p.start == 0));
        assert!(m.polls.iter().all(|p| p.write_max.is_none() || p.start == 0));
    }

    #[test]
    fn references_and_roles_stored_per_address() {
        let doc = r#"{"mbmap":2,"registers":[
            {"name":"Manuf","area":"holding","address":768,"type":"uint16","reference":"0x016A"},
            {"name":"Model","area":"holding","address":769,"type":"uint16","role":"model","enum":{"0x016A":"EM-100"}},
            {"name":"Fw","area":"holding","address":770,"type":"string","length":4,"role":"firmware"},
            {"name":"Ser","area":"holding","address":774,"type":"uint32","role":"serial"},
            {"name":"WoRole","area":"coil","address":5,"type":"bool","role":"model","access":"W"}
        ]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        let manuf = m.polls.iter().find(|p| p.start == 768).unwrap();
        assert_eq!(manuf.references.get("768").map(String::as_str), Some("362"));
        let model = m.polls.iter().find(|p| p.start == 769).unwrap();
        assert_eq!(model.roles.get("769").map(String::as_str), Some("model"));
        assert_eq!(model.enums.get("362").map(String::as_str), Some("EM-100"));
        let ser = m.polls.iter().find(|p| p.start == 774).unwrap();
        assert_eq!(ser.roles.get("774").map(String::as_str), Some("serial"));
        assert!(m.polls.iter().any(|p| p.roles.get("770").map(String::as_str) == Some("firmware")));
        let all = m.warnings.join("\n");
        assert!(all.contains("role on a write-only register): WoRole"));
    }

    #[test]
    fn identify_parsed_for_fc17_and_fc43() {
        let doc = r#"{"mbmap":2,
            "enums":{"type_codes":{"0x41":"DMG610","0x57":"DMG620"}},
            "identify":{"function":17,"fields":[
                {"name":"Type","offset":0,"type":"uint8","role":"model","enum":"type_codes"},
                {"name":"Rev","offset":1,"type":"uint8","role":"firmware"},
                {"name":"NoLen","offset":2,"type":"string"},
                {"name":"BadType","offset":3,"type":"float32"}
            ]},
            "registers":[{"name":"V","area":"holding","address":0,"type":"uint16"}]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        let id = m.identify.unwrap();
        assert_eq!(id.function, 17);
        assert_eq!(id.fields.len(), 2);
        assert_eq!(id.fields[0].name, "Type");
        assert_eq!(id.fields[0].role.as_deref(), Some("model"));
        assert_eq!(
            id.fields[0]
                .enum_table
                .as_ref()
                .unwrap()
                .get("65")
                .map(String::as_str),
            Some("DMG610")
        );
        // FC43: поля по объектам
        let doc = r#"{"mbmap":2,
            "identify":{"function":43,"fields":[
                {"name":"Vendor","object":0},
                {"name":"Product","object":1,"role":"model"},
                {"name":"NoObj","role":"serial"}
            ]},
            "registers":[{"name":"V","area":"holding","address":0,"type":"uint16"}]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        let id = m.identify.unwrap();
        assert_eq!(id.function, 43);
        assert_eq!(id.fields.len(), 2);
        assert_eq!(id.fields[1].object, Some(1));
        assert!(m.warnings.join("\n").contains("FC43 field without an object"));
        // §3.2: models и границы прошивок
        let doc = r#"{"mbmap":2,"model":"PM5100 series","models":["PM5110","PM5310"],
            "firmware_min":"1","firmware_max":"2",
            "registers":[{"name":"V","area":"holding","address":0,"type":"uint16"}]}"#;
        let m = polls_from_mbmap(doc, "c", 1).unwrap();
        assert_eq!(m.models, vec!["PM5110", "PM5310"]);
        assert_eq!((m.firmware_min.as_str(), m.firmware_max.as_str()), ("1", "2"));
    }
}
