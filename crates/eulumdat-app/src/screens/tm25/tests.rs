//! The TM-25 panel: it reads ray files itself (picked, the sample, a
//! stream, a shell's own sliced reading); the settings follow the controls
//! (as the viewers' JSON), the files are saved, the far field becomes the
//! luminaire, the kept rays the goniometer's source, two channels a mix.

use super::*;
use crate::app::AppCtx;
use crate::ui::{Session, UiEvent, Value};

/// The panel beside a 3D view the shell draws (the Light scene's engine).
fn panel(lang: &str, app: &AppCtx) -> Session<Tm25Panel> {
    Session::with_model(
        Env::new(lang).in_app(app).with_caps(&[CAP_TM25]),
        Tm25Panel::beside_a_view(),
    )
}

/// The panel by itself (`tm25-panel` as a screen: no 3D view).
fn reading_itself(lang: &str, app: &AppCtx) -> Session<Tm25Panel> {
    Session::<Tm25Panel>::open(Env::new(lang).in_app(app), &Vec::new())
}

#[test]
fn settings_files_and_the_luminaire() {
    let app = AppCtx::new();
    let mut s = panel("en", &app);
    assert!(s.table().get("none").is_some());
    // beside a view: no direction to set, the camera's is taken
    assert!(s.table().get("reads_here").is_none());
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
    match s.take_effects().as_slice() {
        [Effect::SaveFile { name, .. }] => assert_eq!(name, "led.ray"),
        other => panic!("{other:?}"),
    }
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

/// A shell that reads the ray file itself (the web, in slices of the
/// browser's file): the panel is told it is being read, how far, and what
/// came of it; the picked file's token is the panel's to ask about.
#[test]
fn a_shells_own_reading() {
    use crate::ui::EventKind;
    let app = AppCtx::new();
    let mut s = panel("en", &app);
    s.dispatch(UiEvent::new(
        "open",
        EventKind::File {
            token: "t".into(),
            name: "big.TM25RAY".into(),
            size: 3 << 30,
        },
    ));
    assert_eq!(s.model().rays_to_read("t").as_deref(), Some("big.TM25RAY"));
    assert_eq!(s.model().rays_to_read("other"), None);
    s.update(|m, _| m.reading_outside("t", "big.TM25RAY".into()));
    assert_eq!(s.model().rays_to_read("t"), None);
    assert_eq!(s.model().loading, Some(None));
    s.update(|m, _| m.read_progress(0.4));
    assert_eq!(s.model().loading, Some(Some(0.4)));
    assert!(s.table().get("loading").is_some());
    let l = eulumdat_tm25::viewer::read_rays(
        SAMPLE,
        "big.TM25RAY",
        Some(SAMPLE.len() as u64),
        eulumdat_tm25::viewer::DEFAULT_KEEP,
        |_, _| true,
    )
    .unwrap();
    s.update(|m, _| m.take_read(Ok(l)));
    let m = s.model();
    assert_eq!(m.loading, None);
    assert_eq!(m.file.as_deref(), Some("big.TM25RAY"));
    assert_eq!(m.info.as_ref().map(|i| i.rays), Some(2000));
    assert_eq!(m.exports.as_ref().map(|e| e.name.as_str()), Some("big"));
    // a failed one says why, a stopped one nothing
    s.update(|m, _| {
        m.reading_outside("", "x.ray".into());
        m.take_read(Err(eulumdat_tm25::viewer::STOPPED.into()));
    });
    assert!(s.model().error.is_empty());
    s.update(|m, _| m.take_read(Err("not a ray file".into())));
    assert_eq!(s.model().error, "not a ray file");
}

/// Beside a 3D view: the sample read, the analysis (charts as pictures),
/// the luminance map from the view's camera, the PDF report; two channel
/// files read in the mixer become a mix the panel reads (4000 rays).
#[test]
fn analysis_report_camera_and_the_mixer() {
    use crate::ui::EventKind;
    let app = AppCtx::new();
    let mut s = panel("en", &app);
    s.dispatch(UiEvent::press("sample"));
    s.dispatch(UiEvent::change("plane/on", Value::Bool(true)));
    s.dispatch(UiEvent::change("camera/on", Value::Bool(true)));
    // the view's camera looks from straight below the source
    s.update(|m, _| {
        assert!(m.set_camera_dir([0.0, 0.0, 1.0]));
        // (a turn of less than half a degree is not taken)
        assert!(!m.set_camera_dir([0.001, 0.0, 1.0]));
    });
    let t = s.table();
    for id in [
        "analysis/verdict",
        "analysis/findings",
        "analysis/far_field",
        "analysis/cuts",
        "analysis/irradiance",
        "analysis/spectrum_chart",
        "display/count",
        "camera/luminance",
        "camera/camera_line",
        "files/report",
        "files/goniometer",
    ] {
        assert!(t.get(id).is_some(), "{id} missing");
    }
    // beside a view: the camera's direction, no sliders for one
    assert!(t.get("camera/view_c").is_none());
    assert!(t.problems().is_empty(), "{:?}", t.problems());
    assert!(s.model().camera_view.is_some_and(|c| c.selected > 0));
    assert!(s.model().plane.is_some());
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
    // the report: Typst of the status, the files and the map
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
        Resource::Text { text, .. } => assert!(text.contains("colours"), "{text}"),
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
    assert_eq!(s.model().mixer.channels.len(), 2);
    // (radiometric files: split by their watts, half and half here)
    let f = &s.model().mixer.fractions;
    assert!(
        (f[0] - 0.5).abs() < 1e-6 && (f[1] - 0.5).abs() < 1e-6,
        "{f:?}"
    );
    s.dispatch(UiEvent::press("mixer/open"));
    let m = s.model();
    assert_eq!(m.file.as_deref(), Some("led_blue_mix.TM25RAY"));
    assert_eq!(m.info.as_ref().map(|i| i.rays), Some(4000));
}

/// The panel by itself (no 3D view) reads ray files: the sample, what
/// it holds, the irradiance plane, the luminance map seen from a direction
/// set in the panel, the LightTools subset and the goniometer's rays, all
/// without asking the shell.
#[test]
fn the_panel_reads_ray_files_itself() {
    let app = AppCtx::new();
    let mut s = reading_itself("en", &app);
    assert!(!s.model().has_view);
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
