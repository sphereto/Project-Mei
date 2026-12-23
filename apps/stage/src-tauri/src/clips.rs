//! The user's animation clips: `.vrma` files in an `animations` folder next to the settings, one per slot, named
//! after it (`idle.stretch.vrma`). The page asks by slot name only, so it can never name any other file.

use crate::engine::SettingsFile;
use std::path::PathBuf;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager};

/// The slots a clip can fill. The renderer has the same list (`packages/stage/src/clips.ts`).
const SLOTS: [&str; 10] = [
    "idle.stand",
    "idle.look_around",
    "idle.shift_weight",
    "idle.stretch",
    "idle.tilt_head",
    "reaction.pat",
    "reaction.poke",
    "reaction.alert",
    "sit.edge",
    "held.dangle",
];
/// Far more than any clip needs; a bigger file is a mistake.
const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// Where clips go. `None` in a run that keeps nothing on disk.
pub fn folder(app: &AppHandle) -> Option<PathBuf> {
    let settings = app.state::<SettingsFile>();
    Some(settings.0.as_deref()?.parent()?.join("animations"))
}

/// The slots that have a file.
pub fn found(app: &AppHandle) -> Vec<&'static str> {
    let Some(dir) = folder(app) else {
        return Vec::new();
    };
    SLOTS
        .into_iter()
        .filter(|slot| dir.join(format!("{slot}.vrma")).is_file())
        .collect()
}

#[tauri::command]
pub fn list_animations(app: AppHandle) -> Vec<&'static str> {
    found(&app)
}

#[tauri::command]
pub fn read_animation(app: AppHandle, slot: String) -> Result<Response, String> {
    if !SLOTS.contains(&slot.as_str()) {
        return Err(format!("unknown slot '{slot}'"));
    }
    let path = folder(&app)
        .ok_or("this run has no clips folder")?
        .join(format!("{slot}.vrma"));
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err("the file is larger than 20 MB".into());
    }
    std::fs::read(&path)
        .map(Response::new)
        .map_err(|e| e.to_string())
}
