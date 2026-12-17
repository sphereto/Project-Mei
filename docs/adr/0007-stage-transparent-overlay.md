# ADR-0007: Stage: transparent overlay, monitor-sized, native hit-map
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: Preserves v0.2 D-03, D-05, D-06; docs/architecture/windowing-and-overlay.md

## Context
Requirement: an invisible window where only the character is visible, click-through elsewhere, never steals focus. The reference laptop is an HD 520 at 1080p.

## Decision
A transparent, borderless, topmost, non-activating WebView2 window covering the chosen monitor. The renderer publishes an analytic hit-map and native code toggles click-through. Frame governor tiers apply. Topology C (adaptive) is the expected fallback if A misses its budget; Plan B (native renderer) remains defined.

## Consequences
Depends on WebView2 behavior only real spikes can confirm. Risk rating raised by the low-end reference hardware.

## Alternatives
Follow-window; native renderer first.

## Revisit when
S1, S2 or S4 fail their criteria.
