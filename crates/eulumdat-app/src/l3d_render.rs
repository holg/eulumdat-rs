//! A picture of an L3D model (a luminaire's 3D geometry, as GLDF files
//! carry it): its triangles drawn with a z-buffer from a view that turns
//! around the model, the light-emitting faces bright, a fine outline where
//! the depth jumps; as a PNG with a transparent ground. Software only, so
//! the same picture on the web, the desktop and the Mac, no GPU host.

use eulumdat_scene::mesh::{LuminaireMesh, TRI_LUMINOUS};

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-12 {
        mul(a, 1.0 / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// The model: its triangles (luminaire frame, Y up, metres), which are
/// light-emitting, its bounds.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub tris: Vec<([V3; 3], bool)>,
    pub bmin: V3,
    pub bmax: V3,
    /// Its light-emitting objects (LEOs).
    pub leos: usize,
}

impl Model {
    /// Its size in millimetres (x, y, z), for a caption.
    pub fn size_mm(&self) -> V3 {
        mul(sub(self.bmax, self.bmin), 1000.0)
    }
}

/// The model in an L3D file's bytes (`None` when it holds none).
pub fn model(l3d: &[u8]) -> Option<Model> {
    let source = eulumdat_scene::l3d::mesh_source_from_l3d(l3d)?;
    let mesh = LuminaireMesh::from_source(&source)?;
    let tris: Vec<([V3; 3], bool)> = mesh
        .tris
        .iter()
        .map(|t| {
            let v0 = [t.v0[0], t.v0[1], t.v0[2]];
            let e1 = [t.e1[0], t.e1[1], t.e1[2]];
            let e2 = [t.e2[0], t.e2[1], t.e2[2]];
            let luminous = t.v0[3].to_bits() & TRI_LUMINOUS != 0;
            ([v0, add(v0, e1), add(v0, e2)], luminous)
        })
        .collect();
    let (bmin, bmax) = robust_bounds(&tris).unwrap_or((mesh.bmin.to_array(), mesh.bmax.to_array()));
    Some(Model {
        tris,
        bmin,
        bmax,
        leos: source.faces.len(),
    })
}

/// The bounds of most of the model: from the 1st to the 99th percentile of
/// the triangles' centres on each axis (a few stray vertices far away, as
/// some L3D files carry, would make the model a dot in its picture).
fn robust_bounds(tris: &[([V3; 3], bool)]) -> Option<(V3, V3)> {
    if tris.is_empty() {
        return None;
    }
    let mut lo = [0.0f32; 3];
    let mut hi = [0.0f32; 3];
    for axis in 0..3 {
        let mut c: Vec<f32> = tris
            .iter()
            .map(|(v, _)| (v[0][axis] + v[1][axis] + v[2][axis]) / 3.0)
            .collect();
        c.sort_by(|a, b| a.total_cmp(b));
        let at = |q: f32| c[((c.len() - 1) as f32 * q).round() as usize];
        let (a, b) = if c.len() >= 100 {
            (at(0.01), at(0.99))
        } else {
            (c[0], c[c.len() - 1])
        };
        // (the triangles reach a little past their centres)
        let pad = (b - a) * 0.04 + 1e-4;
        lo[axis] = a - pad;
        hi[axis] = b + pad;
    }
    Some((lo, hi))
}

/// Where the model is seen from: degrees around (0 = from the front, the
/// L3D's −Z), degrees above, and how close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub azimuth: f32,
    pub elevation: f32,
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        // (from below and aside: luminaires are mostly seen from under them)
        Self {
            azimuth: 35.0,
            elevation: -20.0,
            zoom: 1.0,
        }
    }
}

impl View {
    /// Turned by a drag of `dx` × `dy` units.
    pub fn dragged(self, dx: f32, dy: f32) -> Self {
        Self {
            azimuth: (self.azimuth + dx * 0.5).rem_euclid(360.0),
            elevation: (self.elevation + dy * 0.4).clamp(-89.0, 89.0),
            zoom: self.zoom,
        }
    }
}

/// The colours: housing (sRGB 0..1, the variant's RAL when it has one) and
/// the light-emitting faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub housing: V3,
    pub luminous: V3,
    pub outline: V3,
}

impl Default for Colours {
    fn default() -> Self {
        Self {
            housing: [0.80, 0.81, 0.83],
            luminous: [1.0, 0.95, 0.80],
            outline: [0.16, 0.17, 0.20],
        }
    }
}

/// RGBA pixels of the model (`w` × `h`, a transparent ground).
pub fn render(model: &Model, view: View, (w, h): (u32, u32), colours: Colours) -> Vec<u8> {
    // twice as fine, then averaged: smooth edges
    const SS: usize = 2;
    let (ww, hh) = (w as usize * SS, h as usize * SS);
    let mut zinv = vec![0.0f32; ww * hh];
    let mut rgb = vec![[0.0f32; 3]; ww * hh];

    let centre = mul(add(model.bmin, model.bmax), 0.5);
    let radius =
        (dot(sub(model.bmax, model.bmin), sub(model.bmax, model.bmin)).sqrt() * 0.5).max(1e-3);
    let (az, el) = (view.azimuth.to_radians(), view.elevation.to_radians());
    let dir = [el.cos() * az.sin(), el.sin(), -el.cos() * az.cos()];
    let fov = 30f32.to_radians();
    let distance = radius / (fov * 0.5).sin() * 1.15;
    let eye = add(centre, mul(dir, distance));
    let forward = norm(sub(centre, eye));
    let world_up = if forward[1].abs() > 0.99 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right = norm(cross(forward, world_up));
    let up = cross(right, forward);
    // the box's corners as seen: the picture is fitted to them
    let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for k in 0..8 {
        let q = [
            if k & 1 == 0 {
                model.bmin[0]
            } else {
                model.bmax[0]
            },
            if k & 2 == 0 {
                model.bmin[1]
            } else {
                model.bmax[1]
            },
            if k & 4 == 0 {
                model.bmin[2]
            } else {
                model.bmax[2]
            },
        ];
        let d = sub(q, eye);
        let z = dot(d, forward).max(radius * 0.05);
        let (u, v) = (dot(d, right) / z, dot(d, up) / z);
        u0 = u0.min(u);
        u1 = u1.max(u);
        v0 = v0.min(v);
        v1 = v1.max(v);
    }
    let fit = (ww as f32 * 0.9 / (u1 - u0).max(1e-6)).min(hh as f32 * 0.9 / (v1 - v0).max(1e-6));
    let focal = fit * view.zoom.max(0.1);
    let (uc, vc) = ((u0 + u1) * 0.5, (v0 + v1) * 0.5);
    let near = radius * 0.01;
    // a key light from above the viewer's left, a little fill from the eye
    let light = norm(add(
        add(mul(forward, -0.55), mul(up, 0.7)),
        mul(right, -0.45),
    ));

    for (v, luminous) in &model.tris {
        // to the eye's frame: x right, y up, z ahead
        let p: Vec<(f32, f32, f32)> = v
            .iter()
            .map(|q| {
                let d = sub(*q, eye);
                (dot(d, right), dot(d, up), dot(d, forward))
            })
            .collect();
        if p.iter().any(|(_, _, z)| *z <= near) {
            continue;
        }
        let s: Vec<(f32, f32, f32)> = p
            .iter()
            .map(|(x, y, z)| {
                (
                    ww as f32 * 0.5 + focal * (x / z - uc),
                    hh as f32 * 0.5 - focal * (y / z - vc),
                    1.0 / z,
                )
            })
            .collect();
        let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
        if area.abs() < 1e-6 {
            continue;
        }
        // the face's shade (both sides lit: L3D meshes do not agree on winding)
        let colour = if *luminous {
            colours.luminous
        } else {
            let mut n = norm(cross(sub(v[1], v[0]), sub(v[2], v[0])));
            if dot(n, sub(eye, v[0])) < 0.0 {
                n = mul(n, -1.0);
            }
            let k =
                0.32 + 0.55 * dot(n, light).max(0.0) + 0.13 * dot(n, mul(forward, -1.0)).max(0.0);
            mul(colours.housing, k.min(1.0))
        };
        let x0 = s
            .iter()
            .map(|q| q.0)
            .fold(f32::MAX, f32::min)
            .floor()
            .max(0.0) as usize;
        let x1 = s
            .iter()
            .map(|q| q.0)
            .fold(f32::MIN, f32::max)
            .ceil()
            .min(ww as f32 - 1.0);
        let y0 = s
            .iter()
            .map(|q| q.1)
            .fold(f32::MAX, f32::min)
            .floor()
            .max(0.0) as usize;
        let y1 = s
            .iter()
            .map(|q| q.1)
            .fold(f32::MIN, f32::max)
            .ceil()
            .min(hh as f32 - 1.0);
        if x1 < 0.0 || y1 < 0.0 {
            continue;
        }
        let (x1, y1) = (x1 as usize, y1 as usize);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            // where this row crosses the triangle: only those pixels
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for k in 0..3 {
                let (a, b) = (s[k], s[(k + 1) % 3]);
                if (a.1 <= py && py <= b.1) || (b.1 <= py && py <= a.1) {
                    if (b.1 - a.1).abs() < 1e-9 {
                        lo = lo.min(a.0.min(b.0));
                        hi = hi.max(a.0.max(b.0));
                    } else {
                        let x = a.0 + (py - a.1) * (b.0 - a.0) / (b.1 - a.1);
                        lo = lo.min(x);
                        hi = hi.max(x);
                    }
                }
            }
            if lo > hi {
                continue;
            }
            let xa = (lo - 0.5).ceil().max(x0 as f32) as usize;
            let xb = (hi - 0.5).floor().min(x1 as f32);
            if xb < xa as f32 {
                continue;
            }
            for x in xa..=xb as usize {
                let px = x as f32 + 0.5;
                let w0 = ((s[1].0 - px) * (s[2].1 - py) - (s[2].0 - px) * (s[1].1 - py)) / area;
                let w1 = ((s[2].0 - px) * (s[0].1 - py) - (s[0].0 - px) * (s[2].1 - py)) / area;
                let w2 = 1.0 - w0 - w1;
                let z = w0 * s[0].2 + w1 * s[1].2 + w2 * s[2].2;
                let i = y * ww + x;
                if z > zinv[i] {
                    zinv[i] = z;
                    rgb[i] = colour;
                }
            }
        }
    }

    // a fine outline where the depth jumps (or the model ends)
    let mut edge = vec![false; ww * hh];
    for y in 0..hh {
        for x in 0..ww {
            let i = y * ww + x;
            let z = zinv[i];
            if z == 0.0 {
                continue;
            }
            let jump = |j: usize| {
                let o = zinv[j];
                o == 0.0 || (o - z).abs() > z * 0.012
            };
            edge[i] = (x > 0 && jump(i - 1))
                || (x + 1 < ww && jump(i + 1))
                || (y > 0 && jump(i - ww))
                || (y + 1 < hh && jump(i + ww));
        }
    }

    // averaged down to the picture's size
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (mut c, mut a) = ([0.0f32; 3], 0.0f32);
            for dy in 0..SS {
                for dx in 0..SS {
                    let i = (y * SS + dy) * ww + x * SS + dx;
                    if zinv[i] == 0.0 {
                        continue;
                    }
                    let mut p = rgb[i];
                    if edge[i] {
                        p = add(mul(p, 0.45), mul(colours.outline, 0.55));
                    }
                    c = add(c, p);
                    a += 1.0;
                }
            }
            if a == 0.0 {
                continue;
            }
            let o = (y * w as usize + x) * 4;
            for k in 0..3 {
                out[o + k] = ((c[k] / a).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            out[o + 3] = ((a / (SS * SS) as f32) * 255.0).round() as u8;
        }
    }
    out
}

/// The picture as PNG bytes.
pub fn png(model: &Model, view: View, size: (u32, u32), colours: Colours) -> Vec<u8> {
    let pixels = render(model, view, size, colours);
    let mut bytes = Vec::new();
    if let Some(image) = image::RgbaImage::from_raw(size.0, size.1, pixels) {
        let _ = image.write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        );
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cube of 10 cm, its bottom face light-emitting.
    fn cube() -> Model {
        let c = |x: f32, y: f32, z: f32| [x * 0.05, y * 0.05, z * 0.05];
        let quad =
            |a: V3, b: V3, cc: V3, d: V3, lum: bool| vec![([a, b, cc], lum), ([a, cc, d], lum)];
        let mut tris = Vec::new();
        tris.extend(quad(
            c(-1., -1., -1.),
            c(1., -1., -1.),
            c(1., -1., 1.),
            c(-1., -1., 1.),
            true,
        ));
        tris.extend(quad(
            c(-1., 1., -1.),
            c(1., 1., -1.),
            c(1., 1., 1.),
            c(-1., 1., 1.),
            false,
        ));
        tris.extend(quad(
            c(-1., -1., -1.),
            c(-1., 1., -1.),
            c(-1., 1., 1.),
            c(-1., -1., 1.),
            false,
        ));
        tris.extend(quad(
            c(1., -1., -1.),
            c(1., 1., -1.),
            c(1., 1., 1.),
            c(1., -1., 1.),
            false,
        ));
        tris.extend(quad(
            c(-1., -1., -1.),
            c(1., -1., -1.),
            c(1., 1., -1.),
            c(-1., 1., -1.),
            false,
        ));
        tris.extend(quad(
            c(-1., -1., 1.),
            c(1., -1., 1.),
            c(1., 1., 1.),
            c(-1., 1., 1.),
            false,
        ));
        Model {
            tris,
            bmin: c(-1., -1., -1.),
            bmax: c(1., 1., 1.),
            leos: 1,
        }
    }

    #[test]
    fn a_model_is_drawn_and_the_ground_left_clear() {
        let m = cube();
        let (w, h) = (120, 90);
        let px = render(&m, View::default(), (w, h), Colours::default());
        let at = |x: u32, y: u32| &px[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize];
        assert_eq!(at(w / 2, h / 2)[3], 255, "the middle is the model");
        assert_eq!(at(0, 0)[3], 0, "the corner is clear");
        // seen from below, the light-emitting face shows (warm and bright)
        let below = render(
            &m,
            View {
                elevation: -80.0,
                ..View::default()
            },
            (w, h),
            Colours::default(),
        );
        let mid = &below[((h / 2 * w + w / 2) * 4) as usize..];
        assert!(mid[0] > 230 && mid[2] < mid[0], "{:?}", &mid[..4]);
        assert!(png(&m, View::default(), (w, h), Colours::default()).starts_with(b"\x89PNG"));
        // turned by a drag
        let v = View::default().dragged(100.0, 50.0);
        assert!((v.azimuth - 85.0).abs() < 1e-3 && (v.elevation - 0.0).abs() < 1e-3);
    }

    #[test]
    fn l3d_models_of_gldf_rs_test_data() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../gldf-rs/tests/data");
        let Ok(entries) = std::fs::read_dir(dir) else {
            eprintln!("skipped: no {dir}");
            return;
        };
        let mut drawn = 0;
        for e in entries.flatten() {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "l3d") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let Some(m) = model(&bytes) else { continue };
            let px = render(&m, View::default(), (160, 120), Colours::default());
            let covered = px.chunks(4).filter(|p| p[3] > 0).count();
            assert!(
                covered > 160 * 120 / 50,
                "{}: {covered} pixels",
                path.display()
            );
            drawn += 1;
        }
        eprintln!("{drawn} L3D models drawn");
    }
}
