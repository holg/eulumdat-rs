//! Time zones as the app keeps them, and the places of the database.

use super::*;

#[test]
fn time_zones_as_the_app_keeps_them() {
    assert_eq!(zone("Europe/Berlin", 13.4, 2026), (1.0, "eu"));
    assert_eq!(zone("Europe/London", -0.1, 2026), (0.0, "eu"));
    assert_eq!(zone("America/New_York", -74.0, 2026), (-5.0, "us"));
    assert_eq!(zone("Australia/Sydney", 151.2, 2026), (10.0, "south"));
    assert_eq!(zone("Asia/Kolkata", 77.2, 2026), (5.5, "none"));
    assert_eq!(zone("Asia/Shanghai", 121.5, 2026), (8.0, "none"));
    // unknown: the longitude's hour
    assert_eq!(zone("Nowhere/Atlantis", -31.0, 2026), (-2.0, "none"));
    assert_eq!(zone_of("NW · Europe/Berlin"), "Europe/Berlin");
    assert_eq!(zone_of("Europe/Zurich"), "Europe/Zurich");
    assert_eq!(zone_of("BY"), "");
}

#[test]
fn places_of_the_database() {
    let t = std::time::Instant::now();
    let earth = prepare();
    eprintln!(
        "prepared in {:.1} s ({} px)",
        t.elapsed().as_secs_f32(),
        earth.width
    );
    assert!(prepared());
    let found = search("Zürich", 8);
    assert!(
        found
            .iter()
            .any(|f| f.label.contains("Zürich") || f.label.contains("Zurich")),
        "{found:?}"
    );
    // the cities around Lüdinghausen with their zone
    let n = places::nearby(data::db(), 51.77, 7.44, 30.0, view::LABELS, AROUND);
    assert!(!n.places.is_empty());
    let tz = zone_of(&n.places[0].detail);
    assert_eq!(tz, "Europe/Berlin", "{:?}", n.places[0].detail);
    // the panel's side: a search followed, a place given back
    let mut host = Host::default();
    let mut panel = GlobePanel {
        query: "Sydney".into(),
        ..Default::default()
    };
    assert!(host.follow(&mut panel));
    assert!(!panel.found.is_empty());
    assert!(!host.follow(&mut panel));
    let picked = host.intent(
        intent::USE,
        &serde_json::json!({ "place": { "label": "🇦🇺 Sydney, Australia", "lat": -33.87,
            "lon": 151.21, "utc": 10.0, "dst": "south" } }),
    );
    match picked {
        Some(Picked::Place(p)) => assert_eq!(p.dst, "south"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        host.intent(intent::CANCEL, &serde_json::Value::Null),
        Some(Picked::Cancelled)
    );
}
