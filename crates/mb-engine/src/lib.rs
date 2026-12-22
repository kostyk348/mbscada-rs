//! `mb-engine` — waiting-free polling engine in the shape of Modbus Poll.
//!
//! * [`transport`] — TCP / RTU serial / RTU-over-TCP transports (feature `native`).
//! * [`model`] — connections, poll definitions, alarm specs.
//! * [`format`] — register display formats (u16/i16/hex/bin/u32/i32/floats).
//! * [`expr`] — safe arithmetic evaluator for computed (virtual) tags.
//! * [`rules`] — extra styling rules (colour, blink, severity).
//! * [`engine`] — the multi-poll engine producing snapshots for the UI (feature `native`).
//!
//! Feature `native` (default) pulls in serialport and the transports; without
//! it the crate is pure logic and builds for wasm32 (the `mb-wasm` crate).

pub mod alarm;
pub mod archive;
pub mod backoff;
pub mod coalesce;
#[cfg(feature = "native")]
pub mod evidence;
pub mod export;
pub mod expr;
pub mod format;
pub mod import;
pub mod mbmap;
pub mod model;
pub mod rules;
pub mod sunspec;

#[cfg(feature = "native")]
pub mod engine;
#[cfg(feature = "native")]
pub mod transport;

pub use coalesce::{merge_polls, SYNTH_ID_BASE};

#[cfg(feature = "native")]
pub use engine::{
    CommEntry, ComputedView, ConnStats, ConnView, Engine, EngineCfg, PollStats, PollView, Quality,
    RowCell, RowView, Snapshot,
};
pub use format::{decode, display, Fmt};
pub use import::{import_paths, ImportResult};
pub use model::{func_is_read, AlarmSpec, ComputedTag, ConnKind, Connection, Poll, SerialCfg};
pub use rules::{branch_count, first_matching, Cond, Rule, Severity, MAX_BRANCHES};
#[cfg(feature = "native")]
pub use transport::{open_transport, Transport};

/// MQTT-публикатор: свой минимальный клиент (ноль зависимостей), реэкспорт.
#[cfg(feature = "native")]
pub use mb_mqtt::{MqttClient, MqttConfig as MqttCfg, Publisher as MqttPublisher};
#[cfg(feature = "native")]
pub use engine::MqttStatus;
/// Прямой доступ к модулю MQTT (коды CONNACK и кодировщики пакетов).
#[cfg(feature = "native")]
pub mod mqtt {
    pub use mb_mqtt::*;
}
