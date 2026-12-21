//! Multi-poll engine: one thread per connection, independent scan rates,
//! live row values, hi/hi-hi/lo/lo-lo alarms, styling rules, stats,
//! computed (virtual) tags, an optional event log file and a communication
//! log. Mirrors Modbus Poll's behaviour.

use crate::expr::Expr;
use crate::format::{decode, display, Fmt};
use crate::model::{func_is_read, ComputedTag, Connection, Poll};
use crate::rules::{Rule, Severity};
use crate::transport::{open_transport, Transport};
use mb_proto::error::ProtoError;
use mb_proto::{decode_response, Request, Response};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ------------------------------------------------------------------ views

#[derive(Debug, Clone, Serialize, Default)]
pub struct ConnStats {
    pub tx: u64,
    pub rx: u64,
    pub errors: u64,
    pub timeouts: u64,
    pub last_ms: f64,
    pub avg_ms: f64,
    pub online: bool,
    pub last_error: String,
    /// Successful (re)opens of the transport after the first one.
    pub reconnects: u64,
    /// Epoch ms of the last successful exchange (0 = never).
    pub last_ok_ts: u128,
    /// Быстрые повторы запроса, спасшие обмен без разрыва соединения.
    #[serde(default)]
    pub retries: u64,
}

/// Состояние MQTT-публикатора для UI.
#[derive(Debug, Clone, Serialize, Default)]
pub struct MqttStatus {
    pub enabled: bool,
    pub connected: bool,
    pub published: u64,
    pub dropped: u64,
    pub last_error: String,
}

/// Per-poll diagnostics (success/error counters).
#[derive(Debug, Clone, Serialize, Default)]
pub struct PollStats {
    pub ok: u64,
    pub err: u64,
    /// Epoch ms of the last successful poll (0 = never).
    pub last_ok_ts: u128,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub describe: String,
    pub stats: ConnStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct RowView {
    pub addr: u16,
    pub disp_addr: String,
    pub name: String,
    pub raw: u16,
    pub value: f64,
    /// Scaled value (mult/div + offset) the UI shows for numeric formats.
    pub scaled: f64,
    /// Подпись из enum/sentinel (mbmap §4.1/§4.2), когда raw совпал с ключом:
    /// показывается вместо числа и не считается измерением (без тренда/CSV).
    /// None — обычное числовое значение.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Raw registers this value is built from (1 for 16-bit formats,
    /// 2 for 32-bit, 4 for 64-bit) — the UI uses them for hex/bin views
    /// and for typed (float / 32-bit) writes.
    pub regs: Vec<u16>,
    pub display: String,
    pub unit: String,
    pub quality: String, // good | bad | off
    pub alarm_level: String,
    pub alarm_msg: String,
    /// Все сработавшие сейчас пороги строки (hi и hihi одновременно и т.п.) —
    /// панель аварий показывает каждую карточкой (отзыв v1.14); `alarm_level`
    /// по-прежнему самый важный — им мигает строка таблицы.
    #[serde(default)]
    pub alarms: Vec<crate::model::AlarmHit>,
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub blink: bool,
}

/// Качество значения строки — Copy-версия строки `quality` из `RowView`
/// ("good" | "bad" | "off"). OPC-серверу нужен не String на каждый Read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Good,
    Bad,
    Off,
}

fn quality_of(s: &str) -> Quality {
    match s {
        "good" => Quality::Good,
        "off" => Quality::Off,
        _ => Quality::Bad,
    }
}

/// Ячейка строки (poll + addr) без текстовых полей: для OPC-сервера.
#[derive(Debug, Clone, Copy)]
pub struct RowCell {
    pub raw: u16,
    pub scaled: f64,
    pub quality: Quality,
}

#[derive(Debug, Clone, Serialize)]
pub struct PollView {
    pub id: u32,
    pub name: String,
    pub conn_id: String,
    pub func: u8,
    pub slave: u8,
    pub start: u16,
    pub qty: u16,
    pub scan_ms: u64,
    pub fmt: Fmt,
    pub enabled: bool,
    pub last_poll_ms: f64,
    #[serde(default)]
    pub stats: PollStats,
    pub rows: Vec<RowView>,
}

/// One computed (virtual) tag as shown in the UI.
#[derive(Debug, Clone, Serialize)]
pub struct ComputedView {
    pub name: String,
    pub expr: String,
    pub unit: String,
    pub value: f64,
    pub display: String,
    /// false = expression/compile error, missing tag, or a source tag with
    /// bad quality — `err` explains it.
    pub ok: bool,
    pub err: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommEntry {
    pub time: String,
    pub conn: String,
    pub dir: String,
    pub text: String,
    pub ok: bool,
    /// Код функции Modbus (1..=6, 15, 16) — для фильтра «сырого монитора».
    #[serde(default)]
    pub func: Option<u8>,
    /// Slave/unit ID, к которому относится обмен.
    #[serde(default)]
    pub unit: Option<u8>,
    /// Время записи (unix ms). `time` имеет точность в секунду и не годится для
    /// сортировки в «сыром мониторе» (отзыв v1.13: время старых записей «плыло»).
    #[serde(default)]
    pub ts_ms: u64,
    /// Монотонный номер записи для инкрементального сырого монитора (аудит v1.24).
    #[serde(skip)]
    pub seq: u64,
}

static NEXT_COMM_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub running: bool,
    pub connections: Vec<ConnView>,
    pub polls: Vec<PollView>,
    #[serde(default)]
    pub computed: Vec<ComputedView>,
    pub log: Vec<CommEntry>,
    pub ts_ms: u128,
}

/// Everything `Engine::start_with` needs. Plain `start` fills the defaults
/// (no computed tags, no log file) for tests and simple embedders.
pub struct EngineCfg {
    pub connections: Vec<Connection>,
    pub polls: Vec<Poll>,
    pub rules: Vec<Rule>,
    pub computed: Vec<ComputedTag>,
    /// Event log file path; `None` disables file logging.
    pub log_path: Option<String>,
    /// Archive file path; `None` keeps the archive in memory only.
    pub archive_path: Option<String>,
    /// Points kept per series in memory (ring).
    pub archive_points: usize,
    /// Rotate the archive file when it grows beyond this many bytes.
    pub archive_rotate_bytes: u64,
    /// MQTT-публикатор значений (None = выключен).
    pub mqtt: Option<crate::MqttCfg>,
}

// ------------------------------------------------------------------ inner

enum Command {
    Write {
        poll_id: u32,
        addr: u16,
        value: u16,
        multi: bool,
        values: Vec<u16>,
    },
}

struct Inner {
    connections: HashMap<String, Connection>,
    polls: Vec<Poll>,
    /// Arc: conn_loop клонирует дёшево и считает строки вне inner-lock (аудит v1.24).
    rules: Arc<Vec<Rule>>,
    rows: HashMap<u32, Vec<RowView>>,
    stats: HashMap<String, ConnStats>,
    poll_ms: HashMap<u32, f64>,
    poll_stats: HashMap<u32, PollStats>,
    log: VecDeque<CommEntry>,
    cmds: HashMap<String, Sender<Command>>,
    running: bool,
    /// Computed tags paired with their compiled expression
    /// (Err = compile error, surfaced verbatim in the snapshot).
    computed: Vec<(ComputedTag, Result<Expr, String>)>,
    /// Append-only event log file (None = disabled).
    log_file: Option<std::fs::File>,
    /// Архив трендов (None = выключен). Своя Mutex: запись точки не должна
    /// ждать снапшота UI и наоборот.
    archive: Option<Arc<Mutex<crate::archive::Archive>>>,
    /// MQTT: публикуем значения только при изменении (без болтовни в сеть).
    mqtt: Option<Arc<Mutex<crate::MqttPublisher>>>,
    /// Последнее опубликованное значение по (poll, addr).
    mqtt_last: HashMap<(u32, u16), f64>,
    /// Сырые кадры обмена (кольцо): для «сырого монитора» — только байты
    /// (отзыв v0.2, п. 7). Свой мьютекс: транспорты пишут, не держа Inner.
    raw_log: crate::transport::RawSink,
}

pub struct Engine {
    inner: Arc<Mutex<Inner>>,
    stop: Arc<AtomicBool>,
    handles: Vec<JoinHandle<()>>,
}

fn now_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        % 86400;
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Days-since-epoch -> (year, month, day); Howard Hinnant's civil algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Full local timestamp "YYYY-MM-DD HH:MM:SS" for log lines.
fn now_stamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, mo, d) = civil_from_days((secs / 86_400) as i64);
    let s = secs % 86_400;
    format!(
        "{y:04}-{mo:02}-{d:02} {:02}:{:02}:{:02}",
        s / 3600,
        (s % 3600) / 60,
        s % 60
    )
}

impl Engine {
    /// Back-compat wrapper: no computed tags, no log file.
    pub fn start(connections: Vec<Connection>, polls: Vec<Poll>, rules: Vec<Rule>) -> Engine {
        Self::start_with(EngineCfg {
            connections,
            polls,
            rules,
            computed: vec![],
            log_path: None,
            archive_path: None,
            archive_points: 0,
            archive_rotate_bytes: 64 * 1024 * 1024,
            mqtt: None,
        })
    }

    pub fn start_with(cfg: EngineCfg) -> Engine {
        let mut conn_map = HashMap::new();
        for c in cfg.connections {
            conn_map.insert(c.id.clone(), c);
        }
        let mut stats = HashMap::new();
        for id in conn_map.keys() {
            stats.insert(id.clone(), ConnStats::default());
        }
        // Event log file: append; failures are non-fatal (logging stays off).
        let log_file = cfg.log_path.as_deref().and_then(|p| {
            if let Some(dir) = std::path::Path::new(p).parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .ok()
        });
        // Архив трендов: файл, если задан путь; только память, если задан
        // лимит точек без файла; None — выключен (поведение до v1.9).
        let archive = match (cfg.archive_path.as_deref(), cfg.archive_points) {
            (Some(p), pts) => {
                if let Some(dir) = std::path::Path::new(p).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                crate::archive::Archive::open(p, pts.max(600), cfg.archive_rotate_bytes)
                    .ok()
                    .map(|a| Arc::new(Mutex::new(a)))
            }
            (None, pts) if pts > 0 => Some(Arc::new(Mutex::new(crate::archive::Archive::memory(pts)))),
            _ => None,
        };
        let mqtt = cfg
            .mqtt
            .clone()
            .map(|c| Arc::new(Mutex::new(crate::MqttPublisher::new(c))));
        let computed = compile_computed(cfg.computed);
        let inner = Arc::new(Mutex::new(Inner {
            connections: conn_map,
            polls: cfg.polls,
            rules: Arc::new(cfg.rules),
            rows: HashMap::new(),
            stats,
            poll_ms: HashMap::new(),
            poll_stats: HashMap::new(),
            log: VecDeque::new(),
            cmds: HashMap::new(),
            running: true,
            computed,
            log_file,
            archive,
            mqtt,
            mqtt_last: HashMap::new(),
            raw_log: Arc::new(std::sync::Mutex::new(VecDeque::with_capacity(512))),
        }));
        let stop = Arc::new(AtomicBool::new(false));

        let mut conn_ids: Vec<String> = {
            let g = inner.lock().unwrap();
            g.polls.iter().map(|p| p.conn_id.clone()).collect()
        };
        conn_ids.sort();
        conn_ids.dedup();

        let n_polls = inner.lock().unwrap().polls.len();
        engine_event(
            &inner,
            &format!(
                "движок запущен: {} соединений, {} опросов",
                conn_ids.len(),
                n_polls
            ),
        );

        let mut handles = Vec::new();
        for cid in conn_ids {
            let (tx, rx) = channel::<Command>();
            inner.lock().unwrap().cmds.insert(cid.clone(), tx);
            let i2 = Arc::clone(&inner);
            let s2 = Arc::clone(&stop);
            handles.push(thread::spawn(move || conn_loop(i2, s2, cid, rx)));
        }
        Engine {
            inner,
            stop,
            handles,
        }
    }

    /// Replace computed tags at runtime (UI editor); recompiled immediately.
    pub fn set_computed(&self, tags: Vec<ComputedTag>) {
        if let Ok(mut g) = self.inner.lock() {
            g.computed = compile_computed(tags);
        }
    }

    pub fn computed(&self) -> Vec<ComputedTag> {
        self.inner
            .lock()
            .map(|g| g.computed.iter().map(|(t, _)| t.clone()).collect())
            .unwrap_or_default()
    }

    pub fn set_rules(&self, rules: Vec<Rule>) {
        if let Ok(mut g) = self.inner.lock() {
            g.rules = Arc::new(rules);
        }
    }

    pub fn rules(&self) -> Vec<Rule> {
        self.inner
            .lock()
            .map(|g| g.rules.as_ref().clone())
            .unwrap_or_default()
    }

    pub fn write(&self, poll_id: u32, addr: u16, value: u16) -> Result<(), String> {
        self.send_write(poll_id, addr, value, false, vec![])
    }

    pub fn write_multi(&self, poll_id: u32, addr: u16, values: Vec<u16>) -> Result<(), String> {
        self.send_write(poll_id, addr, 0, true, values)
    }

    fn send_write(
        &self,
        poll_id: u32,
        addr: u16,
        value: u16,
        multi: bool,
        values: Vec<u16>,
    ) -> Result<(), String> {
        let g = self.inner.lock().map_err(|_| "lock".to_string())?;
        let poll = g
            .polls
            .iter()
            .find(|p| p.id == poll_id)
            .ok_or("no such poll")?;
        // Пределы записи карты (mbmap §4.5): значение, которое уйдёт на
        // устройство, в инженерных единицах не должно выходить за write_min /
        // write_max. Допуск — полшага масштаба (округление при вводе).
        if poll.write_min.is_some() || poll.write_max.is_some() {
            let regs: Vec<u16> = if multi { values.clone() } else { vec![value] };
            if let Some(v0) = crate::format::decode(&regs, poll.fmt).first().copied() {
                let d = if poll.div == 0.0 { 1.0 } else { poll.div };
                let eng = v0 * poll.mult / d + poll.offset;
                let eps = (poll.mult / d).abs() / 2.0;
                if let Some(min) = poll.write_min {
                    if eng < min - eps {
                        return Err(format!(
                            "значение {eng} ниже write_min {min} {} — отклонено",
                            poll.unit
                        ));
                    }
                }
                if let Some(max) = poll.write_max {
                    if eng > max + eps {
                        return Err(format!(
                            "значение {eng} выше write_max {max} {} — отклонено",
                            poll.unit
                        ));
                    }
                }
            }
        }
        let tx = g.cmds.get(&poll.conn_id).ok_or("no connection")?;
        tx.send(Command::Write {
            poll_id,
            addr,
            value,
            multi,
            values,
        })
        .map_err(|e| e.to_string())
    }

    /// Архив включён и пишет точки?
    pub fn archive_enabled(&self) -> bool {
        self.inner.lock().map(|g| g.archive.is_some()).unwrap_or(false)
    }

    /// Клон Arc архива без удержания внутреннего лока (безопасно для вызывающего).
    fn archive_arc(&self) -> Option<Arc<Mutex<crate::archive::Archive>>> {
        self.inner.lock().ok().and_then(|g| g.archive.clone())
    }

    /// Тренд по одному адресу: точки `[from_ms, to_ms]`, прореженные до `max_points`.
    pub fn archive_query(
        &self,
        poll_id: u32,
        addr: u16,
        from_ms: u64,
        to_ms: u64,
        max_points: usize,
    ) -> Vec<crate::archive::Point> {
        let Some(a) = self.archive_arc() else { return Vec::new() };
        let Ok(g) = a.lock() else { return Vec::new() };
        g.query(poll_id, addr, from_ms, to_ms, max_points)
    }

    /// Сколько точек накоплено по серии (для индикатора в UI).
    pub fn archive_len(&self, poll_id: u32, addr: u16) -> usize {
        let Some(a) = self.archive_arc() else { return 0 };
        let Ok(g) = a.lock() else { return 0 };
        g.len(poll_id, addr)
    }

    /// CSV-выгрузка тренда: `ts_ms,poll,addr,value` (за смену или за диапазон).
    pub fn archive_csv(&self, poll_id: Option<u32>, from_ms: u64, to_ms: u64) -> String {
        let Some(a) = self.archive_arc() else { return String::new() };
        let Ok(g) = a.lock() else { return String::new() };
        g.to_csv(poll_id, from_ms, to_ms)
    }

    /// Серии, по которым есть данные: `(poll_id, addr)`.
    pub fn archive_series(&self) -> Vec<(u32, u16)> {
        let Some(a) = self.archive_arc() else { return Vec::new() };
        let Ok(g) = a.lock() else { return Vec::new() };
        g.series_keys()
    }

    /// Состояние MQTT-публикатора (для панели настроек и диагностики).
    pub fn mqtt_status(&self) -> MqttStatus {
        let Some(m) = self.inner.lock().ok().and_then(|g| g.mqtt.clone()) else {
            return MqttStatus::default();
        };
        let Ok(p) = m.lock() else { return MqttStatus::default() };
        MqttStatus {
            enabled: true,
            connected: p.connected(),
            published: p.published,
            dropped: p.dropped,
            last_error: p.last_error.clone(),
        }
    }

    /// Сырой монитор с фильтрацией: `func` — код функции Modbus, `unit` — slave ID.
    /// `None` в любом аргументе = без фильтра по этому полю. Новейшие записи первыми.
    pub fn log_filtered(&self, func: Option<u8>, unit: Option<u8>, limit: usize) -> Vec<CommEntry> {
        let g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        g.log
            .iter()
            .filter(|e| func.is_none_or(|f| e.func == Some(f)))
            .filter(|e| unit.is_none_or(|u| e.unit == Some(u)))
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    /// Коды функций, встречающиеся в текущем логе (для выпадающего фильтра в UI).
    pub fn log_functions(&self) -> Vec<u8> {
        let Ok(g) = self.inner.lock() else { return Vec::new() };
        let mut v: Vec<u8> = g.log.iter().filter_map(|e| e.func).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Slave-адреса, встречающиеся в текущем логе (для фильтра в UI).
    pub fn log_units(&self) -> Vec<u8> {
        let Ok(g) = self.inner.lock() else { return Vec::new() };
        let mut v: Vec<u8> = g.log.iter().filter_map(|e| e.unit).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Сырые кадры обмена из кольца транспортов (старые → новые): только
    /// фактические байты на проводе, включая эхо и мусор линии.
    pub fn raw_frames(&self) -> Vec<crate::transport::RawFrame> {
        let sink = self
            .inner
            .lock()
            .ok()
            .and_then(|g| g.raw_log.lock().ok().map(|q| q.iter().cloned().collect::<Vec<_>>()));
        match sink {
            Some(mut v) => {
                v.reverse(); // push_front = новые впереди; монитору нужно по времени
                v
            }
            None => Vec::new(),
        }
    }

    /// Сырые кадры с номером больше `after` (старые → новые) и последний seq —
    /// инкрементальный сырой монитор без клонирования всего кольца (аудит v1.24).
    pub fn raw_since(&self, after: u64) -> (Vec<crate::transport::RawFrame>, u64) {
        let Ok(g) = self.inner.lock() else {
            return (Vec::new(), after);
        };
        let Ok(q) = g.raw_log.lock() else {
            return (Vec::new(), after);
        };
        let mut out: Vec<crate::transport::RawFrame> =
            q.iter().filter(|f| f.seq > after).cloned().collect();
        out.reverse(); // push_front = новые впереди; монитору — по времени
        let next = out.last().map(|f| f.seq).unwrap_or(after);
        (out, next)
    }

    /// Ошибочные записи журнала (ok = false) с номером больше `after` (старые →
    /// новые) и последний seq журнала — для сырого монитора (аудит v1.24).
    pub fn log_errors_since(&self, after: u64) -> (Vec<CommEntry>, u64) {
        let Ok(g) = self.inner.lock() else {
            return (Vec::new(), after);
        };
        let mut out: Vec<CommEntry> = g
            .log
            .iter()
            .filter(|e| e.seq > after && !e.ok)
            .cloned()
            .collect();
        out.reverse();
        let next = g.log.front().map(|e| e.seq).unwrap_or(after).max(after);
        (out, next)
    }

    /// Значение одной строки (poll + addr) без клонирования всего снапшота.
    /// Нужно OPC-серверу: на каждый Read клиента не собираем весь Snapshot.
    pub fn row_value(&self, poll_id: u32, addr: u16) -> Option<f64> {
        let g = self.inner.lock().ok()?;
        let rows = g.rows.get(&poll_id)?;
        rows.iter().find(|r| r.addr == addr).map(|r| r.scaled)
    }

    /// Ячейка строки для OPC-сервера: сырой регистр (биты), масштабированное
    /// значение и качество — Copy-структура без клонирования снапшота.
    pub fn row_cell(&self, poll_id: u32, addr: u16) -> Option<RowCell> {
        let g = self.inner.lock().ok()?;
        let rows = g.rows.get(&poll_id)?;
        rows.iter().find(|r| r.addr == addr).map(|r| RowCell {
            raw: r.raw,
            scaled: r.scaled,
            quality: quality_of(&r.quality),
        })
    }

    /// Значение вычисляемого тэга по имени: (value, ok). None — тэга нет.
    pub fn computed_value(&self, name: &str) -> Option<(f64, bool)> {
        let g = self.inner.lock().ok()?;
        eval_computed(&g)
            .into_iter()
            .find(|c| c.name == name)
            .map(|c| (c.value, c.ok))
    }

    /// Статус соединения для OPC-узлов: (online, tx, errors). None — нет такого.
    pub fn conn_status(&self, conn_id: &str) -> Option<(bool, u64, u64)> {
        let g = self.inner.lock().ok()?;
        let s = g.stats.get(conn_id)?;
        Some((s.online, s.tx, s.errors))
    }

    /// Строки опроса как (addr, scaled) — для построения адресного пространства.
    pub fn poll_rows(&self, poll_id: u32) -> Vec<(u16, f64)> {
        match self.inner.lock() {
            Ok(g) => g
                .rows
                .get(&poll_id)
                .map(|rows| rows.iter().map(|r| (r.addr, r.scaled)).collect())
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return Snapshot::empty(),
        };
        let connections = g
            .connections
            .values()
            .map(|c| ConnView {
                id: c.id.clone(),
                name: c.name.clone(),
                kind: format!("{:?}", c.kind).to_lowercase(),
                describe: c.describe(),
                stats: g.stats.get(&c.id).cloned().unwrap_or_default(),
            })
            .collect();

        let polls = g
            .polls
            .iter()
            .map(|p| {
                // Effective slave: a poll with slave = 0 inherits the
                // connection's default slave address.
                let conn = g.connections.get(&p.conn_id);
                let eff_slave = eff_slave(p.slave, conn);
                PollView {
                    id: p.id,
                    name: p.name.clone(),
                    conn_id: p.conn_id.clone(),
                    func: p.func,
                    slave: eff_slave,
                    start: p.start,
                    qty: p.qty,
                    scan_ms: p.scan_ms,
                    fmt: p.fmt,
                    enabled: p.enabled,
                    last_poll_ms: g.poll_ms.get(&p.id).copied().unwrap_or(0.0),
                    stats: g.poll_stats.get(&p.id).cloned().unwrap_or_default(),
                    rows: g.rows.get(&p.id).cloned().unwrap_or_default(),
                }
            })
            .collect();

        let computed = eval_computed(&g);

        Snapshot {
            running: g.running,
            connections,
            polls,
            computed,
            log: g.log.iter().cloned().collect(),
            ts_ms: now_ms(),
        }
    }
}

fn compile_computed(tags: Vec<ComputedTag>) -> Vec<(ComputedTag, Result<Expr, String>)> {
    tags.into_iter()
        .map(|t| {
            let e = Expr::compile(&t.expr);
            (t, e)
        })
        .collect()
}

/// Evaluate all computed tags against the latest row values.
/// Variables: the stable row label (`poll.label_of(addr)`) and a
/// `p<poll_id>:<addr>` alias; values are engineering units (mult/div/offset
/// applied), matching what alarms and the UI show.
fn eval_computed(g: &Inner) -> Vec<ComputedView> {
    if g.computed.is_empty() {
        return vec![];
    }
    // name -> (scaled value, quality_good)
    let mut vals: HashMap<String, (f64, bool)> = HashMap::new();
    for p in &g.polls {
        if let Some(rows) = g.rows.get(&p.id) {
            for r in rows {
                let scaled = r.value * p.mult / (if p.div == 0.0 { 1.0 } else { p.div }) + p.offset;
                let good = r.quality == "good";
                vals.insert(p.label_of(r.addr), (scaled, good));
                vals.insert(format!("p{}:{}", p.id, r.addr), (scaled, good));
            }
        }
    }
    g.computed
        .iter()
        .map(|(t, e)| {
            let dec = (t.decimals.min(6)) as usize;
            let mut bad_quality = false;
            match e {
                Err(ce) => ComputedView {
                    name: t.name.clone(),
                    expr: t.expr.clone(),
                    unit: t.unit.clone(),
                    value: 0.0,
                    display: "—".into(),
                    ok: false,
                    err: ce.clone(),
                },
                Ok(ex) => {
                    let res = ex.eval(&mut |n: &str| match vals.get(n) {
                        Some((v, good)) => {
                            if !good {
                                bad_quality = true;
                            }
                            Some(*v)
                        }
                        None => None,
                    });
                    match res {
                        Ok(v) if v.is_finite() => ComputedView {
                            name: t.name.clone(),
                            expr: t.expr.clone(),
                            unit: t.unit.clone(),
                            value: v,
                            display: format!("{v:.dec$}"),
                            ok: !bad_quality,
                            err: if bad_quality {
                                "нет качества у исходного тэга".into()
                            } else {
                                String::new()
                            },
                        },
                        Ok(_) => ComputedView {
                            name: t.name.clone(),
                            expr: t.expr.clone(),
                            unit: t.unit.clone(),
                            value: 0.0,
                            display: "—".into(),
                            ok: false,
                            err: "результат не конечное число".into(),
                        },
                        Err(e) => ComputedView {
                            name: t.name.clone(),
                            expr: t.expr.clone(),
                            unit: t.unit.clone(),
                            value: 0.0,
                            display: "—".into(),
                            ok: false,
                            err: e,
                        },
                    }
                }
            }
        })
        .collect()
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut g) = self.inner.lock() {
            g.running = false;
        }
        engine_event(&self.inner, "движок остановлен");
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

impl Snapshot {
    pub fn empty() -> Snapshot {
        Snapshot {
            running: false,
            connections: vec![],
            polls: vec![],
            computed: vec![],
            log: vec![],
            ts_ms: now_ms(),
        }
    }
}

/// Effective slave address of a poll: `0` means "follow the connection's
/// default" (falls back to 1 when the connection is unknown).
fn eff_slave(poll_slave: u8, conn: Option<&Connection>) -> u8 {
    if poll_slave == 0 {
        conn.map(|c| c.slave).unwrap_or(1)
    } else {
        poll_slave
    }
}

// ------------------------------------------------------------------ poller

fn read_poll(tr: &mut Box<dyn Transport>, poll: &Poll) -> Result<Vec<u16>, ProtoError> {
    let req = match poll.func {
        1 => Request::ReadCoils {
            addr: poll.start,
            qty: poll.qty,
        },
        2 => Request::ReadDiscreteInputs {
            addr: poll.start,
            qty: poll.qty,
        },
        3 => Request::ReadHoldingRegisters {
            addr: poll.start,
            qty: poll.qty,
        },
        4 => Request::ReadInputRegisters {
            addr: poll.start,
            qty: poll.qty,
        },
        _ => return Err(ProtoError::Io("unsupported read function".into())),
    };
    let pdu = tr.call(poll.slave, &req.encode())?;
    match decode_response(&pdu)? {
        Response::Registers(r) => Ok(r),
        Response::Bits(b) => {
            let mut v: Vec<u16> = b.iter().map(|x| *x as u16).collect();
            v.truncate(poll.qty as usize);
            Ok(v)
        }
        _ => Ok(vec![]),
    }
}

/// Вес уровня аварии: hihi тяжелее hi тяжелее lo тяжелее «ok» — итоговый
/// уровень строки берётся от самого тяжёлого сработавшего (пороги + правила).
fn alarm_rank(level: &str) -> u8 {
    match level {
        "hihi" => 3,
        "hi" => 2,
        "lo" => 1,
        _ => 0,
    }
}

fn level_style(level: &str) -> (Option<String>, Option<String>, bool) {
    match level {
        "hihi" => (Some("#ffffff".into()), Some("#ef4444".into()), true),
        "hi" => (Some("#1f2937".into()), Some("#f59e0b".into()), false),
        "lo" => (Some("#0b1220".into()), Some("#38bdf8".into()), false),
        "lolo" => (Some("#ffffff".into()), Some("#2563eb".into()), true),
        _ => (None, None, false),
    }
}

/// Уровни аварий по уставкам с гистерезисом и выдержкой.
/// Подпись строки из enum (mbmap §4.1) или sentinel (§4.2): enum имеет
/// приоритет (спека). Для битовых строк (coils и bool-биты слов) сравнивается
/// значение бита, для целых форматов — точное raw-число (`raw_int`).
fn enum_tag(poll: &Poll, vregs: &[u16], addr: u16) -> Option<String> {
    if poll.enums.is_empty() && poll.sentinels.is_empty() {
        return None;
    }
    let key: String = if poll.is_bits() {
        let bit = poll.bit_of.get(&addr.to_string()).copied();
        let raw = vregs.first().copied().unwrap_or(0);
        match bit {
            Some(b) => ((raw >> b) & 1).to_string(),
            None => raw.to_string(),
        }
    } else {
        crate::format::raw_int(vregs, poll.fmt)?.to_string()
    };
    poll.enums
        .get(&key)
        .or_else(|| poll.sentinels.get(&key))
        .cloned()
}

/// Возвращает addr → (подтверждённый уровень, сообщение, все сработавшие пороги).
/// Мутирует гейты.
fn alarm_levels(
    poll: &Poll,
    regs: &[u16],
    gates: &mut HashMap<(u32, u16), crate::alarm::AlarmGate>,
) -> HashMap<u16, (String, String, Vec<crate::model::AlarmHit>)> {
    let mut out = HashMap::new();
    let step = poll.regs_per_value();
    let values = decode(regs, poll.fmt);
    for (i, addr) in poll.row_addrs().iter().enumerate() {
        let Some(spec) = poll.alarm_of(*addr) else { continue };
        // sentinel-значение — не измерение (mbmap §4.2): пороги не проверяются
        if !poll.sentinels.is_empty() {
            if let Some(sl) = regs.get(i * step..(i + 1) * step) {
                if let Some(raw) = crate::format::raw_int(sl, poll.fmt) {
                    if poll.sentinels.contains_key(&raw.to_string()) {
                        continue;
                    }
                }
            }
        }
        let value = values.get(i).copied().unwrap_or(0.0);
        let scaled = value * poll.mult / (if poll.div == 0.0 { 1.0 } else { poll.div }) + poll.offset;
        let gate = gates.entry((poll.id, *addr)).or_insert_with(crate::alarm::AlarmGate::new);
        let cur = gate.level().to_string();
        let (raw_level, raw_msg) = spec.check_hysteretic(scaled, &cur, spec.hysteresis);
        let confirmed = gate.step(&raw_level, now_ms() as u64, spec.dwell_ms).to_string();
        let msg = if confirmed == "ok" {
            String::new()
        } else if confirmed == raw_level {
            raw_msg
        } else {
            spec.message_for(&confirmed)
        };
        let hits = spec.active_levels(scaled, &confirmed, spec.hysteresis);
        out.insert(*addr, (confirmed, msg, hits));
    }
    out
}

fn build_rows(
    poll: &Poll,
    regs: &[u16],
    rules: &[Rule],
    quality: &str,
    levels: &HashMap<u16, (String, String, Vec<crate::model::AlarmHit>)>,
) -> Vec<RowView> {
    let step = poll.regs_per_value();
    let values = decode(regs, poll.fmt);
    let addrs = poll.row_addrs();
    let mut out = Vec::with_capacity(addrs.len());

    for (i, addr) in addrs.iter().enumerate() {
        let value = values.get(i).copied().unwrap_or(0.0);
        let raw = regs.get(i * step).copied().unwrap_or(0);
        let vregs: Vec<u16> = regs
            .get(i * step..(i + 1) * step)
            .map(|s| s.to_vec())
            .unwrap_or_default();
        let x = raw as i64;

        let disp = if poll.is_bits() {
            if raw != 0 {
                "ON".to_string()
            } else {
                "OFF".to_string()
            }
        } else {
            display(raw, value, poll.fmt, poll.mult, poll.div, poll.offset)
        };
        let scaled =
            value * poll.mult / (if poll.div == 0.0 { 1.0 } else { poll.div }) + poll.offset;

        let (mut level, mut msg, mut alarms) = levels
            .get(addr)
            .cloned()
            .unwrap_or_else(|| ("ok".into(), String::new(), Vec::new()));

        let (mut fg, mut bg, mut blink) = level_style(&level);
        let mut name = poll.label_of(*addr);

        // Правила на цели (poll, offset): стиль — приоритет первого совпавшего
        // (Modbus Poll «rule 1 имеет приоритет над rule 2»), но АВАРИИ
        // собираются с каждого совпавшего правила с severity: если на регистре
        // сработало несколько правил — видны все, а не только первое
        // (отзыв v0.2; раньше бралось только first_matching).
        let matched: Vec<&Rule> = rules
            .iter()
            .filter(|r| r.poll == poll.id && r.offset == i as u16 && r.cond.matches(x))
            .collect();
        let mut rule_hits: Vec<crate::model::AlarmHit> = Vec::new();
        let mut rule_rank: u8 = 0;
        let mut rule_level = String::new();
        let mut rule_msg = String::new();
        let mut styled = false;
        let mut text_done = false;
        for r in &matched {
            // Стиль: первое правило с явными цветами выигрывает.
            if !styled {
                if let Some(f) = &r.fg {
                    fg = Some(f.clone());
                }
                if let Some(b) = &r.bg {
                    bg = Some(b.clone());
                }
                if r.fg.is_some() || r.bg.is_some() {
                    styled = true;
                }
            }
            blink |= r.blink;
            if let Some(t) = r.text.as_ref().filter(|t| !t.is_empty()) {
                // Dynamic row text: короткое описание, привязанное к значению.
                if !text_done {
                    name = t.clone();
                    text_done = true;
                }
            }
            if let Some(sev) = r.severity {
                let l = match sev {
                    Severity::Critical => "hihi",
                    Severity::Warning => "hi",
                    Severity::Info => "lo",
                };
                let rk = alarm_rank(l);
                if rk > rule_rank {
                    rule_rank = rk;
                    rule_level = l.to_string();
                    rule_msg = r.message.clone().unwrap_or_else(|| r.name.clone());
                }
                let m = r.message.clone().unwrap_or_else(|| r.name.clone());
                if !rule_hits.iter().any(|h| h.level == l && h.msg == m) {
                    rule_hits.push(crate::model::AlarmHit { level: l.to_string(), msg: m });
                }
            }
        }
        // Цвета severity-правил — как раньше: только если явных не было.
        if rule_rank > 0 && !styled {
            let (sfg, sbg, sbl) = level_style(&rule_level);
            if fg.is_none() {
                fg = sfg;
            }
            if bg.is_none() {
                bg = sbg;
            }
            blink |= sbl;
        }

        // Пороговые хиты уже в alarms; добавляем сработавшие правила (без
        // дублей). Итоговый уровень строки — самый тяжёлый из всех.
        for h in rule_hits {
            if !alarms.iter().any(|a| a.level == h.level && a.msg == h.msg) {
                alarms.push(h);
            }
        }
        if rule_rank > alarm_rank(&level) {
            level = rule_level;
            msg = rule_msg;
        }
        if alarms.is_empty() && level == "ok" {
            alarms.clear();
        }
    out.push(RowView {
            addr: *addr,
            disp_addr: poll.disp_addr(*addr),
            name,
            raw,
            value,
            scaled,
            tag: enum_tag(poll, &vregs, *addr),
            regs: vregs,
            display: disp,
            unit: poll.unit.clone(),
            quality: quality.to_string(),
            alarm_level: level,
            alarm_msg: msg,
            alarms,
            fg,
            bg,
            blink,
        });
    }
    out
}

fn push_log(inner: &Arc<Mutex<Inner>>, conn: &str, dir: &str, text: String, ok: bool) {
    push_log_f(inner, conn, dir, text, ok, None, None)
}

/// Строка монитора с метаданными кадра (функция + unit) для фильтрации.
#[allow(clippy::too_many_arguments)]
fn push_log_f(
    inner: &Arc<Mutex<Inner>>,
    conn: &str,
    dir: &str,
    text: String,
    ok: bool,
    func: Option<u8>,
    unit: Option<u8>,
) {
    if let Ok(mut g) = inner.lock() {
        g.log.push_front(CommEntry {
            time: now_hms(),
            conn: conn.to_string(),
            dir: dir.to_string(),
            text: text.clone(),
            ok,
            func,
            unit,
            ts_ms: now_ms() as u64,
            seq: NEXT_COMM_SEQ.fetch_add(1, Ordering::Relaxed),
        });
        while g.log.len() > 500 {
            g.log.pop_back();
        }
        // Same line to the log file, if enabled: "2026-10-27 12:41:02 [RX] Conn: text"
        if let Some(f) = g.log_file.as_mut() {
            let mark = if ok { "" } else { "!" };
            let _ = writeln!(f, "{} [{}{}] {}: {}", now_stamp(), dir, mark, conn, text);
        }
    }
}

/// Engine lifecycle events (start/stop) into the comm log + log file.
fn engine_event(inner: &Arc<Mutex<Inner>>, text: &str) {
    push_log(inner, "engine", "SYS", text.to_string(), true);
}

fn update_stats<F: FnOnce(&mut ConnStats)>(inner: &Arc<Mutex<Inner>>, conn_id: &str, f: F) {
    if let Ok(mut g) = inner.lock() {
        if let Some(s) = g.stats.get_mut(conn_id) {
            f(s);
        }
    }
}

fn conn_loop(
    inner: Arc<Mutex<Inner>>,
    stop: Arc<AtomicBool>,
    conn_id: String,
    rx: Receiver<Command>,
) {
    let mut tr: Option<Box<dyn Transport>> = None;
    let mut next_due: HashMap<u32, Instant> = HashMap::new();
    let mut opens: u64 = 0; // successful transport opens (reconnect diagnostics)
    let mut pending: Vec<Command> = Vec::new(); // writes waiting for the link
    let mut last_open_err: Option<Instant> = None;
    // Экспоненциальный backoff переоткрытия: 200 мс → потолок 5 с, ±20 % джиттера.
    let mut backoff = crate::backoff::Backoff::default();
    // Архив на весь цикл: Arc снимаем один раз, чтобы не брать inner-lock
    // внутри inner-lock (иначе возможен дедлок при будущих вызовах).
    let archive = inner.lock().ok().and_then(|g| g.archive.clone());
    // MQTT-публикатор тоже снимаем один раз: сеть не под inner-локом.
    let mqtt = inner.lock().ok().and_then(|g| g.mqtt.clone());
    // Конфигурация соединения и список опросов неизменны на весь цикл (правка
    // конфига = перезапуск движка). Раньше глубокий клон Poll-ов делался каждые
    // 3–15 мс (аудит горячих путей v1.24).
    let (conn, polls) = {
        let g = match inner.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        (
            g.connections.get(&conn_id).cloned(),
            g.polls
                .iter()
                .filter(|p| p.conn_id == conn_id && p.enabled && func_is_read(p.func))
                .cloned()
                .collect::<Vec<_>>(),
        )
    };
    let conn = match conn {
        Some(c) => c,
        None => return,
    };
    // Effective slave: a poll with slave = 0 inherits the connection's
    // default slave address ("slave ID" set on the connection itself).
    let polls: Vec<Poll> = polls
        .into_iter()
        .map(|mut p| {
            p.slave = eff_slave(p.slave, Some(&conn));
            p
        })
        .collect();
    // Гистерезис/выдержка аварий — локально потоку соединения (опрос живёт ровно
    // на одном conn_loop), чтобы считать строки вне inner-lock.
    let mut gates: HashMap<(u32, u16), crate::alarm::AlarmGate> = HashMap::new();

    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }

        // Collect queued writes. They are flushed only while the link is up;
        // otherwise they wait in `pending` (bounded) instead of being dropped
        // silently while the transport is down / reopening.
        while let Ok(cmd) = rx.try_recv() {
            pending.push(cmd);
        }
        if pending.len() > 32 {
            let dropped = pending.len() - 32;
            pending.drain(..dropped);
            push_log(
                &inner,
                &conn.name,
                "ERR",
                format!("очередь записи переполнена: {dropped} старых команд отброшено"),
                false,
            );
        }

        if polls.is_empty() && pending.is_empty() {
            thread::sleep(Duration::from_millis(300));
            continue;
        }

        if tr.is_none() {
            match open_transport(&conn) {
                Ok(mut t) => {
                    // Сырой монитор: транспорты складывают фактические байты
                    // кадров в общий кольцо (отзыв v0.2, п. 7).
                    let sink = inner.lock().ok().map(|g| g.raw_log.clone());
                    t.set_raw(sink);
                    tr = Some(t);
                    opens += 1;
                    backoff.reset();
                    update_stats(&inner, &conn_id, |s| {
                        s.online = true;
                        s.last_error.clear();
                        if opens > 1 {
                            s.reconnects += 1;
                        }
                    });
                    if opens > 1 {
                        push_log(
                            &inner,
                            &conn.name,
                            "SYS",
                            "связь восстановлена".into(),
                            true,
                        );
                    }
                }
                Err(e) => {
                    update_stats(&inner, &conn_id, |s| {
                        s.online = false;
                        s.errors += 1;
                        s.last_error = e.to_string();
                    });
                    // Throttled: a dead device would otherwise spam the log on
                    // every retry. Queued writes keep waiting in `pending`.
                    if last_open_err
                        .map(|t| t.elapsed() > Duration::from_secs(2))
                        .unwrap_or(true)
                    {
                        push_log(&inner, &conn.name, "ERR", e.to_string(), false);
                        last_open_err = Some(Instant::now());
                    }
                    // Пауза растёт экспоненциально: мёртвое устройство не долбим
                    // раз в 800 мс вечно, а массовое восстановление сети разводим
                    // джиттером. Write-only очередь ждёт своей попытки.
                    thread::sleep(backoff.next_delay());
                    continue;
                }
            }
        }

        // The link is up — flush queued writes oldest-first, before reads.
        if !pending.is_empty() {
            for cmd in pending.drain(..) {
                do_command(&inner, tr.as_mut().unwrap(), &conn_id, cmd);
            }
        }

        let now = Instant::now();
        let mut did = false;
        for poll in &polls {
            let due = next_due.get(&poll.id).copied().unwrap_or(now);
            if now < due {
                continue;
            }
            next_due.insert(poll.id, now + Duration::from_millis(poll.scan_ms.max(20)));
            did = true;
            push_log_f(
                &inner,
                &conn.name,
                "TX",
                format!(
                    "{}: FC{} addr {} qty {} → unit {}",
                    poll.name, poll.func, poll.start, poll.qty, poll.slave
                ),
                true,
                Some(poll.func),
                Some(poll.slave),
            );
            let t0 = Instant::now();
            let mut attempt = read_poll(tr.as_mut().unwrap(), poll);
            if attempt.is_err() {
                // Один быстрый повтор: одиночный таймаут на помехе/загрузке сети
                // не должен рвать соединение и обнулять качество всех строк.
                std::thread::sleep(Duration::from_millis(30));
                if let Ok(regs) = read_poll(tr.as_mut().unwrap(), poll) {
                    update_stats(&inner, &conn_id, |s| s.retries += 1);
                    attempt = Ok(regs);
                }
            }
            match attempt {
                Ok(regs) => {
                    let dt = t0.elapsed().as_secs_f64() * 1000.0;
                    // Считаем строки вне inner-lock: decode/правила/формат не
                    // должны блокировать снапшоты других соединений и UI (аудит v1.24).
                    let rules = match inner.lock() {
                        Ok(g) => g.rules.clone(),
                        Err(_) => break,
                    };
                    let lv = alarm_levels(poll, &regs, &mut gates);
                    let rows = build_rows(poll, &regs, rules.as_slice(), "good", &lv);
                    let n = rows.len();
                    let ts = now_ms();
                    // Тренд: скалированные значения по адресам строк.
                    if let Some(a) = archive.as_ref() {
                        if let Ok(mut arc) = a.lock() {
                            for r in &rows {
                                arc.push(poll.id, r.addr, ts as u64, r.scaled as f32);
                            }
                        }
                    }
                    // Куда публиковать: значения, изменившиеся с прошлого опроса.
                    let mut mqtt_out: Vec<(u16, f64)> = Vec::new();
                    if let Ok(mut g) = inner.lock() {
                        if g.mqtt.is_some() {
                            for r in &rows {
                                let key = (poll.id, r.addr);
                                let changed = g
                                    .mqtt_last
                                    .get(&key)
                                    .map(|prev| (prev - r.scaled).abs() > 1e-9)
                                    .unwrap_or(true);
                                if changed {
                                    mqtt_out.push((r.addr, r.scaled));
                                    g.mqtt_last.insert(key, r.scaled);
                                }
                            }
                        }
                        g.rows.insert(poll.id, rows);
                        g.poll_ms.insert(poll.id, dt);
                        let ps = g.poll_stats.entry(poll.id).or_default();
                        ps.ok += 1;
                        ps.last_ok_ts = ts;
                        let s = g.stats.get_mut(&conn_id);
                        if let Some(s) = s {
                            s.tx += 1;
                            s.rx += 1;
                            s.last_ms = dt;
                            s.avg_ms = if s.avg_ms == 0.0 {
                                dt
                            } else {
                                (s.avg_ms * 9.0 + dt) / 10.0
                            };
                            s.online = true;
                            s.last_ok_ts = ts;
                        }
                    }
                    if !mqtt_out.is_empty() {
                        if let Some(m) = mqtt.as_ref() {
                            if let Ok(mut pubr) = m.lock() {
                                for (addr, v) in &mqtt_out {
                                    pubr.publish_value(poll.id, *addr, *v);
                                }
                            }
                        }
                    }
                    backoff.reset();
                    push_log_f(
                        &inner,
                        &conn.name,
                        "RX",
                        format!("{}: {} значений, {:.1} мс", poll.name, n, dt),
                        true,
                        Some(poll.func),
                        Some(poll.slave),
                    );
                }
                Err(e) => {
                    let msg = e.to_string();
                    update_stats(&inner, &conn_id, |s| {
                        if matches!(e, ProtoError::Io(_)) {
                            s.timeouts += 1;
                        } else {
                            s.errors += 1;
                        }
                        s.online = false;
                        s.last_error = msg.clone();
                    });
                    if let Ok(mut g) = inner.lock() {
                        if let Some(rows) = g.rows.get_mut(&poll.id) {
                            for row in rows.iter_mut() {
                                if row.quality != "bad" {
                                    row.quality = "bad".into();
                                }
                            }
                        }
                        g.poll_stats.entry(poll.id).or_default().err += 1;
                    }
                    push_log_f(
                        &inner,
                        &conn.name,
                        "ERR",
                        format!("{}: {}", poll.name, msg),
                        false,
                        Some(poll.func),
                        Some(poll.slave),
                    );
                    tr = None;
                    break;
                }
            }
        }
        // Ждём до ближайшего срока опроса (не дольше 50 мс), а не крутимся каждые
        // 3/15 мс (аудит v1.24: сотни lock-ов/с на соединение вхолостую).
        let next_wake = polls
            .iter()
            .filter_map(|p| next_due.get(&p.id).copied())
            .min()
            .map(|t| t.saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::from_millis(50));
        let cap = if did { Duration::from_millis(50) } else { Duration::from_millis(15) };
        let sleep_for = next_wake.max(Duration::from_millis(3)).min(cap);
        thread::sleep(sleep_for);
    }
}

#[cfg(test)]
mod tests {
    use super::eff_slave;
    use crate::model::Connection;

    #[test]
    fn eff_slave_follows_connection() {
        let c: Connection = serde_json::from_str(
            r#"{"id":"c","name":"C","kind":"tcp","host":"1.2.3.4","port":502,"slave":9}"#,
        )
        .unwrap();
        assert_eq!(eff_slave(0, Some(&c)), 9, "0 = follow the connection");
        assert_eq!(eff_slave(3, Some(&c)), 3, "explicit poll address wins");
        assert_eq!(eff_slave(0, None), 1, "unknown connection falls back to 1");
    }
}

fn polls_conn_name(inner: &Arc<Mutex<Inner>>, conn_id: &str) -> String {
    inner
        .lock()
        .ok()
        .and_then(|g| g.connections.get(conn_id).map(|c| c.name.clone()))
        .unwrap_or_else(|| conn_id.to_string())
}

fn do_command(inner: &Arc<Mutex<Inner>>, tr: &mut Box<dyn Transport>, conn_id: &str, cmd: Command) {
    match cmd {
        Command::Write {
            poll_id,
            addr,
            value,
            multi,
            values,
        } => {
            let poll = inner
                .lock()
                .ok()
                .and_then(|g| g.polls.iter().find(|p| p.id == poll_id).cloned());
            let mut poll = match poll {
                Some(p) => p,
                None => return,
            };
            // Same slave inheritance as the read path: poll.slave = 0 means
            // "use the connection default".
            let conn_now = inner
                .lock()
                .ok()
                .and_then(|g| g.connections.get(conn_id).cloned());
            poll.slave = eff_slave(poll.slave, conn_now.as_ref());
            let req = if multi {
                Request::WriteMultipleRegisters {
                    addr,
                    values: values.clone(),
                }
            } else if poll.is_bits() {
                Request::WriteSingleCoil {
                    addr,
                    on: value != 0,
                }
            } else {
                Request::WriteSingleRegister { addr, value }
            };
            let conn_name = polls_conn_name(inner, conn_id);
            match tr.call(poll.slave, &req.encode()) {
                Ok(pdu) => match decode_response(&pdu) {
                    Ok(_) => push_log(
                        inner,
                        &conn_name,
                        "WR",
                        format!(
                            "{} @{} = {}",
                            poll.name,
                            addr,
                            if multi {
                                "multi".into()
                            } else {
                                value.to_string()
                            }
                        ),
                        true,
                    ),
                    Err(e) => push_log(
                        inner,
                        &conn_name,
                        "ERR",
                        format!("write @{addr}: {e}"),
                        false,
                    ),
                },
                Err(e) => push_log(
                    inner,
                    &conn_name,
                    "ERR",
                    format!("write @{addr}: {e}"),
                    false,
                ),
            }
        }
    }
}
