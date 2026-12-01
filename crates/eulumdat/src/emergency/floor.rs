//! A whole floor: escape routes through several rooms.
//!
//! The rooms' outlines are walls: light does not pass them. Where a route
//! crosses a wall there is a door (an opening `door_width` wide, both
//! faces of the wall), and light passes there. Emergency luminaires are
//! placed for the whole floor: along each route's run through each room
//! (at its ends, a little inside the room, evenly between and at changes
//! of direction), a grid over the open (anti-panic) areas the profile asks
//! for, one near each exit, one in front of equipment still short of its
//! vertical illuminance. The floor is then checked as one plan
//! ([`evaluate`] with its walls), and the spacing tightened until it passes.

use super::*;

/// A door on an escape route: where the route crosses walls.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Door {
    /// Middle of the opening (m).
    pub centre: (f64, f64),
    /// Direction of the wall (unit vector).
    pub along: (f64, f64),
    /// Width of the opening (m).
    pub width: f64,
}

fn sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

/// Where segments a–b and p–q meet: the parameter along a–b.
fn meet(a: (f64, f64), b: (f64, f64), p: (f64, f64), q: (f64, f64)) -> Option<f64> {
    let r = sub(b, a);
    let s = sub(q, p);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-12 {
        return None;
    }
    let ap = sub(p, a);
    let t = (ap.0 * s.1 - ap.1 * s.0) / den;
    let u = (ap.0 * r.1 - ap.1 * r.0) / den;
    ((-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some(t)
}

/// The openings of the wall face a → b: (from, to) along it (m, sorted,
/// merged), `door_width` wide where a route crosses it and at `doors`
/// (centres of known doors within 40 cm of it).
pub fn edge_openings(
    a: (f64, f64),
    b: (f64, f64),
    routes: &[EscapeRoute],
    door_width: f64,
    doors: &[(f64, f64)],
) -> Vec<(f64, f64)> {
    openings(a, b, routes, door_width, doors).0
}

type Point = (f64, f64);

/// The openings of a face and the points where routes cross it.
fn openings(
    a: (f64, f64),
    b: (f64, f64),
    routes: &[EscapeRoute],
    door_width: f64,
    doors: &[(f64, f64)],
) -> (Vec<(f64, f64)>, Vec<Point>) {
    let half = door_width.max(0.1) / 2.0;
    let d = sub(b, a);
    let len = d.0.hypot(d.1);
    if len < 1e-6 {
        return (Vec::new(), Vec::new());
    }
    let u = (d.0 / len, d.1 / len);
    let mut cuts: Vec<(f64, f64)> = Vec::new();
    let mut crossings = Vec::new();
    for r in routes {
        for w in r.path.windows(2) {
            if let Some(t) = meet(a, b, w[0], w[1]) {
                let s = t * len;
                cuts.push((s - half, s + half));
                crossings.push((a.0 + u.0 * s, a.1 + u.1 * s));
            }
        }
    }
    for &c in doors {
        let s = (c.0 - a.0) * u.0 + (c.1 - a.1) * u.1;
        let off = ((c.0 - a.0) * u.1 - (c.1 - a.1) * u.0).abs();
        if off <= 0.4 && (-half..=len + half).contains(&s) {
            cuts.push((s - half, s + half));
        }
    }
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for c in cuts {
        match merged.last_mut() {
            Some(m) if c.0 <= m.1 => m.1 = m.1.max(c.1),
            _ => merged.push(c),
        }
    }
    (merged, crossings)
}

/// The walls of the rooms (each outline edge), with openings `door_width`
/// wide where a route crosses them and at `doors` (centres of other known
/// doors, within 40 cm of a wall); and the doors on the routes (both faces
/// of a wall crossed together are one door).
pub fn walls_and_doors(
    rooms: &[Vec<(f64, f64)>],
    routes: &[EscapeRoute],
    door_width: f64,
    doors: &[(f64, f64)],
) -> (Vec<Wall>, Vec<Door>) {
    let mut walls = Vec::new();
    let mut crossings: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for poly in rooms.iter().filter(|p| p.len() >= 3) {
        let n = poly.len();
        for k in 0..n {
            let (a, b) = (poly[k], poly[(k + 1) % n]);
            let d = sub(b, a);
            let len = d.0.hypot(d.1);
            if len < 1e-6 {
                continue;
            }
            let u = (d.0 / len, d.1 / len);
            let (cuts, cross) = openings(a, b, routes, door_width, doors);
            crossings.extend(cross.into_iter().map(|p| (p, u)));
            let mut from = 0.0;
            for (c0, c1) in cuts {
                if c0 > from + 1e-3 {
                    let to = c0.min(len);
                    walls.push((
                        (a.0 + u.0 * from, a.1 + u.1 * from),
                        (a.0 + u.0 * to, a.1 + u.1 * to),
                    ));
                }
                from = from.max(c1);
                if from >= len {
                    break;
                }
            }
            if from < len - 1e-3 {
                walls.push(((a.0 + u.0 * from, a.1 + u.1 * from), b));
            }
        }
    }
    // one door per crossing of a wall (its two faces within 80 cm)
    let mut out: Vec<(Door, usize)> = Vec::new();
    for (p, u) in crossings {
        match out
            .iter_mut()
            .find(|(d, _)| (d.centre.0 - p.0).hypot(d.centre.1 - p.1) < 0.8)
        {
            Some((d, n)) => {
                let k = *n as f64;
                d.centre = (
                    (d.centre.0 * k + p.0) / (k + 1.0),
                    (d.centre.1 * k + p.1) / (k + 1.0),
                );
                *n += 1;
            }
            None => out.push((
                Door {
                    centre: p,
                    along: u,
                    width: door_width,
                },
                1,
            )),
        }
    }
    (walls, out.into_iter().map(|(d, _)| d).collect())
}

/// A room of the floor for emergency lighting.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorArea {
    pub name: String,
    pub polygon: Vec<(f64, f64)>,
    /// What kind of open (anti-panic) area it is; `None` for circulation
    /// (corridors, stairs: routes, not open areas).
    pub open: Option<PlaceCategory>,
}

/// What [`auto_layout_floor`] places luminaires for.
#[derive(Debug, Clone)]
pub struct FloorInput<'a> {
    pub ldt: &'a Eulumdat,
    /// Emergency flux (lm).
    pub flux_lm: f64,
    /// Mounting height (m), the same over the floor.
    pub height: f64,
    pub ra: Option<f64>,
    /// The luminaire's spacing at this height ([`spacing_table`]).
    pub spacing: &'a SpacingRow,
    pub routes: &'a [EscapeRoute],
    pub areas: &'a [FloorArea],
    pub walls: &'a [Wall],
    pub points: &'a [EmphasisPoint],
}

impl<'a> FloorInput<'a> {
    /// The rooms the profile treats as open areas: marked open and larger
    /// than its limit for that kind of place.
    pub fn open_areas(&self, limits: &Limits) -> Vec<OpenArea> {
        self.areas
            .iter()
            .filter_map(|a| {
                let place = a.open?;
                (polygon_area(&a.polygon) > limits.area_limits(place).applies_above_m2).then(|| {
                    OpenArea {
                        name: a.name.clone(),
                        polygon: a.polygon.clone(),
                        place,
                    }
                })
            })
            .collect()
    }

    /// The plan for luminaires at `positions` (x, y, C0 direction).
    pub fn plan(&self, limits: &Limits, positions: &[(f64, f64, f64)]) -> EmergencyPlan<'a> {
        EmergencyPlan {
            luminaires: positions
                .iter()
                .map(|&(x, y, r)| EmergencyLuminaire {
                    ldt: self.ldt,
                    flux_lm: self.flux_lm,
                    x,
                    y,
                    height: self.height,
                    rotation: r,
                    ra: self.ra,
                })
                .collect(),
            routes: self.routes.to_vec(),
            open_areas: self.open_areas(limits),
            high_risk: Vec::new(),
            points: self.points.to_vec(),
            walls: self.walls.to_vec(),
        }
    }

    /// The room a point is in.
    pub fn area_of(&self, p: (f64, f64)) -> Option<usize> {
        self.areas.iter().position(|a| {
            a.polygon.len() >= 3 && AreaPolygon::new(a.polygon.clone()).contains(p.0, p.1)
        })
    }
}

/// Arc lengths of a polyline's corners (changes of direction over 15°).
fn corners(path: &[(f64, f64)]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut t = 0.0;
    for k in 1..path.len().saturating_sub(1) {
        let (a, b, c) = (path[k - 1], path[k], path[k + 1]);
        t += (b.0 - a.0).hypot(b.1 - a.1);
        let d1 = (b.1 - a.1).atan2(b.0 - a.0);
        let d2 = (c.1 - b.1).atan2(c.0 - b.0);
        let turn = (d2 - d1).sin().atan2((d2 - d1).cos()).abs().to_degrees();
        if turn > 15.0 {
            out.push(t);
        }
    }
    out
}

/// A route's runs through the rooms: (room, from, to) in arc length.
fn runs(input: &FloorInput, path: &[(f64, f64)]) -> Vec<(usize, f64, f64)> {
    let len = path_length(path);
    let step = 0.05;
    let n = (len / step).ceil().max(1.0) as usize;
    let mut out: Vec<(usize, f64, f64)> = Vec::new();
    for k in 0..=n {
        let t = len * k as f64 / n as f64;
        let p = along(path, t);
        match (input.area_of((p.0, p.1)), out.last_mut()) {
            (Some(a), Some(last)) if last.0 == a && t - last.2 <= step * 1.5 => last.2 = t,
            (Some(a), _) => out.push((a, t, t)),
            (None, _) => {}
        }
    }
    out.retain(|r| r.2 - r.1 >= 0.2);
    out
}

/// Luminaires along the routes (each run through a room: both ends 30 cm
/// inside, evenly between at `spacing × factor`, at changes of direction)
/// and grids over the open areas (`grid_f` of the open-area grid).
fn floor_positions(
    input: &FloorInput,
    limits: &Limits,
    route_f: &[f64],
    grid_f: f64,
) -> Vec<(f64, f64, f64)> {
    let mut out: Vec<(f64, f64, f64)> = Vec::new();
    let spacing = input
        .spacing
        .route_spacing_c0_m
        .max(input.spacing.route_spacing_c90_m);
    let push = |out: &mut Vec<(f64, f64, f64)>, p: (f64, f64, f64)| {
        if out.iter().all(|q| (q.0 - p.0).hypot(q.1 - p.1) >= 0.5) {
            out.push(p);
        }
    };
    for (ri, r) in input.routes.iter().enumerate() {
        let s = (spacing * route_f.get(ri).copied().unwrap_or(1.0)).max(0.5);
        let bends = corners(&r.path);
        for (area, t0, t1) in runs(input, &r.path) {
            let inset = (0.3f64).min((t1 - t0) / 2.0);
            let (a, b) = (t0 + inset, t1 - inset);
            let n = ((b - a) / s).ceil().max(1.0) as usize;
            for k in 0..=n {
                let p = along(&r.path, a + (b - a) * k as f64 / n as f64);
                if input.area_of((p.0, p.1)) == Some(area) {
                    push(&mut out, p);
                }
            }
            for &t in bends.iter().filter(|t| **t > a && **t < b) {
                let p = along(&r.path, t);
                push(&mut out, p);
            }
        }
    }
    let on_routes = out.len();
    let g = (input.spacing.open_area_grid_m * grid_f).max(0.5);
    for oa in input.open_areas(limits) {
        let area = AreaPolygon::new(oa.polygon.clone());
        let (x0, y0, x1, y1) = area.bounding_box();
        let nx = ((x1 - x0) / g).ceil().max(1.0) as usize;
        let ny = ((y1 - y0) / g).ceil().max(1.0) as usize;
        for j in 0..ny {
            for i in 0..nx {
                let x = x0 + (i as f64 + 0.5) * (x1 - x0) / nx as f64;
                let y = y0 + (j as f64 + 0.5) * (y1 - y0) / ny as f64;
                if area.contains(x, y)
                    && out[..on_routes]
                        .iter()
                        .all(|q| (q.0 - x).hypot(q.1 - y) >= g * 0.5)
                {
                    out.push((x, y, 0.0));
                }
            }
        }
    }
    out
}

/// Automatic layout for a whole floor (see the module text). Positions
/// (x, y, C0 direction); all at the input's height.
pub fn auto_layout_floor(
    input: &FloorInput,
    limits: &Limits,
    settings: &Settings,
) -> Vec<(f64, f64, f64)> {
    let has_areas = !input.open_areas(limits).is_empty();
    let mut route_f = vec![1.0; input.routes.len()];
    let mut grid_f: f64 = 1.0;
    let mut pos = Vec::new();
    for _ in 0..16 {
        pos = floor_positions(input, limits, &route_f, grid_f);
        let rep = evaluate(&input.plan(limits, &pos), limits, settings);
        if has_areas && !rep.open_areas.iter().all(AreaResult::pass) && grid_f > 0.35 {
            grid_f -= 0.1;
            continue;
        }
        let mut changed = false;
        for (f, r) in route_f.iter_mut().zip(&rep.routes) {
            if !r.pass() && *f > 0.3 {
                *f *= 0.85;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // a luminaire near each exit (within 2 m), 1 m in front of it, in a room
    for p in input.points.iter().filter(|p| p.kind == EmphasisKind::Exit) {
        if pos.iter().any(|q| (q.0 - p.x).hypot(q.1 - p.y) <= 2.0) {
            continue;
        }
        let faces: Vec<f64> = match p.facing {
            Some(f) => vec![f],
            None => vec![0.0, 90.0, 180.0, 270.0],
        };
        if let Some(c) = faces
            .into_iter()
            .map(|f| {
                (
                    p.x + f.to_radians().cos(),
                    p.y + f.to_radians().sin(),
                    f + 180.0,
                )
            })
            .find(|c| input.area_of((c.0, c.1)).is_some())
        {
            pos.push(c);
        }
    }
    // equipment still short of its vertical illuminance: a luminaire in
    // front of it, in its room, where it lights it best
    let rep = evaluate(&input.plan(limits, &pos), limits, settings);
    for (p, r) in input.points.iter().zip(&rep.points) {
        if r.pass != Some(false) || !p.kind.needs_vertical_illuminance() {
            continue;
        }
        let face = p.facing.unwrap_or(90.0);
        let (fx, fy) = (face.to_radians().cos(), face.to_radians().sin());
        let z = p.z.unwrap_or(settings.emphasis_height_m);
        let room = input.area_of((p.x + fx * 0.3, p.y + fy * 0.3));
        let vertical = |cand: (f64, f64, f64)| -> f64 {
            let mut with = pos.clone();
            with.push(cand);
            illuminance_with_walls(
                &input.plan(limits, &with).luminaires,
                input.walls,
                (p.x, p.y, z),
                (fx, fy, 0.0),
                settings.maintenance_factor,
            )
        };
        let best = [0.5, 0.7, 0.9, 1.1, 1.3, 1.6, 2.0, 2.5, 3.0, 3.5, 4.0]
            .into_iter()
            .map(|d| (p.x + fx * d, p.y + fy * d, face + 180.0))
            .filter(|c| room.is_none() || input.area_of((c.0, c.1)) == room)
            .max_by(|a, b| vertical(*a).total_cmp(&vertical(*b)));
        if let Some(c) = best {
            pos.push(c);
        }
    }
    pos
}
