//! The Spectrum Lab driven like a renderer drives it: presets, the
//! luminaire's own spectrum, a file attached, both observers, the trace.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::{ChoiceProps, Kind, ValueProps};
use crate::ui::{EventKind, Session, UiEvent, Value};

const SPD: &str = include_str!("../../../demo/demo_led_3000k.spd");

fn open_in(app: &AppCtx, link: &[(&str, &str)]) -> Session<SpectrumLab> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en").in_app(app), &link)
}

fn value(s: &Session<SpectrumLab>, id: &str) -> ValueProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Value(v) => v.clone(),
        _ => panic!("{id}: a value"),
    }
}

fn options(s: &Session<SpectrumLab>, id: &str) -> (String, Vec<String>) {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("a choice"),
    }
}

fn choose(s: &mut Session<SpectrumLab>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

fn pick(s: &mut Session<SpectrumLab>, node: &str, name: &str, token: &str) {
    s.dispatch(UiEvent::new(
        node,
        EventKind::File {
            token: token.into(),
            name: name.into(),
            size: 10,
        },
    ));
}

#[test]
fn a_preset_without_a_luminaire() {
    let app = AppCtx::new();
    let mut s = open_in(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let (chosen, sources) = options(&s, "source");
    assert_eq!(sources.len(), PRESETS.len());
    assert_eq!(chosen, s.model().preset.slug());
    // both observers for the spectrum shown
    let c = *s.model().observer().expect("the observers");
    assert!(c.ler > 200.0 && c.ler10 > c.ler && c.gross > 0.0 && c.ratio > 1.0);
    let card = s.table().get("observer").unwrap();
    assert_eq!(card.hook, "observer-card");
    assert_eq!(card.facts.get("delta"), Some(&format!("{:.4}", c.gross)));
    assert!(value(&s, "observer/ler").text.ends_with("lm/W"));
    s.dispatch(UiEvent::press("observer/method"));
    assert_eq!(
        s.take_effects(),
        [Effect::OpenUrl {
            url: OBSERVER_DOI_URL.into()
        }]
    );
    // nothing to attach a spectrum to
    assert!(!s.table().get("attach").unwrap().enabled);
    // the link names the preset
    assert_eq!(s.link(), vec![("spd".to_string(), s.model().preset.slug())]);
    // traced: a bare emitter carries the spectrum
    choose(&mut s, "photons", "50000");
    s.dispatch(UiEvent::press("trace"));
    let r = s.model().result.clone().expect("the trace");
    assert!(
        !r.sky_mode && (2000.0..7000.0).contains(&r.cct_k),
        "{}",
        r.cct_k
    );
    // an emitter that shines all around: half of it goes up
    assert!((40.0..60.0).contains(&r.ulor), "{}", r.ulor);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("empty").is_none());
    assert!(value(&s, "cct").text.ends_with(" K"));
    assert!(value(&s, "dark_sky/ulor").text.ends_with('%'));
    assert!(s
        .table()
        .get("dark_sky")
        .unwrap()
        .facts
        .contains_key("meets"));
}

#[test]
fn the_luminaires_own_spectrum_comes_first() {
    let app = AppCtx::new();
    app.set_luminaire(sample("demo-led-3000k").unwrap());
    let mut s = open_in(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let (chosen, sources) = options(&s, "source");
    assert_eq!((chosen.as_str(), sources.len()), ("own", PRESETS.len() + 1));
    assert!(s.model().shows_own());
    assert!(s.link().is_empty());
    let own = s.model().observer().unwrap().ler;
    // traced with its own distribution and spectrum
    choose(&mut s, "photons", "50000");
    s.dispatch(UiEvent::press("trace"));
    let r = s.model().result.clone().unwrap();
    assert!((2900.0..3150.0).contains(&r.cct_k), "{}", r.cct_k);
    // a downlight: next to nothing goes up
    assert!(r.ulor < 5.0, "{}", r.ulor);
    // a preset instead: other observers' numbers, named in the link
    let last = SpdPreset(PRESETS.len() - 1).slug();
    choose(&mut s, "source", &last);
    assert!(!s.model().shows_own());
    assert_eq!(s.link(), vec![("spd".to_string(), last.clone())]);
    if PRESETS.len() > 1 {
        assert_ne!(s.model().observer().unwrap().ler, own);
    }
    choose(&mut s, "source", "own");
    assert!(s.model().shows_own());
    // a link's preset wins over the own spectrum
    let linked = open_in(&app, &[("spd", &last)]);
    assert!(!linked.model().shows_own());
    assert_eq!(options(&linked, "source").0, last);
    // an unknown preset in a link: left aside
    let odd = open_in(&app, &[("spd", "no-such-lamp")]);
    assert!(odd.model().shows_own());
}

#[test]
fn a_spectrum_file_is_attached_to_the_luminaire() {
    let app = AppCtx::new();
    app.set_luminaire(sample("fluorescent-luminaire").unwrap());
    let mut s = open_in(&app, &[]);
    assert!(!s.model().shows_own() && options(&s, "source").1.len() == PRESETS.len());
    assert!(s.table().get("attach").unwrap().enabled);
    pick(&mut s, "attach", "lamp.spd", "t1");
    assert_eq!(s.take_effects(), [Effect::ReadFile { token: "t1".into() }]);
    s.give("file:t1", SPD.as_bytes().to_vec());
    // the app's luminaire has it now: every tool sees it
    let doc = app.luminaire().unwrap().doc;
    assert!(doc
        .emitters
        .iter()
        .any(|e| e.spectral_distribution.is_some()));
    assert!(s.model().shows_own());
    assert_eq!(options(&s, "source").0, "own");
    assert!(
        matches!(&s.table().get("attached").unwrap().kind, Kind::Notice(n) if n.text.contains("lamp.spd"))
    );
    // its photometry is as it was
    assert_eq!(
        app.luminaire().unwrap().ldt.intensities.len(),
        sample("fluorescent-luminaire")
            .unwrap()
            .ldt
            .intensities
            .len()
    );
    // what is no spectrum says so, and nothing changes
    pick(&mut s, "attach", "notes.csv", "t2");
    s.give("file:t2", b"hello, world".to_vec());
    assert!(
        matches!(&s.table().get("error").unwrap().kind, Kind::Notice(n) if n.text.contains("notes.csv"))
    );
    assert!(s.table().get("attached").is_none());
    assert!(s.model().shows_own());
}

#[test]
fn a_host_attaches_files_and_imports_charts_its_own_way() {
    let app = AppCtx::new();
    app.set_luminaire(sample("road-luminaire").unwrap());
    let mut model = SpectrumLab::page();
    model.attach.host_attaches = true;
    let env = Env::new("en").in_app(&app).with_caps(&[CAP_CHART_IMPORT]);
    let mut s = Session::with_model(env, model);
    assert!(s.table().get("heading").is_some());
    pick(&mut s, "attach", "lamp.spdx", "t5");
    let effects = s.take_effects();
    assert!(
        matches!(&effects[..], [Effect::Intent { name, arg }]
            if name == intent::ATTACH_SPECTRUM && arg["token"] == "t5" && arg["name"] == "lamp.spdx"),
        "{effects:?}"
    );
    pick(&mut s, "chart", "datasheet.pdf", "t6");
    let effects = s.take_effects();
    assert!(
        matches!(&effects[..], [Effect::Intent { name, arg }]
            if name == intent::IMPORT_CHART && arg["name"] == "datasheet.pdf"),
        "{effects:?}"
    );
    // the host's luminaire comes back with the spectrum: it is shown
    app.attach_spectrum("lamp.spd", SPD).unwrap();
    s.poll();
    assert!(s.model().shows_own());
    // a shell without a digitizer offers none
    let plain = open_in(&app, &[]);
    assert!(plain.table().get("chart").is_none());
}

#[test]
fn every_language() {
    let app = AppCtx::new();
    app.set_luminaire(sample("demo-led-3000k").unwrap());
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s: Session<SpectrumLab> = Session::open(Env::new(lang).in_app(&app), &Vec::new());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(s.table().get("observer/explain").is_some(), "{lang}");
    }
}
