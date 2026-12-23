//! Import of Modbus Poll files (`.mbp` tables, `.mbw` workspaces).
//!
//! UI-independent: converts parsed files into [`Connection`]s plus [`Poll`]
//! definitions (with row labels), so it can be unit-tested without Tauri.

use crate::format::Fmt;
use crate::model::{ConnKind, Connection, Poll, SerialCfg};
use mb_format::Table;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct FileReport {
    pub path: String,
    pub kind: String,
    pub ok: bool,
    pub message: String,
    pub func: u8,
    pub start: u16,
    pub qty: u16,
    pub slave: u8,
    pub rows: usize,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResult {
    pub connections: Vec<Connection>,
    pub polls: Vec<Poll>,
    pub reports: Vec<FileReport>,
    /// Named bits of word rows (mbmap bit fields and §4.10 parts). `poll` is
    /// an INDEX into `polls`, not an id: the UI renumbers polls on import.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bit_names: Vec<BitName>,
}

/// One named bit of one row of one imported poll.
#[derive(Debug, Clone, Serialize)]
pub struct BitName {
    pub poll: u32,
    pub addr: u32,
    pub bit: u8,
    pub name: String,
}

/// Expand inputs: a directory becomes its `.mbp`/`.mbw` files (sorted).
pub fn expand(paths: Vec<String>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        let pb = PathBuf::from(p.trim());
        if pb.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&pb) {
                let mut v: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|q| {
                        is_mbmap(q)
                            || matches!(
                                q.extension()
                                    .and_then(|s| s.to_str())
                                    .map(|s| s.to_ascii_lowercase())
                                    .as_deref(),
                                Some("mbp") | Some("mbw")
                            )
                    })
                    .collect();
                v.sort();
                out.extend(v);
            }
        } else if !p.trim().is_empty() {
            out.push(pb);
        }
    }
    out
}

/// An mbmap register map: `*.mbmap.json` (or `*.mbmap`).
fn is_mbmap(p: &Path) -> bool {
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    name.ends_with(".mbmap.json") || name.ends_with(".mbmap")
}

fn ext_of(p: &Path) -> String {
    p.extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

fn key_of(p: &Path) -> String {
    p.canonicalize()
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .to_lowercase()
}

fn report_from(path: &str, kind: &str, ok: bool, message: String, t: Option<&Table>) -> FileReport {
    FileReport {
        path: path.to_string(),
        kind: kind.to_string(),
        ok,
        message,
        func: t.map(|x| x.func).unwrap_or(0),
        start: t.map(|x| x.addr as u16).unwrap_or(0),
        qty: t.map(|x| x.qty as u16).unwrap_or(0),
        slave: t.map(|x| x.slave).unwrap_or(0),
        rows: t.map(|x| x.rows.len()).unwrap_or(0),
        confidence: t.map(|x| x.confidence).unwrap_or(0.0),
    }
}

/// Convert a parsed `.mbp` table into a poll definition.
pub fn table_to_poll(t: &Table, conn_id: &str, poll_id: u32) -> Poll {
    let func = match t.func {
        1 | 5 | 15 => 1,
        2 => 2,
        4 => 4,
        _ => 3,
    };
    let qty = (t.qty as u16).clamp(1, 125);
    let fmt = match mb_format::display_format(t.fmt16) {
        "int16" => Fmt::I16,
        "int32" => Fmt::I32,
        "float32" => Fmt::F32Abcd,
        _ => Fmt::U16,
    };
    let mut labels = HashMap::new();
    for r in &t.rows {
        if !r.alias.is_empty() {
            labels.insert(r.addr.to_string(), r.alias.clone());
        }
    }
    Poll {
        id: poll_id,
        name: t.name.clone(),
        conn_id: conn_id.to_string(),
        // Keep the file's slave as-is (v1.4.3 fix): 0 means "follow the
        // connection's Slave ID" in this app — rewriting 0 to 1 here made
        // every imported poll snap to unit 1 even when the user's connection
        // pointed elsewhere. The UI additionally normalizes imported polls
        // to follow the user's connection (see doImport in ui/main.js).
        slave: t.slave,
        func,
        start: t.raw_addr as u16,
        raw_start: t.raw_addr,
        qty,
        scan_ms: if t.period_ms < 20 {
            1000
        } else {
            t.period_ms as u64
        },
        fmt,
        mult: 1.0,
        div: 1.0,
        offset: 0.0,
        unit: String::new(),
        enabled: true,
        base_one: false,
        notation: "raw".into(),
        labels,
        alarms: HashMap::new(),
        source: t.path.clone(),
        row_styles: HashMap::new(),
        enums: HashMap::new(),
        sentinels: HashMap::new(),
        write_min: None,
        write_max: None,
        references: HashMap::new(),
        roles: HashMap::new(),
        bit_of: HashMap::new(),
    }
}

fn conn(id: String, name: String, host: String, port: u16, slave: u8) -> Connection {
    Connection {
        id,
        name,
        kind: ConnKind::Tcp,
        host,
        port,
        serial: SerialCfg::default(),
        timeout_ms: 1000,
        slave: if slave == 0 { 1 } else { slave },
        mbmap: None,
    }
}

/// A connection from an mbmap file: the device transport picks the framing
/// ("rtu" → RTU over the TCP port), serial defaults come from the map (§3).
fn conn_from_map(id: String, name: String, m: &crate::mbmap::MbmapPolls) -> Connection {
    Connection {
        id,
        name,
        kind: if m.protocol == "rtu" {
            ConnKind::RtuOverTcp
        } else {
            ConnKind::Tcp
        },
        host: "127.0.0.1".into(),
        port: m.port,
        serial: SerialCfg {
            port: "COM1".into(),
            baud: m.baud,
            data_bits: m.data_bits,
            parity: m.parity.clone(),
            stop_bits: m.stop_bits,
        },
        timeout_ms: 1000,
        slave: if m.unit_id == 0 { 1 } else { m.unit_id },
        // карта целиком: модели/прошивки/identify — для «Проверить карту» и
        // «Паспорт устройства» (§9)
        mbmap: Some(crate::model::MbmapMeta {
            vendor: m.vendor.clone(),
            model: m.model.clone(),
            models: m.models.clone(),
            firmware_min: m.firmware_min.clone(),
            firmware_max: m.firmware_max.clone(),
            identify: m.identify.clone(),
            description: m.description.clone(),
            notes: m.notes.clone(),
            vendor_website: m.vendor_website.clone(),
            revision: m.revision,
            revised: m.revised.clone(),
            firmware: m.firmware.clone(),
            source: m.source.clone(),
            registers: m.registers.clone(),
        }),
    }
}

/// Import `.mbw`/`.mbp` files or folders.
///
/// * each `.mbw` becomes its own connection (its host/port) with its tables;
/// * standalone `.mbp` files go to a default `127.0.0.1:502` connection;
/// * a table referenced by a workspace is not imported twice.
pub fn import_paths(paths: Vec<String>) -> ImportResult {
    let files = expand(paths);
    let mut reports = Vec::new();
    let mut polls = Vec::new();
    let mut connections = Vec::new();
    let mut bit_names = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut cid_seq = 0u32;
    let mut pid: u32 = 1000;

    // pass 1: workspaces (each owns a connection)
    for f in &files {
        if ext_of(f) != "mbw" {
            continue;
        }
        let disp = f.display().to_string();
        match mb_format::parse_mbw_file(f) {
            Ok(ws) => {
                let cid = format!("imp{}", cid_seq);
                cid_seq += 1;
                let name = f
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Импорт")
                    .to_string();
                reports.push(report_from(
                    &disp,
                    "workspace",
                    true,
                    format!("{} таблиц · {}:{}", ws.tables.len(), ws.host, ws.port),
                    None,
                ));
                connections.push(conn(cid.clone(), name, ws.host.clone(), ws.port, 1));
                for t in &ws.tables {
                    if !t.exists {
                        reports.push(report_from(
                            &t.file,
                            "table",
                            false,
                            "файл не найден".into(),
                            None,
                        ));
                        continue;
                    }
                    let tp = PathBuf::from(&t.file);
                    if !seen.insert(key_of(&tp)) {
                        reports.push(report_from(
                            &t.file,
                            "table",
                            true,
                            "пропущен (дубликат)".into(),
                            None,
                        ));
                        continue;
                    }
                    match mb_format::parse_mbp_file(&tp) {
                        Ok(tab) => {
                            reports.push(report_from(
                                &t.file,
                                "table",
                                true,
                                String::new(),
                                Some(&tab),
                            ));
                            polls.push(table_to_poll(&tab, &cid, pid));
                            pid += 1;
                        }
                        Err(e) => {
                            reports.push(report_from(&t.file, "table", false, e.to_string(), None))
                        }
                    }
                }
            }
            Err(e) => reports.push(report_from(&disp, "workspace", false, e.to_string(), None)),
        }
    }

    // pass 2: standalone .mbp (default connection, created lazily)
    let mut default_cid: Option<String> = None;
    for f in &files {
        if ext_of(f) != "mbp" {
            continue;
        }
        let disp = f.display().to_string();
        if !seen.insert(key_of(f)) {
            reports.push(report_from(
                &disp,
                "table",
                true,
                "пропущен (дубликат)".into(),
                None,
            ));
            continue;
        }
        match mb_format::parse_mbp_file(f) {
            Ok(tab) => {
                if default_cid.is_none() {
                    let cid = format!("imp{}", cid_seq);
                    cid_seq += 1;
                    connections.push(conn(
                        cid.clone(),
                        "Импорт (по умолчанию)".into(),
                        "127.0.0.1".into(),
                        502,
                        1,
                    ));
                    default_cid = Some(cid);
                }
                let cid = default_cid.clone().unwrap();
                reports.push(report_from(&disp, "table", true, String::new(), Some(&tab)));
                polls.push(table_to_poll(&tab, &cid, pid));
                pid += 1;
            }
            Err(e) => reports.push(report_from(&disp, "table", false, e.to_string(), None)),
        }
    }

    // pass 3: mbmap register maps (one connection each, with the map's unit id and port)
    for f in &files {
        if !is_mbmap(f) {
            continue;
        }
        let disp = f.display().to_string();
        let parsed = std::fs::read_to_string(f)
            .map_err(|e| e.to_string())
            .and_then(|text| {
                let cid = format!("imp{}", cid_seq);
                crate::mbmap::polls_from_mbmap(&text, &cid, pid).map(|m| (cid, m))
            });
        match parsed {
            Ok((cid, m)) => {
                cid_seq += 1;
                let name = if m.model.is_empty() {
                    f.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("mbmap")
                        .to_string()
                } else {
                    format!("{} {}", m.vendor, m.model).trim().to_string()
                };
                connections.push(conn_from_map(cid, name, &m));
                let mut report = report_from(&disp, "mbmap", true, m.warnings.join("; "), None);
                report.rows = m.polls.len();
                report.slave = m.unit_id;
                reports.push(report);
                let base = polls.len() as u32;
                let base_polls = polls.len();
                // позиция бита bool-регистра в слове: в движке enum-подписи
                // битовых строк сравниваются с битом, а не со всем словом
                for (idx, addr, bit, _) in &m.bit_names {
                    if let Some(p) = polls.get_mut(base_polls + *idx as usize) {
                        p.bit_of.entry(addr.to_string()).or_insert(*bit);
                    }
                }
                for (idx, addr, bit, bname) in &m.bit_names {
                    bit_names.push(BitName {
                        poll: base + idx,
                        addr: *addr,
                        bit: *bit,
                        name: bname.clone(),
                    });
                }
                pid += m.polls.len() as u32;
                polls.extend(m.polls);
            }
            Err(e) => reports.push(report_from(&disp, "mbmap", false, e, None)),
        }
    }

    // anything else in an explicitly-passed path
    for f in &files {
        let e = ext_of(f);
        if e != "mbp" && e != "mbw" && !is_mbmap(f) {
            reports.push(report_from(
                &f.display().to_string(),
                "?",
                false,
                "не .mbp/.mbw".into(),
                None,
            ));
        }
    }

    ImportResult {
        connections,
        polls,
        reports,
        bit_names,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_table(dir: &Path, name: &str, start: u16) {
        write_table_slave(dir, name, start, 3);
    }

    fn write_table_slave(dir: &Path, name: &str, start: u16, slave: u8) {
        let mut rows = Vec::new();
        for i in 0..4u32 {
            rows.push(mb_format::Row {
                addr: i,
                alias: format!("Тег{i}"),
            });
        }
        let table = Table {
            path: String::new(),
            name: name.into(),
            magic: 7000,
            func: 3,
            addr: start as u32,
            raw_addr: start as u32,
            qty: 4,
            period_ms: 1000,
            slave,
            fmt16: 1,
            notation: "dec".into(),
            ip: String::new(),
            rows,
            confidence: 1.0,
            notes: String::new(),
        };
        std::fs::write(
            dir.join(format!("{name}.mbp")),
            mb_format::write_mbp(&table),
        )
        .unwrap();
    }

    #[test]
    fn import_folder_produces_polls_and_labels() {
        let dir = std::env::temp_dir().join(format!("mbscada_imp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_table(&dir, "t1", 0);

        let res = import_paths(vec![dir.display().to_string()]);
        assert_eq!(res.polls.len(), 1);
        assert_eq!(res.connections.len(), 1);
        assert!(res.reports.iter().any(|r| r.ok));

        let p = &res.polls[0];
        assert_eq!((p.func, p.start, p.qty), (3, 0, 4));
        assert_eq!(p.name, "t1");
        assert_eq!(p.labels.get("0").map(String::as_str), Some("Тег0"));
        assert_eq!(p.conn_id, res.connections[0].id);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn workspaces_get_own_connection_and_tables_arent_duplicated() {
        // Simulate a folder where a table is both standalone and referenced by
        // a workspace: it must be imported once, and the workspace connection
        // must own its host/port.
        let dir = std::env::temp_dir().join(format!("mbscada_imp2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_table(&dir, "shared", 10);
        write_table(&dir, "only", 200);

        // Build a .mbw referencing shared.mbp using our writer.
        let ws = mb_format::Workspace {
            path: String::new(),
            host: "10.9.8.7".into(),
            port: 502,
            tables: vec![mb_format::TabRef {
                name: "shared.mbp".into(),
                file: dir.join("shared.mbp").display().to_string(),
                exists: true,
            }],
            notes: String::new(),
        };
        std::fs::write(dir.join("plant.mbw"), mb_format::write_mbw(&ws)).unwrap();

        let res = import_paths(vec![dir.display().to_string()]);
        // two connections: the workspace (plant) and the default for `only`
        assert_eq!(res.connections.len(), 2);
        assert!(res.connections.iter().any(|c| c.host == "10.9.8.7"));
        // two polls: shared (once, via workspace) + only
        assert_eq!(res.polls.len(), 2, "shared must not be imported twice");
        let shared = res.polls.iter().find(|p| p.name == "shared").unwrap();
        let wsconn = res
            .connections
            .iter()
            .find(|c| c.host == "10.9.8.7")
            .unwrap();
        assert_eq!(
            shared.conn_id, wsconn.id,
            "workspace table uses workspace conn"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_preserves_file_slave_address() {
        // v1.4.3 regression: import used to force slave 0 -> 1 at the poll
        // conversion layer. The file's device address must reach the poll
        // verbatim. (The .mbp container itself stores 1..=247 — 0 is a UI-level
        // "follow the connection" concept, normalized by the app's doImport.)
        let dir = std::env::temp_dir().join(format!("mbscada_imp3_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_table_slave(&dir, "unit3", 10, 3);
        write_table_slave(&dir, "unit1", 20, 1);

        let res = import_paths(vec![dir.display().to_string()]);
        assert_eq!(res.polls.len(), 2);
        let unit3 = res.polls.iter().find(|p| p.name == "unit3").unwrap();
        let unit1 = res.polls.iter().find(|p| p.name == "unit1").unwrap();
        assert_eq!(unit3.slave, 3, "file slave must not be rewritten");
        assert_eq!(unit1.slave, 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_folder_reads_mbmap_files_next_to_modbus_poll_files() {
        let dir = std::env::temp_dir().join(format!("mbscada_imp4_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_table(&dir, "t1", 0);
        std::fs::write(
            dir.join("dev.mbmap.json"),
            r#"{"mbmap":2,"vendor":"Acme","model":"T-100","unit_id":5,
                "registers":[{"name":"Temp","area":"holding","address":0,"type":"int16"},
                             {"name":"Tag","area":"holding","address":9,"type":"string"}]}"#,
        )
        .unwrap();
        std::fs::write(dir.join("old.mbmap.json"), r#"{"mbmap":1,"registers":[]}"#).unwrap();

        let res = import_paths(vec![dir.display().to_string()]);
        let map_poll = res
            .polls
            .iter()
            .find(|p| p.name.starts_with("T-100"))
            .unwrap();
        assert_eq!(
            (map_poll.func, map_poll.start, map_poll.qty, map_poll.slave),
            (3, 0, 1, 5)
        );
        assert!(res.polls.iter().any(|p| p.name == "t1"));
        let conn = res
            .connections
            .iter()
            .find(|c| c.id == map_poll.conn_id)
            .unwrap();
        assert_eq!((conn.name.as_str(), conn.slave), ("Acme T-100", 5));
        let ok = res
            .reports
            .iter()
            .find(|r| r.kind == "mbmap" && r.ok)
            .unwrap();
        assert!(
            ok.message.contains("Tag"),
            "the string without length is reported"
        );
        assert!(
            res.reports.iter().any(|r| r.kind == "mbmap" && !r.ok),
            "version 1 refused"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_mbmap_carries_named_bits_and_serial_defaults() {
        let dir = std::env::temp_dir().join(format!("mbscada_imp5_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("dev.mbmap.json"),
            r#"{"mbmap":2,"vendor":"Acme","model":"T-9","protocol":"rtu","baudrate":19200,
                "stopbits":2,"unit_id":5,"port":1502,
                "registers":[{"name":"Relay","area":"holding","address":100,"type":"bool","bit":3}]}"#,
        )
        .unwrap();

        let res = import_paths(vec![dir.join("dev.mbmap.json").display().to_string()]);
        assert_eq!(res.polls.len(), 1);
        assert_eq!(res.bit_names.len(), 1);
        let bn = &res.bit_names[0];
        assert_eq!((bn.poll, bn.addr, bn.bit, bn.name.as_str()), (0, 100, 3, "Relay"));
        let conn = res
            .connections
            .iter()
            .find(|c| c.id == res.polls[0].conn_id)
            .unwrap();
        assert!(matches!(conn.kind, ConnKind::RtuOverTcp), "rtu-карта → RTU/TCP");
        assert_eq!(
            (conn.serial.baud, conn.serial.parity.as_str(), conn.serial.stop_bits),
            (19200, "E", 2)
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_path_reports_error_and_no_connection() {
        let res = import_paths(vec!["Z:\\nope\\nope.mbp".into()]);
        assert!(res.polls.is_empty());
        assert!(res.connections.is_empty());
        assert!(res.reports.iter().all(|r| !r.ok));
    }
}
