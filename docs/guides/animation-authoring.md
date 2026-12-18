# Animation authoring guide (draft)

Decision: ADR-0027. Updated after spike S17 (Blender to VRMA to three-vrm pipeline).

## How we work

Animations arrive in **drops**, one per slice. For each drop the assistant prepares a clip brief (purpose,
length, key poses with timing, loop or transition notes, what to avoid) and drafts the matching
`animations.json` entries. You author the clips in Blender with the VRM add-on, export VRMA, and share files,
validator reports or contact sheets of key poses. The assistant checks structure and numbers; you judge feel.
The editor's availability report shows which activities are blocked by missing slots; let it drive what you
animate next.

## Authoring rules

- VRM Animation 1.0, humanoid bones only, rotations only, hips height kept, horizontal root motion removed,
  baked at 30 fps.
- Loop clips must close (first and last pose match). Transitions start and end in declared poses. Additive
  clips declare a reference pose.
- Rest pose is the T-pose of the VRM. No scale or custom-bone tracks.
- A clip declared for the arm mask must not move the legs. Honest masks make layering work.
- Naming: `slot.variant`, for example `idle.stand.a`. Names are for you; the engine uses slots and tags.

## Style guide for the default character (profile guidance, not engine behavior)

Slow ease-in and ease-out, low amplitude, hands folded or resting at the apron, small head tilts, minimal
weight shift, slightly delayed reactions for the airheaded quality, no snappy cartoon motion.

## First-pass inventory

| Drop | Slot | Count | Type | Length | Notes |
|---|---|---|---|---|---|
| Slice 1 | `idle.stand` | 1 | Loop | 6 to 10 s | Calm base pose; blink, breath and gaze are procedural so keep the body subtle |
| Slice 3a | `idle.stand` variants | +2 | Loop | 6 to 10 s | Different weight shift and hand positions |
| Slice 3a | `locomotion.walk` | 1 | Loop, in place | 1 to 2 s cycle | Slow, upright, short stride; no root motion |
| Slice 3a | `idle.look_around` | 1 to 2 | One-shot | 3 to 5 s | Gaze and head lead the body |
| Slice 3d | `posture.sit_down`, `posture.sit_idle`, `posture.stand_up` | 1 each | Transition, loop, transition | 1.5 to 2.5 s, 6 to 10 s | Sitting on a surface edge |
| Slice 3d | `sleep.seated`, `sleep.wake` | 1 each | Loop, transition | 8 to 12 s | Seated or leaning sleep with a slow head droop (she sleeps visibly on screen) |
| Slice 3d | `reaction.pat`, `reaction.poke`, `reaction.shy` | 1 each | One-shot | 0.6 to 3 s | Pat may be additive; shy is hands to cheeks |
| Slice 3b | `held.dangle`, `fall.loop`, `fall.land` | 1 each | Loop, loop, one-shot | 1 to 4 s | Physical band; short and clear |
| Slice 3d | `rest.stretch`, `fidget.apron`, `zone_out` | 1 each | One-shot | 3 to 8 s | Optional; zone out is a vacant stare |
| Slice 4 | `gesture.talk` | 3 | One-shot, low amplitude | 2 to 4 s | Hands near the apron |
| Slice 4 | `gesture.nod`, `gesture.shake_head`, `gesture.think` | 1 each | One-shot | 1 to 3 s | Think holds a hand near the chin |
| Slice 4 | `greet.curtsy`, `gesture.soft_laugh`, `react.surprise` | 1 each | One-shot | 1 to 3 s | Character-flavored |
| Slice 3b and 3c | `sit.edge`, `peek.edge`, `observe.screen` | 1 each | Loop, hold, hold | 2 to 8 s | Legs dangling, leaning out from an edge |
| Slice 8 | `listen.attentive` | 1 | Loop | 4 to 8 s | Small head tilt |

Expressions (VRM 1.0): required presets `happy`, `angry`, `sad`, `relaxed`, `surprised`, `aa`, `ih`, `ou`,
`ee`, `oh`, `blink`; recommended custom `blush`, `sleepy`, `soft_smile`, `vacant`. Override flags must be set
consistently so emotions, blinks and lip-sync do not fight.

## S17 findings

(To be filled in after the pipeline check: add-on version, Blender version, export settings, orientation and
left/right issues, scale and hips offsets, 0.x to 1.0 conversion notes.)
