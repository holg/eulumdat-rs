//! A project's contents edited: its name, files added, a luminaire renamed,
//! opened, its spectrum attached and taken off, an item removed.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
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

/// A luminaire copied and linked into other projects from the editor, saved
/// as a GLDF, and the whole project saved as one zip.
#[test]
fn copy_link_gldf_and_everything() {
    let dir = std::env::temp_dir().join(format!("candelabra-editor-share-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = AppCtx::new();
    app.set_projects(Projects::kept_in(Arc::new(Folder::new(&dir))));
    let hall = app.update(|a| a.projects.create("Hall"));
    let office = app.update(|a| a.projects.create("Office"));
    app.choose_project(&office);
    let mut s = Session::<ProjectEditor>::open(Env::new("en").in_app(&app), &Vec::new());
    let road = SAMPLES.iter().find(|x| x.0 == "road-luminaire").unwrap().3;
    file(&mut s, "add/files", "road.ldt", road.as_bytes());
    let item = app.read(|a| a.projects.current().unwrap().items[0].id.clone());
    let row = format!("luminaires/items/{item}");
    // the menus offer the other project and a new one
    let menu = |s: &Session<ProjectEditor>, node: &str| match &s
        .table()
        .get(node)
        .unwrap_or_else(|| panic!("{node}"))
        .kind
    {
        crate::ui::Kind::Button(b) => b.menu.iter().map(|o| o.key.clone()).collect::<Vec<_>>(),
        _ => panic!("{node}"),
    };
    let copy = menu(&s, &format!("{row}/copy"));
    assert!(
        copy.contains(&hall) && copy.contains(&NEW_PROJECT.to_string()),
        "{copy:?}"
    );
    let press = |s: &mut Session<ProjectEditor>, node: String, key: &str| {
        s.dispatch(UiEvent::new(
            &node,
            EventKind::Press {
                item: key.to_string(),
            },
        ));
    };
    press(&mut s, format!("{row}/copy"), &hall);
    assert!(app.read(|a| a
        .projects
        .get(&hall)
        .unwrap()
        .items
        .iter()
        .any(|i| i.id == item && !i.linked)));
    press(&mut s, format!("{row}/link"), NEW_PROJECT);
    let linked = s
        .table()
        .get(&format!("{row}/linked"))
        .expect("the link shown");
    assert_eq!(linked.facts["projects"], "1");
    // the GLDF of the luminaire
    #[cfg(feature = "gldf")]
    {
        s.dispatch(UiEvent::press(format!("{row}/gldf")));
        let effects = s.take_effects();
        let Some(Effect::SaveFile { name, resource, .. }) = effects.first() else {
            panic!("{effects:?}")
        };
        assert_eq!(name, "road.gldf");
        assert!(
            matches!(s.resource(resource), Some(Resource::Bytes { bytes, .. }) if bytes.starts_with(b"PK"))
        );
    }
    // everything as one zip
    s.dispatch(UiEvent::press("export_all"));
    let effects = s.take_effects();
    let Some(Effect::SaveFile { name, resource, .. }) = effects.first() else {
        panic!("{effects:?}")
    };
    assert_eq!(name, "Office.zip");
    let Some(Resource::Bytes { bytes, .. }) = s.resource(resource) else {
        panic!("no zip")
    };
    let text = String::from_utf8_lossy(&bytes);
    #[cfg(feature = "gldf")]
    assert!(text.contains("gldf/road.gldf"));
    for path in ["luminaires/road.ldt", "Office.candelabra.json"] {
        assert!(text.contains(path), "{path} in the zip");
    }
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn digitized_from_its_documents_and_again() {
    use crate::project::ItemKind;
    use crate::projects::item_of;
    let app = AppCtx::new();
    let text = SAMPLES.iter().find(|s| s.0 == "road-luminaire").unwrap().3;
    let lum = item_of("road.ldt", text.as_bytes(), ItemKind::Luminaire);
    let doc = item_of("sheet.png", b"\x89PNG....", ItemKind::Document);
    let (lum_id, doc_id) = (lum.id.clone(), doc.id.clone());
    let project = app.update(|s| {
        s.projects = Projects::default();
        let id = s.projects.create("Office");
        s.projects.add_to(&id, lum);
        s.projects.add_to(&id, doc);
        id
    });
    let mut s = Session::<ProjectEditor>::open(Env::new("en").in_app(&app), &Vec::new());
    let node = |s: &Session<ProjectEditor>, end: &str| {
        s.table()
            .nodes
            .iter()
            .map(|n| n.id.clone())
            .find(|id| id.ends_with(end))
            .unwrap_or_else(|| panic!("{end}"))
    };
    // a spectrum for the luminaire from the datasheet
    let menu = node(&s, &format!("{lum_id}/digitize"));
    s.dispatch(UiEvent::new(
        &menu,
        EventKind::Press {
            item: doc_id.clone(),
        },
    ));
    let to = s.take_effects();
    assert!(
        to.contains(&Effect::Navigate {
            route: "chart-digitizer".into(),
            link: vec![
                ("project".into(), project.clone()),
                ("luminaire".into(), lum_id.clone()),
                ("doc".into(), doc_id.clone()),
            ],
        }),
        "{to:?}"
    );
    // the document's own: a light distribution
    let light = node(&s, &format!("{doc_id}/light"));
    s.dispatch(UiEvent::press(&light));
    let to = s.take_effects();
    assert!(to
        .iter()
        .any(|e| matches!(e, Effect::Navigate { route, link }
        if route == "chart-digitizer" && link.contains(&("kind".into(), "light".into())))));
    // a spectrum digitized from it: said, and done again
    let line = crate::chart::provenance_line(Some(&doc_id), &Default::default());
    app.update(|st| {
        st.projects
            .attach_spectrum(&project, &lum_id, "road.spd", &format!("{line}\n400 1\n"))
    });
    s.poll();
    assert!(s
        .table()
        .nodes
        .iter()
        .any(|n| n.id.ends_with("/digitized_from")));
    let again = node(&s, &format!("{lum_id}/again"));
    s.dispatch(UiEvent::press(&again));
    assert!(s
        .take_effects()
        .iter()
        .any(|e| matches!(e, Effect::Navigate { link, .. }
        if link.contains(&("again".into(), lum_id.clone())))));
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn spectra_as_spdx_onto_a_luminaire_and_documents_downloaded() {
    use crate::project::ItemKind;
    use crate::projects::item_of;
    let app = AppCtx::new();
    let text = SAMPLES.iter().find(|s| s.0 == "road-luminaire").unwrap().3;
    let lum = item_of("road.ldt", text.as_bytes(), ItemKind::Luminaire);
    let spd = item_of(
        "amber.spd",
        b"400 0.1\n500 1\n600 0.2\n",
        ItemKind::Luminaire,
    );
    let doc = item_of("sheet.pdf", b"%PDF-1.4 ...", ItemKind::Document);
    let (lum_id, spd_id, doc_id) = (lum.id.clone(), spd.id.clone(), doc.id.clone());
    let project = app.update(|s| {
        s.projects = Projects::default();
        let id = s.projects.create("Office");
        for i in [lum, spd, doc] {
            s.projects.add_to(&id, i);
        }
        id
    });
    let mut s = Session::<ProjectEditor>::open(Env::new("en").in_app(&app), &Vec::new());
    let node = |s: &Session<ProjectEditor>, end: &str| {
        s.table()
            .nodes
            .iter()
            .map(|n| n.id.clone())
            .find(|id| id.ends_with(end))
            .unwrap_or_else(|| panic!("{end}"))
    };
    // the spectrum file as IES TM-27
    s.dispatch(UiEvent::press(node(&s, &format!("{spd_id}/spdx"))));
    let saved = s.take_effects();
    let Some(Effect::SaveFile { name, resource, .. }) =
        saved.iter().find(|e| matches!(e, Effect::SaveFile { .. }))
    else {
        panic!("{saved:?}")
    };
    assert_eq!(name, "amber.spdx");
    assert!(
        matches!(s.resource(resource), Some(Resource::Text { text, .. }) if text.contains("IESTM2714"))
    );
    // onto the road luminaire
    let menu = node(&s, &format!("{spd_id}/attach_to"));
    s.dispatch(UiEvent::new(
        &menu,
        EventKind::Press {
            item: lum_id.clone(),
        },
    ));
    let attached = app.read(|st| {
        st.projects
            .get(&project)
            .and_then(|p| p.items.iter().find(|i| i.id == lum_id))
            .and_then(|i| i.spectrum.clone())
    });
    assert_eq!(attached.map(|a| a.name).as_deref(), Some("amber.spd"));
    // the datasheet downloaded as it is
    s.dispatch(UiEvent::press(node(&s, &format!("{doc_id}/download"))));
    let saved = s.take_effects();
    let Some(Effect::SaveFile { name, resource, .. }) =
        saved.iter().find(|e| matches!(e, Effect::SaveFile { .. }))
    else {
        panic!("{saved:?}")
    };
    assert_eq!(name, "sheet.pdf");
    assert!(
        matches!(s.resource(resource), Some(Resource::Bytes { bytes, .. }) if bytes.starts_with(b"%PDF"))
    );
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}
