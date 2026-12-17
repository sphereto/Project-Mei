# Local development setup (Windows 10, 2 cores, 8 GB RAM)

Verify current versions and installers when you install.

## Toolchain

1. **Rust** via rustup, MSVC toolchain, stable. Then pin the exact version in `rust-toolchain.toml`.
2. **Visual Studio Build Tools** with the "Desktop development with C++" workload.
3. **Node.js LTS** and **pnpm**.
4. **Git**, and a GitHub account with the repository (private).
5. **WebView2 runtime** (usually present with Edge on Windows 10 22H2; Tauri's installer can bootstrap it).
6. **Blender** (4.2 LTS or newer) and the **VRM Add-on for Blender** from the Blender Extensions platform.
7. **VS Code** with rust-analyzer (see `.vscode/extensions.json`).
8. Optional: `cargo install cargo-deny` for local license and advisory checks.

## Daily commands

```
./scripts/check.ps1        # fmt, clippy, tests, docs checks, cargo-deny if installed
cargo check                # fastest feedback while editing
cargo test -p <crate>      # one crate
```

## Building on a memory-limited machine

- Keep engine crates small and separate so most edits rebuild only a few crates.
- Prefer `cargo check` while iterating; run full builds less often.
- If memory runs short, limit parallelism: `cargo build -j 2`.
- Add the `target/` folder to Windows Defender exclusions (Settings, Virus and threat protection, Exclusions).
- Close the browser and other heavy apps during full builds.
- Let Linux CI run engine tests; run Windows-specific tests locally only when touching platform code.
- Build the Tauri app (Slice 1 onward) less often than you test the engine.

## Local-only assets

Put your development model and other large or third-party assets in `assets-local/` (git-ignored). Never
commit them or upload them to CI. Record each in `docs/measurements/asset-ledger.md` (name, SHA-256, source,
license summary).

## Power and measurement hygiene

For any performance measurement: fixed display brightness, other apps closed, two minutes warm-up, five
minutes recording, AC and battery runs separately. See `hardware-baseline.md`.
