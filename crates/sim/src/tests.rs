//! Tests for the sim core. Logic tests use a small invented profile with neutral names so that they do not
//! depend on any real character; one test checks that the shipped draft profile still loads.

use super::*;

const HOUR: u64 = 3_600_000;
const MINUTE: u64 = 60_000;

const TEST_PROFILE: &str = r#"{
  "depth": {
    "needs":    { "mode": "active", "depth": 1.0 },
    "emotions": { "mode": "active", "depth": 0.3 },
    "psyche":   { "mode": "active", "depth": 0.3 }
  },
  "needs": {
    "fuel": { "start": 1.0, "ratesPerHour": { "working": -0.1, "resting": 0.2 },
              "thresholds": { "half": 0.5, "empty": 0.0, "full": 1.0 } },
    "bond": { "start": 0.3, "ratesPerHour": { "alone": 0.1 }, "cap": 0.8,
              "thresholds": { "lonely": 0.6 } },
    "cozy": { "start": 0.2, "relaxTo": 0.7, "relaxHalfLifeMinutes": 60,
              "thresholds": { "settled": 0.45 } }
  },
  "emotions": {
    "joy":  { "baseline": 0.2, "halfLifeMinutes": 30 },
    "calm": { "baseline": 0.7, "halfLifeMinutes": 10 }
  }
}"#;

fn new_sim() -> Sim {
    Sim::new(SimProfile::from_json(TEST_PROFILE).expect("test profile is valid"))
}

fn need(sim: &Sim, name: &str) -> f64 {
    sim.state().needs[name]
}

fn emotion(sim: &Sim, name: &str) -> f64 {
    sim.state().emotions[name]
}

/// Keeps only one need's crossings. The relaxing need ("cozy") moves in every context, so tests about
/// the "fuel" need filter the rest out.
fn only(crossings: Vec<Crossing>, need: &str) -> Vec<Crossing> {
    crossings.into_iter().filter(|c| c.need == need).collect()
}

fn assert_close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not close to {b}");
}

// ---- profile -------------------------------------------------------------------------------------

#[test]
fn shipped_draft_profile_loads_and_is_valid() {
    let text = include_str!("../../../characters/default-maid/profile/simulation.json");
    let profile = SimProfile::from_json(text).expect("draft profile should be valid");
    assert!(!profile.needs.is_empty());
    assert!(!profile.emotions.is_empty());
}

#[test]
fn unknown_fields_are_rejected_so_typos_are_caught() {
    let text = TEST_PROFILE.replace("\"relaxTo\"", "\"relaxTwo\"");
    assert!(matches!(
        SimProfile::from_json(&text),
        Err(ProfileError::Parse(_))
    ));
}

#[test]
fn out_of_range_values_are_reported_together() {
    let text = TEST_PROFILE
        .replace("\"start\": 1.0", "\"start\": 1.5")
        .replace("\"baseline\": 0.2", "\"baseline\": -0.2");
    match SimProfile::from_json(&text) {
        Err(ProfileError::Invalid(problems)) => assert_eq!(problems.len(), 2, "{problems:?}"),
        other => panic!("expected Invalid, got {other:?}"),
    }
}

#[test]
fn threshold_above_cap_is_rejected() {
    let text = TEST_PROFILE.replace("\"lonely\": 0.6", "\"lonely\": 0.9");
    assert!(matches!(
        SimProfile::from_json(&text),
        Err(ProfileError::Invalid(_))
    ));
}

#[test]
fn rates_and_relaxation_cannot_be_mixed() {
    let text = TEST_PROFILE.replace(
        "\"relaxTo\": 0.7,",
        "\"relaxTo\": 0.7, \"ratesPerHour\": { \"alone\": 0.1 },",
    );
    assert!(matches!(
        SimProfile::from_json(&text),
        Err(ProfileError::Invalid(_))
    ));
}

#[test]
fn couplings_must_be_empty_until_implemented() {
    let text = TEST_PROFILE.replace("\"needs\": {", "\"couplings\": [{}], \"needs\": {");
    assert!(matches!(
        SimProfile::from_json(&text),
        Err(ProfileError::Invalid(_))
    ));
}

#[test]
fn known_contexts_lists_every_context_any_need_reacts_to() {
    let profile = SimProfile::from_json(TEST_PROFILE).unwrap();
    let known: Vec<&str> = profile.known_contexts().into_iter().collect();
    assert_eq!(known, vec!["alone", "resting", "working"]);
}

// ---- needs ---------------------------------------------------------------------------------------

#[test]
fn a_new_life_starts_at_the_profile_values() {
    let sim = new_sim();
    assert_eq!(sim.state().now_ms, 0);
    assert_close(need(&sim, "fuel"), 1.0);
    assert_close(emotion(&sim, "joy"), 0.2);
}

#[test]
fn need_moves_in_a_straight_line_while_a_context_is_active() {
    let mut sim = new_sim();
    sim.advance(&["working"], 3 * HOUR);
    assert_close(need(&sim, "fuel"), 0.7);
    assert_eq!(sim.state().now_ms, 3 * HOUR);
}

#[test]
fn contexts_are_added_together() {
    let mut sim = new_sim();
    sim.advance(&["working", "resting"], 2 * HOUR); // -0.1 + 0.2 = +0.1 per hour, but starts at the cap
    assert_close(need(&sim, "fuel"), 1.0);
    sim.advance(&["working"], 5 * HOUR);
    sim.advance(&["working", "resting"], 2 * HOUR);
    assert_close(need(&sim, "fuel"), 0.7);
}

#[test]
fn no_active_context_means_no_change() {
    let mut sim = new_sim();
    sim.advance(&[], 10 * HOUR);
    assert_close(need(&sim, "fuel"), 1.0);
    sim.advance(&["unrelated"], 10 * HOUR);
    assert_close(need(&sim, "fuel"), 1.0);
}

#[test]
fn need_stops_at_zero_and_at_its_cap() {
    let mut sim = new_sim();
    sim.advance(&["working"], 100 * HOUR);
    assert_close(need(&sim, "fuel"), 0.0);
    sim.advance(&["alone"], 100 * HOUR);
    assert_close(need(&sim, "bond"), 0.8); // cap is 0.8, not 1.0
}

#[test]
fn crossing_time_is_exact_for_straight_line_motion() {
    let mut sim = new_sim();
    let crossings = sim.advance(&["working"], 8 * HOUR);
    // fuel: 1.0 -> 0.5 at exactly 5 hours, falling.
    let half = crossings
        .iter()
        .find(|c| c.threshold == "half")
        .expect("half crossed");
    assert_eq!(half.at_ms, 5 * HOUR);
    assert_eq!(half.direction, Direction::Down);
    assert_eq!(half.need, "fuel");
}

#[test]
fn crossing_is_reported_in_the_stretch_where_it_happens_with_absolute_time() {
    let mut sim = new_sim();
    sim.advance(&["working"], 2 * HOUR);
    let crossings = sim.advance(&["working"], 4 * HOUR);
    let half = crossings.iter().find(|c| c.threshold == "half").unwrap();
    assert_eq!(half.at_ms, 5 * HOUR);
}

#[test]
fn a_threshold_that_is_not_reached_does_not_fire() {
    let mut sim = new_sim();
    let crossings = only(sim.advance(&["working"], 4 * HOUR), "fuel");
    assert!(crossings.is_empty(), "{crossings:?}");
}

#[test]
fn hitting_a_limit_counts_as_crossing_it_and_touching_from_the_start_does_not() {
    let mut sim = new_sim();
    // Falling all the way to zero crosses both "half" and "empty", in time order.
    let down = only(sim.advance(&["working"], 20 * HOUR), "fuel");
    let names: Vec<&str> = down.iter().map(|c| c.threshold.as_str()).collect();
    assert_eq!(names, vec!["half", "empty"]);
    assert_eq!(down[1].at_ms, 10 * HOUR);
    // Already at 0: staying there is not a crossing of "empty".
    let again = only(sim.advance(&["working"], HOUR), "fuel");
    assert!(again.is_empty());
    // Climbing back up crosses "half" going up and "full" on arrival.
    let up = only(sim.advance(&["resting"], 10 * HOUR), "fuel");
    let dirs: Vec<(&str, Direction)> = up
        .iter()
        .map(|c| (c.threshold.as_str(), c.direction))
        .collect();
    assert_eq!(dirs, vec![("half", Direction::Up), ("full", Direction::Up)]);
}

#[test]
fn relaxing_need_crosses_at_the_expected_half_life() {
    let mut sim = new_sim();
    // cozy: 0.2 toward 0.7 halves the gap each hour, so it is 0.45 after exactly one hour.
    let crossings = sim.advance(&[], 3 * HOUR);
    let settled = crossings
        .iter()
        .find(|c| c.threshold == "settled")
        .expect("settled crossed");
    assert!(
        (settled.at_ms as i64 - HOUR as i64).abs() <= 1,
        "{}",
        settled.at_ms
    );
    assert_eq!(settled.direction, Direction::Up);
    assert_close(need(&sim, "cozy"), 0.7 - 0.5 * 0.5_f64.powi(3));
}

#[test]
fn crossings_from_different_needs_are_sorted_by_time() {
    let mut sim = new_sim();
    let crossings = sim.advance(&["working", "alone"], 10 * HOUR);
    let times: Vec<u64> = crossings.iter().map(|c| c.at_ms).collect();
    let mut sorted = times.clone();
    sorted.sort();
    assert_eq!(times, sorted);
    assert!(crossings.len() >= 3);
}

#[test]
fn off_mode_freezes_the_level() {
    let text = TEST_PROFILE.replacen("\"mode\": \"active\"", "\"mode\": \"off\"", 1);
    let mut sim = Sim::new(SimProfile::from_json(&text).unwrap());
    sim.advance(&["working"], 5 * HOUR);
    assert_close(need(&sim, "fuel"), 1.0);
    assert!(emotion(&sim, "joy") > 0.0); // emotions still run
}

// ---- emotions ------------------------------------------------------------------------------------

#[test]
fn emotion_halves_its_distance_to_baseline_each_half_life() {
    let mut sim = new_sim();
    sim.nudge_emotion("joy", 0.6).unwrap(); // 0.2 -> 0.8
    sim.advance(&[], 30 * MINUTE);
    assert_close(emotion(&sim, "joy"), 0.5); // 0.2 + 0.6 / 2
    sim.advance(&[], 30 * MINUTE);
    assert_close(emotion(&sim, "joy"), 0.35);
}

#[test]
fn emotion_below_baseline_recovers_upward() {
    let mut sim = new_sim();
    sim.nudge_emotion("calm", -0.7).unwrap(); // 0.7 -> 0.0
    sim.advance(&[], 10 * MINUTE);
    assert_close(emotion(&sim, "calm"), 0.35);
}

#[test]
fn nudges_are_clamped_and_unknown_names_are_errors() {
    let mut sim = new_sim();
    sim.nudge_emotion("joy", 5.0).unwrap();
    assert_close(emotion(&sim, "joy"), 1.0);
    sim.nudge_emotion("joy", -5.0).unwrap();
    assert_close(emotion(&sim, "joy"), 0.0);
    assert_eq!(
        sim.nudge_emotion("nope", 0.1),
        Err(SimError::UnknownEmotion("nope".into()))
    );
    assert_eq!(
        sim.nudge_need("nope", 0.1),
        Err(SimError::UnknownNeed("nope".into()))
    );
}

#[test]
fn nudging_a_need_over_a_threshold_reports_a_crossing_now() {
    let mut sim = new_sim();
    sim.advance(&[], HOUR);
    let crossings = sim.nudge_need("fuel", -0.6).unwrap();
    assert_eq!(crossings.len(), 1);
    assert_eq!(crossings[0].threshold, "half");
    assert_eq!(crossings[0].at_ms, HOUR);
    assert_eq!(crossings[0].direction, Direction::Down);
    assert_close(need(&sim, "fuel"), 0.4);
}

// ---- the properties that make fast-forward trustworthy -------------------------------------------

#[test]
fn splitting_a_stretch_gives_the_same_answer_as_one_jump() {
    for contexts in [vec!["working"], vec!["resting", "alone"], vec![]] {
        let mut whole = new_sim();
        let whole_crossings = whole.advance(&contexts, 9 * HOUR);

        let mut pieces = new_sim();
        let mut piece_crossings = Vec::new();
        for _ in 0..9 {
            piece_crossings.extend(pieces.advance(&contexts, HOUR));
        }

        for (name, value) in &whole.state().needs {
            assert_close(*value, pieces.state().needs[name]);
        }
        for (name, value) in &whole.state().emotions {
            assert_close(*value, pieces.state().emotions[name]);
        }
        assert_eq!(whole_crossings.len(), piece_crossings.len());
        for (a, b) in whole_crossings.iter().zip(&piece_crossings) {
            assert_eq!(
                (&a.need, &a.threshold, a.direction),
                (&b.need, &b.threshold, b.direction)
            );
            assert!(
                (a.at_ms as i64 - b.at_ms as i64).abs() <= 1,
                "{a:?} vs {b:?}"
            );
        }
    }
}

/// A tiny deterministic generator so tests need no extra crate. Not for use outside tests.
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Builds a long pseudo-random journal of inputs.
fn random_journal(seed: u64, length: usize) -> Vec<Input> {
    let mut rng = XorShift(seed);
    let contexts = ["working", "resting", "alone", "unrelated"];
    let mut journal = Vec::new();
    for _ in 0..length {
        match rng.next() % 4 {
            0 | 1 => {
                let picked: Vec<String> = contexts
                    .iter()
                    .filter(|_| rng.next().is_multiple_of(2))
                    .map(|c| c.to_string())
                    .collect();
                journal.push(Input::Advance {
                    contexts: picked,
                    millis: rng.next() % (6 * HOUR),
                });
            }
            2 => {
                let delta = (rng.next() % 2001) as f64 / 1000.0 - 1.0;
                journal.push(Input::NudgeNeed {
                    name: "fuel".into(),
                    delta,
                });
            }
            _ => {
                let delta = (rng.next() % 2001) as f64 / 1000.0 - 1.0;
                journal.push(Input::NudgeEmotion {
                    name: "joy".into(),
                    delta,
                });
            }
        }
    }
    journal
}

#[test]
fn values_always_stay_finite_and_in_range() {
    for seed in 1..=20 {
        let mut sim = new_sim();
        for input in random_journal(seed, 300) {
            sim.apply(&input).unwrap();
            for (name, value) in &sim.state().needs {
                let cap = sim.profile().needs[name].cap;
                assert!(
                    value.is_finite() && *value >= 0.0 && *value <= cap,
                    "{name}={value}"
                );
            }
            for (name, value) in &sim.state().emotions {
                assert!(
                    value.is_finite() && (0.0..=1.0).contains(value),
                    "{name}={value}"
                );
            }
        }
    }
}

#[test]
fn replaying_a_journal_gives_an_identical_result() {
    let journal = random_journal(42, 500);
    let run = || {
        let mut sim = new_sim();
        let mut all_crossings = Vec::new();
        for input in &journal {
            all_crossings.extend(sim.apply(input).unwrap());
        }
        (sim.state().clone(), all_crossings)
    };
    // Exact equality, not "close": the same machine must reproduce the run bit for bit.
    assert_eq!(run(), run());
}

#[test]
fn save_and_restore_continues_exactly_where_it_left_off() {
    let journal = random_journal(7, 400);
    let (first_half, second_half) = journal.split_at(200);

    let mut straight_through = new_sim();
    for input in &journal {
        straight_through.apply(input).unwrap();
    }

    let mut before_restart = new_sim();
    for input in first_half {
        before_restart.apply(input).unwrap();
    }
    let saved = serde_json::to_string(before_restart.state()).unwrap();

    let state: SimState = serde_json::from_str(&saved).unwrap();
    let profile = SimProfile::from_json(TEST_PROFILE).unwrap();
    let mut after_restart = Sim::restore(profile, state).unwrap();
    for input in second_half {
        after_restart.apply(input).unwrap();
    }

    assert_eq!(straight_through.state(), after_restart.state());
}

#[test]
fn restoring_a_state_that_does_not_match_the_profile_fails() {
    let profile = SimProfile::from_json(TEST_PROFILE).unwrap();
    let mut state = new_sim().state().clone();
    state.needs.remove("bond");
    assert!(matches!(
        Sim::restore(profile, state),
        Err(SimError::StateMismatch(_))
    ));
}

#[test]
fn a_week_long_jump_is_cheap_and_correct() {
    let mut sim = new_sim();
    sim.advance(&["working"], 7 * 24 * HOUR);
    assert_close(need(&sim, "fuel"), 0.0);
    assert_close(emotion(&sim, "joy"), 0.2);
    assert_eq!(sim.state().now_ms, 7 * 24 * HOUR);
}
