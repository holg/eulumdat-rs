//! Dimensions written on a plan, and the scale they give.
//!
//! A dimension is a number beside (or on) a straight dimension line whose
//! ends are marked by lines across it (extension lines, ticks): "2,97" over
//! a line between two extension lines measures 2.97 m between them. Numbers
//! with a decimal comma or point are metres ("2,97", "10,48", "3,605");
//! signed ones are levels ("-1,75", "±0,00"). A line shorter than 1.6 ×
//! its text, off centre, or without marks across both ends (an underline, a
//! box round the number) carries no dimension.
//!
//! The dimensions say how drawing units turn into metres along their axis.
//! When they all agree (within 3 %, both axes alike) the drawing is to
//! scale: one scale. When not (a sketch, a picture drawn with an office
//! program, a scan stretched on one side) each axis is mapped piece by
//! piece ([`AxisMap`]): every dimensioned span gets its written length and
//! the parts between them the axis' typical scale (least squares; written
//! lengths weigh 10⁴ × more). Plans are taken as drawn on the axes.

use super::{Drawing, Label, Seg};

/// A dimension found on the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Dimension {
    pub text: String,
    pub metres: f64,
    /// Measures along x (a horizontal dimension line); else along y.
    pub along_x: bool,
    /// The measured span on its axis (drawing units), `from` < `to`.
    pub from: f64,
    pub to: f64,
    /// Where the line runs: y of a horizontal line, x of a vertical one.
    pub at: f64,
    /// Thickness of the line (drawing units).
    pub thickness: f64,
    /// The text's box.
    pub label: (f64, f64, f64, f64),
}

impl Dimension {
    /// Its length in drawing units.
    pub fn units(&self) -> f64 {
        self.to - self.from
    }

    /// Metres per drawing unit it gives.
    pub fn scale(&self) -> f64 {
        self.metres / self.units()
    }

    /// The line with its arrowheads (x0, y0, x1, y1), drawing units: no
    /// wall.
    pub fn line_box(&self) -> (f64, f64, f64, f64) {
        let h = if self.along_x {
            self.label.3 - self.label.1
        } else {
            self.label.2 - self.label.0
        };
        let across = self.thickness / 2.0 + 0.2 * h;
        if self.along_x {
            (self.from, self.at - across, self.to, self.at + across)
        } else {
            (self.at - across, self.from, self.at + across, self.to)
        }
    }
}

/// The metres a dimension text states: digits with one decimal comma or
/// point (1–3 digits before, 1–3 after), nothing else; no sign.
pub fn dimension_metres(text: &str) -> Option<f64> {
    let t = text.trim();
    let mut parts = t.split([',', '.']);
    let (a, b) = (parts.next()?, parts.next()?);
    if parts.next().is_some()
        || !(1..=3).contains(&a.len())
        || !(1..=3).contains(&b.len())
        || !a.chars().all(|c| c.is_ascii_digit())
        || !b.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let v: f64 = format!("{a}.{b}").parse().ok()?;
    (v > 0.0).then_some(v)
}

/// Lines that may be dimension lines or the marks across them: every
/// segment on the axes (any layer, hidden ones too: dimensions often are;
/// not the outlines of fills) and, for a picture, its traced lines.
pub fn axis_lines(d: &Drawing) -> Vec<Seg> {
    let fill_layers: Vec<bool> = (0..d.layers.len())
        .map(|l| d.fills.iter().any(|f| f.layer == l))
        .collect();
    let mut out: Vec<Seg> = d
        .segments
        .iter()
        .filter(|s| !fill_layers.get(s.layer).copied().unwrap_or(false))
        .filter(|s| {
            let (dx, dy) = ((s.b.0 - s.a.0).abs(), (s.b.1 - s.a.1).abs());
            dx.max(dy) > 0.0 && dx.min(dy) <= 0.01 * dx.max(dy)
        })
        .copied()
        .collect();
    if let Some(ink) = &d.ink {
        out.extend(super::lines::picture_lines(ink, 10, usize::MAX));
    }
    out
}

/// A line along one axis in "along / across" coordinates.
#[derive(Debug, Clone, Copy)]
struct AxisLine {
    a0: f64,
    a1: f64,
    c: f64,
    thick: f64,
}

fn split(lines: &[Seg]) -> (Vec<AxisLine>, Vec<AxisLine>) {
    let (mut hor, mut ver) = (Vec::new(), Vec::new());
    for s in lines {
        let (dx, dy) = ((s.b.0 - s.a.0).abs(), (s.b.1 - s.a.1).abs());
        if dx >= dy {
            hor.push(AxisLine {
                a0: s.a.0.min(s.b.0),
                a1: s.a.0.max(s.b.0),
                c: (s.a.1 + s.b.1) / 2.0,
                thick: s.width,
            });
        } else {
            ver.push(AxisLine {
                a0: s.a.1.min(s.b.1),
                a1: s.a.1.max(s.b.1),
                c: (s.a.0 + s.b.0) / 2.0,
                thick: s.width,
            });
        }
    }
    (merged(hor), merged(ver))
}

/// Pieces of one line joined (an extension line drawn as two pieces
/// meeting at the dimension line, a dimension line broken at its ticks).
fn merged(mut v: Vec<AxisLine>) -> Vec<AxisLine> {
    const EPS: f64 = 0.01;
    v.sort_by(|p, q| p.c.total_cmp(&q.c).then(p.a0.total_cmp(&q.a0)));
    let mut out: Vec<AxisLine> = Vec::with_capacity(v.len());
    for l in v {
        match out.last_mut() {
            Some(p) if (l.c - p.c).abs() <= EPS && l.a0 <= p.a1 + EPS => {
                p.a1 = p.a1.max(l.a1);
                p.thick = p.thick.max(l.thick);
            }
            _ => out.push(l),
        }
    }
    out
}

/// The slanted ticks of a vector drawing's dimension lines (short strokes
/// at about 45°) as marks along both axes.
fn ticks(d: &Drawing) -> Vec<Seg> {
    let mut out = Vec::new();
    for s in &d.segments {
        let (dx, dy) = ((s.b.0 - s.a.0).abs(), (s.b.1 - s.a.1).abs());
        if dx == 0.0 || dy == 0.0 || (dx / dy).ln().abs() > 0.35 {
            continue;
        }
        let (mx, my) = ((s.a.0 + s.b.0) / 2.0, (s.a.1 + s.b.1) / 2.0);
        out.push(Seg {
            a: (mx, s.a.1.min(s.b.1)),
            b: (mx, s.a.1.max(s.b.1)),
            ..*s
        });
        out.push(Seg {
            a: (s.a.0.min(s.b.0), my),
            b: (s.a.0.max(s.b.0), my),
            ..*s
        });
    }
    out
}

/// The dimension of one label, in along / across coordinates of its axis
/// (`along` = the lines it may sit on, `across` = the marks): the label's
/// centre `(ca, cc)`, its length `w` along and height `h` across; a mark is
/// at least `mark` × the height long.
fn measure(
    along: &[AxisLine],
    across: &[AxisLine],
    (ca, cc): (f64, f64),
    (lo, hi): (f64, f64),
    w: f64,
    h: f64,
    mark: f64,
) -> Option<(f64, f64, f64, f64)> {
    let tol = (0.3 * h).max(1e-9);
    let reach = 0.1 * h;
    // marks across a line at `c` (position along): extension lines and
    // ticks, as long as most of the text's height (an arrowhead is shorter)
    let marks = |c: f64, a0: f64, a1: f64| -> Vec<f64> {
        across
            .iter()
            .filter(|m| {
                m.c >= a0 - tol
                    && m.c <= a1 + tol
                    && m.a0 <= c - reach
                    && m.a1 >= c + reach
                    && m.a1 - m.a0 >= mark * h
            })
            .map(|m| m.c)
            .collect()
    };
    let mut best: Option<(f64, (f64, f64, f64, f64))> = None;
    for l in along {
        // beside the text (above, below or through its lower / upper part)
        if l.c < lo - 1.2 * h || l.c > hi + 1.2 * h || l.a0 > ca || l.a1 < ca {
            continue;
        }
        let m = marks(l.c, l.a0, l.a1);
        // the marks nearest the text on each side; at an end of the line
        // one must be there
        let left = m
            .iter()
            .filter(|&&x| x < ca)
            .cloned()
            .fold(f64::MIN, f64::max);
        let right = m
            .iter()
            .filter(|&&x| x > ca)
            .cloned()
            .fold(f64::MAX, f64::min);
        if left == f64::MIN || right == f64::MAX {
            continue;
        }
        let (from, to) = (left, right);
        // a mark inside the line counts only between the line's ends
        if from < l.a0 - tol || to > l.a1 + tol {
            continue;
        }
        let len = to - from;
        if len < 1.6 * w || (ca - (from + to) / 2.0).abs() > 0.35 * len {
            continue;
        }
        let dist = (l.c - cc).abs();
        if best.is_none_or(|b| dist < b.0) {
            best = Some((dist, (from, to, l.c, l.thick)));
        }
    }
    best.map(|b| b.1)
}

/// The dimensions of a drawing: each text stating metres with its line. A
/// vector drawing's marks may be slanted ticks and shorter (a third of the
/// text's height; a picture's must be most of it: an arrowhead is shorter).
pub fn find(d: &Drawing) -> Vec<Dimension> {
    // the values of a room stamp (area, perimeter, height in a table) are
    // no dimensions
    let stamps = super::stamps::find(d);
    let texts: Vec<Label> = d
        .texts
        .iter()
        .filter(|t| {
            let b = t.bounds();
            let c = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
            !stamps.iter().any(|st| {
                c.0 >= st.bbox.0 && c.0 <= st.bbox.2 && c.1 >= st.bbox.1 && c.1 <= st.bbox.3
            })
        })
        .cloned()
        .collect();
    if d.ink.is_none() {
        let mut lines = axis_lines(d);
        lines.extend(ticks(d));
        find_marked(&texts, &lines, 0.35)
    } else {
        find_in(&texts, &axis_lines(d))
    }
}

/// [`find`] with the texts and lines given.
pub fn find_in(texts: &[Label], lines: &[Seg]) -> Vec<Dimension> {
    find_marked(texts, lines, 0.8)
}

fn find_marked(texts: &[Label], lines: &[Seg], mark: f64) -> Vec<Dimension> {
    let (hor, ver) = split(lines);
    let mut out = Vec::new();
    for t in texts {
        let Some(metres) = dimension_metres(&t.text) else {
            continue;
        };
        let (x0, y0, x1, y1) = t.bounds();
        let along_x = t.turn == 0;
        let found = if along_x {
            measure(
                &hor,
                &ver,
                ((x0 + x1) / 2.0, (y0 + y1) / 2.0),
                (y0, y1),
                x1 - x0,
                y1 - y0,
                mark,
            )
        } else {
            measure(
                &ver,
                &hor,
                ((y0 + y1) / 2.0, (x0 + x1) / 2.0),
                (x0, x1),
                y1 - y0,
                x1 - x0,
                mark,
            )
        };
        if let Some((from, to, at, thickness)) = found {
            out.push(Dimension {
                text: t.text.clone(),
                metres,
                along_x,
                from,
                to,
                at,
                thickness,
                label: (x0, y0, x1, y1),
            });
        }
    }
    out
}

/// Drawing units → metres along one axis: piecewise linear through
/// `knots` (units, metres; both rising), the scale `scale` beyond them.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisMap {
    pub knots: Vec<(f64, f64)>,
    pub scale: f64,
}

impl AxisMap {
    /// One scale.
    pub fn linear(scale: f64) -> Self {
        Self {
            knots: vec![(0.0, 0.0)],
            scale,
        }
    }

    pub fn metres(&self, u: f64) -> f64 {
        let k = &self.knots;
        if k.len() < 2 || u <= k[0].0 {
            let (u0, m0) = k.first().copied().unwrap_or((0.0, 0.0));
            return m0 + (u - u0) * self.scale;
        }
        let last = k[k.len() - 1];
        if u >= last.0 {
            return last.1 + (u - last.0) * self.scale;
        }
        let i = k.partition_point(|p| p.0 <= u).max(1);
        let (a, b) = (k[i - 1], k[i]);
        a.1 + (u - a.0) / (b.0 - a.0) * (b.1 - a.1)
    }

    pub fn units(&self, m: f64) -> f64 {
        let k = &self.knots;
        if k.len() < 2 || m <= k[0].1 {
            let (u0, m0) = k.first().copied().unwrap_or((0.0, 0.0));
            return u0 + (m - m0) / self.scale;
        }
        let last = k[k.len() - 1];
        if m >= last.1 {
            return last.0 + (m - last.1) / self.scale;
        }
        let i = k.partition_point(|p| p.1 <= m).max(1);
        let (a, b) = (k[i - 1], k[i]);
        a.0 + (m - a.1) / (b.1 - a.1) * (b.0 - a.0)
    }

    /// Metres per unit at `u` (the slope there).
    pub fn slope(&self, u: f64) -> f64 {
        let k = &self.knots;
        if k.len() < 2 || u <= k[0].0 || u >= k[k.len() - 1].0 {
            return self.scale;
        }
        let i = k.partition_point(|p| p.0 <= u).max(1);
        (k[i].1 - k[i - 1].1) / (k[i].0 - k[i - 1].0)
    }
}

/// A drawing that is not to scale, mapped along x and y separately.
#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    pub x: AxisMap,
    pub y: AxisMap,
}

impl Stretch {
    /// The mean of the two axes' scales.
    pub fn mean(&self) -> f64 {
        (self.x.scale + self.y.scale) / 2.0
    }
}

/// The scale the dimensions give.
#[derive(Debug, Clone, PartialEq)]
pub enum Fit {
    /// To scale: metres per drawing unit.
    Uniform(f64),
    /// Not to scale: each axis mapped to its dimensions.
    Stretched(Stretch),
}

/// The dimensions used and the scale they give.
#[derive(Debug, Clone, PartialEq)]
pub struct DimensionScale {
    pub used: Vec<Dimension>,
    /// Dimensions far off the others of their axis (a misread number, a
    /// line taken for another's).
    pub dropped: Vec<Dimension>,
    pub fit: Fit,
    /// The largest difference between a dimension's written length and
    /// what the fit gives it (fraction).
    pub spread: f64,
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Least-squares map of one axis (see the module text); `None` when it
/// does not rise.
fn fit_axis(dims: &[&Dimension], scale: f64) -> Option<AxisMap> {
    let mut xs: Vec<f64> = dims.iter().flat_map(|d| [d.from, d.to]).collect();
    xs.sort_by(f64::total_cmp);
    let extent = xs.last()? - xs.first()?;
    let merge = (extent * 0.002).max(1e-9);
    let mut knots: Vec<f64> = Vec::new();
    for x in xs {
        if knots.last().is_none_or(|k| x - k > merge) {
            knots.push(x);
        }
    }
    let k = knots.len();
    if k < 2 {
        return None;
    }
    let at = |x: f64| {
        knots
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
            .map(|(i, _)| i)
            .unwrap_or(0)
    };
    // unknowns m_1 … m_{k-1} (m_0 = 0); rows (coefficients, value, weight)
    let n = k - 1;
    let mut ata = vec![vec![0.0f64; n]; n];
    let mut atb = vec![0.0f64; n];
    let mut add = |i: usize, j: usize, value: f64, w: f64| {
        // m_j − m_i = value
        let mut row = vec![0.0f64; n];
        if j > 0 {
            row[j - 1] += 1.0;
        }
        if i > 0 {
            row[i - 1] -= 1.0;
        }
        for p in 0..n {
            if row[p] == 0.0 {
                continue;
            }
            atb[p] += w * row[p] * value;
            for q in 0..n {
                ata[p][q] += w * row[p] * row[q];
            }
        }
    };
    for d in dims {
        let (i, j) = (at(d.from), at(d.to));
        if i != j {
            add(i.min(j), i.max(j), d.metres, 1e4 / (d.metres * d.metres));
        }
    }
    for i in 0..k - 1 {
        let v = scale * (knots[i + 1] - knots[i]);
        add(i, i + 1, v, 1.0 / (v * v).max(1e-12));
    }
    let m = solve(ata, atb)?;
    let mut out = vec![(knots[0], 0.0)];
    for (i, v) in m.into_iter().enumerate() {
        out.push((knots[i + 1], v));
    }
    if out.windows(2).any(|w| w[1].1 <= w[0].1) {
        return None;
    }
    Some(AxisMap { knots: out, scale })
}

/// Gaussian elimination with partial pivoting.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            if f == 0.0 {
                continue;
            }
            for q in c..n {
                a[r][q] -= f * a[c][q];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|q| a[r][q] * x[q]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

/// Dimensions agreeing within this are "to scale".
pub const TO_SCALE: f64 = 0.03;
/// A dimension this far off its axis' others is dropped (3 or more).
const OUTLIER: f64 = 0.25;
/// Axes whose scales differ more than this many times: the other axis'
/// dimensions are not trusted (a misread), one scale is used.
const MAX_ASPECT: f64 = 2.5;

/// The scale the dimensions give, `None` without any.
pub fn scale_from(dims: &[Dimension]) -> Option<DimensionScale> {
    let mut used: Vec<Dimension> = Vec::new();
    let mut dropped: Vec<Dimension> = Vec::new();
    for along_x in [true, false] {
        let axis: Vec<&Dimension> = dims.iter().filter(|d| d.along_x == along_x).collect();
        if axis.is_empty() {
            continue;
        }
        let s = median(axis.iter().map(|d| d.scale()).collect());
        let n = axis.len();
        for d in axis {
            if n >= 3 && (d.scale() / s - 1.0).abs() > OUTLIER {
                dropped.push(d.clone());
            } else {
                used.push(d.clone());
            }
        }
    }
    if used.is_empty() {
        return None;
    }
    let s_all = median(used.iter().map(|d| d.scale()).collect());
    let worst = used
        .iter()
        .map(|d| (d.scale() / s_all - 1.0).abs())
        .fold(0.0, f64::max);
    if worst <= TO_SCALE {
        return Some(DimensionScale {
            used,
            dropped,
            fit: Fit::Uniform(s_all),
            spread: worst,
        });
    }
    let axis_scale = |along_x: bool| {
        let v: Vec<f64> = used
            .iter()
            .filter(|d| d.along_x == along_x)
            .map(|d| d.scale())
            .collect();
        (!v.is_empty()).then(|| median(v))
    };
    let (sx, sy) = (axis_scale(true), axis_scale(false));
    // an aspect beyond reason: keep the axis with more dimensions
    if let (Some(a), Some(b)) = (sx, sy) {
        if a.max(b) / a.min(b) > MAX_ASPECT {
            let nx = used.iter().filter(|d| d.along_x).count();
            let keep_x = nx * 2 >= used.len();
            let (keep, off): (Vec<Dimension>, Vec<Dimension>) =
                used.into_iter().partition(|d| d.along_x == keep_x);
            dropped.extend(off);
            return scale_from(&keep).map(|mut r| {
                r.dropped.extend(dropped);
                r
            });
        }
    }
    let (sx, sy) = (sx.or(sy)?, sy.or(sx)?);
    let map = |along_x: bool, s: f64| {
        let axis: Vec<&Dimension> = used.iter().filter(|d| d.along_x == along_x).collect();
        if axis.is_empty() {
            Some(AxisMap::linear(s))
        } else {
            fit_axis(&axis, s)
        }
    };
    let stretch = Stretch {
        x: map(true, sx)?,
        y: map(false, sy)?,
    };
    let spread = used
        .iter()
        .map(|d| {
            let m = if d.along_x { &stretch.x } else { &stretch.y };
            ((m.metres(d.to) - m.metres(d.from)) / d.metres - 1.0).abs()
        })
        .fold(0.0, f64::max);
    Some(DimensionScale {
        used,
        dropped,
        fit: Fit::Stretched(stretch),
        spread,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(a: (f64, f64), b: (f64, f64)) -> Seg {
        Seg {
            a,
            b,
            layer: 0,
            width: 1.0,
        }
    }

    fn label(t: &str, b: (f64, f64, f64, f64), turn: i32) -> Label {
        let mut l = Label::new(t.into(), b.0, b.3, b.3 - b.1, 0);
        l.bbox = Some(b);
        l.turn = turn;
        l
    }

    #[test]
    fn values() {
        assert_eq!(dimension_metres("2,97"), Some(2.97));
        assert_eq!(dimension_metres("10.48"), Some(10.48));
        assert_eq!(dimension_metres(" 3,605 "), Some(3.605));
        for t in [
            "-1,75",
            "±0,00",
            "24",
            "1:100",
            "2,97 m²",
            "17,45/19,4cm",
            "0,00",
        ] {
            assert_eq!(dimension_metres(t), None, "{t}");
        }
    }

    /// A chain like a cellar plan's: 2,97 between extension lines, the
    /// overall 10,48 below, 3,60 on the right turned; an underlined level
    /// and a boxed number are no dimensions.
    #[test]
    fn dimensions_and_a_stretched_fit() {
        let mut lines = vec![
            // chain line pieces at y 588 and the overall at y 627
            seg((41.0, 588.0), (298.0, 588.0)),
            seg((330.0, 588.0), (589.0, 588.0)),
            seg((625.0, 588.0), (882.0, 588.0)),
            seg((11.0, 627.0), (920.0, 627.0)),
            // extension lines across them
            seg((11.0, 100.0), (11.0, 640.0)),
            seg((920.0, 100.0), (920.0, 640.0)),
            // a vertical dimension line and its ticks
            seg((1050.0, 249.0), (1050.0, 466.0)),
            seg((1038.0, 249.5), (1062.0, 249.5)),
            seg((1038.0, 465.5), (1062.0, 465.5)),
            // underline of a level, a box round a number
            seg((719.0, 425.0), (773.0, 425.0)),
            seg((925.0, 380.0), (990.0, 380.0)),
            seg((925.0, 300.0), (925.0, 380.0)),
            seg((990.0, 300.0), (990.0, 380.0)),
        ];
        for x in [41.0, 298.0, 330.0, 589.0, 625.0, 882.0] {
            lines.push(seg((x, 565.0), (x, 600.0)));
        }
        let texts = vec![
            label("2,97", (402.0, 571.0, 442.0, 594.0), 0),
            label("2,97", (681.0, 572.0, 719.0, 593.0), 0),
            label("10,48", (405.0, 613.0, 453.0, 637.0), 0),
            label("3,60", (1023.0, 340.0, 1046.0, 381.0), 90),
            label("-1,75", (719.0, 399.0, 773.0, 427.0), 0),
            label("0,51", (933.0, 342.0, 977.0, 370.0), 0),
            label("24", (286.0, 558.0, 307.0, 571.0), 0),
        ];
        let dims = find_in(&texts, &lines);
        let names: Vec<_> = dims.iter().map(|d| d.text.as_str()).collect();
        assert_eq!(names, ["2,97", "2,97", "10,48", "3,60"], "{dims:?}");
        assert_eq!((dims[0].from, dims[0].to), (330.0, 589.0));
        assert_eq!((dims[2].from, dims[2].to), (11.0, 920.0));
        assert!(!dims[3].along_x && dims[3].from == 249.5 && dims[3].to == 465.5);
        let s = scale_from(&dims).unwrap();
        let Fit::Stretched(st) = &s.fit else {
            panic!("{:?}", s.fit)
        };
        // every dimension at its length
        for d in &dims {
            let m = if d.along_x { &st.x } else { &st.y };
            let got = m.metres(d.to) - m.metres(d.from);
            assert!((got - d.metres).abs() < 0.005, "{}: {got}", d.text);
        }
        assert!(s.spread < 0.002, "{}", s.spread);
        // and back
        for u in [0.0, 300.0, 600.0, 1000.0] {
            assert!((st.x.units(st.x.metres(u)) - u).abs() < 1e-9);
            assert!((st.y.units(st.y.metres(u)) - u).abs() < 1e-9);
        }
    }

    #[test]
    fn to_scale_when_they_agree() {
        let d = |t: &str, m: f64, along_x: bool, from: f64, to: f64| Dimension {
            text: t.into(),
            metres: m,
            along_x,
            from,
            to,
            at: 0.0,
            thickness: 1.0,
            label: (0.0, 0.0, 1.0, 1.0),
        };
        let dims = [
            d("4,00", 4.0, true, 0.0, 400.0),
            d("2,50", 2.5, false, 0.0, 251.0),
            d("6,00", 6.0, true, 0.0, 598.0),
        ];
        let s = scale_from(&dims).unwrap();
        assert!(
            matches!(s.fit, Fit::Uniform(v) if (v - 0.01).abs() < 1e-4),
            "{:?}",
            s.fit
        );
        // a misread number among several of one axis is dropped
        let dims = [
            d("4,00", 4.0, true, 0.0, 400.0),
            d("6,00", 6.0, true, 0.0, 600.0),
            d("8,00", 8.0, true, 0.0, 800.0),
            d("9,00", 9.0, true, 0.0, 300.0),
        ];
        let s = scale_from(&dims).unwrap();
        assert_eq!(s.dropped.len(), 1);
        assert!(matches!(s.fit, Fit::Uniform(v) if (v - 0.01).abs() < 1e-9));
    }
}
