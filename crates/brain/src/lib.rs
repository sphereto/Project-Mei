//! The brain: decides what she is doing and keeps the engine-side "virtual body" (embodiment contract).
//!
//! Scope so far: two kinds of activity (stand, walk along the floor), chosen by utility scoring with a softmax
//! (ADR-0012), on top of the simulation core (Slice 3a); and being handled by the user: picked up, dropped, falling,
//! hiding at a screen edge and peeking out (Slice 3b). Everything here is pure and deterministic. There are no threads,
//! clocks or windows: the host tells the brain what time it is and the brain answers with *events* and a
//! *deadline* (the next moment it needs to be woken up). It never polls.
//!
//! Positions are in Stage pixels (the CSS pixels of the Stage window) along the floor, measured from the left edge. The Stage
//! tells the brain how wide the floor is; the brain tells the Stage where to walk.

pub mod conversation;
pub mod life;
mod profile;
mod rng;
pub mod surfaces;
#[cfg(test)]
mod tests;

pub use profile::{
    ActivitiesProfile, ActivityDef, ActivityKind, ForcedStates, ProfileError, ReactionDef,
    Reactions, Speech, StateDef, Trigger,
};
pub use rng::Rng;
pub use surfaces::{Perch, WindowRect};

use serde::{Deserialize, Serialize};
use sim::{Sim, SimProfile, SimState};
use std::collections::BTreeMap;

/// How many random spots to try before deciding that a wander is not possible on this floor.
const WANDER_TRIES: u32 = 8;

/// Gravity for a dropped her, in Stage pixels per second squared (about 1.6 m of body per 0.4 s at 200 px per meter).
const GRAVITY_PX_PER_S2: f64 = 2500.0;
/// Dropped this close to (or beyond) the ends of the floor, she goes to hide at the edge instead of landing.
const EDGE_ZONE_PX: f64 = 70.0;
/// Below this height a drop counts as already on the floor.
const LANDED_PX: f64 = 1.0;
/// After a threshold crossing wakes her, crossings reported this soon after are the same one.
const WAKE_REARM_MS: u64 = 1000;

/// Being alone for at least this long earns a greeting when the program starts again.
const GREETING_AFTER_MS: u64 = 5 * 60 * 1000;

/// When she comes out of hiding she walks this far in from the edge of the floor, at least and at most.
const EMERGE_DISTANCE_PX: (f64, f64) = (150.0, 500.0);

/// The part of the screen she can walk on, in Stage pixels (CSS pixels of the Stage window) from the left edge,
/// and where she goes when hiding. Hiding spots are expressed as distances beyond the ends of the floor, because the
/// Stage knows how wide her body is and how much of it should stay visible.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Floor {
    pub min_x: f64,
    pub max_x: f64,
    /// Hidden: her centre is this far beyond the end of the floor (only a sliver of her shows).
    pub hide_inset: f64,
    /// Peeking: her centre is this far beyond the end of the floor (part of her shows). Less than `hide_inset`.
    pub peek_inset: f64,
}

impl Floor {
    /// A floor with typical hiding distances (for tests and headless runs).
    pub fn new(min_x: f64, max_x: f64) -> Floor {
        Floor {
            min_x,
            max_x,
            hide_inset: 205.0,
            peek_inset: 140.0,
        }
    }

    fn hidden_x(&self, side: Side) -> f64 {
        match side {
            Side::Left => self.min_x - self.hide_inset,
            Side::Right => self.max_x + self.hide_inset,
        }
    }

    fn peek_x(&self, side: Side) -> f64 {
        match side {
            Side::Left => self.min_x - self.peek_inset,
            Side::Right => self.max_x + self.peek_inset,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettlePose {
    Sit,
    Sleep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Left,
    Right,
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
    /// Where the user left her: standing still at this spot, in the air if `y` is above zero. Just after she is let
    /// go (`start_ms`) the Stage gives her a small drop and spring-back; `from_x` differs from `x` when she is coming
    /// out of hiding and should glide over.
    #[serde(rename_all = "camelCase")]
    Float {
        from_x: f64,
        x: f64,
        y: f64,
        start_ms: u64,
    },
    /// Stop and stand here, facing the user.
    #[serde(rename_all = "camelCase")]
    Stand { x: f64 },
    /// The user is holding her. The Stage positions her at the pointer; `x` is where she was picked up.
    #[serde(rename_all = "camelCase")]
    Held { x: f64 },
    /// Let go in the air: fall straight down. Height above the floor is `from_y - gravity * t^2 / 2`.
    #[serde(rename_all = "camelCase")]
    Fall {
        x: f64,
        from_y: f64,
        /// Height where she stops: 0 for the floor, or the height of a window's top edge.
        to_y: f64,
        gravity_px_per_s2: f64,
        start_ms: u64,
    },
    /// Sitting on the floor in place: awake (`sit`) or asleep (`sleep`).
    #[serde(rename_all = "camelCase")]
    Settle { x: f64, pose: SettlePose },
    /// Reacting to being touched. She stands where she is; the Stage plays the named reaction (an expression and
    /// some body language) over `duration_ms` from `start_ms`.
    #[serde(rename_all = "camelCase")]
    React {
        x: f64,
        kind: String,
        start_ms: u64,
        duration_ms: u64,
        /// Height above the floor.
        #[serde(default)]
        y: f64,
    },
    /// Sitting on a window's top edge. The Stage keeps her on the window as it moves (x is the window's left edge
    /// plus `rel_x`, height is the edge's height); `x` and `y` are where she was when last heard about.
    #[serde(rename_all = "camelCase")]
    Perch {
        window_id: u64,
        rel_x: f64,
        x: f64,
        y: f64,
    },
    /// Hiding at the edge of the screen. `peeking` slides her out to `peek_x` to look at the pointer.
    #[serde(rename_all = "camelCase")]
    Hide {
        side: Side,
        hidden_x: f64,
        peek_x: f64,
        peeking: bool,
        /// Height above the floor: she hides at the side where she was left.
        #[serde(default)]
        y: f64,
    },
}

/// "At this time, she started doing this."
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub at_ms: u64,
    pub activity: String,
    pub directive: Directive,
    /// Something she says out loud as she does it (shown as a subtitle), if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub say: Option<Say>,
}

/// Her answer to a typed message.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatTurn {
    pub reply: String,
    /// What the Stage should do and show: the reply is its `say`.
    pub event: Event,
}

/// A line of speech for the Stage to show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Say {
    pub text: String,
    /// How long the subtitle stays up, in milliseconds.
    pub duration_ms: u64,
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

/// What she is doing: something she chose, or something the user is doing to her.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Doing {
    /// Index into the activities list.
    Activity(usize),
    /// Staying where the user put her (no life simulation).
    Placed,
    Held,
    Falling,
    Hidden,
    Perched,
    /// Reacting to a poke or a pat.
    Reacting,
    /// Running to a screen edge to hide.
    Fleeing(Side),
    /// Walking to a screen edge by her own choice (activity `index`) to hide there for `stay_ms`.
    Retreating {
        index: usize,
        side: Side,
        stay_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Current {
    doing: Doing,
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
    #[serde(default)]
    recent_pokes: Vec<u64>,
    #[serde(default)]
    last_said_ms: Option<u64>,
    #[serde(default)]
    last_lines: BTreeMap<String, usize>,
}

impl BrainSnapshot {
    #[cfg(test)]
    fn set_doing_for_test(&mut self, doing: Doing) {
        self.current.doing = doing;
    }
}

pub struct Brain {
    sim: Sim,
    activities: ActivitiesProfile,
    rng: Rng,
    floor: Floor,
    current: Current,
    /// The activity before `current`, used for the repeat penalty.
    previous: Option<usize>,
    /// Window edges she can sit on, as last reported by the Stage. Not saved: the host reports them again.
    perches: Vec<Perch>,
    /// When she was recently poked (engine ms), for the escalating ladder.
    recent_pokes: Vec<u64>,
    /// When she last spoke (engine ms), for the minimum gap between lines.
    last_said_ms: Option<u64>,
    /// The line she used last for each trigger, so she does not say the same one twice running.
    last_lines: BTreeMap<String, usize>,
    /// When a threshold crossing last woke her (not saved). The simulation may still be a hair short of the line
    /// right after, so a crossing reported within `WAKE_REARM_MS` of that is the same one.
    last_wake_ms: Option<u64>,
    /// What she knows about the user, for `{name}`-style placeholders in her lines. Set by the host from its memory;
    /// not part of her saved state (the memory has its own).
    user_facts: BTreeMap<String, String>,
    /// The life simulation (ADR-0036: discontinued). When false she never chooses anything to do: she stays put.
    life: bool,
    /// When true, letting go of her drops her to the floor or a window. The life simulation always has gravity.
    gravity: bool,
    /// Where she was before being picked up, in case she is never put down (the Stage closed). Not saved.
    held_from: (f64, f64),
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
            doing: Doing::Activity(0),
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
            perches: Vec::new(),
            recent_pokes: Vec::new(),
            last_said_ms: None,
            last_lines: BTreeMap::new(),
            last_wake_ms: None,
            user_facts: BTreeMap::new(),
            life: true,
            gravity: true,
            held_from: (start_x, 0.0),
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
        let bad_current = match snapshot.current.doing {
            Doing::Activity(i) | Doing::Retreating { index: i, .. } => {
                i >= activities.activities.len()
            }
            _ => false,
        };
        if bad_current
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
            perches: Vec::new(),
            recent_pokes: snapshot.recent_pokes,
            last_said_ms: snapshot.last_said_ms,
            last_lines: snapshot.last_lines,
            last_wake_ms: None,
            user_facts: BTreeMap::new(),
            life: true,
            gravity: true,
            held_from: (snapshot.floor.min_x, 0.0),
        })
    }

    /// The program was not running for `away_ms`. Her needs and moods move on as the profile's `away` state says,
    /// then she makes a fresh decision where she was left (kept inside the floor): whatever she was in the middle
    /// of (being held, falling, hiding, sitting on a window that may be gone) is over.
    pub fn resume_after_absence(&mut self, away_ms: u64) -> Event {
        let before = self.now_ms();
        let x = self
            .position_at(before)
            .clamp(self.floor.min_x, self.floor.max_x);
        let contexts: Vec<&str> = self
            .activities
            .states
            .away
            .contexts
            .iter()
            .map(String::as_str)
            .collect();
        let _ = self.sim.advance(&contexts, away_ms);
        self.perches.clear();
        let now = self.now_ms();
        if !self.life {
            return self.resume_in_place(now);
        }
        let event = self.choose_next_inner(now, x);
        // After a real absence she greets the user.
        if away_ms >= GREETING_AFTER_MS {
            return self.speak(now, "resume", event);
        }
        let trigger = format!("start.{}", event.activity);
        self.speak(now, &trigger, event)
    }

    /// She is where she was left, without a word: hiding stays hiding, sitting on a window stays (until the Stage
    /// says the window is gone), and anything that was in motion is over.
    fn resume_in_place(&mut self, now_ms: u64) -> Event {
        let x = self.position_at(now_ms);
        let y = self.height();
        match self.current.directive.clone() {
            Directive::Float { .. } | Directive::Perch { .. } => Event {
                at_ms: now_ms,
                activity: self.activity_id().to_string(),
                directive: self.current.directive.clone(),
                say: None,
            },
            Directive::Hide { side, .. } => self.hide_at(now_ms, side, false, y),
            _ => {
                let x = x.clamp(self.floor.min_x, self.floor.max_x);
                self.place(now_ms, x, x, y)
            }
        }
    }

    /// Sets the two switches before anything happens (start-up). Use `set_mode` while she is running.
    pub fn configure(&mut self, life: bool, gravity: bool) {
        self.life = life;
        self.gravity = gravity;
    }

    /// Changes the two switches and puts her into a state that fits them. Returns what she does now, if that changed.
    pub fn set_mode(&mut self, now_ms: u64, life: bool, gravity: bool) -> Option<Event> {
        self.advance_to(now_ms);
        if (life, gravity) == (self.life, self.gravity) {
            return None;
        }
        self.life = life;
        self.gravity = gravity;
        if self.current.doing == Doing::Held {
            return None;
        }
        let x = self.position_at(now_ms);
        let y = self.height();
        let autonomous = matches!(
            self.current.doing,
            Doing::Activity(_) | Doing::Reacting | Doing::Fleeing(_) | Doing::Retreating { .. }
        );
        if self.has_gravity() && y > LANDED_PX && self.current.doing == Doing::Placed {
            Some(self.fall(now_ms, x, y))
        } else if life && self.current.doing == Doing::Placed {
            let x = x.clamp(self.floor.min_x, self.floor.max_x);
            Some(self.choose_next(now_ms, x))
        } else if (!life && autonomous)
            || (!self.has_gravity()
                && matches!(self.current.doing, Doing::Perched | Doing::Falling))
        {
            Some(self.place(now_ms, x, x, y))
        } else {
            if !life && self.current.doing == Doing::Hidden {
                self.current.ends_ms = u64::MAX;
            }
            None
        }
    }

    fn has_gravity(&self) -> bool {
        self.gravity || self.life
    }

    /// Her height above the floor, as far as the engine knows it (while falling: where she will land).
    fn height(&self) -> f64 {
        match self.current.directive {
            Directive::Float { y, .. }
            | Directive::React { y, .. }
            | Directive::Hide { y, .. }
            | Directive::Perch { y, .. } => y,
            Directive::Fall { to_y, .. } => to_y,
            _ => 0.0,
        }
    }

    /// Stays at this spot until the user does something.
    fn place(&mut self, now_ms: u64, from_x: f64, x: f64, y: f64) -> Event {
        let directive = Directive::Float {
            from_x,
            x,
            y,
            start_ms: now_ms,
        };
        self.set_current(Doing::Placed, now_ms, u64::MAX, directive)
    }

    pub fn snapshot(&self) -> BrainSnapshot {
        BrainSnapshot {
            sim: self.sim.state().clone(),
            rng: self.rng.clone(),
            floor: self.floor,
            current: self.current.clone(),
            previous: self.previous,
            recent_pokes: self.recent_pokes.clone(),
            last_said_ms: self.last_said_ms,
            last_lines: self.last_lines.clone(),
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
        match self.current.doing {
            Doing::Activity(i) => &self.activities.activities[i].id,
            Doing::Placed => "placed",
            Doing::Held => "held",
            Doing::Falling => "falling",
            Doing::Hidden => "hidden",
            Doing::Perched => "perched",
            Doing::Reacting => "react",
            Doing::Fleeing(_) => "flee",
            Doing::Retreating { index, .. } => &self.activities.activities[index].id,
        }
    }

    pub fn is_held(&self) -> bool {
        self.current.doing == Doing::Held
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
            Directive::Held { x }
            | Directive::Float { x, .. }
            | Directive::Fall { x, .. }
            | Directive::Perch { x, .. }
            | Directive::Settle { x, .. }
            | Directive::React { x, .. } => *x,
            Directive::Hide {
                hidden_x,
                peek_x,
                peeking,
                ..
            } => {
                if *peeking {
                    *peek_x
                } else {
                    *hidden_x
                }
            }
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
            let mut step_to = self.current.ends_ms.min(target_ms);
            // A need crossing one of her wake thresholds (running low on energy, getting very bored) cuts an
            // ordinary activity short: she decides again at that moment.
            let mut woken = false;
            if matches!(self.current.doing, Doing::Activity(_))
                && let Some(at_ms) = self.first_wake_crossing(step_to)
            {
                step_to = at_ms;
                woken = true;
            }
            self.run_sim_until(step_to);
            if woken {
                self.last_wake_ms = Some(step_to);
                let x = self.position_at(step_to);
                events.push(self.choose_next(step_to, x));
            } else if step_to == self.current.ends_ms {
                let x = self.position_at(step_to);
                match self.current.doing {
                    Doing::Activity(_) | Doing::Reacting => {
                        events.push(self.choose_next(step_to, x))
                    }
                    Doing::Fleeing(side) => events.push(self.hide(step_to, side, false)),
                    Doing::Retreating { side, stay_ms, .. } => {
                        events.push(self.hide_for(step_to, side, stay_ms))
                    }
                    Doing::Falling => {
                        let (from_y, to_y) = match self.current.directive {
                            Directive::Fall { from_y, to_y, .. } => (from_y, to_y),
                            _ => (0.0, 0.0),
                        };
                        let landed = self.land(step_to, x, to_y);
                        events.push(self.after_landing(step_to, from_y - to_y, landed));
                    }
                    // A timed hiding place (her own choice) ends by itself: she comes back out.
                    Doing::Hidden if self.current.ends_ms != u64::MAX => {
                        let side = match self.current.directive {
                            Directive::Hide { side, .. } => side,
                            _ => Side::Left,
                        };
                        events.push(self.emerge(step_to, side, x));
                    }
                    // Being held, perched or hidden for good has no end time (ends_ms is the far future), so
                    // this cannot be reached.
                    Doing::Placed | Doing::Held | Doing::Hidden | Doing::Perched => break,
                }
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
        self.floor = floor;
        match self.current.directive {
            // Hands off: the user is holding her, or she is in the air and lands on whatever floor exists then.
            Directive::Held { .. }
            | Directive::Fall { .. }
            | Directive::Perch { .. }
            | Directive::Float { .. } => None,
            Directive::Hide { side, peeking, .. } => Some(self.hide(now, side, peeking)),
            _ => {
                let x = self.position_at(now).clamp(floor.min_x, floor.max_x);
                Some(self.choose_next(now, x))
            }
        }
    }

    // ----- being handled by the user -----

    /// The user picked her up at `x`. Returns her new state.
    pub fn grab(&mut self, now_ms: u64, x: f64) -> Event {
        self.advance_to(now_ms);
        if self.current.doing != Doing::Held {
            self.held_from = (self.position_at(now_ms), self.height());
        }
        self.set_current(Doing::Held, now_ms, u64::MAX, Directive::Held { x })
    }

    /// The user let go at `x`, `y` pixels above the floor. She falls, or lands at once if she is already down.
    pub fn drop_at(&mut self, now_ms: u64, x: f64, y: f64) -> Event {
        self.advance_to(now_ms);
        if self.has_gravity() {
            return self.fall(now_ms, x, y);
        }
        // No gravity: she stays where she was let go, unless that is at a side of the screen, where she hides.
        let y = y.max(0.0);
        if x < self.floor.min_x - EDGE_ZONE_PX {
            self.hide_at(now_ms, Side::Left, false, y)
        } else if x > self.floor.max_x + EDGE_ZONE_PX {
            self.hide_at(now_ms, Side::Right, false, y)
        } else {
            self.place(now_ms, x, x, y)
        }
    }

    /// Starts a fall from height `y`: down to the highest window edge that can hold her at `x`, or to the floor.
    fn fall(&mut self, now_ms: u64, x: f64, y: f64) -> Event {
        let to_y = surfaces::landing(&self.perches, x, y).map_or(0.0, |p| p.y);
        let height = y - to_y;
        if height <= LANDED_PX {
            return self.land(now_ms, x, to_y);
        }
        let fall_ms = ((2.0 * height / GRAVITY_PX_PER_S2).sqrt() * 1000.0).ceil() as u64;
        let directive = Directive::Fall {
            x,
            from_y: y,
            to_y,
            gravity_px_per_s2: GRAVITY_PX_PER_S2,
            start_ms: now_ms,
        };
        self.set_current(Doing::Falling, now_ms, now_ms + fall_ms.max(1), directive)
    }

    // ----- windows -----

    /// The Stage (or the host) reports where the window edges are now. If she is sitting on one, she goes with it;
    /// if it has gone, or is now covered where she sits, she falls. Returns the events that follow.
    pub fn set_surfaces(&mut self, now_ms: u64, perches: Vec<Perch>) -> Vec<Event> {
        let mut events = self.advance_to(now_ms);
        self.perches = perches;
        if let Directive::Perch {
            window_id,
            rel_x,
            y,
            ..
        } = self.current.directive
        {
            match self.perches.iter().find(|p| p.id == window_id) {
                Some(p) if p.holds(p.left + rel_x) => {
                    // She rides along. The Stage already follows the window, so there is nothing to announce;
                    // just remember where she is for later.
                    self.current.directive = Directive::Perch {
                        window_id,
                        rel_x,
                        x: p.left + rel_x,
                        y: p.y,
                    };
                }
                _ => {
                    let x = self.position_at(now_ms);
                    events.push(self.fall(now_ms, x, y));
                }
            }
        }
        events
    }

    /// True while something about the windows matters right now (she is held, falling or sitting on one), so
    /// the host should look at them often. Otherwise it can look rarely.
    pub fn wants_fast_surfaces(&self) -> bool {
        self.has_gravity()
            && matches!(
                self.current.doing,
                Doing::Held | Doing::Falling | Doing::Perched
            )
    }

    /// A press on her that was not a drag. If she is hiding she comes out. Otherwise she reacts, and a run of pokes
    /// escalates up the ladder in `reactions.poke`.
    pub fn poke(&mut self, now_ms: u64) -> Option<Event> {
        self.advance_to(now_ms);
        match self.current.directive {
            Directive::Hide {
                side,
                hidden_x,
                peek_x,
                peeking,
                ..
            } => {
                let from_x = if peeking { peek_x } else { hidden_x };
                Some(self.emerge(now_ms, side, from_x))
            }
            // In the user's hand, in the air, or already running away: a poke changes nothing.
            Directive::Held { .. } | Directive::Fall { .. } => None,
            _ if matches!(self.current.doing, Doing::Fleeing(_)) => None,
            _ => {
                let window_ms = (self.activities.reactions.poke_window_seconds * 1000.0) as u64;
                self.recent_pokes
                    .retain(|t| now_ms.saturating_sub(*t) <= window_ms);
                self.recent_pokes.push(now_ms);
                let ladder = &self.activities.reactions.poke;
                let rung = if self.is_asleep() {
                    self.activities.reactions.wake.clone()
                } else {
                    ladder
                        .get(self.recent_pokes.len().min(ladder.len()).wrapping_sub(1))
                        .cloned()
                };
                rung.and_then(|def| self.react(now_ms, &def))
            }
        }
    }

    /// The user stroked her head. A pleased reaction, or a groggy one if she was asleep.
    pub fn pat(&mut self, now_ms: u64) -> Option<Event> {
        self.advance_to(now_ms);
        match self.current.directive {
            Directive::Hide { .. } | Directive::Held { .. } | Directive::Fall { .. } => None,
            _ if matches!(self.current.doing, Doing::Fleeing(_)) => None,
            _ => {
                let def = if self.is_asleep() {
                    self.activities.reactions.wake.clone()
                } else {
                    self.activities.reactions.pat.clone()
                };
                def.and_then(|def| self.react(now_ms, &def))
            }
        }
    }

    fn is_asleep(&self) -> bool {
        matches!(self.current.doing, Doing::Activity(i) if self.activities.activities[i].kind == ActivityKind::Sleep)
    }

    /// Carries out one rung of a reaction: the emotions change, and she either stays and reacts or runs for the
    /// edge. While she sits on a window only the emotions change (she does not get up).
    fn react(&mut self, now_ms: u64, def: &ReactionDef) -> Option<Event> {
        let event = self.react_inner(now_ms, def)?;
        Some(self.speak(now_ms, &format!("react.{}", def.kind), event))
    }

    /// Maybe gives `event` a line of speech from the phrase bank for `trigger`. Rolls the dice and picks the line
    /// only when the bank has the trigger, so a character without speech behaves exactly as before.
    fn speak(&mut self, now_ms: u64, trigger: &str, mut event: Event) -> Event {
        let Some(t) = self.activities.speech.triggers.get(trigger).cloned() else {
            return event;
        };
        let gap_ms = (self.activities.speech.min_gap_seconds * 1000.0) as u64;
        if t.respect_gap
            && self
                .last_said_ms
                .is_some_and(|last| now_ms.saturating_sub(last) < gap_ms)
        {
            return event;
        }
        if t.chance < 1.0 && self.rng.next_f64() >= t.chance {
            return event;
        }
        let roll = self.rng.next_f64();
        let Some((pick, text)) = conversation::pick_line(
            &t.lines,
            &self.user_facts,
            roll,
            self.last_lines.get(trigger).copied(),
        ) else {
            return event;
        };
        self.last_lines.insert(trigger.to_string(), pick);
        self.last_said_ms = Some(now_ms);
        let duration_ms = (1800 + 60 * text.chars().count() as u64).min(6000);
        event.say = Some(Say { text, duration_ms });
        event
    }

    fn react_inner(&mut self, now_ms: u64, def: &ReactionDef) -> Option<Event> {
        for (emotion, delta) in &def.emotions {
            // Names were checked against the simulation profile when the profile was loaded.
            let _ = self.sim.nudge_emotion(emotion, *delta);
        }
        if matches!(self.current.doing, Doing::Perched) {
            return None;
        }
        // Running off is her own idea, which she no longer has without the life simulation.
        if def.flee && self.life {
            return Some(self.flee(now_ms));
        }
        let x = self.position_at(now_ms);
        let duration_ms = (def.seconds * 1000.0).round().max(1.0) as u64;
        let directive = Directive::React {
            y: self.height(),
            x,
            kind: def.kind.clone(),
            start_ms: now_ms,
            duration_ms,
        };
        Some(self.set_current(Doing::Reacting, now_ms, now_ms + duration_ms, directive))
    }

    /// Tells her what the user has told her (name, home, ...), for `{name}`-style placeholders in her lines.
    pub fn set_user_facts(&mut self, facts: BTreeMap<String, String>) {
        self.user_facts = facts;
    }

    /// How she is, in plain words, for the AI's prompt: what she is doing and the feelings that stand out.
    /// Neither the brain nor the sim depends on the AI; this only produces text.
    pub fn chat_moment(&self) -> (String, Vec<String>) {
        let doing = if self.is_asleep() {
            "asleep, and has just been woken by the user talking to her".to_string()
        } else {
            match self.current.doing {
                Doing::Placed => "keeping the user company on the desktop".to_string(),
                Doing::Held => "being held up in the air by the user".to_string(),
                Doing::Falling => "falling through the air".to_string(),
                Doing::Hidden => "hiding at the edge of the screen".to_string(),
                Doing::Perched => "sitting on the title bar of a window".to_string(),
                Doing::Fleeing(_) | Doing::Retreating { .. } => {
                    "running to hide at the edge of the screen".to_string()
                }
                Doing::Reacting => "reacting to something".to_string(),
                Doing::Activity(i) => match self.activities.activities[i].kind {
                    ActivityKind::Idle => "standing around".to_string(),
                    ActivityKind::Wander => "wandering along the bottom of the screen".to_string(),
                    ActivityKind::Rest => "resting on the floor".to_string(),
                    ActivityKind::Sleep => "asleep".to_string(),
                    ActivityKind::Hideaway => "hiding at the edge of the screen".to_string(),
                },
            }
        };
        let state = self.sim.state();
        let level = |name: &str| {
            state
                .needs
                .get(name)
                .or_else(|| state.emotions.get(name))
                .copied()
        };
        let feelings = self
            .activities
            .speech
            .conversation
            .feelings
            .iter()
            // Her needs and moods mean nothing while the simulation is off.
            .filter(|_| self.life)
            .filter(|f| {
                conversation::Condition::parse(&f.when).is_some_and(|c| c.holds(level(&c.name)))
            })
            .map(|f| f.text.clone())
            .collect();
        (doing, feelings)
    }

    /// The user typed to her and she answers from her authored lines. See `chat_with`.
    pub fn chat(&mut self, now_ms: u64, text: &str) -> Option<ChatTurn> {
        self.chat_with(now_ms, text, None)
    }

    /// The user typed to her. Returns her reply and the event that shows it (as a subtitle, with a talking look when
    /// she is free to turn to the user), or `None` when the character has no conversation lines.
    ///
    /// `ai_reply` is an answer already written by an AI provider. It takes the place of the authored line; everything
    /// else (what talking does to her, waking her, the talking pose) is the same either way.
    pub fn chat_with(
        &mut self,
        now_ms: u64,
        text: &str,
        ai_reply: Option<String>,
    ) -> Option<ChatTurn> {
        self.advance_to(now_ms);
        let conv = self.activities.speech.conversation.clone();
        if conv.fallback.is_empty() {
            return None;
        }
        let was_asleep = self.is_asleep();
        let intent = conversation::match_intent(text, &conv.intents);

        let reply = if let Some(ai) = ai_reply.filter(|t| !t.trim().is_empty()) {
            ai
        } else {
            // Which lines to choose from.
            let (key, lines, unknown): (String, &Vec<String>, &[String]) = if was_asleep
                && !conv.asleep.is_empty()
            {
                ("chat.asleep".to_string(), &conv.asleep, &[])
            } else if let Some(intent) = intent {
                let state = self.sim.state();
                let level = |name: &str| {
                    state
                        .needs
                        .get(name)
                        .or_else(|| state.emotions.get(name))
                        .copied()
                };
                let mood = intent.moods.iter().find(|m| {
                    conversation::Condition::parse(&m.when).is_some_and(|c| c.holds(level(&c.name)))
                });
                (
                    format!("chat.{}", intent.id),
                    mood.map_or(&intent.lines, |m| &m.lines),
                    &intent.unknown,
                )
            } else {
                ("chat.fallback".to_string(), &conv.fallback, &[])
            };
            let roll = self.rng.next_f64();
            let avoid = self.last_lines.get(&key).copied();
            // Lines that mention something she does not know are skipped; if that leaves nothing, the intent's
            // "unknown" lines say so (and the validated data guarantees some line can always be said).
            let (pick, text) = conversation::pick_line(lines, &self.user_facts, roll, avoid)
                .or_else(|| conversation::pick_line(unknown, &self.user_facts, roll, None))
                .or_else(|| {
                    conversation::pick_line(&conv.fallback, &self.user_facts, roll, None)
                })?;
            self.last_lines.insert(key, pick);
            text
        };

        // Talking to her matters to her.
        for (need, delta) in &conv.effects.needs {
            let _ = self.sim.nudge_need(need, *delta);
        }
        let emotions = conv
            .effects
            .emotions
            .iter()
            .chain(intent.iter().flat_map(|i| i.emotions.iter()));
        for (emotion, delta) in emotions {
            let _ = self.sim.nudge_emotion(emotion, *delta);
        }

        self.last_said_ms = Some(now_ms);
        let duration_ms = (1800 + 60 * reply.chars().count() as u64).min(8000);
        let say = Say {
            text: reply.clone(),
            duration_ms,
        };
        let wake = self.activities.reactions.wake.clone();
        let talk = self.activities.reactions.talk.clone();
        let free = matches!(
            self.current.doing,
            Doing::Activity(_) | Doing::Reacting | Doing::Placed
        );
        let mut event = if was_asleep && wake.is_some() {
            wake.and_then(|def| self.react_inner(now_ms, &def))
        } else if free && let Some(def) = talk {
            for (emotion, delta) in &def.emotions {
                let _ = self.sim.nudge_emotion(emotion, *delta);
            }
            let directive = Directive::React {
                y: self.height(),
                x: self.position_at(now_ms),
                kind: def.kind.clone(),
                start_ms: now_ms,
                duration_ms,
            };
            Some(self.set_current(Doing::Reacting, now_ms, now_ms + duration_ms, directive))
        } else {
            None
        }
        .unwrap_or_else(|| Event {
            // She is busy being held, hiding or sitting on a window: she answers where she is.
            at_ms: now_ms,
            activity: self.activity_id().to_string(),
            directive: self.current.directive.clone(),
            say: None,
        });
        event.say = Some(say);
        Some(ChatTurn { reply, event })
    }

    /// She tells the user something that will not wait (a reminder is due). If she is on her feet she turns to them
    /// and waves; hiding, she comes out; held or sitting on a window, she says it where she is.
    pub fn announce(&mut self, now_ms: u64, text: &str) -> Event {
        self.advance_to(now_ms);
        if let Directive::Hide {
            side,
            hidden_x,
            peek_x,
            peeking,
            ..
        } = self.current.directive
        {
            let from_x = if peeking { peek_x } else { hidden_x };
            self.emerge(now_ms, side, from_x);
        }
        let duration_ms = (4000 + 60 * text.chars().count() as u64).min(10_000);
        let free = matches!(
            self.current.doing,
            Doing::Activity(_) | Doing::Reacting | Doing::Placed
        );
        let mut event = if free && !self.is_asleep() {
            let directive = Directive::React {
                y: self.height(),
                x: self.position_at(now_ms),
                kind: "alert".into(),
                start_ms: now_ms,
                duration_ms,
            };
            self.set_current(Doing::Reacting, now_ms, now_ms + duration_ms, directive)
        } else {
            Event {
                at_ms: now_ms,
                activity: self.activity_id().to_string(),
                directive: self.current.directive.clone(),
                say: None,
            }
        };
        self.last_said_ms = Some(now_ms);
        event.say = Some(Say {
            text: text.to_string(),
            duration_ms,
        });
        event
    }

    /// Runs to the nearer end of the floor and out of sight; arriving there she is hiding.
    fn flee(&mut self, now_ms: u64) -> Event {
        let x = self.position_at(now_ms);
        let side = self.nearer_side(x);
        let to_x = self.floor.hidden_x(side);
        let speed = self.activities.reactions.flee_speed_px_per_second;
        let millis = ((to_x - x).abs() / speed * 1000.0).ceil().max(1.0) as u64;
        let directive = Directive::GoTo {
            from_x: x,
            to_x,
            speed_px_per_s: speed,
            start_ms: now_ms,
        };
        self.set_current(Doing::Fleeing(side), now_ms, now_ms + millis, directive)
    }

    /// The pointer came near (or went away from) her hiding place.
    pub fn pointer_near(&mut self, now_ms: u64, near: bool) -> Option<Event> {
        self.advance_to(now_ms);
        match self.current.directive {
            Directive::Hide { side, peeking, .. } if peeking != near => {
                // Peeking out does not cancel a timed hiding place.
                let ends_ms = self.current.ends_ms;
                let event = self.hide(now_ms, side, near);
                self.current.ends_ms = ends_ms;
                Some(event)
            }
            _ => None,
        }
    }

    /// If the Stage went away while she was being held, nobody is holding her any more: she drops.
    pub fn release_if_held(&mut self, now_ms: u64) -> Option<Event> {
        match self.current.directive {
            Directive::Held { x } => Some(if self.has_gravity() {
                self.drop_at(now_ms, x, 0.0)
            } else {
                let (x, y) = self.held_from;
                self.place(now_ms, x, x, y)
            }),
            _ => None,
        }
    }

    // ----- internals -----

    /// The sim contexts that apply to what she is doing now.
    fn contexts_for(activities: &ActivitiesProfile, doing: Doing) -> Vec<&str> {
        match doing {
            Doing::Activity(i) => &activities.activities[i].contexts,
            Doing::Placed => &activities.states.perched.contexts,
            Doing::Held => &activities.states.held.contexts,
            Doing::Falling => &activities.states.falling.contexts,
            Doing::Hidden => &activities.states.hidden.contexts,
            Doing::Perched => &activities.states.perched.contexts,
            Doing::Reacting => &activities.states.reacting.contexts,
            Doing::Fleeing(_) => &activities.states.fleeing.contexts,
            Doing::Retreating { index, .. } => &activities.activities[index].contexts,
        }
        .iter()
        .map(String::as_str)
        .collect()
    }

    fn run_sim_until(&mut self, target_ms: u64) {
        let now = self.now_ms();
        if target_ms <= now {
            return;
        }
        let contexts = Self::contexts_for(&self.activities, self.current.doing);
        let _ = self.sim.advance(&contexts, target_ms - now);
    }

    /// The first moment before `until_ms` at which a need crosses a wake threshold, if any. Looks ahead on a copy,
    /// so the real simulation is not touched.
    fn first_wake_crossing(&self, until_ms: u64) -> Option<u64> {
        let now = self.now_ms();
        if until_ms <= now || self.activities.wake_on.is_empty() {
            return None;
        }
        let mut probe = self.sim.clone();
        probe
            .advance(
                &Self::contexts_for(&self.activities, self.current.doing),
                until_ms - now,
            )
            .into_iter()
            .filter(|c| {
                c.at_ms > now
                    && self
                        .last_wake_ms
                        .is_none_or(|w| c.at_ms > w + WAKE_REARM_MS)
                    && self.activities.wakes(c)
            })
            .map(|c| c.at_ms)
            .min()
    }

    /// Picks the next activity at `now_ms`, standing at `x`, and makes it current.
    fn choose_next(&mut self, now_ms: u64, x: f64) -> Event {
        if !self.life {
            let y = self.height();
            return self.place(now_ms, x, x, y);
        }
        let event = self.choose_next_inner(now_ms, x);
        let trigger = format!("start.{}", event.activity);
        self.speak(now_ms, &trigger, event)
    }

    fn choose_next_inner(&mut self, now_ms: u64, x: f64) -> Event {
        let acts = &self.activities.activities;
        let needs = &self.sim.state().needs;

        // Work out which activities are possible right now. A wander also picks its destination here, because
        // "is there anywhere to go?" decides whether it is possible at all.
        let mut options: Vec<(usize, f64, Option<f64>)> = Vec::new(); // (index, utility, destination)
        for (i, a) in acts.iter().enumerate() {
            let destination = match a.kind {
                ActivityKind::Idle | ActivityKind::Rest | ActivityKind::Sleep => None,
                // Hiding needs a floor wide enough to be worth walking across.
                ActivityKind::Hideaway
                    if self.floor.max_x - self.floor.min_x < 2.0 * EDGE_ZONE_PX =>
                {
                    continue;
                }
                ActivityKind::Hideaway => None,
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
        let mut doing = Doing::Activity(index);
        let (ends_ms, directive) = match def.kind {
            ActivityKind::Hideaway => {
                let [lo, hi] = def.duration_seconds.unwrap_or([60.0, 120.0]);
                let stay_ms = (self.rng.range(lo, hi) * 1000.0).round().max(1.0) as u64;
                let side = self.nearer_side(x);
                let to_x = self.floor.hidden_x(side);
                let speed = def.speed_px_per_second.unwrap_or(100.0);
                let millis = ((to_x - x).abs() / speed * 1000.0).ceil().max(1.0) as u64;
                doing = Doing::Retreating {
                    index,
                    side,
                    stay_ms,
                };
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
            ActivityKind::Idle => {
                let [lo, hi] = def.duration_seconds.unwrap_or([5.0, 10.0]);
                let seconds = self.rng.range(lo, hi);
                (
                    now_ms + (seconds * 1000.0).round().max(1.0) as u64,
                    Directive::Stand { x },
                )
            }
            ActivityKind::Rest | ActivityKind::Sleep => {
                let [lo, hi] = def.duration_seconds.unwrap_or([60.0, 120.0]);
                let seconds = self.rng.range(lo, hi);
                let pose = if def.kind == ActivityKind::Sleep {
                    SettlePose::Sleep
                } else {
                    SettlePose::Sit
                };
                (
                    now_ms + (seconds * 1000.0).round().max(1.0) as u64,
                    Directive::Settle { x, pose },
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
        self.set_current(doing, now_ms, ends_ms, directive)
    }

    /// Which end of the floor is closer to `x`.
    fn nearer_side(&self, x: f64) -> Side {
        if x - self.floor.min_x <= self.floor.max_x - x {
            Side::Left
        } else {
            Side::Right
        }
    }

    fn set_current(
        &mut self,
        doing: Doing,
        now_ms: u64,
        ends_ms: u64,
        directive: Directive,
    ) -> Event {
        self.current = Current {
            doing,
            started_ms: now_ms,
            ends_ms,
            directive: directive.clone(),
        };
        Event {
            at_ms: now_ms,
            activity: self.activity_id().to_string(),
            directive,
            say: None,
        }
    }

    /// She touched down at `x`, at height `y`. On a window edge she sits there. On the floor, near either end of
    /// it she goes to hide; otherwise she stands up.
    fn land(&mut self, now_ms: u64, x: f64, y: f64) -> Event {
        if y > LANDED_PX {
            let seat = self
                .perches
                .iter()
                .find(|p| (p.y - y).abs() <= 1.0 && p.holds(x));
            return match seat {
                Some(p) => {
                    let directive = Directive::Perch {
                        window_id: p.id,
                        rel_x: x - p.left,
                        x,
                        y: p.y,
                    };
                    self.set_current(Doing::Perched, now_ms, u64::MAX, directive)
                }
                // The window moved or went away while she fell: carry on falling from here.
                None => self.fall(now_ms, x, y),
            };
        }
        if x < self.floor.min_x - EDGE_ZONE_PX {
            return self.hide(now_ms, Side::Left, false);
        }
        if x > self.floor.max_x + EDGE_ZONE_PX {
            return self.hide(now_ms, Side::Right, false);
        }
        let x = x.clamp(self.floor.min_x, self.floor.max_x);
        self.choose_next(now_ms, x)
    }

    /// Hides at the edge for `stay_ms`, then comes back out by herself.
    fn hide_for(&mut self, now_ms: u64, side: Side, stay_ms: u64) -> Event {
        let event = self.hide(now_ms, side, false);
        self.current.ends_ms = now_ms + stay_ms;
        event
    }

    /// A fall that ended on the floor can shake her up. `landed` is what she would do next without it.
    fn after_landing(&mut self, now_ms: u64, fall_px: f64, landed: Event) -> Event {
        if !matches!(self.current.doing, Doing::Activity(_) | Doing::Placed) {
            return landed; // she hid, or sits on a window: no reaction
        }
        let def = self
            .activities
            .reactions
            .landing
            .iter()
            .filter(|d| d.min_fall_px.is_some_and(|p| fall_px >= p))
            .max_by(|a, b| {
                a.min_fall_px
                    .partial_cmp(&b.min_fall_px)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned();
        match def {
            Some(def) => self.react(now_ms, &def).unwrap_or(landed),
            None => landed,
        }
    }

    fn hide(&mut self, now_ms: u64, side: Side, peeking: bool) -> Event {
        let y = self.height();
        self.hide_at(now_ms, side, peeking, y)
    }

    fn hide_at(&mut self, now_ms: u64, side: Side, peeking: bool, y: f64) -> Event {
        let directive = Directive::Hide {
            y,
            side,
            hidden_x: self.floor.hidden_x(side),
            peek_x: self.floor.peek_x(side),
            peeking,
        };
        self.set_current(Doing::Hidden, now_ms, u64::MAX, directive)
    }

    /// Comes out of hiding: walks in from the edge. Uses the first wander activity's speed.
    fn emerge(&mut self, now_ms: u64, side: Side, from_x: f64) -> Event {
        if !self.life {
            // Glides out to just inside the edge, at the same height.
            let x = match side {
                Side::Left => (self.floor.min_x + EMERGE_DISTANCE_PX.0).min(self.floor.max_x),
                Side::Right => (self.floor.max_x - EMERGE_DISTANCE_PX.0).max(self.floor.min_x),
            };
            let y = self.height();
            let event = self.place(now_ms, from_x, x, y);
            return self.speak(now_ms, "emerge", event);
        }
        let event = self.emerge_inner(now_ms, side, from_x);
        self.speak(now_ms, "emerge", event)
    }

    fn emerge_inner(&mut self, now_ms: u64, side: Side, from_x: f64) -> Event {
        let wander = self
            .activities
            .activities
            .iter()
            .position(|a| a.kind == ActivityKind::Wander);
        let speed = wander
            .and_then(|i| self.activities.activities[i].speed_px_per_second)
            .unwrap_or(100.0);
        let inward = self.rng.range(EMERGE_DISTANCE_PX.0, EMERGE_DISTANCE_PX.1);
        let to_x = match side {
            Side::Left => (self.floor.min_x + inward).min(self.floor.max_x),
            Side::Right => (self.floor.max_x - inward).max(self.floor.min_x),
        };
        let Some(index) = wander else {
            return self.choose_next(now_ms, to_x);
        };
        let millis = ((to_x - from_x).abs() / speed * 1000.0).ceil().max(1.0) as u64;
        self.previous = Some(index);
        let directive = Directive::GoTo {
            from_x,
            to_x,
            speed_px_per_s: speed,
            start_ms: now_ms,
        };
        self.set_current(Doing::Activity(index), now_ms, now_ms + millis, directive)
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
