//! The apps a person can open: what the Start menu lists, plus a few Windows tools that have no shortcut there.

use std::path::PathBuf;

pub struct App {
    pub name: String,
    pub target: PathBuf,
}

pub fn installed() -> Vec<App> {
    imp::installed()
}

/// Opens something `installed` returned, the same way a click in the Start menu would.
pub fn open(app: &App) -> Result<(), String> {
    imp::open(app)
}

/// Opens a web page in the default browser. Only `https` addresses, so this cannot be used to run anything.
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only https pages can be opened".into());
    }
    imp::open(&App {
        name: "the browser".into(),
        target: url.into(),
    })
}

#[cfg(windows)]
mod imp {
    use super::App;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    pub fn installed() -> Vec<App> {
        let mut apps = Vec::new();
        for base in ["ProgramData", "APPDATA"] {
            if let Some(base) = std::env::var_os(base) {
                let menu = PathBuf::from(base).join("Microsoft\\Windows\\Start Menu\\Programs");
                shortcuts(&menu, 3, &mut apps);
            }
        }
        // Full paths, so nothing else with the same name can be started instead.
        if let Some(root) = std::env::var_os("SystemRoot").map(PathBuf::from) {
            for (name, file) in [
                ("Calculator", "System32\\calc.exe"),
                ("Notepad", "System32\\notepad.exe"),
                ("File Explorer", "explorer.exe"),
            ] {
                apps.push(App {
                    name: name.into(),
                    target: root.join(file),
                });
            }
        }
        apps
    }

    fn shortcuts(dir: &Path, depth: u8, apps: &mut Vec<App>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() && depth > 0 {
                shortcuts(&path, depth - 1, apps);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                && let Some(name) = path.file_stem()
            {
                apps.push(App {
                    name: name.to_string_lossy().into_owned(),
                    target: path,
                });
            }
        }
    }

    pub fn open(app: &App) -> Result<(), String> {
        let target: Vec<u16> = app.target.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: `target` is null-terminated and lives through the call; every other pointer is null, which
        // means the default verb, no arguments and no working folder.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                std::ptr::null(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // By an old Windows convention, values above 32 mean success.
        if result as usize > 32 {
            Ok(())
        } else {
            Err(format!("Windows could not open {}", app.name))
        }
    }
}

/// Off Windows, `COMPANION_FAKE_APPS` lists names (comma separated) for testing. Opening only logs.
#[cfg(not(windows))]
mod imp {
    use super::App;

    pub fn installed() -> Vec<App> {
        std::env::var("COMPANION_FAKE_APPS")
            .unwrap_or_default()
            .split(',')
            .filter(|name| !name.is_empty())
            .map(|name| App {
                name: name.into(),
                target: name.into(),
            })
            .collect()
    }

    pub fn open(app: &App) -> Result<(), String> {
        eprintln!("[apps] would open {}", app.target.display());
        Ok(())
    }
}
