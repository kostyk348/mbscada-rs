//! Минимальный MQTT 3.1.1 **издатель** для mbSCADA — ноль зависимостей.
//!
//! Зачем свой: отзыв просит MQTT в базовой программе, а не отдельным модулем;
//! тащить `rumqttc` + TLS-стек ради «опубликовать число в топик» — против
//! стиля проекта (portable, Win7, без системных зависимостей).
//!
//! Поддержано ровно то, что нужно SCADA-публикатору:
//! * CONNECT / CONNACK (clean session, keepalive),
//! * PUBLISH QoS 0 (без подтверждений — «выстрелил и забыл»),
//! * PINGREQ (брокер не рвёт соединение по idle),
//! * DISCONNECT.
//!
//! Не поддержано осознанно: QoS 1/2, retained, LWT, TLS, подписки. Если брокеру
//! нужен TLS — ставится локальный релей; здесь его нет, и это записано честно.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Настройки подключения к брокеру.
#[derive(Debug, Clone, PartialEq)]
pub struct MqttConfig {
    pub host: String,
    pub port: u16,
    pub client_id: String,
    /// Keepalive, секунды (0 = выключен).
    pub keepalive_s: u16,
    /// Префикс топиков: `<prefix>/<poll>/<addr>`.
    pub topic_prefix: String,
    /// Таймаут сокета, мс.
    pub timeout_ms: u64,
}

impl Default for MqttConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 1883,
            client_id: "mbscada".into(),
            keepalive_s: 30,
            topic_prefix: "mbscada".into(),
            timeout_ms: 3000,
        }
    }
}

impl MqttConfig {
    /// Топик значения тега: `<prefix>/<poll_id>/<addr>`.
    pub fn topic_for(&self, poll_id: u32, addr: u16) -> String {
        let p = self.topic_prefix.trim_matches('/');
        if p.is_empty() {
            format!("mbscada/{poll_id}/{addr}")
        } else {
            format!("{p}/{poll_id}/{addr}")
        }
    }
}

/// MQTT «remaining length»: 7 бит на байт, старший бит — продолжение.
pub fn encode_remaining_len(mut n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(4);
    loop {
        let mut b = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 || out.len() == 4 {
            break;
        }
    }
    out
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len() as u16).to_be_bytes());
    out.extend_from_slice(b);
}

/// CONNECT (протокол MQTT, уровень 4, clean session, keepalive).
pub fn encode_connect(cfg: &MqttConfig) -> Vec<u8> {
    let mut var = Vec::new();
    push_str(&mut var, "MQTT");
    var.push(4); // protocol level 3.1.1
    var.push(0x02); // clean session
    var.extend_from_slice(&cfg.keepalive_s.to_be_bytes());
    push_str(&mut var, &cfg.client_id);

    let mut out = vec![0x10];
    out.extend_from_slice(&encode_remaining_len(var.len()));
    out.extend_from_slice(&var);
    out
}

/// PUBLISH QoS 0, без retained-флага.
pub fn encode_publish(topic: &str, payload: &[u8]) -> Vec<u8> {
    let mut var = Vec::new();
    push_str(&mut var, topic);
    var.extend_from_slice(payload);

    let mut out = vec![0x30];
    out.extend_from_slice(&encode_remaining_len(var.len()));
    out.extend_from_slice(&var);
    out
}

pub fn encode_pingreq() -> Vec<u8> {
    vec![0xC0, 0x00]
}

pub fn encode_disconnect() -> Vec<u8> {
    vec![0xE0, 0x00]
}

/// Причина отказа брокера (CONNACK return code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnackCode {
    Accepted,
    RefusedProtocol,
    RefusedId,
    ServerUnavailable,
    BadCredentials,
    NotAuthorized,
    Other(u8),
}

impl ConnackCode {
    fn from_u8(b: u8) -> Self {
        match b {
            0 => Self::Accepted,
            1 => Self::RefusedProtocol,
            2 => Self::RefusedId,
            3 => Self::ServerUnavailable,
            4 => Self::BadCredentials,
            5 => Self::NotAuthorized,
            other => Self::Other(other),
        }
    }
}

/// Клиент: одно TCP-соединение с брокером.
pub struct MqttClient {
    stream: TcpStream,
    cfg: MqttConfig,
}

impl MqttClient {
    /// Подключиться и дождаться CONNACK. `Ok(Err(code))` — брокер отказал.
    pub fn connect(cfg: &MqttConfig) -> std::io::Result<Result<Self, ConnackCode>> {
        let addr = format!("{}:{}", cfg.host, cfg.port);
        let sock = addr
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "адрес брокера не разрешён"))?;
        let timeout = Duration::from_millis(cfg.timeout_ms.max(100));
        let mut stream = TcpStream::connect_timeout(&sock, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream.set_nodelay(true)?;

        stream.write_all(&encode_connect(cfg))?;
        stream.flush()?;

        // CONNACK: 0x20, len 2, flags, code
        let mut head = [0u8; 4];
        stream.read_exact(&mut head)?;
        if head[0] != 0x20 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("ожидался CONNACK (0x20), получено 0x{:02X}", head[0]),
            ));
        }
        let code = ConnackCode::from_u8(head[3]);
        if code == ConnackCode::Accepted {
            Ok(Ok(Self { stream, cfg: cfg.clone() }))
        } else {
            Ok(Err(code))
        }
    }

    pub fn publish(&mut self, topic: &str, payload: &[u8]) -> std::io::Result<()> {
        self.stream.write_all(&encode_publish(topic, payload))?;
        self.stream.flush()
    }

    pub fn publish_value(&mut self, poll_id: u32, addr: u16, value: f64) -> std::io::Result<()> {
        let topic = self.cfg.topic_for(poll_id, addr);
        // Компактный формат: целые без дробной части, иначе с нужной точностью.
        let payload = if (value.fract()).abs() < f64::EPSILON {
            format!("{}", value as i64)
        } else {
            format!("{value:.6}")
        };
        self.publish(&topic, payload.as_bytes())
    }

    pub fn ping(&mut self) -> std::io::Result<()> {
        self.stream.write_all(&encode_pingreq())?;
        self.stream.flush()
    }

    pub fn disconnect(&mut self) {
        let _ = self.stream.write_all(&encode_disconnect());
        let _ = self.stream.flush();
    }
}

/// Издатель с автопереподключением: `publish` никогда не роняет опрос.
///
/// Вызывается из цикла опроса: при обрыве брокера значения просто теряются,
/// а следующая попытка подключения делается не чаще, чем раз в `retry_ms`.
pub struct Publisher {
    cfg: MqttConfig,
    client: Option<MqttClient>,
    last_try: Option<std::time::Instant>,
    retry_ms: u64,
    pub published: u64,
    pub dropped: u64,
    pub last_error: String,
}

impl Publisher {
    pub fn new(cfg: MqttConfig) -> Self {
        Self {
            cfg,
            client: None,
            last_try: None,
            retry_ms: 5_000,
            published: 0,
            dropped: 0,
            last_error: String::new(),
        }
    }

    pub fn config(&self) -> &MqttConfig {
        &self.cfg
    }

    pub fn connected(&self) -> bool {
        self.client.is_some()
    }

    /// Подключиться, если ещё нет и не истёк интервал между попытками.
    pub fn ensure(&mut self) -> bool {
        if self.client.is_some() {
            return true;
        }
        if let Some(t) = self.last_try {
            if t.elapsed().as_millis() < self.retry_ms as u128 {
                return false;
            }
        }
        self.last_try = Some(std::time::Instant::now());
        match MqttClient::connect(&self.cfg) {
            Ok(Ok(c)) => {
                self.client = Some(c);
                self.last_error.clear();
                true
            }
            Ok(Err(code)) => {
                self.last_error = format!("брокер отказал: {code:?}");
                false
            }
            Err(e) => {
                self.last_error = e.to_string();
                false
            }
        }
    }

    /// Опубликовать значение; `false` — не доставлено (брокера нет).
    pub fn publish_value(&mut self, poll_id: u32, addr: u16, value: f64) -> bool {
        if !self.ensure() {
            self.dropped += 1;
            return false;
        }
        let Some(c) = self.client.as_mut() else {
            self.dropped += 1;
            return false;
        };
        match c.publish_value(poll_id, addr, value) {
            Ok(()) => {
                self.published += 1;
                true
            }
            Err(e) => {
                // Соединение умерло — закрываем и попробуем позже.
                self.last_error = e.to_string();
                self.client = None;
                self.dropped += 1;
                false
            }
        }
    }

    pub fn disconnect(&mut self) {
        if let Some(mut c) = self.client.take() {
            c.disconnect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    #[test]
    fn remaining_len_encoding_matches_spec() {
        assert_eq!(encode_remaining_len(0), vec![0x00]);
        assert_eq!(encode_remaining_len(127), vec![0x7F]);
        assert_eq!(encode_remaining_len(128), vec![0x80, 0x01]);
        assert_eq!(encode_remaining_len(16_383), vec![0xFF, 0x7F]);
        assert_eq!(encode_remaining_len(16_384), vec![0x80, 0x80, 0x01]);
        assert_eq!(encode_remaining_len(2_097_151), vec![0xFF, 0xFF, 0x7F]);
    }

    #[test]
    fn connect_packet_fields() {
        let cfg = MqttConfig {
            client_id: "scada-1".into(),
            keepalive_s: 30,
            ..Default::default()
        };
        let p = encode_connect(&cfg);
        assert_eq!(p[0], 0x10, "тип CONNECT");
        // 10 байт переменного заголовка + 2+7 client_id
        assert_eq!(p[1], 19, "remaining length: 6+1+1+2+2+7");
        assert_eq!(&p[2..8], b"\x00\x04MQTT", "имя протокола с длиной");
        assert_eq!(p[8], 4, "уровень протокола 3.1.1");
        assert_eq!(p[9], 0x02, "clean session");
        assert_eq!(&p[10..12], &30u16.to_be_bytes(), "keepalive");
        assert_eq!(&p[12..14], &7u16.to_be_bytes(), "длина client_id");
        assert_eq!(&p[14..], b"scada-1");
    }

    #[test]
    fn publish_packet_fields() {
        let p = encode_publish("mbscada/1/0", b"42");
        assert_eq!(p[0], 0x30, "PUBLISH QoS0");
        // "mbscada/1/0" — 11 байт; remaining length = 2 (длина) + 11 + 2 (payload)
        assert_eq!(p[1], 15);
        assert_eq!(&p[2..4], &11u16.to_be_bytes());
        assert_eq!(&p[4..15], b"mbscada/1/0");
        assert_eq!(&p[15..], b"42");
    }

    #[test]
    fn topic_layout() {
        let cfg = MqttConfig::default();
        assert_eq!(cfg.topic_for(3, 17), "mbscada/3/17");
        let cfg2 = MqttConfig { topic_prefix: "/plant/a/".into(), ..Default::default() };
        assert_eq!(cfg2.topic_for(1, 2), "plant/a/1/2", "слэши по краям срезаются");
        let cfg3 = MqttConfig { topic_prefix: String::new(), ..Default::default() };
        assert_eq!(cfg3.topic_for(1, 2), "mbscada/1/2", "пустой префикс — умолчание");
    }

    /// Прочитать ровно один MQTT-пакет: тип + remaining length + тело.
    fn read_packet(s: &mut TcpStream) -> Vec<u8> {
        let mut head = [0u8; 1];
        s.read_exact(&mut head).expect("тип пакета");
        let mut out = vec![head[0]];
        let mut len = 0usize;
        let mut shift = 0;
        loop {
            let mut b = [0u8; 1];
            s.read_exact(&mut b).expect("remaining length");
            out.push(b[0]);
            len |= ((b[0] & 0x7F) as usize) << shift;
            shift += 7;
            if b[0] & 0x80 == 0 {
                break;
            }
        }
        let mut body = vec![0u8; len];
        s.read_exact(&mut body).expect("тело пакета");
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn roundtrip_against_mock_broker() {
        // Мини-брокер: принимает CONNECT, отвечает CONNACK, ловит PUBLISH и DISCONNECT.
        // Пакеты читаются по длине: TCP может склеить PUBLISH и DISCONNECT в один read.
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            tx.send(("connect", read_packet(&mut s))).unwrap();
            s.write_all(&[0x20, 0x02, 0x00, 0x00]).unwrap(); // CONNACK ок
            tx.send(("publish", read_packet(&mut s))).unwrap();
            tx.send(("disconnect", read_packet(&mut s))).unwrap();
        });

        let cfg = MqttConfig {
            host: "127.0.0.1".into(),
            port,
            client_id: "test".into(),
            ..Default::default()
        };
        let mut c = MqttClient::connect(&cfg).expect("io").expect("брокер принял");
        c.publish_value(7, 5, 123.5).unwrap();
        c.disconnect();

        let (kind1, raw_connect) = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(kind1, "connect");
        assert_eq!(raw_connect[0], 0x10);
        let (kind2, raw_pub) = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(kind2, "publish");
        assert_eq!(raw_pub[0], 0x30);
        let text = String::from_utf8_lossy(&raw_pub);
        assert!(text.contains("mbscada/7/5"), "топик: {text}");
        assert!(text.contains("123.5"), "значение: {text}");
        let (kind3, raw_disc) = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(kind3, "disconnect");
        assert_eq!(raw_disc, vec![0xE0, 0x00]);
    }

    #[test]
    fn publisher_survives_dead_broker() {
        // Порт закрыт: публикация не паникует, счётчик потерь растёт.
        let cfg = MqttConfig {
            host: "127.0.0.1".into(),
            port: 1, // почти наверняка закрыт
            timeout_ms: 200,
            ..Default::default()
        };
        let mut p = Publisher::new(cfg);
        assert!(!p.publish_value(1, 0, 1.0));
        assert_eq!(p.dropped, 1);
        assert!(!p.connected());
        // Повторная попытка сразу — не бьёт по сети (интервал ретрая).
        assert!(!p.publish_value(1, 0, 2.0));
        assert!(!p.last_error.is_empty(), "причина записана");
    }

    #[test]
    fn connack_refusal_is_reported() {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 64];
            let _ = s.read(&mut buf);
            s.write_all(&[0x20, 0x02, 0x00, 0x05]).unwrap(); // not authorized
        });
        let cfg = MqttConfig { host: "127.0.0.1".into(), port, ..Default::default() };
        let r = MqttClient::connect(&cfg).expect("io");
        assert_eq!(r.err(), Some(ConnackCode::NotAuthorized));
    }
}
