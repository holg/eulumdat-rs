//! The address bar follows the app. Views put their state into one store
//! (the bundled template shown, the spectral sub-view, the weighting
//! preset, the comparison, …) and `App` writes it, with the tab, as the
//! URL's hash via `history.replaceState`: no reload, no history entry, no
//! `hashchange`. So the URL can be copied at any moment and opens the same
//! view; links are read once at start-up (`app::RtLinkParams`) as before.
//!
//! The Outdoor and Interior designers keep writing their own
//! `#designer?…` / `#interior?…` links; while one of them is shown the
//! store is not written.

use leptos::prelude::*;

/// The link keys and their values, in the order they were set.
pub type LinkPairs = ArcRwSignal<Vec<(String, String)>>;

thread_local! {
    // Reference-counted, not owned by a reactive owner: an arena signal
    // created on first use belonged to whoever touched the store first
    // (e.g. an Effect) and was disposed when that one re-ran.
    static STORE: LinkPairs = ArcRwSignal::new(Vec::new());
}

/// The store.
pub fn store() -> LinkPairs {
    STORE.with(|s| s.clone())
}

/// Set (`Some`) or remove (`None`) a link key; nothing happens when the
/// value is already the same.
pub fn set(key: &str, value: Option<String>) {
    let s = store();
    let same =
        s.with_untracked(|v| v.iter().find(|(k, _)| k == key).map(|(_, x)| x.clone()) == value);
    if same {
        return;
    }
    s.update(|v| {
        v.retain(|(k, _)| k != key);
        if let Some(value) = value {
            v.push((key.to_string(), value));
        }
    });
}

/// Remove several keys.
pub fn remove(keys: &[&str]) {
    for k in keys {
        set(k, None);
    }
}

/// `key=value&…` with every value percent-encoded once.
pub fn encode(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| {
            let v = js_sys::encode_uri_component(v)
                .as_string()
                .unwrap_or_default();
            format!("{k}={v}")
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// Replace the hash without reloading (an empty hash clears it).
pub fn write_hash(hash: &str) {
    let Some(w) = web_sys::window() else {
        return;
    };
    let loc = w.location();
    if loc.hash().unwrap_or_default() == hash {
        return;
    }
    let url = if hash.is_empty() {
        format!(
            "{}{}",
            loc.pathname().unwrap_or_default(),
            loc.search().unwrap_or_default()
        )
    } else {
        hash.to_string()
    };
    if let Ok(h) = w.history() {
        let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url));
    }
}
