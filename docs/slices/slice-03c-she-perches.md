# Slice 3c: She perches

Status: planned.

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
