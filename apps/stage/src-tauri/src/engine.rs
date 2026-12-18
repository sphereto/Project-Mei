//! The engine thread: owns the brain, sleeps until she next needs to decide something, and tells the Stage
//! what she is doing. It keeps running when the Stage window is closed (ADR-0003: the engine is authoritative,
//! the Stage is only her body).
//!
//! There is no polling. The thread waits on a channel with a timeout equal to "time until the brain's next
//! deadline", so it wakes up exactly when something changes or when the Stage asks for something.

use brain::{ActivitiesProfile, BodyView, Brain, Floor};
use sim::SimProfile;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

// The default character's data is baked into the program for now. Loading characters from disk comes with the
// character pack work (ADR-0032).
const SIM_JSON: &str = include_str!("../../../../characters/default-maid/profile/simulation.json");
const ACTIVITIES_JSON: &str =
    include_str!("../../../../characters/default-maid/profile/activities.json");

/// What the rest of the app can ask the engine to do.
enum Command {
    /// A Stage came up (or was resized) and reports how much floor it has. Answer with where she is.
    Attach {
        floor: Floor,
        reply: Sender<BodyView>,
    },
}

/// A handle for talking to the engine thread. Cheap to share between threads.
pub struct EngineHandle {
    commands: Sender<Command>,
}

impl EngineHandle {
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
    let floor = Floor {
        min_x: 0.0,
        max_x: 1600.0,
    };
    let (mut brain, _first) = Brain::new(sim_profile, activities, seed, floor);
    let (commands, inbox) = mpsc::channel();

    thread::Builder::new()
        .name("engine".into())
        .spawn(move || run(&mut brain, &inbox, &app))
        .map_err(|e| e.to_string())?;
    if crate::logging() {
        eprintln!("[engine] started (seed {seed})");
    }
    Ok(EngineHandle { commands })
}

fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}

fn run(brain: &mut Brain, inbox: &Receiver<Command>, app: &AppHandle) {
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

        if let Some(Command::Attach { floor, reply }) = command {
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
    }
}
