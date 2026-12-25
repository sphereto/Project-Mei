//! Push-to-talk: record while the button is held, then turn the sound into text with whisper.cpp on this PC.
//! Nothing is sent anywhere, and the recording is deleted once it has been read.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use platform_win::mic::{RATE, Recording};
use platform_win::speech::Playback;
use tauri::{AppHandle, Manager};

const PROGRAM: &str = if cfg!(windows) {
    "whisper-cli.exe"
} else {
    "whisper-cli"
};
const MODEL: &str = "ggml-base.en.bin";
/// A slow PC should still finish well within this.
const PATIENCE: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Listening(Mutex<Option<Recording>>);

/// Where the user puts the speech program and its model.
pub fn folder(app: &AppHandle) -> Option<PathBuf> {
    crate::engine::data_dir(app).map(|dir| dir.join("speech"))
}

fn ready_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = folder(app).ok_or("this run has no folder for the speech files")?;
    if dir.join(PROGRAM).is_file() && dir.join(MODEL).is_file() {
        return Ok(dir);
    }
    Err(format!(
        "To talk to me, put {PROGRAM} (with its DLL files) and {MODEL} in {}",
        dir.display()
    ))
}

/// Closes the microphone and throws away what it heard. Returns whether it was open.
fn close(app: &AppHandle) -> Option<Recording> {
    let taken = app
        .state::<Listening>()
        .0
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take();
    app.state::<crate::voice::Voice>().hold(false);
    taken
}

pub fn cancel(app: &AppHandle) {
    let _ = close(app);
}

/// Beeps, then opens the microphone. Takes a moment, so it must not run on the main thread.
pub fn begin(app: &AppHandle) -> Result<(), String> {
    ready_folder(app)?;
    cancel(app);
    // She stops talking while you talk, so she does not hear herself.
    app.state::<crate::voice::Voice>().hold(true);
    beep();
    let recording = Recording::start().inspect_err(|_| cancel(app))?;
    *app.state::<Listening>()
        .0
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = Some(recording);
    Ok(())
}

/// A short tone that says "go ahead". It ends before recording starts, so it is not recorded.
fn beep() {
    // Time for her voice to be stopped first, or stopping it could cut the tone off.
    std::thread::sleep(Duration::from_millis(30));
    let tone = Playback::start(voice::chime());
    std::thread::sleep(Duration::from_millis(140));
    drop(tone);
}

/// Closes the microphone and returns the words heard, or an empty string. Recognising takes seconds.
pub fn finish(app: &AppHandle) -> Result<String, String> {
    let Some(recording) = close(app) else {
        return Ok(String::new());
    };
    let samples = recording.finish();
    // Shorter than a third of a second is a slip of the finger.
    if samples.len() < RATE as usize / 3 {
        return Ok(String::new());
    }
    read_wav(app, &voice::wav_from_samples(RATE, &samples))
}

/// The words in a WAV recording. The file exists only while it is being read.
pub fn read_wav(app: &AppHandle, sound: &[u8]) -> Result<String, String> {
    let dir = ready_folder(app)?;
    let wav = dir.join("heard.wav");
    std::fs::write(&wav, sound).map_err(|e| format!("could not save the recording: {e}"))?;
    let heard = recognise(&dir, &wav);
    let _ = std::fs::remove_file(&wav);
    heard.map(|text| voice::clean_transcript(&text, crate::MAX_CHAT_CHARS))
}

#[tauri::command]
pub async fn listen_start(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || begin(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// The words heard, or an empty string if there was nothing to hear.
#[tauri::command]
pub async fn listen_stop(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || finish(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// Runs the one program from the speech folder, with fixed arguments and no shell.
fn recognise(dir: &Path, wav: &Path) -> Result<String, String> {
    let mut command = Command::new(dir.join(PROGRAM));
    command
        .arg("-m")
        .arg(dir.join(MODEL))
        .arg("-f")
        .arg(wav)
        .args(["-l", "en", "-nt", "-np"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: no console window flashing up.
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("could not start {PROGRAM}: {e}"))?;
    let started = Instant::now();
    // A few sentences fit easily in the pipe, so it is safe to read after the program has ended.
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if started.elapsed() > PATIENCE {
            let _ = child.kill();
            let _ = child.wait();
            return Err("speech recognition took too long".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!("{PROGRAM} failed ({})", output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
