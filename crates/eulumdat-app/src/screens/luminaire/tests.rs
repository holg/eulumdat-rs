//! The luminaire hub: a file opened through the shell becomes the app's
//! luminaire, a sample too; what cannot be opened says so.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::ui::node::Kind;
use crate::ui::{EventKind, Session, UiEvent, Value};

fn open(app: &AppCtx, link: &[(&str, &str)]) -> Session<LuminaireHub> {
    let mut env = Env::new("en");
    env.app = app.clone();
    let link: LinkPairs = link
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Session::open(env, &link)
}

fn value(s: &Session<LuminaireHub>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Value(v) => v.text.clone(),
        _ => panic!("{id} is a value"),
    }
}

fn pick(s: &mut Session<LuminaireHub>, node: &str, name: &str, token: &str) {
    s.dispatch(UiEvent::new(
        node,
        EventKind::File {
            token: token.into(),
            name: name.into(),
            size: 1,
        },
    ));
}

#[test]
fn every_sample_is_a_luminaire() {
    for (id, _, file, _) in SAMPLES {
        let luminaire = sample(id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(luminaire.name, file);
        assert!(luminaire.ldt.max_intensity() > 0.0, "{id}");
    }
    assert!(sample("nope").is_none());
}

/// The samples with a spectrum and with BIM data are copies of the
/// editor's templates (where this crate stands beside the editor's).
#[test]
fn the_document_samples_are_the_editors_templates() {
    let templates =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../eulumdat-wasm/templates");
    if !templates.is_dir() {
        return;
    }
    for (id, _, file, text) in SAMPLES.iter().filter(|s| s.2.ends_with(".xml")) {
        let theirs = std::fs::read_to_string(templates.join(file)).unwrap_or_default();
        assert!(*text == theirs, "{file} differs from the editor's template");
        // and they carry what they are there for
        let doc = sample(id).unwrap().doc;
        if id.contains("bim") {
            assert!(crate::screens::bim::has_bim_data(&doc), "{id}");
        } else {
            assert!(doc.emitters[0].spectral_distribution.is_some(), "{id}");
        }
    }
}

#[test]
fn a_picked_file_becomes_the_apps_luminaire() {
    let app = AppCtx::new();
    let mut s = open(&app, &[]);
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(s.table().get("hint").is_some() && s.table().get("numbers").is_none());
    pick(&mut s, "open", "road.ldt", "t1");
    assert_eq!(s.take_effects(), [Effect::ReadFile { token: "t1".into() }]);
    assert!(s.table().get("reading").is_some());
    s.give("file:t1", SAMPLES[0].3.as_bytes().to_vec());
    assert!(s.table().get("reading").is_none() && s.table().get("error").is_none());
    assert_eq!(app.luminaire().map(|l| l.name), Some("road.ldt".into()));
    assert_eq!(value(&s, "file/name"), "road.ldt");
    assert!(value(&s, "numbers/flux").ends_with(" lm"));
    assert!(value(&s, "numbers/symmetry").starts_with('3'));
    assert_eq!(s.table().problems(), Vec::<String>::new());
    // dropped on the screen: the same way
    pick(&mut s, "root", "spot.ldt", "t2");
    s.give("file:t2", SAMPLES[4].3.as_bytes().to_vec());
    assert_eq!(value(&s, "file/name"), "spot.ldt");
}

#[test]
fn what_cannot_be_opened_says_so_and_changes_nothing() {
    let app = AppCtx::new();
    let mut s = open(&app, &[("sample", "projector")]);
    assert_eq!(value(&s, "file/name"), "projector.ldt");
    pick(&mut s, "open", "broken.ldt", "t1");
    s.give("file:t1", b"not an ldt".to_vec());
    assert!(matches!(&s.table().get("error").unwrap().kind, Kind::Notice(n) if !n.text.is_empty()));
    assert_eq!(value(&s, "file/name"), "projector.ldt");
    // a file the shell could not read
    pick(&mut s, "open", "gone.ldt", "t2");
    s.give("file:t2", Vec::new());
    assert!(s.table().get("error").is_some());
    // the next file that opens clears the remark
    pick(&mut s, "open", "road.ldt", "t3");
    s.give("file:t3", SAMPLES[0].3.as_bytes().to_vec());
    assert!(s.table().get("error").is_none());
}

#[test]
fn a_sample_is_taken_and_named_in_the_link() {
    let app = AppCtx::new();
    let mut s = open(&app, &[]);
    s.dispatch(UiEvent::change(
        "sample",
        Value::Text("wiki-batwing".into()),
    ));
    assert_eq!(
        app.luminaire().map(|l| l.name),
        Some("wiki-batwing.ldt".into())
    );
    assert_eq!(
        s.link(),
        [("sample".to_string(), "wiki-batwing".to_string())]
    );
    // another tool opens another luminaire: the sample is not the one in work
    app.set_luminaire(
        sample("projector")
            .map(|mut l| {
                l.name = "mine.ldt".into();
                l
            })
            .unwrap(),
    );
    s.poll();
    assert_eq!(s.model().sample, "");
    assert_eq!(s.link(), Vec::new());
    assert_eq!(value(&s, "file/name"), "mine.ldt");
}

#[test]
fn a_sensor_file_joins_the_sensors() {
    let app = AppCtx::new();
    let mut s = open(&app, &[("sample", "projector")]);
    pick(&mut s, "open", "ceiling.ldt", "t1");
    s.give(
        "file:t1",
        include_bytes!("../../../demo/demo_ceiling_360.ldt").to_vec(),
    );
    assert_eq!(app.read(|a| a.sensors.len()), 1);
    assert!(
        matches!(&s.take_effects()[..], [.., Effect::Toast { text, .. }] if text.contains("ceiling.ldt"))
    );
    // the luminaire in work stays
    assert_eq!(value(&s, "file/name"), "projector.ldt");
    assert_eq!(value(&s, "sensors"), "1");
}
