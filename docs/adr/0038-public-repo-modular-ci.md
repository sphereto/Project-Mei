# ADR-0038: Modular CI for a public repository

Status: Accepted
Date: 2026-12-24
Supersedes / Related: ADR-0025

## Context
The repository is public, so the minute limits behind ADR-0025 no longer drive the design. The developer often
cannot test on Windows, so CI must give quick and trustworthy Windows feedback.

## Decision
- `ci.yml` is the only workflow that reacts to pushes. It calls `rust`, `web`, `windows` and `security`, skipping
  the ones whose files did not change. `ci-ok` sums up the result.
- Windows runs on pull requests and `main` whenever code changed. No label is needed.
- Linux still runs the platform-free crates; Windows lints and tests the Win32 code and the app.
- The Rust version is pinned, lockfiles are enforced, and actions are pinned to commits.
- Security: cargo-deny (both lockfiles), pnpm audit, gitleaks, dependency review and CodeQL, also weekly.

## Consequences
The Rust version has to be raised by hand. A new advisory can turn an unchanged branch red.

## Revisit when
The repository becomes private.
