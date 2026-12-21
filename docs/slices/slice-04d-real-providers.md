# Slice 4d: Real providers through the egress gateway

Status: built and verified on Linux against a local fake server speaking both API styles, over real HTTP. **Never run
against a real service** (no network access to one from the build machine, and no key). Not run on Windows.

Slice 4c built everything around an AI answer; this connects an actual service. Two API styles are supported
(ADR-0017): Anthropic's Messages API and the widely copied OpenAI-style "chat completions" API, which also covers local
servers such as Ollama or llama.cpp.

## Turning it on (for now: environment variables)

| Variable | Meaning |
|---|---|
| `COMPANION_PROVIDER` | `anthropic`, `openai` (any OpenAI-style server) or a mock mode. Unset: no AI, as before. |
| `COMPANION_API_KEY` | The key. Required for `anthropic`; optional for local servers. |
| `COMPANION_MODEL` | Model name. Required for `openai`; `anthropic` defaults to `claude-haiku-5-5`. |
| `COMPANION_BASE_URL` | Required for `openai` (up to and including `/v1`, e.g. `http://localhost:11434/v1`). |
| `COMPANION_PRICE_IN` / `COMPANION_PRICE_OUT` | Dollars per million tokens, for the budget meter. |
| `COMPANION_BUDGET_USD` | Monthly cap (default 5.00). |

Prices: if you give none, a paid service is counted at a **placeholder of $5 in / $25 out per million tokens**, on
purpose on the high side so the cap stops early rather than late. Set the real prices from your provider's price list.
Servers on this computer count as free. A mistake in the settings is printed at start-up and she carries on with her own
words.

A mistyped or unsupported setting never crashes anything; the footer of the chat window shows what is connected.

## The egress gateway (`egress` crate)

Every network request goes through `Gateway`, which refuses before sending:

- anything that is not `https` (plain `http` is allowed only for `localhost`, `127.0.0.1`, `[::1]`),
- hosts not on the allowlist (exactly the configured provider host: no sub-domains, no `user@host`, no look-alikes,
  no spaces or backslashes),
- requests over 64 KB, more than 20 a minute, and answers over 256 KB (cut off while reading),
- redirects (never followed, so an allowed host cannot bounce a request elsewhere).

Timeouts are 30 seconds. TLS is rustls with the operating system's certificate store. The key travels only in a request
header; `HttpConfig`'s `Debug` output hides it, and it is removed from every error message the provider produces.

## How answers are read

`wire.rs` builds the request body for each style (strictly alternating user/assistant messages starting with the user),
parses the answer (including the token usage the budget counts), and maps HTTP statuses: 429 is a rate limit (honouring
`Retry-After`, capped at an hour), 400/401/403/404/413/422 are refusals (a bad key or model: paused ten minutes), anything
else (including 5xx and the 529 "overloaded") is "unavailable" (paused one minute). In every failure she answers from her
own lines, as in 4c.

## Tests

Unit tests cover the gateway rules, the wire formats on sample bodies, status mapping, key redaction, request shapes
and settings parsing. The real transport is tested against a tiny server on this computer: success, error statuses,
a redirect (not followed), an oversized answer, and nothing listening. An end-to-end run of the real app against a fake
server checked both styles, the headers and paths, history being sent, `*actions*` being stripped, and a 429 making her
fall back and then wait.

## Licence note

`ureq`'s TLS stack carries Mozilla's root-certificate lists (`webpki-roots`, `webpki-root-certs`) under
CDLA-Permissive-2.0, a permissive data licence. `deny.toml` allows it for those two crates only.

## Not in this increment (done in Slice 4e)

- Entering the key in the program and storing it in Windows Credential Manager (write-only), and a settings screen for
  provider, model and cap. Until then the key is an environment variable, which is fine for trying it and not for
  everyday use.
- Streaming, tool use, vision; the capability descriptor.
- Redaction of what the user types before it leaves (ADR-0017 mentions it); nothing the user did not type is sent, but
  typed text is sent as is.

## Not verified

Anything against a real service: real certificates and TLS through your network or a proxy, the exact model name and
prices, real answer shapes beyond the documented fields, Windows certificate-store behaviour.
