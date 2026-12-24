use egui::{Ui, Vec2};
use tht_core::landmark::INDEX_TIP;
use tht_core::pose::{Shape, points};
use tht_core::{Handedness, Settings};

use crate::app::{Context, Page};
use crate::art::{self, HandArt};
use crate::state::Command;
use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Step {
    #[default]
    Welcome,
    Camera,
    Notifications,
    Accessibility,
    Done,
}

#[derive(Default)]
pub struct Onboarding {
    step: Step,
    help: bool,
}

impl Onboarding {
    pub fn show(&mut self, ui: &mut Ui, cx: &mut Context) {
        super::scroll(ui, ("onboarding", self.step as u8), |ui| {
            // What the service does and the button to agree belong on one screen, so there is no
            // room for a picture.
            if self.step != Step::Accessibility || cx.model.permissions.accessibility {
                self.hand(ui, cx.settings);
            }
            match self.step {
                Step::Welcome => self.welcome(ui),
                Step::Camera => self.camera(ui, cx),
                Step::Notifications => self.notifications(ui, cx),
                Step::Accessibility => self.accessibility(ui, cx),
                Step::Done => self.done(ui, cx),
            }
        });
    }

    /// Each step has its own gesture. The last one is lit.
    fn hand(&self, ui: &mut Ui, settings: &Settings) {
        let height = (ui.ctx().content_rect().height() * 0.33).clamp(150.0, 320.0);
        let size = Vec2::new(ui.available_width(), height);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let shape = match self.step {
            Step::Welcome => Shape::Point,
            Step::Camera => Shape::Palm,
            Step::Notifications => Shape::Victory,
            Step::Accessibility => Shape::IndexPinch,
            Step::Done => Shape::ThumbUp,
        };
        let lit = f32::from(self.step == Step::Done);
        let (painter, behind) = art::stage(ui, rect, lit);
        let frame = egui::Rect::from_min_max(rect.min + Vec2::new(0.0, 26.0), rect.max);
        let drawn = HandArt {
            points: points(shape),
            shift: Vec2::ZERO,
            left_handed: settings.handedness == Handedness::Left,
            active: &[],
            behind,
            awake: 1.0,
        }
        .draw(&painter, frame);
        if self.step == Step::Welcome {
            let at = drawn[INDEX_TIP] + Vec2::new(0.0, -24.0);
            art::cursor(&painter, at, 1.2, 0.0, &settings.cursor);
        }
    }

    fn welcome(&mut self, ui: &mut Ui) {
        theme::title(ui, "Use your phone without touching it");
        theme::body(
            ui,
            "Point with your index finger to move a cursor. Pinch to tap.",
        );
        theme::body(
            ui,
            "Three permissions are needed. Each one is explained before you decide.",
        );
        theme::note(
            ui,
            "Everything happens on this phone. The app has no internet access and saves no pictures.",
        );
        if theme::primary(ui, "Continue") {
            self.step = Step::Camera;
        }
    }

    fn camera(&mut self, ui: &mut Ui, cx: &mut Context) {
        theme::title(ui, "Camera");
        theme::body(ui, "The front camera sees where your hand is.");
        theme::note(
            ui,
            "It only runs while tracking is on, and turns off when the screen locks. A notification shows whenever tracking is on.",
        );
        if cx.model.permissions.camera {
            granted(ui);
            if theme::primary(ui, "Continue") {
                self.step = Step::Notifications;
            }
        } else if theme::primary(ui, "Allow camera") {
            cx.send(Command::AskCamera);
        }
    }

    fn notifications(&mut self, ui: &mut Ui, cx: &mut Context) {
        theme::title(ui, "Notifications");
        theme::body(
            ui,
            "While tracking is on, a notification lets you pause or stop it from anywhere.",
        );
        if cx.model.permissions.notifications {
            granted(ui);
            if theme::primary(ui, "Continue") {
                self.step = Step::Accessibility;
            }
            return;
        }
        if theme::primary(ui, "Allow notifications") {
            cx.send(Command::AskNotifications);
        }
        if theme::secondary(ui, "Continue without") {
            self.step = Step::Accessibility;
        }
    }

    /// Says what the service does before the user can open the system page.
    fn accessibility(&mut self, ui: &mut Ui, cx: &mut Context) {
        theme::title(ui, "Accessibility service");
        if cx.model.permissions.accessibility {
            granted(ui);
            if theme::primary(ui, "Continue") {
                self.step = Step::Done;
            }
            return;
        }
        theme::body(
            ui,
            "TecnoHandTracker uses Android's AccessibilityService to control your phone with your hand.",
        );
        theme::card(ui, |ui| {
            theme::body(ui, "It uses this to");
            theme::note(ui, "Show the cursor above other apps");
            theme::note(ui, "Tap, long press and swipe where you point");
            theme::note(ui, "Go Back, Home and to Recents");
            theme::note(
                ui,
                "See which app is in front, for the open and close animation",
            );
            theme::note(
                ui,
                "Find where buttons are, only if you turn on Auto aim in Settings",
            );
        });
        theme::card(ui, |ui| {
            theme::body(ui, "It never");
            theme::note(ui, "Uses texts or passwords from your screen");
            theme::note(ui, "Saves or sends anything");
        });
        if theme::primary(ui, "I agree, open settings") {
            cx.send(Command::OpenAccessibility);
        }
        theme::note(
            ui,
            "In the list, choose TecnoHandTracker and turn it on. It may be under Downloaded apps.",
        );
        if theme::secondary(ui, "Not now") {
            self.step = Step::Done;
        }
        if theme::secondary(ui, "It is greyed out or blocked") {
            self.help = !self.help;
        }
        if self.help {
            theme::card(ui, |ui| {
                theme::body(ui, "Android 13 and newer");
                theme::note(
                    ui,
                    "Android blocks this for apps that were not installed from a store. First try to turn the service on once. Then open App info, tap the three dots at the top right, and choose Allow restricted settings. After that the switch works.",
                );
                if theme::secondary(ui, "Open App info") {
                    cx.send(Command::OpenAppInfo);
                }
                theme::body(ui, "Advanced Protection");
                theme::note(
                    ui,
                    "If Advanced Protection is on, Android 17 can block this service completely. The app cannot change that. You would have to turn Advanced Protection off, which makes your phone less protected.",
                );
            });
        }
    }

    fn done(&mut self, ui: &mut Ui, cx: &mut Context) {
        theme::title(ui, "Ready");
        if cx.model.permissions.accessibility {
            theme::body(ui, "Learn the gestures first. It takes about two minutes.");
        } else {
            theme::body(
                ui,
                "Without the accessibility service you can look around, but the cursor stays off. You can turn it on later from the home page.",
            );
        }
        let guide = theme::primary(ui, "Open the guide");
        if guide || theme::secondary(ui, "Skip") {
            cx.settings.onboarded = true;
            cx.save();
            self.step = Step::Welcome;
            cx.next = Some(if guide { Page::Guide } else { Page::Home });
        }
    }
}

fn granted(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
        art::check_mark(ui.painter(), rect.center(), 13.0);
        theme::body(ui, "Allowed");
    });
}
