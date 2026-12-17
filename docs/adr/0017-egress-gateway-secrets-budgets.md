# ADR-0017: Egress gateway, secrets, provider adapters and the  default cap
Status: Accepted (cap, free-API testing); Accepted (by default) (details)
Date: 2026-12-16
Supersedes / Related: v0.3 sections 13.6, 19

## Context
All network access must be controlled and accounted for. Testing starts with a free API; the default spend cap is $5.

## Decision
One native egress gateway is the only network path: https only (localhost for local providers), destination and model allowlists, size and rate limits, redaction, accounting. Keys live in Windows Credential Manager through a write-only command. Providers sit behind one adapter interface with a **capability descriptor** (streaming, tool use, vision, prompt caching, context size, rate limits). Launch adapters: Anthropic native and a generic OpenAI-compatible adapter. **Spend cap:** default $5.00 monthly hard cap, warnings at 50% and 80%, hard stop at 100% degrading her to no-AI mode, plus a soft daily limit of 20% of the monthly cap. Free tiers still count tokens and requests, and the limiter enforces provider rate limits and treats rate-limit errors as normal.

## Consequences
Cost and rate behavior are visible from the first AI slice. Provider-specific features are used only where the descriptor says they exist.

## Alternatives
Per-subsystem network clients; a webview-facing proxy.

## Revisit when
A paid plan is chosen, or the chosen free API lacks streaming or adequate context.
