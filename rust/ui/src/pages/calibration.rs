use egui::{Align2, Rect, Ui, Vec2};
use tht_core::pose::{Shape, points};
use tht_core::{Area, Handedness, Vec2 as Point, area_from_corners, pinch_threshold};

use crate::app::{Context, Page};
use crate::art::{self, HandArt};
use crate::state::{Command, LiveFrame};
use crate::theme::{self, ACCENT, RAISED};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Intro,
    Corner(usize),
    Open,
    Closed,
    Result(Result<(Area, f32), &'static str>),
}

#[derive(Default)]
pub struct Calibration {
    step: Step,
    steady: Steady,
    corners: [Point; 4],
    open: f32,
}

/// Averages a value once it has stayed the same for a while.
#[derive(Default)]
struct Steady {
    since: f64,
    anchor: Option<Point>,
    sum: Point,
    count: u32,
    /// The value has to leave here before a new one counts.
    leave: Option<Point>,
}

const HOLD_S: f64 = 0.9;
const POINT_SPREAD: f32 = 0.045;
const PINCH_SPREAD: f32 = 0.12;
const LEAVE: f32 = 0.06;

impl Steady {
    fn add(&mut self, value: Point, spread: f32, now: f64) -> Option<Point> {
        if self.leave.is_some_and(|old| old.distance(value) < LEAVE) {
            return None;
        }
        self.leave = None;
        if !self.anchor.is_some_and(|a| a.distance(value) <= spread) {
            self.anchor = Some(value);
            self.since = now;
            self.sum = Point::default();
            self.count = 0;
        }
        // Nobody holds a hand perfectly still in the air: slow drift is fine.
        self.anchor = self.anchor.map(|a| a.lerp(value, 0.1));
        self.sum = self.sum + value;
        self.count += 1;
        (now - self.since >= HOLD_S && self.count >= 5)
            .then(|| self.sum * (1.0 / self.count as f32))
    }

    fn lost(&mut self) {
        self.anchor = None;
    }

    fn progress(&self, now: f64) -> f32 {
        self.anchor
            .map_or(0.0, |_| ((now - self.since) / HOLD_S) as f32)
    }
}

impl Calibration {
    pub fn is_active(&self) -> bool {
        matches!(self.step, Step::Corner(_) | Step::Open | Step::Closed)
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Context) {
        let now = ui.input(|i| i.time);
        if self.is_active() {
            if cx.is_tracking() {
                for frame in &cx.model.frames {
                    self.sample(frame, now);
                }
                if !self.is_active() {
                    cx.send(Command::Practice(false));
                }
            } else {
                self.step = Step::Intro;
                cx.send(Command::Practice(false));
            }
            ui.ctx().request_repaint();
        }
        super::scroll(ui, "calibration", |ui| {
            // The corner target sits at the edge of the screen, so leave it room.
            if matches!(self.step, Step::Corner(_)) {
                ui.add_space(ui.ctx().content_rect().height() * 0.22);
            } else if theme::page_header(ui, "Calibrate") {
                cx.next = Some(Page::Home);
            }
            match self.step {
                Step::Intro => self.intro(ui, cx),
                Step::Corner(i) => {
                    let names = ["top left", "top right", "bottom right", "bottom left"];
                    theme::title(ui, &format!("Point to the {} corner", names[i]));
                    theme::body(
                        ui,
                        "Move your hand as far as is comfortable, then keep it still.",
                    );
                    self.cancel(ui, cx);
                }
                Step::Open => {
                    theme::title(ui, "Open thumb and index finger");
                    theme::body(ui, "Hold them apart, as if you are about to pinch.");
                    self.big_ring(ui, now);
                    self.cancel(ui, cx);
                }
                Step::Closed => {
                    theme::title(ui, "Now pinch");
                    theme::body(ui, "Touch your thumb with your index finger and hold.");
                    self.big_ring(ui, now);
                    self.cancel(ui, cx);
                }
                Step::Result(result) => self.result(ui, cx, result),
            }
        });
        if let Step::Corner(i) = self.step {
            let safe = ui.ctx().content_rect().shrink(44.0);
            let at = [
                safe.left_top(),
                safe.right_top(),
                safe.right_bottom(),
                safe.left_bottom(),
            ][i];
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("corner"),
            ));
            art::cursor(&painter, at, 1.4, 0.0, &cx.settings.cursor);
            art::progress_ring(&painter, at, 32.0, 1.0, RAISED);
            art::progress_ring(&painter, at, 32.0, self.steady.progress(now), ACCENT);
        }
    }

    fn intro(&mut self, ui: &mut Ui, cx: &mut Context) {
        picture(ui, cx);
        theme::body(
            ui,
            "Sit or stand the way you normally use the phone. You will point to the four corners, then pinch once.",
        );
        theme::note(ui, "It takes about 20 seconds.");
        if cx.is_tracking() {
            if theme::primary(ui, "Start calibration") {
                self.step = Step::Corner(0);
                self.steady = Steady::default();
                cx.send(Command::Calibrate);
            }
        } else if theme::primary(ui, "Turn on tracking") {
            let ready = cx.model.permissions.camera;
            cx.send(if ready {
                Command::Start
            } else {
                Command::AskCamera
            });
        }
        let default = tht_core::Settings::default();
        let calibrated = cx.settings.area.is_some() || cx.settings.pinch != default.pinch;
        if calibrated && theme::secondary(ui, "Go back to standard values") {
            cx.settings.area = None;
            cx.settings.pinch = default.pinch;
            cx.save();
        }
    }

    fn cancel(&mut self, ui: &mut Ui, cx: &mut Context) {
        if theme::secondary(ui, "Cancel") {
            self.step = Step::Intro;
            cx.send(Command::Practice(false));
        }
    }

    fn big_ring(&self, ui: &mut Ui, now: f64) {
        let size = Vec2::new(ui.available_width(), 170.0);
        let (rect, _): (Rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let progress = self.steady.progress(now);
        art::progress_ring(ui.painter(), rect.center(), 60.0, 1.0, RAISED);
        art::progress_ring(ui.painter(), rect.center(), 60.0, progress, ACCENT);
        if self.steady.anchor.is_none() {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Show your hand",
                egui::FontId::proportional(14.0),
                theme::MUTED,
            );
        }
    }

    fn result(&mut self, ui: &mut Ui, cx: &mut Context, result: Result<(Area, f32), &'static str>) {
        match result {
            Ok((area, pinch)) => {
                theme::title(ui, "Done");
                theme::body(ui, "The cursor now fits your hand.");
                if theme::primary(ui, "Save") {
                    cx.settings.area = Some(area);
                    cx.settings.pinch = pinch;
                    cx.save();
                    cx.next = Some(Page::Home);
                }
                if theme::secondary(ui, "Try again") {
                    self.step = Step::Intro;
                }
            }
            Err(reason) => {
                theme::title(ui, "That did not work");
                theme::body(ui, reason);
                if theme::primary(ui, "Try again") {
                    self.step = Step::Intro;
                }
            }
        }
    }

    fn sample(&mut self, frame: &LiveFrame, now: f64) {
        let Some(distance) = frame.pinch_distance else {
            self.steady.lost();
            return;
        };
        match self.step {
            Step::Corner(i) => {
                if let Some(p) = self.steady.add(frame.tip, POINT_SPREAD, now) {
                    self.corners[i] = p;
                    self.steady = Steady {
                        leave: (i < 3).then_some(p),
                        ..Default::default()
                    };
                    self.step = if i < 3 {
                        Step::Corner(i + 1)
                    } else {
                        Step::Open
                    };
                }
            }
            Step::Open => {
                let value = Point::new(distance, 0.0);
                // A closed hand here would make every later pinch unclear.
                if distance < 0.4 {
                    self.steady.lost();
                } else if let Some(p) = self.steady.add(value, PINCH_SPREAD, now) {
                    self.open = p.x;
                    self.steady = Steady::default();
                    self.step = Step::Closed;
                }
            }
            Step::Closed => {
                let value = Point::new(distance, 0.0);
                if distance > self.open - 0.2 {
                    self.steady.lost();
                } else if let Some(p) = self.steady.add(value, PINCH_SPREAD, now) {
                    self.step = Step::Result(self.finish(p.x));
                }
            }
            Step::Intro | Step::Result(_) => {}
        }
    }

    fn finish(&self, closed: f32) -> Result<(Area, f32), &'static str> {
        let area = area_from_corners(self.corners)
            .map_err(|_| "The four corners were too close together. Move your hand further.")?;
        let pinch = pinch_threshold(closed, self.open)
            .map_err(|_| "Open and pinched looked the same. Turn your hand to the camera.")?;
        Ok((area, pinch))
    }
}

/// The four corners the hand will point to.
fn picture(ui: &mut Ui, cx: &Context) {
    let height = (ui.ctx().content_rect().height() * 0.36).clamp(150.0, 340.0);
    let size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 24, theme::SURFACE);
    let inside = rect.shrink(22.0);
    let line = egui::Stroke::new(4.0, ACCENT);
    for corner in [
        inside.left_top(),
        inside.right_top(),
        inside.right_bottom(),
        inside.left_bottom(),
    ] {
        let to = inside.center() - corner;
        let inward = Vec2::new(to.x.signum(), to.y.signum()) * 26.0;
        painter.line_segment([corner, corner + Vec2::new(inward.x, 0.0)], line);
        painter.line_segment([corner, corner + Vec2::new(0.0, inward.y)], line);
        painter.circle_filled(corner, 2.0, ACCENT);
    }
    HandArt {
        points: points(Shape::Point),
        shift: Vec2::ZERO,
        left_handed: cx.settings.handedness == Handedness::Left,
        active: &[],
        behind: theme::SURFACE,
        awake: 1.0,
    }
    .draw(&painter, rect.with_min_y(rect.top() + 30.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds one second and a bit of a still hand at 30 fps.
    fn hold(c: &mut Calibration, now: &mut f64, tip: (f32, f32), pinch: f32) {
        for _ in 0..36 {
            *now += 1.0 / 30.0;
            c.sample(
                &LiveFrame {
                    tip: Point::new(tip.0, tip.1),
                    pinch_distance: Some(pinch),
                    visible: true,
                    ..Default::default()
                },
                *now,
            );
        }
    }

    fn started() -> Calibration {
        Calibration {
            step: Step::Corner(0),
            ..Default::default()
        }
    }

    #[test]
    fn four_corners_and_a_pinch_give_settings() {
        let (mut c, mut now) = (started(), 0.0);
        for tip in [(0.3, 0.2), (0.7, 0.2), (0.7, 0.6), (0.3, 0.6)] {
            hold(&mut c, &mut now, tip, 0.9);
        }
        assert_eq!(c.step, Step::Open);
        hold(&mut c, &mut now, (0.5, 0.5), 0.8);
        assert_eq!(c.step, Step::Closed);
        hold(&mut c, &mut now, (0.5, 0.5), 0.1);
        let Step::Result(Ok((area, pinch))) = c.step else {
            panic!("{:?}", c.step);
        };
        assert!(area.left > 0.3 && area.right < 0.7);
        assert!(pinch > 0.15 && pinch < 0.45);
    }

    #[test]
    fn a_hand_that_stays_does_not_fill_the_next_corner() {
        let (mut c, mut now) = (started(), 0.0);
        hold(&mut c, &mut now, (0.3, 0.2), 0.9);
        assert_eq!(c.step, Step::Corner(1));
        hold(&mut c, &mut now, (0.3, 0.2), 0.9);
        assert_eq!(c.step, Step::Corner(1));
    }

    #[test]
    fn a_moving_hand_is_not_accepted() {
        let (mut c, mut now) = (started(), 0.0);
        for i in 0..60 {
            hold_one(&mut c, &mut now, 0.1 + i as f32 * 0.01);
        }
        assert_eq!(c.step, Step::Corner(0));
    }

    fn hold_one(c: &mut Calibration, now: &mut f64, x: f32) {
        *now += 1.0 / 30.0;
        c.sample(
            &LiveFrame {
                tip: Point::new(x, 0.5),
                pinch_distance: Some(0.9),
                ..Default::default()
            },
            *now,
        );
    }
}
