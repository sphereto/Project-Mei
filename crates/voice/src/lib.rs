//! Lip-sync from loudness: how far her mouth is open in each short slice of a WAV recording.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono 16-bit WAV at 1000 samples a second, so one slice is 40 samples.
    fn wav(samples: &[i16]) -> Vec<u8> {
        let size = samples.len() as u32 * 2;
        let mut out = b"RIFF".to_vec();
        out.extend((36 + size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend([1, 0, 1, 0]);
        out.extend(1000u32.to_le_bytes());
        out.extend(2000u32.to_le_bytes());
        out.extend([2, 0, 16, 0]);
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        out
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
}
