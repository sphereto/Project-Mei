# ADR-0029: This laptop is the performance floor
Status: Accepted (hardware); Accepted (by default) (budgets and defaults)
Date: 2026-12-16
Supersedes / Related: v0.3 section 19; planning addendum M

## Context
Reference machine: HP EliteBook 850 G3, Intel Core i7-6500U (2 cores, 4 threads, 15 W), 8 GB RAM shared with Intel HD Graphics 520, 516 GB SSD, 1080p display, Windows 10. No discrete GPU. It is also the development machine.

## Decision
Design for this machine as the floor. Budgets are expressed as increments over a measured baseline (an empty transparent WebView2 overlay with a trivial scene), on AC and on battery. The renderer has a quality ladder and graphics presets (ADR-0033) from Slice 1. The Companion webview is destroyed after being hidden for a few minutes by default. Local models (STT, TTS, wake word) are optional and chosen by capability probe. The pack validator gets a **low-end profile** (about 25k to 40k triangles, at most 8 materials, about 64 MB decoded textures, about 64 spring-bone joints, about 16 colliders). Proposed whole-app memory ceiling about 800 MB without local speech models.

## Consequences
Less visual headroom, more confidence the product runs on other machines. Local voices and richer rendering are optional.

## Alternatives
Target a faster machine.

## Revisit when
A second reference machine is added, or Slice 1 shows the floor is unachievable.
