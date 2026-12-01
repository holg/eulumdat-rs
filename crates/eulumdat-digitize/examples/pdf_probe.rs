//! Look into a datasheet PDF: per page the number of text runs, paths and
//! pictures, and whether a polar light-distribution diagram is found on the
//! whole page.
//!
//! cargo run -p eulumdat-digitize --features pdf --example pdf_probe -- sheet.pdf [page]

use eulumdat_digitize::chart::Rect;
use eulumdat_digitize::ldc::{candidates, frame, sample, LdcFrame};
use eulumdat_digitize::pdf::PdfFile;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("PDF path");
    let only: Option<usize> = args.next().and_then(|p| p.parse().ok());
    // optional box "x0,y0,x1,y1" (page points) instead of the whole page
    let boxed: Option<Rect> = args.next().and_then(|b| {
        let n: Vec<f64> = b.split(',').filter_map(|x| x.parse().ok()).collect();
        (n.len() == 4).then(|| Rect::new((n[0], n[1]), (n[2], n[3])))
    });
    let bytes = std::fs::read(&path).expect("read");
    let f = PdfFile::open(&bytes).expect("open");
    for i in 0..f.page_count() {
        if only.is_some_and(|p| p != i + 1) {
            continue;
        }
        let Ok(p) = f.page(i) else {
            println!("page {}: unreadable", i + 1);
            continue;
        };
        let rect = boxed.unwrap_or(Rect::new((0.0, 0.0), (p.width, p.height)));
        let fr = frame(&p.paths, &p.texts, rect);
        let kind = match &fr {
            Some(LdcFrame::Polar(pf)) => format!(
                "polar centre ({:.1}, {:.1}), {} rings, labels {:?}",
                pf.centre.0,
                pf.centre.1,
                pf.rings.len(),
                pf.labels
            ),
            Some(LdcFrame::Cartesian(c)) => format!(
                "angle axis, x numbers at {:?}, y numbers at {:?}",
                c.x_labels
                    .iter()
                    .map(|l| (l.0.round(), l.1))
                    .collect::<Vec<_>>(),
                c.y_labels
                    .iter()
                    .map(|l| (l.0.round(), l.1))
                    .collect::<Vec<_>>()
            ),
            None => "-".into(),
        };
        println!(
            "page {}: {} texts, {} paths, {} pictures; {kind}",
            i + 1,
            p.texts.len(),
            p.paths.len(),
            p.images.len()
        );
        if only.is_some() {
            for im in &p.images {
                let data = match &im.data {
                    eulumdat_digitize::pdf::ImageData::Jpeg(b) => format!("JPEG {} bytes", b.len()),
                    eulumdat_digitize::pdf::ImageData::Rgb(b) => format!("RGB {} bytes", b.len()),
                    eulumdat_digitize::pdf::ImageData::Unsupported(why) => {
                        format!("unsupported: {why}")
                    }
                };
                let mask = match &im.mask {
                    Some(eulumdat_digitize::pdf::MaskData::Gray {
                        width,
                        height,
                        data,
                    }) => format!(
                        "mask {width}×{height}, alpha {}…{}",
                        data.iter().min().unwrap_or(&0),
                        data.iter().max().unwrap_or(&0)
                    ),
                    Some(eulumdat_digitize::pdf::MaskData::Jpeg(b)) => {
                        format!("JPEG mask {} bytes", b.len())
                    }
                    None => "no mask".into(),
                };
                println!(
                    "  picture {:.0},{:.0} – {:.0},{:.0} ({}×{}), {data}, {mask}",
                    im.x0, im.y0, im.x1, im.y1, im.width, im.height
                );
            }
            if let Some(fr) = &fr {
                for c in candidates(&p.paths, rect, fr) {
                    let h = sample(&c, fr, rect);
                    let peak = h
                        .as_ref()
                        .map(|h| h.right.iter().flatten().fold(0.0f64, |a, b| a.max(*b)));
                    println!("  curve {:?}: peak {:?}", c.colour, peak);
                }
            }
            if std::env::var_os("PROBE_PATHS").is_some() {
                for (k, pa) in p.paths.iter().enumerate() {
                    let pts: usize = pa.subpaths.iter().map(Vec::len).sum();
                    let first = pa.subpaths.first().and_then(|s| s.first());
                    println!(
                        "  path {k}: stroke {:?} fill {:?} width {:.2}, {} subpaths, {pts} points, first {:?}",
                        pa.stroke,
                        pa.fill,
                        pa.width,
                        pa.subpaths.len(),
                        first
                    );
                    if std::env::var("PROBE_PATHS").as_deref() == Ok(&k.to_string()) {
                        for sp in &pa.subpaths {
                            let s: Vec<String> =
                                sp.iter().map(|(x, y)| format!("({x:.1},{y:.1})")).collect();
                            println!("    {}", s.join(" "));
                        }
                    }
                }
            }
            let words: Vec<&str> = p.texts.iter().map(|t| t.text.as_str()).collect();
            println!("  text: {}", words.join(" | "));
        }
    }
}
