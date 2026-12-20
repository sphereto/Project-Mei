# Slice 2: She has a pulse (charter)

**Size:** M to L. **Goal:** a headless engine whose simulated life you can fast-forward, save, restore and
replay, with no window and no GPU. Decision: ADR-0004, ADR-0010.

**Demo:** `engine-cli simulate --days 7` prints plausible curves; restart restores; replay is identical;
the encrypted store builds.

Slice 2 is built in increments. This charter lists them all; only increment 2a exists so far.

## In scope

| Increment | Content | Status |
|---|---|---|
| 2a | `sim` crate: profile parsing and validation, needs and emotions advanced analytically, threshold crossings, input journal, snapshot and restore. `engine-cli simulate` with a stand-in daily schedule | **Done** |
| 2b | Seeded random streams saved with snapshots; declarative couplings; depth semantics for `passive` | Not started |
| 2c | Psyche level and personality development (ADR-0011) | Not started |
| 2d | `store` crate: SQLite with whole-database encryption (spike S16, ADR-0021); journal and snapshot persistence | Not started |
| 2d-lite | A plain JSON save of her life (`brain::life`): saved every 30 s and on quit, resumed on start, with time away applied (see below). Stands in for the store until 2d | **Done** |
| 2e | Minimal activity selection so that `simulate` is driven by choices, not a fixed schedule (see open questions) | Not started |

## Out of scope

Anything with a window, audio, network or AI call. The activity engine proper (Slice 3a). Memory (Slice 5).

## ADRs and contracts touched

ADR-0010 (simulation), ADR-0032 (profile files), ADR-0021 (encryption, 2d). Possible new ADR from the open
questions below.

## Design notes (increment 2a)

- **Contexts.** A *context* is a label such as `sleeping` that the host declares active for a stretch of time.
  A need's `ratesPerHour` maps context names to rates. The engine never knows what `sleeping` means; it only
  adds up the rates of the contexts that are active (P5, data over code).
- **Two kinds of motion.** A need either moves in a straight line at the summed rate and stops at 0 or its
  `cap` (the draft `ratesPerHour` format), or relaxes toward `relaxTo` with a half-life. Never both.
  Emotions always relax toward `baseline`. Both have a closed form, so `advance` jumps any distance in one
  step and threshold crossing times are solved exactly instead of searched for.
- **`engine-concepts.md` says relaxation for everything.** In the draft profile needs use linear rates, which
  are also closed-form. Relaxation is kept for needs that author a half-life (`comfort` will want one).
- **Crossings.** Each named threshold reports a crossing, with direction and absolute time, when a need
  starts strictly on one side and ends on or beyond it. A need that merely sits on a threshold does not fire.
- **Determinism.** No clock, no randomness, no I/O inside `sim`. All maps are `BTreeMap` so iteration order
  is fixed. Replaying a journal on the same machine is bit-identical.
- **Golden tests across operating systems.** `exp` and `pow` come from the platform math library, and
  Linux and Windows can differ in the last bit. An exact "state hash" golden (as `docs/guides/testing.md`
  describes) could therefore pass on Linux CI and fail on Windows. Prefer goldens that compare with a small
  tolerance, or hash values rounded to about 1e-6. Not yet needed; decide when the first golden is added.
- **Stand-in schedule.** `engine-cli` replays a fixed day from a fixture because no activity engine exists.
  Its numbers are hand-balanced so the draft profile hovers; it is a test harness, not a claim about how she
  will spend a day.

## Findings from the first 7-day run (draft `default-maid` profile)

1. **Energy does not balance with the sleep window.** Awake from 07:00 to 24:00 costs 17 h x 0.06 = 1.02;
   sleeping 00:00 to 07:00 restores 7 h x 0.125 = 0.875. She wakes at about 0.88 and is empty by about 21:30
   every day. In the real design she will sleep earlier (`presence.sleep.energyBelow` is 0.35, which
   the fixed schedule cannot do), but the numbers should still agree. For example, a sleep rate of at least
   0.15 per hour, or an awake rate of at most 0.05 per hour, balances a 17 h day with a 7 h night.
2. **Threshold events chatter.** A need that hovers near a threshold (boredom around `high`) fires a crossing
   every time it dips and rises. The consumer needs hysteresis or the minimum dwell time of ADR-0012, or the
   threshold definition needs a "re-arm" gap. Decide in 2e.
3. **Contexts are additive.** `awake` plus `away` for energy would sum to -0.09, not pick one. Either the host
   guarantees exclusive sets (current assumption) or profiles need an exclusive-group concept.

## Open questions

- Is additive context summation acceptable, or do you want exclusive groups in the profile format?
- Should 2e (minimal activity selection) come before 2d (store), so the demo is driven by choices sooner?
- Hysteresis for threshold events: in the sim (a re-arm gap per threshold) or in the consumer?

## Tests and exit criteria (whole slice)

- 2a: 29 `sim` tests (profile rules, exact crossing times, split-equals-whole, range invariants over random
  journals, journal replay, snapshot and restore) and 4 schedule tests. **Passing.**
- Whole slice: the demo above, plus a 30-day run with no NaN, no value outside its range, bounded drift.

## Art needed (animation drop)

None.

## Risks and spikes

R15 (simulation feels arbitrary): the findings above are the first data. Spike S16 (encryption build) in 2d.

## Rust learning focus

Structs, enums, `Result`, serde, `BTreeMap`, unit tests, a first library plus binary pair.

## Docs to update

`docs/slices/overview.md` (status), `crates/README.md`, `README.md`.

## Done-report (fill in after the slice)

- What shipped:
- What changed from the plan:
- Measurements:
- ADR updates:
- Known issues:

## 2d-lite: she remembers across restarts

Until the encrypted store (2d) exists, her life is one JSON file, `life.json`, in the program's data folder
(`%APPDATA%` on Windows, as Tauri names it from the app identifier). It holds her `BrainSnapshot` (needs, emotions,
random stream position, what she was doing, recent pokes), when it was saved, and the ids of her activities.

- **Saving:** every 30 s and when the program quits (a crash loses at most 30 s). The file is written beside itself and
  renamed into place, so a crash mid-write leaves the old one.
- **Starting:** a usable file is restored, then `Brain::resume_after_absence(away)` runs. Her needs and moods move on
  for the time she was away, following the `away` state in `activities.json` (contexts `away`, `resting`, `userIdle`:
  a little tired, a little more wanting company), capped at 14 days, and she makes a fresh decision where she was left
  (inside the current floor). Being held, falling, hiding or sitting on a window does not carry across a restart.
- **Bad files:** a damaged file, another format version, or a changed list of activities is moved to `life.json.bad`
  (never deleted) and she starts a new life. There is no migration yet.
- **Development runs:** setting `COMPANION_SEED` means a test run that neither reads nor writes her saved life.
  `COMPANION_DATA_DIR` picks another folder (the Linux smoke test used it).
- **Not here yet:** encryption, the input journal, history older than the latest snapshot, and a way to start over from
  the UI (delete `life.json` for now). The file is plain text; today it holds only numbers.

Threshold crossings now wake the brain (Slice 3d, increment 3): the brain's `wakeOn` list names the crossings that make
her decide again. The chatter noted above is harmless there, since waking only means choosing again.
