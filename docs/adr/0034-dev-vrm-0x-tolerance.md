# ADR-0034: Development-only tolerance for VRM 0.x
Status: Proposed
Date: 2026-12-16
Supersedes / Related: Addendum to ADR-0022; spike S17

## Context
The development test model was made for VirtualCast and is probably VRM 0.x. ADR-0022 requires VRM 1.0 for packs. Converting before Slice 1 would block the overlay spikes.

## Decision
Development builds may load a VRM 0.x file directly (the rendering library supports both) so Slice 1 is not blocked. The pack validator and shipped packs still require VRM 1.0. Conversion (import with the Blender VRM add-on, export as 1.0) is tested in spike S17, including expression-name mapping (0.x presets such as Joy, Sorrow and Fun map to happy, sad and relaxed; surprised needs a shape-key mapping).

## Consequences
Slice 1 proceeds immediately; the 0.x loader path is dev-only and must not leak into packs.

## Alternatives
Convert first; use a different test model.

## Revisit when
The model is converted, or 0.x tolerance starts causing confusion.
