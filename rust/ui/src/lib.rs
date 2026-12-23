//! In-app screens, drawn with egui.

mod screen;
mod state;

#[cfg(target_os = "android")]
mod android;

pub use screen::{Screen, apply_theme};
pub use state::{CoreStatus, InsetsPx};
