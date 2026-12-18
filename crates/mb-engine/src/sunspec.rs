//! SunSpec presets (experimental): models 1 (Common), 101/103 (inverter,
//! integer + scale factors) and 160 (multiple MPPT extension).
//!
//! Layouts follow the SunSpec Alliance model definitions (SMDX):
//! every model starts with `ID`, `L` (data length in registers, ID/L not
//! counted), points are addressed by offset from the ID register, the
//! engineering value is `raw * 10^SF`, and "not implemented" is `0xFFFF`
//! (unsigned) / `0x8000` (signed). Model 160's fixed block is 8 registers
//! (DCA_SF, DCV_SF, DCW_SF, DCWH_SF, Evt, N, TmsPer) followed by one
//! 20-register repeating block per MPPT module, so `L = 8 + 20 * N`.
//!
//! This is a commissioning preset, not a SunSpec certification claim: it
//! has not been field-tested against a certified inverter. Polls show raw
//! values with the scale-factor registers labelled next to them (the poll
//! model has no dynamic scale factor yet); [`decode`] applies the SF and
//! drops not-implemented points for programmatic use, and
//! [`simulator_image`] builds a demo register image for the slave
//! simulator so the preset can be tried end to end on one machine.

use crate::format::Fmt;
use crate::model::Poll;
use serde::Serialize;
use std::collections::HashMap;

/// "SunS" marker that opens a SunSpec register map.
pub const SUNS_MARKER: [u16; 2] = [0x5375, 0x6E53];
/// End-of-chain model ID.
pub const END_MODEL_ID: u16 = 0xFFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PointKind {
    U16,
    I16,
    /// Unsigned 32-bit accumulator (WH/DCWH), high word first.
    Acc32,
    Enum16,
    Bitfield32,
    /// Signed scale-factor exponent.
    Sunssf,
    /// Count of repeating blocks (model 160 `N`).
    Count,
    /// Fixed-length string, two ASCII chars per register, NUL-padded.
    Str(u16),
}

impl PointKind {
    pub fn regs(self) -> u16 {
        match self {
            PointKind::Acc32 | PointKind::Bitfield32 => 2,
            PointKind::Str(n) => n,
            _ => 1,
        }
    }
    fn fmt(self) -> Fmt {
        match self {
            PointKind::I16 | PointKind::Sunssf => Fmt::I16,
            PointKind::Acc32 | PointKind::Bitfield32 => Fmt::U32,
            PointKind::Str(_) => Fmt::Ascii16,
            _ => Fmt::U16,
        }
    }
    /// Raw "not implemented" value, if the type has one.
    fn not_implemented(self) -> Option<i64> {
        match self {
            PointKind::U16 | PointKind::Enum16 | PointKind::Count => Some(0xFFFF),
            PointKind::I16 | PointKind::Sunssf => Some(-32768),
            PointKind::Acc32 | PointKind::Bitfield32 => Some(0xFFFF_FFFF),
            PointKind::Str(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SunSpecPoint {
    pub id: String,
    /// Offset in registers from the model ID register.
    pub offset: u16,
    pub kind: PointKind,
    pub unit: String,
    /// Scale-factor point id that scales this point, if any.
    pub sf: Option<String>,
}

impl SunSpecPoint {
    fn new(id: &str, offset: u16, kind: PointKind, unit: &str, sf: Option<&str>) -> Self {
        Self {
            id: id.into(),
            offset,
            kind,
            unit: unit.into(),
            sf: sf.map(str::to_string),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SunSpecModel {
    pub id: u16,
    pub name: String,
    /// Data length `L` (registers after ID/L) for the given module count.
    pub len: u16,
    pub points: Vec<SunSpecPoint>,
}

/// Points of model 1 (Common). `common_len` is 65 on most field devices,
/// 66 in the current model definition (extra Pad register).
fn common_points(common_len: u16) -> Vec<SunSpecPoint> {
    let mut p = vec![
        SunSpecPoint::new("Mn", 2, PointKind::Str(16), "", None),
        SunSpecPoint::new("Md", 18, PointKind::Str(16), "", None),
        SunSpecPoint::new("Opt", 34, PointKind::Str(8), "", None),
        SunSpecPoint::new("Vr", 42, PointKind::Str(8), "", None),
        SunSpecPoint::new("SN", 50, PointKind::Str(16), "", None),
        SunSpecPoint::new("DA", 66, PointKind::U16, "", None),
    ];
    if common_len >= 66 {
        p.push(SunSpecPoint::new("Pad", 67, PointKind::U16, "", None));
    }
    p
}

/// Points shared by inverter models 101 (single-phase) and 103
/// (three-phase): identical layout, `L = 50`.
fn inverter_points() -> Vec<SunSpecPoint> {
    use PointKind::*;
    let rows: &[(&str, u16, PointKind, &str, Option<&str>)] = &[
        ("A", 2, U16, "A", Some("A_SF")),
        ("AphA", 3, U16, "A", Some("A_SF")),
        ("AphB", 4, U16, "A", Some("A_SF")),
        ("AphC", 5, U16, "A", Some("A_SF")),
        ("A_SF", 6, Sunssf, "", None),
        ("PPVphAB", 7, U16, "V", Some("V_SF")),
        ("PPVphBC", 8, U16, "V", Some("V_SF")),
        ("PPVphCA", 9, U16, "V", Some("V_SF")),
        ("PhVphA", 10, U16, "V", Some("V_SF")),
        ("PhVphB", 11, U16, "V", Some("V_SF")),
        ("PhVphC", 12, U16, "V", Some("V_SF")),
        ("V_SF", 13, Sunssf, "", None),
        ("W", 14, I16, "W", Some("W_SF")),
        ("W_SF", 15, Sunssf, "", None),
        ("Hz", 16, U16, "Hz", Some("Hz_SF")),
        ("Hz_SF", 17, Sunssf, "", None),
        ("VA", 18, I16, "VA", Some("VA_SF")),
        ("VA_SF", 19, Sunssf, "", None),
        ("VAr", 20, I16, "var", Some("VAr_SF")),
        ("VAr_SF", 21, Sunssf, "", None),
        ("PF", 22, I16, "%", Some("PF_SF")),
        ("PF_SF", 23, Sunssf, "", None),
        ("WH", 24, Acc32, "Wh", Some("WH_SF")),
        ("WH_SF", 26, Sunssf, "", None),
        ("DCA", 27, U16, "A", Some("DCA_SF")),
        ("DCA_SF", 28, Sunssf, "", None),
        ("DCV", 29, U16, "V", Some("DCV_SF")),
        ("DCV_SF", 30, Sunssf, "", None),
        ("DCW", 31, I16, "W", Some("DCW_SF")),
        ("DCW_SF", 32, Sunssf, "", None),
        ("TmpCab", 33, I16, "C", Some("Tmp_SF")),
        ("TmpSnk", 34, I16, "C", Some("Tmp_SF")),
        ("TmpTrns", 35, I16, "C", Some("Tmp_SF")),
        ("TmpOt", 36, I16, "C", Some("Tmp_SF")),
        ("Tmp_SF", 37, Sunssf, "", None),
        ("St", 38, Enum16, "", None),
        ("StVnd", 39, Enum16, "", None),
        ("Evt1", 40, Bitfield32, "", None),
        ("Evt2", 42, Bitfield32, "", None),
        ("EvtVnd1", 44, Bitfield32, "", None),
        ("EvtVnd2", 46, Bitfield32, "", None),
        ("EvtVnd3", 48, Bitfield32, "", None),
        ("EvtVnd4", 50, Bitfield32, "", None),
    ];
    rows.iter()
        .map(|(id, off, kind, unit, sf)| SunSpecPoint::new(id, *off, *kind, unit, *sf))
        .collect()
}

/// Points of model 160 (multiple MPPT) with `modules` repeating blocks.
/// Module points are named `MPPT{n}.DCA` etc. (n from 1).
fn mppt_points(modules: u16) -> Vec<SunSpecPoint> {
    use PointKind::*;
    let mut p = vec![
        SunSpecPoint::new("DCA_SF", 2, Sunssf, "", None),
        SunSpecPoint::new("DCV_SF", 3, Sunssf, "", None),
        SunSpecPoint::new("DCW_SF", 4, Sunssf, "", None),
        SunSpecPoint::new("DCWH_SF", 5, Sunssf, "", None),
        SunSpecPoint::new("Evt", 6, Bitfield32, "", None),
        SunSpecPoint::new("N", 8, Count, "", None),
        SunSpecPoint::new("TmsPer", 9, U16, "s", None),
    ];
    for i in 0..modules {
        let base = 10 + i * 20;
        let m = format!("MPPT{}", i + 1);
        p.push(SunSpecPoint::new(&format!("{m}.ID"), base, U16, "", None));
        p.push(SunSpecPoint::new(
            &format!("{m}.IDStr"),
            base + 1,
            Str(8),
            "",
            None,
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.DCA"),
            base + 9,
            U16,
            "A",
            Some("DCA_SF"),
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.DCV"),
            base + 10,
            U16,
            "V",
            Some("DCV_SF"),
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.DCW"),
            base + 11,
            I16,
            "W",
            Some("DCW_SF"),
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.DCWH"),
            base + 12,
            Acc32,
            "Wh",
            Some("DCWH_SF"),
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.Tms"),
            base + 14,
            Acc32,
            "s",
            None,
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.Tmp"),
            base + 16,
            I16,
            "C",
            None,
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.DCSt"),
            base + 17,
            Enum16,
            "",
            None,
        ));
        p.push(SunSpecPoint::new(
            &format!("{m}.DCEvt"),
            base + 18,
            Bitfield32,
            "",
            None,
        ));
    }
    p
}

/// Model definition by id. `common_len` (65/66) applies to model 1,
/// `mppt_modules` to model 160; both are ignored for 101/103.
pub fn model(id: u16, common_len: u16, mppt_modules: u16) -> Option<SunSpecModel> {
    match id {
        1 => Some(SunSpecModel {
            id,
            name: "Common".into(),
            len: if common_len >= 66 { 66 } else { 65 },
            points: common_points(common_len),
        }),
        101 | 103 => Some(SunSpecModel {
            id,
            name: if id == 101 {
                "Inverter (single phase)".into()
            } else {
                "Inverter (three phase)".into()
            },
            len: 50,
            points: inverter_points(),
        }),
        160 => Some(SunSpecModel {
            id,
            name: "Multiple MPPT inverter extension".into(),
            len: 8 + 20 * mppt_modules,
            points: mppt_points(mppt_modules),
        }),
        _ => None,
    }
}

/// Operating-state labels for inverter point `St`.
pub fn state_labels() -> Vec<(i64, &'static str)> {
    vec![
        (1, "OFF"),
        (2, "SLEEPING"),
        (3, "STARTING"),
        (4, "MPPT"),
        (5, "THROTTLED"),
        (6, "SHUTTING_DOWN"),
        (7, "FAULT"),
        (8, "STANDBY"),
    ]
}

/// One decoded point: engineering value (SF applied) or text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DecodedPoint {
    pub id: String,
    pub unit: String,
    /// `None` when the device reports "not implemented" or the register
    /// block is too short.
    pub value: Option<f64>,
    pub text: Option<String>,
}

fn raw_of(regs: &[u16], p: &SunSpecPoint) -> Option<i64> {
    let start = p.offset as usize;
    let slice = regs.get(start..start + p.kind.regs() as usize)?;
    let raw = match p.kind {
        PointKind::Acc32 | PointKind::Bitfield32 => {
            (((slice[0] as u32) << 16) | slice[1] as u32) as i64
        }
        PointKind::I16 | PointKind::Sunssf => slice[0] as i16 as i64,
        PointKind::Str(_) => return None,
        _ => slice[0] as i64,
    };
    if p.kind.not_implemented() == Some(raw) {
        return None;
    }
    Some(raw)
}

fn string_of(regs: &[u16], p: &SunSpecPoint) -> Option<String> {
    let start = p.offset as usize;
    let slice = regs.get(start..start + p.kind.regs() as usize)?;
    let mut bytes = Vec::with_capacity(slice.len() * 2);
    for r in slice {
        bytes.push((r >> 8) as u8);
        bytes.push((r & 0xFF) as u8);
    }
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    let s = String::from_utf8_lossy(&bytes[..end]).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Decode a model block. `regs` starts at the model's ID register.
/// Scale factors are applied (`raw * 10^SF`); a missing/not-implemented
/// SF leaves the raw value unscaled rather than dropping the point.
pub fn decode(m: &SunSpecModel, regs: &[u16]) -> Vec<DecodedPoint> {
    let sf_of: HashMap<&str, i64> = m
        .points
        .iter()
        .filter(|p| p.kind == PointKind::Sunssf)
        .filter_map(|p| raw_of(regs, p).map(|v| (p.id.as_str(), v)))
        .collect();
    m.points
        .iter()
        .map(|p| {
            if matches!(p.kind, PointKind::Str(_)) {
                return DecodedPoint {
                    id: p.id.clone(),
                    unit: p.unit.clone(),
                    value: None,
                    text: string_of(regs, p),
                };
            }
            let value = raw_of(regs, p).map(|raw| {
                let sf =
                    p.sf.as_deref()
                        .and_then(|name| sf_of.get(name).copied())
                        .unwrap_or(0);
                raw as f64 * 10f64.powi(sf.clamp(-10, 10) as i32)
            });
            let text = if p.id == "St" {
                value.and_then(|v| {
                    state_labels()
                        .into_iter()
                        .find(|(n, _)| *n == v as i64)
                        .map(|(_, s)| s.to_string())
                })
            } else {
                None
            };
            DecodedPoint {
                id: p.id.clone(),
                unit: p.unit.clone(),
                value,
                text,
            }
        })
        .collect()
}

/// Which chain the preset builds: `SunS` + Common + inverter (+ MPPT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SunSpecPreset {
    /// Wire address of the `SunS` marker (40000 on most devices).
    pub base: u16,
    /// Common model length as reported by the device: 65 or 66.
    pub common_len: u16,
    /// 101 (single phase) or 103 (three phase).
    pub inverter: u16,
    /// MPPT modules in model 160; 0 = no model 160 in the chain.
    pub mppt_modules: u16,
}

impl Default for SunSpecPreset {
    fn default() -> Self {
        Self {
            base: 40000,
            common_len: 65,
            inverter: 103,
            mppt_modules: 2,
        }
    }
}

impl SunSpecPreset {
    /// (model, address of its ID register) pairs in chain order.
    pub fn chain(&self) -> Vec<(SunSpecModel, u16)> {
        let mut out = Vec::new();
        let mut addr = self.base.wrapping_add(2); // after SunS
        let mut ids = vec![1, self.inverter];
        if self.mppt_modules > 0 {
            ids.push(160);
        }
        for id in ids {
            if let Some(m) = model(id, self.common_len, self.mppt_modules) {
                out.push((m.clone(), addr));
                addr = addr.wrapping_add(2 + m.len);
            }
        }
        out
    }

    /// Address of the end-of-chain marker (ID 0xFFFF, L 0).
    pub fn end_addr(&self) -> u16 {
        self.chain()
            .last()
            .map(|(m, a)| a.wrapping_add(2 + m.len))
            .unwrap_or(self.base)
    }
}

fn blank_poll(id: u32, name: String, conn_id: &str, start: u16, qty: u16, fmt: Fmt) -> Poll {
    Poll {
        id,
        name,
        conn_id: conn_id.into(),
        slave: 0,
        func: 3,
        start,
        raw_start: start as u32,
        qty,
        scan_ms: 1000,
        fmt,
        mult: 1.0,
        div: 1.0,
        offset: 0.0,
        unit: String::new(),
        enabled: true,
        base_one: false,
        notation: String::new(),
        labels: HashMap::new(),
        alarms: HashMap::new(),
        source: "sunspec-preset".into(),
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

/// Polls for the preset chain on one connection. Consecutive points with
/// the same display format share a poll; `St` gets its own poll so the
/// operating-state enum labels apply. Values are raw — the `*_SF`
/// registers are labelled in the same table and [`decode`] applies them
/// programmatically (the poll model has no dynamic scale factor yet).
/// Not-implemented sentinels are labelled via poll `sentinels`.
pub fn preset_polls(preset: &SunSpecPreset, conn_id: &str, first_id: u32) -> Vec<Poll> {
    let mut polls = Vec::new();
    let mut next_id = first_id;
    for (m, model_addr) in preset.chain() {
        // Group consecutive points by format (St always alone for enums).
        let mut groups: Vec<Vec<&SunSpecPoint>> = Vec::new();
        for p in &m.points {
            let alone = p.id == "St";
            let join = !alone
                && groups.last().is_some_and(|g: &Vec<&SunSpecPoint>| {
                    let last = g[g.len() - 1];
                    last.id != "St"
                        && last.kind.fmt() == p.kind.fmt()
                        && last.offset + last.kind.regs() == p.offset
                });
            if join {
                groups.last_mut().unwrap().push(p);
            } else {
                groups.push(vec![p]);
            }
        }
        for g in groups {
            let first = g[0];
            let last = g[g.len() - 1];
            let start = model_addr.wrapping_add(first.offset);
            let qty = last.offset + last.kind.regs() - first.offset;
            let mut poll = blank_poll(
                next_id,
                format!("SunSpec {} {}", m.id, first.id),
                conn_id,
                start,
                qty,
                first.kind.fmt(),
            );
            next_id += 1;
            if g.len() == 1 {
                poll.unit = first.unit.clone();
            }
            for p in &g {
                let addr = model_addr.wrapping_add(p.offset);
                let mut label = format!("{}.{}", m.id, p.id);
                if let Some(sf) = &p.sf {
                    label.push_str(&format!(" (x10^{sf})"));
                }
                poll.labels.insert(addr.to_string(), label);
            }
            // Sentinel label for the whole poll: every point in a group
            // shares the format, hence the not-implemented raw value.
            if let Some(ni) = first.kind.not_implemented() {
                poll.sentinels
                    .insert(ni.to_string(), "not implemented".into());
            }
            if first.id == "St" {
                for (n, s) in state_labels() {
                    poll.enums.insert(n.to_string(), s.into());
                }
            }
            polls.push(poll);
        }
    }
    polls
}

fn put_str(image: &mut HashMap<u16, u16>, addr: u16, regs: u16, s: &str) {
    let bytes = s.as_bytes();
    for i in 0..regs {
        let hi = bytes.get((i * 2) as usize).copied().unwrap_or(0);
        let lo = bytes.get((i * 2 + 1) as usize).unwrap_or(&0).to_owned();
        image.insert(addr + i, ((hi as u16) << 8) | lo as u16);
    }
}

/// Demo register image (address -> value) for the slave simulator: a
/// plausible three-phase inverter at midday, so the preset polls show
/// living values without hardware. Clearly a simulation — manufacturer
/// string says so. Unwritten registers stay 0 in the simulator, except
/// points marked not-implemented here.
pub fn simulator_image(preset: &SunSpecPreset, slave: u8) -> Vec<(u16, u16)> {
    let mut img: HashMap<u16, u16> = HashMap::new();
    img.insert(preset.base, SUNS_MARKER[0]);
    img.insert(preset.base.wrapping_add(1), SUNS_MARKER[1]);
    for (m, addr) in preset.chain() {
        img.insert(addr, m.id);
        img.insert(addr.wrapping_add(1), m.len);
        let at = |img: &mut HashMap<u16, u16>, off: u16, v: u16| {
            img.insert(addr.wrapping_add(off), v);
        };
        match m.id {
            1 => {
                put_str(&mut img, addr + 2, 16, "mbSCADA simulator");
                put_str(&mut img, addr + 18, 16, "SunSpecDemo");
                put_str(&mut img, addr + 42, 8, "1.0");
                put_str(&mut img, addr + 50, 16, "SIM-0001");
                at(&mut img, 66, slave as u16);
            }
            101 | 103 => {
                // A=12.34 A (SF -2), V=230.1 (SF -1), W=5123 (SF 0),
                // Hz=50.02 (SF -2), WH=1234567 Wh, DC 400.0 V / 13.00 A.
                let vals: &[(u16, u16)] = &[
                    (2, 1234),
                    (3, 412),
                    (4, 411),
                    (5, 411),
                    (6, (-2i16) as u16),
                    (7, 3987),
                    (8, 3985),
                    (9, 3986),
                    (10, 2301),
                    (11, 2300),
                    (12, 2302),
                    (13, (-1i16) as u16),
                    (14, 5123),
                    (15, 0),
                    (16, 5002),
                    (17, (-2i16) as u16),
                    (18, 5150),
                    (19, 0),
                    (20, 120),
                    (21, 0),
                    (22, 995),
                    (23, (-1i16) as u16),
                    (26, 0),
                    (27, 1300),
                    (28, (-2i16) as u16),
                    (29, 4000),
                    (30, (-1i16) as u16),
                    (31, 5200),
                    (32, 0),
                    (33, 412),
                    (34, 558),
                    (35, 0x8000),
                    (36, 0x8000),
                    (37, (-1i16) as u16),
                    (38, 4),
                    (39, 0xFFFF),
                ];
                for (off, v) in vals {
                    at(&mut img, *off, *v);
                }
                img.insert(addr + 24, (1234567u32 >> 16) as u16);
                img.insert(addr + 25, (1234567u32 & 0xFFFF) as u16);
                if m.id == 101 {
                    // Single phase: B/C points not implemented.
                    for off in [4, 5, 8, 9, 11, 12] {
                        at(&mut img, off, 0xFFFF);
                    }
                }
            }
            160 => {
                at(&mut img, 2, (-2i16) as u16); // DCA_SF
                at(&mut img, 3, (-1i16) as u16); // DCV_SF
                at(&mut img, 4, 0); // DCW_SF
                at(&mut img, 5, 0); // DCWH_SF
                at(&mut img, 8, preset.mppt_modules); // N
                at(&mut img, 9, 0); // TmsPer
                for i in 0..preset.mppt_modules {
                    let b = 10 + i * 20;
                    at(&mut img, b, i + 1);
                    put_str(&mut img, addr + b + 1, 8, &format!("MPPT {}", i + 1));
                    at(&mut img, b + 9, 650 - i * 25); // DCA 6.50 A...
                    at(&mut img, b + 10, 4000 - i * 50); // DCV 400.0 V...
                    at(&mut img, b + 11, 2600 - i * 100); // DCW
                    let wh = 600_000u32 - i as u32 * 10_000;
                    img.insert(addr + b + 12, (wh >> 16) as u16);
                    img.insert(addr + b + 13, (wh & 0xFFFF) as u16);
                    at(&mut img, b + 16, 45); // Tmp
                    at(&mut img, b + 17, 4); // DCSt = MPPT
                }
            }
            _ => {}
        }
    }
    let end = preset.end_addr();
    img.insert(end, END_MODEL_ID);
    img.insert(end.wrapping_add(1), 0);
    let mut out: Vec<(u16, u16)> = img.into_iter().collect();
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regs_of(image: &[(u16, u16)], base: u16, len: usize) -> Vec<u16> {
        let map: HashMap<u16, u16> = image.iter().copied().collect();
        (0..len)
            .map(|i| map.get(&(base + i as u16)).copied().unwrap_or(0))
            .collect()
    }

    #[test]
    fn model_lengths_and_offsets() {
        let inv = model(103, 65, 0).unwrap();
        assert_eq!(inv.len, 50);
        let at = |id: &str| inv.points.iter().find(|p| p.id == id).unwrap().offset;
        assert_eq!(at("A"), 2);
        assert_eq!(at("A_SF"), 6);
        assert_eq!(at("PhVphA"), 10);
        assert_eq!(at("W"), 14);
        assert_eq!(at("WH"), 24);
        assert_eq!(at("WH_SF"), 26);
        assert_eq!(at("DCW"), 31);
        assert_eq!(at("St"), 38);
        assert_eq!(at("EvtVnd4"), 50);
        assert_eq!(model(101, 65, 0).unwrap().points, inv.points);

        let common = model(1, 65, 0).unwrap();
        assert_eq!(common.len, 65);
        assert_eq!(
            common.points.iter().find(|p| p.id == "DA").unwrap().offset,
            66
        );
        assert_eq!(model(1, 66, 0).unwrap().len, 66);

        let mppt = model(160, 65, 2).unwrap();
        assert_eq!(mppt.len, 8 + 40);
        let at160 = |id: &str| mppt.points.iter().find(|p| p.id == id).unwrap().offset;
        assert_eq!(at160("DCA_SF"), 2);
        assert_eq!(at160("Evt"), 6);
        assert_eq!(at160("N"), 8);
        assert_eq!(at160("MPPT1.DCA"), 19);
        assert_eq!(at160("MPPT2.DCA"), 39);
        assert_eq!(at160("MPPT2.DCEvt"), 48);
        assert!(model(999, 65, 0).is_none());
    }

    #[test]
    fn chain_addresses_default_preset() {
        let preset = SunSpecPreset::default();
        let chain = preset.chain();
        assert_eq!(chain[0].1, 40002, "common after SunS");
        assert_eq!(chain[1].1, 40069, "inverter after 65-reg common");
        assert_eq!(chain[2].1, 40121, "mppt after 50-reg inverter");
        assert_eq!(preset.end_addr(), 40121 + 2 + 48);
        let p66 = SunSpecPreset {
            common_len: 66,
            ..preset
        };
        assert_eq!(p66.chain()[1].1, 40070, "66-reg common shifts the chain");
    }

    #[test]
    fn decode_applies_sf_and_drops_not_implemented() {
        let preset = SunSpecPreset::default();
        let image = simulator_image(&preset, 1);
        let (inv, addr) = &preset.chain()[1];
        let regs = regs_of(&image, *addr, 52);
        let decoded = decode(inv, &regs);
        let get = |id: &str| decoded.iter().find(|d| d.id == id).unwrap();
        assert!((get("A").value.unwrap() - 12.34).abs() < 1e-9);
        assert!((get("PhVphA").value.unwrap() - 230.1).abs() < 1e-9);
        assert_eq!(get("W").value, Some(5123.0));
        assert!((get("Hz").value.unwrap() - 50.02).abs() < 1e-9);
        assert_eq!(get("WH").value, Some(1234567.0));
        assert!((get("TmpCab").value.unwrap() - 41.2).abs() < 1e-9);
        assert_eq!(get("TmpTrns").value, None, "0x8000 = not implemented");
        assert_eq!(get("St").text.as_deref(), Some("MPPT"));
        assert_eq!(get("StVnd").value, None);
    }

    #[test]
    fn decode_common_and_mppt_strings() {
        let preset = SunSpecPreset::default();
        let image = simulator_image(&preset, 7);
        let chain = preset.chain();
        let common = decode(&chain[0].0, &regs_of(&image, chain[0].1, 67));
        let get = |v: &[DecodedPoint], id: &str| v.iter().find(|d| d.id == id).unwrap().clone();
        assert_eq!(
            get(&common, "Mn").text.as_deref(),
            Some("mbSCADA simulator")
        );
        assert_eq!(get(&common, "SN").text.as_deref(), Some("SIM-0001"));
        assert_eq!(get(&common, "DA").value, Some(7.0));
        assert_eq!(
            get(&common, "Opt").text,
            None,
            "empty string = not implemented"
        );

        let mppt = decode(&chain[2].0, &regs_of(&image, chain[2].1, 50));
        assert_eq!(get(&mppt, "N").value, Some(2.0));
        assert!((get(&mppt, "MPPT1.DCA").value.unwrap() - 6.5).abs() < 1e-9);
        assert!((get(&mppt, "MPPT2.DCV").value.unwrap() - 395.0).abs() < 1e-9);
        assert_eq!(get(&mppt, "MPPT1.IDStr").text.as_deref(), Some("MPPT 1"));
    }

    #[test]
    fn preset_polls_cover_chain_with_labels() {
        let preset = SunSpecPreset::default();
        let polls = preset_polls(&preset, "c1", 100);
        assert!(polls.iter().all(|p| p.func == 3 && p.conn_id == "c1"));
        assert_eq!(polls[0].id, 100);
        let labels: Vec<&String> = polls.iter().flat_map(|p| p.labels.values()).collect();
        assert!(labels.iter().any(|l| l.starts_with("103.W ")));
        assert!(labels.iter().any(|l| *l == "160.MPPT2.DCW (x10^DCW_SF)"));
        assert!(labels.iter().any(|l| *l == "1.Mn"));
        let st = polls.iter().find(|p| p.name.contains("St")).unwrap();
        assert_eq!(st.enums.get("4").map(String::as_str), Some("MPPT"));
        assert_eq!(st.start, 40069 + 38);
        // No poll may exceed the FC3 limit or leave the chain area.
        assert!(polls.iter().all(|p| p.qty <= 125 && p.start >= 40004));
    }

    #[test]
    fn simulator_image_has_marker_and_end() {
        let preset = SunSpecPreset {
            mppt_modules: 0,
            inverter: 101,
            ..Default::default()
        };
        let image = simulator_image(&preset, 1);
        let map: HashMap<u16, u16> = image.iter().copied().collect();
        assert_eq!(map[&40000], 0x5375);
        assert_eq!(map[&40001], 0x6E53);
        assert_eq!(map[&40002], 1);
        assert_eq!(map[&40069], 101);
        assert_eq!(map[&preset.end_addr()], 0xFFFF);
        assert_eq!(map[&(preset.end_addr() + 1)], 0);
        // Single-phase: phase B current is not implemented.
        assert_eq!(map[&(40069 + 4)], 0xFFFF);
    }
}
