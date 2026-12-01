//! The spectral side of the virtual goniometer: the colour of a ray file's
//! rays, a cover's transmittance curve, and the panel that shows what comes
//! out (emitted and traced spectrum, weighted dose for the whole luminaire
//! and per γ zone) and hands the traced luminaire with its spectrum to the
//! editor.
//!
//! The physics is `eulumdat_goniosim` (`RayColour`, `SpectralDetector`,
//! `Simulation`); weighting curves and their parser are
//! `eulumdat_spectrum::weighting`, the same as the Spectral tab's
//! Spectral weighting view, whose built-in and saved curves this panel offers.

use super::weighting_view::{fill, load_draft, load_saved, num, ratio_text};
use crate::i18n::use_locale;
use eulumdat::Eulumdat;
use eulumdat_goniosim::{
    luminous_efficacy_at, RayColour, SourceSpectrum, SpectralDetector, SPECTRAL_BANDS,
    SPECTRAL_START_NM, SPECTRAL_STEP_NM,
};
use eulumdat_spectrum::weighting::{weighted_dose, CurveError, WeightingCurve};
use eulumdat_spectrum::Spd;
use leptos::prelude::*;
use std::sync::Arc;

/// A cover's transmittance curve from text (see
/// `eulumdat_goniosim::transmittance_curve`).
pub(crate) fn parse_filter(text: &str) -> Result<Option<Spd>, Vec<CurveError>> {
    eulumdat_goniosim::transmittance_curve(text)
}

/// What a ray file says about colour, for the info line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ColourInfo {
    None,
    Single(f64),
    PerRay(f64, f64),
    Shared,
    Tables(usize),
}

fn spectrum_of(t: &eulumdat_tm25::SpectralTable) -> Option<SourceSpectrum> {
    let wl: Vec<f64> = t.wavelengths_nm.iter().map(|w| *w as f64).collect();
    let v: Vec<f64> = t.values.iter().map(|x| *x as f64).collect();
    (wl.len() >= 2 && wl.len() == v.len() && v.iter().any(|x| *x > 0.0))
        .then(|| SourceSpectrum::from_samples(&wl, &v))
}

/// The colour of a ray file's rays and each ray's **radiant** weight
/// (photons carry radiant energy; lumens are converted with the luminous
/// efficacy of the ray's wavelength or spectrum). Without colour the
/// weight is the file's own flux, as before.
pub(crate) fn ray_colour(
    header: &eulumdat_tm25::Header,
    rays: &[eulumdat_tm25::Ray],
) -> (RayColour, Vec<f64>, ColourInfo) {
    use eulumdat_tm25::{FluxKind, SpectralId};
    let kind = header.flux_kind();
    let own = |r: &eulumdat_tm25::Ray| r.flux(kind) as f64;
    // a ray's weight in watts, given the luminous efficacy of its light
    let radiant = |r: &eulumdat_tm25::Ray, efficacy: f64| -> f64 {
        match (r.radiant_flux_w, r.luminous_flux_lm) {
            (Some(w), _) if kind != FluxKind::Photometric => w as f64,
            (_, Some(lm)) if efficacy > 0.0 => lm as f64 / efficacy,
            (Some(w), _) => w as f64,
            _ => 0.0,
        }
    };
    let spectra: Vec<Option<SourceSpectrum>> = header.spectra.iter().map(spectrum_of).collect();
    match header.spectral_id {
        SpectralId::SingleWavelength => match header.single_wavelength_nm {
            Some(nm) if nm.is_finite() && nm > 0.0 => {
                let k = luminous_efficacy_at(nm as f64);
                (
                    RayColour::Single(nm as f64),
                    rays.iter().map(|r| radiant(r, k)).collect(),
                    ColourInfo::Single(nm as f64),
                )
            }
            _ => (
                RayColour::None,
                rays.iter().map(own).collect(),
                ColourInfo::None,
            ),
        },
        SpectralId::PerRayWavelength => {
            let wl: Vec<f32> = rays
                .iter()
                .map(|r| r.wavelength_nm.unwrap_or(f32::NAN))
                .collect();
            let finite = wl.iter().filter(|w| w.is_finite()).map(|w| *w as f64);
            let (lo, hi) = finite.fold((f64::MAX, f64::MIN), |(a, b), w| (a.min(w), b.max(w)));
            let weights = rays
                .iter()
                .zip(&wl)
                .map(|(r, w)| radiant(r, luminous_efficacy_at(*w as f64)))
                .collect();
            if lo > hi {
                return (
                    RayColour::None,
                    rays.iter().map(own).collect(),
                    ColourInfo::None,
                );
            }
            (RayColour::PerRay(wl), weights, ColourInfo::PerRay(lo, hi))
        }
        SpectralId::SharedTable => match spectra.first().cloned().flatten() {
            Some(s) => {
                let k = s.luminous_efficacy();
                (
                    RayColour::Shared(s),
                    rays.iter().map(|r| radiant(r, k)).collect(),
                    ColourInfo::Shared,
                )
            }
            None => (
                RayColour::None,
                rays.iter().map(own).collect(),
                ColourInfo::None,
            ),
        },
        SpectralId::PerRayTableIndex
            if !spectra.is_empty() && spectra.iter().all(Option::is_some) =>
        {
            let spectra: Vec<SourceSpectrum> = spectra.into_iter().flatten().collect();
            let efficacy: Vec<f64> = spectra
                .iter()
                .map(SourceSpectrum::luminous_efficacy)
                .collect();
            // the file counts from 1
            let index: Vec<u32> = rays
                .iter()
                .map(|r| r.spectrum_index.unwrap_or(1).saturating_sub(1))
                .collect();
            let weights = rays
                .iter()
                .zip(&index)
                .map(|(r, i)| radiant(r, efficacy.get(*i as usize).copied().unwrap_or(0.0)))
                .collect();
            let n = spectra.len();
            (
                RayColour::Tables { spectra, index },
                weights,
                ColourInfo::Tables(n),
            )
        }
        _ => (
            RayColour::None,
            rays.iter().map(own).collect(),
            ColourInfo::None,
        ),
    }
}

pub(crate) fn colour_text(l: &eulumdat_i18n::GoniosimSpectral, c: &ColourInfo) -> String {
    let what = match c {
        ColourInfo::None => l.colour_none.clone(),
        ColourInfo::Single(nm) => fill(&l.colour_single, &[("{nm}", num(*nm))]),
        ColourInfo::PerRay(a, b) => {
            fill(&l.colour_per_ray, &[("{from}", num(*a)), ("{to}", num(*b))])
        }
        ColourInfo::Shared => l.colour_shared.clone(),
        ColourInfo::Tables(n) => fill(&l.colour_tables, &[("{n}", n.to_string())]),
    };
    fill(&l.rays_colour, &[("{what}", what)])
}

/// Emitted and traced spectrum, each scaled to the emitted peak, 250–850 nm.
fn spectra_svg(emitted: &[f64], detected: &[f64], labels: (&str, &str)) -> String {
    let (w, h) = (460.0_f64, 170.0_f64);
    let (left, right, top, bottom) = (10.0, 10.0, 10.0, 24.0);
    let (pw, ph) = (w - left - right, h - top - bottom);
    let peak = emitted
        .iter()
        .chain(detected)
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1e-30);
    let x = |k: usize| left + k as f64 / (SPECTRAL_BANDS - 1) as f64 * pw;
    let y = |v: f64| top + ph * (1.0 - (v / peak).clamp(0.0, 1.0));
    let path = |v: &[f64]| {
        v.iter()
            .enumerate()
            .map(|(k, e)| {
                format!(
                    "{}{:.1},{:.1}",
                    if k == 0 { "M" } else { " L" },
                    x(k),
                    y(*e)
                )
            })
            .collect::<String>()
    };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="100%" style="max-width:{w}px;font-family:system-ui,sans-serif;font-size:10px">"##
    );
    for nm in (300..=800).step_by(100) {
        let k = ((nm as f64 - SPECTRAL_START_NM) / SPECTRAL_STEP_NM) as usize;
        svg.push_str(&format!(
            r##"<line x1="{0:.1}" y1="{1}" x2="{0:.1}" y2="{2:.1}" stroke="#30363d" stroke-width="0.6"/><text x="{0:.1}" y="{3:.1}" fill="#8b949e" text-anchor="middle">{nm}</text>"##,
            x(k),
            top,
            top + ph,
            h - 8.0
        ));
    }
    svg.push_str(&format!(
        r##"<path d="{}" fill="none" stroke="#8b949e" stroke-width="1.4" stroke-dasharray="4 3"/><path d="{}" fill="none" stroke="#f0b429" stroke-width="1.8"/>"##,
        path(emitted),
        path(detected)
    ));
    svg.push_str(&format!(
        r##"<line x1="{0}" y1="16" x2="{1}" y2="16" stroke="#8b949e" stroke-dasharray="4 3"/><text x="{2}" y="19" fill="#c9d1d9">{3}</text><line x1="{0}" y1="30" x2="{1}" y2="30" stroke="#f0b429" stroke-width="1.8"/><text x="{2}" y="33" fill="#c9d1d9">{4}</text>"##,
        w - 150.0,
        w - 132.0,
        w - 126.0,
        labels.0,
        labels.1
    ));
    svg.push_str("</svg>");
    svg
}

/// The traced luminaire as an ATLA document carrying the traced spectrum.
fn atla_with_spectrum(ldt: &Eulumdat, spd: &Spd) -> Option<String> {
    let mut doc = eulumdat::atla::LuminaireOpticalData::from_eulumdat(ldt);
    let peak = spd.values().iter().copied().fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return None;
    }
    // trim the empty bands at both ends
    let (wl, v) = (spd.wavelengths(), spd.values());
    let first = v.iter().position(|x| *x > 0.0)?;
    let last = v.iter().rposition(|x| *x > 0.0)?;
    let s = eulumdat::atla::SpectralDistribution {
        wavelengths: wl[first..=last].to_vec(),
        values: v[first..=last].iter().map(|x| x / peak).collect(),
        units: eulumdat::atla::SpectralUnits::Relative,
        start_wavelength: Some(wl[first]),
        wavelength_interval: Some(SPECTRAL_STEP_NM),
    };
    eulumdat::atla::spd_loader::attach_spd(&mut doc, &s, None);
    eulumdat::atla::xml::write(&doc).ok()
}

/// The weighting curves on offer: saved ones and the editor's draft.
fn curves() -> Vec<(String, WeightingCurve)> {
    let mut out: Vec<(String, WeightingCurve)> = eulumdat_spectrum::weighting::builtin_curves()
        .into_iter()
        .map(|c| (format!("builtin:{}", c.meta("id").unwrap_or_default()), c))
        .collect();
    out.extend(load_saved().into_iter().filter_map(|c| {
        WeightingCurve::from_text(&c.name, &c.text)
            .ok()
            .map(|w| (format!("saved:{}", c.name), w))
    }));
    if let Some(w) = load_draft().and_then(|t| WeightingCurve::from_text("draft", &t).ok()) {
        out.push(("draft".into(), w));
    }
    out
}

#[component]
pub fn GonioSpectralPanel(
    spectral: RwSignal<Option<Arc<SpectralDetector>>>,
    sim_ldt: ReadSignal<Option<Eulumdat>>,
    source_name: ReadSignal<String>,
) -> impl IntoView {
    let locale = use_locale();
    let l = move || locale.get().goniosim.spectral.clone();
    let available = RwSignal::new(curves());
    let choice = RwSignal::new(
        available
            .get_untracked()
            .first()
            .map(|c| c.0.clone())
            .unwrap_or_default(),
    );
    let curve = Memo::new(move |_| {
        let c = choice.get();
        available
            .get()
            .into_iter()
            .find(|(k, _)| *k == c)
            .map(|(_, w)| w)
    });

    let traced = Memo::new(move |_| spectral.get().map(|sd| sd.detected_spd()));
    // a curve saved or typed since the panel appeared: offer it with the
    // next result
    Effect::new(move |_| {
        if spectral.with(Option::is_some) {
            let now = curves();
            if now
                .iter()
                .map(|c| &c.0)
                .ne(available.get_untracked().iter().map(|c| &c.0))
            {
                if !now.iter().any(|c| c.0 == choice.get_untracked()) {
                    choice.set(now.first().map(|c| c.0.clone()).unwrap_or_default());
                }
                available.set(now);
            }
        }
    });
    // the app's "open these files" hook, taken while the panel is built
    // (an event handler runs outside the component tree)
    let open_files = use_context::<super::app::OpenFiles>();

    let open_editor = move |_| {
        let (Some(ldt), Some(spd)) = (sim_ldt.get_untracked(), traced.get_untracked()) else {
            return;
        };
        let Some(xml) = atla_with_spectrum(&ldt, &spd) else {
            return;
        };
        let stem = source_name.get_untracked();
        let stem = stem
            .rsplit_once('.')
            .map(|(s, _)| s.to_string())
            .unwrap_or(stem);
        let stem = if stem.trim().is_empty() {
            "goniosim".to_string()
        } else {
            stem
        };
        let name = format!("{stem}_simulated.xml");
        if let Some(of) = open_files {
            let parts = js_sys::Array::of1(&wasm_bindgen::JsValue::from_str(&xml));
            if let Ok(file) = web_sys::File::new_with_str_sequence(&parts, &name) {
                of.open(vec![file]);
            }
        }
    };
    let download = move |_| {
        if let (Some(ldt), Some(spd)) = (sim_ldt.get_untracked(), traced.get_untracked()) {
            if let Some(xml) = atla_with_spectrum(&ldt, &spd) {
                super::file_handler::download_file(
                    "goniosim_simulated.xml",
                    &xml,
                    "application/xml",
                );
            }
        }
    };
    let in_app = open_files.is_some();

    let small = "font-size: 0.75rem; color: #8b949e;";
    view! {
            {move || spectral.get().map(|sd| {
                let t = l();
                let emitted = sd.emitted_bands().to_vec();
                let detected = sd.detected_bands();
                let svg = spectra_svg(&emitted, &detected, (&t.chart_emitted, &t.chart_detected));
                let (_, num_g, _, g_res) = sd.layout();
                let rows = curve.get().map(|c| {
                    let total = weighted_dose(&sd.detected_spd(), &c).map(|d| d.ratio_to_a);
                    // shares of the lumens: the dose is per lux
                    let light: f64 = SpectralDetector::photopic(&detected).max(1e-30);
                    let mut zones = Vec::new();
                    let mut g0 = 0.0;
                    while g0 < 180.0 - 1e-9 && g0 <= (num_g - 1) as f64 * g_res {
                        let g1 = g0 + 10.0;
                        // bins whose centre lies in [g0, g1)
                        let bands = sd.bands_between(g0, g1 - 1e-6);
                        let share = SpectralDetector::photopic(&bands) / light;
                        if share > 0.002 {
                            let r = weighted_dose(&SpectralDetector::to_spd(&bands), &c).map(|d| d.ratio_to_a);
                            zones.push((g0, g1, r, share));
                        }
                        g0 = g1;
                    }
                    (total, zones)
                });
                view! {
                    <div class="gonio-spectral" style="padding: 10px 20px 14px; border-top: 1px solid #30363d; overflow-y: auto; max-height: 42vh; flex-shrink: 0;">
                        <div style="display: flex; gap: 24px; flex-wrap: wrap; align-items: flex-start;">
                            <div style="flex: 1 1 380px; min-width: 300px;">
                                <div style="font-size: 0.75rem; color: #8b949e; text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 4px;">{t.title.clone()}</div>
                                <div inner_html=svg />
                            </div>
                            <div style="flex: 1 1 300px; min-width: 260px;">
                                <div style="font-size: 0.75rem; color: #8b949e; text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 4px;">{t.weighting_title.clone()}</div>
                                {if available.get().is_empty() {
                                    view! { <p style=small>{t.weighting_none.clone()}</p> }.into_any()
                                } else {
                                    let opts = available.get();
                                    let draft = t.weighting_draft.clone();
                                    view! {
                                        <label style="display: flex; gap: 6px; align-items: center; font-size: 0.8rem; margin-bottom: 6px;">
                                            {t.weighting_curve.clone()}
                                            <select class="gonio-weighting"
                                                style="padding: 3px 6px; background: #161b22; color: #c9d1d9; border: 1px solid #30363d; border-radius: 4px;"
                                                prop:value=move || choice.get()
                                                on:focus=move |_| available.set(curves())
                                                on:change=move |ev| choice.set(event_target_value(&ev))>
                                                {opts.into_iter().map(|(k, c)| {
                                                    let name = c.name.clone();
    let label = if k == "draft" { draft.clone() } else { name.clone() };
                                                    view! { <option value=k.clone()>{label}</option> }
                                                }).collect_view()}
                                            </select>
                                        </label>
                                    }.into_any()
                                }}
                                {rows.map(|(total, zones)| view! {
                                    <div class="gonio-dose" data-ratio=total.map(|r| format!("{r:.4}")).unwrap_or_default()
                                        style="font-size: 0.95rem; font-weight: 600; margin: 2px 0 6px;">
                                        {total.map(|r| fill(&t.weighting_total, &[("{ratio}", ratio_text(r))])).unwrap_or_else(|| "–".into())}
                                    </div>
                                    <table style="font-size: 0.75rem; border-collapse: collapse;">
                                        <thead><tr style="color: #8b949e;">
                                            <th style="text-align: left; padding: 1px 10px 1px 0;">{t.zone_col.clone()}</th>
                                            <th style="text-align: right; padding: 1px 10px;">{t.ratio_col.clone()}</th>
                                            <th style="text-align: right; padding: 1px 0 1px 10px;">{t.flux_col.clone()}</th>
                                        </tr></thead>
                                        <tbody>
                                            {zones.into_iter().map(|(g0, g1, r, share)| view! {
                                                <tr>
                                                    <td style="padding: 1px 10px 1px 0;">{format!("{g0:.0}–{g1:.0}°")}</td>
                                                    <td style="text-align: right; padding: 1px 10px;">{r.map(ratio_text).unwrap_or_else(|| "–".into())}</td>
                                                    <td style="text-align: right; padding: 1px 0 1px 10px;">{format!("{:.0} %", share * 100.0)}</td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                    <p style=format!("{small} margin: 4px 0 0;")>{t.zones_note.clone()}</p>
                                })}
                                <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-top: 8px;">
                                    {in_app.then(|| view! {
                                        <button class="gonio-open-editor"
                                            style="padding: 5px 10px; background: #1f6feb; color: white; border: none; border-radius: 5px; cursor: pointer; font-size: 0.78rem;"
                                            on:click=open_editor>{t.open_editor.clone()}</button>
                                    })}
                                    <button
                                        style="padding: 5px 10px; background: #21262d; color: #c9d1d9; border: 1px solid #30363d; border-radius: 5px; cursor: pointer; font-size: 0.78rem;"
                                        on:click=download>{t.download_atla.clone()}</button>
                                </div>
                            </div>
                        </div>
                    </div>
                }
            })}
        }
}
