//! The Compare screen: a second luminaire from the built-in ones, a file or
//! a host's list; ten views; cuts that go together; the numbers; the report.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::SAMPLES;
use crate::ui::node::{ChoiceProps, GraphicProps, Kind, TableProps};
use crate::ui::{EventKind, Session, UiEvent, Value};

fn app_with(id: &str) -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(sample(id).unwrap());
    app
}

fn open(app: &AppCtx, link: &[(&str, &str)]) -> Session<Compare> {
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(Env::new("en").in_app(app), &link)
}

fn picture(s: &Session<Compare>, id: &str) -> GraphicProps {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Graphic(p) => p.clone(),
        _ => panic!("a graphic"),
    }
}

fn svg(s: &Session<Compare>, id: &str) -> String {
    let base = picture(s, id).base.expect("a picture");
    match s.resource(&base.id) {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("{id}: {other:?}"),
    }
}

fn metrics(s: &Session<Compare>) -> TableProps {
    match &s.table().get("metrics").expect("the numbers").kind {
        Kind::Table(t) => t.clone(),
        _ => panic!("a table"),
    }
}

fn choose(s: &mut Session<Compare>, node: &str, key: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(key.into())));
}

#[test]
fn a_second_luminaire_from_the_built_in_ones() {
    let app = app_with("road-luminaire");
    let mut s = open(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("none").is_some() && s.table().get("metrics").is_none());
    let Kind::Choice(ChoiceProps { options, .. }) = &s.table().get("with/other").unwrap().kind
    else {
        panic!("a choice")
    };
    assert_eq!(options.len(), crate::demo::samples().len());
    choose(&mut s, "with/other", "projector");
    // it is the app's: any tool can hand over what to compare with
    assert_eq!(app.other().map(|l| l.name), Some("projector.ldt".into()));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("none").is_none());
    let comparison = s.model().comparison().expect("the numbers").clone();
    assert_eq!(metrics(&s).rows.len(), comparison.metrics.len());
    assert!(comparison.similarity_score < 0.9);
    // an overlay of both, named
    let overlay = svg(&s, "overlay");
    assert!(overlay.contains("road_luminaire.ldt") && overlay.contains("projector.ldt"));
    // the same luminaire twice: alike in everything
    app.set_other(app.luminaire());
    s.poll();
    let same = s.model().comparison().unwrap();
    assert!((same.similarity_score - 1.0).abs() < 1e-9);
    assert!(metrics(&s).rows.iter().all(|r| r.tone == Tone::Normal));
    // and none again
    s.dispatch(UiEvent::press("with/clear"));
    assert!(app.other().is_none() && s.table().get("none").is_some());
}

#[test]
fn every_view_draws_in_every_language() {
    let app = app_with("road-luminaire");
    app.set_other(sample("wiki-batwing"));
    for lang in ["en", "de", "zh"] {
        let mut s: Session<Compare> = Session::open(Env::new(lang).in_app(&app), &Vec::new());
        for mode in Mode::ALL {
            choose(&mut s, "mode", mode.id());
            assert_eq!(s.model().mode, mode);
            assert_eq!(
                s.table().problems(),
                Vec::<String>::new(),
                "{lang} {mode:?}"
            );
            if mode.overlaid() {
                assert!(svg(&s, "overlay").starts_with("<svg"), "{lang} {mode:?}");
                assert!(s.table().get("pair").is_none());
            } else {
                let (a, b) = (svg(&s, "a"), svg(&s, "b"));
                assert!(a.starts_with("<svg") && b.starts_with("<svg") && a != b);
                assert!(s.table().get("overlay").is_none());
            }
        }
    }
}

#[test]
fn cuts_that_go_together() {
    let app = app_with("road-luminaire");
    app.set_other(sample("fluorescent-luminaire"));
    let mut s = open(&app, &[]);
    let (pa, pb) = (
        half_planes(&app.luminaire().unwrap().ldt),
        half_planes(&app.other().unwrap().ldt),
    );
    assert!(pa.len() > 3 && pb.len() > 1, "{pa:?} {pb:?}");
    let before = picture(&s, "overlay").base.unwrap().rev;
    // the first's slider: the second follows to its nearest plane
    s.dispatch(UiEvent::change("c_a", Value::Num(3.0)));
    assert_eq!(s.model().c_a, pa[3]);
    assert_eq!(s.model().c_b, nearest(&pb, pa[3]));
    assert_ne!(picture(&s, "overlay").base.unwrap().rev, before);
    // unlinked: each by itself
    s.dispatch(UiEvent::change("linked", Value::Bool(false)));
    let held = s.model().c_b;
    s.dispatch(UiEvent::change("c_a", Value::Num(1.0)));
    assert_eq!((s.model().c_a, s.model().c_b), (pa[1], held));
    // the link keeps the cuts
    let link = s.link();
    assert!(
        link.contains(&("linked".to_string(), "0".to_string())),
        "{link:?}"
    );
    assert!(link.contains(&("compare".to_string(), "fluorescent-luminaire".to_string())));
    let again = open(
        &app,
        &[
            ("diagram", "cartesian"),
            ("ca", "45"),
            ("cb", "90"),
            ("linked", "0"),
        ],
    );
    assert_eq!(again.model().mode, Mode::Cartesian);
    assert!(!again.model().linked);
    // (held to planes the files have)
    assert_eq!(again.model().c_a, nearest(&pa, 45.0));
    assert_eq!(again.model().c_b, nearest(&pb, 90.0));
    // the other views' settings redraw their pictures
    choose(&mut s, "mode", "isolux");
    let before = picture(&s, "a").base.unwrap().rev;
    s.dispatch(UiEvent::change("tilt", Value::Num(20.0)));
    assert_ne!(picture(&s, "a").base.unwrap().rev, before);
    choose(&mut s, "mode", "cone");
    s.dispatch(UiEvent::change("cone_height", Value::Num(6.0)));
    assert_eq!(s.model().cone_height, 6.0);
}

#[test]
fn a_file_as_the_second_luminaire() {
    let app = app_with("road-luminaire");
    let mut s = open(&app, &[]);
    let pick = |s: &mut Session<Compare>, node: &str, name: &str, token: &str| {
        s.dispatch(UiEvent::new(
            node,
            EventKind::File {
                token: token.into(),
                name: name.into(),
                size: 10,
            },
        ));
    };
    pick(&mut s, "with/open", "spot.ldt", "t1");
    assert_eq!(s.take_effects(), [Effect::ReadFile { token: "t1".into() }]);
    assert!(s.table().get("with/reading").is_some());
    s.give("file:t1", SAMPLES[4].3.as_bytes().to_vec());
    assert_eq!(app.other().map(|l| l.name), Some("spot.ldt".into()));
    assert!(s.table().get("with/reading").is_none() && s.table().get("metrics").is_some());
    // the luminaire in work is not touched
    assert_eq!(app.luminaire().unwrap().name, "road_luminaire.ldt");
    // dropped on the screen: the same way; what is no luminaire says so
    pick(&mut s, "root", "notes.ldt", "t2");
    s.give("file:t2", b"not an ldt".to_vec());
    assert!(
        matches!(&s.table().get("with/error").unwrap().kind, Kind::Notice(n) if !n.text.is_empty())
    );
    assert_eq!(app.other().map(|l| l.name), Some("spot.ldt".into()));
}

#[test]
fn the_report() {
    let app = app_with("road-luminaire");
    app.set_other(sample("projector"));
    let mut s = open(&app, &[]);
    s.dispatch(UiEvent::press("report"));
    assert_eq!(
        s.take_effects(),
        [Effect::Report {
            name: "comparison_report.pdf".into(),
            typst: "typst".into()
        }]
    );
    assert!(s.model().report_busy && !s.table().get("report").unwrap().enabled);
    let Some(Resource::Text { text: source, .. }) = s.resource("typst") else {
        panic!("the report's source")
    };
    assert!(source.len() > 2000 && source.contains("projector"));
    s.dispatch(UiEvent::new(
        "root",
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": true}),
        },
    ));
    assert!(!s.model().report_busy);
    // the source itself, for another Typst
    s.dispatch(UiEvent::press("typst_file"));
    assert!(matches!(
        &s.take_effects()[..],
        [Effect::SaveFile { name, resource, .. }] if name == "comparison_report.typ" && resource == "typst"
    ));
}

#[test]
fn a_host_offers_what_to_compare_with() {
    let app = app_with("road-luminaire");
    let mut s = open(&app, &[]);
    s.update(|m, _| {
        m.others = vec![
            Other {
                id: "item-1".into(),
                name: "hall.ldt".into(),
            },
            Other {
                id: "item-2".into(),
                name: "spot.ies".into(),
            },
        ]
    });
    let Kind::Choice(ChoiceProps { options, .. }) = &s.table().get("with/other").unwrap().kind
    else {
        panic!("a choice")
    };
    assert_eq!(options.len(), 2);
    choose(&mut s, "with/other", "item-2");
    // the host loads it and makes it the app's second luminaire
    assert_eq!(
        s.take_effects(),
        [Effect::Intent {
            name: intent::PICK_OTHER.into(),
            arg: serde_json::json!({"id": "item-2"})
        }]
    );
    assert!(app.other().is_none());
    let mut picked = sample("projector").unwrap();
    picked.name = "spot.ies".into();
    app.set_other(Some(picked));
    s.poll();
    let Kind::Choice(choice) = &s.table().get("with/other").unwrap().kind else {
        panic!("a choice")
    };
    assert_eq!(choice.value, "item-2");
    // what the host does not offer is not asked for
    choose(&mut s, "with/other", "projector");
    assert_eq!(s.take_effects(), []);
}

#[test]
fn opened_by_a_link() {
    let app = app_with("road-luminaire");
    let s = open(&app, &[("compare", "wiki-flood"), ("diagram", "bug")]);
    assert_eq!(app.other().map(|l| l.name), Some("wiki-flood.ldt".into()));
    assert_eq!(s.model().mode, Mode::Bug);
    assert!(s.table().get("pair").is_some());
    assert_eq!(Mode::from_id("butterfly"), Some(Mode::Butterfly));
    assert_eq!(Mode::from_id("vh"), Some(Mode::Floodlight));
    // without a luminaire in work there is nothing to compare
    let empty = open(&AppCtx::new(), &[]);
    assert!(empty.table().get("empty").is_some());
}
