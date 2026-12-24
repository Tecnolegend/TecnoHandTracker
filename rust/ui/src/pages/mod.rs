mod benchmark;
mod calibration;
mod credits;
mod guide;
mod home;
mod modes;
mod onboarding;
mod settings;

pub use benchmark::benchmark;
pub use calibration::Calibration;
pub use credits::credits;
pub use guide::Guide;
pub use home::home;
pub use modes::modes;
pub use onboarding::Onboarding;
pub use settings::settings;

/// Scrolls if the screen is too small, for example in landscape.
fn scroll(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink(false)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.add_space(16.0);
            add(ui);
            ui.add_space(24.0);
        });
}
