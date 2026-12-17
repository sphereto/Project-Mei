# Mirrors the Linux CI job on Windows. Run before every push.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo fmt --manifest-path apps/stage/src-tauri/Cargo.toml -- --check
if (Get-Command pnpm -ErrorAction SilentlyContinue) { pnpm install --frozen-lockfile; pnpm web:check } else { Write-Host "note: pnpm not installed, skipping the Stage renderer checks" }
& "$PSScriptRoot/check-docs.ps1"
if (Get-Command cargo-deny -ErrorAction SilentlyContinue) { cargo deny check } else { Write-Host "note: cargo-deny not installed, skipping" }
Write-Host "all checks passed"
