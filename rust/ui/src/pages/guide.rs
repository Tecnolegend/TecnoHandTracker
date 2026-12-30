use egui::{Rect, Sense, Ui, Vec2};
use tht_core::landmark::{COUNT, INDEX_MCP, INDEX_TIP, THUMB_TIP};
use tht_core::pose::{Shape, blend, points};
use tht_core::{Action, Handedness, Hold, Settings};

use crate::app::{Context, Page};
use crate::art::{self, HandArt};
use crate::state::{Command, LiveFrame};
use crate::theme::{self, ACCENT, RAISED, TEXT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lesson {
    Move,
    Tap,
    LongPress,
    Drag,
    ScrollDown,
    ScrollUp,
    Hold(Hold),
}

const LESSONS: [Lesson; 16] = [
    Lesson::Move,
    Lesson::Tap,
    Lesson::LongPress,
    Lesson::Drag,
    Lesson::ScrollDown,
    Lesson::ScrollUp,
    Lesson::Hold(Hold::ThumbUp),
    Lesson::Hold(Hold::Palm),
    Lesson::Hold(Hold::Victory),
    Lesson::Hold(Hold::Fist),
    Lesson::Hold(Hold::Left),
    Lesson::Hold(Hold::Right),
    Lesson::Hold(Hold::Three),
    Lesson::Hold(Hold::Rock),
    Lesson::Hold(Hold::Call),
    Lesson::Hold(Hold::ThumbDown),
];

#[derive(Default)]
pub struct Guide {
    index: usize,
    practising: bool,
    done: [bool; LESSONS.len()],
    practice: Practice,
}

/// What the hand did since the lesson was opened.
#[derive(Default)]
struct Practice {
    travel: f32,
    last: Option<tht_core::Vec2>,
    down_at: Option<f64>,
    dragged: f32,
    hold: f32,
    visible: bool,
}

impl Guide {
    pub fn is_practising(&self) -> bool {
        self.practising
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Context) {
        let lesson = LESSONS[self.index];
        let now = ui.input(|i| i.time);
        if self.practising {
            for frame in &cx.model.frames {
                if self.practice.update(lesson, frame, now) {
                    self.done[self.index] = true;
                }
            }
        }
        super::scroll(ui, ("guide", self.index), |ui| {
            let height = (ui.ctx().content_rect().height() * 0.5).clamp(240.0, 460.0);
            let size = Vec2::new(ui.available_width(), height);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let watching = self.practising && self.practice.visible;
            let lit = if cx.settings.reduce_motion { 0.0 } else { 0.25 };
            let lit = ui
                .ctx()
                .animate_bool_with_time(ui.scope_id().with("lit"), watching, lit);
            let hand = Rect::from_min_max(rect.min + Vec2::new(0.0, 84.0), rect.max);
            draw(ui, rect, hand, lesson, now, lit, cx.settings);
            ui.ctx().request_repaint(); // Endless animation, only on this page.
            // In a child of its own, so what follows still starts below the stage.
            let top = &mut ui.new_child(egui::UiBuilder::new().max_rect(rect));
            top.horizontal(|ui| {
                if theme::page_header(ui, "Guide") {
                    cx.next = Some(Page::Home);
                }
                let count = format!("{} of {}", self.index + 1, LESSONS.len());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(count).size(16.0));
                });
            });
            self.dots(top);

            let action = lesson.hold().map(|h| cx.settings.mapping.action(h));
            theme::title(ui, lesson.title(action));
            theme::body(ui, lesson.text());
            if action == Some(Action::None) {
                theme::note(ui, "This gesture is turned off in Settings.");
            } else {
                self.practice_controls(ui, cx, lesson);
            }
            ui.add_space(4.0);
            let last = self.index + 1 == LESSONS.len();
            let forward = if last { "Finish" } else { "Next gesture" };
            let (back, next) = if self.index == 0 {
                (false, theme::primary(ui, forward))
            } else {
                theme::back_and_next(ui, "Previous", forward)
            };
            if back {
                self.go(self.index - 1);
            } else if next && last {
                cx.next = Some(Page::Home);
            } else if next {
                self.go(self.index + 1);
            }
        });
    }

    fn go(&mut self, index: usize) {
        self.index = index;
        self.practice = Practice::default();
    }

    fn practice_controls(&mut self, ui: &mut Ui, cx: &mut Context, lesson: Lesson) {
        if !cx.is_tracking() {
            if self.practising {
                self.practising = false;
                cx.send(Command::Practice(false));
            }
            if theme::secondary(ui, "Turn on tracking to practise") {
                let ready = cx.model.permissions.camera;
                cx.send(if ready {
                    Command::Start
                } else {
                    Command::AskCamera
                });
            }
            return;
        }
        if !self.practising {
            if theme::secondary(ui, "Practise with your hand") {
                self.practising = true;
                self.practice = Practice::default();
                cx.send(Command::Practice(true));
            }
            return;
        }
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                if self.done[self.index] {
                    art::check_mark(ui.painter(), rect.center(), 18.0);
                } else {
                    art::progress_ring(ui.painter(), rect.center(), 18.0, 1.0, RAISED);
                    let progress = self.practice.progress(lesson, ui.input(|i| i.time));
                    art::progress_ring(ui.painter(), rect.center(), 18.0, progress, ACCENT);
                }
                ui.vertical(|ui| {
                    if self.done[self.index] {
                        theme::body(ui, "That's it!");
                    } else if self.practice.visible {
                        theme::body(ui, "I see your hand. Try it now.");
                    } else {
                        theme::body(ui, "Hold your hand in front of the camera.");
                    }
                });
            });
            theme::note(ui, "While you practise, gestures do not control the phone.");
        });
        if theme::secondary(ui, "Stop practising") {
            self.practising = false;
            cx.send(Command::Practice(false));
        }
    }

    fn dots(&self, ui: &mut Ui) {
        let size = Vec2::new(ui.available_width(), 12.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let gap = 6.0;
        let count = LESSONS.len() as f32;
        let width = (rect.width() - gap * (count - 1.0)) / count;
        for i in 0..LESSONS.len() {
            let left = rect.left() + (width + gap) * i as f32;
            let bar = Rect::from_min_size(
                egui::pos2(left, rect.center().y - 2.0),
                Vec2::new(width, 4.0),
            );
            // Learned ones are full, the open one is thicker.
            let bar = bar.expand2(Vec2::new(0.0, if i == self.index { 1.5 } else { 0.0 }));
            let color = if self.done[i] || i == self.index {
                TEXT
            } else {
                TEXT.gamma_multiply(0.25)
            };
            ui.painter().rect_filled(bar, 3, color);
        }
    }
}

const LONG_PRESS_S: f64 = 0.5;
const TRAVEL: f32 = 1.0;
const DRAG: f32 = 0.12;

impl Practice {
    /// Returns true when the gesture of the lesson was made.
    fn update(&mut self, lesson: Lesson, frame: &LiveFrame, now: f64) -> bool {
        self.visible = frame.visible;
        self.hold = if lesson.hold().is_some_and(|h| h as u8 == frame.hold) {
            frame.hold_progress
        } else {
            0.0
        };
        let at = if frame.event == LiveFrame::NONE {
            frame.cursor
        } else {
            frame.touch
        };
        let step = match (self.last, frame.visible) {
            (Some(last), true) => last.distance(at),
            _ => 0.0,
        };
        self.last = frame.visible.then_some(at);
        let held = self.down_at.map_or(0.0, |t| now - t);
        match frame.event {
            LiveFrame::DOWN => {
                self.down_at = Some(now);
                self.dragged = 0.0;
            }
            LiveFrame::MOVE => self.dragged += step,
            LiveFrame::NONE => self.travel += step,
            _ => {}
        }
        let made = match lesson {
            Lesson::Move => self.travel >= TRAVEL,
            Lesson::Tap => frame.event == LiveFrame::TAP,
            Lesson::LongPress => held >= LONG_PRESS_S && self.dragged == 0.0,
            Lesson::Drag => self.dragged >= DRAG,
            Lesson::ScrollDown => frame.event == LiveFrame::UP && frame.fling.y < 0.0,
            Lesson::ScrollUp => frame.event == LiveFrame::UP && frame.fling.y > 0.0,
            Lesson::Hold(_) => {
                frame.event == LiveFrame::TRIGGER
                    && lesson.hold().is_some_and(|h| h as u8 == frame.hold)
            }
        };
        if matches!(frame.event, LiveFrame::UP | LiveFrame::CANCEL) || !frame.visible {
            self.down_at = None;
        }
        made
    }

    fn progress(&self, lesson: Lesson, now: f64) -> f32 {
        match lesson {
            Lesson::Move => self.travel / TRAVEL,
            Lesson::LongPress => self
                .down_at
                .map_or(0.0, |t| ((now - t) / LONG_PRESS_S) as f32),
            Lesson::Drag => self.dragged / DRAG,
            _ => self.hold,
        }
    }
}

impl Lesson {
    fn hold(self) -> Option<Hold> {
        match self {
            Self::Hold(hold) => Some(hold),
            _ => None,
        }
    }

    fn title(self, action: Option<Action>) -> &'static str {
        match self {
            Self::Move => "Move the cursor",
            Self::Tap => "Tap",
            Self::LongPress => "Long press",
            Self::Drag => "Drag",
            Self::ScrollDown => "Scroll down",
            Self::ScrollUp => "Scroll up",
            Self::Hold(_) => match action {
                None | Some(Action::None) => "Not used now",
                Some(action) => super::settings::action_name(action),
            },
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Move => {
                "Point up with your index finger. Relax the finger to let go of the cursor."
            }
            Self::Tap => "Touch your thumb with your index finger, then let go.",
            Self::LongPress => "Touch thumb and index finger and stay still.",
            Self::Drag => {
                "Keep thumb and index finger together and move your hand. Let go to drop."
            }
            Self::ScrollDown => {
                "Keep thumb and middle finger together and curl your index finger, again and again."
            }
            Self::ScrollUp => {
                "Keep thumb and ring finger together, with the middle finger stretched out, and curl your index finger."
            }
            Self::Hold(Hold::ThumbUp) => "Hold your thumb up for half a second.",
            Self::Hold(Hold::Palm) => "Show your open palm with spread fingers for 1 second.",
            Self::Hold(Hold::Victory) => "Hold up index and middle finger for 1 second.",
            Self::Hold(Hold::Fist) => "Make a fist for 2 seconds. Do the same to continue.",
            Self::Hold(Hold::Left) => "Thumb up and index finger to the left, for half a second.",
            Self::Hold(Hold::Right) => "Thumb up and index finger to the right, for half a second.",
            Self::Hold(Hold::Three) => {
                "Hold up three fingers for a moment. The thumb keeps the little finger down."
            }
            Self::Hold(Hold::Rock) => {
                "Hold up index and little finger. Louder and quieter go on as long as you hold it."
            }
            Self::Hold(Hold::Call) => {
                "Stretch thumb and little finger, like a telephone, with the others folded."
            }
            Self::Hold(Hold::ThumbDown) => "Hold your thumb down for a moment.",
        }
    }
}

/// 0 to 1 and back, resting at both ends.
fn swing(t: f64, period: f64) -> f32 {
    let x = (t / period).fract() as f32;
    let tri = 1.0 - (x * 2.0 - 1.0).abs();
    let t = (tri * 2.0 - 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn draw(ui: &Ui, on: Rect, rect: Rect, lesson: Lesson, now: f64, lit: f32, settings: &Settings) {
    let left_handed = settings.handedness == Handedness::Left;
    let style = &art::on_stage(&settings.cursor, lit);
    let mut shift = Vec2::ZERO;
    let mut ring = 0.0;
    let mut pinch = 0.0;
    let hand: [tht_core::Vec2; COUNT];
    let mut active: &'static [usize] = &[INDEX_TIP];
    // Goes from a relaxed pointing hand into the pose, then fills the ring.
    let mut pose = |shape, seconds: f64| {
        let t = now % (seconds + 1.6);
        let into = (t / 0.4).min((seconds + 1.4 - t) / 0.4).clamp(0.0, 1.0) as f32;
        ring = if into >= 1.0 {
            ((t - 0.4) / seconds).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        blend(Shape::Point, shape, into)
    };
    match lesson {
        Lesson::Move => {
            let a = now * 1.6;
            shift = Vec2::new(a.cos() as f32 * 0.35, (a * 2.0).sin() as f32 * 0.12);
            hand = points(Shape::Point);
        }
        Lesson::Tap => {
            pinch = swing(now, 1.6);
            hand = blend(Shape::Point, Shape::IndexPinch, pinch);
            active = &[THUMB_TIP, INDEX_TIP];
        }
        Lesson::LongPress => {
            hand = pose(Shape::IndexPinch, 0.8);
            pinch = if ring > 0.0 { 1.0 } else { 0.0 };
            active = &[THUMB_TIP, INDEX_TIP];
        }
        Lesson::Drag => {
            shift = Vec2::new(0.0, 0.3 - 0.6 * swing(now, 2.4));
            pinch = 1.0;
            hand = points(Shape::IndexPinch);
            active = &[THUMB_TIP, INDEX_TIP];
        }
        Lesson::ScrollDown | Lesson::ScrollUp => {
            let curl = swing(now, 1.2);
            let down = points(Shape::IndexPinch);
            let up = points(if lesson == Lesson::ScrollUp {
                Shape::RingPinch
            } else {
                Shape::MiddlePinch
            });
            hand = std::array::from_fn(|i| match i {
                INDEX_MCP..=INDEX_TIP => up[i].lerp(down[i], curl * 0.8),
                _ => up[i],
            });
            active = &[INDEX_TIP];
        }
        Lesson::Hold(hold) => {
            hand = pose(
                super::settings::shape(hold, settings.handedness),
                hold.duration(),
            );
            active = match hold {
                Hold::ThumbUp | Hold::ThumbDown => &[THUMB_TIP],
                Hold::Left | Hold::Right => &[INDEX_TIP],
                _ => &[],
            };
        }
    }
    let (painter, behind) = art::stage(ui, on, lit);
    let drawn = HandArt {
        points: hand,
        shift,
        left_handed,
        active,
        behind,
        awake: 1.0,
    }
    .draw(&painter, rect);
    let side = if left_handed { -1.0 } else { 1.0 };
    let beside = egui::pos2(
        rect.center().x + side * (rect.height() * 0.52).min(rect.width() / 2.0 - 36.0),
        // Some fingers reach far out.
        rect.top()
            + rect.height()
                * if matches!(lesson, Lesson::Hold(Hold::Call | Hold::Left | Hold::Right)) {
                    0.08
                } else {
                    0.3
                },
    );
    match lesson {
        Lesson::Move | Lesson::Tap | Lesson::Drag => {
            let lift = Vec2::new(0.0, -rect.height() * 0.11);
            let at = if lesson == Lesson::Move {
                drawn[INDEX_TIP] + lift
            } else {
                beside + Vec2::new(0.0, shift.y * rect.height() * 0.3)
            };
            art::cursor(&painter, at, 1.6, pinch, style);
        }
        Lesson::ScrollDown | Lesson::ScrollUp => {}
        _ => {
            art::cursor(&painter, beside, 1.6, pinch, style);
            art::progress_ring(&painter, beside, 34.0, ring, TEXT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(event: u8, hold: u8, x: f32) -> LiveFrame {
        LiveFrame {
            event,
            hold,
            visible: true,
            cursor: tht_core::Vec2::new(x, 0.5),
            touch: tht_core::Vec2::new(x, 0.5),
            ..Default::default()
        }
    }

    #[test]
    fn each_lesson_accepts_only_its_own_gesture() {
        let made = |lesson, f| Practice::default().update(lesson, &f, 1.0);
        assert!(made(Lesson::Tap, frame(LiveFrame::TAP, 0, 0.5)));
        assert!(!made(Lesson::Tap, frame(LiveFrame::DOWN, 0, 0.5)));
        assert!(made(
            Lesson::Hold(Hold::Palm),
            frame(LiveFrame::TRIGGER, Hold::Palm as u8, 0.5)
        ));
        assert!(!made(
            Lesson::Hold(Hold::Palm),
            frame(LiveFrame::TRIGGER, Hold::Fist as u8, 0.5)
        ));
        assert!(!made(Lesson::ScrollDown, frame(LiveFrame::UP, 0, 0.5)));
        let flick = LiveFrame {
            fling: tht_core::Vec2::new(0.0, -1.0),
            ..frame(LiveFrame::UP, 0, 0.5)
        };
        assert!(made(Lesson::ScrollDown, flick));
        assert!(!made(Lesson::ScrollUp, flick));
    }

    #[test]
    fn long_press_needs_time_without_dragging() {
        let mut p = Practice::default();
        assert!(!p.update(Lesson::LongPress, &frame(LiveFrame::DOWN, 0, 0.5), 1.0));
        assert!(!p.update(Lesson::LongPress, &frame(0, 0, 0.5), 1.2));
        assert!(p.update(Lesson::LongPress, &frame(0, 0, 0.5), 1.6));
        let mut p = Practice::default();
        p.update(Lesson::LongPress, &frame(LiveFrame::DOWN, 0, 0.5), 1.0);
        p.update(Lesson::LongPress, &frame(LiveFrame::MOVE, 0, 0.6), 1.2);
        assert!(!p.update(Lesson::LongPress, &frame(0, 0, 0.6), 1.6));
    }

    #[test]
    fn drag_counts_distance_while_pressed() {
        let mut p = Practice::default();
        p.update(Lesson::Drag, &frame(0, 0, 0.1), 0.9);
        p.update(Lesson::Drag, &frame(LiveFrame::DOWN, 0, 0.5), 1.0);
        assert!(!p.update(Lesson::Drag, &frame(LiveFrame::MOVE, 0, 0.55), 1.1));
        assert!(p.update(Lesson::Drag, &frame(LiveFrame::MOVE, 0, 0.65), 1.2));
    }
}
