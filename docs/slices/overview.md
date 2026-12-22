# Slice plan overview

> **Changed 2026-12-22 (ADR-0036):** slices 6 to 11 below are replaced by `mate-plan.md`. Kept as history.

Sizes are relative (S, M, L, XL) and a judgment call. There are no dates; pace depends on available time.
Decision: ADR-0002.

```
Slice 0 Ground
   ├─▶ Slice 1 She appears (overlay spikes)  ─────────────┐
   └─▶ Slice 2 She has a pulse (headless engine) ─────────┤
                                                           ▼
                                           Slice 3a She is driven by the brain
                                                           ▼
                                           Slice 3b She can be moved (drag, fall, hide at the edge, peek)
                                                           ▼
                                           Slice 3c She perches (sits on window title bars)
                                                           ▼
                                           Slice 3d She reacts
                                                           ▼
                                           Slice 4 She speaks
                         ┌─────────────────────┬───────────┴──────────┐
                         ▼                     ▼                      ▼
                  Slice 5 Memory        Slice 6 Perception      Slice 7 Voice out
                         │                     │                      ▼
                         │                     ▼               Slice 8 Voice in
                         │              Slice 9 She acts
                         └──────────┬──────────┘
                                    ▼
                         Slice 10 Make her yours ──▶ Slice 11 Release readiness
```

Slice 1 first (largest platform risk, cheap to fail early). If an overlay spike is blocked, switch to Slice 2.
Status: Slice 1 is built and verified as far as Linux allows (it still needs its first run on Windows; see the
checklist in `slice-01-she-appears.md`). Slice 2 increment 2a (simulation core) is built too.
Slice 3a increment 1 (the brain drives her walking; closing the Stage does not stop her) is built; see
`slice-03a-driven-by-the-brain.md`. Slice 3b increment 1 (drag, fall, hide at the edge, peek) is built; see
`slice-03b-she-can-be-moved.md`. Slice 3c increment 1 (sit on window title bars) is built; see
`slice-03c-she-perches.md`. Slice 3d increments 1 and 2 (poke ladder, pats, rest and sleep, landing reactions, hiding by choice) are built; see
`slice-03d-she-reacts.md`. Slice 4a (offline phrase bank and subtitles) is built; see `slice-04a-she-speaks.md`. Slice 4b (offline chat in a separate Companion window) is built; see `slice-04b-she-talks-back.md`. Slice 4c (the provider layer: mock provider, budget meter, fallback; no real network adapter yet) is built; see `slice-04c-provider-and-budget.md`. Slice 4d (real providers over HTTP through the egress gateway; the key is read from the environment for now) is built; see `slice-04d-real-providers.md`. Slice 4e (an AI settings panel in the chat window and the API key in Windows Credential Manager) is built; see `slice-04e-settings-and-key.md`. Slice 5a (she remembers facts and your recent conversation, with a memory panel) and 5b (that memory is encrypted, with a recovery key) are built; see `slice-05a-she-remembers.md` and `slice-05b-her-memory-is-encrypted.md`.
The permission broker's first version arrives in Slice 6, before any sensing beyond her own windows and cursor.

| Slice | Name | Size | Demo |
|---|---|---|---|
| 0 | Ground | S | Docs committed, CI green, local checks work |
| 1 | She appears | L | Transparent Stage shows the VRM, click-through works, gaze follows cursor, hides under fullscreen apps, three graphics presets |
| 2 | She has a pulse | M to L | `engine-cli simulate --days 7` prints plausible curves; restart restores; replay is identical; encrypted store builds |
| 3a | She is driven by the brain | L | Engine drives wander on the taskbar; closing the Stage does not stop her; reattach resumes |
| 3b | She can be moved | M | Drag her anywhere; she dangles, falls and lands; drop her at a side of the screen and she hides there; hover the mouse near and she peeks out; click the sliver to bring her out |
| 3c | She perches | M | She sits on the title bar of a window and goes with it when it moves; if the window closes or minimizes she drops to the next surface or the floor; can also be dragged onto a title bar |
| 3d | She reacts | L | Sits, rests, sleeps visibly; pat, poke, throw reactions; reaction ladders |
| 4 | She speaks | L | Chat with subtitles and gestures; budget meter; mock and real provider; offline phrase-bank fallback |
| 5 | She remembers | L | Recall across days; memory browser; archive and recall |
| 6 | She notices | M to L | Reacts to app switches at Aware level; sits on window edges; permission broker v1 |
| 7 | She has a voice | M | TTS with lip-sync and cached lines; hybrid local or cloud |
| 8 | She listens | L | Push-to-talk, wake word, optional continuous listening with indicators and hard mute |
| 9 | She acts | M to L | Templates, free-form with confirmation, restricted refused; audit viewer; on-demand perception tools |
| 10 | Make her yours | XL (incremental) | Create a second character from the UI; simulation preview; scripts |
| 11 | Release readiness | M | Clean install and upgrade on Windows 10 and 11; public-release checklist |

## Definition of done (every slice, ADR-0035)

1. The demo works on the machine you develop on.
2. CI is green and new logic has tests.
3. Docs touched by the change are updated; known issues are a few lines in the slice file.
