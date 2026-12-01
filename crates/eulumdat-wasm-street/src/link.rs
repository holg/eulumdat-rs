//! The designer's link keys (`standard`, `obs`) in the editor's address
//! bar. This bundle has no access to the editor's contexts: it goes through
//! `window.candelabraLinkGet(key)` / `window.candelabraLinkSet(key, value)`,
//! registered by the editor. Without them (bundle used alone) nothing
//! happens.

use wasm_bindgen::{JsCast, JsValue};

fn hook(name: &str) -> Option<js_sys::Function> {
    let w = web_sys::window()?;
    js_sys::Reflect::get(&w, &JsValue::from_str(name))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()
}

/// The value of a link key (from the link the editor was opened with, or
/// set since).
pub fn get(key: &str) -> Option<String> {
    hook("candelabraLinkGet")?
        .call1(&JsValue::NULL, &JsValue::from_str(key))
        .ok()?
        .as_string()
}

/// Set (`Some`) or remove (`None`) a link key.
pub fn set(key: &str, value: Option<&str>) {
    if let Some(f) = hook("candelabraLinkSet") {
        let v = value.map(JsValue::from_str).unwrap_or(JsValue::NULL);
        let _ = f.call2(&JsValue::NULL, &JsValue::from_str(key), &v);
    }
}
