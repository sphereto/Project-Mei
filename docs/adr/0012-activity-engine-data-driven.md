# ADR-0012: Activity engine: data-driven, event-driven selection
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: v0.3 section 8

## Context
Activities must be extensible without rewriting the engine, with conditions, prerequisites, effects, durations, priorities, cooldowns, interruption and transition rules.

## Decision
Activities are declarative definitions with a small step language and optional script hooks. Selection is utility-based with softmax over top candidates, triggered by events and boundaries, not polled. One primary activity; reflexes live in the body; conversation overlays.

## Consequences
Characters differ by data. Missing animation slots make activities unavailable rather than breaking.

## Alternatives
Behavior trees; scripted state machines.

## Revisit when
The step language needs loops or logic the forms cannot express.
