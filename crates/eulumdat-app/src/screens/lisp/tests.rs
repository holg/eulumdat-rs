//! The console runs scripts on the app's luminaire: values and output
//! shown, changes taken over, tools shown, files saved, definitions kept.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::ui::{Session, UiEvent, Value};

fn console(app: &AppCtx) -> Session<LispConsole> {
    Session::<LispConsole>::open(Env::new("en").in_app(app), &Vec::new())
}

fn run(s: &mut Session<LispConsole>, code: &str) {
    s.dispatch(UiEvent::change("code", Value::Text(code.into())));
    s.dispatch(UiEvent::press("run"));
}

#[test]
fn scripts_on_the_apps_luminaire() {
    let app = AppCtx::new();
    let mut s = console(&app);
    assert!(s.table().get("history/nothing").is_some());
    // a sample, then questions about it
    run(&mut s, "(LDT-SAMPLE \"road-luminaire\")");
    assert_eq!(
        app.luminaire().unwrap().ldt.luminous_flux().round(),
        33200.0
    );
    run(&mut s, "(LDT-FLUX)");
    let last = s.model().console().history.last().cloned().unwrap();
    assert_eq!(last.value, Ok("33200.0".into()), "{last:?}");
    // a change goes back to the app
    run(&mut s, "(LDT-SET-NAME \"Road, scripted\")");
    assert_eq!(
        app.luminaire().unwrap().ldt.luminaire_name,
        "Road, scripted"
    );
    // definitions stay for the next run
    run(&mut s, "(defun lm/w () (/ (LDT-FLUX) (LDT-WATTS)))");
    run(&mut s, "(lm/w)");
    let v = s
        .model()
        .console()
        .history
        .last()
        .unwrap()
        .value
        .clone()
        .unwrap();
    assert!(v.parse::<f64>().unwrap() > 50.0, "{v}");
    // an error is shown, not thrown
    run(&mut s, "(NOPE)");
    assert!(s.model().console().history.last().unwrap().value.is_err());
    assert_eq!(s.table().get("history").unwrap().facts["runs"], "6");
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn what_scripts_ask_of_the_app() {
    let app = AppCtx::new();
    let mut s = console(&app);
    run(&mut s, "(LDT-SAMPLE)");
    s.take_effects();
    run(&mut s, "(APP-SHOW \"diagrams\" \"view\" \"polar\")");
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "diagrams".into(),
            link: vec![("view".into(), "polar".into())]
        }]
    );
    run(&mut s, "(LDT-SAVE \"road.ies\")");
    let effects = s.take_effects();
    let Some(Effect::SaveFile { name, resource, .. }) = effects.first() else {
        panic!("{effects:?}")
    };
    assert_eq!(name, "road.ies");
    assert!(
        matches!(s.resource(resource), Some(Resource::Text { text, .. }) if text.starts_with("IES"))
    );
    // camera moves wait for a 3D view
    run(&mut s, "(CAMERA-SET 0 1.6 8 0 0 0)");
    assert_eq!(s.model().console().queued.len(), 1);
    // the examples and the functions
    s.dispatch(UiEvent::new(
        "examples",
        crate::ui::EventKind::Press {
            item: "info".into(),
        },
    ));
    assert_eq!(s.model().console().input, "(LDT-INFO)");
    s.dispatch(UiEvent::press("functions"));
    assert!(s
        .model()
        .console()
        .history
        .last()
        .unwrap()
        .output
        .contains("LDT-SCALE"));
}

#[test]
fn one_lisp_environment_per_app() {
    let app = AppCtx::new();
    let mut s = console(&app);
    run(&mut s, "(setq k 42)");
    s.dispatch(UiEvent::change("code", Value::Text("(* k 2)".into())));
    // a script showed another tool; the console is opened again
    let mut again = console(&app);
    assert_eq!(again.model().console().input, "(* k 2)");
    assert_eq!(again.model().console().history.len(), 1);
    again.dispatch(UiEvent::press("run"));
    assert_eq!(
        again.model().console().history.last().unwrap().value,
        Ok("84".into())
    );
    // another app has its own
    let other = AppCtx::new();
    let fresh = console(&other);
    assert!(fresh.model().console().history.is_empty());
    // what waits for a 3D view is said as the script wrote it
    run(&mut again, "(CAMERA-ANIMATE 6 3 6 0 0 0 2000)");
    let said = again.model().console().history.last().unwrap().said.clone();
    assert_eq!(
        said[0], "Waits for the 3D view: (CAMERA-ANIMATE 6 3 6  0 0 0  2000)",
        "{said:?}"
    );
}

/// gldf.icu's GLDF functions edit the app's GLDF document, through the
/// editor's reducer; `luminaire.ldt` is the luminaire in work.
#[cfg(feature = "gldf-lisp")]
#[test]
fn gldf_icu_functions_edit_the_gldf_editors_document() {
    use crate::screens::gldf::{doc_of, GldfEditor};
    let app = AppCtx::new();
    let mut s = console(&app);
    run(&mut s, "(LDT-SAMPLE)");
    run(
        &mut s,
        "(GLDF-NEW \"ACME\" \"Scripted road light\")\n(GLDF-ADD-PHOTOMETRY \"luminaire.ldt\")",
    );
    let entry = s.model().console().history.last().cloned().unwrap();
    assert!(entry.value.is_ok(), "{entry:?}");
    assert!(
        entry.said.iter().any(|l| l.contains("GLDF editor: 3")),
        "{entry:?}"
    );
    let env = Env::new("en").in_app(&app);
    let doc = doc_of(&env);
    let doc = doc.lock().unwrap();
    assert!(doc.open);
    assert_eq!(doc.state.product.header.manufacturer, "ACME");
    let photometries = doc
        .state
        .product
        .general_definitions
        .photometries
        .as_ref()
        .map_or(0, |p| p.photometry.len());
    assert_eq!(photometries, 1);
    drop(doc);
    // and the GLDF editor shows it
    let editor = Session::<GldfEditor>::open(env, &Vec::new());
    assert_eq!(
        editor.table().get("page/photometries").unwrap().facts["n"],
        "1"
    );
    // the script reads what the editor holds
    run(&mut s, "(GLDF-MANUFACTURER)");
    let v = s.model().console().history.last().unwrap().value.clone();
    assert_eq!(v, Ok("\"ACME\"".into()));
}

#[test]
fn every_language() {
    let app = AppCtx::new();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s = Session::<LispConsole>::open(Env::new(lang).in_app(&app), &Vec::new());
        run(&mut s, "(LDT-SAMPLE)");
        run(&mut s, "(LDT-INFO)");
        assert!(s.table().problems().is_empty(), "{lang}");
    }
}
