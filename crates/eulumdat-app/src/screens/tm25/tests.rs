//! The TM-25 panel: opening asks the shell, the settings follow the
//! controls (as the viewer's JSON), the files are saved, the far field
//! becomes the luminaire.

use super::*;
use crate::app::AppCtx;
use crate::ui::{Session, UiEvent, Value};

/// The panel beside a viewer the shell runs: it follows the viewer.
fn panel(lang: &str, app: &AppCtx) -> Session<Tm25Panel> {
    Session::<Tm25Panel>::open(
        Env::new(lang).in_app(app).with_caps(&[CAP_TM25]),
        &Vec::new(),
    )
}

/// The panel in a shell without the viewer: it reads ray files itself.
fn reading_itself(lang: &str, app: &AppCtx) -> Session<Tm25Panel> {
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

/// What the viewer says becomes the analysis, the luminance map and the
/// report; the kept rays go to the goniometer; two channel files read in
/// the mixer become a mix to open.
#[test]
fn analysis_report_goniometer_and_the_mixer() {
    use crate::ui::EventKind;
    let app = AppCtx::new();
    let mut s = panel("en", &app);
    let status = r#"{"name":"led","rays":2000,"kept":2000,"text":["Two colours","Candelabra","","","","","test"],
        "flux_kind":"Radiometric","radiant_flux_w":0.2,"luminous_flux_lm":0,"date":"2026-12-04",
        "far_field":{"unit":"WattsPerSteradian","peak":0.08,"gamma":[0,45,90],"relative":[1,0.6,0],
          "half_intensity_deg":55,"cut_x":[[-90,0],[0,0.08],[90,0]],"cut_y":[[-90,0],[0,0.075],[90,0]]},
        "spectrum":{"wavelengths":[450,500,550,600],"values":[1,0.2,0.6,0.3],"peak":[450,1],"uv":false},
        "quality":{"verdict":"usable","errors":0,"warnings":1,"noise":0.05,
          "findings":[{"severity":"warning","code":"Q3","message":"few rays"}]},
        "irradiance":{"unit":"W/m²","peak":12.5,"radial":[[0,12.5],[1,6],[2,0.5]],"z_mm":5,"half_mm":2,"captured":0.9},
        "uv":null,"horticulture":{"ppf_umol_s":0.7,"ppfd_per_watt":3.5,"ppfd_peak_umol_m2_s":43.75}}"#;
    s.update(|m, _| {
        m.new_file("two_colours.TM25RAY".into());
        m.take_viewer(ViewerState {
            status: Some(status.into()),
            exports: Some(r#"{"name":"two_colours","ldt":"","ies":"","atla_xml":""}"#.into()),
            luminance: Some(
                r#"{"unit":"W/(sr·m²)","pixel_mm":0.05,"width":2,"height":2,"peak":4,
                "mean_lit":2,"rays_per_lit_pixel":100,"values":[0,1,4,2]}"#
                    .into(),
            ),
            camera_view: Some(r#"{"selected":40,"total":2000,"cone_deg":8}"#.into()),
            ..Default::default()
        });
        m.settings.show_camera_view = true;
    });
    let t = s.table();
    for id in [
        "analysis/verdict",
        "analysis/findings",
        "analysis/far_field",
        "analysis/cuts",
        "analysis/irradiance",
        "analysis/ppfd",
        "analysis/spectrum_chart",
        "camera/luminance",
        "camera/camera_line",
        "files/report",
        "files/goniometer",
    ] {
        assert!(t.get(id).is_some(), "{id} missing");
    }
    assert!(t.problems().is_empty(), "{:?}", t.problems());
    // the charts are pictures; the map a PNG
    match s.resource("analysis/cuts").unwrap() {
        Resource::Text { mime, text } => {
            assert_eq!(mime, "image/svg+xml");
            assert!(text.contains("<polyline"));
        }
        other => panic!("{other:?}"),
    }
    match s.resource("camera/luminance_png").unwrap() {
        Resource::Bytes { mime, bytes } => {
            assert_eq!(mime, "image/png");
            assert!(bytes.starts_with(b"\x89PNG"));
        }
        other => panic!("{other:?}"),
    }
    // the report: Typst from the status, the map with the camera view on
    s.dispatch(UiEvent::press("files/report"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Report {
            name: "two_colours_report.pdf".into(),
            typst: "report_typst".into()
        }]
    );
    assert!(s.model().report_busy);
    match s.resource("report_typst").unwrap() {
        Resource::Text { text, .. } => assert!(text.contains("Two colours"), "{text}"),
        other => panic!("{other:?}"),
    }
    s.dispatch(UiEvent::new(
        "root",
        EventKind::Data {
            name: "report".into(),
            data: serde_json::json!({"ok": true}),
        },
    ));
    assert!(!s.model().report_busy);
    // the goniometer: the shell takes the rays from the viewer
    s.dispatch(UiEvent::press("files/goniometer"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Intent {
            name: intent::GONIOMETER.into(),
            arg: serde_json::Value::Null
        }]
    );
    // the mixer: two channel files (the sample twice, as blue and yellow)
    let pick = |s: &mut Session<Tm25Panel>, name: &str, token: &str| {
        s.dispatch(UiEvent::new(
            "mixer/add",
            EventKind::File {
                token: token.into(),
                name: name.into(),
                size: SAMPLE.len() as u64,
            },
        ));
    };
    pick(&mut s, "led_blue.TM25RAY", "b");
    pick(&mut s, "led_yellow.TM25RAY", "y");
    assert_eq!(
        s.take_effects(),
        vec![
            Effect::ReadFile { token: "b".into() },
            Effect::ReadFile { token: "y".into() }
        ]
    );
    s.give("file:b", SAMPLE.to_vec());
    s.give("file:y", SAMPLE.to_vec());
    s.poll();
    assert_eq!(s.model().mixer.channels.len(), 2);
    assert_eq!(s.model().mixer.channels[0].0.label, "blue");
    let t = s.table();
    assert!(t.get("mixer/c0/share").is_some() && t.get("mixer/actions").is_some());
    // half and half (the files' own split: the same file twice)
    assert!((s.model().mixer.fractions[0] - 0.5).abs() < 1e-9);
    s.dispatch(UiEvent::change("mixer/c0/share", Value::Num(25.0)));
    assert!((s.model().mixer.fractions[0] - 0.25).abs() < 1e-9);
    s.dispatch(UiEvent::press("mixer/open"));
    let effects = s.take_effects();
    let Some(Effect::Intent { name, arg }) = effects.first() else {
        panic!("{effects:?}");
    };
    assert_eq!(name, intent::OPEN_MIX);
    assert_eq!(arg["name"], "led_blue_mix.TM25RAY");
    let resource = arg["resource"].as_str().unwrap().to_string();
    match s.resource(&resource).unwrap() {
        Resource::Bytes { bytes, .. } => {
            let mixed = mixer::load_channel("mix", bytes).unwrap();
            assert_eq!(mixed.rays.len(), 4000);
        }
        other => panic!("{other:?}"),
    }
    // the rays handed to the goniometer are taken when it is shown
    crate::screens::goniometer::hand_over(&app, "two_colours.TM25RAY", SAMPLE.to_vec());
    let gonio = Session::<crate::screens::goniometer::Goniometer>::open(
        Env::new("en").in_app(&app),
        &Vec::new(),
    );
    assert!(gonio.model().rays.is_some());
}

/// Where no viewer runs the panel reads ray files itself: the sample, what
/// it holds, the irradiance plane, the luminance map seen from a direction
/// set in the panel, the LightTools subset and the goniometer's rays, all
/// without asking the shell.
#[test]
fn the_panel_reads_ray_files_itself() {
    let app = AppCtx::new();
    let mut s = reading_itself("en", &app);
    assert!(s.model().reads_itself);
    assert!(s.table().get("reads_here").is_some());
    // no settings of a 3D view without one
    assert!(s.table().get("display").is_none());
    s.dispatch(UiEvent::press("sample"));
    assert!(s.take_effects().is_empty());
    let m = s.model();
    assert_eq!(m.file.as_deref(), Some(SAMPLE_NAME));
    assert_eq!(m.loading, None);
    assert!(m.error.is_empty(), "{}", m.error);
    let info = m.info.clone().expect("what the file holds");
    assert_eq!((info.rays, info.kept), (2000, 2000));
    assert!(m.analysis.is_some());
    let e = m.exports.clone().expect("its files");
    assert_eq!(e.name, "two_colours");
    assert!(!e.ldt.is_empty());
    // the plane: the status made anew with it
    s.dispatch(UiEvent::change("plane/on", Value::Bool(true)));
    let status = s.model().status.clone().unwrap();
    let v: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert!(v["irradiance"]["peak"].as_f64().unwrap() > 0.0);
    // the map seen along the axis, then from the side
    s.dispatch(UiEvent::change("camera/on", Value::Bool(true)));
    let along = s.model().camera_view.expect("rays towards the axis");
    assert!(s.model().luminance.is_some());
    assert!(along.selected > 0);
    assert!(s.table().get("camera/view_gamma").is_some());
    s.dispatch(UiEvent::change("camera/view_gamma", Value::Num(90.0)));
    let side = s.model().camera_view.unwrap();
    assert!(side.selected < along.selected, "{side:?} {along:?}");
    // the LightTools subset: saved by the panel itself
    if e.lighttools {
        s.dispatch(UiEvent::press("files/save_ray"));
        match s.take_effects().as_slice() {
            [Effect::SaveFile { name, resource, .. }] => {
                assert_eq!(name, "two_colours.ray");
                match s.resource(resource) {
                    Some(Resource::Bytes { bytes, .. }) => assert!(bytes.len() > 2000 * 20),
                    other => panic!("{other:?}"),
                }
            }
            other => panic!("{other:?}"),
        }
    }
    // the kept rays to the goniometer
    s.dispatch(UiEvent::press("files/goniometer"));
    assert_eq!(
        s.take_effects(),
        vec![Effect::Navigate {
            route: "goniometer".into(),
            link: Vec::new()
        }]
    );
    let gonio = Session::<crate::screens::goniometer::Goniometer>::open(
        Env::new("en").in_app(&app),
        &Vec::new(),
    );
    assert!(gonio.model().rays.is_some());
    // the report's source (Typst escapes the underscore of the name)
    let report = s.model().report_source();
    assert!(
        report.contains("two\\_colours"),
        "{}",
        &report[..report.len().min(400)]
    );
}

/// A picked ray file: the panel asks the shell for it and reads what comes,
/// a native shell's stream (in pieces) or the bytes; the same rays either
/// way. A file that cannot be read says so; one being read can be stopped.
#[test]
fn a_picked_file_as_a_stream_or_whole() {
    use crate::ui::EventKind;
    let app = AppCtx::new();
    let pick = |s: &mut Session<Tm25Panel>, token: &str| {
        s.dispatch(UiEvent::new(
            "open",
            EventKind::File {
                token: token.into(),
                name: "led.TM25RAY".into(),
                size: SAMPLE.len() as u64,
            },
        ));
        assert_eq!(
            s.take_effects(),
            vec![Effect::ReadFile {
                token: token.into()
            }]
        );
    };
    // a stream that hands out a few bytes at a time
    struct Trickle(std::io::Cursor<&'static [u8]>);
    impl std::io::Read for Trickle {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(4093);
            self.0.read(&mut buf[..n])
        }
    }
    let mut streamed = reading_itself("en", &app);
    pick(&mut streamed, "a");
    streamed.give_stream(
        "file:a",
        SAMPLE.len() as u64,
        Box::new(Trickle(std::io::Cursor::new(SAMPLE))),
    );
    let mut whole = reading_itself("en", &app);
    pick(&mut whole, "b");
    whole.give("file:b", SAMPLE.to_vec());
    let rays = |s: &Session<Tm25Panel>| s.model().rays.clone().expect("rays read").0;
    assert_eq!(streamed.model().file.as_deref(), Some("led.TM25RAY"));
    assert_eq!(rays(&streamed).rays, rays(&whole).rays);
    assert_eq!(streamed.model().info, whole.model().info);
    // the shell could not read it
    let mut failed = reading_itself("en", &app);
    pick(&mut failed, "c");
    failed.give("file:c", Vec::new());
    assert!(failed.model().rays.is_none());
    assert_eq!(failed.model().error, "led.TM25RAY");
    assert!(failed.table().get("error").is_some());
    // not a ray file
    let mut wrong = reading_itself("en", &app);
    pick(&mut wrong, "d");
    wrong.give("file:d", b"not a ray file at all".to_vec());
    assert!(wrong.model().rays.is_none());
    assert!(!wrong.model().error.is_empty());
    // a reading told to stop (the progress' cancel button) shows nothing
    let mut stopped = reading_itself("en", &app);
    stopped.update(|m, cx| {
        let reader: FileStream = Box::new(std::io::Cursor::new(SAMPLE));
        m.read("x.TM25RAY".into(), SAMPLE.len() as u64, reader, cx);
        cx.cancel(READ);
    });
    assert!(stopped.model().rays.is_none());
    assert!(stopped.model().error.is_empty());
}

/// Every language, with the panel reading itself and a file read.
#[test]
fn reading_itself_in_every_language() {
    let app = AppCtx::new();
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s = reading_itself(lang, &app);
        s.dispatch(UiEvent::press("sample"));
        s.dispatch(UiEvent::change("camera/on", Value::Bool(true)));
        s.dispatch(UiEvent::change("plane/on", Value::Bool(true)));
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
        assert!(s.table().get("camera/view_c").is_some(), "{lang}");
        assert!(s.table().get("files/save_ldt").is_some(), "{lang}");
    }
}
