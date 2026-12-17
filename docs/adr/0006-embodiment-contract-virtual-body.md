# ADR-0006: Embodiment contract with a virtual body
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: docs/architecture/embodiment-contract.md; v0.3 sections 3.5, 4.4

## Context
The engine must keep her life going without a renderer, and the renderer must stay lively if the brain is slow.

## Decision
The engine sends `BodyDirective`s and receives `BodyEvent`s. The engine is authoritative for macro state (activity, surface, posture class, visibility); the body for micro state (pose, blends, gaze, physics). A `VirtualBody` executes directives with timers when no renderer is attached or when she is away. Reflexes stay in the body.

## Consequences
Clear authority rules; resync from snapshot on attach; a mock renderer for tests.

## Alternatives
The engine blocks on renderer acknowledgements.

## Revisit when
S8 shows visible discontinuities on resync.
