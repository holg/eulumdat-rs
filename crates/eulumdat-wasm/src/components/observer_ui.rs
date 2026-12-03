//! The photometric observer: the global setting (CIE 2° V(λ), normative,
//! the default; CIE 10° V10(λ), for comparison only). Method: Fryc I et al.
//! (2026), Scientific Reports, doi:10.1038/s41598-026-79196-5 (the
//! arithmetic is `eulumdat_spectrum::observer`; the comparisons are shared
//! screens: `eulumdat_app::observer`).
//!
//! - Setting: context [`ObserverSetting`], link `observer=v10` (only written
//!   when not the default), localStorage `eulumdat_observer` (the street
//!   app reads it there too).
//! - The editor luminaire's spectrum (the attached / ATLA spectrum, else
//!   one synthesized from the colour temperature): its R, δΦv and CCT go
//!   to localStorage `eulumdat_observer_luminaire` for the street app.
//! - Compliance checks never use the setting: they stay on V(λ).

use crate::i18n::use_locale;
use eulumdat::atla::LuminaireOpticalData;
use eulumdat_app::observer::{cct_of, luminaire_spectrum};
use eulumdat_spectrum::observer::{self, Observer};
use leptos::prelude::*;

/// localStorage: the chosen observer (`v2` / `v10`).
pub const STORAGE_KEY: &str = "eulumdat_observer";
/// localStorage: the editor luminaire's R, δΦv and CCT, for the street app.
pub const LUMINAIRE_KEY: &str = "eulumdat_observer_luminaire";
/// The paper.
pub const DOI_URL: &str = "https://doi.org/10.1038/s41598-026-79196-5";

/// The chosen photometric observer (context).
#[derive(Clone, Copy)]
pub struct ObserverSetting(pub RwSignal<Observer>);

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// The setting: the link's `observer=`, else the stored one, else V(λ).
pub fn init(link: Option<String>) -> ObserverSetting {
    let stored = storage()
        .and_then(|s| s.get_item(STORAGE_KEY).ok().flatten())
        .and_then(|v| Observer::from_id(&v));
    let initial = link
        .as_deref()
        .and_then(Observer::from_id)
        .or(stored)
        .unwrap_or_default();
    let s = RwSignal::new(initial);
    Effect::new(move |_| {
        let o = s.get();
        if let Some(st) = storage() {
            let _ = st.set_item(STORAGE_KEY, o.id());
        }
        crate::link_state::set("observer", (o != Observer::V2).then(|| o.id().to_string()));
    });
    ObserverSetting(s)
}

/// The observer chosen (V(λ) without the context).
pub fn use_observer() -> Signal<Observer> {
    match use_context::<ObserverSetting>() {
        Some(o) => Signal::derive(move || o.0.get()),
        None => Signal::derive(|| Observer::V2),
    }
}

/// Hand the observer data of the editor's luminaire to the street app
/// (localStorage).
pub fn provide_luminaire_spectrum(atla_doc: ReadSignal<LuminaireOpticalData>) {
    let spectrum = Memo::new(move |_| luminaire_spectrum(&atla_doc.get()));
    Effect::new(move |_| {
        let Some(st) = storage() else {
            return;
        };
        match spectrum.get() {
            Some((spd, synth)) => {
                let cct = synth.or_else(|| cct_of(&spd));
                let json = serde_json::json!({
                    "ratio": observer::ratio(&spd),
                    "delta_phi": observer::delta_phi(&spd),
                    "cct": cct,
                    "synthesized": synth.is_some(),
                });
                let _ = st.set_item(LUMINAIRE_KEY, &json.to_string());
            }
            None => {
                let _ = st.remove_item(LUMINAIRE_KEY);
            }
        }
    });
}

/// "ⓘ": shows the method's citation with the DOI link.
#[component]
pub fn ObserverInfo() -> impl IntoView {
    let locale = use_locale();
    let open = RwSignal::new(false);
    view! {
        <span class="observer-info" style="position: relative;">
            <button class="btn btn-secondary" style="padding: 0 7px; font-size: 0.85rem;"
                title=move || locale.get().ui.observer.method.clone()
                on:click=move |_| open.update(|o| *o = !*o)>"ⓘ"</button>
            {move || open.get().then(|| view! {
                <span class="observer-info-text" style="margin-left: 6px; font-size: 0.8rem;">
                    <a href=DOI_URL target="_blank" rel="noopener">{locale.get().ui.observer.method.clone()}</a>
                </span>
            })}
        </span>
    }
}

/// The global setting (header).
#[component]
pub fn ObserverSelect() -> impl IntoView {
    let locale = use_locale();
    let Some(setting) = use_context::<ObserverSetting>() else {
        return ().into_any();
    };
    view! {
        <span class="observer-setting" style="display: inline-flex; gap: 4px; align-items: center;">
            <select class="observer-select" style="max-width: 12em;"
                title=move || locale.get().ui.observer.setting.clone()
                on:change=move |ev| {
                    if let Some(o) = Observer::from_id(&event_target_value(&ev)) {
                        setting.0.set(o);
                    }
                }>
                {move || {
                    let t = locale.get().ui.observer;
                    let cur = setting.0.get();
                    Observer::SHIPPED.iter().map(|o| {
                        let label = if *o == Observer::V2 { t.v2.clone() } else { t.v10.clone() };
                        view! { <option value=o.id() selected=*o == cur>{label}</option> }
                    }).collect_view()
                }}
            </select>
            <ObserverInfo/>
        </span>
    }
    .into_any()
}
