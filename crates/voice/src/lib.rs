//! The parts of her voice and hearing that are plain data: lip-sync levels, WAV files and transcripts.
//!
//! Rust note: `Option` is used with `?` throughout, so any missing or short piece of the file simply gives `None`.

/// The length of one slice of the timeline.
pub const FRAME_MS: u32 = 40;

/// One level per slice, 0 (shut) to 100 (the loudest part of this recording). Only 16-bit PCM is understood.
pub fn mouth_levels(wav: &[u8]) -> Option<Vec<u8>> {
    if wav.get(0..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut format, mut data) = (12, None, None);
    // A WAV file is a list of chunks: a 4-letter name, a length, then that many bytes (padded to an even count).
    while let Some(header) = wav.get(at..at + 8) {
        let length = u32::from_le_bytes(header[4..].try_into().ok()?) as usize;
        let start = at + 8;
        let end = start.saturating_add(length).min(wav.len());
        match &header[..4] {
            b"fmt " => format = wav.get(start..end),
            b"data" => data = wav.get(start..end),
            _ => {}
        }
        at = start.saturating_add(length).saturating_add(length % 2);
    }
    let (format, data) = (format?, data?);
    let number = |i: usize| Some(u16::from_le_bytes([*format.get(i)?, *format.get(i + 1)?]));
    let (kind, channels, bits) = (number(0)?, number(2)?, number(14)?);
    let rate = u32::from_le_bytes(format.get(4..8)?.try_into().ok()?);
    if kind != 1 || bits != 16 {
        return None;
    }
    // Samples of all channels sit side by side, so one slice covers `channels` times as many.
    let per_frame = (rate as usize * FRAME_MS as usize / 1000) * channels as usize;
    if per_frame == 0 {
        return None;
    }
    let (pairs, _) = data.as_chunks::<2>();
    let samples: Vec<f64> = pairs
        .iter()
        .map(|b| f64::from(i16::from_le_bytes(*b)))
        .collect();
    let loudness: Vec<f64> = samples
        .chunks(per_frame)
        .map(|frame| (frame.iter().map(|s| s * s).sum::<f64>() / frame.len() as f64).sqrt())
        .collect();
    let peak = loudness.iter().copied().fold(0.0, f64::max);
    Some(
        loudness
            .iter()
            .map(|l| {
                if peak > 0.0 {
                    (l / peak * 100.0).round() as u8
                } else {
                    0
                }
            })
            .collect(),
    )
}

/// A mono 16-bit WAV file holding these samples.
pub fn wav_from_samples(rate: u32, samples: &[i16]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

/// A short rising two-note tone: "I'm listening".
pub fn chime() -> Vec<u8> {
    const RATE: u32 = 16_000;
    let note = |hz: f32| {
        (0..RATE / 16).map(move |i| {
            let t = i as f32 / RATE as f32;
            // Fading both ends of each note avoids clicks.
            let fade = (i.min(RATE / 16 - i) as f32 / 160.0).min(1.0);
            ((t * hz * std::f32::consts::TAU).sin() * fade * 6000.0) as i16
        })
    };
    let samples: Vec<i16> = note(660.0).chain(note(880.0)).collect();
    wav_from_samples(RATE, &samples)
}

/// What the recogniser printed, as one chat message. It marks noises like `[BLANK_AUDIO]` or `(wind blowing)`;
/// those are not words, so they are left out.
pub fn clean_transcript(printed: &str, max_chars: usize) -> String {
    let mut depth = 0u32;
    let mut words = String::new();
    for c in printed.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => words.push(c),
            _ => {}
        }
    }
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At 1000 samples a second one slice is 40 samples.
    fn wav(samples: &[i16]) -> Vec<u8> {
        wav_from_samples(1000, samples)
    }

    #[test]
    fn loud_opens_and_quiet_shuts() {
        let mut samples = vec![8000; 40];
        samples.extend([0; 40]);
        samples.extend([4000; 40]);
        assert_eq!(mouth_levels(&wav(&samples)), Some(vec![100, 0, 50]));
    }

    #[test]
    fn silence_and_junk() {
        assert_eq!(mouth_levels(&wav(&[0; 40])), Some(vec![0]));
        assert_eq!(mouth_levels(b"not a sound"), None);
        assert_eq!(mouth_levels(&wav(&[1; 40])[..20]), None);
    }

    #[test]
    fn the_chime_is_short_and_audible() {
        let levels = mouth_levels(&chime()).unwrap();
        assert!(levels.len() <= 4);
        assert!(levels.contains(&100));
    }

    #[test]
    fn transcripts_are_tidied() {
        let printed = " [BLANK_AUDIO]\n Remind me in five minutes.\n (door closes)\n";
        assert_eq!(clean_transcript(printed, 400), "Remind me in five minutes.");
        assert_eq!(clean_transcript("[BLANK_AUDIO]", 400), "");
        assert_eq!(clean_transcript("abcdef", 3), "abc");
    }
}
