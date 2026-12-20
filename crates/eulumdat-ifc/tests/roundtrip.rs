//! Round trip of the Interior designer's sample room through IFC:
//! design → IFC (bimifc-writer) → import (bimifc-parser) → the same room,
//! and export → import once more → still the same.
//!
//! The sample is the landing page's L-shaped open office (20 × 15 m, 3 m,
//! demo LED at 500 lx, exits at (20, 3.75) and (5, 15)); its IFC is kept in
//! `tests/fixtures/interior_sample.ifc` (our own synthetic data):
//! `cargo run -p eulumdat-ifc --features export --example make_sample_ifc`.
//!
//! Needs the feature `export` (and so the local ../bimifc checkout):
//! `cargo test -p eulumdat-ifc --features export`.
#![cfg(feature = "export")]

use eulumdat_ifc::export::{room_to_ifc, ExportOptions, ExportPhotometry};
use eulumdat_ifc::{Building, PlanOpening, RoomPlan};

mod common;
use common::{interior_sample, SAMPLE};

/// Export, read back, the one room as a plan (+ the photometries found).
fn round_trip(
    plan: &RoomPlan,
    ph: &[ExportPhotometry],
) -> (RoomPlan, Vec<ExportPhotometry>, String) {
    let ifc = room_to_ifc(plan, ph, &ExportOptions::default());
    let b = Building::parse(&ifc).expect("our own IFC reads back");
    assert_eq!(b.rooms.len(), 1, "one room: {:?}", b.warnings);
    let back = b.plan(0);
    let ph = b.photometries.iter().map(ExportPhotometry::from).collect();
    (back, ph, ifc)
}

/// The nearest point of an outline to (x, y).
fn on_outline(poly: &[(f64, f64)], x: f64, y: f64) -> (f64, f64) {
    let n = poly.len();
    let mut best = (f64::INFINITY, (x, y));
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t =
            (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
        let q = (a.0 + t * dx, a.1 + t * dy);
        let d = (q.0 - x).hypot(q.1 - y);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

fn angle_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// The same room: outline corners, size, height, area; every luminaire
/// at the same place, height and direction with the same LDT; the same
/// exits (compared where they meet the wall).
fn assert_same(a: &RoomPlan, a_ph: &[ExportPhotometry], b: &RoomPlan, b_ph: &[ExportPhotometry]) {
    const MM: f64 = 1e-3;
    assert_eq!(a.name, b.name);
    assert!(
        (a.length - b.length).abs() < MM,
        "length {} vs {}",
        a.length,
        b.length
    );
    assert!(
        (a.width - b.width).abs() < MM,
        "width {} vs {}",
        a.width,
        b.width
    );
    assert!(
        (a.height - b.height).abs() < MM,
        "height {} vs {}",
        a.height,
        b.height
    );
    assert!(
        (a.area - b.area).abs() < 1e-3,
        "area {} vs {}",
        a.area,
        b.area
    );
    assert_eq!(
        a.outline.len(),
        b.outline.len(),
        "{:?} vs {:?}",
        a.outline,
        b.outline
    );
    for p in &a.outline {
        assert!(
            b.outline.iter().any(|q| (p.0 - q.0).hypot(p.1 - q.1) < MM),
            "corner {p:?} missing in {:?}",
            b.outline
        );
    }
    assert_eq!(a.luminaires.len(), b.luminaires.len());
    for l in &a.luminaires {
        let m = b
            .luminaires
            .iter()
            .min_by(|p, q| {
                (p.x - l.x)
                    .hypot(p.y - l.y)
                    .total_cmp(&(q.x - l.x).hypot(q.y - l.y))
            })
            .unwrap();
        assert!((m.x - l.x).hypot(m.y - l.y) < MM, "luminaire {l:?} → {m:?}");
        assert!((m.z - l.z).abs() < MM, "height {l:?} → {m:?}");
        assert!(
            angle_diff(m.rotation_deg, l.rotation_deg) < 0.01,
            "C0 {l:?} → {m:?}"
        );
        assert_eq!(m.emergency, l.emergency, "{l:?} → {m:?}");
        let (pa, pb) = (
            l.photometry.unwrap(),
            m.photometry.expect("photometry kept"),
        );
        assert_eq!(a_ph[pa].ldt, b_ph[pb].ldt, "the LDT travels unchanged");
    }
    assert_eq!(a.doors.len(), b.doors.len());
    for d in &a.doors {
        let wall = on_outline(&a.outline, d.x, d.y);
        let m = b
            .doors
            .iter()
            .map(|e| (e, on_outline(&b.outline, e.x, e.y)))
            .min_by(|p, q| {
                (p.1 .0 - wall.0)
                    .hypot(p.1 .1 - wall.1)
                    .total_cmp(&(q.1 .0 - wall.0).hypot(q.1 .1 - wall.1))
            })
            .unwrap();
        assert!(
            (m.1 .0 - wall.0).hypot(m.1 .1 - wall.1) < 0.01,
            "door {d:?} → {:?}",
            m.0
        );
        assert_eq!(m.0.fire_exit, d.fire_exit, "{d:?} → {:?}", m.0);
        assert_eq!(m.0.exit, d.exit, "{d:?} → {:?}", m.0);
        assert!(
            (m.0.width - d.width).abs() < 0.01,
            "width {d:?} → {:?}",
            m.0
        );
    }
}

#[test]
fn interior_sample_survives_export_and_import() {
    let (plan, ph) = interior_sample();
    assert!(plan.luminaires.len() > 10, "{}", plan.luminaires.len());
    let (back, back_ph, _) = round_trip(&plan, &ph);
    eprintln!(
        "{} · {:.1} × {:.1} × {:.1} m · {:.1} m² · {} luminaires · {} exits",
        back.name,
        back.length,
        back.width,
        back.height,
        back.area,
        back.luminaires.len(),
        back.doors.iter().filter(|d| d.exit).count()
    );
    assert_same(&plan, &ph, &back, &back_ph);
    // export the imported room again: nothing drifts
    let (again, again_ph, _) = round_trip(&back, &back_ph);
    assert_same(&back, &back_ph, &again, &again_ph);
}

#[test]
fn turned_luminaires_and_a_window_survive() {
    let (mut plan, ph) = interior_sample();
    for (i, l) in plan.luminaires.iter_mut().enumerate() {
        l.rotation_deg = [0.0, 30.0, 90.0, 225.0][i % 4];
        l.z = 2.7;
    }
    plan.doors[1].fire_exit = false; // an ordinary door to the outside
    plan.windows.push(PlanOpening {
        x: 0.0,
        y: 7.0,
        width: 2.4,
        height: 1.5,
        sill: 0.9,
        fire_exit: false,
        exit: false,
        name: "Window 1".into(),
    });
    let (back, back_ph, _) = round_trip(&plan, &ph);
    assert_same(&plan, &ph, &back, &back_ph);
    // the sample's 11 emergency luminaires turned too, still emergency
    assert_eq!(back.luminaires.iter().filter(|l| l.emergency).count(), 11);
    assert_eq!(back_ph.len(), 2);
    assert_eq!(back.windows.len(), 1);
    let w = &back.windows[0];
    assert!(
        (w.sill - 0.9).abs() < 0.01 && (w.height - 1.5).abs() < 0.01,
        "{w:?}"
    );
    assert!((w.width - 2.4).abs() < 0.01, "{w:?}");
}

/// The LDT is written once per luminaire type, not once per luminaire, and
/// every luminaire still reads its photometry.
#[test]
fn one_ldt_per_luminaire_type() {
    let (plan, ph) = interior_sample();
    let ifc = eulumdat_ifc::export::room_to_ifc(&plan, &ph, &Default::default());
    let used: std::collections::BTreeSet<usize> = plan
        .luminaires
        .iter()
        .filter_map(|l| l.photometry)
        .collect();
    assert!(plan.luminaires.len() > 2 * used.len());
    assert_eq!(ifc.matches("'LDT_0_Content'").count(), used.len());
    assert_eq!(ifc.matches("'Pset_GLDF_LDTRawContent'").count(), used.len());
    let b = Building::parse(&ifc).unwrap();
    let back = b.plan(0);
    assert_eq!(back.luminaires.len(), plan.luminaires.len());
    assert!(back.luminaires.iter().all(|l| l.photometry.is_some()));
    // a file that is not the writer's comes back as it is
    let other = "ISO-10303-21;\nDATA;\n#1=IFCWALL('x');\nENDSEC;\n";
    assert_eq!(eulumdat_ifc::export::share_photometry(other), other);
}

#[test]
fn committed_sample_is_current() {
    let (plan, ph) = interior_sample();
    let committed = std::fs::read_to_string(SAMPLE).unwrap_or_else(|_| {
        panic!("{SAMPLE} missing: cargo run -p eulumdat-ifc --features export --example make_sample_ifc")
    });
    let b = Building::parse(&committed).unwrap();
    let from_file = b.plan(0);
    let file_ph: Vec<ExportPhotometry> =
        b.photometries.iter().map(ExportPhotometry::from).collect();
    // GlobalIds of luminaires and the header time differ per export, so
    // the file is compared by what it holds, not byte for byte
    assert_same(&plan, &ph, &from_file, &file_ph);
}

/// A whole floor (two offices and a corridor, a route from office 1 into
/// the corridor: one door) exported as a storey and read back: the three
/// rooms in one frame with their areas, every luminaire with its
/// photometry, the emergency luminaire flagged.
#[test]
fn a_floor_as_a_storey() {
    use eulumdat::zonal::floor::{FloorDesign, FloorEmergency, FloorRoom};
    use eulumdat::zonal::floor3d::FloorModel;
    let mut f = FloorDesign::new("t", "1. OG");
    f.rooms.push(FloorRoom::new(
        "r1",
        "Büro 1",
        vec![(0.3, 0.3), (4.44, 0.3), (4.44, 5.4), (0.3, 5.4)],
        2.8,
    ));
    f.rooms.push(FloorRoom::new(
        "r2",
        "Büro 2",
        vec![(4.56, 0.3), (8.94, 0.3), (8.94, 5.4), (4.56, 5.4)],
        2.8,
    ));
    f.rooms.push(FloorRoom::new(
        "r3",
        "Flur",
        vec![(0.3, 5.6), (8.94, 5.6), (8.94, 7.4), (0.3, 7.4)],
        2.8,
    ));
    let mut e = FloorEmergency::new("en1838");
    e.routes.push(eulumdat::emergency::EscapeRoute {
        name: "1".into(),
        path: vec![(2.0, 3.0), (2.0, 6.5), (8.5, 6.5)],
        width: 1.2,
        place: Default::default(),
    });
    // an exit at the corridor's east end
    e.points.push(eulumdat::emergency::EmphasisPoint {
        kind: eulumdat::emergency::EmphasisKind::Exit,
        x: 8.84,
        y: 6.5,
        z: None,
        facing: Some(180.0),
    });
    f.emergency = Some(e);
    let normal = vec![
        (0, vec![(1.5, 1.5), (3.0, 4.0)], 2.7),
        (2, vec![(4.0, 6.5)], 2.7),
    ];
    let model = FloorModel::build(&f, 3.0, &normal, &[(6.0, 6.5, 0.0)], 2.6);
    let ldt = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../eulumdat-wasm/templates/fluorescent_luminaire.ldt"
    ))
    .unwrap();
    let ph = vec![
        ExportPhotometry {
            name: "Office".into(),
            ldt: ldt.clone(),
        },
        ExportPhotometry {
            name: "Exit".into(),
            ldt,
        },
    ];
    let ifc = eulumdat_ifc::export::floor_to_ifc(
        &model,
        "1. OG",
        &[Some(0), None, Some(0)],
        Some(1),
        &ph,
        &ExportOptions::default(),
    );
    let b = Building::parse(&ifc).unwrap();
    let storey = (0..b.storeys.len())
        .find(|&s| !b.storey_plans(Some(s)).is_empty())
        .map(Some)
        .unwrap_or(None);
    let rooms = b.storey_plans(storey);
    assert_eq!(
        rooms.len(),
        3,
        "{:?}",
        rooms.iter().map(|r| &r.plan.name).collect::<Vec<_>>()
    );
    for (name, area) in [
        ("Büro 1", 4.14 * 5.1),
        ("Büro 2", 4.38 * 5.1),
        ("Flur", 8.64 * 1.8),
    ] {
        let r = rooms
            .iter()
            .find(|r| r.plan.name == name)
            .unwrap_or_else(|| panic!("{name}"));
        assert!(
            (r.plan.area - area).abs() < 0.05,
            "{name}: {} m² for {area}",
            r.plan.area
        );
        assert!((r.plan.height - 3.0).abs() < 0.01);
    }
    // the rooms keep their places in the storey: the corridor south of the offices
    let corridor = rooms.iter().find(|r| r.plan.name == "Flur").unwrap();
    let office = rooms.iter().find(|r| r.plan.name == "Büro 1").unwrap();
    assert!(
        (corridor.offset.1 - office.offset.1 - 5.3).abs() < 0.02,
        "{:?} {:?}",
        corridor.offset,
        office.offset
    );
    assert_eq!(b.luminaires.len(), 4);
    assert_eq!(b.luminaires.iter().filter(|l| l.emergency).count(), 1);
    assert!(b.luminaires.iter().all(|l| l.photometry.is_some()));
    // the route's door and the exit
    assert_eq!(b.doors.len(), 2, "{:?}", b.doors);
    assert_eq!(b.doors.iter().filter(|d| d.fire_exit).count(), 1);
    assert_eq!(b.doors.iter().filter(|d| d.exit()).count(), 1);
}
