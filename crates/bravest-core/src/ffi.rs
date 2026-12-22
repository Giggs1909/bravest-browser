//! C ABI for the native mobile shells.
//!
//! Kotlin (`MainActivity.kt`) and Swift (`ContentView.swift`) reach these
//! through JNI/`extern "C"`. Strings are UTF-8, NUL-terminated, owned by Rust:
//! every pointer returned here must be handed back to [`bravest_free_string`].

use std::ffi::{CStr, CString, c_char};

use crate::config;

/// Move a Rust string across the boundary, or null if it contains a NUL.
fn out(s: String) -> *mut c_char {
    CString::new(s)
        .map(CString::into_raw)
        .unwrap_or(std::ptr::null_mut())
}

/// Borrow a caller string. Null is treated as "not supplied".
///
/// # Safety
/// `ptr` must be null or a valid NUL-terminated string for the call's duration.
unsafe fn read(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

/// Version string the shell prints in its about surface.
#[unsafe(no_mangle)]
pub extern "C" fn bravest_version() -> *mut c_char {
    out(env!("CARGO_PKG_VERSION").to_string())
}

/// Default settings as JSON, so a fresh install on Android or iOS is identical
/// to a fresh install on the desktop.
#[unsafe(no_mangle)]
pub extern "C" fn bravest_default_config_json() -> *mut c_char {
    out(serde_json::to_string(&config::Config::default()).unwrap_or_else(|_| "{}".into()))
}

/// Resolved theme tokens for a theme name and accent colour, as JSON. This is
/// the same resolver `chrome.html` and every page consume, so mobile theming
/// cannot drift from desktop theming.
///
/// # Safety
/// Both pointers must be null or valid NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bravest_theme_tokens_json(
    theme: *const c_char,
    accent: *const c_char,
) -> *mut c_char {
    let mut cfg = config::Config::default();
    if let Some(theme) = unsafe { read(theme) } {
        cfg.theme = theme;
    }
    if let Some(accent) = unsafe { read(accent) } {
        cfg.accent = accent;
    }
    let tokens = config::theme_tokens(&cfg);
    out(serde_json::to_string(&tokens).unwrap_or_else(|_| "{}".into()))
}

/// Release a string produced by any `bravest_*` function above.
///
/// # Safety
/// `ptr` must come from this crate and must not be freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bravest_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(unsafe { CString::from_raw(ptr) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_crosses_the_boundary() {
        let p = bravest_version();
        assert!(!p.is_null());
        let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
        unsafe { bravest_free_string(p) };
        assert_eq!(s, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn theme_tokens_resolve_a_named_theme() {
        let theme = CString::new("amoled").unwrap();
        let accent = CString::new("#ffffff").unwrap();
        let p = unsafe { bravest_theme_tokens_json(theme.as_ptr(), accent.as_ptr()) };
        assert!(!p.is_null());
        let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
        unsafe { bravest_free_string(p) };
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert!(v.is_object() && !v.as_object().unwrap().is_empty(), "{s}");
    }

    #[test]
    fn null_inputs_fall_back_to_defaults() {
        let p = unsafe { bravest_theme_tokens_json(std::ptr::null(), std::ptr::null()) };
        assert!(!p.is_null());
        unsafe { bravest_free_string(p) };
    }
}
