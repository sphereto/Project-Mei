# ADR-0022: VRM-only characters; pack structure; props and accessories allowed
Status: Accepted
Date: 2026-12-16
Supersedes / Related: Preserves v0.2 section 10; v0.3 section 14

## Context
Characters are VRM only. Props, accessories and material variants beyond the VRM file are acceptable.

## Decision
Characters are VRM 1.0. A pack carries a manifest, the model, a profile folder (personality, simulation, activities, presence, initiative, phrases, voice, awareness, memory, AI routing, persona), animations with metadata, and optional props, accessories and audio. Props and accessories are static glTF with named attach points; material variants are named configurations of the model's materials. Engine code contains no clip names, trait names or character names; a CI lint enforces it. Pack validation is Rust for files, schema, VRM and VRMA checks (levels L0 to L4), with a TypeScript runtime smoke test (L5) in CI. Dev-time tolerance for VRM 0.x is ADR-0034.

## Consequences
Characters are data. Validation has one implementation.

## Alternatives
Other avatar formats; the TypeScript validator.

## Revisit when
Parsing animation data in Rust proves too costly.
