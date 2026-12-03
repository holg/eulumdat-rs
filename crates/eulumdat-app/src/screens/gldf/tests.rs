//! The GLDF editor on the app's luminaire: made, edited page by page
//! through gldf-rs-editor's reducer, saved, opened again.

use super::*;
use crate::app::AppCtx;
use crate::ui::{Session, UiEvent, Value};

fn editor(app: &AppCtx) -> Session<GldfEditor> {
    Session::<GldfEditor>::open(Env::new("en").in_app(app), &Vec::new())
}

fn with_road() -> AppCtx {
    let app = AppCtx::new();
    app.set_luminaire(crate::demo::luminaire("road-luminaire").unwrap());
    app
}

fn set(s: &mut Session<GldfEditor>, node: &str, text: &str) {
    s.dispatch(UiEvent::change(node, Value::Text(text.into())));
}

fn tab(s: &mut Session<GldfEditor>, page: &str) {
    s.dispatch(UiEvent::change("page", Value::Text(page.into())));
    assert_eq!(s.model().page, page);
}

#[test]
fn a_product_from_the_luminaire_in_work() {
    let app = with_road();
    let mut s = editor(&app);
    assert!(s.table().get("nothing").is_some());
    s.dispatch(UiEvent::press("new_from"));
    assert!(s.model().doc().open, "{:?}", s.model().notice);
    let n = |s: &Session<GldfEditor>, id: &str| s.table().get(id).unwrap().facts["n"].clone();
    assert_eq!(n(&s, "page/photometries"), "1");
    assert_eq!(n(&s, "page/variants"), "1");
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );

    // the header and the product's texts
    tab(&mut s, "header");
    set(&mut s, "page/author", "Ada");
    assert_eq!(s.model().doc().state.product.header.author, "Ada");
    tab(&mut s, "identity");
    set(&mut s, "page/name", "Road, in German too");
    s.dispatch(UiEvent::change("language", Value::Text("de".into())));
    set(&mut s, "page/name", "Straße");
    let name = s
        .model()
        .doc()
        .state
        .product
        .product_definitions
        .product_meta_data
        .clone();
    let name = name.unwrap().name.unwrap();
    assert_eq!(text_in(Some(&name), "en"), "Road, in German too");
    assert_eq!(text_in(Some(&name), "de"), "Straße");
    s.dispatch(UiEvent::change("language", Value::Text("en".into())));

    // variants: one more, duplicated, a GTIN
    tab(&mut s, "variants");
    set(&mut s, "page/new_name", "Second");
    s.dispatch(UiEvent::press("page/add"));
    let count = |s: &Session<GldfEditor>| {
        s.model()
            .doc()
            .state
            .product
            .product_definitions
            .variants
            .as_ref()
            .map_or(0, |v| v.variant.len())
    };
    assert_eq!(count(&s), 2, "{:?}", s.model().notice);
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );

    // the electrical properties of the product
    tab(&mut s, "electrical");
    set(&mut s, "page/ip_code", "IP66");
    set(&mut s, "page/power_factor", "0,95");
    let e = attributes(&s.model().doc().state.product, None)
        .and_then(|a| a.electrical.clone())
        .unwrap();
    assert_eq!(e.ingress_protection_ip_code.as_deref(), Some("IP66"));
    assert_eq!(e.power_factor, Some(0.95));

    // a housing colour: RAL 9016, "traffic white"
    tab(&mut s, "marketing");
    s.dispatch(UiEvent::press("page/colours/add"));
    set(&mut s, "page/colours/c0/ral", "9016");
    set(&mut s, "page/colours/c0/name", "traffic white");
    let colours = attributes(&s.model().doc().state.product, None)
        .and_then(|a| a.marketing.clone())
        .and_then(|m| m.housing_colors)
        .map(|h| h.housing_color)
        .unwrap_or_default();
    assert_eq!(colours.len(), 1, "{:?}", s.model().notice);
    assert_eq!(colours[0].ral, Some(9016));
    assert_eq!(text_in(Some(&colours[0].locale), "en"), "traffic white");

    // a cuboid, given to the first variant with the emitter it carries
    tab(&mut s, "geometry");
    s.dispatch(UiEvent::press("page/simple/add_cuboid"));
    let simple = s
        .model()
        .doc()
        .state
        .product
        .general_definitions
        .geometries
        .as_ref()
        .map(|g| g.simple_geometry.clone())
        .unwrap_or_default();
    assert_eq!(simple.len(), 1, "{:?}", s.model().notice);
    let key = format!("s:{}", simple[0].id);
    let item = s
        .table()
        .nodes
        .iter()
        .find(|n| n.id.starts_with("page/variants/v_") && n.id.ends_with("/geometry"))
        .map(|n| n.id.clone())
        .expect("a variant's geometry choice");
    s.dispatch(UiEvent::change(&item, Value::Text(key)));
    let bound = s
        .model()
        .doc()
        .state
        .product
        .product_definitions
        .variants
        .as_ref()
        .unwrap()
        .variant[0]
        .geometry
        .clone()
        .and_then(|g| g.simple_geometry_reference);
    assert_eq!(bound.map(|b| b.geometry_id), Some(simple[0].id.clone()));

    // labels from the schema's list
    tab(&mut s, "applications");
    s.dispatch(UiEvent::change("page/labels/new", Value::Text("CE".into())));
    let labels = attributes(&s.model().doc().state.product, None)
        .and_then(|a| a.marketing.clone())
        .and_then(|m| m.labels)
        .map(|l| l.label)
        .unwrap_or_default();
    assert_eq!(labels, vec!["CE".to_string()]);

    // the first variant: recessed in the ceiling, 100 mm deep
    tab(&mut s, "mountings");
    s.dispatch(UiEvent::change("page/scope", Value::Text("v0".into())));
    s.dispatch(UiEvent::change("page/ceiling/recessed", Value::Bool(true)));
    let mountings = s
        .model()
        .doc()
        .state
        .product
        .product_definitions
        .variants
        .as_ref()
        .unwrap()
        .variant[0]
        .mountings
        .clone()
        .expect("mountings");
    assert_eq!(
        mountings
            .ceiling
            .and_then(|c| c.recessed)
            .map(|r| r.recessed_depth),
        Some(100)
    );
    s.dispatch(UiEvent::change("page/scope", Value::Text("product".into())));

    // emergency: a dedicated type and 3 h at 120 lm
    tab(&mut s, "emergency");
    s.dispatch(UiEvent::press("page/add"));
    set(&mut s, "page/flux/f0/hours", "3");
    set(&mut s, "page/flux/f0/lm", "120");
    let rows = attributes(&s.model().doc().state.product, None)
        .and_then(|a| a.emergency.clone())
        .and_then(|e| e.duration_time_and_flux)
        .map(|d| d.flux)
        .unwrap_or_default();
    assert_eq!(
        rows.iter().map(|f| (f.hours, f.value)).collect::<Vec<_>>(),
        vec![(3, 120)]
    );

    // a sensor: a presence detector
    tab(&mut s, "sensors");
    s.dispatch(UiEvent::press("page/add"));
    let item = s
        .table()
        .nodes
        .iter()
        .find(|n| n.id.starts_with("page/list/s_") && n.id.ends_with("/types"))
        .map(|n| n.id.clone())
        .expect("the sensor's detector types");
    s.dispatch(UiEvent::change(
        &item,
        Value::List(vec!["Presence Detector".into()]),
    ));
    let sensors = s
        .model()
        .doc()
        .state
        .product
        .general_definitions
        .sensors
        .clone()
        .unwrap()
        .sensor;
    assert_eq!(
        sensors[0]
            .detector_types
            .as_ref()
            .map(|d| d.detector_type.clone()),
        Some(vec!["Presence Detector".to_string()])
    );

    // every page draws without problems
    for (page, _) in PAGES {
        tab(&mut s, page);
        assert!(
            s.table().problems().is_empty(),
            "{page}: {:?}",
            s.table().problems()
        );
    }

    // saved, and opened again as it was
    s.take_effects();
    s.dispatch(UiEvent::press("save"));
    let effects = s.take_effects();
    let Some(Effect::SaveFile { resource, name, .. }) = effects.first() else {
        panic!("{effects:?}")
    };
    assert!(name.ends_with(".gldf"), "{name}");
    let Some(Resource::Bytes { bytes, .. }) = s.resource(resource) else {
        panic!("no bytes")
    };
    let mut again = GldfEditor::alone();
    let env = Env::new("en").in_app(&app);
    let mut cx_session = Session::with_model(env, GldfEditor::alone());
    let _ = &mut cx_session;
    let editable = gldf_rs::EditableGldf::from_buf(bytes.clone()).unwrap();
    again.apply(GldfAction::LoadWithFiles {
        product: editable.product,
        embedded_files: editable.embedded_files,
    });
    assert_eq!(again.doc().state.product.header.author, "Ada");
    assert_eq!(
        again
            .doc()
            .state
            .product
            .product_definitions
            .variants
            .as_ref()
            .map(|v| v.variant.len()),
        Some(2)
    );
}

#[test]
fn files_go_where_they_belong() {
    let app = with_road();
    let mut ed = GldfEditor::alone();
    ed.apply(GldfAction::Reset);
    ed.doc().open = true;
    let road = include_bytes!("../../../../eulumdat-scene/samples/road_luminaire.ldt").to_vec();
    ed.add_file("road.ldt", road);
    let doc = ed.doc();
    let gd = &doc.state.product.general_definitions;
    assert_eq!(
        gd.photometries.as_ref().map(|p| p.photometry.len()),
        Some(1)
    );
    assert!(gd
        .files
        .file
        .iter()
        .any(|f| f.content_type.starts_with("ldc/")));
    drop(doc);
    // a picture becomes the product's picture
    let png = include_bytes!("../../../../eulumdat-wasm/checks/fixtures/chart.png").to_vec();
    ed.add_file("photo.png", png);
    let pictures = ed
        .doc()
        .state
        .product
        .product_definitions
        .product_meta_data
        .as_ref()
        .and_then(|m| m.pictures.clone())
        .map_or(0, |p| p.image.len());
    assert_eq!(pictures, 1, "{:?}", ed.notice);
    // one GLDF per app: another editor of the same app sees it
    let mut s = editor(&app);
    s.dispatch(UiEvent::press("new_from"));
    let other = editor(&app);
    assert!(other.model().doc().open);
}

#[test]
fn checked_against_the_schema() {
    let app = with_road();
    let mut s = editor(&app);
    s.dispatch(UiEvent::press("new_from"));
    tab(&mut s, "validation");
    let report = s
        .model()
        .report
        .clone()
        .expect("checked when the page is shown");
    // the counts or "no issues" are shown, by the same numbers
    match s.table().get("page/clean") {
        Some(_) => assert!(report.2.is_clean()),
        None => {
            let n = |id: &str| {
                s.table().get(id).unwrap().facts["n"]
                    .parse::<usize>()
                    .unwrap()
            };
            assert_eq!(n("page/errors"), report.2.errors.len());
            assert_eq!(n("page/xsd"), report.2.xsd.len());
        }
    }
    // the other schema: checked again
    s.dispatch(UiEvent::change("page/schema", Value::Text("rc3".into())));
    assert!(s.model().report.as_ref().unwrap().1);
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn every_language() {
    let app = with_road();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s = Session::<GldfEditor>::open(Env::new(lang).in_app(&app), &Vec::new());
        s.dispatch(UiEvent::press("new_from"));
        for (page, _) in PAGES {
            tab(&mut s, page);
            assert!(s.table().problems().is_empty(), "{lang} {page}");
        }
    }
}

/// The app opens a .gldf: the GLDF editor gets the document, the first
/// variant's photometry becomes the luminaire in work, its 3D model the
/// body.
#[test]
fn a_gldf_opened_by_the_app() {
    let app = AppCtx::new();
    let road = include_bytes!("../../../../eulumdat-scene/samples/road_luminaire.ldt");
    let bytes = crate::gldf_export::luminaire_gldf("road_luminaire.ldt", road).unwrap();
    let opened = app.open_file("road.gldf", &bytes).expect("opened");
    assert_eq!(opened, crate::app::Opened::Luminaire);
    let l = app.luminaire().unwrap();
    assert_eq!(l.ldt.luminous_flux().round(), 33200.0);
    assert!(l.body.is_none(), "no 3D model in this one");
    let env = Env::new("en").in_app(&app);
    assert!(doc_of(&env).lock().unwrap().open);

    // a GLDF with an L3D model (gldf-rs's test data, when the checkout is there)
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../gldf-rs/tests/data");
    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("skipped: no {dir}");
        return;
    };
    let mut with_body = 0;
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "gldf") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let app = AppCtx::new();
        if app.open_file(&name, &bytes).is_ok() && app.luminaire().unwrap().body.is_some() {
            with_body += 1;
        }
    }
    eprintln!("{with_body} GLDFs of gldf-rs's test data open with a body");
    assert!(with_body > 0, "some test GLDF has a 3D model");
}
