use egui::{Rect, RichText, Sense, Ui, Vec2};
use tht_core::pose::{Shape, blend};
use tht_core::{Handedness, landmark::INDEX_TIP};

use crate::app::{Context, Page};
use crate::art::{self, HandArt};
use crate::state::{Command, RunState};
use crate::theme::{self, Icon};

pub fn home(ui: &mut Ui, cx: &mut Context) {
    super::scroll(ui, "home", |ui| {
        hand(ui, cx);
        ui.add_space(8.0);
        let (headline, detail) = describe(cx);
        ui.spacing_mut().item_spacing.y = 4.0;
        theme::title(ui, headline);
        theme::note(ui, &detail);
        ui.spacing_mut().item_spacing.y = 12.0;
        ui.add_space(4.0);

        let state = cx.model.status.state;
        if matches!(state, RunState::Stopped | RunState::Error) {
            if theme::primary(ui, "Start") {
                cx.send(if cx.model.permissions.camera {
                    Command::Start
                } else {
                    Command::AskCamera
                });
            }
        } else {
            let resume = state == RunState::CameraOff;
            let (stop, other) =
                theme::back_and_next(ui, "Stop", if resume { "Resume" } else { "Pause camera" });
            if stop {
                cx.send(Command::Stop);
            } else if other {
                cx.send(if resume {
                    Command::Resume
                } else {
                    Command::Pause
                });
            }
        }
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        if !cx.model.permissions.accessibility
            && theme::link_row(
                ui,
                Icon::Missing,
                "Turn on the cursor",
                "Needs the accessibility service",
            )
        {
            cx.next = Some(Page::Onboarding);
        }
        for (page, icon, text, detail) in [
            (
                Page::Guide,
                Icon::Hand,
                "Guide",
                "Learn and practise every gesture",
            ),
            (
                Page::Modes,
                Icon::Mode,
                "Modes",
                super::modes::in_use(&cx.settings.mapping),
            ),
            (
                Page::Settings,
                Icon::Sliders,
                "Settings",
                "Cursor, gestures and speed",
            ),
        ] {
            if theme::link_row(ui, icon, text, detail) {
                cx.next = Some(page);
            }
        }
    });
}

/// Shows what tracking is doing: dark while the camera is off, lit on red while it looks for you,
/// a fist while paused.
fn hand(ui: &mut Ui, cx: &Context) {
    let state = cx.model.status.state;
    let sees = matches!(state, RunState::Running | RunState::Paused);
    let paused = matches!(state, RunState::Paused | RunState::CameraOff);
    // All rows below have to stay in sight, also with the one about the cursor.
    let share = if cx.model.permissions.accessibility {
        0.38
    } else {
        0.28
    };
    let height = (ui.ctx().content_rect().height() * share).clamp(170.0, 380.0);
    let size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let time = if cx.settings.reduce_motion { 0.0 } else { 0.35 };
    let toward = |name, on| {
        let id = ui.scope_id().with(name);
        egui::emath::easing::cubic_out(ui.ctx().animate_bool_with_time(id, on, time))
    };
    let (lit, fist) = (toward("lit", sees), toward("fist", paused));
    let (painter, behind) = art::stage(ui, rect, lit);
    let frame = Rect::from_min_max(rect.min + Vec2::new(0.0, 34.0), rect.max);
    let drawn = HandArt {
        points: blend(Shape::Point, Shape::Fist, fist),
        shift: Vec2::new(0.12, 0.0),
        left_handed: cx.settings.handedness == Handedness::Left,
        active: &[],
        behind,
        awake: lit,
    }
    .draw(&painter, frame);
    if lit * (1.0 - fist) > 0.9 {
        let style = art::on_stage(&cx.settings.cursor, lit);
        let above = Vec2::new(0.0, -26.0);
        art::cursor(&painter, drawn[INDEX_TIP] + above, 1.3, 0.0, &style);
    }
    // In a child of its own, so what follows still starts below the stage.
    ui.new_child(egui::UiBuilder::new().max_rect(rect))
        .label(RichText::new("TecnoHandTracker").font(theme::bold(18.0)));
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
