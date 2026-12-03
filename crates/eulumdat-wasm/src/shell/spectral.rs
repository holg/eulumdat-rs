//! The editor's Spectral tab: the shared screen `spectral` (eulumdat-app)
//! for the spectrum, its metrics and its colour quality; its chooser also
//! offers the spectral weighting, shown below it: one source by the shared
//! screen `weighting`, the comparison of several sources by the older view
//! until that is a shared screen too.

use eulumdat_app::screens::spectral::{intent, Origin, Spectral};
use eulumdat_app::screens::spectrum_lab::CAP_CHART_IMPORT;
use eulumdat_app::screens::weighting::Weighting;
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;

use super::{fragment, fragment_with};
use crate::components::app::{AttachSpectrum, RtLinkParams};
use crate::components::diagram_zoom::DiagramZoom;
use crate::components::spd_digitize::{self, ChartImport};
use crate::components::weighting_compare::WeightingCompare;
use crate::components::weighting_view::{SpectrumOrigin, ViewSpectrum};

/// Request for the Spectral tab to show a view (`spd`, `metrics`,
/// `colour-quality`, `tm30-hue`, `weighting`), e.g. from a dashboard tile.
/// App-wide context; the tab takes the request and clears it.
#[derive(Clone, Copy)]
pub struct SpectralViewRequest(pub RwSignal<Option<String>>);

/// The view the host adds to the screen's chooser.
const WEIGHTING: &str = "weighting";

/// `spectralview=…` of the start-up link, once per page load (a later
/// visit of the tab opens on the spectrum).
fn link_view() -> Option<String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static APPLIED: AtomicBool = AtomicBool::new(false);
    if APPLIED.swap(true, Ordering::Relaxed) {
        return None;
    }
    let pairs = use_context::<RtLinkParams>()?.0.get_value();
    let view = pairs.iter().find(|(k, _)| k == "spectralview")?.1.clone();
    // (an older name of the weighting view)
    Some(if view == "porphyrin" {
        WEIGHTING.to_string()
    } else {
        view
    })
}

/// The Spectral tab.
pub fn spectral_tab(dark: Memo<bool>) -> AnyView {
    let locale = crate::i18n::use_locale();
    // (contexts are taken now: a handler cannot look them up)
    let attach = use_context::<AttachSpectrum>();
    let chart = use_context::<ChartImport>();
    let requests = use_context::<SpectralViewRequest>();

    let mut model = Spectral::page();
    model.attach.host_attaches = attach.is_some();
    model.host_views = vec![(
        WEIGHTING.to_string(),
        locale.get_untracked().ui.weighting.subtab.clone(),
    )];
    if let Some(view) = link_view() {
        model.show(&view);
    }
    let caps: &'static [&'static str] = if chart.is_some() {
        &[CAP_CHART_IMPORT]
    } else {
        &[]
    };
    let screen = fragment_with(model, caps);
    super::luminaire::show_spectral(screen.clone());
    let relink = super::follow_link(&screen);

    // what the older weighting view is shown for: the screen's spectrum
    let host_view = RwSignal::new(None::<String>);
    let spectrum = RwSignal::new(None::<ViewSpectrum>);
    let name = RwSignal::new(String::new());
    let read = {
        let screen = screen.clone();
        move || {
            let (shown, now, called) = screen.model(|m| {
                (
                    m.host_view().map(str::to_string),
                    m.spectrum().map(|(s, origin)| {
                        (
                            s.wavelengths.clone(),
                            s.values.clone(),
                            match origin {
                                Origin::Measured => SpectrumOrigin::Measured,
                                Origin::Synthesized { .. } => SpectrumOrigin::Synthesized,
                                Origin::Sample => SpectrumOrigin::Sample,
                            },
                        )
                    }),
                    m.luminaire_name(),
                )
            });
            if host_view.get_untracked() != shown {
                host_view.set(shown);
            }
            if spectrum.with_untracked(|s| *s != now) {
                spectrum.set(now);
            }
            if name.with_untracked(|n| *n != called) {
                name.set(called);
            }
            super::luminaire::shown_changed();
        }
    };
    read();
    screen.on_event(read.clone());

    // the chooser's entry of the host follows the language
    Effect::new({
        let (screen, read) = (screen.clone(), read.clone());
        move |_| {
            let title = locale.get().ui.weighting.subtab.clone();
            screen.update(move |m| {
                if m.host_views.first().is_none_or(|(_, t)| *t != title) {
                    m.host_views = vec![(WEIGHTING.to_string(), title)];
                }
            });
            read();
        }
    });
    // a view asked for from elsewhere (a dashboard tile)
    if let Some(requests) = requests {
        Effect::new({
            let (screen, read, relink) = (screen.clone(), read.clone(), relink.clone());
            move |_| {
                if let Some(view) = requests.0.get() {
                    requests.0.set(None);
                    screen.update(move |m| m.show(&view));
                    read();
                    relink();
                }
            }
        });
    }
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            let ShellEffect::Intent { name, arg } = effect else {
                return;
            };
            let token = arg.get("token").and_then(|v| v.as_str());
            let Some(file) = token.and_then(|token| screen.take_file(token)) else {
                return;
            };
            match name.as_str() {
                intent::ATTACH_SPECTRUM => {
                    let Some(attach) = attach else {
                        return;
                    };
                    let name = file.name();
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Ok(text) = gloo_file::futures::read_as_text(&file.into()).await {
                            attach.0.run((name, text));
                        }
                    });
                }
                intent::IMPORT_CHART => {
                    if let Some(chart) = chart {
                        spd_digitize::start(file, chart);
                    }
                }
                _ => {}
            }
        }
    });

    let weighting = Memo::new(move |_| host_view.get().as_deref() == Some(WEIGHTING));
    view! {
        <div class="spectral-tab">
            <div class="spectral-page">{screen.view()}</div>
            // (zoom as everywhere: the wheel zooms inside, the gutter left
            // and right scrolls the page)
            {move || weighting.get().then(|| weighting_part(spectrum, name, dark))}
        </div>
    }
    .into_any()
}

/// `weighting=…` / `wcmp=1` of the start-up link, once per page load.
fn weighting_link() -> Vec<(String, String)> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static APPLIED: AtomicBool = AtomicBool::new(false);
    if APPLIED.swap(true, Ordering::Relaxed) {
        return Vec::new();
    }
    use_context::<RtLinkParams>()
        .map(|p| p.0.get_value())
        .unwrap_or_default()
        .into_iter()
        .filter(|(key, _)| matches!(key.as_str(), "weighting" | "wcmp"))
        .collect()
}

/// Spectral weighting: one source by the shared screen (on the app's
/// luminaire), the comparison of several by the older view, which the
/// screen's own switch shows and hides.
fn weighting_part(
    spectrum: RwSignal<Option<ViewSpectrum>>,
    name: RwSignal<String>,
    dark: Memo<bool>,
) -> AnyView {
    let locale = crate::i18n::use_locale();
    let mut model = Weighting::page(&super::env_now(), &weighting_link());
    model.host_compare = Some(
        locale
            .get_untracked()
            .ui
            .weighting_compare
            .mode_compare
            .clone(),
    );
    let screen = fragment(model);
    let _ = super::follow_link(&screen);
    let compare = RwSignal::new(screen.model(|m| m.shows_compare()));
    screen.on_event({
        let screen = screen.clone();
        move || {
            let now = screen.model(|m| m.shows_compare());
            if compare.get_untracked() != now {
                compare.set(now);
            }
        }
    });
    // the switch's second entry follows the language
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let title = locale.get().ui.weighting_compare.mode_compare.clone();
            screen.update(move |m| {
                if m.host_compare.as_ref() != Some(&title) {
                    m.host_compare = Some(title);
                }
            });
        }
    });
    view! {
        <div class="weighting-page">{screen.view()}</div>
        // (kept while one source is shown: its choices stay; zoom as
        // everywhere, with a gutter left and right where the page scrolls)
        <div class="spectral-fullwidth" style:display=move || if compare.get() { "" } else { "none" }>
            <DiagramZoom>
                <div class="spectral-zoom-inner">
                    <WeightingCompare
                        spectrum=Signal::derive(move || spectrum.get())
                        luminaire_name=Signal::derive(move || name.get())
                        dark=dark
                        active=Signal::derive(move || compare.get()) />
                </div>
            </DiagramZoom>
        </div>
    }
    .into_any()
}
