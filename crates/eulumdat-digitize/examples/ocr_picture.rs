//! Text recognition on a picture, then the datasheet reader: every line
//! and every value found.
//!
//!     cargo run --release -p eulumdat-digitize --features ocr --example ocr_picture -- picture.jpeg [models dir]
//!
//! Models: `{det,rec}/inference.onnx` + `rec/dict.txt` (default
//! `tmp/ocr/models`).

use eulumdat_digitize::datasheet::facts;
use eulumdat_digitize::ocr::{text_runs, Ocr, Picture};

fn main() {
    let mut args = std::env::args().skip(1);
    let picture = args.next().expect("picture");
    let dir = args.next().unwrap_or_else(|| "tmp/ocr/models".into());
    let ocr = Ocr::new(
        std::fs::read(format!("{dir}/det/inference.onnx")).expect("det"),
        std::fs::read(format!("{dir}/rec/inference.onnx")).expect("rec"),
        &std::fs::read_to_string(format!("{dir}/rec/dict.txt")).expect("dict"),
    )
    .expect("models");
    let img = image::open(&picture).expect("picture").to_rgba8();
    let lines = ocr
        .read(Picture {
            data: img.as_raw(),
            width: img.width() as usize,
            height: img.height() as usize,
            channels: 4,
        })
        .expect("read");
    for l in &lines {
        println!(
            "[{:>4.0},{:>4.0} – {:>4.0},{:>4.0}] {:.2}  {}{}",
            l.x0,
            l.y0,
            l.x1,
            l.y1,
            l.confidence,
            l.text,
            if l.turn != 0 {
                format!("  (turned {}°)", l.turn)
            } else {
                String::new()
            }
        );
    }
    // AXIS=x0,y0,x1,y1: the x-axis labels of the chart in that box
    if let Ok(b) = std::env::var("AXIS") {
        let v: Vec<usize> = b
            .split(',')
            .map(|n| n.parse().expect("AXIS=x0,y0,x1,y1"))
            .collect();
        let crop = image::imageops::crop_imm(
            &img,
            v[0] as u32,
            v[1] as u32,
            (v[2] - v[0]) as u32,
            (v[3] - v[1]) as u32,
        )
        .to_image();
        let pic = Picture {
            data: crop.as_raw(),
            width: crop.width() as usize,
            height: crop.height() as usize,
            channels: 4,
        };
        let refimg = eulumdat_digitize::ImageRef {
            width: pic.width,
            height: pic.height,
            channels: 4,
            data: pic.data,
        };
        let scale = eulumdat_digitize::x_scale(refimg, &Default::default()).expect("x scale");
        println!(
            "positions {:?} (from labels: {})",
            scale.positions, scale.from_labels
        );
        let mut texts = Vec::new();
        for l in &scale.labels {
            let (t, c) = ocr
                .read_number(pic, (l.x0 as f32, l.y0 as f32, l.x1 as f32, l.y1 as f32))
                .expect("read");
            println!(
                "  label {:>5.1}–{:>5.1} × {:>5.1}–{:>5.1}: {t:?} {c:.2}",
                l.x0, l.x1, l.y0, l.y1
            );
            texts.push(Some(t));
        }
        println!(
            "ticks: {:?}",
            eulumdat_digitize::ticks_from_labels(&scale, &texts)
        );
    }
    println!("\n--- values ---");
    for f in facts(&[(0, text_runs(&lines))], &[]) {
        println!(
            "{:<12} {:>12} {:<5} {}  « {} »",
            f.field.key(),
            f.value.text(),
            f.field.unit(),
            f.context,
            f.source
        );
    }
}
