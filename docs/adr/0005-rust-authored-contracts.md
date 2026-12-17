# ADR-0005: Contracts authored in Rust, generated for TypeScript
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: Supersedes v0.2 D-02; v0.3 section 4.6

## Context
Two languages share many message and config types; hand-maintained duplicates drift.

## Decision
Rust types (`serde`) are the source of truth. JSON Schema (`schemars`) and TypeScript types are generated. Every IPC attach does a protocol-version and schema-hash handshake.

## Consequences
A CI drift check is required. Editor forms can be generated from schemas.

## Alternatives
Zod-first contracts; hand-written duplicates.

## Revisit when
Codegen proves brittle for the message shapes needed (decide in Slice 3a).
