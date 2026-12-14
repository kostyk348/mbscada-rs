//! `mb-opc` CLI: поднимает проект mbSCADA как OPC UA сервер.
//!
//! Пример:
//! ```text
//! mb-opc --project plant.json --listen 0.0.0.0:4840
//! ```
//! Сервер спрашивает значения у движка в момент `Read`, поэтому отдельного
//! цикла обновления нет: то, что показывает таблица в приложении, отдаёт OPC.
//! Записываемые теги (Coils/Holding) принимают клиентские записи и ставят
//! Modbus-запись в очередь движка (FC5/FC6/FC16) — как кнопки в схеме UI.

use std::io::Write;
use std::sync::Arc;

use mb_engine::{Engine, EngineCfg};
use mb_opc::{OpcSpecs, OpcServer};
use serde::Deserialize;

/// Проект mbSCADA (тот же JSON, что сохраняет приложение).
#[derive(Debug, Default, Deserialize)]
struct Project {
    #[serde(default)]
    connections: Vec<mb_engine::Connection>,
    #[serde(default)]
    polls: Vec<mb_engine::Poll>,
    #[serde(default)]
    rules: Vec<mb_engine::Rule>,
    #[serde(default)]
    computed: Vec<mb_engine::ComputedTag>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("mb-opc {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "mb-opc — OPC UA сервер для проекта mbSCADA\n\n\
             USAGE: mb-opc --project <project.json> [--listen host:port] [--log <path>]\n\n\
             OPTIONS:\n  \
             --version             показать версию и выйти\n  \
             --project <path>      проект (JSON, который сохраняет приложение)\n  \
             --listen <host:port>  адрес OPC UA сервера [по умолчанию 127.0.0.1:4840];\n                        \
             можно голый порт («4840» = 0.0.0.0) или голый хост (порт 4840)\n  \
             --log <path>          файл журнала движка (необязательно)\n\n\
             Адресное пространство: строки опросов (папка mbSCADA), вычисляемые\n\
             тэги (Computed), статусы соединений (Status: online/tx/errors).\n\
             Теги Coils/Holding записываемые — клиентская запись уходит в\n\
             Modbus (FC5/FC6/FC16) с учётом масштаба и формата опроса.\n\
             Политика безопасности: None/anonymous, ставьте на доверенную сеть."
        );
        return;
    }

    let arg = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1).cloned())
    };

    let Some(project_path) = arg("--project") else {
        eprintln!("mb-opc: не задан --project <project.json> (см. --help)");
        std::process::exit(2);
    };
    let listen = arg("--listen").unwrap_or_else(|| "127.0.0.1:4840".to_string());
    let log_path = arg("--log");

    let text = match std::fs::read_to_string(&project_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("mb-opc: проект {project_path} не прочитан: {e}");
            std::process::exit(2);
        }
    };
    let project: Project = match serde_json::from_str(&text) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("mb-opc: проект {project_path} не разобран: {e}");
            std::process::exit(2);
        }
    };

    // Адрес и порт проверяем до старта движка: занятый порт должен быть
    // понятной ошибкой, а не вылетом сервера изнутри run().
    if let Err(e) = mb_opc::parse_listen(&listen)
        .map(|(h, p)| mb_opc::check_port_free(&h, p))
        .and_then(|r| r.map(|_| ()))
    {
        eprintln!("mb-opc: {e}");
        std::process::exit(1);
    }

    let specs = OpcSpecs::from_parts(&project.polls, &project.computed, &project.connections);
    let n_tags = specs.tags.len();
    let n_writable = specs.tags.iter().filter(|t| t.writable).count();
    let n_calc = specs.calcs.len();
    let n_conn = specs.conns.len();
    let engine = Arc::new(Engine::start_with(EngineCfg {
        connections: project.connections,
        polls: project.polls,
        rules: project.rules,
        computed: project.computed,
        log_path,
        archive_path: None,
        archive_points: 0,
        archive_rotate_bytes: 64 * 1024 * 1024,
        mqtt: None,
    }));

    let mut server = match OpcServer::start(Arc::clone(&engine), specs, &listen) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("mb-opc: {e}");
            std::process::exit(1);
        }
    };

    println!(
        "mb-opc {} — OPC UA на {listen}, узлов: {} (тегов: {}, записываемых: {}, вычисляемых: {}, соединений: {}), namespace: {}",
        env!("CARGO_PKG_VERSION"),
        server.nodes(),
        n_tags,
        n_writable,
        n_calc,
        n_conn,
        mb_opc::NAMESPACE_URI
    );
    println!("Enter — остановить сервер.");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    server.stop();
    drop(engine);

    println!("mb-opc: остановлен");
}
