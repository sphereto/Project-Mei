//! Encryption for the memory file (ADR-0021).
//!
//! The file is sealed with XChaCha20-Poly1305 under a random 256-bit key. The key is never stored as it is: a
//! `KeyKeeper` supplied by the host wraps it (on Windows with the per-user data protection service). The user can
//! also write the key down as a **recovery key**, which opens the file if the wrapped copy stops working.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

/// The first bytes of a sealed file. They are authenticated too, so a file cannot be relabelled.
const MAGIC: &[u8] = b"DCMEM1";
const NONCE_LEN: usize = 24;
pub const KEY_LEN: usize = 32;

/// Protects the key while it rests on disk. The host implements it, so this crate needs no `unsafe` code.
pub trait KeyKeeper: Send {
    fn wrap(&self, key: &[u8]) -> Result<Vec<u8>, String>;
    fn unwrap(&self, wrapped: &[u8]) -> Result<Vec<u8>, String>;
}

/// The key itself. It has no `Debug` on purpose, so it cannot end up in a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Key([u8; KEY_LEN]);

impl Key {
    pub fn random() -> Result<Self, String> {
        let mut bytes = [0u8; KEY_LEN];
        getrandom::fill(&mut bytes).map_err(|e| format!("no random numbers: {e}"))?;
        Ok(Self(bytes))
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// Eight groups of eight hex digits.
    pub fn to_recovery(&self) -> String {
        let hex: String = self.0.iter().map(|b| format!("{b:02x}")).collect();
        let groups: Vec<&str> = (0..hex.len()).step_by(8).map(|i| &hex[i..i + 8]).collect();
        groups.join("-")
    }

    /// Reads a typed or pasted recovery key; dashes, spaces and capitals do not matter.
    pub fn from_recovery(text: &str) -> Option<Self> {
        let digits: Vec<u32> = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_digit(16))
            .collect::<Option<_>>()?;
        if digits.len() != KEY_LEN * 2 {
            return None;
        }
        let bytes: Vec<u8> = digits.chunks(2).map(|p| (p[0] * 16 + p[1]) as u8).collect();
        Self::from_bytes(&bytes)
    }
}

/// Encrypts `plain`. Every call uses a new random nonce.
pub fn seal(key: &Key, plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(|e| format!("no random numbers: {e}"))?;
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let sealed = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: MAGIC,
            },
        )
        .map_err(|_| "could not encrypt".to_string())?;
    Ok([MAGIC, &nonce, &sealed].concat())
}

/// Decrypts a sealed file. `None` for the wrong key, a changed or cut-off file, or something else entirely.
pub fn open(key: &Key, file: &[u8]) -> Option<Vec<u8>> {
    let rest = file.strip_prefix(MAGIC)?;
    if rest.len() < NONCE_LEN {
        return None;
    }
    let (nonce, sealed) = rest.split_at(NONCE_LEN);
    XChaCha20Poly1305::new((&key.0).into())
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: sealed,
                aad: MAGIC,
            },
        )
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sealed_opens_only_with_the_same_key_and_unchanged() {
        let key = Key::random().unwrap();
        let file = seal(&key, b"my name is Sam").unwrap();
        assert!(!file.windows(3).any(|w| w == b"Sam"));
        assert_eq!(open(&key, &file).unwrap(), b"my name is Sam");
        assert_ne!(
            seal(&key, b"my name is Sam").unwrap(),
            file,
            "a new nonce each time"
        );
        assert!(open(&Key::random().unwrap(), &file).is_none());
        let mut changed = file.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(open(&key, &changed).is_none());
        assert!(open(&key, &file[..10]).is_none());
        assert!(open(&key, b"{}").is_none());
    }

    #[test]
    fn a_recovery_key_reads_back_however_it_is_typed() {
        let key = Key::random().unwrap();
        let text = key.to_recovery();
        assert_eq!(text.len(), 64 + 7);
        assert!(Key::from_recovery(&text) == Some(key.clone()));
        let messy = format!("  {} ", text.to_uppercase().replace('-', " "));
        assert!(Key::from_recovery(&messy) == Some(key));
        assert!(Key::from_recovery("1234").is_none());
        assert!(Key::from_recovery(&"g".repeat(64)).is_none());
    }
}
