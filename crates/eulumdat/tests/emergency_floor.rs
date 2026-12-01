//! Escape routes through a whole floor: walls stop light, doors are cut
//! where routes cross them, the luminaires are placed over all rooms.
//! The floor is our synthetic office floor (the floor-plan fixtures of
//! eulumdat-digitize): offices north and south of a corridor, an L-shaped
//! open office, a stair.

use eulumdat::emergency::floor::{auto_layout_floor, walls_and_doors, FloorArea, FloorInput};
use eulumdat::emergency::*;
use eulumdat::Eulumdat;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

fn route_ldt() -> Eulumdat {
    Eulumdat::from_file(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/emergency/demo_em_route.ldt"
    ))
    .unwrap()
}

/// (name, outline, open-area kind)
type Rooms = Vec<(&'static str, Vec<(f64, f64)>, Option<PlaceCategory>)>;

fn rooms() -> Rooms {
    vec![
        (
            "Büro 1.01",
            rect(0.3, 0.3, 4.44, 5.4),
            Some(PlaceCategory::OtherPlace),
        ),
        (
            "Büro 1.02",
            rect(4.56, 0.3, 8.94, 5.4),
            Some(PlaceCategory::OtherPlace),
        ),
        ("Flur 1.00", rect(0.3, 5.6, 31.7, 7.4), None),
        (
            "Großraum 1.10",
            vec![
                (12.06, 7.6),
                (27.3, 7.6),
                (27.3, 10.6),
                (31.7, 10.6),
                (31.7, 13.7),
                (12.06, 13.7),
            ],
            Some(PlaceCategory::CrowdedPlace),
        ),
    ]
}

/// Along the corridor, and from it through the open office's door (16–17 m)
/// to its far side.
fn routes() -> Vec<EscapeRoute> {
    vec![
        EscapeRoute {
            name: "corridor".into(),
            path: vec![(0.6, 6.5), (31.4, 6.5)],
            width: 1.8,
            place: PlaceCategory::EscapeCorridor,
        },
        EscapeRoute {
            name: "open office".into(),
            path: vec![(16.5, 6.5), (16.5, 12.5), (24.0, 12.5)],
            width: 1.2,
            place: PlaceCategory::EscapeCorridor,
        },
    ]
}

#[test]
fn doors_where_routes_cross_walls() {
    let polys: Vec<Vec<(f64, f64)>> = rooms().into_iter().map(|r| r.1).collect();
    let (walls, doors) = walls_and_doors(&polys, &routes(), 1.0, &[]);
    // the open-office route crosses the corridor's south face (7.4) and the
    // open office's north face (7.6): one door between, at x 16.5
    assert_eq!(doors.len(), 1, "{doors:?}");
    assert!((doors[0].centre.0 - 16.5).abs() < 1e-9 && (doors[0].centre.1 - 7.5).abs() < 1e-9);
    // both faces open from 16.0 to 17.0
    for y in [7.4, 7.6] {
        assert!(
            !walls.iter().any(|(a, b)| (a.1 - y).abs() < 1e-9
                && (b.1 - y).abs() < 1e-9
                && a.0.min(b.0) < 16.9
                && a.0.max(b.0) > 16.1),
            "y {y}"
        );
        assert!(walls.iter().any(|(a, b)| (a.1 - y).abs() < 1e-9
            && (a.0.max(b.0) - 16.0).abs() < 1e-9
            || (b.0.min(a.0) - 17.0).abs() < 1e-9 && (a.1 - y).abs() < 1e-9));
    }
    // light: through the door, not through the wall
    let ldt = route_ldt();
    let lum = |x: f64, y: f64| EmergencyLuminaire {
        ldt: &ldt,
        flux_lm: 120.0,
        x,
        y,
        height: 2.8,
        rotation: 0.0,
        ra: None,
    };
    let office = [lum(2.4, 3.0)];
    let behind_wall = (2.4, 6.5, 0.0);
    assert!(illuminance(&office, behind_wall, (0.0, 0.0, 1.0), 0.8) > 0.05);
    assert_eq!(
        illuminance_with_walls(&office, &walls, behind_wall, (0.0, 0.0, 1.0), 0.8),
        0.0
    );
    let corridor = [lum(16.5, 6.5)];
    let through_door = (16.5, 8.5, 0.0);
    assert!(illuminance_with_walls(&corridor, &walls, through_door, (0.0, 0.0, 1.0), 0.8) > 0.0);
    assert_eq!(
        illuminance_with_walls(&corridor, &walls, (20.0, 8.5, 0.0), (0.0, 0.0, 1.0), 0.8),
        0.0
    );
}

#[test]
fn the_floor_laid_out_and_checked_as_one_plan() {
    let ldt = route_ldt();
    let limits = Limits::en1838();
    let settings = Settings::default();
    let flux = luminaire_flux_lm(&ldt);
    let row = &spacing_table(&ldt, flux, &[2.8], 2.0, &limits, &settings)[0];
    let areas: Vec<FloorArea> = rooms()
        .into_iter()
        .map(|(n, p, open)| FloorArea {
            name: n.into(),
            polygon: p,
            open,
        })
        .collect();
    let polys: Vec<Vec<(f64, f64)>> = areas.iter().map(|a| a.polygon.clone()).collect();
    let routes = routes();
    let (walls, _) = walls_and_doors(&polys, &routes, 1.0, &[]);
    let points = vec![
        EmphasisPoint {
            kind: EmphasisKind::Exit,
            x: 0.35,
            y: 6.5,
            z: None,
            facing: Some(0.0),
        },
        EmphasisPoint {
            kind: EmphasisKind::Exit,
            x: 31.65,
            y: 6.5,
            z: None,
            facing: Some(180.0),
        },
        EmphasisPoint {
            kind: EmphasisKind::FireEquipment,
            x: 20.0,
            y: 13.65,
            z: None,
            facing: Some(270.0),
        },
    ];
    let input = FloorInput {
        ldt: &ldt,
        flux_lm: flux,
        height: 2.8,
        ra: None,
        spacing: row,
        routes: &routes,
        areas: &areas,
        walls: &walls,
        points: &points,
    };
    // the open office (106 m²) is an open area, the offices (21 m²) are not
    assert_eq!(
        input
            .open_areas(&limits)
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["Großraum 1.10"]
    );
    let pos = auto_layout_floor(&input, &limits, &settings);
    let rep = evaluate(&input.plan(&limits, &pos), &limits, &settings);
    eprintln!(
        "{} luminaires; routes {:?}; areas {:?}",
        pos.len(),
        rep.routes
            .iter()
            .map(|r| (r.pass(), r.centre.min_lx))
            .collect::<Vec<_>>(),
        rep.open_areas
            .iter()
            .map(|a| (a.pass(), a.stats.min_lx))
            .collect::<Vec<_>>()
    );
    assert!(rep.routes.iter().all(|r| r.pass()), "routes");
    assert!(rep.open_areas.iter().all(|a| a.pass()), "open area");
    assert!(
        rep.points.iter().all(|p| p.pass != Some(false)),
        "{:?}",
        rep.points
    );
    // a luminaire near each exit, luminaires on both sides of the door
    for x in [0.35, 31.65] {
        assert!(
            pos.iter().any(|p| (p.0 - x).hypot(p.1 - 6.5) <= 2.0),
            "exit at {x}"
        );
    }
    assert!(pos.iter().any(|p| p.1 < 7.4 && (p.0 - 16.5).abs() < 1.0));
    assert!(pos.iter().any(|p| p.1 > 7.6 && (p.0 - 16.5).abs() < 1.0));
    // every luminaire in a room
    for p in &pos {
        assert!(input.area_of((p.0, p.1)).is_some(), "{p:?}");
    }
    // without the walls the same luminaires would seem to light more: the
    // walls make the floor stricter, not easier
    let mut open = input.plan(&limits, &pos);
    open.walls.clear();
    let rep_open = evaluate(&open, &limits, &settings);
    assert!(rep_open.routes[1].centre.min_lx >= rep.routes[1].centre.min_lx - 1e-9);
}

/// A route drawn wider (2 m) than its corridor (1.8 m), under a profile
/// that checks the full width (NFPA 101): points behind the corridor's
/// walls are no part of it, so the floor passes. (NFPA asks for 10.8 lx
/// on average along the path, ten times EN 1838: with the 120 lm demo
/// optic that is a luminaire every metre or so; the bound only catches a
/// layout that tightens without end, as it did while the points behind
/// the walls counted: 179 in the browser.)
#[test]
fn a_route_wider_than_its_corridor() {
    let ldt = route_ldt();
    let limits = Limits::nfpa101();
    let settings = Settings::default();
    let flux = luminaire_flux_lm(&ldt);
    let row = &spacing_table(&ldt, flux, &[2.8], 2.0, &limits, &settings)[0];
    let areas: Vec<FloorArea> = rooms()
        .into_iter()
        .map(|(n, p, open)| FloorArea {
            name: n.into(),
            polygon: p,
            open,
        })
        .collect();
    let polys: Vec<Vec<(f64, f64)>> = areas.iter().map(|a| a.polygon.clone()).collect();
    let mut routes = routes();
    routes[0].width = 2.0;
    let (walls, _) = walls_and_doors(&polys, &routes, 1.0, &[]);
    let input = FloorInput {
        ldt: &ldt,
        flux_lm: flux,
        height: 2.8,
        ra: None,
        spacing: row,
        routes: &routes,
        areas: &areas,
        walls: &walls,
        points: &[],
    };
    let pos = auto_layout_floor(&input, &limits, &settings);
    let rep = evaluate(&input.plan(&limits, &pos), &limits, &settings);
    assert!(
        rep.routes.iter().all(|r| r.pass()),
        "{:?}",
        rep.routes
            .iter()
            .map(|r| (r.centre.min_lx, r.band.min_lx))
            .collect::<Vec<_>>()
    );
    assert!(pos.len() < 120, "{} luminaires", pos.len());
}
