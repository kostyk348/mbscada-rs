//! OPC UA сервер mbSCADA — встроенный, без OpenSSL.
//!
//! Модель: каждый тег проекта — **переменная** адресного пространства,
//! значение которой сервер спрашивает у движка в момент `Read`
//! (read-callback). Никакого «pump»-цикла и второй копии значений: прочитал
//! клиент — прочитали из движка, OPC и таблица в UI не расходятся.
//!
//! Пространство имён (папка mbSCADA в Objects):
//! * `p<poll_id>_<addr>` — строка опроса: Double (биты — Boolean);
//!   строки опросов FC1 (Coils) и FC3 (Holding) **записываемые**: клиентская
//!   запись разворачивает масштаб (mult/div/offset), кодирует слово(слова) в
//!   формате опроса и ставит Modbus-запись в очередь движка (FC5/FC6/FC16);
//! * `calc_<i>` — вычисляемые тэги проекта;
//! * `conn_<id>_<online|tx|errors>` — статус соединений: флаг связи и счётчики.
//!
//! Качество значений честное: `good` → Good, `off` (ещё не опрашивалось) →
//! UncertainLastUsableValue, `bad` (обмен сломался) → BadCommunicationError.
//!
//! Почему `async-opcua` 0.19, а не синхронный `opcua` 0.12: 0.12 тянет
//! OpenSSL (vendored), который не собирается на машинах без полноценного
//! perl/openssl-dev. В 0.19 криптография на чистых Rust-крейтах — сборка
//! OPC перестаёт быть особым случаем.

use std::collections::BTreeMap;
use std::sync::Arc;

use mb_engine::{Connection, ComputedTag, Engine, Fmt, Poll, Quality, func_is_read};
use opcua::server::address_space::{AddressSpace, VariableBuilder};
use opcua::server::diagnostics::NamespaceMetadata;
use opcua::server::node_manager::memory::{simple_node_manager, SimpleNodeManager};
use opcua::server::{ServerBuilder, ServerHandle};
use opcua::types::{DataTypeId, DataValue, NodeId, ObjectId, StatusCode, Variant};

/// URI пространства имён и приложения OPC-сервера.
pub const NAMESPACE_URI: &str = "urn:mbscada:opc";

/// URI приложения (endpoint-метаданные). ОБЯЗАН отличаться от
/// `NAMESPACE_URI`: diagnostics-менеджер async-opcua регистрирует
/// application_uri как свой namespace, и при совпадении URI дедуп
/// NamespaceMap отдаёт обоим менеджерам один индекс — тогда diagnostics
/// «владеет» нашими узлами и перезаписывает ответы на BadNodeIdUnknown.
pub const APP_URI: &str = "urn:mbscada:app";

/// Описание одной переменной адресного пространства (строка опроса).
#[derive(Debug, Clone, PartialEq)]
pub struct TagSpec {
    pub poll_id: u32,
    pub conn_id: String,
    pub func: u8,
    pub addr: u16,
    /// Идентификатор узла внутри пространства имён (например `p1_0`).
    pub node_id: String,
    /// Отображаемое имя — подпись строки таблицы (label_of).
    pub name: String,
    /// Эффективный slave опроса (наследует соединение при slave = 0):
    /// клиентская запись должна попасть к тому же устройству.
    pub slave: u8,
    /// Битовая область (FC1/FC2) — узел Boolean.
    pub is_bits: bool,
    /// Записываемый тэг: FC1 (Coils) и FC3 (Holding). FC2/FC4 — только чтение.
    pub writable: bool,
    /// Формат и масштаб для обратного преобразования записи.
    pub fmt: Fmt,
    pub mult: f64,
    pub div: f64,
    pub offset: f64,
}

/// Вычисляемый тэг проекта как OPC-узел.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcSpec {
    pub node_id: String,
    pub name: String,
}

/// Соединение: папка статусов с узлами online / tx / errors.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnSpec {
    pub id: String,
    pub name: String,
}

/// Адресное пространство целиком: теги + вычисляемые тэги + статусы.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpcSpecs {
    pub tags: Vec<TagSpec>,
    pub calcs: Vec<CalcSpec>,
    pub conns: Vec<ConnSpec>,
}

impl OpcSpecs {
    /// Собрать спецификации из проекта (тот же JSON, что сохраняет приложение).
    /// Эффективный slave каждого опроса вычисляется на месте: писать нужно
    /// именно тому устройству, которое опрашивается.
    pub fn from_parts(polls: &[Poll], computed: &[ComputedTag], conns: &[Connection]) -> Self {
        Self {
            tags: tags_from_polls(polls, conns),
            calcs: calcs_from_computed(computed),
            conns: conns_from_connections(conns),
        }
    }
}

/// Построить список тегов из опросов проекта.
///
/// Теги идут по *строкам* опроса (`row_addrs`): для 32/64-битных форматов
/// шаг — 2/4 регистра, поэтому узлов ровно столько, сколько строк в таблице.
/// Имена — подписи строк (метки из проекта); узлы выключенных опросов и
/// областей записи (FC5/FC6/15/16) не создаются.
pub fn tags_from_polls(polls: &[Poll], connections: &[Connection]) -> Vec<TagSpec> {
    let mut out = Vec::new();
    for p in polls {
        if !p.enabled || !func_is_read(p.func) {
            continue;
        }
        let slave = eff_slave(p.slave, connections.iter().find(|c| c.id == p.conn_id));
        for addr in p.row_addrs() {
            out.push(TagSpec {
                poll_id: p.id,
                conn_id: p.conn_id.clone(),
                func: p.func,
                addr,
                node_id: format!("p{}_{}", p.id, addr),
                name: p.label_of(addr),
                slave,
                is_bits: p.is_bits(),
                writable: matches!(p.func, 1 | 3),
                fmt: p.fmt,
                mult: p.mult,
                div: p.div,
                offset: p.offset,
            });
        }
    }
    out
}

/// Эффективный slave: 0 — наследует адрес устройства соединения.
fn eff_slave(poll_slave: u8, conn: Option<&Connection>) -> u8 {
    if poll_slave == 0 {
        conn.map(|c| c.slave).unwrap_or(1)
    } else {
        poll_slave
    }
}

/// Вычисляемые тэги: узлы `calc_<i>` внутри папки Computed.
pub fn calcs_from_computed(computed: &[ComputedTag]) -> Vec<CalcSpec> {
    computed
        .iter()
        .enumerate()
        .map(|(i, c)| CalcSpec {
            node_id: format!("calc_{i}"),
            name: c.name.clone(),
        })
        .collect()
}

/// Соединения: папки статусов `conn_<id>` с узлами online / tx / errors.
pub fn conns_from_connections(connections: &[Connection]) -> Vec<ConnSpec> {
    connections
        .iter()
        .map(|c| ConnSpec {
            id: c.id.clone(),
            name: c.name.clone(),
        })
        .collect()
}

/// Качество строки → статус-код OPC UA. `off` — движок ещё не опрашивал
/// строку (значение 0 не «хорошее», но и не ошибка); `bad` — обмен сломался.
pub fn quality_status(q: Quality) -> StatusCode {
    match q {
        Quality::Good => StatusCode::Good,
        Quality::Off => StatusCode::UncertainLastUsableValue,
        Quality::Bad => StatusCode::BadCommunicationError,
    }
}

/// Числовые варианты OPC → f64 (запись приходит в объявленном типе узла,
/// но Boolean / целые меньшей ширины тоже принимаем — как старый мост).
pub fn variant_to_scaled(v: &Variant) -> Option<f64> {
    match v {
        Variant::Double(x) => Some(*x),
        Variant::Float(x) => Some(*x as f64),
        Variant::Boolean(b) => Some(if *b { 1.0 } else { 0.0 }),
        Variant::SByte(x) => Some(*x as f64),
        Variant::Byte(x) => Some(*x as f64),
        Variant::Int16(x) => Some(*x as f64),
        Variant::UInt16(x) => Some(*x as f64),
        Variant::Int32(x) => Some(*x as f64),
        Variant::UInt32(x) => Some(*x as f64),
        Variant::Int64(x) => Some(*x as f64),
        Variant::UInt64(x) => Some(*x as f64),
        _ => None,
    }
}

/// Обратный масштаб: OPC-значение → сырые единицы (перед квантованием в слово).
/// `scaled = raw * mult / div + offset` → `raw = (scaled - offset) * div / mult`.
pub fn unscale(scaled: f64, mult: f64, div: f64, offset: f64) -> f64 {
    let div = if div == 0.0 { 1.0 } else { div };
    let mult = if mult == 0.0 { 1.0 } else { mult };
    (scaled - offset) * div / mult
}

/// Квантовать сырые единицы в одно слово в формате опроса (16-битные форматы).
pub fn encode_word(rawf: f64, fmt: Fmt) -> u16 {
    match fmt {
        Fmt::I16 => rawf.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16 as u16,
        Fmt::U16Swapped => {
            let x = rawf.round().clamp(0.0, 65535.0) as u16;
            (x << 8) | (x >> 8)
        }
        Fmt::I16Swapped => {
            let x = rawf.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16 as u16;
            (x << 8) | (x >> 8)
        }
        // U16 / Hex / Bin / Ascii16 — просто слово; hex/bin/ascii клиент
        // пишет числом, как и в таблице приложения.
        _ => rawf.round().clamp(0.0, 65535.0) as u16,
    }
}

/// Разложить сырые единицы на слова Modbus в порядке байтов формата
/// (32/64-битные форматы: ABCD / CDAB / BADC / DCBA и порядки mbmap §6).
pub fn encode_words(rawf: f64, fmt: Fmt, regs: usize) -> Vec<u16> {
    let swap16 = |x: u16| -> u16 { (x << 8) | (x >> 8) };
    // перестановки — инволюции: кодирование зеркалит декодирование format.rs
    let (word_swap, byte_swap) = match fmt {
        Fmt::F32Cdab | Fmt::U32Cdab | Fmt::I32Cdab => (true, false),
        Fmt::F32Badc | Fmt::U32Badc | Fmt::I32Badc => (false, true),
        Fmt::F32Dcba | Fmt::U32Dcba | Fmt::I32Dcba => (true, true),
        Fmt::U64WordSwap | Fmt::I64WordSwap | Fmt::F64WordSwap => (true, false),
        Fmt::U64ByteSwap | Fmt::I64ByteSwap | Fmt::F64ByteSwap => (false, true),
        Fmt::U64FullSwap | Fmt::I64FullSwap | Fmt::F64FullSwap => (true, true),
        _ => (false, false),
    };
    if fmt.is_float() {
        let bits: u64 = if matches!(
            fmt,
            Fmt::F64 | Fmt::F64WordSwap | Fmt::F64ByteSwap | Fmt::F64FullSwap
        ) {
            rawf.to_bits()
        } else {
            (rawf as f32).to_bits() as u64
        };
        let mut w: Vec<u16> = (0..regs)
            .rev()
            .map(|i| ((bits >> (16 * i)) & 0xFFFF) as u16)
            .collect();
        if byte_swap {
            for x in &mut w {
                *x = swap16(*x);
            }
        }
        if word_swap {
            w.reverse();
        }
        w
    } else {
        // знаковые форматы сохраняют знак через дополнительный код
        let bits: u64 = match fmt {
            Fmt::I32 | Fmt::I32Cdab | Fmt::I32Badc | Fmt::I32Dcba => {
                (rawf.round().clamp(i32::MIN as f64, i32::MAX as f64) as i32) as u32 as u64
            }
            Fmt::I64 | Fmt::I64WordSwap | Fmt::I64ByteSwap | Fmt::I64FullSwap => {
                (rawf.round().clamp(i64::MIN as f64, i64::MAX as f64) as i64) as u64
            }
            _ => rawf.round().clamp(0.0, u64::MAX as f64) as u64,
        };
        let mut w: Vec<u16> = (0..regs)
            .rev()
            .map(|i| ((bits >> (16 * i)) & 0xFFFF) as u16)
            .collect();
        if byte_swap {
            for x in &mut w {
                *x = swap16(*x);
            }
        }
        if word_swap {
            w.reverse();
        }
        w
    }
}

/// Клиентская запись тэга: разворот масштаба, разрешение опроса по снапшоту
/// (эффективный slave уже подставлен движком, а коалесцинг мог свернуть
/// исходный опрос — пишет всегда тот опрос, что реально опрашивается)
/// и очередь записи Modbus (FC5/FC6 одним словом, FC16 — блоком).
pub fn write_tag_value(engine: &Engine, spec: &TagSpec, scaled: f64) -> Result<(), StatusCode> {
    let rawf = unscale(scaled, spec.mult, spec.div, spec.offset);
    let snap = engine.snapshot();
    let poll = snap.polls.iter().find(|p| {
        p.conn_id == spec.conn_id
            && p.func == spec.func
            && p.slave == spec.slave
            && spec.addr >= p.start
            && spec.addr < p.start.saturating_add(p.qty)
    });
    let Some(p) = poll else {
        return Err(StatusCode::BadNotWritable);
    };

    let res = if spec.is_bits {
        engine.write(p.id, spec.addr, if rawf >= 0.5 { 1 } else { 0 })
    } else {
        match spec.fmt.regs_per_value() {
            1 => engine.write(p.id, spec.addr, encode_word(rawf, spec.fmt)),
            n => {
                let mut words = encode_words(rawf, spec.fmt, n);
                words.resize(n, 0);
                engine.write_multi(p.id, spec.addr, words)
            }
        }
    };
    res.map_err(|_| StatusCode::BadNotWritable)
}

/// Встроенный OPC UA сервер: живёт в своём потоке с tokio-рантаймом.
pub struct OpcServer {
    handle: ServerHandle,
    thread: Option<std::thread::JoinHandle<()>>,
    listen: String,
    nodes: usize,
    ns: u16,
}

impl OpcServer {
    /// Поднять сервер на `listen` (`host:port`, пустой хост → 127.0.0.1).
    pub fn start(engine: Arc<Engine>, specs: OpcSpecs, listen: &str) -> Result<Self, String> {
        let (host, port) = parse_listen(listen)?;
        // SyncSampler внутри адресного пространства требует tokio-контекст уже
        // на этапе построения сервера, поэтому рантайм создаём ДО build и
        // входим в него; сам рантайм потом переедет в рабочий поток.
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .map_err(|e| format!("OPC UA: tokio-рантайм не создан: {e}"))?;
        // Guard входит в контекст только на время построения: он не Send,
        // а рантайм должен переехать в рабочий поток.
        let (server, handle, nodes, ns) = {
            let _enter = rt.enter();
            let pki = std::env::temp_dir().join("mbscada-opc-pki");
            let _ = std::fs::create_dir_all(&pki);

            let (server, handle) = ServerBuilder::new_anonymous("mbSCADA OPC UA")
                .application_uri(APP_URI)
                .product_uri(NAMESPACE_URI)
                .host(host)
                .port(port)
                .create_sample_keypair(true)
                .pki_dir(pki)
                .with_node_manager(simple_node_manager(
                    NamespaceMetadata {
                        namespace_uri: NAMESPACE_URI.to_string(),
                        ..Default::default()
                    },
                    "mbscada",
                ))
                .build()
                .map_err(|e| format!("OPC UA сервер не создан: {e}"))?;

            let ns = handle
                .get_namespace_index(NAMESPACE_URI)
                .ok_or("OPC UA: пространство имён mbscada не зарегистрировано")?;
            let nm = handle
                .node_managers()
                .get_of_type::<SimpleNodeManager>()
                .ok_or("OPC UA: node manager не найден")?;

            let root = NodeId::new(ns, "mbscada");
            let objects: NodeId = ObjectId::ObjectsFolder.into();
            let nodes = {
                let mut asp = nm.address_space().write();
                asp.add_folder(&root, "mbSCADA", "mbSCADA", &objects);
                let n = add_tag_nodes(&mut asp, &nm, &ns, &root, engine.clone(), &specs);
                let n = n + add_calc_nodes(&mut asp, &nm, &ns, &root, engine.clone(), &specs);
                let n = n + add_status_nodes(&mut asp, &nm, &ns, &root, engine.clone(), &specs);
                n
            };
            (server, handle, nodes, ns)
        };

        let thread = std::thread::Builder::new()
            .name("mbscada-opc".into())
            .spawn(move || {
                rt.block_on(async move {
                    let _ = server.run().await;
                });
            })
            .map_err(|e| format!("OPC UA: поток сервера не запущен: {e}"))?;

        Ok(Self {
            handle,
            thread: Some(thread),
            listen: listen.to_string(),
            nodes,
            ns,
        })
    }

    pub fn nodes(&self) -> usize {
        self.nodes
    }

    /// Индекс пространства имён mbscada (для построения NodeId клиентом).
    pub fn namespace_index(&self) -> u16 {
        self.ns
    }

    pub fn listen(&self) -> &str {
        &self.listen
    }

    pub fn running(&self) -> bool {
        self.thread.is_some()
    }

    /// Остановить сервер и дождаться потока.
    pub fn stop(&mut self) {
        self.handle.cancel();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for OpcServer {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.stop();
        }
    }
}

/// Папки опросов с переменными-тегами. Возвращает число созданных узлов.
/// Переменные с read-callback (значение из движка в момент Read) и, для
/// записываемых тэгов, write-callback (Modbus-запись через движок).
fn add_tag_nodes(
    asp: &mut AddressSpace,
    nm: &Arc<SimpleNodeManager>,
    ns: &u16,
    root: &NodeId,
    engine: Arc<Engine>,
    specs: &OpcSpecs,
) -> usize {
    // Группировка тегов по опросам: одна папка на опрос.
    let mut by_poll: BTreeMap<u32, Vec<&TagSpec>> = Default::default();
    for t in &specs.tags {
        by_poll.entry(t.poll_id).or_default().push(t);
    }
    let mut total = 0usize;
    for (poll_id, tags) in by_poll {
        total += tags.len();
        let folder = NodeId::new(*ns, format!("p{poll_id}"));
        let title = format!("Опрос {poll_id}");
        asp.add_folder(&folder, format!("p{poll_id}"), title, root);
        let mut vars = Vec::with_capacity(tags.len());
        for t in tags {
            let nid = NodeId::new(*ns, t.node_id.clone());
            let mut vb = VariableBuilder::new(&nid, t.name.clone(), t.name.clone())
                .data_type(if t.is_bits {
                    DataTypeId::Boolean
                } else {
                    DataTypeId::Double
                })
                .value(if t.is_bits {
                    Variant::from(false)
                } else {
                    Variant::from(0.0f64)
                });
            if t.writable {
                // Без CURRENT_WRITE сервис-слой вернёт клиенту BadNotWritable
                // до вызова write-callback.
                vb = vb.writable();
            }
            vars.push(vb.build());

            let eng = Arc::clone(&engine);
            let (pid, addr, is_bits) = (t.poll_id, t.addr, t.is_bits);
            nm.inner().add_read_callback(nid.clone(), move |_, _, _| {
                let dv = match eng.row_cell(pid, addr) {
                    None => DataValue::new_now_status(0.0, StatusCode::UncertainLastUsableValue),
                    Some(cell) => {
                        let status = quality_status(cell.quality);
                        let v = if is_bits {
                            Variant::from(cell.raw != 0)
                        } else {
                            Variant::from(cell.scaled)
                        };
                        DataValue::new_now_status(v, status)
                    }
                };
                Ok(dv)
            });
            if t.writable {
                let eng = Arc::clone(&engine);
                let spec = t.clone();
                nm.inner().add_write_callback(nid.clone(), move |dv, _| {
                    let Some(v) = dv.value else {
                        return StatusCode::BadTypeMismatch;
                    };
                    match variant_to_scaled(&v) {
                        Some(scaled) => match write_tag_value(&eng, &spec, scaled) {
                            Ok(()) => StatusCode::Good,
                            Err(s) => s,
                        },
                        None => StatusCode::BadTypeMismatch,
                    }
                });
            }
        }
        asp.add_variables(vars, &folder);
    }
    total
}

/// Папка Computed с вычисляемыми тэгами (значение движок считает каждый тик).
fn add_calc_nodes(
    asp: &mut AddressSpace,
    nm: &Arc<SimpleNodeManager>,
    ns: &u16,
    root: &NodeId,
    engine: Arc<Engine>,
    specs: &OpcSpecs,
) -> usize {
    if specs.calcs.is_empty() {
        return 0;
    }
    let folder = NodeId::new(*ns, "calc");
    asp.add_folder(&folder, "Computed", "Computed", root);
    let mut vars = Vec::with_capacity(specs.calcs.len());
    for c in &specs.calcs {
        let nid = NodeId::new(*ns, c.node_id.clone());
        vars.push(
            VariableBuilder::new(&nid, c.name.clone(), c.name.clone())
                .data_type(DataTypeId::Double)
                .value(Variant::from(0.0f64))
                .build(),
        );
        let eng = Arc::clone(&engine);
        let name = c.name.clone();
        nm.inner().add_read_callback(nid.clone(), move |_, _, _| {
            let dv = match eng.computed_value(&name) {
                Some((v, true)) => DataValue::new_now_status(v, StatusCode::Good),
                // Ошибка компиляции/ссылки или плохое качество источника:
                // последнее посчитанное значение остаётся, статус — Bad.
                Some((v, false)) => DataValue::new_now_status(v, StatusCode::BadDataUnavailable),
                None => DataValue::new_now_status(0.0, StatusCode::BadDataUnavailable),
            };
            Ok(dv)
        });
    }
    asp.add_variables(vars, &folder);
    specs.calcs.len()
}

/// Папка Status: на каждое соединение — online (Boolean), tx и errors (UInt64).
fn add_status_nodes(
    asp: &mut AddressSpace,
    nm: &Arc<SimpleNodeManager>,
    ns: &u16,
    root: &NodeId,
    engine: Arc<Engine>,
    specs: &OpcSpecs,
) -> usize {
    if specs.conns.is_empty() {
        return 0;
    }
    let folder = NodeId::new(*ns, "status");
    asp.add_folder(&folder, "Status", "Status", root);
    let mut total = 0usize;
    for c in &specs.conns {
        let cf = NodeId::new(*ns, format!("conn_{}", c.id));
        asp.add_folder(&cf, c.name.as_str(), c.name.as_str(), &folder);
        let mut vars = Vec::with_capacity(3);
        for suffix in ["online", "tx", "errors"] {
            let nid = NodeId::new(*ns, format!("conn_{}_{}", c.id, suffix));
            let name = format!("{} {suffix}", c.name);
            let (dt, init) = if suffix == "online" {
                (DataTypeId::Boolean, Variant::from(false))
            } else {
                (DataTypeId::UInt64, Variant::from(0u64))
            };
            vars.push(
                VariableBuilder::new(&nid, name.clone(), name.clone())
                    .data_type(dt)
                    .value(init)
                    .build(),
            );
            let eng = Arc::clone(&engine);
            let cid = c.id.clone();
            let sfx = suffix;
            nm.inner().add_read_callback(nid.clone(), move |_, _, _| {
                let dv = match eng.conn_status(&cid) {
                    Some((online, tx, errors)) => {
                        let v = match sfx {
                            "online" => Variant::from(online),
                            "tx" => Variant::from(tx),
                            _ => Variant::from(errors),
                        };
                        DataValue::new_now_status(v, StatusCode::Good)
                    }
                    None => DataValue::new_now_status(0u64, StatusCode::BadDataUnavailable),
                };
                Ok(dv)
            });
        }
        asp.add_variables(vars, &cf);
        total += 3;
    }
    total
}

/// Разбор `--listen`: `host:port`, голый порт (0.0.0.0) и голый хост (порт 4840).
/// Ошибка порта возвращается строкой — CLI печатает её по-человечески.
pub fn parse_listen(listen: &str) -> Result<(String, u16), String> {
    let s = listen.trim();
    match s.rsplit_once(':') {
        Some((h, p)) => {
            let port: u16 =
                p.parse().map_err(|_| format!("адрес '{listen}': порт должен быть числом"))?;
            let host = if h.trim().is_empty() { "127.0.0.1" } else { h.trim() };
            Ok((host.to_string(), port))
        }
        None => {
            if let Ok(port) = s.parse::<u16>() {
                Ok(("0.0.0.0".into(), port))
            } else {
                Ok((s.to_string(), 4840))
            }
        }
    }
}

/// Ранний чек адреса: сервер при занятом порте падает изнутри `run()`,
/// человек видит мгновенный вылет без причины. Дешёвый bind-чек до запуска
/// движка даёт понятное сообщение.
pub fn check_port_free(host: &str, port: u16) -> Result<(), String> {
    use std::net::TcpListener;
    match TcpListener::bind((host, port)) {
        Ok(l) => {
            drop(l);
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => Err(format!(
            "адрес {host}:{port} занят — там уже слушает другой OPC UA сервер (или другой mb-opc); выберите другой порт"
        )),
        Err(e) => Err(format!("адрес {host}:{port} недоступен: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mb_engine::ConnKind;

    #[test]
    fn parse_listen_forms() {
        assert_eq!(parse_listen("0.0.0.0:4840").unwrap(), ("0.0.0.0".into(), 4840));
        assert_eq!(parse_listen("127.0.0.1:4840").unwrap(), ("127.0.0.1".into(), 4840));
        assert_eq!(parse_listen(":4840").unwrap(), ("127.0.0.1".into(), 4840), "пустой хост — локально");
        // Старые формы моста: голый порт и голый хост.
        assert_eq!(parse_listen("14840").unwrap(), ("0.0.0.0".into(), 14840));
        assert_eq!(parse_listen("localhost").unwrap(), ("localhost".into(), 4840));
        assert!(parse_listen("host:abc").is_err());
    }

    #[test]
    fn free_port_passes_the_check() {
        // Порт 0 — ОС выдаст свободный; чек обязан пропустить.
        assert!(check_port_free("127.0.0.1", 0).is_ok());
    }

    #[test]
    fn occupied_port_is_a_message_not_a_panic() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let err = check_port_free("127.0.0.1", port).unwrap_err();
        assert!(err.contains("занят"), "неожиданный текст: {err}");
        drop(l);
    }

    /// Минимальный валидный опрос (у Poll нет Default — все поля значимые).
    pub(crate) fn poll(poll_id: u32, name: &str, start: u16, qty: u16) -> Poll {
        let mut labels = std::collections::HashMap::new();
        labels.insert("0".to_string(), name.to_string());
        Poll {
            id: poll_id,
            name: name.into(),
            conn_id: "c1".into(),
            slave: 1,
            func: 3,
            start,
            raw_start: start as u32,
            qty,
            scan_ms: 50,
            fmt: Fmt::U16,
            mult: 1.0,
            div: 1.0,
            offset: 0.0,
            unit: String::new(),
            enabled: true,
            base_one: false,
            notation: String::new(),
            labels,
            alarms: std::collections::HashMap::new(),
            source: String::new(),
            row_styles: std::collections::HashMap::new(),
            enums: std::collections::HashMap::new(),
            sentinels: std::collections::HashMap::new(),
            write_min: None,
            write_max: None,
            references: std::collections::HashMap::new(),
            roles: std::collections::HashMap::new(),
            bit_of: std::collections::HashMap::new(),
        }
    }

    #[test]
    fn tags_follow_poll_rows_and_labels() {
        let mut p = poll(7, "Температура", 100, 3);
        p.labels.insert("101".into(), "Датчик T2".into());
        let tags = tags_from_polls(&[p], &[]);
        assert_eq!(tags.len(), 3);
        assert_eq!(tags[0].addr, 100);
        assert_eq!(tags[2].addr, 102);
        assert_eq!(tags[1].node_id, "p7_101");
        assert_eq!(tags[0].name, "Температура[0100]", "метка есть только у addr 101");
        assert_eq!(tags[1].name, "Датчик T2");
        assert!(tags.iter().all(|t| t.writable), "FC3 — записываемый");
    }

    #[test]
    fn tags_step_by_regs_per_value() {
        let mut p = poll(9, "F", 10, 8);
        p.fmt = Fmt::F32Cdab;
        let tags = tags_from_polls(&[p], &[]);
        assert_eq!(tags.len(), 4, "8 регистров f32 = 4 строки-узла");
        assert_eq!(tags[1].addr, 12);
        assert!(!tags[0].is_bits);
    }

    #[test]
    fn input_polls_are_read_only_and_disabled_are_skipped() {
        let mut p = poll(5, "IR", 0, 2);
        p.func = 4;
        let mut off = poll(6, "Off", 0, 2);
        off.enabled = false;
        let tags = tags_from_polls(&[p, off][..], &[]);
        assert_eq!(tags.len(), 2);
        assert!(tags.iter().all(|t| !t.writable), "FC4 только чтение");
    }

    #[test]
    fn slave_zero_inherits_connection() {
        let mut p = poll(3, "H", 0, 2);
        p.slave = 0;
        let conns = [Connection {
            id: "c1".into(),
            name: "c1".into(),
            kind: ConnKind::Tcp,
            host: "127.0.0.1".into(),
            port: 502,
            serial: Default::default(),
            timeout_ms: 500,
            slave: 11,
            mbmap: None,
        }];
        let tags = tags_from_polls(&[p], &conns);
        assert_eq!(tags[0].slave, 11);
    }

    #[test]
    fn quality_maps_to_opc_status() {
        assert_eq!(quality_status(Quality::Good), StatusCode::Good);
        assert_eq!(quality_status(Quality::Off), StatusCode::UncertainLastUsableValue);
        assert_eq!(quality_status(Quality::Bad), StatusCode::BadCommunicationError);
    }

    #[test]
    fn unscale_inverts_the_poll_scaling() {
        // scaled = raw * mult / div + offset → raw = (scaled - offset)*div/mult
        let raw = unscale(25.0, 1.0, 1.0, 0.0);
        assert_eq!(raw, 25.0);
        let raw = unscale(100.5, 0.1, 1.0, -20.0); // raw = (100.5+20)/0.1 = 1205
        assert!((raw - 1205.0).abs() < 1e-9);
        // Нулевые множители не превращают запись в NaN/inf.
        let raw = unscale(5.0, 0.0, 0.0, 0.0);
        assert_eq!(raw, 5.0);
    }

    #[test]
    fn encode_word_orders_and_clamps() {
        assert_eq!(encode_word(-5.0, Fmt::I16), 65531); // дополнительный код
        assert_eq!(encode_word(300.0, Fmt::I16), 300);
        assert_eq!(encode_word(13330.0, Fmt::U16Swapped), 0x1234); // 13330 = 0x3412
        assert_eq!(encode_word(70000.0, Fmt::U16), 65535, "насыщение вместо переполнения");
        assert_eq!(encode_word(3.6, Fmt::U16), 4, "округление");
        // i16_swapped: -5 = 0xFFFB -> 0xFBFF
        assert_eq!(encode_word(-5.0, Fmt::I16Swapped), 0xFBFF);
    }

    #[test]
    fn encode_words_mbmap_orders() {
        // 100 = 0x0064: ABCD [0x0000, 0x0064]
        assert_eq!(encode_words(100.0, Fmt::U32Cdab, 2), vec![0x64, 0]); // слова наоборот
        assert_eq!(encode_words(100.0, Fmt::U32Badc, 2), vec![0, 0x6400]); // байты в словах
        assert_eq!(encode_words(100.0, Fmt::U32Dcba, 2), vec![0x6400, 0]); // всё наоборот
        assert_eq!(encode_words(-1.0, Fmt::I32Cdab, 2), vec![0xFFFF, 0xFFFF]);
        // полный реверс f64 self-обратим: кодируем и декодируем назад
        let w = encode_words(1.5, Fmt::F64FullSwap, 4);
        assert_eq!(w, vec![0, 0, 0, 0xF83F]); // 1.5 = 0x3FF8000000000000
        assert_eq!(
            mb_engine::format::decode(&w, Fmt::F64FullSwap),
            vec![1.5],
            "encode/decode взаимно обратны"
        );
        let w = encode_words(100_000.0, Fmt::U64WordSwap, 4);
        assert_eq!(
            mb_engine::format::decode(&w, Fmt::U64WordSwap),
            vec![100_000.0]
        );
    }

    #[test]
    fn encode_words_float_orders() {
        // 100.0 f32 = 0x42C80000 → hi 0x42C8, lo 0x0000
        assert_eq!(encode_words(100.0, Fmt::F32Abcd, 2), vec![0x42C8, 0x0000]);
        assert_eq!(encode_words(100.0, Fmt::F32Cdab, 2), vec![0x0000, 0x42C8]);
        assert_eq!(encode_words(100.0, Fmt::F32Badc, 2), vec![0xC842, 0x0000]);
        assert_eq!(encode_words(100.0, Fmt::F32Dcba, 2), vec![0x0000, 0xC842]);
    }

    #[test]
    fn encode_words_int_and_f64() {
        assert_eq!(encode_words(-1.0, Fmt::I32, 2), vec![0xFFFF, 0xFFFF]);
        assert_eq!(encode_words(100_000.0, Fmt::U32, 2), vec![0x0001, 0x86A0]);
        let w = encode_words(1.5, Fmt::F64, 4);
        assert_eq!(w.len(), 4);
        // 1.5 f64 = 0x3FF8000000000000
        assert_eq!(w, vec![0x3FF8, 0x0000, 0x0000, 0x0000]);
    }

    #[test]
    fn variant_numbers_convert() {
        assert_eq!(variant_to_scaled(&Variant::Double(1.5)), Some(1.5));
        assert_eq!(variant_to_scaled(&Variant::Boolean(true)), Some(1.0));
        assert_eq!(variant_to_scaled(&Variant::UInt16(7)), Some(7.0));
        assert_eq!(variant_to_scaled(&Variant::Int32(-3)), Some(-3.0));
        assert_eq!(variant_to_scaled(&Variant::String("x".into())), None);
    }

    #[test]
    fn specs_from_parts_group_everything() {
        let mut p = poll(1, "HR", 0, 2);
        p.slave = 0;
        let conns = [Connection {
            id: "c1".into(),
            name: "Цех".into(),
            kind: ConnKind::Tcp,
            host: "127.0.0.1".into(),
            port: 502,
            serial: Default::default(),
            timeout_ms: 500,
            slave: 5,
            mbmap: None,
        }];
        let computed = vec![ComputedTag {
            name: "ΔT".into(),
            expr: "{HR[0]} - {HR[1]}".into(),
            unit: "C".into(),
            decimals: 2,
        }];
        let specs = OpcSpecs::from_parts(std::slice::from_ref(&p), &computed, &conns);
        assert_eq!(specs.tags.len(), 2);
        assert_eq!(specs.tags[0].slave, 5, "slave 0 → из соединения");
        assert_eq!(specs.calcs.len(), 1);
        assert_eq!(specs.calcs[0].node_id, "calc_0");
        assert_eq!(specs.conns.len(), 1);
        assert_eq!(specs.conns[0].id, "c1");
    }
}
