//! The observer comparison (2° V(λ) against 10° V10(λ)) on the CIE
//! illuminants, against the values of Fryc et al. (2026), Scientific
//! Reports, doi:10.1038/s41598-026-79196-5: δΦv of illuminant A, FL7, FL11
//! and FL12, and the R constants of FL1–FL12 used for the net scenario.
#![cfg(feature = "spectrum")]

use eulumdat_spectrum::observer::{self, FL_REFERENCES};
use eulumdat_spectrum::Spd;

fn cie_spectra() -> Vec<(String, Spd)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/colour_quality/reference.json");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let wl: Vec<f64> = (0..81).map(|i| 380.0 + 5.0 * i as f64).collect();
    json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let v: Vec<f64> = c["spd"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            (c["name"].as_str().unwrap().to_string(), Spd::new(&wl, &v))
        })
        .collect()
}

#[test]
fn delta_phi_of_the_cie_illuminants() {
    let spectra = cie_spectra();
    let get = |n: &str| {
        spectra
            .iter()
            .find(|(name, _)| name == n)
            .unwrap()
            .1
            .clone()
    };
    for (name, expect) in [
        ("CIE A", 5.27),
        ("CIE FL11", 5.39),
        ("CIE FL12", 4.35),
        ("CIE FL7", 8.40),
    ] {
        let d = observer::delta_phi(&get(name)).unwrap();
        eprintln!("{name}: δΦv = {d:.3} %");
        assert!((d - expect).abs() <= 0.05, "{name}: {d}");
    }
    // the formula illuminant A of the crate gives the same
    let a = eulumdat_spectrum::synth::illuminant_a(380.0, 5.0, 780.0);
    assert!(
        (observer::delta_phi(&a).unwrap() - observer::delta_phi(&get("CIE A")).unwrap()).abs()
            < 0.01
    );
}

#[test]
fn fluorescent_ratios_match_the_cie_spectra() {
    let spectra = cie_spectra();
    for r in FL_REFERENCES {
        let spd = &spectra
            .iter()
            .find(|(n, _)| *n == format!("CIE {}", r.id))
            .unwrap()
            .1;
        let ratio = observer::ratio(spd).unwrap();
        assert!(
            (ratio - r.ratio).abs() < 2e-4,
            "{}: {ratio} vs {}",
            r.id,
            r.ratio
        );
    }
    // FL1–FL12 span 3.5–8.4 %
    let ds: Vec<f64> = FL_REFERENCES
        .iter()
        .map(|r| observer::delta_phi_from_ratio(r.ratio))
        .collect();
    let (lo, hi) = (
        ds.iter().cloned().fold(f64::MAX, f64::min),
        ds.iter().cloned().fold(0.0, f64::max),
    );
    assert!(
        (lo - 3.5).abs() < 0.1 && (hi - 8.4).abs() < 0.05,
        "{lo} … {hi}"
    );
}

/// Whole-luminaire layouts: a lower target (the gross scenario keeps the
/// numerical target under V10, i.e. target × (1 − δΦv/100) under V(λ))
/// never needs more luminaires than the design, and the result reaches it.
#[test]
fn smallest_layout_for_the_observer_scenarios() {
    use eulumdat::zonal::*;
    use eulumdat::{CuTable, Eulumdat};
    let ldt = Eulumdat::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../eulumdat-wasm/templates/fluorescent_luminaire.ldt"),
    )
    .unwrap();
    // the paper's classroom: 5.5 × 8 m, 500 lx
    let room = Room::new(8.0, 5.5, 3.0, 0.8, 0.0);
    let refl = Reflectances::new(0.7, 0.5, 0.2);
    let llf = LightLossFactor::new(0.9, 0.9, 1.0, 1.0);
    let cu = CuTable::calculate(&ldt);
    let design = compute_zonal(
        &ldt,
        &room,
        &refl,
        &llf,
        500.0,
        &cu,
        SolveMode::TargetToCount,
        None,
        None,
    );
    let base = smallest_layout(&ldt, &room, &design, 500.0, None, 20).unwrap();
    assert!(base.layout.count <= design.layout.count);
    for delta in [7.06, 9.44] {
        let target = 500.0 * eulumdat_spectrum::observer::dimming_fraction(delta);
        let s = smallest_layout(&ldt, &room, &design, target, Some(0.4), 20).unwrap();
        eprintln!(
            "δΦv {delta} %: {} luminaires (design {}), {:.0} lx under V(λ), U0 {:.2}",
            s.layout.count,
            design.layout.count,
            s.achieved_illuminance,
            s.uniformity.unwrap()
        );
        assert!(s.layout.count <= design.layout.count);
        assert!(s.achieved_illuminance >= target - 1e-9);
        assert!(s.uniformity.unwrap() >= 0.4);
    }
}
