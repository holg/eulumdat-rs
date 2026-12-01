//! A floor plan → its layers, scale, alignment and rooms.
//!
//!     cargo run --release -p eulumdat-digitize --features plan --example floorplan_probe -- plan.(dxf|pdf|svg|png|jpg) [page]
//!
//! `SCALE=<metres per unit>` when the plan does not say (pictures: metres
//! per pixel); `GAPS=<m>` openings closed along walls (default 2.5);
//! `SHOW=<layer>,…` / `HIDE=<layer>,…` change the visible layers.
//! With `--features plan,ocr` and `OCR=<models dir>` (det.onnx, rec.onnx,
//! dict.txt) a picture's texts are read: room names and dimensions (the
//! scale, or a stretch for a plan not to scale).

use eulumdat_digitize::floorplan::rooms::{FindSettings, RoomFinder};
use eulumdat_digitize::floorplan::{Drawing, Placement, ScaleSource};
use std::time::Instant;

fn picture_rgb(bytes: &[u8]) -> (Vec<u8>, usize, usize) {
    let img = image::load_from_memory(bytes).expect("picture").to_rgb8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    (img.into_raw(), w, h)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("plan file");
    let page: usize = args.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let bytes = std::fs::read(&path).expect("read");
    let t0 = Instant::now();
    let lower = path.to_lowercase();
    let d = if lower.ends_with(".dxf") {
        Drawing::from_dxf(&bytes).unwrap_or_else(|e| panic!("{e}"))
    } else if lower.ends_with(".svg") {
        Drawing::from_svg(&String::from_utf8_lossy(&bytes)).expect("svg")
    } else if lower.ends_with(".pdf") {
        let f = eulumdat_digitize::pdf::PdfFile::open(&bytes).expect("pdf");
        let items = f.page(page).expect("page");
        let mut d = Drawing::from_pdf_page(&items);
        if d.segments.is_empty() {
            if let Some(im) = items.images.iter().max_by_key(|i| i.width * i.height) {
                let (data, w, h) = match &im.data {
                    eulumdat_digitize::pdf::ImageData::Jpeg(j) => picture_rgb(j),
                    eulumdat_digitize::pdf::ImageData::Rgb(v) => {
                        (v.clone(), im.width as usize, im.height as usize)
                    }
                    eulumdat_digitize::pdf::ImageData::Unsupported(s) => panic!("picture: {s}"),
                };
                d.add_picture(&data, w, h, 3, (im.x0, im.y0, im.x1, im.y1));
            }
        }
        d
    } else {
        let (data, w, h) = picture_rgb(&bytes);
        #[allow(unused_mut)]
        let mut d = Drawing::from_picture(&data, w, h, 3);
        #[cfg(feature = "ocr")]
        if let Ok(dir) = std::env::var("OCR") {
            let rd = |f: &str| std::fs::read(format!("{dir}/{f}")).expect(f);
            let ocr = eulumdat_digitize::ocr::Ocr::new(
                rd("det.onnx"),
                rd("rec.onnx"),
                &String::from_utf8_lossy(&rd("dict.txt")),
            )
            .expect("models");
            let t = Instant::now();
            let lines = ocr
                .read_large(
                    eulumdat_digitize::ocr::Picture {
                        data: &data,
                        width: w,
                        height: h,
                        channels: 3,
                    },
                    |_, _| {},
                )
                .expect("ocr");
            println!(
                "{} texts read in {:.0} ms",
                lines.len(),
                t.elapsed().as_secs_f64() * 1e3
            );
            for l in &lines {
                if std::env::var_os("TEXTS").is_some() {
                    println!(
                        "  text [{:.0},{:.0} – {:.0},{:.0}] {:.2} {}",
                        l.x0, l.y0, l.x1, l.y1, l.confidence, l.text
                    );
                }
                d.add_read_text(
                    &l.text,
                    (l.x0 as f64, l.y0 as f64, l.x1 as f64, l.y1 as f64),
                    l.turn,
                );
            }
        }
        d
    };
    println!(
        "read in {:.0} ms: {} lines, {} fills, {} texts{}",
        t0.elapsed().as_secs_f64() * 1e3,
        d.segments.len(),
        d.fills.len(),
        d.texts.len(),
        if d.ink.is_some() { ", a picture" } else { "" }
    );
    for n in &d.notes {
        println!("  note: {n}");
    }
    let mut hidden = d.default_hidden();
    let names = |v: &str| {
        v.split(',')
            .map(str::trim)
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    if let Ok(v) = std::env::var("SHOW") {
        for n in names(&v) {
            if let Some(i) = d.layers.iter().position(|l| l.name == n) {
                hidden[i] = false;
            }
        }
    }
    if let Ok(v) = std::env::var("HIDE") {
        for n in names(&v) {
            if let Some(i) = d.layers.iter().position(|l| l.name == n) {
                hidden[i] = true;
            }
        }
    }
    println!("layers:");
    for (l, h) in d.layers.iter().zip(&hidden) {
        println!(
            "  {} {:<24} {}",
            if *h { "  " } else { "✓ " },
            l.name,
            l.items
        );
    }
    let (hint, source) = d.scale_hint(&hidden);
    let scale = std::env::var("SCALE")
        .ok()
        .and_then(|v| v.parse().ok())
        .or(hint)
        .unwrap_or_else(|| {
            println!("scale unknown (SCALE=…): 1 unit = 1 m");
            1.0
        });
    match source {
        ScaleSource::Units(u) => println!("scale: the file's units, {u}"),
        ScaleSource::Note(n) => println!("scale: the note 1:{n} → {scale} m per unit"),
        ScaleSource::Assumed(u) => println!("scale: no units, assumed {u}"),
        ScaleSource::Unknown => println!("scale: given, {scale} m per unit"),
    }
    let angle = d.dominant_angle(&hidden).unwrap_or(0.0);
    println!("walls at {angle:.3}° → turned by {:.3}°", -angle);
    let dims = d.dimensions();
    for dm in &dims.found {
        println!(
            "  dimension {:>6} = {:.3} m along {} over {:.1} units ({:.1} … {:.1}) at {:.1}: {:.5} m/unit",
            dm.text,
            dm.metres,
            if dm.along_x { "x" } else { "y" },
            dm.units(),
            dm.from,
            dm.to,
            dm.at,
            dm.scale()
        );
    }
    let (scale, stretch) = match dims.scale.as_ref().map(|s| &s.fit) {
        _ if std::env::var("SCALE").is_ok() => (scale, None),
        Some(eulumdat_digitize::floorplan::dims::Fit::Uniform(m)) => {
            println!("scale from the dimensions: {m:.5} m per unit");
            (*m, None)
        }
        Some(eulumdat_digitize::floorplan::dims::Fit::Stretched(st)) => {
            println!(
                "not to scale: stretched to the dimensions, x {:.5} / y {:.5} m per unit",
                st.x.scale, st.y.scale
            );
            (scale, Some(st.clone()))
        }
        None => (scale, None),
    };
    let pl = Placement::fit_with(&d, &hidden, scale, -angle, stretch);
    let mut s = FindSettings::new(hidden);
    s.ignore = dims.ignore.clone();
    if let Some(g) = std::env::var("GAPS").ok().and_then(|v| v.parse().ok()) {
        s.close_gaps = g;
    }
    let t1 = Instant::now();
    let f = RoomFinder::new(&d, &pl, &s).expect("rooms");
    let rooms = f.all_rooms();
    if let Ok(out) = std::env::var("DEBUG") {
        let (w, h, wall, (ox, oy)) = f.wall_mask();
        let mut img = image::RgbImage::from_pixel(w as u32, h as u32, image::Rgb([255, 255, 255]));
        for (i, &b) in wall.iter().enumerate() {
            if b {
                img.put_pixel((i % w) as u32, (i / w) as u32, image::Rgb([0, 0, 0]));
            }
        }
        // CROP=x0,y0,x1,y1 (floor m): that part, 8 × enlarged, the room
        // outlines in red
        if let Ok(c) = std::env::var("CROP") {
            let v: Vec<f64> = c.split(',').filter_map(|x| x.parse().ok()).collect();
            let cell = f.cell();
            let px = |x: f64, y: f64| (((x - ox) / cell) as u32, ((y - oy) / cell) as u32);
            for r in &rooms {
                for k in 0..r.polygon.len() {
                    let (a, b) = (r.polygon[k], r.polygon[(k + 1) % r.polygon.len()]);
                    for t in 0..=200 {
                        let t = t as f64 / 200.0;
                        let (x, y) = px(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                        if x < w as u32 && y < h as u32 {
                            img.put_pixel(x, y, image::Rgb([230, 30, 30]));
                        }
                    }
                }
            }
            let (x0, y0) = px(v[0], v[1]);
            let (x1, y1) = px(v[2], v[3]);
            let sub = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
            img = image::imageops::resize(
                &sub,
                sub.width() * 8,
                sub.height() * 8,
                image::imageops::FilterType::Nearest,
            );
        }
        img.save(&out).expect("debug picture");
        println!("wall raster → {out}");
    }
    println!(
        "{} rooms in {:.0} ms (cell {:.1} cm, {} openings closed):",
        rooms.len(),
        t1.elapsed().as_secs_f64() * 1e3,
        f.cell() * 100.0,
        f.bridges.len()
    );
    // AT=x,y (floor m): the room there
    if let Ok(at) = std::env::var("AT") {
        let v: Vec<f64> = at.split(',').filter_map(|x| x.parse().ok()).collect();
        match f.room_at((v[0], v[1])) {
            Ok(r) => println!(
                "  at {at}: {:?} {:.2} m²{}",
                r.name,
                r.area,
                if r.hatched { " (hatched)" } else { "" }
            ),
            Err(e) => println!("  at {at}: {e:?}"),
        }
    }
    if std::env::var_os("BRIDGES").is_some() {
        for (a, b) in &f.bridges {
            println!(
                "  bridge ({:.2}, {:.2}) – ({:.2}, {:.2}), {:.2} m",
                a.0,
                a.1,
                b.0,
                b.1,
                ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
            );
        }
    }
    for r in &rooms {
        let (cx, cy) = r
            .polygon
            .iter()
            .fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        let n = r.polygon.len() as f64;
        println!(
            "  {:<18} {:>8.2} m²  stated {:>8}  {} corners, at {:.2}, {:.2}{}",
            r.name.as_deref().unwrap_or("–"),
            r.area,
            r.stated_area.map(|a| format!("{a:.2}")).unwrap_or_default(),
            r.polygon.len(),
            cx / n,
            cy / n,
            r.area_mismatch()
                .map(|d| format!("  ⚠ {:+.1} % against the stated area", d * 100.0))
                .unwrap_or_default()
        );
        for fx in &r.fixtures {
            println!(
                "      {:<10} {:.2} × {:.2} m at {:.2}, {:.2}",
                fx.kind.id(),
                fx.size.0,
                fx.size.1,
                fx.centre.0,
                fx.centre.1
            );
        }
        if std::env::var_os("CORNERS").is_some() {
            println!(
                "      {}",
                r.polygon
                    .iter()
                    .map(|p| format!("({:.3}, {:.3})", p.0, p.1))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }
}
