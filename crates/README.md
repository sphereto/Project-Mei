# crates/

Rust engine crates. Rules (ADR-0004, ADR-0003):

- Engine crates never depend on Tauri. A headless `engine-cli` host will use them for fast-forward simulation,
  replay and soak tests (Slice 2).
- Domain crates depend on shared type crates, not on each other. `runtime` wires them together.
- `unsafe` is denied workspace-wide. Only `platform-win` (Slice 1) may allow it, behind a safe API.

Planned crates (names are suggestions): `runtime`, `sim`, `activities`, `director`, `memory`, `perception`,
`platform-win`, `mind`, `voice`, `permissions`, `tools`, `profile`, `scripting`, `store`, `egress`, `ipc`.
