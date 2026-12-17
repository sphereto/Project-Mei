//! Placeholder crate proving the workspace, lints and CI work (Slice 0).
//!
//! Real engine crates (runtime, sim, store, profile) arrive in Slice 2.
//! See `docs/slices/slice-00-ground.md`.

/// Name of the engine, used by smoke tests.
pub const ENGINE_NAME: &str = "desktop-companion-engine";

/// Returns this crate's version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_not_empty() {
        assert!(!version().is_empty());
    }

    #[test]
    fn engine_name_is_stable() {
        assert_eq!(ENGINE_NAME, "desktop-companion-engine");
    }
}
