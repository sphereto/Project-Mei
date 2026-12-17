# Engine concepts

Condensed from v0.3 §6 to §10. All numbers named here are tunable starting values, not commitments.

## Simulation (ADR-0010)

Three interconnected levels: **needs** (energy, restfulness, comfort, curiosity drive, social desire, boredom),
**emotions** (happiness, interest, excitement, frustration, calmness, embarrassment), **psyche** (traits,
motivations, preferences, habits, tendencies). Variables are profile data, not code.

- **Lazy analytic time:** state advances over elapsed time in segments with constant modifiers, using
  closed-form relaxation: `x(t+d) = x* + (x - x*) * e^(-k d)`. Watched thresholds are scheduled by computing
  the crossing time analytically. Nothing polls. After an absence (sleep, closed app) the same `advance`
  routine runs over the gap.
- **Couplings** are declarative: a source, a target property (baseline offset, rate multiplier, sensitivity),
  a shape (linear, sigmoid, step) and a weight, scaled by the depth of the levels involved.
- **Depth:** each level has a mode (`off`, `passive`, `active`) and a depth from 0 to 1. Default character:
  needs 1.0, emotions and psyche about 0.3.
- **Determinism:** a clock abstraction, seeded random streams saved with snapshots, and an input journal make
  any run reproducible. Every state change carries a cause tag for explanation.

## Personality development (ADR-0011)

Layers by plasticity: core traits (very low), tendencies (low), preferences (moderate), habits (moderate),
state (fast). Experiences produce a significance score; below a threshold they only affect state. Preferences
update from activity outcomes; habits from repetition in a context; **trait nudges** need a formative
experience recurring over distinct days, are bounded by per-trait stability and maximum drift, have cooldowns
and daily caps, and are written to a visible development journal. No change comes from time alone. Authored
baseline (in the pack) and lived state (in the save) are stored separately.

## Activity engine (ADR-0012)

Activities are declarative definitions: conditions, prerequisites, need and emotion effects, duration,
priority band, cooldown, interruption rules per event class, transitions, animation slots (required or
optional), environment requirements, trait and preference affinities, and a small step list (`GoTo`, `Turn`,
`Perform`, `Posture`, `UseObject`, `Speak`, `Emote`, `Wait`, `Presence`) with sequence, parallel, loop and
branch. Selection is event-driven utility scoring with softmax over the top candidates, a minimum dwell time,
variety memory and learned preferences. A missing animation slot makes an activity unavailable, never a crash.
Lifecycle: proposed, preparing, running, suspended or abandoned, completed, with outcomes feeding preferences,
habits and (if significant) experiences and episodic memory.

## Memory (ADR-0013)

Layers: working memory (RAM, bounded), transcript log (append-only), episodic and semantic records, with
**archive** as a status. Accessibility follows base-level learning: more and more recent use raises it, time
lowers it, salience boosts it. Only items actually placed into context are strengthened. Archival is scheduled
analytically (an indexed `archive_due_at`), so there is no full scan. Archived records leave hot indexes and
automatic retrieval, stay stored in full, and can be browsed, searched and recalled on demand (including by an
AI recall tool). Nothing is ever deleted except by explicit user action. Consolidation runs when idle with a
cheap model and a local fallback.

## Perception (ADR-0014)

Pipeline: platform adapters, normalizer, context model, observation generator, salience scoring, triage
(ignore, note, react locally, investigate with a permitted tool, escalate to AI under budget). Passive signals:
foreground app category, window geometry, idle time, fullscreen and do-not-disturb state, battery. Default
awareness level **Aware** (no window titles, no on-demand tools). Screenshots are per-use or budgeted grants,
downscaled, redacted by an app denylist, sent once and discarded. There is no continuous screenshot stream.

## Conversation and cost (ADR-0018)

Response ladder: silence or gesture, authored phrase bank, template, short AI line, full conversation. Each
trigger type has a ceiling. Ambient life (simulation, activities, perception triage, development, archival)
never calls AI. Phrase-bank voice audio is cached on disk.
