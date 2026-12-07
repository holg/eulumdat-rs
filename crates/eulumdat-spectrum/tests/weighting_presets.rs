//! The preset registry of `weighting`: references, energy / photon basis,
//! the CIE S 026 α-opic curves, the formula presets and the extra metrics.
//! The presets whose data is restricted (ICNIRP hazard functions, McCree)
//! are tested with `--features restricted-weightings`.

use approx::assert_relative_eq;
use eulumdat_spectrum::daylight::d_illuminant;
use eulumdat_spectrum::metrics::{melanopic_der, sp_ratio, SpectralMetrics};
use eulumdat_spectrum::synth::illuminant_a;
use eulumdat_spectrum::weighting::{
    builtin_curve, builtin_curves, extra_metrics, umol_per_joule, weighted_dose, Basis,
    PresetGroup, RatioReference,
};
use eulumdat_spectrum::Spd;

fn preset(id: &str) -> eulumdat_spectrum::WeightingCurve {
    builtin_curve(id).unwrap_or_else(|| panic!("preset {id}"))
}

/// A narrow line at `nm` (1 nm triangle): what "monochromatic" means here.
fn line(nm: f64) -> Spd {
    Spd::new(&[nm - 1.0, nm, nm + 1.0], &[0.0, 1.0, 0.0])
}

fn extra(spd: &Spd, id: &str, metric: &str) -> f64 {
    extra_metrics(spd, &preset(id))
        .into_iter()
        .find(|m| m.id == metric)
        .unwrap_or_else(|| panic!("{id}: no {metric}"))
        .value
}

#[test]
fn every_preset_has_its_fields() {
    for c in builtin_curves() {
        let id = c.id().expect("id");
        assert!(c.kind().is_some(), "{id}: kind");
        assert!(c.group().is_some(), "{id}: group");
        assert!(c.meta("source").is_some(), "{id}: source");
        assert!(
            c.meta("licence").is_some()
                || c.meta("source").unwrap().starts_with("formula")
                || c.meta("source").unwrap().starts_with("definition"),
            "{id}: licence"
        );
        if c.reference() == RatioReference::D65 {
            assert!(c.d65_per_photopic().is_some(), "{id}: D65 value");
        }
    }
    let groups: Vec<PresetGroup> = builtin_curves().iter().filter_map(|c| c.group()).collect();
    let mut sorted = groups.clone();
    sorted.sort();
    assert_eq!(groups, sorted, "offered by group");
    assert_eq!(
        preset("protoporphyrin-ix").id(),
        Some("ppix"),
        "old id still works"
    );
}

/// Illuminant A against itself is exactly 1 for every A-referenced preset;
/// D65 against itself is 1 for the D65-referenced ones (our D65 is the CIE
/// daylight reconstruction at 6500 K, 10 nm steps, here interpolated to
/// 1 nm as a measured spectrum would come; the CIE constants are for
/// tabulated D65: within 0.001).
#[test]
fn references_against_themselves() {
    let a = illuminant_a(300.0, 1.0, 950.0);
    let d65 = d_illuminant(6500.0).resampled(380.0, 1.0, 780.0);
    for c in builtin_curves() {
        let id = c.id().unwrap().to_string();
        match c.reference() {
            RatioReference::IlluminantA => {
                let r = weighted_dose(&a, &c).unwrap().ratio_to_reference.unwrap();
                assert_relative_eq!(r, 1.0, epsilon = 1e-12);
            }
            RatioReference::D65 => {
                let r = weighted_dose(&d65, &c).unwrap().ratio_to_reference.unwrap();
                assert!((r - 1.0).abs() < 1e-3, "{id}: D65 {r}");
            }
            RatioReference::None => {
                assert_eq!(weighted_dose(&a, &c).unwrap().ratio_to_reference, None);
            }
        }
    }
}

/// α-opic DERs of CIE illuminant A. CIE S 026 α-opic Toolbox v1.049a
/// stores no result for illuminant A (its outputs are formulas over the
/// spectrum chosen in Excel); these values follow its definition with its
/// own data: illuminant A at 1 nm, the CIE S 026 action spectra, V(λ), and
/// the toolbox's α-opic efficacies of D65 (0.8172896, 1.4558263, 1.6289078,
/// 1.4497036, 1.3262132 mW/lm), K_m = 683.002 lm/W.
#[test]
fn alpha_opic_ders_of_illuminant_a() {
    let a = illuminant_a(380.0, 1.0, 780.0);
    for (id, expect) in [
        ("s_cone", 0.3110),
        ("m_cone", 0.8066),
        ("l_cone", 1.0171),
        ("rhodopic", 0.5730),
        ("melanopic", 0.4957),
    ] {
        let d = weighted_dose(&a, &preset(id)).unwrap();
        assert_eq!(d.reference, RatioReference::D65);
        let der = d.ratio_to_reference.unwrap();
        assert!((der - expect).abs() <= 0.005, "{id}: {der} vs {expect}");
    }
    // the melanopic DER is the crate's melanopic_der, unchanged
    let mel = weighted_dose(&a, &preset("melanopic"))
        .unwrap()
        .ratio_to_reference
        .unwrap();
    assert_relative_eq!(mel, melanopic_der(&a), epsilon = 1e-12);
}

#[test]
fn photon_basis() {
    // λ / (h·c·N_A) in µmol/J
    for (nm, expect) in [(555.0, 4.64), (400.0, 3.34), (700.0, 5.85)] {
        let direct = umol_per_joule(nm);
        assert!((direct / expect - 1.0).abs() < 0.005, "{nm}: {direct}");
        // a narrow line through the PAR preset's µmol/J
        let via_par = extra(&line(nm), "par", "ppf_per_w");
        assert!((via_par / expect - 1.0).abs() < 0.005, "{nm}: {via_par}");
    }
    assert_eq!(preset("par").basis(), Basis::Photon);
    assert_eq!(preset("ppix").basis(), Basis::Energy);
}

#[test]
fn par_edges() {
    let par = preset("par");
    assert_eq!(par.value_at(399.0), 0.0);
    assert_eq!(par.value_at(401.0), 1.0);
    assert_eq!(extra(&line(399.0), "par", "ppf_per_w"), 0.0);
    let full = extra(&line(401.0), "par", "ppf_per_w");
    assert!((full / umol_per_joule(401.0) - 1.0).abs() < 1e-3, "{full}");
    // per lumen of the same line: per watt over its luminous efficacy
    let per_lm = extra(&line(555.0), "par", "ppf_per_lm");
    let ler = SpectralMetrics::from_spd(&line(555.0)).ler_lm_per_w;
    assert_relative_eq!(per_lm, umol_per_joule(555.0) / ler, max_relative = 0.01);
}

#[test]
fn rayleigh_is_lambda_to_the_minus_four() {
    let r = preset("rayleigh");
    assert_eq!(r.value_at(380.0), 1.0);
    assert_relative_eq!(r.value_at(760.0), 0.0625, epsilon = 1e-12);
    assert_relative_eq!(
        r.value_at(570.0),
        (380.0_f64 / 570.0).powi(4),
        epsilon = 1e-12
    );
}

#[test]
fn scotopic_sp_ratio_is_spectrum_labs() {
    for spd in [
        illuminant_a(380.0, 5.0, 780.0),
        d_illuminant(6500.0),
        line(590.0),
    ] {
        let sp = extra(&spd, "scotopic", "sp_ratio");
        assert!((sp - SpectralMetrics::from_spd(&spd).sp_ratio).abs() < 0.01);
        assert_eq!(sp, sp_ratio(&spd));
    }
    // illuminant A: the commonly quoted 1.41
    assert!((extra(&illuminant_a(380.0, 5.0, 780.0), "scotopic", "sp_ratio") - 1.41).abs() < 0.02);
}

#[test]
fn cie_alpha_opic_curves_are_the_cie_table() {
    // spot values of CIE S 026 Table 2 (dataset 10.25039/CIE.DS.vqqhzp5a)
    let s = preset("s_cone");
    assert_eq!(s.range_nm, (390.0, 615.0));
    assert_relative_eq!(s.absolute_at(448.0), 0.999978, epsilon = 1e-9);
    assert_relative_eq!(s.absolute_at(545.0), 1.75573e-3, epsilon = 1e-12);
    let m = preset("m_cone");
    assert_relative_eq!(m.absolute_at(541.0), 0.999942, epsilon = 1e-9);
    assert_relative_eq!(m.absolute_at(545.0), 0.991383, epsilon = 1e-9);
    let l = preset("l_cone");
    assert_relative_eq!(l.absolute_at(569.0), 0.999965, epsilon = 1e-9);
    assert_relative_eq!(l.absolute_at(545.0), 0.92666, epsilon = 1e-9);
    let rh = preset("rhodopic");
    assert_relative_eq!(rh.absolute_at(508.0), 1.0, epsilon = 1e-12);
    assert_relative_eq!(rh.absolute_at(545.0), 0.564, epsilon = 1e-12);
}

#[test]
fn phytochrome_photostationary_state() {
    let pr = preset("phytochrome");
    assert_eq!(pr.basis(), Basis::Photon);
    assert_eq!(pr.reference(), RatioReference::None);
    // red light drives phytochrome to Pfr, far-red back to Pr
    let red = extra(&line(660.0), "phytochrome", "pss");
    let far_red = extra(&line(730.0), "phytochrome", "pss");
    assert!(red > 0.8, "{red}");
    assert!(far_red < 0.1, "{far_red}");
    // R:FR of a source with equal photon flux in both bands is 1
    let w: Vec<f64> = (600..=800).map(f64::from).collect();
    let v: Vec<f64> = w.iter().map(|nm| nm.recip() * 1e3).collect(); // flat in photons
    let rfr = extra(&Spd::new(&w, &v), "phytochrome", "r_fr");
    assert!((rfr - 1.0).abs() < 1e-3, "{rfr}");
    // the cross-sections keep their unit (m² per mol, Kusuma & Bugbee 2021)
    assert_relative_eq!(pr.absolute_at(660.0), 4209.132688, epsilon = 1e-6);
    let pfr = preset("phytochrome_pfr");
    assert_relative_eq!(pfr.absolute_at(730.0), 1209.052606, epsilon = 1e-6);
}

#[cfg(feature = "restricted-weightings")]
#[test]
fn icnirp_hazard_functions() {
    let b = preset("blue_light_hazard");
    let a = preset("aphakic_hazard");
    assert!(b.meta("permission").is_some());
    // B(λ) reaches 1.0 between 435 and 440 nm, as in the ICNIRP table
    assert_eq!(b.absolute_at(435.0), 1.0);
    assert_eq!(b.absolute_at(440.0), 1.0);
    assert!(b.absolute_at(430.0) < 1.0 && b.absolute_at(445.0) < 1.0);
    assert_relative_eq!(b.absolute_at(485.0), 0.4, epsilon = 1e-12);
    assert_relative_eq!(b.absolute_at(650.0), 0.001, epsilon = 1e-12);
    // A(λ) keeps its scale (6.00 in the UV) and equals B(λ) from 440 nm
    assert_relative_eq!(a.absolute_at(310.0), 6.0, epsilon = 1e-12);
    for nm in [440.0, 470.0, 520.0, 600.0] {
        assert_relative_eq!(a.absolute_at(nm), b.absolute_at(nm), epsilon = 1e-12);
    }
    // mW/lm of a 450 nm line: B(450) / (683 · V(450)) × 1000
    let blh = extra(&line(450.0), "blue_light_hazard", "hazard_mw_per_lm");
    let expect = 1000.0 * 0.94 / (683.0 * eulumdat_spectrum::lut::photopic(450.0));
    assert!((blh / expect - 1.0).abs() < 0.01, "{blh} vs {expect}");
}

#[cfg(feature = "restricted-weightings")]
#[test]
fn mccree_yield_photon_flux() {
    let m = preset("mccree");
    assert!(m.meta("permission").is_some());
    assert_eq!(m.basis(), Basis::Photon);
    assert_relative_eq!(m.absolute_at(600.0), 1.0, epsilon = 1e-12);
    assert_relative_eq!(m.absolute_at(450.0), 0.75, epsilon = 1e-12);
    // YPF of a 600 nm line = its photon flux (efficiency 1 there)
    let ypf = extra(&line(600.0), "mccree", "ypf_per_lm");
    let ppf = extra(&line(600.0), "par", "ppf_per_lm");
    assert!((ypf / ppf - 1.0).abs() < 1e-3, "{ypf} vs {ppf}");
}

/// PhotochemCAD uroporphyrins (Lindsey Lab, measured by A. R. M. Soares;
/// CC BY 4.0 with permission, docs/licenses/photochemcad.txt): absorption
/// curves with their medium, each Soret peak between 395 and 410 nm.
/// (Coproporphyrin I in phosphate buffer peaks at 390 nm and is not
/// shipped.)
#[test]
fn photochemcad_uroporphyrins() {
    for (id, name, soret) in [
        ("uro1", "Uroporphyrin I (DMSO)", 403.0),
        ("uro3", "Uroporphyrin III (phosphate buffer)", 398.0),
    ] {
        let c = preset(id);
        assert_eq!(c.name, name);
        assert_eq!(c.reference(), RatioReference::IlluminantA);
        assert_eq!(c.basis(), Basis::Energy);
        assert_eq!(
            c.meta("permission_status"),
            None,
            "licence agreed: no warning"
        );
        assert!(c.meta("licence").unwrap().starts_with("CC BY 4.0"));
        assert!(c.meta("attribution").unwrap().contains("Soares et al."));
        assert!(c.meta("medium").is_some() && c.meta("measured").unwrap().contains("Soares"));
        // peak 1.0 on the grid, at the Soret band
        let peak = (300..=500)
            .map(|nm| (nm as f64, c.value_at(nm as f64)))
            .fold((0.0, f64::MIN), |b, p| if p.1 > b.1 { p } else { b });
        assert_eq!(peak.1, 1.0);
        assert!(
            (395.0..=410.0).contains(&peak.0),
            "{id}: Soret at {}",
            peak.0
        );
        assert_eq!(peak.0, soret);
        // illuminant A against itself
        let a = illuminant_a(300.0, 1.0, 950.0);
        assert_relative_eq!(
            weighted_dose(&a, &c).unwrap().ratio_to_reference.unwrap(),
            1.0,
            epsilon = 1e-12
        );
    }
    assert!(builtin_curve("copro1").is_none());
}

/// A built-in curve copied to the editor (`to_text`) and read back keeps
/// its scale: absolute values (cross-sections, hazard functions) survive.
#[test]
fn text_copies_keep_the_scale() {
    let pr = preset("phytochrome");
    let back = eulumdat_spectrum::WeightingCurve::from_input(
        "copy",
        &eulumdat_spectrum::weighting::parse_points(&pr.to_text()).unwrap(),
    )
    .unwrap();
    // `to_text` writes the peak-1 values with 6 decimals
    let peak = (300..=800)
        .map(|nm| pr.absolute_at(nm as f64))
        .fold(0.0_f64, f64::max);
    for nm in [450.0, 660.0, 730.0] {
        let (b, p) = (back.absolute_at(nm), pr.absolute_at(nm));
        assert!((b - p).abs() <= 1e-6 * peak, "{nm}: {b} vs {p}");
    }
    // and the PSS from the copy is the preset's
    let red = line(660.0);
    let a = extra_metrics(&red, &pr)[0].value;
    let b = extra_metrics(&red, &back)[0].value;
    assert_relative_eq!(a, b, max_relative = 1e-4);
}

/// The observer setting: V(λ) is the existing path bit for bit; V10(λ)
/// changes the dose per lux (and its ratio to A), not the α-opic DER,
/// which CIE S 026 defines with V(λ).
#[test]
fn observer_v10_changes_per_lux_values_not_the_der() {
    use eulumdat_spectrum::observer::Observer;
    use eulumdat_spectrum::weighting::{extra_metrics_with, weighted_dose_with};
    let s = eulumdat_spectrum::synth::synthesize(4000.0);
    for id in ["ppix", "melanopic", "par", "scotopic"] {
        let c = preset(id);
        let v2 = weighted_dose(&s, &c).unwrap();
        assert_eq!(
            weighted_dose_with(&s, &c, Observer::V2).unwrap(),
            v2,
            "{id}"
        );
        assert_eq!(
            extra_metrics_with(&s, &c, Observer::V2),
            extra_metrics(&s, &c),
            "{id}"
        );
        let v10 = weighted_dose_with(&s, &c, Observer::V10).unwrap();
        assert_ne!(v10.ratio_to_a, v2.ratio_to_a, "{id}");
        if c.reference() == RatioReference::D65 {
            assert_eq!(
                v10.ratio_to_reference, v2.ratio_to_reference,
                "{id}: DER stays on V(λ)"
            );
        }
    }
    // per lumen: fewer µmol per V10 lumen (V10 assigns more lumens)
    let p2 = extra(&s, "par", "ppf_per_lm");
    let p10 = extra_metrics_with(&s, &preset("par"), Observer::V10)[0].value;
    let r = eulumdat_spectrum::observer::ratio(&s).unwrap();
    assert!((p2 / p10 / r - 1.0).abs() < 1e-3, "{p2} / {p10} vs R {r}");
}

/// The near-infrared preset (bands after Meihami et al. 2026, a preprint):
/// illuminant A is the reference, the per-lux values are band integrals on
/// the spectrum's own points, and a spectrum that was not measured into the
/// near infrared has no result (not zero).
#[test]
fn near_infrared_per_lux() {
    let c = preset("nir");
    assert_eq!(c.group(), Some(PresetGroup::Health));
    assert_eq!(c.reference(), RatioReference::IlluminantA);
    assert_eq!(c.needs_to(), Some(900.0));
    // the source says what it is
    let source = c.meta("source").unwrap();
    assert!(source.contains("preprint (not peer reviewed)"));
    assert!(source.contains("https://doi.org/10.64898/2026.09.06.747571"));

    // incandescent light, measured to 950 nm
    let a = illuminant_a(380.0, 1.0, 950.0);
    let d = weighted_dose(&a, &c).unwrap();
    assert_eq!(d.range_nm, (380.0, 950.0));
    assert_eq!(d.not_covered(), None);
    assert_relative_eq!(d.ratio_to_a, 1.0, epsilon = 1e-12);
    let nir_a = extra(&a, "nir", "nir_mw_per_lm");
    let red_a = extra(&a, "nir", "red_nir_mw_per_lm");
    let soret_a = extra(&a, "nir", "soret_mw_per_lm");
    // by hand: the band's watts over 683 · ∫A·V
    let lumens = 683.0 * a.integral_weighted(eulumdat_spectrum::lut::photopic);
    let by_hand = 1000.0 * a.resampled(750.0, 1.0, 950.0).integral() / lumens;
    assert_relative_eq!(nir_a, by_hand, epsilon = 1e-9);
    // incandescent: several mW/m² per lx in the near infrared, little blue
    assert!((7.0..10.0).contains(&nir_a), "{nir_a}");
    assert!(red_a > nir_a && soret_a < 0.2, "{red_a} {soret_a}");

    // a warm white LED with an 850 nm emitter: visible part unchanged, the
    // near infrared is the emitter's watts per lumen
    let white = eulumdat_spectrum::synth::synthesize(2700.0);
    let w: Vec<f64> = (380..=950).map(f64::from).collect();
    let emitter = |nm: f64| (-((nm - 850.0) / 18.0).powi(2)).exp();
    let peak = white.values().iter().copied().fold(0.0, f64::max);
    let with: Vec<f64> = w
        .iter()
        .map(|&nm| {
            let visible = if nm <= 740.0 { white.value_at(nm) } else { 0.0 };
            visible + 3.0 * peak * emitter(nm)
        })
        .collect();
    let lamp = Spd::new(&w, &with);
    let lm = 683.0 * lamp.integral_weighted(eulumdat_spectrum::lut::photopic);
    let emitted = 1000.0
        * Spd::new(
            &w,
            &w.iter()
                .map(|&nm| 3.0 * peak * emitter(nm))
                .collect::<Vec<_>>(),
        )
        .resampled(750.0, 1.0, 950.0)
        .integral()
        / lm;
    let nir = extra(&lamp, "nir", "nir_mw_per_lm");
    assert!(nir >= emitted && nir < emitted * 1.1, "{nir} {emitted}");
    let ratio = weighted_dose(&lamp, &c).unwrap().ratio_to_a;
    assert_relative_eq!(ratio, nir / nir_a, epsilon = 2e-3);

    // the same LED as its datasheet lists it, to 780 nm: unknown
    let listed = white.resampled(380.0, 5.0, 780.0);
    let d = weighted_dose(&listed, &c).unwrap();
    assert_eq!(d.not_covered(), Some(780.0));
    let ids: Vec<_> = extra_metrics(&listed, &c).iter().map(|m| m.id).collect();
    assert_eq!(ids, ["soret_mw_per_lm"]);
    // other curves need nothing
    assert_eq!(
        weighted_dose(&listed, &preset("ppix"))
            .unwrap()
            .not_covered(),
        None
    );
    println!("A: nir {nir_a:.3} red+nir {red_a:.3} soret {soret_a:.4} mW/lm; lamp nir {nir:.3} = {ratio:.3} x A");
}
