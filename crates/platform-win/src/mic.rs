//! Recording from the default microphone: 16 kHz mono, the format speech recognition wants.
//! The device is open only between `Recording::start` and the moment the recording is finished or dropped.

pub const RATE: u32 = 16_000;
/// The longest one recording can be. Windows stops filling the buffer after this.
pub const MAX_SECONDS: u32 = 30;

pub struct Recording(imp::Recording);

impl Recording {
    pub fn start() -> Result<Self, String> {
        imp::Recording::start().map(Self)
    }

    /// Closes the microphone and hands over what was heard.
    pub fn finish(self) -> Vec<i16> {
        self.0.finish()
    }
}

#[cfg(windows)]
mod imp {
    use super::{MAX_SECONDS, RATE};
    use windows_sys::Win32::Media::Audio::{
        CALLBACK_NULL, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR,
        waveInAddBuffer, waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart,
        waveInUnprepareHeader,
    };

    const HEADER_SIZE: u32 = std::mem::size_of::<WAVEHDR>() as u32;

    /// Windows keeps the addresses of `header` and `buffer` while recording. Both live on the heap, so moving
    /// this struct does not move them, and `Drop` takes them back before they are freed.
    pub struct Recording {
        device: HWAVEIN,
        header: Box<WAVEHDR>,
        buffer: Vec<i16>,
    }

    // SAFETY: a waveIn handle may be used from any thread, and the raw pointers in `header` point only into
    // memory this struct owns.
    unsafe impl Send for Recording {}

    impl Recording {
        pub fn start() -> Result<Self, String> {
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 1,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut device: HWAVEIN = std::ptr::null_mut();
            // SAFETY: `device` is writable and `format` is valid for the whole call. No callback is used.
            let code =
                unsafe { waveInOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
            check(code)?;
            let mut recording = Self {
                device,
                // SAFETY: WAVEHDR is plain data for which all zeroes is the documented empty state.
                header: Box::new(unsafe { std::mem::zeroed() }),
                buffer: vec![0; (RATE * MAX_SECONDS) as usize],
            };
            recording.header.lpData = recording.buffer.as_mut_ptr().cast();
            recording.header.dwBufferLength = RATE * MAX_SECONDS * 2;
            // From here on, an early return drops `recording`, which closes the device.
            let header: *mut WAVEHDR = &mut *recording.header;
            // SAFETY: the header describes `buffer` with its true size, and both outlive the recording.
            check(unsafe { waveInPrepareHeader(device, header, HEADER_SIZE) })?;
            // SAFETY: the header was prepared just above.
            check(unsafe { waveInAddBuffer(device, header, HEADER_SIZE) })?;
            // SAFETY: the device is open.
            check(unsafe { waveInStart(device) })?;
            Ok(recording)
        }

        pub fn finish(self) -> Vec<i16> {
            // SAFETY: the device is open. Resetting returns the buffer and fills in how much was recorded.
            unsafe { waveInReset(self.device) };
            let samples = (self.header.dwBytesRecorded as usize / 2).min(self.buffer.len());
            self.buffer[..samples].to_vec()
        }
    }

    impl Drop for Recording {
        fn drop(&mut self) {
            // SAFETY: the device is open until the last line. Reset gives the buffer back first, so unpreparing
            // is allowed; on a header that was never prepared it does nothing.
            unsafe {
                waveInReset(self.device);
                waveInUnprepareHeader(self.device, &mut *self.header, HEADER_SIZE);
                waveInClose(self.device);
            }
        }
    }

    fn check(code: u32) -> Result<(), String> {
        if code == 0 {
            return Ok(());
        }
        Err(format!(
            "Windows could not use the microphone (error {code}). Check that one is connected and allowed."
        ))
    }
}

/// No microphone off Windows. `COMPANION_FAKE_MIC=1` gives one second of silence, for testing.
#[cfg(not(windows))]
mod imp {
    pub struct Recording;

    impl Recording {
        pub fn start() -> Result<Self, String> {
            std::env::var_os("COMPANION_FAKE_MIC")
                .map(|_| Self)
                .ok_or_else(|| "the microphone is only available on Windows".into())
        }

        pub fn finish(self) -> Vec<i16> {
            vec![0; super::RATE as usize]
        }
    }
}
