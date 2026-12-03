//! What the older "Compare sources" view and the goniometer still take from
//! the spectral weighting of one source, which is a shared screen now
//! (`eulumdat_app::screens::weighting`): the saved curves and the editor's
//! text as that screen keeps them in this browser, the curve selector's
//! options, and the shared wording.

pub(crate) use eulumdat_app::ui::fill;
pub use eulumdat_app::weighting::SpectrumOrigin;
pub(crate) use eulumdat_app::weighting::{
    error_text, group_label, metric_label, metric_value, num, preset_name, ratio_text, SavedCurve,
};
use eulumdat_spectrum::weighting::{PresetGroup, WeightingCurve};
use leptos::prelude::*;

/// localStorage: the saved curves (JSON list of name + text).
const SAVED_KEY: &str = "eulumdat_weighting_curves";
/// localStorage: the editor's text, so it survives a reload.
const DRAFT_KEY: &str = "eulumdat_weighting_draft";
/// The spectrum shown: wavelengths (nm), values, origin.
pub type ViewSpectrum = (Vec<f64>, Vec<f64>, SpectrumOrigin);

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

/// The selector's built-in curves, one `<optgroup>` per group.
pub(crate) fn preset_options(
    l: &eulumdat_i18n::UiWeighting,
    builtins: &[WeightingCurve],
    selected: &str,
) -> impl IntoView {
    PresetGroup::ALL
        .iter()
        .map(|g| {
            let items: Vec<(String, String)> = builtins
                .iter()
                .filter(|c| c.group() == Some(*g))
                .map(|c| {
                    (
                        format!("builtin:{}", c.id().unwrap_or_default()),
                        preset_name(l, c),
                    )
                })
                .collect();
            let selected = selected.to_string();
            (!items.is_empty()).then(|| {
                view! {
                    <optgroup label=group_label(l, *g)>
                        {items.into_iter().map(|(v, n)| {
                            let sel = v == selected;
                            view! { <option value=v selected=sel>{n}</option> }
                        }).collect_view()}
                    </optgroup>
                }
            })
        })
        .collect_view()
}
