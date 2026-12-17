# ADR-0032: Profile files are JSON, schema-validated, UI-edited
Status: Accepted (by default)
Date: 2026-12-16
Supersedes / Related: v0.3 section 15.2

## Context
Profiles, pack metadata and settings need a format with mature schema tooling that a generated UI can edit.

## Decision
Store them as JSON, validated against schemas generated from the Rust types, with human-readable `description` fields. Most users edit through the UI; advanced users may edit files. Sketches in the documentation use plain notation for readability.

## Consequences
Mature tooling and generated forms; no comments in raw JSON, so documentation lives in schema descriptions.

## Alternatives
YAML or TOML (weaker fit for nested step lists and schema generation).

## Revisit when
Hand-editing proves common enough to justify a friendlier format.
