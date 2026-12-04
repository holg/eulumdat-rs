//! The scan path scored: plan pages rendered as pictures (no vector text),
//! their texts read by text recognition, rooms found, against the stamps of
//! the local corpus (third-party drawings stay out of git).
//!
//!     cargo run --release -p eulumdat-digitize --features plan,ocr --example floorplan_scan_score -- \
//!         corpus.json scans.json models-dir [part of a file name]
//!
//! `scans.json`: `{"<stem>_p<n>": {"file", "page", "k"}}` (k = pixels per
//! point of the rendering); pictures `<stem>_p<n>.png` beside it. The models
//! folder holds `det.onnx`, `rec.onnx`, `dict.txt` (or the PaddleOCR layout
//! `det/inference.onnx`, `rec/inference.onnx`, `rec/dict.txt`). The texts read
//! are written to `<stem>_p<n>.<tag>.ocr.json` beside the picture (`TAG`,
//! default the models folder's name).

use eulumdat_digitize::floorplan::dims::Fit;
use eulumdat_digitize::floorplan::rooms::{inside, FindSettings, RoomFinder, RoomOutline};
use eulumdat_digitize::floorplan::{stamps, Drawing, Placement};
use eulumdat_digitize::ocr::{Ocr, Picture};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Instant;

fn models(dir: &Path) -> (Vec<u8>, Vec<u8>, String) {
    let read =
        |a: &str, b: &str| std::fs::read(dir.join(a)).or_else(|_| std::fs::read(dir.join(b)));
    (
        read("det.onnx", "det/inference.onnx").expect("det model"),
        read("rec.onnx", "rec/inference.onnx").expect("rec model"),
        String::from_utf8(read("dict.txt", "rec/dict.txt").expect("dict")).unwrap(),
    )
}

fn same_name(a: &str, b: &str) -> bool {
    let n = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let (a, b) = (n(a), n(b));
    !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let corpus: Value =
        serde_json::from_str(&std::fs::read_to_string(args.next().expect("corpus.json")).unwrap())
            .unwrap();
    let scans_path = args.next().expect("scans.json");
    let scans: Value =
        serde_json::from_str(&std::fs::read_to_string(&scans_path).unwrap()).unwrap();
    let dir = Path::new(&scans_path).parent().unwrap().to_path_buf();
    let models_dir = args.next().expect("models dir");
    let only = args.next();
    let tag = std::env::var("TAG").unwrap_or_else(|_| {
        Path::new(&models_dir)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    });
    let (det, rec, dict) = models(Path::new(&models_dir));
    let ocr = Ocr::new(det, rec, &dict).expect("models");
    println!(
        "{:<24} {:>4} {:>6} {:>6} {:>7} {:>13} {:>6} {:>5} {:>5} {:>5}",
        "plan", "dpi", "lines", "ocr s", "stamps", "scale/true", "rooms", "±5%", "±15%", "named"
    );
    let (mut t_read, mut t_all, mut t_good, mut t_rough) = (0, 0, 0, 0);
    for p in corpus["plans"].as_array().unwrap() {
        let file = p["file"].as_str().unwrap();
        let page = p["page"].as_u64().unwrap() as usize;
        let stem = format!("{}_p{}", file.trim_end_matches(".pdf"), page + 1);
        if only.as_deref().is_some_and(|o| !stem.contains(o)) {
            continue;
        }
        let Some(sc) = scans.get(&stem) else { continue };
        let k = sc["k"].as_f64().unwrap();
        let img = image::open(dir.join(format!("{stem}.png")))
            .expect("scan")
            .to_rgb8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let mut d = Drawing::from_picture(img.as_raw(), w, h, 3);
        // a scanned PDF page knows its paper: millimetres per pixel (the app's
        // scanned pages are in points; here the rendering's pixels)
        if std::env::var_os("NO_PAPER").is_none() {
            d.paper_mm = Some(25.4 / 72.0 / k);
        }
        let t0 = Instant::now();
        let lines = ocr
            .read_large(
                Picture {
                    data: img.as_raw(),
                    width: w,
                    height: h,
                    channels: 3,
                },
                |_, _| true,
            )
            .expect("ocr");
        let secs = t0.elapsed().as_secs_f64();
        let dump: Vec<Value> = lines
            .iter()
            .map(|l| {
                json!({"text": l.text, "conf": l.confidence, "box": [l.x0, l.y0, l.x1, l.y1], "turn": l.turn})
            })
            .collect();
        std::fs::write(
            dir.join(format!("{stem}.{tag}.ocr.json")),
            serde_json::to_string_pretty(&dump).unwrap(),
        )
        .unwrap();
        for l in &lines {
            d.add_read_text(
                &l.text,
                (l.x0 as f64, l.y0 as f64, l.x1 as f64, l.y1 as f64),
                l.turn,
            );
        }
        // stamps read from the picture against the corpus' stamps
        let oracle = p["stamps"].as_array().cloned().unwrap_or_default();
        let found = stamps::find(&d);
        let read = oracle
            .iter()
            .filter(|st| {
                let a = st["area"].as_f64().unwrap();
                found.iter().any(|f| (f.area - a).abs() < 0.006)
            })
            .count();
        // the scale: written dimensions, else the stamps (as the floor part)
        let look = d.first_look();
        let dims = d.dimensions();
        let mut s = FindSettings::for_drawing(&d, look.hidden.clone(), &[]);
        s.ignore = dims.ignore.clone();
        let mut pl = look.placement.clone();
        let mut how = match look.source {
            eulumdat_digitize::floorplan::ScaleSource::Note(_) => "note",
            _ => "guess",
        };
        if how == "guess" {
            if let Some(Fit::Uniform(m)) = dims.scale.as_ref().map(|s| &s.fit) {
                pl = Placement::fit(&d, &look.hidden, *m, pl.rotation_deg);
                how = "dims";
            }
        }
        if let Some((kk, _)) = RoomFinder::new(&d, &pl, &s)
            .ok()
            .and_then(|f| f.stamp_scale())
        {
            if how == "guess" || (kk - 1.0).abs() > 0.05 {
                pl = Placement::fit(&d, &look.hidden, pl.metres_per_unit * kk, pl.rotation_deg);
                how = "stamps";
            }
        }
        // the true scale: the plan's note and the rendering
        let note = {
            let f = eulumdat_digitize::pdf::PdfFile::open(
                &std::fs::read(format!("{}/{file}", corpus["dir"].as_str().unwrap())).unwrap(),
            )
            .unwrap();
            Drawing::from_pdf_page(&f.page(page).unwrap()).scale_note()
        };
        let truth = note.map(|n| n as f64 * 25.4 / 72.0 / 1000.0 / k);
        let ratio = truth.map_or("–".to_string(), |t| {
            format!("{:.2}", pl.metres_per_unit / t)
        });
        if std::env::var("DETAIL").as_deref() == Ok("2") {
            if let Ok(f) = RoomFinder::new(&d, &look.placement, &s) {
                for (name, want, areas) in f.stamp_levels() {
                    let a: Vec<String> = areas
                        .iter()
                        .map(|a| a.map_or("    –   ".into(), |a| format!("{:8.2}", want / a)))
                        .collect();
                    println!(
                        "      ratio {:<22} {want:>8.2}: {}",
                        name.unwrap_or_default(),
                        a.join(" ")
                    );
                }
            }
        }
        let rooms: Vec<RoomOutline> = RoomFinder::new(&d, &pl, &s)
            .map(|f| f.all_rooms())
            .unwrap_or_default();
        let (mut good, mut rough, mut named) = (0, 0, 0);
        for st in &oracle {
            let (x, y) = (st["x"].as_f64().unwrap() * k, st["y"].as_f64().unwrap() * k);
            let area = st["area"].as_f64().unwrap();
            let name = st["name"].as_str().unwrap_or("");
            let q = pl.apply((x, y));
            let carried = rooms.iter().find(|r| {
                r.stated_area.is_some_and(|a| (a - area).abs() < 0.006)
                    && r.name.as_deref().is_some_and(|n| same_name(n, name))
            });
            let r = carried.or_else(|| {
                rooms
                    .iter()
                    .filter(|r| inside(&r.polygon, q))
                    .min_by(|a, b| a.area.total_cmp(&b.area))
            });
            if let Some(r) = r {
                let dev = (r.area / area - 1.0).abs();
                if dev <= 0.05 {
                    good += 1;
                } else if dev <= 0.15 {
                    rough += 1;
                }
                if r.name.as_deref().is_some_and(|n| same_name(n, name)) {
                    named += 1;
                }
            }
        }
        println!(
            "{:<24} {:>4} {:>6} {:>6.1} {:>3}/{:<3} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5}",
            stem,
            sc["dpi"],
            lines.len(),
            secs,
            read,
            oracle.len(),
            how,
            ratio,
            rooms.len(),
            good,
            rough,
            named
        );
        t_read += read;
        t_all += oracle.len();
        t_good += good;
        t_rough += rough;
    }
    println!("all: stamps read {t_read}/{t_all}, rooms within 5 % {t_good}, within 15 % {t_rough}");
}
