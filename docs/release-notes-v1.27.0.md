# mbSCADA v1.27.0 — пакет улик `mbscada.evidence/v1` и read-only MCP-сервер `mb-mcp`

## RU

Read-only слой для AI-агентов над живым движком: экспорт улик обмена Modbus из
приложения и stdio MCP-сервер `mb-mcp` с пятью инструментами. Сценарий-мотив —
triage коммуникационного сбоя («Chiller 6 показывает старое значение — датчик,
slave или шина?»): агент видит протокольные факты и не пишет в устройства.

### Пакет улик (`mbscada.evidence/v1`)

- **Кнопка «Экспорт улик (JSON)»** в панели «Диагностика» (вкладка «Таблицы»):
  Tauri-команда `evidence_export`, по умолчанию пишет `%TEMP%/mbscada-evidence.json`,
  путь показывается в строке сообщений. Локализация кнопки и сообщений — ru/en/es/pt.
- **Содержимое пакета** (`crates/mb-engine/src/evidence.rs`):
  - `devices[]` — соединение × unit: `state` (`ok` / `degraded` / `silent` /
    `exception` / `off` / `unknown`), `quality`, `last_ok_ts` (`last_good_ts`),
    `age_ms`, `stale`, список опросов, счётчики строк, `counters{ok,err,timeouts,
    errors,retries,reconnects,tx,rx,online,last_ms,avg_ms}`, `last_error`,
    машиночитаемые `evidence[]` (`last_good_age_ms=…`, `threshold_ms=…`,
    `timeouts=…`, `poll_err=…`, `exception=…`, `rows_bad=a/b`).
  - `rows[]` — регистры: адрес, имя, значение, отображение, ед. изм., `quality`,
    `alarm_level` (только реальные уровни `hihi/hi/lo/lolo` считаются авариями,
    `ok`/`none` — нет), попадания аварий, `last_good_ts`, `age_ms`, `stale`.
  - `alarms[]` — активные аварии; `exchange[]` — лог обмена (сначала новые) с явным
    флагом `exception`; `stats{connections[],polls[]}` — сырые счётчики.
  - **Честная атрибуция сбоя**: общесоединенческий `last_error` больше не
    приписывается чужому unit — устройство признаётся виноватым только при
    собственном свежем сбое или ошибке соединения новее его последнего успеха;
    матчинг сбоя работает и по `conn_id`, и по имени соединения (движок пишет в
    `CommEntry.conn` имя соединения).
- **Headless-генератор** (`cargo run -p mb-engine --example evidence_scenario -- --out ev.json [--ms N]`):
  воспроизводимый сценарий `chiller-stale` — unit 5 `ok` (42 °C), unit 6 `ok` +
  `hihi` OVERHEAT (150 °C), unit 7 `silent` (таймауты, без `last_good_ts`),
  unit 8 `exception` (exception 02, illegal data address). Пример результата —
  [`docs/examples/evidence-chiller-stale.json`](examples/evidence-chiller-stale.json).
- **Схема и документация**: [`docs/mcp-evidence.md`](mcp-evidence.md) — поля пакета,
  таблица классификации `state`, таблица инструментов, конфиг MCP-клиента.

### MCP-сервер `mb-mcp` (новый крейт)

- **Pure Rust, только std + serde_json**, транспорт stdio (JSON-RPC 2.0 построчно:
  `initialize`, `ping`, `tools/list`, `tools/call`).
- **Только чтение**: файл улик перечитывается на каждый вызов; сети и записи нет.
- **Пять инструментов**: `modbus_devices`, `modbus_snapshot`, `modbus_alarms`,
  `modbus_exchange_log`, `modbus_comm_stats` — фильтры `conn` (id или имя, подстрока),
  `unit`, `state`, `poll`, `alarms_only`, `bad_only`, `level`, `ok`,
  `exceptions_only`, `last` (1..500, по умолчанию 50).
- **Ошибки** — доменный payload `{"error": "…"}` (нет файла, битый JSON, чужая схема,
  аргумент вне диапазона), неизвестный метод — JSON-RPC `-32601`, невалидный JSON —
  `-32700`; сервер не падает.
- **В релизе**: бинари `mb-mcp-linux-x64 / -arm64`, `mb-mcp-windows-x64.exe`,
  `mb-mcp-macos-arm64` рядом с установщиками.

### Тесты

- `cargo test -p mb-engine -p mb-mcp -p mb-sim`: 150 passed, 0 failed (включая 9
  тестов `evidence::` и 7 тестов `mb-mcp`); `node --test apps/mbscada/ui/*.test.cjs`:
  47/47. `cargo check -p mbscada` (Tauri) — чисто.
- E2E: `mb-mcp --state docs/examples/evidence-chiller-stale.json` отдаёт
  `devices: 5 ok, 6 ok, 7 silent, 8 exception`, `alarms: 1 (hihi/OVERHEAT)`,
  exchange с флагом `exception` только у unit 8 и статистику соединений/опросов.

## EN

A read-only layer for AI agents over the live engine: exporting Modbus exchange
evidence from the app, plus a stdio MCP server `mb-mcp` with five tools. Motive
scenario — communication-failure triage ("Chiller 6 shows a stale value — sensor,
slave or bus?"): the agent sees protocol facts and never writes to devices.

### Evidence pack (`mbscada.evidence/v1`)

- **«Export evidence (JSON)» button** in the Diagnostics panel (Tables tab): Tauri
  command `evidence_export`, defaults to `%TEMP%/mbscada-evidence.json`, path shown
  in the message bar. Button and messages localised in ru/en/es/pt.
- **Pack contents** (`crates/mb-engine/src/evidence.rs`):
  - `devices[]` — connection × unit: `state` (`ok` / `degraded` / `silent` /
    `exception` / `off` / `unknown`), `quality`, `last_ok_ts` (`last_good_ts`),
    `age_ms`, `stale`, poll list, row counters, `counters{ok,err,timeouts,errors,
    retries,reconnects,tx,rx,online,last_ms,avg_ms}`, `last_error`, machine-readable
    `evidence[]` (`last_good_age_ms=…`, `threshold_ms=…`, `timeouts=…`, `poll_err=…`,
    `exception=…`, `rows_bad=a/b`).
  - `rows[]` — registers: address, name, value, display, unit label, `quality`,
    `alarm_level` (only real levels `hihi/hi/lo/lolo` count as alarms, `ok`/`none`
    do not), alarm hits, `last_good_ts`, `age_ms`, `stale`.
  - `alarms[]` — active alarms; `exchange[]` — exchange log (newest first) with an
    explicit `exception` flag; `stats{connections[],polls[]}` — raw counters.
  - **Honest failure attribution**: the connection-wide `last_error` is no longer
    attributed to a healthy unit — a device is blamed only for its own fresh failure
    or a connection error newer than its last success; failure matching works by
    both `conn_id` and connection name (the engine stores the connection name in
    `CommEntry.conn`).
- **Headless generator** (`cargo run -p mb-engine --example evidence_scenario -- --out ev.json [--ms N]`):
  reproducible `chiller-stale` scenario — unit 5 `ok` (42 °C), unit 6 `ok` + `hihi`
  OVERHEAT (150 °C), unit 7 `silent` (timeouts, no `last_good_ts`), unit 8
  `exception` (exception 02, illegal data address). Sample output:
  [`docs/examples/evidence-chiller-stale.json`](examples/evidence-chiller-stale.json).
- **Schema and docs**: [`docs/mcp-evidence.md`](mcp-evidence.md) — pack fields,
  `state` classification table, tool table, MCP client config.

### MCP server `mb-mcp` (new crate)

- **Pure Rust, std + serde_json only**, stdio transport (JSON-RPC 2.0 line-delimited:
  `initialize`, `ping`, `tools/list`, `tools/call`).
- **Read-only**: the evidence file is re-read on every call; no network, no writes.
- **Five tools**: `modbus_devices`, `modbus_snapshot`, `modbus_alarms`,
  `modbus_exchange_log`, `modbus_comm_stats` — filters `conn` (id or name,
  substring), `unit`, `state`, `poll`, `alarms_only`, `bad_only`, `level`, `ok`,
  `exceptions_only`, `last` (1..500, default 50).
- **Errors** — domain payload `{"error": "…"}` (missing file, broken JSON, foreign
  schema, out-of-range argument), unknown method — JSON-RPC `-32601`, invalid JSON —
  `-32700`; the server never crashes.
- **In the release**: `mb-mcp-linux-x64 / -arm64`, `mb-mcp-windows-x64.exe`,
  `mb-mcp-macos-arm64` binaries alongside the installers.

### Tests

- `cargo test -p mb-engine -p mb-mcp -p mb-sim`: 150 passed, 0 failed (including 9
  `evidence::` tests and 7 `mb-mcp` tests); `node --test apps/mbscada/ui/*.test.cjs`:
  47/47. `cargo check -p mbscada` (Tauri) — clean.
- E2E: `mb-mcp --state docs/examples/evidence-chiller-stale.json` returns
  `devices: 5 ok, 6 ok, 7 silent, 8 exception`, `alarms: 1 (hihi/OVERHEAT)`,
  exchange with `exception` flagged only for unit 8, connection/poll statistics.
