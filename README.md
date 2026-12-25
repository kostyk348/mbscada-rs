<div align="center">

<img src="assets/mascot.png" alt="mbSCADA icon — mascot girl with orange visor and headset, mbscada-rs badge" width="180">

# 📡 mbSCADA

### Modbus Poll, reimagined — in pure Rust.

**A clean-room Modbus Poll reimplementation with a SCADA mode on top.**
Poll Modbus/TCP & RTU devices into live value tables, import real Modbus Poll `.mbp/.mbw` files byte-exactly,
style any row from a 32-branch rule tree and build mimic diagrams —
all in a ~6 MB single executable. No Modbus Poll sources were read, ever.

[![Release](https://img.shields.io/github/v/release/kostyk348/mbscada-rs)](https://github.com/kostyk348/mbscada-rs/releases/latest)
[![CI](https://github.com/kostyk348/mbscada-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/kostyk348/mbscada-rs/actions/workflows/ci.yml)
[![Tests](https://img.shields.io/badge/tests-225%20passing-22c55e)](https://github.com/kostyk348/mbscada-rs/actions/workflows/ci.yml)
[![License: MITPA-1.3](https://img.shields.io/badge/license-MITPA--1.3-red.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-orange?logo=rust&logoColor=black)](https://rustup.rs/)
[![Tauri](https://img.shields.io/badge/Tauri‑2-FFC131?logo=tauri&logoColor=black)](https://v2.tauri.app/)
[![Byte‑exact .mbp](https://img.shields.io/badge/.mbp-byte%E2%80%91exact%20round‑trip-0ea5e9)](#-modbus-poll-compatibility)
[![ASCII](https://img.shields.io/badge/modbus‑TCP·RTU·ASCII-success)](#%EF%B8%8F-feature-tour)
[![Listed on Remade](https://remade.wiki/badges/listed-on-remade.svg)](https://remade.wiki/projects/mbscada/)
[![I did my own Modbus Poll](https://idmo.app/badge/mbscada)](https://idmo.app/p/mbscada)
[![Compatible with .mbmap](https://img.shields.io/badge/compatible-.mbmap-0A7EA4?logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2ZmZmZmZiIgZmlsbC1ydWxlPSJldmVub2RkIj4KICA8dGl0bGU+bWJtYXA8L3RpdGxlPgogIDxnIHRyYW5zZm9ybT0idHJhbnNsYXRlKDAgLTAuNTUpIj4KICAgIDxyZWN0IHg9IjEuNDUiIHk9IjUuMyIgd2lkdGg9IjIuNiIgaGVpZ2h0PSIyLjYiIHJ4PSIwLjUiLz4KICAgIDxyZWN0IHg9IjUuOTUiIHk9IjUuMyIgd2lkdGg9IjIuNiIgaGVpZ2h0PSIyLjYiIHJ4PSIwLjUiLz4KICAgIDxyZWN0IHg9IjEwLjQ1IiB5PSI1LjMiIHdpZHRoPSIyLjYiIGhlaWdodD0iMi42IiByeD0iMC41Ii8+CiAgICA8cGF0aCBkPSJNMS41NSAxOS4zVjEyLjQ1QTMuNDUgMy40NSAwIDAgMSA3LjI1IDkuODM1QTMuNDUgMy40NSAwIDAgMSAxMi45NSAxMi40NVYxOS4zYTAuNSAwLjUgMCAwIDEtMC41IDAuNUgxMS4wNWEwLjUgMC41IDAgMCAxLTAuNS0wLjVWMTIuNDVBMS4wNSAxLjA1IDAgMCAwIDguNDUgMTIuNDVWMTkuM2EwLjUgMC41IDAgMCAxLTAuNSAwLjVINi41NWEwLjUgMC41IDAgMCAxLTAuNS0wLjVWMTIuNDVBMS4wNSAxLjA1IDAgMCAwIDMuOTUgMTIuNDVWMTkuM2EwLjUgMC41IDAgMCAxLTAuNSAwLjVIMi4wNWEwLjUgMC41IDAgMCAxLTAuNS0wLjVaIi8+CiAgICA8cGF0aCBkPSJNMTUuMDUgNS44YTAuNSAwLjUgMCAwIDEgMC41LTAuNUgxNi45NWEwLjUgMC41IDAgMCAxIDAuNSAwLjVWOUgxOUEzLjQ1IDMuNDUgMCAwIDEgMjIuNDUgMTIuNDVWMTYuMzVBMy40NSAzLjQ1IDAgMCAxIDE5IDE5LjhIMTUuNTVhMC41IDAuNSAwIDAgMS0wLjUtMC41Wk0xNy40NSAxMS40VjE3LjRIMTlBMS4wNSAxLjA1IDAgMCAwIDIwLjA1IDE2LjM1VjEyLjQ1QTEuMDUgMS4wNSAwIDAgMCAxOSAxMS40WiIvPgogIDwvZz4KPC9zdmc+Cg==)](https://github.com/nobrega8/mbmap-library)

**English** · [Русский](README.ru.md)
**🌐 Project site:** [kostyk348.github.io/mbscada-rs](https://kostyk348.github.io/mbscada-rs/)


<img src="docs/img/app-en.png" alt="mbSCADA — live poll tables with quality badges, per-row sparklines and the alarm side panel" width="100%">

</div>

---

## 🧭 TL;DR

- 🖥 **Modbus Poll, but better.** Polls 01/02/03/04, writes 05/06/0F/10, per-poll slave / base-0·1 address / scaling / engineering units — and every connection gets a live traffic log with per-response turnaround.
- 🤝 **Drop-in for your existing configs.** Real Modbus Poll `.mbp` / `.mbw` files import by folder — and a byte-exact round-trip layer (`write(parse(bytes)) == bytes`, proven on real 10.5 files) keeps them intact.
- 🎨 **32 styled branches per row.** The original gives you two colour rules; here every row gets a first-match rule tree with per-branch dynamic row text («0 → Закрыт, 1 → Открыт»).
- 📈 **Trends, alarms, CSV.** Per-row sparklines, hi/hi‑hi/lo/lo‑lo alarms, blink styles — and a one-click CSV value log.
- 👁 **Parameter watch window.** Pin the registers you actually watch — or computed tags — into a floating window with big live values, alarm colours and session min/max (v1.2).
- 🧪 **Slave simulator + typed values.** The app can answer as a Modbus device — poll it with any master (or with itself): editable register grid, sine/ramp/noise auto-generation, TCP, RTU-over-TCP and — since **v1.4 — a physical COM/RS-485 line** (USB-RS485 adapter, 9600 8E1 and friends; line garbage never wedges the slave). Values display and write as **real / int / uint mixed** — float32/64 with all four word orders, 32/64-bit ints, hex/bin — with typed write modals and a per-cell dec → hex → bin display cycle (v1.3).
- 🧮 **Computed tags.** Arithmetic on your tags — `{T2 jacket} - {T1 reactor}`, `min(...)`, `pow(...)` — evaluated by the engine every scan and shown in their own table (v1.1).
- 🗄 **Journal + archive + diagnostics.** Engine events (RX/WR/ERR/SYS) appended to a log file, configurable CSV historian (change-only or interval mode), per-connection/per-poll diagnostics with reconnect counters (v1.1).
- 📡 **MQTT publishing + on-disk trend archive.** Tags publish to any MQTT 3.1.1 broker **only when they change**; every poll also appends to an on-disk trend archive — ring buffer + file, decimated range queries, CSV export (v1.9).
- 🌐 **RU/EN built in.** One switch in the toolbar flips the entire UI; docs ship in both languages.
- ⚡ **Fast & local.** A multithreaded engine (`mb-engine`) drives all connections concurrently; no telemetry, no cloud, nothing leaves the machine.
- 🎓 **Tutorial + demo project.** An interactive tour that highlights real UI elements and auto-advances once you've done the step — plus a "🚀 Demo project" button: the app raises its own slave simulator and polls itself, so live tables, rules, a computed tag and a dressed-up mimic come alive in 10 seconds (v1.5).
- 🎛 **Rules on the mimic + new widgets.** Lamps, gauges, bars and values are colored by the fired rule branch (color/text/blink) — exactly like table rows; the "State" widget shows the branch text ("OPEN/CLOSED"), trends plot the history with min/max spans, sliders write a value into a register, computed tags became a widget source, and a "Rule for register…" button sits right in the widget settings (v1.5).

<details open>
<summary><b>👀 30-second tour</b></summary>

<br>

| | |
|---|---|
| **Live tables + alarm panel** | <img src="docs/img/app-en.png" width="100%"> |
| **SCADA mimic + widgets** | <img src="docs/img/scada-en.png" width="100%"> |
| **Parameter watch window** | <img src="docs/img/watch-en.png" width="100%"> |

</details>

## ⬇ Download v1.31.0

Prebuilt installers for every platform — no Rust toolchain needed.
Grab them from [**Releases**](https://github.com/kostyk348/mbscada-rs/releases/latest):

| Platform | Files |
|---|---|
| **Windows** 10/11 x64 | NSIS installer `.exe` · `.msi` · **portable zip** (no install) |
| **Linux** x86_64 & aarch64 | `.AppImage` (runs anywhere — already no-install) · `.deb` |
| **macOS** Apple Silicon | `.dmg` · **portable zip** with the `.app` bundle (Intel Macs: build from source) |
| **OPC UA bridge** `mb-opc` | `mb-opc-linux-x64 / -arm64` · `mb-opc-windows-x64.exe` · `mb-opc-macos-arm64` (same release page) |
| **Evidence MCP server** `mb-mcp` | `mb-mcp-linux-x64 / -arm64` · `mb-mcp-windows-x64.exe` · `mb-mcp-macos-arm64` (stdio, read-only — details in [`docs/mcp-evidence.md`](docs/mcp-evidence.md)) |

> Windows: WebView2 is preinstalled on Win10/11. Linux AppImage bundles its own WebKit.
> Every release is built automatically by GitHub Actions from a `v*` tag — four runners, one commit, all platforms.

## ✨ Feature tour

### 📊 Live tables

<img src="docs/img/app-en.png" alt="Live tables: colored alarm rows, per-row sparklines and the alarm side panel" width="100%">

- Every poll is an independent **view of the address space**: own function, own register window, own scaling `×mult ÷div +offset`, own 0/1 address base.
- Values render in **Modbus-Poll-style formats**: `u16 / i16 / hex16 / bin16 / ascii16 / u16(swapped)` · `u32 / i32 / hex32` · `float32` in word orders **ABCD / CDAB / BADC / DCBA** · 64-bit `u64 / i64 / f64`.
- **Per-row sparklines** keep the last 40 samples as inline SVG — the last buffer change blinks.
- Click a row to write a value (FC 05/06 for bits, FC 16 for word arrays).

### 🚦 Rules & alarms

- Threshold alarms exactly like Modbus Poll: **hi / hi‑hi / lo / lo‑lo** with messages.
- Styling rules with **up to 32 branches per row** and operators `> ≥ < ≤ = ≠`, in-range / out-of-range, **bit test**.
- First matching branch wins — the classic «Rule 1 over Rule 2» becomes a full priority list.
- **Dynamic row text** per branch: the row label is replaced when a branch fires (state machines live in the table header).
- **Alarm side panel**: active alarms surface as cards — severity, fired-at, live value, message — acknowledge one or all, cleared alarms drop to **history** with durations, optional **beep**, and a click jumps to the table row.
- **Named word bits (v1.8)**: 16-bit WORD registers get named bits saved with the project — a live bits panel in the rule form, per-bit rule prefill, a batch «rules for every named bit» button, and a bit-chip strip in the tables grid.
- **Alarm hysteresis + dwell time (v1.9)**: a value wobbling around a setpoint no longer flaps the alarm — release requires crossing the dead band, a new level must hold for the dwell time; `hihi`/`lolo` still fire immediately so a protective trip is never delayed.
- **Enum labels in rules (v1.31.0)**: registers with an enum table (imported `.mbmap` or poll `enums`) get value dropdowns in the rule form for `=` / `≠` / in-range / out-of-range — pick `Running (2)` instead of typing the raw number (numeric inputs stay the source of truth; ordering comparisons `> ≥ < ≤` and bits stay numeric). The rules list reads `= Running (2)` / `0..2 (Off..Starting)`, an enum panel lists the values and fills the field on click (Shift-click fills the range end), and **«branches for every map value»** creates one `eq` branch per value (skipping existing ones, respecting the 32-branch limit). Supported 16-bit formats: `u16 / i16 / hex / bin / u16_swapped / i16_swapped`; signed and byte-swapped keys map to the physical u16 the engine compares (`i16` −1 → `65535`, swapped keys byte-swapped). Rules still store numeric raw values, so the project format is unchanged. Only base-register `enum_labels` are used (part enums are not merged).

### 👁 Parameter watch window (v1.2)

<img src="docs/img/watch-en.png" alt="Floating parameter watch window with big live values, alarm colors and session min/max" width="55%">

- Pin the parameters you actually watch — **any register from any poll, or computed tags** — into a floating window over the workspace (👁 Watch in the toolbar).
- Big live values in engineering units, coloured by the rule tree (alarm fg/bg carry over from the table row), session **min / max** per card, quality and «no link» markers.
- The pinned set is stored **in the project** (shared with Save/Open); the window position is remembered per workstation. Double-click a card to give it a custom caption, ✕ unpins, ⟲ resets min/max, clicking a value jumps to the table row.

### 🧪 Slave simulator & typed values (v1.3)

<img src="docs/img/slave-en.png" alt="In-app slave simulator: port, framing, editable register grid with typed view and auto-generation" width="60%">

> 📖 **Full app tutorial (RU)**: [`docs/guide-app-ru.md`](docs/guide-app-ru.md) — connections, polls, rules (incl. named word bits), tags, mimic, archive, OPC bridge.
>
> 📖 **Full simulator guide (RU)**: [`docs/guide-slave-ru.md`](docs/guide-slave-ru.md) — quick start, connecting masters, data types, dec/hex/bin display, recipes and troubleshooting. An English version is planned.

- **Both sides of the wire in one app.** The new *Slave simulator* tab serves coils / discrete / holding / input registers over Modbus TCP, RTU-over-TCP and, since **v1.4, a physical serial line** (USB-RS485 adapter: port, baud, parity, data/stop bits) — point any master at `localhost:10502`, wire it to an RS-485 bus, or poll it with mbSCADA itself.
- **Live register grid** with a typed view (u16 / i16 / hex / u32 / i32 / float CDAB·ABCD): edit a cell and the slave’s data model changes immediately; checkboxes for bit areas; the raw register bits are shown next to the typed value.
- **Auto-generation** (sine / ramp / noise with amplitude, base and period) animates the selected range, so alarm rules, trends and mimics have something realistic to chew on.
- **Typed values everywhere.** Every poll carries a data type — the quick selector sits right on the table card (one click after the `.mbp` import). Typed write modals encode the value into registers for you: float → two words with the right word order, i16 → two’s complement, hex/bin inputs accepted as `0x…`/`0b…`.
- **Per-cell display**: right-click any value to cycle dec → hex → bin (per row), or set the default for the whole poll.
- **Several devices on one server (v1.9)**: the simulator takes a list of slave IDs (`1,2,3`, up to 64), each with its own independent data map and area sizes — as in the paid «Modbus Slave»; an unknown ID stays silent like a real bus, and reads outside a configured range answer exception 02.
- **Raw monitor filters (v1.9)**: the exchange log records every request too (`FC3 addr 0 qty 4 → unit 1`) and can be narrowed by function code and slave ID, with the filter lists built from what is actually in the log.
- **UI overhaul under the hood**: tables, mimic and the journal now update in place instead of rebuilding the DOM every 300 ms — no more lag and no more double-clicks torn apart by a re-render.
- **Devices on the bus table + error simulator (v1.13)**: each slave device is a row — own ID, own address range `0..N−1`, response delay (ms) and error mode (normal / silent / exception 02); several devices can share one RS-485 line. Errors are injected per device: the master sees a late answer, silence or an exception — exactly what a commissioning engineer needs to check timeouts and retries.
- **Raw monitor tab (v1.13)**: master and slave-simulator traffic in one feed with filters by function, unit, start register and source; line garbage is shown as hex; "always on top" keeps the tab floating over the others.
- **Bus scanner (v1.13)**: probe a Slave ID range on any connection (COM / TCP / RTU-over-TCP) with a single read; responders come back with response time and a "+ poll" button.
- **Keyboard control (v1.14, extended for v1.28–v1.29)**: `Ctrl` (or `⌘` on macOS) + `1…5` switch tabs (Tables, Mimic, Slave, Monitor, Scanner), `F5` starts/stops polling, `Ctrl+S` / `Ctrl+O` save/open the project, `Ctrl+K` acknowledges all alarms, `Ctrl+=` / `Ctrl+−` / `Ctrl+0` change the UI scale (80–200 %), `Alt+L` / `Alt+R` show/hide the left/right panel, `F1` / `?` open the shortcut help (grouped by context: Global, Tables & alarms, Register map, Panels & zoom). In the Tables tab `↑ ↓ PgUp PgDn Home End` move the selected row across master, floating and slave tables, `← →` jump to the neighbouring table, `Enter` opens the write dialog for the selected row; alarm cards are reachable with `Tab` (`Enter` — jump to the row, `Space` — acknowledge). **Register-map browser**: opening the map puts focus in the search box (or on the target card when opened from the row's `ⓘ`); `/` focuses the search box (typing in search/filter fields is never intercepted), `↑ ↓` / `Home` / `End` move through the visible register cards, `Enter` opens the write dialog when the register is writable and has a live poll (otherwise selects and expands the card), `Space` (or clicking the card header) collapses/expands its description, `Tab` cycles inside the modal. **Splitters**: when focused, `← →` resize the panel in 16 px steps (`Shift` — 64 px), `Home` resets to the default width, `End` goes to the maximum allowed; `aria-valuenow/min/max` follow the width and the splitter leaves the tab order when its panel is hidden or in narrow mode. **Esc** closes the topmost overlay (row menu, map browser, help, report, write dialog, widget settings, trend, tour) and returns focus to the element that opened it; background shortcuts do not fire while any modal is open, and input fields keep normal typing. Shortcuts are exposed via `aria-keyshortcuts` and tooltips; toolbar/panel buttons show a visible `:focus-visible` ring.
- **All simultaneous alarms in the panel (v1.14)**: when several thresholds of one register are breached at once (e.g. `hi` and `hihi`), the alarm panel lists every one of them as its own card; the table row still blinks and shows only the most important level.
- **Hot-path & ergonomics audit (v1.25.0)**: engine, simulator and UI hot paths reworked — allocation-free hex frames, monotonic record ids and incremental raw-monitor reads (`raw_since` / `log_errors_since`) instead of a snapshot + HashSet dedup every tick, rows computed outside the engine lock (`Arc<Vec<Rule>>`, per-connection alarm gates), wake-up at the next due poll, `TCP_NODELAY`, blocking slave sockets with a read timeout. UI: single-flight `refresh()`, incremental alarm panel (node, focus and scroll survive), no DOM work for a hidden tables tab, filter dropdowns rebuild only on signature change, floating-table orphans dropped, keyboard navigation covers floating and slave tables (`Ctrl+1…5`), `role=tab` tabs with `aria-selected`. Ergonomics per ISA-101/HPHMI, ISA-18.2 and WCAG 2.2: alarm colour = severity (`hihi`/`lolo` red, `hi`/`lo` amber) and direction in the label, background-pulse blink instead of whole-row opacity, right-aligned Value column, `:focus-visible` ring, `prefers-reduced-motion`, ≥3:1 control borders, AA fixes for the Luna XP theme, `i18n-usage` key test.
- **AI-agent evidence pack + read-only MCP server (v1.27.0)**: the Diagnostics panel's «Export evidence (JSON)» button (Tauri command `evidence_export`, default `%TEMP%/mbscada-evidence.json`) writes `mbscada.evidence/v1` — devices classified `ok` / `degraded` / `silent` / `exception` / `off` with `last_good_ts`, `age_ms`, `stale`, `ok/err/timeouts/retries/reconnects` counters and machine-readable evidence tags, register rows with `quality` and alarm hits, the exchange log with an explicit `exception` flag, and raw connection/poll stats. A connection-wide `last_error` is attributed only to the device whose own failure is newer than its last success (matching both `conn_id` and connection name). The separate stdio MCP server `mb-mcp` (pure Rust, read-only, no network) exposes five tools — `modbus_devices`, `modbus_snapshot`, `modbus_alarms`, `modbus_exchange_log`, `modbus_comm_stats` — and re-reads the pack on every call. Reproducible scenario `chiller-stale` (units 5/6 ok, 6 `hihi` OVERHEAT, 7 silent, 8 exception 02): `cargo run -p mb-engine --example evidence_scenario -- --out ev.json`, then `mb-mcp --state ev.json`. Schema, classification table and MCP client config: [`docs/mcp-evidence.md`](docs/mcp-evidence.md).
- **Keyboard control restored and extended (v1.30.0)**: the v1.14–v1.29 keyboard layer now lives in a pure `ui/ui-keys.js` module and covers every new surface. Global: `Ctrl/⌘+1…5` tabs, `F5` start/stop, `Ctrl/⌘+S/O`, `Ctrl/⌘+K` ack all, `Ctrl/⌘+=`/`−`/`0` UI scale, **`Alt+L`/`Alt+R` toggle left/right panel**, `F1`/`?` help (now grouped by context: Global, Tables & alarms, Register map, Panels & zoom), `Esc` closes the topmost overlay and restores focus to its opener (overlay stack covers row menu, map, help, report, write dialog, widget settings, trend, modal, tour). **Register map**: focus lands in search (or on the target card from `ⓘ`), `/` jumps to search, `↑/↓/Home/End` walk visible register cards, `Enter` writes when `W` + live poll (else selects/expands), `Space` folds/unfolds a description, `Tab` wraps inside the modal, `Esc` returns to the opener; write dialog renders above the map. Splitters: `←/→` ±16 px (`Shift` ±64 px), `Home` reset, `End` max, `aria-valuenow/min/max/valuetext` updated and `tabindex=-1`/`aria-disabled` when hidden or narrow. Tables: off-by-one fixed (first `↓/Home/←/→` selects the first row; `↑/PgUp/End` the last), alarm-card `Enter`/`Space` and button activation are never swallowed. Inputs keep normal typing, background shortcuts are blocked while any overlay is open; `aria-keyshortcuts`, tooltips and visible `:focus-visible` rings added. `ui-keys.js` + 18 node tests: **84/84** total (`node --test apps/mbscada/ui/*.test.cjs`).
- **Scalable, ergonomic interface (v1.29.0)**: built-in UI scale 80–200 % — a toolbar select and `Ctrl+=` / `Ctrl+−` / `Ctrl+0`, applied as native WebView zoom (Tauri `set_ui_zoom`) and remembered per machine; resizable side panels with splitters (drag, double-click/`Home` reset, arrow keys, widths persisted), toolbar buttons to hide/show each panel, and a narrow mode (under 980 CSS px, also when zoomed 150–200 %) that auto-hides panels and opens them over the center one at a time; responsive card grid and modal caps, single-row toolbar with icon-only secondary actions below 1400 px. `ui-shell.test.cjs`: 66 node tests total.
- **mbmap register descriptions & map browser (v1.28.0)**: `.mbmap` import now keeps register `description`/`comment`, per-part descriptions/types/enums, firmware ranges and top-level map metadata in `Connection.mbmap.registers` — including skipped registers with `imported=false` and the parser's reason, and a UTF-8 BOM is accepted. The UI reads them everywhere: a **Map** button on each mapped connection and poll card opens the register-map browser (map passport, search across name/description/comment/group/parts/enums/address, group/area/access filters, sticky groups, access/type/unit/scale/write-limit chips, parts with descriptions, enum values, skipped badges, shown/skipped counts, Esc/backdrop close); live rows show description/comment in the tooltip and a focusable `ⓘ` button opens the map at that register without triggering a write; the write dialog shows access/unit/limits and description; the Check map / Device passport reports get a metadata header and per-row descriptions. Pure `ui/mbmap.js` helper + 12 node tests; 6 new Rust parser/serde tests.
- **Demo project & tour rewritten, bus-devices ergonomics (v1.26.0)**: the demo is built from a single spec (`ui/demo-spec.js`) with consistent addressing — master reads holding 0×8, the slave answers a 0×8 RW range, the sine generator writes 0..6 while SP (7) stays free for the slider — so the first poll no longer gets exception 02 (`ui/demo.test.cjs` checks coverage, writable, rule/widget addresses and WCAG AA contrast). `demoProject()` replaces the project wholesale in the order stop → apply → slaveStart → startPolling → mimic, reports a failed slave instead of claiming success, and does not drive the tour (it fires `mbscada:demo-done`). The tour opens the needed `<details>`, scrolls targets into view, snapshots `adv()` on step entry (Back no longer jumps forward, ready projects no longer fly through steps), highlights topbar buttons, dims only outside the target, closes on `Esc` and is keyboard-navigable. The first-launch overlay is replaced by a «Where to start» empty state with «🚀 Demo project» and «🎓 Take the tour». Slave simulator: `+ Device` applies a template (Healthy / Silent / Exception 02 / Slow 500 ms) and can create a 03 Holding 0×16 poll, bulk «ID range» add (`1-8, 10`), duplicate row with its polls, rename moves polls, delete asks inline and removes polls, duplicate IDs are rejected with an inline error instead of silently dropping a row, `0` is valid, and a running slave shows «changes not applied» + «Apply». Poll form: Slave ID is a select of bus devices, bounds/overlap validation, form stays open after save. `node --test` 47/47.

### 🗺 SCADA mode (mimic diagrams)

| | |
|---|---|
| <img src="docs/img/scada-en.png" width="100%"> | Editor with lamps, gauges, bars, live values and **toggle-write buttons** bound to registers — every widget configurable by double-click… plus the **alarm panel** and **traffic log** on the right |

Modbus Poll has no SCADA mode. That is the point of mbSCADA.

- **Bits on the mimic (v1.13)**: a lamp or state widget can follow a selected register bit ("Bit (0–15)"), and a button writes exactly that bit (mask XOR) instead of the whole register.
- **Manual input widget (v1.13)**: type a value, press Enter — it is written to the register; the placeholder shows the live value. Widget settings open on right-click too.

### 🧮 Computed tags, journal, archive & diagnostics (v1.1)

- **Computed (virtual) tags**: a safe arithmetic evaluator in the engine — `{tag} references`, `p<poll>:<addr>` aliases, `+ - * / % ^`, functions `min / max / avg / abs / sqrt / round / floor / ceil / pow`. Results appear in their own table above the polls (with units and error messages in place), and are archived to CSV together with the live tags.
- **Event journal to file**: the engine appends every RX / WR / ERR / SYS line (with full timestamps) to the log file configured in «Журнал и архив» — a permanent record of the exchange alongside the in-app log.
- **Configurable CSV archive**: change-only mode (a row when a value changes) or «all tags by period» mode; the file is stored in the project and automatically resumes on start.
- **Diagnostics panel**: per connection — TX/RX, errors/timeouts, **reconnects**, last/avg turnaround, time since the last successful exchange, last error; per poll — ok/err counters and its own turnaround.

- **Four UI languages and two themes** (v1.16.0): RU / EN / ES / PT — Project Fluent resources (`ui/locales/*.ftl`, FluentBundle runtime in `ui/vendor/`), a toolbar switch, browser-language detection, key parity enforced by `ui/i18n.test.cjs`; Fluent (Windows 11 dark) and Luna XP themes ride the same CSS custom properties (warm surfaces, Tahoma, square corners) — the switcher sits next to the language select, persisted in localStorage.

### 🌉 OPC UA server (`mb-opc`, v1.10.0 — pure Rust, no OpenSSL)

The same project file, served to any OPC UA client — SCADA masters, historians, MES.
The engine polls Modbus exactly like the app, and the server hands values out over `opc.tcp`:

```text
mb-opc --project my-plant.json --listen 0.0.0.0:4840
```

- **Pure Rust, no OpenSSL** (`async-opcua` 0.19): builds with the same `cargo build` as everything else. The previous crate pulled vendored OpenSSL and refused to build without a full perl/openssl-dev toolchain.
- **Values are read from the engine at `Read` time** (read-callback): no second copy, so OPC and the UI table never disagree.
- Nodes follow poll *rows*: `p<poll>_<addr>` (one node per row — 32/64-bit formats step 2/4 registers), `Boolean` for bit polls (FC1/FC2), `Double` in engineering units (`×mult ÷div +offset`) otherwise; node names are the row captions from the project. Namespace `urn:mbscada:opc`, folder `mbSCADA` under Objects.
- **Full v1.6 bridge parity, restored on the new stack**: row quality as the OPC UA status (`good → Good`, not polled yet → `Uncertain (last usable)`, exchange error → `Bad (comm failure)`); computed tags under `Computed`; connection status under `Status/<conn>/online|tx|errors`.
- **Write-back**: holding-register and coil tags (FC1/FC3) are writable — a client write is unscaled (`×mult ÷div +offset` inverted), split into words in the tag's byte order and delivered to the device as FC 05 (coil) / FC 06 (register) / FC 16 (32/64-bit multi-register). Input areas (FC2/FC4) are read-only by design. Writes resolve to the poll that actually covers the address (effective slave, robust against poll coalescing).
- CLI: `--listen` takes `host:port`, a bare port (`4840` = 0.0.0.0) or a bare host; a busy port is a clean error before the engine starts, not a crash inside the server.
- Security policy: `None`/anonymous — keep it on a trusted network.
- Ships as a standalone binary (`mb-opc-*` in every release) — next to the app or headless on a gateway.


### 🔌 MCP evidence server (`mb-mcp`, v1.27.0)

Read-only layer for AI agents: the **“Export evidence (JSON)”** button in the Diagnostics
panel (Tauri command `evidence_export`) writes an `mbscada.evidence/v1` pack — devices
(`ok` / `degraded` / `silent` / `exception` / `off`, `last_good_ts`, `stale`,
`ok/err/timeouts/errors/retries/reconnects` counters), rows with `quality` and alarms,
the frame exchange log with an explicit `exception` flag and raw statistics. A separate
stdio MCP server `mb-mcp` (pure Rust, std + serde_json only, no network, no writes)
serves it to agents through five tools: `modbus_devices`, `modbus_snapshot`,
`modbus_alarms`, `modbus_exchange_log`, `modbus_comm_stats`. Reproducible “stale Chiller 6”
scenario (units 5/6 `ok`, 6 `hihi`, 7 `silent`, 8 `exception 02`):
`cargo run -p mb-engine --example evidence_scenario -- --out ev.json`.
Schema, tool table and MCP client config: [`docs/mcp-evidence.md`](docs/mcp-evidence.md);
sample pack: [`docs/examples/evidence-chiller-stale.json`](docs/examples/evidence-chiller-stale.json).

### 📡 MQTT publishing & on-disk trend archive (v1.9.0)

- **MQTT publishing built in** (`mb-mqtt`, zero dependencies): a minimal MQTT 3.1.1 publisher (CONNECT, PUBLISH QoS 0, PINGREQ) sends a tag's scaled value to `<prefix>/<poll>/<addr>` **only when it changes** — a quiet process does not flood the broker. The engine owns the publisher, so a broker outage drops values but never blocks polling; the app has a «MQTT publishing» panel with broker/port/prefix and live status (connected / published / dropped / last error).
- **Sparkplug B mode (experimental)**: the same publisher can speak Sparkplug B — `spBv1.0/{group}/{NBIRTH|DBIRTH|NDATA|DDATA|DDEATH|NDEATH}/{edge}[/{device}]`, hand-encoded protobuf payloads (zero dependencies), birth certificates declaring every metric with an alias, data by alias, `seq`/`bdSeq`, NDEATH as the MQTT will, graceful DDEATH/NDEATH on disconnect. Enable it in the MQTT panel (mode + group/edge/device; empty device = node metrics). Limits, honestly: publish-only QoS 0, no TLS, no NCMD/DCMD subscriptions, no DataSet/Template/PropertySet, and not yet field-tested against Ignition or a certified host — interop reports welcome.
- **SunSpec presets (experimental)**: models 1 (Common), 101/103 (single/three-phase inverter, integer + scale factors) and 160 (multiple MPPT) as ready-made polls from a `SunS` base (default 40000, Common length 65/66), with point labels, `St` operating-state names and "not implemented" sentinels; plus a demo register image you can load into the slave simulator to try the preset without hardware. Polls show **raw** values with the `*_SF` registers labelled alongside (engineering value = raw × 10^SF; the engine's `sunspec::decode` applies SF programmatically). This is a commissioning preset, not a SunSpec certification, and it has not been field-tested against a certified inverter yet.
- **On-disk trend archive** (`mb-engine::archive`): values are no longer live-only — every successful poll appends `(ts, poll, addr, scaled value)` to a ring buffer (20 000 points per series by default ≈ 16 h at a 3 s scan) and an append-only file (`MBARC 1` header + 18-byte records, torn tail dropped on load, rotation at a size limit). Engine API: `archive_query` (range + decimation keeping the ends), `archive_series`, `archive_csv` for export. Off unless «Журнал и архив» is enabled.

### 💾 Save as Modbus Poll (.mbp, v1.6.0)

Every table card has a `.mbp ↓` button — the table goes back to Modbus Poll:
- **Imported from a `.mbp` and the file is still on disk?** The export is **byte-exact**: the document is re-parsed losslessly, current aliases are edited into their own row markers, and everything else — header, colours, settings blob, v5 IP string — stays byte-for-byte as Modbus Poll wrote it.
- Otherwise (polls created in the app, or a moved/deleted file) a canonical v4 table is generated: function code, notation-encoded address, aliases, scan period, slave ID.
- Not stored in the generated file (`.mbp` has no fields for them): scaling (mult/div/offset), units, alarms, computed tags — those live in the app's project JSON.

### 🔄 Auto-update (v1.7.0)

The app checks for a new release on start (silently — a banner appears only when one exists) and updates with one click:

- Official Tauri updater: manifest `latest.json` in GitHub Releases, every artifact is **minisign-signed** (public key in `tauri.conf.json`, private key in CI secrets). A tampered artifact is rejected, not installed.
- Nothing installs silently: the banner says `Version {v} is available — install now?`, you decide.
- Works for installer-based and portable installs; on Linux the updater path is AppImage (`.deb`/`.rpm` users update through the package manager).
- **Bootstrap**: v1.6.0 was built before the updater existed, so once — manually — install v1.7.0; every later release arrives automatically.

### 🖥 Native desktop look (v1.10.0)

The UI was reworked into a native desktop style (Windows 11 / Fluent) — no «web dashboard»:
flat side panels with hairline separators (VS Code / Windows Settings style), a compact one-row
toolbar and status bar, dense tables (11.5px, tabular numerals, 84px sparklines), tab line
indicators instead of boxes, always-visible 2px focus outlines. An 18-icon **Tabler outline**
set (3.34.1, MIT) replaces emoji across the toolbar, lists and the alarm panel (inline SVG
sprite — the app stays fully offline), and **IBM Plex Mono** ships bundled (`ui/fonts/*.woff2`),
so registers, addresses and the journal render identically on every machine.

### 🤝 Modbus Poll compatibility

- **Import** of `.mbp` (single window) and `.mbw` (workspace with the window list) — one by one or by folder.
- **Import of mbmap register maps** (`*.mbmap.json`, version 2 of the open [mbmap](https://github.com/nobrega8/mbmap-library) format): the registers of a device map become polls (neighbouring registers of one area and format share a poll, labels from the names, scale, offset and unit carried over). Full v2 coverage since v1.15: every byte/word order of spec §6 decodes **and writes back** (little `int16`/`int32`/`uint32`/`int64`/`uint64`/`float64`, swapped ASCII strings), `bool` with `bit` and one-bit fields become named bits of the row (the bitstrip), `parts` name the rows of a string block and the bits of a `uint16` word, `read_alone`/`read_group` and the device's own `max_read_registers`/`max_read_bits` shape the polls, and `protocol`/`baudrate`/`parity`/`databits`/`stopbits` carry into the import connection. Since **v1.28.0** register `description`/`comment`, `parts` descriptions/enums and top-level map metadata (`description`, `notes`, `vendor_website`, `revision`, `revised`, `firmware`, `source`) are preserved in `Connection.mbmap.registers` and shown in the register-map browser, row tooltips, write dialog and map-check reports; skipped registers are kept with `imported=false` and the reason (UTF-8 BOM accepted). Still left out, and named in the console: `scale_factor` registers, bit fields wider than one bit, parts of 32/64-bit words.
- **Byte-exact round-trip** (`mbp_doc`): the file is segmented (`head` / row records / closing marker) and reassembled **bit-for-bit**; editing an alias touches nothing else. Verified byte-exactly against a private real-file corpus produced by Modbus Poll 10.5 (7 files, RU aliases, UTF‑16 markers); CI runs the same test on a public synthetic corpus.
- Format, multiplier, address base, aliases and colours carry over into polls; imported polls bind to **your own connections** (host:port match first, else the first one) — no connections are silently pulled from the files. Each connection carries a default **slave ID** that its polls inherit (a poll may still override it).

<details>
<summary><b>📐 Real corpus layout (reverse-engineered)</b></summary>

```text
[head]                     magic v4=7000 (v5=10010), IP marker (v5), [144][func][addr][qty]
[row record] × qty         marker FF FE FF + len + UTF-16LE alias → PAD 55555555
                           + 6× colour u32 (FF000000 AVG) + zeros
[last row + settings]      the last row's gap holds the settings blob & tail
                           [period][slave][1][0][0][…]
[closing marker]           final empty marker FF FE FF 00 + trailer bytes
```

</details>

## 🚀 Getting started

### Install

Download an installer for your OS from [**Releases**](https://github.com/kostyk348/mbscada-rs/releases/latest) (see the table above), install — and run `mbSCADA`.

### Build from source

**Requirements:** [Rust](https://rustup.rs/) 1.85+, Windows (WebView2 is preinstalled on Win10/11), or Linux with `libudev-dev pkg-config libwebkit2gtk-4.1-dev` for GUI work.

```bash
git clone https://github.com/kostyk348/mbscada-rs.git
cd mbscada-rs
cargo test                # 163 tests (150 Rust + 13 UI node tests)

# demo slave (no hardware needed): serves registers on 127.0.0.1:502
cargo run -p mb-sim --example demo_server -- 502

# the app (Tauri 2), raw binary
cargo build --release -p mbscada
# → target/release/mbscada

# or full installers for your current OS
cargo install tauri-cli --version '^2'
cargo tauri build
```

Launch `mbSCADA`, «Импорт папки…» your `.mbp` folder and hit **Старт** — real Modbus Poll windows appear as polls and start flowing.

## 🏗 Architecture

```text
┌────────────────────────────────────────────────────────────────────┐
│                    Tauri 2 desktop shell (Rust)                    │
│  src-tauri: dialogs, project JSON, CSV append, engine restarts     │
├────────────────────────────────────────────────────────────────────┤
│  UI (vanilla JS)                                                   │
│  tables · rules (32) · SCADA editor · watch window · traffic log   │
├────────────────────────────────────────────────────────────────────┤
│  crates/                                                           │
│  mb-proto    PDU encode/decode · MBAP · RTU+CRC · ASCII ':'+LRC     │
│  mb-format   .mbp/.mbw parser → lossless MbpDoc → semantic Table    │
│  mb-engine   multithreaded poller: TCP · RTU-serial · RtuOverTcp    │
│              · Ascii-serial · AsciiOverTcp, rules, alarms, trends  │
│              · CSV + on-disk archive · MQTT publishing             │
│  mb-sim      slave simulator, multi-slave bank (+ demo_server)     │
│  mb-opc      OPC UA server: project JSON → opc.tcp, write-back     │
│  mb-mqtt     minimal MQTT 3.1.1 publisher (change-only, QoS 0)     │
│  mb-wasm     browser HMI: engine logic as wasm32 (import, codec,   │
│              mbmap, expr, PDU) — runs on XP via Firefox 52 ESR     │
└────────────────────────────────────────────────────────────────────┘
```

The browser build (`crates/mb-wasm` + `apps/mb-wasm-demo`) is a single self-contained
HTML page with the engine inside: import `.mbp`/`.mbw`/`.mbmap.json`, decode registers
with every byte/word order, drive a Modbus gateway over WebSocket (binary MBAP frames).
No install at all — see [docs/mb-wasm.md](docs/mb-wasm.md).

## 🗺 Roadmap

- ✅ Modbus/TCP, RTU, RTU-over-TCP transports with per-connection traffic log (v0.1)
- ✅ Import `.mbp`/`.mbw` by file and by folder (v0.1)
- ✅ 32-branch styled rules + dynamic row text — UI and engine (v0.2)
- ✅ Display formats through 64-bit: hex32 / ascii16 / u16‑swapped / u64 / i64 / f64 (v0.3)
- ✅ Byte-exact `.mbp` round-trip on a real corpus (v0.4)
- ✅ Modbus ASCII framing + ASCII serial & over-TCP transports (v0.4)
- ✅ Per-row sparklines + CSV value log (v0.4)
- ✅ In-place editing of connections / polls / rules; per-connection default slave ID; imports bound to your own connections (v1.0)
- ✅ Prebuilt release bundles: Windows x64, Linux x86_64 + aarch64, macOS Intel + Apple Silicon (v1.0)
- ✅ Alarm side panel (ack, history, sound, jump-to-row) + SCADA gauge / toggle-write widgets (v1.1)
- ✅ One-click RU/EN UI switch, bilingual docs, refreshed screenshots (v1.1)
- ✅ Computed tags: safe expression engine + own table + editor (v1.1)
- ✅ Engine event journal to a log file; configurable CSV historian (change-only / interval) that resumes on start (v1.1)
- ✅ Diagnostics panel: per-poll ok/err stats, reconnect counters, last-success age (v1.1)
- ✅ Fix: SCADA gauge colored arc overflowed the widget border (v1.1)
- ✅ Fix: SCADA gauge arc swept the wrong way above half-scale — SVG large-arc flag on a ≤180° sweep (v1.5.1)
- ✅ Production-grade alarm panel: colored severity chips (CRIT/HIGH/LOW) next to the value, severity-first sorting, re-alert on level escalation, unacknowledged-critical dot pulse, info level is silent (v1.5.2)
- ✅ Fix: Windows shortcut kept the old icon after an in-place upgrade — the installer now flushes the shell icon cache (SHChangeNotify via an NSIS hook) (v1.5.2)
- ✅ OPC UA bridge `mb-opc`: serves an mbSCADA project over opc.tcp — every poll row and computed tag as a variable with quality and source timestamps, connection status (online/tx/errors) (v1.6.0)
- ✅ Poll coalescing: neighbouring polls merge into wider Modbus transactions — fewer round-trips per cycle, protocol-limit aware, grids checked for 32-bit formats (v1.6.0)
- ✅ Save as Modbus Poll: `.mbp ↓` on every table card — byte-exact for imported tables (only alias markers rebuilt), canonical v4 generation otherwise (v1.6.0)
- ✅ Auto-update: signed Tauri updater, silent check on start, one-click install (v1.7.0)
- ✅ Named word bits + bit rules: named bits saved with the project, live bit-chip strip, batch «rules for every named bit» (v1.8.0)
- ✅ MQTT publishing: change-only tag publishing to any MQTT 3.1.1 broker; broker outages never block polling (v1.9.0)
- ✅ On-disk trend archive: ring buffer + append-only file per series, decimated range queries, CSV export (v1.9.0)
- ✅ Multi-slave simulator bank (up to 64 IDs, per-device areas) + raw monitor with FC / unit filters (v1.9.0)
- ✅ Reconnect backoff (200 ms → 5 s, ±20 % jitter) + one-shot fast read retry (v1.9.0)
- ✅ Alarm hysteresis and dwell time — no more flapping around a setpoint (v1.9.0)
- ✅ OPC UA server rewritten on `async-opcua` — no vendored OpenSSL (v1.9.0)
- ✅ OPC UA full bridge parity: write-back (FC 05/06/16), quality → status, `Computed`/`Status` folders (v1.10.0)
- ✅ OPC UA e2e through a real OPC UA client: values, quality, write-back — the old handshake deadlock is gone (v1.10.0)
- ✅ Native desktop UI pass: Windows 11 / Fluent look, Tabler icons instead of emoji, IBM Plex Mono bundled (v1.10.0)
- ✅ Fix: CI got `timeout-minutes: 30` — a hanging e2e can no longer burn the six-hour job limit (v1.6.0)
- ⚠ Attempted fix, reverted: auto-generating the OPC UA certificate deadlocked the first tag read on the old stack — made moot by the v1.9.0 rewrite on `async-opcua` (v1.6.0)
- ✅ Fix: e2e write-back assertion rebuilt the u32 in the wrong word order (v1.6.0)
- ⬜ Dark/light UI theme
- ⬜ Search box on the live tables (filter rows by label/value)
- ⬜ Per-row trend window (bigger than a sparkline)
- ⬜ OPC UA bridge: signed/encrypted endpoints (write-through is already in)
- ⬜ Spike: egui frontend on a branch — evaluate against the Tauri UI, no decision yet

## 💡 Ideas worth building next

A shortlist of what would move the project most (roughly in order):

1. **Trend window per row** — a proper chart with zoom/pan on top of the sparkline ring buffer; the engine already keeps history, only the UI is missing.
2. **OPC UA security** — Basic256Sha256 endpoints with user/password tokens (the server currently runs policy `None`/anonymous).
3. **Lua/expr scripting for computed tags** — today the expression engine is read-only math; user-defined functions would open SCADA logic (blocks, counters, hysteresis).
4. **Alarm history export + archiving to the CSV historian** — alarms exist in the panel but not in the log files.
5. **Import from hardware** — device scan (FC43/14 device ID) and auto-generation of a poll skeleton from a PLC's address map.
6. **Headless service mode for the app engine** — `mbscada --service project.json`: the desktop engine and `mb-opc` converge into one daemon with metrics.
7. **egui spike** — one vertical slice (live table) rebuilt in egui on a `spike/egui` branch to compare memory, latency and packaging; no migration decision until the spike numbers exist.

## ⁇ FAQ

**Is this a Modbus Poll rip-off?**
No. This is a **clean-room** implementation: the wire protocol is public spec, and the `.mbp` layout was learned from byte-level analysis of files produced by Modbus Poll 10.5 — no proprietary source code was touched.

**What "byte-exact round-trip" means for me?**
Your Modbus Poll files go in, everything else comes back identical. mbSCADA can edit aliases without regenerating the whole file, so unedited bytes stay exactly as Modbus Poll wrote them.

**Does it talk to my devices today?**
TCP / RTU / RTU-over-TCP are production paths with integration tests. ASCII framing and its serial / over-TCP transports are implemented and unit-tested; wire-side integration testing on real devices is on the roadmap.

**Why Rust?**
One executable, no runtime, memory-safe poller — and the whole engine is testable headlessly (see `cargo test`).

## 👥 Contributors

- **[nobrega8](https://github.com/nobrega8)** — author of the open [mbmap](https://github.com/nobrega8/mbmap-library) register-map format and of the mbmap import in mbSCADA ([PR #52](https://github.com/kostyk348/mbscada-rs/pull/52)); v1.15.0 completes the v2 coverage on top of it: byte/word orders, bit fields, `parts`, connection defaults.
- **[Konstantin](https://github.com/kostyk348)** — author and maintainer.

## 🤝 Contributing

Issues and PRs welcome. The engine is test-first: `crates/mb-engine`, `crates/mb-format` / `crates/mb-proto` all have unit suites covering Tauri-free paths — start there.

<div align="center">

<img src="assets/mascot.png" alt="mbSCADA mascot" width="120">

**mbSCADA** — Modbus Poll for people who also want SCADA.

[Download](https://github.com/kostyk348/mbscada-rs/releases/latest) · [Build it](#-getting-started) · [Roadmap](#-roadmap) · [License (MITPA-1.3)](LICENSE)

</div>

## Contributing

- **[Good first issues](https://github.com/kostyk348/mbscada-rs/labels/good%20first%20issue)** — scoped tasks with the acceptance
  criteria written down, sized for one sitting.
- **[Discussions](https://github.com/kostyk348/mbscada-rs/discussions)** — questions, ideas and "how do I…"; issues are for bugs.
- **[CONTRIBUTING.md](CONTRIBUTING.md)** — how to build, test and submit a change.
- **[SECURITY.md](SECURITY.md)** — private reporting for vulnerabilities (never a public issue).

Pull requests are reviewed against one rule: the description must say **what problem** it solves and
**how it was verified** — a CI link or a pasted command output.

## 💬 Feedback wanted

The Modbus commissioning core is tested; the OPC UA and MQTT bridges are experimental. Field feedback is especially welcome: which OPC UA clients you use, which security profiles you need, MQTT topic/QoS/Sparkplug expectations, register maps that break tools. Open an issue or write to lain90269@gmail.com.
