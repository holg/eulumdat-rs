//! A room with luminaires placed one by one: each its own photometry,
//! position, height, rotation and tilt.
//!
//! The same two methods as the room designers, put together for placed
//! luminaires: the average on the workplane by the lumen method (each
//! luminaire with the coefficient of utilization of its own photometry and
//! mounting height), the direct light point by point with the kernel of the
//! area designer, and the difference of the two averages as a uniform
//! reflected part on every point ([`super::compute_ppb_overlay`] does the
//! same for one luminaire type on a grid).
//!
//! Frame: the room's bounds from (0, 0) to (length, width) in metres, an
//! outline inside them. With rotation 0 a luminaire's C0 points along +x
//! and its C90 along +y; a positive rotation turns C0 from +x towards +y.

use super::{compute_cavity_ratios, interpolate_cu, Reflectances, Room};
use crate::area::{illuminance_from, AreaPolygon};
use crate::{CuTable, Eulumdat};

/// One luminaire in a room.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlacedLuminaire {
    /// Index into the photometries given to [`design_placed`].
    pub photometry: usize,
    /// Position in the room's frame (m).
    pub x: f64,
    pub y: f64,
    /// Light centre above the floor (m).
    pub height: f64,
    /// C0 from +x towards +y (degrees).
    pub rotation: f64,
    /// Tilt about the luminaire's C90 axis (degrees; 0 = aimed straight
    /// down).
    pub tilt: f64,
}

/// A photometry with its coefficient-of-utilization table (made once per
/// photometry: [`CuTable::calculate`]).
#[derive(Debug, Clone, Copy)]
pub struct PlacedPhotometry<'a> {
    pub ldt: &'a Eulumdat,
    pub cu: &'a CuTable,
}

/// What [`design_placed`] found.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlacedResult {
    /// Illuminance on the workplane (lux, maintained), `[row][column]`:
    /// rows along y, columns along x, each value at its cell's centre.
    pub lux_grid: Vec<Vec<f64>>,
    /// Cells on the floor of a room with an outline (`None` = all); the
    /// statistics count only these.
    pub mask: Option<Vec<Vec<bool>>>,
    /// Columns (along x) and rows (along y).
    pub nx: usize,
    pub ny: usize,
    /// Cell size (m).
    pub dx: f64,
    pub dy: f64,
    pub min_lux: f64,
    pub avg_lux: f64,
    pub max_lux: f64,
    /// U₀ = min / average.
    pub uniformity_min_avg: f64,
    /// min / max.
    pub uniformity_min_max: f64,
    /// Average by the lumen method (lux): direct and reflected light.
    pub lumen_method_lux: f64,
    /// Average of the direct light on the points (lux).
    pub direct_avg_lux: f64,
    /// The uniform reflected part added to every point (lux).
    pub reflected_lux: f64,
    /// Coefficient of utilization of each luminaire, in their order (0 for
    /// one at or below the workplane).
    pub cu: Vec<f64>,
    /// Lamp flux of all luminaires (lm).
    pub flux_lm: f64,
    /// Power of all luminaires (W); a photometry without a wattage counts 0.
    pub watts: f64,
    /// Floor area (m²).
    pub area: f64,
}

/// The illuminance on the workplane of `room` from `luminaires`.
///
/// `llf` is the total light loss (maintenance) factor, `grid` the number of
/// cells along x and y. A luminaire whose photometry index does not exist,
/// or that sits at or below the workplane, gives no light.
pub fn design_placed(
    photometries: &[PlacedPhotometry<'_>],
    luminaires: &[PlacedLuminaire],
    room: &Room,
    reflectances: &Reflectances,
    llf: f64,
    grid: (usize, usize),
) -> PlacedResult {
    let (nx, ny) = (grid.0.max(1), grid.1.max(1));
    let (dx, dy) = (room.length / nx as f64, room.width / ny as f64);
    let area = room.area();
    let polygon = room.outline.as_ref().map(|o| AreaPolygon::new(o.clone()));

    // Lumen method: each luminaire with the room cavity below its own
    // height.
    let mut cu_of: Vec<(usize, i64, f64)> = Vec::new();
    let mut cu = Vec::with_capacity(luminaires.len());
    let (mut lumens_used, mut flux_lm, mut watts) = (0.0, 0.0, 0.0);
    for l in luminaires {
        let Some(p) = photometries.get(l.photometry) else {
            cu.push(0.0);
            continue;
        };
        let lumens = p.ldt.luminous_flux();
        flux_lm += lumens;
        watts += p.ldt.wattage().max(0.0);
        if l.height <= room.workplane_height {
            cu.push(0.0);
            continue;
        }
        let key = (l.photometry, (l.height * 1000.0).round() as i64);
        let value = match cu_of.iter().find(|c| (c.0, c.1) == key) {
            Some(c) => c.2,
            None => {
                let mut at = room.clone();
                at.suspension_length = (room.height - l.height).max(0.0);
                let cavity = compute_cavity_ratios(&at, reflectances);
                let v = interpolate_cu(p.cu, cavity.rcr, cavity.rho_cc_eff, reflectances.wall);
                cu_of.push((key.0, key.1, v));
                v
            }
        };
        cu.push(value);
        lumens_used += lumens * value;
    }
    let lumen_method_lux = if area > 0.0 {
        lumens_used * llf / area
    } else {
        0.0
    };

    // Direct light, point by point.
    let mut lux_grid = vec![vec![0.0_f64; nx]; ny];
    for l in luminaires {
        let Some(p) = photometries.get(l.photometry) else {
            continue;
        };
        let h = l.height - room.workplane_height;
        if h <= 0.0 {
            continue;
        }
        let scale = p.ldt.luminous_flux() / 1000.0 * llf;
        let (tilt, rotation) = (l.tilt.to_radians(), l.rotation.to_radians());
        for (row, cells) in lux_grid.iter_mut().enumerate() {
            let gy = (row as f64 + 0.5) * dy;
            for (col, cell) in cells.iter_mut().enumerate() {
                let gx = (col as f64 + 0.5) * dx;
                *cell += illuminance_from(p.ldt, gx - l.x, gy - l.y, h, tilt, rotation, scale);
            }
        }
    }
    let mask: Option<Vec<Vec<bool>>> = polygon.as_ref().map(|poly| {
        (0..ny)
            .map(|row| {
                (0..nx)
                    .map(|col| poly.contains((col as f64 + 0.5) * dx, (row as f64 + 0.5) * dy))
                    .collect()
            })
            .collect()
    });
    let counted = |row: usize, col: usize| mask.as_ref().is_none_or(|m| m[row][col]);

    let (mut sum, mut cells) = (0.0, 0usize);
    for (row, values) in lux_grid.iter().enumerate() {
        for (col, v) in values.iter().enumerate() {
            if counted(row, col) {
                sum += v;
                cells += 1;
            }
        }
    }
    let direct_avg_lux = if cells > 0 { sum / cells as f64 } else { 0.0 };
    let reflected_lux = (lumen_method_lux - direct_avg_lux).max(0.0);

    let (mut min_lux, mut max_lux, mut sum) = (f64::MAX, 0.0_f64, 0.0);
    for (row, values) in lux_grid.iter_mut().enumerate() {
        for (col, v) in values.iter_mut().enumerate() {
            *v += reflected_lux;
            if counted(row, col) {
                min_lux = min_lux.min(*v);
                max_lux = max_lux.max(*v);
                sum += *v;
            }
        }
    }
    if cells == 0 {
        min_lux = 0.0;
    }
    let avg_lux = if cells > 0 { sum / cells as f64 } else { 0.0 };

    PlacedResult {
        lux_grid,
        mask,
        nx,
        ny,
        dx,
        dy,
        min_lux,
        avg_lux,
        max_lux,
        uniformity_min_avg: if avg_lux > 0.0 {
            min_lux / avg_lux
        } else {
            0.0
        },
        uniformity_min_max: if max_lux > 0.0 {
            min_lux / max_lux
        } else {
            0.0
        },
        lumen_method_lux,
        direct_avg_lux,
        reflected_lux,
        cu,
        flux_lm,
        watts,
        area,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zonal::{design_room, LightLossFactor, SolveMode};

    fn sample(name: &str) -> Eulumdat {
        let path = format!(
            "{}/../eulumdat-wasm/templates/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        Eulumdat::from_file(&path).expect("template")
    }

    /// One type at one height, not turned: the designers' numbers.
    #[test]
    fn one_type_gives_the_room_designers_numbers() {
        let ldt = sample("fluorescent_luminaire.ldt");
        let cu = CuTable::calculate(&ldt);
        let refl = Reflectances::new(0.7, 0.5, 0.2);
        let llf = LightLossFactor::new(0.9, 0.9, 1.0, 1.0);
        for outline in [
            None,
            Some(vec![
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 4.0),
                (5.0, 4.0),
                (5.0, 8.0),
                (0.0, 8.0),
            ]),
        ] {
            let room = Room::new(10.0, 8.0, 3.0, 0.8, 0.0).with_outline(outline);
            let design = design_room(
                &ldt,
                &room,
                &refl,
                &llf,
                500.0,
                &cu,
                SolveMode::CountToIlluminance,
                12,
                0.0,
                None,
                None,
                true,
            );
            let ppb = design.ppb.as_ref().expect("grid");
            let placed: Vec<PlacedLuminaire> = design
                .layout
                .positions()
                .into_iter()
                .map(|(x, y)| PlacedLuminaire {
                    photometry: 0,
                    x,
                    y,
                    height: 3.0,
                    rotation: 0.0,
                    tilt: 0.0,
                })
                .collect();
            let r = design_placed(
                &[PlacedPhotometry { ldt: &ldt, cu: &cu }],
                &placed,
                &room,
                &refl,
                llf.total(),
                (30, 30),
            );
            assert!((r.lumen_method_lux - design.achieved_illuminance).abs() < 1e-9);
            assert!(
                (r.avg_lux - ppb.avg_lux).abs() < 1e-9,
                "{} {}",
                r.avg_lux,
                ppb.avg_lux
            );
            assert!((r.min_lux - ppb.min_lux).abs() < 1e-9);
            assert!((r.max_lux - ppb.max_lux).abs() < 1e-9);
            assert_eq!(r.mask, ppb.mask);
            for (a, b) in r
                .lux_grid
                .iter()
                .flatten()
                .zip(ppb.lux_grid.iter().flatten())
            {
                assert!((a - b).abs() < 1e-9, "{a} {b}");
            }
        }
    }

    /// A luminaire that throws to one side lights the side it is turned to.
    #[test]
    fn rotation_turns_the_throw() {
        let ldt = sample("road_luminaire.ldt");
        let cu = CuTable::calculate(&ldt);
        let room = Room::new(20.0, 20.0, 8.0, 0.0, 0.0);
        let refl = Reflectances::new(0.0, 0.0, 0.0);
        let sides = |rotation: f64| {
            let r = design_placed(
                &[PlacedPhotometry { ldt: &ldt, cu: &cu }],
                &[PlacedLuminaire {
                    photometry: 0,
                    x: 10.0,
                    y: 10.0,
                    height: 8.0,
                    rotation,
                    tilt: 0.0,
                }],
                &room,
                &refl,
                1.0,
                (20, 20),
            );
            // Direct light only: east, north (+y), west, south halves.
            let mut s = [0.0; 4];
            for (row, values) in r.lux_grid.iter().enumerate() {
                for (col, v) in values.iter().enumerate() {
                    let v = v - r.reflected_lux;
                    s[if col >= 10 { 0 } else { 2 }] += v;
                    s[if row >= 10 { 1 } else { 3 }] += v;
                }
            }
            s
        };
        let a = sides(0.0);
        let b = sides(90.0);
        // A quarter turn carries what lay towards +x over to +y, and what
        // lay towards +y over to -x.
        for (i, j) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
            assert!((a[i] - b[j]).abs() < 0.02 * a[i].max(1.0), "{a:?} {b:?}");
        }
        // The road luminaire is not the same to all sides, so the test
        // says something.
        assert!((a[1] - a[3]).abs() > 0.05 * a[1].max(a[3]), "{a:?}");
    }

    /// Two types at two heights: each counts with its own flux and
    /// utilization; a luminaire under the workplane gives nothing.
    #[test]
    fn mixed_types_and_heights() {
        let a = sample("fluorescent_luminaire.ldt");
        let b = sample("projector.ldt");
        let (cu_a, cu_b) = (CuTable::calculate(&a), CuTable::calculate(&b));
        let photometries = [
            PlacedPhotometry { ldt: &a, cu: &cu_a },
            PlacedPhotometry { ldt: &b, cu: &cu_b },
        ];
        let room = Room::new(6.0, 4.0, 3.0, 0.8, 0.0);
        let refl = Reflectances::new(0.7, 0.5, 0.2);
        let at = |photometry, x, height| PlacedLuminaire {
            photometry,
            x,
            y: 2.0,
            height,
            rotation: 0.0,
            tilt: 0.0,
        };
        let one =
            |l: PlacedLuminaire| design_placed(&photometries, &[l], &room, &refl, 0.8, (12, 8));
        let (ra, rb) = (one(at(0, 2.0, 3.0)), one(at(1, 4.0, 2.5)));
        let both = design_placed(
            &photometries,
            &[at(0, 2.0, 3.0), at(1, 4.0, 2.5), at(0, 3.0, 0.5)],
            &room,
            &refl,
            0.8,
            (12, 8),
        );
        assert!((both.lumen_method_lux - ra.lumen_method_lux - rb.lumen_method_lux).abs() < 1e-9);
        assert!((both.direct_avg_lux - ra.direct_avg_lux - rb.direct_avg_lux).abs() < 1e-9);
        assert_eq!(both.cu[2], 0.0);
        assert!(both.cu[0] > 0.0 && both.cu[1] > 0.0);
        assert!((both.watts - 2.0 * a.wattage() - b.wattage()).abs() < 1e-9);
        assert!(both.min_lux <= both.avg_lux && both.avg_lux <= both.max_lux);
    }
}
