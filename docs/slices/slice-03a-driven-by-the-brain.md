# Slice 3a: She is driven by the brain

Status: increment 1 built. Verified on Linux (unit tests, headless renderer, the real app under a virtual display).
Not yet run on Windows.

## Goal

The engine decides what she does. She wanders along the bottom of the screen on her own. Closing the Stage window
does not stop her; opening it again shows her wherever she has got to.

## Built in increment 1

- `crates/brain`: pure, deterministic, 18 tests.
  - `activities.json` in the character pack: two kinds of activity for now, `idle` (stand for a while) and `wander`
    (walk to a random spot). Each lists the sim contexts it puts her in and how her needs make it more or less
    attractive. Need names are validated against `simulation.json`.
  - Selection is utility scoring with a softmax (ADR-0012) using a small seeded generator, so a seed gives the same
    life every time. Repeating the previous activity is penalised.
  - Deadline-driven: `next_deadline_ms()` says when the brain next needs waking; `advance_to(ms)` catches up.
    Stepping in small pieces gives the same decisions as one big step.
  - A virtual body: where she is at any engine time (a walk is a straight line at a fixed speed, so position is
    computed, never streamed). `view()` lets a new Stage join a walk part-way through.
  - Snapshot and restore (serde), including the random generator.
- App (`apps/stage/src-tauri`): `engine.rs` runs the brain on its own thread, sleeping until the next deadline or a
  request. Events go to the Stage as `engine-event`; a Stage calls `engine_attach` with its floor and gets the current
  state. The tray menu has **Hide Stage / Show Stage**: hiding destroys the window, the engine keeps going, and
  showing creates a new window and reattaches. Closing the last window no longer ends the program (only Quit does).
- Stage renderer: `locomotion.ts` turns a directive into a position; the Stage keeps a copy of the engine clock.
  She turns about 57 degrees toward her walking direction and back to face you when she stops. A procedural walk
  cycle for the placeholder and any VRM (thigh swing, knee bend, arm swing against the legs, hip dip). The step phase
  follows distance walked, so feet do not slide. She is invisible and unclickable until the engine says where she is.
- `engine-cli life` prints what she chooses to do, headless. Tuned so she walks about 10% of the time.

## Try it

- `engine-cli life --profile ... --activities ... --hours 2 --seed 1`
- Windows test build (see `docs/guides/local-dev.md`). Watch her wander. Tray icon, **Hide Stage**, wait a minute,
  **Show Stage**: she should be somewhere else.
- Dev environment variables: `COMPANION_SEED=<n>` for a repeatable life, `COMPANION_LOG=1` to see the engine's
  decisions, `COMPANION_TOGGLE_STAGE_SECS=<n>` to hide and show the Stage automatically (smoke tests).
- Browser tab, no engine: `?walk=1` plays a back-and-forth walk for looking at the animation.

## Findings

- A hidden window may not receive its size until it is shown, and it is shown only after the first frame. Waiting for
  the size before drawing the first frame deadlocks. The first frame is now drawn at once and she appears after the
  engine has placed her.
- Adding the same elapsed time in different chunks rounds differently in the last bits of the need values. Decisions
  stay identical; tests compare need values with a tolerance (same reason as the note about exact state hashes).
- Draft numbers: first guesses made her walk 58% of the time. Utility numbers need tuning by watching her.

## Not done yet (later increments of 3a)

- Saving and restoring her life across app restarts (waits for the Slice 2 store). Engine time restarts at 0.
- Threshold crossings (for example energy gets low) do not wake the brain yet; activities are only chosen at the end
  of the previous one.
- Walking on window edges, taskbar detection (the floor is the bottom of the monitor above a fixed margin).
- Sit, rest, sleep (Slice 3b). Real animation clips (Slice 4).

## Unverified on Windows

- That the Hide/Show tray item works (window destroy and recreate with WebView2), including a fresh transparent window.
- That the walk looks right on a real model (leg and arm bone directions follow the VRM normalized rig; checked only on
  a synthetic model).
- Hair physics while she walks (hair trails; should settle after she stops).
