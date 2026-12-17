# Glossary

| Term | Meaning |
|---|---|
| **Engine** | The Rust brain: simulation, activities, memory, perception, AI, voice, permissions. Authoritative state. |
| **Stage** | The transparent overlay window that shows and performs the character (the body). |
| **Companion** | The separate floating UI window: chat, editor, memory browser, permissions, diagnostics. |
| **Body** | The renderer side of the embodiment contract: Stage webview. |
| **Embodiment gateway** | The engine component that exchanges directives and events with renderer sessions. |
| **Directive** | An engine-to-body request (go somewhere, perform a slot, speak). |
| **Virtual body** | Engine-side executor that runs directives with timers when no renderer is attached. |
| **Reflex** | Body-local behavior that must be fast: blink, gaze, pat reaction, drag physics. |
| **Slot** | A semantic animation role (for example `locomotion.walk`) that a pack maps to clips by tags. |
| **Activity** | A declarative definition of something she can do, with conditions, effects and steps. |
| **Band** | Priority class: ambient, social, reaction, physical, system. |
| **Need / Emotion / Psyche** | The three simulation levels. |
| **Depth** | 0 to 1 influence scale per simulation level; mode `off`, `passive` or `active`. |
| **Lazy analytic time** | Advancing state over elapsed time in closed-form segments with scheduled thresholds. |
| **Accessibility (memory)** | How easily a memory is retrieved; falls with time, rises with use and salience. |
| **Archive** | A memory status: kept in full, out of hot indexes, recallable on demand. |
| **Triage** | The perception step that ignores, notes, reacts to, investigates or escalates an observation. |
| **Awareness level** | Perception preset: Off, Presence, Aware (default), Attentive, Investigative. |
| **Broker** | The permission component every sensing or action request passes through; fails closed. |
| **Taint** | A tag on content from the screen, titles, clipboard or files, which forces confirmation for risky actions. |
| **Response ladder** | Silence, phrase bank, template, short AI line, full conversation. |
| **Phrase bank** | Authored lines tagged by situation, emotion and trait. |
| **Hit-map** | Shapes the renderer publishes so native code can toggle click-through. |
| **Tier (render)** | ACTIVE, IDLE, RESTING, SLEEP, SUSPENDED frame-rate classes. |
| **Preset (graphics)** | Potato, Low, Medium, High, Max quality ceilings. |
| **Pack** | A character folder: model, profile data, animations, optional props and audio. |
| **VRM / VRMA** | The avatar and animation formats used. |
| **Slice** | A thin vertical increment of delivery with a charter and a done-report. |
| **Spike** | A time-boxed experiment that answers a risky question and produces a decision. |
| **ADR** | Architecture decision record. |
