//! Character simulation core (ADR-0010): needs and emotions that advance lazily over elapsed time.
//!
//! Nothing here polls or ticks. [`Sim::advance`] jumps over any stretch of time in one step using closed
//! formulas, so a 7-day fast-forward costs the same as a 7-second one, and waking up after a long absence
//! is just another `advance`. The crate has no clock, no randomness and no I/O: the host supplies elapsed
//! time, so every run is reproducible.
//!
//! Scope of this first version: needs, emotions, threshold crossings, input journal, snapshot and restore.
//! Not yet: couplings between levels, the psyche level, seeded random streams.

mod profile;

pub use profile::{Depths, EmotionDef, LevelDepth, LevelMode, NeedDef, ProfileError, SimProfile};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

const MS_PER_HOUR: f64 = 3_600_000.0;
const MS_PER_MINUTE: f64 = 60_000.0;

/// The complete, savable state of the simulation. Cloning it is a snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimState {
    /// Simulated milliseconds since this character's life began.
    pub now_ms: u64,
    pub needs: BTreeMap<String, f64>,
    pub emotions: BTreeMap<String, f64>,
}

/// Which way a value was moving when it passed a threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Up,
    Down,
}

/// A need passed one of its named thresholds. Hosts use these to wake the activity engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crossing {
    /// Simulated time of the crossing, in the same units as [`SimState::now_ms`].
    pub at_ms: u64,
    pub need: String,
    pub threshold: String,
    pub direction: Direction,
}

/// One recorded input. Replaying the same list of inputs on the same starting state always produces the
/// same result (the "input journal" of ADR-0010).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Input {
    /// Let time pass while the named contexts are active.
    Advance { contexts: Vec<String>, millis: u64 },
    /// An instant change to a need, for example from an activity's effect. Clamped to `0..=cap`.
    NudgeNeed { name: String, delta: f64 },
    /// An instant change to an emotion, for example from a pat. Clamped to `0..=1`.
    NudgeEmotion { name: String, delta: f64 },
}

#[derive(Debug, PartialEq, Eq)]
pub enum SimError {
    UnknownNeed(String),
    UnknownEmotion(String),
    /// A saved state does not match the profile (a name is missing or extra).
    StateMismatch(String),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SimError::UnknownNeed(n) => write!(f, "unknown need '{n}'"),
            SimError::UnknownEmotion(n) => write!(f, "unknown emotion '{n}'"),
            SimError::StateMismatch(why) => write!(f, "saved state does not match profile: {why}"),
        }
    }
}

impl std::error::Error for SimError {}

/// A running simulation: an immutable profile plus the current state.
#[derive(Debug, Clone)]
pub struct Sim {
    profile: SimProfile,
    state: SimState,
}

impl Sim {
    /// Starts a new life: needs at their `start`, emotions at their `baseline`, time zero.
    pub fn new(profile: SimProfile) -> Sim {
        let needs = profile
            .needs
            .iter()
            .map(|(name, def)| (name.clone(), def.start))
            .collect();
        let emotions = profile
            .emotions
            .iter()
            .map(|(name, def)| (name.clone(), def.baseline))
            .collect();
        let state = SimState {
            now_ms: 0,
            needs,
            emotions,
        };
        Sim { profile, state }
    }

    /// Resumes from a saved state (restart restores, ADR-0010). Fails if the state and profile disagree.
    pub fn restore(profile: SimProfile, state: SimState) -> Result<Sim, SimError> {
        let needs_match = state.needs.keys().eq(profile.needs.keys());
        let emotions_match = state.emotions.keys().eq(profile.emotions.keys());
        if !needs_match {
            return Err(SimError::StateMismatch("need names differ".to_string()));
        }
        if !emotions_match {
            return Err(SimError::StateMismatch("emotion names differ".to_string()));
        }
        Ok(Sim { profile, state })
    }

    pub fn state(&self) -> &SimState {
        &self.state
    }

    pub fn profile(&self) -> &SimProfile {
        &self.profile
    }

    /// Applies one journal entry and returns any thresholds it crossed.
    pub fn apply(&mut self, input: &Input) -> Result<Vec<Crossing>, SimError> {
        match input {
            Input::Advance { contexts, millis } => {
                let contexts: Vec<&str> = contexts.iter().map(String::as_str).collect();
                Ok(self.advance(&contexts, *millis))
            }
            Input::NudgeNeed { name, delta } => self.nudge_need(name, *delta),
            Input::NudgeEmotion { name, delta } => {
                self.nudge_emotion(name, *delta).map(|()| Vec::new())
            }
        }
    }

    /// Lets `millis` of simulated time pass while `contexts` are active, and returns every threshold
    /// crossed, in time order. The contexts are treated as constant for the whole stretch; the caller
    /// splits time at each change (a new activity, waking up, the user leaving).
    pub fn advance(&mut self, contexts: &[&str], millis: u64) -> Vec<Crossing> {
        let start_ms = self.state.now_ms;
        let mut crossings = Vec::new();

        if self.profile.depth.needs.mode != LevelMode::Off {
            for (name, def) in &self.profile.needs {
                let value = self
                    .state
                    .needs
                    .get_mut(name)
                    .expect("state matches profile");
                let path = need_path(def, contexts);
                let end = path.value_after(*value, millis);
                for (threshold_name, &threshold) in &def.thresholds {
                    if let Some(offset_ms) = path.time_to_cross(*value, threshold, millis) {
                        crossings.push(Crossing {
                            at_ms: start_ms + offset_ms,
                            need: name.clone(),
                            threshold: threshold_name.clone(),
                            direction: if end > *value {
                                Direction::Up
                            } else {
                                Direction::Down
                            },
                        });
                    }
                }
                *value = end;
            }
        }

        if self.profile.depth.emotions.mode != LevelMode::Off {
            for (name, def) in &self.profile.emotions {
                let value = self
                    .state
                    .emotions
                    .get_mut(name)
                    .expect("state matches profile");
                let path = Path::Relax {
                    target: def.baseline,
                    half_life_ms: def.half_life_minutes * MS_PER_MINUTE,
                    lo: 0.0,
                    hi: 1.0,
                };
                *value = path.value_after(*value, millis);
            }
        }

        self.state.now_ms = start_ms + millis;
        // Sort by time, then name, so the order never depends on which need was visited first.
        crossings.sort_by(|a, b| {
            (a.at_ms, &a.need, &a.threshold).cmp(&(b.at_ms, &b.need, &b.threshold))
        });
        crossings
    }

    /// Instantly changes a need and reports thresholds it jumped over (at the current time).
    pub fn nudge_need(&mut self, name: &str, delta: f64) -> Result<Vec<Crossing>, SimError> {
        let def = self
            .profile
            .needs
            .get(name)
            .ok_or_else(|| SimError::UnknownNeed(name.to_string()))?;
        let value = self
            .state
            .needs
            .get_mut(name)
            .expect("state matches profile");
        let before = *value;
        let after = (before + delta).clamp(0.0, def.cap);
        *value = after;

        let mut crossings = Vec::new();
        for (threshold_name, &threshold) in &def.thresholds {
            let up = before < threshold && after >= threshold;
            let down = before > threshold && after <= threshold;
            if up || down {
                crossings.push(Crossing {
                    at_ms: self.state.now_ms,
                    need: name.to_string(),
                    threshold: threshold_name.clone(),
                    direction: if up { Direction::Up } else { Direction::Down },
                });
            }
        }
        Ok(crossings)
    }

    /// Instantly changes an emotion. Clamped to `0..=1`.
    pub fn nudge_emotion(&mut self, name: &str, delta: f64) -> Result<(), SimError> {
        let value = self
            .state
            .emotions
            .get_mut(name)
            .ok_or_else(|| SimError::UnknownEmotion(name.to_string()))?;
        *value = (*value + delta).clamp(0.0, 1.0);
        Ok(())
    }
}

/// How one value moves during a stretch of constant conditions. Each variant has a closed form, which is
/// what lets us skip ahead without ticking.
enum Path {
    /// Constant speed in value units per hour, stopping at the limits.
    Linear { per_hour: f64, lo: f64, hi: f64 },
    /// Distance to `target` halves every `half_life_ms`.
    Relax {
        target: f64,
        half_life_ms: f64,
        lo: f64,
        hi: f64,
    },
    /// Does not move.
    Still,
}

/// Works out how a need moves given which contexts are active.
fn need_path(def: &NeedDef, contexts: &[&str]) -> Path {
    if let (Some(target), Some(half_life)) = (def.relax_to, def.relax_half_life_minutes) {
        return Path::Relax {
            target,
            half_life_ms: half_life * MS_PER_MINUTE,
            lo: 0.0,
            hi: def.cap,
        };
    }
    let per_hour: f64 = def
        .rates_per_hour
        .iter()
        .filter(|(context, _)| contexts.contains(&context.as_str()))
        .map(|(_, rate)| rate)
        .sum();
    if per_hour == 0.0 {
        Path::Still
    } else {
        Path::Linear {
            per_hour,
            lo: 0.0,
            hi: def.cap,
        }
    }
}

impl Path {
    /// The value after `millis` of travel from `from`.
    fn value_after(&self, from: f64, millis: u64) -> f64 {
        match *self {
            Path::Still => from,
            Path::Linear { per_hour, lo, hi } => {
                (from + per_hour * (millis as f64 / MS_PER_HOUR)).clamp(lo, hi)
            }
            Path::Relax {
                target,
                half_life_ms,
                lo,
                hi,
            } => {
                let remaining = 0.5_f64.powf(millis as f64 / half_life_ms);
                (target + (from - target) * remaining).clamp(lo, hi)
            }
        }
    }

    /// If travelling from `from` for `millis` passes `threshold`, returns how many milliseconds in
    /// (`1..=millis`) the threshold is reached. "Passes" means starting strictly on one side and ending
    /// on or beyond it; merely touching it from the start does not count.
    fn time_to_cross(&self, from: f64, threshold: f64, millis: u64) -> Option<u64> {
        let end = self.value_after(from, millis);
        let passes_up = from < threshold && end >= threshold;
        let passes_down = from > threshold && end <= threshold;
        if !(passes_up || passes_down) {
            return None;
        }
        let exact_ms = match *self {
            Path::Still => return None,
            Path::Linear { per_hour, .. } => (threshold - from) / per_hour * MS_PER_HOUR,
            Path::Relax {
                target,
                half_life_ms,
                ..
            } => {
                // Solve target + (from - target) * 0.5^(t / half_life) = threshold for t.
                let ratio = (threshold - target) / (from - target);
                -half_life_ms * ratio.log2()
            }
        };
        if !exact_ms.is_finite() {
            return None;
        }
        // Round to whole milliseconds, and keep it inside the stretch even if rounding says otherwise.
        let ms = exact_ms.round().max(1.0) as u64;
        Some(ms.min(millis))
    }
}

#[cfg(test)]
mod tests;
