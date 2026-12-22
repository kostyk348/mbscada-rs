//! `mb-mcp` — read-only MCP (Model Context Protocol) stdio server over an
//! mbSCADA **evidence pack** JSON ([`mb_engine::evidence`], schema
//! `mbscada.evidence/v1`).
//!
//! The server exposes five read-only tools for AI agents:
//!
//! | tool | purpose |
//! |---|---|
//! | `modbus_devices` | devices (connection + slave unit) with `ok`/`degraded`/`silent`/`exception`/`off` state and counters |
//! | `modbus_snapshot` | register rows: value, quality, alarms, `last_good_ts`, staleness |
//! | `modbus_alarms` | active alarms (hihi/hi/lo/lolo with messages) |
//! | `modbus_exchange_log` | frame exchange log (dir, unit, func, ok, exception, text), newest first |
//! | `modbus_comm_stats` | raw connection/poll counters and the per-device summary |
//!
//! It never writes to a device and never touches the network: every response is
//! a pure filter over the JSON file given by `--state <path>` (or
//! `MBSCADA_EVIDENCE`). The file is re-read on each tool call, so the desktop
//! app (`evidence_export`) can refresh it while the server is running.
//!
//! Transport: newline-delimited JSON-RPC 2.0 on stdin/stdout (MCP stdio).

use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

pub const SERVER_NAME: &str = "mbscada-modbus-evidence";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_PROTOCOL: &str = "2024-11-05";

pub struct Server {
    state_path: PathBuf,
}

impl Server {
    pub fn new(state_path: impl Into<PathBuf>) -> Self {
        Self {
            state_path: state_path.into(),
        }
    }

    pub fn state_path(&self) -> &Path {
        &self.state_path
    }

    fn load_state(&self) -> Result<Value, String> {
        let raw = fs::read_to_string(&self.state_path).map_err(|e| {
            format!(
                "cannot read evidence file {}: {e}",
                self.state_path.display()
            )
        })?;
        let v: Value = serde_json::from_str(&raw)
            .map_err(|e| format!("evidence file is not valid JSON: {e}"))?;
        if v.get("schema").and_then(Value::as_str) != Some("mbscada.evidence/v1") {
            return Err(format!(
                "unsupported evidence schema {:?} (expected mbscada.evidence/v1)",
                v.get("schema")
            ));
        }
        Ok(v)
    }
}

// ------------------------------------------------------------------ tools

/// Tool descriptors for `tools/list`, including JSON Schema input schemas.
pub fn tools() -> Value {
    json!([
        {
            "name": "modbus_devices",
            "description": "List Modbus devices (connection + slave unit) in the evidence pack: state (ok | degraded | silent | exception | off | unknown), row quality summary, last_good_ts, age_ms, stale flag, poll counters and machine-readable evidence tags. Read-only.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn": {"type": "string", "description": "Filter by connection id or name (substring match)"},
                    "unit": {"type": "integer", "minimum": 0, "maximum": 255, "description": "Filter by slave/unit id"},
                    "state": {"type": "string", "enum": ["ok", "degraded", "silent", "exception", "off", "unknown"], "description": "Filter by classified device state"}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "modbus_snapshot",
            "description": "List register rows from the evidence pack: addr, name, value, display, unit_label, quality (good | bad | off), alarm_level, alarms, last_good_ts, age_ms, stale. Read-only.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn": {"type": "string", "description": "Filter by connection id or name (substring match)"},
                    "unit": {"type": "integer", "minimum": 0, "maximum": 255, "description": "Filter by slave/unit id"},
                    "poll": {"type": "integer", "minimum": 0, "description": "Filter by poll id"},
                    "alarms_only": {"type": "boolean", "description": "Only rows with an active alarm level or alarm hits"},
                    "bad_only": {"type": "boolean", "description": "Only rows whose quality is not good"}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "modbus_alarms",
            "description": "List active alarms (hihi | hi | lo | lolo with messages, value, display, ts_ms) from the evidence pack. Read-only.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn": {"type": "string", "description": "Filter by connection id or name (substring match)"},
                    "unit": {"type": "integer", "minimum": 0, "maximum": 255, "description": "Filter by slave/unit id"},
                    "level": {"type": "string", "description": "Filter by alarm level (e.g. hihi, hi, lo, lolo)"}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "modbus_exchange_log",
            "description": "Frame exchange log (newest first): seq, ts_ms, time, conn, dir (TX | RX | ERR | SYS), unit, func, ok, exception flag, text. Read-only.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn": {"type": "string", "description": "Filter by connection name (substring match)"},
                    "unit": {"type": "integer", "minimum": 0, "maximum": 255, "description": "Filter by slave/unit id"},
                    "ok": {"type": "boolean", "description": "Filter by success flag (false = only failed exchanges)"},
                    "exceptions_only": {"type": "boolean", "description": "Only Modbus exception responses"},
                    "last": {"type": "integer", "minimum": 1, "maximum": 500, "default": 50, "description": "Return the newest N matching entries (default 50, max 500)"}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "modbus_comm_stats",
            "description": "Communication diagnostics: per-device counters (ok, err, timeouts, errors, retries, reconnects, tx, rx, online, last_ms, avg_ms, last_error) plus raw connection and poll statistics. Read-only.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "conn": {"type": "string", "description": "Filter by connection id or name (substring match)"},
                    "unit": {"type": "integer", "minimum": 0, "maximum": 255, "description": "Filter by slave/unit id"}
                },
                "additionalProperties": false
            }
        }
    ])
}

fn conn_matches(obj: &Value, conn: Option<&str>) -> bool {
    let Some(needle) = conn else { return true };
    let n = needle.to_lowercase();
    let id = obj.get("conn_id").or_else(|| obj.get("conn")).or_else(|| obj.get("id"));
    if let Some(id) = id.and_then(Value::as_str) {
        if id.to_lowercase().contains(&n) {
            return true;
        }
    }
    if let Some(name) = obj.get("conn_name").and_then(Value::as_str) {
        if name.to_lowercase().contains(&n) {
            return true;
        }
    }
    if let Some(name) = obj.get("name").and_then(Value::as_str) {
        // connections in `stats.connections` have `name`
        if name.to_lowercase().contains(&n) {
            return true;
        }
    }
    false
}

fn int_arg(args: &Value, key: &str) -> Result<Option<u64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("argument '{key}' must be a non-negative integer")),
    }
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .map(Some)
            .ok_or_else(|| format!("argument '{key}' must be a string")),
    }
}

fn bool_arg(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or_else(|| format!("argument '{key}' must be a boolean")),
    }
}

fn unit_filter(unit: Option<u64>, obj: &Value) -> bool {
    match unit {
        None => true,
        Some(u) => obj.get("unit").and_then(Value::as_u64) == Some(u),
    }
}

fn arr<'a>(state: &'a Value, key: &str) -> &'a [Value] {
    state
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn envelope(state: &Value, items: Vec<Value>) -> Value {
    json!({
        "schema": state.get("schema").cloned().unwrap_or(Value::Null),
        "scenario": state.get("scenario").cloned().unwrap_or(Value::Null),
        "generated_at_ms": state.get("generated_at_ms").cloned().unwrap_or(Value::Null),
        "count": items.len(),
        "items": items,
    })
}

fn tool_devices(state: &Value, args: &Value) -> Result<Value, String> {
    let conn = str_arg(args, "conn")?;
    let unit = int_arg(args, "unit")?;
    let want_state = str_arg(args, "state")?;
    let items: Vec<Value> = arr(state, "devices")
        .iter()
        .filter(|d| conn_matches(d, conn))
        .filter(|d| unit_filter(unit, d))
        .filter(|d| match want_state {
            None => true,
            Some(s) => d.get("state").and_then(Value::as_str) == Some(s),
        })
        .cloned()
        .collect();
    Ok(envelope(state, items))
}

fn tool_snapshot(state: &Value, args: &Value) -> Result<Value, String> {
    let conn = str_arg(args, "conn")?;
    let unit = int_arg(args, "unit")?;
    let poll = int_arg(args, "poll")?;
    let alarms_only = bool_arg(args, "alarms_only")?.unwrap_or(false);
    let bad_only = bool_arg(args, "bad_only")?.unwrap_or(false);
    let has_alarm = |r: &Value| {
        let level = r.get("alarm_level").and_then(Value::as_str).unwrap_or("");
        if !level.is_empty() && level != "none" {
            return true;
        }
        r.get("alarms")
            .and_then(Value::as_array)
            .map(|a| !a.is_empty())
            .unwrap_or(false)
    };
    let items: Vec<Value> = arr(state, "rows")
        .iter()
        .filter(|r| conn_matches(r, conn))
        .filter(|r| unit_filter(unit, r))
        .filter(|r| match poll {
            None => true,
            Some(p) => r.get("poll_id").and_then(Value::as_u64) == Some(p),
        })
        .filter(|r| !alarms_only || has_alarm(r))
        .filter(|r| {
            !bad_only || r.get("quality").and_then(Value::as_str).unwrap_or("bad") != "good"
        })
        .cloned()
        .collect();
    Ok(envelope(state, items))
}

fn tool_alarms(state: &Value, args: &Value) -> Result<Value, String> {
    let conn = str_arg(args, "conn")?;
    let unit = int_arg(args, "unit")?;
    let level = str_arg(args, "level")?;
    let items: Vec<Value> = arr(state, "alarms")
        .iter()
        .filter(|a| conn_matches(a, conn))
        .filter(|a| unit_filter(unit, a))
        .filter(|a| match level {
            None => true,
            Some(l) => a.get("level").and_then(Value::as_str) == Some(l),
        })
        .cloned()
        .collect();
    Ok(envelope(state, items))
}

fn tool_exchange_log(state: &Value, args: &Value) -> Result<Value, String> {
    let conn = str_arg(args, "conn")?;
    let unit = int_arg(args, "unit")?;
    let ok = bool_arg(args, "ok")?;
    let exceptions_only = bool_arg(args, "exceptions_only")?.unwrap_or(false);
    let last = int_arg(args, "last")?.unwrap_or(50).clamp(1, 500) as usize;
    let items: Vec<Value> = arr(state, "exchange")
        .iter()
        .filter(|e| conn_matches(e, conn))
        .filter(|e| unit_filter(unit, e))
        .filter(|e| match ok {
            None => true,
            Some(want) => e.get("ok").and_then(Value::as_bool) == Some(want),
        })
        .filter(|e| {
            !exceptions_only
                || e.get("exception").and_then(Value::as_bool).unwrap_or(false)
        })
        .take(last)
        .cloned()
        .collect();
    let mut out = envelope(state, items);
    out["order"] = json!("newest first (as stored by the engine)");
    out["last"] = json!(last);
    Ok(out)
}

fn tool_comm_stats(state: &Value, args: &Value) -> Result<Value, String> {
    let conn = str_arg(args, "conn")?;
    let unit = int_arg(args, "unit")?;
    let devices: Vec<Value> = arr(state, "devices")
        .iter()
        .filter(|d| conn_matches(d, conn))
        .filter(|d| unit_filter(unit, d))
        .map(|d| {
            json!({
                "conn_id": d.get("conn_id").cloned().unwrap_or(Value::Null),
                "conn_name": d.get("conn_name").cloned().unwrap_or(Value::Null),
                "unit": d.get("unit").cloned().unwrap_or(Value::Null),
                "state": d.get("state").cloned().unwrap_or(Value::Null),
                "last_ok_ts": d.get("last_ok_ts").cloned().unwrap_or(Value::Null),
                "age_ms": d.get("age_ms").cloned().unwrap_or(Value::Null),
                "stale": d.get("stale").cloned().unwrap_or(Value::Null),
                "counters": d.get("counters").cloned().unwrap_or(Value::Null),
                "last_error": d.get("last_error").cloned().unwrap_or(Value::Null),
                "evidence": d.get("evidence").cloned().unwrap_or(Value::Null),
            })
        })
        .collect();
    let stats = state.get("stats").cloned().unwrap_or_else(|| json!({}));
    let connections: Vec<Value> = stats
        .get("connections")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|c| conn_matches(c, conn))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let polls: Vec<Value> = stats
        .get("polls")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|p| conn_matches(p, conn))
                .filter(|p| match unit {
                    None => true,
                    Some(u) => p.get("unit").and_then(Value::as_u64) == Some(u),
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "schema": state.get("schema").cloned().unwrap_or(Value::Null),
        "scenario": state.get("scenario").cloned().unwrap_or(Value::Null),
        "generated_at_ms": state.get("generated_at_ms").cloned().unwrap_or(Value::Null),
        "running": state.get("running").cloned().unwrap_or(Value::Null),
        "devices": devices,
        "count": devices.len(),
        "connections": connections,
        "polls": polls,
    }))
}

fn call_tool(server: &Server, name: &str, args: &Value) -> Value {
    let result = match name {
        "modbus_devices" | "modbus_snapshot" | "modbus_alarms" | "modbus_exchange_log"
        | "modbus_comm_stats" => match server.load_state() {
            Err(e) => Err(e),
            Ok(state) => match name {
                "modbus_devices" => tool_devices(&state, args),
                "modbus_snapshot" => tool_snapshot(&state, args),
                "modbus_alarms" => tool_alarms(&state, args),
                "modbus_exchange_log" => tool_exchange_log(&state, args),
                _ => tool_comm_stats(&state, args),
            },
        },
        other => Err(format!("unknown tool: {other}")),
    };
    match result {
        Ok(value) => {
            let text = serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string());
            json!({
                "content": [{"type": "text", "text": text}],
                "isError": false
            })
        }
        Err(msg) => json!({
            "content": [{"type": "text", "text": json!({"error": msg}).to_string()}],
            "isError": true
        }),
    }
}

// ------------------------------------------------------------------ JSON-RPC

fn rpc_result(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Handle one JSON-RPC request. Returns `None` for notifications (no `id`).
pub fn handle_request(server: &Server, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str);
    let id = req.get("id").cloned();
    let Some(method) = method else {
        // A response without a method (bogus client input) or malformed object.
        if let Some(id) = id {
            return Some(rpc_error(id, -32600, "invalid request: missing method"));
        }
        return None;
    };
    if id.is_none() && method.starts_with("notifications/") {
        return None;
    }
    let id = id.unwrap_or(Value::Null);
    match method {
        "initialize" => {
            let proto = req
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_PROTOCOL);
            Some(rpc_result(
                id,
                json!({
                    "protocolVersion": proto,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
                    "instructions": "Read-only Modbus evidence from an mbSCADA evidence pack (mbscada.evidence/v1). Tools: modbus_devices, modbus_snapshot, modbus_alarms, modbus_exchange_log, modbus_comm_stats. Never writes to devices."
                }),
            ))
        }
        "notifications/initialized" => None,
        "ping" => Some(rpc_result(id, json!({}))),
        "tools/list" => Some(rpc_result(id, json!({"tools": tools()}))),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(rpc_error(id, -32602, "invalid params: missing tool name"));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if !args.is_object() {
                return Some(rpc_error(id, -32602, "invalid params: arguments must be an object"));
            }
            Some(rpc_result(id, call_tool(server, name, &args)))
        }
        other => Some(rpc_error(id, -32601, &format!("method not found: {other}"))),
    }
}

/// Newline-delimited JSON-RPC loop (MCP stdio transport).
pub fn run_stdio(server: &Server, input: impl BufRead, mut output: impl Write) {
    for line in input.lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(line) {
            Ok(req) => handle_request(server, &req),
            Err(_) => Some(rpc_error(Value::Null, -32700, "parse error: invalid JSON")),
        };
        if let Some(resp) = response {
            let text = serde_json::to_string(&resp).unwrap_or_else(|_| "{}".to_string());
            if writeln!(output, "{text}").is_err() || output.flush().is_err() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Cursor;

    fn sample_state() -> Value {
        json!({
            "schema": "mbscada.evidence/v1",
            "scenario": "chiller-stale",
            "generated_at_ms": 1_000_000u64,
            "running": true,
            "devices": [
                {
                    "conn_id": "c1", "conn_name": "Segment A", "unit": 6,
                    "state": "ok", "quality": "good",
                    "last_ok_ts": 1_000_000u64, "last_good_ts": 1_000_000u64,
                    "age_ms": 0u64, "stale": false, "polls": [1],
                    "rows_total": 1, "rows_good": 1, "rows_bad": 0, "rows_off": 0,
                    "counters": {"ok": 20, "err": 0, "timeouts": 0, "errors": 0, "retries": 0, "reconnects": 0, "tx": 20, "rx": 20, "online": true, "last_ms": 2.0, "avg_ms": 2.5},
                    "last_error": "",
                    "evidence": ["last_good_age_ms=0", "threshold_ms=3000"]
                },
                {
                    "conn_id": "c1", "conn_name": "Segment A", "unit": 7,
                    "state": "silent", "quality": "off",
                    "last_ok_ts": 0u64, "last_good_ts": 0u64,
                    "age_ms": 1_000_000u64, "stale": true, "polls": [2],
                    "rows_total": 1, "rows_good": 0, "rows_bad": 0, "rows_off": 1,
                    "counters": {"ok": 0, "err": 4, "timeouts": 4, "errors": 0, "retries": 0, "reconnects": 0, "tx": 4, "rx": 0, "online": false, "last_ms": 0.0, "avg_ms": 0.0},
                    "last_error": "Poll 2: timed out waiting for response",
                    "evidence": ["timeouts=4", "last_error=Poll 2: timed out waiting for response"]
                }
            ],
            "rows": [
                {"conn_id": "c1", "conn_name": "Segment A", "poll_id": 1, "poll_name": "Chiller 6 temp", "unit": 6, "func": 3, "addr": 0, "disp_addr": "40001", "name": "Temp", "value": 7.5, "display": "7.5", "unit_label": "°C", "quality": "good", "alarm_level": "hihi", "alarms": [{"level": "hihi", "msg": "OVERHEAT"}], "ts_ms": 1_000_000u64, "last_good_ts": 1_000_000u64, "age_ms": 0u64, "stale": false},
                {"conn_id": "c1", "conn_name": "Segment A", "poll_id": 2, "poll_name": "Chiller 7 temp", "unit": 7, "func": 3, "addr": 0, "disp_addr": "40001", "name": "Temp", "value": 0.0, "display": "0", "unit_label": "°C", "quality": "off", "alarm_level": "", "alarms": [], "ts_ms": 0u64, "last_good_ts": 0u64, "age_ms": 1_000_000u64, "stale": true}
            ],
            "alarms": [
                {"conn_id": "c1", "conn_name": "Segment A", "poll_id": 1, "poll_name": "Chiller 6 temp", "unit": 6, "addr": 0, "name": "Temp", "level": "hihi", "message": "OVERHEAT", "value": 7.5, "display": "7.5", "ts_ms": 1_000_000u64}
            ],
            "exchange": [
                {"seq": 4, "ts_ms": 999_000u64, "time": "12:00:01", "conn": "Segment A", "dir": "ERR", "unit": 7, "func": 3, "ok": false, "exception": false, "text": "Poll 2: timed out waiting for response"},
                {"seq": 3, "ts_ms": 998_000u64, "time": "12:00:00", "conn": "Segment A", "dir": "ERR", "unit": 8, "func": 3, "ok": false, "exception": true, "text": "Poll 3: Modbus exception: illegal data address (2)"},
                {"seq": 2, "ts_ms": 997_000u64, "time": "12:00:00", "conn": "Segment A", "dir": "RX", "unit": 6, "func": 3, "ok": true, "exception": false, "text": "Poll 1: 4 значения, 2.0 мс"}
            ],
            "stats": {
                "ts_ms": 1_000_000u64,
                "running": true,
                "connections": [{"id": "c1", "name": "Segment A", "kind": "tcp", "describe": "127.0.0.1:5020", "stats": {"tx": 24, "rx": 20, "errors": 0, "timeouts": 4, "online": false}}],
                "polls": [
                    {"id": 1, "name": "Chiller 6 temp", "conn_id": "c1", "unit": 6, "func": 3, "start": 0, "qty": 4, "scan_ms": 50, "stats": {"ok": 20, "err": 0, "last_ok_ts": 1_000_000u64}},
                    {"id": 2, "name": "Chiller 7 temp", "conn_id": "c1", "unit": 7, "func": 3, "start": 0, "qty": 4, "scan_ms": 50, "stats": {"ok": 0, "err": 4, "last_ok_ts": 0u64}}
                ]
            }
        })
    }

    fn write_state(name: &str, state: &Value) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("mb_mcp_test_{}_{}.json", name, std::process::id()));
        fs::write(&p, state.to_string()).unwrap();
        p
    }

    fn call(server: &Server, tool: &str, args: Value) -> Value {
        let req = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": args}});
        let resp = handle_request(server, &req).expect("response");
        resp.get("result").cloned().expect("result")
    }

    fn payload(result: &Value) -> Value {
        assert_eq!(result.get("isError").and_then(Value::as_bool), Some(false), "{result}");
        let text = result["content"][0]["text"].as_str().unwrap();
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn initialize_and_tools_list() {
        let path = write_state("init", &sample_state());
        let s = Server::new(&path);
        let init = handle_request(
            &s,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}),
        )
        .unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(init["result"]["serverInfo"]["name"], SERVER_NAME);
        assert!(init["result"]["capabilities"]["tools"].is_object());

        let list = handle_request(&s, &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
        let names: Vec<&str> = list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            vec![
                "modbus_devices",
                "modbus_snapshot",
                "modbus_alarms",
                "modbus_exchange_log",
                "modbus_comm_stats"
            ]
        );
        // Notifications produce no response
        assert!(handle_request(&s, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    }

    #[test]
    fn devices_filter_by_state_and_unit() {
        let path = write_state("dev", &sample_state());
        let s = Server::new(&path);

        let all = payload(&call(&s, "modbus_devices", json!({})));
        assert_eq!(all["count"], 2);
        assert_eq!(all["scenario"], "chiller-stale");

        let silent = payload(&call(&s, "modbus_devices", json!({"state": "silent"})));
        assert_eq!(silent["count"], 1);
        assert_eq!(silent["items"][0]["unit"], 7);

        let unit6 = payload(&call(&s, "modbus_devices", json!({"unit": 6})));
        assert_eq!(unit6["count"], 1);
        assert_eq!(unit6["items"][0]["state"], "ok");

        let by_name = payload(&call(&s, "modbus_devices", json!({"conn": "segment"})));
        assert_eq!(by_name["count"], 2);

        let none = payload(&call(&s, "modbus_devices", json!({"conn": "nope"})));
        assert_eq!(none["count"], 0);
    }

    #[test]
    fn snapshot_filters_rows() {
        let path = write_state("snap", &sample_state());
        let s = Server::new(&path);

        let all = payload(&call(&s, "modbus_snapshot", json!({})));
        assert_eq!(all["count"], 2);
        assert_eq!(all["items"][0]["last_good_ts"], 1_000_000u64);
        assert_eq!(all["items"][0]["unit_label"], "°C");

        let u7 = payload(&call(&s, "modbus_snapshot", json!({"unit": 7})));
        assert_eq!(u7["count"], 1);
        assert_eq!(u7["items"][0]["quality"], "off");
        assert_eq!(u7["items"][0]["stale"], true);

        let alarmed = payload(&call(&s, "modbus_snapshot", json!({"alarms_only": true})));
        assert_eq!(alarmed["count"], 1);
        assert_eq!(alarmed["items"][0]["unit"], 6);

        let bad = payload(&call(&s, "modbus_snapshot", json!({"bad_only": true})));
        assert_eq!(bad["count"], 1);
        assert_eq!(bad["items"][0]["quality"], "off");

        let poll1 = payload(&call(&s, "modbus_snapshot", json!({"poll": 1})));
        assert_eq!(poll1["count"], 1);
    }

    #[test]
    fn alarms_and_exchange_log_filters() {
        let path = write_state("alarms", &sample_state());
        let s = Server::new(&path);

        let alarms = payload(&call(&s, "modbus_alarms", json!({})));
        assert_eq!(alarms["count"], 1);
        assert_eq!(alarms["items"][0]["level"], "hihi");
        assert_eq!(alarms["items"][0]["message"], "OVERHEAT");

        let hihi = payload(&call(&s, "modbus_alarms", json!({"level": "hihi"})));
        assert_eq!(hihi["count"], 1);
        let lolo = payload(&call(&s, "modbus_alarms", json!({"level": "lolo"})));
        assert_eq!(lolo["count"], 0);

        let log = payload(&call(&s, "modbus_exchange_log", json!({})));
        assert_eq!(log["count"], 3);
        assert_eq!(log["items"][0]["seq"], 4, "newest first");

        let failed = payload(&call(&s, "modbus_exchange_log", json!({"ok": false})));
        assert_eq!(failed["count"], 2);

        let exc = payload(&call(&s, "modbus_exchange_log", json!({"exceptions_only": true})));
        assert_eq!(exc["count"], 1);
        assert_eq!(exc["items"][0]["unit"], 8);
        assert_eq!(exc["items"][0]["exception"], true);

        let last1 = payload(&call(&s, "modbus_exchange_log", json!({"last": 1})));
        assert_eq!(last1["count"], 1);
        assert_eq!(last1["items"][0]["seq"], 4);

        let unit6 = payload(&call(&s, "modbus_exchange_log", json!({"unit": 6})));
        assert_eq!(unit6["count"], 1);
        assert_eq!(unit6["items"][0]["ok"], true);
    }

    #[test]
    fn comm_stats_and_argument_errors() {
        let path = write_state("stats", &sample_state());
        let s = Server::new(&path);

        let stats = payload(&call(&s, "modbus_comm_stats", json!({"unit": 7})));
        assert_eq!(stats["count"], 1);
        assert_eq!(stats["devices"][0]["counters"]["timeouts"], 4);
        assert_eq!(stats["devices"][0]["stale"], true);
        assert_eq!(stats["polls"].as_array().unwrap().len(), 1);
        assert_eq!(stats["connections"].as_array().unwrap().len(), 1);

        let bad_arg = call(&s, "modbus_devices", json!({"unit": "seven"}));
        assert_eq!(bad_arg["isError"], true);
        assert!(bad_arg["content"][0]["text"].as_str().unwrap().contains("must be a non-negative integer"));

        let unknown = call(&s, "modbus_nope", json!({}));
        assert_eq!(unknown["isError"], true);
        assert!(unknown["content"][0]["text"].as_str().unwrap().contains("unknown tool"));

        // Unknown method and invalid params are JSON-RPC errors
        let unknown_method = handle_request(&s, &json!({"jsonrpc": "2.0", "id": 3, "method": "foo/bar"})).unwrap();
        assert_eq!(unknown_method["error"]["code"], -32601);
        let bad_params = handle_request(&s, &json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {}})).unwrap();
        assert_eq!(bad_params["error"]["code"], -32602);
    }

    #[test]
    fn missing_or_broken_state_is_a_tool_error_not_a_crash() {
        let s = Server::new("Z:/definitely/not/here/evidence.json");
        let r = call(&s, "modbus_devices", json!({}));
        assert_eq!(r["isError"], true);
        assert!(r["content"][0]["text"].as_str().unwrap().contains("cannot read evidence file"));

        let mut p = std::env::temp_dir();
        p.push(format!("mb_mcp_test_broken_{}.json", std::process::id()));
        fs::write(&p, "not json").unwrap();
        let s2 = Server::new(&p);
        let r2 = call(&s2, "modbus_devices", json!({}));
        assert_eq!(r2["isError"], true);
        assert!(r2["content"][0]["text"].as_str().unwrap().contains("not valid JSON"));
    }

    #[test]
    fn stdio_loop_answers_requests_and_skips_garbage_notifications() {
        let path = write_state("stdio", &sample_state());
        let s = Server::new(&path);
        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "\n",
            "not json at all\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n",
        );
        let mut out = Vec::new();
        run_stdio(&s, Cursor::new(input), &mut out);
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 3, "initialize, parse error, ping: {text}");
        assert_eq!(lines[0]["id"], 1);
        assert!(lines[0]["result"]["serverInfo"]["name"].is_string());
        assert_eq!(lines[1]["error"]["code"], -32700);
        assert_eq!(lines[2]["id"], 2);
        assert_eq!(lines[2]["result"], json!({}));
    }
}
