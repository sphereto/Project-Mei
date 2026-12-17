# ADR-0024: Supported Windows versions
Status: Accepted (Windows 10 22H2 and 11); Accepted (by default) (details)
Date: 2026-12-16
Supersedes / Related: v0.2 section 3.5

## Context
Support Windows 10 and 11. The reference laptop runs Windows 10 and cannot officially run Windows 11.

## Decision
Windows 10 22H2 is the minimum and the primary development and test platform (the reference laptop). Windows 11 is supported and verified by borrowing a Windows 11 machine for window-chrome checks (shadow, corners, capture border) at the end of Slice 1 and before release; a VM may refuse to install on this CPU and is optional. Microsoft states that Edge and the WebView2 runtime keep receiving updates on Windows 10 22H2 until at least October 2028; re-check before public release. Windows 10 differences (no rounded-corner or Mica effects, capture-border behavior) degrade gracefully.

## Consequences
Windows 11-only overlay problems might be found late.

## Alternatives
Windows 11 only.

## Revisit when
Microsoft changes the WebView2 support date, or Windows 10 share becomes negligible.
