//! The Spectral screen driven like a renderer drives it: a measured
//! spectrum, one made up from a colour temperature, a host's own view.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::{ChoiceProps, GraphicProps, Kind, TableProps, ValueProps};
use crate::ui::{EventKind, Session, UiEvent, Value};

const SPD: &str = include_str!("../../../demo/demo_led_3000k.spd");

fn open_in(app: &AppCtx, link: &[(&str, &str)]) -> Session<Spectral> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en").in_app(app), &link)
}

fn with(id: &str) -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample(id).unwrap());
    app
}

fn views(s: &Session<Spectral>) -> (String, Vec<String>) {
    match &s.table().get("view").expect("the chooser").kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("a choice"),
    }
}

fn value(s: &Session<Spectral>, id: &str) -> ValueProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Value(v) => v.clone(),
        _ => panic!("{id}: a value"),
    }
}

fn table(s: &Session<Spectral>, id: &str) -> TableProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("{id}: a table"),
    }
}

fn picture(s: &Session<Spectral>, id: &str) -> (GraphicProps, String) {
    let Kind::Graphic(g) = &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind else {
        panic!("{id}: a picture")
    };
    let svg = match s.resource(&g.base.as_ref().expect("a base").id) {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("{id}: {other:?}"),
    };
    (g.clone(), svg)
}

fn file(s: &Session<Spectral>) -> String {
    match s.resource("file") {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("the file: {other:?}"),
    }
}

fn choose(s: &mut Session<Spectral>, key: &str) {
    s.dispatch(UiEvent::change("view", Value::Text(key.into())));
}

fn fact<'a>(s: &'a Session<Spectral>, id: &str, key: &str) -> &'a str {
    s.table()
        .get(id)
        .unwrap_or_else(|| panic!("{id}"))
        .facts
        .get(key)
        .map_or("", String::as_str)
}

#[test]
fn without_a_luminaire_it_says_so() {
    let s = open_in(&AppCtx::new(), &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("empty").is_some() && s.table().get("view").is_none());
}

#[test]
fn a_measured_spectrum_in_four_views() {
    let app = with("demo-led-3000k");
    let mut s = open_in(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert_eq!(
        views(&s),
        (
            "spd".to_string(),
            ["spd", "metrics", "colour-quality", "tm30-hue"]
                .map(String::from)
                .to_vec()
        )
    );
    assert_eq!(fact(&s, "origin", "origin"), "measured");
    // the spectrum's picture, and its colour quality in a line
    let (_, spd) = picture(&s, "spd");
    assert!(spd.starts_with("<svg"));
    assert_eq!(fact(&s, "summary", "rf"), "82.6");
    assert_eq!(fact(&s, "summary", "cct"), "3021");
    assert_eq!(value(&s, "ra").text, "82");
    assert_eq!(value(&s, "r9").text, "10");
    // nothing to attach: it has its spectrum
    assert!(s.table().get("attach").is_none());
    assert!(file(&s).starts_with("<svg"));
    assert_eq!(s.model().shown_file(), Some("spectral_diagram.svg"));

    // what it is made of
    choose(&mut s, "metrics");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(value(&s, "range").text.ends_with("nm"));
    let der: f64 = fact(&s, "melanopic", "der").parse().unwrap();
    assert!((0.3..0.6).contains(&der), "{der}");
    assert!(!value(&s, "melanopic").detail.contains("Estimated"));
    let (bars, svg) = picture(&s, "par/bars");
    assert!(svg.matches("<rect").count() == 6 && bars.world[3] > 60.0);
    let par: f64 = fact(&s, "par", "par").parse().unwrap();
    assert!(par > 90.0, "{par}");
    assert!(s.table().get("plants/far_red").is_some());

    // colour quality: the card, R1 to R15
    choose(&mut s, "colour-quality");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let (card, svg) = picture(&s, "card");
    assert!(svg.starts_with("<svg") && card.world[2] == 1000.0 && card.world[3] > 400.0);
    assert_eq!(fact(&s, "card", "rf"), "82.6");
    let ri = table(&s, "ri/values");
    assert_eq!((ri.columns.len(), ri.rows.len()), (15, 1));
    assert_eq!(ri.rows[0].cells[8], "10");
    assert_eq!(s.model().shown_file(), Some("colour_quality.svg"));
    s.dispatch(UiEvent::press("save"));
    assert_eq!(
        s.take_effects(),
        [Effect::SaveFile {
            name: "colour_quality.svg".into(),
            mime: "image/svg+xml".into(),
            resource: "file".into()
        }]
    );
    // (the saved card is the light one)
    assert!(file(&s).contains("Colour quality"));

    // hue by hue
    choose(&mut s, "tm30-hue");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(picture(&s, "hue").1.starts_with("<svg"));
    let bins = table(&s, "bins");
    assert_eq!((bins.columns.len(), bins.rows.len()), (4, 16));
    assert!(bins.rows[0].cells[2].ends_with('%'));
    // the link says the view, and gives it back
    assert_eq!(
        s.link(),
        vec![("spectralview".to_string(), "tm30-hue".to_string())]
    );
    let again = open_in(&app, &[("spectralview", "tm30-hue")]);
    assert_eq!(views(&again).0, "tm30-hue");
    // older names of the views still open them
    assert_eq!(
        views(&open_in(&app, &[("spectralview", "tm30")])).0,
        "colour-quality"
    );
}

#[test]
fn a_spectrum_made_up_from_the_colour_temperature() {
    let app = with("fluorescent-luminaire");
    let mut s = open_in(&app, &[("spectralview", "colour-quality")]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // no measured spectrum: no colour quality to show, the SPD instead
    let (shown, offered) = views(&s);
    assert_eq!(shown, "spd");
    assert_eq!(offered, ["spd", "metrics"]);
    assert_ne!(fact(&s, "origin", "origin"), "measured");
    assert!(s.table().get("summary").is_none());
    assert!(picture(&s, "spd").1.starts_with("<svg"));
    // the melanopic value is an estimate then
    choose(&mut s, "metrics");
    if s.table().get("melanopic").is_some() {
        assert!(value(&s, "melanopic").detail.contains("Estimated"));
    }
    // the maker's spectrum file: attached, and the link's view is there
    choose(&mut s, "spd");
    s.dispatch(UiEvent::new(
        "attach",
        EventKind::File {
            token: "t1".into(),
            name: "lamp.spd".into(),
            size: 10,
        },
    ));
    assert_eq!(s.take_effects(), [Effect::ReadFile { token: "t1".into() }]);
    s.give("file:t1", SPD.as_bytes().to_vec());
    assert_eq!(fact(&s, "origin", "origin"), "measured");
    assert_eq!(views(&s).1.len(), 4);
    assert!(s.table().get("attached").is_some() && s.table().get("attach").is_none());
    assert_eq!(fact(&s, "summary", "cct"), "3021");
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_host_adds_a_view_of_its_own() {
    let app = with("demo-led-3000k");
    let mut s = open_in(&app, &[("spectralview", "weighting")]);
    // not offered yet: the first view meanwhile
    assert_eq!(views(&s).0, "spd");
    assert!(s.model().host_view().is_none());
    s.update(|m, _| m.host_views = vec![("weighting".into(), "Spectral weighting".into())]);
    // offered after the metrics, and shown as the link asked
    assert_eq!(
        views(&s),
        (
            "weighting".to_string(),
            ["spd", "metrics", "weighting", "colour-quality", "tm30-hue"]
                .map(String::from)
                .to_vec()
        )
    );
    assert_eq!(s.model().host_view(), Some("weighting"));
    // the screen shows nothing of its own then: the host does
    assert!(s.table().get("spd").is_none() && s.table().get("card").is_none());
    assert_eq!(s.model().shown_file(), None);
    assert_eq!(
        s.link(),
        vec![("spectralview".to_string(), "weighting".to_string())]
    );
    // the spectrum it works on is there to read
    let (spectrum, origin) = s.model().spectrum().unwrap();
    assert!(spectrum.wavelengths.len() > 50 && origin == Origin::Measured);
    choose(&mut s, "metrics");
    assert!(s.model().host_view().is_none() && s.table().get("range").is_some());
    choose(&mut s, "weighting");
    assert_eq!(s.model().host_view(), Some("weighting"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn a_grow_light_and_what_a_spectrum_warns_of() {
    // a grow light by its description: the PAR badge and bands
    let mut luminaire = sample("demo-led-3000k").unwrap();
    let mut doc = (*luminaire.doc).clone();
    doc.header.description = Some("Horticultural LED top light".into());
    luminaire.doc = std::sync::Arc::new(doc);
    let app = AppCtx::new();
    app.set_luminaire(luminaire);
    let s = open_in(&app, &[]);
    assert!(s.table().get("badge_par").is_some());
    let plain = open_in(&with("demo-led-3000k"), &[]);
    assert!(plain.table().get("badge_par").is_none());
    assert_ne!(picture(&s, "spd").1, picture(&plain, "spd").1);
    // a sample spectrum: nothing known of the luminaire's colour
    let (sample_spectrum, _) = (sample_led_spectrum(), ());
    assert_eq!(sample_spectrum.wavelengths.len(), 81);
    let metrics = SpectralMetrics::from_spd(&sample_spectrum);
    assert!(!metrics.thermal_warning && !metrics.uv_warning);
}

#[test]
fn every_language_in_both_appearances() {
    let app = with("demo-led-3000k");
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        for dark in [false, true] {
            let mut env = Env::new(lang).in_app(&app);
            env.dark = dark;
            let mut s: Session<Spectral> = Session::open(env, &Vec::new());
            for view in View::ALL {
                choose(&mut s, view.id());
                assert_eq!(
                    s.table().problems(),
                    Vec::<String>::new(),
                    "{lang} {view:?}"
                );
            }
        }
    }
    // the card wears the appearance and the language
    let card = |lang: &str, dark: bool| {
        let mut env = Env::new(lang).in_app(&app);
        env.dark = dark;
        let s: Session<Spectral> = Session::open(
            env,
            &vec![("spectralview".to_string(), "colour-quality".to_string())],
        );
        picture(&s, "card").1
    };
    assert_ne!(card("en", false), card("en", true));
    assert_ne!(card("en", false), card("de", false));
}
