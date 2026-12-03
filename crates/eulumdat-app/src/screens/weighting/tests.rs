//! The weighting screen driven like a renderer drives it: built-in curves,
//! a curve typed in, saved curves, a file, the report, the link.

use super::*;
use crate::app::AppCtx;
use crate::screens::luminaire::sample;
use crate::ui::node::{ChoiceProps, Kind, TableProps, TextAreaProps, ValueProps};
use crate::ui::{EventKind, Session, UiEvent, Value};

fn app() -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample("demo-led-3000k").unwrap());
    app
}

fn open_in(app: &AppCtx, link: &[(&str, &str)]) -> Session<Weighting> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut env = Env::new("en").in_app(app);
    env.today = "2026-12-03".into();
    Session::open(env, &link)
}

fn value(s: &Session<Weighting>, id: &str) -> ValueProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Value(v) => v.clone(),
        _ => panic!("{id}: a value"),
    }
}

fn table(s: &Session<Weighting>, id: &str) -> TableProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("{id}: a table"),
    }
}

fn editor(s: &Session<Weighting>) -> TextAreaProps {
    match &s.table().get("edit/editor").expect("the editor").kind {
        Kind::TextArea(t) => t.clone(),
        _ => panic!("a text area"),
    }
}

fn curves(s: &Session<Weighting>) -> (String, Vec<String>) {
    match &s.table().get("curve").expect("the selector").kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("a choice"),
    }
}

fn choose(s: &mut Session<Weighting>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

fn type_in(s: &mut Session<Weighting>, text: &str) {
    s.dispatch(UiEvent::change("edit/editor", Value::Text(text.into())));
}

fn fact<'a>(s: &'a Session<Weighting>, id: &str, key: &str) -> &'a str {
    s.table()
        .get(id)
        .unwrap_or_else(|| panic!("{id}"))
        .facts
        .get(key)
        .map_or("", String::as_str)
}

const MINE: &str = "# name: mine\n380 0\n400 0.5\n450 1\n500 0.5\n600 0.2\n700 0\n";

#[test]
fn protoporphyrin_first_and_every_built_in_curve() {
    let app = app();
    let mut s = open_in(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    let (chosen, offered) = curves(&s);
    assert_eq!(chosen, "builtin:ppix");
    assert_eq!(offered.len(), builtin_curves().len() + 1);
    // the demo LED against incandescent light, as the old view gave it
    let ratio: f64 = fact(&s, "dose", "ratio").parse().unwrap();
    assert!((ratio - 0.68).abs() < 0.02, "{ratio}");
    assert!(value(&s, "dose").text.contains("0.68"));
    assert_eq!(s.table().get("dose").unwrap().hook, "weighting-card");
    let shares: Vec<f64> = ["short", "mid", "long"]
        .iter()
        .map(|k| fact(&s, "bands", k).parse().unwrap())
        .collect();
    assert!(
        (shares.iter().sum::<f64>() - 1.0).abs() < 1e-3,
        "{shares:?}"
    );
    // where the curve comes from
    let meta = table(&s, "meta");
    assert!(meta.rows.iter().any(|r| r.cells[1].contains("Sernicola")));
    assert!(s.resource("chart").is_some());
    // the editor holds the curve's text
    assert!(editor(&s).text.contains("# id: ppix") && editor(&s).mono);
    // the link names the preset
    assert_eq!(
        s.link(),
        vec![("weighting".to_string(), "ppix".to_string())]
    );

    for curve in builtin_curves() {
        let id = curve.id().unwrap().to_string();
        choose(&mut s, "curve", &format!("builtin:{id}"));
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{id}");
        assert_eq!(s.model().choice, Choice::Builtin(id.clone()));
        assert!(s.model().errors().is_empty(), "{id}");
        assert!(
            s.table().get("dose").is_some() || s.table().get("none").is_some(),
            "{id}"
        );
    }
    // melanopic: against D65, the α-opic DER
    choose(&mut s, "curve", "builtin:melanopic");
    let der: f64 = fact(&s, "dose", "reference-ratio").parse().unwrap();
    assert!((0.3..0.6).contains(&der), "{der}");
    let again = open_in(&app, &[("weighting", "melanopic")]);
    assert_eq!(curves(&again).0, "builtin:melanopic");
}

#[test]
fn a_curve_typed_in() {
    let app = app();
    let mut s = open_in(&app, &[]);
    type_in(&mut s, MINE);
    assert_eq!(s.model().choice, Choice::Editor);
    assert!(s.model().errors().is_empty());
    assert_eq!(curves(&s).0, "editor");
    assert!(s.table().get("edit/points").is_some());
    let good: f64 = fact(&s, "dose", "ratio").parse().unwrap();
    assert!(good > 0.0);
    // the text is kept for the next time
    assert!(s.take_effects().iter().any(
        |e| matches!(e, Effect::Store { key, value: Some(v) } if key == DRAFT_KEY && v == MINE)
    ));
    assert!(s.link().is_empty());

    // a bad line: named with its number, the last good result stays
    type_in(&mut s, "380 0\n400 abc\n450 1\n500 0.5\n600 0.2\n700 0\n");
    assert!(!s.model().errors().is_empty());
    let remarks = editor(&s).diagnostics;
    assert_eq!(remarks.len(), 1);
    assert_eq!(remarks[0].line, 2);
    assert!(remarks[0].message.contains("abc"));
    // (the notice says the curve is not read; the line's remark says why)
    assert!(
        matches!(&s.table().get("edit/errors").unwrap().kind, Kind::Notice(n) if n.text.is_empty())
    );
    assert_eq!(fact(&s, "dose", "ratio").parse::<f64>().unwrap(), good);
    assert!(!s.table().get("edit/save").unwrap().enabled);
    // too few points: a remark on the whole curve
    type_in(&mut s, "400 1\n500 0\n");
    assert!(editor(&s).diagnostics.is_empty() && !s.model().errors().is_empty());
    assert!(
        matches!(&s.table().get("edit/errors").unwrap().kind, Kind::Notice(n) if !n.text.is_empty())
    );
}

#[test]
fn curves_saved_and_deleted() {
    let app = app();
    let mut s = open_in(&app, &[]);
    type_in(&mut s, MINE);
    s.take_effects();
    // (the name field still holds the built-in curve's name)
    assert!(s.table().get("edit/save").unwrap().enabled);
    // no name: nothing to save under
    s.dispatch(UiEvent::change("edit/name", Value::Text("  ".into())));
    assert!(!s.table().get("edit/save").unwrap().enabled);
    s.dispatch(UiEvent::change("edit/name", Value::Text("mine".into())));
    assert!(s.table().get("edit/save").unwrap().enabled);
    s.dispatch(UiEvent::press("edit/save"));
    assert_eq!(s.model().saved.len(), 1);
    assert_eq!(s.model().choice, Choice::Saved("mine".into()));
    let effects = s.take_effects();
    let Some(Effect::Store {
        value: Some(json), ..
    }) = effects
        .iter()
        .find(|e| matches!(e, Effect::Store { key, .. } if key == SAVED_KEY))
    else {
        panic!("{effects:?}")
    };
    let kept: Vec<SavedCurve> = serde_json::from_str(json).unwrap();
    assert_eq!(kept[0].name, "mine");
    assert!(curves(&s).1.contains(&"saved:mine".to_string()));
    assert!(s.table().get("edit/status").is_some() && s.table().get("edit/delete").is_some());

    // the next time the app has it
    let mut env = Env::new("en").in_app(&app);
    env.stored.insert(SAVED_KEY.into(), json.clone());
    env.stored.insert(DRAFT_KEY.into(), MINE.into());
    let mut again: Session<Weighting> = Session::open(env, &Vec::new());
    assert_eq!(again.model().saved.len(), 1);
    assert_eq!(again.model().choice, Choice::Editor);
    assert_eq!(editor(&again).text, MINE);
    // a built-in one, then the saved one again: its text is back
    choose(&mut again, "curve", "builtin:melanopic");
    assert!(editor(&again).text.contains("melanopic"));
    choose(&mut again, "curve", "saved:mine");
    assert_eq!(editor(&again).text, MINE);
    assert_eq!(again.model().name, "mine");
    // deleted: gone from the list and from what the app keeps
    again.take_effects();
    again.dispatch(UiEvent::press("edit/delete"));
    assert!(again.model().saved.is_empty());
    assert!(again.take_effects().iter().any(
        |e| matches!(e, Effect::Store { key, value: Some(v) } if key == SAVED_KEY && v == "[]")
    ));
    assert!(again.table().get("edit/delete").is_none());
}

#[test]
fn a_file_fills_the_editor_and_the_curve_is_copied() {
    let app = app();
    let mut s = open_in(&app, &[]);
    s.dispatch(UiEvent::change("edit/name", Value::Text(String::new())));
    s.dispatch(UiEvent::new(
        "edit/load",
        EventKind::File {
            token: "t1".into(),
            name: "filter.csv".into(),
            size: 10,
        },
    ));
    assert!(s
        .take_effects()
        .contains(&Effect::ReadFile { token: "t1".into() }));
    s.give("file:t1", MINE.as_bytes().to_vec());
    assert_eq!(editor(&s).text, MINE);
    assert_eq!(s.model().choice, Choice::Editor);
    assert_eq!(s.model().name, "filter");
    s.take_effects();
    s.dispatch(UiEvent::press("edit/copy"));
    let effects = s.take_effects();
    assert!(
        matches!(&effects[..], [Effect::CopyText { text }] if text.contains("450")),
        "{effects:?}"
    );
    assert_eq!(s.model().status, Status::Copied);
}

#[test]
fn the_report_and_the_observer() {
    let app = app();
    let mut s = open_in(&app, &[]);
    s.dispatch(UiEvent::press("report"));
    let effects = s.take_effects();
    assert!(
        matches!(&effects[..], [Effect::Report { name, typst }] if name == "spectral_weighting_ppix.pdf" && typst == "typst"),
        "{effects:?}"
    );
    assert!(s.model().report_busy && !s.table().get("report").unwrap().enabled);
    let Some(Resource::Text { text: source, .. }) = s.resource("typst") else {
        panic!("the report's source")
    };
    assert!(source.contains("Sernicola") && source.contains("2026-12-03"));
    s.dispatch(UiEvent::new(
        "root",
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": false}),
        },
    ));
    assert!(!s.model().report_busy && s.table().get("report_failed").is_some());

    // the 10° observer changes what a lux is, and so the dose per lux
    assert!(s.table().get("observer_note").is_none());
    let v2: f64 = fact(&s, "dose", "ratio").parse().unwrap();
    app.update(|a| a.observer = Observer::V10);
    s.poll();
    let v10: f64 = fact(&s, "dose", "ratio").parse().unwrap();
    assert!((v2 - v10).abs() > 1e-4, "{v2} {v10}");
    assert_eq!(
        s.table().get("observer_note").map(|n| n.hook.as_str()),
        Some("weighting-observer-note")
    );
    let Some(Resource::Text { text: source, .. }) = s.resource("typst") else {
        panic!()
    };
    assert!(source.contains("10.1038/s41598-026-79196-5"));
}

#[test]
fn a_hosts_spectrum_and_its_own_comparison() {
    let mut model = Weighting::page(
        &Env::new("en"),
        &vec![("wcmp".to_string(), "1".to_string())],
    );
    model.hosted = true;
    model.host_compare = Some("Compare sources".into());
    let mut s = Session::with_model(Env::new("en"), model);
    // the link asked for the comparison: the host shows it, the screen its switch
    assert!(s.model().shows_compare());
    assert!(s.table().get("mode").is_some() && s.table().get("curve").is_none());
    assert_eq!(s.link(), vec![("wcmp".to_string(), "1".to_string())]);
    choose(&mut s, "mode", "one");
    assert!(!s.model().shows_compare() && s.table().get("curve").is_some());
    // no spectrum yet
    assert!(s.table().get("none").is_some() && s.table().get("dose").is_none());
    let lamp = sample("demo-led-3000k").unwrap();
    let (spectrum, _) = spectrum_of(&lamp.doc);
    s.update(|m, _| m.show(Some((Arc::new(spectrum), SpectrumOrigin::Sample)), "A lamp"));
    assert!(s.table().get("dose").is_some());
    // a sample spectrum says so
    assert!(s.table().get("origin").is_some());
    // without a host's comparison there is no switch
    let alone = open_in(&app(), &[("wcmp", "1")]);
    assert!(alone.table().get("mode").is_none() && alone.table().get("curve").is_some());
}

#[test]
fn every_language() {
    let app = app();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let s: Session<Weighting> = Session::open(Env::new(lang).in_app(&app), &Vec::new());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(s.table().get("dose").is_some(), "{lang}");
    }
}
