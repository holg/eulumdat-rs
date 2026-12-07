//! Weighting curves and the weighted dose of a light source.
//!
//! A weighting curve says how strongly each wavelength acts on something: a
//! photoreceptor, a molecule, a material. Weighting a spectrum with it and
//! dividing by the spectrum's illuminance gives the dose per lux; dividing
//! that by the same for CIE illuminant A compares the source with
//! incandescent light at the same brightness. This is how Spectrum Lab
//! compares sources for the porphyrins (the molecules behind the light
//! sensitivity of the porphyrias): a comparison of sources, not a safety
//! rating.
//!
//! The weighting itself is [`crate::metrics::weighted_per_photopic`], the
//! path the melanopic DER takes too. What this module adds:
//!
//! - **Curves** ([`WeightingCurve`]): points given as text, resampled onto
//!   one grid ([`GRID_START_NM`]–[`GRID_END_NM`] in [`GRID_STEP_NM`] steps,
//!   linear between the points, zero outside their range), peak 1.0. The
//!   grid starts at 300 nm because porphyrin absorption reaches well below
//!   the 380 nm where the eye's tables begin, and is 1 nm fine because the
//!   porphyrins' main absorption band (Soret, around 400 nm) is only about
//!   15–20 nm wide.
//! - **Text format** ([`parse_curve`]): one point per line, wavelength in nm
//!   then relative value, separated by comma, semicolon, tab or spaces; a
//!   decimal comma is read when the separator is not a comma. `#` starts a
//!   comment; `# key: value` comments are kept as metadata (the built-in
//!   curves' data files carry source, medium, range, step and licence that
//!   way). A first line without any number is a header. The editor and
//!   loaded files go through this one parser.
//! - **Dose** ([`weighted_dose`]): the source spectrum on the grid, its dose
//!   per lux relative to illuminant A (A = 1.0), and the shares of the dose
//!   below 450 nm, 450–550 nm and above 550 nm. Source and illuminant A are
//!   integrated over one fixed range ([`compared_range`]: the curve's range
//!   together with [`COMMON_RANGE_NM`]), the dose and the illuminance alike.
//!   Outside the wavelengths it lists, the source spectrum counts as zero
//!   emission (manufacturers list only where the LED emits; nothing is
//!   extrapolated); the curve is zero outside its own range. A spectrum that
//!   stops while still emitting (first or last value above
//!   [`TRUNCATION_SHARE`] of its peak) inside that range is flagged, since
//!   its result may be too low.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::metrics::weighted_per_photopic;
use crate::spd::Spd;
use crate::synth::illuminant_a;
use alloc::format;
use alloc::string::{String, ToString};
use core::fmt;

/// First wavelength of the weighting grid (nm).
pub const GRID_START_NM: f64 = 300.0;
/// Last wavelength of the weighting grid (nm): the near infrared up to
/// where office spectroradiometers usually stop (the long-wavelength preset
/// counts 750–950 nm).
pub const GRID_END_NM: f64 = 950.0;
/// Step of the weighting grid (nm).
pub const GRID_STEP_NM: f64 = 1.0;
/// Number of grid points.
pub const GRID_LEN: usize = 651;

/// A curve needs at least this many points.
pub const MIN_POINTS: usize = 5;
/// A curve must cover at least this range (nm).
pub const MIN_RANGE_NM: (f64, f64) = (380.0, 700.0);
/// Where the dose is split into short, middle and long wavelengths (nm).
pub const BAND_EDGES_NM: [f64; 2] = [450.0, 550.0];
/// Every dose is compared over at least this range (nm), together with the
/// curve's own range (see [`compared_range`]).
pub const COMMON_RANGE_NM: (f64, f64) = (380.0, 780.0);
/// A spectrum whose first or last listed value is above this share of its
/// peak looks cut off while still emitting.
pub const TRUNCATION_SHARE: f64 = 0.01;

fn grid_nm(i: usize) -> f64 {
    GRID_START_NM + i as f64 * GRID_STEP_NM
}

// ---------------------------------------------------------------------------
// Text format
// ---------------------------------------------------------------------------

/// What is wrong with a curve or one of its lines.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveProblem {
    /// A value is not a number (the text as written).
    NotANumber { text: String },
    /// The line does not hold two values.
    FieldCount { found: usize },
    /// The wavelength is not above the one of the line before.
    NotIncreasing { wavelength: f64, previous: f64 },
    /// A negative value.
    Negative { value: f64 },
    /// The whole curve has fewer points than [`MIN_POINTS`].
    TooFewPoints { found: usize, needed: usize },
    /// The whole curve does not reach from [`MIN_RANGE_NM`].0 to .1.
    TooNarrow { first: f64, last: f64 },
    /// Every value is zero (inside the grid).
    AllZero,
    /// A transmittance above 100 % (the value as written, in percent).
    AboveFull { value: f64 },
}

/// A problem, on a line (1-based, as an editor counts) or of the whole curve.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveError {
    pub line: Option<usize>,
    pub problem: CurveProblem,
}

impl fmt::Display for CurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        match &self.problem {
            CurveProblem::NotANumber { text } => write!(f, "\"{text}\" is not a number"),
            CurveProblem::FieldCount { found } => {
                write!(
                    f,
                    "expected a wavelength and a value, found {found} value(s)"
                )
            }
            CurveProblem::NotIncreasing {
                wavelength,
                previous,
            } => write!(
                f,
                "wavelength {wavelength} nm is not above the previous {previous} nm"
            ),
            CurveProblem::Negative { value } => write!(f, "negative value {value}"),
            CurveProblem::TooFewPoints { found, needed } => {
                write!(f, "{found} point(s), at least {needed} needed")
            }
            CurveProblem::TooNarrow { first, last } => write!(
                f,
                "covers {first}–{last} nm, at least {}–{} nm needed",
                MIN_RANGE_NM.0, MIN_RANGE_NM.1
            ),
            CurveProblem::AllZero => write!(f, "every value is zero"),
            CurveProblem::AboveFull { value } => {
                write!(f, "transmittance {value} % is above 100 %")
            }
        }
    }
}

/// A curve as read from text: its points (wavelength nm, value), the line
/// each point came from, and its `# key: value` metadata.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CurveInput {
    pub points: Vec<(f64, f64)>,
    pub lines: Vec<usize>,
    pub metadata: Vec<(String, String)>,
}

impl CurveInput {
    /// A metadata value by key (case-insensitive).
    pub fn meta(&self, key: &str) -> Option<&str> {
        meta_of(&self.metadata, key)
    }
}

fn meta_of<'a>(metadata: &'a [(String, String)], key: &str) -> Option<&'a str> {
    metadata
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

/// One number as written: `400`, `0.25`, `1e-3`, and `0,25` when a decimal
/// comma is allowed. Infinities and NaN are not numbers here.
fn number(field: &str, decimal_comma: bool) -> Option<f64> {
    let field = field.trim();
    if field.is_empty() {
        return None;
    }
    let owned;
    let text = if decimal_comma && field.matches(',').count() == 1 && !field.contains('.') {
        owned = field.replace(',', ".");
        owned.as_str()
    } else {
        field
    };
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// The fields of a line and whether they may use a decimal comma.
fn split_fields(line: &str) -> (Vec<&str>, bool) {
    if line.contains(';') {
        return (line.split(';').map(str::trim).collect(), true);
    }
    if line.contains('\t') {
        return (
            line.split('\t')
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .collect(),
            true,
        );
    }
    if line.contains(',') {
        // "400,0.5" and "400, 0.5": the comma separates; "400 0,5": it is a
        // decimal comma and spaces separate
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() == 2 && parts.iter().all(|p| number(p, false).is_some()) {
            return (parts, false);
        }
    }
    (line.split_whitespace().collect(), true)
}

/// Read a curve from text. Every line problem is reported (with its line),
/// then the checks of the whole curve ([`MIN_POINTS`], [`MIN_RANGE_NM`]),
/// which only run when the lines are clean.
pub fn parse_curve(text: &str) -> Result<CurveInput, Vec<CurveError>> {
    let input = parse_points(text)?;
    let mut errors = Vec::new();
    let n = input.points.len();
    if n < MIN_POINTS {
        errors.push(CurveError {
            line: None,
            problem: CurveProblem::TooFewPoints {
                found: n,
                needed: MIN_POINTS,
            },
        });
    } else {
        let (first, last) = (input.points[0].0, input.points[n - 1].0);
        if first > MIN_RANGE_NM.0 || last < MIN_RANGE_NM.1 {
            errors.push(CurveError {
                line: None,
                problem: CurveProblem::TooNarrow { first, last },
            });
        }
    }
    if errors.is_empty() {
        Ok(input)
    } else {
        Err(errors)
    }
}

/// Read the points of the text format line by line (the same rules as
/// [`parse_curve`], without its checks of the whole curve): also used for
/// spectra and transmittances typed into an editor.
pub fn parse_points(text: &str) -> Result<CurveInput, Vec<CurveError>> {
    let mut input = CurveInput::default();
    let mut errors = Vec::new();
    let mut seen_content = false;
    // the last wavelength read, also from a line whose value is wrong
    let mut previous_wl: Option<f64> = None;

    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            if let Some((k, v)) = comment.split_once(':') {
                let key = k.trim();
                if !key.is_empty() && !key.contains(' ') {
                    input
                        .metadata
                        .push((key.to_ascii_lowercase(), v.trim().to_string()));
                }
            }
            continue;
        }
        let (fields, decimal_comma) = split_fields(line);
        let first_content = !seen_content;
        seen_content = true;
        let numbers: Vec<Option<f64>> = fields.iter().map(|f| number(f, decimal_comma)).collect();
        if first_content && numbers.iter().all(Option::is_none) {
            continue; // a header such as "nm;relative"
        }
        let error = |problem| CurveError {
            line: Some(line_no),
            problem,
        };
        if fields.len() != 2 {
            errors.push(error(CurveProblem::FieldCount {
                found: fields.len(),
            }));
            continue;
        }
        if let Some(wl) = numbers[0] {
            if let Some(previous) = previous_wl {
                if wl <= previous {
                    errors.push(error(CurveProblem::NotIncreasing {
                        wavelength: wl,
                        previous,
                    }));
                    previous_wl = Some(wl);
                    continue;
                }
            }
            previous_wl = Some(wl);
        }
        let (wl, value) = match (numbers[0], numbers[1]) {
            (Some(w), Some(v)) => (w, v),
            (None, _) => {
                errors.push(error(CurveProblem::NotANumber {
                    text: fields[0].to_string(),
                }));
                continue;
            }
            (_, None) => {
                errors.push(error(CurveProblem::NotANumber {
                    text: fields[1].to_string(),
                }));
                continue;
            }
        };
        if value < 0.0 {
            errors.push(error(CurveProblem::Negative { value }));
            continue;
        }
        input.points.push((wl, value));
        input.lines.push(line_no);
    }

    if errors.is_empty() {
        Ok(input)
    } else {
        Err(errors)
    }
}

// ---------------------------------------------------------------------------
// Curves
// ---------------------------------------------------------------------------

/// A weighting curve on the grid ([`GRID_START_NM`]–[`GRID_END_NM`], step
/// [`GRID_STEP_NM`]), peak 1.0, zero outside the range its points cover.
#[derive(Debug, Clone, PartialEq)]
pub struct WeightingCurve {
    pub name: String,
    /// `# key: value` metadata of its text (source, medium, licence, …).
    pub metadata: Vec<(String, String)>,
    /// Number of points it was made from.
    pub points: usize,
    /// The range of those points (nm), as given.
    pub range_nm: (f64, f64),
    values: Vec<f64>,
    /// The highest value as given: [`absolute_at`](Self::absolute_at) =
    /// [`value_at`](Self::value_at) × this (hazard functions and
    /// cross-sections keep their scale this way).
    scale: f64,
}

impl WeightingCurve {
    /// Read, check and resample a curve from text ([`parse_curve`]).
    pub fn from_text(name: &str, text: &str) -> Result<Self, Vec<CurveError>> {
        let input = parse_curve(text)?;
        Self::from_input(name, &input).map_err(|e| alloc::vec![e])
    }

    /// Resample checked points onto the grid and scale the peak to 1.0.
    pub fn from_input(name: &str, input: &CurveInput) -> Result<Self, CurveError> {
        let n = input.points.len();
        if n < 2 {
            return Err(CurveError {
                line: None,
                problem: CurveProblem::TooFewPoints {
                    found: n,
                    needed: MIN_POINTS,
                },
            });
        }
        let wl: Vec<f64> = input.points.iter().map(|p| p.0).collect();
        let v: Vec<f64> = input.points.iter().map(|p| p.1).collect();
        // linear between the points, zero outside their range
        let given = Spd::new(&wl, &v);
        let mut values: Vec<f64> = (0..GRID_LEN).map(|i| given.value_at(grid_nm(i))).collect();
        let peak = values.iter().copied().fold(0.0_f64, f64::max);
        if peak <= 0.0 {
            return Err(CurveError {
                line: None,
                problem: CurveProblem::AllZero,
            });
        }
        for x in &mut values {
            *x /= peak;
        }
        Ok(Self {
            name: name.to_string(),
            metadata: input.metadata.clone(),
            points: n,
            range_nm: (wl[0], wl[n - 1]),
            values,
            // a curve written by `to_text` is peak 1 and says its scale
            scale: peak
                * meta_of(&input.metadata, "scale")
                    .and_then(|v| v.trim().parse::<f64>().ok())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(1.0),
        })
    }

    /// The curve in the units it was given in (not scaled to peak 1).
    pub fn absolute_at(&self, wl_nm: f64) -> f64 {
        self.value_at(wl_nm) * self.scale
    }

    /// The `id` of a built-in curve (`ppix`, `melanopic`, …).
    pub fn id(&self) -> Option<&str> {
        self.meta("id")
    }

    /// What the dose is compared with (`# reference: A | D65 | none`,
    /// default A).
    pub fn reference(&self) -> RatioReference {
        match self.meta("reference").map(str::trim) {
            Some(r) if r.eq_ignore_ascii_case("d65") => RatioReference::D65,
            Some(r) if r.eq_ignore_ascii_case("none") => RatioReference::None,
            _ => RatioReference::IlluminantA,
        }
    }

    /// Energy or photon basis (`# basis: energy | photon`, default energy).
    pub fn basis(&self) -> Basis {
        match self.meta("basis") {
            Some(b) if b.trim().eq_ignore_ascii_case("photon") => Basis::Photon,
            _ => Basis::Energy,
        }
    }

    /// What the curve describes (`# kind:`), when given.
    pub fn kind(&self) -> Option<CurveKind> {
        CurveKind::from_text(self.meta("kind")?)
    }

    /// The selector group of a built-in curve (`# group:`).
    pub fn group(&self) -> Option<PresetGroup> {
        PresetGroup::from_text(self.meta("group")?)
    }

    /// The extra metrics of the curve (`# extra: a, b`).
    pub fn extras(&self) -> Vec<&str> {
        self.meta("extra")
            .map(|e| {
                e.split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// For a D65-referenced curve: ∫D65·s dλ / ∫D65·V dλ, from its
    /// `d65_elr_mw_per_lm` (CIE S 026, K_m = 683.002 lm/W as in the CIE
    /// α-opic Toolbox). The melanopic curve keeps the crate's
    /// [`crate::constants::MEL_PER_LUM_D65`], so its DER is exactly
    /// [`crate::metrics::melanopic_der`].
    pub fn d65_per_photopic(&self) -> Option<f64> {
        if self.id() == Some("melanopic") {
            return Some(crate::constants::MEL_PER_LUM_D65);
        }
        let elr: f64 = self
            .meta("d65_elr_mw_per_lm")?
            .split_whitespace()
            .next()?
            .parse()
            .ok()?;
        Some(elr * 683.002 / 1000.0)
    }

    /// The wavelength a spectrum must reach for a result with this curve
    /// (`# needs_to: 900`): a curve that weights the near infrared says
    /// nothing about a spectrum that was only measured to 780 nm.
    pub fn needs_to(&self) -> Option<f64> {
        self.meta("needs_to")?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }

    /// The weight as used for a dose: the curve, times λ on a photon basis
    /// (photons per joule ∝ λ; the constant cancels in every ratio).
    pub fn dose_weight(&self, wl_nm: f64) -> f64 {
        match self.basis() {
            Basis::Energy => self.value_at(wl_nm),
            Basis::Photon => self.value_at(wl_nm) * wl_nm,
        }
    }

    /// The curve at `wl_nm`: linear between grid points, zero off the grid.
    pub fn value_at(&self, wl_nm: f64) -> f64 {
        if !(GRID_START_NM..=GRID_END_NM).contains(&wl_nm) {
            return 0.0;
        }
        let pos = (wl_nm - GRID_START_NM) / GRID_STEP_NM;
        let i0 = (pos.floor() as usize).min(GRID_LEN - 1);
        let i1 = (i0 + 1).min(GRID_LEN - 1);
        let t = pos - i0 as f64;
        self.values[i0] * (1.0 - t) + self.values[i1] * t
    }

    /// The values on the grid (index `i` = [`GRID_START_NM`] + `i` × step).
    pub fn grid_values(&self) -> &[f64] {
        &self.values
    }

    /// A metadata value by key (case-insensitive).
    pub fn meta(&self, key: &str) -> Option<&str> {
        meta_of(&self.metadata, key)
    }

    /// The resampled curve in the text format: its name and metadata as
    /// comments, then one grid point per line over the range its points
    /// cover (clipped to the grid). Reads back as the same curve.
    pub fn to_text(&self) -> String {
        let mut out = format!("# name: {}\n", self.name);
        for (k, v) in &self.metadata {
            // (the grid's own line is written anew below: a text that was
            // read from an earlier output carries the old one)
            if !["name", "scale", "resampled"]
                .iter()
                .any(|own| k.eq_ignore_ascii_case(own))
            {
                out.push_str(&format!("# {k}: {v}\n"));
            }
        }
        // the values below are peak 1: keep the curve's own scale
        if (self.scale - 1.0).abs() > 1e-12 {
            out.push_str(&format!("# scale: {}\n", self.scale));
        }
        out.push_str(&format!(
            "# resampled: {GRID_START_NM}–{GRID_END_NM} nm grid, step {GRID_STEP_NM} nm, peak 1\n"
        ));
        out.push_str("# nm, relative\n");
        let lo = self.range_nm.0.max(GRID_START_NM);
        let hi = self.range_nm.1.min(GRID_END_NM);
        for (i, v) in self.values.iter().enumerate() {
            let wl = grid_nm(i);
            if wl + 1e-9 >= lo.floor() && wl - 1e-9 <= hi.ceil() {
                out.push_str(&format!("{wl}, {v:.6}\n"));
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Preset fields
// ---------------------------------------------------------------------------

/// What a dose is compared with: the illuminant that gives 1.00.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioReference {
    /// CIE illuminant A (incandescent).
    IlluminantA,
    /// CIE D65, as CIE S 026 defines the α-opic equivalent daylight ratios.
    D65,
    /// No reference: the preset reports absolute or per-lux values.
    None,
}

/// Energy (radiant power) or photon (photon flux) basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    Energy,
    /// The spectrum is converted to photons (× λ) before weighting, for the
    /// source and the reference alike.
    Photon,
}

/// What a curve describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveKind {
    ActionSpectrum,
    Absorption,
    Sensitivity,
    Hazard,
    Physical,
}

impl CurveKind {
    fn from_text(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "action spectrum" => Self::ActionSpectrum,
            "absorption" => Self::Absorption,
            "sensitivity" => Self::Sensitivity,
            "hazard" => Self::Hazard,
            "physical" => Self::Physical,
            _ => return None,
        })
    }
}

/// The selector group of a built-in curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetGroup {
    Vision,
    Health,
    DarkSky,
    Plants,
}

impl PresetGroup {
    /// In the order the selector shows them.
    pub const ALL: [PresetGroup; 4] = [Self::Vision, Self::Health, Self::DarkSky, Self::Plants];

    fn from_text(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "vision" => Self::Vision,
            "health" => Self::Health,
            "dark sky" | "dark_sky" => Self::DarkSky,
            "plants" => Self::Plants,
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Built-in curves
// ---------------------------------------------------------------------------

/// Protoporphyrin IX absorbance, digitized from Sernicola et al. 2021 (CC BY
/// 4.0); the file carries source, licence and changes as metadata.
const PROTOPORPHYRIN_IX: &str = include_str!("../data/weighting/protoporphyrin-ix-absorbance.txt");

/// The data files of the built-in curves whose licence allows
/// redistribution (in git and in the crate).
const DATA_FILES: &[&str] = &[
    PROTOPORPHYRIN_IX,
    include_str!("../data/weighting/cie-s026-s-cone.txt"),
    include_str!("../data/weighting/cie-s026-m-cone.txt"),
    include_str!("../data/weighting/cie-s026-l-cone.txt"),
    include_str!("../data/weighting/cie-s026-rhodopic.txt"),
    include_str!("../data/weighting/phytochrome-pr-lagarias1987.txt"),
    include_str!("../data/weighting/phytochrome-pfr-lagarias1987.txt"),
    // PhotochemCAD (Lindsey Lab), CC BY 4.0 with permission
    // (docs/licenses/photochemcad.txt)
    include_str!("../data/weighting/photochemcad-npor017-uro1.txt"),
    include_str!("../data/weighting/photochemcad-npor014-uro3.txt"),
];

/// Curves whose redistribution permission is requested but not yet
/// granted: kept out of git and the crates.io package
/// (`data/weighting-restricted/`, git-ignored) and built only into our own
/// site (feature `restricted-weightings`). Each file says so in its
/// `# permission:` line.
#[cfg(feature = "restricted-weightings")]
const RESTRICTED_FILES: &[&str] = &[
    include_str!("../data/weighting-restricted/icnirp-2013-blue-light-hazard.txt"),
    include_str!("../data/weighting-restricted/icnirp-2013-aphakic-hazard.txt"),
    include_str!("../data/weighting-restricted/mccree-1972-lettuce.txt"),
];
#[cfg(not(feature = "restricted-weightings"))]
const RESTRICTED_FILES: &[&str] = &[];

/// The order the built-in curves are offered in (by group).
const PRESET_ORDER: &[&str] = &[
    "s_cone",
    "m_cone",
    "l_cone",
    "rhodopic",
    "melanopic",
    "scotopic",
    "ppix",
    "uro1",
    "uro3",
    "blue_light_hazard",
    "aphakic_hazard",
    "nir",
    "rayleigh",
    "par",
    "mccree",
    "phytochrome",
];

fn meta(k: &str, v: &str) -> (String, String) {
    (k.to_string(), v.to_string())
}

/// A curve made in code from points and metadata.
fn code_curve(points: Vec<(f64, f64)>, metadata: Vec<(String, String)>) -> WeightingCurve {
    let name = meta_of(&metadata, "name").unwrap_or("curve").to_string();
    let input = CurveInput {
        lines: (1..=points.len()).collect(),
        points,
        metadata,
    };
    WeightingCurve::from_input(&name, &input).expect("a built-in curve is valid")
}

fn lut_points(table: &[f64]) -> Vec<(f64, f64)> {
    table
        .iter()
        .enumerate()
        .map(|(i, v)| {
            (
                crate::lut::LUT_START_NM + i as f64 * crate::lut::LUT_STEP_NM,
                *v,
            )
        })
        .collect()
}

/// The CIE S 026 melanopic action spectrum of [`crate::lut`] as a curve
/// (5 nm, the table of [`crate::metrics::melanopic_der`]: kept so that the
/// melanopic results do not change).
fn melanopic_curve() -> WeightingCurve {
    code_curve(
        lut_points(&crate::lut::S_MEL),
        alloc::vec![
            meta("id", "melanopic"),
            meta("name", "Melanopic action spectrum (CIE S 026)"),
            meta("kind", "action spectrum"),
            meta("group", "vision"),
            meta("reference", "D65"),
            meta("basis", "energy"),
            meta("quantity", "melanopic DER"),
            meta(
                "source",
                "CIE S 026:2018, Table 2: melanopic action spectrum s_mel(λ), every fifth value of the dataset \"CIE alpha-opic action spectra\", https://doi.org/10.25039/CIE.DS.vqqhzp5a",
            ),
            meta("range", "380–780 nm"),
            meta("step", "5 nm"),
            meta(
                "licence",
                "CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/)",
            ),
        ],
    )
}

/// CIE 1951 scotopic V′(λ) of [`crate::lut`] (the S/P ratio's table).
fn scotopic_curve() -> WeightingCurve {
    code_curve(
        lut_points(&crate::lut::V_SCOTOPIC),
        alloc::vec![
            meta("id", "scotopic"),
            meta("name", "Scotopic luminous efficiency V′(λ) (CIE 1951)"),
            meta("kind", "sensitivity"),
            meta("group", "vision"),
            meta("reference", "A"),
            meta("basis", "energy"),
            meta("extra", "sp_ratio"),
            meta(
                "source",
                "CIE 1951 scotopic V′(λ) (= the rhodopic action spectrum of CIE S 026:2018), every fifth value of the dataset \"CIE alpha-opic action spectra\", https://doi.org/10.25039/CIE.DS.vqqhzp5a",
            ),
            meta("range", "380–780 nm"),
            meta("step", "5 nm"),
            meta(
                "licence",
                "CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/)",
            ),
        ],
    )
}

/// Rayleigh scattering, λ⁻⁴, 1.0 at 380 nm (a formula, no data).
fn rayleigh_curve() -> WeightingCurve {
    code_curve(
        (380..=780)
            .map(|nm| (nm as f64, (380.0 / nm as f64).powi(4)))
            .collect(),
        alloc::vec![
            meta("id", "rayleigh"),
            meta("name", "Rayleigh scattering λ⁻⁴"),
            meta("kind", "physical"),
            meta("group", "dark sky"),
            meta("reference", "A"),
            meta("basis", "energy"),
            meta(
                "source",
                "formula: weight (380 nm / λ)⁴, i.e. λ⁻⁴ normalised to 1.0 at 380 nm (molecular scattering, Rayleigh)",
            ),
            meta("range", "380–780 nm"),
            meta(
                "note",
                "Relative strength of molecular scattering in clear air. Indicates how strongly a spectrum contributes to skyglow; ignores aerosols and the eye's sensitivity.",
            ),
        ],
    )
}

/// PAR, 1 from 400 to 700 nm on a photon basis (a definition, no data).
fn par_curve() -> WeightingCurve {
    code_curve(
        (400..=700).map(|nm| (nm as f64, 1.0)).collect(),
        alloc::vec![
            meta("id", "par"),
            meta(
                "name",
                "Photosynthetically active radiation (PAR, 400–700 nm)"
            ),
            meta("kind", "physical"),
            meta("group", "plants"),
            meta("reference", "none"),
            meta("basis", "photon"),
            meta("extra", "ppf_per_lm, ppf_per_w"),
            meta(
                "source",
                "definition: every photon from 400 to 700 nm counts 1, outside 0 (photosynthetic photon flux)",
            ),
            meta("range", "400–700 nm"),
        ],
    )
}

/// Near infrared 750–950 nm: every watt in the band counts 1 (a band, not
/// an action spectrum; none is published).
fn nir_curve() -> WeightingCurve {
    let (lo, hi) = NIR_BAND_NM;
    code_curve(
        (lo as i32..=hi as i32).map(|nm| (nm as f64, 1.0)).collect(),
        alloc::vec![
            meta("id", "nir"),
            meta("aliases", "near-infrared, long-wavelength"),
            meta("name", "Near infrared (750–950 nm)"),
            meta("kind", "physical"),
            meta("group", "health"),
            meta("reference", "A"),
            meta("basis", "energy"),
            meta(
                "extra",
                "nir_mw_per_lm, red_nir_mw_per_lm, soret_mw_per_lm"
            ),
            meta("needs_to", "900"),
            meta(
                "source",
                "definition: radiant power from 750 to 950 nm counts 1, outside 0. The bands follow Meihami K, Unwin Teji J, Barrett E, Jeffery G (2026), \"Importance of the Unseen: Near-Infrared Light Regulates Human Glucose Levels in the Built Environment\", bioRxiv preprint (not peer reviewed), https://doi.org/10.64898/2026.09.06.747571: irradiance above 750 nm of its Table 2, the 670–900 nm and 420–450 nm bands of its text",
            ),
            meta("status", "preprint, not peer reviewed"),
            meta("range", "750–950 nm"),
            meta(
                "note",
                "How much near-infrared radiation a source gives per lux. The preprint reports an effect of added 850 nm light on blood glucose in 24 men; it gives no action spectrum, and this is no statement about health.",
            ),
        ],
    )
}

/// Every curve that comes with this build, hidden companions included.
fn all_curves() -> Vec<WeightingCurve> {
    let mut out = Vec::new();
    for text in DATA_FILES.iter().chain(RESTRICTED_FILES) {
        // the whole-curve checks are for curves typed in; a published curve
        // may cover less (S-cone-opic: 390–615 nm)
        if let Ok(input) = parse_points(text) {
            let name = input.meta("name").unwrap_or("curve").to_string();
            if let Ok(c) = WeightingCurve::from_input(&name, &input) {
                out.push(c);
            }
        }
    }
    out.push(melanopic_curve());
    out.push(scotopic_curve());
    out.push(rayleigh_curve());
    out.push(par_curve());
    out.push(nir_curve());
    let rank = |c: &WeightingCurve| {
        c.id()
            .and_then(|id| PRESET_ORDER.iter().position(|p| *p == id))
            .unwrap_or(PRESET_ORDER.len())
    };
    out.sort_by_key(rank);
    out
}

/// The weighting curves that come with the crate, in the order they are
/// offered (by [`PresetGroup`]), each with its source in the metadata
/// (`id`, `name`, `kind`, `group`, `reference`, `basis`, `extra`, `source`,
/// `medium`, `range`, `step`, `licence`, `changes`, `note`, `permission`
/// where they apply). A data file follows the text format of
/// [`parse_curve`].
pub fn builtin_curves() -> Vec<WeightingCurve> {
    all_curves()
        .into_iter()
        .filter(|c| c.meta("hidden").is_none())
        .collect()
}

/// A built-in curve by its `id` or one of its `aliases` (case-insensitive;
/// `protoporphyrin-ix` = `ppix`), hidden companions included.
pub fn builtin_curve(id: &str) -> Option<WeightingCurve> {
    all_curves().into_iter().find(|c| {
        c.meta("id").is_some_and(|i| i.eq_ignore_ascii_case(id))
            || c.meta("aliases")
                .is_some_and(|a| a.split(',').any(|x| x.trim().eq_ignore_ascii_case(id)))
    })
}

// ---------------------------------------------------------------------------
// Dose
// ---------------------------------------------------------------------------

/// The weighted dose of a source, compared with illuminant A.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeightedDose {
    /// Weighted dose per lux of the source over the same of CIE illuminant
    /// A: 1.0 = as much as incandescent light at the same illuminance,
    /// below 1 = less.
    pub ratio_to_a: f64,
    /// Shares of the source's weighted dose below 450 nm, from 450 to
    /// 550 nm and above 550 nm (sum 1), over [`range_nm`](Self::range_nm).
    pub shares: [f64; 3],
    /// The wavelengths compared (nm), the same for the source and for
    /// illuminant A: [`compared_range`] of the curve.
    pub range_nm: (f64, f64),
    /// The first and last wavelength the spectrum lists (nm). Outside them it
    /// counts as zero emission.
    pub spectrum_nm: (f64, f64),
    /// The spectrum's first and last listed values over its peak.
    pub edge_share: (f64, f64),
    /// What the curve compares with ([`WeightingCurve::reference`]).
    pub reference: RatioReference,
    /// The ratio to that reference: [`ratio_to_a`](Self::ratio_to_a) for
    /// A; the α-opic equivalent daylight efficacy ratio (DER) for D65;
    /// `None` when the curve has no reference.
    pub ratio_to_reference: Option<f64>,
    /// The wavelength the curve needs a spectrum to reach
    /// ([`WeightingCurve::needs_to`]).
    pub needs_to: Option<f64>,
}

impl WeightedDose {
    /// The first listed wavelength when the spectrum starts inside the
    /// compared range (below it the spectrum counts as zero).
    pub fn no_data_below(&self) -> Option<f64> {
        (self.spectrum_nm.0 > self.range_nm.0).then_some(self.spectrum_nm.0)
    }

    /// The last listed wavelength when the spectrum ends inside the compared
    /// range (above it the spectrum counts as zero).
    pub fn no_data_above(&self) -> Option<f64> {
        (self.spectrum_nm.1 < self.range_nm.1).then_some(self.spectrum_nm.1)
    }

    /// The spectrum's last wavelength when it ends before the one the curve
    /// needs ([`WeightingCurve::needs_to`]): the weighted range was not
    /// measured, so the ratio is not a result (it only counts what the
    /// spectrum lists) and is to be shown as unknown.
    pub fn not_covered(&self) -> Option<f64> {
        self.needs_to
            .filter(|n| self.spectrum_nm.1 < *n)
            .map(|_| self.spectrum_nm.1)
    }

    /// Where the spectrum starts while still emitting (first value above
    /// [`TRUNCATION_SHARE`] of the peak) inside the compared range: the
    /// emission below it is missing, the result may be too low.
    pub fn truncated_below(&self) -> Option<f64> {
        self.no_data_below()
            .filter(|_| self.edge_share.0 > TRUNCATION_SHARE)
    }

    /// Where the spectrum ends while still emitting inside the compared
    /// range (see [`truncated_below`](Self::truncated_below)).
    pub fn truncated_above(&self) -> Option<f64> {
        self.no_data_above()
            .filter(|_| self.edge_share.1 > TRUNCATION_SHARE)
    }
}

/// The wavelengths a dose with `curve` is compared over (nm): the curve's
/// range together with [`COMMON_RANGE_NM`], on the grid. The same for every
/// spectrum, so a spectrum listed over fewer wavelengths is compared with the
/// whole of illuminant A.
pub fn compared_range(curve: &WeightingCurve) -> (f64, f64) {
    let steps = |nm: f64| (nm - GRID_START_NM) / GRID_STEP_NM;
    let at = |k: f64| (GRID_START_NM + k * GRID_STEP_NM).clamp(GRID_START_NM, GRID_END_NM);
    (
        at(steps(curve.range_nm.0.min(COMMON_RANGE_NM.0)).floor()),
        at(steps(curve.range_nm.1.max(COMMON_RANGE_NM.1)).ceil()),
    )
}

/// The weighted dose of `spd` with `curve`, relative to illuminant A, over
/// [`compared_range`]. The spectrum counts as zero outside the wavelengths
/// it lists. `None` when it has no light in that range, or the curve no
/// weight where it is.
pub fn weighted_dose(spd: &Spd, curve: &WeightingCurve) -> Option<WeightedDose> {
    weighted_dose_with(spd, curve, crate::observer::Observer::V2)
}

/// [`weighted_dose`] per unit of the luminous quantity of `observer`
/// (V(λ) or V10(λ)): the dose per lux and its ratio to illuminant A follow
/// the observer; the α-opic DER (D65 reference) stays on V(λ), as CIE S 026
/// defines it.
pub fn weighted_dose_with(
    spd: &Spd,
    curve: &WeightingCurve,
    observer: crate::observer::Observer,
) -> Option<WeightedDose> {
    // V(λ): the crate's photopic path, unchanged
    let per_luminous = |s: &Spd, w: &dyn Fn(f64) -> f64| match observer {
        crate::observer::Observer::V2 => weighted_per_photopic(s, w),
        o => crate::observer::weighted_per_luminous(s, o, w),
    };
    let (w, v) = (spd.wavelengths(), spd.values());
    if w.len() < 2 {
        return None;
    }
    let peak = v.iter().copied().fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return None;
    }
    let (lo, hi) = compared_range(curve);
    // the source on the grid where it lists values: zero emission elsewhere
    // adds nothing to any of its integrals
    let s_lo = w[0].ceil().max(lo);
    let s_hi = w[w.len() - 1].floor().min(hi);
    if s_hi - s_lo < 2.0 * GRID_STEP_NM {
        return None;
    }
    let source = spd.resampled(s_lo, GRID_STEP_NM, s_hi);
    let reference = illuminant_a(lo, GRID_STEP_NM, hi);
    // energy: the curve; photon: the curve × λ, for source and A alike
    let weight = |wl: f64| curve.dose_weight(wl);

    let per_source = per_luminous(&source, &weight)?;
    let per_reference = per_luminous(&reference, &weight)?;
    if per_reference <= 0.0 {
        return None;
    }

    // the dose in the three bands: resampling the grid spectrum onto the same
    // grid is exact, and the trapezoids of the bands add up to the whole
    let band = |a: f64, b: f64| {
        let (a, b) = (a.max(s_lo), b.min(s_hi));
        if b - a < GRID_STEP_NM {
            0.0
        } else {
            source
                .resampled(a, GRID_STEP_NM, b)
                .integral_weighted(weight)
        }
    };
    let [e1, e2] = BAND_EDGES_NM;
    let parts = [band(lo, e1), band(e1, e2), band(e2, hi)];
    let total: f64 = parts.iter().sum();
    let shares = if total > 0.0 {
        [parts[0] / total, parts[1] / total, parts[2] / total]
    } else {
        [0.0; 3]
    };

    let ratio_to_a = per_source / per_reference;
    let reference = curve.reference();
    let ratio_to_reference = match reference {
        RatioReference::IlluminantA => Some(ratio_to_a),
        // as CIE S 026 (and `metrics::melanopic_der`): the source's
        // weighted-per-photopic quantity on its own points over the same of D65
        RatioReference::D65 => curve
            .d65_per_photopic()
            .and_then(|d| Some(weighted_per_photopic(spd, weight)? / d)),
        RatioReference::None => None,
    };

    Some(WeightedDose {
        ratio_to_a,
        shares,
        range_nm: (lo, hi),
        spectrum_nm: (w[0], w[w.len() - 1]),
        edge_share: (v[0] / peak, v[v.len() - 1] / peak),
        reference,
        ratio_to_reference,
        needs_to: curve.needs_to(),
    })
}

// ---------------------------------------------------------------------------
// Extra metrics
// ---------------------------------------------------------------------------

/// A preset's own output, besides the dose ratio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtraMetric {
    /// `sp_ratio`, `hazard_mw_per_lm`, `ppf_per_lm`, `ppf_per_w`,
    /// `ypf_per_lm`, `pss`, `r_fr`, `nir_mw_per_lm`, `red_nir_mw_per_lm`,
    /// `soret_mw_per_lm`.
    pub id: &'static str,
    pub value: f64,
    /// Unit as written after the value (`""` for a ratio).
    pub unit: &'static str,
}

/// Photon flux (µmol/s) per watt of radiant power at `wl_nm`.
pub fn umol_per_joule(wl_nm: f64) -> f64 {
    1.0 / crate::constants::joules_per_micromole(wl_nm)
}

/// The extra metrics of `curve` for `spd` ([`WeightingCurve::extras`]), on
/// the spectrum's own points:
/// - `sp_ratio`: [`crate::metrics::sp_ratio`] (as Spectrum Lab);
/// - `hazard_mw_per_lm`: 1000 · ∫S·H dλ / (683 · ∫S·V dλ), H the hazard
///   function in its own scale;
/// - `ppf_per_lm`, `ppf_per_w`: [`crate::metrics::ppfd_integral`] per lumen
///   and per watt (µmol/(s·lm), µmol/J);
/// - `ypf_per_lm`: photon flux weighted with the curve, per lumen;
/// - `pss`: phytochrome photostationary state ∫N·σR / (∫N·σR + ∫N·σFR),
///   N the photon flux, σFR from the `companion` curve;
/// - `r_fr`: photon flux 655–665 nm over 725–735 nm;
/// - `nir_mw_per_lm`, `red_nir_mw_per_lm`, `soret_mw_per_lm`: radiant power
///   in [`NIR_BAND_NM`], [`RED_NIR_BAND_NM`] and [`SORET_BAND_NM`] per lumen
///   (mW/lm = mW/m² per lx); a band the spectrum does not list to its end
///   (the near-infrared ones: to 900 nm at least) is left out, not zero.
pub fn extra_metrics(spd: &Spd, curve: &WeightingCurve) -> Vec<ExtraMetric> {
    extra_metrics_with(spd, curve, crate::observer::Observer::V2)
}

/// [`extra_metrics`] with the lumens of `observer` (the per-lumen values
/// follow it; the S/P ratio stays on V(λ) by definition).
pub fn extra_metrics_with(
    spd: &Spd,
    curve: &WeightingCurve,
    observer: crate::observer::Observer,
) -> Vec<ExtraMetric> {
    use crate::constants::KM_PHOTOPIC;
    use crate::lut::photopic;
    let lumens = match observer {
        crate::observer::Observer::V2 => KM_PHOTOPIC * spd.integral_weighted(photopic),
        o => crate::observer::luminous(spd, o),
    };
    let radiant = spd.integral();
    let mut out = Vec::new();
    for id in curve.extras() {
        let metric = match id {
            "sp_ratio" => Some(("sp_ratio", crate::metrics::sp_ratio(spd), "")),
            "hazard_mw_per_lm" => (lumens > 0.0).then(|| {
                let h = spd.integral_weighted(|wl| curve.absolute_at(wl));
                ("hazard_mw_per_lm", 1000.0 * h / lumens, "mW/lm")
            }),
            "ppf_per_lm" => (lumens > 0.0).then(|| {
                (
                    "ppf_per_lm",
                    crate::metrics::ppfd_integral(spd) / lumens,
                    "µmol/(s·lm)",
                )
            }),
            "ppf_per_w" => (radiant > 0.0).then(|| {
                (
                    "ppf_per_w",
                    crate::metrics::ppfd_integral(spd) / radiant,
                    "µmol/J",
                )
            }),
            "ypf_per_lm" => (lumens > 0.0).then(|| {
                let y = spd.integral_weighted(|wl| umol_per_joule(wl) * curve.absolute_at(wl));
                ("ypf_per_lm", y / lumens, "µmol/(s·lm)")
            }),
            "pss" => curve
                .meta("companion")
                .and_then(builtin_curve)
                .and_then(|fr| {
                    let r = spd.integral_weighted(|wl| umol_per_joule(wl) * curve.absolute_at(wl));
                    let f = spd.integral_weighted(|wl| umol_per_joule(wl) * fr.absolute_at(wl));
                    (r + f > 0.0).then(|| ("pss", r / (r + f), ""))
                }),
            "nir_mw_per_lm" => {
                band_mw_per_lm(spd, NIR_BAND_NM, lumens).map(|v| ("nir_mw_per_lm", v, "mW/lm"))
            }
            "red_nir_mw_per_lm" => band_mw_per_lm(spd, RED_NIR_BAND_NM, lumens)
                .map(|v| ("red_nir_mw_per_lm", v, "mW/lm")),
            "soret_mw_per_lm" => {
                band_mw_per_lm(spd, SORET_BAND_NM, lumens).map(|v| ("soret_mw_per_lm", v, "mW/lm"))
            }
            "r_fr" => {
                let band =
                    |a: f64, b: f64| spd.resampled(a, 0.1, b).integral_weighted(umol_per_joule);
                let (r, fr) = (band(655.0, 665.0), band(725.0, 735.0));
                (fr > 0.0).then(|| ("r_fr", r / fr, ""))
            }
            _ => None,
        };
        if let Some((id, value, unit)) = metric {
            out.push(ExtraMetric { id, value, unit });
        }
    }
    out
}

/// Near infrared as the long-wavelength preset counts it (nm): from the
/// 750 nm of Meihami et al. 2026 (preprint), Table 2, to the 950 nm their
/// spectra end at.
pub const NIR_BAND_NM: (f64, f64) = (750.0, 950.0);
/// Deep red and near infrared (nm): the band the preprint's text calls
/// supportive of mitochondrial function.
pub const RED_NIR_BAND_NM: (f64, f64) = (670.0, 900.0);
/// The Soret band as the preprint gives it (nm).
pub const SORET_BAND_NM: (f64, f64) = (420.0, 450.0);
/// A near-infrared band counts as measured when the spectrum reaches this
/// wavelength (nm): past an 850 nm emitter's peak.
pub const NIR_NEEDS_TO_NM: f64 = 900.0;

/// Radiant power of `spd` in `band` per lumen, in mW/lm (= mW/m² per lx),
/// on a 1 nm grid over the part of the band the spectrum lists. `None`
/// without lumens, or when the spectrum does not reach the band's end (for
/// bands beyond [`NIR_NEEDS_TO_NM`]: that wavelength): not measured is not
/// zero.
pub fn band_mw_per_lm(spd: &Spd, band: (f64, f64), lumens: f64) -> Option<f64> {
    let w = spd.wavelengths();
    let (first, last) = (*w.first()?, *w.last()?);
    if lumens <= 0.0 || last < band.1.min(NIR_NEEDS_TO_NM) {
        return None;
    }
    let (a, b) = (band.0.max(first.ceil()), band.1.min(last.floor()));
    if b - a < 2.0 * GRID_STEP_NM {
        // the spectrum starts above the band: it lists nothing there
        return Some(0.0);
    }
    Some(1000.0 * spd.resampled(a, GRID_STEP_NM, b).integral() / lumens)
}

/// [`band_mw_per_lm`] with the spectrum's own lumens under V(λ): the band's
/// irradiance per illuminance, mW/m² per lx.
pub fn band_mw_per_lx(spd: &Spd, band: (f64, f64)) -> Option<f64> {
    let lumens = crate::constants::KM_PHOTOPIC * spd.integral_weighted(crate::lut::photopic);
    band_mw_per_lm(spd, band, lumens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    /// A test-only curve shaped like a porphyrin absorption (a narrow band
    /// at 405 nm and small bands at longer wavelengths). Not real data.
    fn soret_like() -> WeightingCurve {
        let mut text = String::from("# medium: test\n");
        let mut wl = 300.0;
        while wl <= 780.0 {
            let band = |c: f64, w: f64, h: f64| h * (-((wl - c) / w).powi(2)).exp();
            let v = band(405.0, 10.0, 1.0)
                + band(505.0, 12.0, 0.08)
                + band(540.0, 12.0, 0.05)
                + band(580.0, 12.0, 0.04)
                + band(630.0, 10.0, 0.03)
                + 0.002;
            text.push_str(&format!("{wl}\t{v}\n"));
            wl += 2.0;
        }
        WeightingCurve::from_text("test", &text).unwrap()
    }

    #[test]
    fn illuminant_a_compares_as_exactly_one() {
        let c = soret_like();
        let a = illuminant_a(GRID_START_NM, GRID_STEP_NM, GRID_END_NM);
        let d = weighted_dose(&a, &c).unwrap();
        assert_relative_eq!(d.ratio_to_a, 1.0, epsilon = 1e-12);
        assert_relative_eq!(d.shares.iter().sum::<f64>(), 1.0, epsilon = 1e-12);
        assert_eq!(d.range_nm, (300.0, 780.0));
        assert_eq!((d.no_data_below(), d.no_data_above()), (None, None));

        // the same lamp sampled from 380 nm only (5 nm, today's c₂), with a
        // curve that reaches down to 300 nm: below 380 nm it counts as dark,
        // so it comes out below 1 by the share of incandescent light's dose
        // there, and it is flagged as cut off while still emitting
        let planck = crate::synth::planck_spd(2856.0);
        let d5 = weighted_dose(&planck, &c).unwrap();
        assert_eq!(d5.range_nm, (300.0, 780.0));
        let weight = |wl: f64| c.value_at(wl);
        let above_380 =
            illuminant_a(380.0, 1.0, 780.0).integral_weighted(weight) / a.integral_weighted(weight);
        // (incandescent light has little UV: 0.1 % of this curve's dose)
        assert!(above_380 < 1.0 && above_380 > 0.99, "{above_380}");
        assert_relative_eq!(d5.ratio_to_a, above_380, epsilon = 0.005);
        assert_eq!(d5.truncated_below(), Some(380.0));
        assert_eq!(
            d5.truncated_above(),
            None,
            "it lists 780 nm, the end of the range"
        );
        // with a curve from 380 nm the same lamp is incandescent again
        let from_380 =
            WeightingCurve::from_text("380", "380 1\n450 0.5\n550 0.2\n650 0.1\n780 0\n").unwrap();
        assert_eq!(compared_range(&from_380), (380.0, 780.0));
        let d380 = weighted_dose(&planck, &from_380).unwrap();
        assert_relative_eq!(d380.ratio_to_a, 1.0, epsilon = 0.005);
        assert_eq!(
            (d380.truncated_below(), d380.truncated_above()),
            (None, None)
        );
    }

    /// A narrow spectrum listed only where it emits is compared with the
    /// whole of illuminant A, as if padded with zeros (the reference used to
    /// be cut to the spectrum's range, which made an amber LED look like
    /// incandescent light).
    #[test]
    fn narrow_spectra_count_as_dark_where_they_list_nothing() {
        let c = soret_like();
        let gauss = |centre: f64, lo: f64, hi: f64, step: f64| {
            let n = ((hi - lo) / step).round() as usize;
            let w: Vec<f64> = (0..=n).map(|i| lo + i as f64 * step).collect();
            let v: Vec<f64> = w
                .iter()
                .map(|x| (-((x - centre) / 12.0_f64).powi(2)).exp())
                .collect();
            Spd::new(&w, &v)
        };
        // amber, listed 540–660 nm (edges e^-25 of the peak), and the same
        // with explicit zeros over 300–780 nm in its own 2 nm step
        let amber = gauss(600.0, 540.0, 660.0, 2.0);
        let w: Vec<f64> = (0..=240).map(|i| 300.0 + 2.0 * i as f64).collect();
        let v: Vec<f64> = w
            .iter()
            .map(|x| {
                if (540.0..=660.0).contains(x) {
                    amber.value_at(*x)
                } else {
                    0.0
                }
            })
            .collect();
        let padded = Spd::new(&w, &v);
        let (d, p) = (
            weighted_dose(&amber, &c).unwrap(),
            weighted_dose(&padded, &c).unwrap(),
        );
        assert_relative_eq!(d.ratio_to_a, p.ratio_to_a, epsilon = 1e-9);
        for k in 0..3 {
            assert_relative_eq!(d.shares[k], p.shares[k], epsilon = 1e-9);
        }
        assert_eq!(d.range_nm, p.range_nm);
        assert_eq!(
            (d.no_data_below(), d.no_data_above()),
            (Some(540.0), Some(660.0))
        );
        assert_eq!((p.no_data_below(), p.no_data_above()), (None, None));
        assert_eq!((d.truncated_below(), d.truncated_above()), (None, None));
        assert!(d.ratio_to_a < 0.5, "{}", d.ratio_to_a);

        // green cut off at 510 nm while still at 6 % of its peak
        let cut = gauss(530.0, 510.0, 780.0, 1.0);
        let dc = weighted_dose(&cut, &c).unwrap();
        assert!(dc.edge_share.0 > 0.06);
        assert_eq!(dc.truncated_below(), Some(510.0));
        assert_eq!(dc.truncated_above(), None);
        // listed to 780 nm: no data below 510 only
        assert_eq!(
            (dc.no_data_below(), dc.no_data_above()),
            (Some(510.0), None)
        );
    }

    #[test]
    fn blue_light_has_more_and_amber_less_than_incandescent() {
        let c = soret_like();
        let line = |centre: f64| {
            let wl: Vec<f64> = (380..=780).map(f64::from).collect();
            let v: Vec<f64> = wl
                .iter()
                .map(|w| (-((w - centre) / 10.0_f64).powi(2)).exp())
                .collect();
            Spd::new(&wl, &v)
        };
        let violet = weighted_dose(&line(405.0), &c).unwrap();
        let amber = weighted_dose(&line(595.0), &c).unwrap();
        assert!(violet.ratio_to_a > 10.0, "{}", violet.ratio_to_a);
        assert!(amber.ratio_to_a < 0.5, "{}", amber.ratio_to_a);
        assert!(violet.shares[0] > 0.95);
        assert!(amber.shares[2] > 0.95);
        // no change with brightness: the dose is per lux
        let mut brighter = line(595.0);
        brighter = Spd::new(
            brighter.wavelengths(),
            &brighter
                .values()
                .iter()
                .map(|v| v * 40.0)
                .collect::<Vec<_>>(),
        );
        assert_relative_eq!(
            weighted_dose(&brighter, &c).unwrap().ratio_to_a,
            amber.ratio_to_a,
            epsilon = 1e-12
        );
    }

    #[test]
    fn curves_are_resampled_normalised_and_zero_outside() {
        let c = WeightingCurve::from_text("steps", "nm;rel\n380;0\n400;2\n500;1\n600;0,5\n700;0\n")
            .unwrap();
        assert_eq!(c.points, 5);
        assert_eq!(c.range_nm, (380.0, 700.0));
        assert_relative_eq!(c.value_at(400.0), 1.0);
        assert_relative_eq!(c.value_at(450.0), 0.75, epsilon = 1e-12);
        assert_relative_eq!(c.value_at(390.0), 0.5, epsilon = 1e-12);
        assert_eq!(c.value_at(379.0), 0.0);
        assert_eq!(c.value_at(701.0), 0.0);
        assert_eq!(c.grid_values().len(), GRID_LEN);
        // exported and read back: the same curve
        let back = WeightingCurve::from_text("steps", &c.to_text()).unwrap();
        // (written out again, the grid's line stands there once)
        assert_eq!(back.to_text().matches("# resampled:").count(), 1);
        for i in 0..GRID_LEN {
            assert_relative_eq!(back.grid_values()[i], c.grid_values()[i], epsilon = 1e-6);
        }
        assert_eq!(back.meta("name"), Some("steps"));
    }

    #[test]
    fn separators_decimal_commas_comments_and_headers() {
        let text = "# source: test\n# licence: CC0\nWavelength (nm)\tAbsorbance\n\
                    380\t0,1\n450 ; 1,0\n500, 0.5\n600 0,25\n700,0\n";
        let c = parse_curve(text).unwrap();
        assert_eq!(
            c.points,
            vec![
                (380.0, 0.1),
                (450.0, 1.0),
                (500.0, 0.5),
                (600.0, 0.25),
                (700.0, 0.0)
            ]
        );
        assert_eq!(c.lines, vec![4, 5, 6, 7, 8]);
        assert_eq!(c.meta("Source"), Some("test"));
        assert_eq!(c.meta("licence"), Some("CC0"));
        assert!(parse_curve("380 1e-3\n400 1\n500 1\n600 1\n700 2.5E-1\n").is_ok());
    }

    #[test]
    fn every_bad_line_is_named() {
        let text = "380, 0.1\n400, abc\n390, 0.2\n410, -1\n420 1 2\n700, 0\n";
        let errors = parse_curve(text).unwrap_err();
        let lines: Vec<_> = errors.iter().map(|e| e.line).collect();
        assert_eq!(lines, vec![Some(2), Some(3), Some(4), Some(5)]);
        assert_eq!(
            errors[0].problem,
            CurveProblem::NotANumber { text: "abc".into() }
        );
        assert!(matches!(
            errors[1].problem,
            CurveProblem::NotIncreasing { wavelength, previous } if wavelength == 390.0 && previous == 400.0
        ));
        assert!(matches!(errors[2].problem, CurveProblem::Negative { .. }));
        assert_eq!(errors[3].problem, CurveProblem::FieldCount { found: 3 });
        assert_eq!(errors[0].to_string(), "line 2: \"abc\" is not a number");
        // the same wavelength twice is not increasing either
        let dup = parse_curve("380 0\n380 1\n500 1\n600 1\n700 1\n").unwrap_err();
        assert_eq!(dup[0].line, Some(2));
        // not a number in the middle: inf and NaN count as not a number
        assert!(parse_curve("380 0\n400 inf\n500 1\n600 1\n700 1\n").is_err());
    }

    #[test]
    fn builtin_curves_come_with_their_sources() {
        let all = builtin_curves();
        assert!(all.len() >= 2);
        for c in &all {
            assert!(c.meta("id").is_some(), "{}", c.name);
            assert!(c.meta("source").is_some(), "{}", c.name);
            assert!((c.grid_values().iter().copied().fold(0.0_f64, f64::max) - 1.0).abs() < 1e-12);
        }
        let ppix = builtin_curve("protoporphyrin-ix").unwrap();
        assert_eq!(ppix.name, "Protoporphyrin IX absorbance");
        assert_eq!(ppix.range_nm, (380.0, 700.0));
        assert_eq!(ppix.value_at(408.0), 1.0);
        assert!(ppix.meta("licence").unwrap().starts_with("CC BY 4.0"));
        assert!(ppix.meta("changes").unwrap().contains("digitized"));
        // incandescent light is the reference; violet light far above it,
        // amber far below
        let a = crate::synth::illuminant_a(GRID_START_NM, GRID_STEP_NM, GRID_END_NM);
        assert_relative_eq!(
            weighted_dose(&a, &ppix).unwrap().ratio_to_a,
            1.0,
            epsilon = 1e-12
        );

        // the melanopic curve weights like the melanopic DER: relative to
        // illuminant A, D65 comes out at DER(D65) / DER(A) = 1 / 0.4958
        let mel = builtin_curve("MELANOPIC").unwrap();
        let d65 = crate::daylight::d_illuminant(6500.0);
        let r = weighted_dose(&d65, &mel).unwrap().ratio_to_a;
        let expect = crate::metrics::melanopic_der(&d65)
            / crate::metrics::melanopic_der(&crate::synth::planck_spd(2856.0));
        assert_relative_eq!(r, expect, epsilon = 0.01);
    }

    /// The copy in `docs/` (the file as added) and the crate's data file
    /// hold the same points.
    #[cfg(feature = "std")]
    #[test]
    fn protoporphyrin_copy_in_docs_matches() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/protoporphyrin-IX-absorbance.txt");
        let Ok(text) = std::fs::read_to_string(path) else {
            return; // not in a packaged crate
        };
        let docs = parse_curve(&text).unwrap();
        let ours = parse_curve(PROTOPORPHYRIN_IX).unwrap();
        assert_eq!(docs.points, ours.points);
    }

    #[test]
    fn whole_curve_checks() {
        let few = parse_curve("380 0\n500 1\n700 0\n").unwrap_err();
        assert_eq!(few[0].line, None);
        assert_eq!(
            few[0].problem,
            CurveProblem::TooFewPoints {
                found: 3,
                needed: 5
            }
        );
        let narrow = parse_curve("400 0\n450 1\n500 1\n550 1\n700 0\n").unwrap_err();
        assert!(matches!(narrow[0].problem, CurveProblem::TooNarrow { .. }));
        let zero =
            WeightingCurve::from_text("z", "380 0\n400 0\n500 0\n600 0\n700 0\n").unwrap_err();
        assert_eq!(zero[0].problem, CurveProblem::AllZero);
    }
}
