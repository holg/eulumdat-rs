//! The sensors' comparison driven like a renderer drives it, on the demo
//! sensors: a pair from a link, every view, the conditions, files, the
//! room check, the report and the link.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::sensors::demo_sensor_sources;
use crate::ui::node::{ChoiceProps, Kind, TableProps};
use crate::ui::{EventKind, Session, UiEvent, Value};

fn pairs(link: &[(&str, &str)]) -> LinkPairs {
    link.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn open_in(app: &AppCtx, link: &[(&str, &str)]) -> Session<SensorCompare> {
    let mut env = Env::new("en").in_app(app);
    env.today = "2026-12-02".into();
    Session::open(env, &pairs(link))
}

fn open(link: &[(&str, &str)]) -> Session<SensorCompare> {
    open_in(&AppCtx::new(), link)
}

fn name(index: usize) -> String {
    demo_sensor_name(index).unwrap().to_string()
}

fn table(s: &Session<SensorCompare>, id: &str) -> TableProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("a table"),
    }
}

fn cells(s: &Session<SensorCompare>, id: &str) -> Vec<Vec<String>> {
    table(s, id).rows.into_iter().map(|r| r.cells).collect()
}

fn svg(s: &Session<SensorCompare>) -> String {
    match s.resource("diagram") {
        Some(Resource::Text { text, .. }) => text,
        _ => String::new(),
    }
}

fn choose(s: &mut Session<SensorCompare>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

fn options(s: &Session<SensorCompare>, id: &str) -> Vec<String> {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, .. }) => {
            options.iter().map(|o| o.key.clone()).collect()
        }
        _ => panic!("a choice"),
    }
}

#[test]
fn without_two_sensors_it_says_so_and_offers_the_demo_ones() {
    let mut s = open(&[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("need_two").is_some() && s.table().get("numbers").is_none());
    s.dispatch(UiEvent::press("demo"));
    assert_eq!(s.env().app.read(|a| a.sensors.len()), 6);
    assert_eq!(s.take_effects(), []);
    // the first and the second of the list, until the user picks
    assert_eq!(s.model().a, Some(name(0)));
    assert_eq!(s.model().b, Some(name(1)));
    assert!(s.table().get("need_two").is_none());
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert_eq!(options(&s, "a").len(), 6);
    // both are sensor LDTs: no planning shapes to offer
    assert!(s.table().get("planning").is_none());
    assert!(svg(&s).starts_with("<svg"));
}

#[test]
fn a_pair_from_a_link() {
    let app = AppCtx::new();
    let s = open_in(
        &app,
        &[
            ("sa", "demo0"),
            ("sb", "demo2"),
            ("smount", "3.5"),
            ("swp", "0.75"),
            ("scplane", "30"),
            ("sview", "polar"),
        ],
    );
    // the demo sensors a link names are at hand
    assert_eq!(app.read(|a| a.sensors.len()), 6);
    let m = s.model();
    assert_eq!((m.a.clone(), m.b.clone()), (Some(name(0)), Some(name(2))));
    assert_eq!(
        (m.view, m.mount, m.workplane, m.c_plane),
        (View::Polar, 3.5, 0.75, 30.0)
    );
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // one of them is SensXML: the planning shapes are offered
    assert!(s.table().get("planning").is_some());
    let comparison = m.comparison().expect("the numbers");
    assert_eq!(cells(&s, "numbers").len(), comparison.rows.len());
    assert!(comparison.rows.len() >= 2);
    // polar: the volumes of a motion type both have, named in the picture
    assert!(!options(&s, "motion").is_empty());
    let picture = svg(&s);
    assert!(picture.starts_with("<svg") && picture.contains("Demo"));
    // the link gives the same state back
    let link = s.link();
    assert!(
        link.contains(&("sa".to_string(), "demo0".to_string())),
        "{link:?}"
    );
    assert!(link.contains(&("sview".to_string(), "polar".to_string())));
    let again: Session<SensorCompare> = Session::open(Env::new("en").in_app(&app), &link);
    let n = again.model();
    assert_eq!((n.a.clone(), n.b.clone()), (m.a.clone(), m.b.clone()));
    assert_eq!(
        (n.view, n.mount, n.workplane, n.c_plane),
        (View::Polar, 3.5, 0.75, 30.0)
    );
    // what is no number or out of range is held to what the controls take
    let odd = open(&[("smount", "99"), ("swp", "x"), ("scplane", "-30")]);
    assert_eq!(
        (
            odd.model().mount,
            odd.model().workplane,
            odd.model().c_plane
        ),
        (20.0, 0.8, 330.0)
    );
}

#[test]
fn every_view_draws_in_every_language() {
    let app = AppCtx::new();
    for lang in ["en", "de", "zh"] {
        let mut s: Session<SensorCompare> = Session::open(
            Env::new(lang).in_app(&app),
            &pairs(&[("sa", "demo0"), ("sb", "demo2")]),
        );
        for view in View::ALL {
            choose(&mut s, "view", view.id());
            assert_eq!(s.model().view, view);
            assert_eq!(
                s.table().problems(),
                Vec::<String>::new(),
                "{lang} {view:?}"
            );
            if view == View::Room {
                assert!(s.table().get("diagram").is_none());
                assert_eq!(cells(&s, "room").len(), 6, "{lang}");
            } else {
                assert!(svg(&s).starts_with("<svg"), "{lang} {view:?}");
                assert!(s.table().get("room").is_none());
            }
            // only the views with a cut have the C-plane, only the angular
            // ones the motion type
            assert_eq!(s.table().get("cplane").is_some(), view.cut());
            assert_eq!(
                s.table().get("motion").is_some(),
                matches!(view, View::Polar | View::Cartesian)
            );
        }
    }
}

#[test]
fn the_conditions_change_the_numbers_and_the_pictures() {
    let mut s = open(&[("sa", "demo0"), ("sb", "demo1")]);
    let before = (cells(&s, "numbers"), svg(&s));
    s.dispatch(UiEvent::change("mount", Value::Num(4.5)));
    assert_eq!(s.model().mount, 4.5);
    let after = (cells(&s, "numbers"), svg(&s));
    assert_ne!(before.0, after.0);
    assert_ne!(before.1, after.1);
    // the workplane moves the plane of seated presence only
    s.dispatch(UiEvent::change("workplane", Value::Text("1,2".into())));
    assert_eq!(s.model().workplane, 1.2);
    let rows = s.model().comparison().unwrap().rows.clone();
    for row in &rows {
        let plane = if row.motion == Motion::Presence {
            1.2
        } else {
            0.0
        };
        assert_eq!(row.plane, plane, "{:?}", row.motion);
    }
    // the cut turns on the plan without new numbers
    let numbers = cells(&s, "numbers");
    let plan = svg(&s);
    s.dispatch(UiEvent::change("cplane", Value::Num(90.0)));
    assert_eq!(s.model().c_plane, 90.0);
    assert_eq!(cells(&s, "numbers"), numbers);
    assert_ne!(svg(&s), plan);
    // the range over height: its bounds redraw it
    choose(&mut s, "view", "height");
    let chart = svg(&s);
    s.dispatch(UiEvent::change("h_max", Value::Num(8.0)));
    assert_eq!(s.model().h_max, 8.0);
    assert_ne!(svg(&s), chart);
    // a sensor far above its volume's end: said, not shown as 0 m
    s.dispatch(UiEvent::change("mount", Value::Num(15.0)));
    let text = cells(&s, "numbers").concat().join(" ");
    assert!(text.contains("not detected"), "{text}");
}

#[test]
fn the_planning_shapes_of_a_sensxml_file() {
    let mut s = open(&[("sa", "demo2"), ("sb", "demo3")]);
    assert!(s.table().get("planning").is_some());
    let measured = cells(&s, "numbers");
    s.dispatch(UiEvent::change("planning", Value::Bool(true)));
    assert!(s.model().planning);
    assert_ne!(cells(&s, "numbers"), measured);
}

#[test]
fn swap_pick_and_a_list_that_changes() {
    let app = AppCtx::new();
    let mut s = open_in(&app, &[("sa", "demo0"), ("sb", "demo2")]);
    s.dispatch(UiEvent::press("swap"));
    assert_eq!(
        (s.model().a.clone(), s.model().b.clone()),
        (Some(name(2)), Some(name(0)))
    );
    choose(&mut s, "b", &name(4));
    assert_eq!(s.model().b, Some(name(4)));
    // asked to compare with one that is listed: it is B, unless it is A
    s.update(|m, _| m.pick(name(5)));
    assert_eq!(s.model().b, Some(name(5)));
    s.update(|m, _| m.pick(name(2)));
    assert_eq!(
        (s.model().a.clone(), s.model().b.clone()),
        (Some(name(2)), Some(name(5)))
    );
    // a pair asked for
    s.update(|m, _| m.pair(name(1), name(3)));
    assert_eq!(
        (s.model().a.clone(), s.model().b.clone()),
        (Some(name(1)), Some(name(3)))
    );
    // one asked for before it is listed waits for it
    s.update(|m, _| m.pick("later.ldt"));
    assert_eq!(s.model().b, Some(name(3)));
    let (_, bytes) = demo_sensor_sources()[0];
    app.open_file("later.ldt", bytes).unwrap();
    s.poll();
    assert_eq!(s.model().b, Some("later.ldt".to_string()));
    // a compared sensor that leaves the list: the first ones take its place
    app.update(|a| {
        a.sensors
            .retain(|e| e.name != name(1) && e.name != "later.ldt")
    });
    s.poll();
    let listed = app.read(|a| a.sensors.iter().map(|e| e.name.clone()).collect::<Vec<_>>());
    assert_eq!(s.model().a, listed.first().cloned());
    assert_eq!(s.model().b, listed.get(1).cloned());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

fn pick_file(s: &mut Session<SensorCompare>, node: &str, name: &str, token: &str) {
    s.dispatch(UiEvent::new(
        node,
        EventKind::File {
            token: token.into(),
            name: name.into(),
            size: 10,
        },
    ));
}

#[test]
fn a_file_joins_the_sensors_and_is_compared() {
    let app = AppCtx::new();
    let mut s = open_in(&app, &[("sa", "demo0"), ("sb", "demo2")]);
    pick_file(&mut s, "open", "mine.ldt", "t1");
    assert_eq!(s.take_effects(), [Effect::ReadFile { token: "t1".into() }]);
    let (_, bytes) = demo_sensor_sources()[1];
    s.give("file:t1", bytes.to_vec());
    assert_eq!(app.read(|a| a.sensors[0].name.clone()), "mine.ldt");
    assert_eq!(
        (s.model().a.clone(), s.model().b.clone()),
        (Some(name(0)), Some("mine.ldt".to_string()))
    );
    // a file of our own travels in no link
    assert!(!s.table().get("share").unwrap().enabled);
    assert!(s.table().get("link_note").is_some());
    // dropped on the screen: the same way; what cannot be read says so
    pick_file(&mut s, "root", "broken.xml", "t2");
    s.give("file:t2", b"<SensXML><nothing".to_vec());
    assert!(
        matches!(&s.table().get("error").unwrap().kind, Kind::Notice(n) if n.text.contains("broken.xml"))
    );
    assert_eq!(s.model().b, Some("mine.ldt".to_string()));
    pick_file(&mut s, "root", "gone.ldt", "t3");
    s.give("file:t3", Vec::new());
    assert!(
        matches!(&s.table().get("error").unwrap().kind, Kind::Notice(n) if n.text.contains("gone.ldt"))
    );
}

#[test]
fn a_host_brings_the_sensors_and_opens_files_its_own_way() {
    let mut s = Session::with_model(Env::new("en"), SensorCompare::hosted());
    assert!(s.table().get("need_two").is_some());
    assert!(s.table().get("heading").is_some());
    s.update(|m, _| m.sensors = demo_sensors());
    assert_eq!(s.model().a, Some(name(0)));
    assert!(s.table().get("numbers").is_some());
    // the app's state is not this screen's then
    assert_eq!(s.env().app.read(|a| a.sensors.len()), 0);
    pick_file(&mut s, "open", "product.gldf", "t7");
    let effects = s.take_effects();
    assert!(
        matches!(&effects[..], [Effect::Intent { name, arg }]
            if name == intent::OPEN_FILE && arg["token"] == "t7" && arg["name"] == "product.gldf"),
        "{effects:?}"
    );
    // the link is the host's to copy (its own address)
    s.dispatch(UiEvent::press("share"));
    let effects = s.take_effects();
    assert!(
        matches!(&effects[..], [Effect::Intent { name, arg }, Effect::Toast { .. }]
            if name == intent::COPY_LINK
                && arg["hash"].as_str().is_some_and(|h| h.starts_with("#tab=compare&cmpkind=sensors&sa=demo0&sb=demo1"))),
        "{effects:?}"
    );
    // the demo sensors: shown at once, the host is asked to keep them
    let mut empty = Session::with_model(Env::new("en"), SensorCompare::hosted());
    empty.dispatch(UiEvent::press("demo"));
    assert_eq!(empty.model().sensors.len(), 6);
    assert!(
        matches!(&empty.take_effects()[..], [Effect::Intent { name, .. }] if name == intent::LOAD_DEMO_SENSORS)
    );
}

#[test]
fn the_room_check() {
    // the corridor detector has no seated presence: said, not counted
    let none = open(&[("sa", "demo0"), ("sb", "demo1"), ("sview", "room")]);
    let (a, b) = none.model().room().expect("the check");
    assert!(a.is_some() && b.is_none());
    let rows = cells(&none, "room");
    assert!(rows.iter().all(|r| r[2] == "not detected"), "{rows:?}");
    assert_eq!(
        none.table()
            .get("room")
            .unwrap()
            .facts
            .get("better")
            .map(String::as_str),
        Some("")
    );

    let mut s = open(&[("sa", "demo0"), ("sb", "demo2"), ("sview", "room")]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let (a, b) = s.model().room().expect("the check");
    let (a, b) = (a.expect("A detects presence"), b.expect("B too"));
    assert!(a.count >= 1 && b.count >= 1);
    assert!(a.covered >= 0.95 || !a.reached);
    let rows = cells(&s, "room");
    assert!(rows[0][1].starts_with(&a.count.to_string()), "{rows:?}");
    assert!(rows[0][2].starts_with(&b.count.to_string()));
    // no price: no cost
    assert_eq!(rows[5][1], "–");
    s.dispatch(UiEvent::change("price", Value::Text("120".into())));
    assert_eq!(s.model().price, Some(120.0));
    let rows = cells(&s, "room");
    assert_eq!(rows[5][1], format!("{}", 120 * a.count));
    assert_eq!(rows[5][2], format!("{}", 120 * b.count));
    // the one that needs fewer is marked
    let better = match a.count.cmp(&b.count) {
        std::cmp::Ordering::Less => "a",
        std::cmp::Ordering::Greater => "b",
        std::cmp::Ordering::Equal => "",
    };
    assert_eq!(
        s.table()
            .get("room")
            .unwrap()
            .facts
            .get("better")
            .map(String::as_str),
        Some(better)
    );
    // a larger room needs more of them
    s.dispatch(UiEvent::change("room_l", Value::Num(30.0)));
    s.dispatch(UiEvent::change("room_w", Value::Num(20.0)));
    let (larger, _) = s.model().room().unwrap();
    assert!(larger.unwrap().count > a.count);
    // planned for walking across: another check
    choose(&mut s, "room_motion", "tangential");
    assert_eq!(s.model().room_motion, Motion::Tangential);
    choose(&mut s, "control", OccupancyControl::ALL[1].key());
    assert_eq!(s.model().control, OccupancyControl::ALL[1]);
    choose(&mut s, "space", SpaceType::ALL[2].key());
    assert_eq!(s.model().space, SpaceType::ALL[2]);
    // an empty price is no price again
    s.dispatch(UiEvent::change("price", Value::Text(String::new())));
    assert_eq!(s.model().price, None);
}

#[test]
fn the_report_and_the_link() {
    let mut s = open(&[("sa", "demo0"), ("sb", "demo2"), ("smount", "3")]);
    s.dispatch(UiEvent::press("report"));
    assert_eq!(
        s.take_effects(),
        [Effect::Report {
            name: "sensor_comparison.pdf".into(),
            typst: "typst".into()
        }]
    );
    assert!(s.model().report_busy && !s.table().get("report").unwrap().enabled);
    let Some(Resource::Text { text: source, .. }) = s.resource("typst") else {
        panic!("the report's source")
    };
    assert!(
        source.len() > 2000 && source.contains("2026-12-02"),
        "{}",
        source.len()
    );
    assert!(source.contains("ceiling presence detector"));
    s.dispatch(UiEvent::new(
        "root",
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": true}),
        },
    ));
    assert!(!s.model().report_busy && s.table().get("report").unwrap().enabled);
    // a link to the same comparison, to paste
    s.dispatch(UiEvent::press("share"));
    let effects = s.take_effects();
    let [Effect::CopyText { text }, Effect::Toast { .. }] = &effects[..] else {
        panic!("{effects:?}")
    };
    assert!(
        text.ends_with("#tab=compare&cmpkind=sensors&sa=demo0&sb=demo2&smount=3.0&swp=0.80&scplane=0&sview=plan"),
        "{text}"
    );
    assert!(s.table().get("link_note").is_none());
}
