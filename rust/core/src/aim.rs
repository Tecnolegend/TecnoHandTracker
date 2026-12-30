//! Pulls the cursor onto buttons and icons nearby. Knows only where they are, not what they are.

use crate::Vec2;

/// Something on the screen that can be tapped. Edges from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Target {
    pub min: Vec2,
    pub max: Vec2,
}

/// More than this on one screen is not worth looking at.
pub const MAX_TARGETS: usize = 256;

// Distances are in short sides of the screen; 0.05 is about 20 dp on a phone.

/// The cursor is caught this far outside a target...
const CATCH: f32 = 0.06;
/// ...and let go this far outside, so it does not flicker at the edge.
const LET_GO: f32 = 0.085;
/// A neighbor takes over once it is this much nearer than the current target.
const HAND_OVER: f32 = 0.012;
/// While the hand rests it has to be this much nearer, so trembling between two never changes the target.
const HAND_OVER_AT_REST: f32 = 0.03;
/// And it has to stay nearer: this is distance times seconds, so the clearer it is, the sooner.
const CONVINCED: f32 = 0.002;
/// Faster than this, per second, the hand is on its way to somewhere else.
const PASSING: f32 = 0.9;
/// Slower than this the pull is full, and it fades until this speed.
const PULLS_BELOW: f32 = 0.5;
const FREE_FROM: f32 = 1.0;
/// The cursor may move freely inside a target, up to this distance from its edge. Icons are
/// smaller than twice this, so there it goes to the middle.
const INSET: f32 = 0.09;
/// Larger in both directions than this is easy to hit without help, like a video or a map.
const LARGE: f32 = 0.45;
/// Seconds in which the pull builds up.
const PULL: f64 = 0.06;

impl Target {
    /// `screen` holds width and height divided by the short side.
    fn distance(&self, p: Vec2, screen: Vec2) -> f32 {
        let outside = |v: f32, lo: f32, hi: f32| (lo - v).max(v - hi).max(0.0);
        (outside(p.x, self.min.x, self.max.x) * screen.x)
            .hypot(outside(p.y, self.min.y, self.max.y) * screen.y)
    }

    fn size(&self, screen: Vec2) -> Vec2 {
        let d = self.max - self.min;
        Vec2::new(d.x * screen.x, d.y * screen.y)
    }

    fn is_useful(&self, screen: Vec2) -> bool {
        let s = self.size(screen);
        let finite = s.x.is_finite() && s.y.is_finite();
        finite && s.x > 0.01 && s.y > 0.01 && (s.x < LARGE || s.y < LARGE)
    }

    /// The best point to tap for a cursor at `p`.
    pub fn point(&self, p: Vec2, screen: Vec2) -> Vec2 {
        let axis = |v: f32, lo: f32, hi: f32, side: f32| {
            let inset = (INSET / side).min((hi - lo) / 2.0);
            // Not `clamp`: rounding can put the limits in the wrong order.
            v.min(hi - inset).max(lo + inset)
        };
        Vec2::new(
            axis(p.x, self.min.x, self.max.x, screen.x),
            axis(p.y, self.min.y, self.max.y, screen.y),
        )
    }

    fn is_same(&self, other: &Self) -> bool {
        self.min.distance(other.min) < 0.01 && self.max.distance(other.max) < 0.01
    }
}

#[derive(Clone, Debug, Default)]
pub struct Aim {
    targets: Vec<Target>,
    current: Option<Target>,
    pull: Vec2,
    /// How long and how clearly a neighbor has been nearer.
    doubt: f32,
}

impl Aim {
    /// Never called per camera frame, so it may allocate.
    pub fn set_targets(&mut self, targets: impl Iterator<Item = Target>, screen: Vec2) {
        self.targets.clear();
        let useful = targets.filter(|t| t.is_useful(screen));
        self.targets.extend(useful.take(MAX_TARGETS));
        // The screen may have changed under the cursor.
        if let Some(c) = self.current {
            self.current = self.targets.iter().find(|t| t.is_same(&c)).copied();
        }
    }

    pub fn current(&self) -> Option<Target> {
        self.current
    }

    /// Lets go, but keeps the targets.
    pub fn release(&mut self) {
        self.current = None;
        self.pull = Vec2::default();
        self.doubt = 0.0;
    }

    /// The cursor starts anew from where it is shown.
    pub fn settle(&mut self) {
        self.pull = Vec2::default();
    }

    /// `free` is where the hand points; returns where the cursor belongs. `speed` is that of the
    /// hand, in short sides per second. While it `rests`, a neighbor has to be clearly nearer.
    pub fn update(&mut self, free: Vec2, speed: f32, rests: bool, dt: f64, screen: Vec2) -> Vec2 {
        let distance = |t: Target| t.distance(free, screen);
        let area = |t: Target| {
            let s = t.size(screen);
            s.x * s.y
        };
        self.current = self.current.filter(|t| distance(*t) <= LET_GO);
        if speed < PASSING {
            let best = self
                .targets
                .iter()
                .map(|t| (distance(*t), area(*t), *t))
                .filter(|(d, _, _)| *d <= CATCH)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let wins = best.is_some_and(|(near, size, _)| {
                let Some(c) = self.current else { return true };
                let now = distance(c);
                // Inside a current target there may still be a smaller one, like a button in a row.
                if near <= now && size < area(c) * 0.9 {
                    return true;
                }
                let nearer = if rests { HAND_OVER_AT_REST } else { HAND_OVER };
                if near + nearer >= now {
                    self.doubt = 0.0;
                    return false;
                }
                self.doubt += (now - near) * dt as f32;
                self.doubt >= CONVINCED
            });
            if wins {
                self.current = best.map(|(_, _, t)| t);
                self.doubt = 0.0;
            }
        }
        // On the way across the screen, icons must not tug at the cursor.
        let free_hand = ((speed - PULLS_BELOW) / (FREE_FROM - PULLS_BELOW)).clamp(0.0, 1.0);
        let wanted = self.current.map_or(Vec2::default(), |t| {
            (t.point(free, screen) - free) * (1.0 - free_hand)
        });
        self.pull = self.pull.lerp(wanted, 1.0 - (-dt / PULL).exp() as f32);
        free + self.pull
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trembling_between_two_keys_does_not_change_the_target() {
        let screen = Vec2::new(1.0, 2.2);
        let key = |x: f32| Target {
            min: Vec2::new(x, 0.5),
            max: Vec2::new(x + 0.08, 0.55),
        };
        let mut aim = Aim::default();
        aim.set_targets([key(0.3), key(0.39)].into_iter(), screen);
        aim.update(Vec2::new(0.37, 0.52), 0.05, true, 0.033, screen);
        for i in 0..30 {
            let x = if i % 2 == 0 { 0.4 } else { 0.375 };
            aim.update(Vec2::new(x, 0.52), 0.05, true, 0.033, screen);
            assert!(aim.current().unwrap().is_same(&key(0.3)));
        }
        // Trembling that looks like a movement for one picture does not change it either.
        aim.update(Vec2::new(0.405, 0.52), 0.5, false, 0.033, screen);
        assert!(aim.current().unwrap().is_same(&key(0.3)));
        aim.update(Vec2::new(0.375, 0.52), 0.5, false, 0.033, screen);
        // A hand that moves on purpose gets the neighbor in a tenth of a second.
        for _ in 0..3 {
            aim.update(Vec2::new(0.41, 0.52), 0.4, false, 0.033, screen);
        }
        assert!(aim.current().unwrap().is_same(&key(0.39)));
    }
}
