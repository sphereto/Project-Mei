use super::*;

const SIM_JSON: &str = include_str!("../../../characters/default-maid/profile/simulation.json");
const ACT_JSON: &str = include_str!("../../../characters/default-maid/profile/activities.json");

fn profiles() -> (SimProfile, ActivitiesProfile) {
    let sim = SimProfile::from_json(SIM_JSON).expect("sim profile");
    let acts = ActivitiesProfile::from_json(ACT_JSON, &sim).expect("activities");
    (sim, acts)
}

fn floor() -> Floor {
    Floor::new(0.0, 1800.0)
}

fn new_brain(seed: u64) -> (Brain, Vec<Event>) {
    let (sim, acts) = profiles();
    Brain::new(sim, acts, seed, floor())
}

const HOUR: u64 = 3_600_000;

#[test]
fn shipped_activities_file_is_valid() {
    profiles();
}

#[test]
fn rejects_unknown_need_and_missing_idle() {
    let (sim, _) = profiles();
    let bad = r#"{"activities":[{"id":"idle","kind":"idle","durationSeconds":[1,2],"needWeights":{"nope":1}}]}"#;
    let err = ActivitiesProfile::from_json(bad, &sim)
        .unwrap_err()
        .to_string();
    assert!(err.contains("unknown need 'nope'"), "{err}");
    let no_idle =
        r#"{"activities":[{"id":"w","kind":"wander","speedPxPerSecond":10,"minDistancePx":5}]}"#;
    let err = ActivitiesProfile::from_json(no_idle, &sim)
        .unwrap_err()
        .to_string();
    assert!(err.contains("idle"), "{err}");
    let dup = r#"{"activities":[{"id":"a","kind":"idle","durationSeconds":[1,2]},{"id":"a","kind":"idle","durationSeconds":[1,2]}]}"#;
    assert!(
        ActivitiesProfile::from_json(dup, &sim)
            .unwrap_err()
            .to_string()
            .contains("twice")
    );
}

#[test]
fn same_seed_same_life() {
    let (mut a, ea) = new_brain(7);
    let (mut b, eb) = new_brain(7);
    assert_eq!(ea, eb);
    assert_eq!(a.advance_to(3 * HOUR), b.advance_to(3 * HOUR));
    assert_eq!(a.snapshot(), b.snapshot());
}

#[test]
fn different_seeds_differ() {
    let (mut a, _) = new_brain(1);
    let (mut b, _) = new_brain(2);
    assert_ne!(a.advance_to(HOUR), b.advance_to(HOUR));
}

#[test]
fn stepping_in_pieces_matches_one_big_step() {
    // The host wakes at arbitrary moments (a Stage attaches, a timer fires). That must not change her life.
    let (mut a, _) = new_brain(11);
    let (mut b, _) = new_brain(11);
    let whole = a.advance_to(2 * HOUR);
    let mut pieces = Vec::new();
    let mut t = 0;
    while t < 2 * HOUR {
        t = (t + 37_123).min(2 * HOUR);
        pieces.extend(b.advance_to(t));
    }
    assert_eq!(whole, pieces);
    // The decisions are identical. The need values can differ in the last few bits because adding up the same
    // time in different chunks rounds differently, so compare those with a tolerance.
    let (sa, sb) = (a.snapshot(), b.snapshot());
    assert_eq!((&sa.rng, &sa.current), (&sb.rng, &sb.current));
    for (name, value) in &sa.sim.needs {
        assert!((value - sb.sim.needs[name]).abs() < 1e-9, "{name}");
    }
}

#[test]
fn snapshot_restore_continues_identically() {
    let (mut a, _) = new_brain(5);
    a.advance_to(HOUR);
    let snap = a.snapshot();
    let json = serde_json::to_string(&snap).unwrap();
    let (sim, acts) = profiles();
    let mut b = Brain::restore(sim, acts, serde_json::from_str(&json).unwrap()).unwrap();
    assert_eq!(a.advance_to(2 * HOUR), b.advance_to(2 * HOUR));
    assert_eq!(a.snapshot(), b.snapshot());
}

#[test]
fn restore_rejects_foreign_snapshot() {
    let (mut a, _) = new_brain(5);
    a.advance_to(1000);
    let mut snap = a.snapshot();
    snap.current.doing = Doing::Activity(99);
    let (sim, acts) = profiles();
    assert!(Brain::restore(sim, acts, snap).is_err());
}

#[test]
fn deadline_is_the_end_of_the_current_activity_and_the_clock_stops_there() {
    let (mut brain, _) = new_brain(3);
    let deadline = brain.next_deadline_ms();
    assert!(deadline > 0);
    assert!(
        brain.advance_to(deadline - 1).is_empty(),
        "nothing happens before the deadline"
    );
    assert_eq!(brain.now_ms(), deadline - 1);
    let events = brain.advance_to(deadline);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].at_ms, deadline);
    assert!(brain.next_deadline_ms() > deadline);
}

#[test]
fn she_stays_on_the_floor_and_walks_continuously() {
    let (mut brain, first) = new_brain(21);
    // She starts in the middle of the floor, whatever she decides to do first.
    let mut last_x = 900.0;
    let mut walks = 0;
    for event in first.into_iter().chain(brain.advance_to(6 * HOUR)) {
        match event.directive {
            Directive::Stand { x } => {
                assert!(
                    (x - last_x).abs() < 1e-6,
                    "standing where the last activity ended"
                );
                assert!((0.0..=1800.0).contains(&x));
            }
            Directive::GoTo {
                from_x,
                to_x,
                start_ms,
                speed_px_per_s,
            } => {
                walks += 1;
                assert!((from_x - last_x).abs() < 1e-6, "a walk starts where she is");
                assert!((0.0..=1800.0).contains(&to_x));
                assert!((to_x - from_x).abs() >= 200.0);
                assert_eq!(start_ms, event.at_ms);
                last_x = walk_position(from_x, to_x, speed_px_per_s, start_ms, u64::MAX);
                assert!((last_x - to_x).abs() < 1e-6);
            }
            other => panic!("she is only handled when the user does it: {other:?}"),
        }
    }
    assert!(walks > 5, "she should wander sometimes, got {walks}");
}

#[test]
fn mid_walk_position_follows_elapsed_time() {
    assert_eq!(walk_position(100.0, 500.0, 50.0, 1000, 1000), 100.0);
    assert_eq!(walk_position(100.0, 500.0, 50.0, 1000, 3000), 200.0);
    assert_eq!(walk_position(500.0, 100.0, 50.0, 1000, 3000), 400.0);
    assert_eq!(walk_position(100.0, 500.0, 50.0, 1000, 99_000), 500.0);
    assert_eq!(walk_position(100.0, 500.0, 50.0, 1000, 5), 100.0);
}

#[test]
fn view_lets_a_new_stage_join_a_walk_part_way() {
    let (mut brain, _) = new_brain(21);
    // Run until she is walking, then look half-way through.
    loop {
        let view = brain.view();
        if let Directive::GoTo { from_x, to_x, .. } = view.directive {
            let mid = view.now_ms + (brain.next_deadline_ms() - view.now_ms) / 2;
            brain.advance_to(mid);
            let x = brain.position_at(brain.now_ms());
            assert!(x > from_x.min(to_x) - 1e-6 && x < from_x.max(to_x) + 1e-6);
            return;
        }
        let d = brain.next_deadline_ms();
        brain.advance_to(d);
    }
}

#[test]
fn needs_change_what_she_wants() {
    // With a strong boredom weight the wander activity should win more often when she is bored.
    let (sim, acts) = profiles();
    let count_walks = |boredom: f64| {
        let mut sim_state = Sim::new(sim.clone()).state().clone();
        sim_state.needs.insert("boredom".into(), boredom);
        sim_state.needs.insert("curiosity_drive".into(), boredom);
        let mut walks = 0;
        for seed in 0..300 {
            let mut brain = Brain::restore(
                sim.clone(),
                acts.clone(),
                BrainSnapshot {
                    sim: sim_state.clone(),
                    rng: Rng::new(seed),
                    floor: floor(),
                    current: Current {
                        doing: Doing::Activity(0),
                        started_ms: 0,
                        ends_ms: 0,
                        directive: Directive::Stand { x: 900.0 },
                    },
                    previous: None,
                },
            )
            .unwrap();
            let events = brain.advance_to(1);
            if matches!(events[0].directive, Directive::GoTo { .. }) {
                walks += 1;
            }
        }
        walks
    };
    assert!(count_walks(0.95) > count_walks(0.05) + 30);
}

#[test]
fn tiny_floor_means_she_only_stands() {
    let (sim, acts) = profiles();
    let (mut brain, _) = Brain::new(sim, acts, 9, Floor::new(0.0, 100.0));
    for e in brain.advance_to(HOUR) {
        assert!(matches!(e.directive, Directive::Stand { .. }), "{e:?}");
    }
}

#[test]
fn changing_the_floor_pulls_her_inside_and_she_chooses_again() {
    let (mut brain, _) = new_brain(4);
    brain.advance_to(60_000);
    assert!(
        brain.set_floor(floor()).is_none(),
        "same floor changes nothing"
    );
    let narrow = Floor::new(0.0, 300.0);
    let event = brain.set_floor(narrow).expect("a new decision");
    assert_eq!(event.at_ms, brain.now_ms());
    assert!(brain.position_at(brain.now_ms()) <= 300.0);
    for e in brain.advance_to(2 * HOUR) {
        match e.directive {
            Directive::Stand { x } => assert!(x <= 300.0),
            Directive::GoTo { to_x, .. } => assert!(to_x <= 300.0),
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn the_simulation_runs_underneath() {
    let (mut brain, _) = new_brain(1);
    let before = brain.sim_state().needs["energy"];
    brain.advance_to(4 * HOUR);
    assert!(
        brain.sim_state().needs["energy"] < before,
        "awake contexts drain energy"
    );
}

#[test]
fn softmax_prefers_higher_utility_and_respects_the_roll() {
    assert_eq!(softmax_pick(&[0.0, 5.0], 0.5, 0.5), 1);
    assert_eq!(softmax_pick(&[1.0, 1.0], 1.0, 0.1), 0);
    assert_eq!(softmax_pick(&[1.0, 1.0], 1.0, 0.9), 1);
    assert_eq!(softmax_pick(&[1000.0, -1000.0], 0.1, 0.999_999), 0);
}

#[test]
fn rng_is_reproducible_and_in_range() {
    let mut a = Rng::new(42);
    let mut b = Rng::new(42);
    for _ in 0..1000 {
        let x = a.next_f64();
        assert_eq!(x, b.next_f64());
        assert!((0.0..1.0).contains(&x));
    }
}

#[test]
fn shipped_character_is_calm_but_not_a_statue() {
    // Guards the tuning of activities.json: she should walk somewhere between 3% and 25% of the time.
    for seed in 1..=5 {
        let (mut brain, first) = new_brain(seed);
        let end = 4 * HOUR;
        let events: Vec<Event> = first.into_iter().chain(brain.advance_to(end)).collect();
        let mut walking = 0;
        for (i, e) in events.iter().enumerate() {
            if matches!(e.directive, Directive::GoTo { .. }) {
                walking += events.get(i + 1).map_or(end, |n| n.at_ms) - e.at_ms;
            }
        }
        let share = walking as f64 / end as f64;
        assert!(
            (0.03..0.25).contains(&share),
            "seed {seed}: walks {:.0}% of the time",
            share * 100.0
        );
    }
}

// ----- being handled -----

fn dir(e: &Event) -> &Directive {
    &e.directive
}

#[test]
fn grab_holds_her_and_holding_has_no_deadline() {
    let (mut brain, _) = new_brain(1);
    let e = brain.grab(5_000, 640.0);
    assert_eq!(e.activity, "held");
    assert_eq!(*dir(&e), Directive::Held { x: 640.0 });
    assert!(brain.is_held());
    assert_eq!(brain.next_deadline_ms(), u64::MAX);
    // A day passes; nothing changes while she is held.
    assert!(brain.advance_to(24 * HOUR).is_empty());
    assert!(brain.is_held());
}

#[test]
fn drop_in_the_air_falls_then_lands_and_carries_on() {
    let (mut brain, _) = new_brain(1);
    brain.grab(1_000, 900.0);
    let e = brain.drop_at(2_000, 900.0, 400.0);
    let Directive::Fall {
        x,
        from_y,
        gravity_px_per_s2,
        start_ms,
    } = *dir(&e)
    else {
        panic!("expected a fall, got {e:?}");
    };
    assert_eq!((x, from_y, start_ms), (900.0, 400.0, 2_000));
    // 400 px at 2500 px/s^2 takes sqrt(2 * 400 / 2500) = 0.566 s.
    let expected = ((2.0 * from_y / gravity_px_per_s2).sqrt() * 1000.0).ceil() as u64;
    assert_eq!(brain.next_deadline_ms(), 2_000 + expected);
    let events = brain.advance_to(10_000);
    assert!(!events.is_empty());
    assert_eq!(
        events[0].at_ms,
        2_000 + expected,
        "she lands exactly when the fall ends"
    );
    assert!(
        matches!(events[0].directive, Directive::Stand { x } | Directive::GoTo { from_x: x, .. } if (x - 900.0).abs() < 1e-9)
    );
}

#[test]
fn dropping_on_the_floor_lands_immediately() {
    let (mut brain, _) = new_brain(1);
    brain.grab(1_000, 900.0);
    let e = brain.drop_at(1_500, 900.0, 0.5);
    assert_ne!(e.activity, "falling");
    assert!(!brain.is_held());
}

#[test]
fn drop_inside_the_floor_is_clamped_to_it() {
    let (mut brain, _) = new_brain(1);
    // The floor is 0..1800; 20 px beyond the left end is inside the edge zone only if more than 70 px out.
    brain.grab(1_000, -20.0);
    let e = brain.drop_at(1_100, -20.0, 0.0);
    assert!(
        matches!(e.directive, Directive::Stand { x } | Directive::GoTo { from_x: x, .. } if x == 0.0),
        "{e:?}"
    );
}

#[test]
fn landing_near_an_edge_hides_her_there() {
    // A floor with margins like the real Stage's, so "near the edge" is a place that exists on screen.
    let (sim, acts) = profiles();
    let (mut brain2, _) = Brain::new(sim, acts, 1, Floor::new(170.0, 1430.0));
    brain2.grab(1_000, 60.0);
    let e = brain2.drop_at(1_200, 60.0, 0.0);
    assert_eq!(e.activity, "hidden");
    assert_eq!(
        *dir(&e),
        Directive::Hide {
            side: Side::Left,
            hidden_x: -35.0,
            peek_x: 30.0,
            peeking: false
        }
    );
    brain2.grab(2_000, 1520.0);
    let e = brain2.drop_at(2_100, 1520.0, 300.0);
    brain2.advance_to(5_000);
    assert_eq!(e.activity, "falling");
    assert_eq!(brain2.activity_id(), "hidden", "falls first, then hides");
    assert!(
        matches!(brain2.view().directive, Directive::Hide { side: Side::Right, hidden_x, .. } if hidden_x == 1635.0)
    );
}

fn hidden_brain() -> Brain {
    let (sim, acts) = profiles();
    let (mut brain, _) = Brain::new(sim, acts, 1, Floor::new(170.0, 1430.0));
    brain.grab(1_000, 60.0);
    brain.drop_at(1_100, 60.0, 0.0);
    brain
}

#[test]
fn hidden_she_stays_hidden_and_peeks_when_the_pointer_comes_near() {
    let mut brain = hidden_brain();
    assert!(brain.advance_to(HOUR).is_empty(), "nothing wakes her");
    assert_eq!(brain.position_at(HOUR), -35.0);
    let e = brain.pointer_near(HOUR + 10, true).expect("peeks");
    assert!(matches!(e.directive, Directive::Hide { peeking: true, .. }));
    assert_eq!(brain.position_at(HOUR + 10), 30.0);
    assert!(
        brain.pointer_near(HOUR + 20, true).is_none(),
        "no change, no event"
    );
    let e = brain.pointer_near(HOUR + 30, false).expect("hides again");
    assert!(matches!(
        e.directive,
        Directive::Hide { peeking: false, .. }
    ));
}

#[test]
fn poking_a_hidden_her_brings_her_out_walking_inward() {
    let mut brain = hidden_brain();
    brain.pointer_near(5_000, true);
    let e = brain.poke(6_000).expect("comes out");
    let Directive::GoTo {
        from_x,
        to_x,
        speed_px_per_s,
        start_ms,
    } = e.directive
    else {
        panic!("expected a walk, got {e:?}");
    };
    assert_eq!(
        (from_x, start_ms),
        (30.0, 6_000),
        "starts from where she was peeking"
    );
    assert!(
        (170.0 + 150.0 - 1e-9..=170.0 + 500.0 + 1e-9).contains(&to_x),
        "{to_x}"
    );
    assert!(speed_px_per_s > 0.0);
    // And she is an ordinary activity again afterwards.
    let events = brain.advance_to(60_000);
    assert!(!events.is_empty());
    assert!(!matches!(events[0].directive, Directive::Hide { .. }));
}

#[test]
fn poking_a_standing_her_does_nothing_yet() {
    let (mut brain, _) = new_brain(1);
    assert!(brain.poke(1_000).is_none());
    assert!(brain.pointer_near(1_100, true).is_none());
}

#[test]
fn hiding_is_restful() {
    let mut brain = hidden_brain();
    let before = brain.sim_state().needs["restfulness"];
    brain.advance_to(HOUR);
    assert!(brain.sim_state().needs["restfulness"] > before);
}

#[test]
fn a_floor_change_keeps_her_hidden_on_the_same_side() {
    let mut brain = hidden_brain();
    brain.pointer_near(3_000, true);
    let e = brain
        .set_floor(Floor::new(170.0, 1750.0))
        .expect("re-places her");
    assert!(matches!(
        e.directive,
        Directive::Hide {
            side: Side::Left,
            peeking: true,
            ..
        }
    ));
    brain.pointer_near(4_000, false);
    let e = brain.set_floor(Floor::new(170.0, 1500.0)).unwrap();
    assert!(matches!(
        e.directive,
        Directive::Hide {
            side: Side::Left,
            peeking: false,
            ..
        }
    ));
}

#[test]
fn a_floor_change_does_not_interrupt_being_held() {
    let (mut brain, _) = new_brain(1);
    brain.grab(1_000, 500.0);
    assert!(brain.set_floor(Floor::new(0.0, 1000.0)).is_none());
    assert!(brain.is_held());
}

#[test]
fn a_stage_that_went_away_while_holding_her_lets_her_go() {
    let (mut brain, _) = new_brain(1);
    brain.grab(1_000, 500.0);
    let e = brain.release_if_held(2_000).expect("released");
    assert_ne!(e.activity, "held");
    assert!(brain.release_if_held(2_001).is_none());
}

#[test]
fn handled_states_survive_snapshot_and_restore() {
    let mut brain = hidden_brain();
    brain.pointer_near(2_000, true);
    let json = serde_json::to_string(&brain.snapshot()).unwrap();
    let (sim, acts) = profiles();
    let mut restored = Brain::restore(sim, acts, serde_json::from_str(&json).unwrap()).unwrap();
    assert_eq!(restored.view(), brain.view());
    assert_eq!(restored.poke(3_000), brain.poke(3_000));
}

#[test]
fn directives_use_the_names_the_stage_expects() {
    let hide = Directive::Hide {
        side: Side::Left,
        hidden_x: -35.0,
        peek_x: 30.0,
        peeking: true,
    };
    assert_eq!(
        serde_json::to_string(&hide).unwrap(),
        r#"{"type":"hide","side":"left","hiddenX":-35.0,"peekX":30.0,"peeking":true}"#
    );
    let fall = Directive::Fall {
        x: 1.0,
        from_y: 2.0,
        gravity_px_per_s2: 3.0,
        start_ms: 4,
    };
    assert_eq!(
        serde_json::to_string(&fall).unwrap(),
        r#"{"type":"fall","x":1.0,"fromY":2.0,"gravityPxPerS2":3.0,"startMs":4}"#
    );
    assert_eq!(
        serde_json::to_string(&Directive::Held { x: 5.0 }).unwrap(),
        r#"{"type":"held","x":5.0}"#
    );
}

#[test]
fn she_can_be_dragged_out_of_hiding_and_put_down_elsewhere() {
    let mut brain = hidden_brain();
    brain.pointer_near(2_000, true);
    let e = brain.grab(3_000, 30.0);
    assert_eq!(*dir(&e), Directive::Held { x: 30.0 });
    let e = brain.drop_at(4_000, 800.0, 0.0);
    assert!(
        matches!(e.directive, Directive::Stand { x } | Directive::GoTo { from_x: x, .. } if x == 800.0),
        "{e:?}"
    );
}
