//! Colours, type and the few controls all screens share.
//!
//! Red means that something is on: the camera sees you, a switch is set, a ring fills up. What
//! can be pressed is white or gray.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    Response, RichText, Role, Sense, Stroke, Ui, Vec2, WidgetInfo,
};

pub const BACKGROUND: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0D);
pub const SURFACE: Color32 = Color32::from_rgb(0x15, 0x15, 0x18);
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x26, 0x2B);
pub const ACCENT: Color32 = Color32::from_rgb(0xE5, 0x09, 0x14);
pub const TEXT: Color32 = Color32::WHITE;
pub const MUTED: Color32 = Color32::from_rgb(0xB4, 0xB4, 0xBC);

/// Panels are round, buttons rounder.
const PANEL: u8 = 24;
const BUTTON: u8 = 30;
const BUTTON_HEIGHT: f32 = 60.0;
const ROW_HEIGHT: f32 = 56.0;
const BOLD: &str = "bold";

/// Archivo, see `fonts/OFL.txt`: letters from U+0020 to U+017F, the bold one is wider.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, family, data) in [
        (
            "Archivo",
            FontFamily::Proportional,
            &include_bytes!("../fonts/Archivo-Regular.ttf")[..],
        ),
        (
            "Archivo Bold",
            FontFamily::Name(BOLD.into()),
            &include_bytes!("../fonts/Archivo-Bold.ttf")[..],
        ),
    ] {
        let data = Arc::new(FontData::from_static(data));
        fonts.font_data.insert(name.to_owned(), data);
        let mut chain = vec![name.to_owned()];
        chain.extend(fallback.iter().cloned());
        fonts.families.insert(family, chain);
    }
    fonts
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.add_plugin(crate::accessibility::SizedNodes);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        let v = &mut style.visuals;
        v.panel_fill = BACKGROUND;
        v.window_fill = RAISED;
        v.window_stroke = Stroke::NONE;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT;
        v.slider_trailing_fill = true;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.bg_fill = RAISED;
            w.weak_bg_fill = RAISED;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(2.0, TEXT);
            w.corner_radius = CornerRadius::same(16);
            w.expansion = 0.0;
        }
        style.spacing.item_spacing = Vec2::new(12.0, 12.0);
        style.spacing.interact_size.y = 48.0;
        style.spacing.button_padding = Vec2::new(16.0, 8.0);
        style.spacing.slider_rail_height = 10.0;
        style.interaction.selectable_labels = false;
    });
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(30.0)).line_height(Some(35.0)));
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(16.0);
    ui.label(RichText::new(text).font(bold(20.0)));
}

pub fn body(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(17.0).line_height(Some(24.0)));
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(15.0)
            .line_height(Some(21.0))
            .color(MUTED),
    );
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(SURFACE)
        .corner_radius(CornerRadius::same(PANEL))
        .inner_margin(20.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

#[derive(Clone, Copy)]
struct Paint {
    fill: Color32,
    text: Color32,
}

/// The one thing to do next.
const PRIMARY: Paint = Paint {
    fill: TEXT,
    text: BACKGROUND,
};
const SECONDARY: Paint = Paint {
    fill: RAISED,
    text: TEXT,
};

fn block_button(ui: &mut Ui, text: &str, width: f32, paint: Paint) -> bool {
    let size = Vec2::new(width, BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let fill = pressed(&response, paint.fill);
    let p = ui.painter();
    p.rect_filled(rect, BUTTON, fill);
    if response.has_focus() {
        let around = Stroke::new(3.0, ACCENT);
        p.rect_stroke(rect, BUTTON, around, egui::StrokeKind::Inside);
    }
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        bold(18.0),
        paint.text,
    );
    response.clicked()
}

fn pressed(response: &Response, color: Color32) -> Color32 {
    if response.is_pointer_button_down_on() {
        color.lerp_to_gamma(BACKGROUND, 0.3)
    } else {
        color
    }
}

pub fn primary(ui: &mut Ui, text: &str) -> bool {
    block_button(ui, text, ui.available_width(), PRIMARY)
}

pub fn secondary(ui: &mut Ui, text: &str) -> bool {
    block_button(ui, text, ui.available_width(), SECONDARY)
}

/// Back and forward side by side. Returns which one was pressed.
pub fn back_and_next(ui: &mut Ui, back: &str, next: &str) -> (bool, bool) {
    ui.horizontal(|ui| {
        let width = ui.available_width() - ui.spacing().item_spacing.x;
        (
            block_button(ui, back, width * 0.38, SECONDARY),
            block_button(ui, next, width * 0.62, PRIMARY),
        )
    })
    .inner
}

/// Back arrow and page title.
pub fn page_header(ui: &mut Ui, text: &str) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Back"));
        // The arrow lines up with the text below, the target around it stays large.
        let c = rect.left_center() + Vec2::new(12.0, 0.0);
        let stroke = Stroke::new(3.0, pressed(&response, TEXT));
        let (tip, reach) = (Pos2::new(c.x - 11.0, c.y), 9.0);
        for end in [
            Pos2::new(tip.x + reach, tip.y - reach),
            Pos2::new(tip.x + reach, tip.y + reach),
            Pos2::new(c.x + 11.0, c.y),
        ] {
            ui.painter().line_segment([tip, end], stroke);
            ui.painter().circle_filled(end, 1.5, stroke.color);
        }
        ui.painter().circle_filled(tip, 1.5, stroke.color);
        ui.label(RichText::new(text).font(bold(24.0)));
        response.clicked()
    })
    .inner
}

#[derive(Clone, Copy)]
pub enum Icon {
    Hand,
    Corners,
    Sliders,
    Gauge,
    Missing,
    Mode,
    Credits,
}

/// A full-width row that opens another page.
pub fn link_row(ui: &mut Ui, icon: Icon, text: &str, detail: &str) -> bool {
    let size = Vec2::new(ui.available_width(), 68.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let p = ui.painter();
    if response.is_pointer_button_down_on() || response.has_focus() {
        p.rect_filled(rect.expand2(Vec2::new(10.0, 0.0)), PANEL, SURFACE);
    }
    let middle = rect.left_center() + Vec2::new(24.0, 0.0);
    p.circle_filled(middle, 24.0, RAISED);
    crate::art::icon(p, middle, icon);
    let left = rect.left() + 64.0;
    p.text(
        Pos2::new(left, rect.top() + 23.0),
        Align2::LEFT_CENTER,
        text,
        bold(18.0),
        TEXT,
    );
    p.text(
        Pos2::new(left, rect.top() + 46.0),
        Align2::LEFT_CENTER,
        detail,
        FontId::proportional(15.0),
        MUTED,
    );
    response.clicked()
}

/// Returns true if the value changed.
pub fn switch(ui: &mut Ui, text: &str, detail: &str, on: &mut bool) -> bool {
    let width = ui.available_width() - 70.0;
    let font = FontId::proportional(15.0);
    let mut job = LayoutJob::simple(detail.to_owned(), font, MUTED, width.max(80.0));
    for section in &mut job.sections {
        section.format.line_height = Some(20.0);
    }
    let galley = ui.painter().layout_job(job);
    let height = (galley.size().y + 38.0).max(ROW_HEIGHT);
    let size = Vec2::new(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, text));
    let p = ui.painter();
    p.text(
        Pos2::new(rect.left(), rect.top() + 15.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(17.0),
        TEXT,
    );
    p.galley(Pos2::new(rect.left(), rect.top() + 30.0), galley, MUTED);
    let track = Rect::from_center_size(
        Pos2::new(rect.right() - 28.0, rect.center().y),
        Vec2::new(54.0, 32.0),
    );
    p.rect_filled(track, 16, if *on { ACCENT } else { RAISED });
    let x = if *on {
        track.right() - 16.0
    } else {
        track.left() + 16.0
    };
    p.circle_filled(Pos2::new(x, track.center().y), 11.0, TEXT);
    response.clicked()
}

/// One of a few values, side by side. Returns true if the value changed.
pub fn choice<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let size = Vec2::new(ui.available_width(), 48.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, 24, RAISED);
    let width = rect.width() / options.len() as f32;
    let mut changed = false;
    for (i, &(option, text)) in options.iter().enumerate() {
        let left = rect.left() + width * i as f32;
        let cell = Rect::from_min_size(Pos2::new(left, rect.top()), Vec2::new(width, 48.0));
        let response = ui.interact(cell, ui.scope_id().with(("choice", text)), Sense::click());
        if response.clicked() && *value != option {
            *value = option;
            changed = true;
        }
        let selected = *value == option;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, text));
        if selected {
            ui.painter().rect_filled(cell.shrink(4.0), 20, ACCENT);
        }
        ui.painter().text(
            cell.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(16.0),
            TEXT,
        );
    }
    changed
}

/// Returns true when the finger lets go of a changed value.
pub fn slider(
    ui: &mut Ui,
    text: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    ends: (&str, &str),
) -> bool {
    let label = ui.label(RichText::new(text).size(17.0));
    ui.spacing_mut().slider_width = ui.available_width() - 4.0;
    let response = ui
        .add(egui::Slider::new(&mut *value, range.clone()).show_value(false))
        .labelled_by(label.id);
    // The same place as egui's own handle, which has the color of the line.
    let ends_at = response.rect.height() / 2.5;
    let at = egui::remap_clamp(*value, range, response.rect.x_range().shrink(ends_at));
    let knob = Pos2::new(at, response.rect.center().y);
    let grown = if response.dragged() { 15.0 } else { 13.0 };
    ui.painter().circle_filled(knob, ends_at + 2.0, SURFACE);
    ui.painter().circle_filled(knob, grown, TEXT);
    let size = Vec2::new(ui.available_width(), 18.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let font = FontId::proportional(14.0);
    let p = ui.painter();
    p.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        ends.0,
        font.clone(),
        MUTED,
    );
    p.text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        ends.1,
        font,
        MUTED,
    );
    response.drag_stopped() || (response.changed() && !response.dragged())
}
