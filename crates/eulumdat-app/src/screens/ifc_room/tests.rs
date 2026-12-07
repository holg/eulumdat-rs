//! The room of a building model, driven like a renderer drives it: a file
//! picked and read, a storey and a room chosen, the room taken by a
//! designer; by itself the room's photometry becomes the app's luminaire.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::ui::node::{ChoiceProps, Kind};
use crate::ui::{EventKind, Session, UiEvent, Value};

/// Our synthetic sample: the landing page's office as a building model
/// (60 luminaires with their LDT, 11 emergency luminaires, two exits).
fn sample() -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../eulumdat-ifc/tests/fixtures/interior_sample.ifc");
    std::fs::read(path).ok()
}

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
        Kind::Notice(n) => n.text.clone(),
        _ => panic!("{id}: no text"),
    }
}

fn options<S: Screen>(s: &Session<S>, id: &str) -> (String, Vec<String>) {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Choice(ChoiceProps { options, value, .. }) => (
            value.clone(),
            options.iter().map(|o| o.key.clone()).collect(),
        ),
        _ => panic!("{id}: a choice"),
    }
}

/// A file picked in the screen's file control, and its bytes from the
/// shell.
fn open(s: &mut Session<IfcRoom>, name: &str, token: &str, bytes: Vec<u8>) {
    s.dispatch(UiEvent::new(
        "ifc/open",
        EventKind::File {
            token: token.into(),
            name: name.into(),
            size: bytes.len() as u64,
        },
    ));
    assert_eq!(
        s.take_effects(),
        vec![Effect::ReadFile {
            token: token.to_string()
        }]
    );
    s.give(&format!("file:{token}"), bytes);
    while s.working() {
        s.poll();
    }
}

#[test]
fn a_model_is_read_and_its_room_taken() {
    let Some(file) = sample() else {
        return;
    };
    let mut s = Session::with_model(Env::new("en"), IfcRoom::hosted());
    assert_eq!(s.table().problems(), Vec::<String>::new());
    assert!(has(&s, "ifc/intro") && has(&s, "ifc/open") && !has(&s, "ifc/storey"));
    assert!(s.model().choice().is_none());
    // bytes of a file nobody asked for are not a model's
    s.give("file:other", file.clone());
    assert!(s.model().building().is_none());

    open(&mut s, "office.ifc", "t1", file);
    let building = s.model().building().expect("the model").clone();
    assert_eq!(building.rooms.len(), 1);
    assert!(!has(&s, "ifc/status"));
    assert!(text_of(&s, "ifc/file").starts_with("office.ifc · "));
    assert_eq!(fact(&s, "ifc/file", "rooms"), "1");
    assert_eq!(fact(&s, "ifc/file", "luminaires"), "71");
    // the room with luminaires is the one looked at
    let plan = s.model().plan().expect("the room").clone();
    assert_eq!(format!("{:.0}", plan.area), "225");
    assert_eq!(fact(&s, "ifc/in_room", "luminaires"), "60");
    assert_eq!(fact(&s, "ifc/in_room", "exits"), "2");
    assert_eq!(
        options(&s, "ifc/room"),
        ("0".to_string(), vec!["0".to_string()])
    );
    assert_eq!(options(&s, "ifc/storey").1.len(), 1);
    for id in [
        "ifc/room_info",
        "ifc/use_luminaires",
        "ifc/use_photometry",
        "ifc/use_exits",
        "ifc/apply",
    ] {
        assert!(has(&s, id), "{id}");
    }
    assert!(!has(&s, "ifc/applied") && !has(&s, "ifc/no_photometry"));
    assert!(text_of(&s, "ifc/room_info").contains("225.0"));

    // taken: the designer is told and reads the choice
    s.dispatch(UiEvent::press("ifc/apply"));
    assert_eq!(s.take_effects(), vec![Effect::intent(intent::TAKE_ROOM)]);
    let choice = s.model().choice().expect("a choice");
    assert!(choice.luminaires && choice.exits);
    assert_eq!(choice.plan, *plan);
    let (name, ldt) = choice.photometry.clone().expect("the photometry");
    assert!(
        name.starts_with("office · ") && name.ends_with(".ldt"),
        "{name}"
    );
    assert!(Eulumdat::parse(&ldt).is_ok());
    assert!(text_of(&s, "ifc/applied").contains(&plan.name));
    // what is not wanted is not taken
    for id in ["ifc/use_luminaires", "ifc/use_photometry", "ifc/use_exits"] {
        s.dispatch(UiEvent::change(id, Value::Bool(false)));
    }
    let bare = s.model().choice().unwrap();
    assert!(!bare.luminaires && !bare.exits && bare.photometry.is_none());
    assert_eq!(bare.plan, *plan);
    // the model itself is in no link
    assert!(s.link().is_empty());

    // a file the shell could not read: said so, the model before is gone
    s.dispatch(UiEvent::new(
        "ifc/open",
        EventKind::File {
            token: "t2".into(),
            name: "gone.ifc".into(),
            size: 0,
        },
    ));
    assert!(text_of(&s, "ifc/status").contains("gone.ifc"));
    assert!(!has(&s, "ifc/applied"));
    s.give("file:t2", Vec::new());
    assert!(s.model().error().is_some());
    assert_eq!(s.table().get("ifc/status").unwrap().tone, Tone::Error);
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn what_is_no_model_is_said_so() {
    let mut s = Session::with_model(Env::new("en"), IfcRoom::hosted());
    open(
        &mut s,
        "notes.ifc",
        "t1",
        b"this is no building model".to_vec(),
    );
    // nothing to choose from: either the reader refuses it, or it finds
    // no room in it
    match s.model().building() {
        None => {
            assert!(s.model().error().is_some());
            assert_eq!(s.table().get("ifc/status").unwrap().tone, Tone::Error);
        }
        Some(building) => {
            assert!(building.rooms.is_empty());
            assert_eq!(fact(&s, "ifc/file", "rooms"), "0");
        }
    }
    assert!(s.model().plan().is_none() && s.model().choice().is_none());
    assert!(!has(&s, "ifc/apply"));
    assert_eq!(s.table().problems(), Vec::<String>::new());
}

#[test]
fn by_itself_the_rooms_photometry_is_the_apps_luminaire() {
    let Some(file) = sample() else {
        return;
    };
    let app = AppCtx::new();
    let mut s: Session<IfcRoom> = Session::open(Env::new("en").in_app(&app), &Vec::new());
    assert_eq!(s.table().problems(), Vec::<String>::new());
    open(&mut s, "office.ifc", "t1", file.clone());
    assert!(app.luminaire().is_none());
    // (a model dropped on the screen is read the same way)
    let root = s.table().root.to_string();
    s.dispatch(UiEvent::new(
        root,
        EventKind::File {
            token: "t9".into(),
            name: "dropped.ifc".into(),
            size: file.len() as u64,
        },
    ));
    assert_eq!(
        s.take_effects(),
        vec![Effect::ReadFile {
            token: "t9".to_string()
        }]
    );
    s.give("file:t9", file.clone());
    while s.working() {
        s.poll();
    }
    assert!(text_of(&s, "ifc/file").starts_with("dropped.ifc"));
    open(&mut s, "office.ifc", "t1", file.clone());
    s.dispatch(UiEvent::press("ifc/apply"));
    // no host to tell: the app has the luminaire
    assert!(s.take_effects().is_empty());
    let luminaire = app.luminaire().expect("the app's luminaire");
    assert!(luminaire.name.starts_with("office · "));
    assert!(has(&s, "ifc/applied"));
    for lang in ["de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s: Session<IfcRoom> = Session::open(Env::new(lang).in_app(&app), &Vec::new());
        open(&mut s, "office.ifc", "t1", file.clone());
        assert_eq!(s.table().problems(), Vec::<String>::new(), "{lang}");
        assert!(has(&s, "ifc/apply"), "{lang}");
    }
}
