//! Milestone 1 screen: proves that rendering, touch, insets and the link to
//! the tracking process all work. Milestone 5 replaces it.

use egui::{Color32, CornerRadius, RichText, Ui, Vec2};

use crate::CoreStatus;

pub const BACKGROUND: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0D);
pub const SURFACE: Color32 = Color32::from_rgb(0x15, 0x15, 0x18);
pub const ACCENT: Color32 = Color32::from_rgb(0xE5, 0x09, 0x14);
const MUTED: Color32 = Color32::from_rgb(0xB4, 0xB4, 0xBC);

const MIN_TARGET: f32 = 56.0;

#[derive(Default)]
pub struct Screen {
    taps: u32,
    slider: f32,
}

pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        let v = &mut style.visuals;
        v.panel_fill = BACKGROUND;
        v.override_text_color = Some(Color32::WHITE);
        v.selection.bg_fill = ACCENT;
        v.slider_trailing_fill = true;
        style.spacing.item_spacing = Vec2::new(12.0, 12.0);
        style.spacing.interact_size.y = 48.0;
    });
}

impl Screen {
    /// Fills the window. The background reaches the screen edges; the content
    /// stays inside the safe area, which egui reports but does not apply.
    pub fn show(&mut self, ui: &mut Ui, core: Option<&CoreStatus>) {
        let frame = egui::Frame::new().fill(BACKGROUND);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let safe = ui.ctx().content_rect().shrink2(Vec2::new(20.0, 0.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(safe), |ui| {
                self.contents(ui, core);
            });
        });
    }

    fn contents(&mut self, ui: &mut Ui, core: Option<&CoreStatus>) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(24.0);
            ui.label(RichText::new("TecnoHandTracker").size(30.0).strong());
            ui.label(RichText::new("Build check").size(16.0).color(MUTED));
            ui.add_space(8.0);

            egui::Frame::new()
                .fill(SURFACE)
                .corner_radius(CornerRadius::same(16))
                .inner_margin(16.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let text = match core {
                        Some(c) => format!("Tracking core {} connected", c.version),
                        None => "Connecting to tracking core".to_owned(),
                    };
                    ui.label(RichText::new(text).size(18.0));
                    if let Some(c) = core {
                        let detail =
                            format!("Screens {} · core process {}", tht_core::VERSION, c.pid);
                        ui.label(RichText::new(detail).size(14.0).color(MUTED));
                    }
                });

            let button = egui::Button::new(RichText::new("Test tap").size(20.0).strong())
                .fill(ACCENT)
                .corner_radius(CornerRadius::same(16))
                .min_size(Vec2::new(ui.available_width(), MIN_TARGET));
            if ui.add(button).clicked() {
                self.taps += 1;
            }
            ui.label(RichText::new(format!("Taps: {}", self.taps)).size(18.0));

            ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(80.0);
            let label = ui.label(RichText::new("Test slider").size(18.0));
            ui.add(egui::Slider::new(&mut self.slider, 0.0..=100.0).fixed_decimals(0))
                .labelled_by(label.id);
        });
    }
}
