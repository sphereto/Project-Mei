//! The talk key: hold Ctrl+Alt+Space anywhere, speak, let go. No chat window needed; her answer comes as voice
//! and caption.

use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use platform_win::mic::MAX_SECONDS;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::listen;

const KEY: &str = "ctrl+alt+space";

/// Words in her bubble that are not something she says aloud. A `duration_ms` of 0 removes the bubble.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Caption<'a> {
    text: &'a str,
    duration_ms: u32,
}

#[derive(Serialize, Clone)]
struct Heard<'a> {
    text: &'a str,
}

fn caption(app: &AppHandle, text: &str, duration_ms: u32) {
    let _ = app.emit("caption", Caption { text, duration_ms });
}

/// Registers the key. If another program owns it, everything else still works.
pub fn register(app: &AppHandle) -> tauri::Result<()> {
    app.plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
    // Starting and recognising take a while, so one worker thread handles presses in order.
    let (keys, inbox) = channel::<bool>();
    let registered = app.global_shortcut().on_shortcut(KEY, move |_, _, event| {
        let _ = keys.send(event.state == ShortcutState::Pressed);
    });
    if let Err(e) = registered {
        eprintln!("warning: the talk key {KEY} is not available: {e}");
        return Ok(());
    }
    let app = app.clone();
    std::thread::spawn(move || run(&app, &inbox));
    Ok(())
}

/// `true` is the key going down, `false` coming up.
fn run(app: &AppHandle, inbox: &Receiver<bool>) {
    while let Ok(down) = inbox.recv() {
        if !down {
            continue;
        }
        if crate::logging() {
            eprintln!("[talk] key down");
        }
        if let Err(e) = listen::begin(app) {
            eprintln!("warning: cannot listen: {e}");
            caption(
                app,
                "I can't listen yet. Open the chat and hold the mic button to see why.",
                8000,
            );
            continue;
        }
        caption(app, "Listening…", MAX_SECONDS * 1000);
        // Wait for the key to come up. Repeated "down" events from holding it are ignored.
        loop {
            match inbox.recv_timeout(Duration::from_secs(u64::from(MAX_SECONDS))) {
                Ok(true) => {}
                Ok(false) | Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        caption(app, "One moment…", 60_000);
        match listen::finish(app) {
            Ok(text) if text.is_empty() => caption(app, "I didn't catch that.", 2500),
            Ok(text) => {
                // Her answer replaces this caption.
                caption(app, "", 0);
                let _ = app.emit("you-said", Heard { text: &text });
                // You asked, so she answers aloud even over a full-screen app.
                app.state::<crate::voice::Voice>().expect_answer();
                if let Err(e) = app.state::<crate::engine::EngineHandle>().chat(text) {
                    eprintln!("warning: {e}");
                }
            }
            Err(e) => {
                eprintln!("warning: {e}");
                caption(app, "Something went wrong while listening.", 4000);
            }
        }
    }
}
