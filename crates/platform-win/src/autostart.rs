//! "Start with Windows": an entry under the signed-in user's `Run` registry key (no administrator rights needed).
//!
//! The registry is the only record of this choice. Keeping a copy in our settings would let the two disagree, for
//! example after the user removes the entry in Task Manager's list or moves the program to another folder.

/// Whether the entry is there and points at this program. `None` where there is no such thing (not Windows).
pub fn is_enabled() -> Option<bool> {
    imp::is_enabled()
}

/// Adds or removes the entry. Removing one that is not there is fine.
pub fn set(enabled: bool) -> Result<(), String> {
    imp::set(enabled)
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };

    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "DesktopCompanion";

    /// Windows wants UTF-16 text ending in a zero.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The command Windows should run: this program, in quotes because folders often have spaces.
    fn command() -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
        Ok(format!("\"{}\"", exe.display()))
    }

    fn stored() -> Option<String> {
        let (key, value) = (wide(KEY), wide(VALUE));
        let mut buffer = [0u16; 2048];
        let mut bytes = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: the names end in zero, and `bytes` is the true size of `buffer`, so Windows cannot write past it.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let text = &buffer[..(bytes as usize / 2).min(buffer.len())];
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        Some(String::from_utf16_lossy(&text[..end]))
    }

    pub fn is_enabled() -> Option<bool> {
        let wanted = command().ok()?;
        // Windows paths ignore letter case.
        Some(stored().is_some_and(|s| s.eq_ignore_ascii_case(&wanted)))
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let (key, value) = (wide(KEY), wide(VALUE));
        let status = if enabled {
            let data = wide(&command()?);
            // SAFETY: all three strings end in zero; the size given is `data`'s size in bytes.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    value.as_ptr(),
                    REG_SZ,
                    data.as_ptr().cast(),
                    (data.len() * 2) as u32,
                )
            }
        } else {
            // SAFETY: both names end in zero.
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) }
        };
        match status {
            ERROR_SUCCESS => Ok(()),
            ERROR_FILE_NOT_FOUND if !enabled => Ok(()),
            code => Err(format!(
                "Windows would not change the startup entry (error {code})"
            )),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> Option<bool> {
        None
    }

    pub fn set(_enabled: bool) -> Result<(), String> {
        Err("starting with the computer is only available on Windows".into())
    }
}
