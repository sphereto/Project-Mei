//! Simulation profile: the data that defines a character's needs and emotions (ADR-0032, P5).
//!
//! The engine knows nothing about any particular need or emotion. Names such as "fuel" or "calm" come
//! from the profile file; the engine only knows how to advance a *need* and an *emotion*.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;

// Rust note: we use `BTreeMap` instead of `HashMap` everywhere. A `HashMap` visits its keys in a random
// order that changes between runs, which would make "which threshold fired first" non-deterministic.
// A `BTreeMap` always visits keys in sorted order, so replays are identical (ADR-0010).

/// Everything in `simulation.json` that the sim core understands.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimProfile {
    /// Marks a work-in-progress profile. Ignored by the engine.
    #[serde(default)]
    pub draft: bool,
    pub depth: Depths,
    /// Reserved for the director (how much inner state shows). Not used by the sim core.
    #[serde(default)]
    pub expressiveness: f64,
    pub needs: BTreeMap<String, NeedDef>,
    pub emotions: BTreeMap<String, EmotionDef>,
    /// Declarative couplings are not implemented yet; the list must be empty.
    #[serde(default)]
    pub couplings: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Depths {
    pub needs: LevelDepth,
    pub emotions: LevelDepth,
    pub psyche: LevelDepth,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelDepth {
    pub mode: LevelMode,
    /// 0.0 to 1.0. Scales couplings between levels; unused until couplings exist.
    pub depth: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelMode {
    /// The level does not advance at all.
    Off,
    /// Treated like `Active` for now; the difference matters once couplings exist.
    Passive,
    Active,
}

/// One need. Its value lives in `0.0..=cap`.
///
/// Dynamics are one of two kinds (never both):
/// - **Rates:** `rates_per_hour` maps a *context* name to a change per hour. A context is a label such as
///   "sleeping" that the caller says is active during a stretch of time. The rates of all active contexts
///   are added. The value moves in a straight line and stops at 0 or `cap`.
/// - **Relaxation:** if `relax_to` and `relax_half_life_minutes` are both set, the value drifts toward
///   `relax_to`, halving its distance every half-life.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NeedDef {
    pub start: f64,
    #[serde(default)]
    pub rates_per_hour: BTreeMap<String, f64>,
    /// Named values that produce a crossing event when the need passes them in either direction.
    #[serde(default)]
    pub thresholds: BTreeMap<String, f64>,
    /// Upper limit. Defaults to 1.0.
    #[serde(default = "default_cap")]
    pub cap: f64,
    pub relax_to: Option<f64>,
    pub relax_half_life_minutes: Option<f64>,
}

fn default_cap() -> f64 {
    1.0
}

/// One emotion. It decays toward `baseline`, halving its distance every `half_life_minutes`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmotionDef {
    pub baseline: f64,
    pub half_life_minutes: f64,
    /// Used by the body to decide when an emotion becomes visible. Not used by the sim core.
    pub expression_threshold: Option<f64>,
}

#[derive(Debug)]
pub enum ProfileError {
    /// The text is not valid JSON, or has a wrong shape, or an unknown field.
    Parse(serde_json::Error),
    /// The JSON parsed, but values break a rule. Each string is one problem.
    Invalid(Vec<String>),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::Parse(e) => write!(f, "profile could not be parsed: {e}"),
            ProfileError::Invalid(problems) => {
                write!(f, "profile is invalid: {}", problems.join("; "))
            }
        }
    }
}

impl std::error::Error for ProfileError {}

impl SimProfile {
    /// Parses and validates a profile from JSON text.
    pub fn from_json(text: &str) -> Result<SimProfile, ProfileError> {
        let profile: SimProfile = serde_json::from_str(text).map_err(ProfileError::Parse)?;
        let problems = profile.validate();
        if problems.is_empty() {
            Ok(profile)
        } else {
            Err(ProfileError::Invalid(problems))
        }
    }

    /// Returns every rule violation found (empty means valid).
    pub fn validate(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);

        for (name, level) in [
            ("needs", &self.depth.needs),
            ("emotions", &self.depth.emotions),
            ("psyche", &self.depth.psyche),
        ] {
            if !unit(level.depth) {
                problems.push(format!("depth.{name}.depth must be within 0..=1"));
            }
        }
        if !self.couplings.is_empty() {
            problems.push("couplings are not supported yet and must be empty".to_string());
        }

        for (name, need) in &self.needs {
            if !need.cap.is_finite() || need.cap <= 0.0 || need.cap > 1.0 {
                problems.push(format!("need '{name}': cap must be above 0 and at most 1"));
                continue; // the checks below compare against the cap
            }
            if !need.start.is_finite() || need.start < 0.0 || need.start > need.cap {
                problems.push(format!("need '{name}': start must be within 0..=cap"));
            }
            for (context, rate) in &need.rates_per_hour {
                if !rate.is_finite() {
                    problems.push(format!("need '{name}': rate for '{context}' is not finite"));
                }
            }
            for (threshold, value) in &need.thresholds {
                if !value.is_finite() || *value < 0.0 || *value > need.cap {
                    problems.push(format!(
                        "need '{name}': threshold '{threshold}' must be within 0..=cap"
                    ));
                }
            }
            match (need.relax_to, need.relax_half_life_minutes) {
                (Some(target), Some(half_life)) => {
                    if !need.rates_per_hour.is_empty() {
                        problems.push(format!(
                            "need '{name}': use either rates or relaxation, not both"
                        ));
                    }
                    if !target.is_finite() || target < 0.0 || target > need.cap {
                        problems.push(format!("need '{name}': relaxTo must be within 0..=cap"));
                    }
                    if !half_life.is_finite() || half_life <= 0.0 {
                        problems.push(format!(
                            "need '{name}': relaxHalfLifeMinutes must be above 0"
                        ));
                    }
                }
                // `relaxTo` alone is allowed: it records the resting value but the need stays put
                // until a half-life is authored.
                (Some(_), None) => {}
                (None, Some(_)) => problems.push(format!(
                    "need '{name}': relaxHalfLifeMinutes needs relaxTo as well"
                )),
                (None, None) => {}
            }
        }

        for (name, emotion) in &self.emotions {
            if !unit(emotion.baseline) {
                problems.push(format!("emotion '{name}': baseline must be within 0..=1"));
            }
            if !emotion.half_life_minutes.is_finite() || emotion.half_life_minutes <= 0.0 {
                problems.push(format!("emotion '{name}': halfLifeMinutes must be above 0"));
            }
        }
        problems
    }

    /// Every context name that at least one need reacts to. Lets a host warn about typos such as
    /// "sleepin", which would otherwise be silently ignored.
    pub fn known_contexts(&self) -> std::collections::BTreeSet<&str> {
        self.needs
            .values()
            .flat_map(|need| need.rates_per_hour.keys().map(String::as_str))
            .collect()
    }
}
