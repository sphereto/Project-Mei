# Windowing and overlay

Authoritative decisions: ADR-0007 (Stage), ADR-0008 (single monitor), ADR-0009 (Companion). Condensed from
v0.2 §3 and §4 and v0.3 §12. These are hypotheses until the Slice 1 spikes (S1, S2, S4) pass on the reference
laptop.

## Stage window (character overlay)

Requirements: no visible frame, background, shadow, title bar, taskbar button or Alt-Tab entry; fully
transparent except her pixels; transparent areas pass mouse input through; always on top; clicking her never
steals focus; no opaque flash on creation, resize, display change or resume.

Properties: transparent WebView2 background (alpha 0 from first paint), hidden until the first rendered frame,
borderless, no DWM shadow, tool-window and skip-taskbar styles, topmost, per-monitor DPI aware, non-activating
(`WS_EX_NOACTIVATE`), layered style toggled for click-through. Optional exclusion from screen capture.

Topology: **A** a monitor-sized window on the chosen monitor (default). **C** adaptive (shrinks while she is
stationary) is the expected fallback if A misses the budget on the HD 520. **B** a small follow window is
rejected for locomotion because of jitter. Plan B is a native renderer replacing only the Stage.

## Input: cursor, hit-map and click-through

The host samples the global cursor (adaptive rate; about 120 Hz near her, about 15 Hz far, about 2 Hz hidden;
no low-level mouse hook). The renderer publishes a **hit-map** (capsules, circles, convex polygons with region
ids) projected from bone positions with padding. The host state machine decides whether the window receives the
mouse:

```
PASSTHROUGH --cursor inside a shape--> INTERACTIVE
INTERACTIVE --outside > 150 ms and no button down--> PASSTHROUGH
INTERACTIVE --button pressed on her--> ENGAGED (stays interactive until release)
```

While pass-through, gaze comes from the cursor stream, not DOM events. No synchronous GPU readback is used. An
asynchronous low-resolution mask tier is added only if capsule proxies feel wrong at hair or skirt edges.
`WM_NCHITTEST` with `HTTRANSPARENT` is evaluated in S2 as an alternative mechanism.

## Windows hazards

| Hazard | Mitigation |
|---|---|
| Taskbar or Start raises above our topmost window | Foreground and z-order event hooks re-assert topmost, rate-limited |
| Fullscreen apps, games, presentations | `SHQueryUserNotificationState` plus foreground-rect comparison; hide by default |
| Virtual desktops | Detect switches; re-home our own windows with the virtual desktop manager interface |
| Taskbar geometry and auto-hide | Shell app-bar API; taskbar is a surface, or the screen edge when auto-hidden |
| Lock, sleep, display or DPI change | Pause, rebuild render targets while hidden, restore |
| Window enumeration quality | Event hooks, filter cloaked windows, use extended frame bounds, compute visible edge segments |

## Companion window

Separate, frameless, activating window; chat, character editor, memory and archive browser, permission and
audit center, diagnostics. Docking is a placement relationship, never attachment: `snap-on-summon` (default)
places it beside her once; `soft-follow` is opt-in and conservative; any user drag detaches. Position is
remembered per monitor layout with robust restore. Permission confirmation prompts render here or in a native
dialog, never in the Stage. The webview is destroyed after being hidden for a few minutes on the reference
laptop (ADR-0029).

## Subtitles

In-scene 3D text anchored to her head with a spring-follow and a layout solver (ADR-0019); strong outline and
shadow for legibility without reading the desktop; the Stage must cover the subtitle region; a small
transparent subtitle window is the fallback.

## Presence

`Visible`, `Parked`, `Away` (Stage suspended, virtual body keeps living), `User-hidden`. She sleeps visibly,
seated on a surface, when idle (ADR-0028). Single monitor for now (ADR-0008).
