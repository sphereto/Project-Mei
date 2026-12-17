# ADR-0003: Rust engine is authoritative; TypeScript is the body
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: Supersedes v0.2 D-01, D-13; v0.3 section 3

## Context
The brain must survive Stage or Companion reloads, run when she is hidden, own native perception and audio, and keep keys and tools out of webviews.

## Decision
A Rust engine owns simulation, activities, memory, perception, AI, voice and permissions. The Stage renders and performs, and reflexes stay local to it. The Companion is a client.

## Consequences
A versioned boundary to design and test; two toolchains; a Rust learning curve.

## Alternatives
Simulation in the Stage (v0.2); engine as a separate daemon (deferred); a Rust renderer (Plan B only).

## Revisit when
Spike S8 shows resync or IPC cannot meet its targets.
