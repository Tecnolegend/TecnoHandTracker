//! The scenes of `tht-bench` for the benchmark in the app. Kotlin finds the hands, so whatever the
//! phone uses gets measured. One thread creates, uses and ends a run.

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jint, jlong};
use jni::{Env, EnvUnowned};
use tht_bench::scene::{HEIGHT, SCENES, WIDTH};
use tht_bench::{Next, Run, summary};
use tht_core::Vec2;
use tht_core::landmark::COUNT;

use super::{INPUT_FLOATS, buffer};

const PICTURE: usize = WIDTH * HEIGHT;

fn text<'l>(env: &mut Env<'l>, value: &impl serde::Serialize) -> jni::errors::Result<JString<'l>> {
    JString::from_str(env, serde_json::to_string(value).unwrap_or_default())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeBenchmark_scenes<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jint {
    SCENES.len() as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeBenchmark_begin<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    scene: jint,
) -> jlong {
    Box::into_raw(Box::new(Run::new(scene as usize % SCENES.len()))) as jlong
}

/// Goes on to the next picture and copies it. See `NativeBenchmark.kt` for the numbers returned.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeBenchmark_next<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    picture: JByteBuffer<'l>,
) -> jint {
    env.with_env(|env| -> jni::errors::Result<jint> {
        let to = buffer::<PICTURE>(env, &picture)?;
        // SAFETY: only one thread uses the handle, between `begin` and `end`.
        let run = unsafe { &mut *(handle as *mut Run) };
        let next = run.go_on();
        // SAFETY: large enough, and no one else uses it during this call.
        unsafe {
            std::ptr::copy_nonoverlapping(run.picture().as_ptr(), to.cast(), run.picture().len());
        }
        Ok(match next {
            Next::Detect => 0,
            Next::Wait => 1,
            Next::Done => 2,
        })
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// The answer for the last picture, laid out like the input of the engine.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeBenchmark_detected<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    found: jboolean,
    took_ns: jlong,
    hand: JByteBuffer<'l>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        // SAFETY: as in `next`.
        let (run, hand) = unsafe {
            (
                &mut *(handle as *mut Run),
                &*buffer::<INPUT_FLOATS>(env, &hand)?,
            )
        };
        let (flat, space) = hand.split_at(COUNT * 2);
        let flat = flat.as_chunks::<2>().0;
        let space = space.as_chunks::<3>().0;
        let points = (
            std::array::from_fn(|i| Vec2::new(flat[i][0], flat[i][1])),
            std::array::from_fn(|i| space[i]),
        );
        run.detected(found.then_some(points), took_ns as f64 / 1e9);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Returns the result as JSON.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeBenchmark_end<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> JString<'l> {
    // SAFETY: Kotlin calls this once per `begin` and forgets the handle.
    let run = unsafe { Box::from_raw(handle as *mut Run) };
    env.with_env(|env| text(env, &run.finish()))
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Takes a JSON array of results.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeBenchmark_summary<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    results: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> jni::errors::Result<JString<'l>> {
        let results = results.try_to_string(env)?;
        let results: Vec<_> = serde_json::from_str(&results).unwrap_or_default();
        text(env, &summary(&results))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
