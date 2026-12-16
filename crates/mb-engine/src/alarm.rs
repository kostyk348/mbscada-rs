//! Гистерезис и выдержка времени для аварий по уставкам.
//!
//! Зачем: `AlarmSpec::check` — чистый порог. На реальном сигнале (шум АЦП,
//! пульсации давления) значение дребезжит вокруг уставки, и без мёртвой зоны
//! авария флапает каждые несколько секунд, забивая журнал и OPC-подписки.
//!
//! Две независимые защиты:
//! - **гистерезис**: срабатывание по `level`, отпускание — только когда
//!   значение вернулось дальше порога на `hysteresis` (мёртвая зона);
//! - **выдержка** (`dwell_ms`): новый уровень должен удержаться всё время
//!   выдержки; короткий выброс не становится аварией.
//!
//! Модуль чистый (без состояния движка и без зависимостей) — легко тестируется.

use crate::model::AlarmSpec;

/// Ранг уровня: используется только для приоритета при срабатывании
/// (hihi важнее hi). 0 — норма.
pub fn level_rank(level: &str) -> u8 {
    match level {
        "hihi" => 4,
        "lolo" => 3,
        "hi" => 2,
        "lo" => 1,
        _ => 0,
    }
}

impl AlarmSpec {
    /// Проверка с гистерезисом. `current` — текущий подтверждённый уровень
    /// (`"ok"|"hi"|"hihi"|"lo"|"lolo"`). Возвращает (нечёткий уровень, сообщение).
    ///
    /// Логика отпускания: остаёмся в текущем уровне, пока значение не ушло
    /// от его порога дальше мёртвой зоны. Срабатывание на более высокий
    /// приоритет — сразу (без задержки; выдержку даёт `AlarmGate`).
    pub fn check_hysteretic(&self, v: f64, current: &str, hysteresis: f64) -> (String, String) {
        let h = hysteresis.max(0.0);
        // Сначала — новые (более приоритетные) срабатывания по «жёстким» порогам.
        if let Some(t) = self.hihi {
            if v >= t {
                return ("hihi".into(), self.message_for("hihi"));
            }
        }
        if let Some(t) = self.lolo {
            if v <= t {
                return ("lolo".into(), self.message_for("lolo"));
            }
        }
        if let Some(t) = self.hi {
            // Держим текущий hi/hihi, пока не опустились ниже hi - h
            if v >= t || (current == "hi" && v > t - h) {
                return ("hi".into(), self.message_for("hi"));
            }
        }
        if let Some(t) = self.lo {
            if v <= t || (current == "lo" && v < t + h) {
                return ("lo".into(), self.message_for("lo"));
            }
        }
        ("ok".into(), String::new())
    }

    /// Все сработавшие сейчас пороги строки (а не только самый важный):
    /// при значении выше hihi активны и hihi, и hi. Гистерезис учитывается
    /// по подтверждённому уровню (`confirmed`), как в `check_hysteretic`.
    pub fn active_levels(&self, v: f64, confirmed: &str, hysteresis: f64) -> Vec<crate::model::AlarmHit> {
        let h = hysteresis.max(0.0);
        let mut out: Vec<crate::model::AlarmHit> = Vec::new();
        if let Some(t) = self.hihi {
            if v >= t || (confirmed == "hihi" && v > t - h) {
                out.push(crate::model::AlarmHit { level: "hihi".into(), msg: self.message_for("hihi") });
            }
        }
        if let Some(t) = self.hi {
            if v >= t || matches!(confirmed, "hi" | "hihi") && v > t - h {
                out.push(crate::model::AlarmHit { level: "hi".into(), msg: self.message_for("hi") });
            }
        }
        if let Some(t) = self.lolo {
            if v <= t || (confirmed == "lolo" && v < t + h) {
                out.push(crate::model::AlarmHit { level: "lolo".into(), msg: self.message_for("lolo") });
            }
        }
        if let Some(t) = self.lo {
            if v <= t || matches!(confirmed, "lo" | "lolo") && v < t + h {
                out.push(crate::model::AlarmHit { level: "lo".into(), msg: self.message_for("lo") });
            }
        }
        out
    }

    pub fn message_for(&self, level: &str) -> String {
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

/// Состояние выдержки для одного сигнала (poll+offset).
#[derive(Debug, Clone, Default)]
pub struct AlarmGate {
    /// Подтверждённый уровень.
    level: String,
    /// Кандидат на смену уровня и время его появления (мс, монотонное).
    pending: Option<(String, u64)>,
}

impl AlarmGate {
    pub fn new() -> Self {
        Self { level: "ok".into(), pending: None }
    }

    pub fn level(&self) -> &str {
        &self.level
    }

    /// Подать «сырой» уровень (результат `check_hysteretic`) с временем `now_ms`.
    /// Возвращает подтверждённый уровень после применения выдержки.
    pub fn step(&mut self, raw: &str, now_ms: u64, dwell_ms: u64) -> &str {
        if raw == self.level {
            self.pending = None;
            return &self.level;
        }
        // Критические уровни (hihi/lolo) — без выдержки: пропустить защитную
        // аварию нельзя. Обычные hi/lo проходят выдержку, чтобы выброс не тревожил.
        if self.level == "ok" && level_rank(raw) >= 3 {
            self.level = raw.to_string();
            self.pending = None;
            return &self.level;
        }
        match &self.pending {
            Some((cand, since)) if cand == raw => {
                if now_ms.saturating_sub(*since) >= dwell_ms {
                    self.level = raw.to_string();
                    self.pending = None;
                }
            }
            _ => {
                self.pending = Some((raw.to_string(), now_ms));
                // При нулевой выдержке применяем сразу.
                if dwell_ms == 0 {
                    self.level = raw.to_string();
                    self.pending = None;
                }
            }
        }
        &self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(hi: f64, hihi: Option<f64>) -> AlarmSpec {
        AlarmSpec {
            hi: Some(hi),
            hihi,
            lo: None,
            lolo: None,
            msg_hi: String::new(),
            msg_hihi: String::new(),
            msg_lo: String::new(),
            msg_lolo: String::new(),
            hysteresis: 0.0,
            dwell_ms: 0,
        }
    }

    #[test]
    fn hysteresis_prevents_flapping() {
        let s = spec(100.0, None);
        // Шум вокруг уставки: 101 → 99.5 → 100.4 …
        let mut cur = "ok".to_string();
        let mut changes = 0;
        for v in [101.0, 100.4, 99.6, 100.2, 99.9, 100.5, 99.4, 100.1] {
            let (lvl, _) = s.check_hysteretic(v, &cur, 1.0);
            if lvl != cur {
                changes += 1;
                cur = lvl;
            }
        }
        // Без гистерезиса было бы 8 переключений; с мёртвой зоной 1.0 — одно (вход в hi).
        assert_eq!(changes, 1, "флап не подавлен: {}", changes);
        assert_eq!(cur, "hi");
    }

    #[test]
    fn hysteresis_releases_below_deadband() {
        let s = spec(100.0, None);
        let (lvl, _) = s.check_hysteretic(98.5, "hi", 1.0);
        assert_eq!(lvl, "ok", "должно отпустить ниже 100-1.0");
        let (lvl2, _) = s.check_hysteretic(99.2, "hi", 1.0);
        assert_eq!(lvl2, "hi", "внутри мёртвой зоны остаёмся в аварии");
    }

    #[test]
    fn hihi_beats_hi() {
        let s = spec(100.0, Some(120.0));
        let (lvl, _) = s.check_hysteretic(125.0, "hi", 0.0);
        assert_eq!(lvl, "hihi");
    }

    #[test]
    fn dwell_blocks_short_spike() {
        let mut g = AlarmGate::new();
        let s = spec(100.0, None);
        // Один выброс на 150 мс при выдержке 1000 мс — авария не подтверждается.
        let (raw, _) = s.check_hysteretic(120.0, g.level(), 0.0);
        assert_eq!(g.step(&raw, 0, 1000), "ok");
        let (raw2, _) = s.check_hysteretic(90.0, g.level(), 0.0);
        assert_eq!(g.step(&raw2, 150, 1000), "ok");
        // Устойчивое превышение — подтверждается после выдержки.
        let (raw3, _) = s.check_hysteretic(120.0, g.level(), 0.0);
        assert_eq!(g.step(&raw3, 200, 1000), "ok");
        let (raw4, _) = s.check_hysteretic(120.0, g.level(), 0.0);
        assert_eq!(g.step(&raw4, 1300, 1000), "hi");
    }

    #[test]
    fn critical_goes_through_without_dwell() {
        let mut g = AlarmGate::new();
        let s = spec(100.0, Some(120.0));
        let (raw, _) = s.check_hysteretic(130.0, g.level(), 0.0);
        assert_eq!(g.step(&raw, 0, 5000), "hihi", "hihi нельзя задерживать");
    }

    #[test]
    fn active_levels_reports_all_violated_thresholds() {
        use crate::model::AlarmSpec;
        let spec = AlarmSpec {
            hi: Some(80.0), hihi: Some(90.0), lo: Some(20.0), lolo: Some(10.0),
            hysteresis: 2.0, ..Default::default()
        };
        // выше hihi → активны и hihi, и hi
        let hits = spec.active_levels(95.0, "hihi", spec.hysteresis);
        let ls: Vec<&str> = hits.iter().map(|h| h.level.as_str()).collect();
        assert_eq!(ls, vec!["hihi", "hi"]);
        // гистерезис hihi: подтверждён hihi, значение 89 (90-2 < 89 < 90) — hihi ещё держится
        let hits = spec.active_levels(89.0, "hihi", spec.hysteresis);
        let ls: Vec<&str> = hits.iter().map(|h| h.level.as_str()).collect();
        assert_eq!(ls, vec!["hihi", "hi"]);
        // в зоне hi → только hi
        let hits = spec.active_levels(85.0, "hi", spec.hysteresis);
        let ls: Vec<&str> = hits.iter().map(|h| h.level.as_str()).collect();
        assert_eq!(ls, vec!["hi"]);
        // норма → пусто
        assert!(spec.active_levels(50.0, "ok", spec.hysteresis).is_empty());
        // ниже lolo → lolo и lo
        let hits = spec.active_levels(5.0, "lolo", spec.hysteresis);
        let ls: Vec<&str> = hits.iter().map(|h| h.level.as_str()).collect();
        assert_eq!(ls, vec!["lolo", "lo"]);
    }
}
