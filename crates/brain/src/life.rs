//! Saving and loading her life, so that closing the program does not make her forget.
//!
//! A saved life is one small JSON file: the brain's snapshot, when it was saved (wall-clock, so the next start knows
//! how long she was alone) and the list of activity ids it was made with. If the character's activities changed
//! since, or the file is damaged, it is moved aside (never deleted) and she starts a new life; migrating old saves
//! comes later, when there is something worth keeping across versions.
//!
//! Everything here is plain files and numbers: no clocks are read (the host passes the time in), so it is testable.

use crate::{ActivitiesProfile, Brain, BrainSnapshot};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Bumped when the saved format changes in a way old files cannot be read.
pub const VERSION: u32 = 1;

/// Time away is capped: after two weeks, a longer absence makes no difference to her.
pub const MAX_AWAY_MS: u64 = 14 * 24 * 60 * 60 * 1000;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifeFile {
    pub version: u32,
    /// Milliseconds since 1970 when this was written.
    pub saved_at_unix_ms: u64,
    pub activity_ids: Vec<String>,
    pub brain: BrainSnapshot,
}

#[derive(Debug)]
pub enum Loaded {
    /// No saved life: this is her first time.
    Fresh,
    /// A saved life that fits the current character.
    Resumed(Box<LifeFile>),
    /// There was a file but it could not be used; it was moved to `moved_to` and she starts anew.
    Discarded { reason: String, moved_to: PathBuf },
}

fn activity_ids(activities: &ActivitiesProfile) -> Vec<String> {
    activities.activities.iter().map(|a| a.id.clone()).collect()
}

/// Writes the life next to `path` first and then renames it into place, so a crash mid-write cannot leave a
/// half-written file behind.
pub fn save(
    path: &Path,
    brain: &Brain,
    activities: &ActivitiesProfile,
    unix_ms: u64,
) -> io::Result<()> {
    let file = LifeFile {
        version: VERSION,
        saved_at_unix_ms: unix_ms,
        activity_ids: activity_ids(activities),
        brain: brain.snapshot(),
    };
    let text = serde_json::to_string(&file).map_err(io::Error::other)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

/// Reads the saved life, if there is one that fits `activities`.
pub fn load(path: &Path, activities: &ActivitiesProfile) -> Loaded {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Loaded::Fresh,
        Err(e) => return set_aside(path, format!("cannot read it: {e}")),
    };
    let file: LifeFile = match serde_json::from_str(&text) {
        Ok(file) => file,
        Err(e) => return set_aside(path, format!("not a life file: {e}")),
    };
    if file.version != VERSION {
        return set_aside(
            path,
            format!(
                "saved by format version {}, this is {VERSION}",
                file.version
            ),
        );
    }
    if file.activity_ids != activity_ids(activities) {
        return set_aside(
            path,
            "her activities have changed since it was saved".into(),
        );
    }
    Loaded::Resumed(Box::new(file))
}

fn set_aside(path: &Path, reason: String) -> Loaded {
    let moved_to = path.with_extension("json.bad");
    // Best effort: if even the move fails there is nothing more to do, she starts anew either way.
    let _ = fs::rename(path, &moved_to);
    Loaded::Discarded { reason, moved_to }
}

/// How long she was alone, from the saved and the current wall-clock time. A clock that went backwards counts as no
/// time at all, and very long absences are capped.
pub fn away_ms(saved_at_unix_ms: u64, now_unix_ms: u64) -> u64 {
    now_unix_ms
        .saturating_sub(saved_at_unix_ms)
        .min(MAX_AWAY_MS)
}
