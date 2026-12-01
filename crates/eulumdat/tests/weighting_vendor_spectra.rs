//! Weighted dose of real LED spectra with the built-in protoporphyrin IX
//! curve, loaded the way the editor loads a dropped `.spd`
//! (`atla::spd_loader::parse`), alone and in a comparison with the
//! built-in incandescent references.
//!
//! The spectra are manufacturers' data and are not in the repository. They
//! are looked for in `WEIGHTING_SPECTRA_DIR` (when set), then in
//! `tmp/osram Oslon SSL 80/`, `tmp/cree amber/` and `tmp/weighting-spectra/`
//! at the workspace root (read only, never moved). A missing file is skipped
//! with a note. Run with `cargo test -p eulumdat --features spectrum --test
//! weighting_vendor_spectra -- --nocapture`.
#![cfg(feature = "spectrum")]

use eulumdat::atla::spd_loader;
use eulumdat_spectrum::weighting::{builtin_curve, weighted_dose, WeightedDose, WeightingCurve};
use eulumdat_spectrum::weighting_compare::{
    at_equal_illuminance, relative_to, source_row, Reference,
};
use eulumdat_spectrum::Spd;
use std::path::PathBuf;

const GY: &str = "rayfile_GY_CS8PM1.23_500k_20170403_IES_TM25.spd";
const CREE_AMBER: &str = "XE-G_Amber_CLD-DS275_spectrum.spd";
const CREE_PC_AMBER: &str = "XE-G_PC_Amber_CLD-DS275_spectrum.spd";

fn dirs() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tmp");
    let mut v: Vec<PathBuf> = std::env::var_os("WEIGHTING_SPECTRA_DIR")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    v.extend(
        ["osram Oslon SSL 80", "cree amber", "weighting-spectra"]
            .iter()
            .map(|d| root.join(d)),
    );
    v
}

fn load(name: &str) -> Option<Spd> {
    let Some(text) = dirs()
        .iter()
        .find_map(|d| std::fs::read_to_string(d.join(name)).ok())
    else {
        eprintln!("skipped: {name} not found in {:?}", dirs());
        return None;
    };
    let s = spd_loader::parse(&text).expect("readable .spd").spd;
    Some(Spd::new(&s.wavelengths, &s.values))
}

/// The first `.spd` in the folders whose name contains `part`.
fn find(part: &str) -> Option<String> {
    let found = dirs().iter().find_map(|d| {
        std::fs::read_dir(d).ok()?.flatten().find_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            (n.contains(part) && n.to_lowercase().ends_with(".spd")).then_some(n)
        })
    });
    if found.is_none() {
        eprintln!("skipped: no .spd with {part} in {:?}", dirs());
    }
    found
}

fn ppix() -> WeightingCurve {
    builtin_curve("ppix").unwrap()
}

fn dose(name: &str) -> Option<WeightedDose> {
    let s = load(name)?;
    let d = weighted_dose(&s, &ppix()).unwrap();
    eprintln!(
        "{name}: {:.3} × A, listed {:?} nm, compared {:?} nm, shares {:.3?}",
        d.ratio_to_a, d.spectrum_nm, d.range_nm, d.shares
    );
    Some(d)
}

/// The same spectrum with explicit zeros from 380 nm and up to 780 nm, in
/// its own step.
fn padded(s: &Spd) -> Spd {
    let (w, v) = (s.wavelengths(), s.values());
    let step = w[1] - w[0];
    let (mut ww, mut vv) = (Vec::new(), Vec::new());
    let mut x = w[0] - step;
    while x >= 380.0 - 1e-9 {
        ww.insert(0, x);
        vv.insert(0, 0.0);
        x -= step;
    }
    ww.extend_from_slice(w);
    vv.extend_from_slice(v);
    let mut x = w[w.len() - 1] + step;
    while x <= 780.0 + 1e-9 {
        ww.push(x);
        vv.push(0.0);
        x += step;
    }
    Spd::new(&ww, &vv)
}

#[test]
fn osram_gy_cs8pm1_23() {
    let Some(d) = dose("rayfile_GY_CS8PM1.23_500k_20170403_IES_TM25.spd") else {
        return;
    };
    assert_eq!(d.spectrum_nm, (510.0, 780.0));
    assert_eq!(d.range_nm, (380.0, 780.0));
    assert!((d.ratio_to_a - 0.26).abs() <= 0.02, "{}", d.ratio_to_a);
    assert_eq!(d.no_data_below(), Some(510.0));
    assert_eq!(d.no_data_above(), None);
    assert_eq!((d.truncated_below(), d.truncated_above()), (None, None));
}

#[test]
fn cree_xe_g_amber() {
    let Some(d) = dose("XE-G_Amber_CLD-DS275_spectrum.spd") else {
        return;
    };
    assert_eq!(d.spectrum_nm, (552.0, 629.0));
    assert!((d.ratio_to_a - 0.24).abs() <= 0.02, "{}", d.ratio_to_a);
    assert_eq!(
        (d.no_data_below(), d.no_data_above()),
        (Some(552.0), Some(629.0))
    );
    assert_eq!((d.truncated_below(), d.truncated_above()), (None, None));
    // the datasheet copy listed over 380–780 nm with zeros gives the same
    if let Some(full) = dose("Cree_XE-G_Amber.spd") {
        assert_eq!(full.spectrum_nm, (380.0, 780.0));
        assert!(
            (full.ratio_to_a - d.ratio_to_a).abs() < 1e-4,
            "{} vs {}",
            full.ratio_to_a,
            d.ratio_to_a
        );
    }
}

#[test]
fn cree_xe_g_pc_amber() {
    let Some(d) = dose("XE-G_PC_Amber_CLD-DS275_spectrum.spd") else {
        return;
    };
    assert_eq!(d.spectrum_nm, (381.0, 780.0));
    assert!((d.ratio_to_a - 0.36).abs() <= 0.02, "{}", d.ratio_to_a);
    // its last value is 0.7 % of the peak: no truncation warning
    assert_eq!((d.truncated_below(), d.truncated_above()), (None, None));
}

#[test]
fn osram_la_h9gp() {
    // any .spd with H9GP in its name (570–667 nm)
    let Some(d) = find("H9GP").and_then(|n| dose(&n)) else {
        return;
    };
    assert!((d.ratio_to_a - 0.48).abs() <= 0.02, "{}", d.ratio_to_a);
    assert_eq!((d.truncated_below(), d.truncated_above()), (None, None));
}

/// Explicit zeros down to 380 nm and up to 780 nm change nothing.
#[test]
fn zero_padding_changes_nothing() {
    let mut names: Vec<String> = [
        "rayfile_GY_CS8PM1.23_500k_20170403_IES_TM25.spd",
        "XE-G_Amber_CLD-DS275_spectrum.spd",
        "XE-G_PC_Amber_CLD-DS275_spectrum.spd",
    ]
    .map(String::from)
    .to_vec();
    names.extend(find("H9GP"));
    for name in &names {
        let Some(s) = load(name) else { continue };
        let (a, b) = (
            weighted_dose(&s, &ppix()).unwrap(),
            weighted_dose(&padded(&s), &ppix()).unwrap(),
        );
        eprintln!(
            "{name}: {:.6} unpadded, {:.6} padded",
            a.ratio_to_a, b.ratio_to_a
        );
        // the only difference: the step from the added zero to the first
        // listed value, a fraction of a percent of the peak
        assert!(
            (a.ratio_to_a - b.ratio_to_a).abs() < 1e-3,
            "{name}: {} vs {}",
            a.ratio_to_a,
            b.ratio_to_a
        );
        for k in 0..3 {
            assert!((a.shares[k] - b.shares[k]).abs() < 1e-3, "{name}");
        }
    }
}

/// A source of the comparison: name, spectrum, expected ratio to A and
/// its tolerance (when there is one).
type Source = (String, Spd, Option<(f64, f64)>);

/// The comparison of the review: illuminant A, the blackbody at 2700 K
/// behind an ideal 500 nm long-pass as the baseline, and the three LEDs.
#[test]
fn comparison_with_a_filtered_blackbody_as_baseline() {
    let c = ppix();
    let baseline = Reference::BlackbodyLongPass {
        kelvin: 2700.0,
        cut_nm: 500.0,
    }
    .spectrum();
    let mut sources: Vec<Source> = vec![
        (
            "CIE illuminant A".into(),
            Reference::IlluminantA.spectrum(),
            Some((1.0, 1e-9)),
        ),
        (
            "blackbody 2700 K + long-pass 500 nm".into(),
            baseline.clone(),
            None,
        ),
    ];
    for (name, expect) in [(GY, 0.26), (CREE_AMBER, 0.24), (CREE_PC_AMBER, 0.36)] {
        if let Some(s) = load(name) {
            sources.push((name.into(), s, Some((expect, 0.02))));
        }
    }
    let base = source_row(&baseline, &c).unwrap().ratio_to_a();
    eprintln!("baseline (blackbody 2700 K, ideal long-pass 500 nm): {base:.4} × A");
    let (lo, hi) = eulumdat_spectrum::weighting::compared_range(&c);
    let mut v_integrals = Vec::new();
    for (name, spd, expect) in &sources {
        let row = source_row(spd, &c).unwrap();
        let rel = relative_to(row.ratio_to_a(), base).unwrap();
        eprintln!(
            "{name}: {:.4} × A, {:.4} × baseline, LER {:.0} lm/W, peak {} nm",
            row.ratio_to_a(),
            rel,
            row.ler_lm_per_w,
            row.peak_nm
        );
        if let Some((value, tolerance)) = expect {
            assert!(
                (row.ratio_to_a() - value).abs() <= *tolerance,
                "{name}: {}",
                row.ratio_to_a()
            );
        }
        assert!((rel - row.ratio_to_a() / base).abs() < 1e-12);
        let scaled = at_equal_illuminance(spd, &c).unwrap();
        v_integrals.push(
            scaled
                .resampled(lo, 1.0, hi)
                .integral_weighted(eulumdat_spectrum::lut::photopic),
        );
    }
    // the baseline row is 1 against itself
    assert_eq!(relative_to(base, base), Some(1.0));
    // the second chart: every source at the same illuminance
    for v in &v_integrals {
        assert!((v / v_integrals[0] - 1.0).abs() < 1e-3, "{v_integrals:?}");
    }
}

/// The preset registry (reference, basis, new presets) leaves the ppix
/// and melanopic results as they were (values recorded before it was built,
/// 2026-11-25): ratio to A for both, and the melanopic DER, now shown as the
/// melanopic preset's headline. The values come from the code before the
/// registry, run side by side with today's on the same files (difference 0);
/// the Cree XE-G Amber values are for the file in `tmp/cree amber/`.
#[test]
fn ppix_and_melanopic_unchanged_by_the_registry() {
    let mel = builtin_curve("melanopic").unwrap();
    for (name, ppix_a, mel_a, mel_der) in [
        (GY, 0.255601285272, 0.047690482920, 0.023609566077),
        (CREE_AMBER, 0.237245353038, 0.039910622610, 0.019787113877),
        (
            CREE_PC_AMBER,
            0.364332417765,
            0.229395169214,
            0.113730832524,
        ),
    ] {
        let Some(s) = load(name) else { continue };
        let p = weighted_dose(&s, &ppix()).unwrap();
        let m = weighted_dose(&s, &mel).unwrap();
        assert!(
            (p.ratio_to_a - ppix_a).abs() < 1e-6,
            "{name}: ppix {}",
            p.ratio_to_a
        );
        assert_eq!(p.ratio_to_reference, Some(p.ratio_to_a));
        assert!(
            (m.ratio_to_a - mel_a).abs() < 1e-6,
            "{name}: melanopic × A {}",
            m.ratio_to_a
        );
        let der = m.ratio_to_reference.unwrap();
        assert!((der - mel_der).abs() < 1e-6, "{name}: melanopic DER {der}");
        assert_eq!(der, eulumdat_spectrum::melanopic_der(&s));
    }
}
