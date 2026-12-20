# Slice 3d: She reacts

Status: increments 1 and 2 built: poke ladder, pat, rest, sleep, landing reactions and hiding by choice. Verified on Linux with unit tests (brain, renderer),
headless screenshots of every pose, and the real app driven with synthetic mouse input. Nothing here has run on Windows.

## Goal

She is not only handled, she answers. Poke her and she notices; keep poking and she gets annoyed and runs off to hide.
Stroke her head and she is pleased. When she is tired she sits down to rest, or falls asleep on the floor, and being
poked then wakes her groggy.

## Built (increment 1)

- **Reactions are data.** `activities.json` has a `reactions` block: a poke ladder (`notice`, `huff`, `annoyed`, `upset`),
  a `pat` reaction, a `wake` reaction, the window in which pokes count as a run (`pokeWindowSeconds`, 8) and the speed
  she runs at (`fleeSpeedPxPerSecond`). Each rung has a `kind` (what the Stage draws), a length, the emotions it
  nudges, and `flee` for the last rung.
- **Brain.** `poke(now)` climbs one rung per poke inside the window, and the window forgets old pokes. The `flee` rung
  runs her to the nearer floor end at the flee speed; arriving, she is in the existing `hidden` state, so peeking and
  poking her out work as before. `pat(now)` gives the pat reaction. Poked or patted while asleep, she answers with the
  `wake` reaction instead. Held or falling: nothing. Sitting on a window: her emotions change but she stays put. The
  poke history is part of the saved snapshot.
- **Rest and sleep.** Two new activities, `rest` (sits on the floor for 1 to 3 minutes, likes a low `restfulness`) and
  `sleep` (30 to 90 minutes, driven by low `energy`). They send a `settle` directive (`sit` or `sleep`). Over a
  simulated day she sleeps about 7 to 8 hours in 6 to 8 naps and rests about 2 hours; walking is still 6% of the time.
  To look at a day: `cargo run -p engine-cli -- life --hours 24`.
- **App.** New body event `pat`. Reaction and settle directives reach the Stage the same way as the others.
- **Stage.**
  - `reactions.ts` (pure): a kind plus elapsed time gives an expression (VRM `happy`, `angry`, `surprised`, `relaxed`,
    `sad`), a head shake, nod or droop, and a hop, with eased in and out.
  - `pat.ts` (pure): a pat is the pointer rubbing over her head with no button down: at least 140 px of path and two
    changes of direction within 1.5 s, at most one pat per 1.5 s. Passing over her head does not count.
  - Sitting on the floor (thighs forward, knees a little bent, root lowered by the seat height) and sleeping (spine and
    head folded forward, eyes shut, no longer following the pointer), both eased in and out. Models that lack an
    expression ignore it.
  - Browser demos: `?demo=rest`, `?demo=sleep`, `?demo=react-notice|huff|annoyed|upset|happy|groggy`.
- A fix found on the way: `serde_json` now uses `float_roundtrip`, because a saved snapshot must restore bit for bit
  (a last-digit difference in her position made a restored brain disagree with the original).

## Built (increment 2)

- **Landing reactions.** After a fall that ends on the floor she can be shaken: `reactions.landing` in
  `activities.json` lists reactions with a `minFallPx`; the one with the biggest threshold the fall reaches is used
  (250 px: `startled`, 700 px: `dizzy`). Landing on a window, or landing close enough to an edge to hide, has no
  reaction. In the real app, dragging her up and letting go gave `startled` after the fall.
- **Hiding by choice.** New activity kind `hideaway`: she walks to the nearer edge, hides for `durationSeconds`
  (2 to 7 minutes), then comes back out on her own. She is more likely to do it when she is neither bored nor
  lonely (negative weights on `boredom` and `social_desire`). It does not happen on a floor too narrow to cross.
  Peeking out when the pointer comes near does not cancel the timer; poking her out does. This also covers "hidden too
  long": a hiding place she chose always ends. A hiding place the user made by dropping her at the edge still waits for
  a poke, as before. Over a simulated day it happens 0 to 4 times.
- Renderer: `startled` (surprise and a hop) and `dizzy` (woozy sway). A renderer test checks every kind in the shipped
  profile is one the Stage can show.

## Built (increment 3)

- **Needs wake the brain.** `wakeOn` in `activities.json` lists need thresholds that cut an ordinary activity short:
  `energy.low:down`, `energy.critical:down`, `energy.restored:up`, `boredom.high:up` (written `need.threshold:direction`;
  unknown names are rejected when the profile loads). When one is crossed in the middle of standing, walking, resting or
  sleeping, she decides again at that exact moment, instead of at the end of the activity. Handled things (held, falling,
  hiding, reacting, sitting on a window) are not interrupted. The brain finds the crossing by running a copy of the
  simulation ahead to the activity's end, so the real one is untouched and there is still no polling.
  A test shows exhausted energy sends her to sleep within two hours in at least 7 of 8 seeds.
- Day totals did not change: 6 to 8 sleeps, about 70 short rests, 0 to 4 hideaways, walking 6%.

## Not in this increment

- Choosing to perch on a window on her own, and reactions to being thrown fast (only the size of the fall counts).
- Sleeping at night: the simulation has no time of day yet, so sleep follows energy only.
- Coming out of a user-made hiding place by herself.
- Real animation clips: the poses and gestures are procedural and are replaced in Slice 4 (the reaction kinds stay).
- Her life is saved across restarts now (see Slice 2, "2d-lite").

## Try it

- Poke her four times in a row, a second apart: notice, huff, annoyed, then she runs to the nearest edge and hides.
- Rub the pointer back and forth over her head: she looks happy.
- `?demo=sleep` in a browser tab (or leave her alone for a few hours) to see her asleep.

## Not verified (needs Windows)

Pat detection and pointer events in the real WebView2, how the reaction poses look on a real model (the checks used the
placeholder figure and a synthetic model), and the sizes of the head gestures on a real VRM.
