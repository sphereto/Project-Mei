# Graphics presets and render tiers

Authoritative decision: ADR-0033 (presets and tiers), ADR-0029 (the reference laptop is the performance
floor). **Every value below is a proposed starting point.** Slice 1 (spike S1) measures them on the HP
EliteBook 850 G3 (Intel HD Graphics 520, 1080p) and the numbers are then adjusted. Nothing here is a guarantee.

## The setting

`renderer.quality` = `auto` | `potato` | `low` | `medium` | `high` | `max`

- **Auto (recommended default):** a short capability probe at first run (and on demand) picks a starting
  preset; the runtime governor can then step down, never above that preset.
- A preset sets a **ceiling**. The governor may reduce quality dynamically if frame time exceeds its limit, and
  may restore it when load drops, but never exceeds the chosen preset.
- **Advanced overrides:** each parameter below can be overridden individually. Overrides are shown as
  "Custom" in the UI.
- **Battery:** an optional rule drops one preset step while on battery power (default on for laptops).
- The expected result for the reference laptop is `potato` or `low`; this is a hypothesis for S1 to test.

## Preset parameters (proposed)

| Parameter | Potato | Low | Medium | High | Max |
|---|---|---|---|---|---|
| ACTIVE tier frame cap | 30 | 30 | 60 | 60 | Display rate (up to 120) |
| IDLE tier frame cap | 15 | 20 | 30 | 30 | 60 |
| RESTING tier frame cap | 8 | 10 | 15 | 20 | 30 |
| SLEEP tier frame cap | 3 | 4 | 5 | 8 | 15 |
| Render scale | 0.75 | 1.0 | 1.0 | 1.0 | 1.25 |
| Anti-aliasing | None | None | Canvas MSAA | Canvas MSAA | Render-target MSAA 4x |
| MToon outlines | Off | Off | Thin | Full | Full |
| Material features | Simplified (no rim, matcap, emissive) | Reduced (no matcap) | Full | Full | Full |
| Texture size cap at load | 512 | 1024 | 2048 | 2048 | Native, up to 4096 |
| Spring bones (update rate, substeps) | 20 Hz, 1, reduced chains | 30 Hz, 1 | 60 Hz, 1 | 60 Hz, 2 | 60 Hz, 3 |
| Morph targets kept | Essential only | Essential plus emotions | All | All | All |
| Contact shadow | Off | Off | Soft blob | Soft blob | Soft blob, higher resolution |
| Subtitle text | Low-resolution SDF, simple outline | Standard | Standard | High quality | High quality |
| Texture anisotropy | 1 | 1 | 2 | 4 | 8 |
| Decorative effects | Off | Off | Minimal | On | On |
| Optional model variant | `potato` LOD if provided | `low` LOD if provided | Full model | Full model | Full model |

Notes:

- "Essential" morph targets are blink, the mouth shapes used for lip-sync, and the expressions the profile
  actually maps. Others are not uploaded to the GPU at that preset.
- Anti-aliasing mechanisms (browser canvas MSAA versus render-target MSAA) and supersampling cost on an HD 520
  are part of S1; the table names the intent.
- Spring-bone "reduced chains" needs authoring tags in the pack (which chains are essential). Without tags,
  Potato lowers update rate only.
- Optional model variants: a pack may list lower-poly files for Potato and Low (for example your own local
  low-poly version of a high-poly model). They are local assets, subject to the same asset rules.

## Render tiers (governed by activity, independent of preset)

| Tier | When | Frame cap source |
|---|---|---|
| ACTIVE | Interaction, speech, locomotion, reactions | Preset ACTIVE cap |
| IDLE | Ambient standing and small movements | Preset IDLE cap |
| RESTING | Sitting still, low motion | Preset RESTING cap |
| SLEEP | She is sleeping on screen (ADR-0028) | Preset SLEEP cap; may redraw only on change |
| SUSPENDED | Hidden, fullscreen app, locked, away | Zero (rendering stopped) |

Entering ACTIVE is immediate; leaving takes one to two seconds of calm. Animation time stays continuous so
skipped frames never slow motion; physics uses clamped fixed substeps.

## Governor rules

1. Measure frame-time p95 over a short window. If it exceeds the limit for the current cap (about 12 ms at
   60 fps, about 28 ms at 30 fps), step down one parameter group: first render scale, then AA, then outlines,
   then spring-bone rate, then frame cap.
2. Restore in the reverse order after sustained headroom, with hysteresis, never above the preset ceiling.
3. Battery saver lowers caps and pauses background consolidation.
4. Diagnostics always show the effective preset, any active overrides and any governor step-downs.

## Validation tie-in

The pack validator has two profiles: **standard** (v0.2 ceilings) and **low-end** (about 25k to 40k triangles,
at most 8 materials, about 64 MB decoded textures, about 64 spring-bone joints, about 16 colliders). The Potato
and Low presets assume a low-end model or a provided variant.
