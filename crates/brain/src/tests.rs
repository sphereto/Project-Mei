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
            Directive::Stand { x } | Directive::Settle { x, .. } => {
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
                    recent_pokes: Vec::new(),
                    last_said_ms: None,
                    last_lines: Default::default(),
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
        assert!(
            matches!(
                e.directive,
                Directive::Stand { .. } | Directive::Settle { .. }
            ),
            "{e:?}"
        );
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
            Directive::Stand { x } | Directive::Settle { x, .. } => assert!(x <= 300.0),
            Directive::GoTo { to_x, .. } => assert!(to_x <= 300.0),
            // Her own choice to hide: she walks out of sight past the edge and stays a while.
            Directive::Hide { .. } => {}
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn the_simulation_runs_underneath() {
    let (mut brain, _) = new_brain(1);
    let before = brain.sim_state().needs["energy"];
    brain.advance_to(HOUR);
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
        ..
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
        matches!(events[0].directive, Directive::Stand { x } | Directive::GoTo { from_x: x, .. } | Directive::React { x, .. } if (x - 900.0).abs() < 1e-9)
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
            y: 0.0,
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
fn pointer_near_a_standing_her_does_nothing() {
    let (mut brain, _) = new_brain(1);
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
        y: 0.0,
        side: Side::Left,
        hidden_x: -35.0,
        peek_x: 30.0,
        peeking: true,
    };
    assert_eq!(
        serde_json::to_string(&hide).unwrap(),
        r#"{"type":"hide","side":"left","hiddenX":-35.0,"peekX":30.0,"peeking":true,"y":0.0}"#
    );
    let fall = Directive::Fall {
        x: 1.0,
        from_y: 2.0,
        to_y: 0.0,
        gravity_px_per_s2: 3.0,
        start_ms: 4,
    };
    assert_eq!(
        serde_json::to_string(&fall).unwrap(),
        r#"{"type":"fall","x":1.0,"fromY":2.0,"toY":0.0,"gravityPxPerS2":3.0,"startMs":4}"#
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

// ----- surfaces -----

mod surface_tests {
    use crate::surfaces::{WindowRect, landing, perches, subtract_for_test};

    fn win(id: u64, left: f64, top: f64, right: f64, bottom: f64) -> WindowRect {
        WindowRect {
            id,
            left,
            top,
            right,
            bottom,
            has_title_bar: true,
        }
    }

    // A 1600 x 900 Stage, floor line 48 px above the bottom (y = 852).

    #[test]
    fn a_lone_window_gives_its_whole_top_edge_as_height_above_the_floor() {
        let p = perches(&[win(1, 300.0, 400.0, 900.0, 800.0)], 1600.0, 900.0, 48.0);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].y, 852.0 - 400.0);
        assert_eq!(p[0].visible, vec![[300.0, 900.0]]);
        assert_eq!((p[0].left, p[0].right), (300.0, 900.0));
    }

    #[test]
    fn a_window_in_front_cuts_the_edge_in_two() {
        let back = win(1, 100.0, 400.0, 1000.0, 800.0);
        let front = win(2, 400.0, 300.0, 600.0, 700.0); // covers y = 400 between x = 400 and 600
        let p = perches(&[front, back], 1600.0, 900.0, 48.0);
        let back_perch = p.iter().find(|p| p.id == 1).unwrap();
        assert_eq!(back_perch.visible, vec![[100.0, 400.0], [600.0, 1000.0]]);
    }

    #[test]
    fn a_window_in_front_that_does_not_reach_the_edge_cuts_nothing() {
        let back = win(1, 100.0, 400.0, 1000.0, 800.0);
        let below = win(2, 400.0, 450.0, 600.0, 700.0); // starts under the edge
        let above = win(3, 400.0, 100.0, 600.0, 350.0); // ends above the edge
        let p = perches(&[below, above, back], 1600.0, 900.0, 48.0);
        assert_eq!(
            p.iter().find(|p| p.id == 1).unwrap().visible,
            vec![[100.0, 1000.0]]
        );
    }

    #[test]
    fn a_window_behind_does_not_cut_one_in_front() {
        let front = win(1, 100.0, 400.0, 1000.0, 800.0);
        let back = win(2, 0.0, 300.0, 1600.0, 850.0);
        let p = perches(&[front, back], 1600.0, 900.0, 48.0);
        assert_eq!(
            p.iter().find(|p| p.id == 1).unwrap().visible,
            vec![[100.0, 1000.0]]
        );
    }

    #[test]
    fn fully_covered_narrow_and_title_less_windows_give_no_perch() {
        let covered = win(1, 100.0, 400.0, 500.0, 800.0);
        let cover = win(2, 0.0, 300.0, 700.0, 900.0);
        assert!(
            perches(&[cover, covered], 1600.0, 900.0, 48.0)
                .iter()
                .all(|p| p.id != 1)
        );
        assert!(
            perches(&[win(3, 0.0, 400.0, 100.0, 800.0)], 1600.0, 900.0, 48.0).is_empty(),
            "too narrow"
        );
        let mut no_bar = win(4, 0.0, 400.0, 800.0, 800.0);
        no_bar.has_title_bar = false;
        assert!(perches(&[no_bar], 1600.0, 900.0, 48.0).is_empty());
        // A title-less window still hides what is behind it.
        let behind = win(5, 100.0, 400.0, 700.0, 800.0);
        let mut hider = win(6, 0.0, 350.0, 1600.0, 900.0);
        hider.has_title_bar = false;
        assert!(perches(&[hider, behind], 1600.0, 900.0, 48.0).is_empty());
    }

    #[test]
    fn edges_too_high_or_too_low_are_skipped() {
        assert!(
            perches(&[win(1, 0.0, 100.0, 800.0, 800.0)], 1600.0, 900.0, 48.0).is_empty(),
            "no room for her head"
        );
        assert!(
            perches(&[win(2, 0.0, 830.0, 800.0, 890.0)], 1600.0, 900.0, 48.0).is_empty(),
            "hardly above the floor"
        );
    }

    #[test]
    fn the_edge_is_clipped_to_the_screen() {
        let p = perches(&[win(1, -200.0, 400.0, 600.0, 800.0)], 1600.0, 900.0, 48.0);
        assert_eq!(p[0].visible, vec![[0.0, 600.0]]);
        assert_eq!(
            p[0].left, -200.0,
            "the window's own edge is kept for riding"
        );
    }

    #[test]
    fn she_needs_room_either_side_of_her_seat() {
        let p = &perches(&[win(1, 300.0, 400.0, 900.0, 800.0)], 1600.0, 900.0, 48.0)[0];
        assert!(p.holds(600.0));
        assert!(!p.holds(310.0));
        assert!(!p.holds(895.0));
        assert!(!p.holds(2000.0));
    }

    #[test]
    fn landing_picks_the_highest_perch_below_her_that_holds_her() {
        let list = perches(
            &[
                win(2, 200.0, 500.0, 1200.0, 850.0),
                win(1, 300.0, 300.0, 900.0, 800.0),
            ],
            1600.0,
            900.0,
            48.0,
        );
        // From high above x = 600 she meets the window whose edge is higher (y = 552).
        assert_eq!(landing(&list, 600.0, 700.0).unwrap().id, 1);
        // From below the first window's edge (y = 552) she meets the second (y = 352).
        assert_eq!(landing(&list, 600.0, 400.0).unwrap().id, 2);
        // Where only the wide window is.
        assert_eq!(landing(&list, 1100.0, 700.0).unwrap().id, 2);
        assert!(landing(&list, 1400.0, 700.0).is_none());
        assert!(landing(&list, 600.0, 100.0).is_none(), "she cannot fall up");
    }

    #[test]
    fn subtracting_pieces() {
        assert_eq!(
            subtract_for_test([0.0, 10.0], [3.0, 5.0]),
            vec![[0.0, 3.0], [5.0, 10.0]]
        );
        assert_eq!(
            subtract_for_test([0.0, 10.0], [-5.0, 5.0]),
            vec![[5.0, 10.0]]
        );
        assert_eq!(
            subtract_for_test([0.0, 10.0], [5.0, 50.0]),
            vec![[0.0, 5.0]]
        );
        assert!(subtract_for_test([0.0, 10.0], [-1.0, 11.0]).is_empty());
        assert_eq!(
            subtract_for_test([0.0, 10.0], [20.0, 30.0]),
            vec![[0.0, 10.0]]
        );
    }
}

// ----- perching -----

mod perch_tests {
    use super::*;
    use crate::surfaces::perches as compute;

    const BODY: u64 = 1_000;

    /// A 1600 x 900 Stage, floor line 48 above the bottom. One window whose top edge is 450 px above the floor (852 - 402).
    fn window(id: u64, left: f64, right: f64) -> WindowRect {
        WindowRect {
            id,
            left,
            top: 402.0,
            right,
            bottom: 800.0,
            has_title_bar: true,
        }
    }

    fn perches(windows: &[WindowRect]) -> Vec<Perch> {
        compute(windows, 1600.0, 900.0, 48.0)
    }

    /// She is held at `x` and dropped from `y` with a window edge below her.
    fn brain_dropped_onto(x: f64, y: f64, windows: &[WindowRect]) -> (Brain, Event) {
        let (sim, acts) = profiles();
        let (mut brain, _) = Brain::new(sim, acts, 1, Floor::new(170.0, 1430.0));
        brain.set_surfaces(BODY, perches(windows));
        brain.grab(BODY + 10, x);
        let e = brain.drop_at(BODY + 20, x, y);
        (brain, e)
    }

    #[test]
    fn dropped_over_a_window_she_falls_to_its_edge_and_sits() {
        let (mut brain, e) = brain_dropped_onto(600.0, 700.0, &[window(7, 300.0, 900.0)]);
        let Directive::Fall { from_y, to_y, .. } = e.directive else {
            panic!("expected a fall, got {e:?}");
        };
        assert_eq!((from_y, to_y), (700.0, 450.0));
        // The fall covers 250 px, not 700: sqrt(2 * 250 / 2500) = 0.447 s.
        assert_eq!(brain.next_deadline_ms(), BODY + 20 + 448);
        let events = brain.advance_to(BODY + 5_000);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].activity, "perched");
        assert_eq!(
            events[0].directive,
            Directive::Perch {
                window_id: 7,
                rel_x: 300.0,
                x: 600.0,
                y: 450.0
            }
        );
        assert!(brain.wants_fast_surfaces());
        assert_eq!(brain.next_deadline_ms(), u64::MAX);
    }

    #[test]
    fn she_does_not_get_up_from_a_window_but_still_feels_it() {
        let (mut brain, _) = brain_dropped_onto(600.0, 700.0, &[window(7, 300.0, 900.0)]);
        brain.advance_to(BODY + 5_000);
        assert_eq!(brain.activity_id(), "perched");
        let before = brain.sim_state().emotions["happiness"];
        assert!(brain.pat(BODY + 6_000).is_none(), "no movement");
        assert_eq!(brain.activity_id(), "perched");
        assert!(brain.sim_state().emotions["happiness"] > before);
    }

    #[test]
    fn landing_on_a_window_after_a_big_fall_is_not_a_shock() {
        // 250 px of fall would startle her on the floor, but she sits down on the window calmly.
        let (mut brain, _) = brain_dropped_onto(600.0, 700.0, &[window(7, 300.0, 900.0)]);
        brain.advance_to(BODY + 5_000);
        assert_eq!(brain.activity_id(), "perched");
    }

    #[test]
    fn dropped_beside_the_window_she_lands_on_the_floor_as_before() {
        let (brain, e) = brain_dropped_onto(1300.0, 700.0, &[window(7, 300.0, 900.0)]);
        let Directive::Fall { to_y, .. } = e.directive else {
            panic!("{e:?}");
        };
        assert_eq!(to_y, 0.0);
        assert!(!brain.wants_fast_surfaces() || brain.activity_id() == "falling");
    }

    #[test]
    fn dropped_right_on_the_edge_she_sits_at_once() {
        let (brain, e) = brain_dropped_onto(600.0, 450.0, &[window(7, 300.0, 900.0)]);
        assert_eq!(e.activity, "perched");
        assert!(!brain.is_held());
    }

    #[test]
    fn when_the_window_moves_she_goes_with_it_without_any_event() {
        let (mut brain, _) = brain_dropped_onto(600.0, 450.0, &[window(7, 300.0, 900.0)]);
        // The window slides right by 200 px.
        let events = brain.set_surfaces(BODY + 100, perches(&[window(7, 500.0, 1100.0)]));
        assert!(events.is_empty());
        assert_eq!(
            brain.position_at(BODY + 100),
            800.0,
            "same distance from the left edge"
        );
        assert_eq!(brain.activity_id(), "perched");
    }

    #[test]
    fn when_the_window_goes_away_she_falls_to_the_floor() {
        let (mut brain, _) = brain_dropped_onto(600.0, 450.0, &[window(7, 300.0, 900.0)]);
        let events = brain.set_surfaces(BODY + 100, vec![]);
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].directive,
            Directive::Fall {
                x: 600.0,
                from_y: 450.0,
                to_y: 0.0,
                gravity_px_per_s2: 2500.0,
                start_ms: BODY + 100
            }
        );
        let landed = brain.advance_to(BODY + 5_000);
        assert!(!landed.is_empty());
        assert_ne!(landed[0].activity, "perched");
    }

    #[test]
    fn when_the_window_drops_away_she_lands_on_one_below_it() {
        let (mut brain, _) = brain_dropped_onto(600.0, 450.0, &[window(7, 300.0, 900.0)]);
        let lower = WindowRect {
            id: 8,
            left: 200.0,
            top: 604.0,
            right: 1000.0,
            bottom: 850.0,
            has_title_bar: true,
        };
        let events = brain.set_surfaces(BODY + 100, perches(&[lower]));
        let Directive::Fall { from_y, to_y, .. } = events[0].directive else {
            panic!("{events:?}");
        };
        assert_eq!((from_y, to_y), (450.0, 248.0));
        let landed = brain.advance_to(BODY + 5_000);
        assert!(matches!(
            landed[0].directive,
            Directive::Perch { window_id: 8, .. }
        ));
    }

    #[test]
    fn a_window_that_covers_her_seat_makes_her_fall() {
        let back = window(7, 300.0, 900.0);
        let (mut brain, _) = brain_dropped_onto(600.0, 450.0, &[back]);
        let cover = WindowRect {
            id: 9,
            left: 400.0,
            top: 300.0,
            right: 800.0,
            bottom: 800.0,
            has_title_bar: true,
        };
        let events = brain.set_surfaces(BODY + 100, perches(&[cover, back]));
        assert!(
            matches!(events[0].directive, Directive::Fall { .. }),
            "{events:?}"
        );
    }

    #[test]
    fn a_window_that_vanishes_mid_fall_does_not_strand_her() {
        let (mut brain, _) = brain_dropped_onto(600.0, 700.0, &[window(7, 300.0, 900.0)]);
        brain.set_surfaces(BODY + 100, vec![]);
        let events = brain.advance_to(BODY + 5_000);
        // She keeps falling to the floor and then carries on with her day.
        assert!(!events.is_empty());
        assert!(
            events
                .iter()
                .all(|e| !matches!(e.directive, Directive::Perch { .. }))
        );
        assert!(brain.position_at(BODY + 5_000) > 0.0);
    }

    #[test]
    fn she_can_be_picked_up_off_a_window_and_perching_is_restful() {
        let (mut brain, _) = brain_dropped_onto(600.0, 450.0, &[window(7, 300.0, 900.0)]);
        let before = brain.sim_state().needs["restfulness"];
        brain.advance_to(BODY + 3_600_000);
        assert!(brain.sim_state().needs["restfulness"] > before);
        let e = brain.grab(BODY + 3_600_100, 600.0);
        assert_eq!(e.activity, "held");
        assert!(
            brain.set_surfaces(BODY + 3_600_200, vec![]).is_empty(),
            "held: windows do not matter"
        );
    }

    #[test]
    fn perch_directive_names_for_the_stage() {
        let d = Directive::Perch {
            window_id: 7,
            rel_x: 300.0,
            x: 600.0,
            y: 450.0,
        };
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            r#"{"type":"perch","windowId":7,"relX":300.0,"x":600.0,"y":450.0}"#
        );
        let p = Perch {
            id: 1,
            left: 0.0,
            right: 10.0,
            y: 5.0,
            visible: vec![[0.0, 10.0]],
        };
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"id":1,"left":0.0,"right":10.0,"y":5.0,"visible":[[0.0,10.0]]}"#
        );
    }
}

// ----- reactions, rest and sleep -----

mod reaction_tests {
    use super::*;

    /// A brain that is standing still and awake at the start of its day.
    fn calm_brain() -> Brain {
        for seed in 0..200 {
            let (brain, _) = new_brain(seed);
            if brain.activity_id() == "idle" {
                return brain;
            }
        }
        panic!("no seed starts idle");
    }

    fn react_kind(e: &Event) -> &str {
        match &e.directive {
            Directive::React { kind, .. } => kind,
            other => panic!("expected a reaction, got {other:?}"),
        }
    }

    /// Makes her asleep right now, the way the brain would have after choosing to sleep.
    fn sleeping_brain() -> Brain {
        let (sim, acts) = profiles();
        let sleep = acts
            .activities
            .iter()
            .position(|a| a.kind == ActivityKind::Sleep)
            .expect("the shipped character can sleep");
        let (brain, _) = Brain::new(sim.clone(), acts.clone(), 3, floor());
        let mut snap = brain.snapshot();
        snap.current = Current {
            doing: Doing::Activity(sleep),
            started_ms: 0,
            ends_ms: HOUR,
            directive: Directive::Settle {
                x: 700.0,
                pose: SettlePose::Sleep,
            },
        };
        Brain::restore(sim, acts, snap).unwrap()
    }

    #[test]
    fn repeated_pokes_climb_the_ladder_and_the_top_rung_runs_away() {
        let mut brain = calm_brain();
        let kinds: Vec<String> = (1..=3)
            .map(|i| react_kind(&brain.poke(i * 1_000).expect("reacts")).to_string())
            .collect();
        assert_eq!(kinds, ["notice", "huff", "annoyed"]);
        let e = brain.poke(4_000).expect("runs");
        assert_eq!(e.activity, "flee");
        let Directive::GoTo {
            to_x,
            speed_px_per_s,
            ..
        } = e.directive
        else {
            panic!("{e:?}");
        };
        assert!(
            !(0.0..=1800.0).contains(&to_x),
            "she runs off the screen: {to_x}"
        );
        assert_eq!(speed_px_per_s, 260.0);
        // Arriving, she is hiding like any other time.
        let events = brain.advance_to(60_000);
        assert_eq!(events[0].activity, "hidden");
        assert!(matches!(
            events[0].directive,
            Directive::Hide { peeking: false, .. }
        ));
        // A poke on her hiding place brings her out, as before.
        let e = brain.poke(61_000).expect("emerges");
        assert!(matches!(e.directive, Directive::GoTo { .. }));
    }

    #[test]
    fn the_ladder_forgets_after_the_window() {
        let mut brain = calm_brain();
        assert_eq!(react_kind(&brain.poke(1_000).unwrap()), "notice");
        // 30 s later it is a fresh poke, not the second rung.
        assert_eq!(react_kind(&brain.poke(31_000).unwrap()), "notice");
    }

    #[test]
    fn a_reaction_is_a_short_interruption_and_then_she_carries_on() {
        let mut brain = calm_brain();
        let e = brain.poke(1_000).unwrap();
        assert_eq!(e.activity, "react");
        let Directive::React {
            start_ms,
            duration_ms,
            x,
            ..
        } = e.directive
        else {
            panic!("{e:?}");
        };
        assert_eq!(start_ms, 1_000);
        assert_eq!(brain.next_deadline_ms(), 1_000 + duration_ms);
        assert_eq!(x, brain.position_at(1_000));
        let events = brain.advance_to(1_000 + duration_ms);
        assert_eq!(events.len(), 1);
        assert!(!matches!(events[0].directive, Directive::React { .. }));
    }

    #[test]
    fn pokes_change_how_she_feels() {
        let mut brain = calm_brain();
        let before = brain.sim_state().emotions["frustration"];
        for i in 1..=3 {
            brain.poke(i * 1_000);
        }
        assert!(brain.sim_state().emotions["frustration"] > before + 0.3);
    }

    #[test]
    fn a_pat_makes_her_happy_and_pleased_stays_in_place() {
        let mut brain = calm_brain();
        let before = brain.sim_state().emotions["happiness"];
        let e = brain.pat(2_000).expect("reacts");
        assert_eq!(react_kind(&e), "happy");
        assert!(brain.sim_state().emotions["happiness"] > before);
        // Patting does not climb the poke ladder.
        assert_eq!(react_kind(&brain.poke(3_000).unwrap()), "notice");
    }

    #[test]
    fn being_poked_or_patted_awake_is_groggy_not_annoyed() {
        for use_pat in [false, true] {
            let mut brain = sleeping_brain();
            assert!(brain.is_asleep());
            let e = if use_pat {
                brain.pat(5_000)
            } else {
                brain.poke(5_000)
            }
            .expect("wakes");
            assert_eq!(react_kind(&e), "groggy");
            assert!(!brain.is_asleep());
        }
    }

    #[test]
    fn nothing_happens_to_a_held_or_falling_her() {
        let mut brain = calm_brain();
        brain.grab(1_000, 500.0);
        assert!(brain.poke(1_500).is_none());
        assert!(brain.pat(1_600).is_none());
        brain.drop_at(2_000, 500.0, 300.0);
        assert!(brain.poke(2_100).is_none(), "in the air");
        assert!(brain.pat(2_100).is_none(), "in the air");
    }

    #[test]
    fn the_poke_history_survives_a_save() {
        let mut brain = calm_brain();
        brain.poke(1_000);
        brain.poke(2_000);
        let snap = brain.snapshot();
        let json = serde_json::to_string(&snap).unwrap();
        let (sim, acts) = profiles();
        let mut restored = Brain::restore(sim, acts, serde_json::from_str(&json).unwrap()).unwrap();
        assert_eq!(react_kind(&restored.poke(3_000).unwrap()), "annoyed");
    }

    #[test]
    fn she_rests_and_sleeps_over_a_day_and_rarely_wanders_while_doing_so() {
        let (mut brain, first) = new_brain(2);
        let events: Vec<Event> = first
            .into_iter()
            .chain(brain.advance_to(24 * HOUR))
            .collect();
        let sleeps = events.iter().filter(|e| e.activity == "sleep").count();
        let rests = events.iter().filter(|e| e.activity == "rest").count();
        assert!((2..=12).contains(&sleeps), "{sleeps} sleeps in a day");
        assert!(rests >= 5, "{rests} rests in a day");
        for e in events.iter().filter(|e| e.activity == "sleep") {
            assert!(matches!(
                e.directive,
                Directive::Settle {
                    pose: SettlePose::Sleep,
                    ..
                }
            ));
        }
    }

    #[test]
    fn sleeping_restores_energy() {
        let mut brain = sleeping_brain();
        let before = brain.sim_state().needs["energy"];
        brain.advance_to(HOUR - 1);
        assert!(brain.sim_state().needs["energy"] > before);
    }

    #[test]
    fn new_directives_have_stable_wire_names() {
        let d = Directive::Settle {
            x: 10.0,
            pose: SettlePose::Sleep,
        };
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            r#"{"type":"settle","x":10.0,"pose":"sleep"}"#
        );
        let d = Directive::React {
            y: 0.0,
            x: 10.0,
            kind: "huff".into(),
            start_ms: 5,
            duration_ms: 2000,
        };
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            r#"{"type":"react","x":10.0,"kind":"huff","startMs":5,"durationMs":2000,"y":0.0}"#
        );
    }

    #[test]
    fn reactions_naming_an_unknown_emotion_are_rejected() {
        let (sim, _) = profiles();
        let mut v: serde_json::Value = serde_json::from_str(ACT_JSON).unwrap();
        v["reactions"]["pat"]["emotions"] = serde_json::json!({"nope": 0.1});
        let err = ActivitiesProfile::from_json(&v.to_string(), &sim)
            .unwrap_err()
            .to_string();
        assert!(err.contains("nope"), "{err}");
    }

    #[test]
    fn a_big_fall_shakes_her_and_a_small_one_does_not() {
        let fall_and_land = |height: f64| {
            let mut brain = calm_brain();
            brain.grab(1_000, 800.0);
            let fall = brain.drop_at(1_100, 800.0, height);
            assert_eq!(fall.activity, "falling");
            brain.advance_to(brain.next_deadline_ms()).remove(0)
        };
        assert_eq!(react_kind(&fall_and_land(400.0)), "startled");
        assert_eq!(react_kind(&fall_and_land(900.0)), "dizzy");
        let small = fall_and_land(120.0);
        assert!(
            !matches!(small.directive, Directive::React { .. }),
            "{small:?}"
        );
    }

    /// She is walking to the edge to hide, as if she had chosen `hideaway` herself.
    fn retreating_brain(stay_ms: u64) -> Brain {
        let (sim, acts) = profiles();
        let index = acts
            .activities
            .iter()
            .position(|a| a.kind == ActivityKind::Hideaway)
            .expect("the shipped character can hide");
        let (brain, _) = Brain::new(sim.clone(), acts.clone(), 3, floor());
        let mut snap = brain.snapshot();
        let to_x = floor().hidden_x(Side::Right);
        snap.current = Current {
            doing: Doing::Retreating {
                index,
                side: Side::Right,
                stay_ms,
            },
            started_ms: 0,
            ends_ms: 10_000,
            directive: Directive::GoTo {
                from_x: to_x - 1000.0,
                to_x,
                speed_px_per_s: 100.0,
                start_ms: 0,
            },
        };
        Brain::restore(sim, acts, snap).unwrap()
    }

    #[test]
    fn she_hides_by_choice_stays_a_while_and_comes_out_by_herself() {
        let mut brain = retreating_brain(60_000);
        assert_eq!(brain.activity_id(), "hideaway");
        let events = brain.advance_to(10_000);
        assert_eq!(events[0].activity, "hidden");
        assert!(matches!(
            events[0].directive,
            Directive::Hide {
                side: Side::Right,
                peeking: false,
                ..
            }
        ));
        assert_eq!(brain.next_deadline_ms(), 70_000);
        assert!(brain.advance_to(69_999).is_empty(), "still in there");
        let events = brain.advance_to(70_000);
        assert_eq!(events[0].activity, "wander");
        let Directive::GoTo { from_x, to_x, .. } = events[0].directive else {
            panic!("{:?}", events[0]);
        };
        assert!(from_x > to_x, "she walks back in from the right edge");
    }

    #[test]
    fn peeking_out_does_not_cancel_the_timer() {
        let mut brain = retreating_brain(60_000);
        brain.advance_to(10_000);
        brain.pointer_near(20_000, true).expect("peeks");
        assert_eq!(brain.next_deadline_ms(), 70_000);
        brain.pointer_near(30_000, false).expect("hides again");
        assert_eq!(brain.next_deadline_ms(), 70_000);
    }

    #[test]
    fn poking_her_out_of_a_chosen_hiding_place_works_and_clears_the_timer() {
        let mut brain = retreating_brain(60_000);
        brain.advance_to(10_000);
        let e = brain.poke(20_000).expect("comes out");
        assert!(matches!(e.directive, Directive::GoTo { .. }));
        assert!(brain.next_deadline_ms() < 60_000);
    }

    #[test]
    fn a_walk_to_hide_survives_a_save() {
        let brain = retreating_brain(60_000);
        let json = serde_json::to_string(&brain.snapshot()).unwrap();
        let (sim, acts) = profiles();
        let mut restored = Brain::restore(sim, acts, serde_json::from_str(&json).unwrap()).unwrap();
        assert_eq!(restored.advance_to(10_000)[0].activity, "hidden");
    }

    #[test]
    fn over_a_day_she_sometimes_hides_and_always_comes_back() {
        let mut total = 0;
        for seed in 1..=6 {
            let (mut brain, first) = new_brain(seed);
            let events: Vec<Event> = first
                .into_iter()
                .chain(brain.advance_to(24 * HOUR))
                .collect();
            total += events.iter().filter(|e| e.activity == "hideaway").count();
            // Never stuck hidden: whenever she hid by choice there is a later event.
            let last_hidden = events.iter().rposition(|e| e.activity == "hidden");
            if let Some(i) = last_hidden {
                assert!(
                    i + 1 < events.len() || brain.next_deadline_ms() < u64::MAX,
                    "seed {seed} ended hidden for good"
                );
            }
        }
        assert!((2..=40).contains(&total), "{total} hideaways over six days");
    }

    #[test]
    fn a_landing_reaction_needs_a_fall_size() {
        let (sim, _) = profiles();
        let mut v: serde_json::Value = serde_json::from_str(ACT_JSON).unwrap();
        v["reactions"]["landing"][0]["minFallPx"] = serde_json::Value::Null;
        let err = ActivitiesProfile::from_json(&v.to_string(), &sim)
            .unwrap_err()
            .to_string();
        assert!(err.contains("minFallPx"), "{err}");
    }
}

// ----- saving her life and coming back after being away -----

mod life_tests {
    use super::*;
    use crate::life::{self, Loaded};
    use std::path::PathBuf;

    /// A fresh empty directory for one test.
    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("companion-life-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_saved_life_comes_back_exactly() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("life.json");
        let (sim, acts) = profiles();
        let (mut brain, _) = new_brain(9);
        brain.advance_to(3 * HOUR);
        brain.poke(3 * HOUR + 10);
        life::save(&path, &brain, &acts, 1_000).unwrap();
        let Loaded::Resumed(file) = life::load(&path, &acts) else {
            panic!("expected a resumed life");
        };
        assert_eq!(file.saved_at_unix_ms, 1_000);
        let mut restored = Brain::restore(sim, acts, file.brain).unwrap();
        assert_eq!(restored.snapshot(), brain.snapshot());
        assert_eq!(
            restored.advance_to(10 * HOUR),
            brain.advance_to(10 * HOUR),
            "she lives on identically"
        );
    }

    #[test]
    fn no_file_means_a_first_life() {
        let (_, acts) = profiles();
        let dir = temp_dir("missing");
        assert!(matches!(
            life::load(&dir.join("life.json"), &acts),
            Loaded::Fresh
        ));
    }

    #[test]
    fn a_damaged_file_is_set_aside_not_deleted() {
        let (_, acts) = profiles();
        let dir = temp_dir("damaged");
        let path = dir.join("life.json");
        std::fs::write(&path, "{ this is not json").unwrap();
        let Loaded::Discarded { moved_to, .. } = life::load(&path, &acts) else {
            panic!("expected discarded");
        };
        assert!(!path.exists());
        assert_eq!(
            std::fs::read_to_string(moved_to).unwrap(),
            "{ this is not json"
        );
        assert!(matches!(life::load(&path, &acts), Loaded::Fresh));
    }

    #[test]
    fn a_life_made_for_different_activities_is_set_aside() {
        let (_, acts) = profiles();
        let (brain, _) = new_brain(1);
        let dir = temp_dir("changed");
        let path = dir.join("life.json");
        life::save(&path, &brain, &acts, 5).unwrap();
        let mut changed = acts.clone();
        changed.activities[0].id = "something-else".into();
        let Loaded::Discarded { reason, .. } = life::load(&path, &changed) else {
            panic!("expected discarded");
        };
        assert!(reason.contains("changed"), "{reason}");
    }

    #[test]
    fn saving_leaves_no_temporary_file_and_replaces_the_old_one() {
        let (_, acts) = profiles();
        let (mut brain, _) = new_brain(1);
        let dir = temp_dir("replace");
        let path = dir.join("nested").join("life.json");
        life::save(&path, &brain, &acts, 1).unwrap();
        brain.advance_to(HOUR);
        life::save(&path, &brain, &acts, 2).unwrap();
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["life.json"]);
        let Loaded::Resumed(file) = life::load(&path, &acts) else {
            panic!();
        };
        assert_eq!(file.saved_at_unix_ms, 2);
    }

    #[test]
    fn time_away_is_never_negative_and_is_capped() {
        assert_eq!(life::away_ms(1_000, 6_000), 5_000);
        assert_eq!(life::away_ms(6_000, 1_000), 0);
        assert_eq!(life::away_ms(0, u64::MAX), life::MAX_AWAY_MS);
    }

    #[test]
    fn coming_back_after_a_day_her_needs_have_moved_and_she_decides_afresh() {
        let (mut brain, _) = new_brain(2);
        brain.advance_to(HOUR);
        let before = brain.sim_state().clone();
        let event = brain.resume_after_absence(24 * HOUR);
        assert_eq!(brain.now_ms(), before.now_ms + 24 * HOUR);
        assert_eq!(event.at_ms, brain.now_ms());
        let after = brain.sim_state();
        assert!(
            after.needs["social_desire"] > before.needs["social_desire"],
            "she missed company"
        );
        assert!(
            after.needs["energy"] < before.needs["energy"],
            "away still tires her a little"
        );
        assert!(brain.next_deadline_ms() > brain.now_ms());
    }

    #[test]
    fn whatever_she_was_doing_when_closed_is_over_when_she_comes_back() {
        // Closed while someone was holding her, at a spot the new floor does not have.
        let (mut brain, _) = new_brain(2);
        brain.grab(1_000, 1_700.0);
        assert!(brain.is_held());
        let event = brain.resume_after_absence(HOUR);
        assert!(!brain.is_held());
        let x = brain.position_at(brain.now_ms());
        assert!((floor().min_x..=floor().max_x).contains(&x), "{x}");
        assert!(
            !matches!(
                event.directive,
                Directive::Held { .. } | Directive::Fall { .. }
            ),
            "{event:?}"
        );
    }

    #[test]
    fn resuming_keeps_her_going_deterministically() {
        let run = || {
            let (mut brain, _) = new_brain(2);
            brain.advance_to(HOUR);
            brain.resume_after_absence(5 * HOUR);
            brain.advance_to(9 * HOUR)
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn a_save_that_points_at_a_missing_hideaway_is_refused() {
        let (sim, acts) = profiles();
        let mut snap = new_brain(1).0.snapshot();
        snap.set_doing_for_test(Doing::Retreating {
            index: 999,
            side: Side::Left,
            stay_ms: 1,
        });
        assert!(Brain::restore(sim, acts, snap).is_err());
    }
}

mod wake_tests {
    use super::*;

    /// Standing idle for ten hours with energy just above the "low" line (0.25), losing 0.06 an hour.
    fn tired_brain(wake_on: bool) -> Brain {
        let (sim, mut acts) = profiles();
        if !wake_on {
            acts.wake_on.clear();
        }
        let idle = acts
            .activities
            .iter()
            .position(|a| a.kind == ActivityKind::Idle)
            .unwrap();
        let (brain, _) = Brain::new(sim.clone(), acts.clone(), 4, floor());
        let mut snap = brain.snapshot();
        snap.sim.needs.insert("energy".into(), 0.26);
        snap.current = Current {
            doing: Doing::Activity(idle),
            started_ms: 0,
            ends_ms: 10 * HOUR,
            directive: Directive::Stand { x: 700.0 },
        };
        Brain::restore(sim, acts, snap).unwrap()
    }

    #[test]
    fn running_low_on_energy_ends_the_activity_at_that_moment() {
        let mut brain = tired_brain(true);
        let events = brain.advance_to(HOUR);
        assert!(!events.is_empty(), "she decided again");
        // 0.26 down to 0.25 at 0.06 an hour is 10 minutes.
        let at = events[0].at_ms;
        assert!((at as i64 - 600_000).abs() < 2_000, "woke at {at} ms");
    }

    #[test]
    fn one_crossing_wakes_her_once() {
        let mut brain = tired_brain(true);
        let events = brain.advance_to(HOUR);
        let near = events
            .iter()
            .filter(|e| (e.at_ms as i64 - 600_000).abs() < 2_000)
            .count();
        assert_eq!(near, 1, "{events:?}");
    }

    #[test]
    fn without_wake_thresholds_she_carries_on_until_the_activity_ends() {
        let mut brain = tired_brain(false);
        assert!(brain.advance_to(HOUR).is_empty());
    }

    #[test]
    fn being_exhausted_sends_her_to_sleep() {
        let mut slept = 0;
        for seed in 1..=8 {
            let (sim, acts) = profiles();
            let (brain, _) = Brain::new(sim.clone(), acts.clone(), seed, floor());
            let mut snap = brain.snapshot();
            snap.sim.needs.insert("energy".into(), 0.08);
            let mut brain = Brain::restore(sim, acts, snap).unwrap();
            let events = brain.advance_to(2 * HOUR);
            if events.iter().any(|e| e.activity == "sleep") {
                slept += 1;
            }
        }
        assert!(slept >= 7, "only {slept} of 8 went to bed when exhausted");
    }

    #[test]
    fn unknown_wake_thresholds_are_rejected() {
        let (sim, _) = profiles();
        for bad in [
            "energy.nope:down",
            "nothing.low:down",
            "energy.low",
            "energy.low:sideways",
        ] {
            let mut v: serde_json::Value = serde_json::from_str(ACT_JSON).unwrap();
            v["wakeOn"] = serde_json::json!([bad]);
            let err = ActivitiesProfile::from_json(&v.to_string(), &sim)
                .unwrap_err()
                .to_string();
            assert!(err.contains("wakeOn"), "{bad}: {err}");
        }
    }
}

mod speech_tests {
    use super::*;

    fn said(e: &Event) -> &str {
        &e.say.as_ref().expect("she speaks").text
    }

    fn calm() -> Brain {
        for seed in 0..200 {
            let (brain, _) = new_brain(seed);
            if brain.activity_id() == "idle" {
                return brain;
            }
        }
        panic!("no seed starts idle");
    }

    #[test]
    fn she_answers_being_poked_in_words_that_fit_the_rung() {
        let mut brain = calm();
        brain.poke(1_000);
        let e = brain.poke(2_000).unwrap(); // huff
        let bank = &brain.activities.speech.triggers["react.huff"];
        assert!(bank.lines.iter().any(|l| l == said(&e)));
        // Replies to touch ignore the gap between lines.
        let e = brain.poke(3_000).unwrap();
        assert!(e.say.is_some(), "annoyed answers straight away");
    }

    #[test]
    fn she_does_not_repeat_a_line_twice_running() {
        let mut brain = calm();
        let mut previous = String::new();
        for i in 0..30 {
            let e = brain.pat(1_000 + i * 60_000).unwrap();
            let line = said(&e).to_string();
            assert_ne!(line, previous);
            previous = line;
            brain.advance_to(1_000 + i * 60_000 + 30_000);
        }
    }

    #[test]
    fn idle_chatter_keeps_its_distance_from_other_speech() {
        let gap = 300_000;
        for seed in 1..=4 {
            let (mut brain, first) = new_brain(seed);
            let events: Vec<Event> = first
                .into_iter()
                .chain(brain.advance_to(24 * HOUR))
                .collect();
            let mut last: Option<u64> = None;
            let mut lines = 0;
            for e in &events {
                if e.say.is_some() {
                    lines += 1;
                    if let Some(l) = last {
                        assert!(e.at_ms - l >= gap, "seed {seed}: {} ms apart", e.at_ms - l);
                    }
                    last = Some(e.at_ms);
                }
            }
            assert!(
                (1..=60).contains(&lines),
                "seed {seed}: {lines} lines in a day"
            );
        }
    }

    #[test]
    fn a_character_without_a_phrase_bank_is_silent() {
        let (sim, mut acts) = profiles();
        acts.speech = Speech::default();
        let (mut brain, first) = Brain::new(sim, acts, 3, floor());
        let events: Vec<Event> = first
            .into_iter()
            .chain(brain.advance_to(6 * HOUR))
            .collect();
        assert!(events.iter().all(|e| e.say.is_none()));
        assert!(brain.pat(7 * HOUR).unwrap().say.is_none());
    }

    #[test]
    fn she_greets_you_after_a_long_absence_but_not_a_short_one() {
        let (mut brain, _) = new_brain(2);
        brain.advance_to(HOUR);
        let e = brain.resume_after_absence(2 * HOUR);
        let bank = &brain.activities.speech.triggers["resume"];
        assert!(bank.lines.iter().any(|l| l == said(&e)));

        let (mut brain, _) = new_brain(2);
        brain.advance_to(HOUR);
        let e = brain.resume_after_absence(60_000);
        let greeting = &brain.activities.speech.triggers["resume"].lines;
        assert!(e.say.is_none_or(|s| !greeting.contains(&s.text)));
    }

    #[test]
    fn speech_travels_with_the_event_and_is_absent_when_silent() {
        let mut brain = calm();
        let loud = brain.pat(1_000).unwrap();
        let json = serde_json::to_value(&loud).unwrap();
        assert!(json["say"]["text"].is_string());
        assert!(json["say"]["durationMs"].as_u64().unwrap() >= 1800);
        let (mut quiet, _) = new_brain(1);
        let e = quiet.advance_to(1).pop();
        let silent = serde_json::to_value(e.unwrap_or(loud.clone())).unwrap();
        if silent["say"].is_null() {
            assert!(silent.get("say").is_none());
        }
    }

    #[test]
    fn the_last_line_and_the_time_survive_a_save() {
        let mut brain = calm();
        let first = brain.pat(1_000).unwrap();
        let json = serde_json::to_string(&brain.snapshot()).unwrap();
        let (sim, acts) = profiles();
        let mut restored = Brain::restore(sim, acts, serde_json::from_str(&json).unwrap()).unwrap();
        for i in 1..20 {
            let e = restored.pat(1_000 + i * 60_000).unwrap();
            if i == 1 {
                assert_ne!(said(&e), said(&first));
            }
        }
    }

    #[test]
    fn bad_phrase_banks_are_rejected() {
        let (sim, _) = profiles();
        let check = |edit: &dyn Fn(&mut serde_json::Value), expect: &str| {
            let mut v: serde_json::Value = serde_json::from_str(ACT_JSON).unwrap();
            edit(&mut v);
            let err = ActivitiesProfile::from_json(&v.to_string(), &sim)
                .unwrap_err()
                .to_string();
            assert!(err.contains(expect), "{expect}: {err}");
        };
        check(
            &|v| v["speech"]["triggers"]["react.nonsense"] = serde_json::json!({"lines": ["hi"]}),
            "react.nonsense",
        );
        check(
            &|v| v["speech"]["triggers"]["start.nothing"] = serde_json::json!({"lines": ["hi"]}),
            "start.nothing",
        );
        check(
            &|v| v["speech"]["triggers"]["emerge"]["lines"] = serde_json::json!([]),
            "at least one line",
        );
        check(
            &|v| v["speech"]["triggers"]["emerge"]["lines"] = serde_json::json!(["x".repeat(101)]),
            "1 to 100 characters",
        );
        check(
            &|v| v["speech"]["triggers"]["emerge"]["chance"] = serde_json::json!(1.5),
            "chance",
        );
    }
}

mod chat_tests {
    use super::*;
    use crate::conversation::{Condition, normalize};

    fn calm() -> Brain {
        for seed in 0..200 {
            let (brain, _) = new_brain(seed);
            if brain.activity_id() == "idle" {
                return brain;
            }
        }
        panic!("no seed starts idle");
    }

    fn lines_of(brain: &Brain, intent: &str) -> Vec<String> {
        brain
            .activities
            .speech
            .conversation
            .intents
            .iter()
            .find(|i| i.id == intent)
            .unwrap()
            .lines
            .clone()
    }

    #[test]
    fn messages_are_cleaned_up_before_matching() {
        assert_eq!(normalize("  Hi!! How ARE you?  "), "hi how are you");
        assert_eq!(normalize("it\u{2019}s fine..."), "it's fine");
        assert_eq!(normalize("???"), "");
    }

    #[test]
    fn conditions_read_naturally() {
        let c = Condition::parse("energy<0.3").unwrap();
        assert!(c.holds(Some(0.2)) && !c.holds(Some(0.3)) && !c.holds(None));
        let c = Condition::parse("happiness > 0.6").unwrap();
        assert!(c.holds(Some(0.7)) && !c.holds(Some(0.6)));
        for bad in ["energy", "energy<", "<0.3", "energy<0.3>0.1", "energy<abc"] {
            assert!(Condition::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn she_answers_a_greeting() {
        let mut brain = calm();
        let turn = brain.chat(5_000, "Hello there!").unwrap();
        assert!(
            lines_of(&brain, "greeting").contains(&turn.reply)
                || brain.activities.speech.conversation.intents[0]
                    .moods
                    .iter()
                    .any(|m| m.lines.contains(&turn.reply))
        );
        assert_eq!(turn.event.say.as_ref().unwrap().text, turn.reply);
    }

    #[test]
    fn the_longest_keyword_wins_and_only_whole_words_count() {
        let mut brain = calm();
        let how = brain.chat(5_000, "hi, how are you?").unwrap().reply;
        let all_how: Vec<String> = brain.activities.speech.conversation.intents[1]
            .moods
            .iter()
            .flat_map(|m| m.lines.clone())
            .chain(lines_of(&brain, "how_are_you"))
            .collect();
        assert!(all_how.contains(&how), "{how}");
        // "high" and "this" contain "hi" but are not the word.
        let fallback = brain.activities.speech.conversation.fallback.clone();
        assert!(fallback.contains(&brain.chat(60_000, "that is quite high").unwrap().reply));
    }

    #[test]
    fn how_she_feels_shapes_her_answer() {
        let mut tired = calm();
        let mut snap = tired.snapshot();
        snap.sim.needs.insert("energy".into(), 0.1);
        let (sim, acts) = profiles();
        let mut tired_brain = Brain::restore(sim, acts, snap).unwrap();
        let reply = tired_brain.chat(5_000, "how are you?").unwrap().reply;
        assert!(
            reply.contains("sleepy") || reply.contains("Tired"),
            "{reply}"
        );
        // A rested, content one does not complain of tiredness.
        let reply = tired.chat(5_000, "how are you?").unwrap().reply;
        assert!(!reply.contains("sleepy"), "{reply}");
    }

    #[test]
    fn unknown_messages_get_a_gentle_fallback() {
        let mut brain = calm();
        let reply = brain.chat(5_000, "colorless green ideas").unwrap().reply;
        assert!(
            brain
                .activities
                .speech
                .conversation
                .fallback
                .contains(&reply)
        );
    }

    #[test]
    fn she_does_not_repeat_herself_to_the_same_kind_of_message() {
        let mut brain = calm();
        let mut last = String::new();
        for i in 0..25 {
            let reply = brain.chat(5_000 + i * 60_000, "thanks").unwrap().reply;
            assert_ne!(reply, last);
            last = reply;
        }
    }

    #[test]
    fn talking_to_her_eases_loneliness_and_boredom() {
        let mut brain = calm();
        let before = brain.sim_state().clone();
        brain.chat(5_000, "thank you");
        let after = brain.sim_state();
        assert!(after.needs["social_desire"] < before.needs["social_desire"]);
        assert!(after.emotions["happiness"] > before.emotions["happiness"]);
    }

    #[test]
    fn she_turns_to_talk_for_as_long_as_the_subtitle_lasts() {
        let mut brain = calm();
        let turn = brain.chat(5_000, "hello").unwrap();
        let say = turn.event.say.clone().unwrap();
        let Directive::React {
            kind,
            start_ms,
            duration_ms,
            ..
        } = turn.event.directive
        else {
            panic!("{:?}", turn.event);
        };
        assert_eq!(kind, "talk");
        assert_eq!(start_ms, 5_000);
        assert_eq!(duration_ms, say.duration_ms);
        assert_eq!(brain.next_deadline_ms(), 5_000 + duration_ms);
    }

    #[test]
    fn asleep_she_wakes_and_answers_sleepily() {
        let (sim, acts) = profiles();
        let sleep = acts
            .activities
            .iter()
            .position(|a| a.kind == ActivityKind::Sleep)
            .unwrap();
        let (brain, _) = Brain::new(sim.clone(), acts.clone(), 3, floor());
        let mut snap = brain.snapshot();
        snap.set_doing_for_test(Doing::Activity(sleep));
        let mut brain = Brain::restore(sim, acts, snap).unwrap();
        assert!(brain.is_asleep());
        let turn = brain.chat(5_000, "hello").unwrap();
        assert!(
            brain
                .activities
                .speech
                .conversation
                .asleep
                .contains(&turn.reply)
        );
        assert!(!brain.is_asleep());
        assert!(matches!(&turn.event.directive, Directive::React { kind, .. } if kind == "groggy"));
    }

    #[test]
    fn held_she_still_answers_where_she_is() {
        let mut brain = calm();
        brain.grab(1_000, 500.0);
        let turn = brain.chat(2_000, "hello").unwrap();
        assert!(matches!(turn.event.directive, Directive::Held { .. }));
        assert!(turn.event.say.is_some());
        assert!(brain.is_held(), "chatting does not put her down");
    }

    #[test]
    fn an_ai_reply_replaces_the_authored_line_but_everything_else_still_happens() {
        let mut brain = calm();
        let before = brain.sim_state().clone();
        let turn = brain
            .chat_with(
                5_000,
                "hello",
                Some("Good evening, I was just thinking of you.".into()),
            )
            .unwrap();
        assert_eq!(turn.reply, "Good evening, I was just thinking of you.");
        assert_eq!(turn.event.say.as_ref().unwrap().text, turn.reply);
        assert!(matches!(&turn.event.directive, Directive::React { kind, .. } if kind == "talk"));
        let after = brain.sim_state();
        assert!(after.needs["social_desire"] < before.needs["social_desire"]);
    }

    #[test]
    fn a_blank_ai_reply_falls_back_to_her_own_words() {
        let mut brain = calm();
        let turn = brain
            .chat_with(5_000, "thanks", Some("   ".into()))
            .unwrap();
        assert!(!turn.reply.trim().is_empty());
        assert!(lines_of(&brain, "thanks").contains(&turn.reply));
    }

    #[test]
    fn an_ai_reply_still_wakes_her() {
        let (sim, acts) = profiles();
        let sleep = acts
            .activities
            .iter()
            .position(|a| a.kind == ActivityKind::Sleep)
            .unwrap();
        let (brain, _) = Brain::new(sim.clone(), acts.clone(), 3, floor());
        let mut snap = brain.snapshot();
        snap.set_doing_for_test(Doing::Activity(sleep));
        let mut brain = Brain::restore(sim, acts, snap).unwrap();
        let turn = brain
            .chat_with(5_000, "wake up", Some("Mmh... yes?".into()))
            .unwrap();
        assert_eq!(turn.reply, "Mmh... yes?");
        assert!(!brain.is_asleep());
    }

    #[test]
    fn the_moment_describes_what_she_is_doing_and_feeling() {
        let (doing, feelings) = calm().chat_moment();
        assert_eq!(doing, "standing around");
        assert!(feelings.len() < 8);

        let (sim, acts) = profiles();
        let (brain, _) = Brain::new(sim.clone(), acts.clone(), 3, floor());
        let mut snap = brain.snapshot();
        snap.sim.needs.insert("energy".into(), 0.1);
        snap.sim.needs.insert("boredom".into(), 0.9);
        let tired = Brain::restore(sim, acts, snap).unwrap();
        let (_, feelings) = tired.chat_moment();
        assert!(
            feelings.contains(&"very sleepy".to_string()),
            "{feelings:?}"
        );
        assert!(feelings.contains(&"bored".to_string()), "{feelings:?}");
    }

    #[test]
    fn held_she_says_so() {
        let mut brain = calm();
        brain.grab(1_000, 500.0);
        assert_eq!(
            brain.chat_moment().0,
            "being held up in the air by the user"
        );
    }

    fn facts(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn placeholders_are_found_and_filled_only_when_known() {
        use crate::conversation::{pick_line, placeholders, render};
        assert_eq!(
            placeholders("Hi {name}, you live in {home}."),
            ["name", "home"]
        );
        assert!(placeholders("no braces").is_empty());
        assert!(placeholders("open { only").is_empty());
        let known = facts(&[("name", "Sam")]);
        assert_eq!(
            render("Hello, {name}!", &known).as_deref(),
            Some("Hello, Sam!")
        );
        assert_eq!(render("Hello, {name} of {home}", &known), None);
        assert_eq!(render("plain", &known).as_deref(), Some("plain"));

        let lines = vec!["Hello, {name}.".to_string(), "Hello.".to_string()];
        let nobody = facts(&[]);
        for roll in [0.0, 0.5, 0.99] {
            assert_eq!(
                pick_line(&lines, &nobody, roll, None).unwrap().1,
                "Hello.",
                "no name: only the plain line"
            );
        }
        let both: std::collections::BTreeSet<String> = [0.0, 0.99]
            .iter()
            .map(|r| pick_line(&lines, &known, *r, None).unwrap().1)
            .collect();
        assert_eq!(both.len(), 2, "with a name both lines are available");
        // Avoiding the last line.
        assert_eq!(pick_line(&lines, &known, 0.0, Some(0)).unwrap().0, 1);
        assert!(pick_line(&["{name}".to_string()], &nobody, 0.0, None).is_none());
    }

    #[test]
    fn she_answers_who_you_are_from_what_she_knows() {
        let mut brain = calm();
        let unknown = brain.chat(5_000, "what is my name?").unwrap().reply;
        assert!(!unknown.contains('{'), "{unknown}");
        let unknown_lines = &brain
            .activities
            .speech
            .conversation
            .intents
            .iter()
            .find(|i| i.id == "my_name")
            .unwrap()
            .unknown;
        assert!(
            unknown_lines.contains(&unknown),
            "she says she does not know: {unknown}"
        );
        brain.set_user_facts(facts(&[("name", "Sam")]));
        let known = brain.chat(60_000, "do you know my name").unwrap().reply;
        assert!(known.contains("Sam"), "{known}");
    }

    #[test]
    fn what_she_knows_about_you_uses_the_summary() {
        let mut brain = calm();
        brain.set_user_facts(facts(&[("summary", "your name is Sam and you like tea")]));
        let reply = brain
            .chat(5_000, "what do you know about me")
            .unwrap()
            .reply;
        assert!(
            reply.contains("your name is Sam and you like tea"),
            "{reply}"
        );
        brain.set_user_facts(facts(&[]));
        let reply = brain.chat(60_000, "what do you remember").unwrap().reply;
        assert!(!reply.contains('{') && !reply.is_empty(), "{reply}");
    }

    #[test]
    fn a_greeting_never_shows_a_raw_placeholder() {
        let mut brain = calm();
        for i in 0..40 {
            let reply = brain.chat(5_000 + i * 60_000, "hello").unwrap().reply;
            assert!(!reply.contains('{') && !reply.contains('}'), "{reply}");
        }
        brain.set_user_facts(facts(&[("name", "Sam")]));
        let mut saw_name = false;
        for i in 0..60 {
            let reply = brain.chat(5_000_000 + i * 60_000, "hello").unwrap().reply;
            assert!(!reply.contains('{'), "{reply}");
            saw_name |= reply.contains("Sam");
        }
        assert!(saw_name, "with a name known, some greetings use it");
    }

    #[test]
    fn data_with_bad_placeholders_is_rejected() {
        let (sim, _) = profiles();
        let check = |edit: &dyn Fn(&mut serde_json::Value), expect: &str| {
            let mut v: serde_json::Value = serde_json::from_str(ACT_JSON).unwrap();
            edit(&mut v);
            let err = ActivitiesProfile::from_json(&v.to_string(), &sim)
                .unwrap_err()
                .to_string();
            assert!(err.contains(expect), "{expect}: {err}");
        };
        use serde_json::json;
        check(
            &|v| v["speech"]["conversation"]["fallback"] = json!(["Hello {nmae}"]),
            "unknown placeholder",
        );
        check(
            &|v| v["speech"]["conversation"]["fallback"] = json!(["Hello {name}"]),
            "must not mention",
        );
        check(
            &|v| v["speech"]["conversation"]["fallback"] = json!(["Hello {name"]),
            "unbalanced",
        );
        check(
            &|v| {
                v["speech"]["triggers"]["resume"]["lines"] = json!(["Welcome back, {name}."]);
            },
            "must not mention",
        );
        // An intent whose lines all need a fact must have "unknown" lines.
        check(
            &|v| {
                let intents = v["speech"]["conversation"]["intents"]
                    .as_array_mut()
                    .unwrap();
                let my_name = intents.iter_mut().find(|i| i["id"] == "my_name").unwrap();
                my_name["unknown"] = json!([]);
            },
            "intent 'my_name'",
        );
    }

    #[test]
    fn a_character_without_conversation_lines_does_not_answer() {
        let (sim, mut acts) = profiles();
        acts.speech.conversation = Default::default();
        let (mut brain, _) = Brain::new(sim, acts, 3, floor());
        assert!(brain.chat(1_000, "hello").is_none());
    }

    #[test]
    fn bad_conversation_data_is_rejected() {
        let (sim, _) = profiles();
        let check = |edit: &dyn Fn(&mut serde_json::Value), expect: &str| {
            let mut v: serde_json::Value = serde_json::from_str(ACT_JSON).unwrap();
            edit(&mut v);
            let err = ActivitiesProfile::from_json(&v.to_string(), &sim)
                .unwrap_err()
                .to_string();
            assert!(err.contains(expect), "{expect}: {err}");
        };
        use serde_json::json;
        check(
            &|v| v["speech"]["conversation"]["intents"][0]["keywords"] = json!(["Hello!"]),
            "keyword",
        );
        check(
            &|v| v["speech"]["conversation"]["intents"][1]["moods"][0]["when"] = json!("hunger<1"),
            "condition",
        );
        check(
            &|v| v["speech"]["conversation"]["effects"]["needs"]["nope"] = json!(0.1),
            "nope",
        );
        check(
            &|v| {
                v["speech"]["conversation"]["feelings"] = json!([{"when": "hunger<1", "text": "x"}])
            },
            "feeling",
        );
        check(
            &|v| {
                v["speech"]["conversation"]["feelings"] =
                    json!([{"when": "energy<0.2", "text": ""}])
            },
            "1 to 40",
        );
        check(
            &|v| v["speech"]["conversation"]["fallback"] = json!([]),
            "fallback",
        );
        check(
            &|v| v["speech"]["conversation"]["intents"][0]["lines"] = json!(["x".repeat(161)]),
            "greeting",
        );
    }
}

mod mate_tests {
    use super::*;

    fn default_brain() -> (Brain, Vec<Event>) {
        new_brain(7)
    }

    /// Her as the app now runs her: no life simulation, no gravity.
    fn mate() -> Brain {
        let (mut brain, _) = default_brain();
        brain.set_mode(0, false, false);
        brain
    }

    fn spot(event: &Event) -> (f64, f64) {
        match event.directive {
            Directive::Float { x, y, .. } => (x, y),
            ref other => panic!("expected Float, got {other:?}"),
        }
    }

    #[test]
    fn switching_the_life_off_stops_her_where_she_is_for_good() {
        let mut brain = mate();
        assert_eq!(brain.activity_id(), "placed");
        assert!(
            brain.advance_to(7 * 24 * 3_600_000).is_empty(),
            "she never decides anything"
        );
        assert_eq!(brain.activity_id(), "placed");
    }

    #[test]
    fn she_stays_where_she_is_let_go_even_in_the_air() {
        let mut brain = mate();
        brain.grab(1000, 800.0);
        let event = brain.drop_at(2000, 500.0, 320.0);
        assert_eq!(spot(&event), (500.0, 320.0));
        assert!(brain.advance_to(3_600_000).is_empty());
        assert!(!brain.wants_fast_surfaces());
    }

    #[test]
    fn with_gravity_on_she_falls_and_stays_down() {
        let mut brain = mate();
        assert!(
            brain.set_mode(10, false, true).is_none(),
            "already on the floor"
        );
        brain.grab(1000, 800.0);
        let event = brain.drop_at(2000, 500.0, 320.0);
        assert!(matches!(event.directive, Directive::Fall { .. }));
        // The landing may startle her first; after that she is standing on the spot.
        let landed = brain.advance_to(10_000);
        assert_eq!(spot(landed.last().expect("lands")), (500.0, 0.0));
        brain.advance_to(3_600_000);
        assert!(matches!(brain.view().directive, Directive::Float { .. }));
    }

    #[test]
    fn turning_gravity_on_drops_a_floating_her_and_off_keeps_her_put() {
        let mut brain = mate();
        brain.grab(1000, 800.0);
        brain.drop_at(2000, 500.0, 320.0);
        let fall = brain.set_mode(3000, false, true).expect("falls");
        assert!(matches!(fall.directive, Directive::Fall { .. }));
    }

    #[test]
    fn a_pat_or_a_poke_reacts_in_the_air_and_she_returns_to_the_spot() {
        let mut brain = mate();
        brain.grab(1000, 800.0);
        brain.drop_at(2000, 500.0, 320.0);
        for i in 0..8 {
            let event = brain.poke(3000 + i * 100).expect("reacts");
            assert!(
                matches!(event.directive, Directive::React { y, .. } if y == 320.0),
                "{:?}",
                event.directive
            );
        }
        brain.advance_to(60_000);
        assert_eq!(
            spot(&Event {
                at_ms: 0,
                activity: String::new(),
                directive: brain.view().directive,
                say: None
            }),
            (500.0, 320.0)
        );
    }

    #[test]
    fn at_the_side_she_hides_at_that_height_and_glides_back_out() {
        let mut brain = mate();
        brain.grab(1000, 800.0);
        let hidden = brain.drop_at(2000, -100.0, 250.0);
        assert!(matches!(hidden.directive, Directive::Hide { y, .. } if y == 250.0));
        let peek = brain.pointer_near(3000, true).expect("peeks");
        assert!(matches!(peek.directive, Directive::Hide { y, peeking: true, .. } if y == 250.0));
        let out = brain.poke(4000).expect("comes out");
        assert_eq!(spot(&out).1, 250.0);
    }

    #[test]
    fn she_is_where_she_was_left_after_a_restart() {
        let mut brain = mate();
        brain.grab(1000, 800.0);
        brain.drop_at(2000, 500.0, 320.0);
        let mut back = Brain::restore(profiles().0, profiles().1, brain.snapshot()).unwrap();
        back.configure(false, false);
        let event = back.resume_after_absence(24 * 3_600_000);
        assert_eq!(spot(&event), (500.0, 320.0));
        assert!(event.say.is_none());
    }

    #[test]
    fn closing_the_stage_while_held_puts_her_back() {
        let mut brain = mate();
        brain.grab(1000, 800.0);
        brain.drop_at(2000, 500.0, 320.0);
        brain.grab(3000, 500.0);
        let event = brain.release_if_held(4000).expect("released");
        assert_eq!(spot(&event), (500.0, 320.0));
    }
}
