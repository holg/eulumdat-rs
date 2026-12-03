//! A project's contents edited: its name, files added, a luminaire renamed,
//! opened, its spectrum attached and taken off, an item removed.

use super::*;
use crate::app::AppCtx;
use crate::projects::{Folder, Projects};
use crate::screens::luminaire::SAMPLES;
use crate::ui::{EventKind, Session, UiEvent, Value};
use std::sync::Arc;

fn file(s: &mut Session<ProjectEditor>, node: &str, name: &str, bytes: &[u8]) {
    let token = format!("t-{name}");
    s.dispatch(UiEvent::new(
        node,
        EventKind::File {
            token: token.clone(),
            name: name.into(),
            size: bytes.len() as u64,
        },
    ));
    assert_eq!(
        s.take_effects(),
        vec![Effect::ReadFile {
            token: token.clone()
        }]
    );
    s.give(&format!("file:{token}"), bytes.to_vec());
}

#[test]
fn a_project_edited() {
    let dir = std::env::temp_dir().join(format!("candelabra-editor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = AppCtx::new();
    app.set_projects(Projects::kept_in(Arc::new(Folder::new(&dir))));
    // the Demo: nothing to edit
    let s = Session::<ProjectEditor>::open(Env::new("en").in_app(&app), &Vec::new());
    assert!(s.table().get("demo").is_some());
    let id = app.update(|a| a.projects.create("Office"));
    app.choose_project(&id);
    let mut s = Session::<ProjectEditor>::open(Env::new("en").in_app(&app), &Vec::new());
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
    // renamed
    s.dispatch(UiEvent::change("name", Value::Text("Office 2".into())));
    assert_eq!(
        app.read(|a| a.projects.current().unwrap().name.clone()),
        "Office 2"
    );
    // files added: a luminaire and a sensor
    let road = SAMPLES.iter().find(|x| x.0 == "road-luminaire").unwrap().3;
    file(&mut s, "add/files", "road.ldt", road.as_bytes());
    let sensor = include_bytes!("../../../demo/demo_ceiling_360.ldt");
    file(&mut s, "add/files", "ceiling.ldt", sensor);
    let (lum, sen) = app.read(|a| {
        let p = a.projects.current().unwrap();
        (
            p.luminaires().next().unwrap().id.clone(),
            p.sensors().count(),
        )
    });
    assert_eq!(sen, 1);
    // a file the app cannot read says so
    file(&mut s, "add/files", "notes.txt", b"x");
    assert!(s.table().get("note2").is_some());
    // the luminaire: renamed, a spectrum attached, opened with it
    s.dispatch(UiEvent::change(
        format!("luminaires/items/{lum}/name").as_str(),
        Value::Text("Street lamp".into()),
    ));
    let spd = include_str!("../../../demo/demo_led_3000k.spd");
    file(
        &mut s,
        &format!("luminaires/items/{lum}/attach"),
        "led.spd",
        spd.as_bytes(),
    );
    assert!(app.read(|a| a
        .projects
        .current()
        .unwrap()
        .items
        .iter()
        .any(|i| i.spectrum.is_some())));
    s.dispatch(UiEvent::press(
        format!("luminaires/items/{lum}/open").as_str(),
    ));
    let l = app.luminaire().unwrap();
    assert_eq!(l.name, "Street lamp");
    assert!(l
        .doc
        .emitters
        .iter()
        .any(|e| e.spectral_distribution.is_some()));
    // the spectrum taken off, the luminaire removed
    s.dispatch(UiEvent::press(
        format!("luminaires/items/{lum}/detach").as_str(),
    ));
    assert!(app.read(|a| a
        .projects
        .current()
        .unwrap()
        .items
        .iter()
        .all(|i| i.spectrum.is_none())));
    s.dispatch(UiEvent::press(
        format!("luminaires/items/{lum}/remove").as_str(),
    ));
    assert_eq!(
        app.read(|a| a.projects.current().unwrap().luminaires().count()),
        0
    );
    let _ = std::fs::remove_dir_all(&dir);
}
