use egui::{Rect, RichText, Role, Sense, Ui, Vec2, WidgetInfo};
use tht_core::{Hold, Mapping, Mode};

use super::settings::{action_name, picture};
use crate::app::{Context, Page};
use crate::theme::{self, ACCENT, RAISED, SURFACE, TEXT};

fn name(mode: Mode) -> &'static str {
    match mode {
        Mode::Everyday => "Everyday",
        Mode::Media => "Videos and music",
        Mode::Reading => "Reading and recipes",
        Mode::Presenting => "Presenting",
    }
}

fn purpose(mode: Mode) -> &'static str {
    match mode {
        Mode::Everyday => "Get around the phone without touching it.",
        Mode::Media => "The phone stands on the table and you sit back.",
        Mode::Reading => "Turn the page with wet or dirty hands.",
        Mode::Presenting => "Only the slides react, so you can talk with your hands.",
    }
}

/// The gestures that make the difference.
fn shown(mode: Mode) -> &'static [Hold] {
    match mode {
        Mode::Everyday => &[Hold::ThumbUp, Hold::Palm, Hold::Victory],
        Mode::Media => &[Hold::Three, Hold::Victory, Hold::Rock],
        Mode::Reading => &[Hold::Victory, Hold::Three, Hold::ThumbDown],
        Mode::Presenting => &[Hold::Victory, Hold::Three, Hold::Fist],
    }
}

/// For the first page.
pub fn in_use(mapping: &Mapping) -> &'static str {
    Mode::of(mapping).map_or("Your own gestures", name)
}

pub fn modes(ui: &mut Ui, cx: &mut Context) {
    super::scroll(ui, "modes", |ui| {
        if theme::page_header(ui, "Modes") {
            cx.next = Some(Page::Home);
        }
        theme::body(ui, "What do you want to do? A mode sets all held gestures.");
        let now = Mode::of(&cx.settings.mapping);
        for mode in Mode::ALL {
            if row(ui, mode, now == Some(mode), cx) && now != Some(mode) {
                cx.settings.mapping = mode.mapping();
                cx.save();
            }
        }
        theme::note(
            ui,
            if now.is_none() {
                "You use your own gestures. Choosing a mode replaces them."
            } else {
                "Pointing, clicking and scrolling are the same in every mode. A fist always pauses. You can change every gesture in Settings."
            },
        );
    });
}

/// The whole card can be pressed.
fn row(ui: &mut Ui, mode: Mode, selected: bool, cx: &Context) -> bool {
    let background = ui.painter().add(egui::Shape::Noop);
    let hand = cx.settings.handedness;
    let inner = egui::Frame::new().inner_margin(20.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            ui.painter()
                .circle_filled(dot.center(), 12.0, if selected { ACCENT } else { RAISED });
            if selected {
                ui.painter().circle_filled(dot.center(), 5.0, TEXT);
            }
            ui.add(
                egui::Label::new(RichText::new(name(mode)).font(theme::bold(20.0)))
                    .selectable(false),
            );
        });
        ui.add(egui::Label::new(RichText::new(purpose(mode)).size(16.0)).selectable(false));
        let width = ui.available_width() / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for &hold in shown(mode) {
                ui.vertical(|ui| {
                    picture(ui, Vec2::new(width, 92.0), hold, hand);
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        action_name(mode.mapping().action(hold)),
                        egui::FontId::proportional(13.0),
                        TEXT,
                    );
                });
            }
        });
    });
    let rect: Rect = inner.response.rect;
    let response = ui.interact(rect, ui.scope_id().with(name(mode)), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, name(mode)));
    let fill = if response.is_pointer_button_down_on() {
        RAISED
    } else {
        SURFACE
    };
    ui.painter()
        .set(background, egui::Shape::rect_filled(rect, 24.0, fill));
    response.clicked()
}
