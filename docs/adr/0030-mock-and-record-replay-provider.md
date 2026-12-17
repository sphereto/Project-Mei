# ADR-0030: A mock and record-replay provider for development
Status: Accepted (by default)
Date: 2026-12-16
Supersedes / Related: ADR-0017; v0.3 section 20

## Context
Free APIs have small quotas and privacy caveats (free tiers may use prompts to improve products). Tests that call the network are slow, flaky and cost money.

## Decision
The provider interface gets two non-network implementations: a **mock provider** returning scripted replies (including directives, slow streams, errors and rate-limit responses), and a **record-replay provider** that captures one real conversation and replays it deterministically. Almost all tests and demos use these. Real providers are used only in a few labeled integration checks and manual testing, with synthetic conversations only on free tiers.

## Consequences
Development and CI do not depend on any API or quota; failure behavior can be tested on demand.

## Alternatives
Testing against a live free API.

## Revisit when
The mock drifts from real provider behavior.
