//! Data that Kotlin hands to the UI.

use egui::{SafeAreaInsets, epaint::MarginF32};
use serde::Deserialize;
use tht_core::{Settings, Vec2};

/// System bar and cutout sizes in physical pixels, as Android reports them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InsetsPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl InsetsPx {
    /// Converts to egui points.
    pub fn to_safe_area(self, pixels_per_point: f32) -> SafeAreaInsets {
        let scale = if pixels_per_point > 0.0 {
            pixels_per_point
        } else {
            1.0
        };
        let points = |px: i32| px.max(0) as f32 / scale;
        SafeAreaInsets(MarginF32 {
            left: points(self.left),
            right: points(self.right),
            top: points(self.top),
            bottom: points(self.bottom),
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Permissions {
    pub camera: bool,
    pub notifications: bool,
    pub accessibility: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    #[default]
    Stopped,
    Starting,
    Running,
    /// By gesture. The camera stays on.
    Paused,
    CameraOff,
    Locked,
    Error,
}

/// Written by `Tracker.statusJson()` in Kotlin.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Status {
    pub state: RunState,
    pub error: String,
    /// The accessibility service is connected, not only switched on.
    pub accessibility: bool,
    pub delegate: String,
    pub fps: f32,
    pub inference_ms: f32,
    pub total_ms: f32,
    /// What the benchmark found so far.
    pub benchmark: String,
    /// 0 to 1.
    pub benchmark_progress: f32,
    pub benchmark_running: bool,
}

/// One camera result while practising. See `Frame.kt` for the layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveFrame {
    pub cursor: Vec2,
    pub visible: bool,
    pub hold: u8,
    pub hold_progress: f32,
    pub event: u8,
    /// `None` without a hand in view.
    pub pinch_distance: Option<f32>,
    pub tip: Vec2,
    /// Where the event happens. While scrolling the cursor stays behind.
    pub touch: Vec2,
    pub fling: Vec2,
}

impl LiveFrame {
    pub const NONE: u8 = 0;
    pub const TAP: u8 = 1;
    pub const DOWN: u8 = 2;
    pub const MOVE: u8 = 3;
    pub const UP: u8 = 4;
    pub const CANCEL: u8 = 5;
    pub const TRIGGER: u8 = 6;

    /// How many values at the start of a frame are used here.
    pub const FLOATS: usize = 16;

    /// Takes an array, so a caller that passes too little does not compile.
    pub fn from_array(f: &[f32; Self::FLOATS]) -> Self {
        Self {
            cursor: Vec2::new(f[0], f[1]),
            visible: f[2] != 0.0,
            hold: f[4] as u8,
            hold_progress: f[5],
            event: f[6] as u8,
            pinch_distance: (f[9] >= 0.0).then_some(f[9]),
            tip: Vec2::new(f[10], f[11]),
            touch: Vec2::new(f[12], f[13]),
            fling: Vec2::new(f[14], f[15]),
        }
    }
}

/// Everything the screens show. Kotlin fills it in.
#[derive(Clone, Debug, Default)]
pub struct Model {
    /// Empty until the tracking process answers.
    pub core_version: String,
    pub status: Status,
    /// `None` until loaded.
    pub settings: Option<Settings>,
    pub permissions: Permissions,
    /// Results since the last pass, oldest first.
    pub frames: Vec<LiveFrame>,
}

/// What the screens ask Kotlin to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Start,
    Stop,
    Pause,
    Resume,
    Benchmark(bool),
    SaveSettings(Box<Settings>),
    /// While on, gestures are reported but do not control the phone.
    Practice(bool),
    /// Like practice, and held shapes mean nothing. Ends with `Practice(false)`.
    Calibrate,
    AskCamera,
    AskNotifications,
    OpenAccessibility,
    OpenAppInfo,
}

impl Command {
    /// Name and argument for `MainActivity.onUiCommand`.
    pub fn encode(&self) -> (&'static str, String) {
        let name = match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Benchmark(true) => "benchmark_on",
            Self::Benchmark(false) => "benchmark_off",
            Self::SaveSettings(s) => return ("save_settings", s.to_json()),
            Self::Practice(true) => "practice_on",
            Self::Calibrate => "calibrate_on",
            Self::Practice(false) => "practice_off",
            Self::AskCamera => "ask_camera",
            Self::AskNotifications => "ask_notifications",
            Self::OpenAccessibility => "open_accessibility",
            Self::OpenAppInfo => "open_app_info",
        };
        (name, String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insets_are_scaled_to_points() {
        let px = InsetsPx {
            left: 0,
            top: 84,
            right: 30,
            bottom: 126,
        };
        let SafeAreaInsets(m) = px.to_safe_area(3.0);
        assert_eq!((m.left, m.top, m.right, m.bottom), (0.0, 28.0, 10.0, 42.0));
    }

    #[test]
    fn bad_input_never_produces_negative_or_infinite_insets() {
        let px = InsetsPx {
            left: -5,
            top: 10,
            right: 0,
            bottom: 0,
        };
        let SafeAreaInsets(m) = px.to_safe_area(0.0);
        assert_eq!((m.left, m.top), (0.0, 10.0));
    }

    #[test]
    fn status_from_kotlin_is_understood() {
        let json = r#"{"state":"camera_off","error":"","accessibility":true}"#;
        let status: Status = serde_json::from_str(json).unwrap();
        assert_eq!(status.state, RunState::CameraOff);
        assert!(status.accessibility);
    }

    #[test]
    fn a_frame_without_a_hand_has_no_pinch() {
        let mut f = [0.0; LiveFrame::FLOATS];
        f[9] = -1.0;
        assert_eq!(LiveFrame::from_array(&f).pinch_distance, None);
    }
}
