//! Keeping a secret (an API key) where it belongs.
//!
//! On Windows the secret goes into **Credential Manager**, which encrypts it for the signed-in user; it is never written
//! to one of our own files. The interface is write-only in spirit: callers can store, check for, read (for use) and
//! forget a secret, and nothing here ever prints one.
//!
//! On other systems (development on Linux or macOS) there is no such store, so the secret lives in memory for the
//! life of the program only. `storage()` says which of the two is in effect so the UI can tell the user honestly.

use std::fmt;

/// Where secrets end up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    /// Windows Credential Manager: survives restarts, protected by the user's Windows sign-in.
    Secure,
    /// Memory only: gone when the program quits.
    Session,
}

pub fn storage() -> Storage {
    if cfg!(windows) {
        Storage::Secure
    } else {
        Storage::Session
    }
}

#[derive(Debug)]
pub struct CredentialError(pub String);

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CredentialError {}

/// The name a secret is stored under, prefixed so ours are easy to recognise in Credential Manager.
fn target_name(name: &str) -> String {
    format!("DesktopCompanion/{name}")
}

/// The secret called `name`, or `None` if there is none.
pub fn read(name: &str) -> Result<Option<String>, CredentialError> {
    imp::read(&target_name(name))
}

pub fn write(name: &str, secret: &str) -> Result<(), CredentialError> {
    if secret.is_empty() {
        return Err(CredentialError("an empty secret is not stored".into()));
    }
    imp::write(&target_name(name), secret)
}

/// Forgets the secret. Forgetting one that is not there is fine.
pub fn delete(name: &str) -> Result<(), CredentialError> {
    imp::delete(&target_name(name))
}

#[cfg(not(windows))]
mod imp {
    use super::CredentialError;
    use std::collections::HashMap;
    use std::sync::Mutex;

    static SESSION: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

    fn with<T>(f: impl FnOnce(&mut HashMap<String, String>) -> T) -> T {
        let mut guard = SESSION.lock().unwrap_or_else(|p| p.into_inner());
        f(guard.get_or_insert_with(HashMap::new))
    }

    pub fn read(target: &str) -> Result<Option<String>, CredentialError> {
        Ok(with(|m| m.get(target).cloned()))
    }

    pub fn write(target: &str, secret: &str) -> Result<(), CredentialError> {
        with(|m| m.insert(target.to_string(), secret.to_string()));
        Ok(())
    }

    pub fn delete(target: &str) -> Result<(), CredentialError> {
        with(|m| m.remove(target));
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use super::CredentialError;
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };

    /// Windows wants NUL-terminated UTF-16.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn last_error(what: &str) -> CredentialError {
        // SAFETY: GetLastError only reads the calling thread's error code; it has no preconditions.
        let code = unsafe { GetLastError() };
        CredentialError(format!("{what} failed (Windows error {code})"))
    }

    pub fn read(target: &str) -> Result<Option<String>, CredentialError> {
        let target = wide(target);
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `target` is a NUL-terminated UTF-16 string that outlives the call, and `found` is a valid place for
        // the function to put a pointer. On success Windows allocates the record, which we free with CredFree below.
        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) };
        if ok == 0 {
            // SAFETY: as in `last_error`.
            return if unsafe { GetLastError() } == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err(last_error("reading the stored key"))
            };
        }
        // SAFETY: CredReadW succeeded, so `found` points to a valid CREDENTIALW whose blob (`CredentialBlob`,
        // `CredentialBlobSize` bytes) stays valid until CredFree. We copy the bytes out before freeing.
        let secret = unsafe {
            let record = &*found;
            let bytes = if record.CredentialBlob.is_null() {
                &[][..]
            } else {
                std::slice::from_raw_parts(
                    record.CredentialBlob,
                    record.CredentialBlobSize as usize,
                )
            };
            let text = String::from_utf8(bytes.to_vec());
            CredFree(found as *const std::ffi::c_void);
            text
        };
        secret
            .map(Some)
            .map_err(|_| CredentialError("the stored key is not valid text".into()))
    }

    pub fn write(target: &str, secret: &str) -> Result<(), CredentialError> {
        let mut target = wide(target);
        let blob = secret.as_bytes();
        let size = u32::try_from(blob.len())
            .map_err(|_| CredentialError("the secret is too long".into()))?;
        // An all-zero CREDENTIALW is valid (every pointer null, every number zero); we fill in what we use.
        // SAFETY: CREDENTIALW is plain data for which all-zero bytes are a valid value.
        let mut record: CREDENTIALW = unsafe { std::mem::zeroed() };
        record.Type = CRED_TYPE_GENERIC;
        record.TargetName = target.as_mut_ptr();
        record.CredentialBlobSize = size;
        record.CredentialBlob = blob.as_ptr() as *mut u8;
        record.Persist = CRED_PERSIST_LOCAL_MACHINE;
        // SAFETY: `record` is fully initialised; `target` and `blob` outlive the call. CredWriteW only reads through
        // the blob pointer (the cast to *mut is because the struct field has that type) and copies what it needs.
        let ok = unsafe { CredWriteW(&record, 0) };
        if ok == 0 {
            Err(last_error("storing the key"))
        } else {
            Ok(())
        }
    }

    pub fn delete(target: &str) -> Result<(), CredentialError> {
        let target = wide(target);
        // SAFETY: `target` is a NUL-terminated UTF-16 string that outlives the call.
        let ok = unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
        // SAFETY: as in `last_error`.
        if ok == 0 && unsafe { GetLastError() } != ERROR_NOT_FOUND {
            Err(last_error("forgetting the key"))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // These run on the non-Windows (session) store. The Windows store is checked by running the app on Windows.
    #[cfg(not(windows))]
    #[test]
    fn a_secret_can_be_stored_read_and_forgotten() {
        assert_eq!(read("test-key-a").unwrap(), None);
        write("test-key-a", "sk-123").unwrap();
        assert_eq!(read("test-key-a").unwrap().as_deref(), Some("sk-123"));
        write("test-key-a", "sk-456").unwrap();
        assert_eq!(
            read("test-key-a").unwrap().as_deref(),
            Some("sk-456"),
            "writing replaces"
        );
        delete("test-key-a").unwrap();
        assert_eq!(read("test-key-a").unwrap(), None);
        delete("test-key-a").unwrap(); // forgetting twice is fine
    }

    #[cfg(not(windows))]
    #[test]
    fn empty_secrets_are_refused_and_names_are_prefixed() {
        assert!(write("test-key-b", "").is_err());
        assert_eq!(target_name("api-key"), "DesktopCompanion/api-key");
        assert_eq!(storage(), Storage::Session);
    }
}
