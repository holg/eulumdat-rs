//! The globe's panel: the host's places shown, the search, flying, the
//! city chosen, a place handed back to the tool that asked.

use super::*;
use crate::ui::node::Kind;
use crate::ui::{Session, UiEvent, Value};

fn spot(name: &str, dist_km: f64) -> Spot {
    Spot {
        name: name.into(),
        region: "Zürich".into(),
        country: "Switzerland".into(),
        emoji: "🇨🇭".into(),
        lat: 47.37,
        lon: 8.54,
        dist_km,
        timezone: "Europe/Zurich".into(),
        utc: 1.0,
        dst: "eu".into(),
    }
}

fn panel(lang: &str, asking: Option<&str>) -> Session<GlobePanel> {
    let link: LinkPairs = asking
        .map(|a| vec![("asking".to_string(), a.to_string())])
        .unwrap_or_default();
    let mut s = Session::<GlobePanel>::open(Env::new(lang), &link);
    s.update(|m, _| {
        m.ready = true;
        m.centre = [47.4, 8.5, 1200.0];
        m.around = vec![spot("Winterthur", 20.0), spot("Zürich", 3.0)];
    });
    s
}

fn intents(s: &mut Session<GlobePanel>) -> Vec<(String, serde_json::Value)> {
    s.take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Intent { name, arg } => Some((name, arg)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_nearest_city_is_shown_and_a_search_flies() {
    let mut s = panel("en", None);
    // the nearest of the cities around
    match &s.table().get("chosen/name").unwrap().kind {
        Kind::Label(l) => assert!(l.text.contains("Zürich"), "{}", l.text),
        other => panic!("{other:?}"),
    }
    match &s.table().get("chosen/zone").unwrap().kind {
        Kind::Label(l) => assert_eq!(
            l.text,
            "Time zone Europe/Zurich: UTC+1, summer time as in Europe"
        ),
        other => panic!("{other:?}"),
    }
    // a search: the host's results, one pressed flies there
    s.dispatch(UiEvent::change("search", Value::Text("Zur".into())));
    assert_eq!(s.model().query, "Zur");
    s.update(|m, _| {
        m.found = vec![Found {
            label: "Zürich".into(),
            detail: "City in Switzerland".into(),
            emoji: "🇨🇭".into(),
            lat: 47.37,
            lon: 8.54,
            dist: 1.002,
        }]
    });
    s.dispatch(UiEvent::press("found/f0/go"));
    let sent = intents(&mut s);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, intent::FLY);
    assert_eq!(sent[0].1["dist"], 1.002);
    // a city around: chosen and flown to
    s.dispatch(UiEvent::press("around/list/a0/go"));
    assert_eq!(s.model().chosen, Some(0));
    assert_eq!(intents(&mut s)[0].0, intent::FLY);
    // the daylight sky there
    s.dispatch(UiEvent::press("chosen/daylight"));
    match s.take_effects().as_slice() {
        [Effect::Navigate { route, link }] => {
            assert_eq!(route, "daylight-sky");
            assert!(link.contains(&("skyname".into(), "🇨🇭 Winterthur, Switzerland".into())));
            assert!(link.contains(&("skydst".into(), "eu".into())));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_place_for_the_tool_that_asked() {
    let mut s = panel("de", Some("Tageslichthimmel"));
    assert!(s.table().get("asking").is_some());
    assert!(s.table().get("chosen/daylight").is_none());
    s.dispatch(UiEvent::press("chosen/use"));
    let sent = intents(&mut s);
    assert_eq!(sent[0].0, intent::USE);
    let place: Place = serde_json::from_value(sent[0].1["place"].clone()).unwrap();
    assert_eq!(place.label, "🇨🇭 Zürich, Switzerland");
    assert_eq!((place.utc, place.dst.as_str()), (1.0, "eu"));
    assert_eq!(s.model().place(), Some(place));
    s.dispatch(UiEvent::press("cancel"));
    assert_eq!(intents(&mut s)[0].0, intent::CANCEL);
}

#[test]
fn every_language_and_offsets() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        for asking in [None, Some("Tool")] {
            let s = panel(lang, asking);
            assert!(
                s.table().problems().is_empty(),
                "{lang}: {:?}",
                s.table().problems()
            );
            assert!(s.table().get("credits").is_some());
        }
    }
    assert_eq!(offset_text(1.0), "+1");
    assert_eq!(offset_text(-3.5), "-3:30");
    assert_eq!(offset_text(5.75), "+5:45");
    assert_eq!(coords(-33.87, 151.21), "33.87° S, 151.21° E");
}
