//! Thin JNI bridge for the tracking process.

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JString};

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_tecnolegend_tecnohandtracker_NativeCore_version<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| env.new_string(tht_core::VERSION))
        .resolve::<ThrowRuntimeExAndDefault>()
}
