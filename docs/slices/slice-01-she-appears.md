# Slice 1: She appears (design note)

**Size:** L, the highest platform risk. **Goal:** decide whether the overlay architecture (ADR-0007) works on
the reference laptop before anything depends on it. Failure is a legitimate result that triggers the named
fallbacks.

**Demo:** launch the app; a transparent, borderless Stage shows the development VRM; clicking empty space
reaches the app beneath; clicking her registers; eyes and head follow the cursor; she blinks and breathes; she
hides under a fullscreen app; no frame, shadow or flash. Graphics presets (ADR-0033) can be switched.

## Test setup

Minimal Tauri v2 app: one transparent, borderless, shadowless, topmost, skip-taskbar, non-activating window; a
transparent WebView2 background; a transparent three.js canvas. First a spinning cube, then the VRM. A plain
editor or small counting window underneath serves as the click target. The development model is VRM 0.x
(ADR-0034).

## S1: transparency, topology and baseline

- Visual checks on light, dark and busy wallpapers and over a white window; zoomed screenshots; at the real
  display scale.
- Flash checks: creation, first show (hidden until first frame), display change, scale change, lock and
  unlock, sleep and resume.
- Topologies: A (monitor-sized, 1920x1080) with AA off and on; B (follow window) to confirm jitter; C
  (adaptive) if A misses its budget.
- Measure with the baseline procedure: cube first, then the model, at ACTIVE, IDLE, RESTING and SLEEP tiers
  and at each graphics preset, on AC and battery.
- Pass: no visual or flash failures; a measured baseline; a chosen topology and preset spacing whose frame
  time stays within limits (p95 about 12 ms at 60 fps or about 28 ms at 30 fps). If A fails go to C; if both
  fail, trigger the Plan B discussion.
- Also decide the cheapest acceptable SLEEP tier (a few fps versus redraw on change).

## S2: click-through and hit-map

- Compare toggling the click-through style from Rust (Tauri or direct Win32), cursor sampling by adaptive
  polling versus Raw Input wake-ups, and the `WM_NCHITTEST` alternative.
- Harness: timestamp log of cursor entering and leaving shapes and the toggle taking effect; scripted pointer
  movement and clicks into a counting window; foreground window checked before and after clicking her; typing
  into the underlying editor while clicking her to confirm keyboard focus never moves.
- Human-like entry test: 200 trials, click 50 to 150 ms after crossing the boundary. Pass: zero misrouted
  clicks, zero focus changes, toggle latency p95 at most 20 ms, no flicker at edges.
- Stress test: clicks within 20 ms of crossing; record the miss rate (informational).
- Judge whether capsule proxies feel right at hair and skirt edges; adopt the async mask tier only if not.

## S4: z-order, throttling and fullscreen

- Z-order after clicking the taskbar, Start, Action Center, Task View, Alt-Tab, virtual desktop switches;
  pass: back on top within 200 ms of a taskbar click.
- Run 60+ minutes with a fully transparent topmost window, logging animation-frame cadence; compare default
  WebView2 settings with the flags that disable native occlusion detection and background throttling. Pass:
  rendering never pauses unexpectedly.
- Fullscreen detection: browser video, presentation, a borderless game if available; record latency and that
  she hides and returns correctly.
- Power events: lock, unlock, sleep, resume without flash or stall.

## S7 (basic): spring bones

Window move, teleport and drag: no explosions, reset after teleport works; measure CPU cost of the model's
spring bones on this CPU. Long twin-tails are the expected stress case.

## S17: Blender to VRMA to three-vrm pipeline

1. Read the model numbers and meta in three-vrm (triangles, materials, texture memory, humanoid bones,
   expressions, spring joints, license fields).
2. In Blender, import the VRM with the add-on; author a two-pose clip (rest, raise right arm, rest; about 2 s,
   30 fps); export VRMA.
3. Check structure: extension present, humanoid bones only, frame rate, loop closure, no horizontal root motion.
4. Play it on the same VRM with three-vrm-animation; look for left/right swaps, scale errors, hips offset,
   twisted arms.
5. Test VRM 0.x to 1.0 conversion and expression mapping.
6. Write findings into `docs/guides/animation-authoring.md`.

Pass: arm raise matches in direction and timing, loop closes, no root offset, checklist written.

## Outputs

A results file with the baseline and every measurement (`docs/measurements/`), addenda or new ADRs for 0007,
0009, 0027, 0033 as needed, the first animation authoring guide, and the done-report. If an experiment fails,
the report names the fallback and its cost.
