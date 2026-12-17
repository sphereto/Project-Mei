# ADR-0004: Engine in-process, Tauri-agnostic, headless-capable
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: v0.3 section 4.1-4.2

## Context
A daemon adds installer, lifecycle and permission-dialog complexity; tests must run without a GPU.

## Decision
Engine crates have no dependency on Tauri. Two hosts use them: the app, and an `engine-cli` binary for fast-forward simulation, replay and soak tests.

## Consequences
Cheap deterministic testing and tuning; a daemon remains possible later.

## Alternatives
A separate daemon process now.

## Revisit when
You want her alive with the app fully closed.
