//! What the goniometer takes from the spectral weighting, which is a shared
//! screen (`eulumdat_app::screens::weighting`): the saved curves and the
//! editor's text as that screen keeps them in this browser, and the shared
//! wording.

pub(crate) use eulumdat_app::ui::fill;
pub(crate) use eulumdat_app::weighting::{error_text, num, ratio_text, SavedCurve};

/// localStorage: the saved curves (JSON list of name + text).
const SAVED_KEY: &str = "eulumdat_weighting_curves";
/// localStorage: the editor's text, so it survives a reload.
const DRAFT_KEY: &str = "eulumdat_weighting_draft";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub(crate) fn load_saved() -> Vec<SavedCurve> {
    storage()
        .and_then(|s| s.get_item(SAVED_KEY).ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub(crate) fn load_draft() -> Option<String> {
    storage()
        .and_then(|s| s.get_item(DRAFT_KEY).ok().flatten())
        .filter(|t| !t.trim().is_empty())
}
