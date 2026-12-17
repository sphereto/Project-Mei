# ADR-0023: Scripting in a sandboxed JavaScript runtime
Status: Proposed
Date: 2026-12-16
Supersedes / Related: v0.3 section 15.4; spike S12

## Context
Advanced users need optional extension points without compromising the engine or creating a plugin ecosystem.

## Decision
Optional character-scoped scripts run in an embedded JavaScript engine (candidate: QuickJS) inside the sim actor, with no ambient authority, a tight time limit per hook, a memory cap, deterministic clock and RNG, and proposals that pass the normal gate. No network, files or processes. Imports show the hooks requested and require consent. No registry or public SDK.

## Consequences
Advanced extension is possible; more to secure and test. Deferred to Slice 10.

## Alternatives
Lua, Rhai, WebAssembly.

## Revisit when
S12 favors another runtime.
