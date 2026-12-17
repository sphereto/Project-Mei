# ADR-0015: Permission broker with perceive, act and egress families
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: v0.3 section 13; docs/security/permissions-policy.md

## Context
Observing must never imply permission to modify; the renderer and AI output are untrusted.

## Decision
All sensing beyond her own windows and all tools pass one fail-closed broker with three capability families: `perceive.*`, `act.*`, `egress.*`. Each capability has a mode, scope, optional budget and expiry. Confirmation prompts are rendered by trusted UI from structured parameters, never in the Stage and never authored by the AI. Content tagged `perceived` in the causing context triggers confirmation for text-parameterized actions. Permissions, budgets, keys and configuration change only through the UI. Every decision is written to a hash-chained audit log. A panic hotkey revokes standing action grants and mutes the microphone.

## Consequences
Some friction by design. Needs a policy test matrix in CI. Re-confirm before Slice 9 implementation.

## Alternatives
Per-feature ad hoc checks; trusting standing grants unconditionally.

## Revisit when
The taint rule causes confirmation fatigue that users bypass.
