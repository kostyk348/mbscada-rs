//! Evidence pack for AI agents and AssetOpsBench-style triage.
//!
//! Turns one engine [`Snapshot`] into a flat, read-only JSON document:
//! per-device state (`ok` / `degraded` / `silent` / `exception` / `off`),
//! per-row values with `quality` and `last_good_ts`, the active alarms,
//! the frame exchange log with an explicit `exception` flag, and the raw
//! connection/poll counters. The same shape is served by the `mb-mcp`
//! stdio MCP server (`modbus_devices` and friends).
//!
//! The classification is a *heuristic over protocol evidence*, not a
//! diagnosis: it tells an agent what the wire saw (timeouts vs exception
//! responses vs never-polled) and it deliberately never writes anything.
//!
//! ```
//! # use mb_engine::{Snapshot, evidence};
//! let snap = Snapshot::empty();
//! let pack = evidence::evidence_from_snapshot(&snap, Some("demo"));
//! assert_eq!(pack.schema, evidence::EVIDENCE_SCHEMA);
//! ```

use crate::engine::{CommEntry, ConnStats, PollStats, Snapshot};
use serde::Serialize;

/// Schema id carried by every evidence pack.
pub const EVIDENCE_SCHEMA: &str = "mbscada.evidence/v1";

/// Per-device counters: the connection's wire counters plus the summed
/// success/failure counters of the polls that belong to this unit.
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct EvidenceCounters {
    /// Successful poll responses for this (connection, unit) group.
    pub ok: u64,
    /// Failed poll attempts for this group (timeouts + protocol errors).
    pub err: u64,
    /// Connection timeouts since the engine started (connection-wide).
    pub timeouts: u64,
    /// Connection protocol/IO errors (non-timeout, connection-wide).
    pub errors: u64,
    /// Fast retries that saved an exchange without reconnecting (connection-wide).
    pub retries: u64,
    /// Successful transport re-opens after the first one (connection-wide).
    pub reconnects: u64,
    pub tx: u64,
    pub rx: u64,
    pub online: bool,
    pub last_ms: f64,
    pub avg_ms: f64,
}

/// One device = one frequency of (connection, slave/unit id).
#[derive(Debug, Clone, Serialize)]
pub struct EvidenceDevice {
    pub conn_id: String,
    pub conn_name: String,
    pub unit: u8,
    /// `ok` | `degraded` | `silent` | `exception` | `off` | `unknown`.
    pub state: String,
    /// Row quality summary: `good` | `bad` | `mixed` | `off`.
    pub quality: String,
    /// Epoch ms of the last successful exchange of this device (0 = never).
    pub last_ok_ts: u128,
    /// Alias of `last_ok_ts` (the wording used by the triage scenarios).
    pub last_good_ts: u128,
    /// `snapshot.ts_ms - last_ok_ts` (saturating).
    pub age_ms: u128,
    /// True when `last_ok_ts` is older than the staleness window.
    pub stale: bool,
    pub polls: Vec<u32>,
    pub rows_total: usize,
    pub rows_good: usize,
    pub rows_bad: usize,
    pub rows_off: usize,
    pub counters: EvidenceCounters,
    pub last_error: String,
    /// Machine-readable reason tags, e.g. `timeouts=3`, `last_good_age_ms=5200`,
    /// `exception=Modbus exception: illegal data address (2)`.
    pub evidence: Vec<String>,
}

/// One register row in the evidence pack.
#[derive(Debug, Clone, Serialize)]
pub struct EvidenceRow {
    pub conn_id: String,
    pub conn_name: String,
    pub poll_id: u32,
    pub poll_name: String,
    /// Slave/unit id of the poll.
    pub unit: u8,
    pub func: u8,
    pub addr: u16,
    pub disp_addr: String,
    pub name: String,
    pub value: f64,
    pub display: String,
    /// Engineering unit string (`°C`, `bar`, …); `unit` above is the slave id.
    pub unit_label: String,
    /// `good` | `bad` | `off`.
    pub quality: String,
    pub alarm_level: String,
    pub alarms: Vec<EvidenceAlarmHit>,
    /// Epoch ms of the poll's last success (0 = never).
    pub ts_ms: u128,
    pub last_good_ts: u128,
    pub age_ms: u128,
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvidenceAlarmHit {
    pub level: String,
    pub msg: String,
}

/// One active alarm (from a row's alarm levels/hits).
#[derive(Debug, Clone, Serialize)]
pub struct EvidenceAlarm {
    pub conn_id: String,
    pub conn_name: String,
    pub poll_id: u32,
    pub poll_name: String,
    pub unit: u8,
    pub addr: u16,
    pub name: String,
    pub level: String,
    pub message: String,
    pub value: f64,
    pub display: String,
    pub ts_ms: u128,
}

/// One frame exchange log entry.
#[derive(Debug, Clone, Serialize)]
pub struct EvidenceExchange {
    pub seq: u64,
    pub ts_ms: u64,
    pub time: String,
    pub conn: String,
    pub dir: String,
    pub unit: Option<u8>,
    pub func: Option<u8>,
    pub ok: bool,
    /// True when `ok == false` and the error text is a Modbus exception
    /// response (illegal function/data/value, slave device failure, gateway).
    pub exception: bool,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvidenceConnStat {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub describe: String,
    pub stats: ConnStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvidencePollStat {
    pub id: u32,
    pub name: String,
    pub conn_id: String,
    pub unit: u8,
    pub func: u8,
    pub start: u16,
    pub qty: u16,
    pub scan_ms: u64,
    pub stats: PollStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvidenceStats {
    pub ts_ms: u128,
    pub running: bool,
    pub connections: Vec<EvidenceConnStat>,
    pub polls: Vec<EvidencePollStat>,
}

/// The whole read-only evidence document.
#[derive(Debug, Clone, Serialize)]
pub struct EvidencePack {
    pub schema: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    pub generated_at_ms: u128,
    pub running: bool,
    pub devices: Vec<EvidenceDevice>,
    pub rows: Vec<EvidenceRow>,
    pub alarms: Vec<EvidenceAlarm>,
    pub exchange: Vec<EvidenceExchange>,
    pub stats: EvidenceStats,
}

/// True when an error/log text is a Modbus exception response rather than a
/// timeout or transport error. Loose on purpose: the engine formats protocol
/// errors via `ProtoError::Display` and localized transports may say
/// `исключение`.
pub fn is_exception_text(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    let has_exc = t.contains("exception")
        || t.contains("исключ")
        || t.contains("illegal data")
        || t.contains("illegal function")
        || t.contains("illegal value")
        || t.contains("slave device")
        || t.contains("gateway");
    has_exc
}

/// Real alarm levels only — `ok` / `none` / empty are not alarms.
pub fn is_alarm_level(level: &str) -> bool {
    matches!(level, "hihi" | "hi" | "lo" | "lolo")
}

fn is_timeout_text(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    t.contains("timeout") || t.contains("timed out") || t.contains("таймаут") || t.contains("нет ответа")
}

fn promote_exchange(entry: &CommEntry) -> EvidenceExchange {
    let exception = !entry.ok && is_exception_text(&entry.text);
    EvidenceExchange {
        seq: entry.seq,
        ts_ms: entry.ts_ms,
        time: entry.time.clone(),
        conn: entry.conn.clone(),
        dir: entry.dir.clone(),
        unit: entry.unit,
        func: entry.func,
        ok: entry.ok,
        exception,
        text: entry.text.clone(),
    }
}

/// Build the evidence pack from a snapshot.
///
/// `scenario` is an optional free-form label (e.g. `"chiller-stale"`) carried
/// through to agents; the engine never interprets it.
pub fn evidence_from_snapshot(snap: &Snapshot, scenario: Option<&str>) -> EvidencePack {
    let conns: Vec<&crate::engine::ConnView> = snap.connections.iter().collect();
    let conn_by_id = |id: &str| conns.iter().find(|c| c.id == id).copied();

    // Group polls by (conn_id, slave unit) — one device per group.
    let mut groups: Vec<(String, u8)> = Vec::new();
    for p in &snap.polls {
        let key = (p.conn_id.clone(), p.slave);
        if !groups.contains(&key) {
            groups.push(key);
        }
    }

    let exchange: Vec<EvidenceExchange> = snap.log.iter().map(promote_exchange).collect();
    // The engine stores the log newest-first (the UI shows log[0] as the top).
    // Verify: we scan from the front for the newest failed exchange per unit.
    // The engine logs the connection *name* into `CommEntry::conn`, while the
    // device groups are keyed by connection id — match either.
    let newest_fail_for = |conn_id: &str, conn_name: &str, unit: u8| -> Option<&EvidenceExchange> {
        exchange.iter().find(|e| {
            !e.ok
                && (e.conn == conn_id || e.conn == conn_name)
                && (e.unit == Some(unit) || e.unit.is_none())
        })
    };

    let mut devices: Vec<EvidenceDevice> = Vec::new();
    let mut rows_out: Vec<EvidenceRow> = Vec::new();
    let mut alarms_out: Vec<EvidenceAlarm> = Vec::new();

    for (conn_id, unit) in &groups {
        let polls: Vec<&crate::engine::PollView> = snap
            .polls
            .iter()
            .filter(|p| &p.conn_id == conn_id && p.slave == *unit)
            .collect();
        let conn = conn_by_id(conn_id);
        let conn_name = conn
            .map(|c| c.name.clone())
            .unwrap_or_else(|| conn_id.clone());
        let cs: ConnStats = conn.map(|c| c.stats.clone()).unwrap_or_default();

        // Staleness window: 4 scan periods of the slowest poll, at least 3 s.
        let mut threshold_ms: u128 = 3000;
        for p in &polls {
            threshold_ms = threshold_ms.max(p.scan_ms as u128 * 4);
        }

        let mut ok = 0u64;
        let mut err = 0u64;
        let mut last_ok_ts: u128 = 0;
        let mut rows_total = 0usize;
        let mut rows_good = 0usize;
        let mut rows_bad = 0usize;
        let mut rows_off = 0usize;
        let mut poll_ids: Vec<u32> = Vec::new();

        for p in &polls {
            poll_ids.push(p.id);
            ok += p.stats.ok;
            err += p.stats.err;
            last_ok_ts = last_ok_ts.max(p.stats.last_ok_ts);
            for r in &p.rows {
                rows_total += 1;
                match r.quality.as_str() {
                    "good" => rows_good += 1,
                    "bad" => rows_bad += 1,
                    _ => rows_off += 1,
                }
                let age_ms = snap.ts_ms.saturating_sub(p.stats.last_ok_ts);
                let stale = p.stats.last_ok_ts == 0 || age_ms > threshold_ms;
                let hits: Vec<EvidenceAlarmHit> = r
                    .alarms
                    .iter()
                    .map(|h| EvidenceAlarmHit {
                        level: h.level.clone(),
                        msg: h.msg.clone(),
                    })
                    .collect();
                if !hits.is_empty() {
                    for h in &hits {
                        alarms_out.push(EvidenceAlarm {
                            conn_id: conn_id.clone(),
                            conn_name: conn_name.clone(),
                            poll_id: p.id,
                            poll_name: p.name.clone(),
                            unit: *unit,
                            addr: r.addr,
                            name: r.name.clone(),
                            level: h.level.clone(),
                            message: h.msg.clone(),
                            value: r.value,
                            display: r.display.clone(),
                            ts_ms: p.stats.last_ok_ts,
                        });
                    }
                } else if is_alarm_level(&r.alarm_level) {
                    alarms_out.push(EvidenceAlarm {
                        conn_id: conn_id.clone(),
                        conn_name: conn_name.clone(),
                        poll_id: p.id,
                        poll_name: p.name.clone(),
                        unit: *unit,
                        addr: r.addr,
                        name: r.name.clone(),
                        level: r.alarm_level.clone(),
                        message: r.alarm_msg.clone(),
                        value: r.value,
                        display: r.display.clone(),
                        ts_ms: p.stats.last_ok_ts,
                    });
                }
                rows_out.push(EvidenceRow {
                    conn_id: conn_id.clone(),
                    conn_name: conn_name.clone(),
                    poll_id: p.id,
                    poll_name: p.name.clone(),
                    unit: *unit,
                    func: p.func,
                    addr: r.addr,
                    disp_addr: r.disp_addr.clone(),
                    name: r.name.clone(),
                    value: r.value,
                    display: r.display.clone(),
                    unit_label: r.unit.clone(),
                    quality: r.quality.clone(),
                    alarm_level: r.alarm_level.clone(),
                    alarms: hits,
                    ts_ms: p.stats.last_ok_ts,
                    last_good_ts: p.stats.last_ok_ts,
                    age_ms,
                    stale,
                });
            }
        }

        let age_ms = snap.ts_ms.saturating_sub(last_ok_ts);
        let stale = last_ok_ts == 0 || age_ms > threshold_ms;

        let newest_fail = newest_fail_for(conn_id, &conn_name, *unit);
        let fail_newer_than_ok = newest_fail
            .map(|e| e.ts_ms as u128 > last_ok_ts)
            .unwrap_or(false);
        // The connection-wide last_error belongs to whichever unit broke the
        // connection — only blame this unit when it has its own failure or
        // when the connection error happened after this unit's last success.
        let fail_text = match newest_fail {
            Some(e) => e.text.clone(),
            None if fail_newer_than_ok || err > 0 || last_ok_ts == 0 => cs.last_error.clone(),
            None => String::new(),
        };
        let failing_now = fail_newer_than_ok
            || (err > 0 && last_ok_ts == 0)
            || (err > 0 && stale);

        let exception_now = failing_now && is_exception_text(&fail_text);
        let timeout_now = failing_now
            && (is_timeout_text(&fail_text) || cs.timeouts > 0 || stale);
        let state = if last_ok_ts == 0 && ok == 0 && err == 0 {
            "off"
        } else if exception_now {
            "exception"
        } else if failing_now && timeout_now {
            "silent"
        } else if failing_now || err > 0 || rows_bad > 0 {
            "degraded"
        } else if stale {
            "silent"
        } else if ok > 0 {
            "ok"
        } else {
            "unknown"
        };

        let quality = if rows_total == 0 {
            "off"
        } else if rows_bad > 0 && rows_good == 0 {
            "bad"
        } else if rows_bad > 0 {
            "mixed"
        } else if rows_good > 0 {
            "good"
        } else {
            "off"
        };

        let mut evidence: Vec<String> = Vec::new();
        evidence.push(format!("last_good_age_ms={age_ms}"));
        evidence.push(format!("threshold_ms={threshold_ms}"));
        if cs.timeouts > 0 {
            evidence.push(format!("timeouts={}", cs.timeouts));
        }
        if err > 0 {
            evidence.push(format!("poll_err={err}"));
        }
        if cs.retries > 0 {
            evidence.push(format!("retries={}", cs.retries));
        }
        if cs.reconnects > 0 {
            evidence.push(format!("reconnects={}", cs.reconnects));
        }
        if !fail_text.is_empty() {
            let tag = if exception_now { "exception" } else { "last_error" };
            evidence.push(format!("{tag}={fail_text}"));
        }
        if rows_bad > 0 {
            evidence.push(format!("rows_bad={rows_bad}/{rows_total}"));
        }
        if stale && last_ok_ts > 0 {
            evidence.push("stale=true".to_string());
        }

        devices.push(EvidenceDevice {
            conn_id: conn_id.clone(),
            conn_name,
            unit: *unit,
            state: state.to_string(),
            quality: quality.to_string(),
            last_ok_ts,
            last_good_ts: last_ok_ts,
            age_ms,
            stale,
            polls: poll_ids,
            rows_total,
            rows_good,
            rows_bad,
            rows_off,
            counters: EvidenceCounters {
                ok,
                err,
                timeouts: cs.timeouts,
                errors: cs.errors,
                retries: cs.retries,
                reconnects: cs.reconnects,
                tx: cs.tx,
                rx: cs.rx,
                online: cs.online,
                last_ms: cs.last_ms,
                avg_ms: cs.avg_ms,
            },
            last_error: fail_text,
            evidence,
        });
    }

    // Keep the logical order: connection order, then unit.
    devices.sort_by(|a, b| {
        let ai = snap
            .connections
            .iter()
            .position(|c| c.id == a.conn_id)
            .unwrap_or(usize::MAX);
        let bi = snap
            .connections
            .iter()
            .position(|c| c.id == b.conn_id)
            .unwrap_or(usize::MAX);
        ai.cmp(&bi).then(a.unit.cmp(&b.unit))
    });

    let stats = EvidenceStats {
        ts_ms: snap.ts_ms,
        running: snap.running,
        connections: snap
            .connections
            .iter()
            .map(|c| EvidenceConnStat {
                id: c.id.clone(),
                name: c.name.clone(),
                kind: c.kind.clone(),
                describe: c.describe.clone(),
                stats: c.stats.clone(),
            })
            .collect(),
        polls: snap
            .polls
            .iter()
            .map(|p| EvidencePollStat {
                id: p.id,
                name: p.name.clone(),
                conn_id: p.conn_id.clone(),
                unit: p.slave,
                func: p.func,
                start: p.start,
                qty: p.qty,
                scan_ms: p.scan_ms,
                stats: p.stats.clone(),
            })
            .collect(),
    };

    EvidencePack {
        schema: EVIDENCE_SCHEMA.to_string(),
        scenario: scenario.map(str::to_string),
        generated_at_ms: snap.ts_ms,
        running: snap.running,
        devices,
        rows: rows_out,
        alarms: alarms_out,
        exchange,
        stats,
    }
}

/// Serialize the pack to compact JSON.
pub fn to_json(pack: &EvidencePack) -> String {
    serde_json::to_string(pack).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ConnStats, ConnView, PollStats, PollView, RowView, Snapshot};
    use crate::format::Fmt;
    use crate::model::AlarmHit;

    fn row(addr: u16, value: f64, quality: &str) -> RowView {
        RowView {
            addr,
            disp_addr: format!("{}", 40001 + addr),
            name: format!("reg{addr}"),
            raw: value as u16,
            value,
            scaled: value,
            tag: None,
            regs: vec![value as u16],
            display: format!("{value}"),
            unit: "°C".into(),
            quality: quality.into(),
            alarm_level: String::new(),
            alarm_msg: String::new(),
            alarms: Vec::new(),
            fg: None,
            bg: None,
            blink: false,
        }
    }

    fn poll(id: u32, unit: u8, ok: u64, err: u64, last_ok_ts: u128, rows: Vec<RowView>) -> PollView {
        PollView {
            id,
            name: format!("Poll {id}"),
            conn_id: "c1".into(),
            func: 3,
            slave: unit,
            start: 0,
            qty: rows.len() as u16,
            scan_ms: 50,
            fmt: Fmt::U16,
            enabled: true,
            last_poll_ms: 1.0,
            stats: PollStats {
                ok,
                err,
                last_ok_ts,
            },
            rows,
        }
    }

    fn entry(seq: u64, ts_ms: u64, unit: u8, ok: bool, text: &str) -> CommEntry {
        CommEntry {
            time: "12:00:00".into(),
            conn: "c1".into(),
            dir: if ok { "RX".into() } else { "ERR".into() },
            text: text.into(),
            ok,
            func: Some(3),
            unit: Some(unit),
            ts_ms,
            seq,
        }
    }

    fn snap_with(conns: Vec<ConnView>, polls: Vec<PollView>, log: Vec<CommEntry>, ts_ms: u128) -> Snapshot {
        Snapshot {
            running: true,
            connections: conns,
            polls,
            computed: vec![],
            log,
            ts_ms,
        }
    }

    fn conn(id: &str, online: bool, timeouts: u64, errors: u64, last_error: &str, last_ok_ts: u128) -> ConnView {
        ConnView {
            id: id.into(),
            name: id.into(),
            kind: "tcp".into(),
            describe: "127.0.0.1:502".into(),
            stats: ConnStats {
                tx: 10,
                rx: 10,
                errors,
                timeouts,
                last_ms: 2.0,
                avg_ms: 3.0,
                online,
                last_error: last_error.into(),
                reconnects: 0,
                last_ok_ts,
                retries: 0,
            },
        }
    }

    #[test]
    fn schema_and_empty_snapshot() {
        let snap = Snapshot::empty();
        let pack = evidence_from_snapshot(&snap, Some("demo"));
        assert_eq!(pack.schema, EVIDENCE_SCHEMA);
        assert_eq!(pack.scenario.as_deref(), Some("demo"));
        assert!(pack.devices.is_empty());
        let json = to_json(&pack);
        assert!(json.contains("\"schema\":\"mbscada.evidence/v1\""));
        assert!(json.contains("\"scenario\":\"demo\""));
    }

    #[test]
    fn ok_device_gets_ok_state_and_good_quality() {
        let ts = 1_000_000u128;
        let snap = snap_with(
            vec![conn("c1", true, 0, 0, "", ts)],
            vec![poll(1, 6, 10, 0, ts, vec![row(0, 7.5, "good"), row(1, 8.0, "good")])],
            vec![entry(1, ts as u64, 6, true, "64.5 · 12 значений, 2.0 мс")],
            ts,
        );
        let pack = evidence_from_snapshot(&snap, None);
        assert_eq!(pack.devices.len(), 1);
        let d = &pack.devices[0];
        assert_eq!(d.unit, 6);
        assert_eq!(d.state, "ok");
        assert_eq!(d.quality, "good");
        assert_eq!(d.last_good_ts, ts);
        assert!(!d.stale);
        assert_eq!(d.counters.ok, 10);
        assert_eq!(pack.rows.len(), 2);
        assert_eq!(pack.rows[0].unit, 6);
        assert_eq!(pack.rows[0].unit_label, "°C");
        assert_eq!(pack.rows[0].last_good_ts, ts);
    }

    #[test]
    fn silent_device_gets_silent_state_from_timeouts() {
        let ts = 100_000u128;
        // unit 7 never answered; unit 6 keeps answering.
        let snap = snap_with(
            vec![conn("c1", false, 3, 0, "io error: timed out", 100_000)],
            vec![
                poll(1, 6, 12, 0, ts, vec![row(0, 7.5, "good")]),
                poll(2, 7, 0, 3, 0, vec![row(0, 0.0, "off")]),
            ],
            vec![
                entry(3, 99_000, 7, false, "Poll 2: timed out waiting for response"),
                entry(2, 98_500, 6, true, "Poll 1: 2 значения"),
            ],
            ts,
        );
        let pack = evidence_from_snapshot(&snap, None);
        let d6 = pack.devices.iter().find(|d| d.unit == 6).unwrap();
        let d7 = pack.devices.iter().find(|d| d.unit == 7).unwrap();
        assert_eq!(d6.state, "ok");
        assert_eq!(d7.state, "silent");
        assert_eq!(d7.last_good_ts, 0);
        assert_eq!(d7.counters.err, 3);
        assert!(d7.evidence.iter().any(|e| e.contains("timeouts=3")));
        assert!(d7.evidence.iter().any(|e| e.contains("last_error=")));
        // Never-read rows keep quality "off" and no alarms
        assert_eq!(d7.quality, "off");
    }

    #[test]
    fn exception_device_gets_exception_state_and_exchange_flag() {
        let ts = 500_000u128;
        let snap = snap_with(
            vec![conn("c1", true, 0, 2, "Modbus exception: illegal data address (2)", ts)],
            vec![poll(1, 7, 1, 2, ts - 10_000, vec![row(0, 0.0, "bad")])],
            vec![
                entry(5, (ts - 5_000) as u64, 7, false, "Poll 1: Modbus exception: illegal data address (2)"),
                entry(4, (ts - 9_000) as u64, 7, true, "Poll 1: 4 значения"),
            ],
            ts,
        );
        let pack = evidence_from_snapshot(&snap, None);
        let d = &pack.devices[0];
        assert_eq!(d.state, "exception");
        assert_eq!(d.quality, "bad");
        assert!(d.evidence.iter().any(|e| e.starts_with("exception=")));
        let ex = &pack.exchange[0];
        assert!(!ex.ok);
        assert!(ex.exception);
        assert_eq!(ex.unit, Some(7));
        assert!(!pack.exchange[1].exception);
    }

    #[test]
    fn alarms_are_flattened_from_hits_and_levels() {
        let ts = 1_000u128;
        let mut r0 = row(0, 150.0, "good");
        r0.alarms = vec![AlarmHit {
            level: "hihi".into(),
            msg: "ПЕРЕГРЕВ".into(),
        }];
        let mut r1 = row(1, 12.0, "good");
        r1.alarm_level = "lo".into();
        r1.alarm_msg = "низко".into();
        let mut r_ok = row(2, 5.0, "good");
        r_ok.alarm_level = "ok".into();
        let snap = snap_with(
            vec![conn("c1", true, 0, 0, "", ts)],
            vec![poll(1, 1, 1, 0, ts, vec![r0, r1, r_ok])],
            vec![],
            ts,
        );
        let pack = evidence_from_snapshot(&snap, None);
        assert_eq!(pack.alarms.len(), 2);
        assert_eq!(pack.alarms[0].level, "hihi");
        assert_eq!(pack.alarms[0].message, "ПЕРЕГРЕВ");
        assert_eq!(pack.alarms[1].level, "lo");
        assert_eq!(pack.alarms[1].addr, 1);
        assert!(pack.alarms.iter().all(|a| is_alarm_level(&a.level)), "no 'ok' pseudo-alarms");
    }

    #[test]
    fn healthy_unit_is_not_blamed_for_connection_wide_last_error() {
        let ts = 2_000_000u128;
        let snap = snap_with(
            vec![conn("c1", true, 0, 0, "modbus exception: illegal data address", ts)],
            vec![
                poll(1, 5, 20, 0, ts, vec![row(0, 42.0, "good")]),
                poll(2, 6, 0, 5, 0, vec![row(0, 0.0, "off")]),
            ],
            vec![],
            ts,
        );
        let pack = evidence_from_snapshot(&snap, None);
        let d5 = pack.devices.iter().find(|d| d.unit == 5).unwrap();
        assert_eq!(d5.state, "ok");
        assert_eq!(d5.last_error, "", "healthy unit carries no foreign error");
        assert!(!d5.evidence.iter().any(|e| e.contains("last_error")));
        let d6 = pack.devices.iter().find(|d| d.unit == 6).unwrap();
        assert_ne!(d6.state, "ok");
    }

    #[test]
    fn failed_exchange_is_matched_by_connection_name_even_when_last_error_cleared() {
        // Real engine behaviour: CommEntry.conn stores the connection *name*,
        // and ConnStats.last_error is cleared after a reconnect — the
        // exception state must still come from the log.
        let ts = 700_000u128;
        let mut c = conn("c1", true, 0, 0, "", 0);
        c.name = "Chiller segment B".into();
        let mut e = entry(9, (ts - 100) as u64, 8, false, "Chiller 8 temp: modbus exception: illegal data address");
        e.conn = "Chiller segment B".into();
        let snap = snap_with(
            vec![c],
            vec![poll(1, 8, 0, 7, 0, vec![row(0, 0.0, "off")])],
            vec![e],
            ts,
        );
        let pack = evidence_from_snapshot(&snap, None);
        let d = &pack.devices[0];
        assert_eq!(d.state, "exception", "evidence={:?}", d.evidence);
        assert!(d.evidence.iter().any(|t| t.starts_with("exception=")));
    }

    #[test]
    fn exception_text_detection() {
        assert!(is_exception_text("Modbus exception: illegal data address (2)"));
        assert!(is_exception_text("исключение 02"));
        assert!(is_exception_text("illegal function"));
        assert!(!is_exception_text("timed out waiting for response"));
        assert!(!is_exception_text(""));
    }

    #[test]
    fn stale_good_device_becomes_silent() {
        let ts = 10_000_000u128;
        // last success 9 s ago, scan_ms 50 → threshold 3 s
        let snap = snap_with(
            vec![conn("c1", true, 0, 0, "", ts - 9_000)],
            vec![poll(1, 5, 20, 0, ts - 9_000, vec![row(0, 1.0, "good")])],
            vec![],
            ts,
        );
        let pack = evidence_from_snapshot(&snap, None);
        let d = &pack.devices[0];
        assert!(d.stale);
        assert_eq!(d.age_ms, 9_000);
        assert_eq!(d.state, "silent");
        assert!(pack.rows[0].stale);
    }
}
