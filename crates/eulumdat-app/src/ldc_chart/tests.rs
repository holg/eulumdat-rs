//! A light distribution from digitized curves, and a datasheet's values
//! chosen (moved here with the web dialog's logic).

use super::*;
use eulumdat_digitize::chart::Rect;
use eulumdat_digitize::datasheet::Value;
use eulumdat_digitize::ldc::table;

/// A Lambertian curve in, a valid rotational LDT with LOR 100 % out.
#[test]
fn lambertian_becomes_a_valid_ldt() {
    let gammas: Vec<f64> = (0..=180).map(|g| g as f64).collect();
    let v: Vec<Option<f64>> = gammas
        .iter()
        .map(|g| {
            Some(if *g <= 90.0 {
                g.to_radians().cos()
            } else {
                0.0
            })
        })
        .collect();
    let h = HalfPlanes {
        gammas,
        right: v.clone(),
        left: v,
    };
    let t = table(&h, None, Unit::Relative, 0.0);
    let l = ldt_from_table(
        &t,
        &LdtMeta {
            name: "Test LED",
            manufacturer: "Test",
            source: "x.pdf, page 1",
            lamp_lm: 130.0,
            watts: 2.4,
            today: "2026-11-26",
            ..Default::default()
        },
    );
    assert!(
        (l.light_output_ratio - 100.0).abs() < 1.0,
        "{}",
        l.light_output_ratio
    );
    assert!((l.downward_flux_fraction - 100.0).abs() < 1.0);
    let text = l.to_ldt();
    let back = Eulumdat::parse(&text).unwrap();
    assert_eq!(back.symmetry, Symmetry::VerticalAxis);
    assert!((back.intensities[0][0] - 318.3).abs() < 2.0);
    assert!(back.date_user.contains("digitized from x.pdf"));
    let errors: Vec<_> = eulumdat::validate(&back)
        .into_iter()
        .filter(|w| w.code.starts_with('E'))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

fn hint(polar: bool, has_scale: bool, texts: &[&str]) -> UnitHint {
    UnitHint {
        polar,
        has_scale,
        texts: texts.iter().map(|t| t.to_string()).collect(),
    }
}

/// "automatic" reads the unit from the words next to the chart.
#[test]
fn automatic_unit() {
    // no scale (picture, no y numbers): relative
    assert_eq!(
        auto_unit(&hint(true, false, &["cd/klm"]), 0.0),
        Unit::Relative
    );
    // polar diagrams of luminaires: cd/klm unless told otherwise
    assert_eq!(
        auto_unit(&hint(true, true, &["30°", "60°"]), 0.0),
        Unit::CdPerKlm
    );
    assert_eq!(
        auto_unit(&hint(true, true, &["cd/1000lm"]), 0.0),
        Unit::CdPerKlm
    );
    assert_eq!(
        auto_unit(&hint(false, true, &["cd / 1000 lm"]), 0.0),
        Unit::CdPerKlm
    );
    // LED datasheets: relative intensity in %
    assert_eq!(
        auto_unit(
            &hint(false, true, &["Relative Luminous Intensity (%)"]),
            130.0
        ),
        Unit::Relative
    );
    assert_eq!(
        auto_unit(&hint(false, true, &["-90°", "0°"]), 0.0),
        Unit::Relative
    );
    // candela only with a flux to divide by
    assert_eq!(
        auto_unit(&hint(false, true, &["Intensity (cd)"]), 130.0),
        Unit::Candela
    );
    assert_eq!(
        auto_unit(&hint(false, true, &["Intensity (cd)"]), 0.0),
        Unit::Relative
    );
}

/// Two curves give 24 C-planes without symmetry; candela without a
/// flux falls back to relative.
#[test]
fn two_curves_and_the_candela_guard() {
    let gammas: Vec<f64> = (0..=180).map(|g| g as f64).collect();
    let wide: Vec<Option<f64>> = gammas
        .iter()
        .map(|g| {
            Some(if *g <= 90.0 {
                300.0 * g.to_radians().cos().sqrt()
            } else {
                0.0
            })
        })
        .collect();
    let narrow: Vec<Option<f64>> = gammas
        .iter()
        .map(|g| {
            Some(if *g <= 90.0 {
                300.0 * g.to_radians().cos().powi(4)
            } else {
                0.0
            })
        })
        .collect();
    let c = LdcCurves {
        first: HalfPlanes {
            gammas: gammas.clone(),
            right: wide.clone(),
            left: wide,
        },
        second: Some(HalfPlanes {
            gammas,
            right: narrow.clone(),
            left: narrow,
        }),
    };
    let m = LdtMeta {
        name: "Two",
        manufacturer: "",
        source: "",
        lamp_lm: 1000.0,
        watts: 0.0,
        today: "2026-11-26",
        ..Default::default()
    };
    let b = build(&c, Unit::CdPerKlm, &m);
    assert_eq!(b.ldt.symmetry, Symmetry::None);
    assert_eq!(b.ldt.c_angles.len(), 24);
    assert_eq!(b.ldt.intensities.len(), 24);
    assert!((b.peak - 300.0).abs() < 1e-6);
    // C0 wide, C90 narrow at 60°
    let back = Eulumdat::parse(&b.text).unwrap();
    assert!(back.sample(0.0, 60.0) > 2.0 * back.sample(90.0, 60.0));
    let m0 = LdtMeta { lamp_lm: 0.0, ..m };
    assert_eq!(build(&c, Unit::Candela, &m0).unit, Unit::Relative);
}

fn fact(field: Field, value: Value) -> Fact {
    Fact {
        field,
        value,
        source: String::new(),
        context: String::new(),
        page: 0,
        rect: Rect::new((0.0, 0.0), (1.0, 1.0)),
        labelled: true,
    }
}

/// The first candidate of each field is chosen; a diameter makes the
/// luminaire round (width 0).
#[test]
fn choice_and_extras() {
    let facts = vec![
        fact(Field::Cct, Value::Number(3000.0)),
        fact(Field::Cct, Value::Number(4000.0)),
        fact(Field::Cri, Value::Number(90.0)),
        fact(Field::Diameter, Value::Number(120.0)),
        fact(Field::Height, Value::Number(80.0)),
    ];
    let c = default_choice(&facts);
    assert_eq!(c.get(&Field::Cct), Some(&0));
    let e = extras(&facts, &c);
    assert_eq!(e.cct, Some(3000.0));
    assert_eq!(e.cri, Some(90.0));
    assert_eq!(e.dims_mm, Some([120.0, 0.0, 80.0]));
    let mut c2 = c.clone();
    c2.insert(Field::Cct, 1);
    assert_eq!(extras(&facts, &c2).cct, Some(4000.0));
    assert_eq!(
        groups(&facts),
        vec![
            (Field::Cct, vec![0, 1]),
            (Field::Cri, vec![2]),
            (Field::Diameter, vec![3]),
            (Field::Height, vec![4]),
        ]
    );
}
