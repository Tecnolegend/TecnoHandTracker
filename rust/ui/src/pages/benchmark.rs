use egui::{Rect, RichText, Sense, Ui, Vec2};

use crate::app::{Context, Page};
use crate::state::Command;
use crate::theme;

pub fn benchmark(ui: &mut Ui, cx: &mut Context) {
    super::scroll(ui, "benchmark", |ui| {
        let status = &cx.model.status;
        let running = status.benchmark_running;
        if theme::page_header(ui, "Benchmark") {
            cx.next = Some(Page::Settings);
        }
        theme::body(
            ui,
            "A hard test of speed and accuracy on this phone: a painted hand waves fast, in the dark, far away and in front of walls in the color of skin.",
        );
        theme::note(
            ui,
            "Takes a few minutes. Tracking stops, the camera stays off. Unplug the charger, or the battery cannot be measured, and leave this page open.",
        );
        ui.add_space(8.0);
        if running {
            let size = Vec2::new(ui.available_width(), 12.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(rect, 6, theme::RAISED);
            let part = size.x * status.benchmark_progress.clamp(0.0, 1.0);
            let part = Rect::from_min_size(rect.min, Vec2::new(part, size.y));
            ui.painter().rect_filled(part, 6, theme::ACCENT);
            ui.add_space(8.0);
        }
        if !status.benchmark.is_empty() {
            theme::card(ui, |ui| {
                ui.label(RichText::new(status.benchmark.trim()).size(16.0));
            });
        }
        ui.add_space(8.0);
        if running {
            if theme::secondary(ui, "Stop the test") {
                cx.send(Command::Benchmark(false));
            }
        } else if theme::primary(ui, "Start the test") {
            cx.send(Command::Benchmark(true));
        }
    });
}
