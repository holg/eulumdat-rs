//! A floor in 3D at one storey height.
//!
//! Every room outline edge is a wall face; the wall stands outside the
//! room, half the gap to the next room's face when one runs parallel
//! within 60 cm in front (the two halves make the wall between them),
//! else [`OUTER_WALL`]. Doors (where escape routes cross walls, and the
//! floor's known doors) are openings up to [`DOOR_HEIGHT`] with a lintel
//! above. Convex corners get a filler piece. Floor and ceiling are slabs
//! over each room. Luminaires (normal and emergency) are placed with their
//! height. Coordinates: x east, y south (the floor's plan), z up, m.
//!
//! Writers: [`FloorModel::to_obj`] (OBJ + MTL) and [`FloorModel::to_glb`]
//! (glTF 2.0 binary, y up: plan (x, y) → glTF (x, z)).

use super::floor::FloorDesign;
use crate::emergency::floor::{edge_openings, Door};

/// Height of door openings (m).
pub const DOOR_HEIGHT: f64 = 2.1;
/// Thickness of a wall with no room behind it (m).
pub const OUTER_WALL: f64 = 0.3;
/// Thickness of floor and ceiling slabs (m).
pub const SLAB: f64 = 0.2;
/// Size of a luminaire's box in the model (m).
pub const LUMINAIRE_SIZE: f64 = 0.3;

/// A room's luminaires: room index, positions (floor m), height (m).
pub type RoomFixtures = (usize, Vec<(f64, f64)>, f64);

/// What a piece of the model is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Wall,
    /// Above a door.
    Lintel,
    Floor,
    Ceiling,
    Luminaire,
    EmergencyLuminaire,
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wall => "wall",
            Self::Lintel => "lintel",
            Self::Floor => "floor",
            Self::Ceiling => "ceiling",
            Self::Luminaire => "luminaire",
            Self::EmergencyLuminaire => "emergency_luminaire",
        }
    }

    /// Display colour (linear 0–1).
    pub fn colour(self) -> [f32; 3] {
        match self {
            Self::Wall | Self::Lintel => [0.82, 0.80, 0.76],
            Self::Floor => [0.45, 0.42, 0.40],
            Self::Ceiling => [0.92, 0.92, 0.92],
            Self::Luminaire => [0.95, 0.75, 0.2],
            Self::EmergencyLuminaire => [0.1, 0.65, 0.3],
        }
    }
}

/// A prism: a plan polygon from `z0` to `z1`.
#[derive(Debug, Clone, PartialEq)]
pub struct Prism {
    pub footprint: Vec<(f64, f64)>,
    pub z0: f64,
    pub z1: f64,
    pub part: Part,
    /// The room it belongs to (walls: whose face it is).
    pub room: Option<usize>,
    /// Walls: the inward normal of the room face it stands behind.
    pub inward: Option<(f64, f64)>,
}

/// A luminaire of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Fixture {
    pub x: f64,
    pub y: f64,
    /// Height of its light-emitting plane (m).
    pub z: f64,
    /// C0 direction, degrees counter-clockwise from +x on the plan.
    pub rotation_deg: f64,
    pub emergency: bool,
    pub room: Option<usize>,
}

/// A known door met on a wall face: (index, middle of the wall there,
/// wall direction).
type DoorMet = (usize, (f64, f64), (f64, f64));

/// A door of the model: where an escape route crosses a wall, a door
/// known from a building model, or an exit of the escape plan.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelDoor {
    pub door: Door,
    /// An exit of the escape plan.
    pub exit: bool,
}

/// The floor in 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorModel {
    pub height: f64,
    pub prisms: Vec<Prism>,
    pub fixtures: Vec<Fixture>,
    pub doors: Vec<ModelDoor>,
    /// (name, outline) of each room.
    pub rooms: Vec<(String, Vec<(f64, f64)>)>,
}

fn signed_area(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1)
        .sum::<f64>()
        / 2.0
}

fn quad(a: (f64, f64), b: (f64, f64), n: (f64, f64), t: f64) -> Vec<(f64, f64)> {
    vec![
        a,
        b,
        (b.0 + n.0 * t, b.1 + n.1 * t),
        (a.0 + n.0 * t, a.1 + n.1 * t),
    ]
}

impl FloorModel {
    /// The model of `floor` at storey height `height`. `normal`: each
    /// room's luminaire positions (floor m) and their height; `emergency`:
    /// emergency luminaire positions (x, y, C0) at `emergency_height`.
    pub fn build(
        floor: &FloorDesign,
        height: f64,
        normal: &[RoomFixtures],
        emergency: &[(f64, f64, f64)],
        emergency_height: f64,
    ) -> Self {
        let h = height.max(2.0);
        let rooms: Vec<Vec<(f64, f64)>> = floor.rooms.iter().map(|r| r.outline.clone()).collect();
        let (routes, door_width) = floor
            .emergency
            .as_ref()
            .map(|e| (e.routes.clone(), e.door_width))
            .unwrap_or((Vec::new(), 1.0));
        let (_, route_doors) = floor.walls_and_doors();
        let known = floor.known_doors();
        let points: Vec<(f64, f64)> = known.iter().map(|&(c, _)| c).collect();
        // known doors met on a face: (door, middle of the wall there, wall direction)
        let mut met: Vec<DoorMet> = Vec::new();
        let mut prisms = Vec::new();
        for (ri, poly) in rooms.iter().enumerate() {
            let n = poly.len();
            if n < 3 {
                continue;
            }
            let s = if signed_area(poly) >= 0.0 { 1.0 } else { -1.0 };
            let mut thick = vec![OUTER_WALL; n];
            let mut normals = vec![(0.0, 0.0); n];
            for k in 0..n {
                let (a, b) = (poly[k], poly[(k + 1) % n]);
                let len = (b.0 - a.0).hypot(b.1 - a.1);
                if len < 1e-3 {
                    continue;
                }
                let u = ((b.0 - a.0) / len, (b.1 - a.1) / len);
                let out = (u.1 * s, -u.0 * s);
                normals[k] = out;
                // a parallel face of another room in front: half the gap
                let mut gap: Option<f64> = None;
                for (rj, other) in rooms.iter().enumerate() {
                    if rj == ri || other.len() < 3 {
                        continue;
                    }
                    for m in 0..other.len() {
                        let (c, d) = (other[m], other[(m + 1) % other.len()]);
                        let l2 = (d.0 - c.0).hypot(d.1 - c.1);
                        if l2 < 1e-3 {
                            continue;
                        }
                        let v = ((d.0 - c.0) / l2, (d.1 - c.1) / l2);
                        if (u.0 * v.1 - u.1 * v.0).abs() > 0.035 {
                            continue;
                        }
                        let dist = (c.0 - a.0) * out.0 + (c.1 - a.1) * out.1;
                        if !(0.01..=0.6).contains(&dist) {
                            continue;
                        }
                        let (t0, t1) = (
                            (c.0 - a.0) * u.0 + (c.1 - a.1) * u.1,
                            (d.0 - a.0) * u.0 + (d.1 - a.1) * u.1,
                        );
                        let overlap = t0.max(t1).min(len) - t0.min(t1).max(0.0);
                        if overlap > 0.2 && gap.is_none_or(|g| dist < g) {
                            gap = Some(dist);
                        }
                    }
                }
                thick[k] = gap.map_or(OUTER_WALL, |g| g / 2.0);
                // the face less its openings; a lintel over each
                let cuts = edge_openings(a, b, &routes, door_width, &points);
                for (j, c) in points.iter().enumerate() {
                    let t = (c.0 - a.0) * u.0 + (c.1 - a.1) * u.1;
                    let off = ((c.0 - a.0) * u.1 - (c.1 - a.1) * u.0).abs();
                    if off <= 0.4 && (0.0..=len).contains(&t) {
                        let half = thick[k] / 2.0;
                        met.push((
                            j,
                            (a.0 + u.0 * t + out.0 * half, a.1 + u.1 * t + out.1 * half),
                            u,
                        ));
                    }
                }
                let mut from = 0.0;
                for &(c0, c1) in &cuts {
                    let (c0, c1) = (c0.max(0.0), c1.min(len));
                    if c0 > from + 1e-3 {
                        let pa = (a.0 + u.0 * from, a.1 + u.1 * from);
                        let pb = (a.0 + u.0 * c0, a.1 + u.1 * c0);
                        prisms.push(Prism {
                            footprint: quad(pa, pb, out, thick[k]),
                            z0: 0.0,
                            z1: h,
                            part: Part::Wall,
                            room: Some(ri),
                            inward: Some((-out.0, -out.1)),
                        });
                    }
                    if c1 > c0 && h > DOOR_HEIGHT {
                        let pa = (a.0 + u.0 * c0, a.1 + u.1 * c0);
                        let pb = (a.0 + u.0 * c1, a.1 + u.1 * c1);
                        prisms.push(Prism {
                            footprint: quad(pa, pb, out, thick[k]),
                            z0: DOOR_HEIGHT,
                            z1: h,
                            part: Part::Lintel,
                            room: Some(ri),
                            inward: Some((-out.0, -out.1)),
                        });
                    }
                    from = from.max(c1);
                }
                if from < len - 1e-3 {
                    let pa = (a.0 + u.0 * from, a.1 + u.1 * from);
                    prisms.push(Prism {
                        footprint: quad(pa, b, out, thick[k]),
                        z0: 0.0,
                        z1: h,
                        part: Part::Wall,
                        room: Some(ri),
                        inward: Some((-out.0, -out.1)),
                    });
                }
            }
            // convex corners: the gap between the two walls filled
            for k in 0..n {
                let prev = (k + n - 1) % n;
                let (a, v, b) = (poly[prev], poly[k], poly[(k + 1) % n]);
                let (u1, u2) = ((v.0 - a.0, v.1 - a.1), (b.0 - v.0, b.1 - v.1));
                let turn = (u1.0 * u2.1 - u1.1 * u2.0) * s;
                if turn <= 1e-9 {
                    continue;
                }
                let (n1, n2) = (normals[prev], normals[k]);
                let (t1, t2) = (thick[prev], thick[k]);
                prisms.push(Prism {
                    footprint: vec![
                        v,
                        (v.0 + n1.0 * t1, v.1 + n1.1 * t1),
                        (v.0 + n1.0 * t1 + n2.0 * t2, v.1 + n1.1 * t1 + n2.1 * t2),
                        (v.0 + n2.0 * t2, v.1 + n2.1 * t2),
                    ],
                    z0: 0.0,
                    z1: h,
                    part: Part::Wall,
                    room: Some(ri),
                    inward: None,
                });
            }
            prisms.push(Prism {
                footprint: poly.clone(),
                z0: -SLAB,
                z1: 0.0,
                part: Part::Floor,
                room: Some(ri),
                inward: None,
            });
            prisms.push(Prism {
                footprint: poly.clone(),
                z0: h,
                z1: h + SLAB,
                part: Part::Ceiling,
                room: Some(ri),
                inward: None,
            });
        }
        let mut fixtures: Vec<Fixture> = Vec::new();
        for (ri, pos, z) in normal {
            for &(x, y) in pos {
                fixtures.push(Fixture {
                    x,
                    y,
                    z: z.min(h),
                    rotation_deg: 0.0,
                    emergency: false,
                    room: Some(*ri),
                });
            }
        }
        let room_of = |x: f64, y: f64| rooms.iter().position(|p| inside(p, (x, y)));
        for &(x, y, r) in emergency {
            fixtures.push(Fixture {
                x,
                y,
                z: emergency_height.min(h),
                rotation_deg: r,
                emergency: true,
                room: room_of(x, y),
            });
        }
        // the route doors, then each known door in the wall it was met in
        let mut doors: Vec<ModelDoor> = route_doors
            .into_iter()
            .map(|door| ModelDoor { door, exit: false })
            .collect();
        for (j, &(_, exit)) in known.iter().enumerate() {
            let hits: Vec<_> = met.iter().filter(|m| m.0 == j).collect();
            let Some(first) = hits.first() else {
                continue;
            };
            let k = hits.len() as f64;
            let centre = (
                hits.iter().map(|m| m.1 .0).sum::<f64>() / k,
                hits.iter().map(|m| m.1 .1).sum::<f64>() / k,
            );
            match doors
                .iter_mut()
                .find(|d| (d.door.centre.0 - centre.0).hypot(d.door.centre.1 - centre.1) < 0.8)
            {
                Some(d) => d.exit |= exit,
                None => doors.push(ModelDoor {
                    door: Door {
                        centre,
                        along: first.2,
                        width: door_width,
                    },
                    exit,
                }),
            }
        }
        FloorModel {
            height: h,
            prisms,
            fixtures,
            doors,
            rooms: floor
                .rooms
                .iter()
                .map(|r| (r.name.clone(), r.outline.clone()))
                .collect(),
        }
    }

    /// Extents on the plan: (x0, y0, x1, y1).
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        self.prisms
            .iter()
            .flat_map(|p| p.footprint.iter())
            .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
                (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
            })
    }

    /// Triangles of the model by part: positions (x, y, z with z up) and
    /// indices, three per triangle, counter-clockwise seen from outside.
    pub fn meshes(&self) -> Vec<(Part, Vec<[f64; 3]>, Vec<u32>)> {
        let parts = [
            Part::Wall,
            Part::Lintel,
            Part::Floor,
            Part::Ceiling,
            Part::Luminaire,
            Part::EmergencyLuminaire,
        ];
        let mut out = Vec::new();
        for part in parts {
            let (mut v, mut idx): (Vec<[f64; 3]>, Vec<u32>) = (Vec::new(), Vec::new());
            for p in self.prisms.iter().filter(|p| p.part == part) {
                prism_mesh(&p.footprint, p.z0, p.z1, &mut v, &mut idx);
            }
            for f in self.fixtures.iter().filter(|f| {
                (f.emergency && part == Part::EmergencyLuminaire)
                    || (!f.emergency && part == Part::Luminaire)
            }) {
                let s = LUMINAIRE_SIZE / 2.0;
                let (sin, cos) = f.rotation_deg.to_radians().sin_cos();
                let corner =
                    |dx: f64, dy: f64| (f.x + dx * cos - dy * sin, f.y + dx * sin + dy * cos);
                let fp = vec![corner(-s, -s), corner(s, -s), corner(s, s), corner(-s, s)];
                prism_mesh(&fp, f.z, f.z + 0.06, &mut v, &mut idx);
            }
            if !idx.is_empty() {
                out.push((part, v, idx));
            }
        }
        out
    }

    /// Wavefront OBJ (y up: plan x → x, height → y, plan y → z) and its
    /// MTL with a colour per part.
    pub fn to_obj(&self, mtl_name: &str) -> (String, String) {
        let mut obj = format!("# Floor model, Candelabra\nmtllib {mtl_name}\n");
        let mut mtl = String::from("# Candelabra floor model materials\n");
        let mut base = 1u32;
        for (part, v, idx) in self.meshes() {
            obj.push_str(&format!("o {}\nusemtl {}\n", part.name(), part.name()));
            for p in &v {
                obj.push_str(&format!("v {:.4} {:.4} {:.4}\n", p[0], p[2], p[1]));
            }
            for t in idx.as_chunks::<3>().0 {
                // (x, z up, y) keeps the winding of (x, y, z) mirrored: swap
                obj.push_str(&format!(
                    "f {} {} {}\n",
                    base + t[0],
                    base + t[2],
                    base + t[1]
                ));
            }
            base += v.len() as u32;
            let c = part.colour();
            mtl.push_str(&format!(
                "newmtl {}\nKd {:.3} {:.3} {:.3}\nKa 0 0 0\nd 1\n\n",
                part.name(),
                c[0],
                c[1],
                c[2]
            ));
        }
        (obj, mtl)
    }

    /// glTF 2.0 binary (.glb): one mesh per part with its colour, y up
    /// (plan x → x, height → y, plan y → z).
    pub fn to_glb(&self) -> Vec<u8> {
        let meshes = self.meshes();
        let mut bin: Vec<u8> = Vec::new();
        let mut views = Vec::new();
        let mut accessors = Vec::new();
        let mut gl_meshes = Vec::new();
        let mut materials = Vec::new();
        let mut nodes = Vec::new();
        for (mi, (part, v, idx)) in meshes.iter().enumerate() {
            // positions
            let pos_off = bin.len();
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in v {
                let q = [p[0] as f32, p[2] as f32, p[1] as f32];
                for k in 0..3 {
                    lo[k] = lo[k].min(q[k]);
                    hi[k] = hi[k].max(q[k]);
                    bin.extend_from_slice(&q[k].to_le_bytes());
                }
            }
            let pos_len = bin.len() - pos_off;
            let idx_off = bin.len();
            for t in idx.as_chunks::<3>().0 {
                for k in [t[0], t[2], t[1]] {
                    bin.extend_from_slice(&k.to_le_bytes());
                }
            }
            let idx_len = bin.len() - idx_off;
            while !bin.len().is_multiple_of(4) {
                bin.push(0);
            }
            views.push(format!("{{\"buffer\":0,\"byteOffset\":{pos_off},\"byteLength\":{pos_len},\"target\":34962}}"));
            views.push(format!("{{\"buffer\":0,\"byteOffset\":{idx_off},\"byteLength\":{idx_len},\"target\":34963}}"));
            accessors.push(format!(
                "{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}",
                2 * mi,
                v.len(),
                lo[0],
                lo[1],
                lo[2],
                hi[0],
                hi[1],
                hi[2]
            ));
            accessors.push(format!(
                "{{\"bufferView\":{},\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}",
                2 * mi + 1,
                idx.len()
            ));
            let c = part.colour();
            materials.push(format!(
                "{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},1],\"metallicFactor\":0,\"roughnessFactor\":0.9}}}}",
                part.name(),
                c[0],
                c[1],
                c[2]
            ));
            gl_meshes.push(format!(
                "{{\"name\":\"{}\",\"primitives\":[{{\"attributes\":{{\"POSITION\":{}}},\"indices\":{},\"material\":{}}}]}}",
                part.name(),
                2 * mi,
                2 * mi + 1,
                mi
            ));
            nodes.push(format!("{{\"name\":\"{}\",\"mesh\":{mi}}}", part.name()));
        }
        let scene_nodes: Vec<String> = (0..nodes.len()).map(|i| i.to_string()).collect();
        let mut json = format!(
            "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"Candelabra floor model\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[{}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
            scene_nodes.join(","),
            nodes.join(","),
            gl_meshes.join(","),
            materials.join(","),
            accessors.join(","),
            views.join(","),
            bin.len()
        );
        while !json.len().is_multiple_of(4) {
            json.push(' ');
        }
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(json.as_bytes());
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out
    }
}

fn inside(p: &[(f64, f64)], q: (f64, f64)) -> bool {
    let mut c = false;
    let n = p.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (p[i], p[j]);
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < (b.0 - a.0) * (q.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// Ear clipping of a simple polygon: triangles (indices into `p`),
/// counter-clockwise in (x, y).
pub fn triangulate(p: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let n = p.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area(p) < 0.0 {
        idx.reverse();
    }
    let cross = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let mut out = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < 10 * n * n {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for k in 0..m {
            let (i0, i1, i2) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (p[i0], p[i1], p[i2]);
            if cross(a, b, c) <= 1e-12 {
                continue;
            }
            let ear = idx.iter().all(|&j| {
                if j == i0 || j == i1 || j == i2 {
                    return true;
                }
                let q = p[j];
                !(cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0)
            });
            if ear {
                out.push([i0, i1, i2]);
                idx.remove(k);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// A prism's triangles appended: bottom, top, sides.
fn prism_mesh(fp: &[(f64, f64)], z0: f64, z1: f64, v: &mut Vec<[f64; 3]>, idx: &mut Vec<u32>) {
    let n = fp.len();
    if n < 3 {
        return;
    }
    let ccw = signed_area(fp) >= 0.0;
    let tris = triangulate(fp);
    let base = v.len() as u32;
    for p in fp {
        v.push([p.0, p.1, z0]);
    }
    for p in fp {
        v.push([p.0, p.1, z1]);
    }
    for t in &tris {
        // top faces up (z), bottom down; the triangles are ccw in (x, y)
        idx.extend_from_slice(&[
            base + n as u32 + t[0] as u32,
            base + n as u32 + t[1] as u32,
            base + n as u32 + t[2] as u32,
        ]);
        idx.extend_from_slice(&[base + t[0] as u32, base + t[2] as u32, base + t[1] as u32]);
    }
    for k in 0..n {
        let (i, j) = (k, (k + 1) % n);
        let (a0, b0, a1, b1) = (
            base + i as u32,
            base + j as u32,
            base + (n + i) as u32,
            base + (n + j) as u32,
        );
        if ccw {
            idx.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
        } else {
            idx.extend_from_slice(&[a0, b1, b0, a0, a1, b1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zonal::floor::{FloorEmergency, FloorRoom};

    fn floor() -> FloorDesign {
        let mut f = FloorDesign::new("t", "test");
        f.rooms.push(FloorRoom::new(
            "r1",
            "Büro",
            vec![(0.3, 0.3), (4.44, 0.3), (4.44, 5.4), (0.3, 5.4)],
            2.8,
        ));
        f.rooms.push(FloorRoom::new(
            "r2",
            "Büro",
            vec![(4.56, 0.3), (8.94, 0.3), (8.94, 5.4), (4.56, 5.4)],
            2.8,
        ));
        f.rooms.push(FloorRoom::new(
            "r3",
            "Flur",
            vec![(0.3, 5.6), (8.94, 5.6), (8.94, 7.4), (0.3, 7.4)],
            2.8,
        ));
        let mut e = FloorEmergency::new("en1838");
        e.routes.push(crate::emergency::EscapeRoute {
            name: "1".into(),
            path: vec![(2.0, 3.0), (2.0, 6.5), (8.5, 6.5)],
            width: 1.2,
            place: Default::default(),
        });
        f.emergency = Some(e);
        f
    }

    #[test]
    fn walls_doors_and_slabs() {
        let m = FloorModel::build(
            &floor(),
            3.0,
            &[(0, vec![(2.0, 2.0)], 2.8)],
            &[(2.0, 6.5, 0.0)],
            2.8,
        );
        // one door (office 1 → corridor), a lintel over each of its faces
        assert_eq!(m.doors.len(), 1, "{:?}", m.doors);
        let lintels: Vec<_> = m.prisms.iter().filter(|p| p.part == Part::Lintel).collect();
        assert_eq!(lintels.len(), 2);
        assert!(lintels
            .iter()
            .all(|l| (l.z0 - DOOR_HEIGHT).abs() < 1e-9 && (l.z1 - 3.0).abs() < 1e-9));
        // the partition between the offices: two halves of 6 cm
        let half = m
            .prisms
            .iter()
            .find(|p| {
                p.part == Part::Wall
                    && p.room == Some(0)
                    && p.footprint.iter().all(|q| q.0 >= 4.44 - 1e-9)
                    && p.footprint.iter().any(|q| (q.0 - 4.5).abs() < 1e-6)
            })
            .expect("half partition");
        assert!(half.footprint.iter().all(|q| q.0 <= 4.5 + 1e-6));
        // outer walls 30 cm
        assert!(m
            .prisms
            .iter()
            .any(|p| p.part == Part::Wall && p.footprint.iter().any(|q| (q.1 - 0.0).abs() < 1e-6)));
        assert_eq!(m.prisms.iter().filter(|p| p.part == Part::Floor).count(), 3);
        assert_eq!(m.fixtures.len(), 2);
        assert_eq!(m.fixtures[1].room, Some(2));
        assert!(m.doors.iter().all(|d| !d.exit));
    }

    #[test]
    fn exits_and_known_doors_open_their_walls() {
        use crate::emergency::{EmphasisKind, EmphasisPoint};
        let mut f = floor();
        // an exit at the corridor's east end (just inside its outer wall),
        // a known door from office 2 into the corridor
        f.emergency.as_mut().unwrap().points.push(EmphasisPoint {
            kind: EmphasisKind::Exit,
            x: 8.84,
            y: 6.5,
            z: None,
            facing: Some(180.0),
        });
        f.doors.push((7.0, 5.5));
        let m = FloorModel::build(&f, 3.0, &[], &[], 2.8);
        assert_eq!(m.doors.len(), 3, "{:?}", m.doors);
        let exit = m.doors.iter().find(|d| d.exit).expect("exit door");
        // in the middle of the 30 cm outer wall, east of the corridor
        assert!((exit.door.centre.0 - 9.09).abs() < 1e-6, "{:?}", exit.door);
        assert!((exit.door.centre.1 - 6.5).abs() < 1e-6);
        // the outer wall is open there: no wall piece of the corridor's east
        // face covers y 6.2 … 6.8 below the door height
        let corridor_east_walls: Vec<_> = m
            .prisms
            .iter()
            .filter(|p| {
                p.part == Part::Wall
                    && p.room == Some(2)
                    && p.footprint.iter().all(|q| q.0 >= 8.94 - 1e-9)
                    && p.footprint.iter().any(|q| (q.0 - 9.24).abs() < 1e-6)
            })
            .collect();
        assert!(!corridor_east_walls.is_empty());
        for w in corridor_east_walls {
            let (y0, y1) = w
                .footprint
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.1), b.max(q.1)));
            assert!(y1 <= 6.0 + 1e-6 || y0 >= 7.0 - 1e-6, "{y0} … {y1}");
        }
        // the known door: one door in the wall between office 2 and the
        // corridor (both faces met), in the middle of that wall
        let inner = m
            .doors
            .iter()
            .find(|d| (d.door.centre.0 - 7.0).abs() < 1e-6)
            .expect("known door");
        assert!(!inner.exit);
        assert!((inner.door.centre.1 - 5.5).abs() < 1e-6, "{:?}", inner.door);
    }

    #[test]
    fn files() {
        let m = FloorModel::build(&floor(), 3.0, &[(0, vec![(2.0, 2.0)], 2.8)], &[], 2.8);
        let (obj, mtl) = m.to_obj("floor.mtl");
        assert!(obj.contains("o wall") && obj.contains("o lintel") && obj.contains("usemtl floor"));
        assert!(mtl.contains("newmtl ceiling"));
        let faces = obj.lines().filter(|l| l.starts_with("f ")).count();
        let verts = obj.lines().filter(|l| l.starts_with("v ")).count();
        assert!(faces > 50 && verts > 50);
        // every face refers to an existing vertex
        for l in obj.lines().filter(|l| l.starts_with("f ")) {
            for i in l[2..].split_whitespace() {
                let i: usize = i.parse().unwrap();
                assert!(i >= 1 && i <= verts);
            }
        }
        let glb = m.to_glb();
        assert_eq!(&glb[0..4], b"glTF");
        assert_eq!(
            u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize,
            glb.len()
        );
        let jlen = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(json.contains("\"name\":\"wall\"") && json.contains("baseColorFactor"));
        // triangulating an L
        let l = [
            (0.0, 0.0),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (0.0, 2.0),
        ];
        let t = triangulate(&l);
        assert_eq!(t.len(), 4);
        let area: f64 = t
            .iter()
            .map(|t| signed_area(&[l[t[0]], l[t[1]], l[t[2]]]))
            .sum();
        assert!((area - 3.0).abs() < 1e-9);
    }
}
