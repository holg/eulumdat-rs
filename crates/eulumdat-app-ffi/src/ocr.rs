//! Text recognition natively (spike S4): PaddleOCR PP-OCRv6 tiny models
//! run by rten in Rust, the same reader as the web (`Ocr::read_large`:
//! overlapping tiles + a whole-picture pass). The app passes the folder
//! holding `det.onnx`, `rec.onnx` and `dict.txt` (bundled with the app) and
//! the picture's pixels (decoded by the system).

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use eulumdat_digitize::ocr::{Ocr, Picture};

use crate::job::{JobOutput, Work};
use crate::CandelabraError;

/// Read the text of a picture (`rgba`: width × height × 4 bytes). `text`:
/// a line with the timings and the number of lines, then one line per text
/// read (`turn` 0 / 90 / −90, confidence, the text).
#[uniffi::export]
pub fn start_text_reading(rgba: Vec<u8>, width: u32, height: u32, models_dir: String) -> Arc<Work> {
    Work::spawn(move |ctx| {
        let fail = |m: String| CandelabraError::Internal { message: m };
        ctx.set_phase("models");
        let t0 = Instant::now();
        let dir = Path::new(&models_dir);
        let read =
            |name: &str| std::fs::read(dir.join(name)).map_err(|e| fail(format!("{name}: {e}")));
        let det = read("det.onnx")?;
        let rec = read("rec.onnx")?;
        let dict = String::from_utf8(read("dict.txt")?).map_err(|e| fail(e.to_string()))?;
        let ocr = Ocr::new(det, rec, &dict).map_err(fail)?;
        let t1 = Instant::now();
        ctx.set_phase("reading");
        let picture = Picture {
            data: &rgba,
            width: width as usize,
            height: height as usize,
            channels: 4,
        };
        let lines = ocr
            .read_large(picture, |done, total| {
                ctx.set_progress(done as f32 / total.max(1) as f32);
                !ctx.cancelled()
            })
            .map_err(fail)?;
        let t2 = Instant::now();
        if ctx.cancelled() {
            return Err(CandelabraError::Cancelled);
        }
        let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
        let mut text = format!(
            "models {:.0} ms · reading {:.0} ms · {} lines · {}×{} px\n",
            ms(t0, t1),
            ms(t1, t2),
            lines.len(),
            width,
            height
        );
        for l in &lines {
            text.push_str(&format!("{:>4} {:.2} {}\n", l.turn, l.confidence, l.text));
        }
        Ok(JobOutput {
            text,
            bytes: Vec::new(),
        })
    })
}
