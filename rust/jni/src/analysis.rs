//! The hand analyzer. One thread creates, uses and destroys it.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jfloat, jint, jlong};
use tht_analyzer::{Analyzer, Runtime, cores, package};
use tht_core::grain::Picture;
use tht_core::landmark::COUNT;

use super::{INPUT_FLOATS, buffer};

/// Opened once and kept, as every later analyzer needs it again.
static RUNTIME: Mutex<Option<Arc<Runtime>>> = Mutex::new(None);

#[derive(Debug)]
struct Failure(String);

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Failure {}

impl From<jni::errors::Error> for Failure {
    fn from(e: jni::errors::Error) -> Self {
        Self(e.to_string())
    }
}

impl From<String> for Failure {
    fn from(e: String) -> Self {
        Self(e)
    }
}

fn runtime() -> Result<Arc<Runtime>, String> {
    let mut kept = RUNTIME.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.is_none() {
        *kept = Some(Runtime::open("libLiteRt.so")?);
    }
    Ok(kept.clone().expect("just set"))
}

/// `package` is MediaPipe's model file. `points` may take the place of the second model in it.
/// Also ties the calling thread, and the ones LiteRT starts from it, to the fast cores.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_createAnalyzer<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    package: JByteBuffer<'l>,
    points: JByteBuffer<'l>,
) -> jlong {
    env.with_env(|env| -> Result<jlong, Failure> {
        let mut bytes = [&[][..]; 2];
        for (to, from) in bytes.iter_mut().zip([&package, &points]) {
            if from.is_null() {
                continue;
            }
            // SAFETY: a direct buffer of this size, and Kotlin waits for this call.
            *to = unsafe {
                std::slice::from_raw_parts(
                    env.get_direct_buffer_address(from)?,
                    env.get_direct_buffer_capacity(from)?,
                )
            };
        }
        let [package, points] = bytes;
        let model = |name| package::file(package, name).ok_or_else(|| format!("{name} is missing"));
        let finder = model("hand_detector.tflite")?;
        let points = if points.is_empty() {
            model("hand_landmarks_detector.tflite")?
        } else {
            points
        };
        let runtime = runtime()?;
        let threads = cores::use_fast_ones();
        let analyzer = Analyzer::new(&runtime, finder, points, threads);
        if analyzer.is_err() {
            cores::use_all();
        }
        Ok(Box::into_raw(Box::new(analyzer?)) as jlong)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_destroyAnalyzer<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    // SAFETY: Kotlin calls this once per `createAnalyzer` and forgets the handle.
    drop(unsafe { Box::from_raw(handle as *mut Analyzer) });
    cores::use_all();
}

/// Writes the hand to `to`, laid out like the input of the engine.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_analyze<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    time_ns: jlong,
    picture: JByteBuffer<'l>,
    stride: jint,
    width: jint,
    height: jint,
    rotation: jint,
    to: JByteBuffer<'l>,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean, Failure> {
        let size = |v: jint| usize::try_from(v).unwrap_or(0);
        // SAFETY: a direct buffer of this size, and Kotlin waits for this call.
        let bytes = unsafe {
            std::slice::from_raw_parts(
                env.get_direct_buffer_address(&picture)?,
                env.get_direct_buffer_capacity(&picture)?,
            )
        };
        let picture = Picture::new(bytes, size(width), size(height), size(stride))
            .ok_or_else(|| "Unexpected picture size".to_string())?;
        let to = buffer::<INPUT_FLOATS>(env, &to)?;
        // SAFETY: only one thread uses the handle, between create and destroy.
        let analyzer = unsafe { &mut *(handle as *mut Analyzer) };
        let turn = (rotation / 90).rem_euclid(4) as u8;
        let Some(hand) = analyzer.find(picture, turn, time_ns as f64 / 1e9)? else {
            return Ok(false);
        };
        // SAFETY: large enough, and no one else uses it during this call.
        let to = unsafe { &mut *to };
        let (points, world) = to.split_at_mut(COUNT * 2);
        for (to, p) in points.as_chunks_mut::<2>().0.iter_mut().zip(hand.points) {
            *to = [p.x, p.y];
        }
        world.as_chunks_mut::<3>().0.copy_from_slice(&hand.world);
        Ok(true)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Grain in the last picture analyzed.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_analyzerGrain<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> jfloat {
    // SAFETY: as in `analyze`.
    unsafe { &*(handle as *const Analyzer) }.grain()
}
