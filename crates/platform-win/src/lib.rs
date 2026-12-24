//! Win32 adapters behind safe functions.
//!
//! Everything here has a non-Windows fallback so the workspace builds and tests on Linux CI. The Windows
//! parts are verified by running the app on Windows; they are deliberately tiny.

use overlay_core::ForegroundState;

pub mod apps;
pub mod autostart;
pub mod credential;
pub mod mic;
pub mod protect;
pub mod speech;

#[cfg(windows)]
mod windows_list;

/// A top-level window on the desktop, in physical screen pixels. Only geometry: no title, no owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenWindow {
    /// The window handle, stable while the window exists.
    pub id: u64,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    /// Has a title bar (so it can be sat on).
    pub has_title_bar: bool,
}

/// The visible, ordinary windows on the desktop, front-most first. Leaves out minimized and cloaked windows, the
/// desktop shell (taskbar, wallpaper host), click-through overlays and this program's own windows.
#[cfg(windows)]
pub fn top_level_windows() -> Vec<ScreenWindow> {
    windows_list::top_level_windows()
}

/// Non-Windows builds have no window list. For testing the rest of the pipeline on Linux, `COMPANION_FAKE_WINDOWS`
/// can describe some windows: `left,top,right,bottom[;...]` in screen pixels, front-most first. A trailing `!`
/// on a window (`...,bottom!`) marks one without a title bar. A value starting with `@` is the path of a file to read the same text from
/// on every call, so a test can move or remove windows while the app runs.
#[cfg(not(windows))]
pub fn top_level_windows() -> Vec<ScreenWindow> {
    let Ok(value) = std::env::var("COMPANION_FAKE_WINDOWS") else {
        return Vec::new();
    };
    match value.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path)
            .map(|text| parse_fake_windows(&text))
            .unwrap_or_default(),
        None => parse_fake_windows(&value),
    }
}

/// Parses the `COMPANION_FAKE_WINDOWS` format. Entries that do not parse are skipped. Ids are 1, 2, 3, ...
pub fn parse_fake_windows(text: &str) -> Vec<ScreenWindow> {
    let mut windows = Vec::new();
    for entry in text.split(';') {
        let entry = entry.trim();
        let (entry, has_title_bar) = match entry.strip_suffix('!') {
            Some(rest) => (rest, false),
            None => (entry, true),
        };
        let numbers: Vec<i32> = entry
            .split(',')
            .filter_map(|n| n.trim().parse().ok())
            .collect();
        if let [left, top, right, bottom] = numbers[..] {
            windows.push(ScreenWindow {
                id: windows.len() as u64 + 1,
                left,
                top,
                right,
                bottom,
                has_title_bar,
            });
        }
    }
    windows
}

/// Asks Windows whether a full-screen app, game or presentation currently owns the screen.
///
/// Uses `SHQueryUserNotificationState`, the same signal Windows uses to hold back notifications. It is cheap
/// enough to call about once per second. On any error it answers `Normal`, so a failing query never hides her.
#[cfg(windows)]
pub fn foreground_state() -> ForegroundState {
    use windows_sys::Win32::UI::Shell::{
        QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };

    let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
    // SAFETY: `state` is a valid, writable i32 that lives for the whole call, which is all the function
    // requires of its pointer argument. It has no other preconditions for a desktop process.
    let result = unsafe { SHQueryUserNotificationState(&mut state) };
    // HRESULT success codes are zero or positive.
    if result < 0 {
        return ForegroundState::Normal;
    }
    match state {
        QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE => {
            ForegroundState::Fullscreen
        }
        _ => ForegroundState::Normal,
    }
}

/// The global cursor position in physical screen pixels, or `None` if Windows cannot say (for example while
/// the desktop is locked). Cheaper than asking the window toolkit, which hops to the UI thread.
#[cfg(windows)]
pub fn cursor_position() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: `point` is a valid, writable POINT that outlives the call.
    let ok = unsafe { GetCursorPos(&mut point) };
    (ok != 0).then_some((point.x, point.y))
}

/// True while any mouse button (left, right or middle) is held, wherever the cursor is.
#[cfg(windows)]
pub fn any_mouse_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };

    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().any(|key| {
        // SAFETY: GetAsyncKeyState only reads the current key state for the given virtual-key code.
        let state = unsafe { GetAsyncKeyState(i32::from(key)) };
        // The most significant bit of the returned i16 is set while the key is down.
        state < 0
    })
}

/// Non-Windows builds have no global cursor; callers fall back to the window toolkit.
#[cfg(not(windows))]
pub fn cursor_position() -> Option<(i32, i32)> {
    None
}

#[cfg(not(windows))]
pub fn any_mouse_button_down() -> bool {
    false
}

/// Non-Windows builds (CI, development on Linux): nothing is ever full screen.
#[cfg(not(windows))]
pub fn foreground_state() -> ForegroundState {
    ForegroundState::Normal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn querying_the_foreground_never_panics() {
        // On Linux this is the stub; on Windows it calls the real API. Either way it must return something.
        let _ = foreground_state();
        let _ = cursor_position();
        let _ = any_mouse_button_down();
        let _ = top_level_windows();
    }

    #[test]
    fn fake_windows_parse() {
        let windows = parse_fake_windows("100,200,900,700; 0,0,50,50! ; nonsense; 1,2,3");
        assert_eq!(windows.len(), 2);
        assert_eq!(
            windows[0],
            ScreenWindow {
                id: 1,
                left: 100,
                top: 200,
                right: 900,
                bottom: 700,
                has_title_bar: true
            }
        );
        assert!(!windows[1].has_title_bar);
        assert_eq!(windows[1].id, 2);
        assert!(parse_fake_windows("").is_empty());
    }
}
