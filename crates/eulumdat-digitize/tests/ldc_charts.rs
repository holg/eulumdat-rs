//! Light distribution curves from PDF polar diagrams, checked against the
//! LDT they were drawn from: the photometric reports of the bundled road and
//! fluorescent luminaires (`eulumdat report x.ldt x.pdf`, made by
//! `tmp/ldcpdf/` or `LDC_REPORT_DIR`; skipped when missing).
#![cfg(feature = "pdf")]

use eulumdat::Eulumdat;
use eulumdat_digitize::chart::{CurveSource, Rect};
use eulumdat_digitize::ldc::{self, LdcFrame};
use eulumdat_digitize::pdf::PdfFile;

mod common;

fn report(name: &str) -> Option<Vec<u8>> {
    let dir = std::env::var("LDC_REPORT_DIR")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp/ldcpdf").into());
    std::fs::read(format!("{dir}/{name}.pdf")).ok()
}

fn ldt(name: &str) -> Eulumdat {
    Eulumdat::from_file(format!(
        "{}/../eulumdat-wasm/templates/{name}.ldt",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

/// The polar diagram page of a report: both curves, each side compared with
/// the LDT every 10° of γ (0…90), within 4 % of the peak.
fn check(name: &str) {
    let Some(bytes) = report(name) else {
        eprintln!("{name}.pdf not here, skipped");
        return;
    };
    let truth = ldt(name);
    let file = PdfFile::open(&bytes).unwrap();
    // the page with the polar diagram
    let (page, frame) = (0..file.page_count())
        .find_map(|i| {
            let p = file.page(i).ok()?;
            let rect = Rect::new((0.0, 0.0), (p.width, p.height));
            match ldc::frame(&p.paths, &p.texts, rect)? {
                LdcFrame::Polar(f) => Some((p, f)),
                _ => None,
            }
        })
        .expect("a polar diagram");
    eprintln!(
        "{name}: centre {:?}, rings {:?}, labels {:?}",
        frame.centre, frame.rings, frame.labels
    );
    let rect = Rect::new((0.0, 0.0), (page.width, page.height));
    let cands = ldc::polar_candidates(&page.paths, rect, &frame);
    eprintln!(
        "  curves: {:?}",
        cands.iter().map(|c| c.colour).collect::<Vec<_>>()
    );
    assert!(cands.len() >= 2, "{}", cands.len());
    let peak = truth.max_intensity();
    // which curve is which plane pair: the one matching C0 best
    let mut used = 0;
    for c in cands.iter().take(2) {
        let CurveSource::Vector(lines) = &c.source else {
            panic!()
        };
        let h = ldc::sample_polar(lines, &frame);
        let err = |c_right: f64, c_left: f64| -> f64 {
            (0..=9)
                .map(|k| {
                    let g = k as f64 * 10.0;
                    let r = (h.right[g as usize].unwrap_or(0.0) - truth.sample(c_right, g)).abs();
                    let l = (h.left[g as usize].unwrap_or(0.0) - truth.sample(c_left, g)).abs();
                    r.max(l)
                })
                .fold(0.0, f64::max)
        };
        let (e0, e90) = (err(0.0, 180.0), err(90.0, 270.0));
        let (plane, e) = if e0 <= e90 {
            ("C0-C180", e0)
        } else {
            ("C90-C270", e90)
        };
        eprintln!(
            "  {:?} = {plane}: max error {e:.1} cd/klm ({:.1} % of the peak {peak:.0})",
            c.colour,
            100.0 * e / peak
        );
        assert!(e < 0.04 * peak, "{plane}: {e} of {peak}");
        used += 1;
    }
    assert_eq!(used, 2);
}

#[test]
fn road_luminaire_polar_diagram() {
    check("road_luminaire");
}

#[test]
fn fluorescent_luminaire_polar_diagram() {
    check("fluorescent_luminaire");
}

/// The report's Cartesian diagram (intensity over γ 0…90°, cd/klm): the
/// angle numbers calibrate x, the intensity numbers y; the first curve
/// (blue) is the C0 plane. (Reports made before 2026-11-26 drew the first
/// stored rows, C90… for this symmetry-3 file, labelled "C0": regenerate
/// `tmp/ldcpdf/` with `eulumdat report`.)
#[test]
fn road_luminaire_cartesian_diagram() {
    let Some(bytes) = report("road_luminaire") else {
        eprintln!("road_luminaire.pdf not here, skipped");
        return;
    };
    let truth = ldt("road_luminaire");
    let file = PdfFile::open(&bytes).unwrap();
    let (page, cal) = (0..file.page_count())
        .find_map(|i| {
            let p = file.page(i).ok()?;
            let rect = Rect::new((0.0, 0.0), (p.width, p.height));
            match ldc::frame(&p.paths, &p.texts, rect)? {
                LdcFrame::Cartesian(c) if c.y.is_some() => Some((p, c)),
                _ => None,
            }
        })
        .expect("a Cartesian intensity diagram");
    eprintln!(
        "x labels {:?}\ny labels {:?}",
        cal.x_labels.iter().map(|l| l.1).collect::<Vec<_>>(),
        cal.y_labels.iter().map(|l| l.1).collect::<Vec<_>>()
    );
    let rect = Rect::new((0.0, 0.0), (page.width, page.height));
    let cands = eulumdat_digitize::chart::vector_candidates(&page.paths, rect);
    let blue = cands
        .iter()
        .find(|c| c.colour[2] > 200 && c.colour[0] < 100)
        .expect("the blue C0 curve");
    let CurveSource::Vector(lines) = &blue.source else {
        panic!()
    };
    let (angles, values) =
        eulumdat_digitize::chart::sample_vector_absolute(lines, &cal, rect).unwrap();
    let peak = truth.max_intensity();
    let mut worst: f64 = 0.0;
    for (a, v) in angles.iter().zip(&values) {
        if (*a as i64) % 5 == 0 && *a <= 85.0 {
            worst = worst.max((v - truth.sample(0.0, *a)).abs());
        }
    }
    eprintln!("first curve (C0) from the Cartesian diagram: max error {worst:.1} cd/klm ({:.1} % of {peak:.0})", 100.0 * worst / peak);
    assert!(worst < 0.03 * peak);
}

/// Width of a label in Helvetica (AFM advances of the characters used),
/// so it can be centred like a real layout program centres it.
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

/// An LED datasheet's "typical spatial distribution" (the Cree XLamp
/// layout): relative intensity in % over −90…90°, one curve, x numbers with
/// "°". Synthetic, so it always runs: a Lambertian emitter, which as a table
/// scaled to 1000 lm is 1000 / π = 318.3 cd/klm on the axis, half at 60°.
#[test]
fn led_datasheet_relative_cartesian_chart() {
    // x: −90…90° on 100…400 pt, y: 0…100 % on 80…330 pt (PDF y up)
    let x_of = |deg: f64| 250.0 + deg * 300.0 / 180.0;
    let y_of = |pct: f64| 80.0 + pct * 2.5;
    let mut c = String::from("BT /F1 8 Tf\n");
    for k in 0..=6 {
        let deg = -90 + 30 * k;
        let label = format!("{deg}\u{b0}");
        // WinAnsi: ° is 0xB0, written as an octal escape
        let shown = label.replace('\u{b0}', "\\260");
        let w = helvetica(&label, 8.0);
        c.push_str(&format!(
            "1 0 0 1 {:.2} 60 Tm ({shown}) Tj\n",
            x_of(deg as f64) - w / 2.0
        ));
    }
    for k in 0..=5 {
        let v = 20 * k;
        let label = v.to_string();
        let w = helvetica(&label, 8.0);
        c.push_str(&format!(
            "1 0 0 1 {:.2} {:.2} Tm ({label}) Tj\n",
            90.0 - w,
            y_of(v as f64) - 2.8
        ));
    }
    c.push_str("1 0 0 1 180 40 Tm (Angular Displacement \\(\\260\\)) Tj\nET\n");
    c.push_str("0 0 0 RG 1 w 100 80 m 400 80 l S 100 80 m 100 330 l S\n");
    c.push_str("0.8 0.8 0.8 RG 0.5 w");
    for k in 1..=5 {
        c.push_str(&format!(" 100 {y} m 400 {y} l", y = y_of(20.0 * k as f64)));
    }
    c.push_str(" S\n0 0 1 RG 1.5 w\n");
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
    let file = PdfFile::open(&common::pdf(&c, None)).unwrap();
    let page = file.page(0).unwrap();
    let rect = Rect::new((40.0, 30.0), (440.0, 360.0));
    let frame = ldc::frame(&page.paths, &page.texts, rect).expect("a frame");
    let LdcFrame::Cartesian(cal) = &frame else {
        panic!("not polar: {frame:?}")
    };
    assert_eq!(cal.x_labels.len(), 7, "{:?}", cal.x_labels);
    assert!(cal.y.is_some(), "the % numbers calibrate y");
    let cands = ldc::candidates(&page.paths, rect, &frame);
    assert_eq!(cands.len(), 1, "{cands:?}");
    let h = ldc::sample(&cands[0], &frame, rect).expect("sampled");
    // both sides read: −90…0 is the left half-plane
    assert!(h.left[45].is_some() && h.right[45].is_some());
    assert!(!h.asymmetric(0.03));
    let t = ldc::table(&h, None, ldc::Unit::Relative, 0.0);
    assert_eq!(t.symmetry, 1);
    let at = |g: f64| t.intensities[0][(g / ldc::G_STEP) as usize];
    eprintln!(
        "γ 0 / 60 / 90: {} / {} / {} cd/klm",
        at(0.0),
        at(60.0),
        at(90.0)
    );
    assert!((at(0.0) - 318.3).abs() < 0.01 * 318.3, "{}", at(0.0));
    assert!((at(60.0) - 159.2).abs() < 0.03 * 318.3, "{}", at(60.0));
    assert!(at(120.0) < 1.0);
}
