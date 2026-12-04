//! The straight lines of a picture: horizontal and vertical runs of dark
//! pixels (a plan drawn on the axes), as segments in drawing units, and
//! those of a wing turned off the axes ([`turned_angles`],
//! [`turned_lines`]). Rows
//! (columns) whose runs have the same ends (± 2 px) make one stroke; its
//! thickness is the number of rows. Strokes shorter than `min_len` pixels
//! or thicker than half their length (the other direction of a bar) are
//! left out. Slanted lines (door swings, leaders, hatching) give nothing.

use super::{Ink, Seg};

/// A stroke in pixels: along from `a0` to `a1` (inclusive), across from
/// `c0` to `c1` (inclusive).
#[derive(Debug, Clone, Copy)]
struct Stroke {
    a0: usize,
    a1: usize,
    c0: usize,
    c1: usize,
}

/// Runs along one direction: `at(along, across)` says whether a pixel is
/// dark; `n_along` × `n_across` pixels.
fn strokes(
    n_along: usize,
    n_across: usize,
    at: impl Fn(usize, usize) -> bool,
    min_len: usize,
) -> Vec<Stroke> {
    let mut done = Vec::new();
    let mut open: Vec<Stroke> = Vec::new();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for c in 0..n_across {
        runs.clear();
        let mut a = 0;
        while a < n_along {
            if at(a, c) {
                let s = a;
                while a < n_along && at(a, c) {
                    a += 1;
                }
                if a - s >= min_len {
                    runs.push((s, a - 1));
                }
            }
            a += 1;
        }
        let mut next: Vec<Stroke> = Vec::with_capacity(runs.len());
        for &(s, e) in &runs {
            match open
                .iter()
                .position(|o| o.c1 + 1 == c && o.a0.abs_diff(s) <= 2 && o.a1.abs_diff(e) <= 2)
            {
                Some(k) => {
                    let mut o = open.swap_remove(k);
                    o.a0 = o.a0.min(s);
                    o.a1 = o.a1.max(e);
                    o.c1 = c;
                    next.push(o);
                }
                None => next.push(Stroke {
                    a0: s,
                    a1: e,
                    c0: c,
                    c1: c,
                }),
            }
        }
        done.append(&mut open);
        open = next;
    }
    done.append(&mut open);
    done.retain(|s| {
        let (len, thick) = (s.a1 - s.a0 + 1, s.c1 - s.c0 + 1);
        len >= min_len && 2 * thick <= len
    });
    done
}

/// The picture's horizontal and vertical lines at least `min_len` pixels
/// long, in drawing units (the ink's frame), on `layer`; width = thickness.
pub fn picture_lines(ink: &Ink, min_len: usize, layer: usize) -> Vec<Seg> {
    let (w, h) = (ink.width, ink.height);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let (fx0, fy0, fx1, fy1) = ink.frame;
    let (ux, uy) = ((fx1 - fx0) / w as f64, (fy1 - fy0) / h as f64);
    let mut out = Vec::new();
    for s in strokes(w, h, |x, y| ink.dark[y * w + x], min_len) {
        let y = fy0 + (s.c0 + s.c1 + 1) as f64 / 2.0 * uy;
        out.push(Seg {
            a: (fx0 + s.a0 as f64 * ux, y),
            b: (fx0 + (s.a1 + 1) as f64 * ux, y),
            layer,
            width: (s.c1 - s.c0 + 1) as f64 * uy.abs(),
        });
    }
    for s in strokes(h, w, |y, x| ink.dark[y * w + x], min_len) {
        let x = fx0 + (s.c0 + s.c1 + 1) as f64 / 2.0 * ux;
        out.push(Seg {
            a: (x, fy0 + s.a0 as f64 * uy),
            b: (x, fy0 + (s.a1 + 1) as f64 * uy),
            layer,
            width: (s.c1 - s.c0 + 1) as f64 * ux.abs(),
        });
    }
    out
}

/// The directions of the picture's straight lines besides the axes
/// (degrees in (−45, 45], not within 3° of 0): the angles at which the dark
/// pixels, projected across, pile up into sharp peaks (lines along the
/// angle or square to it); dots and dithering spread evenly.
pub fn turned_angles(ink: &Ink) -> Vec<f64> {
    let (w, h) = (ink.width, ink.height);
    let dark: Vec<(f64, f64)> = {
        let n = ink.dark.iter().filter(|d| **d).count();
        let step = (n / 150_000).max(1);
        ink.dark
            .iter()
            .enumerate()
            .filter(|(_, d)| **d)
            .step_by(step)
            .map(|(i, _)| ((i % w) as f64, (i / w) as f64))
            .collect()
    };
    if dark.len() < 500 {
        return Vec::new();
    }
    let span = (w + h) as f64 * 1.5;
    let size = (2.0 * span) as usize + 2;
    let mut a_hist = vec![0u32; size];
    let mut b_hist = vec![0u32; size];
    // score per half degree from −44.5° to 45°
    let angles: Vec<f64> = (-89..=90).map(|k| k as f64 * 0.5).collect();
    let score: Vec<f64> = angles
        .iter()
        .map(|&a| {
            let (sa, ca) = a.to_radians().sin_cos();
            a_hist.iter_mut().for_each(|c| *c = 0);
            b_hist.iter_mut().for_each(|c| *c = 0);
            for &(x, y) in &dark {
                let n = (-x * sa + y * ca + span) as usize;
                let m = (x * ca + y * sa + span) as usize;
                a_hist[n.min(size - 1)] += 1;
                b_hist[m.min(size - 1)] += 1;
            }
            a_hist
                .iter()
                .chain(b_hist.iter())
                .map(|&c| (c as f64) * (c as f64))
                .sum::<f64>()
        })
        .collect();
    let mut sorted = score.clone();
    sorted.sort_by(f64::total_cmp);
    let base = sorted[sorted.len() / 2];

    let n = angles.len();
    let mut out = Vec::new();
    for i in 0..n {
        let a = angles[i];
        if a.abs() < 3.0 || a.abs() > 42.0 {
            continue;
        }
        let top =
            (1..=4).all(|k| score[i] >= score[(i + k) % n] && score[i] >= score[(i + n - k) % n]);
        if top && score[i] >= 1.15 * base {
            out.push(a);
        }
    }
    out
}

/// The lines of the picture that run at `angle` degrees (and square to
/// it): [`picture_lines`] of the picture turned onto them, turned back.
pub fn turned_lines(ink: &Ink, angle: f64, min_len: usize, layer: usize) -> Vec<Seg> {
    let (w, h) = (ink.width, ink.height);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let (sa, ca) = angle.to_radians().sin_cos();
    let wr = (w as f64 * ca.abs() + h as f64 * sa.abs()).ceil() as usize;
    let hr = (w as f64 * sa.abs() + h as f64 * ca.abs()).ceil() as usize;
    // turned grid → picture pixels
    let to_src = |u: f64, v: f64| {
        let (du, dv) = (u - wr as f64 / 2.0, v - hr as f64 / 2.0);
        (
            ca * du - sa * dv + w as f64 / 2.0,
            sa * du + ca * dv + h as f64 / 2.0,
        )
    };
    let mut dark = vec![false; wr * hr];
    for v in 0..hr {
        for u in 0..wr {
            let (x, y) = to_src(u as f64 + 0.5, v as f64 + 0.5);
            if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
                dark[v * wr + u] = ink.dark[y as usize * w + x as usize];
            }
        }
    }
    let (fx0, fy0, fx1, fy1) = ink.frame;
    let (ux, uy) = ((fx1 - fx0) / w as f64, (fy1 - fy0) / h as f64);
    let back = |u: f64, v: f64| {
        let (x, y) = to_src(u, v);
        (fx0 + x * ux, fy0 + y * uy)
    };
    let mut out = Vec::new();
    for s in strokes(wr, hr, |x, y| dark[y * wr + x], min_len) {
        let v = (s.c0 + s.c1 + 1) as f64 / 2.0;
        out.push(Seg {
            a: back(s.a0 as f64, v),
            b: back((s.a1 + 1) as f64, v),
            layer,
            width: (s.c1 - s.c0 + 1) as f64 * ux.abs(),
        });
    }
    for s in strokes(hr, wr, |y, x| dark[y * wr + x], min_len) {
        let u = (s.c0 + s.c1 + 1) as f64 / 2.0;
        out.push(Seg {
            a: back(u, s.a0 as f64),
            b: back(u, (s.a1 + 1) as f64),
            layer,
            width: (s.c1 - s.c0 + 1) as f64 * uy.abs(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_a_box_and_a_bar() {
        // a 2 px box outline 40 × 30 and a solid bar 30 × 6
        let (w, h) = (80, 60);
        let mut dark = vec![false; w * h];
        let mut set = |x: usize, y: usize| dark[y * w + x] = true;
        for x in 5..45 {
            for t in 0..2 {
                set(x, 5 + t);
                set(x, 33 + t);
            }
        }
        for y in 5..35 {
            for t in 0..2 {
                set(5 + t, y);
                set(43 + t, y);
            }
        }
        for x in 40..70 {
            for y in 45..51 {
                set(x, y);
            }
        }
        let ink = Ink {
            width: w,
            height: h,
            grey: vec![255; w * h],
            dark,
            frame: (0.0, 0.0, w as f64, h as f64),
        };
        let l = picture_lines(&ink, 10, 0);
        let horiz: Vec<_> = l.iter().filter(|s| s.a.1 == s.b.1).collect();
        let vert: Vec<_> = l.iter().filter(|s| s.a.0 == s.b.0).collect();
        // box top / bottom and the bar (6 thick)
        assert_eq!(horiz.len(), 3, "{horiz:?}");
        assert!(horiz
            .iter()
            .any(|s| s.a == (5.0, 6.0) && s.b == (45.0, 6.0) && s.width == 2.0));
        assert!(horiz.iter().any(|s| s.width == 6.0 && s.a.0 == 40.0));
        // box sides only: the bar's columns are thicker than half their length
        assert_eq!(vert.len(), 2, "{vert:?}");
    }
    #[test]
    fn lines_of_a_turned_box() {
        // a box 60 × 40 px with 3 px sides, turned by 20°
        let (w, h) = (120, 110);
        let mut dark = vec![false; w * h];
        let (sa, ca) = 20f64.to_radians().sin_cos();
        for y in 0..h {
            for x in 0..w {
                // into the box's own frame
                let (dx, dy) = (x as f64 + 0.5 - 60.0, y as f64 + 0.5 - 55.0);
                let (u, v) = (ca * dx + sa * dy, -sa * dx + ca * dy);
                let inner = u.abs() < 27.0 && v.abs() < 17.0;
                let outer = u.abs() < 30.0 && v.abs() < 20.0;
                dark[y * w + x] = outer && !inner;
            }
        }
        let ink = Ink {
            width: w,
            height: h,
            grey: vec![255; w * h],
            dark,
            frame: (0.0, 0.0, w as f64, h as f64),
        };
        let angles = turned_angles(&ink);
        assert!(angles.iter().any(|a| (a - 20.0).abs() <= 1.5), "{angles:?}");
        let l = turned_lines(&ink, 20.0, 10, 0);
        // the long sides: about 60 px long at 20°
        let long: Vec<_> = l
            .iter()
            .filter(|s| ((s.b.0 - s.a.0).powi(2) + (s.b.1 - s.a.1).powi(2)).sqrt() > 50.0)
            .collect();
        assert!(long.len() >= 2, "{l:?}");
        for s in long {
            let a = (s.b.1 - s.a.1)
                .atan2(s.b.0 - s.a.0)
                .to_degrees()
                .rem_euclid(180.0);
            assert!((a - 20.0).abs() < 2.0 || (a - 110.0).abs() < 2.0, "{a}");
        }
    }
}
