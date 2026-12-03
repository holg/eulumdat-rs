//! The photometric observer's comparison for an installation: what a
//! design means when its light is rated with the CIE 10° observer V10(λ)
//! instead of the normative 2° observer V(λ).
//!
//! Method: Fryc I et al. (2026), Scientific Reports,
//! doi:10.1038/s41598-026-79196-5 (implemented from its equations; the
//! arithmetic is `eulumdat_spectrum::observer`). Compliance checks never
//! use the 10° observer: they stay on V(λ).

use eulumdat::atla::LuminaireOpticalData;
use eulumdat::zonal::{LayoutCheck, Room, ZonalResult};
use eulumdat::Eulumdat;
use eulumdat_i18n::UiObserver;
use eulumdat_spectrum::observer::{self, NetReference};
use eulumdat_spectrum::spd::Spd;

/// The paper.
pub use crate::spectral::OBSERVER_DOI_URL as DOI_URL;

/// The spectrum of a luminaire document: its first emitter spectrum, else
/// one synthesized from its colour temperature (`Some(cct)` in the pair).
pub fn luminaire_spectrum(doc: &LuminaireOpticalData) -> Option<(Spd, Option<f64>)> {
    if let Some(s) = doc
        .emitters
        .iter()
        .find_map(|e| e.spectral_distribution.clone())
    {
        if s.wavelengths.len() >= 2 && s.wavelengths.len() == s.values.len() {
            return Some((Spd::new(&s.wavelengths, &s.values), None));
        }
    }
    let (cct, cri) = doc.emitters.iter().find_map(|e| {
        e.cct
            .map(|cct| (cct, e.color_rendering.as_ref().and_then(|c| c.ra)))
    })?;
    let s = eulumdat::atla::spectral::synthesize_spectrum(cct, cri);
    Some((Spd::new(&s.wavelengths, &s.values), Some(cct)))
}

/// CCT of a spectrum (CIE 1931 2°), when it has one.
pub fn cct_of(spd: &Spd) -> Option<f64> {
    let sd = eulumdat::atla::SpectralDistribution {
        wavelengths: spd.wavelengths().to_vec(),
        values: spd.values().to_vec(),
        units: eulumdat::atla::SpectralUnits::Relative,
        ..Default::default()
    };
    Some(eulumdat::atla::colorimetry::analyze(&sd).cct_k).filter(|c| c.is_finite() && *c > 0.0)
}

fn fmt(v: f64, d: usize) -> String {
    format!("{v:.d$}")
}

/// One scenario row of the installation comparison.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenarioRow {
    pub label: String,
    pub delta_phi: f64,
    pub equivalent: f64,
    pub layout: Option<LayoutCheck>,
    pub dimming: f64,
    pub delta_aecld: f64,
}

/// The interior designer's observer comparison (inputs from the design).
#[derive(Clone, Debug, PartialEq)]
pub struct InteriorComparison {
    pub n: usize,
    pub power_w: f64,
    pub hours: f64,
    pub area_m2: f64,
    pub aecld: f64,
    pub target_lux: f64,
    pub achieved_lux: f64,
    pub ratio: f64,
    pub synthesized_cct: Option<f64>,
    /// U₀ asked for, the design's own U₀ on the same grid, and the value
    /// the whole-luminaire layouts were held to (the lower of the two: a
    /// design below the requirement cannot be beaten on it).
    pub u0_required: f64,
    pub u0_design: Option<f64>,
    pub u0_used: f64,
    pub rows: Vec<ScenarioRow>,
}

/// Point grid of the interior designer's U₀ (`compute_ppb_overlay`).
pub const PPB_GRID: usize = 30;

/// Compute the comparison for a design: gross and (with a reference) net
/// scenarios, each with the flux-equivalent count, the smallest whole
/// layout that still reaches the converted target and `u0_min`, the
/// dimming fraction and ΔAECLD.
#[allow(clippy::too_many_arguments)]
pub fn interior_comparison(
    ldt: &Eulumdat,
    room: &Room,
    design: &ZonalResult,
    spd: &Spd,
    synthesized_cct: Option<f64>,
    hours: f64,
    reference: NetReference,
    u0_min: f64,
    t: &UiObserver,
) -> Option<InteriorComparison> {
    let cmp = observer::compare(spd, reference, synthesized_cct.or_else(|| cct_of(spd)))?;
    let n = design.layout.count;
    let area = room.area();
    let aecld = observer::aecld(n as f64, design.luminaire_watts, hours, area);
    let target = design.target_illuminance;
    let u0_design = (n > 0).then(|| {
        eulumdat::zonal::compute_ppb_overlay(
            ldt,
            &design.layout,
            room,
            PPB_GRID,
            design.llf_total,
            design.cu,
            design.achieved_illuminance,
        )
        .uniformity_min_avg
    });
    let u0_used = match u0_design {
        Some(u) if u < u0_min => u,
        _ => u0_min,
    };
    let mut scenarios = vec![(t.gross.clone(), cmp.gross)];
    if let (Some(net), Some(r)) = (cmp.net, cmp.reference) {
        let name = if r.id == "A" {
            t.ref_a.clone()
        } else {
            format!("{} ({})", t.ref_fl, r.id)
        };
        scenarios.push((t.net.replace("{ref}", &name), net));
    }
    let rows = scenarios
        .into_iter()
        .map(|(label, d)| ScenarioRow {
            label,
            delta_phi: d,
            equivalent: observer::flux_equivalent_count(n as f64, d),
            // V(λ)-equivalent of the target under the scenario
            layout: eulumdat::zonal::smallest_layout(
                ldt,
                room,
                design,
                target * observer::dimming_fraction(d),
                Some(u0_used),
                PPB_GRID,
            ),
            dimming: observer::dimming_fraction(d),
            delta_aecld: observer::delta_consumption(aecld, d),
        })
        .collect();
    Some(InteriorComparison {
        n,
        power_w: design.luminaire_watts,
        hours,
        area_m2: area,
        aecld,
        target_lux: target,
        achieved_lux: design.achieved_illuminance,
        ratio: cmp.ratio,
        synthesized_cct,
        u0_required: u0_min,
        u0_design,
        u0_used,
        rows,
    })
}

impl InteriorComparison {
    /// The installation the comparison starts from, in words.
    pub fn baseline_text(&self, t: &UiObserver) -> String {
        t.baseline
            .replace("{n}", &self.n.to_string())
            .replace("{p}", &fmt(self.power_w, 1))
            .replace("{a}", &fmt(self.aecld, 2))
    }

    /// The design's mean illuminance under the 10° observer, and R.
    pub fn em10_text(&self, t: &UiObserver) -> String {
        format!(
            "{} · R = {}",
            t.em10
                .replace("{e}", &fmt(self.achieved_lux * self.ratio, 0)),
            fmt(self.ratio, 4)
        )
    }

    /// The note when the layouts were held to the design's own U₀.
    pub fn u0_note(&self, t: &UiObserver) -> Option<String> {
        let u = self.u0_design?;
        (u < self.u0_required).then(|| {
            t.u0_held
                .replace("{u}", &fmt(u, 2))
                .replace("{req}", &fmt(self.u0_required, 2))
        })
    }

    /// A scenario's change of the consumption, per year and in percent.
    pub fn aecld_text(&self, row: &ScenarioRow, t: &UiObserver) -> String {
        let pct = if self.aecld > 0.0 {
            row.delta_aecld / self.aecld * 100.0
        } else {
            0.0
        };
        t.aecld_value
            .replace("{v}", &fmt(row.delta_aecld, 2))
            .replace("{pct}", &fmt(pct, 2))
    }
}

impl ScenarioRow {
    /// The smallest whole layout of the scenario, in words.
    pub fn layout_text(&self, t: &UiObserver) -> String {
        match &self.layout {
            Some(l) => t
                .layout_value
                .replace("{n}", &l.layout.count.to_string())
                .replace("{rows}", &l.layout.rows.to_string())
                .replace("{cols}", &l.layout.cols.to_string())
                .replace("{lux}", &fmt(l.achieved_illuminance, 0))
                .replace("{u0}", &l.uniformity.map(|u| fmt(u, 2)).unwrap_or_default()),
            None => t.layout_none.clone(),
        }
    }

    /// The table's cells after the scenario's name: δΦv, the equivalent
    /// count, the layout, the dimming fraction, ΔAECLD.
    pub fn cells(&self, of: &InteriorComparison, t: &UiObserver) -> [String; 5] {
        [
            format!("{} %", fmt(self.delta_phi, 2)),
            fmt(self.equivalent, 1),
            self.layout_text(t),
            fmt(self.dimming, 3),
            of.aecld_text(self, t),
        ]
    }
}

/// Typst section of the comparison for the interior PDF (citation as a
/// footnote).
pub fn interior_typst(c: &InteriorComparison, t: &UiObserver) -> String {
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('#', "\\#")
            .replace('*', "\\*")
            .replace('_', "\\_")
            .replace('@', "\\@")
            .replace('$', "\\$")
            .replace('<', "\\<")
    };
    let mut out = format!(
        "\n== {}#footnote[{} #link(\"{DOI_URL}\")]\n\n",
        esc(&t.panel_title),
        esc(&t.method)
    );
    out.push_str(&format!("{}\n\n", esc(&c.baseline_text(t))));
    out.push_str(&format!(
        "#table(columns: 6, [*{}*], [*{}*], [*{}*], [*{}*], [*{}*], [*{}*],\n",
        esc(&t.col_scenario),
        esc(&t.col_delta),
        esc(&t.col_equiv),
        esc(&t.col_layout),
        esc(&t.col_dim),
        esc(&t.col_aecld)
    ));
    for r in &c.rows {
        let layout = match &r.layout {
            Some(l) => format!("{} ({} × {})", l.layout.count, l.layout.rows, l.layout.cols),
            None => t.layout_none.clone(),
        };
        out.push_str(&format!(
            "  [{}], [{} %], [{}], [{}], [{}], [{}],\n",
            esc(&r.label),
            fmt(r.delta_phi, 2),
            fmt(r.equivalent, 1),
            esc(&layout),
            fmt(r.dimming, 3),
            esc(&c.aecld_text(r, t))
        ));
    }
    out.push_str(")\n\n");
    if let Some(n) = c.u0_note(t) {
        out.push_str(&format!("#text(size: 8pt)[{}]\n\n", esc(&n)));
    }
    for note in [
        &t.equiv_note,
        &t.dim_note,
        &t.bounds,
        &t.calc_note,
        &t.compliance_note,
    ] {
        out.push_str(&format!("#text(size: 8pt)[{}]\n\n", esc(note)));
    }
    out
}
