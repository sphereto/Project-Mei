# crates/

Rust engine crates. Rules (ADR-0004, ADR-0003):

- Engine crates never depend on Tauri. A headless `engine-cli` host will use them for fast-forward simulation,
  replay and soak tests (Slice 2).
- Domain crates depend on shared type crates, not on each other. `runtime` wires them together.
- `unsafe` is denied workspace-wide. Only `platform-win` (Slice 1) may allow it, behind a safe API.

Current crates:

| Crate | Purpose |
|---|---|
| `sim` | Needs and emotions advanced lazily over elapsed time; threshold crossings; input journal; snapshot and restore (Slice 2a) |
| `engine-cli` | Headless host. `engine-cli simulate` fast-forwards days of simulated life and prints the curves |
| `overlay-core` | Pure logic for the Stage window: hit-map shapes, click-through state machine, cursor sampling rate (Slice 1) |
| `platform-win` | Win32 adapters behind safe functions; the only crate allowed `unsafe` (Slice 1) |
| `engine-core` | Placeholder that proved CI in Slice 0. Delete once a second real crate has shipped |

Try it:

```
cargo run -p engine-cli -- simulate \
  --profile characters/default-maid/profile/simulation.json \
  --schedule crates/engine-cli/fixtures/demo-schedule.json --days 7
```

Planned crates (names are suggestions): `runtime`, `sim`, `activities`, `director`, `memory`, `perception`,
`platform-win`, `mind`, `voice`, `permissions`, `tools`, `profile`, `scripting`, `store`, `egress`, `ipc`.
