//! Someone who moves the cursor onto one target after the other, like in the pointing tests of
//! ISO 9241-9. The hand answers to what the eye sees: a cursor that is late, off or trembling needs
//! more corrections and more time, just as with real people.

use crate::scene::{FPS, Random};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use tht_core::Vec2;

/// From seeing to moving, in pictures: 0.2 s.
const REACTION: usize = 6;
/// The cursor has to stay on the target this long, in pictures: 0.4 s.
const STAY: u32 = 12;
/// Then this person gives up, in pictures: 4 s.
const GIVE_UP: u32 = 120;
/// Hands miss by a part of the way.
const CLUMSY: f32 = 0.06;

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub reached: u32,
    pub missed: u32,
    /// How hard the reached ones were, and how long everything took. Bits per second is what
    /// pointing devices are compared by.
    pub bits: f32,
    pub seconds: f32,
    /// Bits per second of the same person when the cursor sticks to the finger.
    pub best: f32,
}

struct Reach {
    from: Vec2,
    to: Vec2,
    start: usize,
    pictures: f32,
}

pub struct Person {
    targets: Vec<Vec2>,
    radius: f32,
    /// The hand, in pixels of the screen it would point at.
    hand: Vec2,
    /// Where the aimed cursor started for this target.
    begin: Vec2,
    reach: Option<Reach>,
    look_at: usize,
    seen: VecDeque<Option<Vec2>>,
    random: Random,
    now: usize,
    stayed: u32,
    tried: u32,
    task: Task,
}

impl Person {
    pub fn new(seed: u32, screen: Vec2, radius: f32) -> Self {
        let mut random = Random::new(seed);
        let targets = (0..200)
            .map(|_| {
                Vec2::new(
                    screen.x * random.between(0.12, 0.88),
                    screen.y * random.between(0.12, 0.88),
                )
            })
            .collect();
        let hand = screen * 0.5;
        Self {
            targets,
            radius,
            hand,
            begin: hand,
            reach: None,
            // Someone who starts to point expects to wait a moment.
            look_at: 20,
            seen: VecDeque::new(),
            random,
            now: 0,
            stayed: 0,
            tried: 0,
            task: Task::default(),
        }
    }

    /// Aims at some of these places only, in an order of its own.
    pub fn only_at(&mut self, places: &[Vec2]) {
        for t in &mut self.targets {
            let near = |p: &&Vec2| p.distance(*t);
            *t = *places
                .iter()
                .min_by(|a, b| near(a).total_cmp(&near(b)))
                .unwrap();
        }
        self.targets.dedup();
    }

    pub fn target(&self) -> Vec2 {
        self.targets[(self.task.reached + self.task.missed) as usize % self.targets.len()]
    }

    /// One picture later. Says where the hand points now, in pixels of the screen.
    pub fn step(&mut self, cursor: Option<Vec2>) -> Vec2 {
        self.now += 1;
        self.seen.push_back(cursor);
        if self.seen.len() > REACTION {
            self.seen.pop_front();
        }
        if self.now >= 20 {
            self.judge(cursor);
        }
        match &self.reach {
            Some(r) => {
                let u = ((self.now - r.start) as f32 / r.pictures).min(1.0);
                // The way hands move: slow, fast, slow.
                let ease = u * u * u * (u * (6.0 * u - 15.0) + 10.0);
                self.hand = r.from.lerp(r.to, ease);
                if u >= 1.0 {
                    self.reach = None;
                    self.look_at = self.now + REACTION;
                }
            }
            None if self.now >= self.look_at => {
                if let Some(Some(cursor)) = self.seen.front() {
                    let way = self.target() - *cursor;
                    let far = way.length();
                    if far > self.radius * 0.6 {
                        let mut miss = || self.random.between(-CLUMSY, CLUMSY) * far;
                        let to = self.hand + way + Vec2::new(miss(), miss());
                        self.reach = Some(Reach {
                            from: self.hand,
                            to,
                            start: self.now,
                            pictures: (0.2 + 0.12 * (1.0 + far / 60.0).log2()) * FPS as f32,
                        });
                    }
                }
            }
            None => {}
        }
        self.hand
    }

    fn judge(&mut self, cursor: Option<Vec2>) {
        self.tried += 1;
        self.task.seconds += 1.0 / FPS as f32;
        let on = cursor.is_some_and(|c| c.distance(self.target()) < self.radius);
        self.stayed = if on { self.stayed + 1 } else { 0 };
        if self.stayed < STAY && self.tried < GIVE_UP {
            return;
        }
        let target = self.target();
        if self.stayed >= STAY {
            let far = self.begin.distance(target);
            self.task.bits += (far / (2.0 * self.radius) + 1.0).log2();
            self.task.reached += 1;
        } else {
            self.task.missed += 1;
        }
        self.begin = cursor.unwrap_or(target);
        self.stayed = 0;
        self.tried = 0;
        self.look_at = self.look_at.max(self.now + REACTION);
    }

    /// `pictures` is how long the task took.
    pub fn finish(self, best: f32) -> Task {
        Task { best, ..self.task }
    }

    /// What this person reaches when the cursor is always where the finger points.
    pub fn best(mut self, pictures: usize) -> f32 {
        let mut cursor = Some(self.hand);
        for _ in 0..pictures {
            cursor = Some(self.step(cursor));
        }
        self.task.bits / self.task.seconds.max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(720.0, 1600.0);

    fn play(late: usize, off: f32, radius: f32) -> Task {
        let mut person = Person::new(5, SCREEN, radius);
        let mut way = vec![SCREEN * 0.5; late + 1];
        for n in 0..900 {
            // A cursor that trembles from side to side.
            let shake = if n % 2 == 0 { off } else { -off };
            let cursor = way[way.len() - 1 - late] + Vec2::new(shake, 0.0);
            let hand = person.step(Some(cursor));
            way.push(hand);
        }
        person.finish(1.0)
    }

    fn speed(t: Task) -> f32 {
        t.bits / t.seconds
    }

    #[test]
    fn late_and_trembling_cursors_cost_time() {
        let good = play(0, 0.0, 55.0);
        assert!(good.reached > 10 && good.missed == 0, "{good:?}");
        let late = play(8, 0.0, 55.0);
        assert!(speed(late) < speed(good), "{late:?} {good:?}");
        let shaky = play(0, 70.0, 55.0);
        assert!(shaky.reached == 0 && shaky.missed > 3, "{shaky:?}");
    }

    #[test]
    fn the_best_is_what_a_perfect_cursor_reaches() {
        let best = Person::new(5, SCREEN, 55.0).best(900);
        let same = play(0, 0.0, 55.0);
        assert!((best - speed(same)).abs() < 0.15, "{best} {same:?}");
    }
}
