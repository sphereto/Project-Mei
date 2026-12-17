# Slice 0: Ground

**Goal:** the project can be built and checked, nothing else. Trimmed by ADR-0035: no hardware survey, no
baseline procedure, no asset-ledger ceremony.

## Done

- Docs, ADRs, workspace, lints, `scripts/check.*` and CI exist and pass (`cargo deny` fixed in Slice 2a).

## Still to do on your machine (about 15 minutes)

1. Install the toolchain from `docs/guides/local-dev.md` and run `scripts/check.ps1`.
2. Push to a private GitHub repository and confirm CI is green (the Windows job builds the Stage app).
3. Put your development VRM in `assets-local/model.vrm` (git-ignored). The Stage loads it automatically.

Optional and dropped unless you want them: pinning Actions to commit SHAs, pinning the exact Rust version,
committing the planning spec under `docs/specs/`, recording the model in `docs/measurements/asset-ledger.md`.
