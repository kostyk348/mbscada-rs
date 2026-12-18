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
//! Не поддержано осознанно: QoS 1/2 публикаций, retained, TLS, подписки.
//! Если брокеру нужен TLS — ставится локальный релей; здесь его нет, и это
//! записано честно. LWT есть только как Sparkplug NDEATH (см. ниже).
//!
//! Поверх того же клиента — экспериментальный Sparkplug B
//! ([`sparkplug`]): топики `spBv1.0/...`, protobuf-payload, NBIRTH/DBIRTH
//! с алиасами метрик, NDATA/DDATA, NDEATH как will, seq/bdSeq. Включается
//! `MqttConfig::mode`; обычный режим не меняется.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub mod sparkplug;
use sparkplug::{MessageType, Metric};

/// Режим публикации: обычный MQTT или Sparkplug B (экспериментально).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MqttMode {
    #[default]
    Plain,
    Sparkplug,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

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
    /// Plain (по умолчанию) или Sparkplug B.
    pub mode: MqttMode,
    /// Sparkplug group id (площадка/цех).
    pub group_id: String,
    /// Sparkplug edge node id (этот шлюз).
    pub edge_node_id: String,
    /// Sparkplug device id; пусто — метрики публикуются как node-метрики
    /// (NDATA), иначе как device-метрики (DDATA) этого устройства.
    pub device_id: String,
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
            mode: MqttMode::Plain,
            group_id: "mbSCADA".into(),
            edge_node_id: "mbscada".into(),
            device_id: String::new(),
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

/// Last Will для CONNECT (Sparkplug NDEATH).
#[derive(Debug, Clone, PartialEq)]
pub struct Will {
    pub topic: String,
    pub payload: Vec<u8>,
    pub qos: u8,
    pub retain: bool,
}

/// CONNECT (протокол MQTT, уровень 4, clean session, keepalive).
pub fn encode_connect(cfg: &MqttConfig) -> Vec<u8> {
    encode_connect_will(cfg, None)
}

/// CONNECT с опциональным Last Will.
pub fn encode_connect_will(cfg: &MqttConfig, will: Option<&Will>) -> Vec<u8> {
    let mut var = Vec::new();
    push_str(&mut var, "MQTT");
    var.push(4); // protocol level 3.1.1
    let mut flags = 0x02u8; // clean session
    if let Some(w) = will {
        flags |= 0x04 | ((w.qos & 0x03) << 3);
        if w.retain {
            flags |= 0x20;
        }
    }
    var.push(flags);
    var.extend_from_slice(&cfg.keepalive_s.to_be_bytes());
    push_str(&mut var, &cfg.client_id);
    if let Some(w) = will {
        push_str(&mut var, &w.topic);
        var.extend_from_slice(&(w.payload.len() as u16).to_be_bytes());
        var.extend_from_slice(&w.payload);
    }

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
        Self::connect_will(cfg, None)
    }

    pub fn connect_will(
        cfg: &MqttConfig,
        will: Option<&Will>,
    ) -> std::io::Result<Result<Self, ConnackCode>> {
        let addr = format!("{}:{}", cfg.host, cfg.port);
        let sock = addr.to_socket_addrs()?.next().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "адрес брокера не разрешён")
        })?;
        let timeout = Duration::from_millis(cfg.timeout_ms.max(100));
        let mut stream = TcpStream::connect_timeout(&sock, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream.set_nodelay(true)?;

        stream.write_all(&encode_connect_will(cfg, will))?;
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
            Ok(Ok(Self {
                stream,
                cfg: cfg.clone(),
            }))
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
    // Sparkplug session state (unused in plain mode).
    /// Birth/death sequence: +1 per MQTT connection, wraps 255 -> 0.
    bd_seq: u8,
    /// Message sequence within the session: NBIRTH is 0, wraps 255 -> 0.
    seq: u8,
    /// Known metrics: (name, alias, last value). Aliases are stable for
    /// the life of the publisher so rebirths keep them.
    metrics: Vec<(String, u64, f64)>,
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
            bd_seq: 0,
            seq: 0,
            metrics: Vec::new(),
        }
    }

    fn sparkplug(&self) -> bool {
        self.cfg.mode == MqttMode::Sparkplug
    }

    fn sp_topic(&self, msg: MessageType) -> String {
        sparkplug::topic(
            &self.cfg.group_id,
            msg,
            &self.cfg.edge_node_id,
            &self.cfg.device_id,
        )
    }

    fn next_seq(&mut self) -> u8 {
        let s = self.seq;
        self.seq = self.seq.wrapping_add(1);
        s
    }

    /// NBIRTH (seq 0: bdSeq + Node Control/Rebirth + node metrics when no
    /// device is configured), then DBIRTH with the device metrics.
    /// Called right after connect and again (rebirth, same bdSeq) when a
    /// metric appears that the host has not seen declared.
    fn send_birth(&mut self) -> std::io::Result<()> {
        let ts = now_ms();
        self.seq = 0;
        let has_device = !self.cfg.device_id.trim().is_empty();
        let mut node = vec![Metric::bd_seq(self.bd_seq, ts), Metric::rebirth(ts)];
        if !has_device {
            for (name, alias, value) in &self.metrics {
                node.push(Metric::double(name, *alias, ts, *value));
            }
        }
        let seq = self.next_seq();
        let topic = self.sp_topic(MessageType::NBirth);
        let payload = sparkplug::encode_payload(ts, Some(seq), &node);
        self.client
            .as_mut()
            .expect("connected")
            .publish(&topic, &payload)?;
        if has_device {
            let device: Vec<Metric> = self
                .metrics
                .iter()
                .map(|(name, alias, value)| Metric::double(name, *alias, ts, *value))
                .collect();
            let seq = self.next_seq();
            let topic = self.sp_topic(MessageType::DBirth);
            let payload = sparkplug::encode_payload(ts, Some(seq), &device);
            self.client
                .as_mut()
                .expect("connected")
                .publish(&topic, &payload)?;
        }
        Ok(())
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
        // Sparkplug: NDEATH is registered as the MQTT will before
        // connecting, carrying this session's bdSeq.
        let will = if self.sparkplug() {
            Some(Will {
                topic: self.sp_topic(MessageType::NDeath),
                payload: sparkplug::encode_payload(
                    now_ms(),
                    None,
                    &[Metric::bd_seq(self.bd_seq, now_ms())],
                ),
                qos: 1,
                retain: false,
            })
        } else {
            None
        };
        match MqttClient::connect_will(&self.cfg, will.as_ref()) {
            Ok(Ok(c)) => {
                self.client = Some(c);
                self.last_error.clear();
                if self.sparkplug() {
                    if let Err(e) = self.send_birth() {
                        self.last_error = e.to_string();
                        self.client = None;
                        return false;
                    }
                }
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
        if self.sparkplug() {
            return self.publish_sparkplug(poll_id, addr, value);
        }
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
                if self.sparkplug() {
                    self.bd_seq = self.bd_seq.wrapping_add(1);
                }
                self.dropped += 1;
                false
            }
        }
    }

    fn publish_sparkplug(&mut self, poll_id: u32, addr: u16, value: f64) -> bool {
        let name = format!("poll{poll_id}/{addr}");
        let known = self.metrics.iter().position(|(n, _, _)| *n == name);
        let (alias, is_new) = match known {
            Some(i) => {
                self.metrics[i].2 = value;
                (self.metrics[i].1, false)
            }
            None => {
                let alias = self.metrics.len() as u64 + 1;
                self.metrics.push((name, alias, value));
                (alias, true)
            }
        };
        let was_connected = self.client.is_some();
        if !self.ensure() {
            self.dropped += 1;
            return false;
        }
        // A metric the host has not seen declared needs a rebirth first;
        // the birth already carries the current value, so no DDATA after.
        // On a fresh connection ensure() already sent that birth (the
        // metric was registered before ensure), so nothing more to send.
        let result = if is_new && was_connected {
            self.send_birth()
        } else if is_new {
            Ok(())
        } else {
            let ts = now_ms();
            let seq = self.next_seq();
            let msg = if self.cfg.device_id.trim().is_empty() {
                MessageType::NData
            } else {
                MessageType::DData
            };
            let topic = self.sp_topic(msg);
            let payload = sparkplug::encode_payload(
                ts,
                Some(seq),
                &[Metric::double_by_alias(alias, ts, value)],
            );
            match self.client.as_mut() {
                Some(c) => c.publish(&topic, &payload),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotConnected,
                    "нет соединения",
                )),
            }
        };
        match result {
            Ok(()) => {
                self.published += 1;
                true
            }
            Err(e) => {
                self.last_error = e.to_string();
                self.client = None;
                self.bd_seq = self.bd_seq.wrapping_add(1);
                self.dropped += 1;
                false
            }
        }
    }

    pub fn disconnect(&mut self) {
        if self.sparkplug() && self.client.is_some() {
            // Graceful death certificates before DISCONNECT so the will
            // does not fire: DDEATH (with seq), then NDEATH (bdSeq, no seq).
            let ts = now_ms();
            if !self.cfg.device_id.trim().is_empty() {
                let seq = self.next_seq();
                let topic = self.sp_topic(MessageType::DDeath);
                let payload = sparkplug::encode_payload(ts, Some(seq), &[]);
                if let Some(c) = self.client.as_mut() {
                    let _ = c.publish(&topic, &payload);
                }
            }
            let topic = self.sp_topic(MessageType::NDeath);
            let payload = sparkplug::encode_payload(ts, None, &[Metric::bd_seq(self.bd_seq, ts)]);
            if let Some(c) = self.client.as_mut() {
                let _ = c.publish(&topic, &payload);
            }
            self.bd_seq = self.bd_seq.wrapping_add(1);
        }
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
        let cfg2 = MqttConfig {
            topic_prefix: "/plant/a/".into(),
            ..Default::default()
        };
        assert_eq!(
            cfg2.topic_for(1, 2),
            "plant/a/1/2",
            "слэши по краям срезаются"
        );
        let cfg3 = MqttConfig {
            topic_prefix: String::new(),
            ..Default::default()
        };
        assert_eq!(
            cfg3.topic_for(1, 2),
            "mbscada/1/2",
            "пустой префикс — умолчание"
        );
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
        let mut c = MqttClient::connect(&cfg)
            .expect("io")
            .expect("брокер принял");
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
        let cfg = MqttConfig {
            host: "127.0.0.1".into(),
            port,
            ..Default::default()
        };
        let r = MqttClient::connect(&cfg).expect("io");
        assert_eq!(r.err(), Some(ConnackCode::NotAuthorized));
    }

    fn publish_parts(packet: &[u8]) -> (String, Vec<u8>) {
        // PUBLISH QoS0: 0x30, remaining len (1-2 bytes here), topic, payload.
        let mut pos = 1;
        let mut len = 0usize;
        let mut shift = 0;
        loop {
            let b = packet[pos];
            pos += 1;
            len |= ((b & 0x7F) as usize) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                break;
            }
        }
        let body = &packet[pos..pos + len];
        let tlen = u16::from_be_bytes([body[0], body[1]]) as usize;
        (
            String::from_utf8_lossy(&body[2..2 + tlen]).into_owned(),
            body[2 + tlen..].to_vec(),
        )
    }

    #[test]
    fn sparkplug_session_against_mock_broker() {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            tx.send(read_packet(&mut s)).unwrap(); // CONNECT
            s.write_all(&[0x20, 0x02, 0x00, 0x00]).unwrap();
            for _ in 0..9 {
                tx.send(read_packet(&mut s)).unwrap();
            }
        });
        let cfg = MqttConfig {
            host: "127.0.0.1".into(),
            port,
            client_id: "sp-test".into(),
            mode: MqttMode::Sparkplug,
            group_id: "Plant1".into(),
            edge_node_id: "Edge1".into(),
            device_id: "Inverter1".into(),
            ..Default::default()
        };
        let mut p = Publisher::new(cfg);
        assert!(p.publish_value(1, 40071, 12.34), "first metric: birth");
        assert!(p.publish_value(1, 40071, 12.5), "known metric: DDATA");
        assert!(p.publish_value(1, 40083, 5123.0), "new metric: rebirth");
        p.disconnect();

        let connect = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(connect[0], 0x10);
        let text = String::from_utf8_lossy(&connect);
        assert!(
            text.contains("spBv1.0/Plant1/NDEATH/Edge1"),
            "will topic: {text}"
        );
        // flags byte: clean session + will + will QoS 1
        let flags = connect[9];
        assert_eq!(flags & 0x02, 0x02, "clean session");
        assert_eq!(flags & 0x04, 0x04, "will flag");
        assert_eq!((flags >> 3) & 0x03, 1, "will QoS 1");

        let mut topics = Vec::new();
        let mut payloads = Vec::new();
        for _ in 0..7 {
            let pkt = rx.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(pkt[0], 0x30, "PUBLISH");
            let (topic, payload) = publish_parts(&pkt);
            topics.push(topic);
            payloads.push(sparkplug::decode_payload(&payload).expect("protobuf"));
        }
        assert_eq!(
            topics,
            vec![
                "spBv1.0/Plant1/NBIRTH/Edge1",
                "spBv1.0/Plant1/DBIRTH/Edge1/Inverter1",
                "spBv1.0/Plant1/DDATA/Edge1/Inverter1",
                "spBv1.0/Plant1/NBIRTH/Edge1",
                "spBv1.0/Plant1/DBIRTH/Edge1/Inverter1",
                "spBv1.0/Plant1/DDEATH/Edge1/Inverter1",
                "spBv1.0/Plant1/NDEATH/Edge1",
            ]
        );
        // NBIRTH: seq 0, bdSeq 0, Node Control/Rebirth present.
        assert_eq!(payloads[0].seq, Some(0));
        assert_eq!(payloads[0].metrics[0].name.as_deref(), Some("bdSeq"));
        assert_eq!(
            payloads[0].metrics[0].value,
            sparkplug::MetricValue::Long(0)
        );
        assert_eq!(
            payloads[0].metrics[1].name.as_deref(),
            Some("Node Control/Rebirth")
        );
        // DBIRTH declares the metric with alias 1; DDATA uses alias only.
        assert_eq!(payloads[1].seq, Some(1));
        assert_eq!(payloads[1].metrics[0].name.as_deref(), Some("poll1/40071"));
        assert_eq!(payloads[1].metrics[0].alias, Some(1));
        assert_eq!(payloads[2].seq, Some(2));
        assert_eq!(payloads[2].metrics[0].name, None);
        assert_eq!(payloads[2].metrics[0].alias, Some(1));
        assert_eq!(
            payloads[2].metrics[0].value,
            sparkplug::MetricValue::Double(12.5)
        );
        // Rebirth: seq resets to 0, same bdSeq, both metrics declared.
        assert_eq!(payloads[3].seq, Some(0));
        assert_eq!(
            payloads[3].metrics[0].value,
            sparkplug::MetricValue::Long(0)
        );
        assert_eq!(payloads[4].metrics.len(), 2);
        // Deaths: DDEATH has seq, NDEATH has bdSeq and no seq.
        assert!(payloads[5].seq.is_some());
        assert_eq!(payloads[6].seq, None);
        assert_eq!(
            payloads[6].metrics[0].value,
            sparkplug::MetricValue::Long(0)
        );
        let disc = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(disc, vec![0xE0, 0x00], "DISCONNECT last");
        // One extra packet slot was reserved; nothing else should arrive.
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    }
}
