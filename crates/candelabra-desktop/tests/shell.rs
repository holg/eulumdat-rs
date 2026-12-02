//! What a screen asks its shell to do, done by the desktop app: the
//! gallery's Shell tab driven through the accessibility tree. A file is
//! saved and shared, files are opened through the file dialog (scripted
//! here), a message passes, a value is kept for the next run, another
//! screen is gone to.

use candelabra_desktop::app::DesktopApp;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use eulumdat_app::screens::gallery::{Gallery, KEPT};
use eulumdat_app::ui::Env;

/// A folder of this test's own (made anew).
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder");
    dir
}

fn app(dir: &std::path::Path, wire: bool) -> Harness<'static, DesktopApp> {
    let mut app = DesktopApp::new(Env::new("en"));
    app.wire = wire;
    app.save_dir = Some(dir.to_path_buf());
    app.keep_in(dir.join("store.json"));
    assert!(app.open("gallery", &vec![("tab".into(), "shell".into())]));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 900.0))
        .with_context_setup(candelabra_desktop::setup)
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut DesktopApp| app.ui(ui), app);
    harness.run_steps(4);
    harness
}

fn model<R>(h: &Harness<'_, DesktopApp>, read: impl FnOnce(&Gallery) -> R) -> R {
    h.state()
        .screen()
        .and_then(|s| s.model(read))
        .expect("the gallery")
}

fn press(h: &mut Harness<'_, DesktopApp>, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(4);
}

fn the_shells_services(wire: bool) {
    let dir = folder(if wire { "shell-wire" } else { "shell" });
    let mut h = app(&dir, wire);
    // a file saved, and shared (a desktop saves that too)
    press(&mut h, "Save a file");
    let saved = dir.join("gallery-note.txt");
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), "Name: Hall 3\n");
    std::fs::remove_file(&saved).unwrap();
    press(&mut h, "Share it");
    assert!(saved.exists());
    // the file dialog (scripted): what is picked comes to the screen
    let picked = dir.join("road.ldt");
    std::fs::write(&picked, "an LDT").unwrap();
    h.state_mut().screen_mut().unwrap().scripted_files = Some(vec![picked]);
    press(&mut h, "Open files…");
    assert_eq!(model(&h, |m| m.files.clone()), ["dropped road.ldt"]);
    h.get_by_label_contains("dropped road.ldt");
    // a passing message: shown, then gone
    press(&mut h, "Say something");
    h.get_by_label("Hello from Hall 3");
    // a value kept: in the file, and there for the next run
    assert!(h.query_by_label("amber").is_none());
    h.get_by_role_and_label(Role::TextInput, "A value to keep")
        .click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "A value to keep")
        .type_text("amber");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(model(&h, |m| m.keep.clone()), "amber");
    let kept = candelabra_desktop::app::read_store(&dir.join("store.json"));
    assert_eq!(kept.get(KEPT).map(String::as_str), Some("amber"));
    // another screen (here: this one in another state)
    press(&mut h, "Go to Graphics");
    assert_eq!(model(&h, |m| m.tab.clone()), "graphics");
    // (the screen that opened was given what is kept)
    assert_eq!(model(&h, |m| m.keep.clone()), "amber");
    drop(h);

    // the next run
    let mut next = app(&dir, wire);
    assert_eq!(model(&next, |m| m.keep.clone()), "amber");
    press(&mut next, "Forget it");
    let kept = candelabra_desktop::app::read_store(&dir.join("store.json"));
    assert!(!kept.contains_key(KEPT));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_shells_services_in_process() {
    the_shells_services(false);
}

#[test]
fn the_shells_services_through_json() {
    the_shells_services(true);
}

#[test]
fn a_store_that_is_no_store_is_empty() {
    let dir = folder("shell-broken");
    std::fs::write(dir.join("store.json"), "not json").unwrap();
    assert!(candelabra_desktop::app::read_store(&dir.join("store.json")).is_empty());
    assert!(candelabra_desktop::app::read_store(&dir.join("none.json")).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}
