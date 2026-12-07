//! Spectral weighting, "Compare sources": what a comparison of up to six
//! light sources with one weighting curve is made of. The sources and the
//! filters in front of them, their form in a link, the table's values, the
//! two charts, the CSV and the report.
//!
//! The numbers are `eulumdat_spectrum::weighting_compare` (built on
//! `weighting::weighted_dose`): dose per lux relative to the curve's
//! reference and to a baseline row, LER, band shares, peak; the dominant
//! wavelength comes from `eulumdat::atla::colorimetry`. The screen is
//! [`crate::screens::weighting`].

use eulumdat_i18n::{Locale, UiWeighting, UiWeightingCompare};
use eulumdat_spectrum::observer::Observer;
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{
    compared_range, extra_metrics, parse_points, CurveError, ExtraMetric, RatioReference,
    WeightingCurve,
};
use eulumdat_spectrum::weighting_compare::{
    at_equal_illuminance, relative_to, source_row_with, IdealFilter, Reference, SourceRow,
    Transmittance, FILTER_TEMPLATES,
};

use crate::ui::fill;
use crate::weighting::{
    curve_blocks, file_part, footer, metric_label, metric_value, num, preset_name, ratio_text,
    references, Needs,
};

/// First line of a spectrum typed in and kept in a project.
pub const CUSTOM_MARK: &str = "# custom spectrum";

/// Series colours, light and dark (validated categorical palette, fixed
/// order: a source keeps its colour while others come and go).
pub const SERIES_LIGHT: [&str; 6] = [
    "#2a78d6", "#eb6834", "#1baf7a", "#eda100", "#e87ba4", "#008300",
];
pub const SERIES_DARK: [&str; 6] = [
    "#3987e5", "#d95926", "#199e70", "#c98500", "#d55181", "#0ca30c",
];
/// The weighting curve (dashed).
const CURVE_LIGHT: &str = "#6250d6";
const CURVE_DARK: &str = "#9085e9";

/// The colour of the `index`th series.
pub fn series_colour(index: usize, dark: bool) -> &'static str {
    if dark {
        SERIES_DARK[index % 6]
    } else {
        SERIES_LIGHT[index % 6]
    }
}

// ---------------------------------------------------------------------------
// What is compared
// ---------------------------------------------------------------------------

/// Where a source's spectrum comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// CIE illuminant A.
    A,
    /// A blackbody at the comparison's temperature.
    Bb,
    /// The loaded luminaire's measured spectrum.
    Luminaire,
    /// A bundled template with a spectrum ([`LibrarySource`] `tpl:<id>`).
    Template { id: String, name: String },
    /// A file of the project ([`LibrarySource`] `item:<id>`).
    Item { id: String, name: String },
    /// Loaded from disk or typed in, for this session; `None` = only its
    /// name (from a link).
    File { name: String, spd: Option<Spd> },
}

/// The filter in front of a source.
#[derive(Clone, Debug, PartialEq)]
pub enum FilterSlot {
    /// An ideal filter (a template or the user's own edges).
    Ideal(IdealFilter),
    /// A measured transmittance; `trans` `None` = only its name (link).
    Measured {
        name: String,
        trans: Option<Transmittance>,
    },
}

/// One source of the comparison, as chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub key: u32,
    /// Index into the series colours, fixed when the source is added.
    pub colour: usize,
    pub kind: Kind,
    pub filter: Option<FilterSlot>,
    pub shown: bool,
}

/// What a library entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryOrigin {
    /// A bundled template.
    Template,
    /// A file of the project.
    Project,
    /// A spectrum typed in and kept in the project.
    Custom,
}

/// A spectrum a comparison can take by name: a bundled template or a file
/// of the project (what a host knows; alone, the app's own samples).
#[derive(Clone, Debug, PartialEq)]
pub struct LibrarySource {
    /// `tpl:<id>` or `item:<id>`: how a [`Slot`] and a link name it.
    pub token: String,
    pub name: String,
    pub origin: LibraryOrigin,
    /// `None`: the file is there but carries no spectrum.
    pub spd: Option<Spd>,
    /// Among the sources to add (else only found by a row that names it:
    /// a template outside the demo project).
    pub offered: bool,
}

/// One source, as computed: the row of the table.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub key: u32,
    pub colour: usize,
    pub name: String,
    pub origin: String,
    /// The spectrum after its filter.
    pub spd: Option<Spd>,
    pub result: Option<SourceRow>,
    pub dominant: Option<f64>,
    /// Why there is no result (file or item not here, filter not loaded,
    /// no light in the range).
    pub missing: Option<String>,
    pub filter_note: Option<String>,
    pub shown: bool,
    /// The row waits for its file / its filter's file (a link named it).
    pub placeholder_file: bool,
    pub placeholder_filter: bool,
    pub filtered: bool,
}

/// The table's columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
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

impl Col {
    pub const ALL: [Col; 10] = [
        Col::Source,
        Col::RatioA,
        Col::RatioBase,
        Col::Ler,
        Col::Below,
        Col::Mid,
        Col::Above,
        Col::Peak,
        Col::Dominant,
        Col::DeltaPhi,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Col::Source => "source",
            Col::RatioA => "ratio",
            Col::RatioBase => "base",
            Col::Ler => "ler",
            Col::Below => "below",
            Col::Mid => "mid",
            Col::Above => "above",
            Col::Peak => "peak",
            Col::Dominant => "dominant",
            Col::DeltaPhi => "delta",
        }
    }

    pub fn from_key(key: &str) -> Option<Col> {
        Col::ALL.into_iter().find(|c| c.key() == key)
    }
}

// ---------------------------------------------------------------------------
// Spectra and filters from files
// ---------------------------------------------------------------------------

fn spd_of(wl: &[f64], v: &[f64]) -> Option<Spd> {
    (wl.len() >= 2 && wl.len() == v.len() && v.iter().any(|x| *x > 0.0)).then(|| Spd::new(wl, v))
}

/// A spectrum from points in the editor's format (one per line).
pub fn spd_from_points(text: &str) -> Option<Spd> {
    let input = parse_points(text).ok()?;
    let (wl, v): (Vec<f64>, Vec<f64>) = input.points.into_iter().unzip();
    spd_of(&wl, &v)
}

/// A spectrum of a document's emitter, when it is usable.
pub fn spd_of_distribution(s: &eulumdat::atla::SpectralDistribution) -> Option<Spd> {
    spd_of(&s.wavelengths, &s.values)
}

/// A spectrum from a file's text, by its name: .spdx (TM-27), ATLA / TM-33
/// (.xml / .json, the first emitter's spectrum), .spd / .csv, text in the
/// editor format. LDT / IES carry none.
pub fn spectrum_from_text(name: &str, text: &str) -> Option<Spd> {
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
        if let Ok(s) = crate::spectral::spectrum_from_file(name, text) {
            if let Some(spd) = spd_of(&s.wavelengths, &s.values) {
                return Some(spd);
            }
        }
        return spd_from_points(text);
    }
    None
}

/// The text a typed spectrum is kept as (a project file `<name>.spd`).
pub fn custom_text(name: &str, points: &str) -> String {
    format!("{CUSTOM_MARK}\n# name: {name}\n{}\n", points.trim())
}

/// A transmittance from a file: TM-27 .spdx (spectral quantity
/// transmittance) or text in the editor format.
pub fn filter_from_text(name: &str, text: &str) -> Result<Transmittance, Vec<CurveError>> {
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

// ---------------------------------------------------------------------------
// Names inside a link
// ---------------------------------------------------------------------------

/// A name as it stands inside a link's list: everything but letters,
/// digits and `-_.!*'()` percent-encoded (so `,`, `:` and `~`, which the
/// list itself uses, never occur in one).
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The name [`enc`] was made from (text that is no such encoding comes back
/// as it is).
pub fn dec(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// A link token of a slot: `a`, `bb`, `lum`, `tpl:<id>`,
/// `item:<id>:<name>`, `file:<name>`, each with `~<filter>` when it has a
/// filter (`ideal:lp500`, or a measured filter's name; names encoded).
pub fn slot_token(s: &Slot) -> String {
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
pub fn slot_from_token(token: &str, key: u32, colour: usize, legacy_cut: f64) -> Option<Slot> {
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
// The rows
// ---------------------------------------------------------------------------

/// The label of an ideal filter (template name when it is one).
pub fn ideal_label(t: &UiWeightingCompare, f: &IdealFilter) -> String {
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

/// What a measured filter's values were read as, and where it ends.
pub fn measured_note(t: &UiWeightingCompare, tr: &Transmittance) -> String {
    format!(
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
    )
}

/// What the slots' spectra are looked up in.
pub struct Lookup<'a> {
    /// The blackbody's temperature.
    pub kelvin: f64,
    /// The loaded luminaire's measured spectrum and its name.
    pub luminaire: Option<&'a Spd>,
    pub luminaire_name: &'a str,
    pub library: &'a [LibrarySource],
}

/// The table rows for the slots: names and notes in the language of `t`,
/// numbers for `observer` (the screen, and the report, which may be in
/// another language).
pub fn sources(
    slots: &[Slot],
    t: &UiWeightingCompare,
    with: &Lookup<'_>,
    curve: Option<&WeightingCurve>,
    observer: Observer,
) -> Vec<Source> {
    let range = curve.map(compared_range).unwrap_or((380.0, 780.0));
    let listed = |token: String| with.library.iter().find(|s| s.token == token);
    slots
        .iter()
        .map(|s| {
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
                    fill(&t.src_bb, &[("{t}", format!("{:.0}", with.kelvin))]),
                    builtin,
                    Some(
                        Reference::Blackbody {
                            kelvin: with.kelvin,
                        }
                        .spectrum(),
                    ),
                    None,
                    false,
                ),
                Kind::Luminaire => (
                    fill(
                        &t.src_luminaire,
                        &[("{name}", with.luminaire_name.to_string())],
                    ),
                    t.origin_luminaire.clone(),
                    with.luminaire.cloned(),
                    with.luminaire.is_none().then(|| t.no_spectrum.clone()),
                    false,
                ),
                Kind::Template { id, name } => {
                    let found = listed(format!("tpl:{id}"));
                    (
                        found.map_or_else(|| name.clone(), |f| f.name.clone()),
                        t.origin_template.clone(),
                        found.and_then(|f| f.spd.clone()),
                        found
                            .is_none()
                            .then(|| fill(&t.missing_template, &[("{name}", name.clone())])),
                        false,
                    )
                }
                Kind::Item { id, name } => {
                    let found = listed(format!("item:{id}"));
                    let custom = found.is_some_and(|f| f.origin == LibraryOrigin::Custom);
                    (
                        found.map_or_else(|| name.clone(), |f| f.name.clone()),
                        if custom {
                            t.origin_custom.clone()
                        } else {
                            t.origin_project.clone()
                        },
                        found.and_then(|f| f.spd.clone()),
                        found
                            .is_none()
                            .then(|| fill(&t.placeholder_item, &[("{name}", name.clone())])),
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
                            filter_note = Some(measured_note(t, tr));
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
            Source {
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
                filtered: s.filter.is_some(),
            }
        })
        .collect()
}

/// The first column of a row: the ratio to the curve's reference (A or
/// D65), or, for a curve without one, its first own value.
pub fn main_value(x: &SourceRow) -> Option<f64> {
    if x.dose.not_covered().is_some() {
        // the curve's range was not measured: unknown, not a small number
        return None;
    }
    x.ratio_to_reference()
        .or_else(|| x.extras.first().map(|m| m.value))
}

/// The heading of that column, and the quantity's name in the CSV.
pub fn main_heading(
    t: &UiWeightingCompare,
    tw: &UiWeighting,
    curve: Option<&WeightingCurve>,
) -> (String, String) {
    match curve.map(|c| c.reference()) {
        Some(RatioReference::D65) => (t.col_ratio_d65.clone(), "ratio_to_d65".into()),
        Some(RatioReference::None) => {
            let c = curve.unwrap();
            let probe = extra_metrics(&Spd::new(&[550.0, 555.0, 560.0], &[0.0, 1.0, 0.0]), c);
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

/// The baseline row's ratio to illuminant A (its own row: 1).
pub fn base_ratio(sources: &[Source], baseline: Option<u32>) -> Option<f64> {
    let b = baseline?;
    sources
        .iter()
        .find(|x| x.key == b)?
        .result
        .as_ref()
        .and_then(SourceRow::known_ratio_to_a)
}

/// A row's number in a column (what it is sorted by).
pub fn value(r: &Source, col: Col, base: Option<f64>) -> Option<f64> {
    let x = r.result.as_ref()?;
    Some(match col {
        Col::Source => return None,
        Col::RatioA => main_value(x)?,
        Col::RatioBase => relative_to(x.known_ratio_to_a()?, base?)?,
        Col::Ler => x.ler_lm_per_w,
        Col::Below => x.dose.shares[0],
        Col::Mid => x.dose.shares[1],
        Col::Above => x.dose.shares[2],
        Col::Peak => x.peak_nm,
        Col::Dominant => r.dominant?,
        Col::DeltaPhi => x.delta_phi?,
    })
}

/// The rows in the table's order: as added, or by a column (rows without a
/// value last).
pub fn sorted(sources: &[Source], base: Option<f64>, sort: Option<(Col, bool)>) -> Vec<&Source> {
    let mut v: Vec<&Source> = sources.iter().collect();
    if let Some((col, desc)) = sort {
        let turned = |ord: std::cmp::Ordering| if desc { ord.reverse() } else { ord };
        v.sort_by(|a, b| {
            if col == Col::Source {
                return turned(a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            }
            // (a row without a value is last, whichever way the others go)
            match (value(a, col, base), value(b, col, base)) {
                (Some(x), Some(y)) => turned(x.total_cmp(&y)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
        });
    }
    v
}

/// A row's nine numbers as the table and the report show them (after the
/// source's name): main value, × baseline, LER, the three shares, peak,
/// dominant wavelength, δΦv.
pub fn cells(r: &Source, base: Option<f64>) -> [String; 9] {
    let dash = || "–".to_string();
    let pct = |x: f64| format!("{:.0} %", x * 100.0);
    let res = r.result.as_ref();
    let is_ratio = res.is_some_and(|x| x.ratio_to_reference().is_some());
    let main = res
        .and_then(main_value)
        .map(|v| {
            if is_ratio {
                ratio_text(v)
            } else {
                metric_value(&ExtraMetric {
                    id: "",
                    value: v,
                    unit: "",
                })
            }
        })
        .unwrap_or_else(dash);
    let shares = res.map(|x| x.dose.shares);
    [
        main,
        res.and_then(|x| relative_to(x.known_ratio_to_a()?, base?))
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
}

/// The headings of the table's ten columns.
pub fn headings(loc: &Locale, curve: Option<&WeightingCurve>) -> [String; 10] {
    let (t, tw) = (&loc.ui.weighting_compare, &loc.ui.weighting);
    let range = curve.map(compared_range).unwrap_or((380.0, 780.0));
    [
        t.col_source.clone(),
        main_heading(t, tw, curve).0,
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
        loc.ui.observer.col_delta.clone(),
    ]
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The table as CSV, in the order of `rows`.
pub fn csv(
    rows: &[&Source],
    base: Option<f64>,
    base_name: &str,
    quantity: &str,
    observer: Observer,
    curve: &WeightingCurve,
) -> String {
    let range = compared_range(curve);
    let mut out = String::from(
        "source,origin,value,quantity,ratio_to_baseline,baseline,ler_lm_per_w,observer,range_nm,share_below_450nm,share_450_550nm,share_above_550nm,peak_nm,dominant_nm,delta_phi_percent,curve\n",
    );
    for r in rows {
        let f = |v: Option<f64>, d: usize| v.map(|x| format!("{x:.d$}")).unwrap_or_default();
        let res = r.result.as_ref();
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}–{},{},{},{},{},{},{},{}\n",
            csv_field(&r.name),
            csv_field(&r.origin),
            f(res.and_then(main_value), 6),
            csv_field(quantity),
            f(
                res.and_then(|x| relative_to(x.known_ratio_to_a()?, base?)),
                4
            ),
            csv_field(base_name),
            f(res.map(|x| x.ler_lm_per_w), 1),
            observer.id(),
            num(range.0),
            num(range.1),
            f(res.map(|x| x.dose.shares[0]), 4),
            f(res.map(|x| x.dose.shares[1]), 4),
            f(res.map(|x| x.dose.shares[2]), 4),
            f(res.map(|x| x.peak_nm), 0),
            f(r.dominant, 1),
            f(res.and_then(|x| x.delta_phi), 4),
            csv_field(&curve.name),
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// Charts
// ---------------------------------------------------------------------------

/// Where a chart is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// On the screen, over its own surface.
    Screen { dark: bool },
    /// In a file or a report: on white.
    Paper,
}

struct ChartStyle {
    bg: Option<&'static str>,
    fg: &'static str,
    grid: &'static str,
    muted: &'static str,
    series: [&'static str; 6],
    curve: &'static str,
}

fn style(look: Look) -> ChartStyle {
    match look {
        Look::Screen { dark: true } => ChartStyle {
            bg: None,
            fg: "#e6edf3",
            grid: "#30363d",
            muted: "#8b949e",
            series: SERIES_DARK,
            curve: CURVE_DARK,
        },
        _ => ChartStyle {
            bg: (look == Look::Paper).then_some("#ffffff"),
            fg: "#1f2328",
            grid: "#d8dee4",
            muted: "#57606a",
            series: SERIES_LIGHT,
            curve: CURVE_LIGHT,
        },
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

const CHART_WIDTH: f64 = 760.0;
const CHART_TOP: f64 = 30.0;
const PLOT_HEIGHT: f64 = 220.0;

/// The size of a chart whose legend has `entries` entries (two columns
/// under the plot).
pub fn chart_size(entries: usize) -> (f64, f64) {
    let rows = entries.div_ceil(2) as f64;
    (
        CHART_WIDTH,
        CHART_TOP + PLOT_HEIGHT + 34.0 + rows * 18.0 + 6.0,
    )
}

/// The plot's mapping.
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

/// Frame of both charts: wavelength grid and ticks, y ticks 0 / 0.5 / 1 on
/// the left (and on the right when `right_label` is set), the title, and
/// the legend under the plot. Returns the SVG's start and the plot mapping.
fn chart_start(
    title: &str,
    range: (f64, f64),
    legend: &[(String, &'static str, bool)],
    st: &ChartStyle,
    left_label: &str,
    right_label: Option<&str>,
) -> (String, Frame) {
    let (w, h) = chart_size(legend.len());
    let (left, right, top) = (
        48.0,
        if right_label.is_some() { 48.0 } else { 16.0 },
        CHART_TOP,
    );
    let ph = PLOT_HEIGHT;
    let f = Frame {
        left,
        top,
        pw: w - left - right,
        ph,
        lo: range.0,
        hi: range.1,
    };
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="100%" style="font-family:system-ui,-apple-system,sans-serif;font-size:11px">"#
    );
    if let Some(bg) = st.bg {
        svg.push_str(&format!(r#"<rect width="{w}" height="{h}" fill="{bg}"/>"#));
    }
    svg.push_str(&format!(
        r#"<text x="{left}" y="18" fill="{fg}" font-size="12.5" font-weight="600">{title}</text>"#,
        fg = st.fg,
        title = html_escape(title)
    ));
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
        // the label fits its column (11 px text ≈ 6.4 px per character)
        let max_chars = ((f.pw / 2.0 - 30.0) / 6.4).max(8.0) as usize;
        let mut text = label.clone();
        if text.chars().count() > max_chars {
            text = text.chars().take(max_chars - 1).collect::<String>() + "…";
        }
        svg.push_str(&format!(
            r#"<line x1="{lx:.1}" y1="{0:.1}" x2="{1:.1}" y2="{0:.1}" stroke="{colour}" stroke-width="2.5"{dash}/><text x="{2:.1}" y="{3:.1}" fill="{4}">{5}</text>"#,
            ly - 4.0,
            lx + 18.0,
            lx + 24.0,
            ly,
            st.fg,
            html_escape(&text),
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

/// The sources the first chart draws: shown, with a spectrum.
pub fn spectra_series(sources: &[Source]) -> Vec<&Source> {
    sources
        .iter()
        .filter(|r| r.shown && r.spd.is_some())
        .collect()
}

/// The sources the second chart draws, each at the same illuminance.
fn weighted_series<'a>(sources: &'a [Source], curve: &WeightingCurve) -> Vec<(&'a Source, Spd)> {
    sources
        .iter()
        .filter(|r| r.shown)
        .filter_map(|r| Some((r, at_equal_illuminance(r.spd.as_ref()?, curve)?)))
        .collect()
}

/// How many sources the second chart draws (its legend's entries).
pub fn weighted_count(sources: &[Source], curve: &WeightingCurve) -> usize {
    weighted_series(sources, curve).len()
}

/// Every shown spectrum normalised to its peak, and the weighting curve on
/// the same 0–1 scale (right axis, dashed).
pub fn spectra_svg(
    sources: &[Source],
    curve: &WeightingCurve,
    curve_label: &str,
    look: Look,
    t: &UiWeightingCompare,
) -> String {
    let st = style(look);
    let range = compared_range(curve);
    let nm = grid_nm(range);
    let shown = spectra_series(sources);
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
            r#"<path d="{}" fill="none" stroke="{}" stroke-width="2" stroke-linejoin="round"/>"#,
            polyline(&f, &nm, &v),
            st.series[r.colour % 6],
        ));
    }
    let c: Vec<f64> = nm.iter().map(|l| curve.value_at(*l)).collect();
    svg.push_str(&format!(
        r#"<path d="{}" fill="none" stroke="{}" stroke-width="2" stroke-dasharray="5 3"/>"#,
        polyline(&f, &nm, &c),
        st.curve,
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
pub fn weighted_svg(
    sources: &[Source],
    curve: &WeightingCurve,
    look: Look,
    t: &UiWeightingCompare,
) -> String {
    let st = style(look);
    let range = compared_range(curve);
    let nm = grid_nm(range);
    let series: Vec<(&Source, Vec<f64>)> = weighted_series(sources, curve)
        .into_iter()
        .map(|(r, eq)| {
            let v: Vec<f64> = nm
                .iter()
                .map(|l| eq.value_at(*l) * curve.dose_weight(*l))
                .collect();
            (r, v)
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
            r#"<path d="{line} L{:.1},{:.1} L{:.1},{:.1} Z" fill="{colour}" opacity="0.16"/><path d="{line}" fill="none" stroke="{colour}" stroke-width="2" stroke-linejoin="round"/>"#,
            f.x(range.1),
            f.y(0.0),
            f.x(range.0),
            f.y(0.0),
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
// The report
// ---------------------------------------------------------------------------

/// What a report is made for.
pub struct ReportInput<'a> {
    pub slots: &'a [Slot],
    /// The table's order (row keys).
    pub order: &'a [u32],
    pub baseline: Option<u32>,
    pub with: Lookup<'a>,
    pub curve: &'a WeightingCurve,
    /// The curve's id for the file's name (`ppix`, `saved:mine`, `draft`).
    pub curve_id: &'a str,
    pub observer: Observer,
    pub date: &'a str,
}

/// The "Compare sources" report as Typst source, and its file name. The
/// rows are built again in the report's language (`loc`).
pub fn compare_report(loc: &Locale, input: &ReportInput<'_>) -> (String, String) {
    use eulumdat_typst::{Block, Field};
    let t = &loc.ui.weighting_compare;
    let tw = &loc.ui.weighting;
    let to = &loc.ui.observer;
    let (curve, observer) = (input.curve, input.observer);
    let v10 = observer != Observer::V2;
    let rows = sources(input.slots, t, &input.with, Some(curve), observer);
    let mut ordered: Vec<&Source> = input
        .order
        .iter()
        .filter_map(|k| rows.iter().find(|r| r.key == *k))
        .collect();
    for r in &rows {
        if !input.order.contains(&r.key) {
            ordered.push(r);
        }
    }
    let base_row = input
        .baseline
        .and_then(|b| rows.iter().find(|r| r.key == b));
    let base = base_ratio(&rows, input.baseline);
    let range = compared_range(curve);

    let mut b = curve_blocks(tw, curve);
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
    let table_rows: Vec<Vec<String>> = ordered
        .iter()
        .map(|r| {
            let mut source = vec![r.name.clone(), r.origin.clone()];
            source.extend(r.filter_note.clone());
            source.extend(r.missing.clone());
            let mut row = vec![source.join("\n")];
            row.extend(cells(r, base));
            row
        })
        .collect();
    b.push(Block::Table {
        header: headings(loc, Some(curve)).to_vec(),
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
        if let Some(note) = r
            .result
            .as_ref()
            .and_then(|x| crate::weighting::not_covered_note(tw, &x.dose))
        {
            b.push(Block::Warning(format!("{}: {note}", r.name)));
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
        Look::Paper,
        t,
    )));
    b.push(Block::Chart(weighted_svg(&rows, curve, Look::Paper, t)));
    b.push(Block::Heading(tw.report_notes.clone()));
    b.push(Block::Paragraph(t.note_fixed.clone()));

    let report = eulumdat_typst::WeightingReport {
        title: t.title.clone(),
        subtitle: curve_name,
        date: input.date.to_string(),
        lang: loc.meta.code.clone(),
        blocks: b,
        references_title: tw.report_references.clone(),
        references: references(
            tw,
            curve,
            Needs {
                illuminant_a: curve.reference() == RatioReference::IlluminantA
                    || input.slots.iter().any(|s| matches!(s.kind, Kind::A)),
                d65: curve.reference() == RatioReference::D65,
                blackbody: input.slots.iter().any(|s| matches!(s.kind, Kind::Bb)),
                // the δΦv column: observer comparison of Fryc et al. 2026
                observer_10: true,
            },
        ),
        footer: footer(tw),
    };
    let file = format!("weighting_comparison_{}.pdf", file_part(input.curve_id));
    (eulumdat_typst::generate_weighting_report(&report), file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eulumdat_spectrum::weighting::builtin_curve;

    fn led() -> Spd {
        let loaded = eulumdat::parse_spd(include_str!("../demo/demo_led_3000k.spd")).unwrap();
        Spd::new(&loaded.spd.wavelengths, &loaded.spd.values)
    }

    fn slot(key: u32, kind: Kind, filter: Option<FilterSlot>) -> Slot {
        Slot {
            key,
            colour: key as usize,
            kind,
            filter,
            shown: true,
        }
    }

    #[test]
    fn names_survive_a_link() {
        for name in [
            "lamp.spd",
            "led $#[x] 100 %.spd",
            "a,b:c~d.csv",
            "Größe ü 光谱.spd",
            "",
        ] {
            let e = enc(name);
            assert!(!e.contains([',', ':', '~', ' ']), "{e}");
            assert_eq!(dec(&e), name);
        }
        // what a browser wrote (lower-case hex, an untouched `~`) reads too
        assert_eq!(dec("a%2cb%7Ec~d"), "a,b~c~d");
        // no encoding: as it is
        assert_eq!(dec("100%"), "100%");
        assert_eq!(dec("%zz"), "%zz");
    }

    #[test]
    fn tokens_round_trip() {
        let slots = vec![
            slot(0, Kind::A, None),
            slot(
                1,
                Kind::Bb,
                Some(FilterSlot::Ideal(IdealFilter::LongPass { cut_nm: 500.0 })),
            ),
            slot(2, Kind::Luminaire, None),
            slot(
                3,
                Kind::Template {
                    id: "demo-led-3000k".into(),
                    name: "demo-led-3000k".into(),
                },
                Some(FilterSlot::Ideal(IdealFilter::BandPass {
                    from_nm: 450.0,
                    to_nm: 550.0,
                })),
            ),
            slot(
                4,
                Kind::Item {
                    id: "f12".into(),
                    name: "my lamp, warm.spd".into(),
                },
                Some(FilterSlot::Measured {
                    name: "gel 105~a.txt".into(),
                    trans: None,
                }),
            ),
            slot(
                5,
                Kind::File {
                    name: "x y.spd".into(),
                    spd: None,
                },
                None,
            ),
        ];
        let list: Vec<String> = slots.iter().map(slot_token).collect();
        assert_eq!(list[0], "a");
        assert_eq!(list[1], "bb~ideal:lp500");
        assert_eq!(list[3], "tpl:demo-led-3000k~ideal:bp450-550");
        let joined = list.join(",");
        let back: Vec<Slot> = joined
            .split(',')
            .enumerate()
            .filter_map(|(i, t)| slot_from_token(t, i as u32, i, 500.0))
            .collect();
        assert_eq!(back, slots);
        // an older link's blackbody behind a long-pass
        let old = slot_from_token("bblp", 0, 0, 530.0).unwrap();
        assert_eq!(old.kind, Kind::Bb);
        assert_eq!(
            old.filter,
            Some(FilterSlot::Ideal(IdealFilter::LongPass { cut_nm: 530.0 }))
        );
        assert!(slot_from_token("nothing:x", 0, 0, 500.0).is_none());
    }

    /// The values checked when the comparison was built (ppix): A 1.0000,
    /// a 2700 K blackbody behind an ideal 500 nm long-pass 0.4114.
    #[test]
    fn rows_of_the_references() {
        let loc = Locale::for_code("en");
        let t = &loc.ui.weighting_compare;
        let ppix = builtin_curve("ppix").unwrap();
        let led = led();
        let slots = vec![
            slot(0, Kind::A, None),
            slot(
                1,
                Kind::Bb,
                Some(FilterSlot::Ideal(IdealFilter::LongPass { cut_nm: 500.0 })),
            ),
            slot(2, Kind::Luminaire, None),
            slot(
                3,
                Kind::Template {
                    id: "gone".into(),
                    name: "gone".into(),
                },
                None,
            ),
            slot(
                4,
                Kind::File {
                    name: "missing.spd".into(),
                    spd: None,
                },
                None,
            ),
        ];
        let with = Lookup {
            kelvin: 2700.0,
            luminaire: Some(&led),
            luminaire_name: "Demo LED",
            library: &[],
        };
        let rows = sources(&slots, t, &with, Some(&ppix), Observer::V2);
        let ratio = |i: usize| rows[i].result.as_ref().unwrap().ratio_to_a();
        assert!((ratio(0) - 1.0).abs() < 1e-9);
        assert!((ratio(1) - 0.4114).abs() < 5e-4, "{}", ratio(1));
        assert!((ratio(2) - 0.68).abs() < 0.01, "{}", ratio(2));
        assert_eq!(rows[2].name, "Luminaire: Demo LED");
        assert!(rows[1].name.contains("behind") && rows[1].filtered);
        assert!(
            rows[3].result.is_none()
                && rows[3].missing.as_deref() == Some("gone is not available here")
        );
        assert!(
            rows[4].placeholder_file && rows[4].missing.as_deref() == Some("Load file missing.spd")
        );
        // against the filtered blackbody as the baseline
        let base = base_ratio(&rows, Some(1));
        let c = cells(&rows[0], base);
        assert_eq!(c[0], "1.00");
        assert_eq!(c[1], ratio_text(1.0 / ratio(1)));
        // rows without a value sort last, in both directions
        let by = |desc| -> Vec<u32> {
            sorted(&rows, base, Some((Col::RatioA, desc)))
                .iter()
                .map(|r| r.key)
                .collect()
        };
        assert_eq!(by(true)[..3], [0, 2, 1]);
        assert_eq!(by(false)[..3], [1, 2, 0]);
        assert_eq!(sorted(&rows, base, None).len(), 5);
        // the charts: three spectra and the curve; three areas
        assert_eq!(spectra_series(&rows).len(), 3);
        assert_eq!(weighted_count(&rows, &ppix), 3);
        let svg = spectra_svg(&rows, &ppix, "PPIX", Look::Screen { dark: true }, t);
        assert!(svg.starts_with("<svg") && !svg.contains("<rect"));
        assert!(weighted_svg(&rows, &ppix, Look::Paper, t).contains(r##"fill="#ffffff""##));
        // the CSV: a line per row, the quantity named
        let order = sorted(&rows, base, None);
        let text = csv(
            &order,
            base,
            &rows[1].name,
            "ratio_to_illuminant_a",
            Observer::V2,
            &ppix,
        );
        assert_eq!(text.lines().count(), 6);
        assert!(text.lines().nth(1).unwrap().starts_with(
            "\"Incandescent, CIE illuminant A (2856 K)\",built-in,1.000000,ratio_to_illuminant_a,"
        ));
    }

    #[test]
    fn spectra_and_filters_from_files() {
        let led = include_str!("../demo/demo_led_3000k.spd");
        assert!(spectrum_from_text("led.spd", led).is_some());
        assert!(spectrum_from_text("led.ldt", led).is_none());
        let typed = custom_text("mine", "400 0\n500 1\n600 0.5\n");
        assert!(typed.starts_with(CUSTOM_MARK));
        assert!(spectrum_from_text("mine.spd", &typed).is_some());
        assert!(spectrum_from_text("x.txt", "400 0\n500 0\n").is_none());
        let doc = include_str!("../demo/demo_led_3000k.xml");
        assert!(spectrum_from_text("demo.xml", doc).is_some());
        let filter = filter_from_text("gel.txt", "400 5\n500 60\n600 90\n700 92\n").unwrap();
        assert!(filter.percent);
        assert!(filter_from_text("gel.txt", "400 5\n500 160\n").is_err());
    }

    /// The report in four languages (Chinese → English): it cites what the
    /// comparison used, escapes markup in names and compiles (when the
    /// typst CLI is installed).
    #[test]
    fn compare_report_compiles_and_cites() {
        let led = led();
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
            let loc = crate::weighting::report_locale(&Locale::for_code(code));
            let curve = builtin_curve(id).unwrap();
            let (src, file) = compare_report(
                &loc,
                &ReportInput {
                    slots: &slots,
                    order: &[2, 0, 1, 3],
                    baseline: Some(0),
                    with: Lookup {
                        kelvin: 2700.0,
                        luminaire: Some(&led),
                        luminaire_name: "Demo LED",
                        library: &[],
                    },
                    curve: &curve,
                    curve_id: id,
                    observer: Observer::V2,
                    date: "2026-12-03",
                },
            );
            assert_eq!(file, format!("weighting_comparison_{id}.pdf"));
            // δΦv column → the paper and V10; A and the blackbody are cited
            assert!(src.contains("10.1038/s41598-026-79196-5"));
            assert!(src.contains("10.25039/CIE.DS.sqksu2n5"));
            assert!(src.contains("Planck"));
            assert!(src.contains("2848 K"));
            // the file name's markup characters are escaped
            assert!(src.contains("led \\$\\#\\[x\\].spd"));
            let ok = crate::weighting::typst_cli_compiles(&src, &format!("cmp_{code}_{id}"));
            assert!(ok.is_ok(), "{code} {id}: {}", ok.unwrap_err());
        }
    }
}
