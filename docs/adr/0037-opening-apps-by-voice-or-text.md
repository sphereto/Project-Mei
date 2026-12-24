# ADR-0037: Opening apps from your own words

Status: Accepted
Date: 2026-12-24
Supersedes / Related: ADR-0015, ADR-0016

## Context
The assistant should open apps ("open Chrome") before the permission broker of ADR-0015 exists.

## Decision
Only an app from a closed list can be opened: a Start menu shortcut, or Calculator, Notepad or File Explorer. No
arguments, paths or commands are taken from the sentence. Only the user's own typed or spoken words are read for
this; AI replies never are.

## Consequences
No confirmation is asked and nothing is written to an audit log. A misheard name can open the wrong listed app.
When the broker is built, this becomes an `act.*` capability.

## Alternatives
Ask before every launch (slow for an assistant); wait for the broker.

## Revisit when
The broker is built, or anything other than the user's own words could reach this path.
