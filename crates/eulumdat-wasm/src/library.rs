//! The old library of opened files: the model comes from
//! [`eulumdat_app::library`]; this module reads it from localStorage
//! ([`STORAGE_KEY`]) for the one-time move into a project.

pub use eulumdat_app::library::*;

/// localStorage key holding the JSON-serialized [`Library`].
pub const STORAGE_KEY: &str = "eulumdat_library";

/// The persisted library from `localStorage`; empty on any failure (key
/// missing, JSON parse error, browser without localStorage); never panics.
pub fn load() -> Library {
    let Some(window) = web_sys::window() else {
        return Library::default();
    };
    let Ok(Some(storage)) = window.local_storage() else {
        return Library::default();
    };
    let Ok(Some(raw)) = storage.get_item(STORAGE_KEY) else {
        return Library::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}
