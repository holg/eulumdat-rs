//! What Android's Java side needs that uniffi cannot carry: the native
//! window behind a `Surface`, for the Light scene's GPU surface
//! (`eu.trahe.candelabra.ui.NativeSurface` in the app).

use std::ffi::{c_char, c_int, c_void, CString};

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// A line in the system log (logcat, tag `candelabra`): stderr goes nowhere
/// on Android.
pub fn log(text: &str) {
    const WARN: c_int = 5;
    let Ok(text) = CString::new(text.replace('\0', " ")) else {
        return;
    };
    // SAFETY: two NUL-terminated strings that live through the call
    unsafe {
        __android_log_write(WARN, c"candelabra".as_ptr(), text.as_ptr());
    }
}

/// `NativeSurface.windowOf(Surface): Long`: the window behind the surface,
/// with one reference held for the caller; 0 when there is none.
#[no_mangle]
pub extern "system" fn Java_eu_trahe_candelabra_ui_NativeSurface_windowOf(
    env: *mut c_void,
    _class: *mut c_void,
    surface: *mut c_void,
) -> i64 {
    if env.is_null() || surface.is_null() {
        return 0;
    }
    // SAFETY: called by the JVM with its own env and a live Surface
    unsafe { ANativeWindow_fromSurface(env, surface) as i64 }
}

/// `NativeSurface.release(Long)`: gives the reference of `windowOf` back
/// (after [`crate::light_scene::LightSceneSession::detach`]).
#[no_mangle]
pub extern "system" fn Java_eu_trahe_candelabra_ui_NativeSurface_release(
    _env: *mut c_void,
    _class: *mut c_void,
    window: i64,
) {
    if window != 0 {
        // SAFETY: a window `windowOf` gave out, released once
        unsafe { ANativeWindow_release(window as *mut c_void) }
    }
}
