//! Sparkplug B payload encoding (experimental) — minimal protobuf wire
//! format for the Eclipse Tahu `sparkplug_b.proto` `Payload` message,
//! hand-encoded to keep this crate at zero dependencies.
//!
//! Covered: topic namespace `spBv1.0/{group}/{type}/{edge}[/{device}]`,
//! payload `timestamp`/`seq`/`metrics`, metric name/alias/timestamp/
//! datatype and the scalar value slots (int/long/float/double/boolean/
//! string, `is_null`). Not covered: DataSet, Template, PropertySet,
//! arrays, NCMD/DCMD subscriptions, STATE/primary-host, QoS 1/2 and TLS
//! (the underlying client is still MQTT 3.1.1 QoS 0 publish-only; the
//! NDEATH will is registered with QoS 1 as the spec asks, delivery is
//! the broker's job). Not field-tested against Ignition/a certified host
//! yet — treat as experimental and report interop issues.

/// Sparkplug message types used by this publisher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    NBirth,
    NDeath,
    DBirth,
    DDeath,
    NData,
    DData,
}

impl MessageType {
    pub fn as_str(self) -> &'static str {
        match self {
            MessageType::NBirth => "NBIRTH",
            MessageType::NDeath => "NDEATH",
            MessageType::DBirth => "DBIRTH",
            MessageType::DDeath => "DDEATH",
            MessageType::NData => "NDATA",
            MessageType::DData => "DDATA",
        }
    }
    /// Device-scoped types carry the device id segment.
    pub fn is_device(self) -> bool {
        matches!(
            self,
            MessageType::DBirth | MessageType::DDeath | MessageType::DData
        )
    }
}

/// Topic segment cleanup: Sparkplug ids must not contain `/`, `+`, `#`.
pub fn sanitize_id(s: &str, fallback: &str) -> String {
    let cleaned: String = s
        .trim()
        .chars()
        .map(|c| if matches!(c, '/' | '+' | '#') { '_' } else { c })
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

/// `spBv1.0/{group}/{type}/{edge}` plus `/{device}` for device types
/// when a device id is configured.
pub fn topic(group: &str, msg: MessageType, edge: &str, device: &str) -> String {
    let mut t = format!(
        "spBv1.0/{}/{}/{}",
        sanitize_id(group, "mbSCADA"),
        msg.as_str(),
        sanitize_id(edge, "mbscada")
    );
    if msg.is_device() && !device.trim().is_empty() {
        t.push('/');
        t.push_str(&sanitize_id(device, "device"));
    }
    t
}

/// Sparkplug datatype codes (subset this publisher emits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataType {
    Int64 = 4,
    Double = 10,
    Boolean = 11,
    String = 12,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MetricValue {
    /// Int8..UInt32 slot (`int_value`, field 10).
    Int(u32),
    /// Int64/UInt64/DateTime slot (`long_value`, field 11).
    Long(u64),
    Float(f32),
    Double(f64),
    Bool(bool),
    Str(String),
    Null,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Metric {
    pub name: Option<String>,
    pub alias: Option<u64>,
    pub timestamp_ms: Option<u64>,
    pub datatype: DataType,
    pub value: MetricValue,
}

impl Metric {
    pub fn double(name: &str, alias: u64, ts_ms: u64, value: f64) -> Self {
        Self {
            name: Some(name.into()),
            alias: Some(alias),
            timestamp_ms: Some(ts_ms),
            datatype: DataType::Double,
            value: MetricValue::Double(value),
        }
    }
    /// Data-message form: alias only, name was declared in the birth.
    pub fn double_by_alias(alias: u64, ts_ms: u64, value: f64) -> Self {
        Self {
            name: None,
            alias: Some(alias),
            timestamp_ms: Some(ts_ms),
            datatype: DataType::Double,
            value: MetricValue::Double(value),
        }
    }
    /// `bdSeq` metric for NBIRTH/NDEATH (Int64).
    pub fn bd_seq(bd_seq: u8, ts_ms: u64) -> Self {
        Self {
            name: Some("bdSeq".into()),
            alias: None,
            timestamp_ms: Some(ts_ms),
            datatype: DataType::Int64,
            value: MetricValue::Long(bd_seq as u64),
        }
    }
    /// `Node Control/Rebirth` metric every NBIRTH must carry.
    pub fn rebirth(ts_ms: u64) -> Self {
        Self {
            name: Some("Node Control/Rebirth".into()),
            alias: None,
            timestamp_ms: Some(ts_ms),
            datatype: DataType::Boolean,
            value: MetricValue::Bool(false),
        }
    }
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v > 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn tag(out: &mut Vec<u8>, field: u64, wire: u64) {
    varint(out, (field << 3) | wire);
}

fn len_delim(out: &mut Vec<u8>, field: u64, bytes: &[u8]) {
    tag(out, field, 2);
    varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn encode_metric(m: &Metric) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(name) = &m.name {
        len_delim(&mut out, 1, name.as_bytes());
    }
    if let Some(alias) = m.alias {
        tag(&mut out, 2, 0);
        varint(&mut out, alias);
    }
    if let Some(ts) = m.timestamp_ms {
        tag(&mut out, 3, 0);
        varint(&mut out, ts);
    }
    tag(&mut out, 4, 0);
    varint(&mut out, m.datatype as u64);
    match &m.value {
        MetricValue::Null => {
            tag(&mut out, 7, 0); // is_null
            varint(&mut out, 1);
        }
        MetricValue::Int(v) => {
            tag(&mut out, 10, 0);
            varint(&mut out, *v as u64);
        }
        MetricValue::Long(v) => {
            tag(&mut out, 11, 0);
            varint(&mut out, *v);
        }
        MetricValue::Float(v) => {
            tag(&mut out, 12, 5); // fixed32
            out.extend_from_slice(&v.to_le_bytes());
        }
        MetricValue::Double(v) => {
            tag(&mut out, 13, 1); // fixed64
            out.extend_from_slice(&v.to_le_bytes());
        }
        MetricValue::Bool(v) => {
            tag(&mut out, 14, 0);
            varint(&mut out, *v as u64);
        }
        MetricValue::Str(s) => len_delim(&mut out, 15, s.as_bytes()),
    }
    out
}

/// Encode a Sparkplug `Payload`: field 1 timestamp (ms), field 2 metrics,
/// field 3 seq (0..=255; `None` for NDEATH, which carries no seq).
pub fn encode_payload(timestamp_ms: u64, seq: Option<u8>, metrics: &[Metric]) -> Vec<u8> {
    let mut out = Vec::new();
    tag(&mut out, 1, 0);
    varint(&mut out, timestamp_ms);
    for m in metrics {
        len_delim(&mut out, 2, &encode_metric(m));
    }
    if let Some(seq) = seq {
        tag(&mut out, 3, 0);
        varint(&mut out, seq as u64);
    }
    out
}

// ------------------------------------------------------------- decoding --
// Minimal reader for tests and diagnostics: enough to verify our own
// wire format round-trips and to eyeball payloads in logs.

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DecodedPayload {
    pub timestamp_ms: Option<u64>,
    pub seq: Option<u64>,
    pub metrics: Vec<Metric>,
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v: u64 = 0;
    let mut shift = 0;
    loop {
        let b = *buf.get(*pos)?;
        *pos += 1;
        v |= ((b & 0x7F) as u64) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

fn skip_field(buf: &[u8], pos: &mut usize, wire: u64) -> Option<()> {
    match wire {
        0 => {
            read_varint(buf, pos)?;
        }
        1 => *pos += 8,
        5 => *pos += 4,
        2 => {
            let len = read_varint(buf, pos)? as usize;
            *pos += len;
        }
        _ => return None,
    }
    if *pos > buf.len() {
        return None;
    }
    Some(())
}

fn decode_metric(buf: &[u8]) -> Option<Metric> {
    let mut m = Metric {
        name: None,
        alias: None,
        timestamp_ms: None,
        datatype: DataType::Double,
        value: MetricValue::Null,
    };
    let mut pos = 0;
    while pos < buf.len() {
        let key = read_varint(buf, &mut pos)?;
        let (field, wire) = (key >> 3, key & 7);
        match (field, wire) {
            (1, 2) => {
                let len = read_varint(buf, &mut pos)? as usize;
                m.name = Some(String::from_utf8_lossy(buf.get(pos..pos + len)?).into_owned());
                pos += len;
            }
            (2, 0) => m.alias = read_varint(buf, &mut pos),
            (3, 0) => m.timestamp_ms = read_varint(buf, &mut pos),
            (4, 0) => {
                m.datatype = match read_varint(buf, &mut pos)? {
                    4 => DataType::Int64,
                    10 => DataType::Double,
                    11 => DataType::Boolean,
                    12 => DataType::String,
                    _ => DataType::Double,
                }
            }
            (7, 0) => {
                if read_varint(buf, &mut pos)? != 0 {
                    m.value = MetricValue::Null;
                }
            }
            (10, 0) => m.value = MetricValue::Int(read_varint(buf, &mut pos)? as u32),
            (11, 0) => m.value = MetricValue::Long(read_varint(buf, &mut pos)?),
            (12, 5) => {
                let b = buf.get(pos..pos + 4)?;
                m.value = MetricValue::Float(f32::from_le_bytes(b.try_into().ok()?));
                pos += 4;
            }
            (13, 1) => {
                let b = buf.get(pos..pos + 8)?;
                m.value = MetricValue::Double(f64::from_le_bytes(b.try_into().ok()?));
                pos += 8;
            }
            (14, 0) => m.value = MetricValue::Bool(read_varint(buf, &mut pos)? != 0),
            (15, 2) => {
                let len = read_varint(buf, &mut pos)? as usize;
                m.value = MetricValue::Str(
                    String::from_utf8_lossy(buf.get(pos..pos + len)?).into_owned(),
                );
                pos += len;
            }
            _ => skip_field(buf, &mut pos, wire)?,
        }
    }
    Some(m)
}

/// Decode a payload produced by [`encode_payload`] (unknown fields are
/// skipped). Returns `None` on malformed input.
pub fn decode_payload(buf: &[u8]) -> Option<DecodedPayload> {
    let mut out = DecodedPayload::default();
    let mut pos = 0;
    while pos < buf.len() {
        let key = read_varint(buf, &mut pos)?;
        let (field, wire) = (key >> 3, key & 7);
        match (field, wire) {
            (1, 0) => out.timestamp_ms = read_varint(buf, &mut pos),
            (3, 0) => out.seq = read_varint(buf, &mut pos),
            (2, 2) => {
                let len = read_varint(buf, &mut pos)? as usize;
                let slice = buf.get(pos..pos + len)?;
                out.metrics.push(decode_metric(slice)?);
                pos += len;
            }
            _ => skip_field(buf, &mut pos, wire)?,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_layout_and_sanitizing() {
        assert_eq!(
            topic("Plant1", MessageType::NBirth, "Edge1", "Filler"),
            "spBv1.0/Plant1/NBIRTH/Edge1",
            "node types have no device segment"
        );
        assert_eq!(
            topic("Plant1", MessageType::DData, "Edge1", "Filler"),
            "spBv1.0/Plant1/DDATA/Edge1/Filler"
        );
        assert_eq!(
            topic("a/b", MessageType::NDeath, "", ""),
            "spBv1.0/a_b/NDEATH/mbscada"
        );
        assert_eq!(
            topic("", MessageType::DBirth, "e", ""),
            "spBv1.0/mbSCADA/DBIRTH/e",
            "no device id -> device segment omitted"
        );
    }

    #[test]
    fn payload_wire_format_fields() {
        // Hand-checked bytes: ts=1 -> 08 01; one metric; seq=0 -> 18 00.
        let p = encode_payload(1, Some(0), &[Metric::bd_seq(3, 1)]);
        assert_eq!(&p[0..2], &[0x08, 0x01], "field 1 varint timestamp");
        assert_eq!(p[2], 0x12, "field 2 length-delimited metric");
        assert_eq!(&p[p.len() - 2..], &[0x18, 0x00], "field 3 seq");
        // NDEATH carries no seq field.
        let death = encode_payload(1, None, &[Metric::bd_seq(3, 1)]);
        assert_eq!(decode_payload(&death).unwrap().seq, None);
    }

    #[test]
    fn payload_roundtrip() {
        let metrics = vec![
            Metric::bd_seq(7, 1000),
            Metric::rebirth(1000),
            Metric::double("poll1/40071", 1, 1000, 12.34),
            Metric::double_by_alias(1, 1001, -0.5),
            Metric {
                name: Some("label".into()),
                alias: Some(2),
                timestamp_ms: Some(1000),
                datatype: DataType::String,
                value: MetricValue::Str("MPPT".into()),
            },
            Metric {
                name: Some("gone".into()),
                alias: Some(3),
                timestamp_ms: None,
                datatype: DataType::Double,
                value: MetricValue::Null,
            },
        ];
        let bytes = encode_payload(1000, Some(42), &metrics);
        let back = decode_payload(&bytes).expect("decodes");
        assert_eq!(back.timestamp_ms, Some(1000));
        assert_eq!(back.seq, Some(42));
        assert_eq!(back.metrics, metrics);
    }

    #[test]
    fn decode_rejects_garbage() {
        assert!(
            decode_payload(&[0x12, 0x05, 0x01]).is_none(),
            "truncated metric"
        );
        assert!(decode_payload(&[0xFF]).is_none(), "unterminated varint");
    }
}
