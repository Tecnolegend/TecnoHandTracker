//! Pure tracking logic. No Android or JNI code belongs here, so everything can
//! be tested on a normal computer.

/// Version reported across the JNI bridge.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
