//! Modbus Poll-style configuration model: connections, polls, alarms.

use crate::format::Fmt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Transport kind, mirroring Modbus Poll connection types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnKind {
    /// Modbus/TCP (MBAP). "TCP/IP"
    Tcp,
    /// Modbus RTU on a serial port. "Serial Port"
    Rtu,
    /// Modbus RTU framing tunnelled over TCP. "RTU/ASCII over TCP/IP"
    RtuOverTcp,
    /// Modbus ASCII on a serial port.
    Ascii,
    /// Modbus ASCII tunnelled over TCP.
    AsciiOverTcp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerialCfg {
    pub port: String,
    pub baud: u32,
    pub data_bits: u8,
    /// "N" | "E" | "O"
    pub parity: String,
    pub stop_bits: u8,
}

impl Default for SerialCfg {
    fn default() -> Self {
        Self {
            port: "COM1".into(),
            baud: 9600,
            data_bits: 8,
            parity: "N".into(),
            stop_bits: 1,
        }
    }
}

fn def_timeout() -> u32 {
    1000
}

fn def_slave() -> u8 {
    1
}

/// Метаданные карты mbmap, из которой импортировано соединение: модели,
/// диапазон прошивок и способ читать идентификацию устройства (§4.8) —
/// для команд «Проверить карту» и «Паспорт устройства» (§9).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MbmapMeta {
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub model: String,
    /// Все модели/коды, к которым применима карта (§3.2); пусто → [model].
    #[serde(default)]
    pub models: Vec<String>,
    /// Границы прошивок (§3.2): версии покомпонентно, граница включительно.
    #[serde(default)]
    pub firmware_min: String,
    #[serde(default)]
    pub firmware_max: String,
    /// Идентификация от устройства (FC17 / FC43), если карта её описывает.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identify: Option<IdentifySpec>,
    /// Короткое описание карты (mbmap §3).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Заметки ко всему файлу (mbmap §2, §3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Сайт производителя (mbmap §3).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vendor_website: String,
    /// Ревизия содержимого карты (mbmap §3.1), ≥ 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    /// Дата ревизии `YYYY-MM-DD` (mbmap §3).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revised: String,
    /// Свободный текст о прошивке, к которой применима карта (mbmap §3.2).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub firmware: String,
    /// Откуда взята карта (mbmap §3).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// Все регистры карты в порядке файла, включая пропущенные при импорте.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registers: Vec<MbmapRegisterDoc>,
}

/// Описание одного регистра `.mbmap.json` для UI: поля файла, исправленный
/// адрес и признак того, попал ли регистр в опрос (mbmap §4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MbmapRegisterDoc {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub area: String,
    /// Код функции чтения по area: 1/2/3/4, 0 — неизвестная area.
    #[serde(default)]
    pub func: u8,
    /// Адрес с учётом `address_base` (протокольный, 0-based).
    #[serde(default)]
    pub address: u32,
    /// Адрес как записан в файле (до поправки на `address_base`).
    #[serde(default)]
    pub raw_address: u32,
    /// Тип регистра из ключа `type`.
    #[serde(default)]
    pub type_name: String,
    #[serde(default)]
    pub access: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default = "onef")]
    pub scale: f64,
    #[serde(default)]
    pub offset: f64,
    #[serde(default)]
    pub length: Option<u32>,
    #[serde(default)]
    pub bit: Option<u8>,
    #[serde(default)]
    pub bits: Option<u8>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub parts: Vec<MbmapPartDoc>,
    /// Разрешённая таблица подписей значения (raw → подпись).
    #[serde(default)]
    pub enum_labels: BTreeMap<String, String>,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub write_min: Option<f64>,
    #[serde(default)]
    pub write_max: Option<f64>,
    #[serde(default)]
    pub firmware_min: String,
    #[serde(default)]
    pub firmware_max: String,
    /// true — регистр вошёл в опрос (строку/подпись/бит).
    #[serde(default)]
    pub imported: bool,
    /// Причина, по которой регистр не импортирован (пусто у импортированных).
    #[serde(default)]
    pub skip_reason: String,
}

impl Default for MbmapRegisterDoc {
    fn default() -> Self {
        Self {
            name: String::new(),
            group: String::new(),
            area: String::new(),
            func: 0,
            address: 0,
            raw_address: 0,
            type_name: String::new(),
            access: String::new(),
            unit: String::new(),
            scale: 1.0,
            offset: 0.0,
            length: None,
            bit: None,
            bits: None,
            description: String::new(),
            comment: String::new(),
            parts: Vec::new(),
            enum_labels: BTreeMap::new(),
            role: String::new(),
            write_min: None,
            write_max: None,
            firmware_min: String::new(),
            firmware_max: String::new(),
            imported: false,
            skip_reason: String::new(),
        }
    }
}

/// Описание одной части регистра (`parts[]`, mbmap §4.10) для UI.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MbmapPartDoc {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub offset: Option<u32>,
    #[serde(default)]
    pub bit: Option<u8>,
    #[serde(default)]
    pub bits: Option<u8>,
    #[serde(default)]
    pub length: Option<u32>,
    #[serde(default)]
    pub type_name: String,
    #[serde(default)]
    pub description: String,
    /// Подписи части: именованная таблица или встроенная (§4.1).
    #[serde(default)]
    pub enum_labels: BTreeMap<String, String>,
}

/// Как читать идентификацию устройства (mbmap §4.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentifySpec {
    /// 17 — Report Slave ID, 43 — Read Device Identification (MEI 0x0E).
    pub function: u8,
    pub fields: Vec<IdentifyField>,
}

/// Одно поле идентификации (§4.8): имя, роль для сверки с картой и способ
/// извлечения значения из ответа (offset/type/length — FC17, object — FC43).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentifyField {
    pub name: String,
    /// "model" | "firmware" | "serial"; None — просто показать значение.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// FC17: позиция поля в байтах от начала данных ответа.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    /// FC17: "uint8" | "uint16" | "string".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ftype: Option<String>,
    /// FC17: длина строки в байтах (обязательна для "string").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<u32>,
    /// Таблица перевода числа в подпись (§4.1): raw → подпись.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enum_table: Option<std::collections::BTreeMap<String, String>>,
    /// FC43: id объекта (0x00 VendorName, 0x01 ProductCode, 0x02 Revision…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<u8>,
}

/// One transport target (a "connection" in Modbus Poll).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub kind: ConnKind,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub serial: SerialCfg,
    #[serde(default = "def_timeout")]
    pub timeout_ms: u32,
    /// Default Modbus slave (unit) address for polls on this connection.
    /// Polls may override it with their own `slave`; a poll with `slave = 0`
    /// inherits this value.
    #[serde(default = "def_slave")]
    pub slave: u8,
    /// Карта mbmap, из которой импортировано соединение (§9): модели/прошивки
    /// и identify для «Проверить карту»/«Паспорт устройства». None —
    /// соединение не из карты. Не сериализуется, когда её нет.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mbmap: Option<MbmapMeta>,
}

impl Connection {
    pub fn describe(&self) -> String {
        let base = match self.kind {
            ConnKind::Tcp => format!("TCP {}:{}", self.host, self.port),
            ConnKind::RtuOverTcp => format!("RTU/TCP {}:{}", self.host, self.port),
            ConnKind::AsciiOverTcp => format!("ASCII/TCP {}:{}", self.host, self.port),
            ConnKind::Rtu => format!(
                "Serial {} {} {}{}{}",
                self.serial.port,
                self.serial.baud,
                self.serial.parity,
                self.serial.data_bits,
                self.serial.stop_bits
            ),
            ConnKind::Ascii => format!("ASCII {}", self.serial.port),
        };
        format!("{base} · slave {}", self.slave)
    }
}

/// Сработавший порог аварии строки (для панели аварий: hi и hihi могут быть
/// активны одновременно — отзыв v1.14).
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct AlarmHit {
    pub level: String,
    pub msg: String,
}

/// Hi/HiHi/Lo/LoLo alarm thresholds for a row.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AlarmSpec {
    #[serde(default)]
    pub hi: Option<f64>,
    #[serde(default)]
    pub hihi: Option<f64>,
    #[serde(default)]
    pub lo: Option<f64>,
    #[serde(default)]
    pub lolo: Option<f64>,
    #[serde(default)]
    pub msg_hi: String,
    #[serde(default)]
    pub msg_hihi: String,
    #[serde(default)]
    pub msg_lo: String,
    #[serde(default)]
    pub msg_lolo: String,
    /// Мёртвая зона отпускания аварии (в единицах значения). 0 — без гистерезиса.
    #[serde(default)]
    pub hysteresis: f64,
    /// Выдержка подтверждения уровня, мс. 0 — срабатывать сразу.
    #[serde(default)]
    pub dwell_ms: u64,
}

impl AlarmSpec {
    /// Returns (level, message). level in {"ok","hi","hihi","lo","lolo"}.
    pub fn check(&self, v: f64) -> (String, String) {
        if let Some(t) = self.hihi {
            if v >= t {
                return ("hihi".into(), self.msg("hihi"));
            }
        }
        if let Some(t) = self.lolo {
            if v <= t {
                return ("lolo".into(), self.msg("lolo"));
            }
        }
        if let Some(t) = self.hi {
            if v >= t {
                return ("hi".into(), self.msg("hi"));
            }
        }
        if let Some(t) = self.lo {
            if v <= t {
                return ("lo".into(), self.msg("lo"));
            }
        }
        ("ok".into(), String::new())
    }

    fn msg(&self, level: &str) -> String {
        let (m, d) = match level {
            "hi" => (&self.msg_hi, "HIGH"),
            "hihi" => (&self.msg_hihi, "HIGH-HIGH"),
            "lo" => (&self.msg_lo, "LOW"),
            _ => (&self.msg_lolo, "LOW-LOW"),
        };
        if m.is_empty() {
            d.to_string()
        } else {
            m.clone()
        }
    }
}

fn one() -> u8 {
    1
}
fn onef() -> f64 {
    1.0
}
fn ms1000() -> u64 {
    1000
}
fn tru() -> bool {
    true
}

/// A poll definition: the equivalent of one Modbus Poll window.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Poll {
    pub id: u32,
    pub name: String,
    pub conn_id: String,
    #[serde(default = "one")]
    pub slave: u8,
    /// Function code 1,2,3,4,5,6,15,16,22,23.
    pub func: u8,
    pub start: u16,
    #[serde(default)]
    pub raw_start: u32,
    pub qty: u16,
    #[serde(default = "ms1000")]
    pub scan_ms: u64,
    #[serde(default)]
    pub fmt: Fmt,
    #[serde(default = "onef")]
    pub mult: f64,
    #[serde(default = "onef")]
    pub div: f64,
    #[serde(default)]
    pub offset: f64,
    #[serde(default)]
    pub unit: String,
    #[serde(default = "tru")]
    pub enabled: bool,
    /// Address base: true => display 1-based addresses.
    #[serde(default)]
    pub base_one: bool,
    /// Display notation: "" / "dec" / "4x" / "3x" / "1x" / "4xxxx" / "3xxxx".
    #[serde(default)]
    pub notation: String,
    /// Row label per protocol address (keys are decimal strings).
    #[serde(default)]
    pub labels: HashMap<String, String>,
    /// Alarm spec per protocol address (keys are decimal strings).
    #[serde(default)]
    pub alarms: HashMap<String, AlarmSpec>,
    /// Path of the `.mbp`/`.mbw` file this poll was imported from, if any.
    /// Lets "Save as Modbus Poll" keep the original bytes.
    #[serde(default)]
    pub source: String,
    /// Статичный цвет строк по адресу ("40100" → fg/bg), задаваемый прямо в
    /// таблице (отзыв v1.10). Динамика от правил сильнее; пусто → не сериализуем.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub row_styles: HashMap<String, RowStyle>,
    /// Подписи значений (mbmap §4.1 enum): raw (десятичная строка) → подпись.
    /// Показывается вместо числа; при записи предлагается список подписей.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub enums: HashMap<String, String>,
    /// Резервные значения (mbmap §4.2 sentinel): raw → подпись. Не измерение:
    /// без тренда, CSV-лога и порогов.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub sentinels: HashMap<String, String>,
    /// Пределы записи в инженерных единицах (mbmap §4.5 write_min/write_max).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write_min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write_max: Option<f64>,
    /// Эталонные значения (mbmap §4.6): адрес (десятичная строка) → ожидаемый
    /// raw. Сверяется командой «Проверить карту».
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub references: HashMap<String, String>,
    /// Регистры идентификации (mbmap §4.7 role): адрес → model|firmware|serial.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub roles: HashMap<String, String>,
    /// Позиция бита bool-регистра в слове (адрес → 0-15): подписи битов и
    /// сравнение enum с битом, а не со словом.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub bit_of: HashMap<String, u8>,
}

/// Статичный цвет одной строки таблицы.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RowStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
}

impl Poll {
    pub fn is_bits(&self) -> bool {
        matches!(self.func, 1 | 2)
    }

    pub fn regs_per_value(&self) -> usize {
        self.fmt.regs_per_value()
    }

    /// Row protocol addresses (steps by regs-per-value for 32-bit formats).
    pub fn row_addrs(&self) -> Vec<u16> {
        let step = self.regs_per_value() as u16;
        let rows = (self.qty / step) as usize;
        (0..rows)
            .map(|i| self.start.wrapping_add(i as u16 * step))
            .collect()
    }

    pub fn label_of(&self, addr: u16) -> String {
        self.labels
            .get(&addr.to_string())
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("{}[{:04}]", self.name, addr))
    }

    pub fn alarm_of(&self, addr: u16) -> Option<&AlarmSpec> {
        self.alarms.get(&addr.to_string())
    }

    /// Display address honoring notation (PLC/Modicon) or the 1-based base.
    pub fn disp_addr(&self, addr: u16) -> String {
        let a = addr as u32;
        match self.notation.as_str() {
            "4x" => format!("4x{a:04X}"),
            "3x" => format!("3x{a:04X}"),
            "1x" => format!("1x{a:04X}"),
            "4xxxx" => format!("{}", 40001 + a),
            "3xxxx" => format!("{}", 30001 + a),
            _ => format!("{}", if self.base_one { a + 1 } else { a }),
        }
    }
}

fn def_decimals() -> u8 {
    2
}

/// A computed (virtual) tag: an arithmetic expression evaluated from other
/// tags' values each refresh (e.g. `{T2 jacket} - {T1 reactor}`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputedTag {
    /// Display name; also the variable name other expressions may reference
    /// (braces recommended: `{ΔT}`).
    pub name: String,
    /// Expression over tag labels, `p<poll>:<addr>` aliases, numbers and the
    /// functions min/max/avg/abs/sqrt/round/floor/ceil/pow.
    pub expr: String,
    #[serde(default)]
    pub unit: String,
    /// Digits after the decimal point in the UI (0..=6).
    #[serde(default = "def_decimals")]
    pub decimals: u8,
}

pub fn func_is_read(func: u8) -> bool {
    matches!(func, 1 | 2 | 3 | 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_slave_defaults_to_one_for_old_configs() {
        // Project JSON saved before the `slave` field existed must still load.
        let c: Connection = serde_json::from_str(
            r#"{"id":"c1","name":"C","kind":"tcp","host":"127.0.0.1","port":502}"#,
        )
        .unwrap();
        assert_eq!(c.slave, 1);
        assert_eq!(c.describe(), "TCP 127.0.0.1:502 · slave 1");
    }

    #[test]
    fn connection_slave_roundtrips_and_describe() {
        let c: Connection = serde_json::from_str(
            r#"{"id":"c1","name":"C","kind":"rtu_over_tcp","host":"10.0.0.5","port":502,"slave":7}"#,
        )
        .unwrap();
        assert_eq!(c.slave, 7);
        assert_eq!(c.describe(), "RTU/TCP 10.0.0.5:502 · slave 7");
        let back: Connection = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back.slave, 7);
    }

    #[test]
    fn connection_serial_describe_includes_slave() {
        let c: Connection = serde_json::from_str(
            r#"{"id":"c2","name":"S","kind":"rtu","serial":{"port":"COM3","baud":115200,"data_bits":8,"parity":"N","stop_bits":1},"slave":3}"#,
        )
        .unwrap();
        assert_eq!(c.describe(), "Serial COM3 115200 N81 · slave 3");
    }

    #[test]
    fn computed_tag_defaults_and_roundtrip() {
        // Old project files: `unit` and `decimals` may be missing.
        let t: ComputedTag = serde_json::from_str(r#"{"name":"ΔT","expr":"{T2} - {T1}"}"#).unwrap();
        assert_eq!(t.unit, "");
        assert_eq!(t.decimals, 2);
        let t2: ComputedTag =
            serde_json::from_str(r#"{"name":"kW","expr":"P*1.5","unit":"кВт","decimals":1}"#)
                .unwrap();
        let back: ComputedTag = serde_json::from_str(&serde_json::to_string(&t2).unwrap()).unwrap();
        assert_eq!(back.decimals, 1);
        assert_eq!(back.unit, "кВт");
    }
}
