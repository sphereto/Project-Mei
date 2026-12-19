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
| `brain` | Chooses what she does (stand or walk) by utility scoring with a seeded softmax; the engine-side virtual body; deadline-driven, snapshot and restore; handled states (held, falling, hidden at an edge, perched on a window) and the window-edge geometry (Slices 3a-3c) |
| `engine-cli` | Headless host. `engine-cli simulate` fast-forwards days of simulated life; `engine-cli life` prints what she chooses to do |
| `overlay-core` | Pure logic for the Stage window: hit-map shapes, click-through state machine, cursor sampling rate (Slice 1) |
| `platform-win` | Win32 adapters behind safe functions (cursor, full-screen check, window list); the only crate allowed `unsafe` (Slices 1, 3c) |
| `engine-core` | Placeholder that proved CI in Slice 0. Delete once a second real crate has shipped |

Try it:

```
cargo run -p engine-cli -- simulate \
  --profile characters/default-maid/profile/simulation.json \
  --schedule crates/engine-cli/fixtures/demo-schedule.json --days 7
```

```
cargo run -p engine-cli -- life \
  --profile characters/default-maid/profile/simulation.json \
  --activities characters/default-maid/profile/activities.json --hours 2 --seed 1
```

Planned crates (names are suggestions): `runtime`, `sim`, `activities`, `director`, `memory`, `perception`,
`platform-win`, `mind`, `voice`, `permissions`, `tools`, `profile`, `scripting`, `store`, `egress`, `ipc`.
