//! Natural light of the Outdoor designer, driven like a renderer drives
//! it: a full-moon night, the sun at noon, a place picked or typed, and
//! what the luminaires could be dimmed to.

use super::*;
use crate::ui::node::Kind;
use crate::ui::{Effect, Session, UiEvent, Value};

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
        Kind::Value(v) => v.text.clone(),
        _ => panic!("{id}: no text"),
    }
}

fn env(caps: &[&str]) -> Env {
    let mut env = Env::new("en").with_caps(caps);
    env.today = "2026-01-03".to_string();
    env
}

#[test]
fn the_moon_lets_a_path_be_dimmed() {
    // a park path for 2 lx minimum: the luminaires give 2.5 lx, the moon 0.3
    let n = moon_results(2.5, 6.0, 2.0, 0.3);
    assert!((n.min_with - 2.8).abs() < 1e-12);
    assert!((n.dim.unwrap() - 0.68).abs() < 1e-12, "{:?}", n.dim);
    assert!((n.alone_share - 0.15).abs() < 1e-12);
    // a road for 20 lx: next to nothing to gain
    let road = moon_results(25.0, 40.0, 20.0, 0.3);
    assert!(road.dim.unwrap() > 0.78);
    // the luminaires alone below the target: no dimming
    assert_eq!(moon_results(1.5, 3.0, 2.0, 0.3).dim, None);
    // a bright moon covers a 0.2 lx minimum by itself
    assert_eq!(moon_results(1.0, 2.0, 0.2, 0.3).dim, Some(0.0));
}

#[test]
fn a_night_a_noon_and_a_place() {
    let mut s = Session::with_model(env(&[CAP_PLACE_PICKER]), NaturalLight::hosted(None));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // off: the switch and what it is for
    assert!(has(&s, "natural/on") && has(&s, "natural/desc") && !has(&s, "natural/date"));
    assert!(s.model().sky().is_none() && s.model().ground_lux().is_none());
    s.dispatch(UiEvent::change("natural/on", Value::Bool(true)));
    // today (the shell's date), 23:00, Berlin: the full moon of 3 January
    assert_eq!(s.model().date, "2026-01-03");
    for id in [
        "natural/date",
        "natural/full",
        "natural/time",
        "natural/place",
        "natural/pick",
        "natural/readout",
    ] {
        assert!(has(&s, id), "{id}");
    }
    assert!(!has(&s, "natural/lat"));
    assert!(text_of(&s, "natural/place").contains("Berlin"));
    assert_eq!(fact(&s, "natural/readout", "kind"), "moon");
    let moon = s.model().ground_lux().unwrap();
    assert!((0.05..0.4).contains(&moon), "{moon}");
    assert!(text_of(&s, "natural/readout").contains("🌕"));
    // noon: the sun
    s.dispatch(UiEvent::change("natural/time", Value::Num(12.0)));
    assert_eq!(fact(&s, "natural/readout", "kind"), "sun");
    assert!(s.model().ground_lux().unwrap() > 5_000.0);
    // the next full moon from a date in between
    s.dispatch(UiEvent::change(
        "natural/date",
        Value::Text("2026-01-10".into()),
    ));
    assert_eq!(s.model().date, "2026-01-10");
    s.dispatch(UiEvent::press("natural/full"));
    assert!(
        s.model().date.starts_with("2026-02-0"),
        "{}",
        s.model().date
    );
    // (what is no date changes nothing)
    s.dispatch(UiEvent::change("natural/date", Value::Text("soon".into())));
    assert!(s.model().date.starts_with("2026-02-0"));
    // a place of the shell's picker
    s.dispatch(UiEvent::press("natural/pick"));
    assert_eq!(s.take_effects(), vec![Effect::intent(intent::PICK_PLACE)]);
    s.update(|m, _| {
        m.set_place(Place {
            label: "🇦🇺 Sydney, Australia".into(),
            lat: -33.87,
            lon: 151.21,
            utc: 10.0,
            dst: "south".into(),
        })
    });
    assert!(text_of(&s, "natural/place").contains("Sydney"));
    let time = s.model().time();
    assert_eq!((time.latitude, time.utc_offset), (-33.87, 10.0));
    // a host keeps nothing of it in its link
    assert!(s.link().is_empty());
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn without_a_place_picker_the_place_is_typed() {
    let mut s: Session<NaturalLight> = Session::open(env(&[]), &Vec::new());
    s.dispatch(UiEvent::change("natural/on", Value::Bool(true)));
    assert!(!has(&s, "natural/pick") && has(&s, "natural/lat") && has(&s, "natural/lon"));
    s.dispatch(UiEvent::change("natural/lat", Value::Num(47.37)));
    s.dispatch(UiEvent::change("natural/lon", Value::Num(8.54)));
    let time = s.model().time();
    assert_eq!((time.latitude, time.longitude), (47.37, 8.54));
    // the clock of the longitude, without daylight saving
    assert_eq!((time.utc_offset, time.dst.as_str()), (1.0, "none"));
    assert!(text_of(&s, "natural/place").contains("47.37"));
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut e = env(&[]);
        e = Env {
            today: e.today,
            ..Env::new(lang)
        };
        let mut s: Session<NaturalLight> = Session::open(e, &Vec::new());
        s.dispatch(UiEvent::change("natural/on", Value::Bool(true)));
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(has(&s, "natural/readout"), "{lang}");
    }
}

#[test]
fn what_it_adds_to_the_luminaires_light() {
    let results = |ground_lux: Option<f64>, min_lux: f64, target: f64| {
        Session::with_model(
            Env::new("en"),
            NaturalLightResults {
                ground_lux,
                min_lux,
                avg_lux: 6.0,
                target,
            },
        )
    };
    // off, or the sky gives nothing: nothing is shown
    assert!(!has(&results(None, 2.5, 2.0), "natural/with"));
    assert!(!has(&results(Some(0.0), 2.5, 2.0), "natural/with"));
    // a full moon over a park path
    let s = results(Some(0.3), 2.5, 2.0);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(text_of(&s, "natural/with").contains("0.30"));
    assert_eq!(text_of(&s, "natural/min"), "2.8 lx");
    assert_eq!(text_of(&s, "natural/avg"), "6.3 lx");
    assert!(text_of(&s, "natural/dim").contains("68"));
    assert!(text_of(&s, "natural/alone").contains("15.0"));
    assert_eq!(fact(&s, "natural", "dim"), "0.680");
    // the luminaires alone do not reach the target: nothing to dim
    let short = results(Some(0.3), 1.5, 2.0);
    assert_eq!(fact(&short, "natural", "dim"), "");
    assert!(has(&short, "natural/alone"));
    // by day the luminaires are not needed
    let day = results(Some(60_000.0), 2.5, 2.0);
    assert!(!has(&day, "natural/alone"));
    assert!(text_of(&day, "natural/with").contains("60\u{202f}000"));
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s = Session::with_model(
            Env::new(lang),
            NaturalLightResults {
                ground_lux: Some(0.3),
                min_lux: 2.5,
                avg_lux: 6.0,
                target: 2.0,
            },
        );
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(!text_of(&s, "natural/dim").contains('{'), "{lang}");
    }
}
