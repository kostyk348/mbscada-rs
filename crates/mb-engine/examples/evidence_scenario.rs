//! Headless generator of a deterministic Modbus comm-failure **evidence pack**.
//!
//! Scenario `chiller-stale` — two TCP segments (two gateways):
//!
//! | unit | behaviour | expected device state |
//! |------|-----------|------------------------|
//! | 5 (seg-a) | healthy (temp 42 °C) | `ok` |
//! | 6 (seg-a) | healthy, temp 150 °C → hi-hi alarm | `ok` + alarm `hihi` |
//! | 7 (seg-a) | silent (never answers) | `silent` (no `last_good_ts`) |
//! | 8 (seg-b) | exception 02 (illegal data address — register map mismatch) | `exception` (exc=0x02) |
//!
//! The engine polls all four units for a short window against the in-process
//! simulator (`mb-sim`), then writes the evidence pack JSON (schema
//! `mbscada.evidence/v1`) to `--out <file>` or stdout. The same file is what
//! the desktop app's `evidence_export` command writes and what `mb-mcp`
//! serves to AI agents (also usable as an AssetOpsBench fixture).
//!
//! ```bash
//! cargo run -p mb-engine --example evidence_scenario -- --out evidence-chiller-stale.json
//! cargo run -p mb-engine --example evidence_scenario -- --ms 1200 | mb-mcp --state /dev/stdin  # not recommended: use --out
//! ```

use std::collections::HashMap;
use std::time::Duration;

use mb_engine::evidence;
use mb_engine::{AlarmSpec, ConnKind, Connection, Engine, Fmt, Poll};
use mb_sim::net::serve_bank;
use mb_sim::{DataSizes, SimBank};

fn connection(port: u16, id: &str, name: &str, slave: u8) -> Connection {
    Connection {
        id: id.into(),
        name: name.into(),
        kind: ConnKind::Tcp,
        host: "127.0.0.1".into(),
        port,
        serial: Default::default(),
        timeout_ms: 250,
        slave,
        mbmap: None,
    }
}

fn poll(id: u32, conn_id: &str, unit: u8, name: &str, with_alarm: bool) -> Poll {
    let mut labels = HashMap::new();
    labels.insert("0".to_string(), "Temp".to_string());
    let mut alarms = HashMap::new();
    if with_alarm {
        alarms.insert(
            "0".to_string(),
            AlarmSpec {
                hihi: Some(100.0),
                msg_hihi: "OVERHEAT".into(),
                ..Default::default()
            },
        );
    }
    Poll {
        id,
        name: name.into(),
        conn_id: conn_id.into(),
        slave: unit,
        func: 3,
        start: 0,
        raw_start: 0,
        qty: 4,
        scan_ms: 50,
        fmt: Fmt::U16,
        mult: 1.0,
        div: 1.0,
        offset: 0.0,
        unit: "°C".into(),
        enabled: true,
        base_one: false,
        notation: String::new(),
        labels,
        alarms,
        source: String::new(),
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

fn usage() {
    eprintln!(
        "evidence_scenario — deterministic Modbus comm-failure evidence pack (scenario: chiller-stale)\n\
         \n\
         USAGE:\n\
           cargo run -p mb-engine --example evidence_scenario -- [--out file.json] [--ms 900]\n\
         \n\
         --out <file>   write the evidence pack JSON to file (default: stdout)\n\
         --ms <n>       how long to poll before snapping (default 900 ms)\n\
         \n\
         Slaves: 5 ok, 6 ok + hi-hi alarm (seg-a); 7 silent (seg-a); 8 exception 02 (seg-b)."
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out: Option<String> = None;
    let mut ms: u64 = 900;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                usage();
                return;
            }
            "--out" => {
                i += 1;
                out = args.get(i).cloned();
            }
            "--ms" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|v| v.parse::<u64>().ok()) {
                    ms = v.clamp(200, 5000);
                }
            }
            other => {
                eprintln!("evidence_scenario: unknown argument '{other}' (try --help)");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    // Segment A (one gateway): units 5, 6 healthy; unit 7 silent.
    // The engine breaks the connection on a failed poll and restarts from the
    // first due poll, so the always-failing unit goes last and poll 5/6 keep
    // their cadence.
    let mut bank_a = SimBank::new();
    for unit in [5u8, 6, 7] {
        let sim = bank_a.add_unit(unit, DataSizes::uniform(16));
        sim.holding[0] = 0;
    }
    bank_a.get_mut(5).expect("unit 5").holding[0] = 42;
    bank_a.get_mut(6).expect("unit 6").holding[0] = 150; // > 100 -> hihi alarm
    bank_a.set_behavior(7, 0, true, None); // silent: powered-off slave / dead link
    let server_a = serve_bank(bank_a, "127.0.0.1:0").expect("bind simulator A");

    // Segment B: unit 8 answers exception 02 (illegal data address) —
    // the register map in the master does not match the device.
    let mut bank_b = SimBank::new();
    {
        let sim = bank_b.add_unit(8, DataSizes::uniform(16));
        sim.holding[0] = 7;
    }
    bank_b.set_behavior(8, 0, false, Some(2));
    let server_b = serve_bank(bank_b, "127.0.0.1:0").expect("bind simulator B");

    let mut conn_a = connection(server_a.addr.port(), "seg-a", "Chiller segment A", 5);
    conn_a.slave = 5;
    let mut conn_b = connection(server_b.addr.port(), "seg-b", "Chiller segment B", 8);
    conn_b.slave = 8;

    let eng = Engine::start(
        vec![conn_a, conn_b],
        vec![
            poll(1, "seg-a", 5, "Chiller 5 temp", false),
            poll(2, "seg-a", 6, "Chiller 6 temp", true),
            poll(3, "seg-a", 7, "Chiller 7 temp", false),
            poll(4, "seg-b", 8, "Chiller 8 temp", false),
        ],
        vec![],
    );
    std::thread::sleep(Duration::from_millis(ms));
    let snap = eng.snapshot();
    drop(eng);
    server_a.stop();
    server_b.stop();

    let pack = evidence::evidence_from_snapshot(&snap, Some("chiller-stale"));
    let json = serde_json::to_string_pretty(&pack).expect("serialize evidence pack");
    match out {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, &json) {
                eprintln!("evidence_scenario: cannot write {path}: {e}");
                std::process::exit(1);
            }
            eprintln!(
                "evidence_scenario: wrote {path} ({} devices, {} rows, {} alarms, {} exchanges)",
                pack.devices.len(),
                pack.rows.len(),
                pack.alarms.len(),
                pack.exchange.len()
            );
            for d in &pack.devices {
                eprintln!(
                    "  unit {}: state={} quality={} last_good_ts={} evidence={:?}",
                    d.unit, d.state, d.quality, d.last_good_ts, d.evidence
                );
            }
        }
        None => println!("{json}"),
    }
}
