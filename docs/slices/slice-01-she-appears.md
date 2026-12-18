# Slice 1: She appears

**Goal:** a character stands on your desktop. Trimmed by ADR-0035: no spike matrix, no measurement gates.

**Demo:** run `pnpm stage:dev`. She stands at the bottom right, blinks, breathes and looks at your cursor. Clicks
pass through everywhere except on her. A full-screen video or game hides her. The tray icon quits.

## Built

| Piece | Where | Verified on Linux |
|---|---|---|
| Hit-map shapes, click-through state machine (150 ms leave grace, stays engaged while a button is held), adaptive cursor sampling, hide-under-full-screen decision | `crates/overlay-core` | 17 unit tests |
| Win32 adapters: full-screen detection, global cursor, mouse buttons (the only `unsafe` in the repo) | `crates/platform-win` | Type-checked against `windows-sys`; **runs only on Windows** |
| Tauri shell: transparent, frameless, always-on-top, no taskbar button, never takes focus; cursor thread; tray Quit; dev-model loader; env options | `apps/stage/src-tauri` | Compiled and run under a virtual display; first frame, hit-map streaming and click-through on/off confirmed in its log |
| Renderer: three.js scene, placeholder figure, VRM loader (0.x and 1.0), gaze with critically damped smoothing, blink (random, occasional double), breathing, three graphics presets, five render tiers, hit-map from body capsules, debug overlay | `packages/stage` | 29 unit tests; screenshots in headless Chromium; loader tested with a synthetic VRM file |

## How it fits together

- The window is monitor-sized and starts **click-through**. A background thread reads the global cursor and asks
  `overlay-core` whether it is over her (the renderer publishes capsule shapes in screen pixels, about 30 times a
  second when she moves). Over her: the window accepts input. Off her for 150 ms: it passes input through again.
- The renderer cannot receive mouse events while click-through, so the native side streams the cursor position
  to it (about 60 Hz, only when it moves). That is what she looks at.
- She renders at the rate her tier allows (ACTIVE when the pointer is within 450 px, down to SLEEP after five
  quiet minutes). A hidden or full-screen-covered window stops drawing.
- Two things that are easy to get wrong and are handled: the window is created hidden, and browsers do not run
  animation frames for hidden pages, so the **first frame is drawn from a timer** and the window is shown after
  it; and the window is **one pixel shorter than the monitor** so Windows does not treat it as a full-screen app.

## First run on Windows (about 10 minutes)

Install the toolchain from `docs/guides/local-dev.md`, then:

1. `pnpm install` then `COMPANION_LOG=1 COMPANION_DEBUG=1 pnpm stage:dev` (PowerShell: `$env:COMPANION_LOG=1; $env:COMPANION_DEBUG=1; pnpm stage:dev`).
2. She should appear bottom right with a green outline. If nothing appears, read the terminal: renderer errors
   print there.
3. Click the desktop and other windows right next to her: they must respond. Click her: the terminal prints
   `click-through OFF`, and `ON` after you leave.
4. Play a full-screen video (F11 in a browser): she disappears; leave full screen: she returns.
5. Drag another window over her feet: note whether she stays on top (re-asserted once a second).
6. Right-click the tray icon, Quit.

Things I could not check without Windows, in order of likelihood to need a fix:

- Transparency itself (WebView2 composites it; Linux had no compositor).
- Whether the `windows-sys` calls and the Tauri calls behave as intended (they compile; behaviour is unverified).
- Whether `SHQueryUserNotificationState` ever reports **our own** window as full screen.
- Whether the cursor loop is smooth enough on a slow machine.
- Whether Windows 10 draws a thin border or shadow on the window (`shadow(false)` is set).

If the overlay misbehaves, the fallbacks in ADR-0007 apply (smaller window that follows her, or a native renderer).

## Deferred to later slices

Dragging her and hiding at the screen edge (3b), sitting on window title bars (3c), pat and poke reactions (3d), sitting on the taskbar, multi-monitor, the Companion
window, the engine driving what she does (3a), a real model (`assets-local/model.vrm` loads automatically).

## Known issues

- The 1.6 m height normalization uses the model's bounding box; models with props or very long hair may end up
  smaller than intended. Scale in `packages/stage/src/vrm.ts` if so.
- Gaze uses head and neck rotation plus the model's look-at; models without eye bones or look-at data will only
  turn their heads.
- The placeholder figure's hair overlaps the eyes a little. It is a stand-in.
