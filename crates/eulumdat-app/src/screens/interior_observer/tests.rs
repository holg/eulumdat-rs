//! The observer panel driven like a renderer drives it: a host's design,
//! the settings, the comparison only while it is wanted, the panel by
//! itself.

use crate::app::CandelabraExt;
use eulumdat::zonal::{RoomParams, RoomPreset};
use eulumdat::CuTable;

use super::*;
use crate::app::AppCtx;
use crate::screens::luminaire::sample;
use crate::ui::node::{Kind, TableProps};
use crate::ui::{EventKind, Session, UiEvent, Value};

fn app() -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample("demo-led-3000k").unwrap());
    app
}

/// The classroom of the Interior designer, lit by the app's luminaire.
fn classroom(app: &AppCtx) -> (Arc<Eulumdat>, Room, Arc<ZonalResult>) {
    let ldt = app.luminaire().unwrap().ldt.clone();
    let params = RoomParams::of_preset(RoomPreset::Classroom);
    let design = params.compute(&ldt, &CuTable::calculate(&ldt), false);
    (ldt, params.room(), Arc::new(design))
}

fn hosted(app: &AppCtx) -> Session<InteriorObserver> {
    let (ldt, room, design) = classroom(app);
    let mut model = InteriorObserver::hosted();
    model.show(ldt, room, design);
    Session::with_model(Env::new("en").in_app(app), model)
}

fn has(s: &Session<InteriorObserver>, id: &str) -> bool {
    s.table().get(id).is_some()
}

fn table(s: &Session<InteriorObserver>) -> TableProps {
    match &s.table().get("observer/scenarios").expect("the table").kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("a table"),
    }
}

fn fact(s: &Session<InteriorObserver>, key: &str) -> f64 {
    s.table()
        .get("observer/scenarios")
        .and_then(|n| n.facts.get(key))
        .and_then(|v| v.parse().ok())
        .unwrap_or(f64::NAN)
}

fn open(s: &mut Session<InteriorObserver>, open: bool) {
    s.dispatch(UiEvent::new("observer", EventKind::Open { open }));
}

#[test]
fn a_hosts_design_is_compared_while_the_panel_is_open() {
    let app = app();
    let mut s = hosted(&app);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // closed and not in the report: nothing is computed, nothing drawn
    assert!(has(&s, "observer") && !has(&s, "observer/scenarios") && !has(&s, "observer/hours"));
    assert!(s.model().comparison().is_none());
    open(&mut s, true);
    assert!(s.model().open);
    let c = s.model().comparison().expect("a comparison").clone();
    // the demo LED: 4.64 % between the observers; net of illuminant A less
    assert!(
        (c.rows[0].delta_phi - 4.64).abs() < 0.05,
        "{}",
        c.rows[0].delta_phi
    );
    assert_eq!(c.rows.len(), 2);
    assert!(c.rows[1].delta_phi.abs() < c.rows[0].delta_phi.abs());
    assert!((fact(&s, "delta-gross") - c.rows[0].delta_phi).abs() < 1e-3);
    // (the consumption changes by the same share as the flux)
    let share = fact(&s, "daecld-gross").abs() / c.aecld;
    assert!(
        (share - c.rows[0].delta_phi / 100.0).abs() < 1e-3,
        "{share}"
    );
    assert!(fact(&s, "daecld-net").is_finite());
    let t = table(&s);
    assert_eq!(t.columns.len(), 6);
    assert_eq!(t.rows.len(), 2);
    assert!(t.rows[0].cells[0].starts_with("Gross") && t.rows[1].cells[0].starts_with("Net"));
    assert!(t.rows[0].cells[1].ends_with(" %"));
    for id in [
        "observer/method",
        "observer/hours",
        "observer/reference",
        "observer/u0",
        "observer/include",
        "observer/baseline",
        "observer/ratio",
        "observer/dim_note",
    ] {
        assert!(has(&s, id), "{id}");
    }
    // the classroom's own U₀ is below the required 0.60: the layouts are
    // held to the design's
    assert!(has(&s, "observer/u0_note"));
    assert!(c.u0_design.unwrap() < 0.60 && c.u0_used < 0.60);
    // the paper
    s.dispatch(UiEvent::press("observer/method"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::OpenUrl {
            url: "https://doi.org/10.1038/s41598-026-79196-5".into()
        }]
    );
    // a host's link has the settings (its own keys)
    assert_eq!(
        s.model().setting_pairs(),
        vec![("obs".to_string(), "1".to_string())]
    );
    assert!(s.link().is_empty());
}

#[test]
fn settings_change_the_comparison() {
    let app = app();
    let mut s = hosted(&app);
    open(&mut s, true);
    let before = s.model().comparison().unwrap().clone();
    s.dispatch(UiEvent::change("observer/hours", Value::Num(4000.0)));
    let more = s.model().comparison().unwrap().clone();
    assert!((more.aecld / before.aecld - 4000.0 / 2250.0).abs() < 1e-6);
    // no reference: only the gross scenario
    s.dispatch(UiEvent::change(
        "observer/reference",
        Value::Text("none".into()),
    ));
    assert_eq!(table(&s).rows.len(), 1);
    s.dispatch(UiEvent::change(
        "observer/reference",
        Value::Text("FL".into()),
    ));
    assert_eq!(table(&s).rows.len(), 2);
    assert!(table(&s).rows[1].cells[0].contains("fluorescent"));
    // a required U₀ the design reaches: no note
    s.dispatch(UiEvent::change("observer/u0", Value::Num(0.2)));
    assert!(!has(&s, "observer/u0_note"));
    assert_eq!(
        s.model().setting_pairs(),
        [
            ("obsh", "4000"),
            ("obsref", "FL"),
            ("obsu0", "0.20"),
            ("obs", "1")
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .to_vec()
    );
    // out of range: held
    s.dispatch(UiEvent::change("observer/hours", Value::Num(99999.0)));
    assert_eq!(s.model().hours, 8760.0);
    // closed, but in the report: the comparison stays at hand
    s.dispatch(UiEvent::change("observer/include", Value::Bool(true)));
    open(&mut s, false);
    assert!(!has(&s, "observer/scenarios") && s.model().comparison().is_some());
    // a new design of the host
    let (ldt, _, _) = classroom(&app);
    let mut params = RoomParams::of_preset(RoomPreset::Classroom);
    params.length = 14.0;
    let design = params.compute(&ldt, &CuTable::calculate(&ldt), false);
    let n = design.layout.count;
    s.update(|m, _| m.show(ldt, params.room(), Arc::new(design)));
    assert_eq!(s.model().comparison().unwrap().n, n);
}

#[test]
fn the_ten_degree_setting_and_luminaires_without_a_spectrum() {
    let app = app();
    let mut s = hosted(&app);
    open(&mut s, true);
    assert!(!has(&s, "observer/em10"));
    app.update(|a| a.observer = Observer::V10);
    s.poll();
    assert!(has(&s, "observer/em10"));
    // a luminaire with a colour temperature only: a synthesized spectrum
    app.set_luminaire(sample("fluorescent-luminaire").unwrap());
    let (ldt, room, design) = classroom(&app);
    s.update(|m, _| m.show(ldt, room, design));
    let c = s.model().comparison();
    match c.and_then(|c| c.synthesized_cct) {
        Some(cct) => {
            assert!(cct > 2000.0);
            assert!(has(&s, "observer/synthesized"));
        }
        // (no colour temperature either: the panel says what it needs)
        None => assert!(has(&s, "observer/none") && c.is_none()),
    }
}

#[test]
fn by_itself_it_designs_the_links_room() {
    let app = app();
    let link: LinkPairs = [
        ("preset", "2"),
        ("l", "12"),
        ("w", "8"),
        ("obsh", "3000"),
        ("obsref", "none"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .to_vec();
    let s: Session<InteriorObserver> = Session::open(Env::new("en").in_app(&app), &link);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // open from the start, with the link's settings; no report to go into
    assert!(has(&s, "observer/scenarios") && !has(&s, "observer/include"));
    assert_eq!(s.model().hours, 3000.0);
    assert_eq!(table(&s).rows.len(), 1);
    let pairs = s.link();
    assert!(pairs.contains(&("obsh".to_string(), "3000".to_string())));
    assert!(pairs.contains(&("obsref".to_string(), "none".to_string())));
    assert!(pairs.iter().any(|(k, _)| k == "l"));
    // without a luminaire it says what it needs
    let empty: Session<InteriorObserver> = Session::open(Env::new("en"), &Vec::new());
    assert!(has(&empty, "observer/none") && !has(&empty, "observer/scenarios"));
}

#[test]
fn every_language() {
    let app = app();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s: Session<InteriorObserver> = Session::open(Env::new(lang).in_app(&app), &Vec::new());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert_eq!(table(&s).rows.len(), 2, "{lang}");
    }
}
