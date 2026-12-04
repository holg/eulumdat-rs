//! The room search scored on a local corpus of real plans (third-party
//! drawings stay out of git: the corpus file and the plans are local).
//!
//!     cargo run --release -p eulumdat-digitize --features plan --example floorplan_score -- corpus.json [part of a file name]
//!
//! `corpus.json`: `{"dir": "…", "plans": [{"file", "page", "note", "stamps":
//! [{"name", "area", "x", "y"}]}]}`; a stamp is where a room's stated area
//! is written (page points, y down). For each stamp: the room found there
//! and its area against the stated one. The plan is read, scaled and
//! searched as the floor view does it at first (no user changes).
//! `PICS=<dir>`: each plan's page picture (`pages/<stem>_p<page + 1>.png`
//! beside the corpus file) with the rooms found drawn on it.

use eulumdat_digitize::floorplan::rooms::{inside, FindSettings, RoomFinder, RoomOutline};
use eulumdat_digitize::floorplan::{Drawing, ScaleSource};
use eulumdat_digitize::pdf::PdfFile;
use serde_json::Value;
use std::time::Instant;

/// A PDF page as the floor view reads it.
fn read_page(bytes: &[u8], page: usize) -> Result<(Drawing, f64), String> {
    let f = PdfFile::open(bytes).map_err(|e| e.to_string())?;
    let items = f
        .page(page.min(f.page_count().saturating_sub(1)))
        .map_err(|e| e.to_string())?;
    let decode = |j: &[u8]| {
        image::load_from_memory(j).ok().map(|p| {
            let p = p.to_rgba8();
            let (w, h) = (p.width() as usize, p.height() as usize);
            (p.into_raw(), w, h)
        })
    };
    let (d, _) = Drawing::from_pdf_plan_page(&items, &decode);
    Ok((d, items.width))
}

/// The smallest room holding a point.
fn room_at(rooms: &[RoomOutline], q: (f64, f64)) -> Option<&RoomOutline> {
    rooms
        .iter()
        .filter(|r| inside(&r.polygon, q))
        .min_by(|a, b| a.area.total_cmp(&b.area))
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
    let corpus_path = args.next().expect("corpus.json");
    let only = args.next();
    let corpus: Value =
        serde_json::from_str(&std::fs::read_to_string(&corpus_path).expect("corpus"))
            .expect("json");
    let base = std::path::Path::new(&corpus_path)
        .parent()
        .unwrap_or(std::path::Path::new("."));
    let dir = corpus["dir"].as_str().unwrap_or(".");
    let pics = std::env::var("PICS").ok();
    println!(
        "{:<28} {:>10} {:>6} {:>6} {:>5} {:>5} {:>5} {:>5} {:>7} {:>6} {:>7}",
        "plan", "scale", "rooms", "stamps", "±5%", "±15%", "off", "none", "unstamp", "named", "ms"
    );
    let mut total = [0usize; 7];
    for p in corpus["plans"].as_array().expect("plans") {
        let file = p["file"].as_str().unwrap();
        let page = p["page"].as_u64().unwrap_or(0) as usize;
        if only.as_deref().is_some_and(|o| !file.contains(o)) {
            continue;
        }
        let label = format!("{} p{}", file.trim_end_matches(".pdf"), page + 1);
        let bytes = std::fs::read(format!("{dir}/{file}")).expect("plan file");
        let t0 = Instant::now();
        let (d, page_w) = match read_page(&bytes, page) {
            Ok(x) => x,
            Err(e) => {
                println!("{label:<28} read: {e}");
                continue;
            }
        };
        let mut look = d.first_look();
        let dims = d.dimensions();
        let mut s = FindSettings::for_drawing(&d, look.hidden.clone(), &[]);
        s.ignore = dims.ignore.clone();
        // a scale not known: the room stamps may give it
        let mut scale_by_stamps = false;
        if look.source == ScaleSource::Unknown {
            if let Some((k, _)) = RoomFinder::new(&d, &look.placement, &s)
                .ok()
                .and_then(|f| f.stamp_scale())
            {
                let rot = look.placement.rotation_deg;
                look.placement = eulumdat_digitize::floorplan::Placement::fit(
                    &d,
                    &look.hidden,
                    look.placement.metres_per_unit * k,
                    rot,
                );
                scale_by_stamps = true;
            }
        }
        let pl = &look.placement;
        let rooms = match RoomFinder::new(&d, pl, &s) {
            Ok(f) => {
                if std::env::var("DETAIL").as_deref() == Ok("2") {
                    for (name, want, areas) in f.stamp_levels() {
                        let a: Vec<String> = areas
                            .iter()
                            .map(|a| a.map_or("    –   ".into(), |a| format!("{a:8.2}")))
                            .collect();
                        println!(
                            "      levels {:<22} {want:>8.2}: {}",
                            name.unwrap_or_default(),
                            a.join(" ")
                        );
                    }
                }
                f.all_rooms()
            }
            Err(e) => {
                println!("{label:<28} rooms: {e}");
                continue;
            }
        };
        let ms = t0.elapsed().as_millis();
        let stamps = p["stamps"].as_array().cloned().unwrap_or_default();
        let (mut good, mut rough, mut off, mut none, mut named) = (0, 0, 0, 0, 0);
        let mut stamped = vec![false; rooms.len()];
        let mut lines = Vec::new();
        for st in &stamps {
            let (x, y) = (st["x"].as_f64().unwrap(), st["y"].as_f64().unwrap());
            let area = st["area"].as_f64().unwrap();
            let name = st["name"].as_str().unwrap_or("");
            let q = pl.apply((x, y));
            // the room that carries this stamp (its stated area and name: a
            // stamp beside its room points into it), else the room there
            let carried = rooms
                .iter()
                .filter(|r| {
                    r.stated_area.is_some_and(|a| (a - area).abs() < 0.006)
                        && r.name.as_deref().is_some_and(|n| same_name(n, name))
                })
                .min_by(|a, b| {
                    let d = |r: &RoomOutline| {
                        let c = eulumdat_digitize::floorplan::rooms::centroid(&r.polygon);
                        (c.0 - q.0).hypot(c.1 - q.1)
                    };
                    d(a).total_cmp(&d(b))
                });
            match carried.or_else(|| room_at(&rooms, q)) {
                Some(r) => {
                    let k = rooms.iter().position(|o| std::ptr::eq(o, r)).unwrap();
                    stamped[k] = true;
                    let d = r.area / area - 1.0;
                    let mark = if d.abs() <= 0.05 {
                        good += 1;
                        "✓"
                    } else if d.abs() <= 0.15 {
                        rough += 1;
                        "~"
                    } else {
                        off += 1;
                        "✗"
                    };
                    let nm = r.name.as_deref().unwrap_or("");
                    if same_name(nm, name) {
                        named += 1;
                    }
                    lines.push(format!(
                        "    {mark} {name:<22} {area:>8.2} m²  found {:>8.2} m² ({:+.0} %)  named {nm:?}",
                        r.area,
                        d * 100.0
                    ));
                }
                None => {
                    none += 1;
                    lines.push(format!(
                        "    – {name:<22} {area:>8.2} m²  no room there (floor {:.1}, {:.1})",
                        q.0, q.1
                    ));
                }
            }
        }
        let unstamped = stamped.iter().filter(|s| !**s).count();
        let scale = match look.source {
            ScaleSource::Note(n) => format!("1:{n}"),
            ScaleSource::Units(u) => u.to_string(),
            ScaleSource::Assumed(u) => format!("~{u}"),
            ScaleSource::Unknown if scale_by_stamps => format!(
                "st 1:{:.0}",
                pl.metres_per_unit / d.paper_mm.unwrap_or(1.0) * 1000.0
            ),
            ScaleSource::Unknown => "?".into(),
        };
        println!(
            "{label:<28} {scale:>10} {:>6} {:>6} {good:>5} {rough:>5} {off:>5} {none:>5} {unstamped:>7} {named:>6} {ms:>7}",
            rooms.len(),
            stamps.len()
        );
        if std::env::var_os("DETAIL").is_some() {
            for l in &lines {
                println!("{l}");
            }
        }
        for (t, v) in
            total
                .iter_mut()
                .zip([rooms.len(), stamps.len(), good, rough, off, none, unstamped])
        {
            *t += v;
        }
        if let Some(out) = &pics {
            let stem = file.trim_end_matches(".pdf");
            let src = base.join(format!("pages/{stem}_p{}.png", page + 1));
            let Ok(img) = image::open(&src) else {
                continue;
            };
            let mut img = img.to_rgb8();
            let k = img.width() as f64 / page_w;
            let px = |q: (f64, f64)| {
                let u = pl.invert(q);
                (u.0 * k, u.1 * k)
            };
            let put = |img: &mut image::RgbImage, x: f64, y: f64, c: [u8; 3]| {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (xi, yi) = (x as i64 + dx, y as i64 + dy);
                    if xi >= 0 && yi >= 0 && (xi as u32) < img.width() && (yi as u32) < img.height()
                    {
                        img.put_pixel(xi as u32, yi as u32, image::Rgb(c));
                    }
                }
            };
            for (r, st) in rooms.iter().zip(&stamped) {
                let c = if *st { [0, 160, 60] } else { [30, 90, 230] };
                let n = r.polygon.len();
                for i in 0..n {
                    let (a, b) = (px(r.polygon[i]), px(r.polygon[(i + 1) % n]));
                    let steps = ((b.0 - a.0).hypot(b.1 - a.1) * 2.0).ceil().max(1.0) as usize;
                    for t in 0..=steps {
                        let t = t as f64 / steps as f64;
                        put(&mut img, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, c);
                    }
                }
            }
            for st in &stamps {
                let (x, y) = (st["x"].as_f64().unwrap() * k, st["y"].as_f64().unwrap() * k);
                let q = pl.apply((st["x"].as_f64().unwrap(), st["y"].as_f64().unwrap()));
                let c = match rooms
                    .iter()
                    .find(|r| {
                        r.stated_area
                            .is_some_and(|a| (a - st["area"].as_f64().unwrap()).abs() < 0.006)
                    })
                    .or_else(|| room_at(&rooms, q))
                {
                    Some(r) if (r.area / st["area"].as_f64().unwrap() - 1.0).abs() <= 0.05 => {
                        [0, 160, 60]
                    }
                    Some(_) => [240, 140, 0],
                    None => [220, 20, 20],
                };
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        put(&mut img, x + dx as f64, y + dy as f64, c);
                    }
                }
            }
            let dst = format!("{out}/{stem}_p{}_rooms.png", page + 1);
            img.save(&dst).expect("save");
        }
    }
    println!(
        "{:<28} {:>10} {:>6} {:>6} {:>5} {:>5} {:>5} {:>5} {:>7}",
        "all", "", total[0], total[1], total[2], total[3], total[4], total[5], total[6]
    );
}
