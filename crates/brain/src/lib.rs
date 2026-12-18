//! The brain: decides what she is doing and keeps the engine-side "virtual body" (embodiment contract).
//!
//! Slice 3a scope: two kinds of activity (stand, walk along the floor), chosen by utility scoring with a softmax
//! (ADR-0012), on top of the simulation core. Everything here is pure and deterministic. There are no threads,
//! clocks or windows: the host tells the brain what time it is and the brain answers with *events* and a
//! *deadline* (the next moment it needs to be woken up). It never polls.
//!
//! Positions are in Stage pixels (the CSS pixels of the Stage window) along the floor, measured from the left edge. The Stage
//! tells the brain how wide the floor is; the brain tells the Stage where to walk.

mod profile;
mod rng;
#[cfg(test)]
mod tests;

pub use profile::{ActivitiesProfile, ActivityDef, ActivityKind, ProfileError};
pub use rng::Rng;

use serde::{Deserialize, Serialize};
use sim::{Sim, SimProfile, SimState};

/// How many random spots to try before deciding that a wander is not possible on this floor.
const WANDER_TRIES: u32 = 8;

/// The part of the screen she can walk on, in Stage pixels (CSS pixels of the Stage window) from the left edge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Floor {
    pub min_x: f64,
    pub max_x: f64,
}

/// An instruction for the body (a small subset of the embodiment contract's directives).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Directive {
    /// Walk in a straight line. The Stage works out where she is at any moment from these four numbers, so the
    /// brain does not have to send positions every frame.
    #[serde(rename_all = "camelCase")]
    GoTo {
        from_x: f64,
        to_x: f64,
        speed_px_per_s: f64,
        /// Engine time (ms) at which she set off.
        start_ms: u64,
    },
    /// Stop and stand here, facing the user.
    #[serde(rename_all = "camelCase")]
    Stand { x: f64 },
}

/// "At this time, she started doing this."
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub at_ms: u64,
    pub activity: String,
    pub directive: Directive,
}

/// Where the body is and what it is doing, for a Stage that has just attached (or reattached).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyView {
    pub now_ms: u64,
    pub activity: String,
    pub floor: Floor,
    /// The directive that is in force right now, so a new Stage can pick up a walk part-way through.
    pub directive: Directive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Current {
    /// Index into the activities list.
    index: usize,
    started_ms: u64,
    ends_ms: u64,
    directive: Directive,
}

/// Everything needed to resume exactly where we stopped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrainSnapshot {
    pub sim: SimState,
    pub rng: Rng,
    pub floor: Floor,
    current: Current,
    previous: Option<usize>,
}

pub struct Brain {
    sim: Sim,
    activities: ActivitiesProfile,
    rng: Rng,
    floor: Floor,
    current: Current,
    /// The activity before `current`, used for the repeat penalty.
    previous: Option<usize>,
}

impl Brain {
    /// Starts a new life. She begins standing in the middle of the floor and decides what to do straight away.
    pub fn new(
        sim_profile: SimProfile,
        activities: ActivitiesProfile,
        seed: u64,
        floor: Floor,
    ) -> (Brain, Vec<Event>) {
        let sim = Sim::new(sim_profile);
        let start_x = (floor.min_x + floor.max_x) / 2.0;
        let placeholder = Current {
            index: 0,
            started_ms: 0,
            ends_ms: 0,
            directive: Directive::Stand { x: start_x },
        };
        let mut brain = Brain {
            sim,
            activities,
            rng: Rng::new(seed),
            floor,
            current: placeholder,
            previous: None,
        };
        let first = brain.choose_next(0, start_x);
        (brain, vec![first])
    }

    /// Resumes from a saved snapshot. Fails if the snapshot does not belong to these profiles.
    pub fn restore(
        sim_profile: SimProfile,
        activities: ActivitiesProfile,
        snapshot: BrainSnapshot,
    ) -> Result<Brain, String> {
        if snapshot.current.index >= activities.activities.len()
            || snapshot
                .previous
                .is_some_and(|p| p >= activities.activities.len())
        {
            return Err("snapshot refers to an activity that does not exist".to_string());
        }
        let sim = Sim::restore(sim_profile, snapshot.sim).map_err(|e| e.to_string())?;
        Ok(Brain {
            sim,
            activities,
            rng: snapshot.rng,
            floor: snapshot.floor,
            current: snapshot.current,
            previous: snapshot.previous,
        })
    }

    pub fn snapshot(&self) -> BrainSnapshot {
        BrainSnapshot {
            sim: self.sim.state().clone(),
            rng: self.rng.clone(),
            floor: self.floor,
            current: self.current.clone(),
            previous: self.previous,
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.sim.state().now_ms
    }

    pub fn sim_state(&self) -> &SimState {
        self.sim.state()
    }

    pub fn floor(&self) -> Floor {
        self.floor
    }

    pub fn activity_id(&self) -> &str {
        &self.activities.activities[self.current.index].id
    }

    /// When the brain next needs to be woken up. The host sleeps until then (or until something else happens).
    pub fn next_deadline_ms(&self) -> u64 {
        self.current.ends_ms
    }

    /// Where she is at `at_ms`, which may be any time from the start of the current activity onward.
    pub fn position_at(&self, at_ms: u64) -> f64 {
        match &self.current.directive {
            Directive::Stand { x } => *x,
            Directive::GoTo {
                from_x,
                to_x,
                speed_px_per_s,
                start_ms,
            } => walk_position(*from_x, *to_x, *speed_px_per_s, *start_ms, at_ms),
        }
    }

    pub fn view(&self) -> BodyView {
        BodyView {
            now_ms: self.now_ms(),
            activity: self.activity_id().to_string(),
            floor: self.floor,
            directive: self.current.directive.clone(),
        }
    }

    /// Lets time pass up to `target_ms`, finishing activities and choosing new ones along the way.
    /// Returns what she started doing, in order. Does nothing if `target_ms` is not in the future.
    pub fn advance_to(&mut self, target_ms: u64) -> Vec<Event> {
        let mut events = Vec::new();
        while self.now_ms() < target_ms {
            let step_to = self.current.ends_ms.min(target_ms);
            self.run_sim_until(step_to);
            if step_to == self.current.ends_ms {
                let x = self.position_at(step_to);
                events.push(self.choose_next(step_to, x));
            }
        }
        events
    }

    /// The Stage reported how much floor there is (first attach, a resize, a monitor change). She stops where she
    /// is, moved inside the floor if needed, and chooses again. Returns the event for her new activity.
    pub fn set_floor(&mut self, floor: Floor) -> Option<Event> {
        if floor == self.floor {
            return None;
        }
        let now = self.now_ms();
        let x = self.position_at(now).clamp(floor.min_x, floor.max_x);
        self.floor = floor;
        Some(self.choose_next(now, x))
    }

    // ----- internals -----

    fn run_sim_until(&mut self, target_ms: u64) {
        let now = self.now_ms();
        if target_ms <= now {
            return;
        }
        let contexts: Vec<&str> = self.activities.activities[self.current.index]
            .contexts
            .iter()
            .map(String::as_str)
            .collect();
        // Threshold crossings are not used to wake the brain yet (see the slice notes); the sim still reports them.
        let _ = self.sim.advance(&contexts, target_ms - now);
    }

    /// Picks the next activity at `now_ms`, standing at `x`, and makes it current.
    fn choose_next(&mut self, now_ms: u64, x: f64) -> Event {
        let acts = &self.activities.activities;
        let needs = &self.sim.state().needs;

        // Work out which activities are possible right now. A wander also picks its destination here, because
        // "is there anywhere to go?" decides whether it is possible at all.
        let mut options: Vec<(usize, f64, Option<f64>)> = Vec::new(); // (index, utility, destination)
        for (i, a) in acts.iter().enumerate() {
            let destination = match a.kind {
                ActivityKind::Idle => None,
                ActivityKind::Wander => match pick_destination(
                    &mut self.rng,
                    self.floor,
                    x,
                    a.min_distance_px.unwrap_or(0.0),
                ) {
                    Some(d) => Some(d),
                    None => continue,
                },
            };
            let mut utility = a.base_utility;
            for (need, weight) in &a.need_weights {
                utility += weight * needs.get(need).copied().unwrap_or(0.0);
            }
            if self.previous_or_current_is(i) {
                utility -= a.repeat_penalty;
            }
            options.push((i, utility, destination));
        }

        // The profile is validated to contain an idle activity, and idle is always possible.
        let utilities: Vec<f64> = options.iter().map(|o| o.1).collect();
        let pick = softmax_pick(
            &utilities,
            self.activities.softmax_temperature,
            self.rng.next_f64(),
        );
        let (index, _, destination) = options[pick];

        let def = &acts[index];
        let (ends_ms, directive) = match def.kind {
            ActivityKind::Idle => {
                let [lo, hi] = def.duration_seconds.unwrap_or([5.0, 10.0]);
                let seconds = self.rng.range(lo, hi);
                (
                    now_ms + (seconds * 1000.0).round().max(1.0) as u64,
                    Directive::Stand { x },
                )
            }
            ActivityKind::Wander => {
                let to_x = destination.unwrap_or(x);
                let speed = def.speed_px_per_second.unwrap_or(60.0);
                let millis = ((to_x - x).abs() / speed * 1000.0).ceil().max(1.0) as u64;
                (
                    now_ms + millis,
                    Directive::GoTo {
                        from_x: x,
                        to_x,
                        speed_px_per_s: speed,
                        start_ms: now_ms,
                    },
                )
            }
        };

        self.previous = Some(index);
        self.current = Current {
            index,
            started_ms: now_ms,
            ends_ms,
            directive: directive.clone(),
        };
        Event {
            at_ms: now_ms,
            activity: def.id.clone(),
            directive,
        }
    }

    /// The repeat penalty applies to whatever she was doing just before this decision.
    fn previous_or_current_is(&self, index: usize) -> bool {
        self.previous == Some(index)
    }
}

/// Where a walk that began at `start_ms` has got to at `at_ms`.
pub fn walk_position(
    from_x: f64,
    to_x: f64,
    speed_px_per_s: f64,
    start_ms: u64,
    at_ms: u64,
) -> f64 {
    let elapsed_s = at_ms.saturating_sub(start_ms) as f64 / 1000.0;
    let travelled = (elapsed_s * speed_px_per_s).min((to_x - from_x).abs());
    from_x + travelled * (to_x - from_x).signum()
}

/// A random spot on the floor at least `min_distance` away from `x`, or `None` if a few tries found nothing.
fn pick_destination(rng: &mut Rng, floor: Floor, x: f64, min_distance: f64) -> Option<f64> {
    for _ in 0..WANDER_TRIES {
        let candidate = rng.range(floor.min_x, floor.max_x);
        if (candidate - x).abs() >= min_distance {
            return Some(candidate);
        }
    }
    None
}

/// Chooses an index with probability proportional to `exp(utility / temperature)`. `roll` is in `0..1`.
fn softmax_pick(utilities: &[f64], temperature: f64, roll: f64) -> usize {
    // Subtracting the largest value first keeps `exp` from overflowing and does not change the result.
    let best = utilities.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<f64> = utilities
        .iter()
        .map(|u| ((u - best) / temperature).exp())
        .collect();
    let total: f64 = weights.iter().sum();
    let mut threshold = roll * total;
    for (i, w) in weights.iter().enumerate() {
        if threshold < *w {
            return i;
        }
        threshold -= w;
    }
    weights.len() - 1
}
