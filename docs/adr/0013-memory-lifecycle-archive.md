# ADR-0013: Memory lifecycle with archive status; no automatic deletion
Status: Accepted (provisional)
Date: 2026-12-16
Supersedes / Related: Replaces v0.2 retention-by-deletion; v0.3 section 9

## Context
Memory must be a lifecycle, not a history table. Forgetting must reduce accessibility without deleting data.

## Decision
Working, transcript, episodic and semantic layers. Accessibility follows a base-level learning model; records whose accessibility falls below threshold become archived: kept in full, removed from hot indexes and automatic retrieval, searchable on demand and recallable by tool. Archival is scheduled analytically (indexed due time). Only explicit user action deletes.

## Consequences
Storage only grows (mitigated by compression and size reporting). Retention settings control archival, not deletion.

## Alternatives
Time-based deletion; a single history table.

## Revisit when
S11 shows retrieval quality or archive cost problems.
