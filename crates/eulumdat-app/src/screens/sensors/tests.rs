//! The Sensors screen driven like a renderer drives it, on the demo
//! sensors.

use super::*;
use crate::app::CandelabraExt;
use crate::ui::{Kind, Session, UiEvent, Value};

fn open(link: &[(&str, &str)]) -> Session<SensorScreen> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut env = Env::new("en");
    env.today = "2026-12-02".into();
    Session::open(env, &link)
}

fn change(s: &mut Session<SensorScreen>, node: &str, value: Value) {
    s.dispatch(UiEvent::change(node, value));
}

fn text(v: &str) -> Value {
    Value::Text(v.into())
}

fn table(s: &Session<SensorScreen>) -> Vec<Vec<String>> {
    match &s.table().get("ranges").expect("the table").kind {
        Kind::Table(t) => t.rows.iter().map(|r| r.cells.clone()).collect(),
        _ => panic!(),
    }
}

fn svg(s: &Session<SensorScreen>) -> String {
    match s.resource("diagram") {
        Some(Resource::Text { text, .. }) => text,
        _ => String::new(),
    }
}

#[test]
fn without_a_sensor_it_says_so() {
    let mut s = open(&[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("none").is_some() && s.table().get("ranges").is_none());
    assert!(!s.table().get("report").is_none_or(|n| n.enabled));
    // the demo sensors: they join the app's sensors and are shown at once
    s.dispatch(UiEvent::press("demo"));
    assert_eq!(s.model().sensors.len(), 6);
    assert_eq!(s.env().app.read(|a| a.sensors.len()), 6);
    assert_eq!(s.take_effects(), []);
    assert!(s.table().get("ranges").is_some());
    // again: none twice
    s.dispatch(UiEvent::press("demo"));
    assert_eq!(s.model().sensors.len(), 6);
    assert_eq!(s.env().app.read(|a| a.sensors.len()), 6);
}

#[test]
fn a_host_brings_the_sensors_and_is_told_of_the_demo_ones() {
    let mut s = Session::with_model(Env::new("en"), SensorScreen::hosted());
    assert!(s.table().get("none").is_some());
    s.dispatch(UiEvent::press("demo"));
    // shown at once; the host is asked to keep them (the app's state is
    // not this screen's then)
    assert_eq!(s.model().sensors.len(), 6);
    assert!(
        matches!(&s.take_effects()[..], [Effect::Intent { name, .. }] if name == intent::LOAD_DEMO_SENSORS)
    );
    assert_eq!(s.env().app.read(|a| a.sensors.len()), 0);
    // what the host brings stays through a refresh
    s.update(|m, _| m.height = 3.0);
    assert_eq!(s.model().sensors.len(), 6);
}

#[test]
fn the_apps_luminaire_can_be_looked_at_as_a_sensor() {
    let app = crate::app::AppCtx::new();
    let mut s: Session<SensorScreen> = Session::open(Env::new("en").in_app(&app), &Vec::new());
    assert!(s.model().loaded_file.is_none());
    // a sensor file opened by another tool joins the list
    app.open_file(
        "ceiling.ldt",
        include_bytes!("../../../demo/demo_ceiling_360.ldt"),
    )
    .unwrap();
    s.poll();
    assert_eq!(s.model().sensors.len(), 1);
    // and the luminaire in work is at hand
    app.set_luminaire(crate::screens::luminaire::sample("projector").unwrap());
    s.poll();
    assert_eq!(
        s.model().loaded_file.as_ref().map(|f| f.0.as_str()),
        Some("projector.ldt")
    );
    assert!(s.model().luminaire.is_some());
}

#[test]
fn a_sensor_ldt_in_every_view_and_language() {
    for lang in ["en", "de", "zh", "fr", "es", "it", "ru", "pt-BR"] {
        let mut env = Env::new(lang);
        env.today = "2026-12-02".into();
        let mut s = Session::<SensorScreen>::open(env, &vec![("sensor".into(), "demo".into())]);
        for view in ["plan", "polar", "cartesian", "heatmap", "3d"] {
            change(&mut s, "view", text(view));
            assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang} {view}");
            let picture = svg(&s);
            assert!(
                picture.starts_with("<svg") && picture.len() > 500,
                "{lang} {view}: {}",
                &picture[..picture.len().min(80)]
            );
        }
    }
}

#[test]
fn ranges_at_the_reference_height() {
    // the ceiling demo sensor at 2.0 m below it (pinned by the core's tests:
    // walking across reaches furthest, then towards, then seated)
    let s = open(&[("sensor", "demo")]);
    let rows = table(&s);
    assert_eq!(rows.len(), 3);
    let metres = |cell: &str| cell.trim_end_matches(" m").parse::<f64>().unwrap();
    let (tangential, radial, presence) = (
        metres(&rows[0][1]),
        metres(&rows[1][1]),
        metres(&rows[2][1]),
    );
    assert!(
        tangential > radial && radial > presence && presence > 0.5,
        "{rows:?}"
    );
    // a sensor LDT has no quality column, a SensXML file has
    assert_eq!(rows[0].len(), 4);
    let mut s = s;
    change(&mut s, "source", text("Demo · ceiling detector (SensXML)"));
    let rows = table(&s);
    assert_eq!(rows[0].len(), 5);
    assert!(!rows[0][4].is_empty());
    assert_eq!(
        s.model().current().unwrap().name,
        "Demo · ceiling detector (SensXML)"
    );
}

#[test]
fn height_planes_and_the_plan() {
    let mut s = open(&[("sensor", "demo")]);
    let before = (table(&s), svg(&s));
    change(&mut s, "height", Value::Num(3.04));
    assert_eq!(s.model().height, 3.0);
    assert_ne!(table(&s), before.0);
    assert_ne!(svg(&s), before.1);
    // far below the sensor nothing is detected: no plan, and the table says
    // where the volume ends
    let Kind::Number(height) = &s.table().get("height").unwrap().kind else {
        panic!()
    };
    let deepest = height.max.unwrap();
    change(&mut s, "height", Value::Num(deepest));
    assert!(s.table().get("nothing").is_some() && s.table().get("diagram").is_none());
    assert!(table(&s)[0][1].contains("m"), "{:?}", table(&s)[0]);
    change(&mut s, "height", Value::Num(2.0));

    // the corridor sensor is not rotationally symmetric: a C-plane can be cut
    change(
        &mut s,
        "source",
        text("Demo · corridor detector (sensor LDT)"),
    );
    assert!(s.table().get("cplane_on").is_some() && s.table().get("cplane").is_none());
    s.dispatch(UiEvent::press("cplane_on"));
    let first = s.model().c_plane;
    assert!(first.is_some());
    let overview = svg(&s);
    let Kind::Number(plane) = &s.table().get("cplane").unwrap().kind else {
        panic!()
    };
    assert!(plane.text.starts_with("C "));
    let last = plane.max.unwrap();
    change(&mut s, "cplane", Value::Num(last));
    assert_ne!(s.model().c_plane, first);
    assert_ne!(svg(&s), overview);
    s.dispatch(UiEvent::press("cplane_off"));
    assert_eq!(s.model().c_plane, None);
    // the heatmap has no plane to cut
    change(&mut s, "view", text("heatmap"));
    assert!(s.table().get("cplane_on").is_none());
}

#[test]
fn sensxml_views() {
    let mut s = open(&[("sensor", "demo")]);
    change(
        &mut s,
        "source",
        text("Demo · high-bay detector 6–14 m (SensXML)"),
    );
    assert!(s.table().get("planning").is_some());
    // the plan is the data; the angular views need a motion type and say
    // what they were rebuilt from
    assert!(s.table().get("motion").is_none() && s.table().get("derived").is_none());
    change(&mut s, "view", text("polar"));
    assert!(s.table().get("motion").is_some());
    let Kind::Label(note) = &s.table().get("derived").unwrap().kind else {
        panic!()
    };
    assert!(
        note.text.contains("6 m") && note.text.contains("14 m"),
        "{}",
        note.text
    );
    let walking = svg(&s);
    change(&mut s, "motion", text("presence"));
    assert_eq!(s.model().motion, Motion::Presence);
    assert_ne!(svg(&s), walking);
    change(&mut s, "planning", Value::Bool(true));
    assert!(s.model().planning);
}

#[test]
fn the_loaded_file_as_a_sensor() {
    let mut s = open(&[("sensor", "ldt")]);
    assert!(s.model().use_loaded);
    // nothing loaded yet: nothing to show, the toggle cannot be used
    assert!(s.table().get("none").is_some());
    assert!(!s.table().get("use_loaded").unwrap().enabled);
    let ldt = match &demo_sensors()[0].data {
        SensorData::Ldt(v) => v.ldt().clone(),
        _ => panic!(),
    };
    s.update(|m, _| m.loaded_file = Some(("Loaded LDT".into(), Arc::new(ldt))));
    assert_eq!(s.model().current().unwrap().name, "Loaded LDT");
    assert!(s.table().get("ranges").is_some());
    change(&mut s, "use_loaded", Value::Bool(false));
    assert!(s.table().get("none").is_some());
}

#[test]
fn the_report_and_the_note() {
    let mut s = open(&[("sensor", "demo")]);
    s.dispatch(UiEvent::press("report"));
    let effects = s.take_effects();
    let [Effect::Report { name, typst }] = &effects[..] else {
        panic!("{effects:?}")
    };
    assert_eq!(
        name,
        "Demo_ceiling_presence_detector_sensor_LDT_sensor_report.pdf"
    );
    let Some(Resource::Text { text: source, .. }) = s.resource(typst) else {
        panic!()
    };
    assert!(source.contains("2026-12-02") && source.len() > 2000);
    // busy until the shell says it is done
    assert!(s.model().report_busy);
    assert!(!s.table().get("report").unwrap().enabled);
    s.dispatch(UiEvent::new(
        "root",
        crate::ui::EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": true}),
        },
    ));
    assert!(!s.model().report_busy);
    // with a luminaire loaded the report is the luminaire's, with a
    // Sensors chapter
    let ldt = match &demo_sensors()[0].data {
        SensorData::Ldt(v) => v.ldt().clone(),
        _ => panic!(),
    };
    s.env()
        .app
        .set_luminaire(crate::app::Luminaire::from_ldt("hall.ldt", ldt));
    s.poll();
    assert_eq!(
        s.model().report(s.env()).unwrap().1,
        "photometric_report.pdf"
    );

    // a file taken for a sensor: the note offers the other reading
    s.update(|m, _| m.recognised = Some("hall.ldt".into()));
    let Kind::Notice(note) = &s.table().get("recognised").unwrap().kind else {
        panic!()
    };
    assert!(note.text.contains("hall.ldt"));
    s.dispatch(UiEvent::new(
        "recognised",
        crate::ui::EventKind::Press {
            item: "open".into(),
        },
    ));
    assert!(s.table().get("recognised").is_none());
    assert!(
        matches!(&s.take_effects()[..], [Effect::Intent { name, .. }] if name == intent::OPEN_AS_LUMINAIRE)
    );
}

#[test]
fn a_link_round_trip() {
    let s = open(&[
        ("sensor", "demo"),
        ("sensorview", "polar"),
        ("height", "3.5"),
        ("cplane", "90"),
    ]);
    let m = s.model();
    assert_eq!(
        (m.kind, m.height, m.c_plane),
        (SensorDiagram::Polar, 3.5, Some(90.0))
    );
    let link = s.link();
    assert_eq!(
        link,
        [
            ("sensor", "demo"),
            ("sensorview", "polar"),
            ("height", "3.5"),
            ("cplane", "90")
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
    );
    let again = Session::<SensorScreen>::open(Env::new("en"), &link);
    assert_eq!(
        (
            again.model().kind,
            again.model().height,
            again.model().c_plane
        ),
        (m.kind, m.height, m.c_plane)
    );
    assert_eq!(again.link(), link);
    // a view without planes to cut leaves the plane out of the link
    let mut s = s;
    change(&mut s, "view", text("heatmap"));
    assert!(s.link().iter().any(|(k, _)| k == "cplane"));
    change(&mut s, "source", text("Demo · ceiling detector (SensXML)"));
    change(&mut s, "view", text("plan"));
    assert!(
        !s.link().iter().any(|(k, _)| k == "cplane"),
        "{:?}",
        s.link()
    );
}

#[test]
fn a_moved_slider_costs_one_cut() {
    // the height's slider: the footprints are cut once per value, the
    // status of other things does not cut again
    let mut s = open(&[("sensor", "demo")]);
    let start = std::time::Instant::now();
    for i in 0..20 {
        change(&mut s, "height", Value::Num(1.5 + i as f64 * 0.1));
    }
    let per_step = start.elapsed().as_secs_f64() * 1000.0 / 20.0;
    let key = s.model().computed.key;
    s.update(|m, _| m.report_busy = true);
    assert_eq!(s.model().computed.key, key);
    println!(
        "sensor screen: a height step {per_step:.1} ms, {} nodes",
        s.table().len()
    );
    assert!(per_step < 1500.0);
}
