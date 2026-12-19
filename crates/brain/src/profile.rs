//! `activities.json`: what a character can do and how much she wants to (ADR-0012, ADR-0032).
//!
//! Activities are data. The engine knows two *kinds* of behavior for now (stand still, walk somewhere); a
//! character's file decides which activities exist, which sim contexts each one puts the character in, and how
//! her needs make each one more or less attractive. Need names come from the profile, never from code.

use serde::Deserialize;
use sim::SimProfile;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivitiesProfile {
    #[serde(default)]
    pub draft: bool,
    /// Lower values make the choice greedier; higher values make it more varied. Must be above 0.
    #[serde(default = "default_temperature")]
    pub softmax_temperature: f64,
    pub activities: Vec<ActivityDef>,
    /// Sim contexts for the states the user puts her in by handling her (not chosen by utility).
    #[serde(default)]
    pub states: ForcedStates,
}

/// Being picked up, falling, and hiding at the screen edge are not choices she makes, so they are not scored like
/// activities. They still need sim contexts, so her needs keep moving sensibly (hiding can be restful, for example).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ForcedStates {
    #[serde(default)]
    pub held: StateDef,
    #[serde(default)]
    pub falling: StateDef,
    #[serde(default)]
    pub hidden: StateDef,
    #[serde(default)]
    pub perched: StateDef,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StateDef {
    #[serde(default)]
    pub contexts: Vec<String>,
}

fn default_temperature() -> f64 {
    0.5
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActivityKind {
    /// Stand still, facing the user.
    Idle,
    /// Walk along the floor to a random spot.
    Wander,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivityDef {
    pub id: String,
    pub kind: ActivityKind,
    /// Sim contexts active while this runs (see `sim::NeedDef::rates_per_hour`).
    #[serde(default)]
    pub contexts: Vec<String>,
    /// Starting attractiveness before needs are considered.
    #[serde(default)]
    pub base_utility: f64,
    /// Added to the utility: `weight * current need value`. Negative weights make a need discourage the activity.
    #[serde(default)]
    pub need_weights: BTreeMap<String, f64>,
    /// Subtracted when this was also the previous activity, so she does not repeat herself.
    #[serde(default)]
    pub repeat_penalty: f64,
    /// `idle`: how long to stand, in seconds, as `[shortest, longest]`.
    pub duration_seconds: Option<[f64; 2]>,
    /// `wander`: walking speed in Stage pixels per second.
    pub speed_px_per_second: Option<f64>,
    /// `wander`: the shortest trip worth taking, in Stage pixels.
    pub min_distance_px: Option<f64>,
}

#[derive(Debug)]
pub enum ProfileError {
    Parse(serde_json::Error),
    Invalid(Vec<String>),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::Parse(e) => write!(f, "activities file could not be parsed: {e}"),
            ProfileError::Invalid(problems) => {
                write!(f, "activities file is invalid: {}", problems.join("; "))
            }
        }
    }
}

impl std::error::Error for ProfileError {}

impl ActivitiesProfile {
    /// Parses and validates against the simulation profile (need names must exist there).
    pub fn from_json(text: &str, sim: &SimProfile) -> Result<ActivitiesProfile, ProfileError> {
        let profile: ActivitiesProfile = serde_json::from_str(text).map_err(ProfileError::Parse)?;
        let problems = profile.validate(sim);
        if problems.is_empty() {
            Ok(profile)
        } else {
            Err(ProfileError::Invalid(problems))
        }
    }

    pub fn validate(&self, sim: &SimProfile) -> Vec<String> {
        let mut problems = Vec::new();
        if !self.softmax_temperature.is_finite() || self.softmax_temperature <= 0.0 {
            problems.push("softmaxTemperature must be above 0".to_string());
        }
        if self.activities.is_empty() {
            problems.push("at least one activity is required".to_string());
        }
        if !self.activities.iter().any(|a| a.kind == ActivityKind::Idle) {
            problems
                .push("at least one idle activity is required (it is the fallback)".to_string());
        }
        let mut seen = std::collections::BTreeSet::new();
        for a in &self.activities {
            if !seen.insert(a.id.as_str()) {
                problems.push(format!("activity id '{}' is used twice", a.id));
            }
            if !a.base_utility.is_finite()
                || !a.repeat_penalty.is_finite()
                || a.repeat_penalty < 0.0
            {
                problems.push(format!(
                    "activity '{}': utility numbers must be finite and the penalty not negative",
                    a.id
                ));
            }
            for (need, weight) in &a.need_weights {
                if !sim.needs.contains_key(need) {
                    problems.push(format!(
                        "activity '{}': needWeights names unknown need '{need}'",
                        a.id
                    ));
                }
                if !weight.is_finite() {
                    problems.push(format!(
                        "activity '{}': weight for '{need}' is not finite",
                        a.id
                    ));
                }
            }
            match a.kind {
                ActivityKind::Idle => match a.duration_seconds {
                    Some([lo, hi]) if lo.is_finite() && hi.is_finite() && lo > 0.0 && hi >= lo => {}
                    _ => problems.push(format!("activity '{}': idle needs durationSeconds [shortest, longest], 0 < shortest <= longest", a.id)),
                },
                ActivityKind::Wander => {
                    if !a.speed_px_per_second.is_some_and(|s| s.is_finite() && s > 0.0) {
                        problems.push(format!("activity '{}': wander needs speedPxPerSecond above 0", a.id));
                    }
                    if !a.min_distance_px.is_some_and(|d| d.is_finite() && d > 0.0) {
                        problems.push(format!("activity '{}': wander needs minDistancePx above 0", a.id));
                    }
                }
            }
        }
        problems
    }
}
