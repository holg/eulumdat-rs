//! The plan driven like a renderer drives it: handles grabbed and moved,
//! taps, the host's marks.

use super::*;
use crate::ui::node::{GraphicProps, Kind};
use crate::ui::{Effect, EventKind, Session, UiEvent, Value};

fn open(link: &[(&str, &str)]) -> Session<InteriorPlan> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en"), &link)
}

/// The plan as the Interior designer hosts it, with the sample luminaire.
fn hosted(change: impl FnOnce(&mut InteriorPlan)) -> Session<InteriorPlan> {
    let mut model = InteriorPlan::hosted();
    model.ldt = sample_luminaire();
    change(&mut model);
    Session::with_model(Env::new("en"), model)
}

fn plan(s: &Session<InteriorPlan>) -> GraphicProps {
    match &s.table().get("plan").expect("the plan").kind {
        Kind::Graphic(p) => p.clone(),
        _ => panic!("the plan is a graphic"),
    }
}

/// The handles of the plan: id and place.
fn handles(s: &Session<InteriorPlan>) -> Vec<(String, [f64; 2])> {
    plan(s)
        .overlay
        .iter()
        .filter_map(|op| match op {
            DrawOp::Handle { id, at, .. } => Some((id.clone(), *at)),
            _ => None,
        })
        .collect()
}

fn grab(s: &mut Session<InteriorPlan>, handle: &str, phase: PointerPhase, x: f64, y: f64) {
    s.dispatch(UiEvent::new(
        "plan",
        EventKind::Handle {
            handle: handle.into(),
            phase,
            x,
            y,
        },
    ));
}

fn tap(s: &mut Session<InteriorPlan>, phase: PointerPhase, x: f64, y: f64) {
    s.dispatch(UiEvent::new(
        "plan",
        EventKind::Pointer {
            phase,
            x,
            y,
            px_per_unit: 40.0,
            button: 0,
            mods: 0,
        },
    ));
}

fn base(s: &Session<InteriorPlan>) -> (u64, String) {
    let rev = plan(s).base.expect("a base picture").rev;
    match s.resource("base") {
        Some(Resource::Text { text, .. }) => (rev, text),
        _ => panic!("the base is an SVG"),
    }
}

fn intents(s: &mut Session<InteriorPlan>) -> Vec<(String, serde_json::Value)> {
    s.take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Intent { name, arg } => Some((name, arg)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_plan_of_a_classroom() {
    let s = open(&[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let result = s.model().result().expect("a design").clone();
    assert!(result.layout.count >= 4, "{}", result.layout.count);
    // one handle per luminaire, where the layout has it, in metres
    let handles = handles(&s);
    assert_eq!(handles.len(), result.layout.count);
    for ((id, at), (x, y)) in handles.iter().zip(result.layout.positions()) {
        assert!(id.starts_with('l'));
        assert_eq!(*at, [x, y]);
    }
    // the picture under them: the room without its luminaires, lying on
    // the plan's own frame
    let (_, svg) = base(&s);
    assert!(
        svg.starts_with("<svg") && !svg.contains(r#"r="4""#),
        "{svg}"
    );
    let room = s.model().params.room();
    assert_eq!(plan(&s).world, PlanFrame::for_room(&room).world());
    // by itself it has the room's size and the results
    assert!(s.table().get("length").is_some() && s.table().get("uniformity").is_some());
    assert!(result.ppb.is_some());
}

#[test]
fn a_drag_moves_a_luminaire_and_the_design_follows() {
    let mut s = open(&[]);
    let (grid_rev, grid_svg) = base(&s);
    let before = s.model().result().unwrap().clone();
    let key = layout_key(&before.layout);
    assert!(s.table().get("moved").is_none());
    grab(&mut s, "l0", PointerPhase::Down, 1.0, 1.0);
    assert!(
        s.model().params.moves.is_none(),
        "a grab alone moves nothing"
    );
    grab(&mut s, "l0", PointerPhase::Move, 1.0, 1.25);
    assert_eq!(
        s.model().params.moves,
        Some((key.clone(), vec![(0, 1.0, 1.25)]))
    );
    assert_eq!(handles(&s)[0], ("l0".to_string(), [1.0, 1.25]));
    // the grid's lines and spacing labels go with the first move …
    let (moved_rev, moved_svg) = base(&s);
    assert!(moved_rev != grid_rev && moved_svg.len() < grid_svg.len());
    // … and then the picture stays while the luminaire goes on
    grab(&mut s, "l0", PointerPhase::Move, 1.5, 1.5);
    grab(&mut s, "l0", PointerPhase::Move, 2.0, 1.75);
    assert_eq!(base(&s).0, moved_rev);
    let after = s.model().result().unwrap().clone();
    assert_eq!(after.layout.positions()[0], (2.0, 1.75));
    assert_eq!(after.layout.count, before.layout.count);
    // the illuminance on the floor is another now
    let (a, b) = (before.ppb.unwrap(), after.ppb.unwrap());
    assert!((a.min_lux - b.min_lux).abs() > 1e-6 || (a.max_lux - b.max_lux).abs() > 1e-6);
    // let go outside the room: it stays inside
    grab(&mut s, "l0", PointerPhase::Up, 99.0, -5.0);
    let room = s.model().params.room();
    assert_eq!(handles(&s)[0].1, [room.length, 0.0]);
    // a second one, then all back
    grab(&mut s, "l3", PointerPhase::Move, 3.0, 3.0);
    assert_eq!(s.model().luminaires_moved(), 2);
    assert!(s.table().get("moved").is_some());
    s.dispatch(UiEvent::press("reset"));
    assert!(s.model().params.moves.is_none());
    assert_eq!(base(&s).0, grid_rev);
    assert!(s.table().get("moved").is_none() && s.table().get("reset").is_none());
    // a handle that is none of the layout's does nothing
    grab(&mut s, "l999", PointerPhase::Move, 1.0, 1.0);
    assert!(s.model().params.moves.is_none());
}

#[test]
fn the_room_follows_its_sliders() {
    let mut s = open(&[]);
    let before = s.model().result().unwrap().layout.count;
    s.dispatch(UiEvent::change("length", Value::Num(20.0)));
    s.dispatch(UiEvent::change("width", Value::Num(12.0)));
    let after = s.model().result().unwrap().layout.count;
    assert!(
        after > before,
        "a larger room needs more: {before} → {after}"
    );
    assert_eq!(handles(&s).len(), after);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // moves made in another layout do not apply to this one
    let mut s = open(&[("lmove", "1x1:1~0:1.00:1.00")]);
    assert_eq!(s.model().luminaires_moved(), 0);
    grab(&mut s, "l1", PointerPhase::Move, 2.0, 2.0);
    let key = layout_key(&s.model().result().unwrap().layout);
    assert_eq!(s.model().params.moves, Some((key, vec![(1, 2.0, 2.0)])));
}

#[test]
fn hosted_it_is_the_plan_and_the_host_gets_taps_and_marks() {
    let marks = vec![
        Mark {
            kind: SENSORS.into(),
            index: 0,
            x: 2.0,
            y: 2.0,
        },
        Mark {
            kind: SENSORS.into(),
            index: 1,
            x: 6.0,
            y: 4.0,
        },
        Mark {
            kind: EMERGENCY.into(),
            index: 0,
            x: 4.5,
            y: 3.0,
        },
    ];
    let mut s = hosted(|m| m.marks = marks.clone());
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("length").is_none() && s.table().get("uniformity").is_none());
    assert!(s.model().result().unwrap().ppb.is_none());
    // no tool: taps are nobody's
    assert_eq!(plan(&s).claims, Claims::None);
    tap(&mut s, PointerPhase::Tap, 1.0, 1.0);
    assert!(intents(&mut s).is_empty());
    // a tool of the host: it gets them
    s.update(|m, _| {
        m.tool = true;
        m.drawing = vec![(0.0, 0.0), (3.0, 0.0)];
    });
    assert_eq!(plan(&s).claims, Claims::Tap);
    assert_eq!(plan(&s).cursor, "crosshair");
    // every tap is the tool's: nothing can be grabbed meanwhile
    assert!(handles(&s).is_empty());
    s.update(|m, _| m.tool = false);
    assert!(!handles(&s).is_empty());
    s.update(|m, _| m.tool = true);
    assert!(matches!(
        plan(&s).overlay.first(),
        Some(DrawOp::Path { closed: false, points, .. }) if points.len() == 2
    ));
    tap(&mut s, PointerPhase::Tap, 1.5, 2.5);
    tap(&mut s, PointerPhase::DoubleTap, 1.5, 2.5);
    let told = intents(&mut s);
    assert_eq!(told.len(), 2);
    assert_eq!(told[0].0, intent::TAP);
    assert_eq!(told[0].1["x"], 1.5);
    assert_eq!(told[0].1["px_per_m"], 40.0);
    assert_eq!(told[1].0, intent::DOUBLE_TAP);
    // what a drag moves: the luminaires, until another kind is chosen
    s.update(|m, _| {
        m.tool = false;
        m.drawing.clear();
    });
    let count = s.model().result().unwrap().layout.count;
    assert_eq!(handles(&s).len(), count);
    s.dispatch(UiEvent::change("moving", Value::Text(SENSORS.into())));
    let now = handles(&s);
    assert_eq!(
        now,
        vec![
            ("sensor:0".to_string(), [2.0, 2.0]),
            ("sensor:1".to_string(), [6.0, 4.0])
        ]
    );
    // the luminaires are still drawn
    let dots = plan(&s)
        .overlay
        .iter()
        .filter(|op| matches!(op, DrawOp::Circle { r_in: Space::Px, r, .. } if *r == 5.0))
        .count();
    assert_eq!(dots, count);
    // a mark dragged: the host is told where (inside the room)
    grab(&mut s, "sensor:1", PointerPhase::Down, 6.0, 4.0);
    grab(&mut s, "sensor:1", PointerPhase::Move, 6.5, 99.0);
    let told = intents(&mut s);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, intent::MOVE_MARK);
    assert_eq!(told[0].1["kind"], "sensor");
    assert_eq!(told[0].1["index"], 1);
    assert_eq!(told[0].1["y"], s.model().params.width);
    assert!(s.model().params.moves.is_none());
    // the kind that is gone: back to the luminaires
    s.update(|m, _| m.marks.clear());
    assert_eq!(s.model().moving(), LUMINAIRES);
    assert_eq!(handles(&s).len(), count);
    assert!(s.table().get("moving").is_none());
    // the host's moved marks count, and reset asks it to put them back
    s.update(|m, _| m.marks_moved = 2);
    assert!(s.table().get("moved").is_some());
    s.dispatch(UiEvent::press("reset"));
    assert_eq!(intents(&mut s)[0].0, intent::RESET_MARKS);
}

#[test]
fn switched_off_they_are_rings_that_can_still_be_moved() {
    let mut s = hosted(|m| m.luminaires_off = true);
    let count = s.model().result().unwrap().layout.count;
    let rings = plan(&s)
        .overlay
        .iter()
        .filter(|op| matches!(op, DrawOp::Circle { fill, .. } if fill.is_empty()))
        .count();
    assert_eq!((rings, handles(&s).len()), (count, count));
    grab(&mut s, "l2", PointerPhase::Move, 1.0, 1.0);
    assert_eq!(s.model().luminaires_moved(), 1);
}

#[test]
fn the_link_brings_the_room_back() {
    let mut s = open(&[
        ("preset", "2"),
        ("l", "12"),
        ("w", "7.5"),
        ("target", "300"),
    ]);
    grab(&mut s, "l1", PointerPhase::Move, 2.5, 3.25);
    let link = s.link();
    let again = Session::<InteriorPlan>::open(Env::new("en"), &link);
    assert_eq!(again.model().params, s.model().params);
    assert_eq!(
        again.model().result().unwrap().layout.positions(),
        s.model().result().unwrap().layout.positions()
    );
}

#[test]
fn in_every_language_and_both_themes() {
    for lang in ["en", "de", "zh", "fr", "es", "it", "ru", "pt-BR"] {
        for dark in [false, true] {
            let mut env = Env::new(lang);
            env.dark = dark;
            let s = Session::<InteriorPlan>::open(env, &Vec::new());
            assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
            assert!(base(&s).1.len() > 300);
        }
    }
}

/// What one step of a drag costs (run with `--release -- --nocapture`).
#[test]
fn budget_of_a_drag() {
    let mut s = open(&[("l", "20"), ("w", "12")]);
    let nodes = s.table().len();
    let count = s.model().result().unwrap().layout.count;
    grab(&mut s, "l0", PointerPhase::Down, 1.0, 1.0);
    grab(&mut s, "l0", PointerPhase::Move, 1.0, 1.0);
    let steps = 200;
    let mut bytes = 0;
    let start = std::time::Instant::now();
    for i in 0..steps {
        let t = i as f64 / steps as f64;
        let patch = s.dispatch(UiEvent::new(
            "plan",
            EventKind::Handle {
                handle: "l0".into(),
                phase: PointerPhase::Move,
                x: 1.0 + 8.0 * t,
                y: 1.0 + 5.0 * t,
            },
        ));
        bytes += serde_json::to_string(&patch).unwrap().len();
    }
    let per_step = start.elapsed().as_secs_f64() * 1e6 / steps as f64;
    println!(
        "interior plan: {nodes} nodes, {count} luminaires, a drag step {per_step:.0} µs, patch {} bytes",
        bytes / steps
    );
    // with the point-by-point values of the whole floor, well inside a frame
    if !cfg!(debug_assertions) {
        assert!(per_step < 8000.0, "{per_step} µs per drag step");
    }
}
