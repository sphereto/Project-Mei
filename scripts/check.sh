#!/usr/bin/env bash
# Mirrors the Linux CI job. Run before every push.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
bash scripts/check-docs.sh
if command -v cargo-deny >/dev/null 2>&1; then cargo deny check; else echo "note: cargo-deny not installed, skipping"; fi
echo "all checks passed"
