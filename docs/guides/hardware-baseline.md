# Measuring performance (optional)

ADR-0035 removed performance gating. Nothing in the plan requires a measurement run. If the Stage feels slow
or your fan spins up:

1. Open Task Manager and compare the app and its `msedgewebview2.exe` processes at the three graphics presets.
2. Try `low`, then lower the render scale in `packages/stage/src/presets.ts`.
3. If it is still too heavy, write down the numbers in `docs/measurements/` using `results-template.md` and
   consider topology C (a smaller window while she stands still, see `windowing-and-overlay.md`).
