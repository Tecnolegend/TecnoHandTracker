//! Runs the real screen headless and checks what it draws and exposes.

use egui::{Pos2, RawInput, Rect, Shape, Vec2};
use tht_ui::{CoreStatus, InsetsPx, Screen, apply_theme};

const PPP: f32 = 2.75;

fn input(insets: InsetsPx, size: Vec2, events: Vec<egui::Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        safe_area_insets: Some(insets.to_safe_area(PPP)),
        events,
        ..Default::default()
    }
}

fn text_rects(shape: &Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| text_rects(s, out)),
        Shape::Text(t) => out.push((
            t.galley.text().to_owned(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        _ => {}
    }
}

struct Harness {
    ctx: egui::Context,
    screen: Screen,
    insets: InsetsPx,
    size: Vec2,
}

impl Harness {
    fn new(insets: InsetsPx, size: Vec2) -> Self {
        let ctx = egui::Context::default();
        apply_theme(&ctx);
        Self {
            ctx,
            screen: Screen::default(),
            insets,
            size,
        }
    }

    fn frame(
        &mut self,
        events: Vec<egui::Event>,
        core: Option<&CoreStatus>,
    ) -> Vec<(String, Rect)> {
        let raw = input(self.insets, self.size, events);
        let screen = &mut self.screen;
        let output = self.ctx.run_ui(raw, |ui| screen.show(ui, core));
        let mut texts = Vec::new();
        output
            .shapes
            .iter()
            .for_each(|s| text_rects(&s.shape, &mut texts));
        output.drop_without_applying_deltas();
        texts
    }
}

fn find<'a>(texts: &'a [(String, Rect)], needle: &str) -> &'a (String, Rect) {
    texts
        .iter()
        .find(|(t, _)| t.contains(needle))
        .unwrap_or_else(|| panic!("no text {needle:?} in {texts:?}"))
}

#[test]
fn content_stays_out_of_system_bars() {
    // Landscape-like insets with a cutout on the left.
    let insets = InsetsPx {
        left: 132,
        top: 84,
        right: 66,
        bottom: 126,
    };
    let size = Vec2::new(392.0, 850.0);
    let mut h = Harness::new(insets, size);
    h.frame(vec![], None);
    let texts = h.frame(vec![], None);
    let safe = Rect::from_min_size(Pos2::ZERO, size) - insets.to_safe_area(PPP);
    assert!(texts.len() >= 5);
    for (text, rect) in &texts {
        assert!(
            safe.expand(0.5).contains_rect(*rect),
            "{text:?} at {rect:?} leaves {safe:?}"
        );
    }
}

#[test]
fn shows_core_status_once_connected() {
    let mut h = Harness::new(InsetsPx::default(), Vec2::new(392.0, 850.0));
    find(&h.frame(vec![], None), "Connecting to tracking core");
    let core = CoreStatus {
        version: "9.9.9".into(),
        pid: 4242,
    };
    let texts = h.frame(vec![], Some(&core));
    find(&texts, "Tracking core 9.9.9 connected");
    find(&texts, "4242");
}

#[test]
fn tapping_the_button_counts() {
    let mut h = Harness::new(InsetsPx::default(), Vec2::new(392.0, 850.0));
    h.frame(vec![], None);
    let pos = find(&h.frame(vec![], None), "Test tap").1.center();
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.frame(vec![egui::Event::PointerMoved(pos), press(true)], None);
    h.frame(vec![press(false)], None);
    find(&h.frame(vec![], None), "Taps: 1");
}
