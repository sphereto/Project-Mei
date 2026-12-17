# Hardware baseline procedure

Reference machine: HP EliteBook 850 G3, Intel Core i7-6500U (2 cores, 4 threads), 8 GB DDR4, Intel HD
Graphics 520, 516 GB SSD, 1080p display, Windows 10. It is also the development machine.

## Facts to record once

Windows build (`winver`), display scale, GPU and driver version and date, WebView2 runtime version, free RAM at
idle, free disk, battery health, power plan.

## Procedure

For each render tier (ACTIVE, IDLE, RESTING, SLEEP) and each graphics preset, on AC and on battery:

1. Fixed scene (spinning cube first, then the model). Fixed display brightness. Other apps closed.
2. Two minutes of warm-up, five minutes of recording.
3. Record: process CPU for the app and all WebView2 processes; GPU engine utilization per process; working
   set memory; frame time p50, p95 and p99.
4. Use Windows Performance Monitor counters, with Task Manager as a cross-check.
5. Save a summary in `docs/measurements/` using `results-template.md`. Raw dumps go in
   `docs/measurements/raw/` (git-ignored).

## Interpretation

Budgets are expressed as increments over the baseline (empty transparent overlay with a trivial scene). Targets
in the specification are proposals, not guarantees; Slice 1 turns them into measured limits.
