# ADR-0008: Single monitor in v1
Status: Accepted
Date: 2026-12-16
Supersedes / Related: Preserves v0.2 D-04

## Context
Confirmed: single monitor for now.

## Decision
One Stage on one chosen monitor (default: primary). No straddling or hopping. The monitor can be changed in settings.

## Consequences
DPI conversion happens at one boundary. Multi-monitor is deferred.

## Alternatives
Per-monitor stage windows.

## Revisit when
You start using multiple monitors regularly.
