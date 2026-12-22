# Product vision

> **Changed 2026-12-22 (ADR-0036):** she is now a desktop mate and assistant, without a life simulation. Read what follows
> about needs, moods, activities and initiative as history. See `../slices/mate-plan.md`.

## Vision

A Windows desktop virtual person. She lives on the user's desktop with an ongoing simulated existence: needs,
moods, habits, memories, and things she chooses to do whether or not anyone is talking to her. **The character
is the product; the AI is one of her faculties.** The engine hosts configurable characters; the default
calm-maid profile is one example of the data it can run.

She is not a chatbot with an avatar, not a desktop pet with scripted loops, not a general computer-use agent,
and not a plugin marketplace.

## Principles

| ID | Principle | Consequence |
|---|---|---|
| P1 | The character is the product; AI is a faculty | The simulation is the substrate; the LLM is consulted, never in charge of her existence |
| P2 | Local life, AI-assisted | Simulation, perception, activities and memory lifecycle run locally; AI is optional and budgeted |
| P3 | The brain outlives the body | Engine state does not depend on any webview being open or responsive |
| P4 | Reflex at the body, deliberation at the brain | Cosmetic reactions that must land within about 100 ms live in the renderer |
| P5 | Data over code | No character, trait, animation or phrase is hardcoded in the engine |
| P6 | Perception is not permission | Observing and acting are separate capability families enforced natively |
| P7 | Forgetting is reduced accessibility, never deletion | Memories archive; only the user deletes |
| P8 | Understandable, tunable, testable | Deterministic simulation, causal traces, headless fast-forward |
| P9 | Internal modularity, no public ecosystem | Stable internal contracts; no loader, registry or marketplace |
| P10 | Cheap by default | Ambient life costs zero API calls; every paid call is attributed and capped |
| P11 | Progressive disclosure of complexity | Presets, then sliders, then structured editors, then optional scripts |
| P12 | Simple interfaces, sophisticated internals | A few message types; no giant agent, no giant loop |

## Non-goals for v1

Public plugin ecosystem; non-VRM or 2D avatars; macOS and Linux; arbitrary computer-use automation;
multi-user or online features; multi-monitor; mobile.

## Confirmed requirements (summary)

- Windows 10 (22H2) and Windows 11. Single monitor for now. Private source code. Personal use now, possible
  public release later.
- Transparent, borderless, always-on-top Stage; only the character is visible; transparent areas pass mouse
  input through; she stays interactive; clicking her never steals focus.
- A separate floating Companion window: dock near her, detach, minimize, hide, remember position; never
  attached to her.
- Autonomous existence: acts without interaction, wanders, sits, rests, sleeps visibly on screen when idle,
  initiates conversation, chooses silence, entertains herself while the user is away.
- Needs, emotion and psychology simulation, interconnected, with needs leading by default; depth per level
  configurable; continuous from elapsed time; deterministic and testable.
- Gradual personality development gated by meaningful experience; no drift from time alone.
- Native activity engine with conditions, prerequisites, effects, durations, priorities, cooldowns,
  interruption and transition rules, animation and environment requirements, affinities, learned preferences.
- Semantic, episodic and working memory; associative recall; forgetting as accessibility plus archival;
  nothing automatically deleted; archived memories searchable and recallable on demand.
- Hybrid perception: local passive signals, on-demand tools, AI-assisted interpretation; no continuous
  screenshot transmission. Default awareness level: Aware.
- Computer actions require authorization: capability-based, confirmation, revocation, feedback, audit.
  Commands run in three tiers (preapproved templates, free-form with confirmation every time, restricted).
- Text (floating 3D subtitles) and voice (TTS with hybrid local or cloud, lip-sync); voice input by
  push-to-talk, wake word and optional continuous listening, with indicators, mute and privacy controls.
  English by default.
- VRM-only characters; packs configurable, validated and versioned; props, accessories and material variants
  allowed; no hardcoded animation names or personality assumptions.
- Renderer graphics presets: Potato, Low, Medium, High, Max (ADR-0033).
- Lightweight: render tiers and graphics presets keep a character that is always on screen cheap (ADR-0035).
- Bring-your-own API key; Anthropic preferred; any LLM API supported; default spend cap $5.
- You author the animations; GitHub is the CI.
