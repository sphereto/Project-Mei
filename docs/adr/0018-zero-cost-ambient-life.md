# ADR-0018: Zero-cost ambient life; response ladder
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: v0.3 sections 11.3, 19

## Context
Low API cost is a requirement; sophistication must not mean constant AI calls.

## Decision
Simulation, activities, perception triage, development and archival never call AI. Speech triggers resolve through a ladder: silence or gesture, authored phrase bank, template, short AI line, full conversation. Each trigger type has a configured ceiling. TTS audio for phrase-bank lines is cached on disk.

## Consequences
Cost is dominated by deliberate conversation. Phrase banks become an authoring task.

## Alternatives
LLM-driven ambient behavior.

## Revisit when
S13 shows the ladder produces repetitive speech or unexpected spend.
