# Project-Mei

Here is a clean, structured README blueprint for your github/project-mei repository. You can copy-paste this right into your repo's README.md to map out your architecture before you write a single line of code.
# Project Mei (Amano Mei) 🌸🤖
A desktop-dwelling VRoid companion built with **Mate-Engine (Unity/C#)**, powered by a third-party LLM, and driven by a custom **Finite State Machine (FSM)** virtual-pet loop. She has local PC-control capabilities, speech-to-text (STT), text-to-speech (TTS), and a distinctly spacey "airhead-kuudere" personality.
## 🎯 Core Concept
Project Mei isn't just a static assistant; she acts like a virtual pet blended with a local dev companion. Using a background state machine, she tracks time, user activity, and "attention" metrics to dynamically shift her behavior, expressions, and dialogue without needing a constant active prompt from you.
## 🛠️ Tech Stack & Architecture
 * **Frontend / Renderer:** Mate-Engine (Unity 6, C#, ShaderLab, VRM/VRoid models)
 * **Brain / Orchestration:** Third-party LLM API (via OpenRouter / OpenAI API) + C# Backend Scripts
 * **Behavior Engine:** Custom Finite State Machine (FSM) managing mood, energy, and boredom loops
 * **Voice Inputs (STT):** Local Whisper-based microphone listener
 * **Voice Outputs (TTS):** Neural TTS engine mapped to her dialogue strings
 * **OS Interactivity:** C# System.Diagnostics bindings for local shell execution and window monitoring
## 🧩 Behavioral States (FSM Architecture)
Mei's core logic runs on background states that dynamically alter her LLM system prompts and facial blendshapes:
 1. **Idle**: Default state. Tracks mouse movement, tracks gaze, and breathes passively.
 2. **Focus**: Triggered when heavy dev tools (VS Code, Unity, Terminal) are active. She sits quietly and gets annoyed by frequent context-switching.
 3. **Sleepy**: Triggered late at night or after hours of inactivity. Refuses heavy tasks and pesters you to log off.
 4. **Distracted**: Random periodic state where she spaces out, drops airhead remarks, or stares blankly at the screen.
 5. **Smug / Annoyed**: Triggered by compilation errors, repeated errors, or pestering. Roasts your code deadpan.
## 🚀 Development Roadmap
 * [ ] **Phase 1: Foundation**
   * Import VRoid model into Mate-Engine (.me / Unity).
   * Setup basic idle animations and mouse cursor tracking.
 * [ ] **Phase 2: The State Machine**
   * Code the C# FSM framework for core stats (Boredom, Energy, Patience).
   * Map background state transitions to Unity Animator and blendshapes.
 * [ ] **Phase 3: The Brain (API Integration)**
   * Connect C# script to third-party LLM API.
   * Implement dynamic system prompt injection based on current FSM state.
 * [ ] **Phase 4: Voice & System Actions**
   * Integrate STT for microphone input.
   * Hook up TTS for voice synthesis.
   * Grant safe OS-level command execution (opening apps, checking metrics).
## 📁 Repository Structure (Planned)
```text
project-mei/
├── Assets/
│   ├── MateEngine/         # Engine files and SDK extensions
│   ├── Models/             # Amano Mei VRM / textures
│   └── Scripts/
│       ├── MeiBrain.cs     # API communication and JSON parsing
│       ├── MeiFSM.cs       # State machine and internal stats logic
│       └── OSController.cs # System process and tool execution bindings
├── Config/                 # System prompts and API token templates
└── README.md

```
Ready to clone the repo and start working on **Phase 1**?
