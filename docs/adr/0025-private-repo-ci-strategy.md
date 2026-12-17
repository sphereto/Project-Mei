# ADR-0025: Private repository, CI strategy and security tooling
Status: Accepted (by default)
Date: 2026-12-16
Supersedes / Related: Modifies v0.2 sections 13 and 9.9; docs/guides/local-dev.md

## Context
The repository is private on a GitHub Pro plan (Student Developer Pack). Private repositories have a monthly allowance of hosted-runner usage (documented for Pro as 3,000 minutes), with Windows runners consuming it faster than Linux. CodeQL code scanning is not available for private repositories on Free and Pro plans. GitHub billing rules have been changing; verify against the billing page. The Student benefit must be renewed periodically.

## Decision
Run engine crates' tests, lints and soak on **Linux** runners (the engine is platform-free). Use **Windows** runners only for Win32 platform code, app builds and smoke tests, on main, on demand and on pull requests labeled `windows`. Cache dependencies, cancel superseded runs, keep nightly jobs few, and make every check runnable locally with one command (`scripts/check`). For security without CodeQL: `cargo-deny` (advisories and licenses), `cargo-audit` if desired, a JavaScript audit, secret scanning with an open-source scanner, and Dependabot. Pin third-party actions to commit SHAs. Keep large binary assets out of normal git history and out of Actions artifacts.

## Consequences
Slightly more CI configuration, lower cost, faster feedback. If the Student plan lapses the allowance drops, so usage should stay within Free limits as a margin.

## Alternatives
Windows-only CI; a self-hosted Windows runner (later option).

## Revisit when
The plan changes, the repository becomes public, or usage approaches the limit.
