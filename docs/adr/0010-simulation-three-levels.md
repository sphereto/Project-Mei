# ADR-0010: Simulation: three levels, lazy analytic time, determinism
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: v0.3 section 6; docs/architecture/engine-concepts.md

## Context
Needs, emotions and psychology must form one interconnected, cheap, testable simulation, with needs leading by default.

## Decision
Variables are profile data. State advances lazily over elapsed time in constant-coefficient segments using closed-form relaxation. Watched thresholds are scheduled analytically. Couplings are declarative. Each level has a mode (`off`, `passive`, `active`) and a depth. A clock abstraction, seeded random streams and an input journal make runs reproducible.

## Consequences
Cheap when idle, trivial catch-up after absences, headless fast-forward. The math needs careful tests.

## Alternatives
Fixed-rate tick with decay.

## Revisit when
Soak tests (S13) show implausible behavior that segmenting cannot express.
