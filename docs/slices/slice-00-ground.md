# Slice 0: Ground

**Size:** S. **Goal:** the project is ready to build on, and nothing else. No product behavior.

## Checks on the laptop (record in `docs/measurements/hardware-baseline.md`)

- Windows version and build (`winver`), expected Windows 10 22H2.
- Display scale percentage; GPU model in Device Manager (Intel HD Graphics 520); Intel graphics driver version and date.
- Free RAM at idle with usual apps closed; free disk space.
- WebView2 runtime version; battery health; active power plan.

## Toolchain (verify current versions when installing)

Rust stable with the MSVC toolchain through rustup; Visual Studio Build Tools with the C++ workload; Node LTS
with pnpm; Git; Blender 4.2 LTS or newer with the VRM add-on from the Blender Extensions platform; VS Code with
rust-analyzer. See `docs/guides/local-dev.md`.

## Tasks (in order)

1. Create the private GitHub repository; enable protected branches and required checks (available on Pro).
2. Push this repository skeleton (docs, ADRs, workspace, CI, scripts).
3. Run `scripts/check.ps1` locally; fix anything that differs on your machine (toolchain version, lints).
4. Pin the exact Rust version in `rust-toolchain.toml`.
5. Pin third-party GitHub Actions to commit SHAs; confirm `cargo deny check` passes with `deny.toml`.
6. Confirm CI is green on Linux and (via the `windows` label or manual dispatch) Windows. Record minutes used
   per run and set a monthly budget alert.
7. Export the planning document as Markdown and commit it under `docs/specs/` (see `docs/specs/README.md`).
8. Write the hardware baseline procedure results template (`docs/guides/hardware-baseline.md`) and fill in
   the laptop facts above.
9. Create `docs/measurements/asset-ledger.md` entries for the development model (name, SHA-256, source, license
   summary). Keep the model itself in `assets-local/`.
10. Install and test Blender with the VRM add-on (import the model, confirm the panels open).

## Exit criteria

CI green on both runners; docs and ADRs committed; the one-command check works locally; the baseline
procedure and laptop facts are documented; the model is recorded in the ledger and kept out of git.

## Rust focus

Toolchain, cargo workspaces, `rustfmt`, `clippy`, running tests.

## Windows 11 verification

This CPU is not on Windows 11's supported list, so a local VM may refuse to install. Plan to borrow a Windows
11 machine at the end of Slice 1 and before release.
