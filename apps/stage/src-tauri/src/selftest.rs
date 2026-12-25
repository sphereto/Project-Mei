//! A script for testing the app with nobody at the keyboard (scripts/app_test.py). Development builds only.
//!
//! `COMPANION_SCRIPT` names a text file, one step per line:
//! `say <text>` acts as if typed, `echo <text>` speaks the text with the Windows voice and feeds the sound to
//! speech recognition, `wait <seconds>` pauses.

use std::time::Duration;

use tauri::{AppHandle, Manager};

pub fn spawn(app: &AppHandle) {
    if !cfg!(debug_assertions) {
        return;
    }
    let Ok(path) = std::env::var("COMPANION_SCRIPT") else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || match std::fs::read_to_string(&path) {
        Ok(script) => script.lines().for_each(|line| step(&app, line.trim())),
        Err(e) => eprintln!("[selftest] cannot read {path}: {e}"),
    });
}

fn step(app: &AppHandle, line: &str) {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    match verb {
        "wait" => std::thread::sleep(Duration::from_secs(rest.parse().unwrap_or(1))),
        "say" => say(app, rest.to_string()),
        "echo" => {
            let heard = platform_win::speech::synthesize(rest)
                .and_then(|wav| crate::listen::read_wav(app, &wav));
            match heard {
                Ok(text) => {
                    eprintln!("[selftest] heard {text:?} for {rest:?}");
                    say(app, text);
                }
                Err(e) => eprintln!("[selftest] could not hear {rest:?}: {e}"),
            }
        }
        "" => {}
        other => eprintln!("[selftest] unknown step: {other}"),
    }
}

fn say(app: &AppHandle, text: String) {
    if let Err(e) = app.state::<crate::engine::EngineHandle>().chat(text) {
        eprintln!("[selftest] {e}");
    }
}
