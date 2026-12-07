//! The sensor planning fragments driven like a renderer drives them: a
//! designer's room, the placement, a sensor moved by hand, the app's
//! sensor followed, an open area, the results.

use crate::app::CandelabraExt;
use eulumdat::zonal::RoomPreset;

use super::*;
use crate::app::AppCtx;
use crate::sensors::demo_sensor_name;
use crate::ui::node::{ChoiceProps, Kind, NumberProps, TableProps};
use crate::ui::{Effect, Session, UiEvent, Value};

/// The landing page's classroom: 10 × 8 × 3 m, workplane 0.8 m, four
/// luminaires of 180 W.
fn classroom() -> Site {
    Site {
        length: 10.0,
        width: 8.0,
        mount: 3.0,
        workplane: 0.8,
        outline: None,
        luminaires: Arc::new(vec![(2.5, 2.0), (7.5, 2.0), (2.5, 6.0), (7.5, 6.0)]),
        power_w: 720.0,
    }
}

fn hosted(settings: Settings, site: Site) -> Session<SensorPlanning> {
    let mut model = SensorPlanning::hosted(settings);
    model.sensors = demo_sensors();
    model.site = Some(site);
    Session::with_model(Env::new("en"), model)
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
        _ => panic!("{id}: no text"),
    }
}

fn options<S: Screen>(s: &Session<S>, id: &str) -> (String, Vec<String>) {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("{id}: a choice"),
    }
}

fn number<S: Screen>(s: &Session<S>, id: &str) -> NumberProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Number(n) => n.clone(),
        _ => panic!("{id}: a number"),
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

#[test]
fn a_designers_room_is_planned() {
    let mut s = hosted(Settings::indoor(RoomPreset::Classroom), classroom());
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let demo = demo_sensor_name(0).unwrap();
    // the newest sensor is the one in use until one is chosen
    assert_eq!(s.model().current(), Some(demo));
    assert_eq!(options(&s, "sensors/sensor").0, format!("s:{demo}"));
    assert_eq!(options(&s, "sensors/sensor").1[0], "-");
    // 3 × 3 detect 98 % of seated presence; presence control saves 11 %
    let plan = s.model().plan().expect("a plan").clone();
    assert_eq!(plan.cov.positions.len(), 9);
    assert_eq!(
        (
            fact(&s, "sensors/auto", "nx"),
            fact(&s, "sensors/auto", "ny")
        ),
        ("3".to_string(), "3".to_string())
    );
    assert!(text_of(&s, "sensors/auto").starts_with("9 sensors (3 × 3)"));
    assert_eq!(format!("{:.0}", plan.planned_coverage() * 100.0), "98");
    let energy = s.model().energy().expect("an estimate");
    assert_eq!(format!("{:.0}", energy.saving_pct()), "11");
    assert_eq!(energy.power_w, 720.0);
    for id in [
        "sensors/intro",
        "sensors/placement",
        "sensors/motion",
        "sensors/show_all",
        "sensors/margin",
        "sensors/mounting",
        "sensors/control",
        "sensors/space",
        "sensors/hold",
        "sensors/hours",
    ] {
        assert!(has(&s, id), "{id}");
    }
    // (an LDT has no planning shapes; the sensors' height is the room's)
    assert!(!has(&s, "sensors/planning") && !has(&s, "sensors/height"));
    assert!(text_of(&s, "sensors/mounting").contains("3.00"));
    assert_eq!(options(&s, "sensors/motion").0, "presence");
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .starts_with("sensor=demo0&splace=auto&smargin=0.50&smotion=presence"));
    // a host keeps the settings in its own link
    assert!(s.link().is_empty());

    // a grid of the planner's
    let rev = s.model().plan_rev();
    choose(&mut s, "sensors/placement", "grid");
    assert!(has(&s, "sensors/nx") && has(&s, "sensors/orientation") && !has(&s, "sensors/auto"));
    s.dispatch(UiEvent::change("sensors/nx", Value::Num(2.0)));
    s.dispatch(UiEvent::change("sensors/ny", Value::Num(1.0)));
    let plan = s.model().plan().unwrap().clone();
    assert_eq!(
        (plan.cov.positions.len(), plan.move_key.as_str()),
        (2, "grid:2")
    );
    assert!(s.model().plan_rev() > rev);
    // too few: the conditions are not met, nothing is credited
    assert!(!s.model().energy().unwrap().fo.credited);
    // a sensor moved by hand on the designer's plan
    s.update(|m, _| m.moved(0, 1.0, 1.25));
    let moved = s.model().plan().unwrap().clone();
    assert_eq!(
        (moved.cov.positions[0].x, moved.cov.positions[0].y),
        (1.0, 1.25)
    );
    assert_eq!(moved.moved, 1);
    assert!(s
        .model()
        .link_query()
        .unwrap()
        .ends_with("smove=grid:2~0:1.00:1.25"));
    // turned by a quarter
    choose(&mut s, "sensors/orientation", "90");
    assert!(s
        .model()
        .plan()
        .unwrap()
        .cov
        .positions
        .iter()
        .all(|p| p.rotation_deg == 90.0));
    // what it is planned for, the margin, the hours
    choose(&mut s, "sensors/motion", "tangential");
    assert_eq!(s.model().plan().unwrap().motion, Motion::Tangential);
    s.dispatch(UiEvent::change("sensors/margin", Value::Num(9.0)));
    assert_eq!(s.model().s.margin, 5.0);
    s.dispatch(UiEvent::change("sensors/hours", Value::Num(4000.0)));
    assert_eq!(s.model().energy().unwrap().hours, 4000.0);
    choose(&mut s, "sensors/control", "manual_on_off");
    assert!(!s.model().energy().unwrap().uses_detection);
    // no sensors here: no plan, and the link keeps that choice
    choose(&mut s, "sensors/sensor", "-");
    assert!(s.model().plan().is_none() && s.model().energy().is_none());
    assert!(!has(&s, "sensors/placement"));
    assert_eq!(s.model().link_query().as_deref(), Some("sensor=none"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn the_apps_sensor_is_followed_until_one_is_chosen() {
    let mut s = hosted(Settings::indoor(RoomPreset::Corridor), classroom());
    let (first, third) = (demo_sensor_name(0).unwrap(), demo_sensor_name(2).unwrap());
    assert_eq!(s.model().current(), Some(first));
    // the sensor the app shows
    s.update(|m, _| m.shown = Some(third.to_string()));
    assert_eq!(s.model().current(), Some(third));
    assert_eq!(s.model().plan().unwrap().name, third);
    // (a SensXML sensor: its planning shapes can be used)
    assert!(has(&s, "sensors/planning"));
    // one chosen here stays, whatever the app shows
    choose(&mut s, "sensors/sensor", &format!("s:{first}"));
    s.update(|m, _| m.shown = Some(third.to_string()));
    assert_eq!(s.model().current(), Some(first));
    assert!(!s.model().s.follow);
    // a sensor that left the list is no longer in use
    s.update(|m, _| m.sensors.retain(|e| e.name != first));
    assert_eq!(s.model().current(), None);
    assert!(s.model().plan().is_none());
}

#[test]
fn the_demo_sensors_are_asked_for() {
    let mut model = SensorPlanning::hosted(Settings::indoor(RoomPreset::Classroom));
    model.site = Some(classroom());
    let mut s = Session::with_model(Env::new("en"), model);
    assert!(has(&s, "sensors/no_files") && has(&s, "sensors/demo"));
    assert!(s.model().plan().is_none() && s.model().link_query().is_none());
    s.dispatch(UiEvent::press("sensors/demo"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::intent(intent::LOAD_DEMO_SENSORS)]
    );
    // the host's list then has them, and the first one is in use
    s.update(|m, _| m.sensors = demo_sensors());
    assert_eq!(s.model().current(), demo_sensor_name(0));
    assert!(s.model().plan().is_some() && !has(&s, "sensors/demo"));
}

#[test]
fn an_open_area_has_a_sensor_on_every_pole() {
    let site = Site {
        length: 60.0,
        width: 40.0,
        mount: 4.0,
        workplane: 0.0,
        outline: Some(Arc::new(vec![
            (0.0, 0.0),
            (60.0, 0.0),
            (60.0, 40.0),
            (0.0, 40.0),
        ])),
        luminaires: Arc::new(vec![(10.0, 10.0), (30.0, 10.0), (50.0, 10.0)]),
        power_w: 0.0,
    };
    let mut s = hosted(Settings::outdoor(), site);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let plan = s.model().plan().unwrap().clone();
    assert_eq!(plan.cov.positions.len(), 3);
    assert_eq!(plan.move_key, "lum:3");
    assert_eq!(
        (plan.cov.positions[1].x, plan.cov.positions[1].y),
        (30.0, 10.0)
    );
    assert_eq!(options(&s, "sensors/placement").0, "lum");
    // no walls, no energy estimate; the sensors' height is the planner's
    assert!(s.model().energy().is_none());
    for id in [
        "sensors/margin",
        "sensors/control",
        "sensors/hours",
        "sensors/mounting",
    ] {
        assert!(!has(&s, id), "{id}");
    }
    assert_eq!(number(&s, "sensors/height").value, 4.0);
    s.dispatch(UiEvent::change("sensors/height", Value::Num(6.0)));
    assert_eq!(s.model().site.as_ref().unwrap().mount, 6.0);
    assert_eq!(s.model().plan().unwrap().cov.room.mount_height, 6.0);
    // the fewest that detect the area: only cells of the outline count
    choose(&mut s, "sensors/placement", "auto");
    let auto = s.model().plan().unwrap().clone();
    assert!(auto.cov.positions.len() > 3);
    assert!(!s.model().link_query().unwrap().contains("smargin"));
}

#[test]
fn by_itself_it_plans_a_links_room_with_the_apps_sensors() {
    let app = AppCtx::new();
    let link: LinkPairs = [
        ("preset", "2"),
        ("l", "10"),
        ("w", "8"),
        ("h", "3"),
        ("sensor", "demo0"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .to_vec();
    let s: Session<SensorPlanning> = Session::open(Env::new("en").in_app(&app), &link);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // (a link's demo sensor brings the demo sensors into the app)
    assert!(app.read(|a| a.sensors.len()) >= 4);
    assert_eq!(s.model().current(), demo_sensor_name(0));
    assert_eq!(s.model().plan().unwrap().cov.positions.len(), 9);
    let pairs = s.link();
    assert!(pairs.contains(&("sensor".to_string(), "demo0".to_string())));
    assert!(pairs.contains(&("splace".to_string(), "auto".to_string())));
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s: Session<SensorPlanning> = Session::open(Env::new(lang).in_app(&app), &link);
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(has(&s, "sensors/auto"), "{lang}");
    }
}

#[test]
fn the_results_of_a_plan() {
    let planning = hosted(Settings::indoor(RoomPreset::Classroom), classroom());
    let results = |outdoor: bool, lang: &str| {
        Session::with_model(
            Env::new(lang),
            SensorPlanResults {
                plan: planning.model().plan().cloned(),
                energy: (!outdoor).then(|| planning.model().energy()).flatten(),
                show_all: false,
                outdoor,
            },
        )
    };
    let s = results(false, "en");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // what is detected, per motion type; the planned one is marked
    let coverage = table(&s, "sensors/coverage");
    assert_eq!(coverage.columns.len(), 5);
    assert_eq!(coverage.rows.len(), 3);
    let planned = coverage.rows.iter().find(|r| r.key == "presence").unwrap();
    assert!(planned.cells[0].ends_with('●') && planned.tone == Tone::Accent);
    assert!(planned.cells[1].starts_with("workplane 0.80"));
    assert!(planned.cells[2].ends_with(" %") && planned.cells[4].ends_with(" m"));
    assert_eq!(fact(&s, "sensors/coverage", "sensors"), "9");
    assert_eq!(fact(&s, "sensors/coverage", "planned"), "presence");
    let covered: f64 = fact(&s, "sensors/coverage", "covered").parse().unwrap();
    assert!((covered - 98.0).abs() < 0.6, "{covered}");
    assert!(text_of(&s, "sensors/summary").starts_with("9 sensors"));
    // the estimate with its conditions
    let energy = table(&s, "sensors/energy");
    assert_eq!(energy.rows.len(), 3);
    let saving: f64 = fact(&s, "sensors/energy", "saving").parse().unwrap();
    assert!((saving - 11.0).abs() < 0.6, "{saving}");
    assert_eq!(fact(&s, "sensors/energy", "credited"), "true");
    for id in [
        "sensors/cond_hold",
        "sensors/cond_group",
        "sensors/cond_coverage",
    ] {
        assert!(text_of(&s, id).starts_with('✓'), "{id}");
    }
    assert!(!has(&s, "sensors/not_credited") && has(&s, "sensors/method"));
    // the legend of the designer's drawing
    match s.resource("sensors/legend") {
        Some(Resource::Text { mime, text }) => {
            assert_eq!(mime, "image/svg+xml");
            assert!(text.contains("not detected") && text.contains("evaluated area"));
        }
        _ => panic!("the legend"),
    }
    // outdoors every plane is the ground, and nothing is estimated
    let outdoor = results(true, "en");
    assert!(table(&outdoor, "sensors/coverage").rows[0].cells[1].starts_with("ground"));
    assert!(!has(&outdoor, "sensors/energy"));
    // without a plan there is nothing to show
    let empty = Session::with_model(Env::new("en"), SensorPlanResults::default());
    assert_eq!(empty.table().problems(), Vec::<String>::new());
    assert!(!has(&empty, "sensors"));
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s = results(false, lang);
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert_eq!(table(&s, "sensors/coverage").rows.len(), 3, "{lang}");
    }
}
