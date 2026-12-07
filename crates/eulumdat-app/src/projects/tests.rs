//! The projects of an app: kept in a folder, the one in use remembered,
//! files joining it (a new project when the Demo is in use), project files
//! in and out, and what the app's state does with them.

use super::*;
use crate::app::CandelabraExt;
use crate::app::{AppCtx, Opened};
use crate::screens::luminaire::SAMPLES;

fn folder(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("candelabra-projects-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn road() -> &'static [u8] {
    SAMPLES
        .iter()
        .find(|s| s.0 == "road-luminaire")
        .unwrap()
        .3
        .as_bytes()
}

#[test]
fn kept_in_a_folder() {
    let dir = folder("kept");
    let mut p = Projects::kept_in(Arc::new(Folder::new(&dir)));
    assert!(p.is_demo() && p.list().is_empty());
    let id = p.create("Office");
    assert_eq!(p.current_id(), id);
    p.add(item_of("road.ldt", road(), ItemKind::Luminaire));
    assert!(p.rename(&id, "Office, 2nd floor"));
    // read back: the project, its item and the one in use
    let again = Projects::kept_in(Arc::new(Folder::new(&dir)));
    assert_eq!(again.list().len(), 1);
    assert_eq!(again.current_id(), id);
    let kept = again.current().unwrap();
    assert_eq!(kept.name, "Office, 2nd floor");
    assert_eq!(kept.luminaires().count(), 1);
    assert_eq!(kept.active.as_deref(), Some(kept.items[0].id.as_str()));
    // deleted: the Demo is in use, the file is gone
    let mut again = again;
    assert!(again.delete(&id));
    assert!(again.is_demo());
    let empty = Projects::kept_in(Arc::new(Folder::new(&dir)));
    assert!(empty.list().is_empty() && empty.is_demo());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_in_the_demo_starts_a_project() {
    let mut p = Projects {
        untitled: "Neues Projekt".into(),
        ..Default::default()
    };
    assert!(p.is_demo());
    let id = p.add(item_of("road.ldt", road(), ItemKind::Luminaire));
    assert!(!p.is_demo());
    assert_eq!(p.get(&id).unwrap().name, "Neues Projekt");
    // the same file again is one item
    p.add(item_of("road.ldt", road(), ItemKind::Luminaire));
    assert_eq!(p.current().unwrap().items.len(), 1);
}

#[test]
fn duplicate_rename_items_and_spectra() {
    let mut p = Projects::default();
    let id = p.create("A");
    p.add(item_of("road.ldt", road(), ItemKind::Luminaire));
    let item = p.current().unwrap().items[0].id.clone();
    assert!(p.rename_item(&id, &item, "Street"));
    let spd = include_str!("../../demo/demo_led_3000k.spd");
    assert!(p.attach_spectrum(&id, &item, "led.spd", spd));
    let copy = p.duplicate(&id, "A copy").unwrap();
    assert_eq!(p.current_id(), copy);
    let c = p.get(&copy).unwrap();
    assert_eq!(c.items[0].name, "Street");
    assert!(c.items[0].spectrum.is_some());
    // the copy's luminaire carries the spectrum when opened
    let l = luminaire_of(&c.items[0]).unwrap();
    assert!(l
        .doc
        .emitters
        .iter()
        .any(|e| e.spectral_distribution.is_some()));
    assert!(p.detach_spectrum(&copy, &item));
    assert!(p.remove_item(&copy, &item));
    assert!(p.get(&copy).unwrap().items.is_empty());
    // the newest change first
    assert_eq!(p.list()[0].id, copy);
}

#[test]
fn project_files_in_and_out() {
    let mut p = Projects::default();
    let id = p.create("Street lighting");
    p.add(item_of("road.ldt", road(), ItemKind::Luminaire));
    let file = p.export(&id).unwrap();
    assert!(is_project_file("street.candelabra.json", &file));
    assert!(is_project_file("x.json", &file));
    assert!(!is_project_file("lamp.json", "{\"Header\": {}}"));
    let mut other = Projects::default();
    let imported = other.import(&file).unwrap();
    assert_eq!(other.current_id(), imported);
    assert_eq!(other.current().unwrap().name, "Street lighting");
    assert_eq!(other.current().unwrap().luminaires().count(), 1);
    assert!(other.import("{\"not\": 1}").is_err());
}

#[test]
fn what_kind_a_file_is() {
    assert_eq!(kind_of("road.ldt", road()), Some(ItemKind::Luminaire));
    let sensor = include_bytes!("../../demo/demo_ceiling_360.ldt");
    assert_eq!(kind_of("ceiling.ldt", sensor), Some(ItemKind::Sensor));
    let sensxml = include_bytes!("../../demo/demo_wall_180_sensxml.xml");
    assert_eq!(kind_of("wall.xml", sensxml), Some(ItemKind::Sensor));
    assert_eq!(kind_of("sheet.PDF", b"%PDF"), Some(ItemKind::Document));
    assert_eq!(kind_of("notes.txt", b"x"), None);
    assert!(is_spectrum("lamp.SPD") && !is_spectrum("lamp.ldt"));
}

#[test]
fn the_app_s_state_keeps_projects() {
    let dir = folder("app");
    let app = AppCtx::new();
    app.set_projects(Projects::kept_in(Arc::new(Folder::new(&dir))));
    // a luminaire opened in the Demo: a project starts with it
    assert_eq!(
        app.open_file("road.ldt", road()).unwrap(),
        Opened::Luminaire
    );
    let project = app.read(|s| s.projects.current_id().to_string());
    assert_ne!(project, crate::project::DEMO_ID);
    // a sensor joins it too
    let sensor = include_bytes!("../../demo/demo_ceiling_360.ldt");
    assert_eq!(
        app.open_file("ceiling.ldt", sensor).unwrap(),
        Opened::Sensor
    );
    assert_eq!(
        app.read(|s| s.projects.current().unwrap().sensors().count()),
        1
    );
    // a spectrum is attached to the project's luminaire
    let spd = include_str!("../../demo/demo_led_3000k.spd");
    assert_eq!(
        app.open_file("led.spd", spd.as_bytes()).unwrap(),
        Opened::Spectrum
    );
    assert!(app.read(|s| s
        .projects
        .current()
        .unwrap()
        .items
        .iter()
        .any(|i| i.spectrum.is_some())));
    // the Demo, then back: the project's luminaire and sensor come back
    app.choose_project(crate::project::DEMO_ID);
    assert!(app.read(|s| s.projects.is_demo()));
    app.choose_project(&project);
    assert_eq!(app.luminaire().unwrap().name, "road.ldt");
    assert!(app
        .luminaire()
        .unwrap()
        .doc
        .emitters
        .iter()
        .any(|e| e.spectral_distribution.is_some()));
    assert_eq!(app.read(|s| s.sensors.len()), 1);
    // a new run of the app finds it all again
    let next = AppCtx::new();
    next.set_projects(Projects::kept_in(Arc::new(Folder::new(&dir))));
    assert_eq!(next.read(|s| s.projects.current_id().to_string()), project);
    assert_eq!(next.luminaire().unwrap().name, "road.ldt");
    // a project file opened is a project of its own, the one in use
    let file = next.read(|s| s.projects.export(&project)).unwrap();
    assert_eq!(
        next.open_file("copy.candelabra.json", file.as_bytes())
            .unwrap(),
        Opened::Project
    );
    assert_eq!(next.read(|s| s.projects.list().len()), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn without_kept_projects_nothing_is_added() {
    // (the web: its projects are its own still)
    let app = AppCtx::new();
    app.open_file("road.ldt", road()).unwrap();
    assert!(app.read(|s| s.projects.list().is_empty()));
}

/// A luminaire copied into another project is that project's own from then
/// on; linked, its name and spectrum stay the same in every project it is
/// linked in. Into "a new project" the one in use stays.
#[test]
fn a_luminaire_copied_and_linked() {
    let dir = folder("shared");
    let mut p = Projects::kept_in(Arc::new(Folder::new(&dir)));
    let office = p.create("Office");
    let lum = item_of("road.ldt", road(), ItemKind::Luminaire);
    let item = lum.id.clone();
    p.add(lum);
    let hall = p.create("Hall");
    p.choose(&office);
    // a copy: renamed there only
    assert_eq!(
        p.share_item(&office, &item, &hall, false),
        Some(hall.clone())
    );
    assert!(p.rename_item(&hall, &item, "Road, hall"));
    let name = |p: &Projects, project: &str| {
        p.get(project)
            .and_then(|x| x.items.iter().find(|i| i.id == item))
            .map(|i| i.name.clone())
    };
    assert_eq!(name(&p, &office).as_deref(), Some("road.ldt"));
    assert!(p.linked_in(&office, &item).is_empty());
    // linked into a new project (the one in use stays): the same name and
    // spectrum wherever it is linked
    let new = p
        .share_item(&office, &item, "", true)
        .expect("a new project");
    assert_eq!(p.current_id(), office);
    assert_eq!(p.linked_in(&office, &item), vec![p.untitled.clone()]);
    assert!(p.rename_item(&new, &item, "Road luminaire"));
    assert_eq!(name(&p, &office).as_deref(), Some("Road luminaire"));
    assert!(p.attach_spectrum(&office, &item, "led.spd", "380 0.1\n"));
    let spectrum = p
        .get(&new)
        .and_then(|x| x.items.iter().find(|i| i.id == item))
        .and_then(|i| i.spectrum.clone());
    assert_eq!(spectrum.map(|s| s.name).as_deref(), Some("led.spd"));
    // the copy in the hall is not linked: its own name and no spectrum
    assert_eq!(name(&p, &hall).as_deref(), Some("Road, hall"));
    assert!(p.detach_spectrum(&new, &item));
    assert!(p
        .get(&office)
        .and_then(|x| x.items.iter().find(|i| i.id == item))
        .is_some_and(|i| i.spectrum.is_none()));
    // not into itself, not into the Demo
    assert_eq!(p.share_item(&office, &item, &office, false), None);
    assert_eq!(
        p.share_item(&office, &item, crate::project::DEMO_ID, false),
        None
    );
    // kept: the links are in the project files
    let again = Projects::kept_in(Arc::new(Folder::new(&dir)));
    assert_eq!(again.linked_in(&new, &item), vec!["Office".to_string()]);
}

#[test]
fn edited_started_and_counted() {
    let mut p = Projects::default();
    let r0 = p.rev();
    let office = p.create("Office");
    assert!(p.rev() > r0, "a change counts");
    // a closure edits a project; touched: stamped and on top
    let hall = p.create("Hall");
    assert_eq!(p.list()[0].id, hall);
    let r1 = p.rev();
    assert!(p.edit(&office, true, |x| x.name = "Office 2".into()));
    assert!(p.rev() > r1);
    assert_eq!(p.list()[0].id, office, "touched goes to the top");
    assert_eq!(p.get(&office).unwrap().name, "Office 2");
    // not touched: the order stays
    assert!(p.edit(&hall, false, |x| x.active = None));
    assert_eq!(p.list()[0].id, office);
    // no such project (the Demo)
    assert!(!p.edit(crate::project::DEMO_ID, true, |_| {}));
    // a project made elsewhere is one of the user's, the one in use
    let copy = p.get(&office).unwrap().duplicate("Office copy", now());
    let id = p.start(copy);
    assert_eq!(p.current_id(), id);
    assert_eq!(p.list()[0].id, id);
    assert_eq!(p.list().len(), 3);
    // the same again replaces it
    let again = p.get(&id).unwrap().clone();
    p.start(again);
    assert_eq!(p.list().len(), 3);
    // a deletion counts too
    let r2 = p.rev();
    assert!(p.delete(&hall));
    assert!(p.rev() > r2);
}
