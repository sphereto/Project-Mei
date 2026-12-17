# ADR-0027: Animation authored by you; semantic slots; validation
Status: Accepted
Date: 2026-12-16
Supersedes / Related: v0.2 section 10.3; docs/guides/animation-authoring.md

## Context
The user authors animations in Blender with the VRM add-on, with the assistant's help.

## Decision
Animations arrive in per-slice **drops** with `animations.json` entries (slot, tags, mask, claims, loop, interruption data). The engine refers only to semantic slots; missing slots make activities unavailable, never crash. The assistant prepares clip briefs and metadata, interprets validator reports, inspects uploaded files for structure, and critiques stills or contact sheets; the user judges feel. Spike S17 checks the Blender to VRMA to three-vrm pipeline in Slice 1.

## Consequences
Slice delivery depends on animation drops; the editor's availability report shows what is missing.

## Alternatives
Purchased or generated animation libraries.

## Revisit when
Animation throughput becomes the bottleneck for a slice.
