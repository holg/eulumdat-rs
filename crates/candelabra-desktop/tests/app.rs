//! The desktop app as a whole: a luminaire file opened for the app, the
//! tools reached through the navigation (the app core's catalogue), and
//! all of them working on the same luminaire.

use candelabra_desktop::app::DesktopApp;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use eulumdat_app::app::CandelabraExt;
use eulumdat_app::screens::luminaire::SAMPLES;
use eulumdat_app::ui::Env;

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder");
    dir
}

fn harness(app: DesktopApp) -> Harness<'static, DesktopApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 1000.0))
        .with_context_setup(candelabra_desktop::setup)
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut DesktopApp| app.ui(ui), app);
    harness.run_steps(4);
    harness
}

fn route(h: &Harness<'_, DesktopApp>) -> &'static str {
    h.state().screen().map_or("", |s| s.route())
}

fn go(h: &mut Harness<'_, DesktopApp>, tool: &str) {
    h.get_by_role_and_label(Role::Button, tool).click();
    h.run_steps(5);
}

#[test]
fn the_navigation_is_the_catalogue() {
    let app = DesktopApp::new(Env::new("de"));
    let tools = app.tools();
    assert!(tools.len() >= 7);
    let h = harness(app);
    // every tool has its button, named in the user's language
    for tool in &tools {
        h.get_by_role_and_label(Role::Button, &format!("{} {}", tool.icon, tool.title));
    }
    // nothing is opened yet
    assert_eq!(route(&h), "");
    h.get_by_label("Choose a tool on the left.");
}

#[test]
fn the_tools_work_on_the_same_luminaire() {
    let dir = folder("app-luminaire");
    let file = dir.join("road.ldt");
    std::fs::write(&file, SAMPLES[0].3).unwrap();
    let mut app = DesktopApp::new(Env::new("en"));
    // a file for the app: the luminaire to work on
    assert!(app.open_file(&file), "{}", app.note);
    assert_eq!(
        app.app().luminaire().map(|l| l.name),
        Some("road.ldt".into())
    );
    let mut h = harness(app);

    // the hub says what it is
    go(&mut h, "💡 Luminaire");
    assert_eq!(route(&h), "luminaire");
    h.get_by_label("Road Runner");
    // its diagrams: the polar view first, then another
    go(&mut h, "📈 Diagrams");
    assert_eq!(route(&h), "diagrams");
    h.get_by_role_and_label(Role::Image, "Polar");
    h.get_by_role_and_label(Role::Button, "Cone").click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::Image, "Cone");
    h.get_by_label_contains("E nadir");
    // its values: one changed in the table is the app's luminaire changed
    go(&mut h, "🔢 Intensity");
    assert_eq!(route(&h), "intensity-table");
    let before = h.state().app().ldt();
    let was = before.0.as_ref().unwrap().intensities[0][0];
    // (a cell is called by its column and its row: the first C-plane the
    // file stores, the first γ angle)
    let cell = match &h.state().screen().unwrap().node("values").unwrap().kind {
        eulumdat_app::ui::Kind::Table(t) => {
            format!("{}, {}", t.columns[1].title, t.rows[0].cells[0])
        }
        _ => panic!("a table"),
    };
    h.get_by_label(&cell).focus();
    h.run_steps(2);
    h.get_by_label(&cell)
        .set_text_value_accesskit(&format!("{}", was + 5.0));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(5);
    let after = h.state().app().ldt();
    assert_eq!(after.1, before.1 + 1, "the luminaire changed once");
    assert_eq!(after.0.unwrap().intensities[0][0], was + 5.0);
    // and what is wrong with it: the validation tool checks that very one
    go(&mut h, "✅ Validation");
    assert_eq!(route(&h), "validation");
    h.get_by_label("ATLA S001");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_that_is_no_luminaire_is_said_so() {
    let dir = folder("app-broken");
    let file = dir.join("broken.ldt");
    std::fs::write(&file, "not an ldt").unwrap();
    let mut app = DesktopApp::new(Env::new("en"));
    assert!(!app.open_file(&file));
    assert!(!app.note.is_empty());
    assert!(app.app().luminaire().is_none());
    // a sensor file joins the sensors, and is said so
    let sensor = dir.join("ceiling.ldt");
    std::fs::write(
        &sensor,
        include_bytes!("../../eulumdat-app/demo/demo_ceiling_360.ldt"),
    )
    .unwrap();
    assert!(app.open_file(&sensor));
    assert!(app.note.contains("ceiling.ldt"));
    assert_eq!(app.app().read(|a| a.sensors.len()), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_top_panel() {
    let dir = folder("app-bar");
    let file = dir.join("road.ldt");
    std::fs::write(&file, SAMPLES[0].3).unwrap();
    let mut app = DesktopApp::new(Env::new("en"));
    app.save_dir = Some(dir.clone());
    assert!(app.open_file(&file), "{}", app.note);
    let mut h = harness(app);

    // File › EULUMDAT: the luminaire saved as an LDT
    h.get_by_role_and_label(Role::Button, "File").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "EULUMDAT (.ldt)")
        .click();
    h.run_steps(4);
    let saved = std::fs::read_to_string(dir.join("road.ldt")).expect("road.ldt saved");
    assert!(eulumdat::Eulumdat::parse(&saved).is_ok());
    // … and as TM-33-23
    h.get_by_role_and_label(Role::Button, "File").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "IES TM-33-23 (XML)")
        .click();
    h.run_steps(4);
    let xml = std::fs::read_to_string(dir.join("road.xml")).expect("road.xml saved");
    assert!(eulumdat::atla::parse(&xml).is_ok());

    // the Project menu: a sample is the luminaire in work
    h.get_by_role_and_label(Role::Button, "📁 Demo project")
        .click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Projector").click();
    h.run_steps(4);
    assert_eq!(
        h.state().app().luminaire().map(|l| l.name),
        Some("projector.ldt".into())
    );

    // SI ⇄ imperial: the tools' units
    h.get_by_role_and_label(Role::Button, "SI").click();
    h.run_steps(4);
    assert_eq!(
        h.state().app().read(|a| a.units),
        eulumdat::UnitSystem::Imperial
    );
    h.get_by_role_and_label(Role::Button, "IMP");

    // dark: the window's appearance, kept (from a light window)
    h.ctx.set_theme(egui::Theme::Light);
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "🌙").click();
    h.run_steps(4);
    assert_eq!(h.ctx.theme(), egui::Theme::Dark);
    assert_eq!(
        h.state().settings().theme,
        eulumdat_app::settings::Theme::Dark
    );
    h.get_by_role_and_label(Role::Button, "☀️");

    // German: every screen and the navigation
    h.get_by_role_and_label(Role::ComboBox, "English").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Deutsch").click();
    h.run_steps(5);
    h.get_by_role_and_label(Role::Button, "📈 Diagramme");
    h.get_by_role_and_label(Role::Button, "Datei");
    assert_eq!(h.state().settings().language.as_deref(), Some("de"));
}

/// Daylight & Sky asks for a place: it is put aside, the globe picks one
/// ("Use this place"), and it comes back with that place, its own state
/// kept. (Without a GPU here the globe draws nothing: the cities around
/// are given to its panel by hand.)
#[test]
fn a_place_picked_on_the_globe() {
    use eulumdat_app::screens::daylight::DaylightSky;
    use eulumdat_app::screens::globe::{GlobePanel, Spot};
    let env = Env::new("en").with_caps(&[
        eulumdat_app::screens::globe::CAP_GLOBE,
        eulumdat_app::screens::light_scene::CAP_PLACE_PICKER,
    ]);
    let mut app = DesktopApp::new(env);
    app.open("daylight-sky", &vec![("skytime".into(), "21".into())]);
    let mut h = harness(app);
    h.get_by_role_and_label(Role::Button, "🌍 Pick on the globe")
        .click();
    h.run_steps(4);
    assert!(h.state().globe.is_some(), "the globe is shown");
    h.get_by_label_contains("asks for a place");
    {
        let globe = h.state_mut().globe.as_mut().unwrap();
        globe.panel.update::<GlobePanel>(|m| {
            m.ready = true;
            m.around = vec![Spot {
                name: "Sydney".into(),
                region: "New South Wales".into(),
                country: "Australia".into(),
                emoji: "🇦🇺".into(),
                lat: -33.87,
                lon: 151.21,
                dist_km: 2.0,
                timezone: "Australia/Sydney".into(),
                utc: 10.0,
                dst: "south".into(),
            }];
        });
    }
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "✓ Use this place")
        .click();
    h.run_steps(4);
    // back where it was asked, with the place and its own time of day
    assert!(h.state().globe.is_none());
    assert_eq!(route(&h), "daylight-sky");
    let (label, hour) = h
        .state()
        .screen()
        .and_then(|s| {
            s.model(|m: &DaylightSky| {
                (
                    m.picked
                        .as_ref()
                        .map(|p| p.label.clone())
                        .unwrap_or_default(),
                    m.hour,
                )
            })
        })
        .expect("the daylight sky");
    assert_eq!(label, "🇦🇺 Sydney, Australia");
    assert_eq!(hour, 21.0);
}

/// The TM-25 viewer: a ray file named in the link is read by the panel (in
/// pieces, beside the UI) and drawn beside it by the Light scene's engine,
/// in the app's own window (no Bevy window); its files are saved, and its
/// far field becomes the luminaire every tool works on.
#[test]
fn the_tm25_viewer() {
    use eulumdat_app::screens::tm25::Tm25Panel;
    let rays = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../eulumdat-wasm/checks/fixtures/two_colours.TM25RAY"
    );
    let dir = folder("app-tm25");
    let env = Env::new("en").with_caps(&[eulumdat_app::screens::tm25::CAP_TM25]);
    let mut app = DesktopApp::new(env);
    app.save_dir = Some(dir.clone());
    // the tool is in the navigation (the shell draws the rays)
    assert!(app.tools().iter().any(|t| t.route == "tm25"));
    app.open("tm25", &vec![("file".into(), rays.into())]);
    // no window of its own
    assert!(app.bevy_wanted().is_none());
    let mut h = harness(app);
    let read = |h: &Harness<'_, DesktopApp>| {
        h.state()
            .tm25
            .as_ref()
            .and_then(|t| t.panel.model(|m: &Tm25Panel| m.rays.is_some()))
            .unwrap_or(false)
    };
    for _ in 0..300 {
        if read(&h) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    assert!(read(&h), "the file read");
    h.run_steps(3);
    h.get_by_label("2000 rays, 2000 of them shown and analysed");
    // (the files are below the analysis, out of sight: pressed as the
    // renderer would)
    let press = |h: &mut Harness<'_, DesktopApp>, node: &str| {
        if let Some(tool) = h.state_mut().tm25.as_mut() {
            tool.panel.send(eulumdat_app::ui::UiEvent::press(node));
        }
        h.run_steps(4);
    };
    press(&mut h, "files/save_ldt");
    let ldt = std::fs::read_to_string(dir.join("two_colours.ldt")).expect("the LDT saved");
    assert!(eulumdat::Eulumdat::parse(&ldt).is_ok());
    // the far field as the luminaire: the diagrams show it
    press(&mut h, "files/use");
    assert_eq!(route(&h), "diagrams");
    assert!(h.state().tm25.is_none());
}
