# ADR-0026: Public-release readiness constraints
Status: Proposed
Date: 2026-12-16
Supersedes / Related: v0.3 section 13; ADR-0031

## Context
Personal use now, public release possible later. Retrofitting legal and privacy hygiene is expensive.

## Decision
From day one: track dependency licenses (`cargo-deny`, a JavaScript license check); keep an **asset ledger** (model license metadata, TTS voice and model licenses, fonts, local model licenses) in `docs/measurements/asset-ledger.md`; generate third-party notices; keep secrets and personal data out of the repository; bring-your-own-key only; no telemetry; draft a privacy statement as features land. Defer until Slice 11: code signing, the updater, the repository license decision, and the public-release checklist.

## Consequences
Small ongoing cost; avoids a painful audit later.

## Alternatives
Ignore until release.

## Revisit when
You decide to open-source or distribute.
