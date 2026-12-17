# ADR-0009: Companion window; docking is placement
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: Preserves v0.2 D-07

## Context
A separate floating UI window is required: dockable, detachable, minimizable, hideable, position remembered, never attached to her.

## Decision
A separate, frameless, activating window with chat, editor, memory browser, permission center and diagnostics. Docking snaps it beside her once; soft-follow is opt-in and conservative; any user drag detaches. Position is remembered per monitor layout. The webview is destroyed after being hidden for a few minutes by default (ADR-0029).

## Consequences
Independent crash domains; a larger UI surface than v0.2 assumed.

## Alternatives
A window attached to the character; a docked panel inside the Stage.

## Revisit when
Memory measurement or UX testing says otherwise.
