# ADR-0019: In-scene 3D subtitles
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: Replaces v0.2 DOM speech bubble; v0.3 section 11.1

## Context
Dialogue should appear as floating text that feels like it belongs to the character, repositionable. English only at first.

## Decision
Subtitles are SDF text meshes in the Stage's Three.js scene, anchored to her head with a spring-follow, placed by a layout solver that considers her facing, Stage bounds and foreground window rectangles. A strong outline and shadow provide legibility without reading the desktop. The Stage must cover the subtitle region. A small transparent subtitle window is the fallback. Latin-script fonts first; other scripts deferred.

## Consequences
Better feel, no DOM hit-test problems; font handling and frame cost need verification.

## Alternatives
DOM bubble (v0.2); a separate subtitle window.

## Revisit when
S9 shows poor legibility or frame cost.
