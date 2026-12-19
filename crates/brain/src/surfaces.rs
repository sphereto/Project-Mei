//! Places she can sit: the top edges of windows.
//!
//! Input is a list of window rectangles in Stage pixels (origin at the top-left of the Stage window, y growing
//! downward), in z-order with the front-most window first. Output is the *visible* parts of each window's top edge
//! (the parts no other window covers), expressed the way the brain thinks: as a height above the floor line.
//! Only rectangles are used. No titles, no process names, nothing about what is in the windows.

use serde::{Deserialize, Serialize};

/// A window's outline in Stage pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowRect {
    /// An identifier that stays the same while the window exists (the window handle on Windows).
    pub id: u64,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// Has a title bar. Only these can be sat on, but every window hides what is behind it.
    pub has_title_bar: bool,
}

/// The top edge of one window, as a place to sit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Perch {
    pub id: u64,
    /// The window's left and right edges (she keeps her distance from the left edge when the window moves).
    pub left: f64,
    pub right: f64,
    /// Height of the edge above the floor line.
    pub y: f64,
    /// The parts of the edge that nothing covers, as `[from_x, to_x]` pairs, left to right.
    pub visible: Vec<[f64; 2]>,
}

impl Perch {
    /// Can she sit at `x`? She needs the spot itself to be uncovered, with a little room either side.
    pub fn holds(&self, x: f64) -> bool {
        self.visible
            .iter()
            .any(|[a, b]| x >= *a + SEAT_MARGIN_PX && x <= *b - SEAT_MARGIN_PX)
    }
}

/// How close to the end of an uncovered stretch she may sit.
pub const SEAT_MARGIN_PX: f64 = 30.0;
/// Windows narrower than this are not worth sitting on.
const MIN_WIDTH_PX: f64 = 160.0;
/// Uncovered stretches shorter than this are dropped.
const MIN_VISIBLE_PX: f64 = 100.0;
/// A window edge lower than this above the floor is not worth a separate perch.
const MIN_HEIGHT_ABOVE_FLOOR_PX: f64 = 40.0;
/// Her head must fit on screen when she sits: edges closer than this to the top of the screen are skipped.
const MIN_HEADROOM_PX: f64 = 230.0;

/// Works out the perches for a Stage of `stage_width` by `stage_height` whose floor line is `floor_margin` above
/// the bottom. `windows` runs from the front-most window to the back-most.
pub fn perches(
    windows: &[WindowRect],
    stage_width: f64,
    stage_height: f64,
    floor_margin: f64,
) -> Vec<Perch> {
    let floor_line = stage_height - floor_margin;
    let mut result = Vec::new();
    for (index, window) in windows.iter().enumerate() {
        if !window.has_title_bar || window.right - window.left < MIN_WIDTH_PX {
            continue;
        }
        let height_above_floor = floor_line - window.top;
        if height_above_floor < MIN_HEIGHT_ABOVE_FLOOR_PX || window.top < MIN_HEADROOM_PX {
            continue;
        }
        // Start with the whole edge (inside the screen), then cut out what windows in front cover.
        let mut pieces = vec![[window.left.max(0.0), window.right.min(stage_width)]];
        for front in &windows[..index] {
            if front.top <= window.top && window.top < front.bottom {
                pieces = pieces
                    .into_iter()
                    .flat_map(|piece| subtract(piece, [front.left, front.right]))
                    .collect();
            }
        }
        pieces.retain(|[a, b]| b - a >= MIN_VISIBLE_PX);
        if !pieces.is_empty() {
            result.push(Perch {
                id: window.id,
                left: window.left,
                right: window.right,
                y: height_above_floor,
                visible: pieces,
            });
        }
    }
    result
}

/// `piece` with `cut` removed: zero, one or two pieces.
fn subtract(piece: [f64; 2], cut: [f64; 2]) -> Vec<[f64; 2]> {
    let [a, b] = piece;
    let [c, d] = cut;
    if d <= a || c >= b {
        return vec![piece];
    }
    let mut out = Vec::new();
    if c > a {
        out.push([a, c]);
    }
    if d < b {
        out.push([d, b]);
    }
    out
}

/// The highest perch at or below `from_y` that has room for her at `x`. Used to decide where a falling her lands.
pub fn landing(perches: &[Perch], x: f64, from_y: f64) -> Option<&Perch> {
    perches
        .iter()
        .filter(|p| p.y <= from_y + 1.0 && p.holds(x))
        .max_by(|a, b| a.y.total_cmp(&b.y))
}

#[cfg(test)]
pub(crate) fn subtract_for_test(piece: [f64; 2], cut: [f64; 2]) -> Vec<[f64; 2]> {
    subtract(piece, cut)
}
