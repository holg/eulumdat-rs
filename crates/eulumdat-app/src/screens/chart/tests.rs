//! The chart digitizer: a picture traced, a PDF chart's curve sampled
//! (by its colour and by a tap), the spectrum attached, made the luminaire
//! alone and saved.

use super::*;
use crate::app::AppCtx;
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
