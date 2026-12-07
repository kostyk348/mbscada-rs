//! E2E-тесты OPC-сервера: он должен подниматься, слушать порт, отдавать
//! значения из движка (read-callback, а не вторая копия), отдавать качество,
//! принимать клиентские записи (write-back в Modbus) и держать узлы
//! вычисляемых тэгов и статусов соединений.

use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mb_engine::{ConnKind, ComputedTag, Connection, Engine, EngineCfg, Fmt, Poll};
use mb_opc::{OpcSpecs, OpcServer};
use mb_sim::net::serve;
use mb_sim::Sim;
use opcua::client::{ClientBuilder, IdentityToken, Session};
use opcua::types::{
    AttributeId, DataValue, EndpointDescription, MessageSecurityMode, NodeId, NumericRange,
    ObjectId, ReadValueId, StatusCode, TimestampsToReturn, UserTokenPolicy, Variant, WriteValue,
};

fn free_port() -> u16 {
    // Слушаем 0 → ОС даёт свободный порт, затем отпускаем.
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    l.local_addr().unwrap().port()
}

/// Минимальный валидный опрос (у Poll нет Default).
fn poll(poll_id: u32, name: &str, start: u16, qty: u16) -> Poll {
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
        unit: "C".into(),
        enabled: true,
        base_one: false,
        notation: String::new(),
        labels,
        alarms: std::collections::HashMap::new(),
        source: String::new(),
    }
}

fn conn(port: u16) -> Connection {
    Connection {
        id: "c1".into(),
        name: "Плита".into(),
        kind: ConnKind::Tcp,
        host: "127.0.0.1".into(),
        port,
        serial: Default::default(),
        timeout_ms: 500,
        slave: 1,
    }
}

fn start_engine(port: u16, computed: Vec<ComputedTag>) -> (Arc<Engine>, Vec<Poll>) {
    let p = poll(1, "HR", 0, 4);
    let polls = vec![p.clone()];
    let engine = Arc::new(Engine::start_with(EngineCfg {
        connections: vec![conn(port)],
        polls: polls.clone(),
        rules: vec![],
        computed,
        log_path: None,
        archive_path: None,
        archive_points: 0,
        archive_rotate_bytes: 0,
        mqtt: None,
    }));
    (engine, polls)
}

fn wait_tcp(listen: &str) {
    let port: u16 = listen.rsplit_once(':').unwrap().1.parse().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("OPC UA сервер не слушает {listen}");
}

/// Клиентская сессия None/anonymous к тестовому серверу.
async fn client_session(port: u16) -> (Arc<Session>, tokio::task::JoinHandle<StatusCode>) {
    let mut client = ClientBuilder::new()
        .application_name("opc_it")
        .application_uri("urn:mbscada:opc_it")
        .trust_server_certs(false)
        .client()
        .expect("client built");
    let endpoint: EndpointDescription = (
        format!("opc.tcp://127.0.0.1:{port}/").as_str(),
        "None",
        MessageSecurityMode::None,
        UserTokenPolicy::anonymous(),
    )
        .into();
    let (session, event_loop) = client
        .connect_to_matching_endpoint(endpoint, IdentityToken::Anonymous)
        .await
        .expect("session connected");
    let handle = event_loop.spawn();
    session.wait_for_connection().await;
    (session, handle)
}

fn read_request(ns: u16, node: &str) -> ReadValueId {
    ReadValueId {
        node_id: NodeId::new(ns, node),
        attribute_id: AttributeId::Value as u32,
        index_range: NumericRange::None,
        data_encoding: Default::default(),
    }
}

#[test]
fn server_starts_accepts_connection_and_stops() {
    let mut sim = Sim::new(1);
    sim.holding[0] = 150;
    let sim_server = serve(sim, "127.0.0.1:0").expect("sim bind");
    let (engine, polls) = start_engine(sim_server.addr.port(), vec![]);

    // Дать движку один цикл опроса: значения появятся в строках.
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        engine.row_value(1, 0).is_some(),
        "движок успел прочитать значение строки"
    );

    let port = free_port();
    let listen = format!("127.0.0.1:{port}");
    let specs = OpcSpecs::from_parts(&polls, &[], &[conn(sim_server.addr.port())]);
    let mut srv = OpcServer::start(Arc::clone(&engine), specs, &listen)
        .expect("OPC-сервер должен подняться");

    assert!(srv.running());
    // Порт реально слушается: сервер стартовал в своём потоке.
    wait_tcp(&listen);

    srv.stop();
    assert!(!srv.running(), "сервер остановлен");
    sim_server.stop();
}

#[test]
fn client_reads_value_quality_status_and_writes_back() {
    let mut sim = Sim::new(1);
    sim.holding[0] = 150;
    sim.holding[1] = 60;
    let sim_server = serve(sim, "127.0.0.1:0").expect("sim bind");
    let sim_port = sim_server.addr.port();
    // Вычисляемый тэг проверяет папку Computed: 150 - 60 = 90.
    let calc = ComputedTag {
        name: "ΔT".into(),
        expr: "{HR[0]} - {HR[1]}".into(),
        unit: "C".into(),
        decimals: 2,
    };
    let (engine, polls) = start_engine(sim_port, vec![calc.clone()]);

    // Дать движку цикл опроса.
    std::thread::sleep(Duration::from_millis(400));
    assert!(engine.row_value(1, 0).is_some(), "движок опросил устройство");

    let port = free_port();
    let listen = format!("127.0.0.1:{port}");
    let specs = OpcSpecs::from_parts(&polls, &[calc], &[conn(sim_port)]);
    let (ntags, ncalcs, nconns) = (specs.tags.len(), specs.calcs.len(), specs.conns.len());
    let mut srv = OpcServer::start(Arc::clone(&engine), specs, &listen).expect("server");
    wait_tcp(&listen);
    let ns = srv.namespace_index();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("client runtime");
    eprintln!(
        "diag: ns={} srv_nodes={} tags={} calcs={} conns={}",
        srv.namespace_index(),
        srv.nodes(),
        ntags,
        ncalcs,
        nconns
    );
    rt.block_on(async move {
        let (session, ev) = client_session(port).await;

        // Диагностика: папка и тег по NodeClass (существование узлов, без
        // read-callback'ов).
        let diag = |node: &str| ReadValueId {
            node_id: NodeId::new(ns, node),
            attribute_id: AttributeId::NodeClass as u32,
            index_range: NumericRange::None,
            data_encoding: Default::default(),
        };
        let vals = session
            .read(
                &[diag("mbscada"), diag("p1"), diag("p1_0"),
                  ReadValueId {
                      node_id: ObjectId::RootFolder.into(),
                      attribute_id: AttributeId::NodeClass as u32,
                      index_range: NumericRange::None,
                      data_encoding: Default::default(),
                  }],
                TimestampsToReturn::Both,
                0.0,
            )
            .await
            .expect("diag read");
        eprintln!(
            "diag: folder={:?} poll_folder={:?} tag={:?} root={:?}",
            vals[0].status, vals[1].status, vals[2].status, vals[3].status
        );

        // 1. Значение тега приходит из движка (150), качество Good.
        let vals = session
            .read(&[read_request(ns, "p1_0")], TimestampsToReturn::Both, 0.0)
            .await
            .expect("read tag");
        assert_eq!(vals[0].status, Some(StatusCode::Good), "качество good → Good");
        assert_eq!(vals[0].value, Some(Variant::Double(150.0)), "значение из движка");

        // 2. Статус соединения: online = true, tx растёт.
        let vals = session
            .read(&[read_request(ns, "conn_c1_online"), read_request(ns, "conn_c1_tx")], TimestampsToReturn::Both, 0.0)
            .await
            .expect("read status");
        assert_eq!(vals[0].value, Some(Variant::Boolean(true)), "соединение онлайн");
        assert!(matches!(vals[1].value, Some(Variant::UInt64(n)) if n > 0), "tx счётчик идёт");

        // 3. Вычисляемый тэг: 150 - 60 = 90.
        let vals = session
            .read(&[read_request(ns, "calc_0")], TimestampsToReturn::Both, 0.0)
            .await
            .expect("read calc");
        assert_eq!(vals[0].value, Some(Variant::Double(90.0)), "ΔT посчитан движком");

        // 4. Write-back: клиент пишет 42 в p1_0 → в устройстве 42.
        let write = WriteValue {
            node_id: NodeId::new(ns, "p1_1"),
            attribute_id: AttributeId::Value as u32,
            index_range: NumericRange::None,
            value: DataValue {
                value: Some(Variant::Double(42.0)),
                ..Default::default()
            },
        };
        let res = session.write(&[write]).await.expect("write");
        assert_eq!(res[0], StatusCode::Good, "клиентская запись принята");

        // Запись асинхронная: движок ставит её в очередь и шлёт в устройство.
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let vals = session
                .read(&[read_request(ns, "p1_1")], TimestampsToReturn::Both, 0.0)
                .await
                .expect("read after write");
            if vals[0].value == Some(Variant::Double(42.0)) {
                break;
            }
            assert!(Instant::now() < deadline, "запись не долетела до устройства");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        // 5. Тег из Input (FC4) не был бы записываемым — здесь FC3, поэтому
        // проверяем отказ на несуществующем адресе опроса.
        let write = WriteValue {
            node_id: NodeId::new(ns, "p1_999"),
            attribute_id: AttributeId::Value as u32,
            index_range: NumericRange::None,
            value: DataValue {
                value: Some(Variant::Double(1.0)),
                ..Default::default()
            },
        };
        let res = session.write(&[write]).await.expect("write unknown node");
        assert_ne!(res[0], StatusCode::Good, "чужой/неизвестный узел не пишется");

        let _ = session.disconnect().await;
        let _ = ev.abort();
    });
    rt.shutdown_timeout(Duration::from_secs(1));

    srv.stop();
    sim_server.stop();
}

#[test]
fn tags_cover_every_poll_row() {
    let mut p = poll(9, "IR", 10, 5);
    p.func = 4;
    let specs = OpcSpecs::from_parts(std::slice::from_ref(&p), &[], &[]);
    assert_eq!(specs.tags.len(), 5);
    assert_eq!(specs.tags.first().unwrap().addr, 10);
    assert_eq!(specs.tags.last().unwrap().addr, 14);
    assert!(specs.tags.iter().all(|t| t.poll_id == 9));
    assert!(specs.tags.iter().all(|t| !t.writable), "FC4 — только чтение");
}
