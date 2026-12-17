//! Display formats and register decoding (Modbus Poll style).

use serde::{Deserialize, Serialize};

/// Register display/interpretation format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Fmt {
    #[default]
    U16,
    I16,
    Hex,
    Bin,
    /// 32-bit float, word order ABCD (high word first).
    F32Abcd,
    /// 32-bit float, word order CDAB (words swapped).
    F32Cdab,
    /// 32-bit float, word order BADC (bytes swapped).
    F32Badc,
    /// 32-bit float, word order DCBA (fully reversed).
    F32Dcba,
    U32,
    I32,
    /// 32-bit hex view over two registers (ABCD), e.g. 0xDEADBEEF.
    Hex32,
    /// Two ASCII chars per register (0x4142 -> "AB").
    Ascii16,
    /// Byte-swapped u16 (0x1234 -> 0x3412), Modbus word-swapped ints.
    // Alias: older project files / UI builds sent the name without the
    // underscore, which serde rejects — keep them loadable.
    #[serde(alias = "u16swapped")]
    U16Swapped,
    /// 64-bit unsigned over four registers ABCD.
    U64,
    /// 64-bit signed over four registers ABCD.
    I64,
    /// 64-bit float over four registers ABCD.
    F64,
    // --- mbmap byte/word orders (mbmap spec §6) -----------------------------
    // 32-bit: the four F32 letter names carry over (letters are the bytes of
    // the 32-bit value). 64-bit: word_order=little reverses the whole
    // four-register sequence and byte_order=little swaps the bytes inside
    // each register, so the letter names would lie — semantic names instead.
    /// Byte-swapped i16, mirror of U16Swapped for signed values.
    I16Swapped,
    /// 32-bit unsigned, words swapped (CDAB): mbmap word_order=little.
    U32Cdab,
    /// 32-bit unsigned, bytes swapped per word (BADC): mbmap byte_order=little.
    U32Badc,
    /// 32-bit unsigned, fully reversed (DCBA): both orders little.
    U32Dcba,
    /// 32-bit signed, words swapped (CDAB).
    I32Cdab,
    /// 32-bit signed, bytes swapped per word (BADC).
    I32Badc,
    /// 32-bit signed, fully reversed (DCBA).
    I32Dcba,
    /// 64-bit unsigned, register sequence reversed (mbmap word_order=little).
    U64WordSwap,
    /// 64-bit unsigned, bytes swapped inside each register (byte_order=little).
    U64ByteSwap,
    /// 64-bit unsigned, both orders little (full little-endian).
    U64FullSwap,
    /// 64-bit signed, register sequence reversed.
    I64WordSwap,
    /// 64-bit signed, bytes swapped inside each register.
    I64ByteSwap,
    /// 64-bit signed, both orders little.
    I64FullSwap,
    /// 64-bit float, register sequence reversed.
    F64WordSwap,
    /// 64-bit float, bytes swapped inside each register.
    F64ByteSwap,
    /// 64-bit float, both orders little.
    F64FullSwap,
    /// Two ASCII chars per register, low byte first (mbmap string byte_order=little).
    Ascii16Swapped,
}

impl Fmt {
    /// Number of 16-bit registers consumed per displayed value.
    pub fn regs_per_value(self) -> usize {
        match self {
            Fmt::U64
            | Fmt::I64
            | Fmt::F64
            | Fmt::U64WordSwap
            | Fmt::U64ByteSwap
            | Fmt::U64FullSwap
            | Fmt::I64WordSwap
            | Fmt::I64ByteSwap
            | Fmt::I64FullSwap
            | Fmt::F64WordSwap
            | Fmt::F64ByteSwap
            | Fmt::F64FullSwap => 4,
            Fmt::U32
            | Fmt::I32
            | Fmt::Hex32
            | Fmt::U32Cdab
            | Fmt::U32Badc
            | Fmt::U32Dcba
            | Fmt::I32Cdab
            | Fmt::I32Badc
            | Fmt::I32Dcba => 2,
            Fmt::F32Abcd | Fmt::F32Cdab | Fmt::F32Badc | Fmt::F32Dcba => 2,
            _ => 1,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(
            self,
            Fmt::F32Abcd
                | Fmt::F32Cdab
                | Fmt::F32Badc
                | Fmt::F32Dcba
                | Fmt::F64
                | Fmt::F64WordSwap
                | Fmt::F64ByteSwap
                | Fmt::F64FullSwap
        )
    }
}

fn swap16(x: u16) -> u32 {
    (((x & 0xFF) << 8) | (x >> 8)) as u32
}

fn word_order(a: u16, b: u16, fmt: Fmt) -> u32 {
    match fmt {
        Fmt::F32Cdab | Fmt::U32Cdab | Fmt::I32Cdab => ((b as u32) << 16) | a as u32,
        Fmt::F32Badc | Fmt::U32Badc | Fmt::I32Badc => (swap16(a) << 16) | swap16(b),
        Fmt::F32Dcba | Fmt::U32Dcba | Fmt::I32Dcba => (swap16(b) << 16) | swap16(a),
        _ => ((a as u32) << 16) | b as u32,
    }
}

/// Assemble four registers into a 64-bit ABCD value after the mbmap byte/word
/// order permutations (mbmap spec §6): byte_order=little swaps the bytes of
/// each register, word_order=little reverses the whole register sequence.
/// Both permutations are involutions, so encoding is the same rearrangement.
fn bits64_of(regs: [u16; 4], word_swap: bool, byte_swap: bool) -> u64 {
    let mut w = regs;
    if byte_swap {
        for x in &mut w {
            *x = swap16(*x) as u16;
        }
    }
    if word_swap {
        w.reverse();
    }
    ((w[0] as u64) << 48) | ((w[1] as u64) << 32) | ((w[2] as u64) << 16) | (w[3] as u64)
}

/// True when the fmt reverses the register sequence (mbmap word_order=little).
fn word_swapped(fmt: Fmt) -> bool {
    matches!(
        fmt,
        Fmt::U64WordSwap
            | Fmt::I64WordSwap
            | Fmt::F64WordSwap
            | Fmt::U64FullSwap
            | Fmt::I64FullSwap
            | Fmt::F64FullSwap
    )
}

/// True when the fmt swaps the bytes inside each register (byte_order=little).
fn byte_swapped(fmt: Fmt) -> bool {
    matches!(
        fmt,
        Fmt::U64ByteSwap
            | Fmt::I64ByteSwap
            | Fmt::F64ByteSwap
            | Fmt::U64FullSwap
            | Fmt::I64FullSwap
            | Fmt::F64FullSwap
    )
}

/// Interpret assembled 64-bit bits according to the 64-bit fmt family.
fn value64(bits: u64, fmt: Fmt) -> f64 {
    match fmt {
        Fmt::F64 | Fmt::F64WordSwap | Fmt::F64ByteSwap | Fmt::F64FullSwap => f64::from_bits(bits),
        Fmt::I64 | Fmt::I64WordSwap | Fmt::I64ByteSwap | Fmt::I64FullSwap => bits as i64 as f64,
        _ => bits as f64,
    }
}

/// Decode raw registers into numeric values according to `fmt`.
pub fn decode(regs: &[u16], fmt: Fmt) -> Vec<f64> {
    match fmt {
        Fmt::U16 | Fmt::Hex | Fmt::Bin | Fmt::Ascii16 | Fmt::Ascii16Swapped => {
            regs.iter().map(|r| *r as f64).collect()
        }
        Fmt::I16 => regs.iter().map(|r| *r as i16 as f64).collect(),
        Fmt::U16Swapped => regs.iter().map(|r| swap16(*r) as f64).collect(),
        Fmt::I16Swapped => regs.iter().map(|r| swap16(*r) as u16 as i16 as f64).collect(),
        Fmt::F32Abcd | Fmt::F32Cdab | Fmt::F32Badc | Fmt::F32Dcba => regs
            .chunks_exact(2)
            .map(|c| f32::from_bits(word_order(c[0], c[1], fmt)) as f64)
            .collect(),
        Fmt::U32 | Fmt::Hex32 => regs
            .chunks_exact(2)
            .map(|c| word_order(c[0], c[1], Fmt::F32Abcd) as f64)
            .collect(),
        Fmt::I32 => regs
            .chunks_exact(2)
            .map(|c| word_order(c[0], c[1], Fmt::F32Abcd) as i32 as f64)
            .collect(),
        Fmt::U32Cdab | Fmt::U32Badc | Fmt::U32Dcba => regs
            .chunks_exact(2)
            .map(|c| word_order(c[0], c[1], fmt) as f64)
            .collect(),
        Fmt::I32Cdab | Fmt::I32Badc | Fmt::I32Dcba => regs
            .chunks_exact(2)
            .map(|c| word_order(c[0], c[1], fmt) as u32 as i32 as f64)
            .collect(),
        Fmt::U64 | Fmt::I64 | Fmt::F64 => regs
            .chunks_exact(4)
            .map(|c| value64(bits64_of([c[0], c[1], c[2], c[3]], false, false), fmt))
            .collect(),
        Fmt::U64WordSwap
        | Fmt::U64ByteSwap
        | Fmt::U64FullSwap
        | Fmt::I64WordSwap
        | Fmt::I64ByteSwap
        | Fmt::I64FullSwap
        | Fmt::F64WordSwap
        | Fmt::F64ByteSwap
        | Fmt::F64FullSwap => regs
            .chunks_exact(4)
            .map(|c| {
                value64(
                    bits64_of([c[0], c[1], c[2], c[3]], word_swapped(fmt), byte_swapped(fmt)),
                    fmt,
                )
            })
            .collect(),
    }
}

/// Точное целое raw-значение строки (без масштаба) — для сравнения с ключами
/// enum/sentinel/reference (mbmap §4.1/§4.2/§4.6). Плавающие форматы и строки
/// не сравниваются: None.
pub fn raw_int(regs: &[u16], fmt: Fmt) -> Option<i128> {
    let c = |i: usize| regs.get(i).copied().unwrap_or(0);
    Some(match fmt {
        Fmt::U16 | Fmt::Hex | Fmt::Bin => c(0) as i128,
        Fmt::I16 => c(0) as i16 as i128,
        Fmt::U16Swapped => swap16(c(0)) as i128,
        Fmt::I16Swapped => swap16(c(0)) as u16 as i16 as i128,
        Fmt::U32 | Fmt::Hex32 => word_order(c(0), c(1), Fmt::F32Abcd) as i128,
        Fmt::I32 => word_order(c(0), c(1), Fmt::F32Abcd) as u32 as i32 as i128,
        Fmt::U32Cdab | Fmt::U32Badc | Fmt::U32Dcba => word_order(c(0), c(1), fmt) as i128,
        Fmt::I32Cdab | Fmt::I32Badc | Fmt::I32Dcba => {
            word_order(c(0), c(1), fmt) as u32 as i32 as i128
        }
        Fmt::U64 => bits64_of([c(0), c(1), c(2), c(3)], false, false) as i128,
        Fmt::I64 => bits64_of([c(0), c(1), c(2), c(3)], false, false) as i64 as i128,
        Fmt::U64WordSwap => bits64_of([c(0), c(1), c(2), c(3)], true, false) as i128,
        Fmt::U64ByteSwap => bits64_of([c(0), c(1), c(2), c(3)], false, true) as i128,
        Fmt::U64FullSwap => bits64_of([c(0), c(1), c(2), c(3)], true, true) as i128,
        Fmt::I64WordSwap => bits64_of([c(0), c(1), c(2), c(3)], true, false) as i64 as i128,
        Fmt::I64ByteSwap => bits64_of([c(0), c(1), c(2), c(3)], false, true) as i64 as i128,
        Fmt::I64FullSwap => bits64_of([c(0), c(1), c(2), c(3)], true, true) as i64 as i128,
        // float32/float64 и ascii-строки: подписи не сравниваются
        _ => return None,
    })
}

/// Human-readable display string with scaling applied (`mult/div + offset`).
pub fn display(raw: u16, value: f64, fmt: Fmt, mult: f64, div: f64, offset: f64) -> String {
    let d = if div == 0.0 { 1.0 } else { div };
    let scaled = value * mult / d + offset;
    match fmt {
        Fmt::Hex => format!("0x{raw:04X}"),
        Fmt::Hex32 => format!("0x{:08X}", scaled as i64 as u32),
        Fmt::Bin => format!("{raw:016b}"),
        Fmt::Ascii16 => {
            let hi = (raw >> 8) as u8 as char;
            let lo = (raw & 0xFF) as u8 as char;
            format!("{hi}{lo}")
        }
        Fmt::Ascii16Swapped => {
            let hi = (raw >> 8) as u8 as char;
            let lo = (raw & 0xFF) as u8 as char;
            format!("{lo}{hi}")
        }
        Fmt::U16 | Fmt::I16 | Fmt::U16Swapped | Fmt::I16Swapped => {
            if scaled.fract() == 0.0 {
                format!("{}", scaled as i64)
            } else {
                format!("{scaled:.2}")
            }
        }
        Fmt::F32Abcd | Fmt::F32Cdab | Fmt::F32Badc | Fmt::F32Dcba => format!("{scaled:.3}"),
        Fmt::F64 | Fmt::F64WordSwap | Fmt::F64ByteSwap | Fmt::F64FullSwap => {
            format!("{scaled:.5}")
        }
        Fmt::U32
        | Fmt::I32
        | Fmt::I64
        | Fmt::U32Cdab
        | Fmt::U32Badc
        | Fmt::U32Dcba
        | Fmt::I32Cdab
        | Fmt::I32Badc
        | Fmt::I32Dcba
        | Fmt::I64WordSwap
        | Fmt::I64ByteSwap
        | Fmt::I64FullSwap => format!("{}", scaled as i64),
        Fmt::U64 | Fmt::U64WordSwap | Fmt::U64ByteSwap | Fmt::U64FullSwap => {
            format!("{}", scaled as u64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int16_sign() {
        assert_eq!(decode(&[0xFFFE], Fmt::I16), vec![-2.0]);
        assert_eq!(decode(&[0xFFFE], Fmt::U16), vec![65534.0]);
    }

    #[test]
    fn float_word_orders() {
        // 1.0f32 == 0x3F800000 -> words ABCD = [0x3F80, 0x0000]
        assert_eq!(decode(&[0x3F80, 0x0000], Fmt::F32Abcd), vec![1.0]);
        // CDAB (word swap): [0x0000, 0x3F80]
        assert_eq!(decode(&[0x0000, 0x3F80], Fmt::F32Cdab), vec![1.0]);
        // BADC: bytes swapped per word: 3F80 -> 803F, so [0x803F,0x0000]
        assert_eq!(decode(&[0x803F, 0x0000], Fmt::F32Badc), vec![1.0]);
        // DCBA: [0x0000, 0x803F] -> swap(b)=803F -> 803F0000? build: swap16(b)<<16 | swap16(a)
    }

    #[test]
    fn u32_and_scaling() {
        // 0x0001_0000 = 65536
        assert_eq!(decode(&[0x0001, 0x0000], Fmt::U32), vec![65536.0]);
        assert_eq!(display(0x0064, 100.0, Fmt::U16, 1.0, 10.0, 0.0), "10");
        assert_eq!(display(0x000A, 10.0, Fmt::Hex, 1.0, 1.0, 0.0), "0x000A");
    }

    #[test]
    fn regs_per_value() {
        assert_eq!(Fmt::U16.regs_per_value(), 1);
        assert_eq!(Fmt::I32.regs_per_value(), 2);
        assert_eq!(Fmt::U64.regs_per_value(), 4);
        assert_eq!(Fmt::Hex32.regs_per_value(), 2);
    }

    #[test]
    fn mbrs_style_formats() {
        // hex32: 0xDEADBEEF over words ABCD
        assert_eq!(
            decode(&[0xDEAD, 0xBEEF], Fmt::Hex32),
            vec![0xDEADBEEFu32 as f64]
        );
        assert_eq!(
            display(0xDEAD, 0xDEADBEEFu32 as f64, Fmt::Hex32, 1.0, 1.0, 0.0),
            "0xDEADBEEF"
        );
        // ascii16: 0x4142 -> "AB"
        assert_eq!(
            display(0x4142, 0x4142 as f64, Fmt::Ascii16, 1.0, 1.0, 0.0),
            "AB"
        );
        // u16 swapped: 0x1234 -> 0x3412
        assert_eq!(decode(&[0x1234], Fmt::U16Swapped), vec![0x3412 as f64]);
        // u64: 0x0000000100000002 -> words [0x0000, 0x0001, 0x0000, 0x0002]
        assert_eq!(
            decode(&[0, 0x0001, 0, 0x0002], Fmt::U64),
            vec![0x0000000100000002u64 as f64]
        );
        // i64: -1 = 0xFFFFFFFFFFFFFFFF
        assert_eq!(decode(&[0xFFFF; 4], Fmt::I64), vec![-1.0]);
        // f64: 1.0 = 0x3FF0000000000000 -> words 0x3FF0,0,0,0
        assert_eq!(decode(&[0x3FF0, 0, 0, 0], Fmt::F64), vec![1.0]);
        assert_eq!(display(0x3FF0, 1.0, Fmt::F64, 1.0, 1.0, 0.0), "1.00000");
    }

    #[test]
    fn swapped_i16_and_ascii() {
        // i16 swapped: swap16(0xFFFE) = 0xFEFF = 65279 -> -257 signed
        assert_eq!(decode(&[0xFFFE], Fmt::I16Swapped), vec![-257.0]);
        assert_eq!(decode(&[0x3412], Fmt::I16Swapped), vec![0x1234i16 as f64]);
        // ascii16 swapped: low byte first -> "BA"
        assert_eq!(
            display(0x4142, 0x4142 as f64, Fmt::Ascii16Swapped, 1.0, 1.0, 0.0),
            "BA"
        );
    }

    #[test]
    fn u32_i32_orders_match_spec() {
        // mbmap spec §6 wire table for 0x0A0B0C0D
        assert_eq!(decode(&[0x0A0B, 0x0C0D], Fmt::U32Cdab), vec![0x0C0D0A0Bu32 as f64]);
        assert_eq!(decode(&[0x0B0A, 0x0D0C], Fmt::U32Badc), vec![0x0A0B0C0Du32 as f64]);
        assert_eq!(decode(&[0x0D0C, 0x0B0A], Fmt::U32Dcba), vec![0x0A0B0C0Du32 as f64]);
        assert_eq!(decode(&[0xFFFF, 0xFFFF], Fmt::I32Cdab), vec![-1.0]);
        assert_eq!(decode(&[0x0A0B, 0x0C0D], Fmt::I32Badc), vec![0x0B0A0D0Cu32 as i32 as f64]);
    }

    #[test]
    fn u64_i64_f64_orders() {
        // word swap reverses the four registers as a whole (spec §6)
        assert_eq!(
            decode(&[0x0001, 0x0203, 0x0405, 0x0607], Fmt::U64WordSwap),
            vec![0x0607040502030001u64 as f64]
        );
        // byte swap flips bytes inside each register
        assert_eq!(decode(&[0, 0, 0, 0xFF00], Fmt::U64ByteSwap), vec![255.0]);
        // full swap (both little): 1.0 arrives as [0xF03F swapped low words...]
        assert_eq!(decode(&[0, 0, 0, 0xF03F], Fmt::F64FullSwap), vec![1.0]);
        assert_eq!(decode(&[0xFFFF; 4], Fmt::I64FullSwap), vec![-1.0]);
        assert_eq!(Fmt::F64WordSwap.regs_per_value(), 4);
        assert!(Fmt::F64FullSwap.is_float());
        assert!(!Fmt::U64ByteSwap.is_float());
    }
}
