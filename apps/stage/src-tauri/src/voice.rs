//! Her voice: one thread that speaks the newest line and tells the Stage how to move her mouth.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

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
    /// Quiet while the microphone is open.
    held: AtomicBool,
    /// Until when the next line counts as the answer to something you asked aloud.
    answer_due: Mutex<Option<Instant>>,
}

impl Voice {
    /// Says a line, cutting off the one before. Nothing happens while muted.
    pub fn say(&self, text: &str) {
        if !self.muted.load(Ordering::SeqCst) && !self.held.load(Ordering::SeqCst) {
            let _ = self.lines.send(Some(text.to_string()));
        }
    }

    /// Stops her and keeps her quiet until called again with `false`.
    pub fn hold(&self, held: bool) {
        self.held.store(held, Ordering::SeqCst);
        if held {
            let _ = self.lines.send(None);
        }
    }

    pub fn expect_answer(&self) {
        let until = Instant::now() + Duration::from_secs(60);
        *self.answer_due.lock().unwrap_or_else(|p| p.into_inner()) = Some(until);
    }

    /// Whether the question being handled was asked aloud.
    pub fn answer_expected(&self) -> bool {
        self.answer_due
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some_and(|until| Instant::now() < until)
    }

    /// True once, for the line that answers a spoken question.
    pub fn take_answer(&self) -> bool {
        self.answer_due
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
            .is_some_and(|until| Instant::now() < until)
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
        held: AtomicBool::new(false),
        answer_due: Mutex::new(None),
    }
}
