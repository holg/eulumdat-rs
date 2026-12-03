//! Light distribution from a datasheet graphic: an intensity table
//! (`eulumdat_digitize::ldc::LdcTable`) becomes an LDT, marked as digitized
//! (typical values from a picture, not a measurement), with a polar preview.
//!
//! The chart dialog (`spd_digitize.rs`) finds the frame and the curves and
//! samples them; [`LdcSlots`] lets the user say which curve is which plane
//! pair, [`LdcPanel`] turns them into the LDT (unit, flux, power) and offers
//! save in the project / open in the editor / download.

use super::spd_digitize::ChartTarget;
use crate::i18n::use_locale;
use eulumdat_digitize::chart::{Candidate, CurveSource};
use eulumdat_digitize::ldc::{LdcFrame, Unit};
use leptos::prelude::*;

use eulumdat_app::ldc_chart::LdtMeta;
pub use eulumdat_app::ldc_chart::{
    auto_unit, build, file_stem, unit_key, unit_of, LdcBuilt, LdcCurves, UnitHint,
};

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// "✓ Polar diagram: rings 0–100 (5 numbers)" / "✓ Angles from the
/// numbers …" / the warning when the box holds neither.
#[component]
pub fn LdcFrameLine(
    frame: Signal<Option<LdcFrame>>,
    /// A box was drawn (nothing to say before).
    show: Signal<bool>,
) -> impl IntoView {
    let locale = use_locale();
    move || {
        if !show.get() {
            return ().into_any();
        }
        let t = locale.get().ui.digitize.clone();
        match frame.get() {
            Some(LdcFrame::Polar(p)) => {
                let (lo, hi) = (
                    p.labels.first().map(|l| l.1).unwrap_or(0.0),
                    p.labels.last().map(|l| l.1).unwrap_or(0.0),
                );
                let line = t
                    .polar_found
                    .replace("{lo}", &format!("{lo}"))
                    .replace("{hi}", &format!("{hi}"))
                    .replace("{n}", &p.labels.len().to_string());
                view! { <p class="chart-import-ldc-frame" data-frame="polar" style="margin: 0; color: #16a34a; font-size: 0.85rem;">{format!("✓ {line}")}</p> }.into_any()
            }
            Some(LdcFrame::Cartesian(c)) => {
                let (lo, hi) = (
                    c.x_labels.first().map(|l| l.1).unwrap_or(0.0),
                    c.x_labels.last().map(|l| l.1).unwrap_or(0.0),
                );
                let mut line = t
                    .angles_found
                    .replace("{from}", &format!("{lo:.0}"))
                    .replace("{to}", &format!("{hi:.0}"))
                    .replace("{n}", &c.x_labels.len().to_string());
                if let (Some(a), Some(b)) = (c.y_labels.first(), c.y_labels.last()) {
                    line.push_str(&format!(
                        ", {}",
                        t.axes_y
                            .replace("{lo}", &format!("{}", a.1))
                            .replace("{hi}", &format!("{}", b.1))
                    ));
                }
                view! { <p class="chart-import-ldc-frame" data-frame="cartesian" style="margin: 0; color: #16a34a; font-size: 0.85rem;">{format!("✓ {line}")}</p> }.into_any()
            }
            None => view! { <p class="chart-import-ldc-frame" data-frame="none" style="margin: 0; color: var(--warning, #d29922); font-size: 0.85rem;">{t.ldc_missing.clone()}</p> }.into_any(),
        }
    }
}

/// Two rows of curve swatches: which curve is C0–C180 and which (optional)
/// C90–C270. A click on the page fills the row marked active.
#[component]
pub fn LdcSlots(
    candidates: Signal<Vec<Candidate>>,
    first: RwSignal<Option<usize>>,
    second: RwSignal<Option<usize>>,
    /// 0: a click on the page picks C0–C180, 1: C90–C270.
    active: RwSignal<u8>,
    /// A frame was found in the box.
    show: Signal<bool>,
) -> impl IntoView {
    let locale = use_locale();
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    move || {
        if !show.get() {
            return ().into_any();
        }
        let t = locale.get().ui.digitize.clone();
        let c = candidates.get();
        if c.is_empty() {
            return view! { <p class="chart-import-none" style=muted>{t.no_curves.clone()}</p> }
                .into_any();
        }
        let row = move |slot: u8, label: String, cands: Vec<Candidate>| {
            let target = if slot == 0 { first } else { second };
            view! {
                <div class="chart-import-ldc-slot" data-slot=slot.to_string()
                    style=move || format!("padding: 4px 6px; border-radius: 6px; border: 1px solid {};",
                        if active.get() == slot { "var(--accent, #2563eb)" } else { "transparent" })
                    on:click=move |_| active.set(slot)>
                    <div style="font-weight: 600; font-size: 0.85rem; margin-bottom: 3px;">{label}</div>
                    <div style="display: flex; gap: 6px; flex-wrap: wrap; align-items: center;">
                        {(slot == 1).then(|| {
                            let none = t.plane_none.clone();
                            view! {
                                <button class="btn btn-secondary chart-import-ldc-none" style=move || format!("padding: 0 8px; font-size: 0.78rem; {}",
                                    if second.get().is_none() { "outline: 2px solid var(--text, #e6edf3);" } else { "" })
                                    on:click=move |ev| { ev.stop_propagation(); second.set(None); }>{none}</button>
                            }
                        })}
                        {cands.iter().enumerate().map(|(i, k)| {
                            let col = hex(k.colour);
                            let kind = match k.source { CurveSource::Vector(_) => "vector", _ => "raster" };
                            let title = format!("{col} · {kind}");
                            let data_colour = col.clone();
                            view! {
                                <button class="chart-import-ldc-swatch" data-kind=kind data-colour=data_colour title=title
                                    style=move || format!("width: 30px; height: 22px; border-radius: 4px; cursor: pointer; background: {col}; border: {};",
                                        if target.get() == Some(i) { "3px solid var(--text, #e6edf3)" } else { "1px solid var(--border, #30363d)" })
                                    on:click=move |ev| {
                                        ev.stop_propagation();
                                        target.set(Some(i));
                                        // after the first plane pair, a click picks the second
                                        if slot == 0 { active.set(1); }
                                    }></button>
                            }
                        }).collect_view()}
                    </div>
                </div>
            }
        };
        view! {
            <div class="chart-import-ldc-slots" style="display: flex; flex-direction: column; gap: 4px;">
                {row(0, t.plane_c0.clone(), c.clone())}
                {row(1, t.plane_c90.clone(), c)}
                <p style=format!("{muted} margin: 2px 0 0;")>{t.pick_hint.clone()}</p>
            </div>
        }
        .into_any()
    }
}

/// Unit, flux and power, the resulting LDT (preview, numbers), name /
/// manufacturer / source and the actions.
#[component]
pub fn LdcPanel(
    curves: Signal<Option<Result<LdcCurves, String>>>,
    hint: Signal<UnitHint>,
    name: RwSignal<String>,
    manufacturer: RwSignal<String>,
    source: RwSignal<String>,
    /// Opened from the project editor: save there.
    target: Signal<Option<ChartTarget>>,
    /// Close the dialog.
    on_done: Callback<()>,
    /// Luminous flux and power as typed (the datasheet's "Data" fills them).
    lamp_lm: RwSignal<String>,
    watts: RwSignal<String>,
    /// CCT, CRI, dimensions, article number from the datasheet.
    extras: Signal<super::datasheet_view::LdtExtras>,
) -> impl IntoView {
    let locale = use_locale();
    let t = move || locale.get().ui.digitize.clone();
    let unit = RwSignal::new(String::from("auto"));
    // the app's "open these files" hook, taken while the panel is built
    let open_files = use_context::<super::app::OpenFiles>();
    let num = |s: RwSignal<String>| -> f64 {
        s.get()
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(0.0)
    };
    let built = Memo::new(move |_| -> Option<Result<LdcBuilt, String>> {
        let c = match curves.get()? {
            Ok(c) => c,
            Err(e) => return Some(Err(e)),
        };
        let lm = num(lamp_lm);
        let h = hint.get();
        let chosen = unit_of(&unit.get()).filter(|_| h.has_scale);
        let u = chosen.unwrap_or_else(|| auto_unit(&h, lm));
        // candela needs the flux to divide by
        let u = if u == Unit::Candela && lm <= 0.0 {
            Unit::Relative
        } else {
            u
        };
        let today = js_sys::Date::new_0()
            .to_iso_string()
            .as_string()
            .and_then(|s| s.get(..10).map(str::to_string))
            .unwrap_or_default();
        let (n, m, s) = (name.get(), manufacturer.get(), source.get());
        Some(Ok(build(
            &c,
            u,
            &LdtMeta {
                name: if n.trim().is_empty() { "luminaire" } else { &n },
                manufacturer: &m,
                source: &s,
                // the table is per 1000 lm; without a flux the LDT says 1000 lm
                lamp_lm: if lm > 0.0 { lm } else { 1000.0 },
                watts: num(watts),
                today: &today,
                extras: extras.get(),
            },
        )))
    });
    let file_name = move || format!("{}.ldt", file_stem(&name.get_untracked()));
    let do_save = move |_| {
        let (Some(Ok(b)), Some(tg), Some(ctx)) = (
            built.get_untracked(),
            target.get_untracked(),
            super::projects_ui::ctx(),
        ) else {
            return;
        };
        let item = crate::projects::ProjectItem::new(
            &file_name(),
            b.text,
            crate::projects::ItemKind::Luminaire,
            crate::library::LibrarySource::LocalFile,
            js_sys::Date::now(),
        );
        ctx.add_to(&tg.project, item);
        on_done.run(());
    };
    let do_open = move |_| {
        let Some(Ok(b)) = built.get_untracked() else {
            return;
        };
        if let Some(of) = open_files {
            let parts = js_sys::Array::of1(&wasm_bindgen::JsValue::from_str(&b.text));
            if let Ok(file) = web_sys::File::new_with_str_sequence(&parts, &file_name()) {
                on_done.run(());
                of.open(vec![file]);
            }
        }
    };
    let do_download = move |_| {
        if let Some(Ok(b)) = built.get_untracked() {
            super::file_handler::download_file(&file_name(), &b.text, "text/plain");
        }
    };
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    view! {
        <div class="chart-import-ldc-panel" style="display: flex; flex-direction: column; gap: 8px;">
            <div style="display: flex; gap: 8px; flex-wrap: wrap; font-size: 0.82rem; align-items: end;">
                <label class="form-group">{move || t().unit.clone()}
                    <select class="chart-import-ldc-unit" prop:disabled=move || !hint.get().has_scale
                        on:change=move |ev| unit.set(event_target_value(&ev))>
                        {move || {
                            let tx = t();
                            let auto = auto_unit(&hint.get(), num(lamp_lm));
                            let auto_label = format!("{} ({})", tx.unit_auto, match auto {
                                Unit::Relative => tx.unit_relative.clone(),
                                Unit::CdPerKlm => tx.unit_cdklm.clone(),
                                Unit::Candela => tx.unit_cd.clone(),
                            });
                            [("auto", auto_label), ("relative", tx.unit_relative.clone()), ("cdklm", tx.unit_cdklm.clone()), ("cd", tx.unit_cd.clone())]
                                .into_iter()
                                .map(|(k, l)| view! { <option value=k selected=move || unit.get() == k>{l}</option> })
                                .collect_view()
                        }}
                    </select></label>
                <label class="form-group">{move || t().lamp_flux.clone()}
                    <input type="number" min="0" step="any" class="chart-import-ldc-flux" style="width: 7em;" placeholder="1000"
                        prop:value=move || lamp_lm.get() on:input=move |ev| lamp_lm.set(event_target_value(&ev)) /></label>
                <label class="form-group">{move || t().power.clone()}
                    <input type="number" min="0" step="any" class="chart-import-ldc-watts" style="width: 6em;"
                        prop:value=move || watts.get() on:input=move |ev| watts.set(event_target_value(&ev)) /></label>
            </div>
            {move || built.get().map(|b| match b {
                Ok(b) => {
                    let tx = t();
                    let two = curves.with(|c| matches!(c, Some(Ok(c)) if c.second.is_some()));
                    let summary = tx.ldc_summary
                        .replace("{peak}", &format!("{:.0}", b.peak))
                        .replace("{lor}", &format!("{:.1}", b.ldt.light_output_ratio))
                        .replace("{dff}", &format!("{:.1}", b.ldt.downward_flux_fraction));
                    view! {
                        <div class="chart-import-ldc-result" data-peak=format!("{:.1}", b.peak) data-unit=unit_key(b.unit)
                            data-symmetry=if two { "0" } else { "1" }
                            style="border-top: 1px solid var(--border, #30363d); padding-top: 8px;">
                            <div class="chart-import-ldc-preview" style="max-width: 260px; background: #fff; border-radius: 6px;" inner_html=b.svg.clone()></div>
                            <p class="chart-import-ldc-summary" style="margin: 4px 0; font-size: 0.85rem;">{summary}</p>
                            <p style=format!("{muted} margin: 0;")>{if two { tx.sym_two.clone() } else { tx.sym_rotational.clone() }}</p>
                            <div style="display: grid; grid-template-columns: auto 1fr; gap: 4px 8px; margin-top: 8px; font-size: 0.85rem; align-items: center;">
                                <span>{tx.name.clone()}</span>
                                <input type="text" class="chart-import-ldc-name" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                                <span>{tx.manufacturer.clone()}</span>
                                <input type="text" class="chart-import-ldc-manufacturer" prop:value=move || manufacturer.get() on:input=move |ev| manufacturer.set(event_target_value(&ev)) />
                                <span>{tx.source.clone()}</span>
                                <input type="text" class="chart-import-ldc-source" prop:value=move || source.get() on:input=move |ev| source.set(event_target_value(&ev)) />
                            </div>
                            <p style=format!("{muted} margin: 4px 0 0;")>{tx.ldc_note.clone()}</p>
                            <div class="modal-actions" style="flex-wrap: wrap; justify-content: flex-start; gap: 6px; margin-top: 8px;">
                                {move || match target.get() {
                                    Some(_) => view! {
                                        <button class="btn btn-primary chart-import-ldc-save" on:click=do_save>{t().save_luminaire.clone()}</button>
                                    }.into_any(),
                                    None => view! {
                                        <button class="btn btn-primary chart-import-ldc-open" on:click=do_open>{t().open_editor.clone()}</button>
                                    }.into_any(),
                                }}
                                <button class="btn btn-secondary chart-import-ldc-download" on:click=do_download>{tx.download_ldt.clone()}</button>
                            </div>
                        </div>
                    }.into_any()
                }
                Err(e) => view! { <p class="digitize-error">{e}</p> }.into_any(),
            })}
        </div>
    }
}
