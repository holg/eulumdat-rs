//! `demo/` holds copies of our synthetic demo sensors, of the two demo
//! emergency optics and of two of the editor's templates (a luminaire with
//! a spectrum, one with BIM data): a published crate can only embed its own
//! files. In the repository they
//! must equal the originals (the `eulumdat` crate's sensor fixtures, the
//! web editor's templates); in the packaged crate there is nothing to
//! compare with.

use std::path::Path;

#[test]
fn demo_copies_match_the_originals() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = here.join("../eulumdat/tests/fixtures/sensors");
    if !fixtures.is_dir() {
        return;
    }
    let names = [
        "demo_ceiling_360.ldt",
        "demo_corridor.ldt",
        "demo_ceiling_sensxml.xml",
        "demo_wall_180_sensxml.xml",
        "demo_highbay_sensxml.xml",
        "demo_corridor_sensxml.xml",
    ];
    for name in names {
        let original = std::fs::read(fixtures.join(name)).unwrap();
        let copy = std::fs::read(here.join("demo").join(name)).unwrap();
        assert!(
            original == copy,
            "demo/{name} differs from fixtures/sensors/{name}"
        );
    }
    // the TM-25 viewer's sample: the browser checks' synthetic ray file
    let rays = here.join("../eulumdat-wasm/checks/fixtures/two_colours.TM25RAY");
    if rays.is_file() {
        assert!(
            std::fs::read(&rays).unwrap()
                == std::fs::read(here.join("demo/two_colours.TM25RAY")).unwrap(),
            "demo/two_colours.TM25RAY differs from the checks' fixture"
        );
    }
    // the hub's samples that are documents: the editor's templates
    let templates = here.join("../eulumdat-wasm/templates");
    let documents = [
        "demo_led_3000k.xml",
        "demo_led_2700k_nir.xml",
        "tm-32-24_office_downlight_bim.xml",
        "tm-33-23_horticultural_led.xml",
        "S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_CIE.IES",
        "S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_IESNA.ies",
    ];
    if templates.is_dir() {
        for name in documents {
            let original = std::fs::read(templates.join(name)).unwrap();
            let copy = std::fs::read(here.join("demo").join(name)).unwrap();
            assert!(original == copy, "demo/{name} differs from the template");
        }
    }
    // the Spectrum Lab's spectrum without the vendor ones: the colour
    // quality demo's
    let spectrum = "demo_led_3000k.spd";
    let original = here
        .join("../eulumdat/tests/fixtures/colour_quality")
        .join(spectrum);
    if original.is_file() {
        let copy = std::fs::read(here.join("demo").join(spectrum)).unwrap();
        assert!(
            std::fs::read(original).unwrap() == copy,
            "demo/{spectrum} differs"
        );
    }
    // the emergency planning's two demo optics
    let optics = ["demo_em_route.ldt", "demo_em_open.ldt"];
    let emergency = here.join("../eulumdat/tests/fixtures/emergency");
    if emergency.is_dir() {
        for name in optics {
            let original = std::fs::read(emergency.join(name)).unwrap();
            let copy = std::fs::read(here.join("demo").join(name)).unwrap();
            assert!(
                original == copy,
                "demo/{name} differs from fixtures/emergency/{name}"
            );
        }
    }
    // and nothing else lies there unchecked
    let listed = std::fs::read_dir(here.join("demo")).unwrap().count();
    // the demo pendant (a GLDF container with its 3D body) is made here, by
    // its own script: no original elsewhere
    let made = ["demo_pendant.gldf", "demo_pendant.l3d", "make_demo_gldf.py"];
    for name in made {
        assert!(here.join("demo").join(name).is_file(), "demo/{name}");
    }
    // (+ the demo LED's spectrum, + the TM-25 viewer's sample)
    assert_eq!(
        listed,
        names.len() + documents.len() + optics.len() + made.len() + 2
    );
}
