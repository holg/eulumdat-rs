//! Observer comparison for road lighting: the method of Fryc et al. (2026),
//! Scientific Reports, doi:10.1038/s41598-026-79196-5, written for
//! interiors, applied to road lighting by Candelabra (gross and net
//! scenarios for the current design, energy per km of road per year).
//!
//! The editor computes the luminaire's R = LER10/LER, δΦv and CCT (from its
//! attached spectrum, else one synthesized from its colour temperature) and
//! leaves them in localStorage `eulumdat_observer_luminaire`; the chosen
//! observer is `eulumdat_observer`. Compliance stays on the 2° observer.

use crate::app::AuthoritativeStandard;
use eulumdat::area::AreaResult;
use eulumdat::standards::en13201::En13201Class;
use eulumdat::street::StreetLayout;
use eulumdat::Eulumdat;
use eulumdat_i18n::Locale;
use eulumdat_spectrum::observer::{self, NetReference};
use leptos::prelude::*;

const LUMINAIRE_KEY: &str = "eulumdat_observer_luminaire";
const OBSERVER_KEY: &str = "eulumdat_observer";
const DOI_URL: &str = "https://doi.org/10.1038/s41598-026-79196-5";
/// Operating time when the design has none (h/yr).
pub const DEFAULT_HOURS: f64 = 4000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct LuminaireObserver {
    ratio: f64,
    cct: Option<f64>,
    synthesized: bool,
}

fn read() -> (Option<LuminaireObserver>, bool) {
    let st = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
    let Some(st) = st else {
        return (None, false);
    };
    let ten = st
        .get_item(OBSERVER_KEY)
        .ok()
        .flatten()
        .is_some_and(|v| v == "v10");
    let lum = st
        .get_item(LUMINAIRE_KEY)
        .ok()
        .flatten()
        .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
        .and_then(|v| {
            Some(LuminaireObserver {
                ratio: v["ratio"].as_f64()?,
                cct: v["cct"].as_f64(),
                synthesized: v["synthesized"].as_bool().unwrap_or(false),
            })
        });
    (lum, ten)
}

fn fmt(v: f64, d: usize) -> String {
    format!("{v:.d$}")
}

#[component]
pub fn StreetObserverPanel(
    ldc: ReadSignal<Option<Eulumdat>>,
    layout: ReadSignal<StreetLayout>,
    area_result: Memo<Option<AreaResult>>,
    standard: ReadSignal<AuthoritativeStandard>,
    en_class: Memo<En13201Class>,
    locale: Memo<Locale>,
) -> impl IntoView {
    let state = RwSignal::new(read());
    // the editor writes the keys; poll like the language bridge
    let handle = set_interval_with_handle(
        move || {
            let now = read();
            if state.get_untracked() != now {
                state.set(now);
            }
        },
        std::time::Duration::from_secs(2),
    );
    on_cleanup(move || {
        if let Ok(h) = handle {
            h.clear();
        }
    });
    // open from a link (`obs=1`), and brought into view then
    let open = RwSignal::new(crate::link::get("obs").is_some_and(|v| v == "1"));
    if open.get_untracked() {
        set_timeout(
            || {
                if let Some(e) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.query_selector(".street-observer-panel").ok().flatten())
                {
                    e.scroll_into_view();
                }
            },
            std::time::Duration::from_millis(1500),
        );
    }
    let hours = RwSignal::new(DEFAULT_HOURS);
    let reference = RwSignal::new(NetReference::IlluminantA);
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";

    view! {
        <details class="street-observer-panel" style="margin-top: 16px; border: 1px solid var(--border, #30363d); border-radius: 8px; padding: 8px 12px;"
            prop:open=move || open.get()
            on:toggle=move |ev| {
                let now = ev
                    .target()
                    .and_then(|t| js_sys::Reflect::get(&t, &"open".into()).ok())
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if now != open.get_untracked() {
                    open.set(now);
                    crate::link::set("obs", now.then_some("1"));
                }
            }>
            <summary style="cursor: pointer; font-weight: 600;">
                {move || locale.get().ui.observer.panel_title.clone()}
            </summary>
            <p style=format!("{muted} margin: 6px 0;")>
                {move || locale.get().ui.observer.street_label.clone()}
                " "
                <a href=DOI_URL target="_blank" rel="noopener" style="color: var(--primary-color, #2563eb);">{move || locale.get().ui.observer.method.clone()}</a>
            </p>
            <div style="display: flex; gap: 14px; flex-wrap: wrap; align-items: center; font-size: 0.85rem; margin: 6px 0;">
                <label style="display: flex; gap: 6px; align-items: center;">
                    <span>{move || locale.get().ui.observer.hours.clone()}</span>
                    <input type="number" class="street-observer-hours" min="1" max="8760" step="100" style="width: 6em;"
                        prop:value=move || format!("{:.0}", hours.get())
                        on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() { hours.set(v.clamp(1.0, 8760.0)) } } />
                </label>
                <label style="display: flex; gap: 6px; align-items: center;">
                    <span>{move || locale.get().ui.observer.reference.clone()}</span>
                    <select on:change=move |ev| {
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
            </div>
            {move || {
                let t = locale.get().ui.observer;
                let (lum, ten) = state.get();
                let (Some(l), Some(ldt)) = (lum, ldc.get()) else {
                    return view! { <p style=muted>{t.no_spectrum.clone()}</p> }.into_any();
                };
                let lay = layout.get();
                let per_km = if lay.length_m > 0.0 {
                    lay.placements().len() as f64 * 1000.0 / lay.length_m
                } else {
                    0.0
                };
                let watts = {
                    let w = ldt.wattage();
                    if w > 0.0 { w } else { ldt.luminous_flux() / 100.0 }
                };
                let energy = per_km * watts * hours.get() / 1000.0;
                let gross = observer::delta_phi_from_ratio(l.ratio);
                let mut rows = vec![(t.gross.clone(), gross)];
                if let Some(r) = reference.get().source(l.cct) {
                    let name = if r.id == "A" { t.ref_a.clone() } else { format!("{} ({})", t.ref_fl, r.id) };
                    rows.push((t.net.replace("{ref}", &name), observer::delta_phi_net(r.ratio, l.ratio)));
                }
                let class_line = area_result.get().map(|a| {
                    let class = if standard.get() == AuthoritativeStandard::En13201 {
                        en_class.get().to_string()
                    } else {
                        "–".to_string()
                    };
                    t.class_values
                        .replace("{class}", &class)
                        .replace("{e}", &fmt(a.avg_lux, 1))
                        .replace("{emin}", &fmt(a.min_lux, 1))
                        .replace("{e10}", &fmt(a.avg_lux * l.ratio, 1))
                        .replace("{emin10}", &fmt(a.min_lux * l.ratio, 1))
                });
                view! {
                    {l.synthesized.then(|| view! {
                        <p style=format!("{muted} margin: 0 0 4px;")>{t.synthesized.replace("{cct}", &l.cct.map(|c| fmt(c, 0)).unwrap_or_default())}</p>
                    })}
                    {class_line.map(|c| view! { <p class="street-observer-class" style="margin: 4px 0;">{c}</p> })}
                    {ten.then(|| view! { <p style=muted>{t.compliance_note.clone()}</p> })}
                    <p style="margin: 4px 0;">
                        {t.per_km.replace("{n}", &fmt(per_km, 1)).replace("{p}", &fmt(watts, 1))}
                        " · "
                        {t.energy_base.replace("{v}", &fmt(energy, 0))}
                    </p>
                    <table class="street-observer-table" style="border-collapse: collapse; width: 100%; font-size: 0.85rem;">
                        <thead>
                            <tr style="text-align: left; border-bottom: 1px solid var(--border, #30363d);">
                                <th style="padding: 4px;">{t.col_scenario.clone()}</th>
                                <th style="padding: 4px;">{t.col_delta.clone()}</th>
                                <th style="padding: 4px;">{t.col_equiv.clone()}</th>
                                <th style="padding: 4px;">{t.col_dim.clone()}</th>
                                <th style="padding: 4px;">{t.col_energy.clone()}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {rows.into_iter().map(|(label, d)| {
                                let de = observer::delta_consumption(energy, d);
                                view! {
                                    <tr class="street-observer-row" data-delta=format!("{d:.4}") style="border-bottom: 1px solid var(--border, #30363d);">
                                        <td style="padding: 4px;">{label}</td>
                                        <td style="padding: 4px;">{format!("{} %", fmt(d, 2))}</td>
                                        <td style="padding: 4px;">{format!("{} / km", fmt(observer::flux_equivalent_count(per_km, d), 1))}<div style=muted>{t.equiv_note.clone()}</div></td>
                                        <td style="padding: 4px;">{fmt(observer::dimming_fraction(d), 3)}</td>
                                        <td style="padding: 4px;">{t.energy_value.replace("{v}", &fmt(de, 0)).replace("{pct}", &fmt(d, 2))}</td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                    <p style=format!("{muted} margin: 6px 0 0;")>{t.street_note.clone()}</p>
                    <p style=format!("{muted} margin: 4px 0 0;")>{t.dim_note.clone()}</p>
                    <p style=format!("{muted} margin: 4px 0 0;")>{t.bounds.clone()}</p>
                    <p style=format!("{muted} margin: 4px 0 0;")>{t.calc_note.clone()}</p>
                    <p style=format!("{muted} margin: 4px 0 0;")>{t.compliance_note.clone()}</p>
                }.into_any()
            }}
        </details>
    }
}
