//! OPC UA сервер mbSCADA — встроенный, без OpenSSL.
//!
//! Модель простая и честная: каждый тег проекта — **переменная** адресного
//! пространства, значение которой сервер спрашивает у движка в момент `Read`
//! (read-callback). Никакого «pump»-цикла и второй копии значений: прочитал
//! клиент — прочитали из движка, OPC-сервер не расходится с таблицей в UI.
//!
//! Почему `async-opcua` 0.19, а не синхронный `opcua` 0.12: 0.12 тянет
//! OpenSSL (vendored), который не собирается на машинах без полноценного
//! perl/openssl-dev. В 0.19 криптография на чистых Rust-крейтах — сборка
//! OPC перестаёт быть особым случаем.

use std::sync::Arc;

use opcua::server::address_space::VariableBuilder;
use opcua::server::diagnostics::NamespaceMetadata;
use opcua::server::node_manager::memory::{simple_node_manager, SimpleNodeManager};
use opcua::server::{ServerBuilder, ServerHandle};
use opcua::types::{DataTypeId, DataValue, NodeId, ObjectId, Variant};
use mb_engine::Engine;

/// URI пространства имён и приложения OPC-сервера.
pub const NAMESPACE_URI: &str = "urn:mbscada:opc";

/// Описание одной переменной адресного пространства.
#[derive(Debug, Clone, PartialEq)]
pub struct TagSpec {
    pub poll_id: u32,
    pub addr: u16,
    /// Идентификатор узла внутри пространства имён (например `p1_0`).
    pub node_id: String,
    /// Отображаемое имя (заголовок строки таблицы).
    pub name: String,
}

/// Построить список тегов из опросов проекта.
pub fn tags_from_polls(polls: &[mb_engine::Poll]) -> Vec<TagSpec> {
    let mut out = Vec::new();
    for p in polls {
        for i in 0..p.qty {
            let addr = p.start.saturating_add(i);
            out.push(TagSpec {
                poll_id: p.id,
                addr,
                node_id: format!("p{}_{}", p.id, addr),
                name: format!("{}[{}]", p.name, addr),
            });
        }
    }
    out
}

/// Встроенный OPC UA сервер: живёт в своём потоке с tokio-рантаймом.
pub struct OpcServer {
    handle: ServerHandle,
    thread: Option<std::thread::JoinHandle<()>>,
    listen: String,
    nodes: usize,
}

impl OpcServer {
    /// Поднять сервер на `listen` (`host:port`, пустой хост → 127.0.0.1).
    pub fn start(engine: Arc<Engine>, tags: Vec<TagSpec>, listen: &str) -> Result<Self, String> {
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
        let (server, handle, nodes) = {
            let _enter = rt.enter();
            let pki = std::env::temp_dir().join("mbscada-opc-pki");
            let _ = std::fs::create_dir_all(&pki);

            let (server, handle) = ServerBuilder::new_anonymous("mbSCADA OPC UA")
                .application_uri(NAMESPACE_URI)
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

            let parent: NodeId = ObjectId::ObjectsFolder.into();
            let mut vars = Vec::with_capacity(tags.len());
            for t in &tags {
                let nid = NodeId::new(ns, t.node_id.clone());
                vars.push(
                    VariableBuilder::new(&nid, t.name.clone(), t.name.clone())
                        .data_type(DataTypeId::Double)
                        .value(Variant::from(0.0f64))
                        .build(),
                );
                let eng = Arc::clone(&engine);
                let (pid, addr) = (t.poll_id, t.addr);
                nm.inner().add_read_callback(nid, move |_, _, _| {
                    let v = eng.row_value(pid, addr).unwrap_or(f64::NAN);
                    Ok(DataValue::new_now(v))
                });
            }
            let nodes = vars.len();
            {
                // RwLock здесь parking_lot — guard без Result.
                let mut asp = nm.address_space().write();
                asp.add_variables(vars, &parent);
            }
            (server, handle, nodes)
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
        })
    }

    pub fn nodes(&self) -> usize {
        self.nodes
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

/// `host:port` → (host, port). Пустой хост → 127.0.0.1 (не выставляем порт в сеть молча).
pub fn parse_listen(listen: &str) -> Result<(String, u16), String> {
    let s = listen.trim();
    let (h, p) = s
        .rsplit_once(':')
        .ok_or_else(|| format!("адрес '{listen}': ожидается host:port"))?;
    let port: u16 = p
        .parse()
        .map_err(|_| format!("адрес '{listen}': порт должен быть числом"))?;
    let host = if h.trim().is_empty() { "127.0.0.1" } else { h.trim() };
    Ok((host.to_string(), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_listen_forms() {
        assert_eq!(parse_listen("0.0.0.0:4840").unwrap(), ("0.0.0.0".into(), 4840));
        assert_eq!(parse_listen("127.0.0.1:4840").unwrap(), ("127.0.0.1".into(), 4840));
        assert_eq!(parse_listen(":4840").unwrap(), ("127.0.0.1".into(), 4840), "пустой хост — локально");
        assert!(parse_listen("4840").is_err());
        assert!(parse_listen("host:abc").is_err());
    }

    /// Минимальный валидный опрос (у Poll нет Default — все поля значимые).
    pub(crate) fn poll(poll_id: u32, name: &str, start: u16, qty: u16) -> mb_engine::Poll {
        let mut labels = std::collections::HashMap::new();
        labels.insert("0".to_string(), name.to_string());
        mb_engine::Poll {
            id: poll_id,
            name: name.into(),
            conn_id: "c1".into(),
            slave: 1,
            func: 3,
            start,
            raw_start: start as u32,
            qty,
            scan_ms: 50,
            fmt: mb_engine::Fmt::U16,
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
        }
    }

    #[test]
    fn tags_follow_poll_rows() {
        let p = poll(7, "Температура", 100, 3);
        let tags = tags_from_polls(&[p]);
        assert_eq!(tags.len(), 3);
        assert_eq!(tags[0].addr, 100);
        assert_eq!(tags[2].addr, 102);
        assert_eq!(tags[1].node_id, "p7_101");
        assert_eq!(tags[0].name, "Температура[100]");
    }
}
