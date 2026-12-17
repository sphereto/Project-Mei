use super::*;

fn assert_close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not close to {b}");
}

// ---- shapes --------------------------------------------------------------------------------------

#[test]
fn circle_contains_and_distance() {
    let c = Shape::Circle {
        x: 10.0,
        y: 10.0,
        r: 5.0,
    };
    assert!(c.contains(10.0, 10.0));
    assert!(c.contains(15.0, 10.0)); // on the edge counts as inside
    assert!(!c.contains(15.1, 10.0));
    assert_close(c.distance(20.0, 10.0), 5.0);
}

#[test]
fn capsule_covers_the_segment_and_rounded_ends() {
    let c = Shape::Capsule {
        ax: 0.0,
        ay: 0.0,
        bx: 100.0,
        by: 0.0,
        r: 10.0,
    };
    assert!(c.contains(50.0, 9.0));
    assert!(!c.contains(50.0, 11.0));
    assert!(c.contains(-9.0, 0.0)); // rounded end
    assert!(!c.contains(-9.0, 9.0)); // beyond the round cap at the corner
    assert_close(c.distance(110.0, 0.0), 0.0);
    assert_close(c.distance(120.0, 0.0), 10.0);
}

#[test]
fn zero_length_capsule_behaves_like_a_circle() {
    let c = Shape::Capsule {
        ax: 5.0,
        ay: 5.0,
        bx: 5.0,
        by: 5.0,
        r: 2.0,
    };
    assert!(c.contains(6.0, 5.0));
    assert_close(c.distance(9.0, 5.0), 2.0);
}

#[test]
fn rect_distance_uses_the_nearest_edge_or_corner() {
    let r = Shape::Rect {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    };
    assert!(r.contains(5.0, 5.0));
    assert_close(r.distance(13.0, 5.0), 3.0);
    assert_close(r.distance(13.0, 14.0), 5.0); // 3-4-5 from the corner
}

#[test]
fn hit_map_finds_the_nearest_shape_and_handles_empty() {
    let map = HitMap::new(vec![
        Shape::Circle {
            x: 0.0,
            y: 0.0,
            r: 1.0,
        },
        Shape::Circle {
            x: 100.0,
            y: 0.0,
            r: 1.0,
        },
    ]);
    assert!(map.contains(0.5, 0.0));
    assert!(!map.contains(50.0, 0.0));
    assert_close(map.distance(90.0, 0.0), 9.0);
    assert!(HitMap::default().distance(1.0, 1.0).is_infinite());
    assert!(!HitMap::default().contains(0.0, 0.0));
}

#[test]
fn shapes_round_trip_through_the_json_the_renderer_sends() {
    let json = r#"[{"kind":"circle","x":1,"y":2,"r":3},
                   {"kind":"capsule","ax":0,"ay":0,"bx":1,"by":1,"r":2},
                   {"kind":"rect","x":0,"y":0,"w":4,"h":5}]"#;
    let shapes: Vec<Shape> = serde_json::from_str(json).unwrap();
    assert_eq!(shapes.len(), 3);
    assert_eq!(
        shapes[0],
        Shape::Circle {
            x: 1.0,
            y: 2.0,
            r: 3.0
        }
    );
}

// ---- click-through state machine -----------------------------------------------------------------

#[test]
fn starts_in_passthrough_and_ignores_the_cursor() {
    let s = ClickThrough::new();
    assert_eq!(s.mode(), Mode::Passthrough);
    assert!(s.ignores_cursor());
}

#[test]
fn entering_her_makes_the_window_interactive_once() {
    let mut s = ClickThrough::new();
    assert_eq!(s.update(0, false, false), None);
    assert_eq!(s.update(10, true, false), Some(false)); // flag changes: stop ignoring
    assert_eq!(s.update(20, true, false), None); // no change, no OS call
    assert_eq!(s.mode(), Mode::Interactive);
}

#[test]
fn leaving_waits_for_the_grace_period() {
    let mut s = ClickThrough::new();
    s.update(0, true, false);
    assert_eq!(s.update(100, false, false), None); // off her, timer starts at 100
    assert_eq!(s.update(249, false, false), None); // 149 ms: still interactive
    assert_eq!(s.update(250, false, false), Some(true)); // 150 ms: back to passthrough
    assert_eq!(s.mode(), Mode::Passthrough);
}

#[test]
fn coming_back_within_the_grace_period_cancels_the_timer() {
    let mut s = ClickThrough::new();
    s.update(0, true, false);
    s.update(100, false, false);
    s.update(200, true, false); // back on her
    // A later departure starts a fresh timer rather than inheriting the old one.
    assert_eq!(s.update(300, false, false), None);
    assert_eq!(s.update(440, false, false), None);
    assert_eq!(s.update(450, false, false), Some(true));
}

#[test]
fn pressing_on_her_engages_and_dragging_off_does_not_release() {
    let mut s = ClickThrough::new();
    s.update(0, true, false);
    assert_eq!(s.update(10, true, true), None);
    assert_eq!(s.mode(), Mode::Engaged);
    // Dragged far outside for a long time with the button held: still engaged and still interactive.
    assert_eq!(s.update(5_000, false, true), None);
    assert_eq!(s.mode(), Mode::Engaged);
    assert!(!s.ignores_cursor());
}

#[test]
fn releasing_off_her_goes_interactive_then_passthrough_after_the_grace() {
    let mut s = ClickThrough::new();
    s.update(0, true, false);
    s.update(10, true, true);
    s.update(5_000, false, true);
    assert_eq!(s.update(5_100, false, false), None); // released off her: grace starts
    assert_eq!(s.mode(), Mode::Interactive);
    assert_eq!(s.update(5_250, false, false), Some(true));
}

#[test]
fn releasing_on_her_stays_interactive() {
    let mut s = ClickThrough::new();
    s.update(0, true, false);
    s.update(10, true, true);
    assert_eq!(s.update(500, true, false), None);
    assert_eq!(s.mode(), Mode::Interactive);
}

#[test]
fn a_held_button_off_her_never_times_out_while_interactive() {
    // Button went down just as the cursor slid off: do not drop to passthrough mid-click.
    let mut s = ClickThrough::new();
    s.update(0, true, false);
    s.update(10, false, true);
    assert_eq!(s.update(10_000, false, true), None);
    assert_eq!(s.mode(), Mode::Interactive);
}

#[test]
fn no_flicker_when_the_cursor_jitters_on_an_edge() {
    let mut s = ClickThrough::new();
    let mut changes = 0;
    for step in 0..200 {
        let over = step % 2 == 0; // alternates every sample, 8 ms apart
        if s.update(step * 8, over, false).is_some() {
            changes += 1;
        }
    }
    assert_eq!(
        changes, 1,
        "should switch to interactive once and stay there"
    );
}

// ---- sampling and visibility ---------------------------------------------------------------------

#[test]
fn sampling_slows_down_with_distance_and_when_hidden() {
    assert_eq!(sample_interval_ms(0.0, Mode::Passthrough, false), 8);
    assert_eq!(sample_interval_ms(400.0, Mode::Passthrough, false), 33);
    assert_eq!(sample_interval_ms(2_000.0, Mode::Passthrough, false), 66);
    assert_eq!(sample_interval_ms(2_000.0, Mode::Interactive, false), 8);
    assert_eq!(sample_interval_ms(0.0, Mode::Passthrough, true), 500);
    assert_eq!(
        sample_interval_ms(f64::INFINITY, Mode::Passthrough, false),
        66
    );
}

#[test]
fn she_hides_under_fullscreen_apps_only() {
    assert!(!should_hide(ForegroundState::Normal));
    assert!(should_hide(ForegroundState::Fullscreen));
}
