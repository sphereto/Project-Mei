# Mirrors the Linux CI job on Windows. Run before every push.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
& "$PSScriptRoot/check-docs.ps1"
if (Get-Command cargo-deny -ErrorAction SilentlyContinue) { cargo deny check } else { Write-Host "note: cargo-deny not installed, skipping" }
Write-Host "all checks passed"
