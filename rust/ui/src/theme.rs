//! Colours and the few controls all screens share.

use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, RichText, Role, Sense, Stroke, Ui,
    Vec2, WidgetInfo,
};

pub const BACKGROUND: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0D);
pub const SURFACE: Color32 = Color32::from_rgb(0x15, 0x15, 0x18);
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x26, 0x2B);
pub const ACCENT: Color32 = Color32::from_rgb(0xE5, 0x09, 0x14);
pub const TEXT: Color32 = Color32::WHITE;
pub const MUTED: Color32 = Color32::from_rgb(0xB4, 0xB4, 0xBC);

const RADIUS: u8 = 16;
const BUTTON_HEIGHT: f32 = 60.0;
const ROW_HEIGHT: f32 = 56.0;

pub fn apply_theme(ctx: &egui::Context) {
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
            w.corner_radius = CornerRadius::same(12);
            w.expansion = 0.0;
        }
        style.spacing.item_spacing = Vec2::new(12.0, 12.0);
        style.spacing.interact_size.y = 48.0;
        style.spacing.button_padding = Vec2::new(16.0, 8.0);
        style.interaction.selectable_labels = false;
    });
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(30.0).strong());
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).size(20.0).strong());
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
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn block_button(ui: &mut Ui, text: &str, fill: Color32) -> bool {
    let size = Vec2::new(ui.available_width(), BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let fill = pressed(&response, fill);
    ui.painter().rect_filled(rect, RADIUS, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(19.0),
        TEXT,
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
    block_button(ui, text, ACCENT)
}

pub fn secondary(ui: &mut Ui, text: &str) -> bool {
    block_button(ui, text, RAISED)
}

/// Back arrow and page title.
pub fn page_header(ui: &mut Ui, text: &str) -> bool {
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Back"));
        let c = rect.center();
        let stroke = Stroke::new(2.5, pressed(&response, TEXT));
        let (tip, reach) = (Pos2::new(c.x - 9.0, c.y), 8.0);
        for end in [
            Pos2::new(tip.x + reach, tip.y - reach),
            Pos2::new(tip.x + reach, tip.y + reach),
            Pos2::new(c.x + 11.0, c.y),
        ] {
            ui.painter().line_segment([tip, end], stroke);
        }
        ui.label(RichText::new(text).size(26.0).strong());
        response.clicked()
    })
    .inner
}

/// A full-width row that opens another page.
pub fn link_row(ui: &mut Ui, text: &str, detail: &str) -> bool {
    let size = Vec2::new(ui.available_width(), 72.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let p = ui.painter();
    p.rect_filled(rect, RADIUS, pressed(&response, SURFACE));
    let left = rect.left() + 18.0;
    let font = FontId::proportional;
    p.text(
        Pos2::new(left, rect.top() + 25.0),
        Align2::LEFT_CENTER,
        text,
        font(18.0),
        TEXT,
    );
    p.text(
        Pos2::new(left, rect.top() + 49.0),
        Align2::LEFT_CENTER,
        detail,
        font(14.0),
        MUTED,
    );
    let tip = Pos2::new(rect.right() - 20.0, rect.center().y);
    for dy in [-7.0, 7.0] {
        p.line_segment([tip, tip + Vec2::new(-7.0, dy)], Stroke::new(2.0, MUTED));
    }
    response.clicked()
}

/// Returns true if the value changed.
pub fn switch(ui: &mut Ui, text: &str, detail: &str, on: &mut bool) -> bool {
    let width = ui.available_width() - 70.0;
    let font = FontId::proportional(14.0);
    let galley = ui
        .painter()
        .layout(detail.to_owned(), font, MUTED, width.max(80.0));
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
    ui.painter().rect_filled(rect, 12, RAISED);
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
            ui.painter().rect_filled(cell.shrink(3.0), 10, ACCENT);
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
        .add(egui::Slider::new(value, range).show_value(false))
        .labelled_by(label.id);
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
