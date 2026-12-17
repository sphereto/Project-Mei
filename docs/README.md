# Documentation index

Start here. Documents are written to be read in this order.

1. `vision/product-vision.md` — what we are building, principles, confirmed requirements.
2. `architecture/overview.md` — the system in one picture: engine (brain), Stage (body), Companion (UI).
3. `architecture/engine-concepts.md` — simulation, personality development, activities, memory, perception.
4. `architecture/embodiment-contract.md` — the message contract between the Rust engine and the renderer.
5. `architecture/windowing-and-overlay.md` — transparent Stage window, click-through, Companion window.
6. `architecture/graphics-presets.md` — Potato / Low / Medium / High / Max renderer options and render tiers.
7. `adr/` — numbered architecture decision records. Read `adr/README.md` for the index and status meanings.
8. `slices/` — the delivery plan: overview, charter template, and per-slice charters.
9. `guides/` — local setup, testing, animation authoring, VRM checklist, Rust learning plan, hardware baseline.
10. `security/` — permission policy, command execution policy, threat model.
11. `specs/` — the full v0.2 and v0.3 specifications (see `specs/README.md`).
12. `glossary.md`, `risks.md`, `open-decisions.md` — living reference documents.

## Maintenance rules

1. A behavior change updates its doc in the same pull request.
2. Accepted ADRs are immutable. A change is a new ADR that supersedes the old one.
3. Every slice ends with a short done-report in `slices/`.
4. `open-decisions.md` and `risks.md` are kept current at the end of each slice.
