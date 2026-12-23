use egui::{RichText, Ui};
use tht_core::{Action, Handedness, Settings, Transitions, settings::SENSITIVITY};

use crate::app::{Context, Page};
use crate::theme;

pub fn action_name(action: Action) -> &'static str {
    match action {
        Action::None => "Nothing",
        Action::Back => "Back",
        Action::Home => "Home",
        Action::Recents => "Recent apps",
        Action::PauseResume => "Pause and resume",
        Action::Notifications => "Notifications",
        Action::QuickSettings => "Quick settings",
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
            ui.label(RichText::new("Hand you use").size(17.0));
            changed |= theme::choice(
                ui,
                &mut s.handedness,
                &[(Handedness::Left, "Left"), (Handedness::Right, "Right")],
            );
        });
        if theme::link_row(ui, "Calibrate", "Reach every corner, pinch reliably") {
            cx.next = Some(Page::Calibration);
        }

        theme::heading(ui, "Gestures");
        theme::card(ui, |ui| {
            let m = &mut s.mapping;
            for (text, action) in [
                ("Thumb up, half a second", &mut m.thumb_up),
                ("Open palm, 1 second", &mut m.palm),
                ("Two fingers, 1 second", &mut m.victory),
                ("Fist, 2 seconds", &mut m.fist),
            ] {
                changed |= action_row(ui, text, action);
            }
            theme::note(
                ui,
                "Thumb and index finger always tap, long press and drag. Thumb and middle finger scroll.",
            );
            if !can_resume(m) {
                theme::note(
                    ui,
                    "No gesture pauses tracking now. Use the notification or this app.",
                );
            }
        });

        theme::heading(ui, "Scrolling");
        theme::card(ui, |ui| {
            changed |= theme::switch(
                ui,
                "Reverse direction",
                "Curling your index finger goes up instead of down.",
                &mut s.reverse_scroll,
            );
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
        });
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

fn can_resume(m: &tht_core::Mapping) -> bool {
    [m.thumb_up, m.palm, m.victory, m.fist].contains(&Action::PauseResume)
}

fn action_row(ui: &mut Ui, text: &str, action: &mut Action) -> bool {
    let before = *action;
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
    *action != before
}
