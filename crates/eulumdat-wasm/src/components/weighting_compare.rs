//! Spectral weighting → "Compare sources": up to six light sources with one
//! weighting curve, side by side.
//!
//! The numbers are `eulumdat_spectrum::weighting_compare` (built on
//! `weighting::weighted_dose`, unchanged): dose per lux relative to CIE
//! illuminant A and to a baseline row, LER, band shares, peak; the dominant
//! wavelength comes from `eulumdat::atla::colorimetry`. Sources: the
//! built-in references (illuminant A, a blackbody, the blackbody behind an
//! ideal long-pass), the loaded luminaire's spectrum, spectra of the current
//! project (or, in the Demo, templates with a spectrum), files loaded from
//! disk (this session only), spectra typed in (kept in the project). Any row
//! can sit behind a measured filter.
//!
//! A link carries the comparison (`wcmp=1&wcurve&wsrc&wbase&wbb&wcut`);
//! files from disk travel only as their names and show as "load file X".

use std::sync::atomic::{AtomicBool, Ordering};

use super::weighting_view::{
    error_text, fill, load_draft, load_saved, metric_label, metric_value, num, preset_name,
    preset_options, ratio_text, SpectrumOrigin, ViewSpectrum,
};
use crate::i18n::use_locale;
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{
    builtin_curves, compared_range, parse_points, CurveError, WeightingCurve,
};
use eulumdat_spectrum::weighting_compare::{
    at_equal_illuminance, relative_to, source_row_with, IdealFilter, Reference, SourceRow,
    Transmittance, BLACKBODY_DEFAULT_K, BLACKBODY_RANGE_K, FILTER_TEMPLATES, LONG_PASS_DEFAULT_NM,
    LONG_PASS_RANGE_NM, MAX_SOURCES,
};
use leptos::prelude::*;

/// First line of a spectrum typed in and kept in the project.
const CUSTOM_MARK: &str = "# custom spectrum";

/// Series colours, light and dark (validated categorical palette, fixed
/// order: a source keeps its colour while others come and go).
const SERIES_LIGHT: [&str; 6] = [
    "#2a78d6", "#eb6834", "#1baf7a", "#eda100", "#e87ba4", "#008300",
];
const SERIES_DARK: [&str; 6] = [
    "#3987e5", "#d95926", "#199e70", "#c98500", "#d55181", "#0ca30c",
];
/// The weighting curve (dashed).
const CURVE_LIGHT: &str = "#6250d6";
const CURVE_DARK: &str = "#9085e9";

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    A,
    Bb,
    Luminaire,
    Template {
        id: String,
        name: String,
    },
    Item {
        id: String,
        name: String,
    },
    /// Loaded from disk; `None` = only its name (from a link).
    File {
        name: String,
        spd: Option<Spd>,
    },
}

/// The filter in front of a source.
#[derive(Clone, Debug, PartialEq)]
enum FilterSlot {
    /// An ideal filter (a template or the user's own edges).
    Ideal(IdealFilter),
    /// A measured transmittance; `trans` `None` = only its name (link).
    Measured {
        name: String,
        trans: Option<Transmittance>,
    },
}

/// The label of an ideal filter (template name when it is one).
fn ideal_label(t: &eulumdat_i18n::UiWeightingCompare, f: &IdealFilter) -> String {
    let template = FILTER_TEMPLATES
        .iter()
        .find(|(_, x)| x == f)
        .map(|(id, _)| *id);
    match (*f, template) {
        (IdealFilter::LongPass { cut_nm }, Some(id)) => {
            let tpl = match id {
                "yellow" => &t.filter_yellow,
                "orange" => &t.filter_orange,
                _ => &t.filter_red,
            };
            fill(tpl, &[("{cut}", num(cut_nm))])
        }
        (IdealFilter::LongPass { cut_nm }, None) => fill(&t.filter_lp, &[("{cut}", num(cut_nm))]),
        (IdealFilter::ShortPass { cut_nm }, _) => fill(&t.filter_sp, &[("{cut}", num(cut_nm))]),
        (IdealFilter::BandPass { from_nm, to_nm }, _) => fill(
            &t.filter_bp,
            &[("{from}", num(from_nm)), ("{to}", num(to_nm))],
        ),
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Slot {
    key: u32,
    /// Index into the series colours, fixed when the source is added.
    colour: usize,
    kind: Kind,
    filter: Option<FilterSlot>,
    shown: bool,
}

/// One row of the table, as computed.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    key: u32,
    colour: usize,
    name: String,
    origin: String,
    /// The spectrum after its filter.
    spd: Option<Spd>,
    result: Option<SourceRow>,
    dominant: Option<f64>,
    /// Why there is no result (file or item not here, filter not loaded,
    /// no light in the range).
    missing: Option<String>,
    filter_note: Option<String>,
    shown: bool,
    placeholder_file: bool,
    placeholder_filter: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Col {
    Source,
    RatioA,
    RatioBase,
    Ler,
    Below,
    Mid,
    Above,
    Peak,
    Dominant,
    DeltaPhi,
}

// ---------------------------------------------------------------------------
// Spectra from files and project items
// ---------------------------------------------------------------------------

fn spd_of(wl: &[f64], v: &[f64]) -> Option<Spd> {
    (wl.len() >= 2 && wl.len() == v.len() && v.iter().any(|x| *x > 0.0)).then(|| Spd::new(wl, v))
}

fn spd_from_points(text: &str) -> Option<Spd> {
    let input = parse_points(text).ok()?;
    let (wl, v): (Vec<f64>, Vec<f64>) = input.points.into_iter().unzip();
    spd_of(&wl, &v)
}

/// A spectrum from a file's text, by its name: .spdx (TM-27), ATLA / TM-33
/// (.xml / .json, the first emitter's spectrum), .spd / .csv, text in the
/// editor format. LDT / IES carry none.
fn spectrum_from_text(name: &str, text: &str) -> Option<Spd> {
    let lower = name.to_ascii_lowercase();
    if text.trim_start().starts_with(CUSTOM_MARK) {
        return spd_from_points(text);
    }
    if lower.ends_with(".spdx") {
        let d = eulumdat::atla::spdx::parse(text).ok()?;
        return spd_of(&d.wavelengths, &d.values);
    }
    if lower.ends_with(".xml") || lower.ends_with(".json") {
        let doc = eulumdat::atla::parse(text).ok()?;
        let s = doc
            .emitters
            .iter()
            .find_map(|e| e.spectral_distribution.clone())?;
        return spd_of(&s.wavelengths, &s.values);
    }
    if lower.ends_with(".spd") || lower.ends_with(".csv") || lower.ends_with(".txt") {
        if let Ok(s) = super::app::spectrum_from_file(name, text) {
            if let Some(spd) = spd_of(&s.wavelengths, &s.values) {
                return Some(spd);
            }
        }
        return spd_from_points(text);
    }
    None
}

/// The spectrum of a project item: the attached spectrum file, else the
/// item itself when it is a spectrum or an ATLA document with one.
fn item_spectrum(item: &crate::projects::ProjectItem) -> Option<Spd> {
    if let Some(att) = &item.spectrum {
        return spectrum_from_text(&att.name, &att.text);
    }
    spectrum_from_text(&item.name, &item.content)
}

/// Bundled templates with a spectrum (the Demo project's offer).
fn template_spectra() -> Vec<(String, String, Spd)> {
    use super::templates::{TemplateFormat, ALL_TEMPLATES};
    ALL_TEMPLATES
        .iter()
        .filter(|t| matches!(t.format, TemplateFormat::AtlaXml | TemplateFormat::AtlaJson))
        .filter_map(|t| {
            let content = eulumdat_wasm_templates::get_template_content(t.id)?;
            let name = format!(
                "{}.{}",
                t.id,
                if matches!(t.format, TemplateFormat::AtlaJson) {
                    "json"
                } else {
                    "xml"
                }
            );
            let spd = spectrum_from_text(&name, &content)?;
            Some((t.id.to_string(), t.name.to_string(), spd))
        })
        .collect()
}

/// A transmittance from a file: TM-27 .spdx (spectral quantity
/// transmittance) or text in the editor format.
fn filter_from_text(name: &str, text: &str) -> Result<Transmittance, Vec<CurveError>> {
    if name.to_ascii_lowercase().ends_with(".spdx") {
        if let Ok(d) = eulumdat::atla::spdx::parse(text) {
            return Transmittance::from_values(name, &d.wavelengths, &d.values)
                .map_err(|e| vec![e]);
        }
    }
    Transmittance::from_text(name, text)
}

fn dominant_nm(spd: &Spd) -> Option<f64> {
    let sd = eulumdat::atla::SpectralDistribution {
        wavelengths: spd.wavelengths().to_vec(),
        values: spd.values().to_vec(),
        units: eulumdat::atla::SpectralUnits::Relative,
        ..Default::default()
    };
    eulumdat::atla::colorimetry::analyze(&sd).dominant_wavelength_nm
}

fn enc(s: &str) -> String {
    js_sys::encode_uri_component(s)
        .as_string()
        .unwrap_or_default()
}

fn dec(s: &str) -> String {
    js_sys::decode_uri_component(s)
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| s.to_string())
}

/// Put `text` on the clipboard; `on_fail` gets it back when the browser
/// refuses (no permission, page not focused).
pub(crate) fn copy_text(text: String, on_fail: impl FnOnce(String) + 'static) {
    let Some(w) = web_sys::window() else {
        return;
    };
    let promise = w.navigator().clipboard().write_text(&text);
    wasm_bindgen_futures::spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(promise).await.is_err() {
            on_fail(text);
        }
    });
}

/// The first column of a row: the ratio to the curve's reference (A or
/// D65), or, for a curve without one, its first own value.
fn main_value(x: &SourceRow) -> Option<f64> {
    x.ratio_to_reference()
        .or_else(|| x.extras.first().map(|m| m.value))
}

/// The heading of that column, and the quantity name in the CSV.
fn main_heading(
    t: &eulumdat_i18n::UiWeightingCompare,
    tw: &eulumdat_i18n::UiWeighting,
    curve: Option<&WeightingCurve>,
) -> (String, String) {
    use eulumdat_spectrum::weighting::RatioReference;
    match curve.map(|c| c.reference()) {
        Some(RatioReference::D65) => (t.col_ratio_d65.clone(), "ratio_to_d65".into()),
        Some(RatioReference::None) => {
            let c = curve.unwrap();
            let probe = eulumdat_spectrum::weighting::extra_metrics(
                &Spd::new(&[550.0, 555.0, 560.0], &[0.0, 1.0, 0.0]),
                c,
            );
            match probe.first() {
                Some(m) if m.unit.is_empty() => (metric_label(tw, m.id), m.id.to_string()),
                Some(m) => (
                    format!("{} ({})", metric_label(tw, m.id), m.unit),
                    format!("{} {}", m.id, m.unit),
                ),
                None => ("–".into(), String::new()),
            }
        }
        _ => (t.col_ratio_a.clone(), "ratio_to_illuminant_a".into()),
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// ---------------------------------------------------------------------------
// Charts
// ---------------------------------------------------------------------------

struct ChartStyle {
    bg: &'static str,
    fg: &'static str,
    grid: &'static str,
    muted: &'static str,
    series: [&'static str; 6],
    curve: &'static str,
}

fn style(dark: bool) -> ChartStyle {
    if dark {
        ChartStyle {
            bg: "#0d1117",
            fg: "#e6edf3",
            grid: "#30363d",
            muted: "#8b949e",
            series: SERIES_DARK,
            curve: CURVE_DARK,
        }
    } else {
        ChartStyle {
            bg: "#ffffff",
            fg: "#1f2328",
            grid: "#d8dee4",
            muted: "#57606a",
            series: SERIES_LIGHT,
            curve: CURVE_LIGHT,
        }
    }
}

/// Frame of both charts: background, wavelength grid and ticks, y ticks
/// 0 / 0.5 / 1 on the left (and on the right when `right_label` is set),
/// the title, and the legend under the plot. Returns the SVG start and the
/// plot mapping.
struct Frame {
    left: f64,
    top: f64,
    pw: f64,
    ph: f64,
    lo: f64,
    hi: f64,
}

impl Frame {
    fn x(&self, nm: f64) -> f64 {
        self.left + (nm - self.lo) / (self.hi - self.lo) * self.pw
    }
    fn y(&self, v: f64) -> f64 {
        self.top + self.ph * (1.0 - v.clamp(0.0, 1.02))
    }
}

fn chart_start(
    title: &str,
    range: (f64, f64),
    legend: &[(String, &'static str, bool)],
    st: &ChartStyle,
    left_label: &str,
    right_label: Option<&str>,
) -> (String, Frame) {
    let w = 760.0;
    let (left, right, top) = (48.0, if right_label.is_some() { 48.0 } else { 16.0 }, 30.0);
    let ph = 220.0;
    let legend_rows = legend.len().div_ceil(2) as f64;
    let h = top + ph + 34.0 + legend_rows * 18.0 + 6.0;
    let f = Frame {
        left,
        top,
        pw: w - left - right,
        ph,
        lo: range.0,
        hi: range.1,
    };
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="100%" style="font-family:system-ui,-apple-system,sans-serif;font-size:11px"><rect width="{w}" height="{h}" fill="{bg}"/><text x="{left}" y="18" fill="{fg}" font-size="12.5" font-weight="600">{title}</text>"#,
        bg = st.bg,
        fg = st.fg,
        title = html_escape(title)
    );
    let mut tick = (range.0 / 50.0).ceil() * 50.0;
    while tick <= range.1 + 1e-9 {
        svg.push_str(&format!(
            r#"<line x1="{0:.1}" y1="{1:.1}" x2="{0:.1}" y2="{2:.1}" stroke="{g}" stroke-width="0.6"/><text x="{0:.1}" y="{3:.1}" fill="{m}" text-anchor="middle">{tick}</text>"#,
            f.x(tick),
            top,
            top + ph,
            top + ph + 15.0,
            g = st.grid,
            m = st.muted
        ));
        tick += 50.0;
    }
    svg.push_str(&format!(
        r#"<text x="{:.1}" y="{:.1}" fill="{}" text-anchor="end">nm</text>"#,
        left + f.pw,
        top + ph + 28.0,
        st.muted
    ));
    for v in [0.0, 0.5, 1.0] {
        let y = f.y(v);
        svg.push_str(&format!(
            r#"<line x1="{left}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{}" stroke-width="0.6"/><text x="{:.1}" y="{:.1}" fill="{}" text-anchor="end">{v}</text>"#,
            left + f.pw,
            st.grid,
            left - 5.0,
            y + 4.0,
            st.muted
        ));
        if right_label.is_some() {
            svg.push_str(&format!(
                r#"<text x="{:.1}" y="{:.1}" fill="{}">{v}</text>"#,
                left + f.pw + 5.0,
                y + 4.0,
                st.muted
            ));
        }
    }
    svg.push_str(&format!(
        r#"<text transform="translate(12,{:.1}) rotate(-90)" fill="{}" text-anchor="middle">{}</text>"#,
        top + ph / 2.0,
        st.muted,
        html_escape(left_label)
    ));
    if let Some(r) = right_label {
        svg.push_str(&format!(
            r#"<text transform="translate({:.1},{:.1}) rotate(90)" fill="{}" text-anchor="middle">{}</text>"#,
            w - 10.0,
            top + ph / 2.0,
            st.curve,
            html_escape(r)
        ));
    }
    // legend: two columns under the plot
    for (i, (label, colour, dashed)) in legend.iter().enumerate() {
        let col = (i % 2) as f64;
        let row = (i / 2) as f64;
        let lx = left + col * (f.pw / 2.0);
        let ly = top + ph + 40.0 + row * 18.0;
        let dash = if *dashed {
            r#" stroke-dasharray="5 3""#
        } else {
            ""
        };
        // the label fits its column (11 px text ≈ 6.4 px per character); the
        // full name stays as the hover title
        let max_chars = ((f.pw / 2.0 - 30.0) / 6.4).max(8.0) as usize;
        let mut text = label.clone();
        if text.chars().count() > max_chars {
            text = text.chars().take(max_chars - 1).collect::<String>() + "…";
        }
        svg.push_str(&format!(
            r#"<line x1="{lx:.1}" y1="{0:.1}" x2="{1:.1}" y2="{0:.1}" stroke="{colour}" stroke-width="2.5"{dash}/><text x="{2:.1}" y="{3:.1}" fill="{4}"><title>{6}</title>{5}</text>"#,
            ly - 4.0,
            lx + 18.0,
            lx + 24.0,
            ly,
            st.fg,
            html_escape(&text),
            html_escape(label)
        ));
    }
    (svg, f)
}

fn grid_nm(range: (f64, f64)) -> Vec<f64> {
    (0..=(range.1 - range.0).round() as usize)
        .map(|i| range.0 + i as f64)
        .collect()
}

fn polyline(f: &Frame, nm: &[f64], v: &[f64]) -> String {
    let mut d = String::new();
    for (i, (l, val)) in nm.iter().zip(v).enumerate() {
        d.push_str(&format!(
            "{}{:.1},{:.1}",
            if i == 0 { "M" } else { " L" },
            f.x(*l),
            f.y(*val)
        ));
    }
    d
}

/// Every shown spectrum normalised to its peak, and the weighting curve on
/// the same 0–1 scale (right axis, dashed).
fn spectra_svg(
    rows: &[Row],
    curve: &WeightingCurve,
    curve_label: &str,
    dark: bool,
    t: &eulumdat_i18n::UiWeightingCompare,
) -> String {
    let st = style(dark);
    let range = compared_range(curve);
    let nm = grid_nm(range);
    let shown: Vec<&Row> = rows.iter().filter(|r| r.shown && r.spd.is_some()).collect();
    let mut legend: Vec<(String, &'static str, bool)> = shown
        .iter()
        .map(|r| (r.name.clone(), st.series[r.colour % 6], false))
        .collect();
    legend.push((curve_label.to_string(), st.curve, true));
    let (mut svg, f) = chart_start(
        &t.chart_spectra,
        range,
        &legend,
        &st,
        &t.axis_relative,
        Some(&t.axis_curve),
    );
    for r in &shown {
        let spd = r.spd.as_ref().unwrap();
        let v: Vec<f64> = nm.iter().map(|l| spd.value_at(*l)).collect();
        let peak = v.iter().copied().fold(0.0_f64, f64::max);
        if peak <= 0.0 {
            continue;
        }
        let v: Vec<f64> = v.iter().map(|x| x / peak).collect();
        svg.push_str(&format!(
            r#"<path d="{}" fill="none" stroke="{}" stroke-width="2" stroke-linejoin="round"><title>{}</title></path>"#,
            polyline(&f, &nm, &v),
            st.series[r.colour % 6],
            html_escape(&r.name)
        ));
    }
    let c: Vec<f64> = nm.iter().map(|l| curve.value_at(*l)).collect();
    svg.push_str(&format!(
        r#"<path d="{}" fill="none" stroke="{}" stroke-width="2" stroke-dasharray="5 3"><title>{}</title></path>"#,
        polyline(&f, &nm, &c),
        st.curve,
        html_escape(&curve.name)
    ));
    svg.push_str(&format!(
        r#"<line x1="{0:.1}" y1="{1:.1}" x2="{2:.1}" y2="{1:.1}" stroke="{3}" stroke-width="0.8"/></svg>"#,
        f.left,
        f.top + f.ph,
        f.left + f.pw,
        st.fg
    ));
    svg
}

/// Every shown spectrum at the same illuminance times the curve: the areas
/// compare like the doses per lux (one scale for all, the largest = 1).
fn weighted_svg(
    rows: &[Row],
    curve: &WeightingCurve,
    dark: bool,
    t: &eulumdat_i18n::UiWeightingCompare,
) -> String {
    let st = style(dark);
    let range = compared_range(curve);
    let nm = grid_nm(range);
    let series: Vec<(&Row, Vec<f64>)> = rows
        .iter()
        .filter(|r| r.shown)
        .filter_map(|r| {
            let eq = at_equal_illuminance(r.spd.as_ref()?, curve)?;
            let v: Vec<f64> = nm
                .iter()
                .map(|l| eq.value_at(*l) * curve.dose_weight(*l))
                .collect();
            Some((r, v))
        })
        .collect();
    let top = series
        .iter()
        .flat_map(|(_, v)| v.iter().copied())
        .fold(0.0_f64, f64::max)
        .max(1e-30);
    let legend: Vec<(String, &'static str, bool)> = series
        .iter()
        .map(|(r, _)| (r.name.clone(), st.series[r.colour % 6], false))
        .collect();
    let (mut svg, f) = chart_start(
        &t.chart_weighted,
        range,
        &legend,
        &st,
        &t.axis_relative,
        None,
    );
    for (r, v) in &series {
        let v: Vec<f64> = v.iter().map(|x| x / top).collect();
        let colour = st.series[r.colour % 6];
        let line = polyline(&f, &nm, &v);
        svg.push_str(&format!(
            r#"<path d="{line} L{:.1},{:.1} L{:.1},{:.1} Z" fill="{colour}" opacity="0.16"/><path d="{line}" fill="none" stroke="{colour}" stroke-width="2" stroke-linejoin="round"><title>{}</title></path>"#,
            f.x(range.1),
            f.y(0.0),
            f.x(range.0),
            f.y(0.0),
            html_escape(&r.name)
        ));
    }
    svg.push_str(&format!(
        r#"<line x1="{0:.1}" y1="{1:.1}" x2="{2:.1}" y2="{1:.1}" stroke="{3}" stroke-width="0.8"/></svg>"#,
        f.left,
        f.top + f.ph,
        f.left + f.pw,
        st.fg
    ));
    svg
}

// ---------------------------------------------------------------------------
// Link
// ---------------------------------------------------------------------------

/// The link keys of a comparison, once per page load.
fn link_state() -> Option<Vec<(String, String)>> {
    static APPLIED: AtomicBool = AtomicBool::new(false);
    let pairs = use_context::<super::app::RtLinkParams>()?.0.get_value();
    if !pairs.iter().any(|(k, _)| k == "wsrc" || k == "wcurve") {
        return None;
    }
    if APPLIED.swap(true, Ordering::Relaxed) {
        return None;
    }
    Some(pairs)
}

/// A link token of a slot: `a`, `bb`, `bblp`, `lum`, `tpl:<id>`,
/// `item:<id>:<name>`, `file:<name>`, each with `~<filter name>` when it
/// has a filter (names percent-encoded).
fn slot_token(s: &Slot) -> String {
    let base = match &s.kind {
        Kind::A => "a".to_string(),
        Kind::Bb => "bb".to_string(),
        Kind::Luminaire => "lum".to_string(),
        Kind::Template { id, .. } => format!("tpl:{id}"),
        Kind::Item { id, name } => format!("item:{id}:{}", enc(name)),
        Kind::File { name, .. } => format!("file:{}", enc(name)),
    };
    match &s.filter {
        Some(FilterSlot::Ideal(f)) => format!("{base}~ideal:{}", f.token()),
        Some(FilterSlot::Measured { name, .. }) => format!("{base}~{}", enc(name)),
        None => base,
    }
}

/// A slot from its link token; `legacy_cut` is the old `wcut=` of a `bblp`
/// token (the blackbody behind an ideal long-pass, now a filter like any).
fn slot_from_token(token: &str, key: u32, colour: usize, legacy_cut: f64) -> Option<Slot> {
    let (src, filter) = match token.split_once('~') {
        Some((a, b)) => (a, Some(dec(b))),
        None => (token, None),
    };
    let mut filter =
        filter.map(
            |f| match f.strip_prefix("ideal:").and_then(IdealFilter::from_token) {
                Some(ideal) => FilterSlot::Ideal(ideal),
                None => FilterSlot::Measured {
                    name: f,
                    trans: None,
                },
            },
        );
    let kind = match src {
        "a" => Kind::A,
        "bb" => Kind::Bb,
        "bblp" => {
            filter = Some(FilterSlot::Ideal(IdealFilter::LongPass {
                cut_nm: legacy_cut,
            }));
            Kind::Bb
        }
        "lum" => Kind::Luminaire,
        _ => {
            let (k, rest) = src.split_once(':')?;
            match k {
                "tpl" => Kind::Template {
                    id: rest.to_string(),
                    name: rest.to_string(),
                },
                "item" => {
                    let (id, name) = rest.split_once(':').unwrap_or((rest, rest));
                    Kind::Item {
                        id: id.to_string(),
                        name: dec(name),
                    }
                }
                "file" => Kind::File {
                    name: dec(rest),
                    spd: None,
                },
                _ => return None,
            }
        }
    };
    Some(Slot {
        key,
        colour,
        kind,
        filter,
        shown: true,
    })
}

// ---------------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------------

/// The table rows for the slots: names and notes in the language of `t`,
/// numbers for `observer` (the view's memo and the PDF report, which may
/// be in another language).
#[allow(clippy::too_many_arguments)]
fn build_rows(
    slots: &[Slot],
    t: &eulumdat_i18n::UiWeightingCompare,
    k: f64,
    lum: Option<Spd>,
    lum_name: &str,
    curve: Option<&WeightingCurve>,
    observer: eulumdat_spectrum::observer::Observer,
    templates: &[(String, String, Spd)],
) -> Vec<Row> {
    let range = curve.map(compared_range).unwrap_or((380.0, 780.0));
    slots
        .iter()
        .map(|s| {
            let k_txt = format!("{k:.0}");
            let builtin = t.origin_builtin.clone();
            let (mut name, origin, base, mut missing, placeholder_file) = match &s.kind {
                Kind::A => (
                    t.src_a.clone(),
                    builtin,
                    Some(Reference::IlluminantA.spectrum()),
                    None,
                    false,
                ),
                Kind::Bb => (
                    fill(&t.src_bb, &[("{t}", k_txt)]),
                    builtin,
                    Some(Reference::Blackbody { kelvin: k }.spectrum()),
                    None,
                    false,
                ),
                Kind::Luminaire => (
                    fill(&t.src_luminaire, &[("{name}", lum_name.to_string())]),
                    t.origin_luminaire.clone(),
                    lum.clone(),
                    None,
                    false,
                ),
                Kind::Template { id, name } => {
                    let found = templates.iter().find(|(i, _, _)| i == id).cloned();
                    (
                        found.as_ref().map(|f| f.1.clone()).unwrap_or(name.clone()),
                        t.origin_template.clone(),
                        found.map(|f| f.2),
                        None,
                        false,
                    )
                }
                Kind::Item { id, name } => {
                    let item = super::projects_ui::ctx().and_then(|p| p.item(id));
                    let custom = item
                        .as_ref()
                        .is_some_and(|i| i.content.trim_start().starts_with(CUSTOM_MARK));
                    let spd = item.as_ref().and_then(item_spectrum);
                    let miss = item
                        .is_none()
                        .then(|| fill(&t.placeholder_item, &[("{name}", name.clone())]));
                    (
                        item.map(|i| i.name).unwrap_or(name.clone()),
                        if custom {
                            t.origin_custom.clone()
                        } else {
                            t.origin_project.clone()
                        },
                        spd,
                        miss,
                        false,
                    )
                }
                Kind::File { name, spd } => (
                    name.clone(),
                    fill(&t.origin_file, &[("{name}", name.clone())]),
                    spd.clone(),
                    spd.is_none()
                        .then(|| fill(&t.placeholder_file, &[("{name}", name.clone())])),
                    spd.is_none(),
                ),
            };
            let mut filter_note = None;
            let mut placeholder_filter = false;
            let spd = match (&s.filter, base) {
                (None, b) => b,
                (Some(FilterSlot::Ideal(f)), b) => {
                    name = fill(
                        &t.behind,
                        &[("{source}", name), ("{filter}", ideal_label(t, f))],
                    );
                    filter_note = Some(t.filter_ideal_note.clone());
                    b.map(|b| f.apply(&b))
                }
                (
                    Some(FilterSlot::Measured {
                        name: f_name,
                        trans,
                    }),
                    b,
                ) => {
                    name = fill(
                        &t.behind,
                        &[("{source}", name), ("{filter}", f_name.clone())],
                    );
                    match trans {
                        Some(tr) => {
                            filter_note = Some(format!(
                                "{} {}",
                                if tr.percent {
                                    &t.filter_percent
                                } else {
                                    &t.filter_fraction
                                },
                                fill(
                                    &t.filter_outside,
                                    &[("{from}", num(tr.range_nm.0)), ("{to}", num(tr.range_nm.1))]
                                )
                            ));
                            b.map(|b| tr.apply(&b))
                        }
                        None => {
                            placeholder_filter = true;
                            let f_msg = fill(&t.placeholder_filter, &[("{name}", f_name.clone())]);
                            missing = Some(match missing.take() {
                                Some(m) => format!("{m} · {f_msg}"),
                                None => f_msg,
                            });
                            None
                        }
                    }
                }
            };
            let result = match (&spd, &curve) {
                (Some(sp), Some(cv)) => source_row_with(sp, cv, observer),
                _ => None,
            };
            if spd.is_some() && result.is_none() && missing.is_none() {
                missing = Some(fill(
                    &t.no_light,
                    &[("{from}", num(range.0)), ("{to}", num(range.1))],
                ));
            }
            let dominant = spd.as_ref().and_then(dominant_nm);
            Row {
                key: s.key,
                colour: s.colour,
                name,
                origin,
                spd,
                result,
                dominant,
                missing,
                filter_note,
                shown: s.shown,
                placeholder_file,
                placeholder_filter,
            }
        })
        .collect()
}

/// The "Compare sources" report as Typst source, and its file name. The
/// rows are built again in the report's language (`loc`), in the order of
/// `order` (the table's sorting).
#[allow(clippy::too_many_arguments)]
fn compare_report(
    loc: &eulumdat_i18n::Locale,
    slots: &[Slot],
    order: &[u32],
    baseline: Option<u32>,
    kelvin: f64,
    lum: Option<Spd>,
    lum_name: &str,
    curve: &WeightingCurve,
    curve_id: &str,
    observer: eulumdat_spectrum::observer::Observer,
    templates: &[(String, String, Spd)],
) -> (String, String) {
    use super::weighting_pdf as pdf;
    use eulumdat_spectrum::weighting::RatioReference;
    use eulumdat_typst::{Block, Field};
    let t = &loc.ui.weighting_compare;
    let tw = &loc.ui.weighting;
    let to = &loc.ui.observer;
    let v10 = observer != eulumdat_spectrum::observer::Observer::V2;
    let rows = build_rows(
        slots,
        t,
        kelvin,
        lum,
        lum_name,
        Some(curve),
        observer,
        templates,
    );
    let mut ordered: Vec<&Row> = order
        .iter()
        .filter_map(|k| rows.iter().find(|r| r.key == *k))
        .collect();
    for r in &rows {
        if !order.contains(&r.key) {
            ordered.push(r);
        }
    }
    let base_row = baseline.and_then(|b| rows.iter().find(|r| r.key == b));
    let base = base_row
        .and_then(|r| r.result.as_ref())
        .map(SourceRow::ratio_to_a);
    let range = compared_range(curve);
    let dash = || "–".to_string();
    let pct = |x: f64| format!("{:.0} %", x * 100.0);

    let mut b = pdf::curve_blocks(tw, curve);
    b.push(Block::Heading(tw.report_sources.clone()));
    let mut fields = vec![Field::new(
        to.setting.clone(),
        if v10 { to.v10.clone() } else { to.v2.clone() },
    )];
    if let Some(r) = base_row {
        fields.push(Field::new(t.col_baseline.clone(), r.name.clone()));
    }
    b.push(Block::Fields(fields));
    b.push(Block::Note(fill(
        &tw.compared_range,
        &[("{from}", num(range.0)), ("{to}", num(range.1))],
    )));
    let header = vec![
        t.col_source.clone(),
        main_heading(t, tw, Some(curve)).0,
        t.col_ratio_base.clone(),
        fill(
            &t.col_ler,
            &[("{from}", num(range.0)), ("{to}", num(range.1))],
        ),
        t.col_below.clone(),
        t.col_mid.clone(),
        t.col_above.clone(),
        t.col_peak.clone(),
        t.col_dominant.clone(),
        to.col_delta.clone(),
    ];
    let table_rows: Vec<Vec<String>> = ordered
        .iter()
        .map(|r| {
            let res = r.result.as_ref();
            let is_ratio = res.is_some_and(|x| x.ratio_to_reference().is_some());
            let main = res
                .and_then(main_value)
                .map(|v| {
                    if is_ratio {
                        ratio_text(v)
                    } else {
                        metric_value(&eulumdat_spectrum::weighting::ExtraMetric {
                            id: "",
                            value: v,
                            unit: "",
                        })
                    }
                })
                .unwrap_or_else(dash);
            let mut source = vec![r.name.clone(), r.origin.clone()];
            source.extend(r.filter_note.clone());
            source.extend(r.missing.clone());
            let shares = res.map(|x| x.dose.shares);
            vec![
                source.join("\n"),
                main,
                res.and_then(|x| relative_to(x.ratio_to_a(), base?))
                    .map(ratio_text)
                    .unwrap_or_else(dash),
                res.map(|x| format!("{:.0}", x.ler_lm_per_w))
                    .unwrap_or_else(dash),
                shares.map(|s| pct(s[0])).unwrap_or_else(dash),
                shares.map(|s| pct(s[1])).unwrap_or_else(dash),
                shares.map(|s| pct(s[2])).unwrap_or_else(dash),
                res.map(|x| format!("{:.0}", x.peak_nm))
                    .unwrap_or_else(dash),
                r.dominant.map(|d| format!("{d:.0}")).unwrap_or_else(dash),
                res.and_then(|x| x.delta_phi)
                    .map(|d| format!("{d:.2} %"))
                    .unwrap_or_else(dash),
            ]
        })
        .collect();
    b.push(Block::Table {
        header,
        rows: table_rows,
    });
    for r in &ordered {
        if let Some(nm) = r
            .result
            .as_ref()
            .and_then(|x| x.dose.truncated_below().or(x.dose.truncated_above()))
        {
            b.push(Block::Warning(format!(
                "{}: {}",
                r.name,
                fill(&tw.truncated, &[("{nm}", num(nm))])
            )));
        }
    }
    if v10 {
        b.push(Block::Note(format!("{} · {}", to.v10, to.der_note)));
    }
    let curve_name = preset_name(tw, curve);
    b.push(Block::Chart(spectra_svg(
        &rows,
        curve,
        &curve_name,
        false,
        t,
    )));
    b.push(Block::Chart(weighted_svg(&rows, curve, false, t)));
    b.push(Block::Heading(tw.report_notes.clone()));
    b.push(Block::Paragraph(t.note_fixed.clone()));

    let report = eulumdat_typst::WeightingReport {
        title: t.title.clone(),
        subtitle: curve_name,
        date: pdf::today(),
        lang: loc.meta.code.clone(),
        blocks: b,
        references_title: tw.report_references.clone(),
        references: pdf::references(
            tw,
            curve,
            pdf::Needs {
                illuminant_a: curve.reference() == RatioReference::IlluminantA
                    || slots.iter().any(|s| matches!(s.kind, Kind::A)),
                d65: curve.reference() == RatioReference::D65,
                blackbody: slots.iter().any(|s| matches!(s.kind, Kind::Bb)),
                // the δΦv column: observer comparison of Fryc et al. 2026
                observer_10: true,
            },
        ),
        footer: pdf::footer(tw),
    };
    let file = format!("weighting_comparison_{}.pdf", pdf::file_part(curve_id));
    (eulumdat_typst::generate_weighting_report(&report), file)
}

#[component]
pub fn WeightingCompare(
    spectrum: Signal<Option<ViewSpectrum>>,
    luminaire_name: Signal<String>,
    dark: Memo<bool>,
    /// "Compare sources" is shown: the comparison goes into the address bar.
    active: Signal<bool>,
) -> impl IntoView {
    let locale = use_locale();
    let l = move || locale.get().ui.weighting_compare.clone();

    let builtins = StoredValue::new(builtin_curves());
    let first_builtin = "builtin:ppix".to_string();
    let templates = StoredValue::new(None::<Vec<(String, String, Spd)>>);
    let templates_list = move || {
        if templates.with_value(|t| t.is_none()) {
            templates.set_value(Some(template_spectra()));
        }
        templates.with_value(|t| t.clone().unwrap_or_default())
    };

    // the comparison: from a link, else illuminant A and the luminaire
    let next_key = StoredValue::new(0u32);
    let new_key = move || {
        let k = next_key.get_value();
        next_key.set_value(k + 1);
        k
    };
    let link = link_state();
    let get = |k: &str| {
        link.as_ref()
            .and_then(|p| p.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()))
    };
    let kelvin = RwSignal::new(
        get("wbb")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(BLACKBODY_DEFAULT_K)
            .clamp(BLACKBODY_RANGE_K.0, BLACKBODY_RANGE_K.1),
    );
    // only for old links (`bblp` + `wcut`): the cut-off is the filter's now
    let legacy_cut = get("wcut")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(LONG_PASS_DEFAULT_NM)
        .clamp(LONG_PASS_RANGE_NM.0, LONG_PASS_RANGE_NM.1);
    let curve_choice = RwSignal::new(match get("wcurve") {
        Some(c) if c == "draft" => "draft".to_string(),
        Some(c) if c.starts_with("saved:") => c,
        Some(c) => {
            let id = c.strip_prefix("builtin:").unwrap_or(&c).to_string();
            eulumdat_spectrum::weighting::builtin_curve(&id)
                .and_then(|b| b.meta("id").map(|i| format!("builtin:{i}")))
                .unwrap_or(first_builtin.clone())
        }
        None => first_builtin.clone(),
    });
    let initial: Vec<Slot> = match get("wsrc") {
        Some(list) => list
            .split(',')
            .filter(|t| !t.is_empty())
            .take(MAX_SOURCES)
            .enumerate()
            .filter_map(|(i, t)| slot_from_token(t, new_key(), i, legacy_cut))
            .collect(),
        None => {
            let mut v = vec![Slot {
                key: new_key(),
                colour: 0,
                kind: Kind::A,
                filter: None,
                shown: true,
            }];
            let measured = spectrum
                .get_untracked()
                .is_some_and(|(_, _, o)| o == SpectrumOrigin::Measured);
            v.push(Slot {
                key: new_key(),
                colour: 1,
                kind: if measured { Kind::Luminaire } else { Kind::Bb },
                // without a measured spectrum: the incandescent lamp behind
                // a yellow filter
                filter: (!measured).then(|| FilterSlot::Ideal(FILTER_TEMPLATES[0].1)),
                shown: true,
            });
            v
        }
    };
    let base_index = get("wbase")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let baseline = RwSignal::new(initial.get(base_index).or(initial.first()).map(|s| s.key));
    let slots = RwSignal::new(initial);
    let sort = RwSignal::new(None::<(Col, bool)>);
    let status = RwSignal::new(None::<String>);

    let curve = Memo::new(move |_| -> Option<WeightingCurve> {
        let c = curve_choice.get();
        if let Some(id) = c.strip_prefix("builtin:") {
            builtins.with_value(|b| b.iter().find(|x| x.meta("id") == Some(id)).cloned())
        } else if let Some(n) = c.strip_prefix("saved:") {
            load_saved()
                .into_iter()
                .find(|s| s.name == n)
                .and_then(|s| WeightingCurve::from_text(&s.name, &s.text).ok())
        } else {
            let draft = load_draft()?;
            WeightingCurve::from_text(&l().curve_draft, &draft).ok()
        }
    });
    let luminaire_spd = Memo::new(move |_| {
        spectrum
            .get()
            .filter(|(_, _, o)| *o == SpectrumOrigin::Measured)
            .and_then(|(w, v, _)| spd_of(&w, &v))
    });
    // project spectra (Demo: templates with a spectrum); tracked on the project
    let project_spectra = Memo::new(move |_| -> Vec<(String, String)> {
        let Some(p) = super::projects_ui::ctx() else {
            return Vec::new();
        };
        if p.is_demo() {
            return Vec::new();
        }
        p.with_current(|proj| {
            proj.luminaires()
                .filter(|i| item_spectrum(i).is_some())
                .map(|i| (i.id.clone(), i.name.clone()))
                .collect()
        })
        .unwrap_or_default()
    });

    // dose per lux, LER and per-lumen values follow the photometric observer
    let observer = super::observer_ui::use_observer();
    let rows = Memo::new(move |_| -> Vec<Row> {
        let _ = project_spectra.get();
        let slots = slots.get();
        // templates are read only when a row needs them
        let templates = if slots
            .iter()
            .any(|s| matches!(s.kind, Kind::Template { .. }))
        {
            templates_list()
        } else {
            Vec::new()
        };
        build_rows(
            &slots,
            &l(),
            kelvin.get(),
            luminaire_spd.get(),
            &luminaire_name.get(),
            curve.get().as_ref(),
            observer.get(),
            &templates,
        )
    });
    // the baseline row's ratio (its own row: 1)
    let base_ratio = Memo::new(move |_| {
        let b = baseline.get()?;
        rows.with(|r| {
            r.iter()
                .find(|x| x.key == b)?
                .result
                .as_ref()
                .map(SourceRow::ratio_to_a)
        })
    });
    let value = move |r: &Row, col: Col, base: Option<f64>| -> Option<f64> {
        let x = r.result.as_ref()?;
        Some(match col {
            Col::Source => return None,
            Col::RatioA => main_value(x)?,
            Col::RatioBase => relative_to(x.ratio_to_a(), base?)?,
            Col::Ler => x.ler_lm_per_w,
            Col::Below => x.dose.shares[0],
            Col::Mid => x.dose.shares[1],
            Col::Above => x.dose.shares[2],
            Col::Peak => x.peak_nm,
            Col::Dominant => r.dominant?,
            Col::DeltaPhi => x.delta_phi?,
        })
    };
    let sorted = Memo::new(move |_| {
        let mut v = rows.get();
        let base = base_ratio.get();
        if let Some((col, desc)) = sort.get() {
            v.sort_by(|a, b| {
                let ord = if col == Col::Source {
                    a.name.to_lowercase().cmp(&b.name.to_lowercase())
                } else {
                    match (value(a, col, base), value(b, col, base)) {
                        (Some(x), Some(y)) => x.total_cmp(&y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    }
                };
                if desc {
                    ord.reverse()
                } else {
                    ord
                }
            });
        }
        v
    });

    // adding, removing, filling placeholders
    let add_slot = move |kind: Kind| {
        slots.update(|v| {
            if v.len() >= MAX_SOURCES {
                return;
            }
            let used: Vec<usize> = v.iter().map(|s| s.colour).collect();
            let colour = (0..6).find(|c| !used.contains(c)).unwrap_or(v.len() % 6);
            v.push(Slot {
                key: new_key(),
                colour,
                kind,
                filter: None,
                shown: true,
            });
        });
        if baseline.get_untracked().is_none() {
            baseline.set(slots.with_untracked(|v| v.first().map(|s| s.key)));
        }
    };
    let remove_slot = move |key: u32| {
        slots.update(|v| v.retain(|s| s.key != key));
        if baseline.get_untracked() == Some(key) {
            baseline.set(slots.with_untracked(|v| v.first().map(|s| s.key)));
        }
    };
    let file_input: NodeRef<leptos::html::Input> = NodeRef::new();
    // None: a new source; Some(key): the placeholder of that row
    let file_target = StoredValue::new(None::<u32>);
    let on_file = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return;
        };
        input.set_value("");
        let name = file.name();
        let target = file_target.get_value();
        file_target.set_value(None);
        let not_found = l().not_spectrum;
        wasm_bindgen_futures::spawn_local(async move {
            let Ok(text) = gloo_file::futures::read_as_text(&file.into()).await else {
                return;
            };
            match spectrum_from_text(&name, &text) {
                Some(spd) => {
                    let kind = Kind::File {
                        name: name.clone(),
                        spd: Some(spd),
                    };
                    match target {
                        Some(key) => slots.update(|v| {
                            if let Some(s) = v.iter_mut().find(|s| s.key == key) {
                                s.kind = kind;
                            }
                        }),
                        None => add_slot(kind),
                    }
                    status.set(None);
                }
                None => status.set(Some(fill(&not_found, &[("{name}", name)]))),
            }
        });
    };
    let open_file_picker = move |target: Option<u32>| {
        file_target.set_value(target);
        if let Some(el) = file_input.get_untracked() {
            el.click();
        }
    };

    // typing a spectrum
    let paste_open = RwSignal::new(false);
    let on_add = move |ev: leptos::ev::Event| {
        let v = event_target_value(&ev);
        let select: web_sys::HtmlSelectElement = event_target(&ev);
        select.set_value("");
        match v.as_str() {
            "a" => add_slot(Kind::A),
            "bb" => add_slot(Kind::Bb),
            "lum" => add_slot(Kind::Luminaire),
            "file" => open_file_picker(None),
            "paste" => paste_open.set(true),
            other => {
                if let Some(id) = other.strip_prefix("tpl:") {
                    let name = templates_list()
                        .into_iter()
                        .find(|(i, _, _)| i == id)
                        .map(|t| t.1)
                        .unwrap_or_default();
                    add_slot(Kind::Template {
                        id: id.to_string(),
                        name,
                    });
                } else if let Some(id) = other.strip_prefix("item:") {
                    let name = project_spectra
                        .get_untracked()
                        .into_iter()
                        .find(|(i, _)| i == id)
                        .map(|x| x.1)
                        .unwrap_or_default();
                    add_slot(Kind::Item {
                        id: id.to_string(),
                        name,
                    });
                }
            }
        }
    };

    let paste_name = RwSignal::new(String::new());
    let paste_text = RwSignal::new(String::new());
    let paste_errors = Memo::new(move |_| {
        let t = paste_text.get();
        if t.trim().is_empty() {
            return Vec::new();
        }
        match parse_points(&t) {
            Ok(i) if i.points.len() >= 2 => Vec::new(),
            Ok(i) => vec![CurveError {
                line: None,
                problem: eulumdat_spectrum::weighting::CurveProblem::TooFewPoints {
                    found: i.points.len(),
                    needed: 2,
                },
            }],
            Err(e) => e,
        }
    });
    let add_pasted = move |_| {
        let text = paste_text.get_untracked();
        if text.trim().is_empty() || !paste_errors.get_untracked().is_empty() {
            return;
        }
        let name = {
            let n = paste_name.get_untracked().trim().to_string();
            if n.is_empty() {
                l().origin_custom
            } else {
                n
            }
        };
        let Some(ctx) = super::projects_ui::ctx() else {
            return;
        };
        let content = format!("{CUSTOM_MARK}\n# name: {name}\n{}\n", text.trim());
        let file = format!("{name}.spd");
        let id = ctx.add_kept(&file, content, crate::projects::ItemKind::Luminaire);
        add_slot(Kind::Item { id, name: file });
        paste_open.set(false);
        paste_text.set(String::new());
        paste_name.set(String::new());
    };

    // the filter panel of one row
    let filter_for = RwSignal::new(None::<u32>);
    // "yellow" | "orange" | "red" | "lp" | "sp" | "bp" | "measured"
    let filter_kind = RwSignal::new("yellow".to_string());
    let filter_a = RwSignal::new(500.0_f64);
    let filter_b = RwSignal::new(600.0_f64);
    let filter_text = RwSignal::new(String::new());
    let filter_name = RwSignal::new(String::new());
    let filter_input: NodeRef<leptos::html::Input> = NodeRef::new();
    let filter_parsed = Memo::new(move |_| {
        let t = filter_text.get();
        (!t.trim().is_empty()).then(|| filter_from_text(&filter_name.get(), &t))
    });
    let on_filter_file = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return;
        };
        input.set_value("");
        let name = file.name();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(text) = gloo_file::futures::read_as_text(&file.into()).await {
                filter_name.set(name);
                filter_text.set(text);
            }
        });
    };
    // the ideal filter the panel describes (None: a measured one)
    let ideal_choice = move || -> Option<IdealFilter> {
        let (a, b) = (filter_a.get(), filter_b.get());
        match filter_kind.get().as_str() {
            "measured" => None,
            "lp" => Some(IdealFilter::LongPass { cut_nm: a }),
            "sp" => Some(IdealFilter::ShortPass { cut_nm: a }),
            "bp" => Some(IdealFilter::BandPass {
                from_nm: a.min(b),
                to_nm: a.max(b),
            }),
            id => FILTER_TEMPLATES
                .iter()
                .find(|(x, _)| *x == id)
                .map(|(_, f)| *f),
        }
    };
    let apply_filter = move |_| {
        let Some(key) = filter_for.get_untracked() else {
            return;
        };
        if let Some(f) = ideal_choice() {
            slots.update(|v| {
                if let Some(s) = v.iter_mut().find(|s| s.key == key) {
                    s.filter = Some(FilterSlot::Ideal(f));
                }
            });
            filter_for.set(None);
            return;
        }
        let Some(Ok(tr)) = filter_parsed.get_untracked() else {
            return;
        };
        let name = {
            let n = filter_name.get_untracked();
            if n.trim().is_empty() {
                "filter".to_string()
            } else {
                n
            }
        };
        slots.update(|v| {
            if let Some(s) = v.iter_mut().find(|s| s.key == key) {
                s.filter = Some(FilterSlot::Measured {
                    name,
                    trans: Some(tr),
                });
            }
        });
        filter_for.set(None);
        filter_text.set(String::new());
        filter_name.set(String::new());
    };

    // exports and the link
    let curve_id = move || {
        let c = curve_choice.get_untracked();
        c.strip_prefix("builtin:").map(str::to_string).unwrap_or(c)
    };
    let export_csv = move |_| {
        let Some(cv) = curve.get_untracked() else {
            return;
        };
        let range = compared_range(&cv);
        let base = base_ratio.get_untracked();
        let base_name = baseline
            .get_untracked()
            .and_then(|b| {
                rows.with_untracked(|r| r.iter().find(|x| x.key == b).map(|x| x.name.clone()))
            })
            .unwrap_or_default();
        let quantity = main_heading(&l(), &locale.get_untracked().ui.weighting, Some(&cv)).1;
        let mut out = String::from(
            "source,origin,value,quantity,ratio_to_baseline,baseline,ler_lm_per_w,observer,range_nm,share_below_450nm,share_450_550nm,share_above_550nm,peak_nm,dominant_nm,delta_phi_percent,curve\n",
        );
        for r in sorted.get_untracked() {
            let f = |v: Option<f64>, d: usize| v.map(|x| format!("{x:.d$}")).unwrap_or_default();
            let res = r.result.as_ref();
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{}–{},{},{},{},{},{},{},{}\n",
                csv_field(&r.name),
                csv_field(&r.origin),
                f(res.and_then(main_value), 6),
                csv_field(&quantity),
                f(res.and_then(|x| relative_to(x.ratio_to_a(), base?)), 4),
                csv_field(&base_name),
                f(res.map(|x| x.ler_lm_per_w), 1),
                observer.get_untracked().id(),
                num(range.0),
                num(range.1),
                f(res.map(|x| x.dose.shares[0]), 4),
                f(res.map(|x| x.dose.shares[1]), 4),
                f(res.map(|x| x.dose.shares[2]), 4),
                f(res.map(|x| x.peak_nm), 0),
                f(r.dominant, 1),
                f(res.and_then(|x| x.delta_phi), 4),
                csv_field(&cv.name),
            ));
        }
        super::file_handler::download_file(
            &format!("weighting_comparison_{}.csv", curve_id()),
            &out,
            "text/csv",
        );
    };
    // PDF report of the comparison (references included)
    let pdf_busy = RwSignal::new(false);
    let pdf_status = RwSignal::new(None::<String>);
    let export_pdf = move |_| {
        let Some(cv) = curve.get_untracked() else {
            return;
        };
        let loc = super::weighting_pdf::report_locale(&locale.get_untracked());
        let slots_now = slots.get_untracked();
        let templates = if slots_now
            .iter()
            .any(|s| matches!(s.kind, Kind::Template { .. }))
        {
            templates_list()
        } else {
            Vec::new()
        };
        let order: Vec<u32> = sorted.with_untracked(|v| v.iter().map(|r| r.key).collect());
        let (source, file) = compare_report(
            &loc,
            &slots_now,
            &order,
            baseline.get_untracked(),
            kelvin.get_untracked(),
            luminaire_spd.get_untracked(),
            &luminaire_name.get_untracked(),
            &cv,
            &curve_id(),
            observer.get_untracked(),
            &templates,
        );
        super::weighting_pdf::make_pdf(
            source,
            file,
            pdf_busy,
            pdf_status,
            locale.get_untracked().ui.weighting.pdf_failed,
        );
    };
    let chart_spectra = move || {
        let cv = curve.get()?;
        let name = preset_name(&locale.get().ui.weighting, &cv);
        Some(spectra_svg(&rows.get(), &cv, &name, dark.get(), &l()))
    };
    let chart_weighted = move || {
        let cv = curve.get()?;
        Some(weighted_svg(&rows.get(), &cv, dark.get(), &l()))
    };
    // the comparison in the address bar (`crate::link_state`) while shown
    Effect::new(move |_| {
        if !active.get() {
            crate::link_state::remove(&["wcurve", "wsrc", "wbase", "wbb", "wcut"]);
            return;
        }
        let list: Vec<String> = slots.get().iter().map(slot_token).collect();
        let base_index = baseline
            .get()
            .and_then(|b| slots.with(|v| v.iter().position(|s| s.key == b)))
            .unwrap_or(0);
        let choice = curve_choice.get();
        let curve_key = choice
            .strip_prefix("builtin:")
            .map(str::to_string)
            .unwrap_or(choice);
        crate::link_state::set("wcurve", Some(curve_key));
        crate::link_state::set("wsrc", Some(list.join(",")));
        crate::link_state::set("wbase", Some(base_index.to_string()));
        crate::link_state::set("wbb", Some(format!("{:.0}", kelvin.get())));
        crate::link_state::set("wcut", None);
    });
    let share = move |_| {
        let Some(w) = web_sys::window() else {
            return;
        };
        // the address bar carries the comparison already
        let url = w.location().href().unwrap_or_default();
        status.set(Some(l().link_copied));
        // no clipboard (not allowed here): show the link to copy by hand
        copy_text(url, move |u| status.set(Some(u)));
    };

    let has_bb = move || slots.with(|v| v.iter().any(|s| matches!(s.kind, Kind::Bb)));
    let muted = "color: var(--text-muted, #8b949e); font-size: 0.85rem;";
    let th = "padding: 6px 6px; text-align: right; cursor: pointer; user-select: none; vertical-align: bottom; font-size: 0.82rem;";
    let td = "padding: 6px 6px; text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap;";

    let header = move |col: Col, label: String, left: bool| {
        view! {
            <th style=format!("{th}{}", if left { " text-align: left;" } else { "" })
                class="wcmp-sort"
                data-col=format!("{col:?}")
                on:click=move |_| sort.update(|s| {
                    // names A–Z first, numbers largest first
                    *s = match *s {
                        Some((c, d)) if c == col => Some((c, !d)),
                        _ => Some((col, col != Col::Source)),
                    };
                })
            >
                {label}
                {move || match sort.get() {
                    Some((c, d)) if c == col => if d { " ▼" } else { " ▲" },
                    _ => "",
                }}
            </th>
        }
    };

    view! {
        <div class="weighting-compare" style="display: flex; flex-direction: column; gap: 14px;">
            <div>
                <h3 style="margin: 0 0 6px;">{move || l().title}</h3>
                <p style=muted>{move || l().intro}</p>
            </div>

            <div style="display: flex; gap: 14px; flex-wrap: wrap; align-items: center;">
                <label style="display: flex; gap: 8px; align-items: center;">
                    <span>{move || l().curve}</span>
                    <select class="wcmp-curve" on:change=move |ev| curve_choice.set(event_target_value(&ev))
                        prop:value=move || curve_choice.get()>
                        {move || {
                            let t = locale.get().ui.weighting;
                            let sel = curve_choice.get_untracked();
                            builtins.with_value(|b| preset_options(&t, b, &sel))
                        }}
                        {move || load_saved().into_iter().map(|c| {
                            let v = format!("saved:{}", c.name);
                            let sel = curve_choice.get_untracked() == v;
                            view! { <option value=v selected=sel>{c.name}</option> }
                        }).collect_view()}
                        {move || load_draft().map(|_| {
                            let sel = curve_choice.get_untracked() == "draft";
                            view! { <option value="draft" selected=sel>{l().curve_draft}</option> }
                        })}
                    </select>
                </label>
                <select class="wcmp-add" on:change=on_add
                    prop:disabled=move || slots.with(|v| v.len() >= MAX_SOURCES)>
                    <option value="" selected=true>{move || l().add_source}</option>
                    <optgroup label=move || l().group_builtin>
                        <option value="a">{move || l().src_a}</option>
                        <option value="bb">{move || fill(&l().src_bb, &[("{t}", format!("{:.0}", kelvin.get()))])}</option>
                    </optgroup>
                    {move || luminaire_spd.get().map(|_| view! {
                        <optgroup label=l().group_luminaire>
                            <option value="lum">{fill(&l().src_luminaire, &[("{name}", luminaire_name.get())])}</option>
                        </optgroup>
                    })}
                    {move || {
                        let list = project_spectra.get();
                        (!list.is_empty()).then(|| view! {
                            <optgroup label=l().group_project>
                                {list.into_iter().map(|(id, name)| view! {
                                    <option value=format!("item:{id}")>{name}</option>
                                }).collect_view()}
                            </optgroup>
                        })
                    }}
                    {move || {
                        let demo = super::projects_ui::ctx().is_some_and(|p| p.is_demo());
                        demo.then(|| view! {
                            <optgroup label=l().group_templates>
                                {templates_list().into_iter().map(|(id, name, _)| view! {
                                    <option value=format!("tpl:{id}")>{name}</option>
                                }).collect_view()}
                            </optgroup>
                        })
                    }}
                    <option value="file">{move || l().load_file}</option>
                    <option value="paste">{move || l().paste}</option>
                </select>
                <input type="file" style="display: none;" node_ref=file_input
                    accept=".spd,.SPD,.spdx,.SPDX,.csv,.CSV,.txt,.TXT,.xml,.XML,.json,.JSON"
                    class="wcmp-file" on:change=on_file />
                {move || slots.with(|v| v.len() >= MAX_SOURCES).then(|| view! {
                    <span style=muted>{l().max_sources}</span>
                })}
            </div>

            {move || has_bb().then(|| view! {
                <div class="wcmp-refs" style="display: flex; gap: 18px; flex-wrap: wrap; font-size: 0.9rem;">
                    <div>
                        <label style="display: flex; gap: 8px; align-items: center;">
                            <span>{l().bb_temp}</span>
                            <input type="range" min=BLACKBODY_RANGE_K.0 max=BLACKBODY_RANGE_K.1 step="10"
                                prop:value=move || kelvin.get()
                                on:input=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() { kelvin.set(v) } } />
                            <input type="number" class="wcmp-kelvin" style="width: 5.5em;" min=BLACKBODY_RANGE_K.0 max=BLACKBODY_RANGE_K.1 step="10"
                                prop:value=move || format!("{:.0}", kelvin.get())
                                on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                    kelvin.set(v.clamp(BLACKBODY_RANGE_K.0, BLACKBODY_RANGE_K.1))
                                } } />
                        </label>
                        <div style=muted>{l().bb_note}</div>
                    </div>

                </div>
            })}

            {move || paste_open.get().then(|| view! {
                <div class="wcmp-paste" style="border: 1px solid var(--border, #30363d); border-radius: 8px; padding: 10px; display: flex; flex-direction: column; gap: 6px;">
                    <label style="display: flex; gap: 8px; align-items: center;">
                        <span>{l().paste_name}</span>
                        <input type="text" prop:value=move || paste_name.get() on:input=move |ev| paste_name.set(event_target_value(&ev)) />
                    </label>
                    <span style=muted>{l().paste_hint}</span>
                    <textarea rows="6" style="font-family: monospace;" prop:value=move || paste_text.get()
                        on:input=move |ev| paste_text.set(event_target_value(&ev))></textarea>
                    {move || {
                        let tw = locale.get().ui.weighting;
                        paste_errors.get().into_iter().map(|e| view! {
                            <div style="color: var(--error, #f85149); font-size: 0.85rem;">{error_text(&tw, &e)}</div>
                        }).collect_view()
                    }}
                    <div style="display: flex; gap: 8px;">
                        <button class="btn btn-primary" on:click=add_pasted>{l().paste_add}</button>
                        <button class="btn btn-secondary" on:click=move |_| paste_open.set(false)>{l().cancel}</button>
                    </div>
                </div>
            })}

            <div style="overflow-x: auto;">
                <table class="wcmp-table" style="border-collapse: collapse; width: 100%; font-size: 0.88rem;">
                    <thead>
                        <tr style="border-bottom: 1px solid var(--border, #30363d);">
                            <th style="padding: 6px 4px;">{move || l().col_show}</th>
                            {move || header(Col::Source, l().col_source, true)}
                            {move || {
                                let cv = curve.get();
                                header(Col::RatioA, main_heading(&l(), &locale.get().ui.weighting, cv.as_ref()).0, false)
                            }}
                            {move || header(Col::RatioBase, l().col_ratio_base, false)}
                            {move || {
                                let range = curve.get().map(|c| compared_range(&c)).unwrap_or((380.0, 780.0));
                                header(Col::Ler, fill(&l().col_ler, &[("{from}", num(range.0)), ("{to}", num(range.1))]), false)
                            }}
                            {move || header(Col::Below, l().col_below, false)}
                            {move || header(Col::Mid, l().col_mid, false)}
                            {move || header(Col::Above, l().col_above, false)}
                            {move || header(Col::Peak, l().col_peak, false)}
                            {move || header(Col::Dominant, l().col_dominant, false)}
                            {move || header(Col::DeltaPhi, locale.get().ui.observer.col_delta, false)}
                            <th style="padding: 6px 8px;">{move || l().col_baseline}</th>
                            <th></th>
                        </tr>
                    </thead>
                    <tbody>
                        {move || {
                            let t = l();
                            let base = base_ratio.get();
                            let st = style(dark.get());
                            sorted.get().into_iter().map(|r| {
                                let key = r.key;
                                let colour = st.series[r.colour % 6];
                                let res = r.result.clone();
                                let pct = |x: f64| format!("{:.0} %", x * 100.0);
                                let dash = || "–".to_string();
                                let is_ratio = res.as_ref().is_some_and(|x| x.ratio_to_reference().is_some());
                                let ratio_a = res
                                    .as_ref()
                                    .and_then(main_value)
                                    .map(|v| if is_ratio {
                                        ratio_text(v)
                                    } else {
                                        metric_value(&eulumdat_spectrum::weighting::ExtraMetric { id: "", value: v, unit: "" })
                                    })
                                    .unwrap_or_else(dash);
                                let ratio_b = res.as_ref()
                                    .and_then(|x| relative_to(x.ratio_to_a(), base?))
                                    .map(ratio_text)
                                    .unwrap_or_else(dash);
                                let ler = res.as_ref().map(|x| format!("{:.0}", x.ler_lm_per_w)).unwrap_or_else(dash);
                                let shares = res.as_ref().map(|x| x.dose.shares);
                                let peak = res.as_ref().map(|x| format!("{:.0}", x.peak_nm)).unwrap_or_else(dash);
                                let dom = r.dominant.map(|d| format!("{d:.0}")).unwrap_or_else(dash);
                                let is_base = baseline.get() == Some(key);
                                let has_filter = slots.with(|v| v.iter().any(|s| s.key == key && s.filter.is_some()));
                                let ratio_attr = res.as_ref().and_then(main_value).map(|v| format!("{v:.4}")).unwrap_or_default();
                                let base_attr = res.as_ref()
                                    .and_then(|x| relative_to(x.ratio_to_a(), base?))
                                    .map(|x| format!("{x:.4}"))
                                    .unwrap_or_default();
                                let t2 = t.clone();
                                view! {
                                    <tr class="wcmp-row" data-key=key.to_string() data-ratio=ratio_attr data-baseline-ratio=base_attr
                                        style=format!("border-bottom: 1px solid var(--border, #30363d);{}", if is_base { " background: var(--bg-tertiary, rgba(127,127,127,0.10));" } else { "" })>
                                        <td style="padding: 6px 4px; white-space: nowrap;">
                                            <input type="checkbox" prop:checked=r.shown
                                                on:change=move |ev| {
                                                    let on = event_target_checked(&ev);
                                                    slots.update(|v| if let Some(s) = v.iter_mut().find(|s| s.key == key) { s.shown = on; });
                                                } />
                                            <span style=format!("display: inline-block; width: 14px; height: 3px; background: {colour}; vertical-align: middle; margin-left: 4px; border-radius: 2px;")></span>
                                        </td>
                                        <td style="padding: 6px 8px; text-align: left; min-width: 180px; max-width: 300px; overflow-wrap: anywhere;">
                                            <div class="wcmp-name">{r.name.clone()}</div>
                                            <div style=muted>{r.origin.clone()}</div>
                                            {r.filter_note.clone().map(|n| view! { <div style=muted>{n}</div> })}
                                            {r.missing.clone().map(|m| view! {
                                                <div class="wcmp-missing" style="color: var(--warning, #d29922); font-size: 0.85rem;">
                                                    {m}
                                                    {r.placeholder_file.then(|| view! {
                                                        <button class="btn btn-secondary" style="margin-left: 6px; padding: 1px 8px;"
                                                            on:click=move |_| open_file_picker(Some(key))>"…"</button>
                                                    })}
                                                    {r.placeholder_filter.then(|| view! {
                                                        <button class="btn btn-secondary" style="margin-left: 6px; padding: 1px 8px;"
                                                            on:click=move |_| filter_for.set(Some(key))>"…"</button>
                                                    })}
                                                </div>
                                            })}
                                            {r.result.as_ref().and_then(|x| x.dose.truncated_below().or(x.dose.truncated_above())).map(|nm| view! {
                                                <div style="color: var(--warning, #d29922); font-size: 0.85rem;">
                                                    {fill(&locale.get_untracked().ui.weighting.truncated, &[("{nm}", num(nm))])}
                                                </div>
                                            })}
                                        </td>
                                        <td style=format!("{td} font-weight: 600;")>{ratio_a}</td>
                                        <td style=td>{ratio_b}</td>
                                        <td style=td>{ler}</td>
                                        <td style=td>{shares.map(|s| pct(s[0])).unwrap_or_else(dash)}</td>
                                        <td style=td>{shares.map(|s| pct(s[1])).unwrap_or_else(dash)}</td>
                                        <td style=td>{shares.map(|s| pct(s[2])).unwrap_or_else(dash)}</td>
                                        <td style=td>{peak}</td>
                                        <td style=td>{dom}</td>
                                        <td style=td class="wcmp-delta-phi">{res.as_ref().and_then(|x| x.delta_phi).map(|d| format!("{d:.2} %")).unwrap_or_else(dash)}</td>
                                        <td style="padding: 6px 8px; text-align: center;">
                                            <input type="radio" name="wcmp-baseline" class="wcmp-baseline" prop:checked=is_base
                                                on:change=move |_| baseline.set(Some(key)) />
                                        </td>
                                        <td style="padding: 6px 4px; white-space: nowrap;">
                                            {if has_filter {
                                                view! {
                                                    <button class="btn btn-secondary wcmp-filter-remove" style="padding: 2px 8px;"
                                                        on:click=move |_| slots.update(|v| if let Some(s) = v.iter_mut().find(|s| s.key == key) { s.filter = None; })
                                                    >{t2.filter_remove.clone()}</button>
                                                }.into_any()
                                            } else {
                                                view! {
                                                    <button class="btn btn-secondary wcmp-filter-add" style="padding: 2px 8px;"
                                                        on:click=move |_| filter_for.set(Some(key))
                                                    >{t2.filter_add.clone()}</button>
                                                }.into_any()
                                            }}
                                            <button class="btn btn-secondary wcmp-remove" style="padding: 2px 8px; margin-left: 4px;"
                                                title=t2.remove.clone()
                                                on:click=move |_| remove_slot(key)>"✕"</button>
                                        </td>
                                    </tr>
                                }
                            }).collect_view()
                        }}
                    </tbody>
                </table>
            </div>
            <p style=format!("{muted} margin: 0;")>{move || l().sort_hint}</p>

            {move || filter_for.get().map(|key| {
                let source = rows.with(|r| r.iter().find(|x| x.key == key).map(|x| x.name.clone())).unwrap_or_default();
                view! {
                    <div class="wcmp-filter-panel" style="border: 1px solid var(--border, #30363d); border-radius: 8px; padding: 10px; display: flex; flex-direction: column; gap: 6px;">
                        <strong>{fill(&l().filter_title, &[("{source}", source)])}</strong>
                        <label style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap;">
                            <span>{l().filter_template}</span>
                            <select class="wcmp-filter-kind" prop:value=move || filter_kind.get()
                                on:change=move |ev| {
                                    let v = event_target_value(&ev);
                                    if let Some((_, IdealFilter::LongPass { cut_nm })) = FILTER_TEMPLATES.iter().find(|(x, _)| *x == v) {
                                        filter_a.set(*cut_nm);
                                    }
                                    filter_kind.set(v);
                                }>
                                {move || {
                                    let t = l();
                                    let sel = filter_kind.get_untracked();
                                    let mut opts: Vec<(String, String)> = FILTER_TEMPLATES
                                        .iter()
                                        .map(|(id, f)| (id.to_string(), ideal_label(&t, f)))
                                        .collect();
                                    opts.push(("lp".into(), t.filter_lp_custom.clone()));
                                    opts.push(("sp".into(), t.filter_sp_custom.clone()));
                                    opts.push(("bp".into(), t.filter_bp_custom.clone()));
                                    opts.push(("measured".into(), t.filter_measured.clone()));
                                    opts.into_iter().map(|(v, label)| {
                                        let on = v == sel;
                                        view! { <option value=v selected=on>{label}</option> }
                                    }).collect_view()
                                }}
                            </select>
                        </label>
                        {move || {
                            let kind = filter_kind.get();
                            let t = l();
                            let edge = |label: String, sig: RwSignal<f64>, class: &'static str| view! {
                                <label style="display: flex; gap: 6px; align-items: center;">
                                    <span>{label}</span>
                                    <input type="number" class=class style="width: 5em;" min="300" max="800" step="1"
                                        prop:value=move || format!("{:.0}", sig.get())
                                        on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<f64>() { sig.set(v.clamp(300.0, 800.0)) } } />
                                </label>
                            };
                            match kind.as_str() {
                                "measured" => ().into_any(),
                                "lp" | "sp" => view! {
                                    <div style="display: flex; gap: 12px; flex-wrap: wrap;">{edge(t.filter_cut_label.clone(), filter_a, "wcmp-filter-cut")}</div>
                                    <span style=muted>{t.filter_ideal_note.clone()}</span>
                                }.into_any(),
                                "bp" => view! {
                                    <div style="display: flex; gap: 12px; flex-wrap: wrap;">
                                        {edge(t.filter_from_label.clone(), filter_a, "wcmp-filter-from")}
                                        {edge(t.filter_to_label.clone(), filter_b, "wcmp-filter-to")}
                                    </div>
                                    <span style=muted>{t.filter_ideal_note.clone()}</span>
                                }.into_any(),
                                _ => view! { <span style=muted>{t.filter_ideal_note.clone()}</span> }.into_any(),
                            }
                        }}
                        <div style:display=move || if filter_kind.get() == "measured" { "flex" } else { "none" }
                            style="flex-direction: column; gap: 6px;">
                        <span style=muted>{l().filter_hint}</span>
                        <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap;">
                            <input type="text" placeholder=l().paste_name prop:value=move || filter_name.get()
                                on:input=move |ev| filter_name.set(event_target_value(&ev)) />
                            <button class="btn btn-secondary" on:click=move |_| {
                                if let Some(el) = filter_input.get_untracked() { el.click(); }
                            }>{l().filter_load}</button>
                            <input type="file" style="display: none;" node_ref=filter_input class="wcmp-filter-file"
                                accept=".spdx,.SPDX,.txt,.TXT,.csv,.CSV,.spd,.SPD" on:change=on_filter_file />
                        </div>
                        <textarea rows="6" class="wcmp-filter-text" style="font-family: monospace;" prop:value=move || filter_text.get()
                            on:input=move |ev| filter_text.set(event_target_value(&ev))></textarea>
                        {move || {
                            let tw = locale.get().ui.weighting;
                            let t = l();
                            match filter_parsed.get() {
                                Some(Ok(tr)) => view! {
                                    <div style=muted>
                                        {format!("{} {}",
                                            if tr.percent { t.filter_percent.clone() } else { t.filter_fraction.clone() },
                                            fill(&t.filter_outside, &[("{from}", num(tr.range_nm.0)), ("{to}", num(tr.range_nm.1))]))}
                                    </div>
                                }.into_any(),
                                Some(Err(errs)) => errs.into_iter().map(|e| view! {
                                    <div style="color: var(--error, #f85149); font-size: 0.85rem;">{error_text(&tw, &e)}</div>
                                }).collect_view().into_any(),
                                None => ().into_any(),
                            }
                        }}
                        </div>
                        <div style="display: flex; gap: 8px;">
                            <button class="btn btn-primary wcmp-filter-apply" on:click=apply_filter
                                prop:disabled=move || filter_kind.get() == "measured" && !matches!(filter_parsed.get(), Some(Ok(_)))>{l().apply}</button>
                            <button class="btn btn-secondary" on:click=move |_| filter_for.set(None)>{l().cancel}</button>
                        </div>
                    </div>
                }
            })}

            <p class="wcmp-note" style="margin: 0; font-size: 0.85rem; font-weight: 600;">{move || l().note_fixed}</p>

            <div style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center;">
                <button class="btn btn-secondary wcmp-csv" on:click=export_csv>{move || l().export_csv}</button>
                <button class="btn btn-secondary wcmp-pdf" on:click=export_pdf
                    disabled=move || pdf_busy.get() || curve.get().is_none()>
                    {move || {
                        let t = locale.get().ui.weighting;
                        if pdf_busy.get() { t.pdf_busy } else { t.pdf }
                    }}
                </button>
                <button class="btn btn-secondary wcmp-share" on:click=share>{move || l().share}</button>
                {move || status.get().map(|s| view! { <span class="wcmp-status" style=muted>{s}</span> })}
                {move || pdf_status.get().map(|s| view! { <span class="wcmp-pdf-status" style=muted>{s}</span> })}
            </div>

            // the two charts side by side on wide screens (CSS)
            <div class="wcmp-charts">
            <div class="wcmp-chart wcmp-chart-spectra">
                {move || chart_spectra().map(|svg| view! { <div inner_html=svg></div> })}
                <div style="display: flex; gap: 6px; margin-top: 4px;">
                    <button class="btn btn-secondary" style="padding: 2px 10px;" on:click=move |_| {
                        if let Some(svg) = chart_spectra() { super::file_handler::download_svg(&format!("weighting_spectra_{}.svg", curve_id()), &svg); }
                    }>"SVG"</button>
                    <button class="btn btn-secondary" style="padding: 2px 10px;" on:click=move |_| {
                        if let Some(svg) = chart_spectra() { super::file_handler::export_svg_as_png(&format!("weighting_spectra_{}.png", curve_id()), &svg, 2.0); }
                    }>"PNG"</button>
                </div>
            </div>
            <div class="wcmp-chart wcmp-chart-weighted">
                {move || chart_weighted().map(|svg| view! { <div inner_html=svg></div> })}
                <div style="display: flex; gap: 6px; margin-top: 4px;">
                    <button class="btn btn-secondary" style="padding: 2px 10px;" on:click=move |_| {
                        if let Some(svg) = chart_weighted() { super::file_handler::download_svg(&format!("weighting_weighted_{}.svg", curve_id()), &svg); }
                    }>"SVG"</button>
                    <button class="btn btn-secondary" style="padding: 2px 10px;" on:click=move |_| {
                        if let Some(svg) = chart_weighted() { super::file_handler::export_svg_as_png(&format!("weighting_weighted_{}.png", curve_id()), &svg, 2.0); }
                    }>"PNG"</button>
                </div>
            </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod report_tests {
    use super::*;

    #[test]
    fn compare_report_compiles_and_cites() {
        use eulumdat_spectrum::observer::Observer;
        let loaded = eulumdat::parse_spd(include_str!("../../demo/demo_led_3000k.spd")).unwrap();
        let led = Spd::new(&loaded.spd.wavelengths, &loaded.spd.values);
        let slot = |key: u32, kind: Kind, filter: Option<FilterSlot>| Slot {
            key,
            colour: key as usize,
            kind,
            filter,
            shown: true,
        };
        let slots = vec![
            slot(0, Kind::A, None),
            slot(
                1,
                Kind::Bb,
                Some(FilterSlot::Ideal(IdealFilter::LongPass { cut_nm: 500.0 })),
            ),
            slot(
                2,
                Kind::File {
                    name: "led $#[x].spd".into(),
                    spd: Some(led.clone()),
                },
                None,
            ),
            slot(
                3,
                Kind::File {
                    name: "missing.spd".into(),
                    spd: None,
                },
                None,
            ),
        ];
        for (code, id) in [
            ("en", "ppix"),
            ("de", "melanopic"),
            ("ru", "par"),
            ("zh", "uro1"),
        ] {
            let loc =
                super::super::weighting_pdf::report_locale(&eulumdat_i18n::Locale::for_code(code));
            let curve = builtin_curve_for_test(id);
            let (src, file) = compare_report(
                &loc,
                &slots,
                &[2, 0, 1, 3],
                Some(0),
                2700.0,
                Some(led.clone()),
                "Demo LED",
                &curve,
                id,
                Observer::V2,
                &[],
            );
            assert_eq!(file, format!("weighting_comparison_{id}.pdf"));
            // δΦv column → the paper and V10; A and the blackbody are cited
            assert!(src.contains("10.1038/s41598-026-79196-5"));
            assert!(src.contains("10.25039/CIE.DS.sqksu2n5"));
            assert!(src.contains("Planck"));
            assert!(src.contains("2848 K"));
            // the file name's markup characters are escaped
            assert!(src.contains("led \\$\\#\\[x\\].spd"));
            let ok =
                super::super::weighting_pdf::typst_cli_compiles(&src, &format!("cmp_{code}_{id}"));
            assert!(ok.is_ok(), "{code} {id}: {}", ok.unwrap_err());
        }
    }

    /// The vendor LED templates of the porphyrin demo carry their spectra,
    /// and the doses are the ones checked on the raw spectra (vendor-spectra
    /// test of the weighting fix: GY 0.256, Cree XE-G Amber 0.237, PC Amber
    /// 0.364).
    #[cfg(feature = "vendor-templates")]
    #[test]
    fn vendor_templates_carry_their_spectra() {
        use eulumdat_spectrum::observer::Observer;
        let t = template_spectra();
        let ppix = builtin_curve_for_test("ppix");
        for (id, expected) in [
            ("ams-osram-gy-cs8pm1-23", 0.256),
            ("cree-xe-g-amber", 0.237),
            ("cree-xe-g-pc-amber", 0.364),
        ] {
            let (_, name, spd) = t
                .iter()
                .find(|(i, _, _)| i == id)
                .unwrap_or_else(|| panic!("{id}"));
            let row = source_row_with(spd, &ppix, Observer::V2).unwrap();
            eprintln!("{name}: {:.4} × A", row.ratio_to_a());
            assert!(
                (row.ratio_to_a() - expected).abs() < 0.0015,
                "{id}: {}",
                row.ratio_to_a()
            );
        }
    }

    fn builtin_curve_for_test(id: &str) -> WeightingCurve {
        builtin_curves()
            .into_iter()
            .find(|c| c.id() == Some(id))
            .unwrap()
    }
}
