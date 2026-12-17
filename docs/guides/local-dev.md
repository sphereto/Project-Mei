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

## Getting a Windows test build

- **On your machine:** `./scripts/package-windows.ps1` (add `-Profile release` for the optimized build). It
  produces `dist-windows/DesktopCompanion-test.zip` with `stage-app.exe`, `run-stage.ps1` and a README.
- **From GitHub:** push the repository, open Actions, choose "windows", Run workflow (pick debug or release).
  When it finishes, download "DesktopCompanion-test-windows" from the run's Artifacts. The same workflow also
  runs on every push to `main` and on pull requests labelled `windows`.
- The debug build opens a console window with logs; the release build has no console.

## Running the Stage (Slice 1)

```
pnpm install
pnpm stage:dev                 # Tauri app with hot reload; she appears bottom-right
pnpm web:dev                   # just the renderer in a browser tab: http://localhost:1420/?debug=1
```

- Quit from the tray icon (menu: Quit Companion). The Stage has no frame and no taskbar button.
- `COMPANION_LOG=1` prints what the native side is doing (click-through changes, hit-map updates). Renderer
  errors always print to the terminal.
- `COMPANION_AUTOQUIT_SECS=30` makes the app exit by itself.
- `COMPANION_MODEL=C:\path\model.vrm` loads a model from anywhere; otherwise `assets-local/model.vrm`.
- `COMPANION_DEBUG=1` outlines the hit-map in green and shows model, fps and render tier in the corner.
  `COMPANION_QUALITY=low|medium|high` picks a graphics preset. In a browser tab use `?debug=1&quality=low`.
- Performance: nothing is gated (ADR-0035). If it feels slow, see `hardware-baseline.md`.
