# Project Mei (Amano Mei) 🌸🤖

> A desktop-dwelling VRoid companion with a virtual-pet brain, local PC control, voice I/O, and a spacey "airhead-kuudere" personality.

![Status](https://img.shields.io/badge/status-in%20development-orange)
![Unity](https://img.shields.io/badge/Unity-6-black?logo=unity)
![License](https://img.shields.io/badge/license-TBD-lightgrey)

<!-- Add a screenshot or GIF here: it's the single biggest README upgrade -->

## ✨ Features

- **Always-on desktop companion** rendered with Mate-Engine (Unity 6, VRM/VRoid)
- **Virtual-pet FSM** tracking mood, energy, and boredom, so she acts without being prompted
- **LLM-powered dialogue** via OpenRouter or the OpenAI API, with prompts that change per state
- **Voice in/out** using local Whisper STT and neural TTS
- **Context awareness** of active windows and dev tools (VS Code, Unity, Terminal)
- **Sandboxed PC control** for opening apps and checking system metrics

## 🎯 Core Concept

Mei isn't a static assistant. She's a virtual pet crossed with a local dev companion. A background state machine tracks time, user activity, and attention metrics, shifting her behavior, expressions, and dialogue dynamically.

## 🏗️ Architecture

```text
 Mic ──► Whisper STT ──┐
                       ▼
 Window/Activity ──► FSM ──► Prompt Builder ──► LLM API
 Monitor              │                           │
                      ▼                           ▼
              Animator + Blendshapes        Response Parser
                                                  │
                                       ┌──────────┴──────────┐
                                       ▼                     ▼
                                   TTS Output         Action Executor
                                                     (allowlisted OS cmds)
```

| Layer | Technology |
|---|---|
| Renderer | Mate-Engine (Unity 6, C#, ShaderLab, VRM) |
| Brain | OpenRouter / OpenAI API + C# orchestration scripts |
| Behavior | Custom FSM (mood, energy, boredom, patience) |
| STT | Local Whisper |
| TTS | Neural TTS engine |
| OS hooks | `System.Diagnostics` for process and window monitoring |

## 🧩 Behavioral States

Each state swaps Mei's LLM system prompt and facial blendshapes.

| State | Trigger | Behavior |
|---|---|---|
| **Idle** | Default | Follows cursor with her gaze, breathes passively |
| **Focus** | Dev tools in the foreground | Stays quiet, gets annoyed by frequent context-switching |
| **Sleepy** | Late night or long inactivity | Refuses heavy tasks, nags you to log off |
| **Distracted** | Random, periodic | Spaces out, drops airhead remarks, stares blankly |
| **Smug / Annoyed** | Compile errors, repeated errors, pestering | Roasts your code, deadpan |

## 🔒 Safety & Privacy

Local command execution is powerful, so:

- Commands run from an **allowlist** only (e.g. open app, read CPU/RAM). No arbitrary shell.
- Destructive or sensitive actions require **explicit user confirmation**.
- API keys live in a local config or environment variable and are **never committed**.
- Window titles and activity data are used locally; only what's needed for the prompt is sent to the LLM.

## 🚀 Getting Started

> Not yet runnable. See the roadmap below.

**Prerequisites:** Unity 6, Mate-Engine, a VRoid/VRM model, an OpenRouter or OpenAI API key.

```bash
git clone https://github.com/<you>/project-mei.git
cd project-mei
cp config.example.json config.json   # add your API key
```

Open the project in Unity 6 and load the main scene.

## 🗺️ Roadmap

- [ ] **Phase 1: Foundation**
  - [ ] Import VRoid model into Mate-Engine
  - [ ] Basic idle animations and cursor tracking
- [ ] **Phase 2: State Machine**
  - [ ] C# FSM framework (Boredom, Energy, Patience)
  - [ ] Map transitions to Animator and blendshapes
- [ ] **Phase 3: The Brain**
  - [ ] Connect to LLM API
  - [ ] Inject system prompts based on current FSM state
- [ ] **Phase 4: Voice & System Actions**
  - [ ] STT microphone input
  - [ ] TTS voice synthesis
  - [ ] Allowlisted OS commands (open apps, check metrics)

## 📁 Repository Structure (Planned)

```text
project-mei/
├── Assets/
│   ├── Scripts/
│   │   ├── FSM/          # States, transitions, stat tracking
│   │   ├── Brain/        # LLM client, prompt builder
│   │   ├── Voice/        # STT / TTS integration
│   │   └── System/       # Window monitor, action executor
│   ├── Animations/
│   └── Models/           # VRM files
├── Prompts/              # Per-state system prompts
├── config.example.json
└── README.md
```

## 🙏 Credits

- [Mate-Engine](https://github.com/) for the desktop renderer
- VRoid Studio / pixiv for the model tooling
- Whisper by OpenAI

## 📄 License

TBD
