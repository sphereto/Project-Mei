# Risk register

Updated at the end of each slice. Ratings are judgment calls.

| ID | Risk | Likelihood | Impact | Mitigation | Owner slice |
|---|---|---|---|---|---|
| R1 | WebView2 transparent overlay misbehaves (flash, shadow, input) | Medium | High | Spikes S1, S2, S4 first; Plan B native renderer | 1 |
| R2 | HD 520 cannot sustain a monitor-sized overlay plus a 60k-triangle model | Medium | High | Graphics presets, quality ladder, adaptive topology, low-poly local variant | 1 |
| R3 | Scope: many large subsystems, one developer | High | High | Vertical slices; depth presets; defer voice-in modes and editor polish | all |
| R4 | Rust learning curve and slow builds on 2C/8 GB | High | Medium | Simple code style, Linux CI for engine, small crates, rust notes in PRs | 0 to 2 |
| R5 | Brain-body contract complexity (resync, authority) | Medium | High | Spike S8, mock renderer tests, small message vocabulary | 3a |
| R6 | Continuous listening and screen awareness trust burden | Medium | High | Indicators, hard mute, panic hotkey, local processing, per-use defaults | 6 to 9 |
| R7 | Wake word flexibility and idle CPU on this laptop | High | Medium | Spike S10; start with push-to-talk; measure on battery | 8 |
| R8 | Default voice quality (breathy, soothing) | Medium | Medium | Listening tests S15; cloud TTS option | 7 |
| R9 | Memory privacy and unrecoverable encrypted data | Medium | High | Encryption at rest, recovery key, export, explicit delete | 2, 5 |
| R10 | Prompt injection through screen content | Medium | High | Taint rule, trusted prompts, command tiers, audit | 9 |
| R11 | Third-party model license limits distribution | Certain | Medium | ADR-0031: local-only; plan an original or licensed default model before any release | 11 |
| R12 | Free API quotas and training-on-prompts terms | High | Low | Mock and record-replay provider; synthetic data only with free tiers | 4 |
| R13 | Windows 11-only overlay problems found late | Medium | Medium | Borrow a Windows 11 machine at the end of Slice 1 and before release | 1, 11 |
| R14 | Student plan lapses, CI minutes drop to Free allowance | Low | Low | Linux-first CI, keep usage within Free limits | 0 |
| R15 | Simulation feels arbitrary or repetitive | Medium | Medium | Explainability traces, soak tests, simulation preview, needs-led defaults | 2, 3b |
| R16 | Animation throughput limits slice delivery | Medium | Medium | Per-slice animation drops; availability report; procedural reflexes cover gaps | all |
