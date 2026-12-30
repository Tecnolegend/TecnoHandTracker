//! Draws every screen to an SVG file, to look at the design without a phone.
//! cargo run -p tht-ui --example svg -- <output folder>

use std::fmt::Write;

use egui::{Color32, Pos2, RawInput, Rect, Shape, Vec2, epaint::ColorMode};
use tht_core::Settings;
use tht_ui::{App, Command, Model, Page, RunState, apply_theme};

/// In points, as on a common phone. Long pages are drawn in full length.
fn size(page: Page) -> Vec2 {
    let height = match page {
        Page::Settings => 2660.0,
        Page::Modes => 1130.0,
        _ => 830.0,
    };
    Vec2::new(392.0, height)
}

fn color(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    format!("rgb({r} {g} {b} / {:.3})", f32::from(a) / 255.0)
}

fn svg(shape: &Shape, out: &mut String) {
    let _ = match shape {
        Shape::Vec(v) => return v.iter().for_each(|s| svg(s, out)),
        Shape::Circle(c) => writeln!(
            out,
            r#"<circle cx="{}" cy="{}" r="{}" fill="{}" stroke="{}" stroke-width="{}"/>"#,
            c.center.x,
            c.center.y,
            c.radius,
            color(c.fill),
            color(c.stroke.color),
            c.stroke.width
        ),
        Shape::LineSegment {
            points: [a, b],
            stroke,
        } => writeln!(
            out,
            r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}"/>"#,
            a.x,
            a.y,
            b.x,
            b.y,
            color(stroke.color),
            stroke.width
        ),
        Shape::Path(p) => {
            let points: String = p
                .points
                .iter()
                .map(|p| format!("{},{} ", p.x, p.y))
                .collect();
            let tag = if p.closed { "polygon" } else { "polyline" };
            let stroke = match &p.stroke.color {
                ColorMode::Solid(c) => color(*c),
                ColorMode::UV(_) => "none".to_owned(),
            };
            writeln!(
                out,
                r#"<{tag} points="{points}" fill="{}" stroke="{stroke}" stroke-width="{}"/>"#,
                color(p.fill),
                p.stroke.width
            )
        }
        Shape::Rect(r) => writeln!(
            out,
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}" stroke="{}" stroke-width="{}"/>"#,
            r.rect.left(),
            r.rect.top(),
            r.rect.width(),
            r.rect.height(),
            r.corner_radius.nw,
            color(r.fill),
            color(r.stroke.color),
            r.stroke.width
        ),
        Shape::Text(t) => {
            for row in &t.galley.rows {
                let Some(section) = t.galley.job.sections.first() else {
                    continue;
                };
                let c = t.override_text_color.unwrap_or(section.format.color);
                let c = if c == Color32::PLACEHOLDER {
                    t.fallback_color
                } else {
                    c
                };
                let size = section.format.font_id.size;
                // The page that shows this has to know the two files in `fonts/` by these names.
                let family = match section.format.font_id.family {
                    egui::FontFamily::Name(_) => "Archivo Bold",
                    _ => "Archivo",
                };
                let at = t.pos + row.pos.to_vec2();
                let text: String = row.glyphs.iter().map(|g| g.chr).collect();
                let _ = writeln!(
                    out,
                    r#"<text x="{}" y="{}" font-size="{size}" font-family="{family}" fill="{}" textLength="{}">{text}</text>"#,
                    at.x,
                    at.y + row.glyphs.first().map_or(0.0, |g| g.pos.y),
                    color(c),
                    row.size.x,
                );
            }
            Ok(())
        }
        _ => Ok(()),
    };
}

fn main() {
    let folder = std::env::args().nth(1).expect("output folder");
    let shots = [
        ("home", Page::Home, 0, 1.0),
        ("home-off", Page::Home, 0, 1.0),
        ("home-paused", Page::Home, 0, 1.0),
        ("onboarding", Page::Onboarding, 0, 1.0),
        ("calibration", Page::Calibration, 0, 1.0),
        ("settings", Page::Settings, 0, 1.0),
        ("modes", Page::Modes, 0, 1.0),
        ("benchmark", Page::Benchmark, 0, 1.0),
        ("credits", Page::Credits, 0, 1.0),
        ("guide-move", Page::Guide, 0, 1.0),
        ("guide-tap", Page::Guide, 1, 0.8),
        ("guide-hold", Page::Guide, 2, 1.0),
        ("guide-scroll", Page::Guide, 4, 0.6),
        ("guide-thumb", Page::Guide, 6, 0.8),
        ("guide-palm", Page::Guide, 7, 1.2),
        ("guide-victory", Page::Guide, 8, 1.2),
        ("guide-fist", Page::Guide, 9, 1.5),
        ("guide-left", Page::Guide, 10, 0.8),
        ("guide-right", Page::Guide, 11, 0.8),
        ("guide-three", Page::Guide, 12, 1.0),
        ("guide-rock", Page::Guide, 13, 1.0),
        ("guide-call", Page::Guide, 14, 1.0),
        ("guide-down", Page::Guide, 15, 1.0),
    ];
    for (name, page, taps, time) in shots {
        let whole = size(page);
        let ctx = egui::Context::default();
        apply_theme(&ctx);
        let mut app = App::default();
        let mut commands: Vec<Command> = Vec::new();
        let mut model = Model {
            settings: Some(Settings {
                onboarded: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        model.permissions.accessibility = true;
        if name == "home-paused" {
            model.status.state = RunState::Paused;
        }
        if name == "home" {
            model.status.state = RunState::Running;
            (model.status.fps, model.status.inference_ms) = (30.0, 24.0);
        }
        let mut frame = |app: &mut App, time: f64, events: Vec<egui::Event>| {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, whole)),
                time: Some(time),
                events,
                ..Default::default()
            };
            let output = ctx.run_ui(raw, |ui| app.show(ui, &model, &mut commands));
            let mut body = String::new();
            for (i, s) in output.shapes.iter().enumerate() {
                let c = s
                    .clip_rect
                    .intersect(Rect::from_min_size(Pos2::ZERO, whole));
                let (x, y, w, h) = (c.left(), c.top(), c.width().max(0.0), c.height().max(0.0));
                let _ = write!(
                    body,
                    r##"<clipPath id="{name}{i}"><rect x="{x}" y="{y}" width="{w}" height="{h}"/></clipPath><g clip-path="url(#{name}{i})">"##
                );
                svg(&s.shape, &mut body);
                body.push_str("</g>");
            }
            let next = output
                .shapes
                .iter()
                .find_map(|s| find(&s.shape, "Next gesture"));
            output.drop_without_applying_deltas();
            (body, next)
        };
        frame(&mut app, 0.0, vec![]);
        app.open(page, &mut Vec::new());
        for _ in 0..taps {
            frame(&mut app, 0.0, vec![]);
            let Some(pos) = frame(&mut app, 0.0, vec![]).1 else {
                break;
            };
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                frame(&mut app, 0.0, vec![egui::Event::PointerMoved(pos), click]);
            }
        }
        frame(&mut app, time, vec![]);
        let (body, _) = frame(&mut app, time, vec![]);
        let (w, h) = (whole.x, whole.y);
        let text = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">{body}</svg>"#
        );
        std::fs::write(format!("{folder}/{name}.svg"), text).expect("writable folder");
    }
}

fn find(shape: &Shape, text: &str) -> Option<Pos2> {
    match shape {
        Shape::Vec(v) => v.iter().find_map(|s| find(s, text)),
        Shape::Text(t) if t.galley.text() == text => {
            Some(t.galley.rect.translate(t.pos.to_vec2()).center())
        }
        _ => None,
    }
}
