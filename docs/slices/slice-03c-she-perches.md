# Slice 3c: She perches

Status: increment 1 built: drop her on a window's top edge and she sits there, rides it when it moves, and falls
when it closes, minimizes or gets covered. Verified on Linux with pretend windows (unit tests for the geometry and the
brain; the real app driven with synthetic mouse input and a window list that a test edits while it runs). The Windows
window list itself is type-checked against the real API declarations but has never run.

## Goal

She sits on the title bar of an open window, legs dangling, and stays with it when you move it. Dropping her
near a title bar while dragging puts her there.

## Plan

- `platform-win` lists top-level windows: position and size of each (extended frame bounds so shadows are not
  counted), z-order, and whether it is visible, minimized, cloaked or full-screen. **Rectangles only.** No titles,
  process names or contents are read, so this needs no more permission than the Stage itself. This matches the
  "Aware" level thinking in the perception ADRs, and anything that does read window titles stays in Slice 6.
- A pure `surfaces` module (in `overlay-core` or a new crate) turns the window list into *perches*: the visible
  segments of each window's top edge (parts covered by windows in front are cut out), plus the taskbar and the
  screen floor. Pure, tested with fake window lists.
- The brain learns about perches through the floor report (`engine_attach` grows a list of surfaces, refreshed by
  the Stage a few times a second only while something changed). A perch is a floor with a height.
- Activities: `wander` can pick a destination on the current surface; a new `perch` choice: walk to a title bar
  from the floor? She cannot climb; she gets onto a window by being dropped there, or when a window moves up under
  her. Decide in the slice: probably she can "hop" up short heights with an animation.
- Riding: when the window moves, the engine moves her with it (the Stage reports surfaces; she keeps her offset).
  If the window closes, minimizes, or moves out from under her, she falls to the next surface below.
- Sitting pose (`sit.edge`), swinging legs, glancing at the user, and she may fall asleep up there (Slice 3d).
- Risks to design around: windows that change constantly (animated), full-screen apps (she hides, as now),
  per-monitor DPI, virtual desktops (see `architecture/windowing-and-overlay.md`, window enumeration row).

## Verification

Window enumeration cannot be tested on Linux. The pure surface computation is tested with fake windows; the Win32
side gets a first-run checklist like Slice 1's.

## Built (increment 1)

- `brain::surfaces` (pure): window rectangles in Stage pixels, front-most first, become perches: the uncovered
  stretches of each title-bar window's top edge, as a height above the floor line. Windows that are too narrow, too
  high (her head would not fit), barely above the floor, or have no title bar are not perches, but every window still
  hides what is behind it. 10 tests.
- `brain`: new states `perched` (sim contexts under `states.perched` in `activities.json`). `drop_at` falls to the
  highest edge below her that has room, otherwise to the floor (`Fall` now carries `toY`). `set_surfaces` is called
  whenever the windows change: if she is sitting on a window she rides it (no event, the Stage follows), and if it is
  gone or covered where she sits she falls to whatever is below. 10 tests.
- `platform-win::top_level_windows()` (Windows only): visible, non-minimized, non-cloaked windows in z-order, using the
  true frame bounds; leaves out the desktop shell, click-through overlays and our own windows. Only rectangles and a
  title-bar flag leave the function. On Linux it returns nothing unless `COMPANION_FAKE_WINDOWS` is set (see below).
- App: `perception.rs` watches the windows while a Stage exists: 20 times a second while she is held, falling or
  sitting on a window; twice a second otherwise. It converts to Stage pixels, tells the engine and the Stage only when
  something changed. When the Stage closes she has nothing to sit on and falls (she is hidden anyway).
- Stage: sitting pose for the placeholder (legs hang and kick) and for VRM models (thighs forward, shins down, kicking),
  eased in and out. The root is lowered by the model's seat height so the pelvis rests on the edge. `?debug=1` draws the
  usable stretches of window edges in orange.

## Try it

- Drag her up above a window and let go over its title bar: she falls onto the edge and sits, legs dangling.
- Drag the window around: she goes with it. Close or minimize it: she falls to the floor (or to the next window below).
- Put another window over the spot where she sits: she falls.
- `?debug=1` (or `COMPANION_DEBUG=1`) shows orange lines where she can sit.
- Dev/testing on Linux: `COMPANION_FAKE_WINDOWS="300,400,1000,800;0,300,500,900"` (left,top,right,bottom in screen pixels,
  front-most first; a trailing `!` means no title bar), or `COMPANION_FAKE_WINDOWS=@/path/to/file` to change the list
  while the app runs.
- Browser tab: `?demo=perch` shows her sitting on a made-up window.

## Findings

- A window's reported size can be stale right after it was resized; the Stage's size is taken from its monitor instead.
- Dropping her exactly on an edge (no fall) sits her immediately.

## Unverified on Windows

- The window list: enumeration order (front to back), DWM frame bounds, cloaked detection, and which windows count
  as overlays. Wrong guesses show up as perches that should not exist or windows that hide perches they should not.
- Per-monitor DPI: window rectangles are physical pixels; the Stage divides by the display scale.
- Multiple monitors: only the monitor the Stage is on is covered; windows on other monitors are simply outside it.
- Frame bounds on maximized windows (drop shadows, the invisible borders).
- Windows with custom title bars (some apps draw their own): `WS_CAPTION` may be missing, so no perch. That errs on
  the side of fewer perches, not more.

## Not done

- She never climbs or jumps onto a window by herself; she gets there by being dropped. (Idea: a short jump animation
  from the floor to a nearby low edge, once real animation clips exist, Slice 4.)
- She sits indefinitely. She does not get restless, fall asleep or glance at the window's content.
- Perches on the taskbar, and walking along a title bar.
