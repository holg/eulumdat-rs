//! The whole floor: a plan opened, its rooms found, a room picked and
//! drawn, the scale set by two points, a building model's storey taken,
//! the floor kept in the project and found again, a room designed in the
//! designer and its design back in the floor, the floor's report.

use super::*;
use crate::app::AppCtx;
use crate::screens::interior::{InteriorDesigner, Mode};
use crate::screens::luminaire::SAMPLES;
use crate::ui::{EventKind, Session, UiEvent, Value};

const PLANS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../eulumdat-digitize/tests/fixtures/floorplan"
);

fn plan_file(name: &str) -> Vec<u8> {
    std::fs::read(format!("{PLANS}/{name}")).unwrap()
}

/// The synthetic office floor's rooms: name and area (m²).
fn oracle() -> Vec<(String, f64)> {
    let v: serde_json::Value = serde_json::from_slice(&plan_file("floor_rooms.json")).unwrap();
    v["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["name"].as_str().unwrap().to_string(),
                r["area"].as_f64().unwrap(),
            )
        })
        .collect()
}

/// The app with a luminaire (the fluorescent sample) and no projects yet.
fn app() -> AppCtx {
    let app = AppCtx::new();
    let text = SAMPLES
        .iter()
        .find(|s| s.0 == "fluorescent-luminaire")
        .unwrap()
        .3;
    app.open_file("fluorescent.ldt", text.as_bytes()).unwrap();
    app
}

/// A file picked on `node` and given by the shell.
fn give_file<S: Screen>(s: &mut Session<S>, node: &str, name: &str, bytes: Vec<u8>) {
    let token = format!("t-{name}");
    s.dispatch(UiEvent::new(
        node,
        EventKind::File {
            token: token.clone(),
            name: name.into(),
            size: bytes.len() as u64,
        },
    ));
    assert!(s.take_effects().contains(&Effect::ReadFile {
        token: token.clone()
    }));
    s.give(&format!("file:{token}"), bytes);
}

fn tap<S: Screen>(s: &mut Session<S>, node: &str, x: f64, y: f64, px: f64) {
    s.dispatch(UiEvent::new(
        node,
        EventKind::Pointer {
            phase: PointerPhase::Tap,
            x,
            y,
            px_per_unit: px,
            button: 0,
            mods: 0,
        },
    ));
}

fn status<S: Screen>(s: &Session<S>, prefix: &str) -> String {
    match s.table().get(&format!("{prefix}status")).map(|n| &n.kind) {
        Some(crate::ui::node::Kind::Notice(n)) => n.text.clone(),
        _ => String::new(),
    }
}

#[test]
fn a_plan_its_rooms_kept_in_the_project() {
    let app = app();
    let mut s = Session::<FloorPart>::open(Env::new("en").in_app(&app), &Vec::new());
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
    assert!(s.table().get("no_rooms").is_some());
    // an empty floor in the Demo: nothing kept
    assert!(app.read(|a| a.projects.list().is_empty()));
    give_file(&mut s, "open", "floor_mm.dxf", plan_file("floor_mm.dxf"));
    let m = s.model();
    assert!(m.plan.is_some(), "{}", status(&s, ""));
    assert_eq!(m.floor.plan.as_ref().unwrap().scale_from, "units:mm");
    // the plan and its file went into a new project
    let (documents, floors) = app.read(|a| {
        let p = a.projects.current().unwrap();
        (p.documents().count(), p.floors().count())
    });
    assert_eq!((documents, floors), (1, 1));
    assert!(s.table().get("scale").is_some() && s.table().get("layers").is_some());
    // every room found, as large as drawn
    s.dispatch(UiEvent::press("find"));
    let want = oracle();
    let rooms = &s.model().floor.rooms;
    assert_eq!(rooms.len(), want.len(), "{}", status(&s, ""));
    for (name, area) in &want {
        let r = rooms
            .iter()
            .find(|r| &r.name == name)
            .unwrap_or_else(|| panic!("{name} not found"));
        assert!(
            (r.area() - area).abs() / area < 0.002,
            "{name}: {} m² against {area}",
            r.area()
        );
    }
    // each room lit by the app's luminaire, the table with the totals
    assert_eq!(s.model().results.len(), want.len());
    assert!(s.model().results.iter().all(|r| r.1.summary.count > 0));
    let table = s.table().get("rooms").unwrap();
    assert_eq!(table.facts["rooms"], want.len().to_string());
    assert!(s.table().get("plan").unwrap().facts["rooms"] == want.len().to_string());
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
    // finding again adds nothing twice
    s.dispatch(UiEvent::press("find"));
    assert_eq!(s.model().floor.rooms.len(), want.len());
    // kept: a new session finds the floor, its rooms and its plan again
    let again = Session::<FloorPart>::open(Env::new("en").in_app(&app), &Vec::new());
    assert_eq!(again.model().floor.id, s.model().floor.id);
    assert_eq!(again.model().floor.rooms.len(), want.len());
    assert!(again.model().plan.is_some());
}

#[test]
fn rooms_picked_drawn_chosen_and_removed() {
    let app = app();
    let mut s = Session::<FloorPart>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(&mut s, "open", "floor_mm.dxf", plan_file("floor_mm.dxf"));
    // picked: the room under the tap
    s.dispatch(UiEvent::press("pick"));
    assert_eq!(s.model().tool, Tool::Pick);
    tap(&mut s, "plan", 2.0, 2.0, 30.0);
    assert_eq!(s.model().floor.rooms.len(), 1);
    assert_eq!(s.model().floor.rooms[0].name, "Büro 1.01");
    // a tap on the same room again: nothing new
    tap(&mut s, "plan", 2.5, 2.5, 30.0);
    assert_eq!(s.model().floor.rooms.len(), 1);
    // off the plan: said so
    tap(&mut s, "plan", -20.0, -20.0, 30.0);
    assert_eq!(s.model().floor.rooms.len(), 1);
    assert!(!status(&s, "").is_empty());
    // drawn: four corners and the first again
    s.dispatch(UiEvent::press("draw"));
    assert_eq!(s.model().tool, Tool::Draw);
    for (x, y) in [(40.0, 0.0), (44.0, 0.0), (44.0, 3.0), (40.0, 3.0)] {
        tap(&mut s, "plan", x, y, 1000.0);
    }
    assert_eq!(s.table().get("plan").unwrap().facts["points"], "4");
    tap(&mut s, "plan", 40.0, 0.0, 1000.0);
    assert_eq!(s.model().tool, Tool::None);
    let drawn = s.model().floor.rooms.last().unwrap().clone();
    assert!((drawn.area() - 12.0).abs() < 1e-9);
    // chosen with a tap: its details; another type; removed
    tap(&mut s, "plan", 42.0, 1.5, 30.0);
    assert_eq!(s.model().selected.as_deref(), Some(drawn.id.as_str()));
    assert!(s.table().get("room/design").is_some());
    let kitchen = RoomPreset::Kitchen.index().to_string();
    s.dispatch(UiEvent::change("room/type", Value::Text(kitchen)));
    assert_eq!(
        s.model().room(&drawn.id).unwrap().params().preset,
        RoomPreset::Kitchen
    );
    // its name and height (a decimal comma)
    s.dispatch(UiEvent::change("room/name", Value::Text("Kitchen".into())));
    assert_eq!(s.model().room(&drawn.id).unwrap().name, "Kitchen");
    s.dispatch(UiEvent::change("room/height", Value::Text("3,2".into())));
    assert!((s.model().room(&drawn.id).unwrap().params().height - 3.2).abs() < 1e-9);
    // chosen in the table too
    s.dispatch(UiEvent::new(
        "rooms",
        EventKind::Select {
            keys: vec![s.model().floor.rooms[0].id.clone()],
        },
    ));
    assert_eq!(
        s.model().selected.as_deref(),
        Some(s.model().floor.rooms[0].id.as_str())
    );
    s.dispatch(UiEvent::new(
        "rooms",
        EventKind::Select {
            keys: vec![drawn.id.clone()],
        },
    ));
    s.dispatch(UiEvent::press("room/remove"));
    assert!(s.model().room(&drawn.id).is_none());
    assert!(s.table().get("room/design").is_none());
}

#[test]
fn the_scale_set_by_two_points_moves_the_rooms() {
    let app = app();
    let mut s = Session::<FloorPart>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(&mut s, "open", "floor_mm.dxf", plan_file("floor_mm.dxf"));
    s.dispatch(UiEvent::press("pick"));
    tap(&mut s, "plan", 2.0, 2.0, 30.0);
    let before = s.model().floor.rooms[0].area();
    let scale = s.model().floor.plan.as_ref().unwrap().metres_per_unit;
    // two points 10 m apart are said to be 20 m apart
    s.dispatch(UiEvent::press("set_scale"));
    tap(&mut s, "plan", 1.0, 2.0, 10_000.0);
    tap(&mut s, "plan", 11.0, 2.0, 10_000.0);
    assert!(s.table().get("distance").is_some());
    s.dispatch(UiEvent::change("distance", Value::Num(20.0)));
    s.dispatch(UiEvent::press("apply"));
    let r = s.model().floor.plan.as_ref().unwrap();
    assert_eq!(r.scale_from, "points");
    assert!((r.metres_per_unit / scale - 2.0).abs() < 1e-6);
    let after = s.model().floor.rooms[0].area();
    assert!((after / before - 4.0).abs() < 1e-6, "{before} → {after}");
    assert_eq!(s.model().tool, Tool::None);
}

#[test]
fn a_picture_plan_and_its_layers() {
    let app = app();
    let mut s = Session::<FloorPart>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(
        &mut s,
        "open",
        "floor_100dpi.png",
        plan_file("floor_100dpi.png"),
    );
    let m = s.model();
    let src = m.plan.as_ref().expect("the picture read");
    assert!(src.drawing.ink.is_some() && src.picture.is_some());
    // a picture does not say its scale: the hint to read its texts
    assert_eq!(m.floor.plan.as_ref().unwrap().scale_from, "unknown");
    assert!(s.table().get("read").is_some());
    assert_eq!(
        status(&s, ""),
        Env::new("en").locale.zonal_designer.floor.rd_hint
    );
    // the plan drawn under the rooms: the picture in it, lines in metres
    let base = s.table().get("plan").unwrap();
    let crate::ui::node::Kind::Graphic(g) = &base.kind else {
        panic!("not a graphic")
    };
    let Some(Resource::Text { text: svg, .. }) = s.resource(&g.base.as_ref().unwrap().id) else {
        panic!("no plan picture")
    };
    assert!(svg.contains("data:image/png;base64,"));
    assert!(!svg.contains("non-scaling-stroke"));
    // rooms found on the picture (at the guessed scale)
    s.dispatch(UiEvent::press("find"));
    assert!(s.model().floor.rooms.len() >= 11, "{}", status(&s, ""));
}

#[test]
fn layers_shown_and_hidden() {
    let app = app();
    let mut s = Session::<FloorPart>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(&mut s, "open", "floor_mm.dxf", plan_file("floor_mm.dxf"));
    let src = s.model().plan.clone().unwrap();
    let furn = src
        .drawing
        .layers
        .iter()
        .position(|l| l.name == "A-FURN")
        .unwrap();
    // furniture is hidden at first, shown on request, hidden again
    let id = format!("layers/l{furn}");
    assert_eq!(s.table().get(&id).unwrap().facts["layer"], "A-FURN");
    s.dispatch(UiEvent::change(id.as_str(), Value::Bool(true)));
    let r = s.model().floor.plan.clone().unwrap();
    assert_eq!(r.shown_layers, vec!["A-FURN".to_string()]);
    s.dispatch(UiEvent::change(id.as_str(), Value::Bool(false)));
    let r = s.model().floor.plan.clone().unwrap();
    assert!(r.shown_layers.is_empty() && r.hidden_layers.is_empty());
}

#[test]
fn a_storey_of_a_building_model() {
    let app = app();
    let mut s = Session::<FloorPart>::open(Env::new("en").in_app(&app), &Vec::new());
    let ifc = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../eulumdat-ifc/tests/fixtures/interior_sample.ifc"
    ))
    .unwrap();
    give_file(&mut s, "open", "interior_sample.ifc", ifc);
    assert!(s.table().get("storey").is_some(), "{}", status(&s, ""));
    s.dispatch(UiEvent::press("take"));
    let m = s.model();
    assert!(!m.floor.rooms.is_empty());
    assert_eq!(m.floor.plan.as_ref().unwrap().kind, "ifc");
    // its luminaires' photometry joined the project; the room uses it
    let items: Vec<String> = app.read(|a| {
        a.projects
            .current()
            .unwrap()
            .luminaires()
            .map(|i| i.id.clone())
            .collect()
    });
    assert_eq!(items.len(), 1);
    let room = &m.floor.rooms[0];
    assert_eq!(room.luminaire.as_deref(), Some(items[0].as_str()));
    // the luminaires where the model has them, its exits as emergency points
    assert!(room.params().fixed.is_some());
    assert_eq!(m.floor.emergency.as_ref().map_or(0, |e| e.points.len()), 2);
    assert!(m.results.iter().all(|r| r.1.summary.count > 0));
}

#[test]
fn the_designer_designs_a_room_of_the_floor() {
    let app = app();
    let link = vec![("floor".to_string(), "1".to_string())];
    let mut s = Session::<InteriorDesigner>::open(Env::new("en").in_app(&app), &link);
    assert_eq!(s.model().mode, Mode::Floor);
    assert!(s.table().get("f/open").is_some());
    assert!(s.table().get("room/length").is_none());
    give_file(&mut s, "f/open", "floor_mm.dxf", plan_file("floor_mm.dxf"));
    s.dispatch(UiEvent::press("f/find"));
    let room = s
        .model()
        .floor
        .floor
        .rooms
        .iter()
        .find(|r| r.name == "Büro 1.01")
        .unwrap()
        .clone();
    // chosen in the table, opened in the designer
    s.dispatch(UiEvent::new(
        "f/rooms",
        EventKind::Select {
            keys: vec![room.id.clone()],
        },
    ));
    s.dispatch(UiEvent::press("f/room/design"));
    let m = s.model();
    assert_eq!(m.editing.as_deref(), Some(room.id.as_str()));
    let p = &m.plan.params;
    assert!((p.length - room.params().length).abs() < 1e-6);
    assert!(s.table().get("floor_back").is_some());
    assert!(s.table().get("room/length").is_some());
    // what changes here goes into the floor and its project
    s.dispatch(UiEvent::change("room/target", Value::Num(750.0)));
    let designed = s.model().floor.room(&room.id).unwrap().params();
    assert_eq!(designed.target, 750.0);
    let kept: FloorDesign = app.read(|a| {
        serde_json::from_str(
            &a.projects
                .current()
                .unwrap()
                .floors()
                .next()
                .unwrap()
                .content,
        )
        .unwrap()
    });
    let kept_room = kept.rooms.iter().find(|r| r.id == room.id).unwrap();
    assert_eq!(kept_room.params().target, 750.0);
    // back to the floor: the room's new result in the table
    s.dispatch(UiEvent::press("floor_back"));
    assert!(s.model().editing.is_none());
    assert!(s.table().get("f/rooms").is_some());
    let out = s.model().floor.result(&room.id).unwrap();
    assert_eq!(out.summary.target, 750.0);
    // one room alone again
    s.dispatch(UiEvent::change("modes", Value::Text("room".into())));
    assert_eq!(s.model().mode, Mode::Room);
    assert!(s.table().get("room/length").is_some());
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn the_floor_report() {
    let app = app();
    let mut s = Session::<FloorPart>::open(Env::new("de").in_app(&app), &Vec::new());
    give_file(&mut s, "open", "floor_mm.dxf", plan_file("floor_mm.dxf"));
    s.dispatch(UiEvent::press("find"));
    s.dispatch(UiEvent::press("report"));
    let effects = s.take_effects();
    let Some(Effect::Report { name, typst }) =
        effects.iter().find(|e| matches!(e, Effect::Report { .. }))
    else {
        panic!("no report: {effects:?}")
    };
    assert!(name.starts_with("floor_") && name.ends_with(".pdf"));
    let Some(Resource::Text { text, .. }) = s.resource(typst) else {
        panic!("no Typst source")
    };
    assert!(text.contains("Büro 1.01") && text.contains("#table"));
    // compiled when the typst program is there
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp/test-floor"));
    if std::process::Command::new("typst")
        .arg("--version")
        .output()
        .is_ok()
    {
        std::fs::create_dir_all(dir).unwrap();
        let typ = dir.join("floor.typ");
        std::fs::write(&typ, text).unwrap();
        let out = std::process::Command::new("typst")
            .arg("compile")
            .arg(&typ)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn every_language_reads() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let app = app();
        let mut s = Session::<FloorPart>::open(Env::new(lang).in_app(&app), &Vec::new());
        give_file(&mut s, "open", "floor_mm.dxf", plan_file("floor_mm.dxf"));
        s.dispatch(UiEvent::press("find"));
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
        assert_eq!(s.model().floor.rooms.len(), 12, "{lang}");
    }
}
