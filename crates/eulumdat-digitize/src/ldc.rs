//! Light distribution curves (LDC) from datasheet graphics: a polar
//! diagram (rings of equal intensity around the light centre, γ = 0 pointing
//! down) or a Cartesian one (intensity over the angle). The axes come from the
//! numbers (ring values, angle ticks); a curve per C-plane pair is sampled
//! every degree of γ on both sides; [`table`](crate::ldc::table) turns one or
//! two curves into an intensity table (C × γ, cd/klm) for an LDT.
//!
//! Page coordinates as in [`crate::pdf`]: points, origin top-left, y down.

use crate::chart::{label_number, Axis, Calibration, Candidate, CurveSource, PlacedImage, Rect};
use crate::pdf::{PathItem, TextRun};

/// A polar diagram's frame: its centre and radius → intensity.
#[derive(Debug, Clone, PartialEq)]
pub struct PolarFrame {
    pub centre: (f64, f64),
    /// Intensity from the distance to the centre.
    pub radius: Axis,
    /// Ring radii found (page units), smallest first.
    pub rings: Vec<f64>,
    /// `(radius, value)` of the ring numbers used.
    pub labels: Vec<(f64, f64)>,
}

/// What the box holds.
#[derive(Debug, Clone, PartialEq)]
pub enum LdcFrame {
    Polar(PolarFrame),
    /// x = angle in degrees, y = intensity (when its numbers were read).
    Cartesian(Calibration),
}

/// A circle among the paths: centre and radius (closed, ≥ 12 points, every
/// point within 3 % of the mean radius).
fn circle_of(points: &[(f64, f64)]) -> Option<((f64, f64), f64)> {
    if points.len() < 12 {
        return None;
    }
    let (first, last) = (points[0], points[points.len() - 1]);
    // a closed path repeats its first point: count it once
    let span = points
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let closed = (first.0 - last.0).hypot(first.1 - last.1) < 0.02 * (span.1 - span.0).max(1e-9);
    // closing points equal to the first (the last arc ends where it began,
    // and "h" adds the first point again): count the start once
    let mut end = points.len();
    if closed {
        while end > 1
            && (points[end - 1].0 - first.0).hypot(points[end - 1].1 - first.1)
                < 1e-6 * (span.1 - span.0).max(1.0)
        {
            end -= 1;
        }
    }
    let pts = &points[..end];
    let n = pts.len() as f64;
    let (cx, cy) = pts
        .iter()
        .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    let d: Vec<f64> = pts.iter().map(|p| (p.0 - cx).hypot(p.1 - cy)).collect();
    let mean = d.iter().sum::<f64>() / n;
    let round = d.iter().all(|r| (r - mean).abs() < 0.03 * mean);
    (closed && round && mean > 4.0).then_some(((cx, cy), mean))
}

/// Find a polar diagram in `rect`: at least two concentric circles, and
/// numbers next to them giving the intensity of each ring (angle labels with
/// "°" are not ring values).
pub fn polar_frame(paths: &[PathItem], texts: &[TextRun], rect: Rect) -> Option<PolarFrame> {
    let circles: Vec<((f64, f64), f64)> = paths
        .iter()
        .flat_map(|p| p.subpaths.iter())
        .filter_map(|sp| circle_of(sp))
        .filter(|(c, r)| rect.contains(c.0, c.1) && *r < rect.width().max(rect.height()))
        .collect();
    // the largest group sharing a centre
    let mut best: Vec<((f64, f64), f64)> = Vec::new();
    for (c, r) in &circles {
        let group: Vec<((f64, f64), f64)> = circles
            .iter()
            .filter(|(c2, r2)| (c.0 - c2.0).hypot(c.1 - c2.1) < 0.02 * r.max(*r2))
            .copied()
            .collect();
        if group.len() > best.len() {
            best = group;
        }
    }
    if best.len() < 2 {
        return None;
    }
    let n = best.len() as f64;
    let centre = best
        .iter()
        .fold((0.0, 0.0), |a, (c, _)| (a.0 + c.0 / n, a.1 + c.1 / n));
    let mut rings: Vec<f64> = best.iter().map(|(_, r)| *r).collect();
    rings.sort_by(f64::total_cmp);
    rings.dedup_by(|a, b| (*a - *b).abs() < 0.01 * b.max(1.0));
    let spacing = rings
        .windows(2)
        .map(|w| w[1] - w[0])
        .fold(f64::MAX, f64::min)
        .min(rings[0]);
    // the number nearest to each ring
    let nums: Vec<(f64, f64)> = texts
        .iter()
        .filter(|t| !t.text.contains('°'))
        .filter_map(|t| {
            let v = label_number(&t.text)?;
            let (x, y) = t.centre();
            rect.contains(x, y)
                .then_some(((x - centre.0).hypot(y - centre.1), v))
        })
        .collect();
    let mut labels: Vec<(f64, f64)> = Vec::new();
    for r in &rings {
        if let Some((_, v)) = nums
            .iter()
            // numbers sit next to their ring (outside or inside), closer to it
            // than to the next one
            .filter(|(d, _)| (d - r).abs() < 0.6 * spacing)
            .min_by(|a, b| (a.0 - r).abs().total_cmp(&(b.0 - r).abs()))
        {
            labels.push((*r, *v));
        }
    }
    labels.dedup_by(|a, b| a.1 == b.1);
    if labels.len() < 2 || !labels.windows(2).all(|w| w[1].1 > w[0].1) {
        return None;
    }
    let (radius, resid) = Axis::fit(&labels)?;
    let span = labels[labels.len() - 1].1 - labels[0].1;
    (radius.a > 0.0 && resid < 0.05 * span).then_some(PolarFrame {
        centre,
        radius,
        rings,
        labels,
    })
}

/// Polar first (it has circles), else angle numbers along x.
pub fn frame(paths: &[PathItem], texts: &[TextRun], rect: Rect) -> Option<LdcFrame> {
    if let Some(p) = polar_frame(paths, texts, rect) {
        return Some(LdcFrame::Polar(p));
    }
    crate::chart::calibrate_angles(texts, rect).map(LdcFrame::Cartesian)
}

/// Curves of a polar diagram: like [`crate::chart::vector_candidates`], without
/// the rings and the radial grid lines (straight lines through the centre).
pub fn polar_candidates(paths: &[PathItem], rect: Rect, f: &PolarFrame) -> Vec<Candidate> {
    let is_grid = |sp: &Vec<(f64, f64)>| -> bool {
        if let Some((c, r)) = circle_of(sp) {
            let concentric = (c.0 - f.centre.0).hypot(c.1 - f.centre.1) < 0.02 * r;
            if concentric {
                return true;
            }
        }
        // a straight line whose extension passes the centre
        if sp.len() == 2 {
            let ((x0, y0), (x1, y1)) = (sp[0], sp[1]);
            let len = (x1 - x0).hypot(y1 - y0);
            if len > 0.0 {
                let dist =
                    ((x1 - x0) * (y0 - f.centre.1) - (x0 - f.centre.0) * (y1 - y0)).abs() / len;
                return dist < 0.5;
            }
        }
        false
    };
    // a curve spans a good part of the diagram and stays near it (a legend
    // swatch of the same colour beside the diagram does neither)
    let outer = f.rings.last().copied().unwrap_or(1.0);
    let part_of_diagram = |sp: &Vec<(f64, f64)>| -> bool {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut far: f64 = 0.0;
        for p in sp {
            x0 = x0.min(p.0);
            y0 = y0.min(p.1);
            x1 = x1.max(p.0);
            y1 = y1.max(p.1);
            far = far.max((p.0 - f.centre.0).hypot(p.1 - f.centre.1));
        }
        (x1 - x0).hypot(y1 - y0) >= 0.3 * outer && far <= 1.8 * outer
    };
    let kept: Vec<PathItem> = paths
        .iter()
        .map(|p| PathItem {
            subpaths: p
                .subpaths
                .iter()
                .filter(|sp| !is_grid(sp) && part_of_diagram(sp))
                .cloned()
                .collect(),
            ..p.clone()
        })
        .filter(|p| !p.subpaths.is_empty())
        .collect();
    crate::chart::vector_candidates(&kept, rect)
}

/// A curve's intensities every degree of γ (0…180) on its two sides:
/// `right` = the first C-plane of the pair (C0 or C90), `left` = the second
/// (C180 or C270). `None` where the curve gives nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct HalfPlanes {
    pub gammas: Vec<f64>,
    pub right: Vec<Option<f64>>,
    pub left: Vec<Option<f64>>,
}

impl HalfPlanes {
    /// Mean of both sides where both exist.
    fn mean(&self, i: usize) -> Option<f64> {
        match (self.right[i], self.left[i]) {
            (Some(a), Some(b)) => Some((a + b) / 2.0),
            (a, b) => a.or(b),
        }
    }

    /// The two sides differ by more than `share` of the peak somewhere.
    pub fn asymmetric(&self, share: f64) -> bool {
        let peak = self
            .right
            .iter()
            .chain(&self.left)
            .flatten()
            .fold(0.0, |a: f64, b| a.max(*b));
        self.right
            .iter()
            .zip(&self.left)
            .any(|(a, b)| matches!((a, b), (Some(a), Some(b)) if (a - b).abs() > share * peak))
    }
}

/// Unit vector of γ on one side (y down: γ = 0 points down).
fn ray(gamma_deg: f64, right: bool) -> (f64, f64) {
    let g = gamma_deg.to_radians();
    (if right { g.sin() } else { -g.sin() }, g.cos())
}

/// Sample a vector curve of a polar diagram: per γ and side the farthest
/// crossing of the ray from the centre.
pub fn sample_polar(lines: &[Vec<(f64, f64)>], f: &PolarFrame) -> HalfPlanes {
    let gammas: Vec<f64> = (0..=180).map(|g| g as f64).collect();
    let at = |gamma: f64, right: bool| -> Option<f64> {
        let (dx, dy) = ray(gamma, right);
        let (cx, cy) = f.centre;
        let mut best: Option<f64> = None;
        for l in lines {
            for s in l.windows(2) {
                let (p0, p1) = (s[0], s[1]);
                let (ex, ey) = (p1.0 - p0.0, p1.1 - p0.1);
                let den = dx * ey - dy * ex;
                let (wx, wy) = (p0.0 - cx, p0.1 - cy);
                if den.abs() < 1e-9 * ex.hypot(ey).max(1e-9) {
                    // parallel: on the ray itself (a curve along the horizon)
                    // counts with its farther end
                    if (wx * dy - wy * dx).abs() < 0.3 {
                        for q in [p0, p1] {
                            let t = (q.0 - cx) * dx + (q.1 - cy) * dy;
                            if t >= 0.0 {
                                best = Some(best.map_or(t, |b: f64| b.max(t)));
                            }
                        }
                    }
                    continue;
                }
                let t = (wx * ey - wy * ex) / den;
                let u = (wx * dy - wy * dx) / den;
                if t >= -1e-9 && (-1e-9..=1.0 + 1e-9).contains(&u) {
                    best = Some(best.map_or(t, |b: f64| b.max(t)));
                }
            }
        }
        best.map(|t| f.radius.value(t.max(0.0)).max(0.0))
    };
    HalfPlanes {
        right: gammas.iter().map(|g| at(*g, true)).collect(),
        left: gammas.iter().map(|g| at(*g, false)).collect(),
        gammas,
    }
}

/// Sample a curve drawn in a picture of a polar diagram: per γ and side the
/// farthest pixel of `colour` along the ray.
pub fn sample_polar_raster(
    img: &PlacedImage<'_>,
    colour: [u8; 3],
    tolerance: f64,
    f: &PolarFrame,
) -> HalfPlanes {
    let gammas: Vec<f64> = (0..=180).map(|g| g as f64).collect();
    let r_max = f.rings.last().copied().unwrap_or(0.0) * 1.15;
    let step = ((img.x1 - img.x0) / img.width as f64).abs().max(1e-3) * 0.5;
    let at = |gamma: f64, right: bool| -> Option<f64> {
        let (dx, dy) = ray(gamma, right);
        let mut best: Option<f64> = None;
        let mut t = 0.0;
        while t <= r_max {
            let (x, y) = (f.centre.0 + dx * t, f.centre.1 + dy * t);
            if let Some(c) = img.colour_at(x, y) {
                let d = ((c[0] as f64 - colour[0] as f64).powi(2)
                    + (c[1] as f64 - colour[1] as f64).powi(2)
                    + (c[2] as f64 - colour[2] as f64).powi(2))
                .sqrt();
                if d <= tolerance {
                    best = Some(t);
                }
            }
            t += step;
        }
        best.map(|t| f.radius.value(t).max(0.0))
    };
    HalfPlanes {
        right: gammas.iter().map(|g| at(*g, true)).collect(),
        left: gammas.iter().map(|g| at(*g, false)).collect(),
        gammas,
    }
}

/// A Cartesian intensity curve (x in degrees, as sampled by
/// `chart::sample_*`, 1° steps) as half-planes: positive angles = right,
/// negative = left; a chart of 0…90 or 0…180 only gives the right side,
/// used for both.
pub fn cartesian_half_planes(angles: &[f64], values: &[f64]) -> HalfPlanes {
    let gammas: Vec<f64> = (0..=180).map(|g| g as f64).collect();
    let lookup = |a: f64| -> Option<f64> {
        angles
            .iter()
            .position(|x| (x - a).abs() < 0.5)
            .map(|i| values[i])
    };
    let right: Vec<Option<f64>> = gammas.iter().map(|g| lookup(*g)).collect();
    let mut left: Vec<Option<f64>> = gammas.iter().map(|g| lookup(-*g)).collect();
    if left.iter().skip(1).all(Option::is_none) {
        left = right.clone();
    }
    HalfPlanes {
        gammas,
        right,
        left,
    }
}

/// An intensity table for an LDT.
#[derive(Debug, Clone, PartialEq)]
pub struct LdcTable {
    /// EULUMDAT symmetry: 1 rotational (one curve), 0 none (two curves).
    pub symmetry: u8,
    pub c_angles: Vec<f64>,
    pub g_angles: Vec<f64>,
    /// One row per C-angle (one row for symmetry 1), values on `g_angles`.
    pub intensities: Vec<Vec<f64>>,
}

/// How the curve values are scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Relative (%, or any scale): the table is scaled to 1000 lm.
    Relative,
    /// cd/klm already (polar diagrams of luminaire datasheets).
    CdPerKlm,
    /// Candela of the luminaire at `lamp_lm` lumens.
    Candela,
}

/// γ step of the table, degrees.
pub const G_STEP: f64 = 2.5;
/// C step between the principal planes, degrees.
pub const C_STEP: f64 = 15.0;

fn at_step(h: &HalfPlanes, right: bool, g: f64) -> f64 {
    let side = if right { &h.right } else { &h.left };
    // linear between the 1° samples; missing = 0
    let i = g.floor() as usize;
    let a = side.get(i).copied().flatten().unwrap_or(0.0);
    let b = side.get(i + 1).copied().flatten().unwrap_or(0.0);
    a + (b - a) * (g - i as f64)
}

/// Flux of a table in lm per unit intensity (zones of the γ grid; C rows
/// equally spaced, or one row = rotational).
fn table_flux(t: &LdcTable) -> f64 {
    let dg = G_STEP.to_radians();
    let row_flux = |row: &[f64]| -> f64 {
        row.iter()
            .enumerate()
            .map(|(i, v)| {
                let g = t.g_angles[i].to_radians();
                // zone of ±half a step (clamped at the poles)
                let (lo, hi) = (
                    (g - dg / 2.0).max(0.0),
                    (g + dg / 2.0).min(std::f64::consts::PI),
                );
                v * 2.0 * std::f64::consts::PI * (lo.cos() - hi.cos())
            })
            .sum()
    };
    let n = t.intensities.len() as f64;
    t.intensities.iter().map(|r| row_flux(r)).sum::<f64>() / n
}

/// One curve → a rotationally symmetric table (both sides averaged); two
/// curves → 24 C-planes: C0 / C180 from the first curve's right / left,
/// C90 / C270 from the second's, the planes between by cos² / sin².
/// Values in cd/klm (see [`Unit`]; `lamp_lm` for [`Unit::Candela`]).
pub fn table(
    first: &HalfPlanes,
    second: Option<&HalfPlanes>,
    unit: Unit,
    lamp_lm: f64,
) -> LdcTable {
    let g_angles: Vec<f64> = (0..=(180.0 / G_STEP) as usize)
        .map(|k| k as f64 * G_STEP)
        .collect();
    let mut t = match second {
        None => {
            let row = g_angles
                .iter()
                .map(|g| {
                    let i = g.floor() as usize;
                    let a = first.mean(i).unwrap_or(0.0);
                    let b = if i + 1 < first.gammas.len() {
                        first.mean(i + 1).unwrap_or(0.0)
                    } else {
                        a
                    };
                    a + (b - a) * (g - i as f64)
                })
                .collect();
            LdcTable {
                symmetry: 1,
                c_angles: vec![0.0],
                g_angles: g_angles.clone(),
                intensities: vec![row],
            }
        }
        Some(s) => {
            let c_angles: Vec<f64> = (0..(360.0 / C_STEP) as usize)
                .map(|k| k as f64 * C_STEP)
                .collect();
            // principal planes: C0, C90, C180, C270
            let plane = |c: f64, g: f64| -> f64 {
                match c as i64 {
                    0 => at_step(first, true, g),
                    90 => at_step(s, true, g),
                    180 => at_step(first, false, g),
                    _ => at_step(s, false, g),
                }
            };
            let intensities = c_angles
                .iter()
                .map(|&c| {
                    let q = (c / 90.0).floor() * 90.0;
                    let next = (q + 90.0) % 360.0;
                    let w = ((c - q) / 90.0 * std::f64::consts::FRAC_PI_2).sin().powi(2);
                    g_angles
                        .iter()
                        .map(|&g| plane(q, g) * (1.0 - w) + plane(next, g) * w)
                        .collect()
                })
                .collect();
            LdcTable {
                symmetry: 0,
                c_angles,
                g_angles: g_angles.clone(),
                intensities,
            }
        }
    };
    let scale = match unit {
        Unit::CdPerKlm => 1.0,
        Unit::Candela => 1000.0 / lamp_lm.max(1e-9),
        Unit::Relative => {
            let flux = table_flux(&t);
            if flux > 0.0 {
                1000.0 / flux
            } else {
                1.0
            }
        }
    };
    for row in &mut t.intensities {
        for v in row.iter_mut() {
            *v = (*v * scale * 10.0).round() / 10.0;
        }
    }
    t
}

/// Candidates for a frame: polar curves, or the Cartesian ones.
pub fn candidates(paths: &[PathItem], rect: Rect, frame: &LdcFrame) -> Vec<Candidate> {
    match frame {
        LdcFrame::Polar(p) => polar_candidates(paths, rect, p),
        LdcFrame::Cartesian(_) => crate::chart::vector_candidates(paths, rect),
    }
}

/// Sample a vector candidate in its frame.
pub fn sample(c: &Candidate, frame: &LdcFrame, rect: Rect) -> Option<HalfPlanes> {
    let CurveSource::Vector(lines) = &c.source else {
        return None;
    };
    match frame {
        LdcFrame::Polar(p) => Some(sample_polar(lines, p)),
        LdcFrame::Cartesian(cal) => {
            let s = crate::chart::sample_vector_absolute(lines, cal, rect)?;
            Some(cartesian_half_planes(&s.0, &s.1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(c: (f64, f64), r: f64) -> Vec<(f64, f64)> {
        (0..=32)
            .map(|k| {
                let a = k as f64 / 32.0 * std::f64::consts::TAU;
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            })
            .collect()
    }

    #[test]
    fn circles_and_rings() {
        let c = (200.0, 300.0);
        assert!(circle_of(&circle(c, 50.0)).is_some());
        // a square is not a circle
        let sq = vec![
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (0.0, 10.0),
            (0.0, 0.0),
        ];
        assert!(circle_of(&sq).is_none());
    }

    #[test]
    fn rotational_table_scales_to_1000_lm() {
        // a cosine (Lambertian) curve: I(γ) = cos γ below the horizon
        let gammas: Vec<f64> = (0..=180).map(|g| g as f64).collect();
        let v: Vec<Option<f64>> = gammas
            .iter()
            .map(|g| {
                Some(if *g <= 90.0 {
                    g.to_radians().cos()
                } else {
                    0.0
                })
            })
            .collect();
        let h = HalfPlanes {
            gammas,
            right: v.clone(),
            left: v,
        };
        let t = table(&h, None, Unit::Relative, 0.0);
        assert_eq!(t.symmetry, 1);
        // Lambertian: I0 = Φ / π → 1000 / π ≈ 318.3 cd/klm
        assert!(
            (t.intensities[0][0] - 318.3).abs() < 2.0,
            "{}",
            t.intensities[0][0]
        );
    }
}
