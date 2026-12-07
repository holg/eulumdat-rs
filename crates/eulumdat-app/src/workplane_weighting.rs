//! A spectral weighting at the workplane of an interior design, as an
//! estimate: the luminaire's spectrum says what it gives per lux under a
//! weighting curve (a preset or the user's own), the design says how many
//! lux reach the workplane.
//!
//! Two values: with the direct light alone (point by point), and with the
//! room's reflections as the zonal method has them for visible light. The
//! second assumes that the room reflects every wavelength alike.
//! Electric light only; the same spectrum in every direction; no
//! measurement. Shown only when the designer is opened from the spectral
//! weighting (or by a link naming the curve).

use std::sync::Arc;

use eulumdat::atla::LuminaireOpticalData;
use eulumdat::zonal::{direct_average, Room, ZonalResult};
use eulumdat::Eulumdat;
use eulumdat_i18n::{UiWeighting, ZonalWeighting};
use eulumdat_spectrum::constants::KM_PHOTOPIC;
use eulumdat_spectrum::lut::photopic;
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{
    builtin_curve, extra_metrics, umol_per_joule, weighted_dose, Basis, ExtraMetric,
    RatioReference, WeightedDose, WeightingCurve,
};

use crate::screens::spectral::{spectrum_of, Origin};
use crate::ui::{fill, Env};
use crate::weighting::{
    der_label, headline, metric_label, not_covered_note, preset_name, preset_note, SavedCurve,
    SpectrumOrigin,
};

/// Cells along the longer side of the direct light's grid (as the
/// designer's point-by-point view).
const GRID: usize = 30;

/// The link key of the Interior designer that names the curve.
pub const LINK_KEY: &str = "wplane";

/// A curve to weigh a design's light with, and how a link names it: a
/// preset's id, `saved:<name>` or `draft` (the user's own curves, kept on
/// this device).
#[derive(Clone)]
pub struct Weigh {
    pub token: String,
    pub curve: Arc<WeightingCurve>,
}

impl Weigh {
    /// The curve a link's token names: a preset, or one of the user's own
    /// from what the app keeps on this device.
    pub fn of_token(env: &Env, token: &str) -> Option<Self> {
        let curve = if let Some(name) = token.strip_prefix("saved:") {
            let saved: Vec<SavedCurve> = env
                .stored(crate::screens::weighting::SAVED_KEY)
                .and_then(|json| serde_json::from_str(json).ok())
                .unwrap_or_default();
            let found = saved.iter().find(|c| c.name == name)?;
            WeightingCurve::from_text(name, &found.text).ok()?
        } else if token == "draft" {
            let draft = env.stored(crate::screens::weighting::DRAFT_KEY)?;
            WeightingCurve::from_text("custom", draft).ok()?
        } else {
            builtin_curve(token)?
        };
        Some(Self {
            token: token.to_string(),
            curve: Arc::new(curve),
        })
    }
}

/// What a per-lux value becomes on the workplane.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    /// mW/m² per lx → W/m².
    Energy,
    /// µmol/(s·m²) per lx → µmol/(m²·s).
    Photons,
    /// A ratio to D65 → equivalent daylight illuminance in lx.
    Daylight,
}

/// One quantity: what the spectrum gives per lux.
#[derive(Clone, Debug, PartialEq)]
struct Quantity {
    /// An extra metric's id, `weighted` or `edi`.
    key: String,
    per_lx: f64,
    unit: Unit,
}

/// One row of the result, worded.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: String,
    pub label: String,
    pub per_lx: String,
    pub direct: String,
    pub total: String,
    /// The value with the room's reflections, in the row's unit.
    pub value: f64,
}

/// The estimate for a design.
#[derive(Clone)]
pub struct AtWorkplane {
    pub curve: Arc<WeightingCurve>,
    pub origin: SpectrumOrigin,
    pub dose: WeightedDose,
    extras: Vec<ExtraMetric>,
    quantities: Vec<Quantity>,
    /// Average direct illuminance on the workplane (lx, maintained).
    pub direct_lx: f64,
    /// Average illuminance with the room's reflections (lx, maintained).
    pub total_lx: f64,
}

/// A value with three significant digits (none beyond the thousandths).
pub fn number(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else if v >= 1.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.3}")
    }
}

impl AtWorkplane {
    /// The estimate for a design lit by the luminaire of `doc` (`ldt` is
    /// its light distribution, `result` the design). `None` for a spectrum
    /// without light.
    pub fn of_design(
        doc: &LuminaireOpticalData,
        ldt: &Eulumdat,
        room: &Room,
        result: &ZonalResult,
        curve: &Arc<WeightingCurve>,
    ) -> Option<Self> {
        let (sd, origin) = spectrum_of(doc);
        if sd.wavelengths.len() < 2 || sd.wavelengths.len() != sd.values.len() {
            return None;
        }
        let spd = Spd::new(&sd.wavelengths, &sd.values);
        let dose = weighted_dose(&spd, curve)?;
        let extras = extra_metrics(&spd, curve);
        let lumens = KM_PHOTOPIC * spd.integral_weighted(photopic);
        // the curve's own per-lumen values; without any, the spectrum
        // weighted with the curve as it is (peak 1)
        let mut quantities: Vec<Quantity> = extras
            .iter()
            .filter_map(|m| {
                let unit = match m.unit {
                    "mW/lm" => Unit::Energy,
                    "µmol/(s·lm)" => Unit::Photons,
                    _ => return None,
                };
                Some(Quantity {
                    key: m.id.to_string(),
                    per_lx: m.value,
                    unit,
                })
            })
            .collect();
        if quantities.is_empty() && lumens > 0.0 {
            quantities.push(match curve.basis() {
                Basis::Energy => Quantity {
                    key: "weighted".into(),
                    per_lx: 1000.0 * spd.integral_weighted(|wl| curve.value_at(wl)) / lumens,
                    unit: Unit::Energy,
                },
                Basis::Photon => Quantity {
                    key: "weighted".into(),
                    per_lx: spd.integral_weighted(|wl| curve.value_at(wl) * umol_per_joule(wl))
                        / lumens,
                    unit: Unit::Photons,
                },
            });
        }
        if let (RatioReference::D65, Some(der)) = (dose.reference, dose.ratio_to_reference) {
            quantities.push(Quantity {
                key: "edi".into(),
                per_lx: der,
                unit: Unit::Daylight,
            });
        }
        let direct_lx = direct_average(ldt, &result.layout, room, GRID, result.llf_total);
        Some(Self {
            curve: curve.clone(),
            origin: match origin {
                Origin::Measured => SpectrumOrigin::Measured,
                Origin::Synthesized { .. } => SpectrumOrigin::Synthesized,
                Origin::Sample => SpectrumOrigin::Sample,
            },
            dose,
            extras,
            quantities,
            direct_lx,
            // the two methods are independent: the zonal average can come
            // out below the direct grid's
            total_lx: result.achieved_illuminance.max(direct_lx),
        })
    }

    /// The curve's name in the user's language.
    pub fn name(&self, w: &UiWeighting) -> String {
        preset_name(w, &self.curve)
    }

    /// Why there is no result: the spectrum was not measured as far as the
    /// curve needs it (unknown, not zero).
    pub fn unknown(&self, w: &UiWeighting) -> Option<String> {
        not_covered_note(w, &self.dose)
    }

    /// The result per lux as the weighting view heads it ("Weighted dose
    /// per lux: 0.50 × incandescent").
    pub fn per_lux_line(&self, w: &UiWeighting) -> String {
        let (label, value, _, _) = headline(w, &self.dose, &self.curve, &self.extras);
        format!("{label}: {value}")
    }

    /// The note the preset adds (a hazard function, the preprint behind
    /// the near-infrared bands).
    pub fn preset_note(&self, w: &UiWeighting) -> Option<String> {
        preset_note(w, &self.curve)
    }

    /// The rows of the result (none for a spectrum that does not reach
    /// the curve's range).
    pub fn rows(&self, w: &UiWeighting, z: &ZonalWeighting) -> Vec<Row> {
        if self.dose.not_covered().is_some() {
            return Vec::new();
        }
        self.quantities
            .iter()
            .map(|q| {
                let label = match q.key.as_str() {
                    "weighted" if q.unit == Unit::Photons => z.weighted_photons.clone(),
                    "weighted" => z.weighted.clone(),
                    "edi" => fill(&z.edi, &[("{der}", der_label(w, &self.curve))]),
                    id => metric_label(w, id),
                };
                let (scale, per, unit) = match q.unit {
                    Unit::Energy => (1.0 / 1000.0, "mW/m² / lx", "W/m²"),
                    Unit::Photons => (1.0, "µmol/(s·m²) / lx", "µmol/(m²·s)"),
                    Unit::Daylight => (1.0, "× lx", "lx"),
                };
                let at = |lx: f64| q.per_lx * lx * scale;
                Row {
                    key: q.key.clone(),
                    label,
                    per_lx: format!("{} {per}", number(q.per_lx)),
                    direct: format!("{} {unit}", number(at(self.direct_lx))),
                    total: format!("{} {unit}", number(at(self.total_lx))),
                    value: at(self.total_lx),
                }
            })
            .collect()
    }

    /// The estimate as a section of the interior report (Typst; the words
    /// of `w` and `z`: English like the rest of that report).
    pub fn typst(&self, w: &UiWeighting, z: &ZonalWeighting) -> String {
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('#', "\\#")
                .replace('*', "\\*")
                .replace('_', "\\_")
                .replace('@', "\\@")
                .replace('$', "\\$")
                .replace('<', "\\<")
                .replace('[', "\\[")
                .replace(']', "\\]")
        };
        let mut out = format!(
            "\n== {}\n\n",
            esc(&fill(&z.title, &[("{curve}", self.name(w))]))
        );
        if let Some(unknown) = self.unknown(w) {
            out.push_str(&format!("{}\n\n", esc(&unknown)));
            return out;
        }
        out.push_str(&format!("{}\n\n", esc(&self.per_lux_line(w))));
        out.push_str(&format!(
            "#table(\n  columns: 4,\n  align: (left, center, center, center),\n  [*{}*], [*{}*], [*{}*], [*{}*],\n",
            esc(&z.quantity),
            esc(&z.per_lux),
            esc(&z.direct),
            esc(&z.with_reflections)
        ));
        for r in self.rows(w, z) {
            out.push_str(&format!(
                "  [{}], [{}], [*{}*], [*{}*],\n",
                esc(&r.label),
                esc(&r.per_lx),
                esc(&r.direct),
                esc(&r.total)
            ));
        }
        out.push_str(")\n\n");
        out.push_str(&format!(
            "{}\n\n",
            esc(&fill(
                &z.at,
                &[
                    ("{direct}", format!("{:.0}", self.direct_lx)),
                    ("{total}", format!("{:.0}", self.total_lx)),
                ],
            ))
        ));
        match self.origin {
            SpectrumOrigin::Measured => {}
            SpectrumOrigin::Synthesized => out.push_str(&format!("{}\n\n", esc(&w.source_synth))),
            SpectrumOrigin::Sample => out.push_str(&format!("{}\n\n", esc(&w.source_sample))),
        }
        out.push_str(&format!("{}\n\n", esc(&z.note)));
        if let Some(note) = self.preset_note(w) {
            out.push_str(&format!("{}\n\n", esc(&note)));
        }
        out.push_str(&format!("{}\n\n", esc(&w.general_note)));
        out
    }
}

#[cfg(test)]
mod tests;
