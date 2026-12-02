//! The Sensors screen in the egui renderer, inside the desktop shell: its
//! controls driven as a user's input (through the accessibility tree), its
//! report made by the shell, and a picture of it drawn off screen.

use candelabra_desktop::app::DesktopApp;
use candelabra_desktop::paint::OffScreen;
use candelabra_desktop::screen::ScreenUi;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use eulumdat_app::screens::sensors::SensorScreen;
use eulumdat_app::ui::{Env, Kind, LinkPairs};

fn pairs(link: &[(&str, &str)]) -> LinkPairs {
    link.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn app(link: &[(&str, &str)], wire: bool, save_dir: Option<std::path::PathBuf>) -> DesktopApp {
    let mut env = Env::new("en");
    env.today = "2026-12-02".into();
    let mut app = DesktopApp::new(env);
    app.wire = wire;
    app.save_dir = save_dir;
    assert!(app.open("sensors", &pairs(link)));
    app
}

fn harness(app: DesktopApp) -> Harness<'static, DesktopApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 900.0))
        .with_context_setup(candelabra_desktop::setup)
        // a machine without the system's symbol fonts draws boxes
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut DesktopApp| app.ui(ui), app);
    harness.run_steps(4);
    harness
}

fn model<R>(h: &Harness<'_, DesktopApp>, read: impl FnOnce(&SensorScreen) -> R) -> R {
    h.state()
        .screen()
        .and_then(|s| s.model(read))
        .expect("the Sensors screen")
}

fn link_of(h: &Harness<'_, DesktopApp>) -> LinkPairs {
    h.state().screen().expect("a screen").link()
}

/// The first row of the ranges table (walking across the sensor).
fn first_range(h: &Harness<'_, DesktopApp>) -> Vec<String> {
    let screen = h.state().screen().expect("a screen");
    match &screen.node("ranges").expect("the table").kind {
        Kind::Table(t) => t.rows[0].cells.clone(),
        _ => panic!("ranges is a table"),
    }
}

fn the_screens_controls(wire: bool) {
    let mut h = harness(app(&[("sensor", "demo")], wire, None));
    assert_eq!(first_range(&h)[1], "8.00 m");
    // another view: the link says so, the diagram is another resource revision
    let before = h.state().screen().unwrap().resource("diagram");
    h.get_by_role_and_label(Role::Button, "Polar (range)")
        .click();
    h.run_steps(4);
    assert!(link_of(&h).contains(&("sensorview".to_string(), "polar".to_string())));
    let after = h.state().screen().unwrap().resource("diagram");
    assert!(before.is_some() && after.is_some());
    assert!(
        format!("{before:?}") != format!("{after:?}"),
        "the diagram follows the view"
    );
    // the height: set on the slider, the ranges follow
    h.get_by_role_and_label(Role::Slider, "Height above the detection plane")
        .set_value_accesskit(3.0);
    h.run_steps(4);
    assert_eq!(model(&h, |m| m.height), 3.0);
    assert!(link_of(&h).contains(&("height".to_string(), "3".to_string())));
    // what is shown is what a screen opened by this link shows
    let fresh = ScreenUi::open("sensors", Env::new("en"), &link_of(&h)).expect("the screen");
    let Kind::Table(table) = &fresh.node("ranges").expect("the table").kind else {
        panic!("ranges is a table");
    };
    assert_eq!(first_range(&h), table.rows[0].cells);
    assert_ne!(first_range(&h)[1], "8.00 m", "the ranges follow the height");
    // another sensor from the menu
    h.get_by_role_and_label(Role::ComboBox, "Sensor").click();
    h.run_steps(4);
    h.get_by_label_contains("wall motion detector").click();
    h.run_steps(4);
    let chosen = model(&h, |m| m.selected.clone()).expect("a sensor was chosen");
    assert!(chosen.contains("wall motion detector"), "{chosen}");
    // the C-plane slider comes with its button and goes with its ✕
    h.get_by_label_contains("C-Plane").click();
    h.run_steps(4);
    assert!(h.state().screen().unwrap().node("cplane").is_some());
    assert!(model(&h, |m| m.c_plane).is_some());
    h.get_by_role_and_label(Role::Button, "✕").click();
    h.run_steps(4);
    assert!(h.state().screen().unwrap().node("cplane").is_none());
}

#[test]
fn the_sensors_screen() {
    the_screens_controls(false);
}

#[test]
fn the_sensors_screen_through_json() {
    the_screens_controls(true);
}

/// The report button: the shell compiles the screen's Typst source to a PDF,
/// saves it and tells the screen.
#[test]
fn a_report_made_by_the_shell() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sensor-report");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder for the report");
    let mut h = harness(app(&[("sensor", "demo")], false, Some(dir.clone())));
    h.get_by_label_contains("PDF report").click();
    h.run_steps(2);
    assert!(model(&h, |m| m.report_busy));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    while h.state().busy() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run_steps(1);
    }
    h.run_steps(2);
    assert!(!h.state().busy(), "the report took too long");
    assert!(!model(&h, |m| m.report_busy), "the screen was told");
    let written: Vec<_> = std::fs::read_dir(&dir)
        .expect("the folder")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    assert_eq!(written.len(), 1, "{written:?} · {}", h.state().note);
    assert_eq!(written[0].extension().and_then(|e| e.to_str()), Some("pdf"));
    let pdf = std::fs::read(&written[0]).expect("the report");
    assert!(
        pdf.starts_with(b"%PDF") && pdf.len() > 20_000,
        "{} bytes",
        pdf.len()
    );
    assert!(h.state().note.contains(".pdf"), "{}", h.state().note);
}

/// A picture of the screen without a window. The diagram is a texture made
/// in the first frame: it has to be there in the later ones too.
#[test]
fn a_picture_off_screen() {
    if std::env::var_os("CI").is_some() {
        eprintln!("skipped: no GPU to rely on");
        return;
    }
    let mut screen = match OffScreen::new(egui::vec2(1100.0, 900.0), 1.0, true) {
        Ok(screen) => screen,
        Err(why) => {
            eprintln!("skipped: {why}");
            return;
        }
    };
    let mut app = app(&[("sensor", "demo")], false, None);
    for _ in 0..5 {
        screen.frame(|ui| app.ui(ui));
    }
    let image = screen.image().expect("the picture");
    assert_eq!((image.width(), image.height()), (1100, 900));
    // the plan's tangential ring is amber, its presence ring blue: neither
    // colour is in the dark theme's widgets on the right half
    let (mut amber, mut blue) = (0, 0);
    for (x, _, pixel) in image.enumerate_pixels() {
        let [r, g, b, _] = pixel.0;
        if x < 520 {
            continue;
        }
        if r > 170 && g > 130 && b < 90 {
            amber += 1;
        }
        if b > 180 && r < 90 && g < 140 {
            blue += 1;
        }
    }
    assert!(
        amber > 300 && blue > 100,
        "amber {amber}, blue {blue}: the diagram is missing"
    );
}
