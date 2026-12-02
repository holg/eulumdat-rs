//! Daylight & Sky driven like a renderer drives it: places, a moment, the
//! pictures, the nights, the trace, the link.

use super::*;
use crate::ui::node::{ChoiceProps, GraphicProps, Kind, ValueProps};
use crate::ui::{Effect, EventKind, Session, UiEvent, Value};

fn pairs(link: &[(&str, &str)]) -> LinkPairs {
    link.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn open(link: &[(&str, &str)]) -> Session<DaylightSky> {
    Session::open(Env::new("en"), &pairs(link))
}

fn value(s: &Session<DaylightSky>, id: &str) -> ValueProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Value(v) => v.clone(),
        _ => panic!("{id}: a value"),
    }
}

fn picture(s: &Session<DaylightSky>, id: &str) -> GraphicProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Graphic(g) => g.clone(),
        _ => panic!("{id}: a picture"),
    }
}

fn svg(s: &Session<DaylightSky>, id: &str) -> String {
    let base = picture(s, id).base.expect("a picture");
    match s.resource(&base.id) {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("{id}: {other:?}"),
    }
}

fn rev(s: &Session<DaylightSky>, id: &str) -> u64 {
    picture(s, id).base.expect("a picture").rev
}

fn options(s: &Session<DaylightSky>, id: &str) -> Vec<String> {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, .. }) => {
            options.iter().map(|o| o.key.clone()).collect()
        }
        _ => panic!("a choice"),
    }
}

fn choose(s: &mut Session<DaylightSky>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

const PICTURES: [&str; 6] = [
    "dome",
    "scene_picture",
    "path",
    "timeline",
    "moonlight/night",
    "moonlight/month",
];

#[test]
fn a_summer_noon_in_berlin() {
    let s = open(&[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let m = s.model();
    assert_eq!((m.month, m.day, m.hour), (6, 21, 13.0));
    assert_eq!(m.place().name, "Berlin");
    let sun = m.sun().expect("the sun");
    assert!(
        sun.is_daytime() && (55.0..63.0).contains(&sun.altitude_deg()),
        "{}",
        sun.altitude_deg()
    );
    assert!(value(&s, "regime").text.contains("Daylight"));
    assert!(value(&s, "sun_altitude").text.ends_with('°'));
    // six pictures, each an SVG of its own
    for id in PICTURES {
        let picture = svg(&s, id);
        assert!(
            picture.starts_with("<svg") && picture.ends_with("</svg>"),
            "{id}"
        );
    }
    // the strip has its thirty nights
    let month = svg(&s, "moonlight/month");
    assert!(month.contains("data-night=\"29\"") && !month.contains("data-night=\"30\""));
    // nothing traced yet
    assert!(s.table().get("empty").is_some() && s.table().get("sky_lux").is_none());
    // no picker in this shell: no button for it
    assert!(s.table().get("globe").is_none());
}

#[test]
fn a_winter_midnight_under_a_full_moon() {
    let s = open(&[
        ("skyplace", "berlin"),
        ("skydate", "2026-01-03"),
        ("skytime", "0.5"),
    ]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let m = s.model();
    let (sun, moon) = (m.sun().unwrap(), m.moon().unwrap());
    assert!(!sun.is_daytime() && moon.is_up());
    assert!(
        moon.illuminated_fraction > 0.95,
        "{}",
        moon.illuminated_fraction
    );
    assert!(value(&s, "regime").text.contains("Night"));
    let card = value(&s, "moon");
    assert!(
        card.detail.starts_with("Moonlight") && card.detail.ends_with("lx"),
        "{}",
        card.detail
    );
    // the night it belongs to began the day before, and is a bright one
    let night = m.night().expect("the night");
    assert!(night.moon_max_lux > 0.15 && night.moon_hours_above(0.1) > 6.0);
    let hours = s.table().get("moonlight/hours").unwrap();
    assert!(
        hours
            .facts
            .get("max")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap()
            > 0.15
    );
    assert!(s.table().get("moonlight/times").is_some());
}

#[test]
fn the_clock_moves_the_sun_and_keeps_the_nights() {
    let mut s = open(&[]);
    let before = (
        s.model().sun().unwrap().altitude_deg(),
        rev(&s, "dome"),
        rev(&s, "moonlight/month"),
        rev(&s, "moonlight/night"),
    );
    s.dispatch(UiEvent::change("hour", Value::Num(18.25)));
    assert_eq!(s.model().hour, 18.25);
    assert!(s.model().sun().unwrap().altitude_deg() < before.0 - 10.0);
    // the pictures of the moment are others, the strip of nights is the same
    assert_ne!(rev(&s, "dome"), before.1);
    assert_eq!(rev(&s, "moonlight/month"), before.2);
    // (the night's chart marks the moment: another picture)
    assert_ne!(rev(&s, "moonlight/night"), before.3);
    // a morning hour belongs to the night before: other nights
    s.dispatch(UiEvent::change("hour", Value::Num(3.0)));
    assert_ne!(rev(&s, "moonlight/month"), before.2);
    let first = svg(&s, "moonlight/month");
    assert!(
        first.contains(">20.6<"),
        "the strip begins the evening before"
    );
    // the slider says the time as a clock does
    let Kind::Number(n) = &s.table().get("hour").unwrap().kind else {
        panic!("a number")
    };
    assert_eq!(n.text, "03:00");
}

#[test]
fn places_built_in_typed_and_picked() {
    let mut s = open(&[]);
    let places = options(&s, "place");
    assert_eq!(places.len(), LOCATIONS.len() + 1);
    assert_eq!(places.last().map(String::as_str), Some("custom"));
    choose(&mut s, "place", "sydney");
    assert_eq!(s.model().place().name, "Sydney");
    assert!(s.model().place().latitude_deg < -30.0);
    // midwinter there: the sun stands low at 13:00
    assert!(s.model().sun().unwrap().altitude_deg() < 40.0);
    assert!(s.table().get("lat").is_none());

    // typed coordinates start from the place looked at
    choose(&mut s, "place", "custom");
    assert_eq!(s.model().at, Where::Custom);
    assert!(s.model().custom.0 < -30.0);
    s.dispatch(UiEvent::change("lat", Value::Text("64,15".into())));
    s.dispatch(UiEvent::change("lon", Value::Num(-21.94)));
    s.dispatch(UiEvent::change("utc", Value::Num(0.0)));
    let place = s.model().place();
    assert_eq!(
        (
            place.latitude_deg,
            place.longitude_deg,
            place.utc_offset_hours
        ),
        (64.15, -21.94, 0.0)
    );
    // out of range is held to the globe
    s.dispatch(UiEvent::change("lat", Value::Num(120.0)));
    assert_eq!(s.model().place().latitude_deg, 90.0);
    assert_eq!(s.table().problems(), Vec::<String>::new());

    // a shell with a picker: asked, and its answer is the place
    let mut s: Session<DaylightSky> =
        Session::open(Env::new("en").with_caps(&[CAP_PLACE_PICKER]), &Vec::new());
    s.dispatch(UiEvent::press("globe"));
    assert!(
        matches!(&s.take_effects()[..], [Effect::Intent { name, .. }] if name == intent::PICK_PLACE)
    );
    s.update(|m, _| {
        m.set_place(Place {
            label: "🇨🇭 Zürich, Switzerland".into(),
            lat: 47.37,
            lon: 8.54,
            utc: 1.0,
            dst: "eu".into(),
        })
    });
    assert_eq!(s.model().at, Where::Picked);
    assert!((s.model().place().latitude_deg - 47.37).abs() < 1e-9);
    assert!(options(&s, "place").contains(&"picked".to_string()));
    // it stays offered when another place is looked at
    choose(&mut s, "place", "berlin");
    assert!(options(&s, "place").contains(&"picked".to_string()));
    choose(&mut s, "place", "picked");
    assert_eq!(s.model().at, Where::Picked);
}

#[test]
fn a_tap_on_the_strip_shows_that_night() {
    let tap = |s: &mut Session<DaylightSky>, night: usize| {
        s.dispatch(UiEvent::new(
            "moonlight/month",
            EventKind::Pointer {
                phase: PointerPhase::Tap,
                x: (night as f64 + 0.5) * 900.0 / NIGHTS as f64,
                y: 40.0,
                px_per_unit: 1.0,
                button: 0,
                mods: 0,
            },
        ));
    };
    let mut s = open(&[]);
    tap(&mut s, 12);
    assert_eq!((s.model().month, s.model().day), (7, 3));
    // the strip now begins there
    tap(&mut s, 0);
    assert_eq!((s.model().month, s.model().day), (7, 3));
    // with a morning hour the date is the morning's: the night before it
    let mut s = open(&[("skytime", "2")]);
    tap(&mut s, 0);
    assert_eq!((s.model().month, s.model().day), (6, 21));
    tap(&mut s, 3);
    assert_eq!((s.model().month, s.model().day), (6, 24));
    // a press that is no tap, and one beside the strip, change nothing
    s.dispatch(UiEvent::new(
        "moonlight/month",
        EventKind::Pointer {
            phase: PointerPhase::Down,
            x: 700.0,
            y: 40.0,
            px_per_unit: 1.0,
            button: 0,
            mods: 0,
        },
    ));
    assert_eq!((s.model().month, s.model().day), (6, 24));
}

#[test]
fn the_date_field() {
    let mut s = open(&[]);
    s.dispatch(UiEvent::change("date", Value::Text("2027-02-31".into())));
    assert_eq!(
        (s.model().year, s.model().month, s.model().day),
        (2027, 2, 28)
    );
    s.dispatch(UiEvent::change("date", Value::Text("2028-02-31".into())));
    assert_eq!(
        (s.model().year, s.model().month, s.model().day),
        (2028, 2, 29)
    );
    for odd in ["", "tomorrow", "2027-13-01", "2027-00-10", "27-1-1"] {
        s.dispatch(UiEvent::change("date", Value::Text(odd.into())));
        assert_eq!(
            (s.model().year, s.model().month, s.model().day),
            (2028, 2, 29),
            "{odd}"
        );
    }
    // the shell's date gives the year looked at first
    let mut env = Env::new("en");
    env.today = "2031-03-04".into();
    let s: Session<DaylightSky> = Session::open(env, &Vec::new());
    assert_eq!(
        (s.model().year, s.model().month, s.model().day),
        (2031, 6, 21)
    );
}

#[test]
fn the_scene_under_the_sky() {
    let mut s = open(&[]);
    let road = svg(&s, "scene_picture");
    choose(&mut s, "scene", "room");
    assert_eq!(s.model().scene, SceneKind::Room);
    let room = svg(&s, "scene_picture");
    assert_ne!(road, room);
    assert_eq!(
        s.table()
            .get("scene_picture")
            .unwrap()
            .facts
            .get("scene")
            .map(String::as_str),
        Some("room")
    );
    // the other pictures stay as they are
    let dome = rev(&s, "dome");
    choose(&mut s, "scene", "plaza");
    assert_eq!(rev(&s, "dome"), dome);
}

#[test]
fn the_sky_traced_onto_open_ground() {
    let mut s = open(&[]);
    choose(&mut s, "photons", "50000");
    assert_eq!(s.model().photons, 50_000);
    s.dispatch(UiEvent::change("road", Value::Num(2.0)));
    s.dispatch(UiEvent::press("trace"));
    // (in tests a job is done within the same answer)
    let r = s.model().result.clone().expect("the trace");
    assert!(r.sky_mode && r.is_day && r.regime == "day");
    assert!((60_000.0..140_000.0).contains(&r.sky_lux), "{}", r.sky_lux);
    // (a clear sky with the sun high: bluer than the sun's own light)
    assert!((5000.0..9000.0).contains(&r.cct_k), "{}", r.cct_k);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("empty").is_none());
    assert!(value(&s, "sky_lux").text.ends_with(" lx"));
    assert!(value(&s, "sky_lux").detail.contains("Daylight"));
    assert!(value(&s, "mesopic").detail.contains("2.0"));
    let result = s.table().get("result").unwrap();
    assert_eq!(result.facts.get("regime").map(String::as_str), Some("day"));
    assert!(
        matches!(&s.table().get("stats").unwrap().kind, Kind::Label(l) if l.text.contains("photons"))
    );

    // a moonlit night: a few tenths of a lux
    let mut s = open(&[("skydate", "2026-01-03"), ("skytime", "0.5")]);
    choose(&mut s, "photons", "50000");
    s.dispatch(UiEvent::press("trace"));
    let r = s.model().result.clone().expect("the trace");
    assert!(!r.is_day && r.regime == "moonlit", "{}", r.regime);
    assert!((0.05..0.5).contains(&r.sky_lux), "{}", r.sky_lux);
    assert!(value(&s, "sky_lux").detail.contains("Moonlit"));
}

#[test]
fn the_link_gives_the_same_state_back() {
    let mut s = open(&[
        ("skyplace", "new-york"),
        ("skydate", "2026-10-31"),
        ("skytime", "17.5"),
        ("skyscene", "plaza"),
    ]);
    let m = s.model();
    assert_eq!(m.place().name, "New York");
    assert_eq!(
        (m.month, m.day, m.hour, m.scene),
        (10, 31, 17.5, SceneKind::Plaza)
    );
    let link = s.link();
    let again: Session<DaylightSky> = Session::open(Env::new("en"), &link);
    let n = again.model();
    assert_eq!(n.place().name, "New York");
    assert_eq!(
        (n.month, n.day, n.hour, n.scene),
        (10, 31, 17.5, SceneKind::Plaza)
    );

    // a picked place travels with its name and its clock
    s.update(|m, _| {
        m.set_place(Place {
            label: "Zürich".into(),
            lat: 47.37,
            lon: 8.54,
            utc: 1.0,
            dst: "eu".into(),
        })
    });
    let again: Session<DaylightSky> = Session::open(Env::new("en"), &s.link());
    assert_eq!(again.model().at, Where::Picked);
    assert_eq!(again.model().picked, s.model().picked);
    assert_eq!(again.model().place().dst, DstRule::Eu);

    // typed coordinates: no name
    let typed = open(&[("skylat", "64.15"), ("skylon", "-21.94"), ("skyutc", "0")]);
    assert_eq!(typed.model().at, Where::Custom);
    assert_eq!(typed.model().custom, (64.15, -21.94, 0.0));
    let again: Session<DaylightSky> = Session::open(Env::new("en"), &typed.link());
    assert_eq!(again.model().custom, (64.15, -21.94, 0.0));
    // what a link cannot mean is left aside
    let odd = open(&[
        ("skyplace", "atlantis"),
        ("skytime", "99"),
        ("skyscene", "moon"),
    ]);
    assert_eq!(odd.model().place().name, "Berlin");
    assert_eq!(
        (odd.model().hour, odd.model().scene),
        (23.75, SceneKind::Road)
    );
}

#[test]
fn pictures_for_a_renderer_without_a_style_sheet() {
    // the web draws them in its own theme's colours
    let web: Session<DaylightSky> =
        Session::open(Env::new("en").with_caps(&[CAP_CSS_VARIABLES]), &Vec::new());
    assert!(svg(&web, "path").contains("var(--"));
    // a native renderer gets plain colours, by its appearance
    let light = open(&[]);
    let mut env = Env::new("en");
    env.dark = true;
    let dark: Session<DaylightSky> = Session::open(env, &Vec::new());
    for id in PICTURES {
        assert!(!svg(&light, id).contains("var("), "{id}");
        assert!(!svg(&dark, id).contains("var("), "{id}");
    }
    assert!(svg(&light, "path").contains("#57606a") && svg(&dark, "path").contains("#8b949e"));
    assert_ne!(rev(&light, "path"), rev(&dark, "path"));
}

#[test]
fn every_language_and_a_page_of_a_host() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s: Session<DaylightSky> = Session::open(Env::new(lang), &Vec::new());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(s.table().get("moonlight/summary").is_some(), "{lang}");
    }
    let page = Session::with_model(Env::new("en"), DaylightSky::page());
    assert!(
        matches!(&page.table().get("heading").unwrap().kind, Kind::Label(l) if l.text.contains("Daylight"))
    );
}
