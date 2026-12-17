# Specifications

The full planning specifications were written as one long document during design:

- **v0.2** — first full architecture (Windows-first, TypeScript simulation in the Stage). Largely superseded.
- **v0.3** — current architecture (Rust engine authoritative, TypeScript body). Plus later addenda M, N, O, P.

To keep them in the repository: export the planning document as Markdown and commit it here as
`desktop-companion-spec-v0.2-v0.3.md`. Do not edit it afterwards; it is a historical snapshot. The
architecture documents in `docs/architecture/` are the maintained, condensed versions, and ADRs record every
decision and its status.

Section references such as "v0.2 §5.4" or "v0.3 §6.3" in ADRs and docs point into that snapshot.
