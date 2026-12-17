# ADR-0014: Perception is local triage; Aware by default; no continuous screenshots
Status: Accepted
Date: 2026-12-16
Supersedes / Related: v0.3 section 10; docs/architecture/engine-concepts.md

## Context
She should notice her environment without constant AI calls or surveillance-level capture. Default awareness confirmed: Aware.

## Decision
Passive signals feed a salience triage that ignores, notes, reacts locally, investigates with permitted tools, or escalates to AI under budget. Default level **Aware**: foreground app category, window geometry, idle and system state; no window titles; no on-demand tools until granted. Screenshots are per-use or budgeted grants, downscaled, redacted by an app denylist, sent once and discarded. There is no continuous screenshot stream.

## Consequences
Useful behavior without reading titles. Richer awareness is opt-in.

## Alternatives
Continuous screen capture with AI summarization.

## Revisit when
S14 shows on-demand tools are too expensive or unreliable.
