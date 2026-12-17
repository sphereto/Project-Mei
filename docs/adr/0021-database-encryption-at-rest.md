# ADR-0021: Whole-database encryption at rest
Status: Accepted (by default)
Date: 2026-12-16
Supersedes / Related: v0.3 DEC-23; spike S16

## Context
Memory is sensitive. The user wants simple encryption for now.

## Decision
Encrypt the whole SQLite database (SQLCipher or an equivalent such as SQLite3 Multiple Ciphers; chosen by whether it builds cleanly in CI, spike S16, run in Slice 2). A random key is generated at first run and protected with the Windows per-user data-protection facility. Backups are encrypted too. Offer an optional **recovery key** export. Whole-database encryption is chosen over per-field encryption because full-text search needs readable text.

## Consequences
Without the key the data is unrecoverable, so a recovery key matters. This protects stolen files and casual access, not same-user malware.

## Alternatives
Per-field encryption (breaks search); no encryption.

## Revisit when
The build or performance cost is unacceptable, or a user passphrase is wanted.
