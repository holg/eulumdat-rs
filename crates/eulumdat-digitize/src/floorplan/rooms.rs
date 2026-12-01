//! The rooms of a floor plan: the free space between the walls.
//!
//! What is visible is drawn into a raster in floor metres (about 2 cm a
//! cell; lines as lines, thick strokes and dark fills as areas, a picture's
//! dark pixels). Door and window openings are closed along the wall: two
//! collinear wall faces whose ends face each other across a gap up to
//! `close_gaps` get a bridge, when the wall's other face has the same gap
//! (a parallel bridge within 60 cm) or the wall is one thick line. Then
//! each enclosed region is filled; regions that reach the raster's edge
//! are outside, regions under a square metre or thinner than 60 cm (the
//! inside of a double-line wall) are no rooms. A region's outline is
//! traced, simplified, and each edge laid onto the drawn wall face it runs
//! along, so a vector plan gives its own corner points. The texts inside
//! name the room and may state its area ("18,40 m²") or height.
//!
//! Fixtures belong to their room: a small or narrow closed region (under
//! 6 m², narrower than 75 cm) that touches exactly one room through a thin
//! line (≤ 5 cm), or one given to it already, joins that room: a bathtub
//! against the wall and its basin inside, a washbasin, a worktop, the gap
//! behind a counter, a door's swing. Wall cavities (strips 6–52 cm wide
//! without holes), regions touching two rooms (a doorway) or the outside
//! are not joined. What joined is told apart by size and contents
//! ([`FixtureKind`]): bathtub, shower, toilet, washbasin; in a kitchen hob
//! (rings), sink (a basin or a ribbed draining board), worktop, appliance.
//!
//! A picture's straight lines are traced ([`super::lines`]) so its door
//! openings are closed the same way. What lies in `FindSettings::ignore`
//! (dimension lines) is no wall. A region covered by hatching (regular
//! parallel lines: ground, not excavated, another building) is no room.

use super::{Drawing, Placement};
use std::collections::{HashMap, VecDeque};

/// How rooms are looked for.
#[derive(Debug, Clone, PartialEq)]
pub struct FindSettings {
    /// Hidden layers (see `Drawing::default_hidden`).
    pub hidden: Vec<bool>,
    /// Openings up to this wide (m) are closed along their wall.
    pub close_gaps: f64,
    /// Raster cell (m); `None` = 2 cm, coarser for big floors.
    pub cell: Option<f64>,
    /// Boxes (drawing units: x0, y0, x1, y1) where nothing is a wall: the
    /// dimension lines.
    pub ignore: Vec<(f64, f64, f64, f64)>,
}

impl FindSettings {
    pub fn new(hidden: Vec<bool>) -> Self {
        Self {
            hidden,
            close_gaps: 2.5,
            cell: None,
            ignore: Vec::new(),
        }
    }
}

fn in_box(b: &(f64, f64, f64, f64), p: (f64, f64)) -> bool {
    p.0 >= b.0 && p.0 <= b.2 && p.1 >= b.1 && p.1 <= b.3
}

/// A room found on the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomOutline {
    /// Floor metres (x east, y south), corners in order.
    pub polygon: Vec<(f64, f64)>,
    pub area: f64,
    pub name: Option<String>,
    /// Area written in the room ("18,40 m²").
    pub stated_area: Option<f64>,
    /// Height written in the room ("LH 2,75").
    pub stated_height: Option<f64>,
    /// Covered by hatching: no room ([`RoomFinder::all_rooms`] leaves it
    /// out; a room picked there says so).
    pub hatched: bool,
    /// What stands in it (joined to its area), told apart by shape.
    pub fixtures: Vec<Fixture>,
}

/// A fixture recognised in a room (by its size and what is drawn inside:
/// rules, no learned model).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FixtureKind {
    Bathtub,
    Shower,
    Toilet,
    Washbasin,
    Hob,
    KitchenSink,
    Worktop,
    /// A box in a kitchen (fridge, dishwasher, cupboard).
    Appliance,
}

impl FixtureKind {
    /// "bathtub", "shower", "toilet", "washbasin", "hob", "sink",
    /// "worktop", "appliance".
    pub fn id(self) -> &'static str {
        match self {
            Self::Bathtub => "bathtub",
            Self::Shower => "shower",
            Self::Toilet => "toilet",
            Self::Washbasin => "washbasin",
            Self::Hob => "hob",
            Self::KitchenSink => "sink",
            Self::Worktop => "worktop",
            Self::Appliance => "appliance",
        }
    }
}

/// A fixture: its kind, outline (floor m), and size (long × short side).
#[derive(Debug, Clone, PartialEq)]
pub struct Fixture {
    pub kind: FixtureKind,
    pub polygon: Vec<(f64, f64)>,
    pub centre: (f64, f64),
    pub size: (f64, f64),
}

/// One free region of the raster.
struct Region {
    cells: Vec<usize>,
    border: bool,
    area: f64,
    /// Half its width (m): the largest distance from a cell to its edge.
    half: f64,
}

/// The plan's regions, which are rooms, and what joined them.
struct Analysis {
    /// Region index + 1 per cell (0 = wall).
    label: Vec<u32>,
    regions: Vec<Region>,
    /// Region index → the room region it is part of (itself for a room).
    owner: Vec<Option<usize>>,
}

/// Fixtures and other regions narrower than this (m) join a room.
const JOIN_HALF_WIDTH: f64 = 0.375;
/// … and smaller than this (m²).
const JOIN_AREA: f64 = 6.0;

impl RoomOutline {
    /// The stated area differs from the outline's by more than 3 %: a sign
    /// that the scale is off.
    pub fn area_mismatch(&self) -> Option<f64> {
        let s = self.stated_area?;
        let d = (self.area - s) / s;
        (d.abs() > 0.03).then_some(d)
    }
}

/// Why no room is at a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomError {
    /// The space there is not closed (it reaches the outside).
    Open,
    /// Too small for a room.
    TooSmall,
    /// The point is on a wall.
    OnWall,
    /// The point is off the plan.
    Outside,
}

type Point = (f64, f64);

#[derive(Debug, Clone, Copy)]
struct Line {
    a: (f64, f64),
    b: (f64, f64),
    /// Half the stroke width (m).
    half: f64,
}

/// The raster of walls and what is needed to outline and name rooms.
pub struct RoomFinder {
    cell: f64,
    x0: f64,
    y0: f64,
    w: usize,
    h: usize,
    wall: Vec<bool>,
    lines: Vec<Line>,
    buckets: HashMap<(i32, i32), Vec<usize>>,
    labels: Vec<(String, f64, f64, f64)>,
    scale_note: Option<String>,
    vector: bool,
    /// Picture luma per cell (pictures only; 255 = white).
    grey: Vec<u8>,
    /// Slanted lines of any layer (hatching), floor metres.
    slanted: Vec<(Point, Point)>,
    /// The openings closed along their walls (floor metres).
    pub bridges: Vec<((f64, f64), (f64, f64))>,
}

const BUCKET: f64 = 1.0;
const MIN_AREA: f64 = 1.0;
const MIN_HALF_WIDTH: f64 = 0.3;

fn cross(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.1 - a.1 * b.0
}
fn dot(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1
}
fn sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}
fn len(a: (f64, f64)) -> f64 {
    a.0.hypot(a.1)
}
fn unit(a: (f64, f64)) -> (f64, f64) {
    let l = len(a);
    if l > 0.0 {
        (a.0 / l, a.1 / l)
    } else {
        (0.0, 0.0)
    }
}

/// Signed area (shoelace).
pub fn polygon_area(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    (0..n).map(|i| cross(p[i], p[(i + 1) % n])).sum::<f64>() / 2.0
}

/// Centre of area of a polygon (its first corner when it has none).
pub fn centroid(p: &[(f64, f64)]) -> (f64, f64) {
    let a = polygon_area(p);
    if a.abs() < 1e-12 {
        return p.first().copied().unwrap_or((0.0, 0.0));
    }
    let n = p.len();
    let (mut cx, mut cy) = (0.0, 0.0);
    for i in 0..n {
        let (q, r) = (p[i], p[(i + 1) % n]);
        let c = cross(q, r);
        cx += (q.0 + r.0) * c;
        cy += (q.1 + r.1) * c;
    }
    (cx / (6.0 * a), cy / (6.0 * a))
}

/// Point in polygon (ray casting).
pub fn inside(p: &[(f64, f64)], q: (f64, f64)) -> bool {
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

impl RoomFinder {
    /// Draw what is visible of `d`, placed by `pl`.
    pub fn new(d: &Drawing, pl: &Placement, s: &FindSettings) -> Result<Self, String> {
        let vis = |l: usize| !s.hidden.get(l).copied().unwrap_or(false);
        let ignored =
            |a: (f64, f64), b: (f64, f64)| s.ignore.iter().any(|bx| in_box(bx, a) && in_box(bx, b));
        let mpu = pl.metres_per_unit;
        let lines: Vec<Line> = d
            .segments
            .iter()
            .filter(|g| vis(g.layer) && !ignored(g.a, g.b))
            .map(|g| Line {
                a: pl.apply(g.a),
                b: pl.apply(g.b),
                half: g.width * mpu / 2.0,
            })
            .collect();
        let fills: Vec<Vec<(f64, f64)>> = d
            .fills
            .iter()
            .filter(|f| vis(f.layer))
            .map(|f| f.ring.iter().map(|p| pl.apply(*p)).collect())
            .collect();
        let picture_layer = d.layers.iter().position(|l| l.name == "picture");
        let ink = d.ink.as_ref().filter(|_| picture_layer.is_none_or(vis));

        let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut add = |p: (f64, f64)| b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
        for l in &lines {
            add(l.a);
            add(l.b);
        }
        for f in &fills {
            f.iter().for_each(|p| add(*p));
        }
        let mut px_m = 0.0f64;
        if let Some(i) = ink {
            let (x0, y0, x1, y1) = i.frame;
            [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                .iter()
                .for_each(|c| add(pl.apply(*c)));
            px_m = (x1 - x0).abs() / i.width.max(1) as f64 * mpu;
        }
        if b.0 > b.2 {
            return Err("nothing visible: show a layer with walls".into());
        }
        let size = (b.2 - b.0).max(b.3 - b.1);
        let cell = s
            .cell
            .unwrap_or_else(|| (size / 4000.0).max(0.02))
            .max(px_m);
        let margin = (20.0 * cell).max(1.0);
        let (x0, y0) = (b.0 - margin, b.1 - margin);
        let w = ((b.2 - b.0 + 2.0 * margin) / cell).ceil() as usize + 1;
        let h = ((b.3 - b.1 + 2.0 * margin) / cell).ceil() as usize + 1;
        if w * h > 40_000_000 {
            return Err("the plan is too large for the room search".into());
        }
        let mut f = RoomFinder {
            cell,
            x0,
            y0,
            w,
            h,
            wall: vec![false; w * h],
            lines,
            buckets: HashMap::new(),
            labels: Vec::new(),
            scale_note: d.scale_note().map(|n| format!("1:{n}")),
            vector: ink.is_none(),
            grey: Vec::new(),
            slanted: d
                .segments
                .iter()
                .filter(|g| {
                    let (dx, dy) = ((g.b.0 - g.a.0).abs(), (g.b.1 - g.a.1).abs());
                    dx.min(dy) > 0.09 * dx.max(dy)
                })
                .map(|g| (pl.apply(g.a), pl.apply(g.b)))
                .collect(),
            bridges: Vec::new(),
        };
        let lines = f.lines.clone();
        for l in &lines {
            f.draw_line(l);
        }
        for ring in &fills {
            f.fill_polygon(ring);
        }
        if let Some(i) = ink {
            f.draw_ink(i, pl, &s.ignore);
            // (no closing: it filled a bathtub's rim, a worktop's gaps;
            // openings are closed along the traced lines below)
            // its straight lines: door openings closed along them (wall
            // pieces of half a metre or more; letters' strokes are shorter)
            let traced: Vec<Line> = super::lines::picture_lines(i, 10, usize::MAX)
                .into_iter()
                .filter(|g| !ignored(g.a, g.b))
                .map(|g| Line {
                    a: pl.apply(g.a),
                    b: pl.apply(g.b),
                    half: g.width * mpu / 2.0,
                })
                .filter(|l| len(sub(l.b, l.a)) >= 0.5)
                .collect();
            f.bridge_openings(&traced, s.close_gaps);
        } else {
            f.bridge_openings(&lines, s.close_gaps);
        }
        for (k, l) in f.lines.iter().enumerate() {
            let (lo, hi) = (
                (l.a.0.min(l.b.0), l.a.1.min(l.b.1)),
                (l.a.0.max(l.b.0), l.a.1.max(l.b.1)),
            );
            for bx in ((lo.0 / BUCKET).floor() as i32)..=((hi.0 / BUCKET).floor() as i32) {
                for by in ((lo.1 / BUCKET).floor() as i32)..=((hi.1 / BUCKET).floor() as i32) {
                    f.buckets.entry((bx, by)).or_default().push(k);
                }
            }
        }
        // each text at the middle of its box
        f.labels = d
            .texts
            .iter()
            .map(|t| {
                let b = t.bounds();
                let p = pl.apply(((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0));
                (t.text.clone(), p.0, p.1, t.size * mpu)
            })
            .collect();
        Ok(f)
    }

    /// Raster cell size (m).
    pub fn cell(&self) -> f64 {
        self.cell
    }

    /// The wall raster: width, height, cells (row by row), and the floor
    /// position of cell 0's corner (to look at it).
    pub fn wall_mask(&self) -> (usize, usize, &[bool], (f64, f64)) {
        (self.w, self.h, &self.wall, (self.x0, self.y0))
    }

    fn idx(&self, x: f64, y: f64) -> Option<usize> {
        let (i, j) = (
            ((x - self.x0) / self.cell).floor(),
            ((y - self.y0) / self.cell).floor(),
        );
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.w && (j as usize) < self.h)
            .then(|| j as usize * self.w + i as usize)
    }

    fn centre(&self, i: usize) -> (f64, f64) {
        (
            self.x0 + ((i % self.w) as f64 + 0.5) * self.cell,
            self.y0 + ((i / self.w) as f64 + 0.5) * self.cell,
        )
    }

    fn draw_line(&mut self, l: &Line) {
        if 2.0 * l.half > 1.5 * self.cell {
            // a thick stroke: its area
            let d = unit(sub(l.b, l.a));
            let n = (-d.1 * l.half, d.0 * l.half);
            let e = (d.0 * l.half, d.1 * l.half);
            let ring = [
                (l.a.0 - e.0 + n.0, l.a.1 - e.1 + n.1),
                (l.b.0 + e.0 + n.0, l.b.1 + e.1 + n.1),
                (l.b.0 + e.0 - n.0, l.b.1 + e.1 - n.1),
                (l.a.0 - e.0 - n.0, l.a.1 - e.1 - n.1),
            ];
            self.fill_polygon(&ring);
        }
        // the centre line too (Bresenham, 8-connected: closes against a
        // 4-connected fill)
        let to = |p: (f64, f64)| {
            (
                ((p.0 - self.x0) / self.cell).floor() as i64,
                ((p.1 - self.y0) / self.cell).floor() as i64,
            )
        };
        let (mut x, mut y) = to(l.a);
        let (x1, y1) = to(l.b);
        let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
        let (sx, sy) = (if x < x1 { 1 } else { -1 }, if y < y1 { 1 } else { -1 });
        let mut err = dx + dy;
        loop {
            if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
                self.wall[y as usize * self.w + x as usize] = true;
            }
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Scanline fill (even–odd), cells whose centre is inside.
    fn fill_polygon(&mut self, ring: &[(f64, f64)]) {
        let n = ring.len();
        if n < 3 {
            return;
        }
        let (ymin, ymax) = ring
            .iter()
            .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let j0 = (((ymin - self.y0) / self.cell).floor().max(0.0)) as usize;
        let j1 = (((ymax - self.y0) / self.cell).ceil().max(0.0) as usize).min(self.h);
        let mut xs: Vec<f64> = Vec::new();
        for j in j0..j1 {
            let yc = self.y0 + (j as f64 + 0.5) * self.cell;
            xs.clear();
            for k in 0..n {
                let (a, b) = (ring[k], ring[(k + 1) % n]);
                if (a.1 > yc) != (b.1 > yc) {
                    xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let i0 = (((pair[0] - self.x0) / self.cell - 0.5).ceil().max(0.0)) as usize;
                let i1 = (((pair[1] - self.x0) / self.cell - 0.5).floor().max(-1.0) + 1.0) as usize;
                for i in i0..i1.min(self.w) {
                    self.wall[j * self.w + i] = true;
                }
            }
        }
    }

    fn draw_ink(&mut self, ink: &super::Ink, pl: &Placement, ignore: &[(f64, f64, f64, f64)]) {
        let (fx0, fy0, fx1, fy1) = ink.frame;
        self.grey = vec![255; self.w * self.h];
        // cells coarser than the pixels: look at a few points of each
        let px = (fx1 - fx0).abs() / ink.width.max(1) as f64 * pl.metres_per_unit;
        let sub = ((self.cell / px.max(1e-12)).ceil() as usize).clamp(1, 3);
        let corners = [(fx0, fy0), (fx1, fy0), (fx1, fy1), (fx0, fy1)].map(|c| pl.apply(c));
        let (lo, hi) = corners
            .iter()
            .fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |a, c| {
                (
                    (a.0 .0.min(c.0), a.0 .1.min(c.1)),
                    (a.1 .0.max(c.0), a.1 .1.max(c.1)),
                )
            });
        let i0 = ((lo.0 - self.x0) / self.cell).floor().max(0.0) as usize;
        let i1 = (((hi.0 - self.x0) / self.cell).ceil().max(0.0) as usize).min(self.w);
        let j0 = ((lo.1 - self.y0) / self.cell).floor().max(0.0) as usize;
        let j1 = (((hi.1 - self.y0) / self.cell).ceil().max(0.0) as usize).min(self.h);
        for j in j0..j1 {
            for i in i0..i1 {
                let k = j * self.w + i;
                let corner = (
                    self.x0 + i as f64 * self.cell,
                    self.y0 + j as f64 * self.cell,
                );
                let mut grey = 255u8;
                let mut dark = false;
                for sy in 0..sub {
                    for sx in 0..sub {
                        let c = (
                            corner.0 + (sx as f64 + 0.5) / sub as f64 * self.cell,
                            corner.1 + (sy as f64 + 0.5) / sub as f64 * self.cell,
                        );
                        let p = pl.invert(c);
                        let u = (p.0 - fx0) / (fx1 - fx0) * ink.width as f64;
                        let v = (p.1 - fy0) / (fy1 - fy0) * ink.height as f64;
                        if u < 0.0 || v < 0.0 || u >= ink.width as f64 || v >= ink.height as f64 {
                            continue;
                        }
                        if ignore.iter().any(|b| in_box(b, p)) {
                            continue;
                        }
                        let q = v as usize * ink.width + u as usize;
                        dark |= ink.dark[q];
                        grey = grey.min(ink.grey.get(q).copied().unwrap_or(255));
                    }
                }
                if dark {
                    self.wall[k] = true;
                }
                self.grey[k] = grey;
            }
        }
    }

    /// Bridges across door and window openings (see the module text).
    fn bridge_openings(&mut self, lines: &[Line], max_gap: f64) {
        if max_gap <= 0.0 {
            return;
        }
        // a picture's lines lie a pixel or so apart
        let tol_perp = 0.02f64.max(if self.vector { 1.0 } else { 1.5 } * self.cell);
        // endpoints with their outward direction
        struct End {
            p: (f64, f64),
            out: (f64, f64),
            line: usize,
        }
        let mut ends: Vec<End> = Vec::new();
        for (k, l) in lines.iter().enumerate() {
            let d = sub(l.b, l.a);
            if len(d) < 0.05 {
                continue;
            }
            let u = unit(d);
            ends.push(End {
                p: l.a,
                out: (-u.0, -u.1),
                line: k,
            });
            ends.push(End {
                p: l.b,
                out: u,
                line: k,
            });
        }
        let g = max_gap.max(0.1);
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (k, e) in ends.iter().enumerate() {
            grid.entry(((e.p.0 / g).floor() as i32, (e.p.1 / g).floor() as i32))
                .or_default()
                .push(k);
        }
        let cos_tol = 2f64.to_radians().cos();
        // candidate bridges: each end with its nearest facing collinear end
        let mut cands: Vec<(usize, usize, f64)> = Vec::new();
        for (k, e) in ends.iter().enumerate() {
            let (gx, gy) = ((e.p.0 / g).floor() as i32, (e.p.1 / g).floor() as i32);
            let mut best: Option<(usize, f64)> = None;
            for bx in gx - 1..=gx + 1 {
                for by in gy - 1..=gy + 1 {
                    for &m in grid.get(&(bx, by)).map(Vec::as_slice).unwrap_or(&[]) {
                        let o = &ends[m];
                        if o.line == e.line || dot(e.out, o.out) > -cos_tol {
                            continue;
                        }
                        let v = sub(o.p, e.p);
                        let along = dot(v, e.out);
                        if along <= self.cell * 1.5
                            || along > max_gap
                            || cross(e.out, v).abs() > tol_perp
                        {
                            continue;
                        }
                        if best.is_none_or(|b| along < b.1) {
                            best = Some((m, along));
                        }
                    }
                }
            }
            if let Some((m, along)) = best {
                if k < m {
                    cands.push((k, m, along));
                } else if !cands.iter().any(|c| c.0 == m && c.1 == k) {
                    cands.push((m, k, along));
                }
            }
        }
        cands.sort_by_key(|c| (c.0, c.1));
        cands.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        // keep a bridge when the wall's other face has one alongside, or
        // when both of its lines are thick strokes (single-line walls)
        let seg = |c: &(usize, usize, f64)| (ends[c.0].p, ends[c.1].p);
        let mut keep: Vec<((f64, f64), (f64, f64))> = Vec::new();
        for (i, c) in cands.iter().enumerate() {
            let (a, b) = seg(c);
            let u = unit(sub(b, a));
            let thick = lines[ends[c.0].line].half >= 0.03 && lines[ends[c.1].line].half >= 0.03;
            let paired = cands.iter().enumerate().any(|(j, o)| {
                if i == j {
                    return false;
                }
                let (p, q) = seg(o);
                let v = unit(sub(q, p));
                if dot(u, v).abs() < cos_tol {
                    return false;
                }
                let off = cross(u, sub(p, a)).abs();
                if !(0.02..=0.6).contains(&off) {
                    return false;
                }
                // overlapping along the wall
                let (t0, t1) = (dot(sub(p, a), u), dot(sub(q, a), u));
                let (lo, hi) = (t0.min(t1), t0.max(t1));
                let l = len(sub(b, a));
                (hi.min(l) - lo.max(0.0)) > 0.6 * l
            });
            if !(paired || thick) {
                continue;
            }
            // nothing in the way (beyond the ends)
            let l = len(sub(b, a));
            let steps = (l / (self.cell * 0.5)).ceil() as usize;
            let clear = (0..=steps).all(|k| {
                let t = k as f64 / steps.max(1) as f64 * l;
                if t < 0.08 || t > l - 0.08 {
                    return true;
                }
                self.idx(a.0 + u.0 * t, a.1 + u.1 * t)
                    .is_none_or(|i| !self.wall[i])
            });
            if clear {
                keep.push((a, b));
            }
        }
        for (a, b) in keep {
            let line = Line { a, b, half: 0.0 };
            self.draw_line(&line);
            self.lines.push(line);
            self.bridges.push((a, b));
        }
    }

    /// The free region around cell `start` (4-connected): its cells and
    /// whether it reaches the raster's edge.
    fn region(&self, start: usize, label: &mut [u32], id: u32) -> (Vec<usize>, bool) {
        let mut cells = Vec::new();
        let mut border = false;
        let mut q = VecDeque::new();
        label[start] = id;
        q.push_back(start);
        while let Some(i) = q.pop_front() {
            cells.push(i);
            let (x, y) = (i % self.w, i / self.w);
            if x == 0 || y == 0 || x + 1 == self.w || y + 1 == self.h {
                border = true;
            }
            let mut push = |j: usize| {
                if !self.wall[j] && label[j] == 0 {
                    label[j] = id;
                    q.push_back(j);
                }
            };
            if x > 0 {
                push(i - 1);
            }
            if x + 1 < self.w {
                push(i + 1);
            }
            if y > 0 {
                push(i - self.w);
            }
            if y + 1 < self.h {
                push(i + self.w);
            }
        }
        (cells, border)
    }

    /// The room around a point (floor metres), with the fixtures in it.
    pub fn room_at(&self, p: (f64, f64)) -> Result<RoomOutline, RoomError> {
        let i = self.idx(p.0, p.1).ok_or(RoomError::Outside)?;
        if self.wall[i] {
            return Err(RoomError::OnWall);
        }
        let an = self.analyse();
        let k = an.label[i] as usize - 1;
        if an.regions[k].border {
            return Err(RoomError::Open);
        }
        let r = an.owner[k].unwrap_or(k);
        if an.regions[r].area < 0.5 {
            return Err(RoomError::TooSmall);
        }
        Ok(self.room_of(&an, r))
    }

    /// The regions of the plan, which of them are rooms and which join a
    /// room (see the module text).
    fn analyse(&self) -> Analysis {
        let mut label = vec![0u32; self.w * self.h];
        let mut regions: Vec<Region> = Vec::new();
        for start in 0..self.w * self.h {
            if self.wall[start] || label[start] != 0 {
                continue;
            }
            let id = regions.len() as u32 + 1;
            let (cells, border) = self.region(start, &mut label, id);
            let area = cells.len() as f64 * self.cell * self.cell;
            let half = if border {
                f64::MAX
            } else {
                self.half_width(&cells)
            };
            regions.push(Region {
                cells,
                border,
                area,
                half,
            });
        }
        let n = regions.len();
        let is_room = |r: &Region| !r.border && r.area >= MIN_AREA && r.half >= MIN_HALF_WIDTH;
        // a narrow room (a counter 60–75 cm deep) may still join another
        let firm = |r: &Region| is_room(r) && r.half >= JOIN_HALF_WIDTH;
        let candidate = |r: &Region| {
            !r.border && r.area <= JOIN_AREA && (r.area < MIN_AREA || r.half < JOIN_HALF_WIDTH)
        };
        // neighbours across thin lines (up to 5 cm of wall)
        let reach = ((0.05 / self.cell).ceil() as usize).max(2);
        let mut near: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut seen = vec![0u32; self.w * self.h];
        let mut q: VecDeque<(usize, usize)> = VecDeque::new();
        for (k, r) in regions.iter().enumerate() {
            if !candidate(r) {
                continue;
            }
            let stamp = k as u32 + 1;
            let mut found: Vec<usize> = Vec::new();
            q.clear();
            q.extend(r.cells.iter().map(|&c| (c, 0usize)));
            while let Some((c, d)) = q.pop_front() {
                let (x, y) = (c % self.w, c / self.w);
                let mut look = |j: usize, q: &mut VecDeque<(usize, usize)>| {
                    let l = label[j];
                    if self.wall[j] {
                        if d < reach && seen[j] != stamp {
                            seen[j] = stamp;
                            q.push_back((j, d + 1));
                        }
                    } else if l != stamp && l != 0 {
                        let o = l as usize - 1;
                        if !found.contains(&o) {
                            found.push(o);
                        }
                    }
                };
                if x > 0 {
                    look(c - 1, &mut q);
                }
                if x + 1 < self.w {
                    look(c + 1, &mut q);
                }
                if y > 0 {
                    look(c - self.w, &mut q);
                }
                if y + 1 < self.h {
                    look(c + self.w, &mut q);
                }
            }
            found.sort_unstable();
            near[k] = found;
        }
        let mut owner: Vec<Option<usize>> = regions
            .iter()
            .enumerate()
            .map(|(k, r)| firm(r).then_some(k))
            .collect();
        // a stair (or a hatch's strips): narrow regions in a row of three
        // or more alike (the last tread has one neighbour like it)
        let alike = |k: usize, o: usize| {
            let (r, q) = (&regions[k], &regions[o]);
            !q.border
                && r.half < 0.2
                && (q.area / r.area - 1.0).abs() < 0.3
                && (q.half / r.half - 1.0).abs() < 0.3
        };
        let alikes: Vec<usize> = (0..n)
            .map(|k| near[k].iter().filter(|&&o| alike(k, o)).count())
            .collect();
        let stair =
            |k: usize| alikes[k] >= 2 || near[k].iter().any(|&o| alike(k, o) && alikes[o] >= 2);
        // never joined: wall cavities, what touches the outside, stairs
        let joinable: Vec<bool> = regions
            .iter()
            .enumerate()
            .map(|(k, r)| {
                candidate(r)
                    && owner[k].is_none()
                    && !near[k].iter().any(|&o| regions[o].border)
                    && !self.wall_strip(r)
                    && !stair(k)
                    // a doorway into a stair: between two spaces
                    && !near[k].iter().any(|&o| stair(o))
            })
            .collect();
        // only what touches a room itself joins it: what is drawn inside a
        // fixture is inside its outline anyway, and a chain would reach
        // through a window to a light well outside
        for k in 0..n {
            if !joinable[k] {
                continue;
            }
            let mut rooms: Vec<usize> = near[k].iter().filter_map(|&o| owner[o]).collect();
            rooms.sort_unstable();
            rooms.dedup();
            if let [r] = rooms[..] {
                owner[k] = Some(r);
            }
        }
        // narrow rooms that joined nothing stay rooms
        for (k, r) in regions.iter().enumerate() {
            if owner[k].is_none() && is_room(r) {
                owner[k] = Some(k);
            }
        }
        Analysis {
            label,
            regions,
            owner,
        }
    }

    /// The room region `r` with what joined it: outline, name, fixtures.
    fn room_of(&self, an: &Analysis, r: usize) -> RoomOutline {
        let joined: Vec<usize> = (0..an.regions.len())
            .filter(|&k| k != r && an.owner[k] == Some(r))
            .collect();
        let mut cells = an.regions[r].cells.clone();
        for &k in &joined {
            cells.extend_from_slice(&an.regions[k].cells);
        }
        let mut room = self.outline(&cells);
        room.hatched = self.hatched(&an.regions[r].cells, &room.polygon);
        room.fixtures = self.fixtures(an, r, &joined, room.name.as_deref());
        room
    }

    /// Every enclosed room of the plan, with its fixtures.
    pub fn all_rooms(&self) -> Vec<RoomOutline> {
        let an = self.analyse();
        let mut found: Vec<(RoomOutline, (f64, f64))> = Vec::new();
        for (k, reg) in an.regions.iter().enumerate() {
            if an.owner[k] != Some(k) {
                continue;
            }
            let inner = self.centre(reg.cells[reg.cells.len() / 2]);
            // hatched: ground, not a room
            let probe = self.outline(&reg.cells);
            if self.hatched(&reg.cells, &probe.polygon) {
                continue;
            }
            let room = self.room_of(&an, k);
            // a title block: the box with the scale note
            if let Some(note) = &self.scale_note {
                if self
                    .labels_in(&room.polygon)
                    .iter()
                    .any(|t| t.0.replace(' ', "").contains(note.as_str()))
                {
                    continue;
                }
            }
            found.push((room, inner));
        }
        // regions inside another's outline: a sheet border round the
        // building (what is inside is a large part of it: the border is
        // no room) or furniture, columns, a table in a room (small: those
        // are no rooms)
        let n = found.len();
        let mut drop = vec![false; n];
        for i in 0..n {
            let inner: Vec<usize> = (0..n)
                .filter(|&j| {
                    j != i
                        && found[j].0.area < found[i].0.area
                        && inside(&found[i].0.polygon, found[j].1)
                })
                .collect();
            if inner.is_empty() {
                continue;
            }
            let within: f64 = inner.iter().map(|&j| found[j].0.area).sum();
            if within > 0.3 * found[i].0.area {
                drop[i] = true;
            } else {
                for j in inner {
                    drop[j] = true;
                }
            }
        }
        found
            .into_iter()
            .zip(drop)
            .filter(|(_, d)| !d)
            .map(|((r, _), _)| r)
            .collect()
    }

    /// Half the width of a region (m): its largest distance to its edge.
    fn half_width(&self, cells: &[usize]) -> f64 {
        let (x0, y0, bw, bh) = self.bbox(cells, 1);
        let mut outside = vec![true; bw * bh];
        for &i in cells {
            outside[(i / self.w - y0 + 1) * bw + (i % self.w - x0 + 1)] = false;
        }
        let d = distance(&outside, bw, bh);
        let max = d.iter().cloned().fold(0.0, f64::max).sqrt();
        max * self.cell
    }

    /// The box of some cells with a margin: (x0, y0, width, height) in cells.
    fn bbox(&self, cells: &[usize], pad: usize) -> (usize, usize, usize, usize) {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for &i in cells {
            let (x, y) = (i % self.w, i / self.w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        (x0, y0, x1 - x0 + 1 + 2 * pad, y1 - y0 + 1 + 2 * pad)
    }

    /// The cells of a region with its holes filled (a fixture whole).
    fn filled(&self, cells: &[usize]) -> Vec<usize> {
        let (x0, y0, bw, bh) = self.bbox(cells, 1);
        let mut inr = vec![false; bw * bh];
        for &i in cells {
            inr[(i / self.w - y0 + 1) * bw + (i % self.w - x0 + 1)] = true;
        }
        // what the frame reaches round the region is outside
        let mut out = vec![false; bw * bh];
        let mut stack: Vec<usize> = (0..bw).chain((bh - 1) * bw..bh * bw).collect();
        stack.extend((0..bh).flat_map(|y| [y * bw, y * bw + bw - 1]));
        while let Some(c) = stack.pop() {
            if out[c] || inr[c] {
                continue;
            }
            out[c] = true;
            let (x, y) = (c % bw, c / bw);
            if x > 0 {
                stack.push(c - 1);
            }
            if x + 1 < bw {
                stack.push(c + 1);
            }
            if y > 0 {
                stack.push(c - bw);
            }
            if y + 1 < bh {
                stack.push(c + bw);
            }
        }
        let mut v = Vec::new();
        for by in 1..bh - 1 {
            for bx in 1..bw - 1 {
                if !out[by * bw + bx] {
                    v.push((by - 1 + y0) * self.w + (bx - 1 + x0));
                }
            }
        }
        v
    }

    /// The space inside a double-line wall or a window's niche: a strip
    /// 6–52 cm wide, three times as long or more, without holes.
    fn wall_strip(&self, r: &Region) -> bool {
        let width = 2.0 * r.half;
        if !(0.06..=0.52).contains(&width) || r.area < 3.0 * width * width {
            return false;
        }
        let holes = self.filled(&r.cells).len() - r.cells.len();
        (holes as f64) * self.cell * self.cell < 0.01
    }

    /// The shapes drawn inside a fixture (lines not touching its outline:
    /// a drain, hob rings, a draining board's ribs, an inner outline):
    /// each one's size (long, short side, m) and how much of its box it
    /// fills with what it encloses (a ring ~0.8, a star ~0.4).
    fn islands(&self, whole: &[usize], own: &[usize]) -> Vec<(f64, f64, f64)> {
        let inside: std::collections::HashSet<usize> =
            whole.iter().copied().filter(|&c| self.wall[c]).collect();
        let _ = own;
        let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut out = Vec::new();
        for &c0 in &inside {
            if !seen.insert(c0) {
                continue;
            }
            let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
            let mut stack = vec![c0];
            let mut part: Vec<usize> = Vec::new();
            while let Some(c) = stack.pop() {
                part.push(c);
                let (x, y) = (c % self.w, c / self.w);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                for dy in -1i64..=1 {
                    for dx in -1i64..=1 {
                        let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                        if nx < 0 || ny < 0 {
                            continue;
                        }
                        let j = ny as usize * self.w + nx as usize;
                        if inside.contains(&j) && seen.insert(j) {
                            stack.push(j);
                        }
                    }
                }
            }
            let (a, b) = (
                (x1 - x0 + 1) as f64 * self.cell,
                (y1 - y0 + 1) as f64 * self.cell,
            );
            let solid = self.filled(&part).len() as f64 * self.cell * self.cell / (a * b);
            out.push((a.max(b), a.min(b), solid));
        }
        out
    }

    /// The fixtures among the regions `joined` to room `r` (see
    /// [`FixtureKind`]); `name` = the room's name (a kitchen?).
    fn fixtures(
        &self,
        an: &Analysis,
        r: usize,
        joined: &[usize],
        name: Option<&str>,
    ) -> Vec<Fixture> {
        let _ = r;
        let a2 = self.cell * self.cell;
        // each joined region whole (holes filled); the top-level ones are
        // inside no other
        let whole: Vec<Vec<usize>> = joined
            .iter()
            .map(|&k| self.filled(&an.regions[k].cells))
            .collect();
        let sets: Vec<std::collections::HashSet<usize>> =
            whole.iter().map(|w| w.iter().copied().collect()).collect();
        let top: Vec<bool> = (0..joined.len())
            .map(|i| {
                let c = an.regions[joined[i]].cells[0];
                !(0..joined.len())
                    .any(|j| j != i && whole[j].len() > whole[i].len() && sets[j].contains(&c))
            })
            .collect();
        let size_of = |cells: &[usize]| {
            let (_, _, bw, bh) = self.bbox(cells, 0);
            let (a, b) = (bw as f64 * self.cell, bh as f64 * self.cell);
            (a.max(b), a.min(b))
        };
        let lower = name.unwrap_or("").to_lowercase();
        let named_kitchen = [
            "küche", "kueche", "kuche", "kitchen", "cuisine", "cocina", "cucina", "cozinha",
            "кухн", "厨房",
        ]
        .iter()
        .any(|w| lower.contains(w));
        // what is drawn inside each top-level shape
        struct Top {
            i: usize,
            l: f64,
            s: f64,
            area: f64,
            depth: f64,
            drains: usize,
            rings: usize,
            ribs: usize,
            marks: usize,
        }
        let tops: Vec<Top> = (0..joined.len())
            .filter(|&i| top[i])
            .map(|i| {
                let (l, s) = size_of(&whole[i]);
                let isl = self.islands(&whole[i], &an.regions[joined[i]].cells);
                Top {
                    i,
                    l,
                    s,
                    area: whole[i].len() as f64 * a2,
                    depth: 2.0 * an.regions[joined[i]].half,
                    drains: isl.iter().filter(|x| x.0 <= 0.09).count(),
                    rings: isl
                        .iter()
                        .filter(|x| {
                            (0.08..=0.26).contains(&x.0) && x.0 / x.1.max(1e-9) < 1.6 && x.2 >= 0.6
                        })
                        .count(),
                    ribs: isl
                        .iter()
                        .filter(|x| x.1 <= 0.04 && x.0 >= 4.0 * x.1.max(self.cell))
                        .count(),
                    marks: isl.len(),
                }
            })
            .collect();
        let hob =
            |t: &Top| (0.45..=0.8).contains(&t.l) && (0.45..=0.8).contains(&t.s) && t.rings >= 3;
        let kitchen = named_kitchen || tops.iter().any(hob);
        let make = |kind: FixtureKind, cells: &[usize]| -> Option<Fixture> {
            let raw = trace(cells, self.w);
            if raw.len() < 3 {
                return None;
            }
            let pts: Vec<(f64, f64)> = raw
                .iter()
                .map(|&(gx, gy)| {
                    (
                        self.x0 + gx as f64 * self.cell,
                        self.y0 + gy as f64 * self.cell,
                    )
                })
                .collect();
            let polygon = simplify(&pts, 1.5 * self.cell);
            let n = cells.len() as f64;
            let c = cells.iter().fold((0.0, 0.0), |a, &i| {
                let p = self.centre(i);
                (a.0 + p.0 / n, a.1 + p.1 / n)
            });
            Some(Fixture {
                kind,
                polygon,
                centre: c,
                size: size_of(cells),
            })
        };
        let mut out: Vec<Fixture> = Vec::new();
        if kitchen {
            // the run of worktop: pieces, hob, sink, appliances in it
            let mut run: Vec<usize> = Vec::new();
            let mut sink: Vec<usize> = Vec::new();
            for t in &tops {
                if hob(t) {
                    out.extend(make(FixtureKind::Hob, &whole[t.i]));
                    run.push(t.i);
                } else if (t.drains >= 1 && (0.06..=0.9).contains(&t.area) && t.l <= 1.3)
                    || t.ribs >= 4
                {
                    sink.push(t.i);
                    run.push(t.i);
                } else if (0.45..=0.8).contains(&t.l) && (0.45..=0.8).contains(&t.s) && t.marks >= 1
                {
                    out.extend(make(FixtureKind::Appliance, &whole[t.i]));
                    run.push(t.i);
                } else if (0.4..=0.8).contains(&t.depth) && t.area >= 0.2 {
                    run.push(t.i);
                }
            }
            // a sink: basin and draining board side by side
            let mut groups: Vec<Vec<usize>> = Vec::new();
            for &i in &sink {
                let b = self.bbox(&whole[i], 0);
                let close = |j: usize| {
                    let o = self.bbox(&whole[j], 0);
                    let gap = (10.0 * 0.0f64).max(0.0);
                    let _ = gap;
                    let dx = (o.0 as i64 - (b.0 + b.2) as i64).max(b.0 as i64 - (o.0 + o.2) as i64);
                    let dy = (o.1 as i64 - (b.1 + b.3) as i64).max(b.1 as i64 - (o.1 + o.3) as i64);
                    (dx.max(dy) as f64) * self.cell <= 0.15
                };
                match groups.iter_mut().find(|g| g.iter().any(|&j| close(j))) {
                    Some(g) => g.push(i),
                    None => groups.push(vec![i]),
                }
            }
            for g in groups {
                let cells: Vec<usize> = g.iter().flat_map(|&i| whole[i].iter().copied()).collect();
                out.extend(make(FixtureKind::KitchenSink, &cells));
            }
            if !run.is_empty() {
                let cells: Vec<usize> =
                    run.iter().flat_map(|&i| whole[i].iter().copied()).collect();
                // the lines between the pieces closed: each run one worktop
                let cells = self.close_region(&cells, 3);
                for part in self.components(&cells) {
                    if part.len() as f64 * a2 >= 0.3 {
                        out.extend(make(FixtureKind::Worktop, &part));
                    }
                }
            }
        } else {
            // sanitary rules only where sanitary things are: a bathroom or
            // WC by its name, or a room without a name holding a bathtub or
            // a shower (a sofa in a living room is no bathtub)
            let tub = |t: &Top| (1.4..=2.2).contains(&t.l) && (0.6..=1.0).contains(&t.s);
            let tray = |t: &Top| {
                (0.7..=1.3).contains(&t.l) && (0.7..=1.3).contains(&t.s) && t.l / t.s < 1.35
            };
            let named_sanitary = [
                "bad",
                "wc",
                "toilet",
                "dusch",
                "bath",
                "shower",
                "restroom",
                "salle de bain",
                "salle d'eau",
                "baño",
                "aseo",
                "bagno",
                "banheiro",
                "ванн",
                "туалет",
                "санузел",
                "卫生间",
                "浴室",
                "厕所",
                "洗手间",
            ]
            .iter()
            .any(|w| lower.contains(w));
            let sanitary =
                named_sanitary || (name.is_none() && tops.iter().any(|t| tub(t) || tray(t)));
            for t in tops.iter().filter(|_| sanitary) {
                let kind = if tub(t) {
                    Some(FixtureKind::Bathtub)
                } else if tray(t) {
                    Some(FixtureKind::Shower)
                } else if (0.35..=0.9).contains(&t.l)
                    && (0.3..=0.7).contains(&t.s)
                    && t.area >= 0.08
                {
                    if t.drains >= 1 {
                        Some(FixtureKind::Washbasin)
                    } else {
                        Some(FixtureKind::Toilet)
                    }
                } else {
                    None
                };
                if let Some(k) = kind {
                    out.extend(make(k, &whole[t.i]));
                }
            }
        }
        out
    }

    /// The 4-connected parts of a set of cells.
    fn components(&self, cells: &[usize]) -> Vec<Vec<usize>> {
        let set: std::collections::HashSet<usize> = cells.iter().copied().collect();
        let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut out = Vec::new();
        for &c0 in cells {
            if !seen.insert(c0) {
                continue;
            }
            let mut part = vec![];
            let mut stack = vec![c0];
            while let Some(c) = stack.pop() {
                part.push(c);
                let (x, y) = (c % self.w, c / self.w);
                let mut push = |j: usize| {
                    if set.contains(&j) && seen.insert(j) {
                        stack.push(j);
                    }
                };
                if x > 0 {
                    push(c - 1);
                }
                push(c + 1);
                if y > 0 {
                    push(c - self.w);
                }
                push(c + self.w);
            }
            out.push(part);
        }
        out
    }

    fn labels_in(&self, poly: &[(f64, f64)]) -> Vec<&(String, f64, f64, f64)> {
        self.labels
            .iter()
            .filter(|t| inside(poly, (t.1, t.2)))
            .collect()
    }

    /// Outline of a region: traced, simplified, laid onto the wall faces.
    fn outline(&self, cells: &[usize]) -> RoomOutline {
        // lines that only stick into the room (an open door leaf, a loose
        // line) are closed over: the region closed by two cells
        let closed = self.close_region(cells, 2);
        let raw = trace(&closed, self.w);
        let pts: Vec<(f64, f64)> = raw
            .iter()
            .map(|&(gx, gy)| {
                (
                    self.x0 + gx as f64 * self.cell,
                    self.y0 + gy as f64 * self.cell,
                )
            })
            .collect();
        // the area inside the traced boundary (tables and columns are holes
        // of the region, not of the room)
        let region_area = polygon_area(&pts).abs();
        let mut simple = simplify(&pts, 2.5 * self.cell);
        if !self.vector {
            // a picture's wall line is a cell or so wide: its middle is the
            // face, half a cell beyond the free space
            simple = offset(&simple, 0.5 * self.cell);
        }
        let mut poly = self.fit_edges(&simple);
        let a = polygon_area(&poly).abs();
        if poly.len() < 3 || (a - region_area).abs() > 0.1 * region_area {
            poly = simple;
        }
        // clockwise on screen (y down) = counter-clockwise in a y-up view
        if polygon_area(&poly) < 0.0 {
            poly.reverse();
        }
        let area = polygon_area(&poly).abs();
        let mut room = RoomOutline {
            polygon: poly,
            area,
            name: None,
            stated_area: None,
            stated_height: None,
            hatched: false,
            fixtures: Vec::new(),
        };
        self.name_room(&mut room);
        room
    }

    /// The cells of a region closed by `r` cells (morphological closing
    /// within the region's box): thin intrusions filled, walls to other
    /// regions kept.
    fn close_region(&self, cells: &[usize], r: usize) -> Vec<usize> {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for &i in cells {
            let (x, y) = (i % self.w, i / self.w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        let pad = r + 1;
        let (bw, bh) = (x1 - x0 + 1 + 2 * pad, y1 - y0 + 1 + 2 * pad);
        let mut inr = vec![false; bw * bh];
        for &i in cells {
            inr[(i / self.w - y0 + pad) * bw + (i % self.w - x0 + pad)] = true;
        }
        let rr = (r * r) as f64;
        let d = distance(&inr, bw, bh);
        let grown: Vec<bool> = d.iter().map(|&v| v <= rr).collect();
        let outside: Vec<bool> = grown.iter().map(|&g| !g).collect();
        let d2 = distance(&outside, bw, bh);
        let mut out = Vec::with_capacity(cells.len());
        for by in 0..bh {
            for bx in 0..bw {
                if d2[by * bw + bx] > rr || inr[by * bw + bx] {
                    let (gx, gy) = (bx + x0, by + y0);
                    if gx >= pad && gy >= pad && gx - pad < self.w && gy - pad < self.h {
                        out.push((gy - pad) * self.w + (gx - pad));
                    }
                }
            }
        }
        out
    }

    /// Each edge onto the wall face it runs along (vector plans), or onto
    /// the axes when within 2°; corners where the new edges meet.
    fn fit_edges(&self, p: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let n = p.len();
        if n < 3 {
            return p.to_vec();
        }
        let sin_par = 2f64.to_radians().sin();
        // each edge as (point, unit direction)
        let mut edges: Vec<((f64, f64), (f64, f64))> = Vec::with_capacity(n);
        for k in 0..n {
            let (a, b) = (p[k], p[(k + 1) % n]);
            let l = len(sub(b, a));
            let u = unit(sub(b, a));
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let mut line = (mid, u);
            let mut snapped = false;
            if self.vector && l >= 4.0 * self.cell {
                if let Some(face) = self.face_along(a, b, u, l) {
                    line = face;
                    snapped = true;
                }
            }
            if !snapped && l >= 4.0 * self.cell {
                // nearly on an axis: on it
                if u.1.abs() < sin_par {
                    line = (mid, (u.0.signum(), 0.0));
                } else if u.0.abs() < sin_par {
                    line = (mid, (0.0, u.1.signum()));
                }
            }
            edges.push(line);
        }
        let mut out: Vec<(f64, f64)> = Vec::with_capacity(n);
        for k in 0..n {
            let (p1, u1) = edges[(k + n - 1) % n];
            let (p2, u2) = edges[k];
            let c = cross(u1, u2);
            if c.abs() > 15f64.to_radians().sin() {
                let t = cross(sub(p2, p1), u2) / c;
                out.push((p1.0 + u1.0 * t, p1.1 + u1.1 * t));
            } else {
                out.push(p[k]);
            }
        }
        clean(out, 0.005)
    }

    /// The drawn face a polygon edge runs along: parallel within 2°,
    /// within 2.5 cells, overlapping a third of the edge (or 0.5 m).
    fn face_along(
        &self,
        a: (f64, f64),
        b: (f64, f64),
        u: (f64, f64),
        l: f64,
    ) -> Option<((f64, f64), (f64, f64))> {
        let sin_par = 2f64.to_radians().sin();
        let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let reach = 2.5 * self.cell;
        let (lo, hi) = (
            (a.0.min(b.0) - reach, a.1.min(b.1) - reach),
            (a.0.max(b.0) + reach, a.1.max(b.1) + reach),
        );
        // distance, overlap, point, direction
        let mut best: Option<(f64, f64, Point, Point)> = None;
        let mut seen = std::collections::HashSet::new();
        for bx in ((lo.0 / BUCKET).floor() as i32)..=((hi.0 / BUCKET).floor() as i32) {
            for by in ((lo.1 / BUCKET).floor() as i32)..=((hi.1 / BUCKET).floor() as i32) {
                for &k in self
                    .buckets
                    .get(&(bx, by))
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
                {
                    if !seen.insert(k) {
                        continue;
                    }
                    let ln = &self.lines[k];
                    let d = unit(sub(ln.b, ln.a));
                    if cross(u, d).abs() > sin_par {
                        continue;
                    }
                    // the face nearer the edge's middle, measured square to
                    // the line itself (a thick stroke has two faces: a wall
                    // drawn as one line of 6 cm or more; a finer stroke is a
                    // face at its centre line)
                    let nl = (-d.1, d.0);
                    let off = dot(sub(ln.a, mid), nl);
                    let faces = if ln.half >= 0.03 {
                        vec![off - ln.half, off + ln.half]
                    } else {
                        vec![off]
                    };
                    let face = faces
                        .into_iter()
                        .min_by(|x, y| x.abs().total_cmp(&y.abs()))
                        .unwrap();
                    if face.abs() > reach {
                        continue;
                    }
                    let (ta, tb) = (dot(sub(ln.a, a), u), dot(sub(ln.b, a), u));
                    let overlap = (ta.max(tb).min(l) - ta.min(tb).max(0.0)).max(0.0);
                    if overlap < (l / 3.0).min(0.5) {
                        continue;
                    }
                    let point = (mid.0 + nl.0 * face, mid.1 + nl.1 * face);
                    let dir = if dot(d, u) >= 0.0 { d } else { (-d.0, -d.1) };
                    if best.is_none_or(|bst| {
                        face.abs() < bst.0 - 1e-9
                            || ((face.abs() - bst.0).abs() < 1e-9 && overlap > bst.1)
                    }) {
                        best = Some((face.abs(), overlap, point, dir));
                    }
                }
            }
        }
        best.map(|b| (b.2, b.3))
    }

    /// Name, stated area and height from the texts inside: the largest
    /// text with letters, then a room number ("1.01", "B-12") when one is
    /// there. Levels ("-1,75", "±0,00") and other numbers are no names.
    fn name_room(&self, room: &mut RoomOutline) {
        let mut words: Vec<&(String, f64, f64, f64)> = Vec::new();
        let mut numbers: Vec<&(String, f64, f64, f64)> = Vec::new();
        for t in self.labels_in(&room.polygon) {
            let s = t.0.trim();
            if let Some(a) = stated_area(s) {
                room.stated_area.get_or_insert(a);
            } else if let Some(h) = stated_height(s) {
                room.stated_height.get_or_insert(h);
            } else if is_word(s) {
                words.push(t);
            } else if room_number(s) {
                numbers.push(t);
            }
        }
        // the room's middle: a stamp sits there, notes elsewhere
        let mid = centroid(&room.polygon);
        let near = |t: &(String, f64, f64, f64)| (t.1 - mid.0).hypot(t.2 - mid.1);
        let order = |a: &&(String, f64, f64, f64), b: &&(String, f64, f64, f64)| {
            b.3.total_cmp(&a.3)
                .then(a.2.total_cmp(&b.2))
                .then(a.1.total_cmp(&b.1))
        };
        numbers.sort_by(order);
        // among the largest words (within a quarter: read boxes vary) the
        // one nearest the middle
        let top = words.iter().map(|t| t.3).fold(0.0, f64::max);
        let best = words
            .iter()
            .filter(|t| t.3 >= 0.75 * top)
            .min_by(|a, b| near(a).total_cmp(&near(b)));
        let mut name: Vec<&str> = best.iter().map(|t| t.0.trim()).collect();
        // a room number goes with a name (or stands alone)
        if let Some(n) = numbers.first() {
            if !name.iter().any(|w| w.contains(n.0.trim())) {
                name.push(n.0.trim());
            }
        }
        if !name.is_empty() {
            room.name = Some(name.join(" "));
        }
    }

    /// Covered by hatching: in a picture, rows of regularly spaced grey
    /// marks over most of the region; in a vector plan, a family of
    /// parallel slanted lines at regular distances.
    fn hatched(&self, cells: &[usize], polygon: &[(f64, f64)]) -> bool {
        if !self.grey.is_empty() {
            return self.hatched_picture(cells);
        }
        let area = polygon_area(polygon).abs();
        if area <= 0.0 {
            return false;
        }
        // lines through the room by direction (5° bins)
        let mut fam: HashMap<i32, Vec<(f64, f64)>> = HashMap::new(); // (offset, length)
        for &(a, b) in &self.slanted {
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            if !inside(polygon, mid) {
                continue;
            }
            let ang = (b.1 - a.1).atan2(b.0 - a.0).to_degrees().rem_euclid(180.0);
            let u = unit(sub(b, a));
            let off = cross(u, a);
            fam.entry((ang / 5.0) as i32)
                .or_default()
                .push((off, len(sub(b, a))));
        }
        fam.into_values().any(|mut v| {
            if v.len() < 6 {
                return false;
            }
            let total: f64 = v.iter().map(|x| x.1).sum();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let offs: Vec<f64> = v.iter().map(|x| x.0).collect();
            let mut gaps: Vec<f64> = offs.windows(2).map(|w| w[1] - w[0]).collect();
            gaps.retain(|g| *g > 1e-3);
            regular(&gaps, 1.0) && total >= 0.5 * area
        })
    }

    fn hatched_picture(&self, cells: &[usize]) -> bool {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for &i in cells {
            let (x, y) = (i % self.w, i / self.w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        let (bw, bh) = (x1 - x0 + 3, y1 - y0 + 3);
        let mut outside = vec![true; bw * bh];
        for &i in cells {
            outside[(i / self.w - y0 + 1) * bw + (i % self.w - x0 + 1)] = false;
        }
        // away from the walls (3 cells)
        let d = distance(&outside, bw, bh);
        let (mut rows, mut striped, mut marked, mut inner) = (0usize, 0usize, 0usize, 0usize);
        for by in 1..bh - 1 {
            let mut starts: Vec<usize> = Vec::new();
            let mut n = 0;
            let mut prev = false;
            for bx in 1..bw - 1 {
                if d[by * bw + bx] < 9.0 {
                    prev = false;
                    continue;
                }
                n += 1;
                let k = (by - 1 + y0) * self.w + (bx - 1 + x0);
                let m = self.grey[k] < 215;
                if m {
                    marked += 1;
                    if !prev {
                        starts.push(bx);
                    }
                }
                prev = m;
            }
            inner += n;
            if n < 20 {
                continue;
            }
            rows += 1;
            let gaps: Vec<f64> = starts
                .windows(2)
                .map(|w| (w[1] - w[0]) as f64 * self.cell)
                .collect();
            // most gaps alike (a text box in the hatching leaves one wide)
            if starts.len() >= 4 {
                let m = {
                    let mut g = gaps.clone();
                    g.sort_by(f64::total_cmp);
                    g[g.len() / 2]
                };
                let alike = gaps.iter().filter(|g| (*g / m - 1.0).abs() < 0.35).count();
                if m <= 0.6 && alike as f64 >= 0.7 * gaps.len() as f64 {
                    striped += 1;
                }
            }
        }
        let cover = marked as f64 / inner.max(1) as f64;
        rows >= 5 && striped as f64 >= 0.6 * rows as f64 && (0.08..=0.8).contains(&cover)
    }
}

/// Gaps of a regular pattern: at most `max` (m) apart on average, varying
/// by less than 35 %.
fn regular(gaps: &[f64], max: f64) -> bool {
    if gaps.len() < 3 {
        return false;
    }
    let n = gaps.len() as f64;
    let mean = gaps.iter().sum::<f64>() / n;
    let var = gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / n;
    mean > 0.0 && mean <= max && var.sqrt() / mean < 0.35
}

/// A name: two letters or more, and mostly letters ("Keller 1", "Büro";
/// not "L/B/T =", "40/40/50 cm").
fn is_word(s: &str) -> bool {
    let chars: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    let letters = chars.iter().filter(|c| c.is_alphabetic()).count();
    // a word broken at the line's end belongs to a note
    letters >= 2 && 2 * letters > chars.len() && !s.trim_end().ends_with('-')
}

/// A room number: digits with points, hyphens or slashes, perhaps a
/// letter in front ("1.01", "0.12", "B-12", "2/3"); no sign.
fn room_number(s: &str) -> bool {
    let t = s.trim();
    let body = t
        .strip_prefix(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(t);
    !body.is_empty()
        && t.len() <= 10
        && body.starts_with(|c: char| c.is_ascii_digit())
        && body
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '/'))
}

/// "18,40 m²", "18.4 m2", "NGF 18,40 qm" → 18.4.
fn stated_area(s: &str) -> Option<f64> {
    let l = s.to_lowercase();
    let pos = l
        .find("m²")
        .or_else(|| {
            l.find("m2")
                .filter(|&p| !l[p + 2..].starts_with(|c: char| c.is_ascii_digit()))
        })
        .or_else(|| l.find("qm"))?;
    let before = &l[..pos];
    let num: String = before
        .trim_end()
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let v: f64 = num.replace(',', ".").parse().ok()?;
    (v > 0.0).then_some(v)
}

/// "LH 2,75", "RH: 3.00 m", "lichte Höhe 2,80", "h = 2.75" → metres.
fn stated_height(s: &str) -> Option<f64> {
    let l = s.to_lowercase();
    let starts = [
        "lh",
        "rh",
        "lichte höhe",
        "raumhöhe",
        "h=",
        "h =",
        "h:",
        "ch",
        "hauteur",
        "altezza",
        "altura",
        "высота",
        "净高",
        "层高",
    ];
    if !starts.iter().any(|w| l.trim_start().starts_with(w)) {
        return None;
    }
    let num: String = l
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .collect();
    let mut v: f64 = num.replace(',', ".").parse().ok()?;
    if v > 100.0 {
        v /= 1000.0; // mm
    }
    (1.8..=30.0).contains(&v).then_some(v)
}

/// Squared Euclidean distance (in cells) to the nearest `true` cell
/// (Felzenszwalb–Huttenlocher, two passes).
fn distance(set: &[bool], w: usize, h: usize) -> Vec<f64> {
    // far beyond any squared distance, small enough to stay exact
    const INF: f64 = 1e12;
    let mut d: Vec<f64> = set.iter().map(|&b| if b { 0.0 } else { INF }).collect();
    let mut f = vec![0.0; w.max(h)];
    let mut out = vec![0.0; w.max(h)];
    // columns
    for x in 0..w {
        for y in 0..h {
            f[y] = d[y * w + x];
        }
        dt1(&f[..h], &mut out[..h]);
        for y in 0..h {
            d[y * w + x] = out[y];
        }
    }
    // rows
    for y in 0..h {
        f[..w].copy_from_slice(&d[y * w..(y + 1) * w]);
        dt1(&f[..w], &mut out[..w]);
        d[y * w..(y + 1) * w].copy_from_slice(&out[..w]);
    }
    d
}

fn dt1(f: &[f64], d: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f64; n + 1];
    let mut k = 0usize;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let meet = |q: usize, p: usize| {
        ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * q as f64 - 2.0 * p as f64)
    };
    for q in 1..n {
        let mut s = meet(q, v[k]);
        while s <= z[k] {
            k -= 1;
            s = meet(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        *out = (q as f64 - v[k] as f64).powi(2) + f[v[k]];
    }
}

/// The outer boundary of a set of cells, as grid corners in order.
fn trace(cells: &[usize], w: usize) -> Vec<(i64, i64)> {
    let set: std::collections::HashSet<usize> = cells.iter().copied().collect();
    let has = |x: i64, y: i64| {
        x >= 0 && y >= 0 && (x as usize) < w && set.contains(&(y as usize * w + x as usize))
    };
    // directed boundary edges, the region on the same side of each
    let mut next: HashMap<(i64, i64), Vec<(i64, i64)>> = HashMap::new();
    for &c in cells {
        let (x, y) = ((c % w) as i64, (c / w) as i64);
        if !has(x, y - 1) {
            next.entry((x + 1, y)).or_default().push((x, y));
        }
        if !has(x - 1, y) {
            next.entry((x, y)).or_default().push((x, y + 1));
        }
        if !has(x, y + 1) {
            next.entry((x, y + 1)).or_default().push((x + 1, y + 1));
        }
        if !has(x + 1, y) {
            next.entry((x + 1, y + 1)).or_default().push((x + 1, y));
        }
    }
    let mut best: Vec<(i64, i64)> = Vec::new();
    let mut best_area = 0.0f64;
    // (sorted: the same outline every time)
    let mut starts: Vec<(i64, i64)> = next.keys().copied().collect();
    starts.sort_unstable();
    for s in starts {
        while next.get(&s).is_some_and(|v| !v.is_empty()) {
            let mut lp = vec![s];
            let mut cur = s;
            let mut prev_dir = (0i64, 0i64);
            while let Some(outs) = next.get_mut(&cur).filter(|o| !o.is_empty()) {
                // at a pinch point: the sharpest turn to the right
                let pick = if outs.len() == 1 {
                    0
                } else {
                    let score = |q: &(i64, i64)| {
                        let d = (q.0 - cur.0, q.1 - cur.1);
                        prev_dir.0 * d.1 - prev_dir.1 * d.0
                    };
                    (0..outs.len()).max_by_key(|&k| score(&outs[k])).unwrap()
                };
                let q = outs.swap_remove(pick);
                prev_dir = (q.0 - cur.0, q.1 - cur.1);
                cur = q;
                if cur == s {
                    break;
                }
                lp.push(cur);
            }
            let a = polygon_area(
                &lp.iter()
                    .map(|p| (p.0 as f64, p.1 as f64))
                    .collect::<Vec<_>>(),
            )
            .abs();
            if a > best_area {
                best_area = a;
                best = lp;
            }
        }
    }
    best
}

/// A ring moved outward by `d` (each edge along its normal, corners where
/// the moved edges meet).
fn offset(p: &[(f64, f64)], d: f64) -> Vec<(f64, f64)> {
    let n = p.len();
    if n < 3 {
        return p.to_vec();
    }
    // outward: (u.y, −u.x) for a positive signed area (clockwise on a
    // y-down screen), the other side otherwise
    let s = if polygon_area(p) > 0.0 { 1.0 } else { -1.0 };
    let lines: Vec<((f64, f64), (f64, f64))> = (0..n)
        .map(|k| {
            let (a, b) = (p[k], p[(k + 1) % n]);
            let u = unit(sub(b, a));
            let nrm = (u.1 * s, -u.0 * s);
            ((a.0 + nrm.0 * d, a.1 + nrm.1 * d), u)
        })
        .collect();
    (0..n)
        .map(|k| {
            let (p1, u1) = lines[(k + n - 1) % n];
            let (p2, u2) = lines[k];
            let c = cross(u1, u2);
            if c.abs() > 1e-6 {
                let t = cross(sub(p2, p1), u2) / c;
                (p1.0 + u1.0 * t, p1.1 + u1.1 * t)
            } else {
                p2
            }
        })
        .collect()
}

/// Douglas–Peucker on a closed ring.
fn simplify(p: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    let n = p.len();
    if n < 4 {
        return p.to_vec();
    }
    // start at a corner (the most north-western point) and split at the
    // point farthest from it: the same simplification wherever the
    // tracing began
    let first = (0..n)
        .min_by(|&a, &b| {
            (p[a].0 + p[a].1)
                .total_cmp(&(p[b].0 + p[b].1))
                .then(p[a].0.total_cmp(&p[b].0))
        })
        .unwrap();
    let p: Vec<(f64, f64)> = p[first..].iter().chain(&p[..first]).copied().collect();
    let p = p.as_slice();
    let far = (0..n)
        .max_by(|&a, &b| len(sub(p[a], p[0])).total_cmp(&len(sub(p[b], p[0]))))
        .unwrap();
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    fn dp(p: &[(f64, f64)], i: usize, j: usize, tol: f64, keep: &mut [bool]) {
        if j <= i + 1 {
            return;
        }
        let (a, b) = (p[i], p[j % p.len()]);
        let ab = sub(b, a);
        let l = len(ab);
        let (mut best, mut at) = (0.0, i);
        for k in i + 1..j {
            let q = p[k % p.len()];
            let d = if l > 0.0 {
                cross(ab, sub(q, a)).abs() / l
            } else {
                len(sub(q, a))
            };
            if d > best {
                best = d;
                at = k;
            }
        }
        if best > tol {
            keep[at % p.len()] = true;
            dp(p, i, at, tol, keep);
            dp(p, at, j, tol, keep);
        }
    }
    dp(p, 0, far, tol, &mut keep);
    dp(p, far, n, tol, &mut keep);
    let out: Vec<(f64, f64)> = (0..n).filter(|&k| keep[k]).map(|k| p[k]).collect();
    clean(out, tol * 0.5)
}

/// Drop repeated points and points on a straight line between neighbours.
fn clean(mut p: Vec<(f64, f64)>, tol: f64) -> Vec<(f64, f64)> {
    loop {
        let n = p.len();
        if n < 4 {
            return p;
        }
        let mut removed = false;
        for k in 0..n {
            let (a, b, c) = (p[(k + n - 1) % n], p[k], p[(k + 1) % n]);
            let ac = sub(c, a);
            let l = len(ac);
            let off = if l > 0.0 {
                cross(ac, sub(b, a)).abs() / l
            } else {
                len(sub(b, a))
            };
            let between =
                l > 0.0 && dot(sub(b, a), ac) > -tol && dot(sub(b, c), (-ac.0, -ac.1)) > -tol;
            if len(sub(b, a)) < tol || (off < tol && between) {
                p.remove(k);
                removed = true;
                break;
            }
        }
        if !removed {
            return p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_transform() {
        let (w, h) = (7, 5);
        let mut set = vec![false; w * h];
        set[2 * w + 3] = true;
        let d = distance(&set, w, h);
        assert_eq!(d[2 * w + 3], 0.0);
        assert_eq!(d[2 * w + 5], 4.0);
        assert_eq!(d[0], 9.0 + 4.0);
    }

    #[test]
    fn stated_values() {
        assert_eq!(stated_area("21,11 m²"), Some(21.11));
        assert_eq!(stated_area("NGF 18.4 m2"), Some(18.4));
        assert_eq!(stated_area("Büro"), None);
        assert_eq!(stated_height("LH 2,75"), Some(2.75));
        assert_eq!(stated_height("RH: 3000"), Some(3.0));
        assert_eq!(stated_height("1.01"), None);
    }

    #[test]
    fn trace_and_simplify_an_l() {
        // an L of cells: 4 × 2 with a 2 × 2 on top-left
        let w = 10;
        let mut cells = Vec::new();
        for y in 2..4 {
            for x in 1..5 {
                cells.push(y * w + x);
            }
        }
        for y in 0..2 {
            for x in 1..3 {
                cells.push(y * w + x);
            }
        }
        let t = trace(&cells, w);
        let p: Vec<(f64, f64)> = t.iter().map(|q| (q.0 as f64, q.1 as f64)).collect();
        assert_eq!(polygon_area(&p).abs(), 12.0);
        let s = simplify(&p, 0.1);
        assert_eq!(s.len(), 6, "{s:?}");
    }
}
