# Permissions policy

Decision: ADR-0015. Three separate families, none implying another.

- `perceive.*` observing the environment.
- `act.*` operations that change something on the computer.
- `egress.*` data leaving the machine (AI providers, cloud TTS or STT).

Each capability has a **mode** (`off`, `ask each time`, `allow within scope`), a **scope** (applications, paths,
URL hosts, command templates), an optional **budget** and **expiry**. Action capabilities default to `off`, and
high-risk operations never offer an unconditional standing allow.

| Capability | Default | Notes |
|---|---|---|
| `perceive.foreground_app`, `window_geometry`, `idle`, `system_state` | Per awareness level (default Aware) | Local, event-driven |
| `perceive.window_titles` | Off | Sensitive |
| `perceive.window_content` | Off | Accessibility-tree text; size-capped |
| `perceive.screenshot` | Off | Per-use or budgeted grant; OS capture indicator remains |
| `perceive.microphone` | Off | Push-to-talk, wake word and continuous are separate switches |
| `act.open_app` | Off | Only applications the user registered |
| `act.open_url` | Off | `https` only |
| `act.run_template` | Off | Preapproved templates (see command-policy.md) |
| `act.run_freeform` | Off | Confirmation every time |
| `egress.llm`, `egress.tts`, `egress.stt` | On after key setup, per provider | Destination-allowlisted |

## Broker rules

- Everything passes one fail-closed check. Every outcome is written to a hash-chained audit log.
- **Provenance and taint:** content in AI context is tagged `user`, `engine` or `perceived` (screen text, titles,
  clipboard, file content). An action proposed while `perceived` content is in the causing context requires
  confirmation when it has free-text parameters, even under a standing grant.
- **Trusted prompts:** confirmation text is rendered by trusted code from structured parameters, in the
  Companion or a native dialog, never in the Stage or her subtitles. The AI's rationale may be shown, labeled.
- **UI-only privileged operations:** no tool and no script can change permissions, budgets, keys or
  configuration.
- **Revocation** takes effect immediately and cancels dependent in-flight work. The **panic hotkey** revokes
  standing action grants, mutes the microphone and stops running tools.

## Microphone, camera, screen

Off by default. First use shows a consent dialog (what is captured, where processed, what leaves the machine).
One-click revoke from the Companion, tray and a global hotkey. A persistent indicator on the Stage, the
Companion header and the tray while active. Every activation is logged. Mute closes the capture stream at the
device level. Local STT by default. Screenshots use the Windows Graphics Capture API (the OS indicator stays
visible), are downscaled and redacted by an app denylist, sent once and discarded.

## Wellbeing guardrail

Simulated needs such as social desire must not pressure the user. By default she does not guilt-trip, escalate
or punish absence, and need-driven initiative has hard rate limits.
