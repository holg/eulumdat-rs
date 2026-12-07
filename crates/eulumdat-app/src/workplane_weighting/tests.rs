//! A weighting at the workplane: the near-infrared preset with the demo
//! lamp measured to 950 nm, "unknown" for a spectrum ending at 780 nm, the
//! melanopic curve as equivalent daylight illuminance, a curve of the
//! user's own.

use super::*;
use crate::screens::luminaire::sample;
use eulumdat::zonal::floor::RoomParams;
use eulumdat_i18n::Locale;

fn at(id: &str, curve: WeightingCurve) -> AtWorkplane {
    let l = sample(id).unwrap_or_else(|| panic!("{id}"));
    let params = RoomParams::from_query("l=8&w=6&h=2.8&target=500");
    let cu = eulumdat::CuTable::calculate(&l.ldt);
    let result = params.compute(&l.ldt, &cu, false);
    AtWorkplane::of_design(&l.doc, &l.ldt, &params.room(), &result, &Arc::new(curve))
        .expect("a result")
}

fn words() -> Locale {
    Locale::english()
}

#[test]
fn near_infrared_with_the_demo_lamp() {
    let en = words();
    let (w, z) = (&en.ui.weighting, &en.zonal_designer.weighting);
    let e = at("demo-led-2700k-nir", builtin_curve("nir").unwrap());
    assert!(e.unknown(w).is_none());
    assert_eq!(e.origin, SpectrumOrigin::Measured);
    assert!(e.direct_lx > 50.0 && e.direct_lx <= e.total_lx);
    let rows = e.rows(w, z);
    // the preset's own bands: 750–950, 670–900, 420–450 nm
    assert_eq!(
        rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(),
        ["nir_mw_per_lm", "red_nir_mw_per_lm", "soret_mw_per_lm"]
    );
    assert!(
        rows[0].per_lx.starts_with("3.59 mW/m²"),
        "{}",
        rows[0].per_lx
    );
    // irradiance = per lux × lux
    assert!((rows[0].value - 3.59e-3 * e.total_lx).abs() < 0.01 * rows[0].value);
    assert!(rows[0].total.ends_with("W/m²") && rows[0].direct.ends_with("W/m²"));
    assert!(e.per_lux_line(w).contains("0.50"), "{}", e.per_lux_line(w));
    // the report says what it is, and that the bands are a preprint's
    let section = e.typst(w, z);
    for needle in [
        "(estimate)",
        "preprint",
        "10.64898/2026.09.06.747571",
        "Not a measurement",
    ] {
        assert!(section.contains(needle), "{needle}");
    }
}

#[test]
fn a_spectrum_that_ends_before_the_curve_is_unknown() {
    let en = words();
    let (w, z) = (&en.ui.weighting, &en.zonal_designer.weighting);
    let e = at("demo-led-3000k", builtin_curve("nir").unwrap());
    let unknown = e.unknown(w).expect("unknown");
    assert!(
        unknown.contains("780") && unknown.contains("900"),
        "{unknown}"
    );
    assert!(e.rows(w, z).is_empty());
    assert!(!e.typst(w, z).contains("#table"));
}

#[test]
fn melanopic_as_equivalent_daylight_illuminance() {
    let en = words();
    let (w, z) = (&en.ui.weighting, &en.zonal_designer.weighting);
    let e = at("demo-led-3000k", builtin_curve("melanopic").unwrap());
    let rows = e.rows(w, z);
    assert_eq!(
        rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(),
        ["weighted", "edi"]
    );
    // melanopic EDI = DER × lux
    let der = e.dose.ratio_to_reference.unwrap();
    assert!(der > 0.3 && der < 0.7, "{der}");
    assert!((rows[1].value - der * e.total_lx).abs() < 1e-9);
    assert!(rows[1].total.ends_with(" lx") && rows[1].label.contains("melanopic DER"));
    // melanopic irradiance: 1.3262 mW/m² per lx for D65 × the DER
    let per_lx = rows[0].value / e.total_lx * 1000.0;
    assert!((per_lx / (1.3262 * der) - 1.0).abs() < 0.01, "{per_lx}");
}

#[test]
fn a_curve_of_the_users_own_and_a_luminaire_without_a_spectrum() {
    let en = words();
    let (w, z) = (&en.ui.weighting, &en.zonal_designer.weighting);
    let text = "380 0\n450 1\n500 0.5\n600 0.2\n700 0\n";
    let own = WeightingCurve::from_text("mine", text).expect("a curve");
    let e = at("demo-led-3000k", own.clone());
    let rows = e.rows(w, z);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "weighted");
    assert!(rows[0].value > 0.0);
    assert_eq!(e.name(w), "mine");
    // an LDT says nothing about its spectrum: a synthesized or sample one,
    // and the result says so
    let e = at("road-luminaire", own);
    assert_ne!(e.origin, SpectrumOrigin::Measured);
    assert!(e.typst(w, z).contains("spectrum"));
}

#[test]
fn curves_by_their_link_token() {
    let env = Env::new("en");
    assert_eq!(
        Weigh::of_token(&env, "nir").unwrap().curve.id(),
        Some("nir")
    );
    assert!(Weigh::of_token(&env, "no-such-curve").is_none());
    assert!(Weigh::of_token(&env, "draft").is_none());
    assert!(Weigh::of_token(&env, "saved:mine").is_none());
}
