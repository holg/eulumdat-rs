//! The Outdoor designer driven like a renderer drives it: the road
//! luminaire's starting design, poles dragged and undone, a polygon drawn,
//! the optimizer and its heights compared, the exports, the Light scene's
//! plan, the saved design, every language.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::Kind;
use crate::ui::{EventKind, Session, UiEvent, Value};

fn link(query: &str) -> LinkPairs {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn app() -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").expect("the road luminaire"));
    app
}

fn designer(app: &AppCtx, query: &str) -> Session<OutdoorDesigner> {
    Session::open(Env::new("en").in_app(app), &link(query))
}

fn grab(s: &mut Session<OutdoorDesigner>, handle: &str, phase: PointerPhase, at: [f64; 2]) {
    s.dispatch(UiEvent::new(
        "plan",
        EventKind::Handle {
            handle: handle.into(),
            phase,
            x: at[0],
            y: at[1],
        },
    ));
}

fn tap(s: &mut Session<OutdoorDesigner>, phase: PointerPhase, at: [f64; 2]) {
    s.dispatch(UiEvent::new(
        "plan",
        EventKind::Pointer {
            phase,
            x: at[0],
            y: at[1],
            px_per_unit: 1.0,
            button: 0,
            mods: 0,
        },
    ));
}

fn text(s: &Session<OutdoorDesigner>, id: &str) -> String {
    match s.resource(id) {
        Some(Resource::Text { text, .. }) => text,
        _ => panic!("{id}: no text"),
    }
}

#[test]
fn opens_with_the_luminaires_defaults_and_computes() {
    let app = app();
    let s = designer(&app, "");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let m = s.model();
    assert_eq!(m.p.poles.len(), 6, "a 2 × 3 grid");
    assert_eq!(m.p.height, 10.0, "33 200 lm: 10 m");
    let r = m.result().expect("an illuminance");
    assert!(r.avg_lux > 0.0);
    for id in [
        "plan",
        "iso",
        "stats",
        "views/scene",
        "export/buttons",
        "design/layout",
        "optimizer/run",
        "s/sensors",
        "m/sitemap",
        "n/natural",
    ] {
        assert!(s.table().get(id).is_some(), "{id} missing");
    }
    // the plan's base has no poles: they are handles over it
    let plan = match &s.table().get("plan").unwrap().kind {
        Kind::Graphic(g) => g.clone(),
        _ => panic!("a graphic"),
    };
    let handles = plan
        .overlay
        .iter()
        .filter(|op| matches!(op, DrawOp::Handle { .. }))
        .count();
    assert_eq!(handles, 6);
}

#[test]
fn a_pole_dragged_selected_moved_and_undone() {
    let app = app();
    let mut s = designer(&app, "");
    let frame = s.model().frame();
    let before = s.model().p.poles[0].clone();
    let avg = s.model().result().unwrap().avg_lux;
    let base_rev = |s: &Session<OutdoorDesigner>| match &s.table().get("plan").unwrap().kind {
        Kind::Graphic(g) => g.base.as_ref().unwrap().rev,
        _ => 0,
    };
    let rev = base_rev(&s);
    let to = frame.to_px(2.0, 3.0);
    grab(
        &mut s,
        "p0",
        PointerPhase::Down,
        frame.to_px(before.x, before.y),
    );
    grab(&mut s, "p0", PointerPhase::Move, to);
    grab(&mut s, "p0", PointerPhase::Up, to);
    let m = s.model();
    assert_eq!(m.selected, Some(0));
    assert!((m.p.poles[0].x - 2.0).abs() < 1e-6 && (m.p.poles[0].y - 3.0).abs() < 1e-6);
    assert!(
        (m.result().unwrap().avg_lux - avg).abs() > 1e-9,
        "the illuminance follows"
    );
    assert_eq!(base_rev(&s), rev, "the plan's base stays while poles move");
    // the selected pole's own height
    s.dispatch(UiEvent::change("pole/height", Value::Num(12.0)));
    assert_eq!(s.model().p.poles[0].height, Some(12.0));
    s.dispatch(UiEvent::press("pole/reset"));
    assert_eq!(s.model().p.poles[0].height, None);
    // a preset place
    s.dispatch(UiEvent::press("pole/c"));
    let (w, d) = (s.model().p.width, s.model().p.depth);
    assert!((s.model().p.poles[0].x - w / 2.0).abs() < 1e-9);
    assert!((s.model().p.poles[0].y - d / 2.0).abs() < 1e-9);
    // a tap beside the poles: none selected
    tap(&mut s, PointerPhase::Tap, [5.0, 5.0]);
    assert_eq!(s.model().selected, None);
    // undone twice: back where it stood
    s.dispatch(UiEvent::press("design/undo"));
    s.dispatch(UiEvent::press("design/undo"));
    assert_eq!(s.model().p.poles[0], before);
    s.dispatch(UiEvent::press("design/redo"));
    assert!((s.model().p.poles[0].x - 2.0).abs() < 1e-6);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_polygon_drawn_and_the_link_round_trip() {
    let app = app();
    let mut s = designer(&app, "");
    s.dispatch(UiEvent::press("design/polygon"));
    assert!(s.model().drawing);
    let frame = s.model().frame();
    for (x, y) in [(2.0, 2.0), (40.0, 2.0), (40.0, 30.0), (2.0, 30.0)] {
        tap(&mut s, PointerPhase::Tap, frame.to_px(x, y));
    }
    // the first corner again closes it
    tap(&mut s, PointerPhase::Tap, frame.to_px(2.0, 2.0));
    let m = s.model();
    assert!(!m.drawing);
    assert_eq!(m.p.polygon.as_ref().map(Vec::len), Some(4));
    assert!(m.result().unwrap().mask.is_some(), "the inside only");
    assert!(m.p.poles.iter().all(|p| (2.0..=40.0).contains(&p.x)));
    // the link brings it all back
    let back = Session::<OutdoorDesigner>::open(Env::new("en").in_app(&app), &s.link());
    let (a, b) = (
        back.model().p.polygon.clone().unwrap(),
        s.model().p.polygon.clone().unwrap(),
    );
    assert_eq!(a.len(), b.len());
    for (p, q) in a.iter().zip(&b) {
        assert!(
            (p.0 - q.0).abs() < 0.06 && (p.1 - q.1).abs() < 0.06,
            "{p:?} {q:?}"
        );
    }
    assert_eq!(back.model().p.poles.len(), s.model().p.poles.len());
    for (a, b) in back.model().p.poles.iter().zip(&s.model().p.poles) {
        assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01);
    }
    // back to the rectangle
    s.dispatch(UiEvent::press("design/polygon"));
    assert!(s.model().p.polygon.is_none());
}

#[test]
fn the_optimizer_its_rows_and_the_heights_compared() {
    let app = app();
    let mut s = designer(&app, "");
    s.dispatch(UiEvent::change("optimizer/target", Value::Num(10.0)));
    s.dispatch(UiEvent::press("optimizer/run"));
    let rows = s.model().opt.rows.clone();
    assert!(!rows.is_empty(), "rows found");
    s.dispatch(UiEvent::new(
        "optimizer/rows",
        EventKind::Select {
            keys: vec!["0".into()],
        },
    ));
    assert_eq!(s.model().p.height, rows[0].mounting_height);
    assert_eq!(s.model().opt.chosen, Some(0));
    s.dispatch(UiEvent::change(
        "compare/heights",
        Value::List(vec!["0".into(), "1".into()]),
    ));
    assert_eq!(s.model().opt.overlays, vec![0, 1]);
    assert!(text(&s, "iso_svg").contains("<svg"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn exports_report_and_light_scene() {
    let app = app();
    let mut s = designer(&app, "");
    for id in [
        "export/csv",
        "export/iso_file",
        "export/plan_file",
        "export/typst",
        "views/scene_svg",
    ] {
        assert!(!text(&s, id).is_empty(), "{id} empty");
    }
    assert!(text(&s, "export/typst").contains("Area Lighting Design Report"));
    s.dispatch(UiEvent::press("export/report"));
    let effects = s.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Report { .. })));
    // the room view
    s.dispatch(UiEvent::change("views/view", Value::Text("room".into())));
    assert!(!text(&s, "views/room_svg").is_empty());
    // a further type on the first pole goes into the Light scene as its own
    s.update(|m, _| {
        m.extras.push(Extra {
            name: "second.ldt".into(),
            ldt: m.ldt.clone().unwrap(),
        });
        m.p.poles[0].ldt = 1;
    });
    assert!(s.table().get("pole/type").is_none(), "no pole selected");
    let plan = s.model().scene_plan().unwrap();
    assert_eq!(plan.photometries.len(), 1);
    assert_eq!(plan.luminaires[0].photometry, 1);
    assert_eq!(plan.luminaires.len(), s.model().p.poles.len());
    assert!(!plan.indoor);
}

#[test]
fn saved_and_loaded() {
    let app = app();
    let mut s = designer(&app, "");
    s.dispatch(UiEvent::change("design/width", Value::Num(80.0)));
    assert!((s.model().p.width - 80.0).abs() < 1e-9);
    s.dispatch(UiEvent::press("design/save"));
    let saved = s
        .take_effects()
        .into_iter()
        .find_map(|e| match e {
            Effect::Store { key, value } if key == CONFIG_KEY => value,
            _ => None,
        })
        .expect("stored");
    assert!(saved.starts_with("#designer?") && saved.contains("w=80.0"));
    let mut env = Env::new("en").in_app(&app);
    env.stored.insert(CONFIG_KEY.into(), saved);
    let mut other = Session::<OutdoorDesigner>::open(env, &Vec::new());
    assert!((other.model().p.width - 80.0).abs() > 1.0);
    other.dispatch(UiEvent::press("design/load"));
    assert!((other.model().p.width - 80.0).abs() < 1e-9);
}

#[test]
fn the_first_design_follows_the_luminaire() {
    // opened before the luminaire came: the defaults of none
    let app = AppCtx::new();
    let mut s = designer(&app, "");
    assert_eq!((s.model().p.height, s.model().p.width), (8.0, 60.0));
    app.set_luminaire(sample("road-luminaire").unwrap());
    s.poll();
    assert_eq!(s.model().p.height, 10.0, "the road light's height");
    assert_eq!(s.model().p.width, 90.0);
    // once changed, another luminaire keeps the design
    s.dispatch(UiEvent::change("design/width", Value::Num(70.0)));
    app.set_luminaire(sample("fluorescent-luminaire").unwrap());
    s.poll();
    assert_eq!(s.model().p.width, 70.0);
    assert_eq!(s.model().p.height, 10.0);
}

#[test]
fn every_language() {
    let app = app();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s = Session::<OutdoorDesigner>::open(Env::new(lang).in_app(&app), &Vec::new());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
    }
}
