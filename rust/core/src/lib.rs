//! Pure tracking logic. No Android or JNI code belongs here, so everything can
//! be tested on a normal computer.
//!
//! [`Engine`] is the entry point: feed it one camera frame, get back the cursor
//! and at most one event. It does not allocate while running.

mod aim;
mod calibration;
mod engine;
mod filter;
pub mod flow;
mod gesture;
pub mod grain;
mod hand;
mod mapping;
pub mod pose;
mod scroll;
pub mod settings;
mod shapes;

pub use aim::{MAX_TARGETS, Target};
pub use calibration::{CalibrationError, area_from_corners, pinch_threshold};
pub use engine::{Engine, Output};
pub use filter::OneEuro;
pub use gesture::{Event, Hold};
pub use hand::{Hand, Pose, Rotation, landmark};
pub use mapping::Area;
pub use settings::{Action, Handedness, Mapping, Mode, Settings, Transitions};

/// Version reported across the JNI bridge.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Minimal 2D vector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn distance(self, other: Self) -> f32 {
        (self - other).length()
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

impl std::ops::Add for Vec2 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }
}

impl std::ops::Sub for Vec2 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
}

impl std::ops::Mul<f32> for Vec2 {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k)
    }
}
