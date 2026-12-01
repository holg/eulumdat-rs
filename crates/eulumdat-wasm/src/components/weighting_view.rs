//! Spectral view → "Spectral weighting": the loaded luminaire's spectrum
//! weighted with a curve (a built-in one such as protoporphyrin IX
//! absorption or the melanopic action spectrum, a saved one, or any curve
//! the user enters), as dose per lux relative to incandescent light (CIE
//! illuminant A = 1), with the shares below 450, 450–550 and above 550 nm.
//!
//! The arithmetic is `eulumdat_spectrum::weighting` (the melanopic DER's
//! code path). This file is the view: a curve selector, a chart, the result
//! and a text editor for curves. Curves are parsed by the one parser of the
//! core (`WeightingCurve::from_text`); a loaded file only fills the editor.
//! Saved curves and the editor's draft live in this browser's localStorage
//! and are never sent anywhere.

use crate::i18n::use_locale;
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{
    builtin_curve, builtin_curves, Basis, CurveError, CurveKind, CurveProblem, ExtraMetric,
    PresetGroup, RatioReference, WeightedDose, WeightingCurve, GRID_END_NM, GRID_START_NM,
    MIN_POINTS, MIN_RANGE_NM,
};
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// localStorage: the saved curves (JSON list of name + text).
const SAVED_KEY: &str = "eulumdat_weighting_curves";
/// localStorage: the editor's text, so it survives a reload.
const DRAFT_KEY: &str = "eulumdat_weighting_draft";
/// How long typing must pause before the curve is read again.
const DEBOUNCE: Duration = Duration::from_millis(250);

/// Where the spectrum of the view comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectrumOrigin {
    Measured,
    Synthesized,
    Sample,
}

/// The spectrum shown: wavelengths (nm), values, origin.
pub type ViewSpectrum = (Vec<f64>, Vec<f64>, SpectrumOrigin);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedCurve {
    pub(crate) name: String,
    pub(crate) text: String,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub(crate) fn load_saved() -> Vec<SavedCurve> {
    storage()
        .and_then(|s| s.get_item(SAVED_KEY).ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn store_saved(curves: &[SavedCurve]) {
    if let (Some(s), Ok(json)) = (storage(), serde_json::to_string(curves)) {
        let _ = s.set_item(SAVED_KEY, &json);
    }
}

pub(crate) fn load_draft() -> Option<String> {
    storage()
        .and_then(|s| s.get_item(DRAFT_KEY).ok().flatten())
        .filter(|t| !t.trim().is_empty())
}

fn store_draft(text: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item(DRAFT_KEY, text);
    }
}

pub(crate) fn fill(template: &str, pairs: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (k, v) in pairs {
        out = out.replace(k, v);
    }
    out
}

/// A wavelength or value as the user would write it: no trailing ".0".
pub(crate) fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

pub(crate) fn error_text(l: &eulumdat_i18n::UiWeighting, e: &CurveError) -> String {
    let why = match &e.problem {
        CurveProblem::NotANumber { text } => fill(&l.err_not_number, &[("{text}", text.clone())]),
        CurveProblem::FieldCount { found } => fill(&l.err_fields, &[("{n}", found.to_string())]),
        CurveProblem::NotIncreasing {
            wavelength,
            previous,
        } => fill(
            &l.err_order,
            &[("{wl}", num(*wavelength)), ("{prev}", num(*previous))],
        ),
        CurveProblem::Negative { value } => fill(&l.err_negative, &[("{v}", num(*value))]),
        CurveProblem::TooFewPoints { found, needed } => fill(
            &l.err_few,
            &[("{n}", found.to_string()), ("{min}", needed.to_string())],
        ),
        CurveProblem::TooNarrow { first, last } => fill(
            &l.err_narrow,
            &[
                ("{from}", num(*first)),
                ("{to}", num(*last)),
                ("{min_from}", num(MIN_RANGE_NM.0)),
                ("{min_to}", num(MIN_RANGE_NM.1)),
            ],
        ),
        CurveProblem::AllZero => l.err_zero.clone(),
        CurveProblem::AboveFull { value } => fill(&l.err_above_full, &[("{v}", num(*value))]),
    };
    match e.line {
        Some(n) => fill(&l.line_error, &[("{n}", n.to_string()), ("{why}", why)]),
        None => why,
    }
}

/// The ratio with two significant decimals where it matters.
pub(crate) fn ratio_text(r: f64) -> String {
    if r > 0.0 && r < 0.01 {
        // two significant digits: 0.00010, not 0.000
        let digits = (1 - r.log10().floor() as i32).clamp(3, 8) as usize;
        format!("{r:.digits$}")
    } else if r < 0.1 {
        format!("{r:.3}")
    } else if r < 10.0 {
        format!("{r:.2}")
    } else {
        format!("{r:.1}")
    }
}

/// "Spectrum has no data below X nm (and / or above Y nm). Treated as zero
/// emission there.", with only the parts that apply; `None` when the
/// spectrum covers the whole compared range.
fn zero_note(l: &eulumdat_i18n::UiWeighting, d: &WeightedDose) -> Option<String> {
    let from = |nm: f64| ("{from}", num(nm));
    let to = |nm: f64| ("{to}", num(nm));
    match (d.no_data_below(), d.no_data_above()) {
        (None, None) => None,
        (Some(a), None) => Some(fill(&l.zero_below, &[from(a)])),
        (None, Some(b)) => Some(fill(&l.zero_above, &[to(b)])),
        (Some(a), Some(b)) => Some(fill(&l.zero_both, &[from(a), to(b)])),
    }
}

/// The preset's name in the UI language (the data file's English name for
/// curves without a translation).
pub(crate) fn preset_name(l: &eulumdat_i18n::UiWeighting, c: &WeightingCurve) -> String {
    let t = match c.id() {
        Some("ppix") => &l.name_ppix,
        Some("uro1") => &l.name_uro1,
        Some("uro3") => &l.name_uro3,
        Some("melanopic") => &l.name_melanopic,
        Some("s_cone") => &l.name_s_cone,
        Some("m_cone") => &l.name_m_cone,
        Some("l_cone") => &l.name_l_cone,
        Some("rhodopic") => &l.name_rhodopic,
        Some("scotopic") => &l.name_scotopic,
        Some("blue_light_hazard") => &l.name_blue_light_hazard,
        Some("aphakic_hazard") => &l.name_aphakic_hazard,
        Some("rayleigh") => &l.name_rayleigh,
        Some("par") => &l.name_par,
        Some("mccree") => &l.name_mccree,
        Some("phytochrome") => &l.name_phytochrome,
        _ => return c.name.clone(),
    };
    t.clone()
}

pub(crate) fn group_label(l: &eulumdat_i18n::UiWeighting, g: PresetGroup) -> String {
    match g {
        PresetGroup::Vision => l.group_vision.clone(),
        PresetGroup::Health => l.group_health.clone(),
        PresetGroup::DarkSky => l.group_dark_sky.clone(),
        PresetGroup::Plants => l.group_plants.clone(),
    }
}

fn kind_label(l: &eulumdat_i18n::UiWeighting, k: CurveKind) -> String {
    match k {
        CurveKind::ActionSpectrum => l.kind_action.clone(),
        CurveKind::Absorption => l.kind_absorption.clone(),
        CurveKind::Sensitivity => l.kind_sensitivity.clone(),
        CurveKind::Hazard => l.kind_hazard.clone(),
        CurveKind::Physical => l.kind_physical.clone(),
    }
}

/// "melanopic DER" etc. for a D65-referenced curve.
pub(crate) fn der_label(l: &eulumdat_i18n::UiWeighting, c: &WeightingCurve) -> String {
    match c.id() {
        Some("s_cone") => l.der_s_cone.clone(),
        Some("m_cone") => l.der_m_cone.clone(),
        Some("l_cone") => l.der_l_cone.clone(),
        Some("rhodopic") => l.der_rhodopic.clone(),
        Some("melanopic") => l.der_melanopic.clone(),
        _ => c.meta("quantity").unwrap_or("DER").to_string(),
    }
}

pub(crate) fn metric_label(l: &eulumdat_i18n::UiWeighting, id: &str) -> String {
    match id {
        "sp_ratio" => l.m_sp_ratio.clone(),
        "hazard_mw_per_lm" => l.m_hazard_mw_per_lm.clone(),
        "ppf_per_lm" => l.m_ppf_per_lm.clone(),
        "ppf_per_w" => l.m_ppf_per_w.clone(),
        "ypf_per_lm" => l.m_ypf_per_lm.clone(),
        "pss" => l.m_pss.clone(),
        "r_fr" => l.m_r_fr.clone(),
        other => other.to_string(),
    }
}

/// A value with three significant digits and its unit.
pub(crate) fn metric_value(m: &ExtraMetric) -> String {
    let v = m.value;
    let digits = if v == 0.0 {
        2
    } else {
        (2 - v.abs().log10().floor() as i32).clamp(0, 6) as usize
    };
    if m.unit.is_empty() {
        format!("{v:.digits$}")
    } else {
        format!("{v:.digits$} {}", m.unit)
    }
}

/// The note a preset adds under its result (hazard functions, Rayleigh).
fn preset_note(l: &eulumdat_i18n::UiWeighting, c: &WeightingCurve) -> Option<String> {
    if c.kind() == Some(CurveKind::Hazard) {
        Some(l.hazard_note.clone())
    } else if c.id() == Some("rayleigh") {
        Some(l.rayleigh_note.clone())
    } else {
        None
    }
}

/// "kind · reference · basis" of a curve (custom curves: what their
/// metadata says, default illuminant A / energy).
pub(crate) fn info_line(l: &eulumdat_i18n::UiWeighting, c: &WeightingCurve) -> String {
    let reference = match c.reference() {
        RatioReference::IlluminantA => &l.ref_a,
        RatioReference::D65 => &l.ref_d65,
        RatioReference::None => &l.ref_none,
    };
    let basis = match c.basis() {
        Basis::Energy => &l.basis_energy,
        Basis::Photon => &l.basis_photon,
    };
    let mut parts = Vec::new();
    if let Some(k) = c.kind() {
        parts.push(kind_label(l, k));
    }
    parts.push(reference.clone());
    parts.push(basis.clone());
    parts.join(" · ")
}

/// The headline of a result: label, value, explanation (× A, × D65 as the
/// α-opic DER, or the first own value of a curve without a reference), and
/// the further values listed under it.
pub(crate) fn headline(
    t: &eulumdat_i18n::UiWeighting,
    d: &WeightedDose,
    curve: &WeightingCurve,
    extras: &[ExtraMetric],
) -> (String, String, String, Vec<ExtraMetric>) {
    let (label, value, note) = match (d.reference, d.ratio_to_reference) {
        (RatioReference::D65, Some(r)) => (
            der_label(t, curve),
            fill(&t.der_value, &[("{ratio}", ratio_text(r))]),
            t.der_note.clone(),
        ),
        (RatioReference::None, _) => match extras.first() {
            Some(m) => (metric_label(t, m.id), metric_value(m), t.none_note.clone()),
            None => (t.ratio_label.clone(), "–".into(), t.none_note.clone()),
        },
        _ => (
            t.ratio_label.clone(),
            fill(&t.ratio_value, &[("{ratio}", ratio_text(d.ratio_to_a))]),
            t.ratio_note.clone(),
        ),
    };
    let more: Vec<ExtraMetric> = if d.reference == RatioReference::None {
        extras.iter().skip(1).copied().collect()
    } else {
        extras.to_vec()
    };
    (label, value, note, more)
}

/// The "One source" report as Typst source, and its file name.
#[allow(clippy::too_many_arguments)]
fn one_source_report(
    loc: &eulumdat_i18n::Locale,
    spd: &Spd,
    origin: SpectrumOrigin,
    spectrum_name: &str,
    curve: &WeightingCurve,
    d: &WeightedDose,
    extras: &[ExtraMetric],
    observer: eulumdat_spectrum::observer::Observer,
) -> (String, String) {
    use super::weighting_pdf as pdf;
    use eulumdat_typst::{Block, Field};
    let t = &loc.ui.weighting;
    let to = &loc.ui.observer;
    let v10 = observer != eulumdat_spectrum::observer::Observer::V2;
    let pct = |x: f64| format!("{:.0} %", x * 100.0);
    let name = if spectrum_name.trim().is_empty() {
        "–".to_string()
    } else {
        spectrum_name.trim().to_string()
    };
    let mut b = vec![
        Block::Heading(t.report_spectrum.clone()),
        Block::Fields(vec![
            Field::new(t.report_spectrum.clone(), name.clone()),
            Field::new(
                to.setting.clone(),
                if v10 { to.v10.clone() } else { to.v2.clone() },
            ),
        ]),
    ];
    match origin {
        SpectrumOrigin::Synthesized => b.push(Block::Note(t.source_synth.clone())),
        SpectrumOrigin::Sample => b.push(Block::Note(t.source_sample.clone())),
        SpectrumOrigin::Measured => {}
    }
    b.extend(pdf::curve_blocks(t, curve));

    b.push(Block::Heading(t.report_result.clone()));
    let (label, value, note, more) = headline(t, d, curve, extras);
    b.push(Block::Headline { label, value, note });
    if !more.is_empty() {
        b.push(Block::Paragraph(t.extra_title.clone()));
        b.push(Block::Fields(
            more.iter()
                .map(|m| Field::new(metric_label(t, m.id), metric_value(m)))
                .collect(),
        ));
    }
    b.push(Block::Paragraph(t.bands_title.clone()));
    b.push(Block::Fields(vec![
        Field::new(t.band_short.clone(), pct(d.shares[0])),
        Field::new(t.band_mid.clone(), pct(d.shares[1])),
        Field::new(t.band_long.clone(), pct(d.shares[2])),
    ]));
    b.push(Block::Note(fill(
        &t.compared_range,
        &[("{from}", num(d.range_nm.0)), ("{to}", num(d.range_nm.1))],
    )));
    if let Some(n) = zero_note(t, d) {
        b.push(Block::Note(n));
    }
    for nm in [d.truncated_below(), d.truncated_above()]
        .into_iter()
        .flatten()
    {
        b.push(Block::Warning(fill(&t.truncated, &[("{nm}", num(nm))])));
    }
    if let Some(n) = preset_note(t, curve) {
        b.push(Block::Paragraph(n));
    }
    if v10 {
        b.push(Block::Note(format!("{} · {}", to.v10, to.der_note)));
    }
    b.push(Block::Chart(chart_svg(
        spd,
        curve,
        false,
        (&t.legend_spectrum, &t.legend_curve, &t.legend_product),
    )));
    b.push(Block::Heading(t.report_notes.clone()));
    b.push(Block::Paragraph(t.general_note.clone()));

    let curve_name = preset_name(t, curve);
    let report = eulumdat_typst::WeightingReport {
        title: t.title.clone(),
        subtitle: format!("{name} · {curve_name}"),
        date: pdf::today(),
        lang: loc.meta.code.clone(),
        blocks: b,
        references_title: t.report_references.clone(),
        references: pdf::references(
            t,
            curve,
            pdf::Needs {
                illuminant_a: d.reference == RatioReference::IlluminantA,
                d65: d.reference == RatioReference::D65,
                blackbody: false,
                observer_10: v10,
            },
        ),
        footer: pdf::footer(t),
    };
    let file = format!(
        "spectral_weighting_{}.pdf",
        pdf::file_part(curve.id().unwrap_or(&curve.name))
    );
    (eulumdat_typst::generate_weighting_report(&report), file)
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

/// `weighting=<preset id>` in the start-up link (once per page load).
fn link_preset() -> Option<WeightingCurve> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static APPLIED: AtomicBool = AtomicBool::new(false);
    let pairs = use_context::<super::app::RtLinkParams>()?.0.get_value();
    let id = pairs.iter().find(|(k, _)| k == "weighting")?.1.clone();
    if APPLIED.swap(true, Ordering::Relaxed) {
        return None;
    }
    builtin_curve(&id)
}

const COLOUR_SHORT: &str = "#7c3aed";
const COLOUR_MID: &str = "#16a34a";
const COLOUR_LONG: &str = "#ea580c";
const COLOUR_CURVE: &str = "#a855f7";
const COLOUR_PRODUCT: &str = "#f59e0b";

/// Spectrum (grey), weighting curve (line) and their product (filled),
/// each scaled to its own peak, over the weighting grid; the band edges
/// at 450 and 550 nm dashed.
fn chart_svg(spd: &Spd, curve: &WeightingCurve, dark: bool, labels: (&str, &str, &str)) -> String {
    let (w, h) = (700.0_f64, 260.0_f64);
    let (left, right, top, bottom) = (40.0, 12.0, 14.0, 30.0);
    let (pw, ph) = (w - left - right, h - top - bottom);
    let x = |nm: f64| left + (nm - GRID_START_NM) / (GRID_END_NM - GRID_START_NM) * pw;
    let y = |v: f64| top + ph * (1.0 - v.clamp(0.0, 1.05));
    let (fg, grid, muted) = if dark {
        ("#e6edf3", "#30363d", "#8b949e")
    } else {
        ("#1f2328", "#d0d7de", "#57606a")
    };
    let nm: Vec<f64> = (0..=(GRID_END_NM - GRID_START_NM) as usize)
        .map(|i| GRID_START_NM + i as f64)
        .collect();
    let s: Vec<f64> = nm.iter().map(|&l| spd.value_at(l)).collect();
    let c: Vec<f64> = nm.iter().map(|&l| curve.value_at(l)).collect();
    let p: Vec<f64> = s.iter().zip(&c).map(|(a, b)| a * b).collect();
    let peak = |v: &[f64]| v.iter().copied().fold(0.0_f64, f64::max).max(1e-30);
    let (sp, pp) = (peak(&s), peak(&p));

    let area = |v: &[f64], scale: f64| {
        let mut d = format!("M{:.1},{:.1}", x(nm[0]), y(0.0));
        for (l, val) in nm.iter().zip(v) {
            d.push_str(&format!(" L{:.1},{:.1}", x(*l), y(val / scale)));
        }
        d.push_str(&format!(" L{:.1},{:.1} Z", x(*nm.last().unwrap()), y(0.0)));
        d
    };
    let line = |v: &[f64]| {
        let mut d = String::new();
        for (i, (l, val)) in nm.iter().zip(v).enumerate() {
            d.push_str(&format!(
                "{}{:.1},{:.1}",
                if i == 0 { "M" } else { " L" },
                x(*l),
                y(*val)
            ));
        }
        d
    };

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="100%" style="font-family:system-ui,sans-serif;font-size:11px">"#
    );
    for tick in (300..=780).step_by(50) {
        let t = tick as f64;
        svg.push_str(&format!(
            r#"<line x1="{0:.1}" y1="{1:.1}" x2="{0:.1}" y2="{2:.1}" stroke="{grid}" stroke-width="0.6"/><text x="{0:.1}" y="{3:.1}" fill="{muted}" text-anchor="middle">{tick}</text>"#,
            x(t),
            top,
            top + ph,
            h - 12.0
        ));
    }
    svg.push_str(&format!(
        r#"<text x="{:.1}" y="{:.1}" fill="{muted}" text-anchor="end">nm</text>"#,
        w - right,
        h - 12.0
    ));
    for edge in [450.0, 550.0] {
        svg.push_str(&format!(
            r#"<line x1="{0:.1}" y1="{1:.1}" x2="{0:.1}" y2="{2:.1}" stroke="{fg}" stroke-width="0.8" stroke-dasharray="4 3" opacity="0.6"/>"#,
            x(edge),
            top,
            top + ph
        ));
    }
    svg.push_str(&format!(
        r#"<path d="{}" fill="{muted}" opacity="0.28"/>"#,
        area(&s, sp)
    ));
    svg.push_str(&format!(
        r#"<path d="{}" fill="{COLOUR_PRODUCT}" opacity="0.55"/>"#,
        area(&p, pp)
    ));
    svg.push_str(&format!(
        r#"<path d="{}" fill="none" stroke="{COLOUR_CURVE}" stroke-width="1.8"/>"#,
        line(&c)
    ));
    svg.push_str(&format!(
        r#"<line x1="{left}" y1="{0:.1}" x2="{1:.1}" y2="{0:.1}" stroke="{fg}" stroke-width="0.8"/>"#,
        top + ph,
        left + pw
    ));
    // legend
    let (lx, mut ly) = (w - right - 170.0, top + 6.0);
    for (colour, text, kind) in [
        (muted, labels.0, 0),
        (COLOUR_CURVE, labels.1, 1),
        (COLOUR_PRODUCT, labels.2, 0),
    ] {
        if kind == 1 {
            svg.push_str(&format!(
                r#"<line x1="{lx}" y1="{0:.1}" x2="{1:.1}" y2="{0:.1}" stroke="{colour}" stroke-width="2"/>"#,
                ly + 5.0,
                lx + 14.0
            ));
        } else {
            svg.push_str(&format!(
                r#"<rect x="{lx}" y="{ly:.1}" width="14" height="10" fill="{colour}" opacity="0.6"/>"#
            ));
        }
        svg.push_str(&format!(
            r#"<text x="{:.1}" y="{:.1}" fill="{fg}">{}</text>"#,
            lx + 20.0,
            ly + 9.0,
            html_escape(text)
        ));
        ly += 16.0;
    }
    svg.push_str("</svg>");
    svg
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `wcmp=1` in the start-up link opens "Compare sources" (once per page load).
fn link_wants_compare() -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    static APPLIED: AtomicBool = AtomicBool::new(false);
    let Some(p) = use_context::<super::app::RtLinkParams>() else {
        return false;
    };
    let wanted = p.0.get_value().iter().any(|(k, v)| k == "wcmp" && v == "1");
    wanted && !APPLIED.swap(true, Ordering::Relaxed)
}

#[component]
pub fn WeightingView(
    spectrum: Signal<Option<ViewSpectrum>>,
    luminaire_name: Signal<String>,
    dark: Memo<bool>,
) -> impl IntoView {
    let locale = use_locale();
    let l = move || locale.get().ui.weighting.clone();
    let lc = move || locale.get().ui.weighting_compare.clone();
    let compare = RwSignal::new(link_wants_compare());

    // a `weighting=` link, else the draft, else protoporphyrin IX
    let linked = link_preset();
    let initial = linked
        .as_ref()
        .map(WeightingCurve::to_text)
        .or_else(load_draft)
        .or_else(|| builtin_curve("ppix").map(|c| c.to_text()))
        .unwrap_or_else(|| locale.get_untracked().ui.weighting.editor_example);
    let text = RwSignal::new(initial.clone());
    let settled = RwSignal::new(initial);
    let generation = StoredValue::new(0u64);
    let editor: NodeRef<leptos::html::Textarea> = NodeRef::new();
    let gutter: NodeRef<leptos::html::Div> = NodeRef::new();
    let file_input: NodeRef<leptos::html::Input> = NodeRef::new();

    let saved = RwSignal::new(load_saved());
    let name = RwSignal::new(String::new());
    let builtins = StoredValue::new(builtin_curves());
    // which entry of the selector filled the editor ("editor" once typed in)
    let choice = RwSignal::new(match &linked {
        Some(c) => format!("builtin:{}", c.id().unwrap_or_default()),
        None if load_draft().is_none() => "builtin:ppix".to_string(),
        None => "editor".into(),
    });
    if let Some(c) = &linked {
        name.set(c.name.clone());
    }
    let status = RwSignal::new(None::<String>);

    // the curve as read from the settled text, and the last valid one
    let parsed = Memo::new(move |_| {
        // a built-in curve is used as it is (its own range, its own scale);
        // the editor's whole-curve checks are for curves typed in
        if let Some(id) = choice.get().strip_prefix("builtin:") {
            if let Some(c) = builtins.with_value(|b| b.iter().find(|c| c.id() == Some(id)).cloned())
            {
                return Ok(c);
            }
        }
        let n = name.get();
        let label = if n.trim().is_empty() {
            "custom".to_string()
        } else {
            n
        };
        WeightingCurve::from_text(&label, &settled.get())
    });
    let last_valid = RwSignal::new(None::<WeightingCurve>);
    Effect::new(move |_| {
        if let Ok(c) = parsed.get() {
            last_valid.set(Some(c));
        }
    });
    let errors = Memo::new(move |_| parsed.get().err().unwrap_or_default());

    let spd = Memo::new(move |_| {
        spectrum
            .get()
            .filter(|(w, v, _)| w.len() >= 2 && w.len() == v.len())
            .map(|(w, v, o)| (Spd::new(&w, &v), o))
    });
    // per-lux values follow the chosen photometric observer
    let observer = super::observer_ui::use_observer();
    let dose = Memo::new(move |_| -> Option<WeightedDose> {
        let (s, _) = spd.get()?;
        eulumdat_spectrum::weighting::weighted_dose_with(
            &s,
            last_valid.get().as_ref()?,
            observer.get(),
        )
    });
    let extras = Memo::new(move |_| -> Vec<ExtraMetric> {
        match (spd.get(), last_valid.get()) {
            (Some((s, _)), Some(c)) => {
                eulumdat_spectrum::weighting::extra_metrics_with(&s, &c, observer.get())
            }
            _ => Vec::new(),
        }
    });

    // typing: keep the text, read it again once typing pauses
    let on_input = move |ev: leptos::ev::Event| {
        let value = event_target_value(&ev);
        text.set(value);
        status.set(None);
        choice.set("editor".into());
        let g = generation.get_value() + 1;
        generation.set_value(g);
        set_timeout(
            move || {
                if generation.get_value() == g {
                    let t = text.get_untracked();
                    store_draft(&t);
                    settled.set(t);
                }
            },
            DEBOUNCE,
        );
    };
    // put a text into the editor (a saved curve, a file)
    let set_editor = move |t: String| {
        if let Some(el) = editor.get_untracked() {
            el.set_value(&t);
        }
        store_draft(&t);
        text.set(t.clone());
        settled.set(t);
    };
    let on_scroll = move |_| {
        if let (Some(e), Some(g)) = (editor.get_untracked(), gutter.get_untracked()) {
            g.set_scroll_top(e.scroll_top());
        }
    };

    let on_choice = move |ev: leptos::ev::Event| {
        let v = event_target_value(&ev);
        choice.set(v.clone());
        if let Some(n) = v.strip_prefix("saved:") {
            if let Some(c) = saved.get_untracked().into_iter().find(|c| c.name == n) {
                name.set(c.name.clone());
                set_editor(c.text);
            }
        } else if let Some(id) = v.strip_prefix("builtin:") {
            let curve = builtins.with_value(|b| {
                b.iter()
                    .find(|c| c.meta("id") == Some(id))
                    .map(|c| (c.name.clone(), c.to_text()))
            });
            if let Some((n, text)) = curve {
                name.set(n);
                set_editor(text);
            }
        }
    };
    let save = move |_| {
        let n = name.get_untracked().trim().to_string();
        if n.is_empty() || parsed.get_untracked().is_err() {
            return;
        }
        let mut list = saved.get_untracked();
        let entry = SavedCurve {
            name: n.clone(),
            text: text.get_untracked(),
        };
        match list.iter_mut().find(|c| c.name == n) {
            Some(c) => *c = entry,
            None => list.push(entry),
        }
        store_saved(&list);
        saved.set(list);
        choice.set(format!("saved:{n}"));
        status.set(Some(locale.get_untracked().ui.weighting.saved));
    };
    let delete = move |_| {
        let n = name.get_untracked().trim().to_string();
        let mut list = saved.get_untracked();
        list.retain(|c| c.name != n);
        store_saved(&list);
        saved.set(list);
        choice.set("editor".into());
        status.set(None);
    };
    let on_file = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return;
        };
        input.set_value("");
        let stem = file
            .name()
            .rsplit_once('.')
            .map(|(s, _)| s.to_string())
            .unwrap_or_else(|| file.name());
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(t) = gloo_file::futures::read_as_text(&file.into()).await {
                if name.get_untracked().trim().is_empty() {
                    name.set(stem);
                }
                choice.set("editor".into());
                set_editor(t);
            }
        });
    };
    let copy = move |_| {
        if let (Some(c), Some(w)) = (last_valid.get_untracked(), web_sys::window()) {
            let _ = w.navigator().clipboard().write_text(&c.to_text());
            status.set(Some(locale.get_untracked().ui.weighting.copied));
        }
    };

    let chart = move || {
        let (s, _) = spd.get()?;
        let c = last_valid.get()?;
        let t = l();
        Some(chart_svg(
            &s,
            &c,
            dark.get(),
            (&t.legend_spectrum, &t.legend_curve, &t.legend_product),
        ))
    };

    // PDF report of this result (references included)
    let pdf_busy = RwSignal::new(false);
    let pdf_status = RwSignal::new(None::<String>);
    let on_pdf = move |_| {
        let (Some((s, origin)), Some(c), Some(d)) = (
            spd.get_untracked(),
            last_valid.get_untracked(),
            dose.get_untracked(),
        ) else {
            return;
        };
        let loc = super::weighting_pdf::report_locale(&locale.get_untracked());
        let (source, file) = one_source_report(
            &loc,
            &s,
            origin,
            &luminaire_name.get_untracked(),
            &c,
            &d,
            &extras.get_untracked(),
            observer.get_untracked(),
        );
        super::weighting_pdf::make_pdf(
            source,
            file,
            pdf_busy,
            pdf_status,
            locale.get_untracked().ui.weighting.pdf_failed,
        );
    };

    let muted = "color: var(--text-muted, #8b949e); font-size: 0.85rem;";
    // the address bar: `weighting=<preset>` for one source, `wcmp=1` (and
    // the comparison's own keys) for "Compare sources"
    Effect::new(move |_| {
        if compare.get() {
            crate::link_state::set("wcmp", Some("1".into()));
            crate::link_state::set("weighting", None);
        } else {
            crate::link_state::set("wcmp", None);
            let preset = choice.get().strip_prefix("builtin:").map(str::to_string);
            crate::link_state::set("weighting", preset);
        }
    });
    on_cleanup(|| {
        crate::link_state::remove(&[
            "weighting",
            "wcmp",
            "wcurve",
            "wsrc",
            "wbase",
            "wbb",
            "wcut",
        ])
    });
    let mode_btn = move |on: bool| {
        if compare.get() == on {
            "sub-tab active"
        } else {
            "sub-tab"
        }
    };
    view! {
        <div class="weighting-root">
        <div class="weighting-mode sub-tabs" style="margin-bottom: 12px;">
            <button class=move || mode_btn(false) data-mode="one" on:click=move |_| compare.set(false)>{move || lc().mode_one}</button>
            <button class=move || mode_btn(true) data-mode="compare" on:click=move |_| compare.set(true)>{move || lc().mode_compare}</button>
        </div>
        <div style:display=move || if compare.get() { "" } else { "none" }>
            <super::weighting_compare::WeightingCompare spectrum=spectrum luminaire_name=luminaire_name dark=dark
                active=Signal::derive(move || compare.get()) />
        </div>
        <div class="weighting-view" style:display=move || if compare.get() { "none" } else { "flex" }
            style="flex-direction: column; gap: 14px;">
            <style>".weighting-view button:disabled { opacity: 0.45; cursor: not-allowed; }"</style>
            // wide screens: text and result left, chart right (CSS)
            <div class="weighting-columns">
            <div class="weighting-main">
            <div>
                <h3 style="margin: 0 0 6px;">{move || l().title}</h3>
                <p style=muted>{move || l().intro}</p>
            </div>

            <label style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap;">
                <span>{move || l().curve}</span>
                <select class="weighting-curve" on:change=on_choice prop:value=move || choice.get()>
                    {move || {
                        let t = l();
                        let sel = choice.get_untracked();
                        builtins.with_value(|b| preset_options(&t, b, &sel))
                    }}
                    <optgroup label=move || l().group_custom>
                        <option value="editor">{move || l().curve_editor}</option>
                        {move || saved.get().into_iter().map(|c| {
                            let v = format!("saved:{}", c.name);
                            view! { <option value=v>{c.name}</option> }
                        }).collect_view()}
                    </optgroup>
                </select>
            </label>
            // what the curve is and what it compares with
            {move || last_valid.get().map(|c| {
                let t = l();
                let permission = match c.meta("permission_status") {
                    Some("requested") => Some(t.permission_warning.clone()),
                    Some("granted") => Some(t.permission_granted_note.clone()),
                    _ => None,
                };
                view! {
                    <div class="weighting-info" style="font-size: 0.85rem;">
                        <span class="weighting-kind" style="display: inline-block; padding: 1px 8px; border-radius: 10px; border: 1px solid var(--border, #30363d);">
                            {info_line(&t, &c)}
                        </span>
                        {permission.map(|w| view! {
                            <div class="weighting-permission" style="margin-top: 6px; color: var(--warning, #d29922);">{format!("⚠ {w}")}</div>
                        })}
                    </div>
                }
            })}
            // where the curve comes from (built-in curves carry it; any curve
            // may, as `# source: …` lines)
            {move || last_valid.get().map(|c| {
                let t = l();
                let rows: Vec<(String, String)> = [
                    ("purpose", t.meta_purpose.clone()),
                    ("source", t.meta_source.clone()),
                    ("medium", t.meta_medium.clone()),
                    ("range", t.meta_range.clone()),
                    ("licence", t.meta_licence.clone()),
                    ("attribution", t.meta_attribution.clone()),
                    ("changes", t.meta_changes.clone()),
                ]
                .into_iter()
                .filter_map(|(k, label)| c.meta(k).map(|v| (label, v.to_string())))
                .collect();
                (!rows.is_empty()).then(|| view! {
                    <div class="weighting-meta" style="font-size: 0.8rem; color: var(--text-muted, #8b949e); line-height: 1.45;">
                        {rows.into_iter().map(|(label, value)| view! {
                            <div><span style="font-weight: 600;">{label}": "</span>{value}</div>
                        }).collect_view()}
                    </div>
                })
            })}

            // result
            {move || {
                let t = l();
                let origin = spd.get().map(|(_, o)| o);
                let note = match origin {
                    Some(SpectrumOrigin::Synthesized) => Some(t.source_synth.clone()),
                    Some(SpectrumOrigin::Sample) => Some(t.source_sample.clone()),
                    _ => None,
                };
                let curve = last_valid.get();
                let extras = extras.get();
                match (dose.get(), curve) {
                    (Some(d), Some(curve)) => {
                        let pct = |x: f64| format!("{:.0} %", x * 100.0);
                        let (from, to) = (num(d.range_nm.0), num(d.range_nm.1));
                        // the headline: × A, × D65 (α-opic DER), or the first
                        // own value of a curve without a reference
                        let (label, value, value_note, more) = headline(&t, &d, &curve, &extras);
                        let reference_attr = d.ratio_to_reference.map(|r| format!("{r:.6}")).unwrap_or_default();
                        let preset = preset_note(&t, &curve);
                        view! {
                            <div class="metric-card weighting-card" data-ratio=format!("{:.4}", d.ratio_to_a)
                                data-reference-ratio=reference_attr
                                style="padding: 12px 14px; border: 1px solid var(--border, #30363d); border-radius: 8px;">
                                <div style=muted class="weighting-headline-label">{label}</div>
                                <div class="weighting-headline" style="font-size: 1.6rem; font-weight: 600; margin: 2px 0 4px;">
                                    {value}
                                </div>
                                <div style=muted>{value_note}</div>
                                {(!more.is_empty()).then(|| view! {
                                    <div class="weighting-extras" style="margin-top: 10px;">
                                        <div style="font-weight: 600;">{t.extra_title.clone()}</div>
                                        {more.into_iter().map(|m| view! {
                                            <div class="weighting-extra" data-metric=m.id data-value=format!("{}", m.value)>
                                                {format!("{}: {}", metric_label(&t, m.id), metric_value(&m))}
                                            </div>
                                        }).collect_view()}
                                    </div>
                                })}

                                <div style="margin-top: 12px; font-weight: 600;">{t.bands_title.clone()}</div>
                                <div style="display: flex; height: 14px; border-radius: 4px; overflow: hidden; margin: 6px 0;">
                                    <div style=format!("width: {:.2}%; background: {COLOUR_SHORT};", d.shares[0] * 100.0)></div>
                                    <div style=format!("width: {:.2}%; background: {COLOUR_MID};", d.shares[1] * 100.0)></div>
                                    <div style=format!("width: {:.2}%; background: {COLOUR_LONG};", d.shares[2] * 100.0)></div>
                                </div>
                                <div class="weighting-bands" style="display: flex; gap: 16px; flex-wrap: wrap; font-size: 0.85rem;">
                                    <span><span style=format!("color: {COLOUR_SHORT};")>"■ "</span>{format!("{} {}", t.band_short, pct(d.shares[0]))}</span>
                                    <span><span style=format!("color: {COLOUR_MID};")>"■ "</span>{format!("{} {}", t.band_mid, pct(d.shares[1]))}</span>
                                    <span><span style=format!("color: {COLOUR_LONG};")>"■ "</span>{format!("{} {}", t.band_long, pct(d.shares[2]))}</span>
                                </div>
                                <p style=format!("{muted} margin: 10px 0 0;")>
                                    {fill(&t.compared_range, &[("{from}", from.clone()), ("{to}", to.clone())])}
                                </p>
                                {zero_note(&t, &d).map(|n| view! {
                                    <p class="weighting-zero" style=format!("{muted} margin: 6px 0 0;")>{n}</p>
                                })}
                                {[d.truncated_below(), d.truncated_above()].into_iter().flatten().map(|nm| view! {
                                    <p class="weighting-truncated" style="margin: 6px 0 0; color: var(--warning, #d29922); font-size: 0.85rem;">
                                        {fill(&t.truncated, &[("{nm}", num(nm))])}
                                    </p>
                                }).collect_view()}
                                {note.map(|n| view! { <p style=format!("{muted} margin: 6px 0 0;")>{n}</p> })}
                                {preset.map(|n| view! {
                                    <p class="weighting-preset-note" style="margin: 8px 0 0; font-size: 0.85rem; font-weight: 600;">{n}</p>
                                })}
                                {(observer.get() != eulumdat_spectrum::observer::Observer::V2).then(|| {
                                    let to = locale.get().ui.observer;
                                    view! {
                                        <p class="weighting-observer-note" style=format!("{muted} margin: 8px 0 0;")>
                                            {format!("{} · {}", to.v10, to.der_note)}
                                        </p>
                                    }
                                })}
                                <p class="weighting-general-note" style=format!("{muted} margin: 8px 0 0;")>{t.general_note.clone()}</p>
                            </div>
                        }.into_any()
                    }
                    _ => view! { <p class="weighting-none">{t.no_result.clone()}</p> }.into_any(),
                }
            }}

            </div>
            <div class="weighting-side">
            {move || chart().map(|svg| view! { <div class="diagram-svg weighting-chart" inner_html=svg /> })}
            <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap;">
                <button class="btn btn-secondary weighting-pdf" on:click=on_pdf
                    disabled=move || pdf_busy.get() || dose.get().is_none()>
                    {move || if pdf_busy.get() { l().pdf_busy } else { l().pdf }}
                </button>
                {move || pdf_status.get().map(|s| view! { <span class="weighting-pdf-status" style=muted>{s}</span> })}
            </div>
            </div>
            </div>

            // editor
            <div style="display: flex; flex-direction: column; gap: 6px;">
                <div style="font-weight: 600;">{move || l().editor_title}</div>
                <p style=muted>{move || fill(&l().editor_hint, &[
                    ("{min}", MIN_POINTS.to_string()),
                    ("{from}", num(MIN_RANGE_NM.0)),
                    ("{to}", num(MIN_RANGE_NM.1)),
                ])}</p>
                <div style="display: flex; border: 1px solid var(--border, #30363d); border-radius: 6px; overflow: hidden; height: 260px;">
                    <div node_ref=gutter class="weighting-gutter"
                        style="overflow: hidden; padding: 8px 6px; text-align: right; user-select: none; font: 13px/18px ui-monospace, SFMono-Regular, Menlo, monospace; color: var(--text-muted, #8b949e); background: var(--surface-elevated, rgba(127,127,127,0.08)); min-width: 2.6em;">
                        {move || {
                            let bad: Vec<usize> = errors.get().iter().filter_map(|e| e.line).collect();
                            let n = text.get().split('\n').count().max(1);
                            (1..=n).map(|i| {
                                let style = if bad.contains(&i) {
                                    "color: #f85149; font-weight: 700;"
                                } else {
                                    ""
                                };
                                view! { <div style=style>{i}</div> }
                            }).collect_view()
                        }}
                    </div>
                    <textarea node_ref=editor class="weighting-editor" spellcheck="false"
                        style="flex: 1; resize: none; border: 0; outline: none; padding: 8px; font: 13px/18px ui-monospace, SFMono-Regular, Menlo, monospace; background: var(--background, transparent); color: inherit; white-space: pre; overflow: auto;"
                        prop:value=text.get_untracked()
                        on:input=on_input
                        on:scroll=on_scroll
                    ></textarea>
                </div>

                // state of the curve
                {move || {
                    let t = l();
                    let errs = errors.get();
                    if errs.is_empty() {
                        last_valid.get().map(|c| view! {
                            <p class="weighting-points" style=muted>{fill(&t.points, &[
                                ("{n}", c.points.to_string()),
                                ("{from}", num(c.range_nm.0)),
                                ("{to}", num(c.range_nm.1)),
                            ])}</p>
                        }.into_any())
                    } else {
                        Some(view! {
                            <div class="weighting-errors" style="font-size: 0.85rem;">
                                <p style="margin: 0 0 4px; color: var(--warning, #d29922);">{t.invalid.clone()}</p>
                                <ul style="margin: 0; padding-left: 18px; color: #f85149;">
                                    {errs.iter().take(12).map(|e| view! { <li>{error_text(&t, e)}</li> }).collect_view()}
                                </ul>
                            </div>
                        }.into_any())
                    }
                }}

                <div style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center;">
                    <input type="text" class="weighting-name" style="min-width: 12em;"
                        placeholder=move || l().name_placeholder
                        prop:value=move || name.get()
                        on:input=move |ev| name.set(event_target_value(&ev)) />
                    <button class="btn btn-primary" on:click=save
                        disabled=move || name.get().trim().is_empty() || parsed.get().is_err()>
                        {move || l().save}
                    </button>
                    {move || {
                        let n = name.get();
                        saved.get().iter().any(|c| c.name == n.trim()).then(|| view! {
                            <button class="btn btn-secondary" on:click=delete>{l().delete}</button>
                        })
                    }}
                    <button class="btn btn-secondary" on:click=move |_| {
                        if let Some(i) = file_input.get_untracked() { i.click(); }
                    }>{move || l().load_file}</button>
                    <input node_ref=file_input type="file" accept=".csv,.txt,.tsv,text/csv,text/plain"
                        style="display: none;" on:change=on_file />
                    <button class="btn btn-secondary" on:click=copy
                        disabled=move || last_valid.get().is_none()>{move || l().copy}</button>
                </div>
                {move || status.get().map(|s| view! { <p class="weighting-status" style=muted>{s}</p> })}
                <p style=muted>{move || l().local_note}</p>
            </div>
        </div>
        </div>
    }
}

#[cfg(test)]
mod report_tests {
    use super::*;

    fn demo_spd() -> Spd {
        let loaded = eulumdat::parse_spd(include_str!("../../demo/demo_led_3000k.spd")).unwrap();
        Spd::new(&loaded.spd.wavelengths, &loaded.spd.values)
    }

    /// Every built-in curve, in English, German, Russian and Chinese (→
    /// English): the report names the curve's source and compiles with the
    /// typst CLI (when installed).
    #[test]
    fn one_source_reports_compile_for_every_curve() {
        use eulumdat_spectrum::observer::Observer;
        let spd = demo_spd();
        for code in ["en", "de", "ru", "zh"] {
            let loc =
                super::super::weighting_pdf::report_locale(&eulumdat_i18n::Locale::for_code(code));
            for (i, c) in builtin_curves().iter().enumerate() {
                let obs = if i % 2 == 0 {
                    Observer::V2
                } else {
                    Observer::V10
                };
                let Some(d) = eulumdat_spectrum::weighting::weighted_dose_with(&spd, c, obs) else {
                    continue;
                };
                let extras = eulumdat_spectrum::weighting::extra_metrics_with(&spd, c, obs);
                let (src, file) = one_source_report(
                    &loc,
                    &spd,
                    SpectrumOrigin::Measured,
                    "Demo LED 3000 K",
                    c,
                    &d,
                    &extras,
                    obs,
                );
                assert!(file.ends_with(".pdf"), "{file}");
                let source = c.meta("source").unwrap();
                let first_word = source.split_whitespace().next().unwrap();
                assert!(src.contains(first_word), "{:?}: {first_word}", c.id());
                if obs == Observer::V10 {
                    assert!(src.contains("10.1038/s41598-026-79196-5"));
                }
                assert!(src.contains("#image(bytes("));
                // compiling every one takes a while: one curve per language
                // plus the restricted ones (warnings, attribution texts)
                if i == 0
                    || c.meta("permission_status").is_some()
                    || c.meta("attribution").is_some()
                {
                    let ok = super::super::weighting_pdf::typst_cli_compiles(
                        &src,
                        &format!("one_{code}_{}", c.id().unwrap_or("x")),
                    );
                    assert!(ok.is_ok(), "{:?} {code}: {}", c.id(), ok.unwrap_err());
                }
            }
        }
    }
}
