//! Spectrum charts in PDFs: synthetic vector and raster charts (always),
//! and the Cree XLamp Element G feature sheet when it is on this machine
//! (`docs/XLamp-Element.G-FeatureSheet.pdf`, git-ignored; or
//! `ELEMENT_G_PDF`).
#![cfg(feature = "pdf")]

use eulumdat_digitize::chart::{
    calibrate, raster_candidates, sample_raster, sample_vector, vector_candidates, CurveSource,
    PlacedImage, Rect,
};
use eulumdat_digitize::pdf::{ImageData, PdfFile};

mod common;
use common::pdf;

/// Axis numbers 400…700 nm (x 100…400, y-up page 60) and 0…100 % (y 80…330).
fn axes() -> String {
    let mut s = String::from("BT /F1 8 Tf\n");
    for i in 0..7 {
        let nm = 400 + 50 * i;
        // centre the 3-digit label (≈ 3 × 4.4 pt) on x = 100 + 50 i
        s.push_str(&format!(
            "1 0 0 1 {} 60 Tm ({nm}) Tj\n",
            100.0 + 50.0 * i as f64 - 6.6
        ));
    }
    for k in 0..=5 {
        let v = 20 * k;
        let label = format!("{v}%");
        let w = 4.4 * label.len() as f64;
        s.push_str(&format!(
            "1 0 0 1 {} {} Tm ({label}) Tj\n",
            90.0 - w,
            80.0 + 50.0 * k as f64 - 2.8
        ));
    }
    s.push_str("1 0 0 1 220 40 Tm (Wavelength \\(nm\\)) Tj\nET\n");
    // axis lines and a grid
    s.push_str("0 0 0 RG 1 w 100 80 m 400 80 l S 100 80 m 100 330 l S\n");
    s.push_str("0.8 0.8 0.8 RG 0.5 w");
    for k in 1..=5 {
        s.push_str(&format!(" 100 {y} m 400 {y} l", y = 80 + 50 * k));
    }
    s.push_str(" S\n");
    s
}

fn peak(w: &[f64], v: &[f64]) -> f64 {
    w[v.iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0]
}

/// The whole page as the box (numbers included).
fn page_box() -> Rect {
    Rect::new((40.0, 30.0), (440.0, 360.0))
}

#[test]
fn vector_curve_with_axis_numbers() {
    // a gaussian at 520 nm (σ 25 nm) as a red line, 0 % at y 80, 100 % at y 330
    let mut c = axes();
    c.push_str("1 0 0 RG 1.2 w\n");
    for i in 0..=300 {
        let nm = 400.0 + i as f64;
        let x = 100.0 + (nm - 400.0);
        let v = (-(nm - 520.0f64).powi(2) / (2.0 * 25.0f64.powi(2))).exp();
        let y = 80.0 + 250.0 * v;
        c.push_str(&format!(
            "{x:.2} {y:.2} {}\n",
            if i == 0 { "m" } else { "l" }
        ));
    }
    c.push_str("S\n");
    let file = PdfFile::open(&pdf(&c, None)).unwrap();
    assert_eq!(file.page_count(), 1);
    let page = file.page(0).unwrap();
    assert!(
        page.texts.iter().any(|t| t.text == "550"),
        "{:?}",
        page.texts
    );
    let rect = page_box();
    let cal = calibrate(&page.texts, rect).expect("axes from the numbers");
    assert_eq!(cal.x_labels.len(), 7);
    assert_eq!(cal.y_labels.len(), 6);
    assert!(cal.x_residual < 1.0, "{}", cal.x_residual);
    let cands = vector_candidates(&page.paths, rect);
    // the red curve only: axes are straight, the grid is gray and straight
    assert_eq!(cands.len(), 1, "{cands:?}");
    assert_eq!(cands[0].colour, [255, 0, 0]);
    let CurveSource::Vector(lines) = &cands[0].source else {
        panic!()
    };
    let s = sample_vector(lines, &cal, rect).unwrap();
    assert!((peak(&s.wavelengths, &s.values) - 520.0).abs() <= 1.0);
    let at = |nm: f64| s.values[s.wavelengths.iter().position(|w| *w == nm).unwrap()];
    // σ = 25: half a sigma off the peak is exp(-1/8)
    assert!(
        (at(532.0) - (-(12.0f64.powi(2)) / (2.0 * 625.0)).exp()).abs() < 0.02,
        "{}",
        at(532.0)
    );
    assert!(at(410.0) < 0.01);
}

#[test]
fn raster_curve_behind_vector_numbers() {
    // the curve as an image over the plot (300 × 250 px for 300 × 250 pt),
    // the numbers as text, like datasheets exported from layout programs
    let (w, h) = (300u32, 250u32);
    let mut rgb = vec![255u8; (w * h * 3) as usize];
    for px in 0..w {
        let nm = 400.0 + px as f64 + 0.5;
        let v = (-(nm - 590.0f64).powi(2) / (2.0 * 10.0f64.powi(2))).exp();
        // image row 0 = top = page y 330
        let row = ((1.0 - v) * (h as f64 - 3.0)) as u32;
        for dy in 0..3 {
            let o = (((row + dy).min(h - 1) * w + px) * 3) as usize;
            rgb[o..o + 3].copy_from_slice(&[245, 150, 20]);
        }
    }
    let mut c = axes();
    c.push_str("q 300 0 0 250 100 80 cm /Im1 Do Q\n");
    let file = PdfFile::open(&pdf(&c, Some((w, h, rgb.clone())))).unwrap();
    let page = file.page(0).unwrap();
    assert_eq!(page.images.len(), 1);
    let im = &page.images[0];
    // placed at x 100–400, page-y (down) 70–320 for a 400 pt page
    assert!((im.x0 - 100.0).abs() < 1e-6 && (im.x1 - 400.0).abs() < 1e-6);
    assert!(
        (im.y0 - 70.0).abs() < 1e-6 && (im.y1 - 320.0).abs() < 1e-6,
        "{im:?}"
    );
    assert!(!im.flip_y);
    let ImageData::Rgb(px) = &im.data else {
        panic!("{:?}", im.data)
    };
    let rgba: Vec<u8> = px.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    let placed = PlacedImage {
        x0: im.x0,
        y0: im.y0,
        x1: im.x1,
        y1: im.y1,
        width: w as usize,
        height: h as usize,
        rgba: &rgba,
    };
    let rect = page_box();
    let cal = calibrate(&page.texts, rect).unwrap();
    let cands = raster_candidates(&placed, 0, rect);
    assert_eq!(cands.len(), 1, "{cands:?}");
    let s = sample_raster(&placed, cands[0].colour, 60.0, &cal, rect).unwrap();
    assert!(
        (peak(&s.wavelengths, &s.values) - 590.0).abs() <= 1.5,
        "{}",
        peak(&s.wavelengths, &s.values)
    );
}

/// The real datasheet: its spectrum chart is an embedded JPEG (with a soft
/// mask) under vector numbers 380…780 nm and 0…100 %.
#[test]
fn cree_element_g_feature_sheet() {
    let path = std::env::var("ELEMENT_G_PDF").unwrap_or_else(|_| {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/XLamp-Element.G-FeatureSheet.pdf"
        )
        .into()
    });
    let Ok(bytes) = std::fs::read(&path) else {
        eprintln!("{path} not here, skipped");
        return;
    };
    let file = PdfFile::open(&bytes).unwrap();
    let page = file.page(0).unwrap();
    let nm: Vec<&str> = page
        .texts
        .iter()
        .map(|t| t.text.as_str())
        .filter(|t| ["380", "480", "580", "680", "780"].contains(t))
        .collect();
    eprintln!(
        "x numbers found: {nm:?}; {} texts, {} paths, {} images",
        page.texts.len(),
        page.paths.len(),
        page.images.len()
    );
    assert!(nm.len() >= 5, "{nm:?}");
    // the box: from the x numbers' extent and the y numbers
    let xs: Vec<&eulumdat_digitize::pdf::TextRun> = page
        .texts
        .iter()
        .filter(|t| ["380", "780"].contains(&t.text.as_str()))
        .collect();
    let pct: Vec<&eulumdat_digitize::pdf::TextRun> = page
        .texts
        .iter()
        .filter(|t| t.text == "100%" || t.text == "0%")
        .collect();
    eprintln!(
        "ends: {:?}\npercent: {:?}",
        xs.iter().map(|t| (t.x, t.y)).collect::<Vec<_>>(),
        pct.iter().map(|t| (&t.text, t.x, t.y)).collect::<Vec<_>>()
    );
    let left = pct.iter().map(|t| t.x).fold(f64::MAX, f64::min) - 5.0;
    let right = xs.iter().map(|t| t.x + t.width).fold(f64::MIN, f64::max) + 5.0;
    let top = pct.iter().map(|t| t.y - t.size).fold(f64::MAX, f64::min) - 5.0;
    let bottom = xs.iter().map(|t| t.y).fold(f64::MIN, f64::max) + 5.0;
    let rect = Rect::new((left, top), (right, bottom));
    let cal = calibrate(&page.texts, rect).expect("calibration");
    eprintln!(
        "x: {} labels, residual {:.2} nm; y: {} labels",
        cal.x_labels.len(),
        cal.x_residual,
        cal.y_labels.len()
    );
    assert!(cal.x_labels.len() >= 5 && cal.x_residual < 3.0);
    for im in &page.images {
        eprintln!(
            "image {}x{} at x {:.1}–{:.1}, y {:.1}–{:.1}, {}",
            im.width,
            im.height,
            im.x0,
            im.x1,
            im.y0,
            im.y1,
            match &im.data {
                ImageData::Jpeg(_) => "jpeg",
                ImageData::Rgb(_) => "rgb",
                ImageData::Unsupported(_) => "unsupported",
            }
        );
    }
    eprintln!("box {rect:?}");
    // vector curves inside the box (this sheet draws them as paths)
    let cands = vector_candidates(&page.paths, rect);
    eprintln!(
        "{} vector curves: {:?}",
        cands.len(),
        cands.iter().map(|c| c.colour).collect::<Vec<_>>()
    );
    assert!(cands.len() >= 8, "{}", cands.len());
    let mut peaks = Vec::new();
    for c in &cands {
        let CurveSource::Vector(lines) = &c.source else {
            continue;
        };
        let s = sample_vector(lines, &cal, rect).expect("sampled");
        let p = peak(&s.wavelengths, &s.values);
        eprintln!(
            "  {:?}: {:.0}–{:.0} nm, peak {p:.0} nm",
            c.colour,
            s.wavelengths[0],
            s.wavelengths[s.wavelengths.len() - 1]
        );
        assert!((380.0..=780.0).contains(&p));
        peaks.push(p);
    }
    // colour LEDs from royal blue to red, plus phosphor-converted ones
    assert!(peaks.iter().any(|p| *p < 470.0), "{peaks:?}");
    assert!(peaks.iter().any(|p| *p > 610.0), "{peaks:?}");
}

/// A screenshot of the same Cree chart (PNG, rendered from the PDF at
/// 150 dpi: `pdftoppm -r 150 -f 1 -l 1 -x 690 -y 1137 -W 521 -H 375 -png`;
/// `CREE_CHART_PNG` or `tmp/chartimport/cree_chart-1.png`): following the
/// amber curve from a click on its top gives the PDF's exact curve within
/// 0.06 — where the PC-amber line (10 RGB units away) is drawn over it too.
#[test]
fn screenshot_follow_matches_the_pdf_curve() {
    use eulumdat_digitize::{digitize, CurveMode, ImageRef, Options};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let png = std::env::var("CREE_CHART_PNG")
        .unwrap_or_else(|_| format!("{root}tmp/chartimport/cree_chart-1.png"));
    let pdf_path = std::env::var("ELEMENT_G_PDF")
        .unwrap_or_else(|_| format!("{root}docs/XLamp-Element.G-FeatureSheet.pdf"));
    let (Ok(img), Ok(bytes)) = (image::open(&png), std::fs::read(&pdf_path)) else {
        eprintln!("screenshot or PDF not here, skipped");
        return;
    };
    let img = img.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let rgba = img.as_raw();
    let amber = [255u8, 219, 27];
    // the picture's axes from the tick detector, as the web dialog does
    let opts = Options {
        x_range: Some((380.0, 780.0)),
        mode: CurveMode::Line,
        fill_color: Some(amber),
        ..Options::default()
    };
    let d = digitize(ImageRef::new(w, h, 4, rgba).unwrap(), &opts).unwrap();
    let c = &d.calibration;
    let (axis, _) = eulumdat_digitize::chart::Axis::fit(&c.x_points).unwrap();
    let cal = eulumdat_digitize::chart::Calibration {
        x: axis,
        y: None,
        x_labels: vec![],
        y_labels: vec![],
        x_residual: c.x_residual,
    };
    let plot = Rect {
        x0: c.y_axis_cols.1 as f64 + 1.0,
        y0: 0.0,
        x1: w as f64,
        y1: c.x_axis_rows.0 as f64,
    };
    let placed = PlacedImage {
        x0: 0.0,
        y0: 0.0,
        x1: w as f64,
        y1: h as f64,
        width: w,
        height: h,
        rgba,
    };
    // the click: the amber pixel nearest the top at ~593 nm
    let x = axis.position(593.0).round();
    let y = (0..h)
        .find(|y| {
            let o = (y * w + x as usize) * 4;
            rgba[o..o + 3] == amber
        })
        .expect("amber at 593 nm") as f64;
    let shot = eulumdat_digitize::chart::follow_raster(
        &placed,
        amber,
        60.0,
        (x + 0.5, y + 0.5),
        &cal,
        plot,
    )
    .unwrap();
    // the exact curve from the PDF
    let page = PdfFile::open(&bytes).unwrap().page(0).unwrap();
    let rect = Rect::new((331.0, 546.0), (581.0, 726.0));
    let pcal = calibrate(&page.texts, rect).unwrap();
    let truth = vector_candidates(&page.paths, rect)
        .into_iter()
        .find(|c| c.colour == amber)
        .unwrap();
    let CurveSource::Vector(lines) = &truth.source else {
        panic!()
    };
    let exact = sample_vector(lines, &pcal, rect).unwrap();
    let at = |s: &eulumdat_digitize::chart::Sampled, nm: f64| {
        s.values[s.wavelengths.iter().position(|w| *w == nm).unwrap()]
    };
    for nm in [560.0, 570.0, 580.0, 590.0, 595.0, 600.0, 610.0, 620.0] {
        let (a, b) = (at(&shot, nm), at(&exact, nm));
        eprintln!("{nm}: screenshot {a:.2}, PDF {b:.2}");
        assert!((a - b).abs() < 0.06, "{nm} nm: {a:.3} vs {b:.3}");
    }
}

/// Paths and pictures keep the page's painting order (a cell background
/// painted after a picture covers it), and text runs get the font's glyph
/// widths (standard Helvetica: digits 0.556 em).
#[test]
fn painting_order_and_glyph_widths() {
    let content = "q 100 0 0 50 10 10 cm /Im1 Do Q\n1 1 1 rg 0 0 60 60 re f\nq 100 0 0 50 200 10 cm /Im1 Do Q\nBT /F1 8 Tf 1 0 0 1 300 300 Tm (550) Tj ET\n";
    let img = (2, 2, vec![255u8, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
    let file = PdfFile::open(&pdf(content, Some(img))).unwrap();
    let page = file.page(0).unwrap();
    use eulumdat_digitize::pdf::Painted;
    assert_eq!(
        page.order,
        [Painted::Image(0), Painted::Path(0), Painted::Image(1)]
    );
    let t = page.texts.iter().find(|t| t.text == "550").unwrap();
    assert!((t.width - 3.0 * 0.556 * 8.0).abs() < 1e-6, "{}", t.width);
}
