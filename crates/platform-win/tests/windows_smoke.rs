//! Checks the real Windows features on a real Windows machine (the CI runner). Ignored by default, so they run
//! only when asked: `cargo test -p platform-win --test windows_smoke -- --ignored`.
#![cfg(windows)]

use platform_win::{apps, speech};

#[test]
#[ignore = "needs a Windows voice"]
fn windows_speech_can_drive_her_mouth() {
    let wav = speech::synthesize("Hello. This is a test of my voice.").expect("speech");
    let levels = voice::mouth_levels(&wav).expect("a 16-bit WAV file");
    println!("{} bytes, {} mouth frames", wav.len(), levels.len());
    assert!(levels.iter().any(|level| *level > 50));
}

#[test]
#[ignore = "looks at this machine's Start menu"]
fn apps_are_listed() {
    let apps = apps::installed();
    println!("{} apps", apps.len());
    assert!(
        apps.iter()
            .any(|app| app.name == "Notepad" && app.target.is_file())
    );
}
