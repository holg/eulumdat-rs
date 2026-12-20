//! The Interior designer driven like a renderer drives it: a classroom
//! designed with the app's luminaire, the room and what is solved for, the
//! views, sensors and emergency lighting on the plan (the parts' requests
//! answered by the designer itself), the outline tool, a room from a
//! building model, and what the design is handed on as.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::{ChoiceProps, Kind, TableProps};
use crate::ui::{EventKind, Session, UiEvent, Value};

fn link(query: &str) -> LinkPairs {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The designer by itself, with the demo LED as the app's luminaire.
fn designer(query: &str) -> (AppCtx, Session<InteriorDesigner>) {
    let app = AppCtx::new();
    app.set_luminaire(sample("demo-led-3000k").expect("the demo LED"));
    let s = Session::open(Env::new("en").in_app(&app), &link(query));
    (app, s)
}

fn has<S: Screen>(s: &Session<S>, id: &str) -> bool {
    s.table().get(id).is_some()
}

fn fact<S: Screen>(s: &Session<S>, id: &str, key: &str) -> String {
    s.table()
        .get(id)
        .unwrap_or_else(|| panic!("{id}"))
        .facts
        .get(key)
        .cloned()
        .unwrap_or_default()
}

fn text_of<S: Screen>(s: &Session<S>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Label(l) => l.text.clone(),
        Kind::Notice(n) => n.text.clone(),
        Kind::Value(v) => v.text.clone(),
        Kind::Button(b) => b.title.clone(),
        _ => panic!("{id}: no text"),
    }
}

fn chosen<S: Screen>(s: &Session<S>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { value, .. }) => value.clone(),
        _ => panic!("{id}: a choice"),
    }
}

fn table<S: Screen>(s: &Session<S>, id: &str) -> TableProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("{id}: a table"),
    }
}

fn choose<S: Screen>(s: &mut Session<S>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

fn set<S: Screen>(s: &mut Session<S>, node: &str, value: f64) {
    s.dispatch(UiEvent::change(node, Value::Num(value)));
}

/// What the plan asks of its host, as its handlers raise it.
fn ask(s: &mut Session<InteriorDesigner>, name: &'static str, arg: serde_json::Value) {
    s.update(move |_, cx| cx.intent_with(name, arg));
}

fn tap(s: &mut Session<InteriorDesigner>, x: f64, y: f64) {
    ask(
        s,
        interior_plan::intent::TAP,
        serde_json::json!({ "x": x, "y": y, "px_per_m": 40.0 }),
    );
}

#[test]
fn a_classroom_is_designed() {
    let (_app, s) = designer("preset=2");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // 24 luminaires in 6 × 4 reach the 500 lx
    let result = s.model().result().expect("a design");
    assert_eq!(
        (result.layout.count, result.layout.rows, result.layout.cols),
        (24, 6, 4)
    );
    assert_eq!(fact(&s, "results", "luminaires"), "24");
    let results = table(&s, "results");
    assert_eq!(results.rows.len(), 2);
    assert_eq!(results.rows[0].cells[1], "24 (6×4)");
    assert!(results.rows[0].cells[3].ends_with(" lux"));
    assert!(results.rows[1].cells[5].starts_with('✓'));
    // the 3D room is shown first: it has the point-by-point grid
    assert_eq!(chosen(&s, "view"), "3d");
    assert!(result.ppb.is_some() && has(&s, "points"));
    assert_eq!(table(&s, "points").rows[1].cells[0], "U₀ (min/avg)");
    for id in [
        "room/preset",
        "room/outline",
        "room/length",
        "room/width",
        "room/height",
        "room/workplane",
        "room/suspension",
        "room/mode",
        "room/target",
        "room/reflectances",
        "luminaire/name",
        "luminaire/lumens",
        "luminaire/smh",
        "luminaire/zones",
        "luminaire/bug",
        "refl/ceiling",
        "llf/preset",
        "llf/total",
        "view3d/cavities",
        "view3d/camera",
        "export/share",
        "export/report",
        "plan_title",
        "p/plan",
        "panel/title",
        "panel/room3d",
        "panel/save_3d",
        // the parts' sections
        "i/ifc/open",
        "s/sensors/sensor",
        "e/emergency/enable",
        "o/observer",
    ] {
        assert!(has(&s, id), "{id}");
    }
    // nothing planned: no sensors' results, no emergency rows, no switch
    assert!(!has(&s, "sr/sensors/coverage") && !has(&s, "er/emergency/checks"));
    assert!(!has(&s, "conditions") && !has(&s, "export/em_report"));
    // (no shell here that could show the Light scene)
    assert!(!has(&s, "export/scene"));
    assert!(text_of(&s, "luminaire/name").starts_with("Demo LED"));
    assert_eq!(text_of(&s, "luminaire/lumens"), "2000 lm");
    assert_eq!(text_of(&s, "llf/total"), "0.838");
    match s.resource("luminaire/zones") {
        Some(Resource::Text { text, .. }) => assert!(text.contains("0–30°")),
        _ => panic!("the zones"),
    }
    // the link: the room's keys, the view
    let query = s.model().query();
    assert!(
        query.starts_with("preset=2&l=10.00&w=8.00&h=3.00&wp=0.80&sus=0.00&target=500&refl=0"),
        "{query}"
    );
    assert!(query.ends_with("mode=target&view=3d"), "{query}");
    assert_eq!(s.link(), link(&query));
    // the app's observer goes into the link when it is not the 2° one
    let (app, mut s) = designer("preset=2");
    assert!(!s.model().query().contains("observer="));
    app.update(|state| state.observer = eulumdat_spectrum::observer::Observer::V10);
    s.poll();
    assert!(
        s.model().query().contains("&observer=v10"),
        "{}",
        s.model().query()
    );
    // without a luminaire there is nothing to design, and it is said
    let empty = AppCtx::new();
    let s: Session<InteriorDesigner> =
        Session::open(Env::new("en").in_app(&empty), &link("preset=2"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(has(&s, "no_luminaire") && !has(&s, "results") && !has(&s, "panel/title"));
    assert!(s.model().result().is_none());
}

#[test]
fn the_room_and_what_is_solved_for() {
    let (_app, mut s) = designer("preset=2");
    // a longer room needs more luminaires
    set(&mut s, "room/length", 16.0);
    assert_eq!(s.model().params().length, 16.0);
    assert!(s.model().result().unwrap().layout.count > 24);
    // a number of luminaires given: what they reach
    choose(&mut s, "room/mode", "count");
    assert!(has(&s, "room/count") && !has(&s, "room/target"));
    set(&mut s, "room/count", 30.0);
    // (a full grid of at least that many)
    let count = s.model().result().unwrap().layout.count;
    assert!((30..=36).contains(&count), "{count}");
    assert!(s.model().query().contains("mode=count&count=30"));
    // a power density given
    choose(&mut s, "room/mode", "lpd");
    assert!(has(&s, "room/lpd") && !has(&s, "room/count"));
    set(&mut s, "room/lpd", 6.0);
    assert!(s.model().query().contains("mode=lpd&lpd=6.0"));
    choose(&mut s, "room/mode", "target");
    set(&mut s, "room/target", 300.0);
    assert_eq!(s.model().params().target, 300.0);
    // another kind of room: its size and target, and what its sensors are for
    choose(
        &mut s,
        "room/preset",
        &RoomPreset::Corridor.index().to_string(),
    );
    let corridor = RoomPreset::Corridor.to_room();
    let p = s.model().params().clone();
    assert_eq!((p.length, p.width), (corridor.length, corridor.width));
    assert_eq!(p.target, RoomPreset::Corridor.target_lux());
    assert_eq!(
        s.model().sensors.s.motion,
        motion_for_preset(RoomPreset::Corridor)
    );
    // darker surfaces take light: less of the luminaires' flux is used
    choose(&mut s, "room/preset", "2");
    let before = s.model().result().unwrap().cu;
    let dark = ReflectancePreset::all().len() - 1;
    choose(&mut s, "room/reflectances", &dark.to_string());
    set(&mut s, "refl/ceiling", 10.0);
    set(&mut s, "refl/wall", 10.0);
    assert_eq!(s.model().params().reflectances.ceiling, 0.1);
    let after = s.model().result().unwrap();
    assert!(after.cu < before - 0.05, "{before} -> {}", after.cu);
    assert!(after.achieved_illuminance >= 500.0);
    assert!(s.model().query().contains("rc=10&rw=10"));
    // the loss factors: a preset, then its sliders
    set(&mut s, "llf/lld", 80.0);
    set(&mut s, "llf/ldd", 80.0);
    // (with the preset's room-surface dirt factor of 0.98)
    assert_eq!(text_of(&s, "llf/total"), "0.627");
    assert!((s.model().result().unwrap().llf_total - 0.6272).abs() < 1e-9);
    choose(&mut s, "llf/preset", "0");
    let preset = LlfPreset::all()[0].to_llf();
    assert_eq!(s.model().lld, preset.lld);
    // pendants and the height of the desks
    set(&mut s, "room/suspension", 0.5);
    set(&mut s, "room/workplane", 0.75);
    assert_eq!(
        (s.model().params().suspension, s.model().params().workplane),
        (0.5, 0.75)
    );
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn the_views() {
    let (_app, mut s) = designer("preset=2&view=section");
    // the section needs no point-by-point grid
    assert_eq!(chosen(&s, "view"), "section");
    assert!(has(&s, "panel/section") && !has(&s, "points"));
    assert!(s.model().result().unwrap().ppb.is_none());
    assert!(!has(&s, "view3d/cavities"));
    match s.resource("panel/section") {
        Some(Resource::Text { text, .. }) => assert!(text.contains("RCR=")),
        _ => panic!("the section"),
    }
    choose(&mut s, "view", "cu");
    assert!(has(&s, "panel/cu"));
    assert!(s.model().query().ends_with("view=cu"));
    // the heatmap and the schedule are made of the grid
    choose(&mut s, "view", "heatmap");
    assert!(has(&s, "panel/heatmap") && has(&s, "panel/values") && has(&s, "points"));
    let plain = s.resource("panel/heatmap");
    s.dispatch(UiEvent::change("panel/values", Value::Bool(true)));
    assert!(s.model().show_values && s.resource("panel/heatmap") != plain);
    choose(&mut s, "view", "table");
    assert!(has(&s, "panel/schedule"));
    // the 3D room: turned by a drag, cavity lines, a camera of the list
    choose(&mut s, "view", "3d");
    assert_eq!(fact(&s, "panel", "view"), "3d");
    let before = s.resource("panel/room3d_svg");
    let pointer = |phase, x, y| {
        UiEvent::new(
            "panel/room3d",
            EventKind::Pointer {
                phase,
                x,
                y,
                px_per_unit: 1.0,
                button: 0,
                mods: 0,
            },
        )
    };
    let (azimuth, elevation) = (s.model().azimuth, s.model().elevation);
    s.dispatch(pointer(PointerPhase::Down, 300.0, 200.0));
    s.dispatch(pointer(PointerPhase::Move, 340.0, 220.0));
    assert_eq!(
        (s.model().azimuth, s.model().elevation),
        (azimuth - 20.0, elevation + 10.0)
    );
    s.dispatch(pointer(PointerPhase::Up, 340.0, 2000.0));
    // (the view never looks from below)
    assert_eq!(s.model().elevation, 89.0);
    assert!(s.resource("panel/room3d_svg") != before);
    s.dispatch(pointer(PointerPhase::Move, 0.0, 0.0));
    assert_eq!(s.model().elevation, 89.0);
    s.dispatch(UiEvent::change("view3d/cavities", Value::Bool(true)));
    assert!(s.model().cavities);
    choose(&mut s, "view3d/camera", "0");
    let front = CameraPreset::all()[0].to_camera(1.0, 1.0, 1.0);
    assert_eq!(
        (s.model().azimuth, s.model().elevation),
        (front.azimuth, front.elevation)
    );
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn sensors_and_emergency_lighting_on_the_plan() {
    let (app, mut s) =
        designer("preset=2&view=section&sensor=demo0&em=1&eml=route&emstd=en1838&emr=1,4;9,4~2");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // a link's demo sensor brings the demo sensors into the app
    assert!(app.read(|a| a.sensors.len()) >= 4);
    // 3 × 3 sensors, as the classroom of the landing page
    assert_eq!(fact(&s, "sr/sensors/coverage", "sensors"), "9");
    assert_eq!(fact(&s, "s/sensors/auto", "nx"), "3");
    // the emergency lighting checked, its report and the switch offered
    let luminaires: usize = fact(&s, "er/emergency/checks", "luminaires")
        .parse()
        .unwrap();
    assert!(luminaires > 0);
    assert_eq!(fact(&s, "er/emergency/checks", "standard"), "en1838");
    assert!(has(&s, "conditions") && has(&s, "export/em_report"));
    // both lie on the plan, to be dragged
    let marks = s.model().plan.marks.clone();
    assert_eq!(
        marks
            .iter()
            .filter(|m| m.kind == interior_plan::SENSORS)
            .count(),
        9
    );
    assert_eq!(
        marks
            .iter()
            .filter(|m| m.kind == interior_plan::EMERGENCY)
            .count(),
        luminaires
    );
    assert!(s.model().plan.layers.contains("#00924a"));
    let _ = s.take_effects();

    // a sensor dragged on the plan: the plan asks its host, the designer
    // is the host, the shell hears nothing
    ask(
        &mut s,
        interior_plan::intent::MOVE_MARK,
        serde_json::json!({ "kind": "sensor", "index": 0, "x": 1.0, "y": 1.25 }),
    );
    assert!(s.take_effects().is_empty());
    let moved = s.model().sensors.plan().unwrap().cov.positions[0];
    assert_eq!((moved.x, moved.y), (1.0, 1.25));
    assert_eq!(s.model().plan.marks_moved, 1);
    assert!(s.model().query().contains("smove=auto:9~0:1.00:1.25"));
    ask(
        &mut s,
        interior_plan::intent::MOVE_MARK,
        serde_json::json!({ "kind": "emergency", "index": 0, "x": 2.0, "y": 2.5 }),
    );
    let first = s.model().emergency.result().unwrap().positions[0];
    assert_eq!((first.0, first.1), (2.0, 2.5));
    assert_eq!(s.model().plan.marks_moved, 2);
    ask(
        &mut s,
        interior_plan::intent::RESET_MARKS,
        serde_json::Value::Null,
    );
    assert_eq!(s.model().plan.marks_moved, 0);
    assert!(!s.model().query().contains("smove=") && !s.model().query().contains("emmove="));

    // a second escape route drawn by taps on the plan
    s.dispatch(UiEvent::press("e/emergency/draw"));
    assert!(s.model().plan.tool);
    tap(&mut s, 5.0, 1.0);
    tap(&mut s, 5.0, 7.0);
    assert_eq!(s.model().emergency.s.wip.len(), 2);
    ask(
        &mut s,
        interior_plan::intent::DOUBLE_TAP,
        serde_json::Value::Null,
    );
    assert_eq!(s.model().emergency.s.routes.len(), 2);
    assert!(!s.model().plan.tool);
    assert!(s.model().query().contains("_5.00,1.00;5.00,7.00~2.00"));
    // (without a tool a tap is nobody's)
    tap(&mut s, 3.0, 3.0);
    assert_eq!(s.model().emergency.s.routes.len(), 2);
    assert!(s.model().wip.is_empty());

    // emergency conditions: the floor in the emergency light, its legend,
    // the normal luminaires off
    assert!(!has(&s, "el/floor/bands"));
    choose(&mut s, "conditions", "emergency");
    assert!(s.model().emergency.s.show && s.model().plan.luminaires_off);
    assert!(has(&s, "el/floor/bands") && s.model().query().contains("emview=1"));
    choose(&mut s, "conditions", "normal");
    assert!(!s.model().plan.luminaires_off && !has(&s, "el/floor/bands"));

    // the link brings all of it back
    let query = s.model().query();
    let again: Session<InteriorDesigner> =
        Session::open(Env::new("en").in_app(&app), &link(&query));
    assert_eq!(again.model().query(), query);
    assert_eq!(again.model().emergency.s.routes.len(), 2);
    assert_eq!(fact(&again, "sr/sensors/coverage", "sensors"), "9");
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn the_rooms_outline_drawn_on_the_plan() {
    let (_app, mut s) = designer("preset=2&view=section");
    assert_eq!(fact(&s, "room/outline", "state"), "rectangle");
    s.dispatch(UiEvent::press("room/outline"));
    assert!(s.model().drawing && s.model().plan.tool);
    assert_eq!(fact(&s, "room/outline", "state"), "drawing");
    assert!(has(&s, "outline_hint"));
    // an L: the corners snap to 10 cm, to the walls and to straight lines
    for (x, y) in [
        (0.1, 0.05),
        (9.9, 0.0),
        (10.0, 4.02),
        (5.03, 4.1),
        (5.0, 8.0),
        (0.0, 7.9),
    ] {
        tap(&mut s, x, y);
    }
    assert_eq!(
        s.model().wip,
        vec![
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 4.0),
            (5.0, 4.0),
            (5.0, 8.0),
            (0.0, 8.0)
        ]
    );
    assert_eq!(s.model().plan.drawing.len(), 6);
    assert!(text_of(&s, "room/outline").ends_with("(6)"));
    // the first corner again closes it
    tap(&mut s, 0.1, 0.1);
    assert!(!s.model().drawing && s.model().wip.is_empty());
    let shape = s.model().params().shape.clone().expect("the outline");
    assert_eq!(shape.len(), 6);
    assert_eq!(shape[3], (0.5, 0.5));
    assert_eq!(fact(&s, "room/outline", "state"), "shaped");
    // 60 m² of floor, 36 m of walls
    let area = text_of(&s, "outline_area");
    assert!(area.contains("60.0") && area.contains("36.0"), "{area}");
    assert!(s
        .model()
        .query()
        .contains("shape=0.0000,0.0000;1.0000,0.0000"));
    // fewer luminaires than in the whole rectangle
    assert!(s.model().result().unwrap().layout.count < 24);
    // given up while drawing: nothing is kept; cleared: the rectangle again
    s.dispatch(UiEvent::press("room/outline"));
    assert!(s.model().params().shape.is_none());
    s.dispatch(UiEvent::press("room/outline"));
    tap(&mut s, 1.0, 1.0);
    s.dispatch(UiEvent::press("room/outline"));
    assert!(!s.model().drawing && s.model().wip.is_empty());
    assert!(s.model().params().shape.is_none());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_room_from_a_building_model() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../eulumdat-ifc/tests/fixtures/interior_sample.ifc");
    let Ok(file) = std::fs::read(path) else {
        return;
    };
    let (app, mut s) = designer("preset=2&view=section&em=1&emstd=en1838");
    s.dispatch(UiEvent::new(
        "i/ifc/open",
        EventKind::File {
            token: "t1".into(),
            name: "office.ifc".into(),
            size: file.len() as u64,
        },
    ));
    assert_eq!(
        s.take_effects(),
        vec![Effect::ReadFile {
            token: "t1".to_string()
        }]
    );
    s.give("file:t1", file);
    while s.working() {
        s.poll();
    }
    assert_eq!(fact(&s, "i/ifc/in_room", "luminaires"), "60");
    s.dispatch(UiEvent::press("i/ifc/apply"));
    // the designer took the room itself: nobody else was asked
    assert!(s.take_effects().is_empty());
    let p = s.model().params().clone();
    assert_eq!(
        (p.length.round(), p.width.round(), p.height),
        (20.0, 15.0, 3.0)
    );
    assert_eq!(p.shape.as_ref().map(Vec::len), Some(6));
    assert_eq!(p.fixed.as_ref().map(Vec::len), Some(60));
    // the luminaires hang where the model has them
    let result = s.model().result().unwrap();
    assert_eq!(result.layout.count, 60);
    assert!(has(&s, "fixed/note") && text_of(&s, "fixed/note").contains("60"));
    // the model's exits are points of the emergency planning
    let exits = s.model().emergency.s.points.clone();
    assert_eq!(exits.len(), 2);
    assert!(exits
        .iter()
        .all(|e| e.kind == eulumdat::emergency::EmphasisKind::Exit));
    // the model's photometry is the app's luminaire now
    let luminaire = app.luminaire().expect("a luminaire");
    assert!(
        luminaire.name.starts_with("office · "),
        "{}",
        luminaire.name
    );
    assert!(s.model().query().contains("lfix="));
    // back to the designer's own layout
    s.dispatch(UiEvent::press("fixed/back"));
    assert!(s.model().params().fixed.is_none() && !has(&s, "fixed/note"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn what_the_design_is_handed_on_as() {
    let app = AppCtx::new();
    app.set_luminaire(sample("demo-led-3000k").unwrap());
    let env = Env::new("en").in_app(&app).with_caps(&[CAP_LIGHT_SCENE]);
    let mut s: Session<InteriorDesigner> = Session::open(
        env,
        &link("preset=2&sensor=demo0&em=1&eml=route&emstd=en1838&emr=1,4;9,4~2"),
    );
    let _ = s.take_effects();
    // the report: made when it is asked for, compiled by the shell
    s.dispatch(UiEvent::press("export/report"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Report {
            name: "zonal_design_report.pdf".into(),
            typst: "export/typst".into(),
        }]
    );
    assert!(!s.table().get("export/report").unwrap().enabled);
    match s.resource("export/typst") {
        Some(Resource::Text { text, .. }) => {
            for part in [
                "= Interior Lighting Design Report",
                "[Luminaires], [*24 (6×4)*]",
                "== Illuminance Heatmap",
                "== Presence Sensors",
                "== Emergency Lighting (EN 1838:2013)",
            ] {
                assert!(text.contains(part), "{part}");
            }
        }
        _ => panic!("the report"),
    }
    let root = s.table().root.to_string();
    let done = |ok: bool| {
        UiEvent::new(
            root.clone(),
            EventKind::Data {
                name: "report".into(),
                data: serde_json::json!({ "ok": ok }),
            },
        )
    };
    s.dispatch(done(true));
    assert!(s.table().get("export/report").unwrap().enabled && !has(&s, "export/report_failed"));
    // the emergency lighting alone
    s.dispatch(UiEvent::press("export/em_report"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Report {
            name: "emergency_lighting_en1838.pdf".into(),
            typst: "export/em_typst".into(),
        }]
    );
    match s.resource("export/em_typst") {
        Some(Resource::Text { text, .. }) => {
            assert!(text.contains("= Emergency Lighting Report"));
        }
        _ => panic!("the emergency report"),
    }
    // a shell that could not compile it: said so
    s.dispatch(done(false));
    assert!(has(&s, "export/report_failed"));
    // the link
    s.dispatch(UiEvent::press("export/share"));
    match s.take_effects().as_slice() {
        // (and a passing message says so)
        [Effect::CopyText { text }, Effect::Toast { .. }] => {
            assert!(text.starts_with("https://candelabra.eu/app/#interior?preset=2&l=10.00"));
            assert!(text.contains("&sensor=demo0&") && text.contains("&em=1&eml=route"));
        }
        other => panic!("{other:?}"),
    }
    // the Light scene: the host takes the plan
    s.dispatch(UiEvent::press("export/scene"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::intent(intent::OPEN_LIGHT_SCENE)]
    );
    let plan = s.model().scene_plan().expect("the plan");
    assert_eq!(plan.name, "Classroom 10.0 × 8.0 m");
    assert_eq!(plan.sensors.len(), 9);
    assert!(plan.luminaires.len() > 24 && plan.emergency.is_some());

    // hosted: the host's luminaire and sensors, its own way with the link
    let mut hosted = InteriorDesigner::from_link(&Env::new("en"), &link("preset=2"), true);
    hosted.plan.ldt = Some(sample("demo-led-3000k").unwrap().ldt);
    let mut s = Session::with_model(Env::new("en"), hosted);
    assert_eq!(s.model().result().unwrap().layout.count, 24);
    s.dispatch(UiEvent::press("export/share"));
    assert_eq!(s.take_effects()[0], Effect::intent(intent::COPY_LINK));
    assert_eq!(text_of(&s, "export/share"), "Share Link");
    // (a host's sensor list is asked for the demo sensors)
    s.dispatch(UiEvent::press("s/sensors/demo"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::intent(intent::LOAD_DEMO_SENSORS)]
    );
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s: Session<InteriorDesigner> = Session::open(
            Env::new(lang).in_app(&app),
            &link("preset=2&sensor=demo0&em=1&eml=route&emr=1,4;9,4~2"),
        );
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(
            has(&s, "results") && has(&s, "er/emergency/checks"),
            "{lang}"
        );
    }
}

/// A weighting at the workplane: nothing unless asked for; by a link, or
/// handed over from the spectral weighting; removed again; in the report.
#[test]
fn a_weighting_at_the_workplane() {
    let lamp = || {
        let app = AppCtx::new();
        app.set_luminaire(sample("demo-led-2700k-nir").expect("the demo lamp"));
        app
    };
    // not asked for: nothing
    let app = lamp();
    let s: Session<InteriorDesigner> =
        Session::open(Env::new("en").in_app(&app), &link("preset=2"));
    assert!(!has(&s, "weighting/values") && !has(&s, "weighting/title"));
    assert!(!s.model().query().contains("wplane"));

    // a link names the curve
    let mut s: Session<InteriorDesigner> =
        Session::open(Env::new("en").in_app(&app), &link("preset=2&wplane=nir"));
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
    assert!(has(&s, "weighting/values") && has(&s, "weighting/note"));
    assert_eq!(fact(&s, "weighting/values", "curve"), "nir");
    assert_eq!(fact(&s, "weighting/values", "rows"), "3");
    let total: f64 = fact(&s, "weighting/values", "total").parse().unwrap();
    let achieved: f64 = fact(&s, "results", "achieved").parse().unwrap();
    assert!((total - 3.59e-3 * achieved).abs() < 0.02, "{total}");
    assert!(text_of(&s, "weighting/title").contains("Near infrared"));
    assert!(text_of(&s, "weighting/preset_note").contains("preprint"));
    assert!(s.model().query().contains("wplane=nir"));
    let report = s
        .model()
        .with_design(None, |d| d.report())
        .expect("a report");
    assert!(report.contains("at the workplane (estimate)") && report.contains("preprint"));
    // removed again
    s.dispatch(UiEvent::press("weighting/remove"));
    assert!(!has(&s, "weighting/values") && !s.model().query().contains("wplane"));
    let report = s
        .model()
        .with_design(None, |d| d.report())
        .expect("a report");
    assert!(!report.contains("at the workplane (estimate)"));

    // handed over by the spectral weighting: its button, then the designer
    let app = lamp();
    let mut weighting: Session<crate::screens::weighting::Weighting> =
        Session::open(Env::new("en").in_app(&app), &link("weighting=melanopic"));
    weighting.dispatch(UiEvent::press("room"));
    let effects = weighting.take_effects();
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Navigate { route, link }
            if route == "interior" && link.iter().any(|(k, v)| k == "wplane" && v == "melanopic"))),
        "{effects:?}"
    );
    let s: Session<InteriorDesigner> =
        Session::open(Env::new("en").in_app(&app), &link("preset=2"));
    assert_eq!(fact(&s, "weighting/values", "curve"), "melanopic");
    assert_eq!(fact(&s, "weighting/values", "rows"), "2");
    // (taken: the next designer starts without it)
    assert!(app.read(|a| a.weigh_at_workplane.is_none()));

    // a spectrum that ends at 780 nm: unknown for the near infrared
    let (_app, s) = designer("preset=2&wplane=nir");
    assert!(has(&s, "weighting/unknown") && !has(&s, "weighting/values"));
    assert!(text_of(&s, "weighting/unknown").contains("780"));

    // every language
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let app = lamp();
        let s: Session<InteriorDesigner> = Session::open(
            Env::new(lang).in_app(&app),
            &link("preset=2&wplane=melanopic"),
        );
        assert!(has(&s, "weighting/values"), "{lang}");
        assert!(s.table().problems().is_empty(), "{lang}");
    }
}

/// A maintenance factor of one's own travels in the link (`mf`), and the
/// loss factors moved by hand are kept as one.
#[test]
fn a_maintenance_factor_of_ones_own_in_the_link() {
    let (_app, s) = designer("mf=0.8");
    assert_eq!(text_of(&s, "llf/total"), "0.800");
    assert!(
        s.model().query().contains("mf=0.800"),
        "{}",
        s.model().query()
    );
    // the preset's factors: no key
    let (_app, plain) = designer("");
    assert!(!plain.model().query().contains("mf="));
    // the illuminance follows the factor
    let with = |mf: &str| {
        let (_app, s) = designer(&format!("mode=count&count=12&mf={mf}"));
        s.model().result().expect("a design").achieved_illuminance
    };
    let ratio = with("0.8") / with("0.4");
    assert!((ratio - 2.0).abs() < 1e-6, "{ratio}");
}
