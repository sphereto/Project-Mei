# Embodiment contract (engine <-> body)

Condensed from the contract note (section O of the planning document). Authoritative decisions: ADR-0006,
ADR-0005. Geometry is in physical desktop pixels for the chosen monitor, expressed as a surface plus an offset
where possible. The contract grows by addition; unknown directive kinds fail with `unsupported`.

## Design rules

1. The engine sends intent at the level of activities, not frames.
2. The body owns micro behavior and reports outcomes; it never decides what she does next.
3. Everything is asynchronous with timeouts; the engine never waits on the body.
4. Reflexes are not in the contract; the engine only tunes them with slow parameters.
5. A silent body is replaced by the engine's virtual body.

## Session messages

| Message | Direction | Content |
|---|---|---|
| `Attach` | body to engine | Protocol version, schema hash, capabilities (render tier, subtitle support, slots), clock sample |
| `Attached` | engine to body | Session id, accepted version, clock offset estimate, `Snapshot` |
| `Detach` | either | Reason |
| `Heartbeat` | both, about 1 s | Liveness, queue depth |
| `ResyncRequest` | body to engine | Request a new snapshot |

## Directives (engine to body)

Common fields: `id`, `correlation`, `seq`, `issued_at`, `band` (ambient, social, reaction, physical, system),
`anchor` (now, after, at word, at time), `ttl`.

| Kind | Parameters | Completes when |
|---|---|---|
| `GoTo` | Surface and offset, edge, or follow cursor; speed class (stroll, walk, hurry); tolerance | Arrived |
| `Turn` | Body facing: user, cursor, point, away | Oriented |
| `Gaze` | Attention target and duration | Duration ends |
| `Perform` | Semantic slot, intensity, variant hint, end condition | Clip ends or condition met |
| `Posture` | Stand, sit, sleep, wake; surface | Transition finishes |
| `Emote` | Emotion id, intensity, hold time | Released |
| `Speak` | Utterance reference (text, timing, audio timeline, gesture anchors) | Speech ends |
| `UseObject` | Object id, verb | Verb finishes |
| `Presence` | Show, hide, peek, park; edge; style | Transition ends |
| `Cancel` | Directive or correlation; graceful or immediate | Acknowledged |

Slow state slices (at most about once per second and on change): `AffectState`, `BodyTuning` (blink rate,
breathing rate and amplitude, gaze wander, slouch, attention lag multiplier), `Surfaces`, `BodyConfig`
(locomotion speeds, subtitle style, graphics preset).

## Events (body to engine)

`DirectiveStatus` (started, completed, failed with reason, preempted, expired), `Pointer` (region and gesture:
hover, pat stroke, poke, click, double click, right click, drag start/end, drop, throw), `Position` (at most
about 10 Hz while moving), `Landed`, `Visibility`, `SlotUnavailable`, `ObjectEvent`, `RenderHealth`,
`SpeechProgress`.

Failure reasons: `surface_lost`, `blocked`, `slot_missing`, `unsupported`, `timeout`, `preempted`,
`cancelled`, `invalid`.

## Timing

Two clocks (engine and body) with a ping-pong offset estimate at attach and about once per minute. The engine
owns audio; it sends `UtteranceStart` with engine time and a lip-sync stream (amplitude, optional visemes);
the body schedules mouth movement with a small lead. `Position`, `RenderHealth` and lip-sync frames coalesce
(latest wins); `DirectiveStatus`, `Pointer` and `Landed` are never dropped.

## Snapshot (attach and resync)

Macro position, posture class, current activity and step, directives in flight with progress, `AffectState`,
`BodyTuning`, utterance in progress with offset, surfaces, objects, configuration.

## Virtual body

Engine-side executor used when no body is attached, during an away period or after a missed deadline. `GoTo`
duration is distance divided by the speed class; `Perform` and `Posture` durations come from the pack's
animation metadata. It keeps a coarse position and posture and never fakes pointer events. On attach, the
snapshot places her along the path in proportion to elapsed virtual time.

## Reflexes owned by the body

Blink, breathing, gaze toward the cursor, saccades, weight shift, spring bones, pat and poke detection with an
immediate local reaction, and drag, throw and fall physics.
