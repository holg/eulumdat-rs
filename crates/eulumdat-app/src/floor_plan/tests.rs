//! Plans read and placed: their layers, the underlay drawn in metres, a
//! picture's data, a building model's storey as a floor.

use super::*;

const PLANS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../eulumdat-digitize/tests/fixtures/floorplan"
);

fn plan_file(name: &str) -> Vec<u8> {
    std::fs::read(format!("{PLANS}/{name}")).unwrap()
}

#[test]
fn layers_follow_the_floors_changes() {
    let src = read_plan("floor_mm.dxf", &plan_file("floor_mm.dxf"), None).unwrap();
    let d = &src.drawing;
    let mut r = first_placement(d, "dxf", "doc".into());
    assert_eq!(r.scale_from, "units:mm");
    let base = hidden_of(d, &r);
    r.shown_layers.push("A-FURN".into());
    let h = hidden_of(d, &r);
    let furn = d.layers.iter().position(|l| l.name == "A-FURN").unwrap();
    assert!(base[furn] && !h[furn]);
}

#[test]
fn every_kind_of_plan_reads() {
    for (name, kind) in [
        ("floor_mm.dxf", "dxf"),
        ("floor_1-100.pdf", "pdf"),
        ("floor.svg", "svg"),
        ("floor_100dpi.png", "picture"),
        ("floor_scan.pdf", "pdf"),
    ] {
        assert_eq!(kind_of(name), kind);
        let src = read_plan(name, &plan_file(name), None).unwrap_or_else(|e| panic!("{name}: {e}"));
        let r = first_placement(&src.drawing, kind, String::new());
        // the drawing lies at 0, 0; the building is 32 m long (a sheet
        // adds its frame and title block; pictures: a guessed scale)
        let b = bounds(Some(&src), Some(&r), &[]).unwrap();
        assert!(b.0.abs() < 0.5 && b.1.abs() < 0.5, "{name}: {b:?}");
        if !matches!(r.scale_from.as_str(), "unknown") {
            assert!((31.0..45.0).contains(&(b.2 - b.0)), "{name}: {b:?}");
        }
        // a picture (or a scanned page) carries itself for the underlay
        let picture = src.drawing.ink.is_some();
        assert_eq!(src.picture.is_some(), picture, "{name}");
        let svg = underlay_svg(&src, &r, None, 0.05);
        assert!(!svg.contains("non-scaling-stroke"), "{name}");
        assert_eq!(svg.contains("<image href=\"data:image/"), picture, "{name}");
    }
    assert!(read_plan("x.dwg", b"AC1027", None).is_err());
}

#[test]
fn a_storey_becomes_a_floor() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../eulumdat-ifc/tests/fixtures/interior_sample.ifc"
    ))
    .unwrap();
    let b = eulumdat_ifc::Building::parse(&text).unwrap();
    let storey = (0..b.storeys.len()).find(|&s| !b.storey_plans(Some(s)).is_empty());
    let (f, photometries) = storey_floor(&b, storey, "sample.ifc", "f1", "en1838");
    assert!(!f.rooms.is_empty());
    assert_eq!(photometries.len(), 1);
    let ph = photometries[0].0;
    assert_eq!(f.rooms[0].luminaire, Some(format!("ifc:{ph}")));
    // the exits: points of emphasis, facing into the room
    let e = f.emergency.as_ref().unwrap();
    assert_eq!(e.points.len(), 2);
    assert!(e.points.iter().all(|p| p.facing.is_some()));
    assert_eq!(f.plan.as_ref().unwrap().kind, "ifc");
}
