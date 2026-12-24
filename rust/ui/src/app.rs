//! Navigation and the frame around every page.

use egui::{Ui, Vec2};
use tht_core::Settings;

use crate::pages::{Calibration, Guide, Onboarding, benchmark, credits, home, modes, settings};
use crate::state::{Command, Model, RunState};
use crate::theme::BACKGROUND;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Onboarding,
    Guide,
    Calibration,
    Settings,
    Modes,
    Benchmark,
    Credits,
}

/// What a page may read and ask for.
pub struct Context<'a> {
    pub model: &'a Model,
    pub settings: &'a mut Settings,
    pub commands: &'a mut Vec<Command>,
    pub next: Option<Page>,
}

impl Context<'_> {
    pub fn send(&mut self, command: Command) {
        self.commands.push(command);
    }

    pub fn save(&mut self) {
        let command = Command::SaveSettings(Box::new(self.settings.clone()));
        self.commands.push(command);
    }

    pub fn is_tracking(&self) -> bool {
        matches!(
            self.model.status.state,
            RunState::Running | RunState::Paused
        )
    }
}

#[derive(Default)]
pub struct App {
    page: Page,
    settings: Settings,
    loaded: bool,
    edited_at: f64,
    onboarding: Onboarding,
    guide: Guide,
    calibration: Calibration,
}

/// Settings from the tracking process are older than a change made this recently.
const SETTLE_S: f64 = 1.0;

impl App {
    pub fn page(&self) -> Page {
        self.page
    }

    pub fn can_go_back(&self) -> bool {
        !matches!(self.page, Page::Home | Page::Onboarding)
    }

    /// Opens a page. Practice always ends with the page it was started on.
    pub fn open(&mut self, page: Page, commands: &mut Vec<Command>) {
        if self.guide.is_practising() || self.calibration.is_active() {
            commands.push(Command::Practice(false));
        }
        if self.page == Page::Benchmark {
            commands.push(Command::Benchmark(false));
        }
        self.guide = Guide::default();
        self.calibration = Calibration::default();
        self.page = page;
    }

    /// Fills the window. The background reaches the screen edges; the content
    /// stays inside the safe area, which egui reports but does not apply.
    pub fn show(&mut self, ui: &mut Ui, model: &Model, commands: &mut Vec<Command>) {
        let now = ui.input(|i| i.time);
        if let Some(settings) = &model.settings {
            if !self.loaded {
                self.loaded = true;
                self.settings = settings.clone();
                if !settings.onboarded {
                    self.page = Page::Onboarding;
                }
            } else if now - self.edited_at > SETTLE_S {
                self.settings = settings.clone();
            }
        }

        let frame = egui::Frame::new().fill(BACKGROUND);
        let mut next = None;
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            if !self.loaded {
                return; // A few milliseconds until the settings arrive.
            }
            let mut safe = ui.ctx().content_rect().shrink2(Vec2::new(20.0, 0.0));
            // Keeps lines readable on tablets and in landscape.
            let extra = (safe.width() - 560.0).max(0.0) / 2.0;
            safe = safe.shrink2(Vec2::new(extra, 0.0));
            let before = self.settings.clone();
            let mut cx = Context {
                model,
                settings: &mut self.settings,
                commands,
                next: None,
            };
            ui.scope_builder(egui::UiBuilder::new().max_rect(safe), |ui| {
                ui.set_clip_rect(ui.ctx().content_rect());
                match self.page {
                    Page::Home => home(ui, &mut cx),
                    Page::Onboarding => self.onboarding.show(ui, &mut cx),
                    Page::Guide => self.guide.show(ui, &mut cx),
                    Page::Calibration => self.calibration.show(ui, &mut cx),
                    Page::Settings => settings(ui, &mut cx),
                    Page::Modes => modes(ui, &mut cx),
                    Page::Benchmark => benchmark(ui, &mut cx),
                    Page::Credits => credits(ui, &mut cx),
                }
            });
            next = cx.next;
            if self.settings != before {
                self.edited_at = now;
            }
        });
        if let Some(page) = next {
            self.open(page, commands);
            ui.ctx().request_repaint();
        }
    }
}
