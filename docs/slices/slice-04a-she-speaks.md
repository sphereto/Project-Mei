# Slice 4a: She speaks (offline)

Status: built and verified on Linux (unit tests, headless screenshots, the real app driven with synthetic mouse input).
Not run on Windows.

Slice 4 is large (chat, a provider, a budget, a way for the user to type). This first piece needs none of that: she says
short authored lines, shown as subtitles, and it never touches the network or any AI (ADR-0018, the "phrase bank" rung
of the response ladder). The chat parts come in later increments; the subtitles built here are what they will use.

## What it does

- **Phrase bank** (`speech` block in `activities.json`): `minGapSeconds` and `triggers`. A trigger is
  `react.<kind>` (a reaction starts), `start.<activity id>`, `emerge` (coming out of hiding) or `resume` (the program
  starts again after she has been alone five minutes or more). Each has `lines`, an optional `chance`, and `respectGap`
  (replies to being touched turn it off, so she always answers; chatter keeps the gap, default five minutes).
  Validation rejects unknown triggers, empty or over-long (100 characters) lines and bad chances.
- **Choosing a line**: the brain picks with its own seeded random stream, never the same line twice running per
  trigger, and remembers that across saves. A character with no phrase bank behaves exactly as before.
- **On the wire**: an engine event may carry `say: { text, durationMs }` (about 1.8 s plus 60 ms per character, at most 6 s).
- **Subtitles** (`subtitle.ts`): text drawn in the Stage scene, centered above her head, kept inside the Stage (below
  her head if there is no room above), with a strong outline and shadow, fading in and out, following her smoothly
  when she walks. Pure parts (wrapping, fade, placement) are unit tested.
  It is a canvas texture on a plane, not SDF text meshes as ADR-0019 says; the module is the only place to change when
  that is revisited.
- A day of her life has about 15 to 25 lines. Look with `cargo run -p engine-cli -- life --hours 24`; lines are shown.
- Browser demo: `?demo=say&text=Anything you like`.

## A fix found on the way

The "needs wake her" feature (3d increment 3) could wake her twice for one threshold crossing, one millisecond apart,
because the simulation is a hair short of the line right after the first wake. Crossings within a second of a wake are
now treated as the same one, with a test.

## Not in this increment

- Gestures that go with the words, lip movement, voice (Slices 4 and 7).
- Chat: typing to her, a provider, the budget meter, record-replay (ADR-0017 and ADR-0030).
- Avoiding foreground windows when placing subtitles (ADR-0019's layout solver); only the Stage bounds are used.
- Speech while she sleeps or hides is shown like any other. Subtitles near the Stage edges are clamped, so the text
  may sit over her when she hides at the edge.

## Not verified (needs Windows)

How the text looks on a real desktop and real display scaling (the outline is meant to work on any background),
and its cost on a real GPU.
