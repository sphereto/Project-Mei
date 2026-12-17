# ADR-0035: Lean delivery: no hardware gating, no measurement ceremony
Status: Accepted
Date: 2026-12-17
Supersedes / Related: Supersedes ADR-0029 and ADR-0033; relaxes the definition of done in `slices/overview.md`

## Context
The first 34 ADRs were written before any code existed and treated one laptop (HP EliteBook 850 G3, HD 520) as a
hard performance floor, with baselines, AC and battery matrices, per-preset measurements, a borrowed Windows 11
machine and a screen recording for every slice. The result was a large plan and no running software. The owner
asked to remove that weight and build.

## Decision
1. **No performance floor.** Build, run it, and fix what is visibly slow. There are no budgets, baselines,
   p95 targets or measurement runs as exit criteria. Measuring is allowed whenever something feels slow, and
   results may be written down, but nothing is gated on them.
2. **Three graphics presets, not five:** `low`, `medium`, `high`, plus `auto` (the default). A preset sets frame
   caps per render tier, render scale and anti-aliasing. The tiers stay (ACTIVE, IDLE, RESTING, SLEEP,
   SUSPENDED) because a character that stays on screen all day should not render at full rate while asleep.
   Per-parameter overrides, battery rules and the governor step ladder are deferred until needed.
3. **Definition of done per slice:** the demo works on the machine you develop on, CI is green, new logic has
   tests, docs touched by the change are updated. No screen recording, no done-report required (a few lines in
   the slice file are enough), no Windows 10 plus 11 double check before release work begins.
4. **Windows versions:** develop on what you have; check the other version before a public release (Slice 11).
5. **Pack validator:** one profile (the standard one). The low-end profile is dropped.
6. **Companion webview** is created on demand and kept; destroying it after a few minutes is deferred.

## Consequences
Faster to start and finish slices; performance problems are found by use instead of by plan. If the overlay turns
out to be too heavy on a weak machine, the fallbacks named in ADR-0007 still apply and the presets exist.

## Alternatives
Keep the gates but relax the numbers; keep only the baseline procedure.

## Revisit when
A real performance problem appears that presets cannot fix, or a second machine is added.
