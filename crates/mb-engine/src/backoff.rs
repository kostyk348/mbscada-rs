//! Экспоненциальный backoff с джиттером для переоткрытия соединений.
//!
//! Зачем: `conn_loop` при обрыве спал фиксированные 200/800 мс. На мёртвом
//! устройстве это ~1 попытка в секунду навсегда, а при массовом восстановлении
//! сети десятки соединений бьют одновременно. Экспонента с потолком разгружает
//! устройство, джиттер разводит одновременные попытки во времени.
//!
//! Модуль чистый: без rand-зависимости (джиттер из счётчика-ГПСЧ),
//! детерминирован для тестов через `new_seeded`.

use std::time::Duration;

/// Множитель шага и потолок по умолчанию.
pub const DEFAULT_BASE_MS: u64 = 200;
pub const DEFAULT_MAX_MS: u64 = 5_000;

#[derive(Debug, Clone)]
pub struct Backoff {
    base_ms: u64,
    max_ms: u64,
    attempt: u32,
    seed: u64,
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new(DEFAULT_BASE_MS, DEFAULT_MAX_MS)
    }
}

impl Backoff {
    pub fn new(base_ms: u64, max_ms: u64) -> Self {
        Self::new_seeded(base_ms, max_ms, 0x9E37_79B9_7F4A_7C15)
    }

    /// Детерминированный seed — для юнит-тестов.
    pub fn new_seeded(base_ms: u64, max_ms: u64, seed: u64) -> Self {
        Self {
            base_ms: base_ms.max(1),
            max_ms: max_ms.max(base_ms.max(1)),
            attempt: 0,
            seed,
        }
    }

    /// Успех — начинаем отсчёт заново.
    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Следующая пауза: base·2^n с потолком max и джиттером ±20 %.
    pub fn next_delay(&mut self) -> Duration {
        let exp = self.attempt.min(16);
        let raw = self
            .base_ms
            .saturating_mul(1u64 << exp)
            .min(self.max_ms);
        self.attempt = self.attempt.saturating_add(1);
        // xorshift64* — без зависимостей, качество достаточное для разброса.
        self.seed ^= self.seed >> 12;
        self.seed ^= self.seed << 25;
        self.seed ^= self.seed >> 27;
        let r = self.seed.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let pct = (r % 41) as i64 - 20; // -20..=+20
        let jittered = (raw as i64 + raw as i64 * pct / 100).max(1) as u64;
        Duration::from_millis(jittered.min(self.max_ms).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_exponentially_then_caps() {
        let mut b = Backoff::new_seeded(100, 800, 42);
        let d: Vec<u64> = (0..6).map(|_| b.next_delay().as_millis() as u64).collect();
        // 100, 200, 400, 800, 800, 800 — с джиттером ±20 %, значит в диапазонах
        assert!((80..=120).contains(&d[0]), "{d:?}");
        assert!((160..=240).contains(&d[1]), "{d:?}");
        assert!((320..=480).contains(&d[2]), "{d:?}");
        for v in &d[3..] {
            assert!(*v <= 800, "потолок нарушен: {d:?}");
            assert!(*v >= 640, "недобор из-за джиттера: {d:?}");
        }
    }

    #[test]
    fn reset_returns_to_base() {
        let mut b = Backoff::new_seeded(100, 5000, 7);
        for _ in 0..5 {
            b.next_delay();
        }
        assert!(b.attempt() >= 5);
        b.reset();
        let d = b.next_delay().as_millis() as u64;
        assert!((80..=120).contains(&d), "после reset: {d}");
    }

    #[test]
    fn jitter_stays_within_ceiling() {
        let mut b = Backoff::new_seeded(1000, 1200, 1);
        for _ in 0..50 {
            let d = b.next_delay().as_millis() as u64;
            assert!(d >= 1 && d <= 1200, "выход за потолок: {d}");
        }
    }
}
