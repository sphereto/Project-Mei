# ADR-0002: Deliver in vertical slices
Status: Accepted
Date: 2026-12-16
Supersedes / Related: docs/slices/overview.md; v0.3 section 22

## Context
About a dozen large subsystems; building each fully before integrating would leave nothing demonstrable for a long time. The developer is new to Rust.

## Decision
Build thin vertical slices. Each ends with something runnable, a done-report, and updated docs and ADRs. Order is risk-first for the platform (the overlay) and learning-first for Rust (pure logic before async and FFI).

## Consequences
Early visible results and early discovery of integration problems. Some interfaces get revisited as later slices stress them.

## Alternatives
Layer-by-layer delivery.

## Revisit when
A slice repeatedly overruns its plan, which suggests it is too large.
