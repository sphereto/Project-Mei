//! Pure logic for the transparent Stage window (ADR-0007, `docs/architecture/windowing-and-overlay.md`).
//!
//! The Stage is a monitor-sized transparent window. Most of it is empty, so mouse input must fall through to
//! the apps underneath, except where the character is. This crate decides *when* the window should accept the
//! mouse. It knows nothing about Tauri or Windows, so it is tested on any machine; the app feeds it the cursor
//! position and applies its answer.
//!
//! All coordinates are logical (CSS) pixels relative to the top-left corner of the Stage window.

use serde::{Deserialize, Serialize};

/// A clickable region of the character, published by the renderer every time she moves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Shape {
    Circle {
        x: f64,
        y: f64,
        r: f64,
    },
    /// A line segment from (ax, ay) to (bx, by) thickened by radius `r`. Good for limbs and torso.
    Capsule {
        ax: f64,
        ay: f64,
        bx: f64,
        by: f64,
        r: f64,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
}

impl Shape {
    /// Distance from the point to the shape's edge; 0 when the point is inside.
    pub fn distance(&self, px: f64, py: f64) -> f64 {
        match *self {
            Shape::Circle { x, y, r } => ((px - x).hypot(py - y) - r).max(0.0),
            Shape::Capsule { ax, ay, bx, by, r } => {
                (distance_to_segment(px, py, ax, ay, bx, by) - r).max(0.0)
            }
            Shape::Rect { x, y, w, h } => {
                let dx = (x - px).max(0.0).max(px - (x + w));
                let dy = (y - py).max(0.0).max(py - (y + h));
                dx.hypot(dy)
            }
        }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        self.distance(px, py) == 0.0
    }
}

fn distance_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let (dx, dy) = (bx - ax, by - ay);
    let length_squared = dx * dx + dy * dy;
    if length_squared == 0.0 {
        return (px - ax).hypot(py - ay);
    }
    // How far along the segment the closest point lies, kept between its two ends.
    let along = (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0);
    (px - (ax + along * dx)).hypot(py - (ay + along * dy))
}

/// The set of shapes that currently count as "her".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HitMap {
    shapes: Vec<Shape>,
}

impl HitMap {
    pub fn new(shapes: Vec<Shape>) -> HitMap {
        HitMap { shapes }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        self.shapes.iter().any(|s| s.contains(x, y))
    }

    /// Distance to the nearest shape, or infinity if there are none.
    pub fn distance(&self, x: f64, y: f64) -> f64 {
        self.shapes
            .iter()
            .map(|s| s.distance(x, y))
            .fold(f64::INFINITY, f64::min)
    }
}

/// Whether the Stage window currently receives mouse input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Input falls through to whatever is underneath.
    Passthrough,
    /// The cursor is on her; the window takes input.
    Interactive,
    /// A mouse button went down on her; stays interactive until it is released, even if the cursor leaves.
    Engaged,
}

/// How long the cursor may be off her before the window goes back to pass-through. Prevents flicker at edges.
pub const LEAVE_GRACE_MS: u64 = 150;

/// The click-through state machine:
///
/// ```text
/// Passthrough --cursor on her--------------------------> Interactive
/// Interactive --off her for 150 ms, no button down-----> Passthrough
/// Interactive --button down on her---------------------> Engaged
/// Engaged     --button released-------------------------> Interactive (then the grace timer applies)
/// ```
#[derive(Debug, Clone)]
pub struct ClickThrough {
    mode: Mode,
    /// When the cursor was first seen off her while Interactive.
    off_since_ms: Option<u64>,
}

impl Default for ClickThrough {
    fn default() -> Self {
        ClickThrough::new()
    }
}

impl ClickThrough {
    pub fn new() -> ClickThrough {
        ClickThrough {
            mode: Mode::Passthrough,
            off_since_ms: None,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// True when the OS window should ignore the mouse.
    pub fn ignores_cursor(&self) -> bool {
        self.mode == Mode::Passthrough
    }

    /// Feeds one cursor sample. Returns `Some(ignore)` only when the OS flag must change, so the caller makes
    /// the (comparatively expensive) window call only on transitions.
    pub fn update(&mut self, now_ms: u64, over_her: bool, button_down: bool) -> Option<bool> {
        let before = self.ignores_cursor();
        match self.mode {
            Mode::Passthrough => {
                if over_her {
                    self.mode = Mode::Interactive;
                    self.off_since_ms = None;
                }
            }
            Mode::Interactive => {
                if over_her {
                    self.off_since_ms = None;
                    if button_down {
                        self.mode = Mode::Engaged;
                    }
                } else {
                    let since = *self.off_since_ms.get_or_insert(now_ms);
                    if !button_down && now_ms.saturating_sub(since) >= LEAVE_GRACE_MS {
                        self.mode = Mode::Passthrough;
                        self.off_since_ms = None;
                    }
                }
            }
            Mode::Engaged => {
                if !button_down {
                    self.mode = Mode::Interactive;
                    // Start the grace timer now if the cursor ended up off her.
                    self.off_since_ms = if over_her { None } else { Some(now_ms) };
                }
            }
        }
        let after = self.ignores_cursor();
        (before != after).then_some(after)
    }
}

/// How often to sample the global cursor: often when it matters, rarely when it does not.
/// `distance` is the distance in pixels from the cursor to the nearest part of her.
pub fn sample_interval_ms(distance: f64, mode: Mode, hidden: bool) -> u64 {
    if hidden {
        return 500;
    }
    if mode != Mode::Passthrough || distance <= 150.0 {
        8 // about 120 Hz
    } else if distance <= 600.0 {
        33 // about 30 Hz
    } else {
        66 // about 15 Hz
    }
}

/// What is in front of the desktop, as reported by the platform layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForegroundState {
    Normal,
    /// A full-screen app (video, game, presentation).
    Fullscreen,
}

/// She hides while something else owns the whole screen.
pub fn should_hide(state: ForegroundState) -> bool {
    state != ForegroundState::Normal
}

#[cfg(test)]
mod tests;
