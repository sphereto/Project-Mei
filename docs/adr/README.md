# Architecture decision records

One decision per file, named `NNNN-short-title.md`. Use `0000-template.md`. Accepted ADRs are immutable;
supersede them with a new ADR.

## Status meanings

- **Accepted:** explicitly confirmed by the project owner.
- **Accepted (provisional):** recommended in the design; work proceeds on it, subject to its spike or gate.
- **Accepted (by default):** proposed with a default; the owner told us to continue with defaults. Security
  related ones require re-confirmation before implementation (see ADR-0016).
- **Proposed:** needs confirmation.
- **Superseded by ADR-XXXX:** replaced.

## Index

| ADR | Decision | Status |
|---|---|---|
| 0001 | Record decisions as ADRs; docs-as-code | Accepted (by use) |
| 0002 | Deliver in vertical slices | Accepted |
| 0003 | Rust engine is authoritative; TypeScript is the body | Accepted (provisional) |
| 0004 | Engine in-process, Tauri-agnostic, headless-capable | Accepted (provisional) |
| 0005 | Contracts authored in Rust, generated for TypeScript | Accepted (provisional) |
| 0006 | Embodiment contract with a virtual body | Accepted (provisional) |
| 0007 | Stage: transparent overlay, monitor-sized, native hit-map | Accepted (provisional) |
| 0008 | Single monitor in v1 | Accepted |
| 0009 | Companion window; docking is placement | Accepted (provisional) |
| 0010 | Simulation: three levels, lazy analytic time, determinism | Superseded by ADR-0036 |
| 0011 | Personality development is gated, bounded and journaled | Superseded by ADR-0036 |
| 0012 | Activity engine: data-driven, event-driven selection | Superseded by ADR-0036 |
| 0013 | Memory lifecycle with archive status; no automatic deletion | Accepted (provisional) |
| 0014 | Perception is local triage; Aware by default; no continuous screenshots | Accepted |
| 0015 | Permission broker with perceive, act and egress families | Accepted (provisional) |
| 0016 | Command execution in three tiers | Accepted (by default); re-confirm at Slice 9 |
| 0017 | Egress gateway, secrets, provider adapters and the $5 default cap | Accepted |
| 0018 | Zero-cost ambient life; response ladder | Accepted (provisional) |
| 0019 | In-scene 3D subtitles | Accepted (provisional) |
| 0020 | Voice: Rust audio, hybrid TTS, staged input modes | Accepted |
| 0021 | Whole-database encryption at rest | Accepted (by default) |
| 0022 | VRM-only characters; pack structure; props and accessories allowed | Accepted |
| 0023 | Scripting in a sandboxed JavaScript runtime | Proposed |
| 0024 | Supported Windows versions | Accepted |
| 0025 | Private repository, CI strategy and security tooling | Accepted (by default) |
| 0026 | Public-release readiness constraints | Proposed |
| 0027 | Animation authored by you; semantic slots; validation | Accepted |
| 0028 | Default character presence and initiative profile | Superseded by ADR-0036 |
| 0029 | This laptop is the performance floor | Superseded by ADR-0035 |
| 0030 | A mock and record-replay provider for development | Accepted (by default) |
| 0031 | Development model and shipped model are separate | Accepted |
| 0032 | Profile files are JSON, schema-validated, UI-edited | Accepted (by default) |
| 0033 | Graphics presets (Potato, Low, Medium, High, Max) and render tiers | Superseded by ADR-0035 |
| 0034 | Development-only tolerance for VRM 0.x | Proposed |
| 0035 | Lean delivery: no hardware gating, no measurement ceremony | Accepted |
| 0036 | A desktop mate and assistant; life simulation discontinued | Accepted |
| 0037 | Opening apps from your own words | Accepted |
| 0038 | Modular CI for a public repository | Accepted |
