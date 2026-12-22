//! Protecting a few bytes for the signed-in user (Windows Data Protection API, DPAPI).
//!
//! The result can be kept in an ordinary file: only the same Windows user on the same installation can turn it back.
//! It does not guard against other programs running as that user.
//!
//! Other systems (Linux development) have no equivalent here, so the bytes pass through unchanged and
//! `is_protected()` says so.

/// Whether `protect` really protects anything on this system.
pub fn is_protected() -> bool {
    cfg!(windows)
}

#[cfg(not(windows))]
pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    Ok(plain.to_vec())
}

#[cfg(not(windows))]
pub fn unprotect(blob: &[u8]) -> Result<Vec<u8>, String> {
    Ok(blob.to_vec())
}

#[cfg(windows)]
pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    imp::run(plain, true)
}

#[cfg(windows)]
pub fn unprotect(blob: &[u8]) -> Result<Vec<u8>, String> {
    imp::run(blob, false)
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    pub fn run(input: &[u8], protect: bool) -> Result<Vec<u8>, String> {
        let source = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(input.len()).map_err(|_| "too much to protect".to_string())?,
            pbData: input.as_ptr() as *mut u8,
        };
        let mut result = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: `source` describes `input`, which outlives the call and is only read (the *mut is what the struct
        // field requires). The optional description, entropy and prompt arguments are null. `result` is a valid
        // place to write; on success Windows allocates its buffer, which we free with LocalFree below.
        let ok = unsafe {
            if protect {
                CryptProtectData(
                    &source,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut result,
                )
            } else {
                CryptUnprotectData(
                    &source,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut result,
                )
            }
        };
        if ok == 0 || result.pbData.is_null() {
            // SAFETY: GetLastError only reads the calling thread's error code.
            let code = unsafe { GetLastError() };
            return Err(format!("Windows data protection failed (error {code})"));
        }
        // SAFETY: on success `result` points to `cbData` bytes, valid until LocalFree. We copy them out first.
        let bytes = unsafe {
            let bytes = std::slice::from_raw_parts(result.pbData, result.cbData as usize).to_vec();
            LocalFree(result.pbData.cast());
            bytes
        };
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_protected_comes_back() {
        let blob = protect(b"a key").unwrap();
        assert_eq!(unprotect(&blob).unwrap(), b"a key");
    }
}
