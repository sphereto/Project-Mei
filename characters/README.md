# characters/

Character packs: data only. Large or third-party binaries (VRM, FBX, PSD, Blender files) are never committed
(ADR-0031); keep them in `assets-local/`. Your own small `.vrma` animation files may be committed once the
pack format is frozen.

Pack layout (ADR-0022; details in v0.3 section 14):

```
characters/<id>/
  character.json         manifest: schemaVersion, packVersion, engineMin, id, name, capability level
  model.vrm              VRM 1.0 (NOT committed; lives in assets-local/ during development)
  profile/
    personality.json     traits with baseline, stability, maxDrift, sensitivity
    simulation.json      need and emotion definitions, depth defaults (couplings added in Slice 2)
    presence.json        visibility policy, away rules, sleep behavior
    initiative.json      initiative, quiet periods, interruption sensitivity
    phrases/*.json       phrase banks by situation, emotion, trait
    voice.json           TTS and STT defaults
    awareness.json       default awareness level
    memory.json          accessibility and archival parameters
    ai.json              routing defaults (no secrets)
    persona.md           voice and backstory for prompts
    scripts/             optional scripts
  animations/
    *.vrma
    animations.json      ActionDef metadata (v0.2 section 5.11)
  props/ accessories/    optional glTF assets with attach metadata
  audio/                 optional voice lines and SFX
  credits.json  LICENSE.txt  thumbnail.png
```

All profile files below are **drafts**: the schemas are generated from Rust types in Slice 2, so field names
may change. All numbers are starting values to be tuned in spike S13.
