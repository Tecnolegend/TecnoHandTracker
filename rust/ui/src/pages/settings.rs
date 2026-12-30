use egui::{Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui, Vec2, WidgetInfo};
use tht_core::pose::{Shape, points};
use tht_core::settings::{CURSOR_SIZE, CursorShape, CursorStyle, SENSITIVITY};
use tht_core::{Action, Handedness, Hold, Settings, Transitions};

use crate::app::{Context, Page};
use crate::art::{self, HandArt};
use crate::theme::{self, Icon};

pub fn action_name(action: Action) -> &'static str {
    match action {
        Action::None => "Nothing",
        Action::Back => "Back",
        Action::Home => "Home",
        Action::Recents => "Recent apps",
        Action::PauseResume => "Pause and resume",
        Action::Notifications => "Notifications",
        Action::QuickSettings => "Quick settings",
        Action::PlayPause => "Play or pause",
        Action::NextTrack => "Next track",
        Action::PreviousTrack => "Previous track",
        Action::VolumeUp => "Louder",
        Action::VolumeDown => "Quieter",
        Action::PageDown => "Page down",
        Action::PageUp => "Page up",
        Action::NextPage => "Page to the right",
        Action::PreviousPage => "Page to the left",
        Action::Screenshot => "Screenshot",
        Action::LockScreen => "Lock the phone",
    }
}

/// The gesture and how long it is held.
fn gesture_name(hold: Hold) -> &'static str {
    match hold {
        Hold::ThumbUp => "Thumb up, half a second",
        Hold::ThumbDown => "Thumb down, 0.7 seconds",
        Hold::Left => "Point left, half a second",
        Hold::Right => "Point right, half a second",
        Hold::Three => "Three fingers, 0.7 seconds",
        Hold::Rock => "Horns, 0.7 seconds",
        Hold::Call => "Phone sign, 0.7 seconds",
        Hold::Victory => "Two fingers, 1 second",
        Hold::Palm => "Open palm, 1 second",
        Hold::Fist => "Fist, 2 seconds",
    }
}

/// Hands are drawn as right hands and mirrored for the left one. Left has to stay left.
pub fn shape(hold: Hold, hand: Handedness) -> Shape {
    match hold {
        Hold::Left | Hold::Right => {
            if (hold == Hold::Left) == (hand == Handedness::Left) {
                Shape::Right
            } else {
                Shape::Left
            }
        }
        Hold::ThumbUp => Shape::ThumbUp,
        Hold::Palm => Shape::Palm,
        Hold::Victory => Shape::Victory,
        Hold::Fist => Shape::Fist,
        Hold::ThumbDown => Shape::ThumbDown,
        Hold::Call => Shape::Call,
        Hold::Rock => Shape::Rock,
        Hold::Three => Shape::Three,
    }
}

pub fn settings(ui: &mut Ui, cx: &mut Context) {
    super::scroll(ui, "settings", |ui| {
        if theme::page_header(ui, "Settings") {
            cx.next = Some(Page::Home);
        }
        let mut changed = false;
        let s = &mut *cx.settings;

        theme::heading(ui, "Cursor");
        theme::card(ui, |ui| {
            changed |= theme::slider(
                ui,
                "Sensitivity",
                &mut s.sensitivity,
                SENSITIVITY,
                ("Slow", "Fast"),
            );
            changed |= theme::slider(
                ui,
                "Smoothing",
                &mut s.smoothing,
                0.0..=1.0,
                ("Quick", "Steady"),
            );
            changed |= theme::slider(ui, "Delay", &mut s.ahead, 0.0..=1.0, ("Calmer", "Shorter"));
            changed |= theme::switch(
                ui,
                "Auto aim",
                "Pulls the cursor to buttons and app icons. For this the app looks where they are on the screen. It never uses texts, and nothing leaves your phone.",
                &mut s.auto_aim,
            );
            ui.label(RichText::new("Hand you use").size(17.0));
            changed |= theme::choice(
                ui,
                &mut s.handedness,
                &[(Handedness::Left, "Left"), (Handedness::Right, "Right")],
            );
        });
        if theme::link_row(
            ui,
            Icon::Corners,
            "Calibrate",
            "Reach every corner, pinch reliably",
        ) {
            cx.next = Some(Page::Calibration);
        }

        theme::heading(ui, "Cursor style");
        theme::card(ui, |ui| changed |= cursor_style(ui, &mut s.cursor));

        theme::heading(ui, "Gestures");
        if theme::link_row(ui, Icon::Mode, "Modes", "Set all gestures for one purpose") {
            cx.next = Some(Page::Modes);
        }
        theme::card(ui, |ui| {
            let m = &mut s.mapping;
            for hold in Hold::ALL {
                changed |= action_row(ui, hold, s.handedness, m.action_mut(hold));
            }
            theme::note(
                ui,
                "Thumb and index finger always tap, long press and drag. Thumb and middle finger scroll down, thumb and ring finger scroll up.",
            );
            if !can_resume(m) {
                theme::note(
                    ui,
                    "No gesture pauses tracking now. Use the notification or this app.",
                );
            }
        });

        theme::heading(ui, "Animations");
        theme::card(ui, |ui| {
            ui.label(RichText::new("When apps open and close").size(17.0));
            changed |= theme::choice(
                ui,
                &mut s.transitions,
                &[
                    (Transitions::Off, "Off"),
                    (Transitions::Subtle, "Subtle"),
                    (Transitions::Full, "Full"),
                ],
            );
            changed |= theme::switch(
                ui,
                "Reduce motion",
                "No full-screen animations.",
                &mut s.reduce_motion,
            );
        });

        theme::heading(ui, "Performance");
        theme::card(ui, |ui| {
            changed |= theme::switch(
                ui,
                "Battery saver",
                "About 15 frames per second. The cursor is less smooth.",
                &mut s.battery_saver,
            );
            changed |= theme::switch(
                ui,
                "Show measurements",
                "Frame rate and delay above other apps.",
                &mut s.show_hud,
            );
            changed |= theme::switch(
                ui,
                "Show my hand",
                "Draws your hand live in a corner, with the gesture it recognizes.",
                &mut s.show_hand,
            );
        });
        if theme::link_row(ui, Icon::Gauge, "Benchmark", "Speed, accuracy and battery") {
            cx.next = Some(Page::Benchmark);
        }
        if theme::link_row(
            ui,
            Icon::Credits,
            "Credits",
            "Who made it, and what is inside",
        ) {
            cx.next = Some(Page::Credits);
        }
        ui.add_space(8.0);
        if theme::secondary(ui, "Reset all settings") {
            *s = Settings {
                onboarded: true,
                ..Default::default()
            };
            changed = true;
        }
        theme::note(ui, &format!("Version {}", tht_core::VERSION));
        if changed {
            cx.save();
        }
    });
}

const COLORS: [(u32, &str); 8] = [
    (0xE50914, "Red"),
    (0xFF7A00, "Orange"),
    (0xFFD400, "Yellow"),
    (0x2BD576, "Green"),
    (0x19C8FF, "Cyan"),
    (0x3D6BFF, "Blue"),
    (0xC04DFF, "Purple"),
    (0xFFFFFF, "White"),
];

fn cursor_style(ui: &mut Ui, style: &mut CursorStyle) -> bool {
    let mut changed = false;
    // Half dark, half light, because the cursor has to show up on both.
    let size = Vec2::new(ui.available_width(), 104.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, 16, theme::RAISED);
    let (dark, light) = rect.split_left_right_at_fraction(0.5);
    let round = CornerRadius {
        ne: 16,
        se: 16,
        ..CornerRadius::ZERO
    };
    ui.painter()
        .rect_filled(light, round, Color32::from_gray(235));
    // The arrow hangs from its tip.
    let shift = match style.shape {
        CursorShape::Arrow => Vec2::new(-10.0, -14.5) * style.size,
        _ => Vec2::ZERO,
    };
    for side in [dark, light] {
        art::cursor(ui.painter(), side.center() + shift, 1.0, 0.0, style);
    }
    ui.label(RichText::new("Shape").size(17.0));
    changed |= theme::choice(
        ui,
        &mut style.shape,
        &[
            (CursorShape::Ring, "Ring"),
            (CursorShape::Dot, "Dot"),
            (CursorShape::Arrow, "Arrow"),
            (CursorShape::Cross, "Cross"),
            (CursorShape::Target, "Target"),
        ],
    );
    ui.label(RichText::new("Color").size(17.0));
    changed |= colors(ui, &mut style.color);
    changed | theme::slider(ui, "Size", &mut style.size, CURSOR_SIZE, ("Small", "Large"))
}

/// Two rows of four, so each stays large enough to hit by hand.
fn colors(ui: &mut Ui, color: &mut u32) -> bool {
    let mut changed = false;
    let size = Vec2::new(ui.available_width(), 112.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let cell = Vec2::new(rect.width() / 4.0, rect.height() / 2.0);
    for (i, (value, name)) in COLORS.into_iter().enumerate() {
        let corner = rect.min + Vec2::new((i % 4) as f32, (i / 4) as f32) * cell;
        let area = Rect::from_min_size(corner, cell);
        let response = ui.interact(area, ui.scope_id().with(("color", name)), Sense::click());
        if response.clicked() && *color != value {
            *color = value;
            changed = true;
        }
        let selected = *color == value;
        response
            .widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, true, selected, name));
        let [_, r, g, b] = value.to_be_bytes();
        ui.painter()
            .circle_filled(area.center(), 17.0, Color32::from_rgb(r, g, b));
        if selected {
            ui.painter()
                .circle_stroke(area.center(), 23.0, Stroke::new(3.0, theme::TEXT));
        }
    }
    changed
}

fn can_resume(m: &tht_core::Mapping) -> bool {
    Hold::ALL
        .iter()
        .any(|h| m.action(*h) == Action::PauseResume)
}

/// A small hand that shows the gesture.
pub fn picture(ui: &mut Ui, size: Vec2, hold: Hold, hand: Handedness) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let art = HandArt {
        points: points(shape(hold, hand)),
        shift: Vec2::ZERO,
        left_handed: hand == Handedness::Left,
        active: &[],
        behind: theme::SURFACE,
        awake: 1.0,
    };
    art.draw(&ui.painter().with_clip_rect(rect), rect);
}

fn action_row(ui: &mut Ui, hold: Hold, hand: Handedness, action: &mut Action) -> bool {
    let text = gesture_name(hold);
    let before = *action;
    ui.horizontal(|ui| {
        picture(ui, Vec2::new(64.0, 84.0), hold, hand);
        ui.vertical(|ui| {
            let label = ui.label(RichText::new(text).size(17.0));
            egui::ComboBox::from_id_salt(text)
                .width(ui.available_width())
                .height(400.0)
                .selected_text(RichText::new(action_name(*action)).size(17.0))
                .show_ui(ui, |ui| {
                    for a in Action::ALL {
                        ui.selectable_value(action, a, RichText::new(action_name(a)).size(17.0));
                    }
                })
                .response
                .labelled_by(label.id);
        });
    });
    *action != before
}
