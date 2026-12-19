//! Watches the windows on the desktop and turns them into places she can sit (Slice 3c).
//!
//! Runs for as long as the Stage window exists. It looks often (20 times a second) while the engine says the windows
//! matter (she is held, falling or sitting on one) and rarely (twice a second) otherwise. Only rectangles are read.

use crate::engine::EngineHandle;
use brain::Perch;
use brain::surfaces::{WindowRect, perches};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const FAST: Duration = Duration::from_millis(50);
const SLOW: Duration = Duration::from_millis(500);

/// The latest perches, so a Stage that has just started can ask for them.
#[derive(Default)]
pub struct SurfacesState {
    latest: Mutex<Vec<Perch>>,
}

impl SurfacesState {
    pub fn latest(&self) -> Vec<Perch> {
        self.latest
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    fn set(&self, perches: Vec<Perch>) {
        *self.latest.lock().unwrap_or_else(|p| p.into_inner()) = perches;
    }
}

pub fn run(window: WebviewWindow, app: AppHandle, alive: Arc<AtomicBool>) {
    let mut geometry = crate::read_geometry(&window);
    let mut stage_size = stage_size_css(&window, geometry.scale);
    let mut last_geometry_check = Instant::now();
    let mut last: Option<Vec<Perch>> = None;

    while alive.load(Ordering::SeqCst) {
        // Monitor or resolution changes: re-read where the Stage is, once a second.
        if last_geometry_check.elapsed() >= Duration::from_secs(1) {
            last_geometry_check = Instant::now();
            geometry = crate::read_geometry(&window);
            let size = stage_size_css(&window, geometry.scale);
            if size != stage_size && crate::logging() {
                eprintln!(
                    "[windows] stage size {:.0} x {:.0} (scale {})",
                    size.0, size.1, geometry.scale
                );
            }
            stage_size = size;
        }

        let rects = to_stage_pixels(&geometry, platform_win::top_level_windows());
        let found = perches(&rects, stage_size.0, stage_size.1, crate::FLOOR_MARGIN_PX);
        if last.as_ref() != Some(&found) {
            app.state::<SurfacesState>().set(found.clone());
            let _ = app.emit("surfaces", &found);
            app.state::<EngineHandle>().set_surfaces(found.clone());
            if crate::logging() {
                eprintln!(
                    "[windows] {} perches: {:?}",
                    found.len(),
                    found.iter().map(|p| (p.id, p.y)).collect::<Vec<_>>()
                );
            }
            last = Some(found);
        }

        let fast = app.state::<EngineHandle>().wants_fast_surfaces();
        thread::sleep(if fast { FAST } else { SLOW });
    }

    // The Stage is gone, so there is no screen to sit on any more.
    app.state::<SurfacesState>().set(Vec::new());
    app.state::<EngineHandle>().set_surfaces(Vec::new());
}

/// The Stage's size in CSS pixels (physical pixels divided by the display scale). The Stage is created to cover its
/// monitor (one pixel shorter, see `create_stage`), so the monitor's size is used; asking the window itself can
/// report the size it had before it was resized.
fn stage_size_css(window: &WebviewWindow, scale: f64) -> (f64, f64) {
    let (width, height) = match window.current_monitor() {
        Ok(Some(monitor)) => (
            monitor.size().width,
            monitor.size().height.saturating_sub(1),
        ),
        _ => {
            let size = window.inner_size().unwrap_or_default();
            (size.width, size.height)
        }
    };
    (f64::from(width) / scale, f64::from(height) / scale)
}

/// Screen pixels to Stage pixels: relative to the Stage's top-left corner, divided by the display scale.
fn to_stage_pixels(
    geometry: &crate::WindowGeometry,
    windows: Vec<platform_win::ScreenWindow>,
) -> Vec<WindowRect> {
    let scale = geometry.scale;
    windows
        .into_iter()
        .map(|w| WindowRect {
            id: w.id,
            left: (f64::from(w.left) - geometry.origin_x) / scale,
            top: (f64::from(w.top) - geometry.origin_y) / scale,
            right: (f64::from(w.right) - geometry.origin_x) / scale,
            bottom: (f64::from(w.bottom) - geometry.origin_y) / scale,
            has_title_bar: w.has_title_bar,
        })
        .collect()
}
