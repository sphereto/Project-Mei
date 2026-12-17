# Graphics presets and render tiers

Decision: ADR-0035 (supersedes ADR-0033). The values live in `packages/stage/src/presets.ts`.

## Setting

`quality` = `auto` | `low` | `medium` | `high`. `auto` currently resolves to `medium`; a capability probe can
replace that later. Query-string override for testing: `?quality=low`.

## Presets

| Parameter | low | medium | high |
|---|---|---|---|
| ACTIVE frame cap | 30 | 60 | 60 |
| IDLE frame cap | 15 | 30 | 30 |
| RESTING frame cap | 8 | 15 | 20 |
| SLEEP frame cap | 3 | 5 | 8 |
| Render scale | 0.75 | 1.0 | 1.0 |
| Anti-aliasing | off | on | on |

## Render tiers

| Tier | When |
|---|---|
| ACTIVE | Pointer near her, interaction, reaction |
| IDLE | Ambient standing |
| RESTING | Calm for a while |
| SLEEP | Calm for a long while (later: she is asleep) |
| SUSPENDED | Hidden, fullscreen app in front, window not visible; rendering stops |

Entering ACTIVE is immediate; leaving takes a few seconds of calm. Animation time is continuous, so skipped
frames never slow motion.

## Deferred (ADR-0035)

Potato and Max presets, per-parameter overrides, battery rule, the runtime governor that steps quality down,
low-end model variants and the low-end pack validator profile.
