//! `mb-opc` CLI: поднимает проект mbSCADA как OPC UA сервер.
//!
//! Пример:
//! ```text
//! mb-opc --project plant.json --listen 0.0.0.0:4840
//! ```
//! Сервер спрашивает значения у движка в момент `Read`, поэтому отдельного
//! цикла обновления нет: то, что показывает таблица в приложении, отдаёт OPC.

use std::io::Write;
use std::sync::Arc;

use mb_engine::{Engine, EngineCfg};
use mb_opc::{tags_from_polls, OpcServer};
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
             --listen <host:port>  адрес OPC UA сервера [по умолчанию 127.0.0.1:4840]\n  \
             --log <path>          файл журнала движка (необязательно)\n\n\
             Сервер отдаёт значения в момент чтения клиентом — второй копии\n\
             значений нет. Политика безопасности: None/anonymous, ставьте на\n\
             доверенную сеть."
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

    let tags = tags_from_polls(&project.polls);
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

    let mut server = match OpcServer::start(Arc::clone(&engine), tags, &listen) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("mb-opc: {e}");
            std::process::exit(1);
        }
    };

    println!(
        "mb-opc {} — OPC UA на {listen}, узлов: {}, namespace: {}",
        env!("CARGO_PKG_VERSION"),
        server.nodes(),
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
