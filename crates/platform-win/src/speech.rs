//! The voice built into Windows (free and offline) and playing its sound.

/// Turns text into a WAV file held in memory.
pub fn synthesize(text: &str) -> Result<Vec<u8>, String> {
    imp::synthesize(text)
}

/// A sound that is playing. Dropping it stops the sound.
///
/// Rust note: the field owns the audio bytes. Windows reads them while it plays, so they must live exactly as
/// long as the sound does, and `Drop` stops the sound before they are freed.
pub struct Playback {
    _wav: Vec<u8>,
}

impl Playback {
    pub fn start(wav: Vec<u8>) -> Result<Self, String> {
        imp::play(&wav)?;
        Ok(Self { _wav: wav })
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        imp::stop();
    }
}

#[cfg(windows)]
mod imp {
    use windows::Media::SpeechSynthesis::{SpeechSynthesizer, VoiceGender};
    use windows::Storage::Streams::DataReader;
    use windows::core::HSTRING;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    pub fn synthesize(text: &str) -> Result<Vec<u8>, String> {
        speak(text).map_err(|e| format!("Windows could not speak: {e}"))
    }

    fn speak(text: &str) -> windows::core::Result<Vec<u8>> {
        let synth = SpeechSynthesizer::new()?;
        // Prefer an English female voice; otherwise whatever Windows has as its default.
        for voice in SpeechSynthesizer::AllVoices()? {
            if voice.Gender()? == VoiceGender::Female
                && voice.Language()?.to_string().starts_with("en")
            {
                synth.SetVoice(&voice)?;
                break;
            }
        }
        let stream = synth
            .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
            .join()?;
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.join()?;
        let mut wav = vec![0; size as usize];
        reader.ReadBytes(&mut wav)?;
        Ok(wav)
    }

    pub fn play(wav: &[u8]) -> Result<(), String> {
        // SAFETY: with SND_MEMORY the pointer is read as a WAV image. `Playback` keeps those bytes alive and
        // unchanged until it has called `stop`. Moving the Vec does not move its contents.
        let ok = unsafe {
            PlaySoundW(
                wav.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
        if ok == 0 {
            return Err("Windows could not play the sound".into());
        }
        Ok(())
    }

    pub fn stop() {
        // SAFETY: a null name stops the current sound and reads nothing.
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
    }
}

/// No speech off Windows. For testing lip-sync, `COMPANION_FAKE_VOICE=1` gives a silent stand-in: syllable-like
/// pulses, longer for longer text.
#[cfg(not(windows))]
mod imp {
    pub fn synthesize(text: &str) -> Result<Vec<u8>, String> {
        if std::env::var_os("COMPANION_FAKE_VOICE").is_none() {
            return Err("speaking is only available on Windows".into());
        }
        const RATE: u32 = 8000;
        let count = text.chars().count().clamp(1, 600) as u32 * RATE / 15;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + count * 2).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(RATE.to_le_bytes());
        wav.extend((RATE * 2).to_le_bytes());
        wav.extend([2, 0, 16, 0]);
        wav.extend(b"data");
        wav.extend((count * 2).to_le_bytes());
        for i in 0..count {
            let level: i16 = if (i / 800) % 2 == 0 { 8000 } else { 800 };
            wav.extend(level.to_le_bytes());
        }
        Ok(wav)
    }

    pub fn play(_wav: &[u8]) -> Result<(), String> {
        Ok(())
    }

    pub fn stop() {}
}
