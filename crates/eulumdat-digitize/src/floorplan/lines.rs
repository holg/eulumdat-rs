//! The straight lines of a picture: horizontal and vertical runs of dark
//! pixels (a plan drawn on the axes), as segments in drawing units. Rows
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
}
