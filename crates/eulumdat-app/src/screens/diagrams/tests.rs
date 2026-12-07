//! The diagrams screen: fed by the app's luminaire or by a host, every view
//! drawn, what a view lets the user set, the link, the saved picture.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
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

/// What a text node says.
fn text(s: &Session<Diagrams>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Label(p) => p.text.clone(),
        other => panic!("{id}: {other:?}"),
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

#[test]
fn a_page_of_a_host_offers_its_views_under_their_heading() {
    use crate::ui::node::{Camera, ChoiceWidget};
    let ldt = sample("road-luminaire").unwrap().ldt;
    let page = Diagrams::page(&[View::Polar, View::Cartesian, View::Beam]);
    let mut s = Session::with_model(Env::new("en"), page);
    s.update(|m, _| m.show(Some(ldt.clone())));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // the view's full name, a switch between the three, no file button (the
    // host's menus save it)
    assert_eq!(text(&s, "heading"), "Polar Diagram");
    let Kind::Choice(chooser) = &s.table().get("view").unwrap().kind else {
        panic!("a choice")
    };
    assert_eq!(chooser.widget, ChoiceWidget::Segmented);
    let keys: Vec<&str> = chooser.options.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(keys, ["polar", "cartesian", "beam"]);
    assert!(s.table().get("save").is_none());
    assert_eq!(picture(&s).camera, Camera::Zoom);
    assert!(picture(&s).wheel);
    // a view that is not on offer is not taken
    s.dispatch(UiEvent::change("view", Value::Text("heatmap".into())));
    assert_eq!(s.model().view, View::Polar);
    s.dispatch(UiEvent::change("view", Value::Text("beam".into())));
    assert_eq!(s.model().view, View::Beam);
    assert_eq!(text(&s, "heading"), "Beam Angle");
    assert!(text(&s, "about").contains("IES"));
    // the file a host saves is there all the same, on white
    assert!(svg(&s, "file").starts_with("<svg"));

    // one view alone: no chooser; what it is in a line (without the web's
    // words on the mouse)
    let mut s = Session::with_model(Env::new("en"), Diagrams::page(&[View::Bug]));
    s.update(|m, _| m.show(Some(ldt.clone())));
    assert!(s.table().get("view").is_none());
    assert_eq!(text(&s, "heading"), "BUG Rating Analysis");
    assert_eq!(text(&s, "about"), "IES TM-15-11");
    assert!(s.table().get("details").is_some() && s.table().get("rating").is_some());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_card_is_the_picture_with_what_it_lets_the_user_set() {
    use crate::ui::node::Camera;
    let ldt = sample("road-luminaire").unwrap().ldt;
    for view in View::ALL {
        let mut s = Session::with_model(Env::new("de"), Diagrams::card(view));
        s.update(|m, _| m.show(Some(ldt.clone())));
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{view:?}");
        for absent in ["heading", "view", "about", "save"] {
            assert!(s.table().get(absent).is_none(), "{view:?} {absent}");
        }
        // still: the wheel scrolls the list it stands in
        let p = picture(&s);
        assert_eq!((p.camera, p.wheel, p.height), (Camera::None, false, 0.0));
        assert!(svg(&s, &p.base.unwrap().id).starts_with("<svg"));
    }
    // the footprint in bands has the footprint's sliders, and they redraw it
    let mut s = Session::with_model(Env::new("en"), Diagrams::card(View::IsoluxBands));
    s.update(|m, _| m.show(Some(ldt.clone())));
    let before = picture(&s).base.unwrap().rev;
    for id in ["iso_height", "tilt", "area"] {
        assert!(s.table().get(id).is_some(), "{id}");
    }
    s.dispatch(UiEvent::change("tilt", Value::Num(20.0)));
    assert_eq!(s.model().tilt, 20.0);
    assert_ne!(picture(&s).base.unwrap().rev, before);
    assert_eq!(
        s.model().link(),
        vec![
            ("diagram".to_string(), "isolux-bands".to_string()),
            ("tilt".to_string(), "20".to_string())
        ]
    );
}

#[test]
fn the_file_is_on_white_in_the_dark_too() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut env = env_with(&app);
    let light = svg(&Session::<Diagrams>::open(env.clone(), &Vec::new()), "file");
    env.dark = true;
    let s = Session::<Diagrams>::open(env, &Vec::new());
    assert_eq!(svg(&s, "file"), light);
    // (the picture on the screen is the dark one)
    assert_ne!(svg(&s, &picture(&s).base.unwrap().id), light);
}

#[test]
fn the_3d_view_is_turned_by_its_sliders_and_by_dragging_it() {
    use crate::ui::node::Claims;
    use crate::ui::PointerPhase;
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut s = open(&app, &[("diagram", "3d")]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert_eq!((s.model().turn, s.model().view_tilt), (0.0, 60.0));
    // not turned: the core's usual picture
    let ldt = app.ldt().0.unwrap();
    let usual = ButterflyDiagram::from_eulumdat(&ldt, 500.0, 450.0, 60.0).to_svg(
        500.0,
        450.0,
        &SvgTheme::light_with_locale(&s.env().locale),
    );
    assert_eq!(svg(&s, &picture(&s).base.unwrap().id), usual);
    assert_eq!(picture(&s).claims, Claims::Drag);
    assert!(s.table().get("reset_view").is_none());
    // the sliders
    let first = picture(&s).base.unwrap().rev;
    s.dispatch(UiEvent::change("turn", Value::Num(90.0)));
    assert_eq!(s.model().turn, 90.0);
    let turned = picture(&s).base.unwrap().rev;
    assert_ne!(first, turned);
    s.dispatch(UiEvent::change("view_tilt", Value::Num(30.0)));
    assert_eq!(s.model().view_tilt, 30.0);
    // a drag across turns the solid, up and down tilts the view; it starts
    // from the view as it was grabbed
    let pointer = |phase, x: f64, y: f64| {
        UiEvent::new(
            "diagram",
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
    s.dispatch(pointer(PointerPhase::Down, 200.0, 200.0));
    s.dispatch(pointer(PointerPhase::Move, 250.0, 200.0));
    assert_eq!((s.model().turn, s.model().view_tilt), (108.0, 30.0));
    s.dispatch(pointer(PointerPhase::Move, 300.0, 300.0));
    assert_eq!((s.model().turn, s.model().view_tilt), (126.0, 50.0));
    s.dispatch(pointer(PointerPhase::Up, 300.0, 300.0));
    // a move without a grab is none
    s.dispatch(pointer(PointerPhase::Move, 10.0, 10.0));
    assert_eq!((s.model().turn, s.model().view_tilt), (126.0, 50.0));
    // held to what a view can be: past a full turn it goes on, the tilt stops
    s.dispatch(pointer(PointerPhase::Down, 0.0, 0.0));
    s.dispatch(pointer(PointerPhase::Up, 900.0, 900.0));
    assert_eq!((s.model().turn, s.model().view_tilt), (90.0, 85.0));
    // the link keeps the view; the usual one again by its button
    let link = s.link();
    assert!(
        link.contains(&("turn".to_string(), "90".to_string())),
        "{link:?}"
    );
    assert!(link.contains(&("viewtilt".to_string(), "85".to_string())));
    let again = open(
        &app,
        &[("diagram", "3d"), ("turn", "90"), ("viewtilt", "85")],
    );
    assert_eq!((again.model().turn, again.model().view_tilt), (90.0, 85.0));
    s.dispatch(UiEvent::press("reset_view"));
    assert_eq!((s.model().turn, s.model().view_tilt), (0.0, 60.0));
    assert!(s.table().get("reset_view").is_none());
    assert_eq!(s.table().problems(), Vec::<String>::new());

    // a card is the usual view, still
    let mut card = Session::with_model(Env::new("en"), Diagrams::card(View::Butterfly));
    card.update(|m, _| m.show(Some(ldt.clone())));
    assert!(card.table().get("turn").is_none() && card.table().get("drag_hint").is_none());
    assert_eq!(picture(&card).claims, Claims::None);
}
