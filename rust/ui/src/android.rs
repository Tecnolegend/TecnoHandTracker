//! Android entry point and the calls Kotlin makes into the UI process.
//!
//! This library is only loaded in the `:ui` process, which lives exactly as
//! long as one activity. The statics below therefore never outlive a window.

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use eframe::egui;
use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JString};
use jni::sys::jint;
use winit::platform::android::activity::AndroidApp;

use crate::{CoreStatus, InsetsPx, Screen, apply_theme};

static INSETS: Mutex<Option<InsetsPx>> = Mutex::new(None);
static CORE: Mutex<Option<CoreStatus>> = Mutex::new(None);
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn repaint() {
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

struct App {
    screen: Screen,
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(insets) = *lock(&INSETS) {
            raw_input.safe_area_insets = Some(insets.to_safe_area(ctx.pixels_per_point()));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let core = lock(&CORE).clone();
        self.screen.show(ui, core.as_ref());
    }
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("tht-ui")
            .with_max_level(log::LevelFilter::Info),
    );
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let result = eframe::run_native(
        "TecnoHandTracker",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            let _ = CONTEXT.set(cc.egui_ctx.clone());
            Ok(Box::new(App {
                screen: Screen::default(),
            }))
        }),
    );
    if let Err(err) = result {
        log::error!("UI stopped: {err}");
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_setInsets<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
) {
    *lock(&INSETS) = Some(InsetsPx {
        left,
        top,
        right,
        bottom,
    });
    repaint();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_setCoreStatus<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    version: JString<'l>,
    pid: jint,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let version = version.try_to_string(env)?;
        *lock(&CORE) = Some(CoreStatus { version, pid });
        repaint();
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_clearCoreStatus<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
) {
    *lock(&CORE) = None;
    repaint();
}
