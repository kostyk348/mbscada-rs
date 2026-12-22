//! `mb-mcp` — read-only MCP stdio server over an mbSCADA evidence pack JSON.
//!
//! Usage:
//!   mb-mcp --state <evidence.json>
//!   MBSCADA_EVIDENCE=<evidence.json> mb-mcp
//!   mb-mcp --print-tools          # dump tools/list JSON and exit
//!   mb-mcp --help | --version

use std::io::Write;
use std::path::PathBuf;

use mb_mcp::{run_stdio, Server, SERVER_NAME, SERVER_VERSION};

fn usage() -> String {
    format!(
        "{SERVER_NAME} {SERVER_VERSION} — read-only Modbus evidence MCP server (stdio)\n\
\n\
USAGE:\n\
  mb-mcp --state <evidence.json>\n\
  MBSCADA_EVIDENCE=<evidence.json> mb-mcp\n\
  mb-mcp --print-tools     print tools/list JSON (no server loop)\n\
  mb-mcp --help | --version\n\
\n\
Tools (read-only, over the evidence pack written by mbSCADA `evidence_export`):\n\
  modbus_devices       devices with state ok|degraded|silent|exception|off and counters\n\
  modbus_snapshot      register rows: value, quality, alarms, last_good_ts, stale\n\
  modbus_alarms        active alarms (hihi/hi/lo/lolo + messages)\n\
  modbus_exchange_log  frame log newest-first (dir, unit, func, ok, exception, text)\n\
  modbus_comm_stats    connection/poll counters and per-device summary\n\
\n\
Produce the evidence file from the app (Диагностика → «Экспорт улик (JSON)» / Tauri command\n\
`evidence_export`) or from the headless scenario generator:\n\
  cargo run -p mb-engine --example evidence_scenario -- --out evidence.json\n\
\n\
The file is re-read on every tool call, so `evidence_export` can refresh it live.\n"
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut state: Option<PathBuf> = None;
    let mut print_tools = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print!("{}", usage());
                return;
            }
            "--version" | "-V" => {
                println!("{SERVER_NAME} {SERVER_VERSION}");
                return;
            }
            "--print-tools" => print_tools = true,
            "--state" | "--evidence" => {
                i += 1;
                state = args.get(i).map(PathBuf::from);
            }
            other if other.starts_with("--state=") => {
                state = Some(PathBuf::from(&other["--state=".len()..]));
            }
            other if other.starts_with("--evidence=") => {
                state = Some(PathBuf::from(&other["--evidence=".len()..]));
            }
            other if !other.starts_with('-') && state.is_none() => {
                state = Some(PathBuf::from(other));
            }
            other => {
                eprintln!("mb-mcp: unknown argument '{other}' (try --help)");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if print_tools {
        let tools = mb_mcp::tools();
        println!(
            "{}",
            serde_json::to_string_pretty(&tools).unwrap_or_else(|_| "[]".to_string())
        );
        return;
    }

    let state = state
        .or_else(|| std::env::var_os("MBSCADA_EVIDENCE").map(PathBuf::from))
        .unwrap_or_else(|| {
            eprintln!(
                "mb-mcp: no evidence file given — pass --state <evidence.json> or set MBSCADA_EVIDENCE\n"
            );
            let _ = std::io::stderr().write_all(usage().as_bytes());
            std::process::exit(2);
        });

    let server = Server::new(state);
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    run_stdio(&server, stdin.lock(), stdout.lock());
}
