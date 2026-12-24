//! User settings, stored as JSON. Unknown or broken values fall back to defaults
//! instead of locking the user out.

use serde::{Deserialize, Serialize};

use crate::{Area, Hold};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Handedness {
    #[default]
    Right,
    Left,
}

/// Strength of the full-screen open and close animation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transitions {
    Off,
    Subtle,
    #[default]
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorShape {
    #[default]
    Ring,
    Dot,
    Arrow,
    Cross,
    Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CursorStyle {
    pub shape: CursorShape,
    /// Red, green and blue, 8 bits each.
    pub color: u32,
    /// Multiplies the normal size.
    pub size: f32,
}

impl Default for CursorStyle {
    fn default() -> Self {
        Self {
            shape: CursorShape::default(),
            color: 0xE50914,
            size: 1.0,
        }
    }
}

/// What a gesture can trigger. The numbers are part of the JNI contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Action {
    None = 0,
    Back = 1,
    Home = 2,
    Recents = 3,
    PauseResume = 4,
    Notifications = 5,
    QuickSettings = 6,
}

impl Action {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Back,
        Self::Home,
        Self::Recents,
        Self::PauseResume,
        Self::Notifications,
        Self::QuickSettings,
    ];
}

/// Actions for the gestures that can be remapped. The two pinches always tap and scroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mapping {
    pub thumb_up: Action,
    pub palm: Action,
    pub victory: Action,
    pub fist: Action,
}

impl Default for Mapping {
    fn default() -> Self {
        Self {
            thumb_up: Action::Back,
            palm: Action::Home,
            victory: Action::Recents,
            fist: Action::PauseResume,
        }
    }
}

impl Mapping {
    pub fn action(&self, hold: Hold) -> Action {
        match hold {
            Hold::ThumbUp => self.thumb_up,
            Hold::Palm => self.palm,
            Hold::Victory => self.victory,
            Hold::Fist => self.fist,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sensitivity: f32,
    /// 0 is fastest, 1 is steadiest.
    pub smoothing: f32,
    pub handedness: Handedness,
    /// Set by calibration. `None` uses the default for the chosen hand.
    pub area: Option<Area>,
    /// Thumb to fingertip distance that counts as a pinch, in palm lengths.
    pub pinch: f32,
    pub mapping: Mapping,
    pub cursor: CursorStyle,
    /// Pulls the cursor to buttons. Off by default, because the app then has to read where
    /// they are on the screen.
    pub auto_aim: bool,
    pub transitions: Transitions,
    pub reduce_motion: bool,
    pub battery_saver: bool,
    pub show_hud: bool,
    /// Draws the detected hand in a corner of the screen.
    pub show_hand: bool,
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sensitivity: 1.0,
            smoothing: 0.5,
            handedness: Handedness::default(),
            area: None,
            pinch: 0.27,
            mapping: Mapping::default(),
            cursor: CursorStyle::default(),
            auto_aim: false,
            transitions: Transitions::default(),
            reduce_motion: false,
            battery_saver: false,
            show_hud: false,
            show_hand: false,
            onboarded: false,
        }
    }
}

pub const SENSITIVITY: std::ops::RangeInclusive<f32> = 0.5..=2.5;
pub const CURSOR_SIZE: std::ops::RangeInclusive<f32> = 0.6..=1.8;
pub const PINCH: std::ops::RangeInclusive<f32> = 0.15..=0.45;

impl Settings {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str::<Self>(text)
            .unwrap_or_default()
            .sanitized()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("settings contain only plain values")
    }

    pub fn sanitized(mut self) -> Self {
        let clamp = |v: f32, range: std::ops::RangeInclusive<f32>, default: f32| {
            if v.is_finite() {
                v.clamp(*range.start(), *range.end())
            } else {
                default
            }
        };
        let default = Self::default();
        self.sensitivity = clamp(self.sensitivity, SENSITIVITY, default.sensitivity);
        self.smoothing = clamp(self.smoothing, 0.0..=1.0, default.smoothing);
        self.pinch = clamp(self.pinch, PINCH, default.pinch);
        self.cursor.size = clamp(self.cursor.size, CURSOR_SIZE, 1.0);
        self.cursor.color &= 0xFF_FFFF;
        self.area = self.area.filter(Area::is_valid);
        self
    }

    pub fn active_area(&self) -> Area {
        self.area
            .unwrap_or_else(|| Area::default_for(self.handedness))
    }

    /// One Euro parameters for the smoothing setting.
    pub fn filter(&self) -> (f32, f32) {
        // Geometric, so each step feels equally large: 2.8 Hz down to 0.35 Hz.
        (
            2.83 * 0.125f32.powf(self.smoothing),
            45.0 - 30.0 * self.smoothing,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let mut s = Settings {
            sensitivity: 1.5,
            onboarded: true,
            ..Default::default()
        };
        s.mapping.palm = Action::Notifications;
        s.area = Some(Area {
            left: 0.1,
            top: 0.1,
            right: 0.6,
            bottom: 0.5,
        });
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn broken_or_older_files_still_load() {
        assert_eq!(Settings::from_json("not json"), Settings::default());
        assert_eq!(Settings::from_json("{}"), Settings::default());
        let s = Settings::from_json(r#"{"smoothing":0.8,"from_the_future":1}"#);
        assert_eq!(s.smoothing, 0.8);
    }

    #[test]
    fn out_of_range_values_are_corrected() {
        let s = Settings::from_json(
            r#"{"sensitivity":99,"pinch":-1,"area":{"left":0.5,"top":0.5,"right":0.5,"bottom":0.5}}"#,
        );
        assert_eq!((s.sensitivity, s.pinch, s.area), (2.5, 0.15, None));
    }
}
