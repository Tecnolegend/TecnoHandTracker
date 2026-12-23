use egui::{Align2, FontId, Role, Sense, Stroke, Ui, Vec2, WidgetInfo};

use crate::app::{Context, Page};
use crate::state::{Command, RunState};
use crate::theme::{self, ACCENT, RAISED, SURFACE, TEXT};

pub fn home(ui: &mut Ui, cx: &mut Context) {
    super::scroll(ui, "home", |ui| {
        theme::title(ui, "TecnoHandTracker");
        ui.add_space(8.0);
        let status = &cx.model.status;
        let on = !matches!(status.state, RunState::Stopped | RunState::Error);
        if switch_button(ui, on) {
            let command = if on { Command::Stop } else { Command::Start };
            if on || cx.model.permissions.camera {
                cx.send(command);
            } else {
                cx.send(Command::AskCamera);
            }
        }
        let (headline, detail) = describe(cx);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(headline).size(22.0).strong());
            theme::note(ui, &detail);
        });
        ui.add_space(4.0);

        match cx.model.status.state {
            RunState::Running | RunState::Paused | RunState::Starting => {
                if theme::secondary(ui, "Pause and turn camera off") {
                    cx.send(Command::Pause);
                }
            }
            RunState::CameraOff if theme::primary(ui, "Resume") => cx.send(Command::Resume),
            _ => {}
        }
        if !cx.model.permissions.accessibility {
            theme::card(ui, |ui| {
                theme::body(ui, "The cursor is off");
                theme::note(
                    ui,
                    "Turn on the accessibility service so your hand can control other apps.",
                );
                if theme::secondary(ui, "Set up") {
                    cx.next = Some(Page::Onboarding);
                }
            });
        }
        for (page, text, detail) in [
            (Page::Guide, "Guide", "Learn and practise every gesture"),
            (
                Page::Calibration,
                "Calibrate",
                "Fit the cursor to your hand",
            ),
            (Page::Settings, "Settings", "Speed, gestures and animations"),
        ] {
            if theme::link_row(ui, text, detail) {
                cx.next = Some(page);
            }
        }
    });
}

/// The large Start and Stop button. It looks like the cursor it switches on.
fn switch_button(ui: &mut Ui, on: bool) -> bool {
    let size = Vec2::new(ui.available_width(), 220.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let center = rect.center();
    let button = egui::Rect::from_center_size(center, Vec2::splat(204.0));
    let response = ui.interact(button, ui.scope_id().with("switch"), Sense::click());
    let text = if on { "Stop" } else { "Start" };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let press =
        ui.ctx()
            .animate_bool_with_time(response.id, response.is_pointer_button_down_on(), 0.12);
    let radius = 94.0 - 6.0 * press;
    let p = ui.painter();
    p.circle_filled(center, radius, if on { SURFACE } else { ACCENT });
    let ring = if on { ACCENT } else { RAISED };
    p.circle_stroke(center, radius + 4.0, Stroke::new(8.0, ring));
    p.text(
        center,
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(34.0),
        TEXT,
    );
    response.clicked()
}

fn describe(cx: &Context) -> (&'static str, String) {
    let s = &cx.model.status;
    let text = |s: &str| s.to_owned();
    match s.state {
        RunState::Stopped => ("Off", text("The camera is off.")),
        RunState::Starting => ("Starting", text("Opening the front camera.")),
        RunState::Running if s.fps > 0.0 => (
            "Running",
            format!(
                "{:.0} frames per second, {:.0} ms detection",
                s.fps, s.inference_ms
            ),
        ),
        RunState::Running => ("Running", text("Hold your hand in front of the camera.")),
        RunState::Paused => ("Paused", text("Hold a fist for 2 seconds to resume.")),
        RunState::CameraOff => ("Paused", text("The camera is off.")),
        RunState::Locked => ("Waiting", text("Continues when you unlock the phone.")),
        RunState::Error => ("Not working", s.error.clone()),
    }
}
