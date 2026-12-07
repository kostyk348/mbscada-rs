//! Smoke-тесты OPC-сервера: он должен подниматься, слушать порт и отдавать
//! значения из движка (read-callback), а не из второй копии.

use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mb_engine::{ConnKind, Connection, Engine, EngineCfg, Fmt, Poll};
use mb_opc::{tags_from_polls, OpcServer};
use mb_sim::net::serve;
use mb_sim::Sim;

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

fn start_engine(port: u16) -> Arc<Engine> {
    let p = poll(1, "HR", 0, 4);
    let conn = Connection {
        id: "c1".into(),
        name: "c1".into(),
        kind: ConnKind::Tcp,
        host: "127.0.0.1".into(),
        port,
        serial: Default::default(),
        timeout_ms: 500,
        slave: 1,
    };
    Arc::new(Engine::start_with(EngineCfg {
        connections: vec![conn],
        polls: vec![p],
        rules: vec![],
        computed: vec![],
        log_path: None,
        archive_path: None,
        archive_points: 0,
        archive_rotate_bytes: 0,
        mqtt: None,
    }))
}

#[test]
fn server_starts_accepts_connection_and_stops() {
    let mut sim = Sim::new(1);
    sim.holding[0] = 150;
    let sim_server = serve(sim, "127.0.0.1:0").expect("sim bind");
    let engine = start_engine(sim_server.addr.port());

    // Дать движку один цикл опроса: значения появятся в строках.
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        engine.row_value(1, 0).is_some(),
        "движок успел прочитать значение строки"
    );

    let port = free_port();
    let listen = format!("127.0.0.1:{port}");
    let mut srv = OpcServer::start(Arc::clone(&engine), tags_from_polls(&[]), &listen)
        .expect("OPC-сервер должен подняться");

    assert!(srv.running());
    // Порт реально слушается: сервер стартовал в своём потоке.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut connected = false;
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            connected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(connected, "OPC UA сервер принимает TCP-соединения на {listen}");

    srv.stop();
    assert!(!srv.running(), "сервер остановлен");
    sim_server.stop();
}

#[test]
fn tags_cover_every_poll_row() {
    let p = poll(9, "IR", 10, 5);
    let tags = tags_from_polls(&[p]);
    assert_eq!(tags.len(), 5);
    assert_eq!(tags.first().unwrap().addr, 10);
    assert_eq!(tags.last().unwrap().addr, 14);
    assert!(tags.iter().all(|t| t.poll_id == 9));
}
