//! The top panel driven as a renderer drives it: the menus' items, every
//! format saved and read back, the report, files opened (a luminaire, a
//! sensor, a spectrum to attach), the Project menu, the settings and what
//! is kept of them.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::SAMPLES;
use crate::ui::node::Kind;
use crate::ui::{EventKind, Session, UiEvent, Value};

fn bar(app: &AppCtx) -> Session<AppBar> {
    Session::open(Env::new("en").in_app(app), &Vec::new())
}

fn with_sample(id: &str) -> (AppCtx, Session<AppBar>) {
    let app = AppCtx::new();
    app.set_luminaire(sample(id).expect(id));
    let s = bar(&app);
    (app, s)
}

fn items(s: &Session<AppBar>, menu: &str) -> Vec<Opt> {
    match &s.table().get(menu).unwrap_or_else(|| panic!("{menu}")).kind {
        Kind::Button(b) => b.menu.clone(),
        _ => panic!("{menu}: a menu button"),
    }
}

fn item(s: &Session<AppBar>, menu: &str, key: &str) -> Option<Opt> {
    items(s, menu).into_iter().find(|o| o.key == key)
}

fn pick(s: &mut Session<AppBar>, menu: &str, key: &str) {
    s.dispatch(UiEvent::new(
        menu,
        EventKind::Press {
            item: key.to_string(),
        },
    ));
}

fn title(s: &Session<AppBar>, id: &str) -> String {
    match &s.table().get(id).unwrap_or_else(|| panic!("{id}")).kind {
        Kind::Button(b) => b.title.clone(),
        _ => panic!("{id}: a button"),
    }
}

fn text(s: &Session<AppBar>, resource: &str) -> String {
    match s.resource(resource) {
        Some(Resource::Text { text, .. }) => text,
        other => panic!("{resource}: {:?}", other.map(|_| "not text")),
    }
}

fn toasts(effects: &[Effect]) -> Vec<(String, Tone)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Toast { text, tone } => Some((text.clone(), *tone)),
            _ => None,
        })
        .collect()
}

/// A file picked through File › Open: its `file` event, then its bytes.
fn open(s: &mut Session<AppBar>, name: &str, bytes: &[u8]) -> Vec<Effect> {
    let token = format!("t-{name}");
    s.dispatch(UiEvent::new(
        crate::ui::ROOT,
        EventKind::File {
            token: token.clone(),
            name: name.to_string(),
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
    s.take_effects()
}

#[test]
fn the_panel_in_every_language() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let app = AppCtx::new();
        let s = Session::<AppBar>::open(Env::new(lang).in_app(&app), &Vec::new());
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
        for id in [
            "bar", "file", "project", "theme", "units", "observer", "language",
        ] {
            assert!(s.table().get(id).is_some(), "{lang}: {id}");
        }
        // Help opens the welcome page, when the app has one
        assert_eq!(
            s.table().get("help").is_some(),
            crate::screens::ROUTES.contains(&"welcome"),
            "{lang}"
        );
    }
}

#[test]
fn without_a_luminaire_nothing_to_save() {
    let app = AppCtx::new();
    let s = bar(&app);
    for (key, ..) in FORMATS.iter().filter(|f| f.0 != "spdx") {
        assert!(!item(&s, "file", key).unwrap().enabled, "{key}");
    }
    assert!(!item(&s, "file", "report").unwrap().enabled);
    // opening and starting a new one can be done
    assert!(item(&s, "file", "open").unwrap().enabled);
    assert!(item(&s, "file", "new").unwrap().enabled);
    let group = item(&s, "file", "ldt").unwrap().group;
    assert!(group.contains("No luminaire is open yet"), "{group}");
}

#[test]
fn every_format_saved_and_read_back() {
    let (_, mut s) = with_sample("road-luminaire");
    let group = item(&s, "file", "ldt").unwrap().group;
    assert!(group.starts_with("Luminaire · "), "{group}");
    // no spectrum: no TM-27 file
    assert!(item(&s, "file", "spdx").is_none());
    for (key, resource, ending, mime) in FORMATS.iter().filter(|f| f.0 != "spdx") {
        pick(&mut s, "file", key);
        assert_eq!(
            s.take_effects(),
            vec![Effect::SaveFile {
                name: format!("road_luminaire.{ending}"),
                mime: mime.to_string(),
                resource: resource.to_string(),
            }],
            "{key}"
        );
        let written = text(&s, resource);
        match *key {
            "ldt" => {
                let back = eulumdat::Eulumdat::parse(&written).expect("LDT");
                assert!((back.luminous_flux() - 33_200.0).abs() < 1.0);
            }
            "ies" | "ies_rotated" => {
                let back = eulumdat::IesParser::parse(&written).expect("IES");
                assert!(back.max_intensity() > 0.0, "{key}");
            }
            _ => {
                let back = eulumdat::atla::parse(&written).expect(key);
                assert!(!back.emitters.is_empty(), "{key}");
            }
        }
    }
    // the turned IES is another file than the plain one
    assert_ne!(text(&s, "file_ies"), text(&s, "file_ies_rotated"));
}

#[test]
fn a_spectrum_goes_into_a_tm27_file_and_the_report() {
    let (_, mut s) = with_sample("demo-led-3000k");
    pick(&mut s, "file", "spdx");
    assert!(matches!(
        s.take_effects().as_slice(),
        [Effect::SaveFile { name, .. }] if name.ends_with(".spdx")
    ));
    let spdx = text(&s, "file_spdx");
    assert!(
        eulumdat::atla::spdx::parse(&spdx).is_ok(),
        "{}",
        &spdx[..200.min(spdx.len())]
    );
    // the report ends with the colour-quality chapter
    pick(&mut s, "file", "report");
    match s.take_effects().as_slice() {
        [Effect::Report { name, typst }] => {
            assert!(name.ends_with(".pdf"), "{name}");
            assert_eq!(typst, REPORT_TYPST);
        }
        other => panic!("{other:?}"),
    }
    let report = text(&s, REPORT_TYPST);
    assert!(
        report.contains("Colour") || report.contains("TM-30"),
        "no colour chapter"
    );
    // while it is made the item says so and cannot be pressed again
    let busy = item(&s, "file", "report").unwrap();
    assert!(!busy.enabled && busy.label == "Generating PDF...");
    // made: the item is back; failed: a passing message says why
    s.dispatch(UiEvent::new(
        crate::ui::ROOT,
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": false, "error": "no fonts"}),
        },
    ));
    let said = toasts(&s.take_effects());
    assert_eq!(said.len(), 1);
    assert!(said[0].0.contains("no fonts") && said[0].1 == Tone::Error);
    assert!(item(&s, "file", "report").unwrap().enabled);
}

#[test]
fn bim_data_names_tm32() {
    let (_, s) = with_sample("tm-32-24-office-downlight-bim");
    assert!(item(&s, "file", "tm33_xml")
        .unwrap()
        .label
        .contains("TM-32-24"));
}

#[test]
fn opening_files() {
    let app = AppCtx::new();
    let mut s = bar(&app);
    pick(&mut s, "file", "open");
    match s.take_effects().as_slice() {
        [Effect::OpenFile {
            node,
            accept,
            multiple,
        }] => {
            assert_eq!(node, crate::ui::ROOT);
            assert!(*multiple && accept.contains(&".ies".to_string()));
        }
        other => panic!("{other:?}"),
    }
    // a luminaire
    let road = SAMPLES.iter().find(|s| s.0 == "road-luminaire").unwrap().3;
    let said = toasts(&open(&mut s, "road.ldt", road.as_bytes()));
    assert_eq!(said, vec![("Opened: road.ldt".to_string(), Tone::Normal)]);
    assert_eq!(app.luminaire().unwrap().name, "road.ldt");
    assert!(item(&s, "file", "ldt").unwrap().enabled);
    // a sensor joins the app's sensors and the Project menu
    let sensor = include_bytes!("../../../demo/demo_ceiling_360.ldt");
    let said = toasts(&open(&mut s, "ceiling.ldt", sensor));
    assert_eq!(said[0].0, "Sensors: ceiling.ldt");
    assert!(item(&s, "project", "sensor:ceiling.ldt").is_some());
    // a spectrum is attached to the luminaire in work
    let spd = include_str!("../../../demo/demo_led_3000k.spd");
    let said = toasts(&open(&mut s, "led.spd", spd.as_bytes()));
    assert_eq!(said[0].1, Tone::Normal, "{said:?}");
    assert!(
        item(&s, "file", "spdx").is_some(),
        "the spectrum is the luminaire's now"
    );
    // what cannot be read says so
    let said = toasts(&open(&mut s, "notes.json", b"{\"not\": \"a luminaire\"}"));
    assert_eq!(said[0].1, Tone::Error);
    assert!(
        said[0].0.starts_with("Could not open notes.json"),
        "{said:?}"
    );
    // an empty answer: the file could not be read
    let said = toasts(&open(&mut s, "gone.ldt", b""));
    assert_eq!(said[0].1, Tone::Error);
}

#[test]
fn a_new_luminaire() {
    let app = AppCtx::new();
    let mut s = bar(&app);
    pick(&mut s, "file", "new");
    let l = app.luminaire().expect("a new luminaire");
    assert_eq!(l.name, "New");
    assert!((l.ldt.luminous_flux() - 1000.0).abs() < 1e-6);
    assert!(item(&s, "file", "ldt").unwrap().enabled);
}

#[test]
fn the_project_menu() {
    let app = AppCtx::new();
    let mut s = bar(&app);
    let all = items(&s, "project");
    assert_eq!(
        all.iter().filter(|o| o.key.starts_with("sample:")).count(),
        crate::demo::samples().len()
    );
    assert!(title(&s, "project").contains("Demo project"));
    // a sample is the luminaire in work, ticked in the menu
    pick(&mut s, "project", "sample:projector");
    assert_eq!(app.luminaire().unwrap().name, "projector.ldt");
    assert_eq!(item(&s, "project", "sample:projector").unwrap().icon, "✓");
    assert_eq!(
        item(&s, "project", "sample:road-luminaire").unwrap().icon,
        ""
    );
    // (named as the luminaire calls itself)
    assert_eq!(
        toasts(&s.take_effects())[0].0,
        "Opened: CDM-TD 70W Projector"
    );
    // the demo sensors, then one of them on the Sensors page
    assert!(item(&s, "project", "demo_sensors").is_some());
    pick(&mut s, "project", "demo_sensors");
    assert_eq!(app.read(|a| a.sensors.len()), 6);
    assert!(item(&s, "project", "demo_sensors").is_none());
    let first = app.read(|a| a.sensors[0].name.clone());
    pick(&mut s, "project", &format!("sensor:{first}"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "sensors".into(),
            link: vec![("pick".into(), first.clone())],
        }]
    );
    // the Sensors page takes it
    let sensors = Session::<crate::screens::sensors::SensorScreen>::open(
        Env::new("en").in_app(&app),
        &vec![("pick".to_string(), first.clone())],
    );
    assert_eq!(sensors.model().selected.as_deref(), Some(first.as_str()));
}

#[test]
fn a_projects_floor_in_the_project_menu() {
    use eulumdat::zonal::FloorDesign;
    let app = AppCtx::new();
    let floor = FloorDesign::new("f7", "Ground floor");
    app.update(|a| {
        a.projects.put(crate::project::ProjectItem::new(
            "Ground floor",
            serde_json::to_string(&floor).unwrap(),
            crate::project::ItemKind::Floor,
            crate::library::LibrarySource::LocalFile,
            0.0,
        ))
    });
    let mut s = bar(&app);
    let o = item(&s, "project", "item:floor-f7").expect("the floor offered");
    assert_eq!(o.label, "Ground floor");
    assert!(o.group.contains("Floors"));
    // the Interior designer shows it
    pick(&mut s, "project", "item:floor-f7");
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "interior".into(),
            link: vec![("floor".into(), "f7".into())],
        }]
    );
    let designer = Session::<crate::screens::interior::InteriorDesigner>::open(
        Env::new("en").in_app(&app),
        &vec![("floor".to_string(), "f7".to_string())],
    );
    assert_eq!(designer.model().floor.floor.name, "Ground floor");
}

#[test]
fn the_settings_and_what_is_kept() {
    let app = AppCtx::new();
    let mut s = bar(&app);
    // light now: the button offers dark
    assert_eq!(title(&s, "theme"), "🌙");
    s.dispatch(UiEvent::press("theme"));
    assert_eq!(
        s.take_effects(),
        vec![
            Effect::Store {
                key: "theme".into(),
                value: Some("dark".into())
            },
            Effect::intent_with("set_theme", serde_json::json!({"theme": "dark"})),
        ]
    );
    // the shell shows it dark: the button offers light
    let mut env = s.env().clone();
    env.dark = true;
    s.set_env(env);
    assert_eq!(title(&s, "theme"), "☀️");
    // the units are the app's
    assert_eq!(title(&s, "units"), "SI");
    s.dispatch(UiEvent::press("units"));
    assert_eq!(app.read(|a| a.units), UnitSystem::Imperial);
    assert_eq!(title(&s, "units"), "IMP");
    assert!(s.take_effects().contains(&Effect::Store {
        key: "unit_system".into(),
        value: Some("imperial".into())
    }));
    // so is the observer
    s.dispatch(UiEvent::change("observer", Value::Text("v10".into())));
    assert_eq!(app.read(|a| a.observer), Observer::V10);
    assert!(s.take_effects().contains(&Effect::Store {
        key: "observer".into(),
        value: Some("v10".into())
    }));
    // the language is the shell's
    s.dispatch(UiEvent::change("language", Value::Text("de".into())));
    assert_eq!(
        s.take_effects(),
        vec![
            Effect::Store {
                key: "language".into(),
                value: Some("de".into())
            },
            Effect::intent_with("set_language", serde_json::json!({"lang": "de"})),
        ]
    );
    // a language that is not offered is not taken
    s.dispatch(UiEvent::change("language", Value::Text("xx".into())));
    assert!(s.take_effects().is_empty());
}

#[test]
fn kept_settings_are_the_app_s_from_the_start() {
    let app = AppCtx::new();
    let mut env = Env::new("en").in_app(&app);
    env.stored.insert("unit_system".into(), "imperial".into());
    env.stored.insert("observer".into(), "v10".into());
    let s = Session::<AppBar>::open(env, &Vec::new());
    assert_eq!(
        app.read(|a| (a.units, a.observer)),
        (UnitSystem::Imperial, Observer::V10)
    );
    assert_eq!(title(&s, "units"), "IMP");
    match &s.table().get("observer").unwrap().kind {
        Kind::Choice(c) => assert_eq!(c.value, "v10"),
        _ => panic!("observer: a choice"),
    }
}

#[test]
fn where_the_menus_go() {
    // only a shell with a menu bar offers it
    let app = AppCtx::new();
    let s = bar(&app);
    assert!(item(&s, "file", "menus").is_none());
    let mut s = Session::<AppBar>::open(
        Env::new("en").in_app(&app).with_caps(&[CAP_MENU_BAR]),
        &Vec::new(),
    );
    assert_eq!(
        item(&s, "file", "menus").unwrap().label,
        "Menus in the menu bar"
    );
    pick(&mut s, "file", "menus");
    assert_eq!(
        s.take_effects(),
        vec![
            Effect::Store {
                key: "menus".into(),
                value: Some("menubar".into())
            },
            Effect::intent_with("set_menus", serde_json::json!({"menus": "menubar"})),
        ]
    );
    // now they are in the menu bar: the item takes them back
    assert_eq!(
        item(&s, "file", "menus").unwrap().label,
        "Menus in the window"
    );
    pick(&mut s, "file", "menus");
    assert_eq!(
        s.take_effects(),
        vec![
            Effect::Store {
                key: "menus".into(),
                value: None
            },
            Effect::intent_with("set_menus", serde_json::json!({"menus": "window"})),
        ]
    );
}

#[test]
fn about_and_the_source() {
    let app = AppCtx::new();
    let mut s = bar(&app);
    pick(&mut s, "file", "github");
    assert_eq!(
        s.take_effects(),
        vec![Effect::OpenUrl {
            url: SOURCE_URL.into()
        }]
    );
    assert!(s.table().get("about").is_none());
    pick(&mut s, "file", "about");
    assert!(s.table().get("about").is_some());
    assert!(s.table().problems().is_empty());
    s.dispatch(UiEvent::new(
        "about",
        EventKind::Press {
            item: "source".into(),
        },
    ));
    assert_eq!(
        s.take_effects(),
        vec![Effect::OpenUrl {
            url: SOURCE_URL.into()
        }]
    );
    assert!(s.table().get("about").is_none());
}

#[test]
fn file_names() {
    let (app, _) = with_sample("road-luminaire");
    assert_eq!(file_base(&app.luminaire().unwrap()), "road_luminaire");
    let mut l = app.luminaire().unwrap();
    l.name = "folder/sub/My lamp.IES".into();
    assert_eq!(file_base(&l), "My lamp");
    l.name = String::new();
    assert!(!file_base(&l).is_empty());
}

/// File › GLDF: the luminaire as a GLDF container (gldf-rs), its photometry
/// inside; a luminaire with a spectrum goes through its TM-33 document.
#[cfg(feature = "gldf")]
#[test]
fn the_luminaire_as_a_gldf() {
    for id in ["road-luminaire", "demo-led-3000k"] {
        let (_, mut s) = with_sample(id);
        assert!(item(&s, "file", "gldf").is_some(), "{id}");
        pick(&mut s, "file", "gldf");
        let effects = s.take_effects();
        let Some(Effect::SaveFile { name, resource, .. }) = effects.first() else {
            panic!("{effects:?}")
        };
        assert!(name.ends_with(".gldf"), "{name}");
        let Some(Resource::Bytes { bytes, .. }) = s.resource(resource) else {
            panic!("{id}: no GLDF")
        };
        assert!(bytes.starts_with(b"PK"), "{id}: a zip");
        let gldf = gldf_rs::editable::EditableGldf::from_buf(bytes).expect("gldf-rs reads it");
        assert!(!gldf.embedded_files.is_empty(), "{id}");
    }
}
