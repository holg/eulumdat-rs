//! All projects: new, picked, renamed, duplicated, saved as a file, deleted,
//! and a project file opened.

use super::*;
use crate::app::AppCtx;
use crate::projects::{Folder, Projects};
use crate::screens::luminaire::SAMPLES;
use crate::ui::node::Kind;
use crate::ui::{EventKind, Session, UiEvent, Value};
use std::sync::Arc;

fn screen(name: &str) -> (AppCtx, Session<ProjectsScreen>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("candelabra-screen-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = AppCtx::new();
    app.set_projects(Projects::kept_in(Arc::new(Folder::new(&dir))));
    let s = Session::open(Env::new("en").in_app(&app), &Vec::new());
    (app, s, dir)
}

fn rows(s: &Session<ProjectsScreen>) -> Vec<String> {
    match &s.table().get("list").unwrap().kind {
        Kind::Table(t) => t.rows.iter().map(|r| r.key.clone()).collect(),
        _ => panic!("a table"),
    }
}

#[test]
fn new_rename_duplicate_save_delete() {
    let (app, mut s, dir) = screen("life");
    assert!(s.table().problems().is_empty());
    assert_eq!(rows(&s), vec![DEMO_ID.to_string()]);
    assert!(s.table().get("demo").is_some());
    // a new project: the one in use
    s.dispatch(UiEvent::press("new"));
    let id = app.read(|a| a.projects.current_id().to_string());
    assert_ne!(id, DEMO_ID);
    assert_eq!(rows(&s), vec![DEMO_ID.to_string(), id.clone()]);
    assert!(s.table().get("current/edit").is_some());
    // renamed in its cell
    s.dispatch(UiEvent::new(
        "list",
        EventKind::Cell {
            row: id.clone(),
            column: "name".into(),
            value: Value::Text("Office".into()),
        },
    ));
    assert_eq!(
        app.read(|a| a.projects.current().unwrap().name.clone()),
        "Office"
    );
    // saved as a project file
    s.dispatch(UiEvent::press("current/export"));
    match s.take_effects().as_slice() {
        [Effect::SaveFile { name, resource, .. }] => {
            assert_eq!(name, "Office.candelabra.json");
            match s.resource(resource) {
                Some(crate::ui::Resource::Text { text, .. }) => {
                    assert!(text.contains("candelabra-project") && text.contains("Office"))
                }
                _ => panic!("the file"),
            }
        }
        other => panic!("{other:?}"),
    }
    // duplicated: the copy is in use
    s.dispatch(UiEvent::press("current/duplicate"));
    let copy = app.read(|a| a.projects.current_id().to_string());
    assert_ne!(copy, id);
    assert_eq!(rows(&s).len(), 3);
    // deleted: the Demo is in use
    s.dispatch(UiEvent::press("current/delete"));
    assert!(app.read(|a| a.projects.is_demo()));
    assert_eq!(rows(&s).len(), 2);
    // picking a project makes it the one in use
    s.dispatch(UiEvent::new(
        "list",
        EventKind::Select {
            keys: vec![id.clone()],
        },
    ));
    assert_eq!(app.read(|a| a.projects.current_id().to_string()), id);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_file_opened() {
    let (app, mut s, dir) = screen("import");
    let mut other = Projects::default();
    let id = other.create("Street");
    let road = SAMPLES.iter().find(|x| x.0 == "road-luminaire").unwrap().3;
    other.add(crate::projects::item_of(
        "road.ldt",
        road.as_bytes(),
        crate::project::ItemKind::Luminaire,
    ));
    let file = other.export(&id).unwrap();
    s.dispatch(UiEvent::new(
        "import",
        EventKind::File {
            token: "t1".into(),
            name: "street.candelabra.json".into(),
            size: file.len() as u64,
        },
    ));
    assert_eq!(
        s.take_effects(),
        vec![Effect::ReadFile { token: "t1".into() }]
    );
    s.give("file:t1", file.into_bytes());
    assert_eq!(
        app.read(|a| a.projects.current().unwrap().name.clone()),
        "Street"
    );
    assert_eq!(app.luminaire().unwrap().name, "road.ldt");
    // something else is no project file
    s.dispatch(UiEvent::new(
        "import",
        EventKind::File {
            token: "t2".into(),
            name: "lamp.json".into(),
            size: 2,
        },
    ));
    s.give("file:t2", b"{}".to_vec());
    assert!(s.table().get("error").is_some());
    assert_eq!(date_of(0.0), "–");
    assert_eq!(date_of(1_764_720_000_000.0), "2025-12-03");
    let _ = std::fs::remove_dir_all(&dir);
}
