# Threat model (summary)

**Assets:** API keys, conversations and memory, screen content, microphone streams, file paths, desktop
context.

**Threats considered:** prompt injection through screen text, window titles or dropped files; XSS through LLM
output in a webview; over-privileged IPC commands; other local processes reading our files; supply-chain
compromise (dependencies, CI, updater); character packs and scripts as untrusted input; accidental leakage in
logs and crash dumps; a compromised or buggy renderer; free-tier API providers using prompts for training.

**Out of scope:** malware running as the same Windows user (it can read anything that user can).

| Area | Control |
|---|---|
| Keys | Windows Credential Manager, write-only command; never in JavaScript, env vars or logs |
| Network | Single egress gateway with allowlists, rate and spend limits, redaction; webviews have no network (CSP) |
| Webviews | Local assets only; no remote content; LLM text rendered as text; links open on click via a host command, `https` only |
| IPC | Per-window ACL; every message validated; the renderer cannot trigger tools or change permissions |
| Data at rest | Whole-database encryption (ADR-0021) with an optional recovery key; encrypted backups |
| Actions | Broker, tiers, taint rule, trusted prompts, audit log, panic hotkey (ADR-0015, ADR-0016) |
| Perception | Per-capability permissions; no continuous screenshots; redaction denylist; local processing |
| Packs and scripts | Data only; paths confined; size limits; scripts sandboxed with budgets (ADR-0023) |
| Free APIs | Synthetic conversations only; keep real memory, titles and screenshots away from them |
| Supply chain | `cargo-deny`, dependency audit, secret scanning, Dependabot, pinned actions, signed updates (later) |
