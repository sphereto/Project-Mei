# Architecture overview

## The system in one picture

```
┌──────────────── Native process (Rust, Tauri v2 host) ───────────────────────────┐
│  ENGINE (Tauri-agnostic crates)                                                  │
│   Runtime: supervisor · scheduler · clock · event routing                        │
│   Character Sim (needs · emotions · psyche) ◀──▶ Activity Engine ──▶ Director    │
│   Memory (working · episodic · semantic · archive)    Mind (providers · tools)   │
│   Perception (signals → observations → triage)        Voice (audio · VAD · STT/TTS)
│   Permission Broker · Tool Executor · Audit           Profile · Scripting · Store│
│  PLATFORM (Win32 adapters): windows, cursor, hooks, capture, audio, tray, hotkeys│
│  EMBODIMENT GATEWAY ◀──────── typed IPC ────────▶ renderer sessions             │
└───────────────┬────────────────────────────────────────────┬─────────────────────┘
                │                                            │
        ┌───────▼────────┐                           ┌───────▼────────┐
        │ Stage webview  │                           │ Companion      │
        │ BODY: VRM,     │                           │ webview: chat, │
        │ pose, reflexes,│                           │ editor, memory │
        │ 3D subtitles   │                           │ browser, perms │
        └────────────────┘                           └────────────────┘
```

- **Engine (brain):** authoritative for needs, emotions, psychology, activities, memory, permissions,
  perception, AI calls, voice and audio. Runs headless-capable (ADR-0004).
- **Stage (body):** renders her, performs directives, runs reflexes (blink, gaze, pat detection, drag physics,
  spring bones). Replaceable at any time (ADR-0003, ADR-0006).
- **Companion (UI):** chat, editor, memory browser, permission center, diagnostics. A client of the engine.

## Authority between brain and body

| Item | Authority | Reason |
|---|---|---|
| Needs, emotions, psyche, memory, permissions, current activity and steps | Engine | Persistent, simulation-critical |
| Macro placement (surface, offset, facing), posture class, visibility | Engine | Must continue with no renderer; body reports changes |
| Exact pose, blends, micro-gaze, blink, spring bones, expression mixing, drag/throw/fall physics | Body | Per-frame, cosmetic or physical |
| Subtitle layout | Body | Needs live screen geometry; engine supplies content, timing, policy |
| Hit-map | Body to platform layer | Body knows its silhouette; native code toggles click-through |

When engine and body disagree about macro state, the engine wins, except when the user physically moved her;
user input always wins.

## Execution model

One owner per piece of mutable state, message passing between owners, dedicated OS threads only where the
platform forces them.

| Subsystem | Execution unit |
|---|---|
| Sim, activities, director | One async task (actor) |
| Scheduler | One async task with a timer heap |
| Memory | Async task plus a dedicated SQLite writer thread; reads on a small pool |
| Perception | Win32 message-loop thread plus an async normalizer |
| Mind and providers | Async tasks |
| Voice | Real-time audio callbacks on OS threads; inference on a low-priority worker pool |
| Permissions and tools | Async tasks; tools run as isolated child processes with timeouts |
| Scripting | Inside the sim actor under a strict time and memory budget |
| Embodiment gateway | One async task per renderer session, bounded queues |

Readers see immutable `CharacterView` snapshots through watch channels; nobody locks the simulation.

## IPC between Rust and TypeScript

Tauri commands, events and channels. Rust types are the source of truth; TypeScript types and JSON Schema are
generated (ADR-0005). Message families: commands, events, state slices, streams. Every attach performs a
protocol-version and schema-hash handshake. Renderer messages are untrusted input.

## Lifecycle

Startup: load config and profile, open the encrypted store and migrate, restore the state snapshot, catch up
over elapsed time, start platform adapters and the scheduler, then create windows; the Stage is shown after its
first rendered frame. Shutdown: stop input, flush journal and snapshot, close devices, exit. Sleep, resume,
lock and unlock are treated as absences with catch-up.

## Network and secrets

The engine's egress gateway is the only network path (ADR-0017). Keys live in Windows Credential Manager,
written through a write-only command. Webviews have no network access and no secrets.
