//! The BIM screen: a document's parameters by group, the files it saves,
//! what it says without BIM data, a host's own document.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::sample;
use crate::ui::node::Kind;
use crate::ui::{Session, UiEvent};

const BIM: &str = "tm-32-24-office-downlight-bim";

fn open(app: &AppCtx, lang: &str) -> Session<Bim> {
    Session::open(Env::new(lang).in_app(app), &Vec::new())
}

fn text(s: &Session<Bim>, id: &str) -> String {
    match s.resource(id) {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("{id}: {other:?}"),
    }
}

#[test]
fn a_documents_parameters_by_group() {
    let app = AppCtx::new();
    let mut s = open(&app, "en");
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("empty").is_some());
    app.set_luminaire(sample(BIM).unwrap());
    s.poll();
    let found = s.model().found().expect("read").clone();
    assert!(found.any() && found.count >= 10, "{}", found.count);
    assert_eq!(found, Found::of(&app.luminaire().unwrap().doc));
    assert!(has_bim_data(&app.luminaire().unwrap().doc));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // a section per group, a row per parameter, in the core's order
    let mut rows = 0;
    for (name, group) in &found.groups {
        let id = slug(name);
        assert_eq!(s.table().get(&id).expect(&id).label, *name);
        let Kind::Table(table) = &s.table().get(&format!("{id}/rows")).unwrap().kind else {
            panic!("a table")
        };
        assert_eq!(table.rows.len(), group.len());
        assert_eq!(
            table.rows[0].cells,
            vec![group[0].0.clone(), group[0].1.clone()]
        );
        rows += group.len();
    }
    assert_eq!(rows, found.count);
    assert_eq!(
        s.table().get("save").unwrap().facts.get("parameters"),
        Some(&found.count.to_string())
    );
    // the same as files
    s.dispatch(UiEvent::press("save_csv"));
    s.dispatch(UiEvent::press("save_report"));
    let effects = s.take_effects();
    let [Effect::SaveFile {
        name: csv,
        mime,
        resource: csv_id,
    }, Effect::SaveFile {
        name: report,
        resource: report_id,
        ..
    }] = &effects[..]
    else {
        panic!("{effects:?}")
    };
    assert_eq!(
        (csv.as_str(), mime.as_str(), report.as_str()),
        ("bim_parameters.csv", "text/csv", "bim_parameters.txt")
    );
    assert!(text(&s, csv_id).starts_with("Group,Parameter,Value,Unit"));
    assert_eq!(text(&s, csv_id).lines().count(), found.count + 1);
    assert_eq!(text(&s, report_id), found.report);
    // computed once per document
    let before = s.model().found.as_ref().unwrap().1.clone();
    s.poll();
    assert!(Arc::ptr_eq(&before, &s.model().found.as_ref().unwrap().1));
}

#[test]
fn without_bim_data_it_says_so() {
    // a document with nothing but a name
    let mut bare = LuminaireOpticalData::new();
    bare.header.description = Some("Bare".into());
    assert!(!has_bim_data(&bare));
    for lang in ["en", "de", "zh"] {
        let mut s = Session::with_model(Env::new(lang), Bim::hosted());
        s.update(|m, _| m.show(Some(Arc::new(bare.clone()))));
        assert_eq!(s.table().problems(), Vec::<String>::new());
        let Kind::Notice(note) = &s.table().get("none").expect("the remark").kind else {
            panic!("a notice")
        };
        assert!(!note.text.is_empty() && !s.table().get("none").unwrap().label.is_empty());
        assert!(s.table().get("save_csv").is_none() && s.table().get("templates").is_none());
    }
    // where the app has templates to point to
    let mut s = Session::with_model(Env::new("en"), Bim::hosted().with_templates());
    s.update(|m, _| m.show(Some(Arc::new(bare))));
    assert!(s.table().get("templates").is_some());
}

#[test]
fn a_host_brings_its_own_document() {
    let app = AppCtx::new();
    app.set_luminaire(sample(BIM).unwrap());
    let mut s = Session::with_model(Env::new("en").in_app(&app), Bim::hosted());
    // (the app's is not the host's)
    assert!(s.table().get("empty").is_some());
    let doc = app.luminaire().unwrap().doc;
    s.update(|m, _| m.show(Some(doc.clone())));
    assert!(s.table().get("save_csv").is_some());
    let first = s.model().shown;
    s.update(|m, _| m.show(Some(doc.clone())));
    assert_eq!(s.model().shown, first, "the same document is no other one");
    s.update(|m, _| m.show(None));
    assert!(s.table().get("empty").is_some());
}

#[test]
fn group_names_as_ids() {
    assert_eq!(slug("Electrical Data"), "electrical-data");
    assert_eq!(slug("General"), "general");
    assert_eq!(slug("  Photometric / Colour  "), "photometric-colour");
}
