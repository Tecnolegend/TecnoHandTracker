//! Plays landmark sequences through the engine, the way the camera would.

use tht_core::pose::{self, Shape};
use tht_core::{Action, Engine, Event, Hand, Hold, Output, Settings, Target, Vec2, landmark};

const FPS: f64 = 30.0;
const PALM: f32 = 0.15;

struct Player {
    engine: Engine,
    time: f64,
    log: Vec<Output>,
}

/// Wrist position that puts the pointing fingertip in the middle of the default area.
const CENTER: Vec2 = Vec2::new(0.6145, 0.66);

impl Player {
    fn new() -> Self {
        Self::with(Settings::default())
    }

    fn with(settings: Settings) -> Self {
        Self {
            engine: Engine::new(settings, 1080.0, 2400.0),
            time: 10.0,
            log: vec![],
        }
    }

    fn feed(&mut self, hand: Option<&Hand>) -> Output {
        self.time += 1.0 / FPS;
        let out = self.engine.process(hand, self.time);
        self.log.push(out);
        out
    }

    fn hold(&mut self, shape: Shape, at: Vec2, seconds: f64) -> Output {
        let hand = pose::hand(shape, at, PALM);
        let mut out = Output::default();
        for _ in 0..(seconds * FPS).round() as usize {
            out = self.feed(Some(&hand));
        }
        out
    }

    fn morph(&mut self, from: Shape, to: Shape, at: Vec2, frames: usize) {
        for i in 1..=frames {
            let points = pose::blend(from, to, i as f32 / frames as f32);
            self.feed(Some(&pose::place(&points, at, PALM)));
        }
    }

    fn slide(&mut self, shape: Shape, from: Vec2, to: Vec2, frames: usize) {
        for i in 1..=frames {
            let at = from.lerp(to, i as f32 / frames as f32);
            self.feed(Some(&pose::hand(shape, at, PALM)));
        }
    }

    fn lose(&mut self, seconds: f64) {
        for _ in 0..(seconds * FPS).round() as usize {
            self.feed(None);
        }
    }

    fn events(&self) -> Vec<Event> {
        self.log
            .iter()
            .map(|o| o.event)
            .filter(|e| *e != Event::None)
            .collect()
    }

    /// Events with repeated moves folded into one.
    fn story(&self) -> Vec<Event> {
        let mut events = self.events();
        events.dedup();
        events
    }
}

fn point(p: &mut Player) {
    p.hold(Shape::Point, CENTER, 0.5);
}

#[test]
fn pointing_moves_the_cursor_and_triggers_nothing() {
    let mut p = Player::new();
    point(&mut p);
    let start = p.log.last().unwrap().cursor;
    assert!(start.distance(Vec2::new(0.5, 0.5)) < 0.02, "{start:?}");
    p.slide(Shape::Point, CENTER, CENTER + Vec2::new(0.1, 0.0), 10);
    let end = p
        .hold(Shape::Point, CENTER + Vec2::new(0.1, 0.0), 0.5)
        .cursor;
    assert!(
        (end.x - 0.7).abs() < 0.02 && (end.y - 0.5).abs() < 0.02,
        "{end:?}"
    );
    assert_eq!(p.events(), []);
}

#[test]
fn every_corner_is_reachable() {
    for (dx, dy, corner) in [
        (-0.3, -0.3, (0.0, 0.0)),
        (0.3, -0.3, (1.0, 0.0)),
        (0.3, 0.3, (1.0, 1.0)),
        (-0.3, 0.3, (0.0, 1.0)),
    ] {
        let mut p = Player::new();
        let c = p.hold(Shape::Point, CENTER + Vec2::new(dx, dy), 1.0).cursor;
        assert_eq!((c.x, c.y), corner);
    }
}

#[test]
fn quick_pinch_is_one_tap_where_the_cursor_was() {
    let mut p = Player::new();
    point(&mut p);
    let aimed = p.log.last().unwrap().cursor;
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 0.1);
    p.morph(Shape::IndexPinch, Shape::Point, CENTER, 3);
    p.hold(Shape::Point, CENTER, 0.5);
    assert_eq!(p.events(), [Event::Tap]);
    let tap = p.log.iter().find(|o| o.event == Event::Tap).unwrap();
    // 0.05 of the width is about half an app icon.
    assert!(
        tap.cursor.distance(aimed) < 0.05,
        "aimed {aimed:?}, tapped {:?}",
        tap.cursor
    );
}

#[test]
fn held_pinch_presses_and_releases_in_place() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 1.0);
    p.morph(Shape::IndexPinch, Shape::Point, CENTER, 3);
    p.hold(Shape::Point, CENTER, 0.3);
    assert_eq!(p.events(), [Event::Down, Event::Up]);
    let at: Vec<_> = p
        .log
        .iter()
        .filter(|o| o.event != Event::None)
        .map(|o| o.cursor)
        .collect();
    assert_eq!(at[0], at[1]);
}

#[test]
fn pinch_and_move_drags() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 0.15);
    let to = CENTER + Vec2::new(0.0, -0.12);
    p.slide(Shape::IndexPinch, CENTER, to, 12);
    p.hold(Shape::IndexPinch, to, 0.3);
    p.morph(Shape::IndexPinch, Shape::Point, to, 3);
    assert_eq!(p.story(), [Event::Down, Event::Move, Event::Up]);
    let down = p.log.iter().find(|o| o.event == Event::Down).unwrap().touch;
    let up = p.log.iter().find(|o| o.event == Event::Up).unwrap().touch;
    // 0.12 of the image is 0.27 of the area height, less the movement that starts the drag.
    assert!((down.y - up.y - 0.22).abs() < 0.03, "{down:?} to {up:?}");
    assert!((down.x - up.x).abs() < 0.01);
}

#[test]
fn trembling_while_pressing_is_not_a_drag() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    for i in 0..30 {
        let d = if i % 2 == 0 { 0.003 } else { -0.003 };
        p.feed(Some(&pose::hand(
            Shape::IndexPinch,
            CENTER + Vec2::new(d, d),
            PALM,
        )));
    }
    assert_eq!(p.events(), [Event::Down]);
}

#[test]
fn single_frame_pinch_noise_is_ignored() {
    let mut p = Player::new();
    for _ in 0..5 {
        point(&mut p);
        p.feed(Some(&pose::hand(Shape::IndexPinch, CENTER, PALM)));
    }
    point(&mut p);
    assert_eq!(p.events(), []);
}

#[test]
fn wobbling_near_the_threshold_does_not_double_click() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    for i in 0..20 {
        // Distance swings between closed and slightly above the closing threshold.
        let t = if i % 2 == 0 { 1.0 } else { 0.78 };
        p.feed(Some(&pose::place(
            &pose::blend(Shape::Point, Shape::IndexPinch, t),
            CENTER,
            PALM,
        )));
    }
    p.morph(Shape::IndexPinch, Shape::Point, CENTER, 3);
    p.hold(Shape::Point, CENTER, 0.3);
    let downs = p
        .events()
        .iter()
        .filter(|e| matches!(e, Event::Down | Event::Tap))
        .count();
    assert_eq!(downs, 1, "{:?}", p.events());
}

/// Thumb on the finger of `grip`; the index finger is raised by `lift`, 0 to 1.
fn wheel(p: &mut Player, grip: Shape, lift: impl Fn(f64) -> f32, seconds: f64) {
    let (up, down) = (pose::points(grip), pose::points(Shape::IndexPinch));
    for i in 1..=(seconds * FPS).round() as usize {
        let mut points = up;
        for j in 5..=8 {
            points[j] = down[j].lerp(up[j], lift(i as f64 / FPS));
        }
        p.feed(Some(&pose::place(&points, CENTER, PALM)));
    }
}

fn ramp(from: f32, to: f32) -> impl Fn(f64) -> f32 {
    move |t| from + (to - from) * (t / 0.2).min(1.0) as f32
}

#[test]
fn a_still_thumb_and_middle_finger_do_nothing() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::MiddlePinch, CENTER, 4);
    p.hold(Shape::MiddlePinch, CENTER, 1.5);
    p.morph(Shape::MiddlePinch, Shape::Point, CENTER, 4);
    p.hold(Shape::Point, CENTER, 0.3);
    assert_eq!(p.events(), []);
}

fn directions(p: &Player) -> Vec<f32> {
    let ups = p.log.iter().filter(|o| o.event == Event::Up);
    ups.map(|o| o.fling.y.signum()).collect()
}

/// The way back is ignored, also after a rest, so a grip only ever scrolls one way.
#[test]
fn the_middle_finger_scrolls_down_and_the_ring_finger_up() {
    for (grip, way) in [(Shape::MiddlePinch, -1.0), (Shape::RingPinch, 1.0)] {
        let mut p = Player::new();
        point(&mut p);
        p.morph(Shape::Point, grip, CENTER, 4);
        p.hold(grip, CENTER, 0.3);
        for rest in [0.3, 0.3, 1.2, 0.3, 1.2] {
            wheel(&mut p, grip, ramp(1.0, 0.0), rest);
            wheel(&mut p, grip, ramp(0.0, 1.0), rest);
        }
        assert_eq!(directions(&p), [way; 5], "{grip:?}");
        assert_eq!(p.story().len(), 15, "nothing but strokes: {:?}", p.story());
    }
}

#[test]
fn changing_the_grip_changes_the_direction() {
    let mut p = Player::new();
    point(&mut p);
    let mut from = Shape::Point;
    for grip in [Shape::MiddlePinch, Shape::RingPinch, Shape::MiddlePinch] {
        p.morph(from, grip, CENTER, 6);
        p.hold(grip, CENTER, 0.25);
        wheel(&mut p, grip, ramp(1.0, 0.0), 0.3);
        wheel(&mut p, grip, ramp(0.0, 1.0), 0.3);
        from = grip;
    }
    assert_eq!(directions(&p), [-1.0, 1.0, -1.0]);
}

#[test]
fn a_hand_that_vanishes_while_scrolling_lifts_the_finger() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::MiddlePinch, CENTER, 4);
    p.hold(Shape::MiddlePinch, CENTER, 0.3);
    wheel(&mut p, Shape::MiddlePinch, ramp(1.0, 0.0), 0.12);
    assert!(p.events().contains(&Event::Down));
    p.lose(0.6);
    assert_eq!(p.events().last(), Some(&Event::Cancel));
}

#[test]
fn held_shapes_fire_once_after_their_time() {
    for (shape, seconds, action) in [
        (Shape::ThumbUp, 0.5, Action::Back),
        (Shape::Palm, 1.0, Action::Home),
        (Shape::Victory, 1.0, Action::Recents),
        (Shape::ThumbDown, 0.7, Action::Notifications),
        (Shape::Three, 0.7, Action::PlayPause),
        (Shape::Left, 0.5, Action::PreviousPage),
        (Shape::Right, 0.5, Action::NextPage),
    ] {
        let mut p = Player::new();
        point(&mut p);
        p.hold(shape, CENTER, seconds - 0.1);
        assert_eq!(p.events(), [], "{shape:?} too early");
        let mid = p.log.last().unwrap();
        assert!(mid.hold.is_some() && mid.hold_progress > 0.7 && mid.hold_progress < 1.0);
        p.hold(shape, CENTER, 2.5);
        assert_eq!(p.events(), [Event::Trigger(action)], "{shape:?}");
        point(&mut p);
        p.hold(shape, CENTER, seconds + 0.2);
        assert_eq!(p.events().len(), 2, "{shape:?} works again after release");
    }
}

#[test]
fn volume_goes_on_while_the_gesture_is_held() {
    for (shape, action) in [
        (Shape::Rock, Action::VolumeUp),
        (Shape::Call, Action::VolumeDown),
    ] {
        let mut p = Player::new();
        point(&mut p);
        p.hold(shape, CENTER, 0.6);
        assert_eq!(p.events(), [], "{shape:?} too early");
        p.hold(shape, CENTER, 0.5);
        assert_eq!(p.events(), [Event::Trigger(action)], "{shape:?}: one step");
        let still = p.log.last().unwrap().cursor;
        p.hold(shape, CENTER, 1.2);
        let steps = p.events();
        assert!((5..=8).contains(&steps.len()), "{shape:?}: {}", steps.len());
        assert!(steps.iter().all(|e| *e == Event::Trigger(action)));
        assert_eq!(p.log.last().unwrap().cursor, still);
        point(&mut p);
        assert_eq!(p.events().len(), steps.len(), "{shape:?} ends");
    }
}

/// The telephone is held at any slant, and from both sides of the hand.
#[test]
fn the_phone_sign_works_at_every_tilt() {
    let mut missed = vec![];
    for degrees in (-90..=90).step_by(10) {
        for mirrored in [false, true] {
            let (sin, cos) = (degrees as f32).to_radians().sin_cos();
            let points = pose::points(Shape::Call).map(|p| {
                let x = if mirrored { -p.x } else { p.x };
                Vec2::new(x * cos - p.y * sin, x * sin + p.y * cos)
            });
            let hand = pose::place(&points, CENTER, PALM);
            let mut p = Player::new();
            point(&mut p);
            for _ in 0..30 {
                p.feed(Some(&hand));
            }
            if p.events() != [Event::Trigger(Action::VolumeDown)] {
                missed.push((degrees, mirrored, p.events()));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

/// Fingers close in passing on the way to a sign. That may not count as a click or keep the sign from working.
#[test]
fn volume_signs_work_from_every_shape() {
    let mut wrong = vec![];
    for (to, action) in [
        (Shape::Call, Action::VolumeDown),
        (Shape::Rock, Action::VolumeUp),
    ] {
        for from in [Shape::Point, Shape::Palm, Shape::Fist, Shape::Victory] {
            for frames in [3, 6, 12] {
                let mut p = Player::new();
                point(&mut p);
                p.hold(from, CENTER, 0.3);
                p.morph(from, to, CENTER, frames);
                p.hold(to, CENTER, 1.0);
                if p.events() != [Event::Trigger(action)] {
                    wrong.push((from, to, frames, p.events()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Measured on a hand that leaves the picture: for a moment an open hand looks like three fingers.
#[test]
fn a_new_sign_has_to_be_there_when_it_fires() {
    let mut p = Player::new();
    point(&mut p);
    p.hold(Shape::Three, CENTER, 0.5);
    // Still similar enough to go on, but no longer the sign.
    for _ in 0..12 {
        let points = pose::blend(Shape::Three, Shape::Palm, 0.55);
        let hand = pose::place(&points, CENTER, PALM);
        assert_eq!(hand.pose(), None);
        p.feed(Some(&hand));
    }
    assert_eq!(p.events(), []);
}

#[test]
fn a_scroll_grip_is_not_one_of_the_signs() {
    for (from, to) in [
        (Shape::Point, Shape::RingPinch),
        (Shape::Point, Shape::MiddlePinch),
        (Shape::Point, Shape::IndexPinch),
    ] {
        for i in 0..=8 {
            let points = pose::blend(from, to, i as f32 / 8.0);
            let hand = pose::place(&points, CENTER, PALM);
            assert_eq!(hand.pose(), None, "{from:?} to {to:?}, {i} of 8");
        }
    }
}

#[test]
fn a_moving_open_hand_does_not_go_home() {
    let mut p = Player::new();
    point(&mut p);
    for i in 0..60 {
        let x = if (i / 10) % 2 == 0 {
            i % 10
        } else {
            10 - i % 10
        };
        p.feed(Some(&pose::hand(
            Shape::Palm,
            CENTER + Vec2::new(x as f32 * 0.02, 0.0),
            PALM,
        )));
    }
    assert_eq!(p.events(), []);
}

#[test]
fn a_flicker_does_not_restart_a_hold() {
    let mut p = Player::new();
    point(&mut p);
    p.hold(Shape::Palm, CENTER, 0.5);
    p.hold(Shape::Point, CENTER, 0.07);
    p.hold(Shape::Palm, CENTER, 0.5);
    assert_eq!(p.events(), [Event::Trigger(Action::Home)]);
}

#[test]
fn fist_pauses_and_resumes_and_nothing_else_works_in_between() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::Fist, CENTER, 5);
    p.hold(Shape::Fist, CENTER, 2.2);
    assert_eq!(p.events(), [Event::Trigger(Action::PauseResume)]);
    assert!(p.log.last().unwrap().paused && !p.log.last().unwrap().visible);

    p.hold(Shape::Point, CENTER, 0.5);
    p.hold(Shape::IndexPinch, CENTER, 0.5);
    p.hold(Shape::MiddlePinch, CENTER, 0.5);
    p.hold(Shape::ThumbUp, CENTER, 1.0);
    p.hold(Shape::Palm, CENTER, 1.5);
    assert_eq!(p.events().len(), 1);

    p.hold(Shape::Fist, CENTER, 2.2);
    assert_eq!(p.events().len(), 2);
    assert!(!p.log.last().unwrap().paused);
}

#[test]
fn closing_to_a_fist_from_a_pinch_does_not_click() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 3);
    p.hold(Shape::IndexPinch, CENTER, 0.07);
    p.hold(Shape::Fist, CENTER, 0.5);
    assert!(!p.events().contains(&Event::Tap), "{:?}", p.events());
}

#[test]
fn losing_the_hand_ends_a_drag_but_cancels_a_press() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.slide(Shape::IndexPinch, CENTER, CENTER + Vec2::new(0.1, 0.0), 10);
    p.lose(0.5);
    assert_eq!(p.story(), [Event::Down, Event::Move, Event::Up]);
    p.lose(0.6);
    assert!(!p.log.last().unwrap().visible);

    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 0.5);
    p.lose(0.5);
    assert_eq!(p.events(), [Event::Down, Event::Cancel]);
}

#[test]
fn a_short_dropout_changes_nothing() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.slide(Shape::IndexPinch, CENTER, CENTER + Vec2::new(0.1, 0.0), 10);
    p.lose(0.1);
    p.hold(Shape::IndexPinch, CENTER + Vec2::new(0.1, 0.0), 0.2);
    assert_eq!(p.story(), [Event::Down, Event::Move]);
}

#[test]
fn pausing_from_the_notification_cancels_a_press() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 0.5);
    assert_eq!(p.engine.set_paused(true), Event::Cancel);
    assert_eq!(p.engine.set_paused(true), Event::None);
}

#[test]
fn cursor_glides_after_a_click_instead_of_jumping() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    let to = CENTER + Vec2::new(0.1, 0.0);
    p.slide(Shape::IndexPinch, CENTER, to, 10);
    p.hold(Shape::IndexPinch, to, 0.2);
    let start = p.log.len();
    p.hold(Shape::Point, to, 1.0);
    let biggest = p.log[start - 1..]
        .windows(2)
        .map(|w| w[0].cursor.distance(w[1].cursor))
        .fold(0.0, f32::max);
    assert!(biggest < 0.08, "jumped {biggest}");
}

#[test]
fn remapped_and_disabled_gestures() {
    let mut s = Settings::default();
    s.mapping.palm = Action::Notifications;
    s.mapping.victory = Action::None;
    let mut p = Player::with(s);
    point(&mut p);
    let out = p.hold(Shape::Victory, CENTER, 1.5);
    assert_eq!(out.hold, None::<Hold>);
    p.hold(Shape::Palm, CENTER, 1.3);
    assert_eq!(p.events(), [Event::Trigger(Action::Notifications)]);
}

#[test]
fn repeated_or_reordered_timestamps_are_harmless() {
    let mut p = Player::new();
    point(&mut p);
    let hand = pose::hand(Shape::Palm, CENTER, PALM);
    for _ in 0..100 {
        assert_eq!(p.engine.process(Some(&hand), p.time).event, Event::None);
        assert_eq!(
            p.engine.process(Some(&hand), p.time - 1.0).event,
            Event::None
        );
    }
}

/// People pinch for about 0.3 s, and the hand moves a little while they do.
#[test]
fn an_unsteady_slow_click_is_still_a_tap() {
    let mut p = Player::new();
    point(&mut p);
    let aimed = p.log.last().unwrap().cursor;
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 5);
    let drift = CENTER + Vec2::new(0.012, 0.015);
    p.slide(Shape::IndexPinch, CENTER, drift, 8);
    p.morph(Shape::IndexPinch, Shape::Point, drift, 5);
    p.hold(Shape::Point, drift, 0.3);
    assert_eq!(p.events(), [Event::Tap]);
    let tap = p.log.iter().find(|o| o.event == Event::Tap).unwrap();
    assert!(tap.cursor.distance(aimed) < 0.01, "{:?}", tap.cursor);
}

/// Opening the fingers a little has to end scrolling at once and without a jump.
#[test]
fn a_small_opening_ends_a_drag() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    let to = CENTER + Vec2::new(0.0, -0.12);
    p.slide(Shape::IndexPinch, CENTER, to, 12);
    let end = p.hold(Shape::IndexPinch, to, 0.4).touch;
    let slightly = pose::blend(Shape::IndexPinch, Shape::Point, 0.27);
    assert!(pose::place(&slightly, to, PALM).index_pinch() < 0.4);
    for _ in 0..3 {
        p.feed(Some(&pose::place(&slightly, to, PALM)));
    }
    assert_eq!(p.story(), [Event::Down, Event::Move, Event::Up]);
    let up = p.log.iter().find(|o| o.event == Event::Up).unwrap();
    assert!(up.touch.distance(end) < 0.005, "{end:?} {:?}", up.touch);
    // Moving on with half-open fingers does not scroll.
    for i in 0..20 {
        let at = to + Vec2::new(0.0, i as f32 * 0.005);
        p.feed(Some(&pose::place(&slightly, at, PALM)));
    }
    assert_eq!(p.story().len(), 3, "{:?}", p.story());
}

/// A shape turned towards the camera, as the camera sees it and as it is in space.
fn tilted(shape: Shape, degrees: f32) -> Hand {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let points = pose::points(shape);
    let flat = points.map(|p| Vec2::new(p.x, p.y * cos));
    let space = points.map(|p| [p.x, p.y * cos, p.y * sin]);
    pose::place(&flat, CENTER, PALM).with_space(&space)
}

#[test]
fn shapes_are_recognized_when_the_hand_points_at_the_camera() {
    for degrees in [0.0, 30.0, 50.0, 65.0] {
        for (shape, action) in [
            (Shape::Palm, Action::Home),
            (Shape::Victory, Action::Recents),
        ] {
            let mut p = Player::new();
            for _ in 0..45 {
                p.feed(Some(&tilted(shape, degrees)));
            }
            assert_eq!(p.events(), [Event::Trigger(action)], "{shape:?} {degrees}");
        }
    }
}

/// From the front, one fingertip can hide the other although they are far apart.
#[test]
fn fingertips_in_front_of_each_other_are_not_a_pinch() {
    let points = pose::points(Shape::IndexPinch);
    let mut space = points.map(|p| [p.x, p.y, 0.0]);
    space[4][2] = 0.6;
    let hand = pose::place(&points, CENTER, PALM).with_space(&space);
    let mut p = Player::new();
    for _ in 0..30 {
        p.feed(Some(&hand));
    }
    assert_eq!(p.events(), []);
}

/// A fist wobbles, and while paused only 20 pictures per second are checked and some are missed.
#[test]
fn an_unsteady_fist_pauses_and_resumes() {
    let mut p = Player::new();
    point(&mut p);
    let hand = |i: usize| {
        // The index finger loosens now and then, and the whole hand drifts.
        let loose = if i % 7 < 3 { 0.25 } else { 0.0 };
        let at = CENTER + Vec2::new(i as f32 * 0.003, 0.0);
        pose::place(&pose::blend(Shape::Fist, Shape::Point, loose), at, PALM)
    };
    for i in 0..66 {
        p.feed((i % 9 != 0).then(|| hand(i)).as_ref());
    }
    assert_eq!(p.events(), [Event::Trigger(Action::PauseResume)]);
    p.hold(Shape::Point, CENTER, 0.6);
    for i in 0..50 {
        p.time += 1.0 / 20.0 - 1.0 / FPS;
        p.feed((i % 9 > 1).then(|| hand(i)).as_ref());
    }
    assert_eq!(p.events().len(), 2, "resumes");
    assert!(!p.log.last().unwrap().paused);
}

/// An open hand that points must not stick because it looks like the start of "Home".
#[test]
fn the_cursor_never_sticks_when_pointing_with_an_open_hand() {
    let mut p = Player::new();
    p.hold(Shape::Palm, CENTER, 0.2);
    let start = p.log.len();
    p.slide(Shape::Palm, CENTER, CENTER + Vec2::new(0.2, 0.0), 40);
    let stuck = p.log[start - 1..]
        .windows(2)
        .filter(|w| w[0].cursor.distance(w[1].cursor) < 0.001)
        .count();
    // A hand that starts to move counts as swaying for a moment.
    assert!(stuck <= 3, "{stuck} of 40 frames");
    assert_eq!(p.events(), []);
}

/// Without a pinch near, the thumb may move without stopping the cursor.
#[test]
fn a_moving_thumb_does_not_stop_the_cursor() {
    let mut p = Player::new();
    point(&mut p);
    let start = p.log.len();
    for i in 1..=20 {
        let t = i as f32 / 20.0;
        let points = pose::blend(Shape::Point, Shape::IndexPinch, t * 0.4);
        p.feed(Some(&pose::place(
            &points,
            CENTER + Vec2::new(t * 0.15, 0.0),
            PALM,
        )));
    }
    let stuck = p.log[start - 1..]
        .windows(2)
        .filter(|w| w[0].cursor.distance(w[1].cursor) < 0.001)
        .count();
    assert!(stuck <= 1, "{stuck} of 20 frames");
}

#[test]
fn the_cursor_stays_still_while_scrolling_and_carrying() {
    let mut p = Player::new();
    point(&mut p);
    let aimed = p.log.last().unwrap().cursor;
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    let start = p.log.len();
    p.slide(
        Shape::IndexPinch,
        CENTER,
        CENTER + Vec2::new(0.0, -0.12),
        12,
    );
    assert!(
        p.log[start..]
            .iter()
            .all(|o| o.cursor.distance(aimed) < 0.02)
    );
    assert!(p.log.last().unwrap().touch.distance(aimed) > 0.1);

    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 1.0);
    p.slide(
        Shape::IndexPinch,
        CENTER,
        CENTER + Vec2::new(0.0, -0.12),
        12,
    );
    let last = p.log.last().unwrap();
    assert!(last.cursor.distance(aimed) < 0.02 && last.touch.distance(aimed) > 0.1);
}

/// One quick flick has to turn the page, as in short video apps. Stopping first must not.
#[test]
fn a_flick_keeps_its_speed_and_a_stop_does_not() {
    let up = |p: &Player| *p.log.iter().find(|o| o.event == Event::Up).unwrap();
    let to = CENTER + Vec2::new(0.0, -0.1);
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 3);
    p.slide(Shape::IndexPinch, CENTER, to, 6);
    p.morph(Shape::IndexPinch, Shape::Point, to, 3);
    assert_eq!(p.story(), [Event::Down, Event::Move, Event::Up]);
    let fling = up(&p).fling;
    assert!(fling.y < -0.5 && fling.x.abs() < 0.1, "{fling:?}");

    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 3);
    p.slide(Shape::IndexPinch, CENTER, to, 6);
    p.hold(Shape::IndexPinch, to, 0.4);
    p.morph(Shape::IndexPinch, Shape::Point, to, 3);
    assert_eq!(up(&p).fling, Vec2::default());
}

/// Index pinch, then the hand moves by `by`, easing in and out like a real one, and lets go.
fn swipe(p: &mut Player, wait: f64, by: Vec2, seconds: f64) {
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, wait);
    let frames = (seconds * FPS).round() as usize;
    for i in 1..=frames {
        let t = i as f32 / frames as f32;
        let at = CENTER + by * (t * t * (3.0 - 2.0 * t));
        p.feed(Some(&pose::hand(Shape::IndexPinch, at, PALM)));
    }
    p.morph(Shape::IndexPinch, Shape::Point, CENTER + by, 3);
}

fn end(p: &Player) -> Output {
    *p.log
        .iter()
        .rfind(|o| o.event == Event::Up)
        .expect("an end")
}

/// Changing the home screen page. People slow down before they let go, and it still has to turn.
#[test]
fn a_side_swipe_turns_the_page() {
    for (seconds, by) in [(0.2, 0.1), (0.35, 0.12), (0.6, 0.15), (0.35, -0.12)] {
        let mut p = Player::new();
        point(&mut p);
        swipe(&mut p, 0.1, Vec2::new(by, by * 0.25), seconds);
        assert_eq!(
            p.story(),
            [Event::Down, Event::Move, Event::Up],
            "{seconds}"
        );
        let fling = end(&p).fling;
        assert!(fling.x * by.signum() > 1.0, "{seconds} s: {fling:?}");
        let down = p.log.iter().find(|o| o.event == Event::Down).unwrap().touch;
        let travel = end(&p).touch - down;
        assert!(travel.x.abs() > 0.2, "{seconds}: {travel:?}");
        // Slightly slanted, but the list or app drawer below must not react.
        assert_eq!((travel.y, fling.y), (0.0, 0.0), "{seconds}");
    }
}

/// Starting slowly must not become a long press, which edits the home screen.
#[test]
fn moving_slowly_is_a_swipe_and_not_a_long_press() {
    let mut p = Player::new();
    point(&mut p);
    let aimed = p.log.last().unwrap().cursor;
    swipe(&mut p, 0.2, Vec2::new(0.15, 0.0), 1.2);
    let down = p.log.iter().position(|o| o.event == Event::Down).unwrap();
    assert_eq!(p.log[down + 1].event, Event::Move, "moves at once");
    assert!(p.log[down].cursor.distance(aimed) < 0.03);
}

#[test]
fn the_cursor_stays_still_during_every_drag() {
    for wait in [0.1, 1.0] {
        let mut p = Player::new();
        point(&mut p);
        swipe(&mut p, wait, Vec2::new(0.12, 0.0), 0.4);
        let down = p.log.iter().position(|o| o.event == Event::Down).unwrap();
        let up = p.log.iter().rposition(|o| o.event == Event::Up).unwrap();
        let at = p.log[down].cursor;
        assert!(p.log[down..=up].iter().all(|o| o.cursor == at), "{wait}");
        let away = p.log[up].touch.distance(at);
        assert!(away > 0.12, "{wait}: {away}");
    }
}

/// After a drag the hand is somewhere else. The cursor must not fly there.
#[test]
fn the_cursor_does_not_jump_after_a_drag() {
    let by = Vec2::new(0.14, 0.0);
    let mut p = Player::new();
    point(&mut p);
    swipe(&mut p, 0.1, by, 0.4);
    let at = p.log.last().unwrap().cursor;
    p.hold(Shape::Point, CENTER + by, 1.0);
    let after = p.log.last().unwrap().cursor;
    assert!(after.distance(at) < 0.03, "{at:?} to {after:?}");
    // It still follows, and every edge stays reachable.
    for (dx, x) in [(-0.3, 0.0), (0.3, 1.0)] {
        p.slide(Shape::Point, CENTER, CENTER + Vec2::new(dx, 0.0), 15);
        let c = p
            .hold(Shape::Point, CENTER + Vec2::new(dx, 0.0), 1.0)
            .cursor;
        assert!((c.x - x).abs() < 0.01, "{c:?}");
    }
}

/// The detector sometimes sees the hand somewhere else for one picture.
#[test]
fn one_wrong_picture_does_not_move_the_cursor() {
    let mut p = Player::new();
    point(&mut p);
    let at = p.log.last().unwrap().cursor;
    for _ in 0..3 {
        p.feed(Some(&pose::hand(
            Shape::Point,
            CENTER + Vec2::new(-0.2, 0.1),
            PALM,
        )));
        p.hold(Shape::Point, CENTER, 0.3);
    }
    let farthest = p.log[15..]
        .iter()
        .map(|o| o.cursor.distance(at))
        .fold(0.0, f32::max);
    assert!(farthest < 0.02, "{farthest}");
}

/// Raising a hand, or lowering it, passes through all kinds of shapes.
#[test]
fn a_hand_that_just_appeared_does_nothing_yet() {
    for shape in [Shape::IndexPinch, Shape::Fist, Shape::ThumbUp] {
        for _ in 0..3 {
            let mut p = Player::new();
            p.hold(shape, CENTER, 0.25);
            p.lose(0.6);
            assert_eq!(p.events(), [], "{shape:?}");
        }
    }
    let mut p = Player::new();
    p.hold(Shape::IndexPinch, CENTER, 2.0);
    assert_eq!(p.events(), [], "the fingers were never apart");
}

/// In a relaxed hand the thumb slowly comes to rest near the index finger.
#[test]
fn relaxing_slowly_is_not_a_click() {
    let mut p = Player::new();
    let apart = |t| {
        pose::place(
            &pose::blend(Shape::Point, Shape::IndexPinch, t),
            CENTER,
            PALM,
        )
    };
    for i in 0..=150 {
        p.feed(Some(&apart(0.55 + 0.3 * i as f32 / 150.0)));
    }
    for _ in 0..60 {
        p.feed(Some(&apart(0.85)));
    }
    assert_eq!(p.events(), []);
}

/// A hand resting on the table or hanging down is open too.
#[test]
fn an_open_hand_that_does_not_point_up_is_not_home() {
    for turn in [90.0f32, 180.0, 270.0] {
        let (sin, cos) = turn.to_radians().sin_cos();
        let points = pose::points(Shape::Palm)
            .map(|p| Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos));
        let mut p = Player::new();
        for _ in 0..60 {
            p.feed(Some(&pose::place(&points, Vec2::new(0.5, 0.5), PALM)));
        }
        assert_eq!(p.events(), [], "{turn}");
    }
}

/// Moving the whole gripping hand, also towards the camera, is not a curl.
#[test]
fn moving_the_grip_does_not_scroll() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::MiddlePinch, CENTER, 5);
    for i in 0..150 {
        let a = i as f32 * 0.15;
        let at = CENTER + Vec2::new(a.sin() * 0.08, (a * 0.7).cos() * 0.08);
        let palm = PALM * (1.0 + 0.25 * (a * 0.5).sin());
        p.feed(Some(&pose::hand(Shape::MiddlePinch, at, palm)));
    }
    assert_eq!(p.events(), []);
}

/// While pointing, the thumb may lie near the middle finger. That looks like the grip for scrolling, and
/// once made the cursor stand still for as long as it lasted.
#[test]
fn a_grip_that_travels_is_pointing() {
    let away = CENTER + Vec2::new(0.12, -0.08);
    let mut p = Player::new();
    point(&mut p);
    let start = p.log.last().unwrap().cursor;
    p.morph(Shape::Point, Shape::MiddlePinch, CENTER, 4);
    let near = CENTER + Vec2::new(0.03, 0.0);
    p.slide(Shape::MiddlePinch, CENTER, near, 10);
    let still = p.log.last().unwrap().cursor;
    assert!(still.distance(start) < 0.05, "{start:?} {still:?}");
    p.slide(Shape::MiddlePinch, near, away, 10);
    let end = p.hold(Shape::MiddlePinch, away, 0.5).cursor;
    assert!(end.distance(start) > 0.2, "{start:?} {end:?}");
    assert_eq!(p.events(), []);
    // Made anew, the grip scrolls again.
    p.morph(Shape::MiddlePinch, Shape::Point, CENTER, 6);
    p.morph(Shape::Point, Shape::MiddlePinch, CENTER, 6);
    p.hold(Shape::MiddlePinch, CENTER, 0.3);
    wheel(&mut p, Shape::MiddlePinch, ramp(1.0, 0.0), 0.3);
    assert_eq!(directions(&p), [-1.0]);
}

/// Something covers the finger, or it is blurred, while the hand goes on.
#[test]
fn a_finger_hidden_for_a_moment_leaves_no_distance_behind() {
    let to = CENTER + Vec2::new(0.1, -0.1);
    let mut last = vec![];
    for hidden in [Shape::Point, Shape::Fist] {
        let mut p = Player::new();
        point(&mut p);
        let (a, b) = (CENTER.lerp(to, 0.3), CENTER.lerp(to, 0.9));
        p.slide(Shape::Point, CENTER, a, 4);
        p.slide(hidden, a, b, 5);
        p.slide(Shape::Point, b, to, 2);
        last.push(p.hold(Shape::Point, to, 0.35).cursor);
        assert_eq!(p.events(), []);
    }
    assert!(last[0].distance(last[1]) < 0.03, "{last:?}");
}

/// An app icon of 60 dp, `dx` screen widths right of the middle.
fn icon(dx: f32) -> Target {
    let half = Vec2::new(0.073, 0.073 * 1080.0 / 2400.0);
    let middle = Vec2::new(0.5 + dx, 0.5);
    Target {
        min: middle - half,
        max: middle + half,
    }
}

fn aiming(targets: &[Target]) -> Player {
    let settings = Settings {
        auto_aim: true,
        ..Settings::default()
    };
    let mut p = Player::with(settings);
    p.engine.set_targets(targets.iter().copied());
    p
}

#[test]
fn auto_aim_taps_the_middle_of_a_near_icon() {
    let target = icon(0.09);
    let mut p = aiming(&[target]);
    point(&mut p);
    let out = *p.log.last().unwrap();
    assert_eq!(out.target, Some(target));
    assert!(out.cursor.distance(Vec2::new(0.59, 0.5)) < 0.005, "{out:?}");
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 0.1);
    p.morph(Shape::IndexPinch, Shape::Point, CENTER, 3);
    p.hold(Shape::Point, CENTER, 0.5);
    assert_eq!(p.events(), [Event::Tap]);
    let tap = p.log.iter().find(|o| o.event == Event::Tap).unwrap();
    assert!(tap.touch.distance(Vec2::new(0.59, 0.5)) < 0.005, "{tap:?}");
}

#[test]
fn auto_aim_is_off_unless_switched_on() {
    let mut p = Player::new();
    p.engine.set_targets([icon(0.09)].into_iter());
    point(&mut p);
    let out = p.log.last().unwrap();
    assert_eq!(out.target, None);
    assert!(out.cursor.distance(Vec2::new(0.5, 0.5)) < 0.02);
    // Switching it off forgets what was on the screen.
    let mut p = aiming(&[icon(0.09)]);
    p.engine.set_settings(Settings::default());
    point(&mut p);
    assert_eq!(p.log.last().unwrap().target, None);
}

/// Moving along a row of icons reaches every one, and the cursor never gets stuck or shakes.
#[test]
fn auto_aim_lets_go_and_goes_on_to_the_next_icon() {
    let row = [icon(-0.4), icon(-0.2), icon(0.0), icon(0.2), icon(0.4)];
    let mut p = aiming(&row);
    let (from, to) = (CENTER - Vec2::new(0.2, 0.0), CENTER + Vec2::new(0.2, 0.0));
    p.hold(Shape::Point, from, 0.4);
    p.slide(Shape::Point, from, to, 90);
    let mut seen: Vec<_> = p.log.iter().filter_map(|o| o.target).collect();
    seen.dedup();
    assert_eq!(seen, row);
    let shown: Vec<_> = p.log.iter().filter(|o| o.visible).collect();
    let back = shown.windows(2).map(|w| w[0].cursor.x - w[1].cursor.x);
    assert!(back.fold(0.0, f32::max) < 0.002);
    // Crossing the screen quickly ignores what is on the way.
    let mut p = aiming(&row[1..4]);
    p.hold(Shape::Point, from, 0.4);
    let start = p.log.len();
    p.slide(Shape::Point, from, to, 7);
    assert!(p.log[start + 2..].iter().all(|o| o.target.is_none()));
}

#[test]
fn auto_aim_leaves_large_areas_and_scrolling_alone() {
    let page = Target {
        min: Vec2::new(0.0, 0.1),
        max: Vec2::new(1.0, 0.9),
    };
    let mut p = aiming(&[page]);
    point(&mut p);
    assert_eq!(p.log.last().unwrap().target, None);
    let mut p = aiming(&[icon(0.0)]);
    point(&mut p);
    swipe(&mut p, 0.1, Vec2::new(0.12, 0.0), 0.35);
    let moves = p.log.iter().filter(|o| o.event == Event::Move);
    assert!(moves.clone().count() > 3 && moves.clone().all(|o| o.target.is_none()));
}

/// A button inside a row that can be tapped too.
#[test]
fn auto_aim_prefers_the_smaller_of_two() {
    let row = Target {
        min: Vec2::new(0.0, 0.47),
        max: Vec2::new(1.0, 0.53),
    };
    let button = icon(0.01);
    for targets in [[row, button], [button, row]] {
        let mut p = aiming(&targets);
        point(&mut p);
        assert_eq!(p.log.last().unwrap().target, Some(button));
    }
}

/// Seen in a test video: pointing with an open hand froze the cursor for seconds.
#[test]
fn a_hold_that_has_fired_lets_the_cursor_move_again() {
    let mut p = Player::new();
    p.hold(Shape::Palm, CENTER, 1.6);
    assert_eq!(p.events().len(), 1);
    let before = p.log.last().unwrap().cursor;
    p.slide(Shape::Palm, CENTER, CENTER + Vec2::new(0.1, 0.0), 15);
    let after = *p.log.last().unwrap();
    assert!(after.cursor.x - before.x > 0.08, "{before:?} {after:?}");
    assert_eq!(p.events().len(), 1, "it must not fire twice");
}

#[test]
fn held_shapes_mean_nothing_while_calibrating() {
    let mut p = Player::new();
    p.engine.set_holds(false);
    p.hold(Shape::Palm, CENTER, 1.6);
    p.hold(Shape::Fist, CENTER, 2.6);
    assert_eq!(p.events(), []);
    assert!(p.log.iter().all(|o| o.hold.is_none()));
}

/// Poor light: the detector misses the hand for half a second.
#[test]
fn a_hand_missed_for_a_moment_neither_blinks_nor_jumps() {
    let mut p = Player::new();
    p.hold(Shape::Point, CENTER, 0.5);
    let before = p.log.last().unwrap().cursor;
    let from = p.log.len();
    p.lose(0.5);
    p.hold(Shape::Point, CENTER + Vec2::new(0.03, 0.0), 0.3);
    assert!(p.log[from..].iter().all(|o| o.visible));
    assert!(
        p.log[from..]
            .iter()
            .all(|o| o.cursor.distance(before) < 0.01)
    );
    p.lose(1.2);
    assert!(!p.log.last().unwrap().visible);
}

/// Plays a movement at 30 pictures per second to a detector that takes `late` pictures.
/// Every picture still moves the cursor at once. `at` gives the hand at a time in seconds.
fn play_late(p: &mut Player, late: usize, frames: usize, at: impl Fn(f64) -> Hand) {
    let begin = p.time;
    let when = |i: usize| begin + (i + 1) as f64 / FPS;
    let hand = |i: usize| at((i + 1) as f64 / FPS);
    for i in 0..frames {
        let (time, tip) = (when(i), hand(i).point(8));
        if let Some(out) = p.engine.follow(tip, time) {
            p.log.push(out);
        }
        if i >= late && i % late == 0 {
            let seen = i - late;
            let out = p
                .engine
                .process_late(Some(&hand(seen)), when(seen), Some((tip, time)));
            p.log.push(out);
        }
    }
    p.time = when(frames - 1);
}

#[test]
fn a_slow_detector_does_not_slow_the_cursor() {
    let at = |t: f64| {
        let x = (t * 4.0).sin() as f32 * 0.1;
        pose::hand(Shape::Point, CENTER + Vec2::new(x, 0.0), PALM)
    };
    let mut quick = Player::new();
    play_late(&mut quick, 1, 90, at);
    let mut slow = Player::new();
    play_late(&mut slow, 4, 90, at);
    let (a, b) = (quick.log.last().unwrap(), slow.log.last().unwrap());
    assert!(a.cursor.distance(b.cursor) < 0.02, "{a:?} {b:?}");
    let places = |p: &Player| {
        let mut all: Vec<_> = p.log.iter().map(|o| o.cursor.x.to_bits()).collect();
        all.dedup();
        all.len()
    };
    // It rests where the hand turns around.
    assert!(places(&slow) > 65, "{}", places(&slow));
}

#[test]
fn a_late_pinch_clicks_where_the_cursor_was_before_it() {
    let mut p = Player::new();
    p.hold(Shape::Point, CENTER, 1.0);
    let aimed = p.log.last().unwrap().cursor;
    // The fingers close within a tenth of a second, which moves the tip.
    play_late(&mut p, 3, 24, |t| {
        let closed = ((t - 0.2) / 0.1).clamp(0.0, 1.0) - ((t - 0.45) / 0.1).clamp(0.0, 1.0);
        let points = pose::blend(Shape::Point, Shape::IndexPinch, closed as f32);
        pose::place(&points, CENTER, PALM)
    });
    let tap = p.log.iter().find(|o| o.event == Event::Tap);
    let tap = tap.unwrap_or_else(|| panic!("{:?}", p.events()));
    assert!(tap.touch.distance(aimed) < 0.02, "{aimed:?} {tap:?}");
}

#[test]
fn a_drag_moves_with_every_picture_of_a_slow_detector() {
    let mut p = Player::new();
    p.hold(Shape::Point, CENTER, 1.0);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.hold(Shape::IndexPinch, CENTER, 0.2);
    let from = p.log.len();
    play_late(&mut p, 3, 45, |t| {
        let y = (t as f32 * 0.15).min(0.18);
        pose::hand(Shape::IndexPinch, CENTER - Vec2::new(0.0, y), PALM)
    });
    let moves: Vec<_> = p.log[from..]
        .iter()
        .filter(|o| o.event == Event::Move)
        .collect();
    assert!(moves.len() > 25, "{}", moves.len());
    let steps = moves.windows(2).map(|w| w[0].touch.y - w[1].touch.y);
    let longest = steps.fold(0.0, f32::max);
    assert!(longest < 0.05, "{longest}");
    assert!(moves[0].touch.y - moves.last().unwrap().touch.y > 0.15);
}

#[test]
fn following_does_nothing_without_a_hand_or_while_paused() {
    let mut p = Player::new();
    assert!(p.engine.follow(Vec2::new(0.5, 0.5), p.time).is_none());
    p.hold(Shape::Point, CENTER, 0.5);
    p.engine.set_paused(true);
    assert!(
        p.engine
            .follow(Vec2::new(0.5, 0.5), p.time + 0.02)
            .is_none()
    );
}

#[test]
fn a_hand_held_still_keeps_the_cursor_still() {
    let mut p = Player::new();
    p.hold(Shape::Point, CENTER, 1.0);
    let from = p.log.len();
    for i in 0..90 {
        // The natural sway and trembling of a hand in the air.
        let t = i as f32 / 30.0;
        let sway = Vec2::new((t * 2.1).sin(), (t * 1.7).sin()) * 0.0015;
        let shaking = Vec2::new((t * 55.0).sin(), (t * 50.0).cos()) * 0.0006;
        p.feed(Some(&pose::hand(
            Shape::Point,
            CENTER + sway + shaking,
            PALM,
        )));
    }
    let rest = p.log[from].cursor;
    let away = p.log[from..].iter().map(|o| o.cursor.distance(rest));
    let away = away.fold(0.0, f32::max);
    assert!(away < 0.004, "{away}");
    // A small but real movement still counts.
    p.slide(Shape::Point, CENTER, CENTER + Vec2::new(0.03, 0.0), 10);
    p.hold(Shape::Point, CENTER + Vec2::new(0.03, 0.0), 0.3);
    let way = p.log.last().unwrap().cursor.distance(rest);
    assert!(way > 0.03, "{way}");
}

/// One blurred picture looks like closing fingers. That stops the cursor, but only for a moment. It
/// once stood still for good, because the follower had used up the time the next step needed.
#[test]
fn one_wrong_picture_does_not_stop_the_cursor_for_good() {
    for late in [1, 2, 3] {
        let place = |t: f64| {
            let turn = t * std::f64::consts::TAU * 0.5;
            CENTER + Vec2::new(turn.sin() as f32, turn.cos() as f32) * 0.08
        };
        let play = |wrong: bool| {
            let mut p = Player::new();
            play_late(&mut p, late, 90, |t| {
                // Long enough to be seen by a detector that takes three pictures, once.
                let shape = if wrong && (1.0..1.0 + late as f64 / FPS).contains(&t) {
                    Shape::IndexPinch
                } else {
                    Shape::Point
                };
                pose::hand(shape, place(t), PALM)
            });
            p.log.last().unwrap().cursor
        };
        let (right, wrong) = (play(false), play(true));
        assert!(right.distance(wrong) < 0.08, "{late}: {right:?} {wrong:?}");
    }
}

/// The ring finger may stay near the thumb while the middle finger holds it.
#[test]
fn a_ring_finger_that_was_near_all_along_can_scroll_up() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::MiddlePinch, CENTER, 6);
    p.hold(Shape::MiddlePinch, CENTER, 0.25);
    wheel(&mut p, Shape::MiddlePinch, ramp(1.0, 0.0), 0.3);
    wheel(&mut p, Shape::MiddlePinch, ramp(0.0, 1.0), 0.3);
    // Straight from one finger to the other, without letting go in between.
    p.hold(Shape::RingPinch, CENTER, 0.5);
    wheel(&mut p, Shape::RingPinch, ramp(1.0, 0.0), 0.3);
    wheel(&mut p, Shape::RingPinch, ramp(0.0, 1.0), 0.3);
    assert_eq!(directions(&p), [-1.0, 1.0]);
}

/// Many people keep the ring finger down with the thumb when they show two fingers.
#[test]
fn two_fingers_count_although_the_thumb_holds_the_ring_finger() {
    let mut p = Player::new();
    let mut points = pose::points(Shape::Victory);
    points[landmark::RING_TIP] = points[landmark::RING_PIP] + Vec2::new(0.0, 0.12);
    points[landmark::THUMB_TIP] = points[landmark::RING_TIP] + Vec2::new(-0.12, 0.05);
    let hand = pose::place(&points, CENTER, PALM);
    assert_eq!(hand.pose(), Some(tht_core::Pose::Victory));
    assert!(hand.ring_pinch() < Settings::default().pinch);
    for _ in 0..45 {
        p.feed(Some(&hand));
    }
    assert_eq!(p.events(), [Event::Trigger(Action::Recents)]);
}

/// A hand upside down, as on a cup or a lap: straight fingers, but nobody points.
fn hanging(shape: Shape, at: Vec2) -> Hand {
    pose::place(&pose::points(shape).map(|p| p * -1.0), at, PALM)
}

#[test]
fn a_resting_hand_neither_shows_nor_moves_the_cursor() {
    let mut p = Player::new();
    for i in 0..60 {
        let at = CENTER + Vec2::new((i as f32 * 0.2).sin() * 0.1, -0.2);
        let hand = if i < 30 {
            hanging(Shape::Point, at)
        } else {
            pose::hand(Shape::IndexPinch, at, PALM)
        };
        p.feed(Some(&hand));
    }
    assert!(p.log.iter().all(|o| !o.visible));
    assert_eq!(p.events(), []);
}

#[test]
fn a_hand_seen_in_one_or_two_pictures_does_not_show_the_cursor() {
    let mut p = Player::new();
    for _ in 0..5 {
        p.hold(Shape::Point, CENTER, 2.0 / FPS);
        p.lose(0.5);
    }
    assert!(p.log.iter().all(|o| !o.visible));
    assert!(p.hold(Shape::Point, CENTER, 0.1).visible);
}

#[test]
fn bending_the_finger_stops_the_cursor_and_then_hides_it() {
    let mut p = Player::new();
    point(&mut p);
    let before = p.log.last().unwrap().cursor;
    let still = |i: usize| CENTER + Vec2::new(i as f32 * 0.004, 0.0);
    // Shapes with a bent index finger that are no gesture.
    let bent = pose::blend(Shape::Point, Shape::Fist, 0.45);
    for i in 0..45 {
        let out = p.feed(Some(&pose::place(&bent, still(i), PALM)));
        assert!(out.cursor.distance(before) < 0.03, "{i} {:?}", out.cursor);
    }
    assert!(!p.log.last().unwrap().visible);
    let again = p.hold(Shape::Point, CENTER, 0.3);
    assert!(again.visible && again.cursor.distance(before) < 0.02);
    assert_eq!(p.events(), []);
}

#[test]
fn between_detections_a_resting_hand_does_not_move_the_cursor() {
    let mut p = Player::new();
    p.feed(Some(&hanging(Shape::Point, CENTER)));
    for i in 1..5 {
        let tip = Vec2::new(0.5 + i as f32 * 0.02, 0.4);
        assert!(p.engine.follow(tip, p.time + i as f64 * 0.01).is_none());
    }
}

#[test]
fn after_a_fist_the_cursor_is_at_the_finger_again() {
    let mut p = Player::new();
    point(&mut p);
    p.hold(Shape::Fist, CENTER, 1.2);
    // Not long enough to pause. Meanwhile the hand sank.
    let low = CENTER + Vec2::new(0.0, 0.1);
    let out = p.hold(Shape::Point, low, 0.4);
    let mut fresh = Player::new();
    let wanted = fresh.hold(Shape::Point, low, 0.5).cursor;
    assert!(
        out.visible && out.cursor.distance(wanted) < 0.03,
        "{out:?} {wanted:?}"
    );
    assert_eq!(p.events(), []);
}

#[test]
fn a_hand_raised_in_the_scroll_grip_scrolls_without_pointing_first() {
    let mut p = Player::new();
    wheel(&mut p, Shape::MiddlePinch, ramp(1.0, 1.0), 0.5);
    wheel(&mut p, Shape::MiddlePinch, ramp(1.0, 0.4), 0.2);
    assert!(p.events().contains(&Event::Down), "{:?}", p.story());
}

/// Measured on filmed clicks: thumb and index finger sink by a third of a palm while they are
/// together, and the hand itself hardly moves.
#[test]
fn a_click_near_the_camera_is_not_a_drag() {
    for frames in [6, 16] {
        let mut p = Player::new();
        let palm = 0.3;
        let at = CENTER + Vec2::new(0.0, 0.2);
        let open = pose::place(&pose::points(Shape::Point), at, palm);
        for _ in 0..15 {
            p.feed(Some(&open));
        }
        for i in 1..=4 {
            let points = pose::blend(Shape::Point, Shape::IndexPinch, i as f32 / 4.0);
            p.feed(Some(&pose::place(&points, at, palm)));
        }
        for i in 1..=frames {
            let t = i as f32 / frames as f32;
            let mut points = pose::points(Shape::IndexPinch);
            for j in [3, 4, 7, 8] {
                points[j] = points[j] + Vec2::new(0.1, 0.35) * t;
            }
            p.feed(Some(&pose::place(
                &points,
                at + Vec2::new(0.0, 0.03) * t,
                palm,
            )));
        }
        for _ in 0..10 {
            p.feed(Some(&open));
        }
        assert_eq!(p.story(), [Event::Tap], "{frames}");
    }
}

/// A hand in space whose index finger is bent by `curl` degrees and whose thumb touches the middle
/// finger (`grip` 1) or ring finger (2), which is bent by `fold`. `tilt` leans it to the camera.
fn gripping(curl: f32, grip: usize, fold: f32, tilt: f32) -> Hand {
    let mut s = [[0.0f32; 3]; 21];
    let knuckles = [(-0.25, -0.95), (0.0, -1.0), (0.2, -0.93), (0.38, -0.82)];
    for (f, (x, y)) in knuckles.into_iter().enumerate() {
        let bend = if f == 0 {
            [curl * 0.6, curl, curl * 0.6]
        } else if f == grip {
            [fold, fold, fold * 0.4]
        } else {
            [20.0, 20.0, 10.0]
        };
        let (mut at, mut angle) = ([x, y, 0.0], 0.0f32);
        s[5 + f * 4] = at;
        for (j, long) in [0.45, 0.28, 0.22].into_iter().enumerate() {
            angle += bend[j].to_radians();
            at = [
                at[0],
                at[1] - angle.cos() * long,
                at[2] - angle.sin() * long,
            ];
            s[6 + f * 4 + j] = at;
        }
    }
    let tip = s[8 + grip * 4];
    let thumb = [tip[0] - 0.06, tip[1] + 0.06, tip[2] + 0.02];
    for (j, share) in [0.3, 0.55, 0.8, 1.0].into_iter().enumerate() {
        s[1 + j] = thumb.map(|v| v * share);
    }
    let (sin, cos) = tilt.to_radians().sin_cos();
    let space = s.map(|[x, y, z]| [x, y * cos - z * sin, y * sin + z * cos].map(|v| v * 0.09));
    let points = space.map(|[x, y, _]| Vec2::new(0.5 + x * 2.0, 0.6 + y * 2.0));
    Hand::from_camera(&points, 1000.0, 1000.0, tht_core::Rotation::Deg0, false).with_space(&space)
}

/// A hand in daily use, unlike in the first films: the gripping finger is bent and the
/// hand leans forwards or backwards. The app then did not scroll at all.
#[test]
fn a_bent_or_tilted_hand_scrolls_too() {
    for (grip, sign) in [(1, -1.0), (2, 1.0)] {
        for (fold, tilt, pinch) in [
            (45.0, 0.0, 0.27),
            (65.0, 0.0, 0.27),
            (45.0, 30.0, 0.27),
            (45.0, -30.0, 0.27),
            (45.0, 0.0, 0.15),
        ] {
            let mut p = Player::with(Settings {
                pinch,
                ..Settings::default()
            });
            point(&mut p);
            for i in 0..150 {
                let t = i as f64 / 30.0;
                // Five strokes, one per second.
                let curl = ((t % 1.0 - 0.5) / 0.4 * std::f64::consts::PI)
                    .sin()
                    .max(0.0);
                let curl = if t % 1.0 > 0.5 {
                    curl as f32 * 50.0
                } else {
                    0.0
                };
                p.feed(Some(&gripping(curl, grip, fold, tilt)));
            }
            let up = directions(&p);
            assert_eq!(
                up.len(),
                5,
                "grip {grip} fold {fold} tilt {tilt} pinch {pinch}"
            );
            assert!(up.iter().all(|d| d * sign > 0.0), "{up:?}");
        }
    }
}

/// Half closed like a relaxed hand: all fingertips are near the thumb.
fn claw() -> Hand {
    let mut points = pose::points(Shape::IndexPinch);
    let index = points[8];
    for (tip, by) in [(12, 0.07), (16, 0.13), (20, 0.2)] {
        points[tip] = index + Vec2::new(by, -0.02);
        points[tip - 1] = points[tip] + Vec2::new(0.02, -0.12);
    }
    pose::place(&points, CENTER, PALM)
}

/// Filmed: the hand relaxed between two gestures and the app held a drag for 3 seconds.
#[test]
fn a_relaxed_hand_neither_clicks_nor_drags() {
    let mut p = Player::new();
    point(&mut p);
    for _ in 0..45 {
        p.feed(Some(&claw()));
    }
    p.hold(Shape::Point, CENTER, 0.3);
    assert_eq!(p.events(), []);
}

#[test]
fn a_drag_ends_when_the_hand_relaxes_or_closes() {
    let to = CENTER + Vec2::new(0.0, -0.12);
    for relaxed in [Some(claw()), None] {
        let mut p = Player::new();
        point(&mut p);
        p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
        p.slide(Shape::IndexPinch, CENTER, to, 12);
        for _ in 0..8 {
            match &relaxed {
                Some(hand) => p.feed(Some(hand)),
                None => p.feed(Some(&pose::hand(Shape::Fist, to, PALM))),
            };
        }
        assert_eq!(p.story(), [Event::Down, Event::Move, Event::Up]);
    }
}

/// The limit must not follow fingers that open slowly.
#[test]
fn opening_slowly_ends_a_drag() {
    let to = CENTER + Vec2::new(0.0, -0.12);
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
    p.slide(Shape::IndexPinch, CENTER, to, 12);
    let gap = |t: f32| pose::place(&pose::blend(Shape::IndexPinch, Shape::Point, t), to, PALM);
    let open = (0..100).map(|i| i as f32 / 100.0);
    let last = open
        .into_iter()
        .find(|t| gap(*t).index_pinch() > 0.33)
        .unwrap();
    for i in 0..90 {
        p.feed(Some(&gap(last * (i as f32 / 60.0).min(1.0))));
    }
    assert_eq!(p.story(), [Event::Down, Event::Move, Event::Up]);
}

/// Drags go in every direction, also in a circle, not only up and sideways.
#[test]
fn a_drag_follows_the_hand_in_a_circle() {
    for (first, then) in [((0.0, -1.0), (1.0, 0.0)), ((1.0, 0.0), (0.0, 1.0))] {
        let at = |i: usize| {
            // A line first, which starts as a swipe, then a full circle.
            let line = 0.1 * (i as f32 / 10.0).min(1.0);
            let turn = (i.saturating_sub(10) as f32 / 60.0).min(1.0) * std::f32::consts::TAU;
            let (sin, cos) = turn.sin_cos();
            let (a, b) = (line + 0.07 * sin, 0.07 * (1.0 - cos));
            CENTER + Vec2::new(first.0 * a + then.0 * b, first.1 * a + then.1 * b)
        };
        let mut p = Player::new();
        point(&mut p);
        p.morph(Shape::Point, Shape::IndexPinch, CENTER, 4);
        let from = p.log.len();
        for i in 0..80 {
            p.feed(Some(&pose::hand(Shape::IndexPinch, at(i), PALM)));
        }
        let moves = || p.log[from + 20..].iter().filter(|o| o.event == Event::Move);
        let range = |f: fn(&Output) -> f32| {
            moves().map(f).fold(f32::MIN, f32::max) - moves().map(f).fold(f32::MAX, f32::min)
        };
        let (wide, high) = (range(|o| o.touch.x), range(|o| o.touch.y));
        assert!(wide > 0.15 && high > 0.2, "{first:?}: {wide} x {high}");
    }
}

/// Thirty degrees off is meant to be slanted.
#[test]
fn a_slanted_drag_goes_slanted() {
    let mut p = Player::new();
    point(&mut p);
    swipe(&mut p, 0.1, Vec2::new(0.12, -0.09), 0.5);
    let down = p.log.iter().find(|o| o.event == Event::Down).unwrap().touch;
    let by = end(&p).touch - down;
    assert!(by.x > 0.1 && by.y < -0.08, "{by:?}");
}

/// Pointing the way a quarter of all people do: the thumb rests on the bent middle finger.
fn thumb_on_middle(at: Vec2) -> Hand {
    let mut points = pose::points(Shape::Point);
    for (i, x, y) in [
        (landmark::MIDDLE_PIP, 0.0, -1.32),
        (11, -0.05, -1.2),
        (landmark::MIDDLE_TIP, -0.05, -1.08),
        (2, -0.45, -0.52),
        (3, -0.35, -0.85),
        (landmark::THUMB_TIP, -0.12, -1.05),
    ] {
        points[i] = Vec2::new(x, y);
    }
    pose::place(&points, at, PALM)
}

/// The app took this for the grip for scrolling, and the cursor stood still or scrolled by itself.
#[test]
fn a_thumb_that_rests_on_the_middle_finger_still_points() {
    let mut p = Player::new();
    for _ in 0..20 {
        p.feed(Some(&thumb_on_middle(CENTER)));
    }
    let start = p.log.last().unwrap().cursor;
    for i in 0..40 {
        let far = (i as f32 / 15.0).min(1.0) * 0.07;
        let out = p.feed(Some(&thumb_on_middle(CENTER + Vec2::new(far, 0.0))));
        assert_eq!(out.grip, None);
    }
    let end = p.log.last().unwrap().cursor;
    assert!(end.x - start.x > 0.1, "{start:?} {end:?}");
    assert_eq!(p.events(), []);
}

/// After scrolling the hand points again, and the thumb never leaves the middle finger.
#[test]
fn a_scroll_grip_that_bends_to_pointing_lets_go() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::MiddlePinch, CENTER, 4);
    assert!(p.hold(Shape::MiddlePinch, CENTER, 0.4).grip.is_some());
    for _ in 0..15 {
        p.feed(Some(&thumb_on_middle(CENTER)));
    }
    assert_eq!(p.log.last().unwrap().grip, None);
    assert_eq!(p.events(), []);
}

/// People point with the thumb out. Leaning the hand to reach an edge must not turn the page.
#[test]
fn pointing_with_the_thumb_out_never_turns_the_page() {
    for degrees in [-45.0f32, -30.0, 0.0, 30.0, 45.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let points = pose::points(Shape::Point)
            .map(|p| Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos));
        let mut p = Player::new();
        for _ in 0..60 {
            p.feed(Some(&pose::place(&points, CENTER, PALM)));
        }
        assert_eq!(p.events(), [], "{degrees}");
        assert!(p.log.last().unwrap().visible, "{degrees}");
    }
}

#[test]
fn the_cursor_stands_still_while_the_page_turns() {
    let mut p = Player::new();
    point(&mut p);
    p.morph(Shape::Point, Shape::Right, CENTER, 5);
    let before = p.log.last().unwrap().cursor;
    p.hold(Shape::Right, CENTER, 0.8);
    assert_eq!(p.events(), [Event::Trigger(Action::NextPage)]);
    assert!(p.log.last().unwrap().cursor.distance(before) < 0.01);
}

/// Filmed hands that point at something sway by 20 to 45 pixels of a 720 pixel wide screen within a second.
fn sway(i: usize) -> Vec2 {
    let wave =
        |turns: f32, shift: f32| (std::f32::consts::TAU * (turns * i as f32 / 30.0 + shift)).sin();
    let sideways = 9.0 * wave(0.31, 0.1) + 5.0 * wave(0.83, 0.4) + 1.3 * wave(9.7, 0.2);
    let upright = 13.0 * wave(0.23, 0.6) + 8.0 * wave(0.71, 0.3) + 2.3 * wave(11.3, 0.7);
    // From the screen back to the camera picture.
    let area = Settings::default().active_area();
    Vec2::new(
        sideways / 720.0 * (area.right - area.left),
        upright / 1600.0 * (area.bottom - area.top),
    )
}

/// Reported from the phone: the cursor shakes although the hand is held still.
#[test]
fn the_cursor_rests_while_a_still_hand_sways() {
    let mut p = Player::new();
    p.hold(Shape::Point, CENTER, 0.5);
    let start = p.log.len();
    for i in 0..300 {
        p.feed(Some(&pose::hand(
            Shape::Point,
            CENTER + sway(i) - sway(0),
            PALM,
        )));
    }
    let cursors: Vec<_> = p.log[start..].iter().map(|o| o.cursor).collect();
    let mut ranges: Vec<f32> = cursors
        .windows(30)
        .map(|w| {
            let y = w.iter().map(|c| c.y * 1600.0);
            y.clone().fold(f32::MIN, f32::max) - y.fold(f32::MAX, f32::min)
        })
        .collect();
    ranges.sort_by(f32::total_cmp);
    println!(
        "{} px, at most {} px",
        ranges[ranges.len() / 2],
        ranges[ranges.len() - 1]
    );
    assert!(ranges[ranges.len() / 2] < 5.0);
    assert!(ranges[ranges.len() - 1] < 10.0);
}

/// A steady cursor must still go where the hand goes, and stay there.
#[test]
fn a_small_movement_arrives() {
    let mut p = Player::new();
    p.hold(Shape::Point, CENTER, 0.5);
    let from = p.log.last().unwrap().cursor;
    let to = CENTER + Vec2::new(60.0 / 720.0 * 0.5, 0.0);
    p.slide(Shape::Point, CENTER, to, 12);
    p.hold(Shape::Point, to, 0.3);
    let way = (p.log.last().unwrap().cursor.x - from.x) * 720.0;
    assert!(way > 45.0, "{way} of 60 px");
}

/// The points of a hand are wrong for one picture now and then, mostly in poor light.
#[test]
fn one_wrong_picture_does_not_move_a_resting_cursor() {
    let mut p = Player::new();
    p.hold(Shape::Point, CENTER, 1.0);
    let rest = p.log.last().unwrap().cursor;
    let start = p.log.len();
    for i in 0..60 {
        let off = if i % 20 == 10 { 0.05 } else { 0.0 };
        p.feed(Some(&pose::hand(
            Shape::Point,
            CENTER + Vec2::new(off, -off),
            PALM,
        )));
    }
    let far = p.log[start..].iter().map(|o| o.cursor.distance(rest));
    assert!(far.fold(0.0, f32::max) < 0.005);
    // But a hand that is really somewhere else is followed with the next picture.
    p.hold(Shape::Point, CENTER + Vec2::new(0.05, 0.0), 0.1);
    assert!(p.log.last().unwrap().cursor.x - rest.x > 0.07);
}
