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
    PlayPause = 7,
    NextTrack = 8,
    PreviousTrack = 9,
    VolumeUp = 10,
    VolumeDown = 11,
    /// Moves what is on the screen by about half of it.
    PageDown = 12,
    PageUp = 13,
    /// Swipes sideways, for slides, photos and books.
    NextPage = 14,
    PreviousPage = 15,
    Screenshot = 16,
    LockScreen = 17,
}

impl Action {
    pub const ALL: [Self; 18] = [
        Self::None,
        Self::Back,
        Self::Home,
        Self::Recents,
        Self::PauseResume,
        Self::Notifications,
        Self::QuickSettings,
        Self::PlayPause,
        Self::NextTrack,
        Self::PreviousTrack,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::PageDown,
        Self::PageUp,
        Self::NextPage,
        Self::PreviousPage,
        Self::Screenshot,
        Self::LockScreen,
    ];

    /// Goes on as long as the gesture is held.
    pub fn repeats(self) -> bool {
        matches!(self, Self::VolumeUp | Self::VolumeDown)
    }
}

/// Actions for the gestures that can be remapped. The two pinches always tap and scroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mapping {
    pub thumb_up: Action,
    pub palm: Action,
    pub victory: Action,
    pub fist: Action,
    pub thumb_down: Action,
    pub call: Action,
    pub rock: Action,
    pub three: Action,
    pub left: Action,
    pub right: Action,
}

impl Default for Mapping {
    fn default() -> Self {
        Mode::Everyday.mapping()
    }
}

impl Mapping {
    pub fn action(&self, hold: Hold) -> Action {
        match hold {
            Hold::ThumbUp => self.thumb_up,
            Hold::Palm => self.palm,
            Hold::Victory => self.victory,
            Hold::Fist => self.fist,
            Hold::ThumbDown => self.thumb_down,
            Hold::Call => self.call,
            Hold::Rock => self.rock,
            Hold::Three => self.three,
            Hold::Left => self.left,
            Hold::Right => self.right,
        }
    }

    pub fn action_mut(&mut self, hold: Hold) -> &mut Action {
        match hold {
            Hold::ThumbUp => &mut self.thumb_up,
            Hold::Palm => &mut self.palm,
            Hold::Victory => &mut self.victory,
            Hold::Fist => &mut self.fist,
            Hold::ThumbDown => &mut self.thumb_down,
            Hold::Call => &mut self.call,
            Hold::Rock => &mut self.rock,
            Hold::Three => &mut self.three,
            Hold::Left => &mut self.left,
            Hold::Right => &mut self.right,
        }
    }
}

/// What a person is doing. Sets all held gestures at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Everyday,
    Media,
    Reading,
    Presenting,
}

impl Mode {
    pub const ALL: [Self; 4] = [Self::Everyday, Self::Media, Self::Reading, Self::Presenting];

    /// The fist pauses in every mode, so there is always a way to stop.
    pub fn mapping(self) -> Mapping {
        let everyday = Mapping {
            thumb_up: Action::Back,
            palm: Action::Home,
            victory: Action::Recents,
            fist: Action::PauseResume,
            thumb_down: Action::Notifications,
            call: Action::VolumeDown,
            rock: Action::VolumeUp,
            three: Action::PlayPause,
            left: Action::PreviousPage,
            right: Action::NextPage,
        };
        match self {
            Self::Everyday => everyday,
            Self::Media => Mapping {
                victory: Action::NextTrack,
                thumb_down: Action::PreviousTrack,
                ..everyday
            },
            Self::Reading => Mapping {
                victory: Action::PageDown,
                three: Action::PageUp,
                thumb_down: Action::PlayPause,
                ..everyday
            },
            // People talk with their hands, so nearly everything else is off.
            Self::Presenting => Mapping {
                thumb_up: Action::None,
                palm: Action::None,
                victory: Action::NextPage,
                fist: Action::PauseResume,
                thumb_down: Action::None,
                call: Action::None,
                rock: Action::None,
                three: Action::PreviousPage,
                ..everyday
            },
        }
    }

    /// The mode with exactly these gestures, if there is one.
    pub fn of(mapping: &Mapping) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.mapping() == *mapping)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sensitivity: f32,
    /// 0 is fastest, 1 is steadiest.
    pub smoothing: f32,
    /// How far the cursor runs ahead of the camera, 0 to 1. More hides more of the delay, but shoots past easier.
    pub ahead: f32,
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
            ahead: 0.5,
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
        self.ahead = clamp(self.ahead, 0.0..=1.0, default.ahead);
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
    fn older_gestures_are_kept_and_new_ones_get_a_meaning() {
        let s = Settings::from_json(
            r#"{"mapping":{"thumb_up":"home","palm":"back","victory":"none","fist":"pause_resume"}}"#,
        );
        assert_eq!(s.mapping.action(Hold::ThumbUp), Action::Home);
        assert_eq!(s.mapping.action(Hold::Victory), Action::None);
        assert_eq!(s.mapping.action(Hold::Rock), Action::VolumeUp);
        assert_eq!(Mode::of(&s.mapping), None);
    }

    #[test]
    fn every_mode_is_its_own_and_can_be_paused() {
        for mode in Mode::ALL {
            assert_eq!(Mode::of(&mode.mapping()), Some(mode));
            assert_eq!(mode.mapping().fist, Action::PauseResume);
        }
        assert_eq!(Mode::of(&Mapping::default()), Some(Mode::Everyday));
        for (i, action) in Action::ALL.into_iter().enumerate() {
            assert_eq!(action as usize, i, "Kotlin knows them by number");
        }
    }

    #[test]
    fn out_of_range_values_are_corrected() {
        let s = Settings::from_json(
            r#"{"sensitivity":99,"pinch":-1,"area":{"left":0.5,"top":0.5,"right":0.5,"bottom":0.5}}"#,
        );
        assert_eq!((s.sensitivity, s.pinch, s.area), (2.5, 0.15, None));
    }
}
