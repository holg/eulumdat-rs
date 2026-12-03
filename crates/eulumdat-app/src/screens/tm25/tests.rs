//! The TM-25 panel: opening asks the shell, the settings follow the
//! controls (as the viewer's JSON), the files are saved, the far field
//! becomes the luminaire.

use super::*;
use crate::app::AppCtx;
use crate::ui::{Session, UiEvent, Value};

fn panel(lang: &str, app: &AppCtx) -> Session<Tm25Panel> {
    Session::<Tm25Panel>::open(Env::new(lang).in_app(app), &Vec::new())
}

#[test]
fn settings_files_and_the_luminaire() {
    let app = AppCtx::new();
    let mut s = panel("en", &app);
    assert!(s.table().get("none").is_some());
    s.dispatch(UiEvent::press("open"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Intent {
            name: intent::OPEN.into(),
            arg: serde_json::Value::Null
        }]
    );
    // a file read: what it holds, how it is shown, its files
    let ldt = crate::screens::luminaire::SAMPLES[0].3.to_string();
    s.update(|m, _| {
        m.file = Some("led.TM25RAY".into());
        m.info = Some(Tm25Info {
            rays: 5_000_000,
            kept: 200_000,
            flux: 1.25,
            unit: "W".into(),
            spectrum: "380–780 nm".into(),
        });
        m.exports = Some(Tm25Exports {
            name: "led".into(),
            lamp_lumens: 310.0,
            ldt: ldt.clone(),
            ies: "IESNA:LM-63-2019".into(),
            atla_xml: String::new(),
            lighttools: true,
            ..Default::default()
        });
    });
    s.dispatch(UiEvent::change(
        "display/colour",
        Value::Text("spectrum".into()),
    ));
    s.dispatch(UiEvent::change(
        "display/count",
        Value::Text("200000".into()),
    ));
    s.dispatch(UiEvent::change("plane/on", Value::Bool(true)));
    s.dispatch(UiEvent::press("display/reset"));
    let v = &s.model().settings;
    assert_eq!(v.color_mode, ColourBy::Spectrum);
    assert_eq!(v.display_count, 200_000);
    assert!(v.show_plane);
    assert_eq!(v.reset_camera, 1);
    // the viewer's JSON keys
    let json = serde_json::to_value(v).unwrap();
    assert_eq!(json["color_mode"], "spectrum");
    assert_eq!(json["display_count"], 200_000);
    // the LDT saved; the LightTools subset is the shell's
    s.dispatch(UiEvent::press("files/save_ldt"));
    match s.take_effects().as_slice() {
        [Effect::SaveFile { name, resource, .. }] => {
            assert_eq!(name, "led.ldt");
            match s.resource(resource) {
                Some(Resource::Text { text, .. }) => assert_eq!(text, ldt),
                other => panic!("{other:?}"),
            }
        }
        other => panic!("{other:?}"),
    }
    s.dispatch(UiEvent::press("files/save_ray"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Intent {
            name: intent::SAVE.into(),
            arg: serde_json::json!({ "kind": "lighttools" })
        }]
    );
    assert!(s.table().get("files/save_spd").is_none());
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn every_language() {
    let app = AppCtx::new();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s = panel(lang, &app);
        s.update(|m, _| {
            m.file = Some("x.ray".into());
            m.info = Some(Tm25Info::default());
            m.exports = Some(Tm25Exports {
                spd: Some("spd".into()),
                sre: Some("sre".into()),
                quality_txt: "q".into(),
                lighttools_sampled: true,
                ..Default::default()
            });
        });
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
        assert!(s.table().get("files/save_ray_sampled").is_some(), "{lang}");
    }
}

#[test]
fn what_the_viewer_says() {
    let mut m = Tm25Panel::default();
    // reading, a third done
    assert!(m.take_viewer(ViewerState {
        file: Some("led.ray".into()),
        busy: true,
        progress: Some((1, 3)),
        ..Default::default()
    }));
    assert_eq!(m.file.as_deref(), Some("led.ray"));
    assert!((m.loading.flatten().unwrap() - 1.0 / 3.0).abs() < 1e-6);
    // the same again: nothing changed
    assert!(!m.take_viewer(ViewerState {
        file: Some("led.ray".into()),
        busy: true,
        progress: Some((1, 3)),
        ..Default::default()
    }));
    // read: the status as the viewer writes it, and its files
    let status = serde_json::json!({
        "rays": 1000, "kept": 500, "flux_kind": "Radiometric",
        "radiant_flux_w": 1.5, "luminous_flux_lm": 0.0,
        "spectrum": { "wavelengths": [400.0, 550.0, 700.0] }
    })
    .to_string();
    let exports = serde_json::json!({
        "name": "led", "lamp_lumens": 310.0, "ldt": "x", "ies": "y",
        "atla_xml": "z", "spd": null, "rays_kept": 500, "lighttools": true,
        "sre": null, "lighttools_sampled": false, "quality_txt": "ok"
    })
    .to_string();
    assert!(m.take_viewer(ViewerState {
        file: Some("led.ray".into()),
        status: Some(status),
        exports: Some(exports),
        ..Default::default()
    }));
    assert_eq!(m.loading, None);
    let info = m.info.clone().unwrap();
    assert_eq!((info.rays, info.kept), (1000, 500));
    assert_eq!(info.unit, "W");
    assert_eq!(info.spectrum, "400–700 nm");
    let e = m.exports.clone().unwrap();
    assert!(e.lighttools && !e.lighttools_sampled);
    assert_eq!(e.lamp_lumens, 310.0);
    // a file that could not be read
    assert!(m.take_viewer(ViewerState {
        error: Some("not a ray file".into()),
        ..Default::default()
    }));
    assert_eq!(m.error, "not a ray file");
}

/// The sample: a button asks the shell, the file is written where the
/// viewer can open it.
#[test]
fn a_sample_to_try() {
    let app = AppCtx::new();
    let mut s = panel("en", &app);
    s.dispatch(UiEvent::press("sample"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Intent {
            name: intent::SAMPLE.into(),
            arg: serde_json::Value::Null
        }]
    );
    let path = sample_file().expect("the sample written");
    assert_eq!(std::fs::read(&path).unwrap(), SAMPLE);
    assert!(SAMPLE.len() > 50_000);
}
