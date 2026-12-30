//! A hard test for everything between camera and cursor. It plays the scenes of [`scene`] in the
//! order and at the times a camera would deliver them: while the detector is busy, more pictures
//! come in and only the follower sees them. A slower detector therefore gives a worse cursor, as on
//! the phone. What the detector needs is measured by whoever calls it.

pub mod person;
pub mod scene;

use person::{Person, Task};
use scene::{BASIC, Extra, FPS, HARD, HEIGHT, Move, Painter, SCENES, Shape, WIDTH};
use serde::{Deserialize, Serialize};
use std::time::Instant;
use tht_core::flow::Follower;
use tht_core::grain::Picture;
use tht_core::landmark::{COUNT, INDEX_TIP, MIDDLE_MCP, WRIST};
use tht_core::{Action, Engine, Event, Hand, Output, Rotation, Settings, Vec2};

/// The screen the results are given for, in pixels.
const SCREEN: Vec2 = Vec2::new(720.0, 1600.0);
/// A fingertip this near, in palm lengths, counts as found exactly.
const EXACT: f32 = 0.05;
/// A cursor this near, in pixels, is on the app icon the finger points at.
const ICON: f32 = 55.0;
const SMALL_BUTTON: f32 = 28.0;
/// The fingertip is judged with ten limits, from 1 % to 10 % of a palm, as in tests of vision
/// models. Hardly being right counts little then.
const LIMITS: u32 = 10;
/// Points this far off on average, in palm lengths, are not the hand.
const ELSEWHERE: f32 = 0.6;

/// What the caller has to do next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    /// Find the hand in [`Run::picture`] and call [`Run::detected`].
    Detect,
    /// The detector would still be busy.
    Wait,
    Done,
}

/// Points as shares of the picture, then in space.
pub type Points = ([Vec2; COUNT], [[f32; 3]; COUNT]);

struct Pending {
    hand: Option<Points>,
    taken: f64,
    ready: f64,
}

/// See [`BASIC`] and [`HARD`].
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Level {
    #[default]
    Basic,
    Hard,
    Task,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Result {
    pub name: String,
    pub level: Level,
    /// Pictures the detector got, and those with a hand.
    pub looked: u32,
    pub there: u32,
    pub found: u32,
    /// Found where there was none, or somewhere else.
    pub wrong: u32,
    pub exact: u32,
    /// How many of the [`LIMITS`] were kept, in all pictures together: by the fingertip, and by the
    /// average point of the hand.
    pub tip_limits: u32,
    pub hand_limits: f32,
    pub task: Option<Task>,
    /// Fingertip, in percent of a palm.
    pub tip_median: f32,
    pub tip_p95: f32,
    /// Distance from the cursor to where the finger points, in pixels.
    pub cursor_median: f32,
    pub cursor_p95: f32,
    /// Sudden changes of the cursor that the finger did not make, in pixels.
    pub jerk_p95: f32,
    pub watched: u32,
    pub on_icon: u32,
    /// The gesture of this scene, if it has one, and how long it took in seconds.
    pub gesture: Option<bool>,
    pub gesture_after: f32,
    /// Taps and gestures nobody made.
    pub false_actions: u32,
    pub detect_ms: Vec<f32>,
    pub follow_ms: Vec<f32>,
}

/// A cursor position on its way to the screen.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// When it was ready, and when the picture was taken that it belongs to.
    pub ready: f64,
    pub taken: f64,
    pub cursor: Vec2,
}

pub struct Run {
    samples: Vec<Sample>,
    painter: Painter,
    scene: scene::Scene,
    picture: Vec<u8>,
    count: usize,
    engine: Engine,
    follower: Follower,
    pending: Option<Pending>,
    cursor: Option<Vec2>,
    /// The last cursors and the places they should have had.
    path: Vec<(Vec2, Vec2)>,
    tips: Vec<f32>,
    off: Vec<f32>,
    jerks: Vec<f32>,
    person: Option<Person>,
    result: Result,
}

fn upright(p: Vec2) -> Vec2 {
    Rotation::Deg0.upright(Vec2::new(p.x / WIDTH as f32, p.y / HEIGHT as f32), true)
}

fn person(scene: usize) -> Person {
    let small = SCENES[scene].name.starts_with("Tap small");
    let radius = if small { SMALL_BUTTON } else { ICON };
    Person::new(scene as u32 + 1, SCREEN, radius)
}

/// Where the fingertip has to be in the picture to point there on the screen.
fn pointing_at(screen: Vec2) -> Vec2 {
    let settings = Settings::default();
    let map = |p: Vec2| {
        let p = settings.active_area().map(upright(p), settings.sensitivity);
        Vec2::new(p.x * SCREEN.x, p.y * SCREEN.y)
    };
    // The mapping is straight, so two points say everything.
    let end = Vec2::new(WIDTH as f32, HEIGHT as f32);
    let (a, b) = (map(Vec2::default()), map(end));
    Vec2::new(
        (screen.x - a.x) / (b.x - a.x) * end.x,
        (screen.y - a.y) / (b.y - a.y) * end.y,
    )
}

fn limits(off: f32) -> u32 {
    (1..=LIMITS).filter(|l| off < *l as f32 * 0.01).count() as u32
}

impl Run {
    pub fn new(scene: usize) -> Self {
        let level = match scene {
            n if n < BASIC => Level::Basic,
            n if n < BASIC + HARD => Level::Hard,
            _ => Level::Task,
        };
        let number = scene;
        let scene = SCENES[scene];
        Self {
            samples: Vec::new(),
            painter: Painter::new(scene),
            scene,
            picture: vec![0; WIDTH * HEIGHT * 4],
            count: 0,
            engine: Engine::new(Settings::default(), SCREEN.x, SCREEN.y),
            follower: Follower::default(),
            pending: None,
            cursor: None,
            path: Vec::new(),
            tips: Vec::new(),
            off: Vec::new(),
            jerks: Vec::new(),
            person: matches!(scene.moves, Move::Free).then(|| person(number)),
            result: Result {
                name: scene.name.into(),
                level,
                ..Default::default()
            },
        }
    }

    /// The newest one, RGBA without padding.
    pub fn picture(&self) -> &[u8] {
        &self.picture
    }

    /// When it was taken, in seconds.
    pub fn time(&self) -> f64 {
        self.count as f64 / FPS
    }

    /// Goes on to the next picture.
    pub fn go_on(&mut self) -> Next {
        let time = (self.count + 1) as f64 / FPS;
        self.deliver(time);
        if self.count > 0 {
            self.watch(self.count - 1);
        }
        if self.count == self.scene.pictures {
            return Next::Done;
        }
        if let Some(person) = &mut self.person {
            let hand = person.step(self.cursor);
            self.painter.put(pointing_at(hand));
        }
        self.painter.paint(self.count, &mut self.picture);
        self.count += 1;
        let from = Instant::now();
        let picture = Picture::new(&self.picture, WIDTH, HEIGHT, WIDTH * 4).expect("right size");
        let tip = self.follower.picture(picture, time);
        let out = tip.and_then(|tip| self.engine.follow(upright(tip), time));
        self.result
            .follow_ms
            .push(from.elapsed().as_secs_f32() * 1000.0);
        if let Some(out) = out {
            self.take(&out, time);
        }
        if self.pending.is_none() {
            Next::Detect
        } else {
            Next::Wait
        }
    }

    /// The answer for [`Run::picture`], and how long it took.
    pub fn detected(&mut self, hand: Option<Points>, seconds: f64) {
        let n = self.count - 1;
        let r = &mut self.result;
        r.looked += 1;
        r.detect_ms.push(seconds as f32 * 1000.0);
        let there = self.painter.is_there(n);
        r.there += u32::from(there);
        if let Some((points, _)) = &hand {
            let truth = self.painter.truth(n);
            let palm = truth[WRIST].distance(truth[MIDDLE_MCP]);
            let off = |i: usize| {
                let p = Vec2::new(points[i].x * WIDTH as f32, points[i].y * HEIGHT as f32);
                p.distance(truth[i]) / palm
            };
            let average = (0..COUNT).map(off).sum::<f32>() / COUNT as f32;
            if there && average < ELSEWHERE {
                r.found += 1;
                r.exact += u32::from(off(INDEX_TIP) < EXACT);
                r.tip_limits += limits(off(INDEX_TIP));
                r.hand_limits +=
                    (0..COUNT).map(|i| limits(off(i)) as f32).sum::<f32>() / COUNT as f32;
                self.tips.push(off(INDEX_TIP) * 100.0);
            } else {
                r.wrong += 1;
            }
        }
        let taken = self.time();
        self.pending = Some(Pending {
            hand,
            taken,
            ready: taken + seconds,
        });
    }

    /// Hands over what the detector has finished by now.
    fn deliver(&mut self, now: f64) {
        let Some(p) = self.pending.take_if(|p| p.ready <= now) else {
            return;
        };
        let size = Vec2::new(WIDTH as f32, HEIGHT as f32);
        let hand = p.hand.map(|(points, space)| {
            Hand::from_camera(&points, size.x, size.y, Rotation::Deg0, true).with_space(&space)
        });
        let hand = hand.filter(Hand::is_valid);
        let newest = self.time();
        let tip = p.hand.filter(|_| hand.is_some()).and_then(|(points, _)| {
            let pixel = |i: usize| Vec2::new(points[i].x * size.x, points[i].y * size.y);
            let palm = pixel(WRIST).distance(pixel(MIDDLE_MCP));
            let tip = self.follower.correct(pixel(INDEX_TIP), palm, p.taken)?;
            Some((upright(tip), newest))
        });
        let out = self.engine.process_late(hand.as_ref(), p.taken, tip);
        if !self.engine.sees_hand() {
            self.follower.forget();
        }
        self.take(&out, p.ready);
    }

    fn take(&mut self, out: &Output, time: f64) {
        self.cursor = out
            .visible
            .then_some(Vec2::new(out.cursor.x * SCREEN.x, out.cursor.y * SCREEN.y));
        if let Some(cursor) = self.cursor {
            self.samples.push(Sample {
                ready: time,
                taken: self.time(),
                cursor,
            });
        }
        let wanted = match self.scene.shape {
            Shape::Point => None,
            Shape::Victory => Some(Action::Recents),
            Shape::Fist => Some(Action::PauseResume),
            Shape::ThumbUp => Some(Action::Back),
        };
        match out.event {
            Event::Trigger(a) if Some(a) == wanted && self.result.gesture.is_none() => {
                self.result.gesture = Some(true);
                self.result.gesture_after = time as f32;
            }
            Event::Trigger(_) | Event::Tap | Event::Down => self.result.false_actions += 1,
            _ => {}
        }
    }

    /// Every position so far, for judging how smoothly they are shown.
    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// Where the finger pointed in picture `n`, in pixels of the screen.
    pub fn ideal(&self, n: usize) -> Vec2 {
        let settings = Settings::default();
        let tip = upright(self.painter.steady_tip(n));
        let p = settings.active_area().map(tip, settings.sensitivity);
        Vec2::new(
            p.x.clamp(0.0, 1.0) * SCREEN.x,
            p.y.clamp(0.0, 1.0) * SCREEN.y,
        )
    }

    /// Compares the cursor on the screen with where the finger pointed in picture `n`.
    fn watch(&mut self, n: usize) {
        // Someone who starts to point expects to wait a moment.
        let settled = n >= 15 && self.painter.is_there(n - 15) && self.painter.is_there(n);
        if self.person.is_some() {
            return;
        }
        if self.scene.shape != Shape::Point || !settled || self.scene.extra == Extra::Nobody {
            self.path.clear();
            return;
        }
        let ideal = self.ideal(n);
        self.result.watched += 1;
        let Some(cursor) = self.cursor else {
            self.path.clear();
            return;
        };
        let off = cursor.distance(ideal);
        self.off.push(off);
        self.result.on_icon += u32::from(off < ICON);
        self.path.push((cursor, ideal));
        if let [.., a, b, c] = self.path[..] {
            let bend = |a: Vec2, b: Vec2, c: Vec2| b - a.lerp(c, 0.5);
            self.jerks
                .push((bend(a.0, b.0, c.0) - bend(a.1, b.1, c.1)).length());
        }
    }

    pub fn finish(mut self) -> Result {
        let share = |v: &mut Vec<f32>, share: f32| {
            v.sort_by(f32::total_cmp);
            v.get((v.len() as f32 * share) as usize)
                .copied()
                .unwrap_or(0.0)
        };
        let r = &mut self.result;
        r.tip_median = share(&mut self.tips, 0.5);
        r.tip_p95 = share(&mut self.tips, 0.95);
        r.cursor_median = share(&mut self.off, 0.5);
        r.cursor_p95 = share(&mut self.off, 0.95);
        r.jerk_p95 = share(&mut self.jerks, 0.95);
        if self.scene.shape != Shape::Point {
            r.gesture.get_or_insert(false);
        }
        if let Some(done) = self.person {
            let number = SCENES.iter().position(|s| s.name == r.name).expect("known");
            r.task = Some(done.finish(person(number).best(self.scene.pictures)));
        }
        self.result
    }
}

/// All scenes together. The four parts of the score go from 0 to 100 and leave out nothing: what
/// was not found counts as wrong.
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    /// The parts multiplied, then the fourth root: a weak part cannot hide behind a strong one.
    pub score: f32,
    /// Average over the limits, half fingertip and half whole hand.
    pub precision: f32,
    /// Percent of the time on the icon, in the hard scenes too.
    pub steadiness: f32,
    /// Percent of the bits per second that a perfect cursor allows.
    pub usefulness: f32,
    /// Gestures done, among those and everything that happened without being wanted.
    pub reliability: f32,
    pub reached: u32,
    pub targets: u32,
    /// Seconds per target, and bits per second.
    pub target_seconds: f32,
    pub throughput: f32,
    /// The hard scenes alone, as the next three.
    pub hard_found: f32,
    pub hard_exact: f32,
    pub hard_control: f32,
    // From here on only the scenes of the first version, to compare with old results.
    /// Percent of the pictures with a hand in which it was found.
    pub found: f32,
    /// Percent in which the fingertip was exact to 5 % of a palm.
    pub exact: f32,
    /// Percent of the time the cursor was on the icon the finger pointed at.
    pub control: f32,
    pub wrong: u32,
    pub false_actions: u32,
    pub gestures: u32,
    pub all_gestures: u32,
    pub jerk: f32,
    pub detect_median: f32,
    pub detect_p95: f32,
    pub follow_median: f32,
}

pub fn summary(results: &[Result]) -> Summary {
    let of = |level: Level, f: &dyn Fn(&Result) -> u32| {
        results
            .iter()
            .filter(|r| r.level == level)
            .map(f)
            .sum::<u32>()
    };
    let sum = |f: &dyn Fn(&Result) -> u32| of(Level::Basic, f);
    let all = |f: &dyn Fn(&Result) -> u32| results.iter().map(f).sum::<u32>();
    let percent = |a: u32, b: u32| a as f32 * 100.0 / b.max(1) as f32;
    let times = |f: &dyn Fn(&Result) -> &Vec<f32>, share: f32| {
        let basic = results.iter().filter(|r| r.level == Level::Basic);
        let mut all: Vec<f32> = basic.flat_map(f).copied().collect();
        all.sort_by(f32::total_cmp);
        all.get((all.len() as f32 * share) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    let moving: Vec<&Result> = results
        .iter()
        .filter(|r| r.level == Level::Basic && r.watched > 0)
        .collect();
    let whole = |f: &dyn Fn(&Result) -> f32| results.iter().map(f).sum::<f32>();
    let task = |f: &dyn Fn(&Task) -> f32| {
        results
            .iter()
            .filter_map(|r| r.task.as_ref())
            .map(f)
            .sum::<f32>()
    };
    let looks = (all(&|r| r.there) + all(&|r| r.wrong)).max(1) as f32;
    let kept = all(&|r| r.tip_limits) as f32 + whole(&|r| r.hand_limits);
    let precision = kept * 50.0 / (looks * LIMITS as f32);
    let steadiness = percent(all(&|r| r.on_icon), all(&|r| r.watched));
    let seconds = task(&|t| t.seconds).max(1.0);
    let usefulness =
        (task(&|t| t.bits) * 100.0 / task(&|t| t.best * t.seconds).max(0.1)).min(100.0);
    let made = all(&|r| u32::from(r.gesture == Some(true)));
    let reliability = percent(
        made,
        all(&|r| u32::from(r.gesture.is_some())) + all(&|r| r.false_actions),
    );
    let reached = task(&|t| t.reached as f32);
    let hard = |f: &dyn Fn(&Result) -> u32| of(Level::Hard, f);
    Summary {
        score: (precision * steadiness * usefulness * reliability).powf(0.25),
        precision,
        steadiness,
        usefulness,
        reliability,
        reached: reached as u32,
        targets: (reached + task(&|t| t.missed as f32)) as u32,
        target_seconds: seconds / reached.max(1.0),
        throughput: task(&|t| t.bits) / seconds,
        hard_found: percent(hard(&|r| r.found), hard(&|r| r.there)),
        hard_exact: percent(hard(&|r| r.exact), hard(&|r| r.there)),
        hard_control: percent(hard(&|r| r.on_icon), hard(&|r| r.watched)),
        found: percent(sum(&|r| r.found), sum(&|r| r.there)),
        exact: percent(sum(&|r| r.exact), sum(&|r| r.there)),
        control: percent(sum(&|r| r.on_icon), sum(&|r| r.watched)),
        wrong: sum(&|r| r.wrong),
        false_actions: sum(&|r| r.false_actions),
        gestures: sum(&|r| u32::from(r.gesture == Some(true))),
        all_gestures: sum(&|r| u32::from(r.gesture.is_some())),
        jerk: moving.iter().map(|r| r.jerk_p95).sum::<f32>() / moving.len().max(1) as f32,
        detect_median: times(&|r| &r.detect_ms, 0.5),
        detect_p95: times(&|r| &r.detect_ms, 0.95),
        follow_median: times(&|r| &r.follow_ms, 0.5),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene::Move;

    /// A detector that is always right shows what the rest can do at best.
    fn perfect(scene: usize, seconds: f64) -> Result {
        let mut run = Run::new(scene);
        loop {
            match run.go_on() {
                Next::Done => return run.finish(),
                Next::Wait => {}
                Next::Detect => {
                    let n = run.count - 1;
                    let truth = run.painter.truth(n);
                    let points = truth.map(|p| Vec2::new(p.x / WIDTH as f32, p.y / HEIGHT as f32));
                    let palm = truth[WRIST].distance(truth[MIDDLE_MCP]);
                    let space = truth.map(|p| [p.x / palm * 0.09, p.y / palm * 0.09, 0.0]);
                    run.detected(run.painter.is_there(n).then_some((points, space)), seconds);
                }
            }
        }
    }

    #[test]
    fn a_perfect_detector_gets_full_marks_and_a_slow_one_less() {
        let r = perfect(2, 0.005);
        assert_eq!(
            (r.found, r.exact, r.wrong, r.false_actions),
            (r.there, r.there, 0, 0),
            "{r:?}"
        );
        assert!(r.on_icon * 10 > r.watched * 9, "{r:?}");
        let slow = perfect(3, 0.2);
        let quick = perfect(3, 0.005);
        assert!(slow.looked * 5 < quick.looked);
        assert!(slow.cursor_p95 > quick.cursor_p95, "{slow:?} {quick:?}");
    }

    /// The follower once held on to the wall behind a blurred finger and then did not believe the
    /// detector.
    #[test]
    fn a_fast_finger_is_not_mistaken_for_the_wall() {
        let r = perfect(3, 0.025);
        println!("{} {} {}", r.cursor_median, r.cursor_p95, r.jerk_p95);
        // Wide enough that a finger that really stops is believed at once, see `flow.rs`.
        assert!(r.jerk_p95 < 65.0, "{r:?}");
    }

    #[test]
    fn pictures_are_the_same_every_time_and_dark_ones_have_grain() {
        let first = |scene: usize| {
            let mut run = Run::new(scene);
            run.go_on();
            run.picture
        };
        assert_eq!(first(7), first(7));
        let grain = |scene| {
            Picture::new(&first(scene), WIDTH, HEIGHT, WIDTH * 4)
                .unwrap()
                .grain()
        };
        // The sharp edges of the background count a little in bright light too.
        assert!(grain(7) > 3.0 * grain(0), "{} {}", grain(0), grain(7));
    }

    #[test]
    fn every_scene_ends() {
        assert!(SCENES.iter().any(|s| matches!(s.moves, Move::Icons)));
        for scene in 0..SCENES.len() {
            let r = perfect(scene, 0.03);
            assert_eq!(r.found, r.there, "{}", r.name);
        }
    }
}
