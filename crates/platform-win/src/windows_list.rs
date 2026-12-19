//! The Windows side of `top_level_windows`. Only rectangles and a title-bar flag leave this file: no window
//! titles, process names or contents are ever read.

use crate::ScreenWindow;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_CAPTION, WS_EX_LAYERED,
    WS_EX_TRANSPARENT,
};

/// Windows that belong to the desktop itself rather than to an app: the wallpaper host and the taskbars.
const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

struct Collector {
    own_process: u32,
    found: Vec<ScreenWindow>,
}

pub fn top_level_windows() -> Vec<ScreenWindow> {
    // SAFETY: GetCurrentProcessId has no preconditions.
    let own_process = unsafe { GetCurrentProcessId() };
    let mut collector = Collector {
        own_process,
        found: Vec::new(),
    };
    // SAFETY: `collect` matches the WNDENUMPROC signature, and `collector` outlives the call: EnumWindows does
    // not return until it has finished calling `collect`, and the pointer is not kept afterwards.
    unsafe {
        EnumWindows(Some(collect), &mut collector as *mut Collector as LPARAM);
    }
    collector.found
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` is the `&mut Collector` passed by `top_level_windows`, still alive and not aliased.
    let collector = unsafe { &mut *(lparam as *mut Collector) };
    if let Some(window) = inspect(hwnd, collector.own_process) {
        collector.found.push(window);
    }
    1 // keep going
}

/// Decides whether a window is something that can hide or hold her, and measures it.
fn inspect(hwnd: HWND, own_process: u32) -> Option<ScreenWindow> {
    // SAFETY (all calls below): they only read facts about `hwnd`, and an invalid or just-destroyed handle makes
    // them fail or answer zero rather than misbehave.
    if unsafe { IsWindowVisible(hwnd) } == 0 || unsafe { IsIconic(hwnd) } != 0 {
        return None;
    }

    // "Cloaked" windows (on another virtual desktop, or suspended store apps) count as visible but are not shown.
    let mut cloaked: u32 = 0;
    let cloak_ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        )
    };
    if cloak_ok == 0 && cloaked != 0 {
        return None;
    }

    // Our own windows (the Stage itself) must not count.
    let mut process: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    if process == own_process {
        return None;
    }

    // Click-through layered windows are overlays (like the Stage). They do not hide anything for the user.
    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if ex_style & WS_EX_LAYERED != 0 && ex_style & WS_EX_TRANSPARENT != 0 {
        return None;
    }

    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    let class_name = String::from_utf16_lossy(&class[..length.max(0) as usize]);
    if SHELL_CLASSES.contains(&class_name.as_str()) {
        return None;
    }

    // The visible frame, without the invisible resize borders that GetWindowRect includes on Windows 10 and 11.
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let dwm_ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut rect as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    };
    if dwm_ok != 0 && unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return None;
    }

    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    Some(ScreenWindow {
        id: hwnd as usize as u64,
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
        has_title_bar: style & WS_CAPTION == WS_CAPTION,
    })
}
