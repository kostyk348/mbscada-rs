//! mbSCADA desktop shell (Tauri v2).
//!
//! Config-driven, Modbus Poll style. The UI owns connections / poll definitions
//! (your own addresses) / styling rules / computed tags / logging & archive
//! settings and pushes them here; `mb-engine` does the polling. This crate
//! only exposes commands — no polling logic.

use mb_engine::{ComputedTag, Connection, Engine, EngineCfg, Poll, Rule, Snapshot};
use mb_sim::net::BankServer;
use mb_sim::{DataSizes, Sim, SimBank};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Cfg {
    connections: Vec<Connection>,
    polls: Vec<Poll>,
    rules: Vec<Rule>,
    #[serde(default)]
    computed: Vec<ComputedTag>,
    #[serde(default)]
    logfile: LogCfg,
    #[serde(default)]
    archive: ArchiveCfg,
    #[serde(default)]
    mqtt: MqttCfgDto,
}

/// Настройки MQTT-публикатора (отзыв: «MQTT в базовой программе»).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct MqttCfgDto {
    #[serde(default)]
    enabled: bool,
    #[serde(default = "def_mqtt_host")]
    host: String,
    #[serde(default = "def_mqtt_port")]
    port: u16,
    #[serde(default = "def_mqtt_client")]
    client_id: String,
    #[serde(default = "def_mqtt_prefix")]
    topic_prefix: String,
    /// "plain" (default) or "sparkplug" (experimental Sparkplug B).
    #[serde(default = "def_mqtt_mode")]
    mode: String,
    #[serde(default = "def_mqtt_group")]
    group_id: String,
    #[serde(default = "def_mqtt_edge")]
    edge_node_id: String,
    /// Empty = node metrics (NDATA); set = device metrics (DDATA).
    #[serde(default)]
    device_id: String,
}

fn def_mqtt_host() -> String {
    "127.0.0.1".into()
}
fn def_mqtt_port() -> u16 {
    1883
}
fn def_mqtt_client() -> String {
    "mbscada".into()
}
fn def_mqtt_prefix() -> String {
    "mbscada".into()
}
fn def_mqtt_mode() -> String {
    "plain".into()
}
fn def_mqtt_group() -> String {
    "mbSCADA".into()
}
fn def_mqtt_edge() -> String {
    "mbscada".into()
}

impl Default for MqttCfgDto {
    fn default() -> Self {
        Self {
            enabled: false,
            host: def_mqtt_host(),
            port: def_mqtt_port(),
            client_id: def_mqtt_client(),
            topic_prefix: def_mqtt_prefix(),
            mode: def_mqtt_mode(),
            group_id: def_mqtt_group(),
            edge_node_id: def_mqtt_edge(),
            device_id: String::new(),
        }
    }
}

/// Engine event log (journal) file settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct LogCfg {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    path: String,
}

impl Default for LogCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            path: String::new(),
        }
    }
}

/// CSV data archive (historian) settings; the frontend appends rows through
/// the `csv_log` command, these fields only persist the configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArchiveCfg {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    path: String,
    /// Write interval for "all values" mode, seconds.
    #[serde(default = "def_arc_interval")]
    interval_s: u32,
    /// true = write every tag every `interval_s`; false = only changed rows.
    #[serde(default)]
    all_values: bool,
}

fn def_arc_interval() -> u32 {
    5
}

impl Default for ArchiveCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            path: String::new(),
            interval_s: def_arc_interval(),
            all_values: false,
        }
    }
}

#[derive(Default)]
struct AppState {
    cfg: Mutex<Cfg>,
    engine: Mutex<Option<Engine>>,
    /// Накопительная история «Сырого монитора» (отзыв v1.13.1).
    mon: Mutex<MonHist>,
}

// ------------------------------------------------------------------ slave --
// In-app slave simulator: the app answers as a Modbus device so both sides
// of a setup can be emulated (the master polls devices; the slave panel
// serves registers that any master — including this app — can read/write).

/// Running in-app slave.
#[derive(Default)]
struct SlaveState {
    run: Mutex<Option<SlaveRun>>,
}

/// One active slave transport: a TCP listener (MBAP or RTU-over-TCP) or a
/// physical serial line. The device state (`sim`) is shared with the slave
/// panel editor and the auto-generator either way.
struct SlaveRun {
    /// Несколько slave-устройств: unit → своя карта данных (отзыв: «часто нужно
    /// несколько slave устройств», «диапазоны регистров»).
    bank: Arc<Mutex<SimBank>>,
    /// Одиночное устройство физической линии (serial): SerialServer работает
    /// с одним `Sim`, поэтому на COM-порту банк ограничен одним unit'ом.
    serial_sim: Option<Arc<Mutex<Sim>>>,
    /// Все unit'ы этого запуска (первый — основной).
    units: Vec<u8>,
    tcp: Option<BankServer>,
    serial: Option<mb_sim::net::SerialServer>,
    /// "tcp" | "rtutcp" | "serial"
    mode: String,
    unit: u8,
    /// Status-line text: `0.0.0.0:10502` or `COM3 @ 9600 8E1`.
    desc: String,
    /// Raw-монитор обмена slave-сервера (кадры RX/TX, v1.10 — отзыв).
    log: Option<mb_sim::net::SimLog>,
    /// TCP bind port (for the restart-if-changed check; 0 in serial mode).
    port: u16,
    /// Serial settings as requested (None in TCP modes).
    serial_cfg: Option<SlaveSerialDto>,
    /// Конфигурация устройств (размеры + error simulator) для проверки «не изменилось».
    cfgs: Vec<SlaveUnitDto>,
}

impl SlaveRun {
    fn stop(&self) {
        if let Some(s) = &self.tcp {
            s.stop();
        }
        if let Some(s) = &self.serial {
            s.stop();
        }
    }

    /// True when a Start request repeats the currently running settings
    /// (idempotent no-op). Anything different means: restart the transport.
    fn matches(&self, port: u16, units: &[u8], mode: &str, serial: Option<&SlaveSerialDto>, cfgs: &[SlaveUnitDto]) -> bool {
        self.mode == mode
            && self.units == units
            && (mode == "serial" || self.port == port)
            && self.serial_cfg.as_ref() == serial
            && self.cfgs == cfgs
    }
}

#[derive(Debug, Clone, Serialize)]
struct SlaveStatus {
    running: bool,
    addr: String,
    unit: u8,
    /// Все обслуживаемые slave ID (для панели устройств).
    units: Vec<u8>,
    /// Legacy mirror of `mode == "rtutcp"` (v1.3 UI used a bool).
    rtu: bool,
    mode: String,
    clients: usize,
}

/// Serial line settings coming from the slave panel UI.
///
/// The frontend sends camelCase (`dataBits` / `stopBits`). Tauri renames the
/// top-level command arguments, but nested structs follow plain serde rules —
/// without the explicit `rename_all` every serial Start failed with
/// `missing field data_bits` (the v1.4.0 "serial slave never starts" bug).
/// All fields default so a missing key degrades to a Modbus-standard line
/// (9600 8E1) instead of a hard error; an empty `port` is still rejected.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlaveSerialDto {
    #[serde(default)]
    port: String,
    #[serde(default = "def_baud")]
    baud: u32,
    /// "N" | "E" | "O"
    #[serde(default = "def_parity")]
    parity: String,
    #[serde(default = "def_data_bits")]
    data_bits: u8,
    #[serde(default = "def_stop_bits")]
    stop_bits: u8,
}

fn def_baud() -> u32 {
    9600
}
fn def_parity() -> String {
    "E".into()
}
fn def_data_bits() -> u8 {
    8
}
fn def_stop_bits() -> u8 {
    1
}

fn slave_status_of(run: Option<&SlaveRun>) -> SlaveStatus {
    match run {
        Some(r) => SlaveStatus {
            running: true,
            addr: r.desc.clone(),
            unit: r.unit,
            units: r.units.clone(),
            rtu: r.mode == "rtutcp",
            mode: r.mode.clone(),
            clients: r.tcp.as_ref().map(|s| s.clients()).unwrap_or(0),
        },
        None => SlaveStatus {
            running: false,
            addr: String::new(),
            unit: 1,
            units: Vec::new(),
            rtu: false,
            mode: String::new(),
            clients: 0,
        },
    }
}

/// Размеры областей симулятора — диапазоны адресов, как «Address range»
/// в платном Modbus Slave. Умолчание — полная карта 65536.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlaveSizesDto {
    #[serde(default = "def_area_size")]
    coils: usize,
    #[serde(default = "def_area_size")]
    discrete: usize,
    #[serde(default = "def_area_size")]
    holding: usize,
    #[serde(default = "def_area_size")]
    input: usize,
}

fn def_area_size() -> usize {
    65536
}

/// Диапазон регистров устройства («опросы слейв», п. 8): область, начало,
/// количество и доступ. Coils/holding могут быть RW; input/discrete — только
/// чтение (поле writable у них игнорируется движком).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlaveRangeDto {
    /// "coils" | "discrete" | "holding" | "input"
    area: String,
    #[serde(default)]
    start: u16,
    #[serde(default = "def_range_qty")]
    qty: u16,
    #[serde(default)]
    writable: bool,
}

fn def_range_qty() -> u16 {
    1
}

/// Устройство на шине (отзыв v1.13): свой ID, размер областей и error simulator —
/// задержка ответа, молчание, принудительный exception. С v1.19 — ещё и
/// разметка диапазонов по областям (мастер-подобные «опросы слейв»).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SlaveUnitDto {
    unit: u8,
    /// Размер областей данных этого устройства (по умолчанию — общий `sizes`).
    #[serde(default)]
    size: Option<u32>,
    #[serde(default)]
    delay_ms: u16,
    #[serde(default)]
    silent: bool,
    /// Код принудительного exception (1..=11); 0/None — норма.
    #[serde(default)]
    exc: Option<u8>,
    /// Диапазоны валидных адресов по областям (пусто → вся область 0..size).
    #[serde(default)]
    ranges: Vec<SlaveRangeDto>,
}

impl SlaveUnitDto {
    fn sizes(&self, fallback: DataSizes) -> DataSizes {
        match self.size {
            Some(n) => DataSizes::uniform((n as usize).clamp(1, 65536)),
            None => fallback,
        }
    }
    fn apply(&self, sim: &mut Sim) {
        sim.delay_ms = self.delay_ms;
        sim.silent = self.silent;
        sim.force_exc = self.exc.filter(|x| (1..=11).contains(x));
    }
    fn to_ranges(&self) -> Option<mb_sim::AreaRanges> {
        if self.ranges.is_empty() {
            return None;
        }
        let mut r = mb_sim::AreaRanges::default();
        for x in &self.ranges {
            let spec = mb_sim::RangeSpec { start: x.start, qty: x.qty.max(1), writable: x.writable };
            match x.area.as_str() {
                "coils" => r.coils.push(spec),
                "discrete" => r.discrete.push(spec),
                "holding" => r.holding.push(spec),
                "input" => r.input.push(spec),
                _ => {}
            }
        }
        Some(r)
    }
}

impl SlaveSizesDto {
    fn to_sizes(self) -> DataSizes {
        DataSizes {
            coils: self.coils.clamp(1, 65536),
            discrete: self.discrete.clamp(1, 65536),
            holding: self.holding.clamp(1, 65536),
            input: self.input.clamp(1, 65536),
        }
    }
}

/// Максимум устройств в одном банке: защита от случайного «0,1,2,…,247» с
/// тысячами аллокаций по 65536 слов.
const MAX_SLAVE_UNITS: usize = 64;

/// Start the in-app slave simulator (idempotent while running).
/// `mode`: "tcp" | "rtutcp" | "serial" (physical COM/RS-485 line).
/// `units` — список slave ID (несколько устройств на одном сервере);
/// `sizes` — размеры областей (диапазоны адресов).
#[tauri::command]
fn slave_start(
    slave: State<SlaveState>,
    port: u16,
    unit: u8,
    units: Option<Vec<u8>>,
    sizes: Option<SlaveSizesDto>,
    mode: String,
    serial: Option<SlaveSerialDto>,
    unit_cfg: Option<Vec<SlaveUnitDto>>,
) -> Result<SlaveStatus, String> {
    let area = sizes.map(|s| s.to_sizes()).unwrap_or_default();
    // Устройства на шине (v1.13): либо подробный список unit_cfg (размер + error
    // simulator на устройство), либо прежний список ID с общим размером.
    let mut cfgs: Vec<SlaveUnitDto> = unit_cfg
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.unit <= 247)
        .collect();
    cfgs.sort_by_key(|c| c.unit);
    cfgs.dedup_by_key(|c| c.unit);
    let list: Vec<u8> = if cfgs.is_empty() {
        let mut l: Vec<u8> = units.unwrap_or_default().into_iter().filter(|u| *u <= 247).collect();
        if l.is_empty() {
            l.push(unit);
        }
        l.sort_unstable();
        l.dedup();
        for u in &l {
            cfgs.push(SlaveUnitDto { unit: *u, size: None, delay_ms: 0, silent: false, exc: None, ranges: Vec::new() });
        }
        l
    } else {
        cfgs.iter().map(|c| c.unit).collect()
    };
    if list.len() > MAX_SLAVE_UNITS {
        return Err(format!("слишком много устройств: {} (максимум {MAX_SLAVE_UNITS})", list.len()));
    }
    let primary = list[0];

    let mut g = slave.run.lock().map_err(|_| "lock".to_string())?;
    if let Some(r) = g.as_ref() {
        if r.matches(port, &list, &mode, serial.as_ref(), &cfgs) {
            return Ok(slave_status_of(Some(r)));
        }
        // Settings changed while running — restart the transport with the
        // new ones instead of silently keeping the old line (v1.4.2).
        if let Some(old) = g.take() {
            old.stop();
        }
    }

    let bank_struct = {
        let mut b = SimBank::new();
        for c in &cfgs {
            // Диапазоны (п. 8): заданы — устройство валидно только в них и
            // пишет только в RW-диапазоны; не заданы — прежняя полная область.
            let sim = match c.to_ranges() {
                Some(r) => b.add_unit_layout(c.unit, c.sizes(area), r),
                None => b.add_unit(c.unit, c.sizes(area)),
            };
            c.apply(sim);
        }
        b
    };
    let simlog = mb_sim::net::new_sim_log();

    let (bank, serial_sim, tcp, serialsrv, desc, serial_cfg) = match mode.as_str() {
        "serial" => {
            let d = serial.ok_or("не заданы параметры COM-порта")?;
            if d.port.trim().is_empty() {
                return Err("не выбран COM-порт — выберите порт в панели и нажмите ⟳ Обновить, если адаптер появился недавно".into());
            }
            let p = mb_sim::net::SerialParams {
                port: d.port.clone(),
                baud: d.baud,
                parity: d.parity.chars().next().unwrap_or('E'),
                data_bits: d.data_bits,
                stop_bits: d.stop_bits,
            };
            // v1.13 (отзыв): одна шина RS-485 — несколько slave-устройств (банк),
            // у каждого свой ID, диапазон и error simulator.
            let bank = Arc::new(Mutex::new(bank_struct));
            let srv = mb_sim::net::serve_serial_bank_monitored(Arc::clone(&bank), &p, Some(Arc::clone(&simlog)))
                .map_err(|e| e.to_string())?;
            let desc = srv.desc.clone();
            (bank, None, None, Some(srv), desc, Some(d))
        }
        _ => {
            let bind = format!("0.0.0.0:{port}");
            let rtu = mode == "rtutcp";
            let server = if rtu {
                mb_sim::net::serve_bank_rtu_monitored(bank_struct, &bind, Some(Arc::clone(&simlog)))
            } else {
                mb_sim::net::serve_bank_monitored(bank_struct, &bind, Some(Arc::clone(&simlog)))
            }
            .map_err(|e| format!("порт {port} занять не удалось: {e}"))?;
            let desc = server.addr.to_string();
            let shared = Arc::clone(&server.bank);
            (shared, None, Some(server), None, desc, None)
        }
    };

    let st = SlaveStatus {
        running: true,
        addr: desc.clone(),
        unit: primary,
        units: list.clone(),
        rtu: mode == "rtutcp",
        mode: mode.clone(),
        clients: 0,
    };
    *g = Some(SlaveRun {
        bank,
        serial_sim,
        units: list,
        tcp,
        serial: serialsrv,
        mode,
        unit: primary,
        desc,
        port,
        serial_cfg,
        cfgs,
        log: Some(simlog),
    });
    Ok(st)
}

/// Строка raw-монитора slave-сервера (кадр запроса/ответа).
#[derive(Clone, Serialize)]
struct SlaveLogDto {
    ts_ms: u64,
    dir: String,
    func: Option<u8>,
    unit: Option<u8>,
    ok: bool,
    text: String,
}

/// Raw-монитор обмена slave-сервера: последние до 500 кадров, новые первыми.
/// UI сам фильтрует по функции и unit и диффит по верхней строке.
#[tauri::command]
fn slave_log(slave: State<SlaveState>) -> Vec<SlaveLogDto> {
    let g = slave.run.lock().map_err(|_| "lock".to_string()).ok();
    let Some(run) = g.as_deref().and_then(|g| g.as_ref()) else {
        return Vec::new();
    };
    let Some(log) = run.log.as_ref() else {
        return Vec::new();
    };
    let Ok(buf) = log.lock() else {
        return Vec::new();
    };
    buf.iter()
        .take(500)
        .map(|e| SlaveLogDto {
            ts_ms: e.ts_ms,
            dir: e.dir.to_string(),
            func: e.func,
            unit: e.unit,
            ok: e.ok,
            text: e.text.clone(),
        })
        .collect()
}

/// Строка объединённого сырого монитора (мастер + slave-симулятор, отзыв v1.13).
/// С v1.19 — только фактические байты кадров (п. 7): `hex` непуст у кадров,
/// `text` остаётся для системных строк (таймаут, молчание, мусор линии).
#[derive(Clone, Serialize)]
struct RawMonDto {
    src: String,
    ts_ms: u64,
    dir: String,
    func: Option<u8>,
    unit: Option<u8>,
    addr: Option<u16>,
    ok: bool,
    text: String,
    #[serde(default)]
    hex: String,
}

/// Начальный адрес регистра из текста строки: «addr=10», «addr 10», «@10».
fn addr_from_text(t: &str) -> Option<u16> {
    let i = t.find("addr")?;
    let rest = t[i + 4..].trim_start_matches(|c: char| c == '=' || c == ' ');
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Stop the slave simulator and release the port.
#[tauri::command]
fn slave_stop(slave: State<SlaveState>) -> Result<(), String> {
    let mut g = slave.run.lock().map_err(|_| "lock".to_string())?;
    if let Some(r) = g.take() {
        r.stop();
    }
    Ok(())
}

#[tauri::command]
fn slave_status(slave: State<SlaveState>) -> SlaveStatus {
    let g = slave.run.lock().ok();
    let r = g.as_deref().and_then(|inner| inner.as_ref());
    slave_status_of(r)
}

/// Чтение сырых регистров/битов одного устройства банка.
fn read_from_sim(sim: &Sim, area: &str, start: u16, qty: u16) -> Result<Vec<u16>, String> {
    let a = start as usize;
    let n = qty as usize;
    let end = a.checked_add(n).ok_or("вне диапазона")?;
    match area {
        "holding" => Ok(sim.holding.get(a..end).ok_or("вне диапазона")?.to_vec()),
        "input" => Ok(sim.input.get(a..end).ok_or("вне диапазона")?.to_vec()),
        "coils" => Ok(sim
            .coils
            .get(a..end)
            .ok_or("вне диапазона")?
            .iter()
            .map(|b| *b as u16)
            .collect()),
        "discrete" => Ok(sim
            .discrete
            .get(a..end)
            .ok_or("вне диапазона")?
            .iter()
            .map(|b| *b as u16)
            .collect()),
        other => Err(format!("неизвестная область {other}")),
    }
}

/// Запись сырых регистров/битов одного устройства банка.
fn write_to_sim(sim: &mut Sim, area: &str, start: u16, values: &[u16]) -> Result<(), String> {
    let a = start as usize;
    let n = values.len();
    let end = a.checked_add(n).ok_or("вне диапазона")?;
    match area {
        "holding" => sim
            .holding
            .get_mut(a..end)
            .ok_or("вне диапазона")?
            .copy_from_slice(values),
        "input" => sim
            .input
            .get_mut(a..end)
            .ok_or("вне диапазона")?
            .copy_from_slice(values),
        "coils" => {
            let dst = sim.coils.get_mut(a..end).ok_or("вне диапазона")?;
            for (d, v) in dst.iter_mut().zip(values.iter()) {
                *d = *v != 0;
            }
        }
        "discrete" => {
            let dst = sim.discrete.get_mut(a..end).ok_or("вне диапазона")?;
            for (d, v) in dst.iter_mut().zip(values.iter()) {
                *d = *v != 0;
            }
        }
        other => return Err(format!("неизвестная область {other}")),
    }
    Ok(())
}

/// Read raw registers/bits of one simulated device (`unit` выбирает устройство
/// банка; `None` — устройство по умолчанию).
#[tauri::command]
fn slave_read(
    slave: State<SlaveState>,
    unit: Option<u8>,
    area: String,
    start: u16,
    qty: u16,
) -> Result<Vec<u16>, String> {
    let g = slave.run.lock().map_err(|_| "lock".to_string())?;
    let run = g.as_ref().ok_or("slave не запущен")?;
    let u = unit.unwrap_or(run.unit);
    if let Some(sim) = run.serial_sim.as_ref() {
        if u != run.unit {
            return Err(format!("на COM-линии доступно одно устройство (unit {})", run.unit));
        }
        let sim = sim.lock().map_err(|_| "lock".to_string())?;
        return read_from_sim(&sim, &area, start, qty);
    }
    let bank = run.bank.lock().map_err(|_| "lock".to_string())?;
    let sim = bank
        .get(u)
        .ok_or_else(|| format!("устройство {u} не сконфигурировано"))?;
    read_from_sim(sim, &area, start, qty)
}

/// Write raw registers/bits of one simulated device (used by the slave panel
/// editor and the auto-generator; external masters write via Modbus itself).
#[tauri::command]
fn slave_write(
    slave: State<SlaveState>,
    unit: Option<u8>,
    area: String,
    start: u16,
    values: Vec<u16>,
) -> Result<(), String> {
    let g = slave.run.lock().map_err(|_| "lock".to_string())?;
    let run = g.as_ref().ok_or("slave не запущен")?;
    let u = unit.unwrap_or(run.unit);
    if let Some(sim) = run.serial_sim.as_ref() {
        if u != run.unit {
            return Err(format!("на COM-линии доступно одно устройство (unit {})", run.unit));
        }
        let mut sim = sim.lock().map_err(|_| "lock".to_string())?;
        return write_to_sim(&mut sim, &area, start, &values);
    }
    let mut bank = run.bank.lock().map_err(|_| "lock".to_string())?;
    let sim = bank
        .get_mut(u)
        .ok_or_else(|| format!("устройство {u} не сконфигурировано"))?;
    write_to_sim(sim, &area, start, &values)
}

#[tauri::command]
fn ping() -> String {
    "pong".into()
}

#[derive(Debug, Clone, Serialize)]
struct PortInfo {
    name: String,
    detail: String,
}

/// Real serial ports with a human-readable detail (USB VID:PID, product…).
#[tauri::command]
fn list_serial_ports() -> Vec<PortInfo> {
    serialport::available_ports()
        .map(|ports| {
            ports
                .into_iter()
                .map(|p| {
                    let detail = match p.port_type {
                        serialport::SerialPortType::UsbPort(info) => format!(
                            "USB {:04X}:{:04X}{}",
                            info.vid,
                            info.pid,
                            info.product.map(|s| format!(" {s}")).unwrap_or_default()
                        ),
                        serialport::SerialPortType::PciPort => "PCI".into(),
                        serialport::SerialPortType::BluetoothPort => "Bluetooth".into(),
                        serialport::SerialPortType::Unknown => String::new(),
                    };
                    PortInfo {
                        name: p.port_name,
                        detail,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// История «Сырого монитора»: кольцевой буфер до MON_MAX записей. Журналы
/// движка и симулятора короткие (500 кадров) и перезаписываются, поэтому
/// история копится здесь при каждом тике снапшота (отзыв v1.13: история
/// не сохранялась, а время старых записей «перелистывалось»).
#[derive(Default)]
struct MonHist {
    ring: std::collections::VecDeque<RawMonDto>,
    /// Курсоры инкрементального сбора (seq): кадры мастера, ошибки журнала, slave-лог.
    raw_cur: u64,
    log_cur: u64,
    sim_cur: u64,
    /// Время последней «очистки» (unix ms): записи не новее неё не показываем.
    cleared_at: u64,
}

const MON_MAX: usize = 4000;
/// Сколько записей сырого монитора отдаём в UI за вызов (он показывает ≤300).
const MON_RETURN: usize = 1000;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Слить свежие записи журналов (мастер + slave) в накопительную историю —
/// только новое (курсоры по монотонному seq), без повторного снапшота движка
/// и без строковых ключей/HashSet на каждый тик (аудит горячих путей v1.24).
fn mon_collect(state: &State<AppState>, slave: &State<SlaveState>) {
    let (raw_cur, log_cur, sim_cur) = match state.mon.lock() {
        Ok(h) => (h.raw_cur, h.log_cur, h.sim_cur),
        Err(_) => return,
    };
    let mut fresh: Vec<RawMonDto> = Vec::new();
    let mut new_raw = raw_cur;
    let mut new_log = log_cur;
    {
        let g = state.engine.lock().unwrap();
        if let Some(e) = g.as_ref() {
            let (frames, next) = e.raw_since(raw_cur);
            new_raw = next;
            for f in frames {
                fresh.push(RawMonDto {
                    src: "master".into(),
                    ts_ms: f.ts_ms,
                    dir: f.dir,
                    func: f.func,
                    unit: f.unit,
                    addr: None,
                    ok: true,
                    text: f.hex.clone(),
                    hex: f.hex,
                });
            }
            let (errs, next) = e.log_errors_since(log_cur);
            new_log = next;
            for c in errs {
                fresh.push(RawMonDto {
                    src: "master".into(),
                    ts_ms: if c.ts_ms > 0 { c.ts_ms } else { now_ms() },
                    dir: c.dir,
                    func: c.func,
                    unit: c.unit,
                    addr: addr_from_text(&c.text),
                    ok: false,
                    text: format!("{}: {}", c.conn, c.text),
                    hex: String::new(),
                });
            }
        }
    }
    let mut new_sim = sim_cur;
    {
        let g = slave.run.lock().map_err(|_| "lock".to_string()).ok();
        if let Some(run) = g.as_deref().and_then(|g| g.as_ref()) {
            if let Some(log) = run.log.as_ref() {
                if let Ok(buf) = log.lock() {
                    for e in buf.iter() {
                        if e.seq <= sim_cur {
                            continue;
                        }
                        if e.seq > new_sim {
                            new_sim = e.seq;
                        }
                        fresh.push(RawMonDto {
                            src: "slave".into(),
                            ts_ms: e.ts_ms,
                            dir: e.dir.to_string(),
                            func: e.func,
                            unit: e.unit,
                            addr: addr_from_text(&e.text),
                            ok: e.ok,
                            text: e.text.clone(),
                            hex: e.hex.clone(),
                        });
                    }
                }
            }
        }
    }
    let mut h = match state.mon.lock() {
        Ok(h) => h,
        Err(_) => return,
    };
    h.raw_cur = h.raw_cur.max(new_raw);
    h.log_cur = h.log_cur.max(new_log);
    h.sim_cur = h.sim_cur.max(new_sim);
    if fresh.is_empty() {
        return;
    }
    fresh.sort_by(|a, b| a.ts_ms.cmp(&b.ts_ms));
    for d in fresh {
        if d.ts_ms <= h.cleared_at {
            continue;
        }
        h.ring.push_front(d);
    }
    while h.ring.len() > MON_MAX {
        h.ring.pop_back();
    }
}

/// Сырой монитор: всё, что летало по портам (мастер + slave-симулятор) за время
/// работы приложения, новые первыми; с адресом регистра для фильтра.
#[tauri::command]
fn raw_monitor(state: State<AppState>, slave: State<SlaveState>) -> Vec<RawMonDto> {
    mon_collect(&state, &slave);
    let h = state.mon.lock().unwrap();
    h.ring.iter().take(MON_RETURN).cloned().collect()
}

/// Очистить историю сырого монитора (кнопка «очистить»).
#[tauri::command]
fn mon_clear(state: State<AppState>) {
    if let Ok(mut h) = state.mon.lock() {
        h.ring.clear();
        h.cleared_at = now_ms();
    }
}

/// Найденное устройство при сканировании шины (отзыв v1.13).
#[derive(Clone, Serialize)]
struct ProbeHitDto {
    unit: u8,
    ms: f64,
    /// true, если устройство ответило exception-кодом (живое, но не на этот запрос).
    exc: bool,
}

/// Сканер устройств на шине (отзыв v1.13, рис. 9): перебрать диапазон Slave ID
/// и вернуть тех, кто ответил на запрос чтения. Соединение берётся из панели
/// «Соединения» (COM / RTU-over-TCP / TCP) — со всеми его параметрами линии.
#[tauri::command]
fn scan_units(
    conn: Connection,
    from: u8,
    to: u8,
    func: u8,
    start: u16,
    qty: u16,
    timeout_ms: u32,
    retries: Option<u32>,
) -> Result<Vec<ProbeHitDto>, String> {
    let from = from.clamp(1, 247);
    let to = to.clamp(1, 247);
    if from > to {
        return Err("начальный Slave ID больше конечного".into());
    }
    let retries = retries.unwrap_or(0).clamp(0, 3);
    let mut c = conn;
    c.timeout_ms = timeout_ms.clamp(20, 5000);
    let mut tr = mb_engine::open_transport(&c).map_err(|e| e.to_string())?;
    let req = match func {
        1 => mb_proto::pdu::Request::ReadCoils { addr: start, qty: qty.clamp(1, 2000) }.encode(),
        2 => mb_proto::pdu::Request::ReadDiscreteInputs { addr: start, qty: qty.clamp(1, 2000) }.encode(),
        4 => mb_proto::pdu::Request::ReadInputRegisters { addr: start, qty: qty.clamp(1, 125) }.encode(),
        // П. 6: сканер умеет и FC17 Report Slave ID — отклик без регистров.
        17 => mb_proto::pdu::Request::ReportSlaveId.encode(),
        _ => mb_proto::pdu::Request::ReadHoldingRegisters { addr: start, qty: qty.clamp(1, 125) }.encode(),
    };
    let mut hits = Vec::new();
    for u in from..=to {
        let t0 = std::time::Instant::now();
        // Повтор по таймауту (п. 6): живой, но медленный узел не теряется;
        // exception — честный ответ, повторять его не нужно.
        let mut got = None;
        for attempt in 0..=retries {
            match tr.call(u, &req) {
                Ok(r) => {
                    got = Some(r);
                    break;
                }
                Err(_) if attempt < retries => continue,
                Err(_) => {}
            }
        }
        if let Some(resp) = got {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            match mb_proto::pdu::decode_response(&resp) {
                Ok(_) => hits.push(ProbeHitDto { unit: u, ms, exc: false }),
                Err(mb_proto::ProtoError::Exception(_)) => {
                    hits.push(ProbeHitDto { unit: u, ms, exc: true });
                }
                Err(_) => {}
            }
        }
    }
    Ok(hits)
}

/// Open the transport once to verify the settings (serial port / TCP reachable).
#[tauri::command]
fn test_connection(conn: Connection) -> Result<String, String> {
    match mb_engine::open_transport(&conn) {
        Ok(_) => Ok(format!("связь есть: {}", conn.describe())),
        Err(e) => Err(e.to_string()),
    }
}

fn restart(state: &AppState) {
    let cfg = state.cfg.lock().unwrap().clone();
    let log_path = if cfg.logfile.enabled && !cfg.logfile.path.trim().is_empty() {
        Some(cfg.logfile.path.trim().to_string())
    } else {
        None
    };
    // Тренд-архив: включается настройкой «Журнал и архив». Файл кладём рядом
    // с CSV-журналом (`<path>.trend`), чтобы одна папка проекта — один журнал.
    let (archive_path, archive_points) = if cfg.archive.enabled {
        let base = cfg.archive.path.trim();
        let p = if base.is_empty() {
            std::env::temp_dir()
                .join("mbscada-trends.mbarc")
                .to_string_lossy()
                .to_string()
        } else {
            format!("{base}.trend")
        };
        // 20 000 точек на серию ≈ 16 часов при опросе раз в 3 с.
        (Some(p), 20_000usize)
    } else {
        (None, 0usize)
    };
    *state.engine.lock().unwrap() = Some(Engine::start_with(EngineCfg {
        connections: cfg.connections,
        polls: cfg.polls,
        rules: cfg.rules,
        computed: cfg.computed,
        log_path,
        archive_path,
        archive_points,
        archive_rotate_bytes: 64 * 1024 * 1024,
        mqtt: if cfg.mqtt.enabled {
            Some(mb_engine::MqttCfg {
                host: cfg.mqtt.host.trim().to_string(),
                port: cfg.mqtt.port.max(1),
                client_id: cfg.mqtt.client_id.trim().to_string(),
                keepalive_s: 30,
                topic_prefix: cfg.mqtt.topic_prefix.trim().to_string(),
                timeout_ms: 3000,
                mode: if cfg.mqtt.mode == "sparkplug" {
                    mb_engine::mqtt::MqttMode::Sparkplug
                } else {
                    mb_engine::mqtt::MqttMode::Plain
                },
                group_id: cfg.mqtt.group_id.trim().to_string(),
                edge_node_id: cfg.mqtt.edge_node_id.trim().to_string(),
                device_id: cfg.mqtt.device_id.trim().to_string(),
            })
        } else {
            None
        },
    }));
}

/// Состояние MQTT-публикатора: подключён/опубликовано/потеряно + причина.
#[tauri::command]
fn mqtt_status(state: State<AppState>) -> mb_engine::MqttStatus {
    state
        .engine
        .lock()
        .unwrap()
        .as_ref()
        .map(|e| e.mqtt_status())
        .unwrap_or_default()
}

// ------------------------------------------------------------------ trends --

/// Точка тренда для фронтенда.
#[derive(Debug, Clone, Serialize)]
struct TrendPoint {
    ts_ms: u64,
    value: f32,
}

/// Тренд по адресу за диапазон (мс), прореженный до `max_points`.
#[tauri::command]
fn archive_trend(
    state: State<AppState>,
    poll_id: u32,
    addr: u16,
    from_ms: Option<u64>,
    to_ms: Option<u64>,
    max_points: Option<usize>,
) -> Vec<TrendPoint> {
    let g = state.engine.lock().unwrap();
    let Some(eng) = g.as_ref() else { return Vec::new() };
    eng.archive_query(
        poll_id,
        addr,
        from_ms.unwrap_or(0),
        to_ms.unwrap_or(u64::MAX),
        max_points.unwrap_or(600),
    )
    .into_iter()
    .map(|p| TrendPoint { ts_ms: p.ts_ms, value: p.value })
    .collect()
}

/// Серии, по которым архив успел накопить точки: `[[poll_id, addr], ...]`.
#[tauri::command]
fn archive_series(state: State<AppState>) -> Vec<(u32, u16)> {
    state
        .engine
        .lock()
        .unwrap()
        .as_ref()
        .map(|e| e.archive_series())
        .unwrap_or_default()
}

/// Выгрузить тренд в CSV-файл. Возвращает число записанных строк данных.
#[tauri::command]
fn archive_export(
    state: State<AppState>,
    path: String,
    poll_id: Option<u32>,
    from_ms: Option<u64>,
    to_ms: Option<u64>,
) -> Result<usize, String> {
    let csv = {
        let g = state.engine.lock().unwrap();
        let Some(eng) = g.as_ref() else { return Err("движок не запущен".into()) };
        eng.archive_csv(poll_id, from_ms.unwrap_or(0), to_ms.unwrap_or(u64::MAX))
    };
    if csv.is_empty() {
        return Err("архив трендов выключен или пуст — включите «Журнал и архив»".into());
    }
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&path, &csv).map_err(|e| format!("не удалось записать {path}: {e}"))?;
    Ok(csv.lines().count().saturating_sub(1))
}

#[tauri::command]
fn apply_config(state: State<AppState>, cfg: Cfg) -> Result<(), String> {
    *state.cfg.lock().unwrap() = cfg;
    // Restart only if polling is active; editing while stopped just stores it.
    let running = state.engine.lock().unwrap().is_some();
    if running {
        restart(state.inner());
    }
    Ok(())
}

#[tauri::command]
fn start(state: State<AppState>) {
    restart(state.inner());
}

#[tauri::command]
fn stop(state: State<AppState>) {
    *state.engine.lock().unwrap() = None;
}

#[tauri::command]
fn snapshot(state: State<AppState>, slave: State<SlaveState>) -> Snapshot {
    // Заодно пополняем историю сырого монитора — идёт при каждом тике UI,
    // даже когда вкладка монитора не открыта (отзыв v1.13.1).
    mon_collect(&state, &slave);
    let g = state.engine.lock().unwrap();
    match g.as_ref() {
        Some(e) => e.snapshot(),
        None => Snapshot::empty(),
    }
}

/// Write the read-only evidence pack (`mbscada.evidence/v1`) for AI agents
/// (AssetOpsBench-style triage, `mb-mcp`). Default path: `<temp>/mbscada-evidence.json`.
/// Returns the absolute path written.
#[tauri::command]
fn evidence_export(
    state: State<AppState>,
    slave: State<SlaveState>,
    path: Option<String>,
) -> Result<String, String> {
    mon_collect(&state, &slave);
    let snap = {
        let g = state.engine.lock().unwrap();
        match g.as_ref() {
            Some(e) => e.snapshot(),
            None => Snapshot::empty(),
        }
    };
    let pack = mb_engine::evidence::evidence_from_snapshot(&snap, None);
    let json = serde_json::to_string_pretty(&pack).map_err(|e| e.to_string())?;
    let out = match path {
        Some(p) if !p.trim().is_empty() => std::path::PathBuf::from(p),
        _ => std::env::temp_dir().join("mbscada-evidence.json"),
    };
    std::fs::write(&out, &json).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(out.to_string_lossy().to_string())
}

#[tauri::command]
fn get_config(state: State<AppState>) -> Cfg {
    state.cfg.lock().unwrap().clone()
}

/// Нативный зум WebView для селекта масштаба UI (v1.29): 80–200 %.
#[tauri::command]
fn set_ui_zoom(window: tauri::WebviewWindow, scale: f64) -> Result<f64, String> {
    let s = if scale.is_finite() { scale.clamp(0.8, 2.0) } else { 1.0 };
    window.set_zoom(s).map_err(|e| e.to_string())?;
    Ok(s)
}

#[tauri::command]
fn write_value(state: State<AppState>, poll_id: u32, addr: u16, value: u16) -> Result<(), String> {
    let g = state.engine.lock().unwrap();
    match g.as_ref() {
        Some(e) => e.write(poll_id, addr, value),
        None => Err("опрос не запущен".into()),
    }
}

#[tauri::command]
fn write_multi(
    state: State<AppState>,
    poll_id: u32,
    addr: u16,
    values: Vec<u16>,
) -> Result<(), String> {
    let g = state.engine.lock().unwrap();
    match g.as_ref() {
        Some(e) => e.write_multi(poll_id, addr, values),
        None => Err("опрос не запущен".into()),
    }
}

#[tauri::command]
fn save_project(path: String, data: String) -> Result<(), String> {
    std::fs::write(&path, data).map_err(|e| e.to_string())
}

/// Save one poll back as a Modbus Poll `.mbp` file.
///
/// Byte-preserving when the poll was imported from a `.mbp` that is still on
/// disk (only alias markers are rebuilt); a canonical file is generated
/// otherwise. Returns which path was used so the UI can say so.
#[tauri::command]
fn save_poll_mbp(state: State<AppState>, poll_id: u32, path: String) -> Result<String, String> {
    let poll = {
        let cfg = state.cfg.lock().unwrap();
        cfg.polls
            .iter()
            .find(|p| p.id == poll_id)
            .cloned()
            .ok_or_else(|| "опрос не найден".to_string())?
    };
    let out = mb_engine::export::export_poll_mbp_to_file(&poll, std::path::Path::new(&path))?;
    Ok(if out.from_original {
        "original".into()
    } else {
        "synthetic".into()
    })
}

#[tauri::command]
fn load_project(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

/// Append one or many raw CSV lines to a log file (frontend builds the rows).
#[tauri::command]
fn csv_log(path: String, lines: Vec<String>) -> Result<usize, String> {
    use std::io::Write as _;
    if lines.is_empty() {
        return Ok(0);
    }
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for l in &lines {
        writeln!(f, "{l}").map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

/// Append raw lines to the engine event log file (used by the frontend for
/// UI-side events like archive start/stop).
#[tauri::command]
fn log_lines(path: String, lines: Vec<String>) -> Result<usize, String> {
    use std::io::Write as _;
    if lines.is_empty() {
        return Ok(0);
    }
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for l in &lines {
        writeln!(f, "{l}").map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

/// Suggested default file locations (app data dir): journal and CSV archive.
#[tauri::command]
fn suggest_paths(app: tauri::AppHandle) -> SuggestedPaths {
    let dir = app
        .path()
        .app_data_dir()
        .ok()
        .or_else(|| dirs_home().map(|h| h.join(".mbscada")))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    SuggestedPaths {
        log: dir.join("mbscada.log").to_string_lossy().into_owned(),
        csv: dir.join("mbscada-data.csv").to_string_lossy().into_owned(),
    }
}

#[derive(Debug, Clone, Serialize)]
struct SuggestedPaths {
    log: String,
    csv: String,
}

fn dirs_home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
}

/// Import Modbus Poll files (`<path>` may be a .mbw, a .mbp, or a folder).
#[tauri::command]
fn import_paths(paths: Vec<String>) -> mb_engine::import::ImportResult {
    mb_engine::import::import_paths(paths)
}

/// SunSpec preset polls (experimental): Common + inverter 101/103
/// (+ MPPT model 160 when `mppt_modules > 0`) from `base`.
#[tauri::command]
fn sunspec_polls(
    base: u16,
    common_len: u16,
    inverter: u16,
    mppt_modules: u16,
    conn_id: String,
    first_id: u32,
) -> Vec<Poll> {
    let preset = mb_engine::sunspec::SunSpecPreset {
        base,
        common_len,
        inverter,
        mppt_modules,
    };
    mb_engine::sunspec::preset_polls(&preset, &conn_id, first_id)
}

/// Demo SunSpec register image for the slave simulator.
#[tauri::command]
fn sunspec_sim_image(
    base: u16,
    common_len: u16,
    inverter: u16,
    mppt_modules: u16,
    slave: u8,
) -> Vec<(u16, u16)> {
    let preset = mb_engine::sunspec::SunSpecPreset {
        base,
        common_len,
        inverter,
        mppt_modules,
    };
    mb_engine::sunspec::simulator_image(&preset, slave)
}

// ------------------------------------------------------------------ updater --
// Автообновление: официальный tauri-plugin-updater, манифест latest.json в
// релизах GitHub, подпись minisign (ключ в секретах CI, публичный в конфиге).
// Тихая установка не делается: UI показывает баннер, ставит пользователь.

#[derive(serde::Serialize)]
struct UpdateInfo {
    version: String,
    date: Option<String>,
    notes: Option<String>,
}

/// Есть ли обновление: None — актуальны; Some — доступна версия.
#[tauri::command]
fn update_check(app: tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let found = tauri::async_runtime::block_on(updater.check());
    match found {
        Ok(Some(u)) => Ok(Some(UpdateInfo {
            version: u.version.clone(),
            date: u.date.as_ref().map(|d| d.to_string()),
            notes: u.body.clone(),
        })),
        Ok(None) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Скачать и применить обновление; приложение перезапустится само.
#[tauri::command]
fn update_install(app: tauri::AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let found = tauri::async_runtime::block_on(async {
        updater
            .check()
            .await
            .map_err(|e| e.to_string())
            .map(|o| o)
    });
    match found {
        Ok(Some(u)) => tauri::async_runtime::block_on(async {
            u.download_and_install(|_, _| {}, || {})
                .await
                .map_err(|e| e.to_string())
        }),
        Ok(None) => Err("обновление не найдено — версия актуальна".into()),
        Err(e) => Err(e),
    }
}

/* ------- карта mbmap: «Проверить карту» и «Паспорт устройства» (§9) ----- */

/// Результат одной проверки карты или поле паспорта устройства.
#[derive(Serialize)]
struct CheckOutDto {
    /// reference | model | firmware | serial | identify
    kind: String,
    name: String,
    /// Адрес (десятичный) или источник (FC17/FC43).
    at: String,
    expected: String,
    got: String,
    /// match | mismatch | failed | unknown | info
    outcome: String,
}

/// ASCII из регистров (big-endian байты), хвостовые NUL/пробелы срезаны.
fn ascii_of(regs: &[u16]) -> String {
    let mut s = String::new();
    for r in regs {
        s.push((r >> 8) as u8 as char);
        s.push((*r & 0xff) as u8 as char);
    }
    s.trim_end_matches(['\0', ' ']).to_string()
}

/// Биты (FC1/FC2) в слова регистров — для raw-сравнения.
fn bits_to_regs(bits: &[bool]) -> Vec<u16> {
    bits.chunks(16)
        .map(|c| {
            c.iter()
                .enumerate()
                .fold(0u16, |acc, (i, b)| if *b { acc | (1 << i) } else { acc })
        })
        .collect()
}

/// Целое из строки «362» / «0x016A» (§2.1).
fn int_of(s: &str) -> Option<i128> {
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i128::from_str_radix(h, 16).ok()
    } else {
        s.parse::<i128>().ok()
    }
}

/// Первая версия в тексте («V2.01b» → «2.01», «102» → «102»).
fn version_of(text: &str) -> Option<String> {
    let mut cur = String::new();
    for ch in text.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_digit() || ch == '.' {
            cur.push(ch);
        } else {
            let t = cur.trim_matches('.');
            if !t.is_empty() {
                return Some(t.to_string());
            }
            cur.clear();
        }
    }
    None
}

fn parse_version(s: &str) -> Vec<u64> {
    s.split('.').filter_map(|p| p.trim().parse::<u64>().ok()).collect()
}

/// Покомпонентное сравнение версий: граница «2.1» покрывает и 2.1.4 (§3.2).
fn version_cmp(v: &[u64], bound: &[u64]) -> std::cmp::Ordering {
    for (i, b) in bound.iter().enumerate() {
        let a = v.get(i).copied().unwrap_or(0);
        if a != *b {
            return a.cmp(b);
        }
    }
    std::cmp::Ordering::Equal
}

/// (версия в диапазоне прошивок, диапазон вообще задан) — §3.2.
fn fw_ok(version: &str, min: &str, max: &str) -> (bool, bool) {
    let v = parse_version(version);
    let ok_min =
        min.is_empty() || version_cmp(&v, &parse_version(min)) != std::cmp::Ordering::Less;
    let ok_max =
        max.is_empty() || version_cmp(&v, &parse_version(max)) != std::cmp::Ordering::Greater;
    (ok_min && ok_max, !min.is_empty() || !max.is_empty())
}

fn fw_bounds(meta: &mb_engine::model::MbmapMeta) -> String {
    match (
        !meta.firmware_min.is_empty(),
        !meta.firmware_max.is_empty(),
    ) {
        (true, true) => format!("{}–{}", meta.firmware_min, meta.firmware_max),
        (true, false) => format!("≥{}", meta.firmware_min),
        (false, true) => format!("≤{}", meta.firmware_max),
        _ => String::new(),
    }
}

/// Поле FC17 из байтов данных ответа (offset — от первого байта после
/// «byte count», §4.8); enum-таблица переводит число в подпись.
fn fc17_value(data: &[u8], f: &mb_engine::model::IdentifyField) -> Option<String> {
    let off = f.offset? as usize;
    let raw = match f.ftype.as_deref() {
        Some("uint8") => data.get(off).map(|b| b.to_string()),
        Some("uint16") => data
            .get(off..off + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]).to_string()),
        Some("string") => {
            let len = f.length.unwrap_or(0) as usize;
            data.get(off..off + len).map(|b| {
                String::from_utf8_lossy(b)
                    .trim_end_matches(['\0', ' '])
                    .to_string()
            })
        }
        _ => None,
    };
    raw.map(|v| match (&f.enum_table, &v) {
        (Some(t), s) => t.get(s).cloned().unwrap_or(s.clone()),
        _ => v,
    })
}

/// Объекты FC43: страничная выдача «ещё впереди» читается до трёх раз.
fn fc43_objects(tr: &mut Box<dyn mb_engine::Transport>, unit: u8) -> Vec<(u8, Vec<u8>)> {
    let mut objects = Vec::new();
    let mut next = 0u8;
    for _ in 0..3 {
        let req = mb_proto::pdu::Request::ReadDeviceIdentification {
            read_code: 1,
            object_id: next,
        }
        .encode();
        let resp = tr
            .call(unit, &req)
            .ok()
            .and_then(|r| mb_proto::pdu::decode_response(&r).ok());
        match resp {
            Some(mb_proto::pdu::Response::DeviceIdentification {
                objects: os,
                more_follows,
                next_object,
                ..
            }) => {
                objects.extend(os);
                if !more_follows || next_object == 0 {
                    break;
                }
                next = next_object;
            }
            _ => break,
        }
    }
    objects
}

/// Роли из identify (§4.8): значения устройства + сверка модели/прошивки с
/// картой. Роли, уже проверенные по регистрам (§4.7), не дублируются.
fn identify_report(
    tr: &mut Box<dyn mb_engine::Transport>,
    unit: u8,
    meta: &mb_engine::model::MbmapMeta,
    role_done: &std::collections::HashSet<String>,
) -> Vec<CheckOutDto> {
    let Some(spec) = &meta.identify else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for f in &spec.fields {
        if role_done.contains(f.role.as_deref().unwrap_or("")) {
            continue; // регистр с этой ролью уже ответил (спека: он важнее)
        }
        let got = match spec.function {
            17 => tr
                .call(unit, &mb_proto::pdu::Request::ReportSlaveId.encode())
                .ok()
                .and_then(|r| mb_proto::pdu::decode_response(&r).ok())
                .and_then(|r| match r {
                    mb_proto::pdu::Response::ReportSlaveId { data } => Some(data),
                    _ => None,
                })
                .and_then(|d| fc17_value(&d, f)),
            43 => {
                let objects = fc43_objects(tr, unit);
                f.object
                    .and_then(|o| objects.iter().find(|(id, _)| *id == o))
                    .map(|(_, b)| {
                        String::from_utf8_lossy(b)
                            .trim_end_matches(['\0', ' '])
                            .to_string()
                    })
            }
            _ => None,
        };
        let (kind, expected, outcome) = match f.role.as_deref() {
            Some("model") => {
                let g = got.as_deref().map(|s| s.trim().to_lowercase());
                let outcome = match g {
                    None => "unknown",
                    Some(_) if meta.models.is_empty() => "unknown",
                    Some(g)
                        if meta
                            .models
                            .iter()
                            .any(|m| m.trim().to_lowercase() == g) =>
                    {
                        "match"
                    }
                    _ => "mismatch",
                };
                ("model".to_string(), meta.models.join(", "), outcome)
            }
            Some("firmware") => {
                let has = !meta.firmware_min.is_empty() || !meta.firmware_max.is_empty();
                let ok = got
                    .as_deref()
                    .map(|v| fw_ok(v, &meta.firmware_min, &meta.firmware_max).0)
                    .unwrap_or(false);
                let outcome = if got.is_none() || !has {
                    "unknown"
                } else if ok {
                    "match"
                } else {
                    "mismatch"
                };
                ("firmware".to_string(), fw_bounds(meta), outcome)
            }
            Some("serial") => ("serial".to_string(), String::new(), "info"),
            _ => (
                "identify".to_string(),
                String::new(),
                if got.is_some() { "info" } else { "unknown" },
            ),
        };
        out.push(CheckOutDto {
            kind,
            name: f.name.clone(),
            at: if spec.function == 17 { "FC17" } else { "FC43" }.into(),
            expected,
            got: got.unwrap_or_default(),
            outcome: outcome.into(),
        });
    }
    out
}

/// «Проверить карту» (§9): эталонные значения (§4.6), регистры идентификации
/// (§4.7) и identify (§4.8) читаются с устройства и сверяются с картой.
#[tauri::command]
fn check_map(
    conn: mb_engine::model::Connection,
    polls: Vec<Poll>,
) -> Result<Vec<CheckOutDto>, String> {
    let Some(meta) = conn.mbmap.clone() else {
        return Err("соединение не из карты mbmap — проверять нечего".into());
    };
    let interesting: Vec<&Poll> = polls
        .iter()
        .filter(|p| !p.references.is_empty() || !p.roles.is_empty())
        .collect();
    if interesting.is_empty() && meta.identify.is_none() {
        return Err(
            "в карте нет эталонов (§4.6), ролей (§4.7) и identify (§4.8) — проверять нечего"
                .into(),
        );
    }
    let mut out: Vec<CheckOutDto> = Vec::new();
    let mut tr = mb_engine::open_transport(&conn).map_err(|e| e.to_string())?;
    let mut role_done: std::collections::HashSet<String> = Default::default();

    for p in &interesting {
        let limit = if p.func <= 2 { 2000u16 } else { 125 };
        let req = match p.func {
            1 => mb_proto::pdu::Request::ReadCoils { addr: p.start, qty: p.qty.min(limit) }.encode(),
            2 => mb_proto::pdu::Request::ReadDiscreteInputs { addr: p.start, qty: p.qty.min(limit) }.encode(),
            4 => mb_proto::pdu::Request::ReadInputRegisters { addr: p.start, qty: p.qty.min(limit) }.encode(),
            _ => mb_proto::pdu::Request::ReadHoldingRegisters { addr: p.start, qty: p.qty.min(limit) }.encode(),
        };
        let unit = if p.slave == 0 { conn.slave } else { p.slave };
        let regs = tr
            .call(unit, &req)
            .ok()
            .and_then(|resp| match mb_proto::pdu::decode_response(&resp) {
                Ok(mb_proto::pdu::Response::Registers(rs)) => Some(rs),
                Ok(mb_proto::pdu::Response::Bits(bs)) => Some(bits_to_regs(&bs)),
                _ => None,
            });
        let step = p.fmt.regs_per_value();
        let raw_at = |rs: &[u16], addr: u16| -> Option<i128> {
            let i = (addr - p.start) as usize;
            rs.get(i * step..(i + 1) * step)
                .and_then(|sl| mb_engine::format::raw_int(sl, p.fmt))
        };
        let got_label = |rs: &[u16], addr: u16, raw: Option<i128>| -> String {
            if matches!(
                p.fmt,
                mb_engine::Fmt::Ascii16 | mb_engine::Fmt::Ascii16Swapped
            ) {
                let i = (addr - p.start) as usize;
                return rs.get(i * step..(i + 1) * step)
                    .map(|sl| ascii_of(sl))
                    .unwrap_or_default();
            }
            match raw {
                Some(v) => p
                    .enums
                    .get(&v.to_string())
                    .cloned()
                    .unwrap_or_else(|| v.to_string()),
                None => String::new(),
            }
        };
        let Some(rs) = regs else {
            // чтение не удалось: эталоны «failed», роли «unknown» (§9)
            for (a, exp) in &p.references {
                out.push(CheckOutDto {
                    kind: "reference".into(),
                    name: p.label_of(a.parse().unwrap_or(0)),
                    at: a.clone(),
                    expected: exp.clone(),
                    got: String::new(),
                    outcome: "failed".into(),
                });
            }
            for (a, rl) in &p.roles {
                out.push(CheckOutDto {
                    kind: rl.clone(),
                    name: p.label_of(a.parse().unwrap_or(0)),
                    at: a.clone(),
                    expected: String::new(),
                    got: String::new(),
                    outcome: "unknown".into(),
                });
            }
            continue;
        };
        for (a, exp) in &p.references {
            let addr: u16 = a.parse().unwrap_or(0);
            let got = raw_at(&rs, addr).map(|v| v.to_string()).unwrap_or_default();
            let outcome = match (int_of(exp), got.parse::<i128>().ok()) {
                (Some(e), Some(g)) if e == g => "match",
                (Some(_), Some(_)) => "mismatch",
                _ => "unknown",
            };
            out.push(CheckOutDto {
                kind: "reference".into(),
                name: p.label_of(addr),
                at: a.clone(),
                expected: exp.clone(),
                got,
                outcome: outcome.into(),
            });
        }
        for (a, rl) in &p.roles {
            let addr: u16 = a.parse().unwrap_or(0);
            let raw = raw_at(&rs, addr);
            let got = got_label(&rs, addr, raw);
            match rl.as_str() {
                "model" => {
                    let g = got.trim().to_lowercase();
                    let outcome = if g.is_empty() || meta.models.is_empty() {
                        "unknown"
                    } else if meta
                        .models
                        .iter()
                        .any(|m| m.trim().to_lowercase() == g)
                    {
                        role_done.insert("model".into());
                        "match"
                    } else {
                        role_done.insert("model".into());
                        "mismatch"
                    };
                    out.push(CheckOutDto {
                        kind: "model".into(),
                        name: p.label_of(addr),
                        at: a.clone(),
                        expected: meta.models.join(", "),
                        got,
                        outcome: outcome.into(),
                    });
                }
                "firmware" => {
                    let version = if matches!(
                        p.fmt,
                        mb_engine::Fmt::Ascii16 | mb_engine::Fmt::Ascii16Swapped
                    ) {
                        version_of(&got)
                    } else {
                        // число: инженерное значение и есть версия (§4.7)
                        raw.map(|v| {
                            let d = if p.div == 0.0 { 1.0 } else { p.div };
                            format!("{:.2}", v as f64 * p.mult / d + p.offset)
                        })
                        .and_then(|s| version_of(&s))
                    };
                    let has = !meta.firmware_min.is_empty() || !meta.firmware_max.is_empty();
                    let ok = version
                        .as_deref()
                        .map(|v| fw_ok(v, &meta.firmware_min, &meta.firmware_max).0)
                        .unwrap_or(false);
                    let outcome = if version.is_none() || !has {
                        "unknown"
                    } else if ok {
                        role_done.insert("firmware".into());
                        "match"
                    } else {
                        role_done.insert("firmware".into());
                        "mismatch"
                    };
                    out.push(CheckOutDto {
                        kind: "firmware".into(),
                        name: p.label_of(addr),
                        at: a.clone(),
                        expected: fw_bounds(&meta),
                        got: version.unwrap_or_default(),
                        outcome: outcome.into(),
                    });
                }
                _ => {
                    out.push(CheckOutDto {
                        kind: "serial".into(),
                        name: p.label_of(addr),
                        at: a.clone(),
                        expected: String::new(),
                        got,
                        outcome: "info".into(),
                    });
                }
            }
        }
    }

    out.extend(identify_report(&mut tr, conn.slave, &meta, &role_done));
    Ok(out)
}

/// «Паспорт устройства» (§4.8): только идентификация от устройства.
#[tauri::command]
fn identify_device(conn: mb_engine::model::Connection) -> Result<Vec<CheckOutDto>, String> {
    let Some(meta) = conn.mbmap.clone() else {
        return Err("соединение не из карты mbmap".into());
    };
    if meta.identify.is_none() {
        return Err("в карте нет секции identify (§4.8)".into());
    }
    let mut tr = mb_engine::open_transport(&conn).map_err(|e| e.to_string())?;
    let empty = Default::default();
    Ok(identify_report(&mut tr, conn.slave, &meta, &empty))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .manage(SlaveState::default())
        .invoke_handler(tauri::generate_handler![
            ping,
            list_serial_ports,
            test_connection,
            apply_config,
            start,
            stop,
            snapshot,
            evidence_export,
            get_config,
            set_ui_zoom,
            write_value,
            write_multi,
            save_project,
            load_project,
            save_poll_mbp,
            csv_log,
            log_lines,
            suggest_paths,
            import_paths,
            sunspec_polls,
            sunspec_sim_image,
            update_check,
            update_install,
            slave_start,
            mqtt_status,
            archive_trend,
            archive_series,
            archive_export,
            slave_stop,
            slave_status,
            slave_log,
            raw_monitor,
            mon_clear,
            scan_units,
            slave_read,
            slave_write,
            check_map,
            identify_device,
        ])
        .run(tauri::generate_context!())
        .expect("error while running mbSCADA");
}
