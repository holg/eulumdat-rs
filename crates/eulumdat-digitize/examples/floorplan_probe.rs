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
        if std::env::var_os("STATS").is_some() {
            pdf_stats(&items, f.page_count());
        }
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
    // SEGS=x0,y0,x1,y1 (drawing units): the segments inside that box
    if let Ok(b) = std::env::var("SEGS") {
        let v: Vec<f64> = b.split(',').filter_map(|x| x.parse().ok()).collect();
        let inb = |p: (f64, f64)| p.0 >= v[0] && p.0 <= v[2] && p.1 >= v[1] && p.1 <= v[3];
        for g in d.segments.iter().filter(|g| inb(g.a) && inb(g.b)) {
            println!(
                "  seg {:>8.2},{:>8.2} → {:>8.2},{:>8.2}  len {:>6.2}  w {:.2}  {}",
                g.a.0,
                g.a.1,
                g.b.0,
                g.b.1,
                ((g.b.0 - g.a.0).powi(2) + (g.b.1 - g.a.1).powi(2)).sqrt(),
                g.width,
                d.layers[g.layer].name
            );
        }
        for f in d.fills.iter() {
            if f.rings.iter().flatten().all(|p| inb(*p)) {
                println!(
                    "  fill {} rings, colour {:?}, {}",
                    f.rings.len(),
                    f.colour,
                    d.layers[f.layer].name
                );
            }
        }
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
    let mut s = FindSettings::for_drawing(&d, hidden, &[]);
    s.ignore = dims.ignore.clone();
    if let Some(g) = std::env::var("GAPS").ok().and_then(|v| v.parse().ok()) {
        s.close_gaps = g;
    }
    let t1 = Instant::now();
    let f = RoomFinder::new(&d, &pl, &s).expect("rooms");
    let rooms = f.all_rooms();
    if let Ok(out) = std::env::var("DEBUG") {
        let (w, h, wall, (ox, oy)) = f.wall_mask();
        // LEVEL=k: the walls of that level
        let at_level = std::env::var("LEVEL")
            .ok()
            .and_then(|v| v.parse().ok())
            .map(|k| f.wall_mask_at(k));
        let wall = at_level.as_deref().unwrap_or(wall);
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

/// `STATS=1`: what a PDF page draws, as numbers: fills by colour (count,
/// area, how many are wall-like: twice area / perimeter under 1 m at
/// 1:100), strokes by width (count, length), closed thin rings, the texts
/// that look like a scale or a room's area.
fn pdf_stats(items: &eulumdat_digitize::pdf::PageItems, pages: usize) {
    use std::collections::BTreeMap;
    println!(
        "page {:.0} × {:.0} pt, {} pages, {} paths, {} texts, {} pictures",
        items.width,
        items.height,
        pages,
        items.paths.len(),
        items.texts.len(),
        items.images.len()
    );
    for im in &items.images {
        let a = (im.x1 - im.x0) * (im.y1 - im.y0) / (items.width * items.height);
        println!(
            "  picture {}×{} px over {:.0} % of the page",
            im.width,
            im.height,
            a * 100.0
        );
    }
    // 1:100: 1 pt = 0.03528 m
    let m_per_pt = 0.0352778;
    let ring = |r: &[(f64, f64)]| -> (f64, f64) {
        let n = r.len();
        let mut a = 0.0;
        let mut p = 0.0;
        for i in 0..n {
            let (u, v) = (r[i], r[(i + 1) % n]);
            a += u.0 * v.1 - v.0 * u.1;
            p += ((v.0 - u.0).powi(2) + (v.1 - u.1).powi(2)).sqrt();
        }
        ((a / 2.0).abs(), p)
    };
    let mut fills: BTreeMap<String, (usize, f64, usize)> = BTreeMap::new();
    let mut strokes: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    let mut thin_closed = 0usize;
    for p in &items.paths {
        if let Some(c) = p.fill {
            let e = fills
                .entry(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
                .or_default();
            for sp in &p.subpaths {
                if sp.len() < 3 {
                    continue;
                }
                let (a, per) = ring(sp);
                e.0 += 1;
                e.1 += a * m_per_pt * m_per_pt;
                if per > 0.0 && 2.0 * a / per * m_per_pt < 1.0 {
                    e.2 += 1;
                }
            }
        }
        if let Some(c) = p.stroke {
            let e = strokes
                .entry(format!(
                    "{:.2} mm #{:02x}{:02x}{:02x}",
                    p.width * 25.4 / 72.0,
                    c[0],
                    c[1],
                    c[2]
                ))
                .or_default();
            for sp in &p.subpaths {
                e.0 += 1;
                e.1 += sp
                    .windows(2)
                    .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
                    .sum::<f64>()
                    * m_per_pt;
                if sp.len() >= 4 && sp.first() == sp.last() {
                    let (a, per) = ring(sp);
                    if per > 0.0 && 2.0 * a / per * m_per_pt < 0.8 && per * m_per_pt > 2.0 {
                        thin_closed += 1;
                    }
                }
            }
        }
    }
    println!("fills (colour: rings, m² at 1:100, wall-like):");
    let mut f: Vec<_> = fills.into_iter().collect();
    f.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (c, (n, a, w)) in f.iter().take(14) {
        println!("  {c}: {n:>6} rings {a:>10.1} m², {w:>6} wall-like");
    }
    println!("strokes (width colour: pieces, m at 1:100):");
    let mut s: Vec<_> = strokes.into_iter().collect();
    s.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (w, (n, len)) in s.iter().take(14) {
        println!("  {w:<22} {n:>7} pieces {len:>10.1} m");
    }
    println!("closed thin stroked rings (wall-like, > 2 m round): {thin_closed}");
    let scale: Vec<_> = items
        .texts
        .iter()
        .filter(|t| {
            t.text.contains("1:")
                || t.text.to_lowercase().contains("maßstab")
                || t.text.to_lowercase().contains("massstab")
        })
        .map(|t| format!("\"{}\" at {:.0},{:.0}", t.text, t.x, t.y))
        .collect();
    println!("scale-like texts: {}", scale.join(" · "));
    let areas = items
        .texts
        .iter()
        .filter(|t| t.text.contains("m²") || t.text.contains("m2") || t.text.contains("qm"))
        .count();
    println!("area-like texts: {areas}");
    // per filled path (all its rings): thickness 2A/P in metres at the
    // note's scale; wall-like = 3 cm … 1 m
    let note = {
        let d = Drawing::from_pdf_page(items);
        d.scale_note().unwrap_or(100)
    };
    let mpt = 25.4 / 72.0 / 1000.0 * note as f64;
    let mut by: BTreeMap<String, (usize, usize, f64, usize, f64)> = BTreeMap::new();
    let mut hist = [0usize; 8];
    for p in &items.paths {
        let Some(c) = p.fill else { continue };
        let rings: Vec<_> = p.subpaths.iter().filter(|r| r.len() >= 3).collect();
        if rings.is_empty() {
            continue;
        }
        let (mut a, mut per) = (0.0, 0.0);
        for r in &rings {
            let (ra, rp) = ring(r);
            a += ra;
            per += rp;
        }
        let a_m = a * mpt * mpt;
        let t = if per > 0.0 { 2.0 * a / per * mpt } else { 0.0 };
        let e = by
            .entry(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
            .or_default();
        e.0 += 1;
        e.1 += rings.len();
        if (0.03..=1.0).contains(&t) && per * mpt / 2.0 > 0.3 {
            e.3 += 1;
            e.4 += a_m;
        } else {
            e.2 += a_m;
        }
        let k = match t {
            t if t < 0.03 => 0,
            t if t < 0.1 => 1,
            t if t < 0.3 => 2,
            t if t < 0.6 => 3,
            t if t < 1.0 => 4,
            t if t < 3.0 => 5,
            t if t < 10.0 => 6,
            _ => 7,
        };
        hist[k] += 1;
    }
    println!(
        "filled paths at 1:{note} (colour: paths, rings, other m², wall-like paths, their m²):"
    );
    let mut f: Vec<_> = by.into_iter().collect();
    f.sort_by(|a, b| (b.1 .4 + b.1 .2).total_cmp(&(a.1 .4 + a.1 .2)));
    for (c, (n, r, other, w, wa)) in f.iter().take(14) {
        println!("  {c}: {n:>6} paths {r:>6} rings  other {other:>9.1} m²  wall-like {w:>6} = {wa:>8.1} m²");
    }
    println!("thickness of filled paths (<3cm, <10, <30, <60cm, <1m, <3, <10 m, more): {hist:?}");
    // white / light fills: with an outline of their own (fill + stroke) or bare (a mask)
    let (mut outlined, mut bare, mut outlined_wall, mut bare_wall) = (0, 0, 0, 0);
    for p in &items.paths {
        let Some(c) = p.fill else { continue };
        if c.iter().map(|&v| v as u32).sum::<u32>() < 3 * 235 {
            continue;
        }
        let (mut a, mut per) = (0.0, 0.0);
        for r in p.subpaths.iter().filter(|r| r.len() >= 3) {
            let (ra, rp) = ring(r);
            a += ra;
            per += rp;
        }
        let t = if per > 0.0 { 2.0 * a / per * mpt } else { 0.0 };
        let wall = (0.03..=1.0).contains(&t) && per * mpt / 2.0 > 0.3;
        let dark_stroke = p
            .stroke
            .is_some_and(|s| s.iter().map(|&v| v as u32).sum::<u32>() < 3 * 160);
        if dark_stroke {
            outlined += 1;
            outlined_wall += wall as usize;
        } else {
            bare += 1;
            bare_wall += wall as usize;
        }
    }
    println!("light fills: {outlined} with a dark outline ({outlined_wall} wall-like), {bare} bare ({bare_wall} wall-like)");
    // TEXTS=<part>: the runs that hold it (TEXTS=* all of them)
    if let Ok(part) = std::env::var("TEXTS") {
        for t in &items.texts {
            if part == "*" || t.text.contains(&part) {
                println!(
                    "  text {:>7.1},{:>7.1} size {:>5.2} width {:>6.1}: {:?}",
                    t.x, t.y, t.size, t.width, t.text
                );
            }
        }
    }
}
