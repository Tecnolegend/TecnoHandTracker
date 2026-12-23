//! Android entry point and the calls between Kotlin and the UI process.
//!
//! This library is only loaded in the `:ui` process, which lives exactly as
//! long as one activity. The statics below therefore never outlive a window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};

use eframe::egui;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JFloatArray, JObject, JString};
use jni::sys::{jboolean, jint};
use jni::{EnvUnowned, JavaVM, jni_sig, jni_str};
use tht_core::Settings;
use winit::platform::android::activity::AndroidApp;

use crate::state::{LiveFrame, Permissions};
use crate::{App, Command, InsetsPx, Model, Page, apply_theme};

static INSETS: Mutex<Option<InsetsPx>> = Mutex::new(None);
static MODEL: LazyLock<Mutex<Model>> = LazyLock::new(Mutex::default);
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();
static CAN_GO_BACK: AtomicBool = AtomicBool::new(false);
static GO_BACK: AtomicBool = AtomicBool::new(false);

/// Frames kept while the screens are not drawn.
const MAX_FRAMES: usize = 60;

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn repaint() {
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

fn update(change: impl FnOnce(&mut Model)) {
    change(&mut lock(&MODEL));
    repaint();
}

struct Shell {
    app: App,
    android: AndroidApp,
    commands: Vec<Command>,
}

impl eframe::App for Shell {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(insets) = *lock(&INSETS) {
            raw_input.safe_area_insets = Some(insets.to_safe_area(ctx.pixels_per_point()));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let model = {
            let mut model = lock(&MODEL);
            let frames = std::mem::take(&mut model.frames);
            Model {
                frames,
                ..model.clone()
            }
        };
        if GO_BACK.swap(false, Ordering::Relaxed) && self.app.can_go_back() {
            self.app.open(Page::Home, &mut self.commands);
        }
        self.app.show(ui, &model, &mut self.commands);
        CAN_GO_BACK.store(self.app.can_go_back(), Ordering::Relaxed);
        for command in self.commands.drain(..) {
            send(&self.android, &command);
        }
    }
}

fn send(app: &AndroidApp, command: &Command) {
    let (name, argument) = command.encode();
    // SAFETY: android-activity keeps the VM and the activity alive while `app` exists.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let result = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: as above. The reference is global and stays owned by android-activity.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let (name, argument) = (env.new_string(name)?, env.new_string(argument)?);
        env.call_method(
            &activity,
            jni_str!("onUiCommand"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[(&name).into(), (&argument).into()],
        )?;
        Ok(())
    });
    if let Err(err) = result {
        log::error!("Command {name} failed: {err}");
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
        android_app: Some(app.clone()),
        ..Default::default()
    };
    let result = eframe::run_native(
        "TecnoHandTracker",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            let _ = CONTEXT.set(cc.egui_ctx.clone());
            Ok(Box::new(Shell {
                app: App::default(),
                android: app,
                commands: Vec::new(),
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
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_setCoreVersion<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    version: JString<'l>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let version = version.try_to_string(env)?;
        update(|m| {
            if version.is_empty() {
                m.status = Default::default(); // The process that tracked is gone.
            }
            m.core_version = version;
        });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_setStatus<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    json: JString<'l>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        match serde_json::from_str(&json.try_to_string(env)?) {
            Ok(status) => update(|m| m.status = status),
            Err(err) => log::error!("Unreadable status: {err}"),
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_setSettings<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    json: JString<'l>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let settings = Settings::from_json(&json.try_to_string(env)?);
        update(|m| m.settings = Some(settings));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_setPermissions<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    camera: jboolean,
    notifications: jboolean,
    accessibility: jboolean,
) {
    update(|m| {
        m.permissions = Permissions {
            camera,
            notifications,
            accessibility,
        };
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_setFrame<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    frame: JFloatArray<'l>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let mut values = [0.0; 12];
        frame.get_region(env, 0, &mut values)?;
        if let Some(frame) = LiveFrame::from_slice(&values) {
            update(|m| {
                if m.frames.len() < MAX_FRAMES {
                    m.frames.push(frame);
                }
            });
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeUi_goBack<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jboolean {
    let possible = CAN_GO_BACK.load(Ordering::Relaxed);
    if possible {
        GO_BACK.store(true, Ordering::Relaxed);
        repaint();
    }
    possible
}
