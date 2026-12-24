# Plan: desktop mate and assistant (ADR-0036)

This replaces the remaining slices (6 to 11) in `overview.md`. The same definition of done applies (ADR-0035).

## M1. A real desktop mate
- The "Discontinued: life simulation" setting, off by default.
- She stays where she is let go and remembers the spot across restarts. Falling to the taskbar or a window is a
  switch, off by default.
- Idle life: breathing, blinking, eyes following the cursor, small weight shifts and glances.
- Settings window: size, always on top, start with Windows.
- Click her to open chat; speech bubbles beside her. Pats and pokes stay.
- Animation clips (VRMA) load by slot, falling back to code-made motion.

Done when: a full day on the desktop, she never moves unless moved, and does not get in the way.

**Built so far:** M1a (the two switches, staying put, remembering the spot; see `m1a-she-stays-put.md`), M1b
(double-click her to chat, speech bubbles; see `m1b-click-and-bubbles.md`), M1c (size, always on top, start with
Windows; see `m1c-her-settings.md`), M1d (idle movement made in code; see `m1d-idle-movement.md`) and M1e (animation
clips by slot; see `m1e-animation-clips.md`).
**Left for M1:** a try on Windows, and the clips themselves.

## M2. Daily assistant
- Timers, alarms, reminders (once and repeating) and a to-do list. All work without AI.
- She waves and says so when something is due; snooze and done. Missed reminders show at the next start.
- With AI connected, plain requests create them ("remind me at 5 to call mom"), shown back before saving.
- Saved encrypted, like her memory.

Done when: a reminder set yesterday reaches you today after a restart.

**Built so far:** everything above except AI-created reminders (plain wordings are understood without AI instead); see
`m2-reminders.md`. **Left:** a try on Windows.

## M3. Voice
- First speaking: Windows or cloud voice (ADR-0020), lip-sync, mute.
- Then push-to-talk. Wake word only after that, with a visible indicator.

**Built so far:** speaking with the Windows voice, lip-sync and mute (`m3a-voice.md`), and push-to-talk
(`m3b-push-to-talk.md`), and a talk key (`m3c-talk-key.md`). **Left:** wake word, and a try on Windows.

## M4. Help on your PC
- Permission prompts and a log first (ADR-0015).
- Open apps and websites; summarize copied text or a file dropped on her, only when you ask.
- Anything that changes something asks first (ADR-0016). Free-form commands are not planned for now.

## Animation clips wanted
Humanoid VRMA, in place (no root motion), one file per name. Any can be missing.

| Stage | Slots |
|---|---|
| M1 first | `idle.stand` (loop), `idle.look_around`, `reaction.pat`, `reaction.poke`, `sit.edge` (loop), `held.dangle` (loop) |
| M1 later | `idle.shift_weight`, `idle.stretch`, `idle.tilt_head`, two more `idle.stand` variants, `fall.land`, `peek.edge`, `reaction.shy`, `gesture.talk`, `greet` |
| M2 | `reaction.alert` (the wave) |
| M3 | `listen.attentive` (loop) |

Details for authoring are in `../guides/animation-authoring.md`.

## Open
- None of the built Windows-only parts has been confirmed on Windows since the early Stage tests. Worth doing before M1
  is called done.

Quick commands (time, date, sums, opening apps) are built; see `m4a-quick-commands.md`.

Weather and web search are built; see `m4b-weather-and-search.md`.

Loose phrasing through a connected AI is built; see `m4c-loose-phrasing.md`.
