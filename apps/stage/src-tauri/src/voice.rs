//! Her voice: one thread that speaks the newest line and tells the Stage how to move her mouth.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};

use platform_win::speech::{Playback, synthesize};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// `levels` is empty when she should stop.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Mouth {
    frame_ms: u32,
    levels: Vec<u8>,
}

pub struct Voice {
    lines: Sender<Option<String>>,
    muted: AtomicBool,
}

impl Voice {
    /// Says a line, cutting off the one before. Nothing happens while muted.
    pub fn say(&self, text: &str) {
        if !self.muted.load(Ordering::SeqCst) {
            let _ = self.lines.send(Some(text.to_string()));
        }
    }

    /// Muting also stops what she is saying.
    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::SeqCst);
        if muted {
            let _ = self.lines.send(None);
        }
    }
}

pub fn spawn(app: AppHandle, muted: bool) -> Voice {
    let (lines, inbox) = channel::<Option<String>>();
    std::thread::spawn(move || {
        // Kept only so that the sound lasts until the next message.
        let mut playing: Option<Playback> = None;
        while let Ok(mut line) = inbox.recv() {
            loop {
                // Making speech takes a moment; if something newer arrived meanwhile, drop the old line.
                while let Ok(newer) = inbox.try_recv() {
                    line = newer;
                }
                drop(playing.take());
                let quiet = Mouth {
                    frame_ms: voice::FRAME_MS,
                    levels: Vec::new(),
                };
                let _ = app.emit("mouth", quiet);
                let Some(text) = line.take() else { break };
                let made = synthesize(&text);
                if let Ok(newer) = inbox.try_recv() {
                    line = newer;
                    continue;
                }
                match made.and_then(|wav| {
                    let levels = voice::mouth_levels(&wav).unwrap_or_default();
                    Playback::start(wav).map(|playback| (playback, levels))
                }) {
                    Ok((playback, levels)) => {
                        playing = Some(playback);
                        if crate::logging() {
                            eprintln!("[voice] speaking, {} mouth frames", levels.len());
                        }
                        let mouth = Mouth {
                            frame_ms: voice::FRAME_MS,
                            levels,
                        };
                        let _ = app.emit("mouth", mouth);
                    }
                    // Her words are still shown in the bubble and the chat.
                    Err(e) => eprintln!("warning: no voice: {e}"),
                }
                break;
            }
        }
    });
    Voice {
        lines,
        muted: AtomicBool::new(muted),
    }
}
