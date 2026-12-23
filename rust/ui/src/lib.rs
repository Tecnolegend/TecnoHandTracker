//! In-app screens, drawn with egui.

mod accessibility;
mod app;
mod art;
mod pages;
mod state;
mod theme;

#[cfg(target_os = "android")]
mod android;

pub use app::{App, Page};
pub use state::{Command, InsetsPx, LiveFrame, Model, Permissions, RunState, Status};
pub use theme::apply_theme;
