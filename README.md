# Desktop Companion (working title)

A Windows desktop virtual AI companion: a configurable 3D VRM character who lives on your desktop with an
ongoing simulated life (needs, emotions, habits, memory) and uses an AI model as one of her faculties.

> **Status: planning complete, Slice 0 (ground) in progress, Slice 2a (simulation core) built.**
> There is no app yet; the engine runs headless through `engine-cli`. Read `docs/README.md` first.

## What this repository contains

| Path | Purpose |
|---|---|
| `docs/` | Vision, architecture, ADRs, slice plans, guides, security policy, measurements |
| `crates/` | Rust engine crates (Tauri-agnostic): `sim` (simulation core), `engine-cli` (headless host), a CI placeholder |
| `apps/` | The Tauri app (Stage and Companion windows). Empty until Slice 1 |
| `packages/` | TypeScript packages (renderer, UI, generated contracts). Empty until Slice 1 |
| `characters/` | Character packs (data only, no large binaries). `default-maid` holds draft profile data |
| `scripts/` | One-command local checks that mirror CI |
| `assets-local/` | **Git-ignored.** Local models and large assets. See ADR-0031 |

## Quick start (once the toolchain is installed, see `docs/guides/local-dev.md`)

```
# Linux / macOS / Git Bash
./scripts/check.sh

# Windows PowerShell
./scripts/check.ps1
```

## Assets and licensing

- Large or third-party assets (VRM models, FBX, PSD, Blender files) are **never committed**. Put them in
  `assets-local/`. The development test model is third-party and is for local testing only (ADR-0031).
- This repository is private. No license has been chosen yet; all rights reserved until ADR-0026 is decided.

## Working agreements

- Work in thin vertical slices (ADR-0002). Each slice has a charter before and a done-report after.
- Decisions are recorded as ADRs in `docs/adr/`. Accepted ADRs are immutable; supersede, do not edit.
- Docs change in the same pull request as the behavior they describe.
