//! JNI bridge for the tracking process.
//!
//! Per camera frame there is one call and no allocation: landmarks and results
//! travel through two direct buffers that Kotlin owns and keeps alive.

mod analysis;
mod benchmark;

use std::sync::{Mutex, PoisonError};

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned};
use tht_core::flow::Follower;
use tht_core::grain::{Cleaner, Picture};
use tht_core::landmark::{COUNT, INDEX_TIP, MIDDLE_MCP, WRIST};
use tht_core::{Engine, Event, Hand, MAX_TARGETS, Output, Rotation, Settings, Target, Vec2};

/// x and y of every landmark in camera image coordinates, then x, y and z of every world landmark.
const INPUT_FLOATS: usize = COUNT * 5;
/// See `Frame.kt` for the matching names.
const RESULT_FLOATS: usize = 21;
/// Results, then x and y of every landmark, upright and mirrored.
const OUTPUT_FLOATS: usize = RESULT_FLOATS + COUNT * 2;

struct Bridge {
    engine: Engine,
    follower: Follower,
    hand: Option<Hand>,
    /// When the newest picture was taken.
    newest: f64,
    input: *const [f32; INPUT_FLOATS],
    output: *mut [f32; OUTPUT_FLOATS],
}

// SAFETY: the pointers are only used while the surrounding mutex is locked.
unsafe impl Send for Bridge {}

type Handle = Mutex<Bridge>;

/// Keeps its memory from one picture to the next.
static CLEANER: Mutex<Cleaner> = Mutex::new(Cleaner::new());

fn with_bridge<T>(handle: jlong, f: impl FnOnce(&mut Bridge) -> T) -> T {
    // SAFETY: Kotlin passes the value `create` returned and never uses it after `destroy`.
    let bridge = unsafe { &*(handle as *const Handle) };
    f(&mut bridge.lock().unwrap_or_else(PoisonError::into_inner))
}

fn buffer<const N: usize>(env: &Env, buffer: &JByteBuffer) -> jni::errors::Result<*mut [f32; N]> {
    let address = env.get_direct_buffer_address(buffer)?;
    let capacity = env.get_direct_buffer_capacity(buffer)?;
    if capacity < N * size_of::<f32>() || !(address as usize).is_multiple_of(align_of::<f32>()) {
        return Err(jni::errors::Error::JniCall(
            jni::errors::JniError::InvalidArguments,
        ));
    }
    Ok(address.cast())
}

fn event_code(event: Event) -> (f32, f32) {
    match event {
        Event::None => (0.0, 0.0),
        Event::Tap => (1.0, 0.0),
        Event::Down => (2.0, 0.0),
        Event::Move => (3.0, 0.0),
        Event::Up => (4.0, 0.0),
        Event::Cancel => (5.0, 0.0),
        Event::Trigger(action) => (6.0, action as u8 as f32),
    }
}

fn write(out: &mut [f32; OUTPUT_FLOATS], result: &Output, hand: Option<&Hand>) {
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    let (event, action) = event_code(result.event);
    let target = result.target.unwrap_or_default();
    let tip = hand.map_or(Vec2::default(), |h| h.point(INDEX_TIP));
    out[..RESULT_FLOATS].copy_from_slice(&[
        result.cursor.x,
        result.cursor.y,
        flag(result.visible),
        result.pinch,
        result.hold.map_or(0.0, |h| h as u8 as f32),
        result.hold_progress,
        event,
        action,
        flag(result.paused),
        hand.map_or(-1.0, Hand::index_pinch),
        tip.x,
        tip.y,
        result.touch.x,
        result.touch.y,
        result.fling.x,
        result.fling.y,
        target.min.x,
        target.min.y,
        target.max.x,
        target.max.y,
        result.grip.map_or(0.0, |f| f32::from(f as u8 + 1)),
    ]);
    if let Some(hand) = hand {
        for (i, xy) in out[RESULT_FLOATS..]
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .enumerate()
        {
            let p = hand.point(i);
            *xy = [p.x, p.y];
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_version<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| env.new_string(tht_core::VERSION))
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Corrects anything invalid, so Kotlin only ever stores and reads valid settings.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_sanitizeSettings<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    json: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| {
        let json = json.try_to_string(env)?;
        env.new_string(Settings::from_json(&json).to_json())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_create<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    input: JByteBuffer<'l>,
    output: JByteBuffer<'l>,
    settings: JString<'l>,
) -> jlong {
    env.with_env(|env| -> jni::errors::Result<jlong> {
        let settings = Settings::from_json(&settings.try_to_string(env)?);
        let bridge = Bridge {
            engine: Engine::new(settings, 1.0, 1.0),
            follower: Follower::default(),
            hand: None,
            newest: f64::NEG_INFINITY,
            input: buffer::<INPUT_FLOATS>(env, &input)?,
            output: buffer::<OUTPUT_FLOATS>(env, &output)?,
        };
        Ok(Box::into_raw(Box::new(Mutex::new(bridge))) as jlong)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_destroy<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    // SAFETY: Kotlin calls this once per `create` and forgets the handle.
    drop(unsafe { Box::from_raw(handle as *mut Handle) });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_configure<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    settings: JString<'l>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let settings = Settings::from_json(&settings.try_to_string(env)?);
        with_bridge(handle, |b| b.engine.set_settings(settings));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_setScreen<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    width: jfloat,
    height: jfloat,
) {
    with_bridge(handle, |b| b.engine.set_screen(width, height));
}

/// `targets` holds left, top, right and bottom of `count` targets, 0 to 1.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_setTargets<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    targets: JByteBuffer<'l>,
    count: jint,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let all = buffer::<{ MAX_TARGETS * 4 }>(env, &targets)?;
        // SAFETY: the size was just checked, and Kotlin does not touch the buffer meanwhile.
        let (all, _) = unsafe { &*all }.as_chunks::<4>();
        let count = usize::try_from(count).unwrap_or(0).min(all.len());
        let targets = all[..count].iter().map(|t| Target {
            min: Vec2::new(t[0], t[1]),
            max: Vec2::new(t[2], t[3]),
        });
        with_bridge(handle, |b| b.engine.set_targets(targets));
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// Copies a camera picture (RGBA) without padding and without grain. Returns how much grain it had,
/// or -1 if the buffers are too small. For one thread at a time.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_clean<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    from: JByteBuffer<'l>,
    stride: jint,
    width: jint,
    height: jint,
    to: JByteBuffer<'l>,
) -> jfloat {
    env.with_env(|env| -> jni::errors::Result<jfloat> {
        let size = |v: jint| usize::try_from(v).unwrap_or(0);
        let bytes = env.get_direct_buffer_capacity(&from)?;
        let space = env.get_direct_buffer_capacity(&to)?;
        // SAFETY: both are direct buffers of these sizes, and Kotlin waits for this call.
        let (from, to) = unsafe {
            (
                std::slice::from_raw_parts(env.get_direct_buffer_address(&from)?, bytes),
                std::slice::from_raw_parts_mut(env.get_direct_buffer_address(&to)?, space),
            )
        };
        let picture = Picture::new(from, size(width), size(height), size(stride));
        let Some(picture) = picture.filter(|p| to.len() >= p.width * p.height * 4) else {
            return Ok(-1.0);
        };
        let mut cleaner = CLEANER.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(cleaner.clean(picture, to))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Returns the code of the event that ends a touch in progress, or 0.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_setHolds<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    on: jboolean,
) {
    with_bridge(handle, |b| b.engine.set_holds(on));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_setPaused<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    paused: jboolean,
) -> jint {
    with_bridge(handle, |b| {
        event_code(b.engine.set_paused(paused)).0 as jint
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_process<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    has_hand: jboolean,
    time_ns: jlong,
    width: jint,
    height: jint,
    rotation: jint,
) -> jboolean {
    with_bridge(handle, |b| {
        // SAFETY: both buffers were size-checked in `create`, Kotlin keeps them alive, and
        // Kotlin does not touch them during this call.
        let (input, output) = unsafe { (&*b.input, &mut *b.output) };
        let hand = has_hand.then(|| {
            let points = std::array::from_fn(|i| Vec2::new(input[i * 2], input[i * 2 + 1]));
            Hand::from_camera(
                &points,
                width as f32,
                height as f32,
                Rotation::from_degrees(rotation),
                true,
            )
            .with_space(&std::array::from_fn(|i| {
                std::array::from_fn(|axis| input[COUNT * 2 + i * 3 + axis])
            }))
        });
        let hand = hand.filter(Hand::is_valid);
        let time = time_ns as f64 / 1e9;
        let size = Vec2::new(width as f32, height as f32);
        let tip = hand.and_then(|_| {
            let pixel = |i: usize| Vec2::new(input[i * 2] * size.x, input[i * 2 + 1] * size.y);
            let palm = pixel(WRIST).distance(pixel(MIDDLE_MCP));
            let tip = b.follower.correct(pixel(INDEX_TIP), palm, time)?;
            Some((upright(tip, size, rotation), b.newest))
        });
        let result = b.engine.process_late(hand.as_ref(), time, tip);
        if !b.engine.sees_hand() {
            b.follower.forget();
        }
        b.hand = hand;
        write(output, &result, hand.as_ref());
        tip.is_some()
    })
}

fn upright(pixel: Vec2, size: Vec2, rotation: jint) -> Vec2 {
    let p = Vec2::new(pixel.x / size.x, pixel.y / size.y);
    Rotation::from_degrees(rotation).upright(p, true)
}

/// Follows the fingertip in a new camera picture (RGBA), without waiting for the detector.
/// Returns whether that changed anything; the output buffer then holds the result.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_follow<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    time_ns: jlong,
    from: JByteBuffer<'l>,
    stride: jint,
    width: jint,
    height: jint,
    rotation: jint,
) -> jboolean {
    env.with_env(|env| -> jni::errors::Result<jboolean> {
        let length = |v: jint| usize::try_from(v).unwrap_or(0);
        let bytes = env.get_direct_buffer_capacity(&from)?;
        // SAFETY: a direct buffer of this size, and Kotlin waits for this call.
        let bytes =
            unsafe { std::slice::from_raw_parts(env.get_direct_buffer_address(&from)?, bytes) };
        let Some(picture) = Picture::new(bytes, length(width), length(height), length(stride))
        else {
            return Ok(false);
        };
        let time = time_ns as f64 / 1e9;
        Ok(with_bridge(handle, |b| {
            b.newest = time;
            let Some(tip) = b.follower.picture(picture, time) else {
                return false;
            };
            let size = Vec2::new(width as f32, height as f32);
            let Some(result) = b.engine.follow(upright(tip, size, rotation), time) else {
                return false;
            };
            // SAFETY: as in `process`.
            write(unsafe { &mut *b.output }, &result, b.hand.as_ref());
            true
        }))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
