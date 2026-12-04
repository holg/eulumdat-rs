//! A spectrum chart on a PDF page: the user draws a box around it (axis
//! numbers included); the numbers calibrate the axes, the curves are offered
//! by colour (vector paths, or pixels of an embedded image), the chosen one
//! is sampled on a 1 nm grid and normalised to a peak of 1.
//!
//! Page coordinates as in [`crate::pdf`]: points, origin top-left, y down.

/// An axis-aligned box on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    /// From two corners in any order.
    pub fn new(a: (f64, f64), b: (f64, f64)) -> Self {
        Self {
            x0: a.0.min(b.0),
            y0: a.1.min(b.1),
            x1: a.0.max(b.0),
            y1: a.1.max(b.1),
        }
    }

    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

/// A linear axis: `value = a * position + b`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub a: f64,
    pub b: f64,
}

impl Axis {
    pub fn value(&self, pos: f64) -> f64 {
        self.a * pos + self.b
    }

    pub fn position(&self, value: f64) -> f64 {
        (value - self.b) / self.a
    }

    /// Least squares through `(position, value)` pairs; `None` for fewer than
    /// two distinct positions.
    pub fn fit(points: &[(f64, f64)]) -> Option<(Axis, f64)> {
        let n = points.len() as f64;
        if points.len() < 2 {
            return None;
        }
        let (sx, sy) = points
            .iter()
            .fold((0.0, 0.0), |(a, b), p| (a + p.0, b + p.1));
        let (mx, my) = (sx / n, sy / n);
        let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
        if sxx < 1e-9 {
            return None;
        }
        let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let a = sxy / sxx;
        let axis = Axis { a, b: my - a * mx };
        let worst = points
            .iter()
            .map(|p| (axis.value(p.0) - p.1).abs())
            .fold(0.0, f64::max);
        Some((axis, worst))
    }
}

/// The axes of a chart as found from its numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    /// Wavelength (nm) from the page x.
    pub x: Axis,
    /// Value from the page y, when the y numbers were read.
    pub y: Option<Axis>,
    /// The labels used: `(page position, value)`.
    pub x_labels: Vec<(f64, f64)>,
    pub y_labels: Vec<(f64, f64)>,
    /// Largest misfit of an x label, nm.
    pub x_residual: f64,
}

/// A number in a label: "450", "0.5", "50 %", "1,0" (decimal comma),
/// "450nm". `None` for anything else.
pub fn label_number(text: &str) -> Option<f64> {
    let t = text.trim().replace('\u{2212}', "-");
    let t = t
        .trim_end_matches("nm")
        .trim_end_matches('%')
        .trim_end_matches('°')
        .trim();
    if t.is_empty() || t.len() > 8 {
        return None;
    }
    let t = t.replace(',', ".");
    let t = t.trim_end_matches('.');
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Calibrate from the text runs inside `rect` (the numbers of the axes).
/// x: the lowest row of at least three increasing numbers between 100 and
/// 3000 that fits a straight line within 1.5 % of its span; y: the column
/// of at least three numbers left of the plot, values rising upwards.
pub fn calibrate(texts: &[crate::pdf::TextRun], rect: Rect) -> Option<Calibration> {
    calibrate_range(texts, rect, 100.0..=3000.0)
}

/// [`calibrate`] for an angle axis (degrees, −180…360): intensity charts
/// over the angle.
pub fn calibrate_angles(texts: &[crate::pdf::TextRun], rect: Rect) -> Option<Calibration> {
    calibrate_range(texts, rect, -180.0..=360.0)
}

/// [`calibrate`] with the plausible range of the x numbers.
pub fn calibrate_range(
    texts: &[crate::pdf::TextRun],
    rect: Rect,
    x_range: std::ops::RangeInclusive<f64>,
) -> Option<Calibration> {
    /// A number on the page: centre, value, font size, right edge.
    #[derive(Clone, Copy)]
    struct Num {
        x: f64,
        y: f64,
        value: f64,
        size: f64,
        right: f64,
    }
    /// The best row / column so far: its key position, axis, labels.
    struct Best {
        at: f64,
        axis: Axis,
        labels: Vec<(f64, f64)>,
        residual: f64,
    }
    let nums: Vec<Num> = texts
        .iter()
        .filter_map(|t| {
            let value = label_number(&t.text)?;
            let (x, y) = t.centre();
            rect.contains(x, y).then_some(Num {
                x,
                y,
                value,
                size: t.size,
                right: t.x + t.width,
            })
        })
        .collect();

    // rows: similar y
    let mut rows: Vec<Vec<Num>> = Vec::new();
    for n in &nums {
        match rows
            .iter_mut()
            .find(|r| (r[0].y - n.y).abs() < 0.5 * r[0].size.max(n.size))
        {
            Some(r) => r.push(*n),
            None => rows.push(vec![*n]),
        }
    }
    let mut best_x: Option<Best> = None;
    for mut r in rows {
        r.sort_by(|a, b| a.x.total_cmp(&b.x));
        r.dedup_by(|a, b| (a.x - b.x).abs() < 1e-6);
        if r.len() < 3 {
            continue;
        }
        let increasing = r.windows(2).all(|w| w[1].value > w[0].value);
        let plausible = r.iter().all(|n| x_range.contains(&n.value));
        if !increasing || !plausible {
            continue;
        }
        let pts: Vec<(f64, f64)> = r.iter().map(|n| (n.x, n.value)).collect();
        let Some((axis, resid)) = Axis::fit(&pts) else {
            continue;
        };
        let span = r[r.len() - 1].value - r[0].value;
        if axis.a <= 0.0 || resid > 0.015 * span {
            continue;
        }
        let y = r[0].y;
        // the lowest qualifying row (axis numbers sit under the plot)
        if best_x.as_ref().map(|b| y > b.at).unwrap_or(true) {
            best_x = Some(Best {
                at: y,
                axis,
                labels: pts,
                residual: resid,
            });
        }
    }
    let best_x = best_x?;

    // columns: similar right edge (numbers are right-aligned), above the x row
    let mut cols: Vec<Vec<Num>> = Vec::new();
    for n in nums.iter().filter(|n| n.y < best_x.at - 0.3 * n.size) {
        match cols
            .iter_mut()
            .find(|c| (c[0].right - n.right).abs() < 0.6 * c[0].size.max(n.size))
        {
            Some(c) => c.push(*n),
            None => cols.push(vec![*n]),
        }
    }
    let mut best_y: Option<Best> = None;
    for mut c in cols {
        c.sort_by(|a, b| b.y.total_cmp(&a.y)); // bottom first
        if c.len() < 3 {
            continue;
        }
        if !c.windows(2).all(|w| w[1].value > w[0].value) {
            continue;
        }
        let pts: Vec<(f64, f64)> = c.iter().map(|n| (n.y, n.value)).collect();
        let Some((axis, resid)) = Axis::fit(&pts) else {
            continue;
        };
        let span = c[c.len() - 1].value - c[0].value;
        if axis.a >= 0.0 || resid > 0.03 * span.abs() {
            continue;
        }
        // the leftmost qualifying column
        let x_pos = c[0].right;
        if best_y.as_ref().map(|b| x_pos < b.at).unwrap_or(true) {
            best_y = Some(Best {
                at: x_pos,
                axis,
                labels: pts,
                residual: resid,
            });
        }
    }
    Some(Calibration {
        x: best_x.axis,
        y: best_y.as_ref().map(|b| b.axis),
        x_labels: best_x.labels,
        y_labels: best_y.map(|b| b.labels).unwrap_or_default(),
        x_residual: best_x.residual,
    })
}

/// Where a candidate curve comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveSource {
    /// Polylines of vector paths (page coordinates).
    Vector(Vec<Vec<(f64, f64)>>),
    /// Pixels of this colour in image `index` of the page.
    Raster { image: usize },
}

/// A curve the user can choose.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub colour: [u8; 3],
    pub source: CurveSource,
    /// Share of the box width the curve covers (0–1).
    pub coverage: f64,
    /// Pixels or path points behind it (ordering).
    pub weight: f64,
}

fn grayish(c: [u8; 3]) -> bool {
    let max = *c.iter().max().unwrap() as i32;
    let min = *c.iter().min().unwrap() as i32;
    max - min < 24
}

/// Vector curves inside `rect`: stroked (or filled) paths grouped by colour,
/// with enough sloped segments to be a curve rather than axes, ticks or grid
/// lines. A colour with at least 5 sloped segments counts.
pub fn vector_candidates(paths: &[crate::pdf::PathItem], rect: Rect) -> Vec<Candidate> {
    /// One colour: its polylines and how many sloped segments they have.
    type Group = ([u8; 3], Vec<Vec<(f64, f64)>>, usize);
    let mut groups: Vec<Group> = Vec::new();
    for p in paths {
        let colour = match (p.stroke, p.fill) {
            (Some(c), _) => c,
            (None, Some(c)) => c,
            _ => continue,
        };
        for sp in &p.subpaths {
            let inside: Vec<(f64, f64)> = sp
                .iter()
                .copied()
                .filter(|(x, y)| rect.contains(*x, *y))
                .collect();
            if inside.len() < 2 {
                continue;
            }
            // a short flat piece is a legend key or a tick, not part of a
            // curve (it would win "the topmost point" where it sits)
            let (x_lo, x_hi, y_lo, y_hi) = inside
                .iter()
                .fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |a, p| {
                    (a.0.min(p.0), a.1.max(p.0), a.2.min(p.1), a.3.max(p.1))
                });
            if inside.len() <= 3 && y_hi - y_lo < 1.0 && x_hi - x_lo < 0.15 * rect.width() {
                continue;
            }
            let sloped = inside
                .windows(2)
                .filter(|w| {
                    let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                    dx.abs() > 1e-3 && dy.abs() > 1e-3
                })
                .count();
            match groups.iter_mut().find(|g| g.0 == colour) {
                Some(g) => {
                    g.1.push(inside);
                    g.2 += sloped;
                }
                None => groups.push((colour, vec![inside], sloped)),
            }
        }
    }
    let mut out: Vec<Candidate> = groups
        .into_iter()
        .filter(|g| g.2 >= 5)
        .map(|(colour, lines, sloped)| {
            let (lo, hi) = lines
                .iter()
                .flatten()
                .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
            Candidate {
                colour,
                coverage: ((hi - lo) / rect.width()).clamp(0.0, 1.0),
                weight: sloped as f64,
                source: CurveSource::Vector(lines),
            }
        })
        .filter(|c| c.coverage > 0.08)
        .collect();
    out.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    out
}

/// Decoded pixels of an image placed on the page (RGBA, row 0 at the top as
/// shown).
pub struct PlacedImage<'a> {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
}

impl PlacedImage<'_> {
    fn px_of(&self, x: f64) -> f64 {
        (x - self.x0) / (self.x1 - self.x0) * self.width as f64
    }
    fn py_of(&self, y: f64) -> f64 {
        (y - self.y0) / (self.y1 - self.y0) * self.height as f64
    }
    fn y_of(&self, py: f64) -> f64 {
        self.y0 + py / self.height as f64 * (self.y1 - self.y0)
    }
    fn x_of(&self, px: f64) -> f64 {
        self.x0 + px / self.width as f64 * (self.x1 - self.x0)
    }
    /// The colour at page point `(x, y)` (opaque pixels only).
    pub fn colour_at(&self, x: f64, y: f64) -> Option<[u8; 3]> {
        let (px, py) = (self.px_of(x), self.py_of(y));
        if px < 0.0 || py < 0.0 {
            return None;
        }
        self.pixel(px as usize, py as usize)
            .filter(|p| p[3] >= 96)
            .map(|p| [p[0], p[1], p[2]])
    }

    fn pixel(&self, px: usize, py: usize) -> Option<[u8; 4]> {
        let o = (py * self.width + px) * 4;
        self.rgba.get(o..o + 4).map(|p| [p[0], p[1], p[2], p[3]])
    }
}

fn dist(a: [u8; 3], b: [u8; 3]) -> f64 {
    let d = |i: usize| a[i] as f64 - b[i] as f64;
    (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt()
}

/// Colours of the curves drawn in image `index` inside `rect`: clusters of
/// saturated pixels, most frequent first (at most 16).
pub fn raster_candidates(img: &PlacedImage<'_>, index: usize, rect: Rect) -> Vec<Candidate> {
    let (px0, px1) = (
        img.px_of(rect.x0).max(0.0) as usize,
        (img.px_of(rect.x1).ceil() as usize).min(img.width),
    );
    let (py0, py1) = (
        img.py_of(rect.y0).max(0.0) as usize,
        (img.py_of(rect.y1).ceil() as usize).min(img.height),
    );
    if px1 <= px0 + 2 || py1 <= py0 + 2 {
        return Vec::new();
    }
    // 4 bits per channel buckets
    let mut buckets: std::collections::HashMap<u16, (f64, f64, f64, usize, usize, usize)> =
        std::collections::HashMap::new();
    let total = ((px1 - px0) * (py1 - py0)) as f64;
    for py in py0..py1 {
        for px in px0..px1 {
            let Some(p) = img.pixel(px, py) else { continue };
            if p[3] < 128 {
                continue;
            }
            let c = [p[0], p[1], p[2]];
            if grayish(c) {
                continue;
            }
            let key = ((c[0] as u16 >> 4) << 8) | ((c[1] as u16 >> 4) << 4) | (c[2] as u16 >> 4);
            let e = buckets
                .entry(key)
                .or_insert((0.0, 0.0, 0.0, 0, usize::MAX, 0));
            e.0 += c[0] as f64;
            e.1 += c[1] as f64;
            e.2 += c[2] as f64;
            e.3 += 1;
            e.4 = e.4.min(px);
            e.5 = e.5.max(px);
        }
    }
    let mut b: Vec<([u8; 3], usize, usize, usize)> = buckets
        .into_values()
        .map(|(r, g, bl, n, lo, hi)| {
            let n_f = n as f64;
            (
                [(r / n_f) as u8, (g / n_f) as u8, (bl / n_f) as u8],
                n,
                lo,
                hi,
            )
        })
        .collect();
    b.sort_by_key(|k| std::cmp::Reverse(k.1));
    // merge neighbouring buckets of one curve (anti-aliasing shades)
    let mut clusters: Vec<([u8; 3], usize, usize, usize)> = Vec::new();
    for (c, n, lo, hi) in b {
        match clusters.iter_mut().find(|k| dist(k.0, c) < 48.0) {
            Some(k) => {
                k.1 += n;
                k.2 = k.2.min(lo);
                k.3 = k.3.max(hi);
            }
            None => clusters.push((c, n, lo, hi)),
        }
    }
    clusters
        .into_iter()
        .filter(|k| k.1 as f64 > total * 0.0008 && k.1 >= 30)
        .map(|(colour, n, lo, hi)| Candidate {
            colour,
            source: CurveSource::Raster { image: index },
            coverage: ((hi - lo) as f64 / (px1 - px0) as f64).clamp(0.0, 1.0),
            weight: n as f64,
        })
        .filter(|c| c.coverage > 0.05)
        .take(16)
        .collect()
}

/// A sampled spectrum: 1 nm grid, peak 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Sampled {
    pub wavelengths: Vec<f64>,
    pub values: Vec<f64>,
    /// Columns without the curve that were filled by interpolation, nm.
    pub gaps_nm: usize,
}

/// Bottom of the plot (value 0) on the page when there is no y axis: the
/// lowest point any candidate reaches is close enough for a relative
/// spectrum, so the caller passes it.
fn finish(lo_nm: f64, hi_nm: f64, at: &mut dyn FnMut(f64) -> Option<f64>) -> Option<Sampled> {
    let mut s = finish_raw(lo_nm, hi_nm, at)?;
    let peak = s.values.iter().cloned().fold(0.0, f64::max);
    if peak <= 0.0 {
        return None;
    }
    for v in &mut s.values {
        *v = (*v / peak).max(0.0);
    }
    Some(s)
}

/// Like `finish`, the values as read (no peak scaling; negatives clamped).
fn finish_raw(lo_nm: f64, hi_nm: f64, at: &mut dyn FnMut(f64) -> Option<f64>) -> Option<Sampled> {
    let lo = lo_nm.ceil() as i64;
    let hi = hi_nm.floor() as i64;
    if hi <= lo {
        return None;
    }
    let wl: Vec<f64> = (lo..=hi).map(|w| w as f64).collect();
    let raw: Vec<Option<f64>> = wl.iter().map(|w| at(*w)).collect();
    let first = raw.iter().position(|v| v.is_some())?;
    let last = raw.iter().rposition(|v| v.is_some())?;
    let mut vals: Vec<f64> = vec![0.0; wl.len()];
    let mut gaps = 0;
    let mut i = first;
    while i <= last {
        match raw[i] {
            Some(v) => {
                vals[i] = v;
                i += 1;
            }
            None => {
                // interpolate across the gap
                let j = (i..=last).find(|k| raw[*k].is_some()).unwrap_or(last);
                let (a, b) = (raw[i - 1].unwrap_or(0.0), raw[j].unwrap_or(0.0));
                for (k, v) in vals.iter_mut().enumerate().take(j).skip(i) {
                    let t = (k - (i - 1)) as f64 / (j - (i - 1)) as f64;
                    *v = a + (b - a) * t;
                    gaps += 1;
                }
                i = j;
            }
        }
    }
    for v in &mut vals {
        *v = v.max(0.0);
    }
    Some(Sampled {
        wavelengths: wl,
        values: vals,
        gaps_nm: gaps,
    })
}

/// The value at page height `y`: through the y axis when known, else the
/// height above `baseline_y`.
fn value_at(cal: &Calibration, baseline_y: f64, y: f64) -> f64 {
    match cal.y {
        Some(a) => a.value(y),
        None => baseline_y - y,
    }
}

/// Sample a vector curve: at each wavelength the highest point of the
/// colour's polylines (a filled area's top edge, a line's position).
pub fn sample_vector(lines: &[Vec<(f64, f64)>], cal: &Calibration, rect: Rect) -> Option<Sampled> {
    let (lo, hi) = lines
        .iter()
        .flatten()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let baseline = rect.y1;
    let (w0, w1) = (cal.x.value(lo), cal.x.value(hi));
    finish(w0.min(w1), w0.max(w1), &mut |nm| {
        let x = cal.x.position(nm);
        let mut best: Option<f64> = None;
        for l in lines {
            for s in l.windows(2) {
                let (a, b) = (s[0], s[1]);
                let (xa, xb) = (a.0.min(b.0), a.0.max(b.0));
                if x < xa || x > xb {
                    continue;
                }
                let y = if (b.0 - a.0).abs() < 1e-9 {
                    a.1.min(b.1)
                } else {
                    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
                };
                best = Some(best.map_or(y, |v: f64| v.min(y)));
            }
        }
        best.map(|y| value_at(cal, baseline, y))
    })
}

/// [`sample_vector`] without scaling to a peak of 1: the values as the
/// y axis reads them (an intensity chart in cd/klm). `(x values, values)`.
pub fn sample_vector_absolute(
    lines: &[Vec<(f64, f64)>],
    cal: &Calibration,
    rect: Rect,
) -> Option<(Vec<f64>, Vec<f64>)> {
    let (lo, hi) = lines
        .iter()
        .flatten()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let baseline = rect.y1;
    let (w0, w1) = (cal.x.value(lo), cal.x.value(hi));
    let s = finish_raw(w0.min(w1), w0.max(w1), &mut |x_val| {
        let x = cal.x.position(x_val);
        let mut best: Option<f64> = None;
        for l in lines {
            for seg in l.windows(2) {
                let (a, b) = (seg[0], seg[1]);
                if x < a.0.min(b.0) || x > a.0.max(b.0) {
                    continue;
                }
                let y = if (b.0 - a.0).abs() < 1e-9 {
                    a.1.min(b.1)
                } else {
                    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
                };
                best = Some(best.map_or(y, |v: f64| v.min(y)));
            }
        }
        best.map(|y| value_at(cal, baseline, y))
    })?;
    Some((s.wavelengths, s.values))
}

/// Sample a raster curve: at each wavelength the topmost run of pixels of
/// `colour` (within `tolerance` RGB distance) inside `rect`, its middle.
pub fn sample_raster(
    img: &PlacedImage<'_>,
    colour: [u8; 3],
    tolerance: f64,
    cal: &Calibration,
    rect: Rect,
) -> Option<Sampled> {
    raster_topmost(img, colour, tolerance, cal, rect, finish)
}

/// [`sample_raster`] with the values as read on the y axis (no peak
/// scaling), like [`sample_vector_absolute`]: `(x values, y values)`.
pub fn sample_raster_absolute(
    img: &PlacedImage<'_>,
    colour: [u8; 3],
    tolerance: f64,
    cal: &Calibration,
    rect: Rect,
) -> Option<(Vec<f64>, Vec<f64>)> {
    raster_topmost(img, colour, tolerance, cal, rect, finish_raw).map(|s| (s.wavelengths, s.values))
}

/// How sampled values are finished: peak 1 ([`finish`]) or as read.
type Finisher = fn(f64, f64, &mut dyn FnMut(f64) -> Option<f64>) -> Option<Sampled>;

fn raster_topmost(
    img: &PlacedImage<'_>,
    colour: [u8; 3],
    tolerance: f64,
    cal: &Calibration,
    rect: Rect,
    done: Finisher,
) -> Option<Sampled> {
    let lo_x = rect.x0.max(img.x0);
    let hi_x = rect.x1.min(img.x1);
    let (py0, py1) = (
        img.py_of(rect.y0.max(img.y0)).max(0.0) as usize,
        (img.py_of(rect.y1.min(img.y1)).ceil() as usize).min(img.height),
    );
    let (w0, w1) = (cal.x.value(lo_x), cal.x.value(hi_x));
    let baseline = rect.y1;
    done(w0.min(w1), w0.max(w1), &mut |nm| {
        let px = img.px_of(cal.x.position(nm));
        if px < 0.0 || px >= img.width as f64 {
            return None;
        }
        let px = px as usize;
        let mut top: Option<usize> = None;
        let mut end = 0;
        for py in py0..py1 {
            let p = img.pixel(px, py)?;
            let hit = p[3] >= 96 && dist([p[0], p[1], p[2]], colour) <= tolerance;
            match (hit, top) {
                (true, None) => {
                    top = Some(py);
                    end = py;
                }
                (true, Some(_)) if py == end + 1 => end = py,
                (_, Some(_)) => break,
                _ => {}
            }
        }
        top.map(|t| {
            let mid = (t + end) as f64 / 2.0 + 0.5;
            value_at(cal, baseline, img.y_of(mid))
        })
    })
}

/// While following, a run's best pixel must be this close (RGB distance) to
/// the clicked colour: neighbouring curves of other colours (yellow next to
/// amber, 37 apart) are not taken over where the followed one is hidden.
const FOLLOW_COLOUR: f64 = 8.0;

/// Follow one curve of a picture from a point on it (where the user
/// clicked): column by column to the left and right, always the run of
/// pixels of `colour` nearest to the previous one. Curves of similar colour
/// that cross or overlap (an amber and a PC-amber LED) stay apart, which a
/// colour filter alone cannot do. `None` when there is no curve pixel near
/// `seed`.
pub fn follow_raster(
    img: &PlacedImage<'_>,
    colour: [u8; 3],
    tolerance: f64,
    seed: (f64, f64),
    cal: &Calibration,
    rect: Rect,
) -> Option<Sampled> {
    follow(img, colour, tolerance, seed, cal, rect, finish)
}

/// [`follow_raster`] with the values as read on the y axis:
/// `(x values, y values)`.
pub fn follow_raster_absolute(
    img: &PlacedImage<'_>,
    colour: [u8; 3],
    tolerance: f64,
    seed: (f64, f64),
    cal: &Calibration,
    rect: Rect,
) -> Option<(Vec<f64>, Vec<f64>)> {
    follow(img, colour, tolerance, seed, cal, rect, finish_raw).map(|s| (s.wavelengths, s.values))
}

fn follow(
    img: &PlacedImage<'_>,
    colour: [u8; 3],
    tolerance: f64,
    seed: (f64, f64),
    cal: &Calibration,
    rect: Rect,
    done: Finisher,
) -> Option<Sampled> {
    let px0 = img.px_of(rect.x0.max(img.x0)).max(0.0) as usize;
    let px1 = (img.px_of(rect.x1.min(img.x1)).ceil() as usize).min(img.width);
    let py0 = img.py_of(rect.y0.max(img.y0)).max(0.0) as usize;
    let py1 = (img.py_of(rect.y1.min(img.y1)).ceil() as usize).min(img.height);
    if px1 <= px0 + 2 || py1 <= py0 + 2 {
        return None;
    }
    // runs of the colour in one column: their middle and how far the
    // colour of their best pixel is from the target
    let runs = |px: usize| -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        let mut start: Option<(usize, f64)> = None;
        for py in py0..=py1 {
            let d = if py < py1 {
                img.pixel(px, py)
                    .filter(|p| p[3] >= 96)
                    .map(|p| dist([p[0], p[1], p[2]], colour))
                    .filter(|d| *d <= tolerance)
            } else {
                None
            };
            match (d, start) {
                (Some(d), None) => start = Some((py, d)),
                (Some(d), Some((s0, best))) => start = Some((s0, best.min(d))),
                (None, Some((s0, best))) => {
                    out.push(((s0 + py - 1) as f64 / 2.0 + 0.5, best));
                    start = None;
                }
                _ => {}
            }
        }
        out
    };
    let seed_px = (img.px_of(seed.0).max(0.0) as usize).clamp(px0, px1 - 1);
    let seed_py = img.py_of(seed.1);
    // the run under the click (a few pixels' slack, neighbouring columns too)
    let start = (seed_px.saturating_sub(3)..(seed_px + 4).min(px1))
        .flat_map(|px| runs(px).into_iter().map(move |(y, _)| (px, y)))
        .filter(|(_, y)| (y - seed_py).abs() <= 8.0)
        .min_by(|a, b| (a.1 - seed_py).abs().total_cmp(&(b.1 - seed_py).abs()))?;
    let max_jump = ((py1 - py0) as f64 * 0.15).max(12.0);
    let mut ys: Vec<Option<f64>> = vec![None; img.width];
    ys[start.0] = Some(start.1);
    for dir in [1i64, -1] {
        let mut prev = start.1;
        // slope per column (momentum): where curves touch, the one that was
        // falling keeps falling
        let mut slope = 0.0f64;
        let mut missed = 0usize;
        let mut px = start.0 as i64 + dir;
        while px >= px0 as i64 && px < px1 as i64 {
            let allowed = max_jump * (1.0 + missed as f64 * 0.5);
            let predicted = prev + slope * (missed + 1) as f64;
            // where it should be, and how much its colour looks like it
            let best = runs(px as usize)
                .into_iter()
                .filter(|(y, cd)| (y - prev).abs() <= allowed && *cd <= FOLLOW_COLOUR)
                .map(|(y, cd)| (y, (y - predicted).abs() / max_jump + cd / 10.0))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match best {
                Some((y, _)) => {
                    ys[px as usize] = Some(y);
                    let step = (y - prev) / (missed + 1) as f64;
                    slope = (0.5 * slope + 0.5 * step).clamp(-max_jump, max_jump);
                    prev = y;
                    missed = 0;
                }
                None => {
                    missed += 1;
                    // lost for a long stretch: stop on this side
                    if missed > (px1 - px0) / 10 {
                        break;
                    }
                }
            }
            px += dir;
        }
    }
    let baseline = rect.y1;
    let (w0, w1) = (
        cal.x.value(img.x_of(px0 as f64)),
        cal.x.value(img.x_of(px1 as f64)),
    );
    done(w0.min(w1), w0.max(w1), &mut |nm| {
        let px = img.px_of(cal.x.position(nm));
        if px < 0.0 {
            return None;
        }
        let y = (*ys.get(px as usize)?)?;
        Some(value_at(cal, baseline, img.y_of(y)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::TextRun;

    fn run(t: &str, x: f64, y: f64) -> TextRun {
        TextRun {
            text: t.into(),
            x,
            y,
            size: 8.0,
            width: 4.4 * t.len() as f64,
            turn: 0,
        }
    }

    /// x numbers 400…700 under a plot, y numbers 0…100 % on the left.
    fn labels() -> Vec<TextRun> {
        let mut v: Vec<TextRun> = (0..7)
            .map(|i| {
                let nm = 400 + 50 * i;
                let s = nm.to_string();
                // centre at 100 + 50 i
                run(&s, 100.0 + 50.0 * i as f64 - 2.2 * s.len() as f64, 230.0)
            })
            .collect();
        for k in 0..=5 {
            let val = 20 * k;
            let s = format!("{val}%");
            let w = 4.4 * s.len() as f64;
            // right edge at 90, centre y at 220 - 36 k
            v.push(run(&s, 90.0 - w, 220.0 - 36.0 * k as f64 + 2.8));
        }
        v.push(run("Wavelength (nm)", 200.0, 245.0));
        v
    }

    #[test]
    fn numbers_calibrate_both_axes() {
        let rect = Rect::new((60.0, 20.0), (420.0, 250.0));
        let cal = calibrate(&labels(), rect).expect("calibration");
        assert!((cal.x.value(100.0) - 400.0).abs() < 1e-6, "{:?}", cal.x);
        assert!((cal.x.value(400.0) - 700.0).abs() < 1e-6);
        let y = cal.y.expect("y axis");
        assert!((y.value(220.0) - 0.0).abs() < 1e-6, "{y:?}");
        assert!((y.value(40.0) - 100.0).abs() < 1e-6);
        assert_eq!(cal.x_labels.len(), 7);
        assert_eq!(cal.y_labels.len(), 6);
    }

    #[test]
    fn label_numbers() {
        assert_eq!(label_number("450"), Some(450.0));
        assert_eq!(label_number("50%"), Some(50.0));
        assert_eq!(label_number("0,5"), Some(0.5));
        assert_eq!(label_number("450nm"), Some(450.0));
        assert_eq!(label_number("Wavelength"), None);
    }

    #[test]
    fn a_vector_gaussian_comes_back() {
        let rect = Rect::new((60.0, 20.0), (420.0, 250.0));
        let cal = calibrate(&labels(), rect).unwrap();
        // gaussian at 550 nm, sigma 20 nm, 100 % = y 40, 0 = y 220
        let pts: Vec<(f64, f64)> = (0..=300)
            .map(|i| {
                let nm = 400.0 + i as f64;
                let v = (-(nm - 550.0).powi(2) / (2.0 * 20.0_f64.powi(2))).exp();
                (cal.x.position(nm), 220.0 - 180.0 * v)
            })
            .collect();
        let s = sample_vector(&[pts], &cal, rect).unwrap();
        let peak = s.wavelengths[s
            .values
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0];
        assert_eq!(peak, 550.0);
        let at = |nm: f64| s.values[s.wavelengths.iter().position(|w| *w == nm).unwrap()];
        assert!((at(570.0) - (-0.5f64).exp()).abs() < 0.01, "{}", at(570.0));
    }

    /// Two curves of nearly the same colour cross; following from a click on
    /// one keeps to it (a colour filter alone would mix them).
    #[test]
    fn following_keeps_to_the_clicked_curve() {
        let rect = Rect::new((60.0, 20.0), (420.0, 250.0));
        let cal = calibrate(&labels(), rect).unwrap();
        let (w, h) = (360usize, 180usize);
        let mut rgba = vec![200u8; w * h * 4]; // gray plot background
        let draw = |rgba: &mut Vec<u8>, centre: f64, sigma: f64, c: [u8; 3]| {
            for px in 0..w {
                let nm = cal.x.value(60.0 + px as f64 + 0.5);
                let v = (-(nm - centre).powi(2) / (2.0 * sigma * sigma)).exp();
                let py = ((220.0 - 180.0 * v) - 40.0) as usize;
                for dy in 0..2 {
                    let o = ((py + dy).min(h - 1) * w + px) * 4;
                    rgba[o..o + 3].copy_from_slice(&c);
                }
            }
        };
        draw(&mut rgba, 595.0, 8.0, [255, 219, 27]); // amber
        draw(&mut rgba, 606.0, 30.0, [255, 209, 30]); // PC amber, wide, crosses it
        let img = PlacedImage {
            x0: 60.0,
            y0: 40.0,
            x1: 420.0,
            y1: 220.0,
            width: w,
            height: h,
            rgba: &rgba,
        };
        // click on the top of the narrow amber curve
        let seed = (cal.x.position(595.0), 40.5);
        let s = follow_raster(&img, [255, 219, 27], 40.0, seed, &cal, rect).unwrap();
        let i = s
            .values
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!(
            (s.wavelengths[i] - 595.0).abs() <= 1.5,
            "{}",
            s.wavelengths[i]
        );
        // 30 nm off the amber peak the narrow curve is near zero; the wide one
        // would still be high (exp(-0.5) at 576 nm)
        let at = |nm: f64| s.values[s.wavelengths.iter().position(|w| *w == nm).unwrap()];
        assert!(at(565.0) < 0.05, "{}", at(565.0));
    }

    #[test]
    fn a_raster_curve_comes_back() {
        // image placed over the plot, 360 × 180 px for 360 × 180 pt
        let rect = Rect::new((60.0, 20.0), (420.0, 250.0));
        let cal = calibrate(&labels(), rect).unwrap();
        let (w, h) = (360usize, 180usize);
        let mut rgba = vec![255u8; w * h * 4];
        let orange = [240u8, 140, 20];
        for px in 0..w {
            let x = 60.0 + px as f64 + 0.5;
            let nm = cal.x.value(x);
            let v = (-(nm - 600.0).powi(2) / (2.0 * 15.0_f64.powi(2))).exp();
            let y = 220.0 - 180.0 * v; // page y
            let py = (y - 40.0) as usize; // image starts at y 40
            for dy in 0..2 {
                let row = (py + dy).min(h - 1);
                let o = (row * w + px) * 4;
                rgba[o..o + 3].copy_from_slice(&orange);
            }
        }
        let img = PlacedImage {
            x0: 60.0,
            y0: 40.0,
            x1: 420.0,
            y1: 220.0,
            width: w,
            height: h,
            rgba: &rgba,
        };
        let c = raster_candidates(&img, 0, rect);
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(dist(c[0].colour, orange) < 10.0);
        let s = sample_raster(&img, c[0].colour, 60.0, &cal, rect).unwrap();
        let i = s
            .values
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!(
            (s.wavelengths[i] - 600.0).abs() <= 1.0,
            "{}",
            s.wavelengths[i]
        );
    }
}
