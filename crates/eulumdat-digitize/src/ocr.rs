//! Text in pictures (feature `ocr`): datasheets and test reports that come
//! only as images ("many Chinese providers only offer images like this").
//!
//! PaddleOCR's PP-OCRv6 tiny models (Apache-2.0; detection 1.8 MB,
//! recognition 4.5 MB with 6 904 characters: Latin with accents, CJK,
//! symbols; the ONNX conversion pdf2typst ships, one set for both projects:
//! `scripts/fetch-ocr-models.py`) run with rten (pure Rust, WebAssembly with
//! SIMD). The models are not part of the crate: the caller passes their
//! bytes and the recognition dictionary (one entry per line).
//!
//! Detection: the picture at 960 px on its long side (sides multiples of
//! 32, BGR, ImageNet mean / std), probability > 0.3, connected regions
//! with a mean ≥ 0.6, grown by the DB "unclip" ratio 1.5 (the settings of
//! PP-OCRv5's model card; v6 tiny's own, 0.2 / 0.4 / 1.4, read 100 instead
//! of 94 of 189 room stamps on scanned plans but found 43 instead of 45
//! rooms within 5 %: kept). Recognition:
//! each box at 48 px height (±1 normalised), greedy CTC (0 = blank, one
//! past the dictionary = space). Lines below 0.5 confidence (pictures read
//! as text) are dropped. A box much taller than wide is read turned a
//! quarter both ways, the surer reading kept (dimensions along a vertical
//! dimension line, written bottom to top). [`fix_ocr`](crate::ocr::fix_ocr)
//! corrects the slips that matter for datasheet values ("lm" read as "Im",
//! "|m", "1m").

use crate::pdf::TextRun;
use rten::Model;
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;

/// The error of a reading that was told to stop ([`Ocr::read_with`]).
pub const STOPPED: &str = "stopped";

/// One recognised line: its text, mean confidence and box (pixels of the
/// picture passed in).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub confidence: f32,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// How the text is turned on the picture: 0 = upright, 90 = a quarter
    /// counter-clockwise (read bottom to top), −90 = clockwise.
    pub turn: i32,
}

/// How a box is turned before recognition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Upright,
    /// The text reads bottom to top (its top points left).
    Ccw,
    /// The text reads top to bottom (its top points right).
    Cw,
}

/// The two models and the dictionary.
pub struct Ocr {
    det: Model,
    rec: Model,
    dict: Vec<String>,
}

/// A picture: 8-bit RGB or RGBA rows.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub data: &'a [u8],
    pub width: usize,
    pub height: usize,
    /// 3 (RGB) or 4 (RGBA; alpha composited over white).
    pub channels: usize,
}

impl Picture<'_> {
    /// RGB at an integer pixel (clamped to the picture).
    fn rgb(&self, x: usize, y: usize) -> [f32; 3] {
        let (x, y) = (x.min(self.width - 1), y.min(self.height - 1));
        let i = (y * self.width + x) * self.channels;
        let c = [
            self.data[i] as f32,
            self.data[i + 1] as f32,
            self.data[i + 2] as f32,
        ];
        if self.channels == 4 {
            let a = self.data[i + 3] as f32 / 255.0;
            c.map(|v| v * a + 255.0 * (1.0 - a))
        } else {
            c
        }
    }

    /// Bilinear sample at a fractional position (pixel centres at +0.5).
    fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let (fx, fy) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let (a, b, c, d) = (
            self.rgb(x0, y0),
            self.rgb(x0 + 1, y0),
            self.rgb(x0, y0 + 1),
            self.rgb(x0 + 1, y0 + 1),
        );
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bottom = c[k] + (d[k] - c[k]) * tx;
            top + (bottom - top) * ty
        })
    }
}

/// The region `(x0, y0)–(x1, y1)` of the picture scaled to `w` × `h`, as a
/// BGR tensor normalised `(v / 255 − mean) / std`.
#[allow(clippy::too_many_arguments)]
fn region_tensor(
    p: &Picture<'_>,
    b: (f32, f32, f32, f32),
    w: usize,
    h: usize,
    mean: [f32; 3],
    std: [f32; 3],
) -> NdTensor<f32, 4> {
    turned_tensor(p, b, Turn::Upright, w, h, mean, std)
}

/// [`region_tensor`] of a region turned upright first (`w` × `h` = the
/// upright size).
#[allow(clippy::too_many_arguments)]
fn turned_tensor(
    p: &Picture<'_>,
    (x0, y0, x1, y1): (f32, f32, f32, f32),
    turn: Turn,
    w: usize,
    h: usize,
    mean: [f32; 3],
    std: [f32; 3],
) -> NdTensor<f32, 4> {
    let mut t = NdTensor::zeros([1, 3, h, w]);
    // the upright text's x runs along the box's long side
    let (along, across) = match turn {
        Turn::Upright => (x1 - x0, y1 - y0),
        _ => (y1 - y0, x1 - x0),
    };
    let (sa, sc) = (along / w as f32, across / h as f32);
    for y in 0..h {
        for x in 0..w {
            let (a, c) = ((x as f32 + 0.5) * sa, (y as f32 + 0.5) * sc);
            let (px, py) = match turn {
                Turn::Upright => (x0 + a, y0 + c),
                // top of the letters to the left: reading goes up
                Turn::Ccw => (x0 + c, y1 - a),
                // top of the letters to the right: reading goes down
                Turn::Cw => (x1 - c, y0 + a),
            };
            let rgb = p.sample(px, py);
            // BGR: channel 0 = blue
            let bgr = [rgb[2], rgb[1], rgb[0]];
            for c in 0..3 {
                t[[0, c, y, x]] = (bgr[c] / 255.0 - mean[c]) / std[c];
            }
        }
    }
    t
}

/// Reading order: a box joins the line whose first box spans its centre;
/// lines top to bottom, each left to right.
fn reading_order(mut boxes: Vec<(f32, f32, f32, f32)>) -> Vec<(f32, f32, f32, f32)> {
    boxes.sort_by(|a, b| (a.1 + a.3).total_cmp(&(b.1 + b.3)));
    let mut lines: Vec<Vec<(f32, f32, f32, f32)>> = Vec::new();
    for b in boxes {
        let yc = (b.1 + b.3) / 2.0;
        match lines.last_mut() {
            Some(l) if yc >= l[0].1 && yc <= l[0].3 => l.push(b),
            _ => lines.push(vec![b]),
        }
    }
    lines
        .into_iter()
        .flat_map(|mut l| {
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            l
        })
        .collect()
}

/// The shared area of two boxes over the smaller one's.
fn overlap(a: &(f32, f32, f32, f32), b: &(f32, f32, f32, f32)) -> f32 {
    let w = (a.2.min(b.2) - a.0.max(b.0)).max(0.0);
    let h = (a.3.min(b.3) - a.1.max(b.1)).max(0.0);
    let small = ((a.2 - a.0) * (a.3 - a.1)).min((b.2 - b.0) * (b.3 - b.1));
    if small <= 0.0 {
        0.0
    } else {
        w * h / small
    }
}

impl Ocr {
    /// Load the detection and recognition models (ONNX bytes) and the
    /// dictionary text.
    pub fn new(det: Vec<u8>, rec: Vec<u8>, dict: &str) -> Result<Self, String> {
        let det = Model::load(det).map_err(|e| format!("detection model: {e}"))?;
        let rec = Model::load(rec).map_err(|e| format!("recognition model: {e}"))?;
        let dict: Vec<String> = dict.lines().map(str::to_string).collect();
        if dict.len() < 100 {
            return Err(format!("dictionary has {} entries", dict.len()));
        }
        Ok(Self { det, rec, dict })
    }

    /// Text boxes of a picture, in reading order (lines top to bottom, each
    /// left to right).
    fn detect(&self, p: &Picture<'_>) -> Result<Vec<(f32, f32, f32, f32)>, String> {
        let (w, h) = (p.width as f32, p.height as f32);
        let boxes = self.detect_in(p, (0.0, 0.0, w, h), 960.0 / w.max(h))?;
        Ok(reading_order(boxes))
    }

    /// Text boxes in one region of the picture, detected at `scale` ×
    /// its pixels; boxes in picture pixels.
    fn detect_in(
        &self,
        p: &Picture<'_>,
        (ox, oy, ex, ey): (f32, f32, f32, f32),
        scale: f32,
    ) -> Result<Vec<(f32, f32, f32, f32)>, String> {
        let (w, h) = (ex - ox, ey - oy);
        let rw = ((w * scale / 32.0).round() as usize).max(1) * 32;
        let rh = ((h * scale / 32.0).round() as usize).max(1) * 32;
        let input = region_tensor(
            p,
            (ox, oy, ex, ey),
            rw,
            rh,
            [0.485, 0.456, 0.406],
            [0.229, 0.224, 0.225],
        );
        let out = self
            .det
            .run_one(input.view().into(), None)
            .map_err(|e| format!("detection: {e}"))?;
        let prob: NdTensor<f32, 4> = out
            .try_into()
            .map_err(|e| format!("detection output: {e:?}"))?;
        let (ph, pw) = (prob.size(2), prob.size(3));
        let on: Vec<bool> = (0..ph * pw)
            .map(|i| prob[[0, 0, i / pw, i % pw]] > 0.3)
            .collect();
        let mut seen = vec![false; ph * pw];
        let mut boxes = Vec::new();
        let (sx, sy) = (w / rw as f32, h / rh as f32);
        for start in 0..ph * pw {
            if !on[start] || seen[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let (mut bx0, mut by0, mut bx1, mut by1) = (usize::MAX, usize::MAX, 0, 0);
            let (mut sum, mut n) = (0.0f32, 0usize);
            while let Some(i) = stack.pop() {
                let (y, x) = (i / pw, i % pw);
                bx0 = bx0.min(x);
                bx1 = bx1.max(x);
                by0 = by0.min(y);
                by1 = by1.max(y);
                sum += prob[[0, 0, y, x]];
                n += 1;
                for dy in -1i64..=1 {
                    for dx in -1i64..=1 {
                        let (ny, nx) = (y as i64 + dy, x as i64 + dx);
                        if ny < 0 || nx < 0 || ny >= ph as i64 || nx >= pw as i64 {
                            continue;
                        }
                        let j = ny as usize * pw + nx as usize;
                        if on[j] && !seen[j] {
                            seen[j] = true;
                            stack.push(j);
                        }
                    }
                }
            }
            if n < 6 || sum / (n as f32) < 0.6 {
                continue;
            }
            // DB unclip: grow by area × 1.5 / perimeter
            let (bw, bh) = ((bx1 - bx0 + 1) as f32, (by1 - by0 + 1) as f32);
            let d = bw * bh * 1.5 / (2.0 * (bw + bh));
            boxes.push((
                ox + ((bx0 as f32 - d) * sx).max(0.0),
                oy + ((by0 as f32 - d) * sy).max(0.0),
                ox + ((bx1 as f32 + 1.0 + d) * sx).min(w),
                oy + ((by1 as f32 + 1.0 + d) * sy).min(h),
            ));
        }
        Ok(boxes)
    }

    /// Every line of text in a large picture (a scanned plan): detected in
    /// overlapping tiles at their own pixels (the whole at 960 px would
    /// shrink its text out of sight), boxes found twice in an overlap kept
    /// once; then the whole picture at 960 px for large text and texts
    /// longer than a tile (its box replaces a tile's smaller one, unless it
    /// swallowed several). Small pictures are read as by [`Ocr::read_with`].
    /// `progress` gets (steps done, steps): a fifth of the steps for finding
    /// the boxes, the rest one per box read; it answers whether to go on
    /// (false: the reading stops with [`STOPPED`]).
    pub fn read_large(
        &self,
        p: Picture<'_>,
        mut progress: impl FnMut(usize, usize) -> bool,
    ) -> Result<Vec<Line>, String> {
        const TILE: f32 = 1280.0;
        const OVERLAP: f32 = 160.0;
        // (the steps: 200 of them for the boxes, 800 for reading them)
        const STEPS: usize = 1000;
        const FINDING: usize = STEPS / 5;
        let (w, h) = (p.width as f32, p.height as f32);
        if w.max(h) <= 1.5 * TILE {
            return self.read_with(p, progress);
        }
        let step = TILE - OVERLAP;
        let (nx, ny) = (
            ((w - OVERLAP) / step).ceil().max(1.0) as usize,
            ((h - OVERLAP) / step).ceil().max(1.0) as usize,
        );
        let mut boxes: Vec<(f32, f32, f32, f32)> = Vec::new();
        for j in 0..ny {
            for i in 0..nx {
                let (x0, y0) = (i as f32 * step, j as f32 * step);
                let region = (x0, y0, (x0 + TILE).min(w), (y0 + TILE).min(h));
                for b in self.detect_in(&p, region, 1.0)? {
                    // a box cut by the tile's inner edge comes whole from the
                    // neighbour: keep the larger of two that overlap
                    let area = (b.2 - b.0) * (b.3 - b.1);
                    match boxes.iter_mut().find(|o| overlap(o, &b) > 0.3) {
                        Some(o) => {
                            if area > (o.2 - o.0) * (o.3 - o.1) {
                                *o = b;
                            }
                        }
                        None => boxes.push(b),
                    }
                }
                if !progress((j * nx + i + 1) * FINDING / (nx * ny + 1), STEPS) {
                    return Err(STOPPED.into());
                }
            }
        }
        for b in self.detect_in(&p, (0.0, 0.0, w, h), 960.0 / w.max(h))? {
            let hits: Vec<usize> = (0..boxes.len())
                .filter(|&k| overlap(&boxes[k], &b) > 0.3)
                .collect();
            match hits.as_slice() {
                [] => boxes.push(b),
                [k] => {
                    let o = boxes[*k];
                    if (b.2 - b.0) * (b.3 - b.1) > (o.2 - o.0) * (o.3 - o.1) {
                        boxes[*k] = b;
                    }
                }
                // it merged several lines or words the tiles kept apart
                _ => {}
            }
        }
        if !progress(FINDING, STEPS) {
            return Err(STOPPED.into());
        }
        self.recognise_each(&p, reading_order(boxes), &mut |done, of| {
            progress(FINDING + done * (STEPS - FINDING) / of.max(1), STEPS)
        })
    }

    /// The text of one box and its mean confidence.
    fn recognise(&self, p: &Picture<'_>, b: (f32, f32, f32, f32)) -> Result<(String, f32), String> {
        self.recognise_with(p, b, |_| true)
    }

    /// `recognise` choosing only among the classes `allowed` passes (by
    /// dictionary entry; blank always allowed).
    fn recognise_with(
        &self,
        p: &Picture<'_>,
        b: (f32, f32, f32, f32),
        allowed: impl Fn(&str) -> bool,
    ) -> Result<(String, f32), String> {
        self.recognise_turned(p, b, Turn::Upright, allowed)
    }

    /// `recognise_with` of a box turned upright first.
    fn recognise_turned(
        &self,
        p: &Picture<'_>,
        b: (f32, f32, f32, f32),
        turn: Turn,
        allowed: impl Fn(&str) -> bool,
    ) -> Result<(String, f32), String> {
        let (mut bw, mut bh) = ((b.2 - b.0).max(1.0), (b.3 - b.1).max(1.0));
        if turn != Turn::Upright {
            std::mem::swap(&mut bw, &mut bh);
        }
        let width = ((48.0 * bw / bh).ceil() as usize).clamp(8, 3200);
        let input = turned_tensor(p, b, turn, width, 48, [0.5; 3], [0.5; 3]);
        let out = self
            .rec
            .run_one(input.view().into(), None)
            .map_err(|e| format!("recognition: {e}"))?;
        let probs: NdTensor<f32, 3> = out
            .try_into()
            .map_err(|e| format!("recognition output: {e:?}"))?;
        let (steps, classes) = (probs.size(1), probs.size(2));
        let mut text = String::new();
        let (mut conf, mut kept, mut last) = (0.0f32, 0usize, 0usize);
        for t in 0..steps {
            let (mut best, mut p_best) = (0usize, f32::MIN);
            for c in 0..classes {
                let v = probs[[0, t, c]];
                // (one past the dictionary = space)
                if c > 0 && !allowed(self.dict.get(c - 1).map_or(" ", String::as_str)) {
                    continue;
                }
                if v > p_best {
                    p_best = v;
                    best = c;
                }
            }
            if best != 0 && best != last {
                match self.dict.get(best - 1) {
                    Some(s) => text.push_str(s),
                    None => text.push(' '),
                }
                conf += p_best;
                kept += 1;
            }
            last = best;
        }
        Ok((text, if kept > 0 { conf / kept as f32 } else { 0.0 }))
    }

    /// The number in a small box of the picture (an axis label: the box
    /// around its glyphs, as `XScale::labels` gives it): the box with a
    /// margin of half its height (as detection boxes have), read choosing
    /// only digits, points, commas, minus signs and the degree and percent
    /// signs. Small digits are misread less when letters cannot be chosen
    /// ("845" was "Mis"); a degree sign that cannot be chosen is read as a
    /// zero ("90°" as "900").
    pub fn read_number(
        &self,
        p: Picture<'_>,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
    ) -> Result<(String, f32), String> {
        let m = 0.5 * (y1 - y0).max(1.0);
        let b = (
            (x0 - m).max(0.0),
            (y0 - m).max(0.0),
            (x1 + m).min(p.width as f32),
            (y1 + m).min(p.height as f32),
        );
        self.recognise_with(&p, b, |e| {
            matches!(
                e,
                "0" | "1"
                    | "2"
                    | "3"
                    | "4"
                    | "5"
                    | "6"
                    | "7"
                    | "8"
                    | "9"
                    | "."
                    | ","
                    | "-"
                    | "−"
                    | "°"
                    | "%"
            )
        })
    }

    /// The number in a small box read several times: in the box of
    /// [`Ocr::read_number`] first, then with margins of 0.15, 0.3 and 0.75
    /// of its height (tiny digits read differently in each; the even steps
    /// of an axis choose among them: `ticks_from_readings`). Each text once,
    /// empty readings left out.
    pub fn read_number_all(
        &self,
        p: Picture<'_>,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
    ) -> Result<Vec<(String, f32)>, String> {
        let h = (y1 - y0).max(1.0);
        let mut out: Vec<(String, f32)> = Vec::new();
        for r in [0.5f32, 0.15, 0.3, 0.75] {
            // read_number adds half the height it is given: give it the box
            // that ends up with a margin of r × h
            let d = (r - 0.5) * h / 2.0;
            let (t, c) = self.read_number(p, (x0 - d, y0 - d, x1 + d, y1 + d))?;
            if !t.is_empty() && !out.iter().any(|(o, _)| *o == t) {
                out.push((t, c));
            }
        }
        Ok(out)
    }

    /// Every line of text in a picture.
    pub fn read(&self, p: Picture<'_>) -> Result<Vec<Line>, String> {
        self.read_with(p, |_, _| true)
    }

    /// As [`Ocr::read`], telling how far it is: `step` gets (boxes read,
    /// boxes found), first with (0, n) when the text boxes are found (about
    /// a tenth of the work), then after each box. When it answers false the
    /// reading stops with the error [`STOPPED`].
    pub fn read_with(
        &self,
        p: Picture<'_>,
        mut step: impl FnMut(usize, usize) -> bool,
    ) -> Result<Vec<Line>, String> {
        if p.width < 8 || p.height < 8 || p.data.len() < p.width * p.height * p.channels {
            return Err("picture too small".into());
        }
        let boxes = self.detect(&p)?;
        self.recognise_each(&p, boxes, &mut step)
    }

    /// The text of each box (turned ones read turned), unsure ones left out;
    /// `step` as for [`Ocr::read_with`].
    fn recognise_each(
        &self,
        p: &Picture<'_>,
        boxes: Vec<(f32, f32, f32, f32)>,
        step: &mut dyn FnMut(usize, usize) -> bool,
    ) -> Result<Vec<Line>, String> {
        let p = *p;
        let mut out = Vec::new();
        let n = boxes.len();
        if !step(0, n) {
            return Err(STOPPED.into());
        }
        for (i, b) in boxes.into_iter().enumerate() {
            if i > 0 && !step(i, n) {
                return Err(STOPPED.into());
            }
            let (bw, bh) = (b.2 - b.0, b.3 - b.1);
            let (mut text, mut confidence) = self.recognise(&p, b)?;
            let mut turn = 0;
            // a tall box: text turned a quarter (the surer way round)
            if bh > 1.5 * bw {
                for (t, deg) in [(Turn::Ccw, 90), (Turn::Cw, -90)] {
                    let (tt, c) = self.recognise_turned(&p, b, t, |_| true)?;
                    if c > confidence && !tt.trim().is_empty() {
                        (text, confidence, turn) = (tt, c, deg);
                    }
                }
            }
            if confidence < 0.5 || text.trim().is_empty() {
                continue;
            }
            out.push(Line {
                text,
                confidence,
                x0: b.0,
                y0: b.1,
                x1: b.2,
                y1: b.3,
                turn,
            });
        }
        Ok(out)
    }
}

/// OCR's slips in datasheet values: "lm" read as "Im", "|m", "lm" glued to
/// the number, or "1m" ("351m" = 35 lm, "130 1m" = 130 lm, "36.181m/W" =
/// 36.18 lm/W). For recognised text only, never a PDF's own text.
pub fn fix_ocr(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut out = String::new();
    let after_number = |k: usize| -> bool {
        (k >= 1 && c[k - 1].is_ascii_digit())
            || (k >= 2 && c[k - 1] == ' ' && c[k - 2].is_ascii_digit())
    };
    // the unit ends there: no Latin letter follows (a Chinese label may),
    // or the W of lm/W
    let unit_end = |k: usize| -> bool {
        c.get(k)
            .is_none_or(|n| !n.is_ascii_alphabetic() || *n == 'W')
    };
    let mut i = 0;
    while i < c.len() {
        if i + 1 < c.len()
            && matches!(c[i], 'I' | '|' | 'l' | '1')
            && c[i + 1] == 'm'
            && after_number(i)
            && unit_end(i + 2)
        {
            out.push_str(if c[i - 1] == ' ' { "lm" } else { " lm" });
            i += 2;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// Recognised lines as text runs for [`crate::datasheet::facts`]:
/// corrected, baseline at the box's lower fifth, size four fifths of its
/// height.
pub fn text_runs(lines: &[Line]) -> Vec<TextRun> {
    lines
        .iter()
        .map(|l| {
            let h = (l.y1 - l.y0) as f64;
            TextRun {
                text: fix_ocr(&l.text),
                x: l.x0 as f64,
                y: l.y1 as f64 - 0.2 * h,
                size: 0.8 * h,
                width: (l.x1 - l.x0) as f64,
                turn: 0,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_slips_in_values() {
        assert_eq!(fix_ocr("130Im"), "130 lm");
        assert_eq!(fix_ocr("130 1m"), "130 lm");
        assert_eq!(fix_ocr("351m"), "35 lm");
        assert_eq!(
            fix_ocr("光通量500.51m光效：36.181m/辐射"),
            "光通量500.5 lm光效：36.18 lm/辐射"
        );
        assert_eq!(fix_ocr("36.181m/W"), "36.18 lm/W");
        assert_eq!(fix_ocr("306lm"), "306 lm");
        // words stay words
        assert_eq!(fix_ocr("Image 12 Imprint"), "Image 12 Imprint");
        assert_eq!(fix_ocr("Kabel 1m"), "Kabel 1m");
        assert_eq!(fix_ocr("12 1mm"), "12 1mm");
    }
}
