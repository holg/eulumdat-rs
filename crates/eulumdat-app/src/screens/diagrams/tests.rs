//! The diagrams screen: fed by the app's luminaire or by a host, every view
//! drawn, what a view lets the user set, the link, the saved picture.

use super::*;
use crate::app::AppCtx;
use crate::screens::luminaire::sample;
use crate::ui::node::{GraphicProps, Kind};
use crate::ui::{EventKind, Phase, Session, UiEvent, Value};

fn env_with(app: &AppCtx) -> Env {
    let mut env = Env::new("en");
    env.app = app.clone();
    env
}

fn open(app: &AppCtx, link: &[(&str, &str)]) -> Session<Diagrams> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(env_with(app), &link)
}

fn picture(s: &Session<Diagrams>) -> GraphicProps {
    match &s.table().get("diagram").expect("the picture").kind {
        Kind::Graphic(p) => p.clone(),
        _ => panic!("a graphic"),
    }
}

fn svg(s: &Session<Diagrams>, id: &str) -> String {
    match s.resource(id) {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("{id}: {other:?}"),
    }
}

#[test]
fn without_a_luminaire_it_says_so_and_follows_the_app() {
    let app = AppCtx::new();
    let mut s = open(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("empty").is_some() && s.table().get("diagram").is_none());
    // another tool opens a luminaire: this screen shows it when it is asked
    app.set_luminaire(sample("road-luminaire").unwrap());
    let patch = s.poll();
    assert!(!patch.is_empty());
    assert!(s.table().get("empty").is_none());
    let first = picture(&s).base.expect("a picture");
    assert!(svg(&s, &first.id).starts_with("<svg"));
    // another luminaire: another picture
    app.set_luminaire(sample("projector").unwrap());
    s.poll();
    let second = picture(&s).base.unwrap();
    assert_eq!(first.id, second.id);
    assert_ne!(first.rev, second.rev);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn every_view_draws_in_every_language() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    for lang in ["en", "de", "zh", "ru"] {
        let mut env = Env::new(lang);
        env.app = app.clone();
        let mut s: Session<Diagrams> = Session::open(env, &Vec::new());
        for view in View::ALL {
            s.dispatch(UiEvent::change("view", Value::Text(view.id().into())));
            assert_eq!(s.model().view, view);
            assert_eq!(
                s.table().problems(),
                Vec::<String>::new(),
                "{lang} {view:?}"
            );
            let p = picture(&s);
            let text = svg(&s, &p.base.unwrap().id);
            assert!(
                text.starts_with("<svg") && text.len() > 800,
                "{lang} {view:?}"
            );
            // the picture's shape is the view's
            let (w, h) = view.size(false);
            assert_eq!(p.world, [0.0, 0.0, w, h], "{view:?}");
            // the file is the same picture in colours of its own
            let file = svg(&s, "file");
            assert!(
                file.starts_with("<svg") && !file.contains("var(--"),
                "{view:?}"
            );
        }
    }
}

#[test]
fn what_each_view_lets_the_user_set() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = open(&app, &[("diagram", "cone")]);
    let before = picture(&s).base.unwrap().rev;
    // the mounting height, while the slider is dragged
    s.dispatch(UiEvent::new(
        "height",
        EventKind::Change {
            value: Value::Num(6.0),
            phase: Phase::Live,
        },
    ));
    assert_eq!(s.model().height, 6.0);
    assert_ne!(picture(&s).base.unwrap().rev, before);
    // its table of illuminances over heights: steps of 1 m up to 6 m
    let Kind::Table(table) = &s.table().get("illuminance/table").expect("the table").kind else {
        panic!()
    };
    assert_eq!(table.columns.len(), 5);
    assert_eq!(table.rows.len(), 6);
    assert!(table.columns[2].title.contains("(lx)"));
    // a cut through one C-plane, stepped through with a slider
    assert!(s.table().get("cplane").is_none());
    s.dispatch(UiEvent::press("cplane_on"));
    assert_eq!(s.model().c_plane, Some(0.0));
    s.dispatch(UiEvent::change("cplane", Value::Num(3.0)));
    let third = s.model().c_plane.unwrap();
    assert!(third > 0.0);
    assert_eq!(
        s.table().get("diagram").unwrap().facts["cplane"],
        format!("{third:.0}")
    );
    s.dispatch(UiEvent::press("cplane_off"));
    assert_eq!(s.model().c_plane, None);

    // isolux: height, tilt, area
    s.dispatch(UiEvent::change("view", Value::Text("isolux".into())));
    for (node, value) in [("iso_height", 12.0), ("tilt", 30.0), ("area", 40.0)] {
        s.dispatch(UiEvent::change(node, Value::Num(value)));
    }
    let m = s.model();
    assert_eq!((m.iso_height, m.tilt, m.area), (12.0, 30.0, 40.0));
    assert_eq!(
        s.link(),
        [
            ("diagram", "isolux"),
            ("isoheight", "12"),
            ("tilt", "30"),
            ("area", "40")
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
    );
    // V-H: the scale, and the NEMA classification under the picture
    s.dispatch(UiEvent::change("view", Value::Text("vh".into())));
    s.dispatch(UiEvent::change("scale", Value::Text("log".into())));
    assert!(s.model().log_scale);
    assert!(s.table().get("nema").is_some() && s.table().get("spread").is_some());
    // BUG: the rating, with the zones' lumens when asked
    s.dispatch(UiEvent::change("view", Value::Text("bug".into())));
    let basic = picture(&s).world;
    s.dispatch(UiEvent::change("details", Value::Bool(true)));
    assert_ne!(picture(&s).world, basic);
    assert!(
        matches!(&s.table().get("rating").unwrap().kind, Kind::Value(v) if v.text.starts_with('B'))
    );
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn the_link_opens_the_view_it_names() {
    let app = AppCtx::new();
    app.set_luminaire(sample("wiki-batwing").unwrap());
    let s = open(
        &app,
        &[("diagram", "cone"), ("height", "8"), ("cplane", "90")],
    );
    let m = s.model();
    assert_eq!((m.view, m.height), (View::Cone, 8.0));
    // (a rotationally symmetric luminaire has no cuts to step through)
    assert_eq!(m.c_plane, None);
    assert_eq!(
        s.link(),
        [("diagram", "cone"), ("height", "8")].map(|(k, v)| (k.to_string(), v.to_string()))
    );
    // what a link cannot mean is the usual view
    let s = open(&app, &[("diagram", "nope"), ("height", "x")]);
    assert_eq!((s.model().view, s.model().height), (View::Polar, 3.0));
}

#[test]
fn the_picture_is_saved_as_a_file() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = open(&app, &[("diagram", "heatmap")]);
    s.dispatch(UiEvent::press("save"));
    assert_eq!(
        s.take_effects(),
        [Effect::SaveFile {
            name: "intensity_heatmap.svg".into(),
            mime: "image/svg+xml".into(),
            resource: "file".into()
        }]
    );
}

#[test]
fn a_host_brings_its_own_luminaire() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = Session::with_model(env_with(&app), Diagrams::hosted());
    // (the app's luminaire is not the host's)
    assert!(s.table().get("diagram").is_none());
    let ldt = sample("projector").unwrap().ldt;
    s.update(|m, _| m.show(Some(ldt.clone())));
    let first = picture(&s).base.unwrap().rev;
    // the same luminaire again is no other picture
    s.update(|m, _| m.show(Some(ldt.clone())));
    assert_eq!(picture(&s).base.unwrap().rev, first);
    s.update(|m, _| m.show(Some(sample("wiki-flood").unwrap().ldt)));
    assert_ne!(picture(&s).base.unwrap().rev, first);
    // a fragment has no title of its own
    assert!(matches!(&s.table().get("root").unwrap().kind, Kind::Screen(p) if p.title.is_empty()));
}

#[test]
fn budget_of_a_slider_step() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = open(&app, &[("diagram", "isolux")]);
    let start = std::time::Instant::now();
    let mut bytes = 0;
    for i in 0..20 {
        let patch = s.dispatch(UiEvent::new(
            "tilt",
            EventKind::Change {
                value: Value::Num(f64::from(i)),
                phase: Phase::Live,
            },
        ));
        bytes += serde_json::to_string(&patch).unwrap().len();
        // (the picture itself is made when a renderer fetches it)
        let _ = svg(&s, "diagram");
    }
    let each = start.elapsed().as_secs_f64() * 1000.0 / 20.0;
    eprintln!(
        "isolux: a slider step with its picture {each:.1} ms, patch {} bytes",
        bytes / 20
    );
    assert!(bytes / 20 < 2_000);
}
