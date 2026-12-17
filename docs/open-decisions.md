# Open decisions

Resolved decisions live in `adr/`. This file lists what is still open. Items marked (default) proceed with the
stated default unless you change them.

| # | Decision | Default | Needed by |
|---|---|---|---|
| 1 | VRM details of the development model | Assume VRM 0.x, local only; the Stage reports what it loaded | Slice 1 |
| 2 | First free or paid LLM API provider | Mock provider until chosen; OpenAI-compatible adapter first | Slice 4 |
| 3 | Scripting runtime (ADR-0023) | JavaScript on QuickJS pending spike S12 | Slice 10 |
| 4 | Public-release readiness (ADR-0026) | Hygiene only; defer licensing, signing, updater | Slice 11 |
| 5 | Wake-word approach | VAD-gated small streaming recognizer; compare in S10 | Slice 8 |
| 6 | Default TTS voice and provider (English) | Capability probe; listening tests in S15 | Slice 7 |
| 7 | Embeddings for memory | Not at first; decide after S11 | Slice 5 |
| 8 | Re-confirmation of command policy and taint rule | Mandatory review at the start of Slice 9 | Slice 9 |
| 10 | Repository license | None (all rights reserved) until a release decision | Slice 11 |
