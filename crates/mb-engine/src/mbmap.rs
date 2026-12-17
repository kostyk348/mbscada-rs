//! Import of mbmap v2 register maps (<https://github.com/nobrega8/mbmap-library>).
//!
//! UI-independent: turns the registers of an `.mbmap.json` file into [`Poll`]
//! definitions. A poll has one display format, so consecutive registers of the
//! same area, slave, format, scale, offset and unit share a poll; a register
//! this engine cannot show correctly is left out and named in the warnings.

use crate::format::Fmt;
use crate::model::Poll;
use serde_json::Value;
use std::collections::HashMap;

/// Most registers one poll asks for (Modbus limit for FC3/FC4).
const MAX_REGS: u32 = 125;
/// Most bits one poll asks for (Modbus limit for FC1/FC2).
const MAX_BITS: u32 = 2000;

/// What an mbmap file turned into.
#[derive(Debug, Clone)]
pub struct MbmapPolls {
    pub vendor: String,
    pub model: String,
    pub unit_id: u8,
    pub port: u16,
    pub polls: Vec<Poll>,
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
    group: String,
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
/// reason it cannot be shown.
fn format_of(type_name: &str, little_bytes: bool, little_words: bool) -> Result<Fmt, &'static str> {
    match (type_name, little_bytes, little_words) {
        ("uint16", false, _) => Ok(Fmt::U16),
        ("uint16", true, _) => Ok(Fmt::U16Swapped),
        ("int16", false, _) => Ok(Fmt::I16),
        ("int16", true, _) => Err("int16 with little byte order"),
        ("float32", false, false) => Ok(Fmt::F32Abcd),
        ("float32", false, true) => Ok(Fmt::F32Cdab),
        ("float32", true, false) => Ok(Fmt::F32Badc),
        ("float32", true, true) => Ok(Fmt::F32Dcba),
        ("uint32", false, false) => Ok(Fmt::U32),
        ("int32", false, false) => Ok(Fmt::I32),
        ("uint32" | "int32", _, _) => Err("32-bit integer with little byte or word order"),
        ("uint64", false, false) => Ok(Fmt::U64),
        ("int64", false, false) => Ok(Fmt::I64),
        ("float64", false, false) => Ok(Fmt::F64),
        ("uint64" | "int64" | "float64", _, _) => {
            Err("64-bit value with little byte or word order")
        }
        ("string", _, _) => Ok(Fmt::Ascii16),
        _ => Err("unknown type"),
    }
}

fn words_of(fmt: Fmt, string_len: u32) -> u32 {
    if fmt == Fmt::Ascii16 {
        string_len
    } else {
        fmt.regs_per_value() as u32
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

    let mut warnings = Vec::new();
    let mut skipped: HashMap<&'static str, Vec<String>> = HashMap::new();
    let mut items: Vec<Item> = Vec::new();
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
        if r.get("bit").is_some() || r.get("bits").is_some() || r.get("parts").is_some() {
            skip("bit field or parts");
            continue;
        }
        if r.get("scale_factor").is_some() {
            skip("scaled by another register (scale_factor)");
            continue;
        }
        let type_name = r.get("type").and_then(Value::as_str).unwrap_or("uint16");
        let (fmt, qty) = if func <= 2 {
            if type_name != "bool" {
                skip("non-bool type in a coil or discrete area");
                continue;
            }
            (Fmt::U16, 1)
        } else {
            let string_len = r.get("length").and_then(Value::as_u64).unwrap_or(0) as u32;
            if type_name == "string" && !(1..=MAX_REGS).contains(&string_len) {
                skip("string without a usable length");
                continue;
            }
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
            label: name,
        });
    }

    // Registers in address order within each area; same-shaped neighbours share a poll.
    items.sort_by_key(|i| (i.func, i.addr));
    let model = text_of("model");
    let title = if model.is_empty() {
        "mbmap".to_string()
    } else {
        model.clone()
    };
    let mut polls: Vec<Poll> = Vec::new();
    let mut open: Option<(usize, u32)> = None; // (index in polls, next address)
    let mut keys: Vec<(u8, Fmt, u64, u64, String, String)> = Vec::new();
    for it in &items {
        let key = (
            it.func,
            it.fmt,
            it.mult.to_bits(),
            it.offset.to_bits(),
            it.unit.clone(),
            it.group.clone(),
        );
        let limit = if it.func <= 2 { MAX_BITS } else { MAX_REGS };
        let joins = match open {
            Some((idx, next)) => {
                keys[idx] == key
                    && next == it.addr
                    && (it.addr + it.qty) - polls[idx].start as u32 <= limit
            }
            None => false,
        };
        if joins {
            let (idx, _) = open.unwrap();
            polls[idx].qty += it.qty as u16;
            polls[idx]
                .labels
                .insert(it.addr.to_string(), it.label.clone());
            open = Some((idx, it.addr + it.qty));
            continue;
        }
        let id = first_poll_id + polls.len() as u32;
        let mut labels = HashMap::new();
        labels.insert(it.addr.to_string(), it.label.clone());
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
        });
        keys.push(key);
        open = Some((polls.len() - 1, it.addr + it.qty));
    }

    let mut why: Vec<_> = skipped.into_iter().collect();
    why.sort_by_key(|(k, _)| *k);
    for (reason, names) in why {
        warnings.push(format!("не импортировано ({reason}): {}", names.join(", ")));
    }
    if file_lb || file_lw {
        warnings.push("в файле порядок байт/слов не big/big: проверьте формат строк".into());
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
        polls,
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
        // by area: coil, holding string, input i16 pair (merged), input f32
        assert_eq!(m.polls.len(), 4);
        let coil = &m.polls[0];
        assert_eq!(
            (coil.func, coil.start, coil.qty, coil.base_one),
            (1, 0, 1, true)
        );
        let pair = &m.polls[2];
        assert_eq!(
            (pair.func, pair.start, pair.qty, pair.fmt),
            (4, 0, 2, Fmt::I16)
        );
        assert_eq!(
            (pair.mult, pair.unit.as_str(), pair.slave, pair.id),
            (0.1, "C", 7, 102)
        );
        assert_eq!(pair.labels.get("0").map(String::as_str), Some("Temp"));
        assert_eq!(pair.labels.get("1").map(String::as_str), Some("Hum"));
        let flt = &m.polls[3];
        assert_eq!((flt.start, flt.qty, flt.fmt), (2, 2, Fmt::F32Abcd));
        let ser = &m.polls[1];
        assert_eq!(
            (ser.func, ser.start, ser.qty, ser.fmt),
            (3, 10, 4, Fmt::Ascii16)
        );
        assert!(m.polls.iter().all(|p| p.conn_id == "c1"));
    }

    #[test]
    fn what_cannot_be_shown_is_reported() {
        let m = polls_from_mbmap(MAP, "c1", 1).unwrap();
        let all = m.warnings.join("\n");
        assert!(all.contains("bit field or parts): Mode"));
        assert!(all.contains("(64-bit value with little byte or word order): Big"));
        assert!(all.contains("(address outside 0-65535): Far"));
        assert!(all.contains("(scaled by another register (scale_factor)): Linked"));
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
    }

    #[test]
    fn other_versions_and_other_json_are_refused() {
        assert!(polls_from_mbmap(r#"{"mbmap":1,"registers":[]}"#, "c", 1).is_err());
        assert!(polls_from_mbmap(r#"{"points":[]}"#, "c", 1).is_err());
        assert!(polls_from_mbmap(r#"{"mbmap":2}"#, "c", 1).is_err());
        assert!(polls_from_mbmap("not json", "c", 1).is_err());
    }
}
