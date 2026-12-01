//! Photometric observers and the observer comparison.
//!
//! - [`Observer::V2`]: CIE 1924 V(λ), the 2° standard photometric observer
//!   (normative; every compliance check uses it), K_m = 683.002 lm/W.
//! - [`Observer::V10`]: CIE 1964 V10(λ) (= ȳ10), the 10° supplementary
//!   observer (for comparison only), K_m,10 = 683.601 lm/W. Data:
//!   `data/observer/cie-1964-10deg-v10.txt` (CIE dataset
//!   doi:10.25039/CIE.DS.sqksu2n5, CC BY-SA 4.0), 380–780 nm at 5 nm like
//!   this crate's V(λ) table, so both are compared on one grid.
//! - Prepared, not shipped: the CIE 170-2:2015 cone-fundamental-based
//!   functions VF(λ) and VF,10(λ) ([`PREPARED_OBSERVERS`]).
//!
//! The comparison follows the method of Fryc I, Listowski M, Supronowicz R,
//! Fryc J, Mozyrska D (2026), Scientific Reports,
//! doi:10.1038/s41598-026-79196-5 (implemented here from its equations):
//! LER per observer (eqs. 1–2, 380–780 nm), the relative observer
//! difference δΦv = (1 − LER/LER10)·100 % (eq. 3, from fluxes or LERs),
//! AECLD = N·P·t/A (eq. 4), the net difference against a reference source
//! δΦv,net = (1 − R_ref/R_LED)·100 % (eq. 6) with R = LER10/LER (eq. 7),
//! the flux-weighted mix of several luminaire types, and the first-order
//! dimming fraction x = 1 − δΦv/100. What these numbers are: a calculated
//! difference between two observer-weighted values of the same radiation,
//! not a change of the light and not a statement about perception.
//!
//! The crate's existing photopic results keep [`crate::constants::
//! KM_PHOTOPIC`] (683.0): they must not change. The comparison uses the
//! two constants of the standards above.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::lut::{photopic, LUT_LEN, LUT_START_NM, LUT_STEP_NM};
use crate::spd::Spd;

/// K_m of V(λ), lm/W (ISO/CIE 23539:2023, CIE 015:2018).
pub const KM_2: f64 = 683.002;
/// K_m,10 of V10(λ), lm/W (at 557 nm; ISO/CIE 23539:2023, CIE 015:2018).
pub const KM_10: f64 = 683.601;
/// Integration range of the LER (eqs. 1–2), nm.
pub const LER_RANGE_NM: (f64, f64) = (380.0, 780.0);
/// Observers the registry knows but this build does not ship yet: the
/// CIE 170-2:2015 cone-fundamental-based photometric observers.
pub const PREPARED_OBSERVERS: &[&str] = &["vf2", "vf10"];

/// A photometric observer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Observer {
    /// CIE 1924 V(λ), 2° standard observer (normative).
    #[default]
    V2,
    /// CIE 1964 V10(λ), 10° supplementary observer (not for compliance).
    V10,
}

impl Observer {
    /// The observers shipped in this build.
    pub const SHIPPED: [Observer; 2] = [Observer::V2, Observer::V10];

    /// Link / setting id: `v2`, `v10`.
    pub fn id(self) -> &'static str {
        match self {
            Observer::V2 => "v2",
            Observer::V10 => "v10",
        }
    }

    /// The observer of an id; `None` for unknown ids and for the prepared
    /// but not shipped `vf2` / `vf10`.
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "v2" | "2" | "2deg" => Some(Observer::V2),
            "v10" | "10" | "10deg" => Some(Observer::V10),
            _ => None,
        }
    }

    /// Maximum luminous efficacy K_m of the observer (lm/W).
    pub fn km(self) -> f64 {
        match self {
            Observer::V2 => KM_2,
            Observer::V10 => KM_10,
        }
    }

    /// The observer's luminous efficiency at `wl_nm` (peak 1, 0 outside
    /// 380–780 nm).
    pub fn efficiency(self, wl_nm: f64) -> f64 {
        match self {
            Observer::V2 => photopic(wl_nm),
            Observer::V10 => v10(wl_nm),
        }
    }

    /// The normative observer: compliance checks use it whatever is chosen.
    pub fn is_normative(self) -> bool {
        self == Observer::V2
    }
}

/// CIE 1964 V10(λ), 380–780 nm at 5 nm: the values of
/// `data/observer/cie-1964-10deg-v10.txt` (a test keeps them equal).
pub const V10_TABLE: [f64; LUT_LEN] = [
    0.000017364,
    0.00007156,
    0.0002534,
    0.0007685,
    0.0020044,
    0.004509,
    0.008756,
    0.014456,
    0.021391,
    0.029497,
    0.038676,
    0.049602,
    0.062077,
    0.074704,
    0.089456,
    0.106256,
    0.128201,
    0.152761,
    0.18519,
    0.21994,
    0.253589,
    0.297665,
    0.339133,
    0.395379,
    0.460777,
    0.53136,
    0.606741,
    0.68566,
    0.761757,
    0.82333,
    0.875211,
    0.92381,
    0.961988,
    0.9822,
    0.991761,
    0.99911,
    0.99734,
    0.98238,
    0.955552,
    0.915175,
    0.868934,
    0.825623,
    0.777405,
    0.720353,
    0.658341,
    0.593878,
    0.527963,
    0.461834,
    0.398057,
    0.339554,
    0.283493,
    0.228254,
    0.179828,
    0.140211,
    0.107633,
    0.081187,
    0.060281,
    0.044096,
    0.0318004,
    0.0226017,
    0.0159051,
    0.0111303,
    0.0077488,
    0.0053751,
    0.00371774,
    0.00256456,
    0.00176847,
    0.00122239,
    0.00084619,
    0.00058644,
    0.00040741,
    0.000284041,
    0.00019873,
    0.00013955,
    0.000098428,
    0.000069819,
    0.000049737,
    0.0000355405,
    0.000025486,
    0.0000183384,
    0.000013249,
];

/// V10(λ) at `wl_nm`: linear between the 5 nm values, 0 outside 380–780 nm.
pub fn v10(wl_nm: f64) -> f64 {
    let last = LUT_START_NM + (LUT_LEN - 1) as f64 * LUT_STEP_NM;
    if !(LUT_START_NM..=last).contains(&wl_nm) {
        return 0.0;
    }
    let pos = (wl_nm - LUT_START_NM) / LUT_STEP_NM;
    let i0 = (pos.floor() as usize).min(LUT_LEN - 1);
    let i1 = (i0 + 1).min(LUT_LEN - 1);
    let t = pos - i0 as f64;
    V10_TABLE[i0] * (1.0 - t) + V10_TABLE[i1] * t
}

/// K_m · ∫ S·V dλ of `spd` for `observer` (luminous flux per unit of the
/// spectrum's radiant scale).
pub fn luminous(spd: &Spd, observer: Observer) -> f64 {
    observer.km() * spd.integral_weighted(|wl| observer.efficiency(wl))
}

/// ∫ S·w dλ / ∫ S·V dλ for `observer`: a weighted quantity per unit of
/// luminous quantity (the V2 form is `metrics::weighted_per_photopic`).
pub fn weighted_per_luminous(
    spd: &Spd,
    observer: Observer,
    weight: impl Fn(f64) -> f64,
) -> Option<f64> {
    let v = spd.integral_weighted(|wl| observer.efficiency(wl));
    (v > 0.0).then(|| spd.integral_weighted(weight) / v)
}

/// Luminous efficacy of radiation for `observer` (eqs. 1–2): K_m ∫S·V dλ /
/// ∫S dλ, both over 380–780 nm. `None` without radiation there.
pub fn ler(spd: &Spd, observer: Observer) -> Option<f64> {
    let radiant = spd.integral_weighted(|wl| {
        if (LER_RANGE_NM.0..=LER_RANGE_NM.1).contains(&wl) {
            1.0
        } else {
            0.0
        }
    });
    (radiant > 0.0).then(|| luminous(spd, observer) / radiant)
}

/// R = LER10 / LER = Φv,10 / Φv (eq. 7).
pub fn ratio(spd: &Spd) -> Option<f64> {
    let (a, b) = (luminous(spd, Observer::V2), luminous(spd, Observer::V10));
    (a > 0.0).then(|| b / a)
}

/// δΦv in % (eq. 3): how much lower the luminous flux of the same
/// radiation is under the 2° observer than under the 10° observer.
pub fn delta_phi(spd: &Spd) -> Option<f64> {
    ratio(spd).map(delta_phi_from_ratio)
}

/// δΦv in % from the two luminous fluxes (eq. 3, left form).
pub fn delta_phi_from_fluxes(phi_v: f64, phi_v10: f64) -> f64 {
    (1.0 - phi_v / phi_v10) * 100.0
}

/// δΦv in % from R (eq. 3 with eq. 7).
pub fn delta_phi_from_ratio(r: f64) -> f64 {
    (1.0 - 1.0 / r) * 100.0
}

/// R from δΦv in % (R_LED = 1 / (1 − δΦv/100)).
pub fn ratio_from_delta_phi(delta_phi: f64) -> f64 {
    1.0 / (1.0 - delta_phi / 100.0)
}

/// δΦv,net in % (eq. 6): the part of the installation's observer
/// difference left once the target is converted with the reference
/// source under which it was established. R_ref = 1 gives the gross δΦv;
/// R_ref = R_LED gives 0.
pub fn delta_phi_net(r_ref: f64, r_led: f64) -> f64 {
    (1.0 - r_ref / r_led) * 100.0
}

/// Flux-weighted δΦv of an installation with several luminaire types:
/// Σ(Φv,j·δΦv,j) / ΣΦv,j over `(flux, delta_phi)` pairs.
pub fn delta_phi_mix(parts: &[(f64, f64)]) -> Option<f64> {
    let total: f64 = parts.iter().map(|p| p.0).sum();
    (total > 0.0).then(|| parts.iter().map(|p| p.0 * p.1).sum::<f64>() / total)
}

/// Annual electricity consumption for lighting per floor area (eq. 4),
/// kWh·m⁻²·yr⁻¹: N luminaires of `power_w` for `hours` per year on
/// `area_m2`.
pub fn aecld(n: f64, power_w: f64, hours: f64, area_m2: f64) -> f64 {
    if area_m2 <= 0.0 {
        return 0.0;
    }
    n * power_w * hours / area_m2 / 1000.0
}

/// The calculated difference of a consumption figure for δΦv in %:
/// consumption scales with installed flux (exact for a given spectrum).
pub fn delta_consumption(consumption: f64, delta_phi: f64) -> f64 {
    consumption * delta_phi / 100.0
}

/// Flux-equivalent luminaire count N·(1 − δΦv/100): not a buildable
/// layout.
pub fn flux_equivalent_count(n: f64, delta_phi: f64) -> f64 {
    n * (1.0 - delta_phi / 100.0)
}

/// Drive fraction of the dimming alternative, x = 1 − δΦv/100: a
/// first-order approximation assuming constant driver efficiency and
/// constant LER10.
pub fn dimming_fraction(delta_phi: f64) -> f64 {
    1.0 - delta_phi / 100.0
}

/// A conventional reference source for the net scenario: R = LER10 / LER.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferenceSource {
    pub id: &'static str,
    /// Correlated colour temperature (K, from the CIE 1931 2° chromaticity).
    pub cct_k: f64,
    /// R of eq. (7).
    pub ratio: f64,
}

/// The CIE fluorescent illuminants FL1–FL12 (CIE 015:2018, 380–780 nm at
/// 5 nm) with their R, computed with this module's tables; the test
/// `fluorescent_ratios_match_the_cie_spectra` recomputes them from the
/// spectra.
pub const FL_REFERENCES: [ReferenceSource; 12] = [
    ReferenceSource {
        id: "FL1",
        cct_k: 6428.0,
        ratio: 1.086263091,
    },
    ReferenceSource {
        id: "FL2",
        cct_k: 4224.0,
        ratio: 1.058380127,
    },
    ReferenceSource {
        id: "FL3",
        cct_k: 3446.0,
        ratio: 1.044832209,
    },
    ReferenceSource {
        id: "FL4",
        cct_k: 2938.0,
        ratio: 1.036636264,
    },
    ReferenceSource {
        id: "FL5",
        cct_k: 6345.0,
        ratio: 1.082415091,
    },
    ReferenceSource {
        id: "FL6",
        cct_k: 4148.0,
        ratio: 1.052458409,
    },
    ReferenceSource {
        id: "FL7",
        cct_k: 6495.0,
        ratio: 1.091671195,
    },
    ReferenceSource {
        id: "FL8",
        cct_k: 4997.0,
        ratio: 1.081178684,
    },
    ReferenceSource {
        id: "FL9",
        cct_k: 4149.0,
        ratio: 1.068064711,
    },
    ReferenceSource {
        id: "FL10",
        cct_k: 4998.0,
        ratio: 1.066357450,
    },
    ReferenceSource {
        id: "FL11",
        cct_k: 3999.0,
        ratio: 1.057031225,
    },
    ReferenceSource {
        id: "FL12",
        cct_k: 3000.0,
        ratio: 1.045472045,
    },
];

/// CIE illuminant A as a reference source (computed from its formula).
pub fn illuminant_a_reference() -> ReferenceSource {
    let a = crate::synth::illuminant_a(380.0, 5.0, 780.0);
    ReferenceSource {
        id: "A",
        cct_k: 2856.0,
        ratio: ratio(&a).unwrap_or(1.0),
    }
}

/// The fluorescent illuminant whose CCT is nearest to `cct_k`.
pub fn nearest_fluorescent(cct_k: f64) -> ReferenceSource {
    *FL_REFERENCES
        .iter()
        .min_by(|a, b| (a.cct_k - cct_k).abs().total_cmp(&(b.cct_k - cct_k).abs()))
        .expect("twelve references")
}

/// Which reference the net scenario converts the target with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetReference {
    /// CIE illuminant A.
    #[default]
    IlluminantA,
    /// The CCT-matched CIE fluorescent illuminant (FL1–FL12).
    Fluorescent,
    /// No net scenario.
    None,
}

impl NetReference {
    pub fn id(self) -> &'static str {
        match self {
            NetReference::IlluminantA => "A",
            NetReference::Fluorescent => "FL",
            NetReference::None => "none",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim() {
            "A" | "a" => Some(NetReference::IlluminantA),
            "FL" | "fl" => Some(NetReference::Fluorescent),
            "none" => Some(NetReference::None),
            _ => None,
        }
    }

    /// The reference source for an installation of `cct_k` (the FL choice
    /// needs a CCT).
    pub fn source(self, cct_k: Option<f64>) -> Option<ReferenceSource> {
        match self {
            NetReference::IlluminantA => Some(illuminant_a_reference()),
            NetReference::Fluorescent => cct_k.map(nearest_fluorescent),
            NetReference::None => None,
        }
    }
}

/// Gross and net observer differences of one installed spectrum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObserverComparison {
    /// LER under V(λ) and V10(λ), lm/W.
    pub ler: f64,
    pub ler10: f64,
    /// R = LER10/LER.
    pub ratio: f64,
    /// Gross δΦv, %.
    pub gross: f64,
    /// Net δΦv against `reference`, %.
    pub net: Option<f64>,
    pub reference: Option<ReferenceSource>,
}

/// The comparison of `spd` (CCT `cct_k` for the FL reference).
pub fn compare(spd: &Spd, net: NetReference, cct_k: Option<f64>) -> Option<ObserverComparison> {
    let ler2 = ler(spd, Observer::V2)?;
    let ler10 = ler(spd, Observer::V10)?;
    let r = ratio(spd)?;
    let reference = net.source(cct_k);
    Some(ObserverComparison {
        ler: ler2,
        ler10,
        ratio: r,
        gross: delta_phi_from_ratio(r),
        net: reference.map(|s| delta_phi_net(s.ratio, r)),
        reference,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn illuminant_a() {
        let a = crate::synth::illuminant_a(380.0, 5.0, 780.0);
        let d = delta_phi(&a).unwrap();
        assert!((d - 5.27).abs() <= 0.05, "{d}");
        // from fluxes and from LERs: the same
        let (p2, p10) = (luminous(&a, Observer::V2), luminous(&a, Observer::V10));
        let (l2, l10) = (
            ler(&a, Observer::V2).unwrap(),
            ler(&a, Observer::V10).unwrap(),
        );
        assert!((delta_phi_from_fluxes(p2, p10) - (1.0 - l2 / l10) * 100.0).abs() < 1e-9);
        assert!((delta_phi_from_fluxes(p2, p10) - d).abs() < 1e-9);
    }

    #[test]
    fn net_mix_and_consumption() {
        let r_led = ratio_from_delta_phi(7.06);
        assert_relative_eq!(delta_phi_net(1.0, r_led), 7.06, epsilon = 1e-9);
        assert_relative_eq!(delta_phi_net(r_led, r_led), 0.0, epsilon = 1e-12);
        assert_relative_eq!(
            delta_phi_mix(&[(1000.0, 5.0), (1000.0, 9.0)]).unwrap(),
            7.0,
            epsilon = 1e-12
        );
        // the classroom of the paper at 500 lx: 13.8 kWh/m²/yr
        assert!((delta_consumption(13.8, 7.06) - 0.97).abs() < 0.005);
        assert!((delta_consumption(13.8, 9.44) - 1.30).abs() < 0.005);
        assert_relative_eq!(
            aecld(15.0, 18.0, 2250.0, 44.0),
            15.0 * 18.0 * 2250.0 / 44.0 / 1000.0
        );
        assert_relative_eq!(flux_equivalent_count(9.0, 7.0), 8.37, epsilon = 1e-12);
        assert_relative_eq!(dimming_fraction(7.06), 0.9294, epsilon = 1e-12);
    }

    #[test]
    fn registry() {
        assert_eq!(Observer::default(), Observer::V2);
        assert_eq!(Observer::from_id("v10"), Some(Observer::V10));
        assert_eq!(Observer::from_id("vf10"), None, "prepared, not shipped");
        assert!(PREPARED_OBSERVERS.contains(&"vf2"));
        assert!(Observer::V2.is_normative() && !Observer::V10.is_normative());
        assert_eq!(v10(555.0), 0.99911);
        assert_eq!(v10(300.0), 0.0);
        assert_eq!(nearest_fluorescent(4000.0).id, "FL11");
        assert_eq!(nearest_fluorescent(3000.0).id, "FL12");
        assert_eq!(nearest_fluorescent(6500.0).id, "FL7");
    }

    /// The V10 table is the data file.
    #[cfg(feature = "std")]
    #[test]
    fn v10_table_is_the_data_file() {
        let text = include_str!("../data/observer/cie-1964-10deg-v10.txt");
        let vals: Vec<f64> = text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| l.split('\t').nth(1).unwrap().trim().parse().unwrap())
            .collect();
        assert_eq!(vals.len(), LUT_LEN);
        for (a, b) in vals.iter().zip(V10_TABLE.iter()) {
            assert_eq!(a, b);
        }
    }
}
