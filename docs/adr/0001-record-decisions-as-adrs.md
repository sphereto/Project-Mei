# ADR-0001: Record decisions as ADRs; docs-as-code
Status: Accepted (by use)
Date: 2026-12-16
Supersedes / Related: docs/README.md

## Context
The project spans many subsystems and will be built over a long period by one person with an assistant. Decisions made in conversation get lost.

## Decision
Every significant decision becomes a numbered ADR in `docs/adr/` using `0000-template.md`. Specs describe the design; ADRs record why it is that way. Accepted ADRs are immutable; a change is a new ADR that supersedes the old one. Spike results are added as dated addenda or follow-up ADRs.

## Consequences
A little overhead per decision in exchange for a searchable history and clean supersession.

## Alternatives
Keeping decisions only in specs (hard to see what changed and why).

## Revisit when
The log becomes a burden rather than a help.
