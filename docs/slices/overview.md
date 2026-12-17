# Slice plan overview

Sizes are relative (S, M, L, XL) and a judgment call. There are no dates; pace depends on available time.
Decision: ADR-0002.

```
Slice 0 Ground
   ├─▶ Slice 1 She appears (overlay spikes)  ─────────────┐
   └─▶ Slice 2 She has a pulse (headless engine) ─────────┤
                                                           ▼
                                           Slice 3a She is driven by the brain
                                                           ▼
                                           Slice 3b She reacts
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
Status: Slice 2 increment 2a (simulation core) is built because the overlay spikes need the Windows laptop;
see `slice-02-she-has-a-pulse.md`. Slice 1 is still the first thing to do on the laptop.
The permission broker's first version arrives in Slice 6, before any sensing beyond her own windows and cursor.

| Slice | Name | Size | Demo |
|---|---|---|---|
| 0 | Ground | S | Docs committed, CI green on Linux and Windows, local checks work |
| 1 | She appears | L | Transparent Stage shows the VRM, click-through works, gaze follows cursor, graphics presets and quality ladder, S1 S2 S4 S7 S17 results |
| 2 | She has a pulse | M to L | `engine-cli simulate --days 7` prints plausible curves; restart restores; replay is identical; encrypted store builds |
| 3a | She is driven by the brain | L | Engine drives wander on the taskbar; closing the Stage does not stop her; reattach resumes |
| 3b | She reacts | L | Sits, rests, sleeps visibly; pat, poke, drag, throw reactions; reaction ladders |
| 4 | She speaks | L | Chat with subtitles and gestures; budget meter; mock and real provider; offline phrase-bank fallback |
| 5 | She remembers | L | Recall across days; memory browser; archive and recall |
| 6 | She notices | M to L | Reacts to app switches at Aware level; sits on window edges; permission broker v1 |
| 7 | She has a voice | M | TTS with lip-sync and cached lines; hybrid local or cloud |
| 8 | She listens | L | Push-to-talk, wake word, optional continuous listening with indicators and hard mute |
| 9 | She acts | M to L | Templates, free-form with confirmation, restricted refused; audit viewer; on-demand perception tools |
| 10 | Make her yours | XL (incremental) | Create a second character from the UI; simulation preview; scripts |
| 11 | Release readiness | M | Clean install and upgrade on Windows 10 and 11; public-release checklist |

## Definition of done (every slice)

1. The demo script runs on the reference laptop (and Windows 11 where the slice touches overlay, GPU or audio).
2. CI is green and new logic has tests.
3. Measurements relevant to the slice are recorded against the proposed targets (`docs/measurements/`).
4. ADRs and docs are updated; spike results are recorded as addenda or new ADRs.
5. No unexplained TODOs; known issues are listed in the done-report.
6. A short screen recording of the demo is kept with the done-report.
