//! The chart digitizer: a picture traced, a PDF chart's curve sampled
//! (by its colour and by a tap), the spectrum attached, made the luminaire
//! alone and saved.

use super::*;
use crate::app::AppCtx;
use crate::app::CandelabraExt;
use crate::screens::luminaire::SAMPLES;
use crate::ui::{EventKind, Session, UiEvent, Value};

const GROW_LAMP: &[u8] =
    include_bytes!("../../../../eulumdat-digitize/tests/fixtures/grow_lamp_chart_half.png");

/// A one-page PDF (600 × 400 pt) with the content stream, Helvetica as /F1.
fn pdf(content: &str) -> Vec<u8> {
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 400] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        {
            let mut c = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            c.extend_from_slice(content.as_bytes());
            c.extend_from_slice(b"\nendstream");
            c
        },
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// A chart: axis numbers 400…700 nm (x 100…400) and a red gaussian at
/// 520 nm (σ 25 nm), as the digitizer's own PDF tests draw it.
fn chart_pdf() -> Vec<u8> {
    let mut s = String::from("BT /F1 8 Tf\n");
    for i in 0..7 {
        let nm = 400 + 50 * i;
        s.push_str(&format!(
            "1 0 0 1 {} 60 Tm ({nm}) Tj\n",
            100.0 + 50.0 * f64::from(i) - 6.6
        ));
    }
    s.push_str("ET\n0 0 0 RG 1 w 100 80 m 400 80 l S 100 80 m 100 330 l S\n");
    s.push_str("1 0 0 RG 1.2 w\n");
    for i in 0..=300 {
        let nm = 400.0 + f64::from(i);
        let v = (-(nm - 520.0f64).powi(2) / (2.0 * 25.0f64.powi(2))).exp();
        s.push_str(&format!(
            "{:.2} {:.2} {}\n",
            100.0 + (nm - 400.0),
            80.0 + 250.0 * v,
            if i == 0 { "m" } else { "l" }
        ));
    }
    s.push_str("S\n");
    pdf(&s)
}

fn give_file(s: &mut Session<ChartDigitizer>, name: &str, bytes: &[u8]) {
    let token = format!("t-{name}");
    s.dispatch(UiEvent::new(
        "open",
        EventKind::File {
            token: token.clone(),
            name: name.into(),
            size: bytes.len() as u64,
        },
    ));
    assert!(s.take_effects().contains(&Effect::ReadFile {
        token: token.clone()
    }));
    s.give(&format!("file:{token}"), bytes.to_vec());
}

fn pointer(s: &mut Session<ChartDigitizer>, phase: PointerPhase, x: f64, y: f64) {
    s.dispatch(UiEvent::new(
        "chart",
        EventKind::Pointer {
            phase,
            x,
            y,
            px_per_unit: 1.0,
            button: 0,
            mods: 0,
        },
    ));
}

fn peak(t: &Traced) -> f64 {
    t.wavelengths[t
        .values
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0]
}

fn app_with_luminaire() -> AppCtx {
    let app = AppCtx::new();
    let text = SAMPLES
        .iter()
        .find(|s| s.0 == "fluorescent-luminaire")
        .unwrap()
        .3;
    app.open_file("fluorescent.ldt", text.as_bytes()).unwrap();
    app
}

#[test]
fn a_pdf_chart_sampled_by_its_colour_and_attached() {
    let app = app_with_luminaire();
    let mut s = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(&mut s, "datasheet.pdf", &chart_pdf());
    // the page is read, drawn, the box asked for
    assert!(s.model().page.is_some(), "{}", s.model().error);
    assert!(s.table().get("box_hint").is_some());
    assert_eq!(s.model().source_text, "datasheet.pdf, page 1");
    // a box round the chart, numbers included (page points, y down)
    pointer(&mut s, PointerPhase::Down, 40.0, 30.0);
    pointer(&mut s, PointerPhase::Move, 300.0, 200.0);
    pointer(&mut s, PointerPhase::Up, 440.0, 380.0);
    let axes = s.table().get("axes").expect("axes from the numbers");
    assert_eq!(
        (axes.facts["from"].as_str(), axes.facts["to"].as_str()),
        ("400", "700")
    );
    // one curve, red; chosen: sampled at 1 nm, its peak where it was drawn
    let colours = s.table().get("colours").unwrap();
    assert_eq!(colours.facts["curves"], "1");
    s.dispatch(UiEvent::change("colours", Value::Text("c0".into())));
    let traced = s.model().result.clone().unwrap().unwrap();
    assert!((peak(&traced) - 520.0).abs() <= 1.0, "{}", peak(&traced));
    assert!(s.table().get("result/preview").is_some());
    // attached to the app's luminaire
    s.dispatch(UiEvent::press("result/attach"));
    let attached = app
        .luminaire()
        .unwrap()
        .doc
        .emitters
        .iter()
        .any(|e| e.spectral_distribution.is_some());
    assert!(attached);
    // saved as TM-27
    s.dispatch(UiEvent::press("result/save_spdx"));
    let effects = s.take_effects();
    let Some(Effect::SaveFile { resource, name, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::SaveFile { .. }))
    else {
        panic!("{effects:?}")
    };
    assert_eq!(name, "datasheet.spdx");
    let Some(Resource::Text { text, .. }) = s.resource(resource) else {
        panic!("no .spdx")
    };
    assert!(text.contains("IESTM2714") && text.contains("Digitized from"));
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn a_tap_on_the_curve_chooses_it() {
    let app = AppCtx::new();
    let mut s = Session::<ChartDigitizer>::open(Env::new("de").in_app(&app), &Vec::new());
    give_file(&mut s, "datasheet.pdf", &chart_pdf());
    pointer(&mut s, PointerPhase::Down, 40.0, 30.0);
    pointer(&mut s, PointerPhase::Up, 440.0, 380.0);
    // the curve's peak lies at x 220 (520 nm), y 400 − 330 = 70
    pointer(&mut s, PointerPhase::Tap, 220.0, 70.0);
    assert_eq!(s.model().choice, Some(0));
    let traced = s.model().result.clone().unwrap().unwrap();
    assert!((peak(&traced) - 520.0).abs() <= 1.0);
    // the spectrum alone is the luminaire now
    s.dispatch(UiEvent::press("result/alone"));
    let l = app.luminaire().expect("a luminaire of the spectrum");
    assert!(l.name.ends_with(".spdx"));
}

#[test]
fn a_picture_traced_from_its_ticks() {
    let app = AppCtx::new();
    let mut s = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(&mut s, "grow_lamp.png", GROW_LAMP);
    assert!(matches!(s.model().source, Some(Source::Picture { .. })));
    assert!(s.table().get("first_nm").is_some());
    s.dispatch(UiEvent::change("first_nm", Value::Num(200.0)));
    s.dispatch(UiEvent::change("last_nm", Value::Num(800.0)));
    s.dispatch(UiEvent::press("trace"));
    let traced = s.model().result.clone().unwrap().expect("traced");
    // the red peak of the grow lamp (648 nm) is the highest
    assert!((peak(&traced) - 648.0).abs() <= 2.0, "{}", peak(&traced));
    assert!(s.table().get("result/peaks").is_some());
    // a box that is no chart: said so, nothing traced
    pointer(&mut s, PointerPhase::Down, 2.0, 2.0);
    pointer(&mut s, PointerPhase::Up, 30.0, 30.0);
    s.dispatch(UiEvent::press("trace"));
    assert!(s.model().result.clone().unwrap().is_err());
    assert!(s.table().get("result_error").is_some());
}

#[test]
fn every_language_reads_a_pdf() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s = Session::<ChartDigitizer>::open(Env::new(lang), &Vec::new());
        give_file(&mut s, "datasheet.pdf", &chart_pdf());
        pointer(&mut s, PointerPhase::Down, 40.0, 30.0);
        pointer(&mut s, PointerPhase::Up, 440.0, 380.0);
        s.dispatch(UiEvent::change("colours", Value::Text("c0".into())));
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
        assert!(s.model().result.clone().unwrap().is_ok(), "{lang}");
    }
}

/// Width of a label in Helvetica (the characters used), so it is centred
/// as a layout program centres it.
fn helvetica(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|c| match c {
            '-' => 333.0,
            '\u{b0}' => 400.0,
            _ => 556.0,
        })
        .sum::<f64>()
        / 1000.0
        * size
}

/// An LED datasheet's "typical spatial distribution": relative intensity
/// over −90…90° (x 100…400 pt), 0…100 (y 80…330 pt, PDF y up), one blue
/// curve of a Lambertian emitter (as a table scaled to 1000 lm: 318.3
/// cd/klm on the axis).
fn led_chart_pdf() -> Vec<u8> {
    let x_of = |deg: f64| 250.0 + deg * 300.0 / 180.0;
    let y_of = |pct: f64| 80.0 + pct * 2.5;
    let mut c = String::from("BT /F1 8 Tf\n");
    for k in 0..=6 {
        let deg = -90 + 30 * k;
        let label = format!("{deg}\u{b0}");
        let shown = label.replace('\u{b0}', "\\260");
        let w = helvetica(&label, 8.0);
        c.push_str(&format!(
            "1 0 0 1 {:.2} 60 Tm ({shown}) Tj\n",
            x_of(deg as f64) - w / 2.0
        ));
    }
    for k in 0..=5 {
        let label = (20 * k).to_string();
        let w = helvetica(&label, 8.0);
        c.push_str(&format!(
            "1 0 0 1 {:.2} {:.2} Tm ({label}) Tj\n",
            90.0 - w,
            y_of(20.0 * k as f64) - 2.8
        ));
    }
    c.push_str("ET\n0 0 0 RG 1 w 100 80 m 400 80 l S 100 80 m 100 330 l S\n");
    c.push_str("0 0 1 RG 1.5 w\n");
    for (i, deg) in (-90..=90).enumerate() {
        let v = 100.0 * (deg as f64).to_radians().cos();
        c.push_str(&format!(
            "{:.2} {:.2} {}\n",
            x_of(deg as f64),
            y_of(v),
            if i == 0 { "m" } else { "l" }
        ));
    }
    c.push_str("S\n");
    pdf(&c)
}

/// A light distribution from a datasheet PDF: the box finds the angle
/// numbers, the curve is chosen for C0–C180, the LDT is built (one curve:
/// rotationally symmetric; relative, so per 1000 lm), saved, and becomes
/// the app's luminaire.
#[test]
fn a_light_distribution_from_an_led_chart() {
    let app = AppCtx::new();
    let mut s = Session::<ChartDigitizer>::open(
        Env::new("en").in_app(&app),
        &vec![("kind".into(), "light".into())],
    );
    assert_eq!(s.model().kind, ChartKind::Light);
    give_file(&mut s, "led.pdf", &led_chart_pdf());
    assert!(s.table().get("box_hint").is_some());
    // a box round the chart (page points, y down: the page is 400 high)
    pointer(&mut s, PointerPhase::Down, 40.0, 40.0);
    pointer(&mut s, PointerPhase::Up, 440.0, 370.0);
    let frame = s.table().get("frame").expect("the frame");
    assert_eq!(frame.facts["frame"], "cartesian");
    let first = s.table().get("plane_c0").expect("the curves");
    assert_eq!(first.facts["curves"], "1");
    s.dispatch(UiEvent::change("plane_c0", Value::Text("c0".into())));
    assert_eq!(s.model().light.active, 1, "a tap picks the second pair now");
    let summary = s.table().get("light/summary").expect("the LDT");
    assert_eq!(summary.facts["symmetry"], "1");
    assert_eq!(summary.facts["unit"], "relative");
    let peak: f64 = summary.facts["peak"].parse().unwrap();
    assert!((peak - 318.3).abs() < 0.01 * 318.3, "{peak}");
    // a lamp flux and power typed: the LDT says them
    s.dispatch(UiEvent::change("light/lamp_lm", Value::Num(130.0)));
    s.dispatch(UiEvent::change("light/watts", Value::Num(2.4)));
    s.dispatch(UiEvent::change(
        "light/name",
        Value::Text("Test LED".into()),
    ));
    s.dispatch(UiEvent::press("light/save_ldt"));
    let effects = s.take_effects();
    let Some(Effect::SaveFile { resource, name, .. }) = effects
        .iter()
        .find(|e| matches!(e, Effect::SaveFile { .. }))
    else {
        panic!("{effects:?}")
    };
    assert_eq!(name, "Test_LED.ldt");
    let Some(Resource::Text { text, .. }) = s.resource(resource) else {
        panic!("no .ldt")
    };
    let ldt = eulumdat::Eulumdat::parse(&text).unwrap();
    assert_eq!(ldt.lamp_sets[0].total_luminous_flux, 130.0);
    assert_eq!(ldt.lamp_sets[0].wattage_with_ballast, 2.4);
    assert!(ldt.date_user.contains("digitized from led.pdf, page 1"));
    // the app's luminaire, its diagrams shown
    s.dispatch(UiEvent::press("light/use"));
    assert!(s
        .take_effects()
        .iter()
        .any(|e| matches!(e, Effect::Navigate { route, .. } if route == "diagrams")));
    assert_eq!(app.luminaire().unwrap().ldt.luminaire_name, "Test LED");
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

/// A datasheet's values read from its text fill the light distribution.
#[test]
fn datasheet_values_fill_the_light_distribution() {
    let app = AppCtx::new();
    let mut s = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &Vec::new());
    let mut c = String::from("BT /F1 10 Tf\n");
    for (i, line) in [
        "Luminous flux 1200 lm",
        "Power 12 W",
        "Colour temperature 3000 K",
        "CRI 90",
        "Diameter 120 mm",
        "Height 80 mm",
    ]
    .iter()
    .enumerate()
    {
        c.push_str(&format!(
            "1 0 0 1 60 {} Tm ({line}) Tj\n",
            340 - 20 * i as i32
        ));
    }
    c.push_str("ET\n");
    give_file(&mut s, "sheet.pdf", &pdf(&c));
    s.dispatch(UiEvent::change("kind", Value::Text("data".into())));
    let count = s.table().get("data_count").expect("values read");
    assert!(count.facts["values"].parse::<usize>().unwrap() >= 6);
    let flux = s.table().get("values/flux").expect("the flux");
    assert_eq!(flux.facts["value"], "1200");
    // a value shows where it stands
    s.dispatch(UiEvent::change("values/flux", Value::Text("v0".into())));
    assert!(s.model().data.mark.is_some());
    s.dispatch(UiEvent::press("use_ldc"));
    let m = s.model();
    assert_eq!(m.kind, ChartKind::Light);
    assert_eq!((m.light.lamp_lm, m.light.watts), (1200.0, 12.0));
    assert_eq!(m.light.extras.cct, Some(3000.0));
    assert_eq!(m.light.extras.cri, Some(90.0));
    assert_eq!(m.light.extras.dims_mm, Some([120.0, 0.0, 80.0]));
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn from_a_projects_document_into_its_luminaire_and_again() {
    use crate::project::ItemKind;
    use crate::projects::{item_of, Projects};
    // a project with a luminaire and a datasheet
    let app = AppCtx::new();
    let text = SAMPLES
        .iter()
        .find(|s| s.0 == "fluorescent-luminaire")
        .unwrap()
        .3;
    let lum = item_of("fluorescent.ldt", text.as_bytes(), ItemKind::Luminaire);
    let doc = item_of("datasheet.pdf", &chart_pdf(), ItemKind::Document);
    let (lum_id, doc_id) = (lum.id.clone(), doc.id.clone());
    let project = app.update(|s| {
        s.projects = Projects::default();
        let id = s.projects.create("Office");
        s.projects.add_to(&id, lum);
        s.projects.add_to(&id, doc);
        // another project is in use: the result goes to the target
        s.projects.create("Hall");
        id
    });
    let link: LinkPairs = vec![
        ("project".into(), project.clone()),
        ("luminaire".into(), lum_id.clone()),
        ("doc".into(), doc_id.clone()),
    ];
    let mut s = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &link);
    // the document opens from the project itself
    assert!(s.model().page.is_some(), "{}", s.model().error);
    assert!(s.table().get("back").is_some());
    pointer(&mut s, PointerPhase::Down, 40.0, 30.0);
    pointer(&mut s, PointerPhase::Up, 440.0, 380.0);
    s.dispatch(UiEvent::change("colours", Value::Text("c0".into())));
    assert!(s.model().result.clone().unwrap().is_ok());
    // attached to the project's luminaire, with the record to do it again
    s.dispatch(UiEvent::press("result/attach"));
    let attached = app.read(|st| {
        st.projects
            .get(&project)
            .and_then(|p| p.items.iter().find(|i| i.id == lum_id))
            .and_then(|i| i.spectrum.clone())
    });
    let attached = attached.expect("attached to the project's luminaire");
    let (recorded_doc, preset) =
        crate::chart::provenance(&attached.text).expect("the record is in the spectrum");
    assert_eq!(recorded_doc.as_deref(), Some(doc_id.as_str()));
    assert!(preset.rect.is_some() && preset.colour.is_some());
    // kept as a spectrum of its own too
    s.dispatch(UiEvent::press("result/keep"));
    let spectra = app.read(|st| {
        st.projects
            .get(&project)
            .map_or(0, |p| p.items.iter().filter(|i| i.is_spectrum()).count())
    });
    assert_eq!(spectra, 1);
    // done again: the box and the curve come back by themselves
    let again: LinkPairs = vec![
        ("project".into(), project.clone()),
        ("luminaire".into(), lum_id.clone()),
        ("again".into(), lum_id.clone()),
    ];
    let s2 = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &again);
    assert_eq!(s2.model().area, preset.rect);
    let redone = s2
        .model()
        .result
        .clone()
        .expect("sampled")
        .expect("a curve");
    let first = s.model().result.clone().unwrap().unwrap();
    assert!((peak(&redone) - peak(&first)).abs() < 1e-9);
    assert!(
        s2.table().problems().is_empty(),
        "{:?}",
        s2.table().problems()
    );
}

#[test]
fn an_opened_chart_is_kept_in_the_project_and_recorded() {
    use crate::projects::Projects;
    let app = app_with_luminaire();
    let project = app.update(|s| {
        s.projects = Projects::default();
        s.keeps_projects = true;
        s.projects.create("Office")
    });
    let mut s = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(&mut s, "datasheet.pdf", &chart_pdf());
    let doc = s.model().recorded.clone().expect("kept as a document");
    assert!(app.read(|st| st
        .projects
        .get(&project)
        .is_some_and(|p| p.items.iter().any(|i| i.id == doc))));
    pointer(&mut s, PointerPhase::Down, 40.0, 30.0);
    pointer(&mut s, PointerPhase::Up, 440.0, 380.0);
    s.dispatch(UiEvent::change("colours", Value::Text("c0".into())));
    // the spectrum saved carries the record
    let spd = s
        .table()
        .nodes
        .iter()
        .find(|n| n.id == "result/save_spd")
        .is_some();
    assert!(spd);
    let text = match s.resource("result/spd") {
        Some(Resource::Text { text, .. }) => text,
        _ => panic!("no .spd"),
    };
    let (recorded, _) = crate::chart::provenance(&text).expect("recorded");
    assert_eq!(recorded.as_deref(), Some(doc.as_str()));
    // in the Demo nothing is kept
    let demo = AppCtx::new();
    demo.update(|s| s.keeps_projects = true);
    let mut d = Session::<ChartDigitizer>::open(Env::new("en").in_app(&demo), &Vec::new());
    give_file(&mut d, "datasheet.pdf", &chart_pdf());
    assert!(d.model().recorded.is_none());
}

#[test]
fn a_picture_done_again_traces_by_itself() {
    use crate::projects::Projects;
    let app = app_with_luminaire();
    let project = app.update(|s| {
        s.projects = Projects::default();
        s.keeps_projects = true;
        s.projects.create("Office")
    });
    let chart =
        include_bytes!("../../../../eulumdat-digitize/tests/fixtures/grow_lamp_chart_half.png");
    let mut s = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &Vec::new());
    give_file(&mut s, "grow.png", chart);
    pointer(&mut s, PointerPhase::Down, 30.0, 30.0);
    pointer(&mut s, PointerPhase::Up, 1340.0, 715.0);
    // (a grey fill: no colour is picked, the trace finds it)
    pointer(&mut s, PointerPhase::Tap, 980.0, 400.0);
    s.dispatch(UiEvent::change("first_nm", Value::Num(200.0)));
    s.dispatch(UiEvent::change("last_nm", Value::Num(800.0)));
    s.dispatch(UiEvent::press("trace"));
    assert!(
        s.model().result.clone().is_some_and(|r| r.is_ok()),
        "traced"
    );
    // the spectrum as kept: its record has the box and the ticks
    let text = match s.resource("result/spd") {
        Some(Resource::Text { text, .. }) => text,
        _ => panic!("no .spd"),
    };
    let (_, preset) = crate::chart::provenance(&text).expect("recorded");
    assert!(
        preset.rect.is_some() && preset.ticks == Some((200.0, 800.0)),
        "{preset:?}"
    );
    // kept as a spectrum item, done again
    let item = crate::projects::item_of(
        "grow.spd",
        text.as_bytes(),
        crate::project::ItemKind::Luminaire,
    );
    let id = item.id.clone();
    app.update(|st| st.projects.add_to(&project, item));
    let again: LinkPairs = vec![("project".into(), project.clone()), ("again".into(), id)];
    let s2 = Session::<ChartDigitizer>::open(Env::new("en").in_app(&app), &again);
    assert_eq!(s2.model().area, preset.rect, "the box back");
    assert!(
        s2.model().result.clone().is_some_and(|r| r.is_ok()),
        "traced by itself"
    );
    let (a, b) = (
        s.model().result.clone().unwrap().unwrap(),
        s2.model().result.clone().unwrap().unwrap(),
    );
    assert!((peak(&a) - peak(&b)).abs() < 1e-9, "the same spectrum");
}
