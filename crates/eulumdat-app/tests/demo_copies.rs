//! `demo/` holds copies of our synthetic demo sensors (a published crate can
//! only embed its own files). In the repository they must equal the
//! originals in the `eulumdat` crate; in the packaged crate there is
//! nothing to compare with.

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
    // and nothing else lies there unchecked
    let listed = std::fs::read_dir(here.join("demo")).unwrap().count();
    assert_eq!(listed, names.len());
}
