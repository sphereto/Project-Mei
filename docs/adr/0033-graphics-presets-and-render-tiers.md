# ADR-0033: Graphics presets (Potato, Low, Medium, High, Max) and render tiers
Status: Superseded by ADR-0035
Date: 2026-12-16
Supersedes / Related: ADR-0029, ADR-0007; docs/architecture/graphics-presets.md

## Context
The reference laptop is a low-end machine, other machines are faster, and users want control. A visible sleeping character means the Stage keeps rendering for long periods.

## Decision
Add a `renderer.quality` setting: `auto`, `potato`, `low`, `medium`, `high`, `max`. A preset defines a **ceiling** for frame caps per tier, render scale, anti-aliasing, outlines, material features, texture size cap, spring-bone update rate and substeps, morph targets uploaded, contact shadow, subtitle quality, anisotropy and decorative effects; individual parameters can be overridden. `auto` runs a capability probe at first run and on demand. A runtime governor may step down within the preset (render scale, then AA, then outlines, then spring-bone rate, then frame cap) and restore with hysteresis, never above the ceiling. Battery saver can drop one step. Render tiers are ACTIVE, IDLE, RESTING, **SLEEP** (a few frames per second, or redraw only on change, with slow breathing) and SUSPENDED. A pack may list lower-poly model variants for Potato and Low. All values in `graphics-presets.md` are proposed starting points measured in spike S1.

## Consequences
Predictable options for users and a floor that protects the reference laptop. More configuration surface and test cases (each preset needs a visual and performance check).

## Alternatives
A single quality ladder without named presets; fixed quality.

## Revisit when
S1 measurements show the presets are poorly spaced, or too many presets are never used.
