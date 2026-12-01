//! The photometric observer: the global setting (CIE 2° V(λ), normative,
//! the default; CIE 10° V10(λ), for comparison only) and the observer
//! comparison widgets. Method: Fryc I et al. (2026), Scientific Reports,
//! doi:10.1038/s41598-026-79196-5 (the arithmetic is
//! `eulumdat_spectrum::observer`).
//!
//! - Setting: context [`ObserverSetting`], link `observer=v10` (only written
//!   when not the default), localStorage `eulumdat_observer` (the street
//!   app reads it there too).
//! - The editor luminaire's spectrum for the comparison
//!   ([`LuminaireSpectrum`] context): the attached / ATLA spectrum, else
//!   one synthesized from the colour temperature (labelled approximate).
//!   Its R, δΦv and CCT go to localStorage `eulumdat_observer_luminaire`
//!   for the street app.
//! - Compliance checks never use the setting: they stay on V(λ).

use crate::i18n::use_locale;
use eulumdat::atla::LuminaireOpticalData;
use eulumdat_spectrum::observer::{self, NetReference, Observer};
use eulumdat_spectrum::Spd;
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

/// The editor luminaire's spectrum and whether it was synthesized from a
/// colour temperature (`Some(cct)`) (context).
#[derive(Clone, Copy)]
pub struct LuminaireSpectrum(pub Signal<Option<(Spd, Option<f64>)>>);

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

/// The spectrum of a luminaire document: its first emitter spectrum, else
/// one synthesized from its colour temperature (`Some(cct)` in the pair).
pub fn luminaire_spectrum(doc: &LuminaireOpticalData) -> Option<(Spd, Option<f64>)> {
    if let Some(s) = doc
        .emitters
        .iter()
        .find_map(|e| e.spectral_distribution.clone())
    {
        if s.wavelengths.len() >= 2 && s.wavelengths.len() == s.values.len() {
            return Some((Spd::new(&s.wavelengths, &s.values), None));
        }
    }
    let (cct, cri) = doc.emitters.iter().find_map(|e| {
        e.cct
            .map(|cct| (cct, e.color_rendering.as_ref().and_then(|c| c.ra)))
    })?;
    let s = eulumdat::atla::spectral::synthesize_spectrum(cct, cri);
    Some((Spd::new(&s.wavelengths, &s.values), Some(cct)))
}

/// CCT of a spectrum (CIE 1931 2°), when it has one.
pub fn cct_of(spd: &Spd) -> Option<f64> {
    let sd = eulumdat::atla::SpectralDistribution {
        wavelengths: spd.wavelengths().to_vec(),
        values: spd.values().to_vec(),
        units: eulumdat::atla::SpectralUnits::Relative,
        ..Default::default()
    };
    Some(eulumdat::atla::colorimetry::analyze(&sd).cct_k).filter(|c| c.is_finite() && *c > 0.0)
}

/// Provide [`LuminaireSpectrum`] from the editor's document and hand its
/// observer data to the street app (localStorage).
pub fn provide_luminaire_spectrum(atla_doc: ReadSignal<LuminaireOpticalData>) {
    let spectrum = Memo::new(move |_| luminaire_spectrum(&atla_doc.get()));
    provide_context(LuminaireSpectrum(Signal::derive(move || spectrum.get())));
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

/// The method's citation as a visible line with the DOI link (source
/// card, interior and street panels: the comparison always names the
/// paper it follows).
#[component]
pub fn ObserverCitation() -> impl IntoView {
    let locale = use_locale();
    view! {
        <p class="observer-citation" style="margin: 0 0 8px; font-size: 0.8rem; color: var(--text-muted, #8b949e);">
            <a href=DOI_URL target="_blank" rel="noopener" style="color: var(--primary-color, #2563eb);">
                {move || locale.get().ui.observer.method.clone()}
            </a>
        </p>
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

fn fmt(v: f64, d: usize) -> String {
    format!("{v:.d$}")
}

/// Source level (Spectrum Lab, spectral tab): LER and LER10, δΦv and R of
/// `spd`, whatever observer is chosen.
#[component]
pub fn ObserverSourceCard(spd: Signal<Option<Spd>>) -> impl IntoView {
    let locale = use_locale();
    let data = Memo::new(move |_| {
        let s = spd.get()?;
        observer::compare(&s, NetReference::None, None)
    });
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    view! {
        {move || data.get().map(|c| {
            let t = locale.get().ui.observer;
            let tile = |label: String, value: String| view! {
                <div style="padding: 8px 10px; border: 1px solid var(--border, #30363d); border-radius: 6px; min-width: 130px;">
                    <div style=muted>{label}</div>
                    <div style="font-size: 1.15rem; font-weight: 600;">{value}</div>
                </div>
            };
            view! {
                <div class="observer-card" data-delta=format!("{:.4}", c.gross) data-ler=format!("{:.3}", c.ler) data-ler10=format!("{:.3}", c.ler10)
                    style="padding: 12px 14px; border: 1px solid var(--border, #30363d); border-radius: 8px; margin: 0 0 16px;">
                    <div style="font-weight: 600; margin-bottom: 4px;">{t.card_title.clone()}</div>
                    <ObserverCitation/>
                    <div style="display: flex; gap: 10px; flex-wrap: wrap;">
                        {tile(t.ler2.clone(), format!("{} lm/W", fmt(c.ler, 1)))}
                        {tile(t.ler10.clone(), format!("{} lm/W", fmt(c.ler10, 1)))}
                        {tile(t.delta.clone(), format!("{} %", fmt(c.gross, 2)))}
                        {tile(t.ratio.clone(), fmt(c.ratio, 4))}
                    </div>
                    <p style=format!("{muted} margin: 8px 0 0;")>
                        {t.explain.replace("{d}", &fmt(c.gross, 2))}
                    </p>
                    <p style=format!("{muted} margin: 4px 0 0;")>{t.calc_note.clone()}</p>
                </div>
            }
        })}
    }
}

/// One scenario row of the installation comparison.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenarioRow {
    pub label: String,
    pub delta_phi: f64,
    pub equivalent: f64,
    pub layout: Option<eulumdat::zonal::LayoutCheck>,
    pub dimming: f64,
    pub delta_aecld: f64,
}

/// The interior designer's observer comparison (inputs from the design).
#[derive(Clone, Debug, PartialEq)]
pub struct InteriorComparison {
    pub n: usize,
    pub power_w: f64,
    pub hours: f64,
    pub area_m2: f64,
    pub aecld: f64,
    pub target_lux: f64,
    pub achieved_lux: f64,
    pub ratio: f64,
    pub synthesized_cct: Option<f64>,
    /// U₀ asked for, the design's own U₀ on the same grid, and the value
    /// the whole-luminaire layouts were held to (the lower of the two: a
    /// design below the requirement cannot be beaten on it).
    pub u0_required: f64,
    pub u0_design: Option<f64>,
    pub u0_used: f64,
    pub rows: Vec<ScenarioRow>,
}

/// Point grid of the interior designer's U₀ (`compute_ppb_overlay`).
pub const PPB_GRID: usize = 30;

/// Compute the comparison for a design: gross and (with a reference) net
/// scenarios, each with the flux-equivalent count, the smallest whole
/// layout that still reaches the converted target and `u0_min`, the
/// dimming fraction and ΔAECLD.
#[allow(clippy::too_many_arguments)]
pub fn interior_comparison(
    ldt: &eulumdat::Eulumdat,
    room: &eulumdat::zonal::Room,
    design: &eulumdat::zonal::ZonalResult,
    spd: &Spd,
    synthesized_cct: Option<f64>,
    hours: f64,
    reference: NetReference,
    u0_min: f64,
    t: &eulumdat_i18n::UiObserver,
) -> Option<InteriorComparison> {
    let cmp = observer::compare(spd, reference, synthesized_cct.or_else(|| cct_of(spd)))?;
    let n = design.layout.count;
    let area = room.area();
    let aecld = observer::aecld(n as f64, design.luminaire_watts, hours, area);
    let target = design.target_illuminance;
    let u0_design = (n > 0).then(|| {
        eulumdat::zonal::compute_ppb_overlay(
            ldt,
            &design.layout,
            room,
            PPB_GRID,
            design.llf_total,
            design.cu,
            design.achieved_illuminance,
        )
        .uniformity_min_avg
    });
    let u0_used = match u0_design {
        Some(u) if u < u0_min => u,
        _ => u0_min,
    };
    let mut scenarios = vec![(t.gross.clone(), cmp.gross)];
    if let (Some(net), Some(r)) = (cmp.net, cmp.reference) {
        let name = if r.id == "A" {
            t.ref_a.clone()
        } else {
            format!("{} ({})", t.ref_fl, r.id)
        };
        scenarios.push((t.net.replace("{ref}", &name), net));
    }
    let rows = scenarios
        .into_iter()
        .map(|(label, d)| ScenarioRow {
            label,
            delta_phi: d,
            equivalent: observer::flux_equivalent_count(n as f64, d),
            // V(λ)-equivalent of the target under the scenario
            layout: eulumdat::zonal::smallest_layout(
                ldt,
                room,
                design,
                target * observer::dimming_fraction(d),
                Some(u0_used),
                PPB_GRID,
            ),
            dimming: observer::dimming_fraction(d),
            delta_aecld: observer::delta_consumption(aecld, d),
        })
        .collect();
    Some(InteriorComparison {
        n,
        power_w: design.luminaire_watts,
        hours,
        area_m2: area,
        aecld,
        target_lux: target,
        achieved_lux: design.achieved_illuminance,
        ratio: cmp.ratio,
        synthesized_cct,
        u0_required: u0_min,
        u0_design,
        u0_used,
        rows,
    })
}

/// The note when the layouts were held to the design's own U₀.
fn u0_note(c: &InteriorComparison, t: &eulumdat_i18n::UiObserver) -> Option<String> {
    let u = c.u0_design?;
    (u < c.u0_required).then(|| {
        t.u0_held
            .replace("{u}", &fmt(u, 2))
            .replace("{req}", &fmt(c.u0_required, 2))
    })
}

/// The comparison as a table (interior designer).
pub fn interior_table(c: &InteriorComparison, t: &eulumdat_i18n::UiObserver) -> impl IntoView {
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    let rows = c.rows.clone();
    let aecld = c.aecld;
    view! {
        <p style="margin: 6px 0;">
            {t.baseline
                .replace("{n}", &c.n.to_string())
                .replace("{p}", &fmt(c.power_w, 1))
                .replace("{a}", &fmt(c.aecld, 2))}
        </p>
        <p style=format!("{muted} margin: 0 0 6px;")>
            {t.em10.replace("{e}", &fmt(c.achieved_lux * c.ratio, 0))}
            {format!(" · R = {}", fmt(c.ratio, 4))}
        </p>
        <div style="overflow-x: auto;">
        <table class="observer-table" style="border-collapse: collapse; width: 100%; font-size: 0.85rem;">
            <thead>
                <tr style="text-align: left; border-bottom: 1px solid var(--border, #30363d);">
                    <th style="padding: 4px;">{t.col_scenario.clone()}</th>
                    <th style="padding: 4px;">{t.col_delta.clone()}</th>
                    <th style="padding: 4px;">{t.col_equiv.clone()}</th>
                    <th style="padding: 4px;">{t.col_layout.clone()}</th>
                    <th style="padding: 4px;">{t.col_dim.clone()}</th>
                    <th style="padding: 4px;">{t.col_aecld.clone()}</th>
                </tr>
            </thead>
            <tbody>
                {rows.into_iter().map(|r| {
                    let layout = match &r.layout {
                        Some(l) => t.layout_value
                            .replace("{n}", &l.layout.count.to_string())
                            .replace("{rows}", &l.layout.rows.to_string())
                            .replace("{cols}", &l.layout.cols.to_string())
                            .replace("{lux}", &fmt(l.achieved_illuminance, 0))
                            .replace("{u0}", &l.uniformity.map(|u| fmt(u, 2)).unwrap_or_default()),
                        None => t.layout_none.clone(),
                    };
                    let pct = if aecld > 0.0 { r.delta_aecld / aecld * 100.0 } else { 0.0 };
                    view! {
                        <tr class="observer-row" data-delta=format!("{:.4}", r.delta_phi)
                            data-daecld=format!("{:.4}", r.delta_aecld)
                            style="border-bottom: 1px solid var(--border, #30363d);">
                            <td style="padding: 4px;">{r.label.clone()}</td>
                            <td style="padding: 4px;">{format!("{} %", fmt(r.delta_phi, 2))}</td>
                            <td style="padding: 4px;">{fmt(r.equivalent, 1)}<div style=muted>{t.equiv_note.clone()}</div></td>
                            <td style="padding: 4px;">{layout}</td>
                            <td style="padding: 4px;">{fmt(r.dimming, 3)}</td>
                            <td style="padding: 4px;">{t.aecld_value.replace("{v}", &fmt(r.delta_aecld, 2)).replace("{pct}", &fmt(pct, 2))}</td>
                        </tr>
                    }
                }).collect_view()}
            </tbody>
        </table>
        </div>
        {u0_note(c, t).map(|n| view! { <p class="observer-u0-note" style=format!("{muted} margin: 6px 0 0;")>{n}</p> })}
        <p style=format!("{muted} margin: 6px 0 0;")>{t.dim_note.clone()}</p>
        <p style=format!("{muted} margin: 4px 0 0;")>{t.bounds.clone()}</p>
        <p style=format!("{muted} margin: 4px 0 0;")>{t.calc_note.clone()}</p>
        <p style=format!("{muted} margin: 4px 0 0;")>{t.compliance_note.clone()}</p>
    }
}

/// Typst section of the comparison for the interior PDF (citation as a
/// footnote).
pub fn interior_typst(c: &InteriorComparison, t: &eulumdat_i18n::UiObserver) -> String {
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('#', "\\#")
            .replace('*', "\\*")
            .replace('_', "\\_")
            .replace('@', "\\@")
            .replace('$', "\\$")
            .replace('<', "\\<")
    };
    let mut out = format!(
        "\n== {}#footnote[{} #link(\"{DOI_URL}\")]\n\n",
        esc(&t.panel_title),
        esc(&t.method)
    );
    out.push_str(&format!(
        "{}\n\n",
        esc(&t
            .baseline
            .replace("{n}", &c.n.to_string())
            .replace("{p}", &fmt(c.power_w, 1))
            .replace("{a}", &fmt(c.aecld, 2)))
    ));
    out.push_str(&format!(
        "#table(columns: 6, [*{}*], [*{}*], [*{}*], [*{}*], [*{}*], [*{}*],\n",
        esc(&t.col_scenario),
        esc(&t.col_delta),
        esc(&t.col_equiv),
        esc(&t.col_layout),
        esc(&t.col_dim),
        esc(&t.col_aecld)
    ));
    for r in &c.rows {
        let layout = match &r.layout {
            Some(l) => format!("{} ({} × {})", l.layout.count, l.layout.rows, l.layout.cols),
            None => t.layout_none.clone(),
        };
        let pct = if c.aecld > 0.0 {
            r.delta_aecld / c.aecld * 100.0
        } else {
            0.0
        };
        out.push_str(&format!(
            "  [{}], [{} %], [{}], [{}], [{}], [{}],\n",
            esc(&r.label),
            fmt(r.delta_phi, 2),
            fmt(r.equivalent, 1),
            esc(&layout),
            fmt(r.dimming, 3),
            esc(&t
                .aecld_value
                .replace("{v}", &fmt(r.delta_aecld, 2))
                .replace("{pct}", &fmt(pct, 2)))
        ));
    }
    out.push_str(")\n\n");
    if let Some(n) = u0_note(c, t) {
        out.push_str(&format!("#text(size: 8pt)[{}]\n\n", esc(&n)));
    }
    for note in [
        &t.equiv_note,
        &t.dim_note,
        &t.bounds,
        &t.calc_note,
        &t.compliance_note,
    ] {
        out.push_str(&format!("#text(size: 8pt)[{}]\n\n", esc(note)));
    }
    out
}

/// The interior designer's "Observer comparison" panel.
#[component]
pub fn InteriorObserverPanel(
    cmp: Memo<Option<InteriorComparison>>,
    hours: RwSignal<f64>,
    reference: RwSignal<NetReference>,
    u0: RwSignal<f64>,
    include: RwSignal<bool>,
    /// Open (link key `obs=1`).
    open: RwSignal<bool>,
) -> impl IntoView {
    let locale = use_locale();
    let observer = use_observer();
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    // a link that opens the panel also brings it into view
    if open.get_untracked() {
        set_timeout(
            || {
                if let Some(e) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.query_selector(".observer-panel").ok().flatten())
                {
                    e.scroll_into_view();
                }
            },
            std::time::Duration::from_millis(2500),
        );
    }
    view! {
        <details class="observer-panel" style="margin-top: 12px; border: 1px solid var(--border, #30363d); border-radius: 8px; padding: 8px 12px;"
            prop:open=move || open.get()
            on:toggle=move |ev| {
                let now = ev
                    .target()
                    .and_then(|t| js_sys::Reflect::get(&t, &"open".into()).ok())
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if now != open.get_untracked() {
                    open.set(now);
                }
            }>
            <summary style="cursor: pointer; font-weight: 600;">
                {move || locale.get().ui.observer.panel_title.clone()}
            </summary>
            <div style="margin: 6px 0 0;">
                <ObserverCitation/>
            </div>
            // under the 10° setting the illuminance is shown for it too;
            // the compliance marks above stay on the 2° observer
            {move || (observer.get() != Observer::V2).then(|| cmp.get().map(|c| {
                let t = locale.get().ui.observer;
                view! {
                    <p class="observer-em10" style="margin: 4px 0;">
                        {t.em10.replace("{e}", &fmt(c.achieved_lux * c.ratio, 0))}
                        <span style=muted>{format!(" · {}", t.compliance_note)}</span>
                    </p>
                }
            }))}
            <div style="display: flex; gap: 14px; flex-wrap: wrap; align-items: center; font-size: 0.85rem; margin: 6px 0;">
                <label style="display: flex; gap: 6px; align-items: center;">
                    <span>{move || locale.get().ui.observer.hours.clone()}</span>
                    <input type="number" class="observer-hours" min="1" max="8760" step="50" style="width: 6em;"
                        prop:value=move || format!("{:.0}", hours.get())
                        on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() { hours.set(v.clamp(1.0, 8760.0)) } } />
                </label>
                <label style="display: flex; gap: 6px; align-items: center;">
                    <span>{move || locale.get().ui.observer.reference.clone()}</span>
                    <select class="observer-reference" on:change=move |ev| {
                        if let Some(r) = NetReference::from_id(&event_target_value(&ev)) { reference.set(r) }
                    }>
                        {move || {
                            let t = locale.get().ui.observer;
                            let cur = reference.get();
                            [(NetReference::IlluminantA, t.ref_a.clone()), (NetReference::Fluorescent, t.ref_fl.clone()), (NetReference::None, t.ref_none.clone())]
                                .into_iter()
                                .map(|(r, label)| view! { <option value=r.id() selected=r == cur>{label}</option> })
                                .collect_view()
                        }}
                    </select>
                </label>
                <label style="display: flex; gap: 6px; align-items: center;">
                    <span>{move || locale.get().ui.observer.u0_req.clone()}</span>
                    <input type="number" class="observer-u0" min="0" max="1" step="0.05" style="width: 4.5em;"
                        prop:value=move || format!("{:.2}", u0.get())
                        on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() { u0.set(v.clamp(0.0, 1.0)) } } />
                </label>
                <label style="display: flex; gap: 6px; align-items: center;">
                    <input type="checkbox" class="observer-report" prop:checked=move || include.get()
                        on:change=move |ev| include.set(event_target_checked(&ev)) />
                    <span>{move || locale.get().ui.observer.report_include.clone()}</span>
                </label>
            </div>
            {move || {
                let t = locale.get().ui.observer;
                match cmp.get() {
                    None => view! { <p style=muted>{t.no_spectrum.clone()}</p> }.into_any(),
                    Some(c) => view! {
                        {c.synthesized_cct.map(|k| view! {
                            <p style=format!("{muted} margin: 0 0 4px;")>{t.synthesized.replace("{cct}", &fmt(k, 0))}</p>
                        })}
                        {interior_table(&c, &t)}
                    }.into_any(),
                }
            }}
        </details>
    }
}
