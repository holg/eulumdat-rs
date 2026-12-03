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
    // one GLDF per app: another editor of the same app sees it
    let mut s = editor(&app);
    s.dispatch(UiEvent::press("new_from"));
    let other = editor(&app);
    assert!(other.model().doc().open);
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
