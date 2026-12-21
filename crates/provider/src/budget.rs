//! The spend budget (ADR-0017): a monthly hard cap, warnings at 50% and 80%, and a soft daily limit of 20% of the cap.
//!
//! Money is kept in millionths of a dollar (whole numbers), so adding up thousands of tiny costs never drifts.
//! The budget never reads a clock: the host passes the time in, which keeps it testable and keeps "what day is it"
//! in one place.
//!
//! At 100% of the month, or the daily limit, the answer is `Blocked` and she goes back to her own words. The month and
//! day roll over by themselves when a time in a new month or day is passed in.

use crate::calendar::{day_key, month_key};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

const MICRO: f64 = 1_000_000.0;

/// How much she may spend. The defaults are the ADR's: $5.00 a month, 20% of that per day.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetConfig {
    pub monthly_cap_usd: f64,
    /// The daily limit as a share of the monthly cap, 0 to 1.
    pub daily_fraction: f64,
}

impl Default for BudgetConfig {
    fn default() -> Self {
        Self {
            monthly_cap_usd: 5.0,
            daily_fraction: 0.2,
        }
    }
}

impl BudgetConfig {
    fn cap_micro(&self) -> u64 {
        (self.monthly_cap_usd.max(0.0) * MICRO).round() as u64
    }

    fn daily_micro(&self) -> u64 {
        (self.cap_micro() as f64 * self.daily_fraction.clamp(0.0, 1.0)).round() as u64
    }
}

/// Why she may not use the AI right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    MonthlyCap,
    DailyLimit,
}

/// A threshold the month's spending just crossed. Shown once each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warning {
    Half,
    EightyPercent,
    Cap,
}

/// What the budget meter shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub spent_usd: f64,
    pub cap_usd: f64,
    pub today_usd: f64,
    pub daily_limit_usd: f64,
    /// 0 to 100 (can exceed 100 by a little when the last answer overshot the cap).
    pub percent: f64,
    /// "ok", "warn" (50%+), "high" (80%+), "stopped" (cap reached) or "paused" (daily limit reached).
    pub level: &'static str,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    #[serde(skip)]
    config: BudgetConfig,
    month: String,
    month_micro: u64,
    day: String,
    day_micro: u64,
    /// The highest warning already shown this month: 0, 1 (50%), 2 (80%) or 3 (cap).
    warned: u8,
}

impl Budget {
    pub fn new(config: BudgetConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn config(&self) -> BudgetConfig {
        self.config
    }

    /// Starts a new month or day when `now` has moved into one.
    fn roll(&mut self, now_unix_ms: u64) {
        let month = month_key(now_unix_ms);
        if month != self.month {
            self.month = month;
            self.month_micro = 0;
            self.warned = 0;
        }
        let day = day_key(now_unix_ms);
        if day != self.day {
            self.day = day;
            self.day_micro = 0;
        }
    }

    /// May she ask the AI something now?
    pub fn check(&mut self, now_unix_ms: u64) -> Result<(), Blocked> {
        self.roll(now_unix_ms);
        if self.month_micro >= self.config.cap_micro() {
            Err(Blocked::MonthlyCap)
        } else if self.day_micro >= self.config.daily_micro() {
            Err(Blocked::DailyLimit)
        } else {
            Ok(())
        }
    }

    /// Adds what an answer cost. Returns a warning the first time a threshold is crossed in a month.
    pub fn record(&mut self, now_unix_ms: u64, cost_micro_usd: u64) -> Option<Warning> {
        self.roll(now_unix_ms);
        self.month_micro = self.month_micro.saturating_add(cost_micro_usd);
        self.day_micro = self.day_micro.saturating_add(cost_micro_usd);
        let cap = self.config.cap_micro().max(1);
        let level = if self.month_micro >= cap {
            3
        } else if self.month_micro.saturating_mul(10) >= cap.saturating_mul(8) {
            2
        } else if self.month_micro.saturating_mul(2) >= cap {
            1
        } else {
            0
        };
        if level > self.warned {
            self.warned = level;
            return Some(match level {
                1 => Warning::Half,
                2 => Warning::EightyPercent,
                _ => Warning::Cap,
            });
        }
        None
    }

    pub fn status(&mut self, now_unix_ms: u64) -> Status {
        self.roll(now_unix_ms);
        let cap = self.config.cap_micro();
        let percent = if cap == 0 {
            100.0
        } else {
            self.month_micro as f64 * 100.0 / cap as f64
        };
        let level = match self.check(now_unix_ms) {
            Err(Blocked::MonthlyCap) => "stopped",
            Err(Blocked::DailyLimit) => "paused",
            Ok(()) if percent >= 80.0 => "high",
            Ok(()) if percent >= 50.0 => "warn",
            Ok(()) => "ok",
        };
        Status {
            spent_usd: self.month_micro as f64 / MICRO,
            cap_usd: cap as f64 / MICRO,
            today_usd: self.day_micro as f64 / MICRO,
            daily_limit_usd: self.config.daily_micro() as f64 / MICRO,
            percent,
            level,
        }
    }

    // ---- saving --------------------------------------------------------------------------------

    /// Reads the saved ledger. A missing file is a new, empty ledger; a damaged one is moved aside (to `.bad`,
    /// never deleted) and replaced by an empty ledger, because losing the count is better than refusing to start.
    pub fn load(path: &Path, config: BudgetConfig) -> Self {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => return Self::new(config),
        };
        match serde_json::from_str::<Budget>(&text) {
            Ok(mut budget) => {
                budget.config = config;
                budget
            }
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("json.bad"));
                Self::new(config)
            }
        }
    }

    /// Writes next to the file first and renames, so a crash cannot leave half a ledger.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string(self).map_err(io::Error::other)?)?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-20 00:00 UTC, and a time on the next day and in the next month.
    const DAY1: u64 = 1_797_724_800_000;
    const DAY2: u64 = DAY1 + 86_400_000;
    const NEXT_MONTH: u64 = DAY1 + 13 * 86_400_000; // 2027-01-02

    fn budget() -> Budget {
        Budget::new(BudgetConfig::default()) // $5 a month, $1 a day
    }

    fn usd(x: f64) -> u64 {
        (x * 1_000_000.0) as u64
    }

    #[test]
    fn a_new_budget_allows_and_shows_nothing_spent() {
        let mut b = budget();
        assert!(b.check(DAY1).is_ok());
        let s = b.status(DAY1);
        assert_eq!((s.spent_usd, s.cap_usd, s.level), (0.0, 5.0, "ok"));
        assert_eq!(s.daily_limit_usd, 1.0);
    }

    #[test]
    fn the_daily_limit_pauses_her_until_tomorrow() {
        let mut b = budget();
        b.record(DAY1, usd(1.0));
        assert_eq!(b.check(DAY1 + 1000), Err(Blocked::DailyLimit));
        assert_eq!(b.status(DAY1).level, "paused");
        assert!(b.check(DAY2).is_ok(), "a new day starts fresh");
        // The month still remembers.
        assert_eq!(b.status(DAY2).spent_usd, 1.0);
    }

    #[test]
    fn warnings_come_once_each_at_50_80_and_100_percent() {
        let mut b = budget();
        assert_eq!(b.record(DAY1, usd(2.4)), None);
        assert_eq!(b.record(DAY1, usd(0.1)), Some(Warning::Half));
        assert_eq!(b.record(DAY1, usd(0.1)), None, "not again");
        // Spread over days so the daily limit does not matter here.
        assert_eq!(b.record(DAY2, usd(1.4)), Some(Warning::EightyPercent));
        assert_eq!(b.record(DAY2, usd(0.1)), None);
        assert_eq!(b.record(DAY2, usd(1.0)), Some(Warning::Cap));
        assert_eq!(b.check(DAY2), Err(Blocked::MonthlyCap));
        assert_eq!(b.status(DAY2).level, "stopped");
        assert!(b.status(DAY2).percent >= 100.0);
    }

    #[test]
    fn a_new_month_starts_a_new_count_and_new_warnings() {
        let mut b = budget();
        b.record(DAY1, usd(5.0));
        assert_eq!(b.check(DAY1), Err(Blocked::MonthlyCap));
        assert!(b.check(NEXT_MONTH).is_ok());
        assert_eq!(b.status(NEXT_MONTH).spent_usd, 0.0);
        assert_eq!(b.record(NEXT_MONTH, usd(0.9)), None);
        assert_eq!(
            b.record(NEXT_MONTH, usd(0.9)),
            None,
            "daily limit is not a warning"
        );
        assert_eq!(b.record(NEXT_MONTH, usd(1.0)), Some(Warning::Half));
    }

    #[test]
    fn a_zero_cap_means_no_ai_at_all() {
        let mut b = Budget::new(BudgetConfig {
            monthly_cap_usd: 0.0,
            daily_fraction: 0.2,
        });
        assert_eq!(b.check(DAY1), Err(Blocked::MonthlyCap));
        assert_eq!(b.status(DAY1).level, "stopped");
    }

    #[test]
    fn it_survives_a_save_and_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("companion-budget-{}", std::process::id()));
        let path = dir.join("budget.json");
        let mut b = budget();
        b.record(DAY1, usd(1.25));
        b.save(&path).unwrap();
        let mut back = Budget::load(&path, BudgetConfig::default());
        assert_eq!(back.status(DAY1).spent_usd, 1.25);
        // Damage it: the next load starts empty and keeps the broken file aside.
        fs::write(&path, "not json").unwrap();
        let mut fresh = Budget::load(&path, BudgetConfig::default());
        assert_eq!(fresh.status(DAY1).spent_usd, 0.0);
        assert!(path.with_extension("json.bad").exists());
        // No file at all is just a new ledger.
        let mut none = Budget::load(&dir.join("missing.json"), BudgetConfig::default());
        assert_eq!(none.status(DAY1).spent_usd, 0.0);
        let _ = fs::remove_dir_all(&dir);
    }
}
