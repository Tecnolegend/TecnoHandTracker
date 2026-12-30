//! Runs every screen headless and checks what it draws, exposes and asks for.

use egui::{Pos2, RawInput, Rect, Shape, Vec2, accesskit};
use tht_core::Settings;
use tht_ui::{App, Command, InsetsPx, Model, Page, Permissions, RunState, apply_theme};

const PPP: f32 = 2.75;
const PORTRAIT: Vec2 = Vec2::new(392.0, 800.0);
const LANDSCAPE: Vec2 = Vec2::new(800.0, 392.0);
const BARS: InsetsPx = InsetsPx {
    left: 0,
    top: 132,
    right: 0,
    bottom: 132,
};

struct Harness {
    ctx: egui::Context,
    app: App,
    model: Model,
    size: Vec2,
    time: f64,
    commands: Vec<Command>,
    nodes: Vec<(accesskit::NodeId, accesskit::Node)>,
    texts: Vec<(String, Rect)>,
}

impl Harness {
    fn new(size: Vec2, onboarded: bool) -> Self {
        let ctx = egui::Context::default();
        apply_theme(&ctx);
        ctx.enable_accesskit();
        let mut h = Self {
            ctx,
            app: App::default(),
            model: Model {
                settings: Some(Settings {
                    onboarded,
                    ..Default::default()
                }),
                ..Default::default()
            },
            size,
            time: 0.0,
            commands: Vec::new(),
            nodes: Vec::new(),
            texts: Vec::new(),
        };
        h.frame(vec![]);
        h
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 1.0 / 60.0;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            safe_area_insets: Some(BARS.to_safe_area(PPP)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let (app, model, commands) = (&mut self.app, &self.model, &mut self.commands);
        let mut output = self.ctx.run_ui(raw, |ui| app.show(ui, model, commands));
        self.nodes = output
            .platform_output
            .accesskit_update
            .take()
            .unwrap()
            .nodes;
        self.texts.clear();
        for s in &output.shapes {
            text_rects(&s.shape, &mut self.texts);
        }
        output.drop_without_applying_deltas();
    }

    fn open(&mut self, page: Page) {
        self.app.open(page, &mut self.commands);
        self.frame(vec![]);
        self.frame(vec![]);
    }

    /// Taps a control by the name a screen reader would say.
    fn tap(&mut self, label: &str) {
        let find = |h: &Self| {
            h.nodes
                .iter()
                .find(|(_, n)| n.label() == Some(label) && n.role() != accesskit::Role::Label)
                .map(|(_, n)| n.bounds().unwrap())
        };
        let Some(b) = find(self) else {
            panic!("no control {label:?} in {:?}", self.texts)
        };
        let pos = Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0);
        for pressed in [true, false] {
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        self.frame(vec![egui::Event::PointerGone]);
        self.frame(vec![]);
    }

    fn shows(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t.contains(text))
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

const PAGES: [Page; 8] = [
    Page::Home,
    Page::Onboarding,
    Page::Guide,
    Page::Calibration,
    Page::Settings,
    Page::Modes,
    Page::Benchmark,
    Page::Credits,
];

#[test]
fn text_fits_and_stays_out_of_the_status_bar_on_every_page() {
    for size in [PORTRAIT, Vec2::new(320.0, 560.0), LANDSCAPE] {
        for page in PAGES {
            let mut h = Harness::new(size, true);
            h.open(page);
            assert!(!h.texts.is_empty(), "{page:?} is empty");
            for (text, rect) in &h.texts {
                assert!(
                    rect.top() >= 48.0,
                    "{page:?}: {text:?} under the status bar"
                );
                assert!(
                    rect.left() >= 0.0 && rect.right() <= size.x + 0.5,
                    "{page:?}: {text:?} is cut off at {size:?}: {rect:?}"
                );
            }
        }
    }
}

/// Android hides a node without a size, and everything in it, from TalkBack.
#[test]
fn every_accessible_node_has_a_size_and_controls_have_names() {
    for page in PAGES {
        let mut h = Harness::new(PORTRAIT, true);
        h.open(page);
        for (_, node) in &h.nodes {
            let b = node
                .bounds()
                .unwrap_or_else(|| panic!("{page:?}: {node:?} has no size"));
            assert!(b.x1 > b.x0 && b.y1 > b.y0, "{page:?}: {node:?} is empty");
            if node.role() == accesskit::Role::Button {
                assert!(node.label().is_some(), "{page:?}: {node:?} has no name");
                assert!(b.y1 - b.y0 >= 48.0, "{page:?}: {node:?} is too small");
            }
        }
    }
}

#[test]
fn onboarding_asks_one_thing_at_a_time_and_explains_accessibility_first() {
    let mut h = Harness::new(PORTRAIT, false);
    assert_eq!(h.app.page(), Page::Onboarding);
    h.tap("Continue");
    h.tap("Allow camera");
    assert_eq!(h.commands, [Command::AskCamera]);
    h.model.permissions = Permissions {
        camera: true,
        ..Default::default()
    };
    h.frame(vec![]);
    h.tap("Continue");
    h.tap("Continue without");
    assert!(h.shows("uses Android's AccessibilityService"));
    assert!(h.shows("Uses texts or passwords"));
    assert!(!h.commands.contains(&Command::OpenAccessibility));
    h.tap("I agree, open settings");
    assert_eq!(h.commands.last(), Some(&Command::OpenAccessibility));
    h.model.permissions.accessibility = true;
    h.frame(vec![]);
    h.tap("Continue");
    h.tap("Skip");
    assert_eq!(h.app.page(), Page::Home);
    assert!(matches!(h.commands.last(), Some(Command::SaveSettings(s)) if s.onboarded));
}

/// Found on the emulator: a notice pushed the last row off the first page.
#[test]
fn every_way_on_is_in_sight_at_home() {
    // The test phone and the emulator, in points.
    for size in [Vec2::new(360.0, 800.0), Vec2::new(360.0, 760.0)] {
        for accessibility in [false, true] {
            let mut h = Harness::new(size, true);
            h.model.permissions.accessibility = accessibility;
            h.frame(vec![]);
            h.frame(vec![]);
            let (_, row) = h
                .texts
                .iter()
                .find(|(t, _)| t == "Settings")
                .expect("a row for the settings");
            assert!(row.bottom() < size.y - 90.0, "{row:?} at {size:?}");
        }
    }
}

#[test]
fn start_and_stop() {
    let mut h = Harness::new(PORTRAIT, true);
    h.tap("Start");
    assert_eq!(h.commands, [Command::AskCamera], "no camera permission yet");
    h.model.permissions.camera = true;
    h.frame(vec![]);
    h.tap("Start");
    assert_eq!(h.commands.last(), Some(&Command::Start));
    h.model.status.state = RunState::Running;
    h.frame(vec![]);
    h.tap("Stop");
    assert_eq!(h.commands.last(), Some(&Command::Stop));
}

#[test]
fn practice_ends_with_the_page() {
    let mut h = Harness::new(PORTRAIT, true);
    h.model.status.state = RunState::Running;
    h.open(Page::Guide);
    h.tap("Practise with your hand");
    assert_eq!(h.commands, [Command::Practice(true)]);
    h.tap("Back");
    assert_eq!(h.app.page(), Page::Home);
    assert_eq!(h.commands.last(), Some(&Command::Practice(false)));
}

#[test]
fn a_change_is_saved_and_not_undone_by_an_old_echo() {
    // Tall enough to reach the choice without scrolling.
    let mut h = Harness::new(Vec2::new(PORTRAIT.x, 1200.0), true);
    h.open(Page::Settings);
    h.tap("Left");
    let Some(Command::SaveSettings(saved)) = h.commands.last().cloned() else {
        panic!("not saved: {:?}", h.commands);
    };
    assert_eq!(saved.handedness, tht_core::Handedness::Left);
    // The tracking process still reports the old value for a moment.
    h.frame(vec![]);
    h.tap("Left");
    assert_eq!(h.commands.len(), 1, "the choice jumped back");
}

#[test]
fn the_benchmark_shows_its_result_and_ends_with_the_page() {
    let mut h = Harness::new(PORTRAIT, true);
    h.open(Page::Benchmark);
    h.tap("Start the test");
    assert_eq!(h.commands, [Command::Benchmark(true)]);
    h.model.status.benchmark_running = true;
    h.model.status.benchmark_progress = 0.5;
    h.model.status.benchmark = "Speed: 21.5 ms".into();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.shows("Speed: 21.5 ms"), "{:?}", h.texts);
    h.commands.clear();
    h.open(Page::Settings);
    assert_eq!(h.commands, [Command::Benchmark(false)]);
}

#[test]
fn the_credits_have_their_own_button_and_name_everyone() {
    // Tall enough to reach the button without scrolling.
    let mut h = Harness::new(Vec2::new(PORTRAIT.x, 3600.0), true);
    h.open(Page::Settings);
    h.tap("Credits");
    h.frame(vec![]);
    for name in [
        "TecnoAi",
        "MediaPipe",
        "HaGRIDv2",
        "LiteRT",
        "egui",
        "Archivo",
    ] {
        assert!(h.shows(name), "{name}: {:?}", h.texts);
    }
}

#[test]
fn a_mode_sets_all_gestures() {
    use tht_core::Mode;
    let mut h = Harness::new(PORTRAIT, true);
    h.tap("Modes");
    assert_eq!(h.app.page(), Page::Modes);
    h.tap("Videos and music");
    let Some(Command::SaveSettings(saved)) = h.commands.last().cloned() else {
        panic!("not saved: {:?}", h.commands);
    };
    assert_eq!(Mode::of(&saved.mapping), Some(Mode::Media));
}
