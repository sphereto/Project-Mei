# Slice 4c: Provider layer and budget (offline)

Status: built and verified on Linux (unit tests; the real app driven under a virtual display with the mock provider).
Not run on Windows. **No real AI service is connected yet**: nothing in this increment touches the network.

This builds everything around an AI answer so that a real service can be added later without touching the rest:
the interface, pretend providers for development, the spend cap, what she is told, and what happens when the AI is
missing, broken or too expensive. Her own authored lines (Slice 4b) are always the fallback (ADR-0018).

## The new crate: `provider`

- `Provider` trait: `complete(&Request) -> Result<Reply, ProviderError>` plus a name and prices. Errors are
  `RateLimited{retryAfterS}`, `Unavailable` and `Rejected`; none of them is fatal.
- `MockProvider` (ADR-0030): scripted answers and errors for tests, an echo mode for demos, always-failing modes.
  `Recorder` and `Replay` capture a conversation as JSON lines and play it back, reporting a mismatch instead of
  inventing an answer.
- `Budget` (ADR-0017): $5.00 monthly hard cap, warnings at 50% and 80%, a daily limit of 20% of the cap, rollover by UTC
  month and day, money in millionths of a dollar. Saved to `budget.json` next to her life (same rules: atomic write,
  damaged file moved to `.bad`, dev runs with `COMPANION_SEED` do not save).
- `Backoff`: after a rate limit she waits as long as told; after other failures one minute (ten after a refusal).
- `prompt`: `Persona` (from `characters/default-maid/profile/persona.json`), `build_request` (who she is, what she is
  doing, how she feels, a few rules, the last few lines) and `clean_reply` (one paragraph, no `*actions*`, no quotes,
  cut at a sentence end to fit the limit).
- `ai::Ai`: the decision logic. `begin` returns a request or the reason to skip (busy, paused, budget);
  `finish` does the bookkeeping. No threads, no clocks: both are passed in, so it is fully unit tested.

## How a message flows

1. The chat window sends the text. The engine asks `Ai::begin`.
2. If allowed, the request goes to a worker thread (provider calls block, so never on the engine thread). If not, or if
   there is no provider, she answers from her authored lines straight away, as in 4b.
3. The worker's answer comes back as a command. `Ai::finish` counts the cost, checks warnings, applies back-off on
   errors and cleans the text. The brain then answers with `chat_with`: the AI text replaces the authored line, and
   everything else (what talking does to her, waking her, the talking pose, the subtitle) is the same.
4. A bad, blank or unusable AI answer falls back to her own line. The cost is still counted.

The brain gained `chat_moment()` (what she is doing and which `feelings` apply, worded by data in `activities.json`) so
the prompt reflects her mood. The brain still knows nothing about providers.

## In the chat window

A "..." bubble shows while she thinks (it gives up after 20 s). A footer line shows `AI: mock · $0.0007 of $5.00 this
month`, or that no AI is connected, or why she is back to her own words (daily limit, monthly cap).

## Trying it

Set `COMPANION_PROVIDER` before starting: `mock` (echo), `mock-down`, `mock-limited`, `mock-rejected`.
`COMPANION_BUDGET_USD=0.01` shrinks the monthly cap to watch the limits. Without the variable nothing changes.

## Not in this increment

- A real adapter (Anthropic native, OpenAI-compatible), the egress gateway with its allowlists and size limits, and
  the key in Windows Credential Manager (ADR-0017). That is Slice 4d and needs network access to test.
- Streaming, tool use, vision; the capability descriptor.
- Memory beyond the last few lines of this run (Slice 5). The in-memory history is not saved.
- A settings screen for provider and cap; for now they are environment variables.
- Ambient speech never uses the AI (ADR-0018).

## Not verified (needs Windows)

Everything Windows-specific from 4b still applies. The budget's day boundary is UTC, so "today" may roll over at an odd
local hour.
