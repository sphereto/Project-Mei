//! The engine thread: owns the brain, sleeps until she next needs to decide something, and tells the Stage
//! what she is doing. It keeps running when the Stage window is closed (ADR-0003: the engine is authoritative,
//! the Stage is only her body).
//!
//! There is no polling. The thread waits on a channel with a timeout equal to "time until the brain's next
//! deadline", so it wakes up exactly when something changes or when the Stage asks for something.

use brain::{ActivitiesProfile, BodyView, Brain, Floor, Perch};
use sim::SimProfile;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

// The default character's data is baked into the program for now. Loading characters from disk comes with the
// character pack work (ADR-0032).
const SIM_JSON: &str = include_str!("../../../../characters/default-maid/profile/simulation.json");
const ACTIVITIES_JSON: &str =
    include_str!("../../../../characters/default-maid/profile/activities.json");

/// What the Stage reports about the user's hands on her. Positions are Stage pixels; `y` is height above the floor.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BodyEvent {
    /// The user picked her up (pressed on her and moved far enough to count as a drag).
    Grab { x: f64 },
    /// The user let go.
    Drop { x: f64, y: f64 },
    /// A press on her that did not turn into a drag.
    Poke,
    /// The pointer came within peeking distance of her (or left it again).
    PointerNear { near: bool },
}

/// What the rest of the app can ask the engine to do.
enum Command {
    Body(BodyEvent),
    /// The window edges she could sit on changed.
    Surfaces(Vec<Perch>),
    /// A Stage came up (or was resized) and reports how much floor it has. Answer with where she is.
    Attach {
        floor: Floor,
        reply: Sender<BodyView>,
    },
}

/// A handle for talking to the engine thread. Cheap to share between threads.
pub struct EngineHandle {
    commands: Sender<Command>,
    /// Set by the engine thread while the windows matter (she is held, falling or sitting on one). The window
    /// watcher looks often while this is set and rarely otherwise.
    fast_surfaces: Arc<AtomicBool>,
}

impl EngineHandle {
    /// Passes on the current window edges. Does not wait.
    pub fn set_surfaces(&self, perches: Vec<Perch>) {
        let _ = self.commands.send(Command::Surfaces(perches));
    }

    pub fn wants_fast_surfaces(&self) -> bool {
        self.fast_surfaces.load(Ordering::Relaxed)
    }

    /// Passes on something the user did to her. Does not wait: the answer arrives as an `engine-event`.
    pub fn body_event(&self, event: BodyEvent) -> Result<(), String> {
        self.commands
            .send(Command::Body(event))
            .map_err(|_| "the engine has stopped".to_string())
    }

    /// Reports the floor and returns the body's current state. Blocks for a moment while the engine thread answers.
    pub fn attach(&self, floor: Floor) -> Result<BodyView, String> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .send(Command::Attach { floor, reply })
            .map_err(|_| "the engine has stopped".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the engine did not answer".to_string())
    }
}

/// Starts the engine thread. Fails (with a readable message) if the character data does not validate.
pub fn spawn(app: AppHandle) -> Result<EngineHandle, String> {
    let sim_profile = SimProfile::from_json(SIM_JSON).map_err(|e| e.to_string())?;
    let activities =
        ActivitiesProfile::from_json(ACTIVITIES_JSON, &sim_profile).map_err(|e| e.to_string())?;
    let seed = std::env::var("COMPANION_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(clock_seed);
    // Until a Stage reports the real screen, assume a common one. The first attach replaces it.
    let floor = Floor::new(0.0, 1600.0);
    let (mut brain, _first) = Brain::new(sim_profile, activities, seed, floor);
    let (commands, inbox) = mpsc::channel();
    let fast_surfaces = Arc::new(AtomicBool::new(false));
    let fast_for_thread = fast_surfaces.clone();

    thread::Builder::new()
        .name("engine".into())
        .spawn(move || run(&mut brain, &inbox, &app, &fast_for_thread))
        .map_err(|e| e.to_string())?;
    if crate::logging() {
        eprintln!("[engine] started (seed {seed})");
    }
    Ok(EngineHandle {
        commands,
        fast_surfaces,
    })
}

fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}

fn run(brain: &mut Brain, inbox: &Receiver<Command>, app: &AppHandle, fast_surfaces: &AtomicBool) {
    // Engine time is milliseconds since this program started. (Saving and restoring a life comes with the store.)
    let started = Instant::now();
    let now_ms = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    loop {
        let wait = brain.next_deadline_ms().saturating_sub(now_ms());
        let command = match inbox.recv_timeout(Duration::from_millis(wait)) {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return, // the app is shutting down
        };

        // Whatever woke us, first catch up to the present and tell the Stage what she started doing meanwhile.
        for event in brain.advance_to(now_ms()) {
            if crate::logging() {
                eprintln!("[engine] {} -> {:?}", event.activity, event.directive);
            }
            // With no Stage window this goes nowhere, which is fine: the next attach reports the current state.
            let _ = app.emit("engine-event", event);
        }

        if let Some(Command::Body(body)) = command {
            let now = now_ms();
            let event = match body {
                BodyEvent::Grab { x } => Some(brain.grab(now, x)),
                BodyEvent::Drop { x, y } => Some(brain.drop_at(now, x, y)),
                BodyEvent::Poke => brain.poke(now),
                BodyEvent::PointerNear { near } => brain.pointer_near(now, near),
            };
            if let Some(event) = event {
                if crate::logging() {
                    eprintln!(
                        "[engine] {body:?}: {} -> {:?}",
                        event.activity, event.directive
                    );
                }
                let _ = app.emit("engine-event", event);
            }
        } else if let Some(Command::Surfaces(perches)) = command {
            for event in brain.set_surfaces(now_ms(), perches) {
                if crate::logging() {
                    eprintln!(
                        "[engine] windows changed: {} -> {:?}",
                        event.activity, event.directive
                    );
                }
                let _ = app.emit("engine-event", event);
            }
        } else if let Some(Command::Attach { floor, reply }) = command {
            // A new Stage means nobody is holding her any more.
            if let Some(event) = brain.release_if_held(now_ms()) {
                let _ = app.emit("engine-event", event);
            }
            if let Some(event) = brain.set_floor(floor) {
                if crate::logging() {
                    eprintln!(
                        "[engine] floor {:.0}..{:.0}; {} -> {:?}",
                        floor.min_x, floor.max_x, event.activity, event.directive
                    );
                }
            }
            let _ = reply.send(brain.view());
        }
        fast_surfaces.store(brain.wants_fast_surfaces(), Ordering::Relaxed);
    }
}
