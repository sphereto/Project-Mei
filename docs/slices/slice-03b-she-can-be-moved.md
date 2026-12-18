# Slice 3b: She can be moved

Status: increment 1 built (everything under Behavior except the "later" items). Verified on Linux: brain unit tests,
renderer tests, headless screenshots of the hidden and peeking poses, and the real app under a virtual display driven
with synthetic mouse input (grab, drop, fall, hide, peek in and out, poke to come out). Not yet run on Windows.

## Goal

You can pick her up and put her where you like. Put her at the side of the screen and she hides there. Move the
mouse near and she peeks out; click her and she comes out.

## Behavior

- **Drag.** Press on her and move more than a few pixels: she is picked up and follows the pointer, dangling.
  A press that does not move is a poke (nothing happens yet, except for a hidden or peeking her; see below).
- **Drop.** Let go in the air and she falls with gravity and lands. Dropping her on the floor area just stands her there.
- **Hide.** Drop her close to the left or right edge of the screen and she goes there, mostly off-screen, turned
  toward the screen. Only a sliver shows. She stays there until you bring her out.
- **Peek.** While she is hidden, moving the mouse near her edge makes her slide out a little and look at the
  pointer. Moving away slides her back. Peeking is the engine's decision (the Stage only reports "pointer near").
- **Come out.** Click the sliver or the peeking part: she walks back onto the floor. Or drag her out: that is just a
  grab.
- The engine is authoritative (ADR-0003). The Stage owns the pointer while she is held (so dragging feels
  immediate) and reports grab, drop, poke and "pointer near" to the engine. The engine answers with directives: held,
  fall, hide, walk.
- Hiding costs her nothing: she is resting while hidden (profile contexts), so she recovers like in a nap.

## Later increments

- She chooses to go hide on her own when she is shy or tired (needs a mood to trigger it; Slice 3d).
- Hidden for a long time: she may peek unprompted or come out by herself. Draft numbers go in `activities.json`.
- Dropping her onto a window title bar is Slice 3c.
- Multi-monitor edges: for now only the left and right edges of the Stage's monitor.

## Built

- `brain`: handled states `held`, `falling`, `hidden` (not scored like activities; their sim contexts live under
  `states` in `activities.json`). `grab`, `drop_at`, `poke`, `pointer_near`, `release_if_held`. Dropped within 70 px of
  the end of the floor (or beyond) she hides there; otherwise she lands and carries on. Hiding rests her. 15 new tests.
- App: `engine_body_event` command (grab, drop, poke, pointerNear). Attach also reports the hiding distances. A new
  Stage releases her if the old one died while holding her.
- Stage: pointer handling on the canvas (the window is interactive while the pointer is on her and while a button is
  down; pointer capture keeps the drag going). A drag starts after 6 px. While held she follows the pointer and her
  legs sway. Falling uses the engine's gravity numbers, so Stage and engine agree on when she lands. Hiding slides
  smoothly; a sliver of 25 px shows when hidden and 90 px when peeking.
- Browser test pages: `?demo=hide`, `peek`, `hideRight`, `peekRight`.

## Try it

1. Press on her and move the mouse: she comes up off the floor and dangles. Let go in mid-air: she falls and lands.
2. Drag her to the left or right edge of the screen and let go. She tucks away with a sliver showing.
3. Move the mouse near that edge (low on the screen, where she would stand): she peeks out. Move away: she slides back.
4. Click the sliver or the peeking part: she walks back in. Or drag her out.

Draft numbers to tune by feel (Stage constants in `stage.ts`): sliver 25 px, peek 90 px, pointer-near distance 230 px
(leaves at 330 px), drag threshold 6 px; gravity in `brain` is 2500 px/s^2.

## Unverified on Windows

- That a press on her reaches the page as pointer events (the window leaves click-through when the cursor is on her
  hit-map, which was seen in Slice 1, but a drag has not been tried there).
- Pointer capture in WebView2 while the window is not focusable.
- Hit-map capsules that are partly off-screen while she hides.

## Known issues

- While hidden she has no way to come out by herself; only the user brings her out.
- The hit-map covers her whole body, so the sliver is clickable but a miss by a few pixels passes the click through.
