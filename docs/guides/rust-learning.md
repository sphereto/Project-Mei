# Rust learning plan

| Slice | Rust area introduced |
|---|---|
| 0 | Toolchain, cargo workspaces, rustfmt, clippy, running tests |
| 2 | Core language on pure logic: structs, enums, traits, ownership and borrowing, `Result`, serde, unit and property tests |
| 1 | Win32 calls through the `windows` crate, with `unsafe` confined to one small reviewed module behind a safe API |
| 3a | Async basics, channels and the actor pattern, kept narrow |
| 4 onward | Network clients, SQLite access, audio threads, each as needed |

Slice 2 is the best place to learn the language and the best calibration point for how long the rest will take.

## Working agreement

- Code stays simple: owned data, enums, message passing. No clever lifetimes, heavy generics, procedural
  macros or `unsafe` beyond the isolated Win32 module unless an ADR records why.
- Each pull request includes a short "Rust notes" section explaining anything new.
- For tricky parts the design is explained before the code is written.
- `clippy` and `rustfmt` gate CI and double as teachers.
- Reference reading (not prerequisites): the Rust book, Rust by Example, Rustlings, and Tokio's tutorial before
  Slice 3a.
