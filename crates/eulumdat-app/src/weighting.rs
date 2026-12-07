//! Spectral weighting: how its curves, results and reports are worded and
//! drawn. Shared by the weighting views (one source, compare sources) and
//! by their PDF reports; the arithmetic is `eulumdat_spectrum::weighting`.
//!
//! References of a report: the curve's own source, licence, attribution
//! and changes (its `# key: value` metadata, as the views show them), then
//! the illuminants and observers the numbers rest on. Our wording; DOIs
//! only where the repository's data files record them.

use eulumdat_i18n::{Locale, UiWeighting};
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{
    Basis, CurveError, CurveKind, CurveProblem, ExtraMetric, PresetGroup, RatioReference,
    WeightedDose, WeightingCurve, GRID_END_NM, GRID_START_NM, MIN_RANGE_NM,
};
use eulumdat_typst::{Block, Field};
use serde::{Deserialize, Serialize};

use crate::ui::fill;

/// Where the spectrum of the view comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectrumOrigin {
    Measured,
    Synthesized,
    Sample,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCurve {
    pub name: String,
    pub text: String,
}

/// A wavelength or value as the user would write it: no trailing ".0".
pub fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

pub fn error_text(l: &UiWeighting, e: &CurveError) -> String {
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
pub fn ratio_text(r: f64) -> String {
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
pub fn zero_note(l: &UiWeighting, d: &WeightedDose) -> Option<String> {
    let from = |nm: f64| ("{from}", num(nm));
    let to = |nm: f64| ("{to}", num(nm));
    match (d.no_data_below(), d.no_data_above()) {
        (None, None) => None,
        (Some(a), None) => Some(fill(&l.zero_below, &[from(a)])),
        (None, Some(b)) => Some(fill(&l.zero_above, &[to(b)])),
        (Some(a), Some(b)) => Some(fill(&l.zero_both, &[from(a), to(b)])),
    }
}

/// "Spectrum ends at X nm; this curve needs data up to Y nm …": for a
/// spectrum the curve's range was not measured for
/// ([`WeightedDose::not_covered`]); its ratio is then shown as unknown.
pub fn not_covered_note(l: &UiWeighting, d: &WeightedDose) -> Option<String> {
    let to = d.not_covered()?;
    Some(fill(
        &l.not_covered,
        &[("{to}", num(to)), ("{needs}", num(d.needs_to?))],
    ))
}

/// The preset's name in the UI language (the data file's English name for
/// curves without a translation).
pub fn preset_name(l: &UiWeighting, c: &WeightingCurve) -> String {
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
        Some("nir") => &l.name_nir,
        Some("rayleigh") => &l.name_rayleigh,
        Some("par") => &l.name_par,
        Some("mccree") => &l.name_mccree,
        Some("phytochrome") => &l.name_phytochrome,
        _ => return c.name.clone(),
    };
    t.clone()
}

pub fn group_label(l: &UiWeighting, g: PresetGroup) -> String {
    match g {
        PresetGroup::Vision => l.group_vision.clone(),
        PresetGroup::Health => l.group_health.clone(),
        PresetGroup::DarkSky => l.group_dark_sky.clone(),
        PresetGroup::Plants => l.group_plants.clone(),
    }
}

pub fn kind_label(l: &UiWeighting, k: CurveKind) -> String {
    match k {
        CurveKind::ActionSpectrum => l.kind_action.clone(),
        CurveKind::Absorption => l.kind_absorption.clone(),
        CurveKind::Sensitivity => l.kind_sensitivity.clone(),
        CurveKind::Hazard => l.kind_hazard.clone(),
        CurveKind::Physical => l.kind_physical.clone(),
    }
}

/// "melanopic DER" etc. for a D65-referenced curve.
pub fn der_label(l: &UiWeighting, c: &WeightingCurve) -> String {
    match c.id() {
        Some("s_cone") => l.der_s_cone.clone(),
        Some("m_cone") => l.der_m_cone.clone(),
        Some("l_cone") => l.der_l_cone.clone(),
        Some("rhodopic") => l.der_rhodopic.clone(),
        Some("melanopic") => l.der_melanopic.clone(),
        _ => c.meta("quantity").unwrap_or("DER").to_string(),
    }
}

pub fn metric_label(l: &UiWeighting, id: &str) -> String {
    match id {
        "sp_ratio" => l.m_sp_ratio.clone(),
        "hazard_mw_per_lm" => l.m_hazard_mw_per_lm.clone(),
        "ppf_per_lm" => l.m_ppf_per_lm.clone(),
        "ppf_per_w" => l.m_ppf_per_w.clone(),
        "ypf_per_lm" => l.m_ypf_per_lm.clone(),
        "pss" => l.m_pss.clone(),
        "r_fr" => l.m_r_fr.clone(),
        "nir_mw_per_lm" => l.m_nir_mw_per_lm.clone(),
        "red_nir_mw_per_lm" => l.m_red_nir_mw_per_lm.clone(),
        "soret_mw_per_lm" => l.m_soret_mw_per_lm.clone(),
        other => other.to_string(),
    }
}

/// A value with three significant digits and its unit.
pub fn metric_value(m: &ExtraMetric) -> String {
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

/// The note a preset adds under its result (hazard functions, Rayleigh,
/// the near-infrared bands of a preprint).
pub fn preset_note(l: &UiWeighting, c: &WeightingCurve) -> Option<String> {
    if c.kind() == Some(CurveKind::Hazard) {
        Some(l.hazard_note.clone())
    } else if c.id() == Some("rayleigh") {
        Some(l.rayleigh_note.clone())
    } else if c.id() == Some("nir") {
        Some(l.nir_note.clone())
    } else {
        None
    }
}

/// "kind · reference · basis" of a curve (custom curves: what their
/// metadata says, default illuminant A / energy).
pub fn info_line(l: &UiWeighting, c: &WeightingCurve) -> String {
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
pub fn headline(
    t: &UiWeighting,
    d: &WeightedDose,
    curve: &WeightingCurve,
    extras: &[ExtraMetric],
) -> (String, String, String, Vec<ExtraMetric>) {
    if let Some(unknown) = not_covered_note(t, d) {
        // the curve's range was not measured: no ratio, the values that
        // the spectrum does cover stay listed
        return (t.ratio_label.clone(), "–".into(), unknown, extras.to_vec());
    }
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
pub fn one_source_report(
    loc: &Locale,
    spd: &Spd,
    origin: SpectrumOrigin,
    spectrum_name: &str,
    curve: &WeightingCurve,
    d: &WeightedDose,
    extras: &[ExtraMetric],
    observer: eulumdat_spectrum::observer::Observer,
    date: &str,
) -> (String, String) {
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
    b.extend(curve_blocks(t, curve));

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
        date: date.to_string(),
        lang: loc.meta.code.clone(),
        blocks: b,
        references_title: t.report_references.clone(),
        references: references(
            t,
            curve,
            Needs {
                illuminant_a: d.reference == RatioReference::IlluminantA,
                d65: d.reference == RatioReference::D65,
                blackbody: false,
                observer_10: v10,
            },
        ),
        footer: footer(t),
    };
    let file = format!(
        "spectral_weighting_{}.pdf",
        file_part(curve.id().unwrap_or(&curve.name))
    );
    (eulumdat_typst::generate_weighting_report(&report), file)
}

pub const COLOUR_SHORT: &str = "#7c3aed";

pub const COLOUR_MID: &str = "#16a34a";

pub const COLOUR_LONG: &str = "#ea580c";

pub const COLOUR_CURVE: &str = "#a855f7";

pub const COLOUR_PRODUCT: &str = "#f59e0b";

/// Spectrum (grey), weighting curve (line) and their product (filled),
/// each scaled to its own peak, over the weighting grid; the band edges
/// at 450 and 550 nm dashed.
pub fn chart_svg(
    spd: &Spd,
    curve: &WeightingCurve,
    dark: bool,
    labels: (&str, &str, &str),
) -> String {
    let (w, h) = (700.0_f64, 260.0_f64);
    let (left, right, top, bottom) = (40.0, 12.0, 14.0, 30.0);
    let (pw, ph) = (w - left - right, h - top - bottom);
    // to 800 nm, or to the grid's end for a curve that reaches further
    let end = if curve.grid_values()[(800.0 - GRID_START_NM) as usize + 1..]
        .iter()
        .any(|v| *v > 0.0)
    {
        GRID_END_NM
    } else {
        800.0
    };
    let x = |nm: f64| left + (nm - GRID_START_NM) / (end - GRID_START_NM) * pw;
    let y = |v: f64| top + ph * (1.0 - v.clamp(0.0, 1.05));
    let (fg, grid, muted) = if dark {
        ("#e6edf3", "#30363d", "#8b949e")
    } else {
        ("#1f2328", "#d0d7de", "#57606a")
    };
    let nm: Vec<f64> = (0..=(end - GRID_START_NM) as usize)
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
    for tick in (300..=end as usize - 20).step_by(50) {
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

/// Version line of the footer.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const REF_A: &str = "CIE standard illuminant A: a Planckian radiator of 2848 K with c₂ = 1.435 × 10⁻² m·K (2856 K with today's c₂), calculated from its defining formula (CIE 015:2018 Colorimetry, 4th edition; ISO/CIE 11664-2).";

const REF_D65: &str = "CIE standard illuminant D65 and the α-opic quantities of CIE S 026/E:2018 (System for metrology of optical radiation for ipRGC-influenced responses to light); D65 values from the CIE S 026 α-opic Toolbox v1.049a.";

const REF_BLACKBODY: &str =
    "Blackbody (Planckian radiator): Planck's law with c₂ = 1.438 776 9 × 10⁻² m·K.";

const REF_V: &str = "Photopic luminous efficiency V(λ): the CIE 1931 2° colour-matching function ȳ(λ), 380–780 nm at 5 nm (CIE 015:2018).";

const REF_V10: &str = "CIE 10° supplementary observer V10(λ): ȳ10(λ) of the CIE dataset \"CIE 1964 colour-matching functions, 10 degree observer\", https://doi.org/10.25039/CIE.DS.sqksu2n5 (CC BY-SA 4.0), every fifth value, 380–780 nm.";

const REF_FRYC: &str = "Fryc I, Listowski M, Supronowicz R, Fryc J, Mozyrska D (2026). Installation-level quantification of the systematic difference in indoor LED lighting energy demand between the CIE 2° standard and CIE 10° supplementary photometric observers. Scientific Reports. https://doi.org/10.1038/s41598-026-79196-5 (method of δΦv and R).";

/// Which illuminants and observers a report rests on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Needs {
    pub illuminant_a: bool,
    pub d65: bool,
    pub blackbody: bool,
    /// V10(λ) and the observer comparison (δΦv) of Fryc et al. 2026.
    pub observer_10: bool,
}

/// The language of the report: the UI's, except Chinese, which the
/// browser's Typst cannot set (it has no CJK font): English then.
pub fn report_locale(l: &Locale) -> Locale {
    if l.meta.code.to_ascii_lowercase().starts_with("zh") {
        Locale::english()
    } else {
        l.clone()
    }
}

/// Footer line.
pub fn footer(t: &UiWeighting) -> String {
    fill(&t.report_generated, &[("{version}", VERSION.to_string())])
}

/// A file name part from a curve id or name.
pub fn file_part(s: &str) -> String {
    let p: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let p = p.trim_matches('_').to_string();
    if p.is_empty() {
        "curve".into()
    } else {
        p
    }
}

/// The curve's section: name, kind · reference · basis, where it comes
/// from (the same lines as the view), the licence status.
pub fn curve_blocks(t: &UiWeighting, c: &WeightingCurve) -> Vec<Block> {
    let mut b = vec![
        Block::Heading(t.report_curve.clone()),
        Block::Paragraph(preset_name(t, c)),
        Block::Note(info_line(t, c)),
    ];
    let fields: Vec<Field> = [
        ("purpose", &t.meta_purpose),
        ("source", &t.meta_source),
        ("medium", &t.meta_medium),
        ("range", &t.meta_range),
        ("licence", &t.meta_licence),
        ("attribution", &t.meta_attribution),
        ("changes", &t.meta_changes),
    ]
    .into_iter()
    .filter_map(|(k, label)| c.meta(k).map(|v| Field::new(label.clone(), v)))
    .collect();
    if !fields.is_empty() {
        b.push(Block::Fields(fields));
    }
    match c.meta("permission_status") {
        Some("requested") => b.push(Block::Warning(t.permission_warning.clone())),
        Some("granted") => b.push(Block::Note(t.permission_granted_note.clone())),
        _ => {}
    }
    b
}

/// The curve as a reference line: name, source, licence, attribution,
/// changes; a curve without a source says it was entered by the user.
pub fn curve_reference(t: &UiWeighting, c: &WeightingCurve) -> String {
    let name = preset_name(t, c);
    let Some(source) = c.meta("source") else {
        return fill(&t.report_user_curve, &[("{name}", name)]);
    };
    let stop = |s: &str| {
        let s = s.trim();
        if s.ends_with('.') || s.ends_with("…") {
            s.to_string()
        } else {
            format!("{s}.")
        }
    };
    let mut out = format!("{name}: {}", stop(source));
    if let Some(l) = c.meta("licence") {
        out.push_str(&format!(" {}: {}", t.meta_licence, stop(l)));
    }
    if let Some(a) = c.meta("attribution") {
        out.push_str(&format!(" {}", stop(a)));
    }
    if let Some(ch) = c.meta("changes") {
        out.push_str(&format!(" {}: {}", t.meta_changes, stop(ch)));
    }
    out
}

/// The reference list: the curve, then what the numbers rest on.
pub fn references(t: &UiWeighting, c: &WeightingCurve, n: Needs) -> Vec<String> {
    let mut r = vec![curve_reference(t, c)];
    if n.illuminant_a {
        r.push(REF_A.into());
    }
    if n.d65 {
        r.push(REF_D65.into());
    }
    if n.blackbody {
        r.push(REF_BLACKBODY.into());
    }
    r.push(REF_V.into());
    if n.observer_10 {
        r.push(REF_V10.into());
        r.push(REF_FRYC.into());
    }
    r
}

/// Compile a report with the typst CLI when it is installed; `Ok(false)`
/// when there is no CLI.
#[cfg(test)]
pub(crate) fn typst_cli_compiles(source: &str, name: &str) -> Result<bool, String> {
    let Ok(v) = std::process::Command::new("typst")
        .arg("--version")
        .output()
    else {
        return Ok(false);
    };
    if !v.status.success() {
        return Ok(false);
    }
    // the workspace's git-ignored tmp/, where the PDFs can be looked at
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/test-weighting-pdf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let typ = dir.join(format!("{name}.typ"));
    std::fs::write(&typ, source).map_err(|e| e.to_string())?;
    let out = std::process::Command::new("typst")
        .arg("compile")
        .arg(&typ)
        .arg(dir.join(format!("{name}.pdf")))
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(true)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eulumdat_spectrum::weighting::builtin_curve;

    #[test]
    fn curve_references_carry_source_licence_and_attribution() {
        let t = Locale::english().ui.weighting;
        let ppix = builtin_curve("ppix").unwrap();
        let r = curve_reference(&t, &ppix);
        assert!(r.contains("Sernicola"), "{r}");
        assert!(
            r.contains("https://doi.org/10.3389/fmed.2021.796884"),
            "{r}"
        );
        assert!(r.contains("CC BY 4.0"), "{r}");
        // PhotochemCAD: the attribution text is required with the data
        let uro1 = builtin_curve("uro1").unwrap();
        let attribution = uro1.meta("attribution").unwrap();
        assert!(curve_reference(&t, &uro1).contains(attribution.trim().trim_end_matches('.')));
        // every built-in curve names its source
        for c in eulumdat_spectrum::weighting::builtin_curves() {
            assert!(c.meta("source").is_some(), "{:?}", c.id());
        }
        // a curve typed in without a source
        let own =
            WeightingCurve::from_text("mine", "380 0\n400 0.5\n450 1\n500 0.5\n600 0.2\n700 0\n")
                .unwrap();
        assert_eq!(
            curve_reference(&t, &own),
            "mine: curve entered by the user; no source given."
        );
    }

    #[test]
    fn references_follow_what_the_report_uses() {
        let t = Locale::english().ui.weighting;
        let c = builtin_curve("melanopic").unwrap();
        let plain = references(&t, &c, Needs::default());
        assert_eq!(plain.len(), 2); // curve + V(λ)
        let all = references(
            &t,
            &c,
            Needs {
                illuminant_a: true,
                d65: true,
                blackbody: true,
                observer_10: true,
            },
        );
        assert_eq!(all.len(), 7);
        assert!(all.iter().any(|r| r.contains("10.1038/s41598-026-79196-5")));
        assert!(all.iter().any(|r| r.contains("10.25039/CIE.DS.sqksu2n5")));
    }

    /// Every built-in curve, in English, German, Russian and Chinese (→
    /// English): the report names the curve's source and compiles with the
    /// typst CLI (when installed).
    #[test]
    fn one_source_reports_compile_for_every_curve() {
        use eulumdat_spectrum::observer::Observer;
        use eulumdat_spectrum::weighting::{
            builtin_curves, extra_metrics_with, weighted_dose_with,
        };
        let loaded = eulumdat::parse_spd(include_str!("../demo/demo_led_3000k.spd")).unwrap();
        let spd = Spd::new(&loaded.spd.wavelengths, &loaded.spd.values);
        for code in ["en", "de", "ru", "zh"] {
            let loc = report_locale(&Locale::for_code(code));
            for (i, c) in builtin_curves().iter().enumerate() {
                let obs = if i % 2 == 0 {
                    Observer::V2
                } else {
                    Observer::V10
                };
                let Some(d) = weighted_dose_with(&spd, c, obs) else {
                    continue;
                };
                let extras = extra_metrics_with(&spd, c, obs);
                let (src, file) = one_source_report(
                    &loc,
                    &spd,
                    SpectrumOrigin::Measured,
                    "Demo LED 3000 K",
                    c,
                    &d,
                    &extras,
                    obs,
                    "2026-01-01",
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
                    let ok =
                        typst_cli_compiles(&src, &format!("one_{code}_{}", c.id().unwrap_or("x")));
                    assert!(ok.is_ok(), "{:?} {code}: {}", c.id(), ok.unwrap_err());
                }
            }
        }
    }

    #[test]
    fn chinese_reports_fall_back_to_english() {
        let zh = Locale::for_code("zh");
        assert_eq!(report_locale(&zh).meta.code, "en");
        let de = Locale::for_code("de");
        assert_eq!(report_locale(&de).meta.code, "de");
    }
}
