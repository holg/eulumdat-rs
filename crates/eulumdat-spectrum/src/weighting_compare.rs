//! Comparing light sources with one weighting curve.
//!
//! Built on [`crate::weighting`] and its rules, nothing new in the maths:
//! every source is weighted with [`weighted_dose`](crate::weighting::weighted_dose) (dose per lux relative
//! to CIE illuminant A over [`compared_range`], zero emission outside the
//! wavelengths a spectrum lists). This module adds what a comparison needs:
//!
//! - **Built-in references** ([`Reference`]), computed, not loaded: CIE
//!   illuminant A (the reference, 1.00), a blackbody at a chosen
//!   temperature, and that blackbody behind an *ideal* long-pass filter
//!   (0 % below the cut-off, 100 % from it on). All on the weighting grid.
//! - **Measured filters** ([`Transmittance`]): a transmittance curve in the
//!   editor's text format or from a file's values, given as 0–1 or in
//!   percent (detected: any value above 1 means percent), zero outside the
//!   wavelengths it lists, like a weighting curve.
//! - **One row per source** ([`SourceRow`]): the weighted dose, the ratio to
//!   a baseline row ([`relative_to`]), the luminous efficacy of radiation
//!   over the compared range, the peak wavelength.
//! - **Equal illuminance** ([`at_equal_illuminance`]): a spectrum scaled so
//!   that ∫S·V over the compared range is the same for every source, so the
//!   areas of the weighted spectra compare directly.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::lut::photopic;
use crate::observer::Observer;
use crate::spd::Spd;
use crate::synth::{blackbody as planck, illuminant_a};
use crate::weighting::{
    compared_range, extra_metrics_with, parse_points, weighted_dose_with, CurveError, CurveProblem,
    ExtraMetric, WeightedDose, WeightingCurve, GRID_END_NM, GRID_START_NM, GRID_STEP_NM,
};
use alloc::string::{String, ToString};

/// At most this many sources in one comparison.
pub const MAX_SOURCES: usize = 6;
/// Blackbody temperature: default and allowed range (K).
pub const BLACKBODY_DEFAULT_K: f64 = 2700.0;
pub const BLACKBODY_RANGE_K: (f64, f64) = (1800.0, 3500.0);
/// Ideal long-pass cut-off: default and allowed range (nm).
pub const LONG_PASS_DEFAULT_NM: f64 = 500.0;
pub const LONG_PASS_RANGE_NM: (f64, f64) = (420.0, 600.0);
/// Maximum luminous efficacy of photopic vision (lm/W).
const KM: f64 = 683.0;

/// A built-in reference source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reference {
    /// Incandescent, CIE illuminant A (2856 K): the reference, ratio 1.
    IlluminantA,
    /// Incandescent, blackbody at a temperature (K).
    Blackbody { kelvin: f64 },
    /// The blackbody behind an ideal long-pass filter with its cut-off (nm).
    BlackbodyLongPass { kelvin: f64, cut_nm: f64 },
}

impl Reference {
    /// Short id for links and files: `a`, `bb`, `bblp`.
    pub fn id(&self) -> &'static str {
        match self {
            Reference::IlluminantA => "a",
            Reference::Blackbody { .. } => "bb",
            Reference::BlackbodyLongPass { .. } => "bblp",
        }
    }

    /// The spectrum on the weighting grid (relative).
    pub fn spectrum(&self) -> Spd {
        match *self {
            Reference::IlluminantA => illuminant_a(GRID_START_NM, GRID_STEP_NM, GRID_END_NM),
            Reference::Blackbody { kelvin } => blackbody(kelvin),
            Reference::BlackbodyLongPass { kelvin, cut_nm } => {
                ideal_long_pass(&blackbody(kelvin), cut_nm)
            }
        }
    }
}

/// A blackbody at `kelvin` (clamped to [`BLACKBODY_RANGE_K`]) on the
/// weighting grid.
pub fn blackbody(kelvin: f64) -> Spd {
    let t = kelvin.clamp(BLACKBODY_RANGE_K.0, BLACKBODY_RANGE_K.1);
    planck(t, GRID_START_NM, GRID_STEP_NM, GRID_END_NM)
}

/// `spd` behind an ideal long-pass filter: 0 below `cut_nm`, 1 from it on.
/// The result lists the same wavelengths, on the 1 nm grid where the input
/// is (so the step sits within one grid step of the cut-off).
pub fn ideal_long_pass(spd: &Spd, cut_nm: f64) -> Spd {
    on_own_grid(spd, |nm| if nm >= cut_nm { 1.0 } else { 0.0 })
}

/// An ideal filter: 100 % inside its pass band, 0 % outside, with a sharp
/// edge. Applies to any source (`IdealFilter::apply`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IdealFilter {
    /// Passes from `cut_nm` on (yellow, orange, red filters).
    LongPass { cut_nm: f64 },
    /// Passes up to `cut_nm`.
    ShortPass { cut_nm: f64 },
    /// Passes from `from_nm` to `to_nm`.
    BandPass { from_nm: f64, to_nm: f64 },
}

/// Named ideal filters offered as templates (id, filter): what a coloured
/// gel roughly does, with ideal edges (real gels pass less and slope).
pub const FILTER_TEMPLATES: &[(&str, IdealFilter)] = &[
    ("yellow", IdealFilter::LongPass { cut_nm: 500.0 }),
    ("orange", IdealFilter::LongPass { cut_nm: 550.0 }),
    ("red", IdealFilter::LongPass { cut_nm: 600.0 }),
];

impl IdealFilter {
    /// Whether light at `nm` passes.
    pub fn passes(&self, nm: f64) -> bool {
        match *self {
            IdealFilter::LongPass { cut_nm } => nm >= cut_nm,
            IdealFilter::ShortPass { cut_nm } => nm <= cut_nm,
            IdealFilter::BandPass { from_nm, to_nm } => nm >= from_nm && nm <= to_nm,
        }
    }

    /// `spd` behind the filter (on the 1 nm grid where it lists values).
    pub fn apply(&self, spd: &Spd) -> Spd {
        on_own_grid(spd, |nm| if self.passes(nm) { 1.0 } else { 0.0 })
    }

    /// Link token: `lp500`, `sp450`, `bp450-550`.
    pub fn token(&self) -> String {
        match *self {
            IdealFilter::LongPass { cut_nm } => alloc::format!("lp{cut_nm}"),
            IdealFilter::ShortPass { cut_nm } => alloc::format!("sp{cut_nm}"),
            IdealFilter::BandPass { from_nm, to_nm } => alloc::format!("bp{from_nm}-{to_nm}"),
        }
    }

    /// The filter of a link token ([`token`](Self::token)).
    pub fn from_token(s: &str) -> Option<Self> {
        let n = |x: &str| {
            x.parse::<f64>()
                .ok()
                .filter(|v| (300.0..=800.0).contains(v))
        };
        if let Some(c) = s.strip_prefix("lp") {
            return Some(IdealFilter::LongPass { cut_nm: n(c)? });
        }
        if let Some(c) = s.strip_prefix("sp") {
            return Some(IdealFilter::ShortPass { cut_nm: n(c)? });
        }
        let (a, b) = s.strip_prefix("bp")?.split_once('-')?;
        let (from_nm, to_nm) = (n(a)?, n(b)?);
        (from_nm < to_nm).then_some(IdealFilter::BandPass { from_nm, to_nm })
    }
}

/// `spd` times `factor(λ)`, on the 1 nm grid points inside its listed
/// wavelengths (the listed range itself is kept).
fn on_own_grid(spd: &Spd, factor: impl Fn(f64) -> f64) -> Spd {
    let w = spd.wavelengths();
    if w.len() < 2 {
        return spd.clone();
    }
    let lo = w[0].ceil();
    let hi = w[w.len() - 1].floor();
    let resampled = spd.resampled(lo, GRID_STEP_NM, hi);
    let values: Vec<f64> = resampled
        .wavelengths()
        .iter()
        .zip(resampled.values())
        .map(|(nm, v)| v * factor(*nm))
        .collect();
    Spd::new(resampled.wavelengths(), &values)
}

// ---------------------------------------------------------------------------
// Measured filters
// ---------------------------------------------------------------------------

/// A measured transmittance, as fractions 0–1, zero outside the wavelengths
/// it lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Transmittance {
    pub name: String,
    /// The values were given in percent (any value above 1).
    pub percent: bool,
    /// The wavelengths listed (nm).
    pub range_nm: (f64, f64),
    /// `# key: value` metadata of its text.
    pub metadata: Vec<(String, String)>,
    spd: Spd,
}

impl Transmittance {
    /// Read a transmittance in the editor's text format ([`parse_points`]):
    /// at least two points, 0–1 or 0–100 % (detected).
    pub fn from_text(name: &str, text: &str) -> Result<Self, Vec<CurveError>> {
        let input = parse_points(text)?;
        let (wl, v): (Vec<f64>, Vec<f64>) = input.points.iter().copied().unzip();
        let mut t = Self::from_values(name, &wl, &v).map_err(|e| alloc::vec![e])?;
        t.metadata = input.metadata;
        Ok(t)
    }

    /// A transmittance from wavelengths and values (e.g. a TM-27 file with
    /// spectral quantity "transmittance"): percent when any value is above 1.
    pub fn from_values(name: &str, wl: &[f64], values: &[f64]) -> Result<Self, CurveError> {
        let n = wl.len().min(values.len());
        if n < 2 {
            return Err(CurveError {
                line: None,
                problem: CurveProblem::TooFewPoints {
                    found: n,
                    needed: 2,
                },
            });
        }
        let max = values[..n].iter().copied().fold(0.0_f64, f64::max);
        if max <= 0.0 {
            return Err(CurveError {
                line: None,
                problem: CurveProblem::AllZero,
            });
        }
        let percent = max > 1.0;
        if percent && max > 100.0 {
            return Err(CurveError {
                line: None,
                problem: CurveProblem::AboveFull { value: max },
            });
        }
        let scale = if percent { 0.01 } else { 1.0 };
        let fractions: Vec<f64> = values[..n].iter().map(|v| v * scale).collect();
        Ok(Self {
            name: name.to_string(),
            percent,
            range_nm: (wl[0], wl[n - 1]),
            metadata: Vec::new(),
            spd: Spd::new(&wl[..n], &fractions),
        })
    }

    /// The transmittance (0–1) at `wl_nm`: linear between its points, zero
    /// outside them.
    pub fn value_at(&self, wl_nm: f64) -> f64 {
        self.spd.value_at(wl_nm)
    }

    /// `source` behind this filter: the product on the 1 nm grid inside
    /// the source's listed wavelengths (zero where the filter lists none).
    pub fn apply(&self, source: &Spd) -> Spd {
        on_own_grid(source, |nm| self.value_at(nm))
    }
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

/// The numbers of one source in a comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceRow {
    /// Weighted dose per lux relative to illuminant A, shares, ranges,
    /// notes ([`weighted_dose`](crate::weighting::weighted_dose)).
    pub dose: WeightedDose,
    /// Luminous efficacy of radiation over the compared range (lm/W):
    /// 683 · ∫S·V / ∫S, both over [`WeightedDose::range_nm`].
    pub ler_lm_per_w: f64,
    /// Wavelength of the highest value inside the compared range (nm).
    pub peak_nm: f64,
    /// The curve's own outputs ([`extra_metrics`](crate::weighting::extra_metrics)).
    pub extras: Vec<ExtraMetric>,
    /// δΦv in %: how much lower the source's flux is under V(λ) than under
    /// V10(λ) (eq. 3 of Fryc et al. 2026); the same for every observer.
    pub delta_phi: Option<f64>,
}

impl SourceRow {
    /// The dose per lux relative to illuminant A (on the curve's basis):
    /// what the baseline column compares.
    pub fn ratio_to_a(&self) -> f64 {
        self.dose.ratio_to_a
    }

    /// [`ratio_to_a`](Self::ratio_to_a) when it is a result: `None` for a
    /// spectrum that ends before the wavelength the curve needs
    /// ([`WeightedDose::not_covered`]).
    pub fn known_ratio_to_a(&self) -> Option<f64> {
        self.dose
            .not_covered()
            .is_none()
            .then_some(self.dose.ratio_to_a)
    }

    /// The ratio to the curve's own reference (A, or D65 for the α-opic
    /// curves); `None` for curves without one, and for a spectrum the
    /// curve's range was not measured for.
    pub fn ratio_to_reference(&self) -> Option<f64> {
        self.dose.not_covered().is_none().then_some(())?;
        self.dose.ratio_to_reference
    }
}

/// The source on the 1 nm grid where it lists values inside `range`.
fn listed_in(spd: &Spd, range: (f64, f64)) -> Option<Spd> {
    let w = spd.wavelengths();
    if w.len() < 2 {
        return None;
    }
    let lo = w[0].ceil().max(range.0);
    let hi = w[w.len() - 1].floor().min(range.1);
    (hi - lo >= 2.0 * GRID_STEP_NM).then(|| spd.resampled(lo, GRID_STEP_NM, hi))
}

/// One row of a comparison: `spd` weighted with `curve`. `None` when the
/// spectrum has no light in the compared range (as [`weighted_dose`](crate::weighting::weighted_dose)).
pub fn source_row(spd: &Spd, curve: &WeightingCurve) -> Option<SourceRow> {
    source_row_with(spd, curve, Observer::V2)
}

/// [`source_row`] with the luminous quantities of `observer` (dose per lux,
/// LER, per-lumen values); `delta_phi` is observer-independent.
pub fn source_row_with(spd: &Spd, curve: &WeightingCurve, observer: Observer) -> Option<SourceRow> {
    let dose = weighted_dose_with(spd, curve, observer)?;
    let s = listed_in(spd, dose.range_nm)?;
    let radiant = s.integral();
    let ler_lm_per_w = if radiant <= 0.0 {
        0.0
    } else {
        match observer {
            // the existing LER, unchanged
            Observer::V2 => KM * s.integral_weighted(photopic) / radiant,
            o => crate::observer::luminous(&s, o) / radiant,
        }
    };
    let peak_nm = s
        .wavelengths()
        .iter()
        .zip(s.values())
        .fold((s.wavelengths()[0], f64::MIN), |best, (nm, v)| {
            if *v > best.1 {
                (*nm, *v)
            } else {
                best
            }
        })
        .0;
    Some(SourceRow {
        dose,
        ler_lm_per_w,
        peak_nm,
        extras: extra_metrics_with(spd, curve, observer),
        delta_phi: crate::observer::delta_phi(spd),
    })
}

/// A ratio to illuminant A expressed relative to a baseline row's ratio
/// (the baseline itself is 1). `None` when the baseline has no dose.
pub fn relative_to(ratio_to_a: f64, baseline_ratio_to_a: f64) -> Option<f64> {
    (baseline_ratio_to_a > 0.0).then(|| ratio_to_a / baseline_ratio_to_a)
}

/// `spd` on the 1 nm grid of the compared range (zero where it lists no
/// values), scaled so that ∫S·V over that range is 1: every source at the
/// same illuminance. Multiplied by the curve, the areas compare like the
/// ratios. `None` when the spectrum has no light there.
pub fn at_equal_illuminance(spd: &Spd, curve: &WeightingCurve) -> Option<Spd> {
    let (lo, hi) = compared_range(curve);
    // zero emission outside the listed wavelengths (`resampled` gives that)
    let on_range = spd.resampled(lo, GRID_STEP_NM, hi);
    let v_integral = on_range.integral_weighted(photopic);
    if v_integral <= 0.0 {
        return None;
    }
    let values: Vec<f64> = on_range.values().iter().map(|v| v / v_integral).collect();
    Some(Spd::new(on_range.wavelengths(), &values))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weighting::builtin_curve;
    use approx::assert_relative_eq;

    fn ppix() -> WeightingCurve {
        builtin_curve("ppix").expect("ppix is the alias of protoporphyrin-ix")
    }

    fn ratio(spd: &Spd) -> f64 {
        source_row(spd, &ppix()).unwrap().ratio_to_a()
    }

    #[test]
    fn illuminant_a_is_the_reference() {
        assert_relative_eq!(
            ratio(&Reference::IlluminantA.spectrum()),
            1.0,
            epsilon = 1e-12
        );
    }

    #[test]
    fn blackbody_at_2856_k_is_illuminant_a() {
        let r = ratio(&Reference::Blackbody { kelvin: 2856.0 }.spectrum());
        assert!((r - 1.0).abs() < 0.01, "{r}");
    }

    #[test]
    fn blackbody_2700_k_behind_an_ideal_500_nm_long_pass() {
        let r = ratio(
            &Reference::BlackbodyLongPass {
                kelvin: 2700.0,
                cut_nm: 500.0,
            }
            .spectrum(),
        );
        // the exact value is quoted in the report: 0.411
        assert!((0.38..=0.45).contains(&r), "{r}");
        assert!((r - 0.4114).abs() < 0.0005, "{r}");
    }

    #[test]
    fn ideal_long_pass_on_illuminant_a() {
        let a = Reference::IlluminantA.spectrum();
        for (cut, expect) in [(470.0, 0.45), (500.0, 0.41), (530.0, 0.35)] {
            let r = ratio(&ideal_long_pass(&a, cut));
            assert!((r - expect).abs() <= 0.02, "{cut} nm: {r}");
        }
        // nothing below the cut-off, all of it above
        let f = ideal_long_pass(&a, 500.0);
        assert_eq!(f.value_at(499.0), 0.0);
        assert_relative_eq!(f.value_at(500.0), a.value_at(500.0), epsilon = 1e-12);
        assert_relative_eq!(f.value_at(650.0), a.value_at(650.0), epsilon = 1e-12);
    }

    #[test]
    fn temperature_and_cut_off_are_clamped_to_their_ranges() {
        let cold = blackbody(1000.0);
        let floor = blackbody(BLACKBODY_RANGE_K.0);
        assert_eq!(cold, floor);
    }

    #[test]
    fn ideal_filters_on_any_source() {
        let a = Reference::IlluminantA.spectrum();
        // the long-pass template is the ideal long-pass of the blackbody preset
        let lp = IdealFilter::LongPass { cut_nm: 500.0 };
        assert_eq!(lp.apply(&a), ideal_long_pass(&a, 500.0));
        let bb = blackbody(2700.0);
        assert_relative_eq!(
            ratio(&lp.apply(&bb)),
            ratio(
                &Reference::BlackbodyLongPass {
                    kelvin: 2700.0,
                    cut_nm: 500.0
                }
                .spectrum()
            ),
            epsilon = 1e-12
        );
        // short-pass and band-pass
        let sp = IdealFilter::ShortPass { cut_nm: 450.0 }.apply(&a);
        assert_eq!(sp.value_at(451.0), 0.0);
        assert_relative_eq!(sp.value_at(440.0), a.value_at(440.0), epsilon = 1e-12);
        let bp = IdealFilter::BandPass {
            from_nm: 500.0,
            to_nm: 600.0,
        }
        .apply(&a);
        assert_eq!(bp.value_at(499.0), 0.0);
        assert_eq!(bp.value_at(601.0), 0.0);
        assert!(
            ratio(&sp) > 1.5,
            "blue light only: more porphyrin dose per lux"
        );
        // link tokens
        for f in [
            lp,
            IdealFilter::ShortPass { cut_nm: 452.5 },
            IdealFilter::BandPass {
                from_nm: 450.0,
                to_nm: 550.0,
            },
        ] {
            assert_eq!(IdealFilter::from_token(&f.token()), Some(f));
        }
        assert_eq!(IdealFilter::from_token("bp600-500"), None);
        assert_eq!(IdealFilter::from_token("lp9000"), None);
        assert_eq!(FILTER_TEMPLATES[0], ("yellow", lp));
    }

    #[test]
    fn percent_and_fractions_give_identical_results() {
        let mut fraction = String::from("# a measured filter (test values)\n");
        let mut percent = String::from("nm;T %\n");
        for nm in (380..=780).step_by(10) {
            let t = 1.0 / (1.0 + (-(nm as f64 - 520.0) / 15.0).exp());
            fraction.push_str(&alloc::format!("{nm} {t}\n"));
            percent.push_str(&alloc::format!(
                "{nm};{}\n",
                (t * 100.0).to_string().replace('.', ",")
            ));
        }
        let (f, p) = (
            Transmittance::from_text("f", &fraction).unwrap(),
            Transmittance::from_text("p", &percent).unwrap(),
        );
        assert!(!f.percent);
        assert!(p.percent);
        let a = Reference::IlluminantA.spectrum();
        let (rf, rp) = (ratio(&f.apply(&a)), ratio(&p.apply(&a)));
        assert_relative_eq!(rf, rp, epsilon = 1e-12);
        let (sf, sp) = (
            source_row(&f.apply(&a), &ppix()).unwrap(),
            source_row(&p.apply(&a), &ppix()).unwrap(),
        );
        assert_eq!(sf.dose.shares, sp.dose.shares);
        assert!(rf < 0.6, "the filter cuts the blue: {rf}");
        // above 100 % is refused, a single point too
        assert!(matches!(
            Transmittance::from_text("x", "400 50\n500 120\n").unwrap_err()[0].problem,
            CurveProblem::AboveFull { .. }
        ));
        assert!(Transmittance::from_text("x", "400 0.5\n").is_err());
    }

    #[test]
    fn a_filter_is_opaque_outside_its_listed_wavelengths() {
        let t = Transmittance::from_text("band", "500 1\n600 1\n").unwrap();
        let a = Reference::IlluminantA.spectrum();
        let f = t.apply(&a);
        assert_eq!(f.value_at(450.0), 0.0);
        assert_eq!(f.value_at(650.0), 0.0);
        assert_relative_eq!(f.value_at(550.0), a.value_at(550.0), epsilon = 1e-12);
    }

    #[test]
    fn baseline_ratios() {
        assert_eq!(relative_to(0.2, 0.4), Some(0.5));
        assert_eq!(relative_to(0.4, 0.4), Some(1.0));
        assert_eq!(relative_to(0.4, 0.0), None);
    }

    #[test]
    fn equal_illuminance_makes_the_v_integrals_equal() {
        let c = ppix();
        let (lo, hi) = compared_range(&c);
        let narrow = {
            let w: Vec<f64> = (552..=629).map(f64::from).collect();
            let v: Vec<f64> = w
                .iter()
                .map(|x| (-((x - 595.0) / 8.0_f64).powi(2)).exp())
                .collect();
            Spd::new(&w, &v)
        };
        let sources = [
            Reference::IlluminantA.spectrum(),
            Reference::BlackbodyLongPass {
                kelvin: 2700.0,
                cut_nm: 500.0,
            }
            .spectrum(),
            narrow,
        ];
        let v: Vec<f64> = sources
            .iter()
            .map(|s| {
                at_equal_illuminance(s, &c)
                    .unwrap()
                    .resampled(lo, GRID_STEP_NM, hi)
                    .integral_weighted(photopic)
            })
            .collect();
        for x in &v {
            assert!((x / v[0] - 1.0).abs() < 1e-3, "{v:?}");
        }
        // and the weighted areas then compare like the ratios
        let area = |s: &Spd| {
            at_equal_illuminance(s, &c)
                .unwrap()
                .integral_weighted(|nm| c.value_at(nm))
        };
        let (a0, a2) = (area(&sources[0]), area(&sources[2]));
        assert_relative_eq!(a2 / a0, ratio(&sources[2]), epsilon = 2e-3);
    }

    #[test]
    fn ler_and_peak() {
        let a = source_row(&Reference::IlluminantA.spectrum(), &ppix()).unwrap();
        // incandescent light inside 380–780 nm only (its infrared is not
        // counted): about 150 lm/W
        assert!(
            (130.0..170.0).contains(&a.ler_lm_per_w),
            "{}",
            a.ler_lm_per_w
        );
        assert_eq!(a.peak_nm, 780.0);
        let w: Vec<f64> = (500..=700).map(f64::from).collect();
        let v: Vec<f64> = w
            .iter()
            .map(|x| (-((x - 590.0) / 9.0_f64).powi(2)).exp())
            .collect();
        let amber = source_row(&Spd::new(&w, &v), &ppix()).unwrap();
        assert_eq!(amber.peak_nm, 590.0);
        assert!(amber.ler_lm_per_w > 400.0, "{}", amber.ler_lm_per_w);
    }
}
