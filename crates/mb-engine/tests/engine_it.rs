//! End-to-end engine tests against the simulator (TCP and RTU-over-TCP).

use mb_engine::{
    AlarmSpec, ComputedTag, Cond, ConnKind, Connection, Engine, EngineCfg, Fmt, Poll, Rule,
    Severity,
};
use mb_sim::net::{serve, serve_rtu};
use mb_sim::Sim;
use std::collections::HashMap;
use std::time::Duration;

fn conn(id: &str, kind: ConnKind, port: u16) -> Connection {
    Connection {
        id: id.into(),
        name: id.into(),
        kind,
        host: "127.0.0.1".into(),
        port,
        serial: Default::default(),
        timeout_ms: 500,
        slave: 1,
        mbmap: None,
    }
}

fn poll(conn_id: &str) -> Poll {
    let mut alarms = HashMap::new();
    alarms.insert(
        "0".to_string(),
        AlarmSpec {
            hihi: Some(100.0),
            msg_hihi: "ПЕРЕГРЕВ".into(),
            ..Default::default()
        },
    );
    let mut labels = HashMap::new();
    labels.insert("0".to_string(), "Температура".into());
    Poll {
        id: 1,
        name: "HR".into(),
        conn_id: conn_id.into(),
        slave: 1,
        func: 3,
        start: 0,
        raw_start: 0,
        qty: 4,
        scan_ms: 50,
        fmt: Fmt::U16,
        mult: 1.0,
        div: 1.0,
        offset: 0.0,
        unit: "°C".into(),
        enabled: true,
        base_one: false,
        notation: String::new(),
        labels,
        alarms,
        source: String::new(),
        row_styles: HashMap::new(),
        enums: HashMap::new(),
        sentinels: HashMap::new(),
        write_min: None,
        write_max: None,
        references: HashMap::new(),
        roles: HashMap::new(),
        bit_of: HashMap::new(),
    }
}

fn hot_rule() -> Rule {
    Rule {
        id: 1,
        name: "Перегрев".into(),
        poll: 1,
        offset: 0,
        cond: Cond::Gt { v: 100 },
        fg: Some("#ffffff".into()),
        bg: Some("#ef4444".into()),
        blink: true,
        severity: Some(Severity::Critical),
        message: Some("T > 100".into()),
        text: None,
    }
}

fn seeded() -> Sim {
    let mut sim = Sim::new(1);
    sim.holding[0] = 150; // triggers alarm + rule
    sim.holding[1] = 7;
    sim
}

#[test]
fn tcp_poll_alarm_rule_and_write() {
    let server = serve(seeded(), "127.0.0.1:0").expect("bind");
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![poll("c1")],
        vec![hot_rule()],
    );

    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();

    assert!(snap.running);
    assert!(snap.connections[0].stats.online, "connected");
    assert!(snap.connections[0].stats.rx >= 1, "received responses");
    let p = &snap.polls[0];
    assert_eq!(p.rows[0].value, 150.0);
    assert_eq!(p.rows[0].name, "Температура");
    assert_eq!(p.rows[0].unit, "°C");
    assert_eq!(p.rows[0].alarm_level, "hihi", "hi-hi alarm fired");
    assert_eq!(p.rows[0].bg.as_deref(), Some("#ef4444"), "rule colours row");
    assert!(p.rows[0].blink);
    assert_eq!(p.rows[1].value, 7.0);

    // write a register through the engine
    eng.write(1, 1, 42).expect("queued");
    std::thread::sleep(Duration::from_millis(250));
    let snap2 = eng.snapshot();
    assert_eq!(snap2.polls[0].rows[1].value, 42.0, "write reflected");
}

#[test]
fn rtu_over_tcp_uses_same_framing() {
    // Serves RTU frames over TCP: exercises the exact code path used by a
    // real serial (COM) port.
    let server = serve_rtu(seeded(), "127.0.0.1:0").expect("bind");
    let eng = Engine::start(
        vec![conn("c1", ConnKind::RtuOverTcp, server.addr.port())],
        vec![poll("c1")],
        vec![],
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    assert!(snap.connections[0].stats.online, "RTU connection online");
    assert_eq!(snap.polls[0].rows[0].value, 150.0, "RTU value decoded");
    assert_eq!(snap.polls[0].rows[1].value, 7.0);
}

#[test]
fn disconnected_is_reported() {
    let eng = Engine::start(vec![conn("c1", ConnKind::Tcp, 1)], vec![poll("c1")], vec![]);
    std::thread::sleep(Duration::from_millis(1200));
    let snap = eng.snapshot();
    assert!(!snap.connections[0].stats.online, "must not claim online");
    assert!(snap.connections[0].stats.errors >= 1, "errors counted");
    assert!(
        !snap.connections[0].stats.last_error.is_empty(),
        "error surfaced"
    );
}

/// Two branches on the same target: the first matching branch wins
/// (Modbus Poll precedence), and a branch may substitute dynamic text.
fn style_rule(id: u32, lo: i64, hi: i64, bg: &str, text: Option<&str>) -> Rule {
    Rule {
        id,
        name: format!("b{id}"),
        poll: 1,
        offset: 0,
        cond: Cond::InRange { lo, hi },
        fg: Some("#000000".into()),
        bg: Some(bg.into()),
        blink: false,
        severity: None,
        message: None,
        text: text.map(|t| t.into()),
    }
}

#[test]
fn branch_order_and_dynamic_text() {
    let server = serve(seeded(), "127.0.0.1:0").expect("bind");
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![poll("c1")],
        vec![
            // branch 1: 120..200 — the seeded 150 must match THIS one
            style_rule(1, 120, 200, "#22c55e", Some("ГОТОВ")),
            // branch 2 also matches 150, but branch 1 has precedence
            style_rule(2, 100, 300, "#ef4444", Some("ПЕРЕГРЕВ")),
        ],
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    let row = &snap.polls[0].rows[0];
    assert_eq!(row.value, 150.0);
    assert_eq!(
        row.bg.as_deref(),
        Some("#22c55e"),
        "first matching branch wins"
    );
    assert_eq!(row.name, "ГОТОВ", "branch text replaces the row label");
    // The poll's AlarmSpec (hihi=100) is independent of style branches and
    // still reports its threshold alarm.
    assert_eq!(row.alarm_level, "hihi");
}

#[test]
fn thirty_two_branches_per_row() {
    let server = serve(seeded(), "127.0.0.1:0").expect("bind");
    let rules: Vec<Rule> = (0..32)
        .map(|i| Rule {
            id: i as u32,
            name: format!("b{i}"),
            poll: 1,
            offset: 0,
            cond: Cond::Gt { v: i as i64 - 1 },
            fg: None,
            bg: Some(format!("#{:06x}", 0x100000 + i * 0x2020)),
            blink: false,
            severity: None,
            message: None,
            text: None,
        })
        .collect();
    // Sanity: branch counting / cap semantics for the UI editor.
    assert_eq!(mb_engine::branch_count(&rules, 1, 0), 32);
    assert!(mb_engine::branch_count(&rules, 2, 0) == 0);

    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![poll("c1")],
        rules,
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    let row = &snap.polls[0].rows[0];
    // value 150 matches branches with threshold <= 150; ordered evaluation
    // keeps the LOWEST threshold (id 0) in force.
    assert_eq!(
        row.bg.as_deref(),
        Some("#100000"),
        "branch order = list order"
    );
}

// ------------------------------------------------- computed tags + log file

fn ctag(name: &str, expr: &str) -> ComputedTag {
    ComputedTag {
        name: name.into(),
        expr: expr.into(),
        unit: String::new(),
        decimals: 2,
    }
}

fn find<'a>(snap: &'a mb_engine::Snapshot, name: &str) -> &'a mb_engine::ComputedView {
    snap.computed.iter().find(|c| c.name == name).unwrap()
}

#[test]
fn computed_tags_evaluate_from_labels_and_aliases() {
    let server = serve(seeded(), "127.0.0.1:0").expect("bind");
    // sim.holding = [150, 7, ...]; label of addr 0 is "Температура"
    let eng = Engine::start_with(EngineCfg {
        connections: vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        polls: vec![poll("c1")],
        rules: vec![],
        computed: vec![
            ctag("Двойная", "{Температура} * 2"),
            ctag("Разница", "{p1:1} - {Температура}"),
            ctag("НетТэга", "{Нет такого} + 1"),
            ctag("Деление", "1 / 0"),
            ctag("ПлохойСинтаксис", "2 +"),
        ],
        log_path: None,
        archive_path: None,
        archive_points: 0,
        archive_rotate_bytes: 64 * 1024 * 1024,
    mqtt: None,
    });
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();

    let d = find(&snap, "Двойная");
    assert!(d.ok, "ok: {}", d.err);
    assert_eq!(d.value, 300.0, "scaled from the labeled row");

    let r = find(&snap, "Разница");
    assert!(r.ok);
    assert_eq!(r.value, 7.0 - 150.0, "p1:1 alias = 7, label = 150");

    let nt = find(&snap, "НетТэга");
    assert!(!nt.ok);
    assert!(nt.err.contains("Нет такого"), "err: {}", nt.err);

    let div = find(&snap, "Деление");
    assert!(!div.ok);
    assert!(div.err.contains("ноль"));

    let syn = find(&snap, "ПлохойСинтаксис");
    assert!(!syn.ok, "compile error surfaced");
    assert!(!syn.err.is_empty());
}

#[test]
fn event_log_file_receives_journal_lines() {
    let server = serve(seeded(), "127.0.0.1:0").expect("bind");
    let dir = std::env::temp_dir().join(format!("mbscada-log-it-{}", std::process::id()));
    let path = dir.join("journal.log");
    let _ = std::fs::remove_dir_all(&dir);

    let eng = Engine::start_with(EngineCfg {
        connections: vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        polls: vec![poll("c1")],
        rules: vec![],
        computed: vec![],
        log_path: Some(path.to_string_lossy().into_owned()),
        archive_path: None,
        archive_points: 0,
        archive_rotate_bytes: 64 * 1024 * 1024,
    mqtt: None,
    });
    std::thread::sleep(Duration::from_millis(500));
    drop(eng); // flushes the "движок остановлен" line

    let s = std::fs::read_to_string(&path).expect("log file written");
    assert!(s.contains("движок запущен"), "start event: {s}");
    assert!(s.contains("[SYS] engine:"), "system events tagged: {s}");
    assert!(s.contains("[RX]"), "poll exchanges logged: {s}");
    assert!(s.contains("движок остановлен"), "stop event: {s}");
    // Timestamped lines, not just HH:MM:SS
    assert!(s.contains(" [RX] "), "format: {{stamp}} [DIR] conn: text");
    let _ = std::fs::remove_dir_all(&dir);
}

// ------------------------------------------------ typed formats + row regs

#[test]
fn typed_poll_f32_row_regs_and_typed_write() {
    // 1.0f32 = 0x3F800000 -> words ABCD [0x3F80, 0x0000]; -2.0f32 = 0xC0000000.
    let mut sim = Sim::new(1);
    sim.holding[0] = 0x3F80;
    sim.holding[1] = 0x0000;
    sim.holding[2] = 0xC000;
    sim.holding[3] = 0x0000;
    let server = serve(sim, "127.0.0.1:0").expect("bind");

    let mut p = poll("c1");
    p.fmt = Fmt::F32Abcd;
    p.qty = 4; // 4 registers -> 2 float rows
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![p],
        vec![],
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    let rows = &snap.polls[0].rows;
    assert_eq!(rows.len(), 2, "4 registers -> 2 float rows");
    assert_eq!(rows[0].value, 1.0);
    assert_eq!(
        rows[0].regs,
        vec![0x3F80, 0x0000],
        "row carries its registers"
    );
    assert_eq!(rows[1].value, -2.0);
    assert_eq!(rows[0].scaled, 1.0, "scaled present for the UI");

    // Typed write: 30.0f32 = 0x41F00000 -> words [0x41F0, 0x0000]
    eng.write_multi(1, 0, vec![0x41F0, 0x0000]).expect("queued");
    std::thread::sleep(Duration::from_millis(300));
    let snap2 = eng.snapshot();
    assert_eq!(snap2.polls[0].rows[0].value, 30.0, "typed write reflected");
}

#[test]
fn log_filter_by_function_and_unit() {
    // Два разных опроса: FC3 unit 1 и FC4 unit 2 — фильтр должен их различать.
    let mut bank = mb_sim::SimBank::new();
    bank.add_unit(1, mb_sim::DataSizes::uniform(16));
    bank.add_unit(2, mb_sim::DataSizes::uniform(16));
    let server = mb_sim::net::serve_bank(bank, "127.0.0.1:0").expect("bind");

    let mut p3 = poll("c1");
    p3.id = 1;
    p3.func = 3;
    p3.slave = 1;
    let mut p4 = poll("c1");
    p4.id = 2;
    p4.name = "IR".into();
    p4.func = 4;
    p4.slave = 2;

    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![p3, p4],
        vec![],
    );
    std::thread::sleep(Duration::from_millis(500));

    let all = eng.log_filtered(None, None, 500);
    assert!(!all.is_empty(), "лог не пуст");
    let framed = all.iter().filter(|e| e.func.is_some()).count();
    assert!(framed >= 2, "в логе есть записи обмена с кодом функции: {framed}");
    assert!(all.iter().any(|e| e.dir == "TX"), "монитор показывает запросы, не только ответы");

    let fc3 = eng.log_filtered(Some(3), None, 500);
    assert!(!fc3.is_empty(), "FC3 обмены есть");
    assert!(fc3.iter().all(|e| e.func == Some(3)), "фильтр по FC3 строгий");

    let unit2 = eng.log_filtered(None, Some(2), 500);
    assert!(!unit2.is_empty(), "обмены со slave 2 есть");
    assert!(unit2.iter().all(|e| e.unit == Some(2)), "фильтр по unit строгий");

    let both = eng.log_filtered(Some(4), Some(2), 500);
    assert!(!both.is_empty(), "FC4 + unit 2 есть");
    assert!(both.iter().all(|e| e.func == Some(4) && e.unit == Some(2)));

    assert!(eng.log_filtered(Some(16), None, 500).is_empty(), "записи нет — пусто");
    assert_eq!(eng.log_functions(), vec![3, 4], "список функций из лога");
    assert_eq!(eng.log_units(), vec![1, 2], "список unit'ов из лога");

    server.stop();
}

#[test]
fn trend_archive_records_polls_and_exports_csv() {
    let mut sim = Sim::new(1);
    sim.holding[0] = 42;
    let server = serve(sim, "127.0.0.1:0").expect("bind");

    // Архив только в памяти: 500 точек на серию.
    let eng = Engine::start_with(EngineCfg {
        connections: vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        polls: vec![poll("c1")],
        rules: vec![],
        computed: vec![],
        log_path: None,
        archive_path: None,
        archive_points: 500,
        archive_rotate_bytes: 1 << 20,
    mqtt: None,
    });
    assert!(eng.archive_enabled(), "архив включён при archive_points > 0");

    std::thread::sleep(Duration::from_millis(500));
    let mut n = eng.archive_len(1, 0);
    // Опрос каждые 50 мс — за 500 мс должно быть несколько точек.
    if n < 2 {
        std::thread::sleep(Duration::from_millis(400));
        n = eng.archive_len(1, 0);
    }
    assert!(n >= 2, "точки тренда пишутся: {n}");

    let pts = eng.archive_query(1, 0, 0, u64::MAX, 1000);
    assert!(!pts.is_empty(), "запрос тренда возвращает точки");
    assert!(
        pts.iter().all(|p| (p.value - 42.0).abs() < 0.001),
        "в тренд идёт скалированное значение: {:?}",
        pts.iter().map(|p| p.value).take(3).collect::<Vec<_>>()
    );
    // Точки идут по времени и не дублируются.
    let mut prev = 0u64;
    for p in &pts {
        assert!(p.ts_ms >= prev, "тренд упорядочен по времени");
        prev = p.ts_ms;
    }

    let csv = eng.archive_csv(Some(1), 0, u64::MAX);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "ts_ms,poll,addr,value", "шапка CSV");
    assert!(lines.len() > 1, "в CSV есть строки значений: {}", lines.len());
    assert!(lines[1].starts_with(&format!("{}", pts.first().unwrap().ts_ms)));

    let series = eng.archive_series();
    assert!(series.contains(&(1u32, 0u16)), "серия poll1/addr0 в списке: {series:?}");

    server.stop();
}

#[test]
fn archive_off_by_default() {
    let server = serve(seeded(), "127.0.0.1:0").expect("bind");
    let eng = Engine::start_with(EngineCfg {
        connections: vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        polls: vec![poll("c1")],
        rules: vec![],
        computed: vec![],
        log_path: None,
        archive_path: None,
        archive_points: 0,
        archive_rotate_bytes: 0,
    mqtt: None,
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(!eng.archive_enabled(), "по умолчанию архив выключен");
    assert_eq!(eng.archive_len(1, 0), 0);
    assert!(eng.archive_query(1, 0, 0, u64::MAX, 100).is_empty());
    assert!(eng.archive_csv(None, 0, u64::MAX).is_empty());
    server.stop();
}

#[test]
fn mqtt_publishes_changes_only() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    // Мини-брокер: CONNACK, затем собирает PUBLISH-пакеты.
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let mqtt_port = l.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
        let read_packet = |s: &mut std::net::TcpStream| -> Option<Vec<u8>> {
            let mut head = [0u8; 1];
            s.read_exact(&mut head).ok()?;
            let mut len = 0usize;
            let mut shift = 0;
            loop {
                let mut b = [0u8; 1];
                s.read_exact(&mut b).ok()?;
                len |= ((b[0] & 0x7F) as usize) << shift;
                shift += 7;
                if b[0] & 0x80 == 0 { break; }
            }
            let mut body = vec![0u8; len];
            s.read_exact(&mut body).ok()?;
            Some(body)
        };
        let _connect = read_packet(&mut s);
        s.write_all(&[0x20, 0x02, 0x00, 0x00]).unwrap();
        // Собираем всё, что клиент опубликует, пока тест не закроет соединение.
        while let Some(body) = read_packet(&mut s) {
            let text = String::from_utf8_lossy(&body).to_string();
            if tx.send(text).is_err() { break; }
        }
    });

    let server = serve(seeded(), "127.0.0.1:0").expect("bind sim");
    let eng = Engine::start_with(EngineCfg {
        connections: vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        polls: vec![poll("c1")],
        rules: vec![],
        computed: vec![],
        log_path: None,
        archive_path: None,
        archive_points: 0,
        archive_rotate_bytes: 0,
        mqtt: Some(mb_engine::MqttCfg {
            host: "127.0.0.1".into(),
            port: mqtt_port,
            client_id: "test".into(),
            keepalive_s: 30,
            topic_prefix: "plant".into(),
            timeout_ms: 1000,
            ..Default::default()
        }),
    });
    std::thread::sleep(Duration::from_millis(500));

    assert!(eng.mqtt_status().enabled, "MQTT включён");
    assert!(eng.mqtt_status().connected, "подключение к брокеру установлено");

    // Первый опрос публикует все изменённые (то есть все) строки.
    let mut got: Vec<String> = Vec::new();
    while let Ok(t) = rx.recv_timeout(Duration::from_millis(300)) {
        got.push(t);
    }
    assert!(!got.is_empty(), "публикации пришли");
    assert!(got.iter().any(|t| t.contains("plant/1/0")), "топик значения: {got:?}");
    assert!(got.iter().any(|t| t.contains("150")), "значение 150 опубликовано: {got:?}");

    // Значения не меняются → второй опрос ничего нового не шлёт.
    let before = eng.mqtt_status().published;
    std::thread::sleep(Duration::from_millis(400));
    let after = eng.mqtt_status().published;
    assert_eq!(before, after, "публикация только по изменению: {before} -> {after}");

    server.stop();
}

#[test]
fn enum_and_sentinel_labels_show_as_tags() {
    let mut sim = Sim::new(1);
    sim.holding[0] = 2; // enum → «Starting»
    sim.holding[1] = 5; // без подписи
    sim.holding[2] = 0xFFFF; // sentinel → «Unimplemented»
    let server = serve(sim, "127.0.0.1:0").expect("bind");
    let mut p = poll("c1");
    p.qty = 3;
    p.enums.insert("2".into(), "Starting".into());
    p.sentinels.insert("65535".into(), "Unimplemented".into());
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![p],
        vec![],
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    let rows = &snap.polls[0].rows;
    // enum-подпись подменяет число в строке (engine → UI tag)
    assert_eq!(rows[0].tag.as_deref(), Some("Starting"));
    assert_eq!(rows[1].tag, None, "значение без таблицы — без подписи");
    // sentinel тоже подписывается (enum при совпадении приоритетнее)
    assert_eq!(rows[2].tag.as_deref(), Some("Unimplemented"));
}

#[test]
fn sentinel_value_does_not_raise_alarms() {
    let mut sim = Sim::new(1);
    sim.holding[0] = 0xFFFF; // резервное значение, не измерение
    sim.holding[1] = 150; // настоящее превышение
    let server = serve(sim, "127.0.0.1:0").expect("bind");
    let mut p = poll("c1");
    p.qty = 2;
    p.alarms.insert(
        "1".to_string(),
        AlarmSpec { hihi: Some(100.0), ..Default::default() },
    );
    p.sentinels.insert("65535".into(), "Unimplemented".into());
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![p],
        vec![],
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    let rows = &snap.polls[0].rows;
    assert_eq!(rows[0].alarm_level, "ok", "sentinel не считается превышением");
    assert_eq!(rows[1].alarm_level, "hihi", "обычное превышение срабатывает");
}

#[test]
fn write_limits_reject_out_of_range_values() {
    let server = serve(seeded(), "127.0.0.1:0").expect("bind");
    let mut p = poll("c1");
    p.write_min = Some(5.0);
    p.write_max = Some(30.0);
    p.mult = 0.1; // инженерное значение = raw * 0.1
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![p],
        vec![],
    );
    std::thread::sleep(Duration::from_millis(400));
    // 4 * 0.1 = 0.4 — ниже write_min 5: отклонено до отправки
    let err = eng.write(1, 0, 4).unwrap_err();
    assert!(err.contains("write_min"), "в ошибке назван предел: {err}");
    // 65535 * 0.1 = 6553.5 — выше write_max 30
    let err = eng.write(1, 0, 65535).unwrap_err();
    assert!(err.contains("write_max"), "в ошибке назван предел: {err}");
    // 250 * 0.1 = 25.0 — в пределах: уходит на устройство
    eng.write(1, 0, 250).expect("в пределах write_min/write_max");
    std::thread::sleep(Duration::from_millis(250));
    let snap = eng.snapshot();
    assert_eq!(snap.polls[0].rows[0].value, 250.0, "допустимая запись дошла");
}

#[test]
fn multiple_matching_rules_all_become_alarm_cards() {
    // Отзыв v0.2: на одном регистре сработало НЕСКОЛЬКО правил — панель
    // аварий показывает КАЖДОЕ, а не только первое; стиль — по приоритету
    // первого правила с явными цветами (Modbus Poll branch semantics).
    let mut sim = Sim::new(1);
    sim.holding[0] = 150; // совпадают ОБА правила: >100 и >50
    let server = serve(sim, "127.0.0.1:0").expect("bind");
    let mut p = poll("c1");
    let r1 = hot_rule(); // Critical, T > 100, красный фон (id 1, offset 0)
    let mut r2 = hot_rule();
    r2.id = 2;
    r2.name = "Выше нормы".into();
    r2.severity = Some(Severity::Warning);
    r2.message = Some("выше 50".into());
    r2.fg = None;
    r2.bg = None;
    r2.blink = false;
    r2.cond = Cond::Gt { v: 50 };
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![p],
        vec![r1, r2],
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    let row = &snap.polls[0].rows[0];
    // Оба правила в карточках: hihi (Critical) и hi (Warning) с их сообщениями.
    assert!(
        row.alarms.iter().any(|h| h.level == "hihi" && h.msg.contains("ПЕРЕГРЕВ")),
        "первое правило — карточка: {:?}",
        row.alarms
    );
    assert!(
        row.alarms.iter().any(|h| h.level == "hi" && h.msg.contains("выше 50")),
        "второе правило тоже карточка: {:?}",
        row.alarms
    );
    // Итоговый уровень строки — самый тяжёлый из сработавших.
    assert_eq!(row.alarm_level, "hihi");
    // Стиль — от первого правила с явными цветами (r1), а не от severity-палитры.
    assert_eq!(row.bg.as_deref(), Some("#ef4444"));
}

#[test]
fn second_matching_rule_fires_alone_still_shows() {
    // Значение под первым порогом, но над вторым: карточка ВТОРОГО правила
    // видна и без первого (раньше терялась, т.к. бралось только первое).
    let mut sim = Sim::new(1);
    sim.holding[0] = 70;
    let server = serve(sim, "127.0.0.1:0").expect("bind");
    let r1 = hot_rule();
    let mut r2 = hot_rule();
    r2.id = 2;
    r2.name = "Выше нормы".into();
    r2.severity = Some(Severity::Warning);
    r2.message = Some("выше 50".into());
    r2.cond = Cond::Gt { v: 50 };
    let eng = Engine::start(
        vec![conn("c1", ConnKind::Tcp, server.addr.port())],
        vec![poll("c1")],
        vec![r1, r2],
    );
    std::thread::sleep(Duration::from_millis(400));
    let snap = eng.snapshot();
    let row = &snap.polls[0].rows[0];
    assert_eq!(row.alarm_level, "hi", "сработало только второе правило");
    assert!(
        row.alarms.iter().any(|h| h.level == "hi" && h.msg.contains("выше 50")),
        "карточка второго правила: {:?}",
        row.alarms
    );
    assert!(!row.alarms.iter().any(|h| h.level == "hihi"), "первое не сработало");
}
