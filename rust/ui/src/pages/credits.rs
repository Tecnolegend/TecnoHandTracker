use egui::Ui;

use crate::app::{Context, Page};
use crate::theme;

/// Who made it, and everyone whose work is inside. Their licenses ask for most of this.
const CREDITS: [(&str, &str); 4] = [
    (
        "TecnoHandTracker",
        "Made by Tecnolegend. Open source under the Apache License 2.0, github.com/Tecnolegend/TecnoHandTracker.\n\nThe Tecno Analyzer finds your hand in the camera picture, with the TecnoAi models. Both work only on this phone.",
    ),
    (
        "What TecnoAi builds on",
        "Hand points: the hand models of MediaPipe by Google, Apache License 2.0. The compact model and the one for poor light are changed versions of them, trained further with photos of HaGRID.\n\nHand signs: trained by us with changed annotations of HaGRIDv2 by Alexander Kapitanov and others, github.com/hukenovs/hagrid, under a variant of CC BY-SA 4.0 that is linked there.",
    ),
    (
        "Software inside",
        "LiteRT and AndroidX with CameraX by Google, Apache License 2.0.\n\negui by Emil Ernerfeldt and the Rust libraries it needs, MIT or Apache License 2.0.",
    ),
    (
        "Typeface",
        "Archivo by the Archivo Project Authors, SIL Open Font License 1.1, openfontlicense.org.",
    ),
];

pub fn credits(ui: &mut Ui, cx: &mut Context) {
    super::scroll(ui, "credits", |ui| {
        if theme::page_header(ui, "Credits") {
            cx.next = Some(Page::Settings);
        }
        for (title, text) in CREDITS {
            theme::heading(ui, title);
            theme::card(ui, |ui| theme::body(ui, text));
        }
        theme::note(ui, &format!("Version {}", tht_core::VERSION));
    });
}
