//! Text recognition on pictures of datasheets, when the PP-OCRv6 tiny models are
//! on this machine (`tmp/ocr/models/{det,rec}/inference.onnx` + `rec/dict.txt`,
//! or `OCR_MODELS`; not in git) and the pictures are too (`tmp/`; a
//! product's test report and renderings of vendor PDFs): skipped otherwise.
#![cfg(feature = "ocr")]

use eulumdat_digitize::datasheet::{facts, Fact, Field};
use eulumdat_digitize::ocr::{text_runs, Ocr, Picture};

fn root() -> String {
    format!("{}/../..", env!("CARGO_MANIFEST_DIR"))
}

fn models() -> Option<Ocr> {
    let dir = std::env::var("OCR_MODELS").unwrap_or_else(|_| format!("{}/tmp/ocr/models", root()));
    let det = std::fs::read(format!("{dir}/det/inference.onnx")).ok()?;
    let rec = std::fs::read(format!("{dir}/rec/inference.onnx")).ok()?;
    let dict = std::fs::read_to_string(format!("{dir}/rec/dict.txt")).ok()?;
    Some(Ocr::new(det, rec, &dict).unwrap())
}

fn read(ocr: &Ocr, path: &str) -> Option<Vec<Fact>> {
    let img = image::open(format!("{}/{path}", root())).ok()?.to_rgb8();
    let lines = ocr
        .read(Picture {
            data: img.as_raw(),
            width: img.width() as usize,
            height: img.height() as usize,
            channels: 3,
        })
        .unwrap();
    Some(facts(&[(0, text_runs(&lines))], &[]))
}

fn values(f: &[Fact], field: Field) -> Vec<String> {
    f.iter()
        .filter(|x| x.field == field)
        .map(|x| x.value.text())
        .collect()
}

/// A spectroradiometer report as a small JPEG (585 × 750, ~12 px text,
/// Chinese labels, values as formulas): the report's own numbers.
#[test]
fn everfine_report_picture() {
    let (Some(ocr), true) = (
        models(),
        std::path::Path::new(&format!("{}/tmp/everfine/report.jpeg", root())).exists(),
    ) else {
        eprintln!("OCR models or the report picture not here, skipped");
        return;
    };
    let f = read(&ocr, "tmp/everfine/report.jpeg").unwrap();
    assert_eq!(values(&f, Field::LuminousFlux), ["500.5"]);
    assert_eq!(values(&f, Field::Efficacy), ["36.18"]);
    assert!(
        values(&f, Field::Cct).contains(&"3928".to_string()),
        "{:?}",
        values(&f, Field::Cct)
    );
    assert_eq!(values(&f, Field::Cri), ["98.2"]);
    assert_eq!(values(&f, Field::Voltage), ["220.11 V"]);
    // the report fields, though recognition garbles their labels
    // ("半峰书宽：EW8M=", "M30:R=97Rg=100", "911.588/P:", "PE0.5737")
    for (field, want) in [
        (Field::Power, "13.83"),
        (Field::Current, "0.1095"),
        (Field::PowerFactor, "0.5737"),
        (Field::RadiantFlux, "2.618"),
        (Field::PeakWavelength, "636.3"),
        (Field::DominantWavelength, "579"),
        (Field::Fwhm, "365.7"),
        (Field::ChromaticityX, "0.3842"),
        (Field::ChromaticityY, "0.3806"),
        (Field::Duv, "0.0007"),
        (Field::Rf, "97"),
        (Field::Rg, "100"),
        (Field::SpRatio, "1.8215"),
        (Field::SpecialCri(1), "98.2"),
        (Field::SpecialCri(9), "92.9"),
        (Field::ArticleNumber, "RZDL13-TY"),
    ] {
        assert_eq!(values(&f, field), [want], "{field:?}");
    }
    let r: Vec<_> = f
        .iter()
        .filter(|x| matches!(x.field, Field::SpecialCri(_)))
        .collect();
    assert_eq!(r.len(), 15);
}

/// A clean 150 dpi rendering of a product table (the Cree feature sheet's
/// page 2): the table's flux values with their row and column.
#[test]
fn product_table_picture() {
    let (Some(ocr), true) = (
        models(),
        std::path::Path::new(&format!("{}/tmp/ocr/cree_p2_150dpi.png", root())).exists(),
    ) else {
        eprintln!("OCR models or the table picture not here, skipped");
        return;
    };
    let f = read(&ocr, "tmp/ocr/cree_p2_150dpi.png").unwrap();
    let flux = values(&f, Field::LuminousFlux);
    assert!(flux.len() >= 38, "{} flux values: {flux:?}", flux.len());
    let amber = f.iter().find(|x| {
        x.field == Field::LuminousFlux && x.context.starts_with("Amber") && x.value.text() == "156"
    });
    assert!(
        amber.is_some_and(|a| a.context.contains("XE-G")),
        "{amber:?}"
    );
}

/// The x-axis labels of chart pictures, read and fitted to an evenly
/// stepped scale: the tick values the tracer needs.
#[test]
fn axis_labels_of_chart_pictures() {
    let Some(ocr) = models() else {
        eprintln!("OCR models not here, skipped");
        return;
    };
    // (picture, box of the chart, first, last)
    let cases = [
        // committed: a grow lamp's spectrum, 200 … 800 nm, clean labels
        (
            "crates/eulumdat-digitize/tests/fixtures/grow_lamp_chart_half.png",
            None,
            200.0,
            800.0,
        ),
        // the report: 7 px bold digits, only two of five read as printed
        (
            "tmp/everfine/report.jpeg",
            Some((40, 140, 345, 380)),
            380.0,
            1000.0,
        ),
        // an LED datasheet's light distribution, −90° … 90°
        ("tmp/ldcimport/led_chart.png", None, -90.0, 90.0),
        ("tmp/ldcimport/led_chart_noticks.png", None, -90.0, 90.0),
    ];
    for (path, crop, first, last) in cases {
        let Ok(img) = image::open(format!("{}/{path}", root())) else {
            eprintln!("{path} not here, skipped");
            continue;
        };
        let mut img = img.to_rgba8();
        if let Some((x0, y0, x1, y1)) = crop {
            img = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
        }
        let (w, h) = (img.width() as usize, img.height() as usize);
        let scale = eulumdat_digitize::x_scale(
            eulumdat_digitize::ImageRef {
                width: w,
                height: h,
                channels: 4,
                data: img.as_raw(),
            },
            &Default::default(),
        )
        .unwrap();
        let pic = Picture {
            data: img.as_raw(),
            width: w,
            height: h,
            channels: 4,
        };
        let texts: Vec<Vec<String>> = scale
            .labels
            .iter()
            .map(|l| {
                ocr.read_number_all(pic, (l.x0 as f32, l.y0 as f32, l.x1 as f32, l.y1 as f32))
                    .unwrap()
                    .into_iter()
                    .map(|(t, _)| t)
                    .collect()
            })
            .collect();
        let r = eulumdat_digitize::ticks_from_readings(&scale, &texts)
            .unwrap_or_else(|| panic!("{path}: nothing from {texts:?}"));
        assert_eq!((r.first, r.last), (first, last), "{path}: {texts:?}");
    }
}

/// A large picture (a scanned plan) is read in tiles: how far it is comes in
/// order (finding the boxes is the first fifth), and the reading stops when
/// the caller says so (a job cancelled).
#[test]
fn a_large_picture_tells_how_far_and_stops() {
    let Some(ocr) = models() else {
        eprintln!("OCR models not here, skipped");
        return;
    };
    let (w, h) = (2600usize, 2000usize);
    let data = vec![255u8; w * h * 3];
    let pic = Picture {
        data: &data,
        width: w,
        height: h,
        channels: 3,
    };
    let mut seen = Vec::new();
    let lines = ocr
        .read_large(pic, |done, of| {
            seen.push((done, of));
            true
        })
        .unwrap();
    assert!(lines.is_empty());
    assert!(seen.windows(2).all(|p| p[0].0 <= p[1].0), "{seen:?}");
    assert!(seen.iter().any(|&(done, of)| done * 5 >= of), "{seen:?}");
    let stopped = ocr.read_large(pic, |_, _| false);
    assert_eq!(stopped.unwrap_err(), eulumdat_digitize::ocr::STOPPED);
}
