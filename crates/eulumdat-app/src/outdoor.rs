//! The Outdoor designer's data and sums (shared by every app): poles on an
//! area (a rectangle or a drawn polygon) with their luminaires (one type,
//! or several: "mixed"), the illuminance on the ground, the optimizer's
//! rows and their contours, the plan's frame, the link (`#designer?…`),
//! the Light scene's plan, the CSV files and the report.

use std::sync::Arc;

use eulumdat::area::{
    self, compute_area_illuminance, compute_area_illuminance_mixed,
    compute_area_illuminance_polygon, AreaPolygon, AreaResult, ArrangementType, ContourOverlay,
    GridPreset, LuminairePlace, OptimizationCriteria, OptimizationRow, PoleConfig,
};
use eulumdat::{Eulumdat, UnitSystem};

/// How many pole layouts undo keeps.
pub const MAX_HISTORY: usize = 50;
/// The plan picture's width and margin (pixels; the area sits inside).
pub const PLAN_W: f64 = 500.0;
pub const MARGIN: f64 = 40.0;
/// The illuminance grid's resolutions offered.
pub const RESOLUTIONS: [usize; 4] = [20, 40, 60, 80];
/// Colours of the optimizer's contours (one per height).
pub const OVERLAY_COLOURS: [&str; 8] = [
    "rgba(255,80,80,0.85)",
    "rgba(80,200,255,0.85)",
    "rgba(255,200,60,0.85)",
    "rgba(120,255,120,0.85)",
    "rgba(200,120,255,0.85)",
    "rgba(255,150,80,0.85)",
    "rgba(80,255,200,0.85)",
    "rgba(255,80,200,0.85)",
];

/// One pole: where it stands, what it changes of the common settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Pole {
    pub x: f64,
    pub y: f64,
    /// Its own mounting height (else the common one).
    pub height: Option<f64>,
    /// Added to the common tilt and rotation (degrees).
    pub tilt: f64,
    pub rotation: f64,
    /// Its luminaire type: 0 = the luminaire in work, 1… = the extras.
    pub ldt: usize,
}

impl Pole {
    pub fn at(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            height: None,
            tilt: 0.0,
            rotation: 0.0,
            ldt: 0,
        }
    }
}

/// Everything a design is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    pub layout: GridPreset,
    pub arrangement: ArrangementType,
    pub height: f64,
    pub arm: f64,
    pub droop: f64,
    pub width: f64,
    pub depth: f64,
    pub rotation: f64,
    pub proration: f64,
    pub resolution: usize,
    /// One repeating bay with its neighbours' light.
    pub bay: bool,
    /// A drawn area (metres, within the rectangle), else the rectangle.
    pub polygon: Option<Vec<(f64, f64)>>,
    pub poles: Vec<Pole>,
}

/// The designer's starting values for a luminaire (as the web's
/// designer guesses them from its flux, beam and downward share).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Defaults {
    pub height: f64,
    pub width: f64,
    pub depth: f64,
    pub opt_height_min: f64,
    pub opt_height_max: f64,
}

impl Defaults {
    pub fn of(ldt: Option<&Eulumdat>) -> Self {
        let Some(ldt) = ldt else {
            return Self {
                height: 8.0,
                width: 60.0,
                depth: 40.0,
                opt_height_min: 4.0,
                opt_height_max: 16.0,
            };
        };
        let flux = ldt.luminous_flux();
        let max_gamma = ldt.g_angles.last().copied().unwrap_or(90.0);
        let dff = ldt.downward_flux_fraction;
        let h: f64 = if dff > 0.0 && dff < 30.0 {
            if flux < 5000.0 {
                2.5
            } else {
                3.0
            }
        } else if max_gamma <= 90.0 && flux < 3000.0 {
            3.0
        } else if flux < 5000.0 {
            3.5
        } else if flux < 15000.0 {
            5.0
        } else if flux < 30000.0 {
            8.0
        } else if flux < 80000.0 {
            10.0
        } else {
            15.0
        };
        let spacing = h * 3.0;
        Self {
            height: h,
            width: (spacing * 3.0).max(10.0).round().clamp(5.0, 200.0),
            depth: (spacing * 2.0).max(8.0).round().clamp(5.0, 200.0),
            opt_height_min: (h * 0.5).max(2.5).round(),
            opt_height_max: (h * 2.0).min(20.0).round(),
        }
    }
}

/// A layout's link word.
pub fn layout_key(g: GridPreset) -> String {
    match g {
        GridPreset::Single => "single".into(),
        GridPreset::Pair => "pair".into(),
        GridPreset::Row3 => "row3".into(),
        GridPreset::Grid2x2 => "grid2x2".into(),
        GridPreset::Grid2x3 => "grid2x3".into(),
        GridPreset::Grid3x3 => "grid3x3".into(),
        GridPreset::Perimeter(n) => format!("perim{n}"),
    }
}

pub fn layout_of(s: &str) -> GridPreset {
    if let Some(n) = s.strip_prefix("perim") {
        return GridPreset::Perimeter(n.parse::<usize>().unwrap_or(8).clamp(3, 30));
    }
    match s {
        "single" => GridPreset::Single,
        "pair" => GridPreset::Pair,
        "row3" => GridPreset::Row3,
        "grid2x2" => GridPreset::Grid2x2,
        "grid3x3" => GridPreset::Grid3x3,
        "perimeter" => GridPreset::Perimeter(8),
        _ => GridPreset::Grid2x3,
    }
}

pub fn arrangement_key(a: ArrangementType) -> &'static str {
    match a {
        ArrangementType::Single => "single",
        ArrangementType::BackToBack => "b2b",
        ArrangementType::TwinArm => "twin",
        ArrangementType::Quad => "quad",
        ArrangementType::WallMounted => "wall",
    }
}

pub fn arrangement_of(s: &str) -> ArrangementType {
    match s {
        "b2b" => ArrangementType::BackToBack,
        "twin" => ArrangementType::TwinArm,
        "quad" => ArrangementType::Quad,
        "wall" => ArrangementType::WallMounted,
        _ => ArrangementType::Single,
    }
}

/// Poles in the link: `x,y,h,t,r[,type];…` (h empty when common).
pub fn poles_text(poles: &[Pole]) -> String {
    poles
        .iter()
        .map(|p| {
            let h = p.height.map_or(String::new(), |v| format!("{v:.2}"));
            let base = format!("{:.2},{:.2},{h},{:.0},{:.0}", p.x, p.y, p.tilt, p.rotation);
            if p.ldt > 0 {
                format!("{base},{}", p.ldt)
            } else {
                base
            }
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub fn poles_of(s: &str) -> Vec<Pole> {
    s.split(';')
        .filter_map(|part| {
            let f: Vec<&str> = part.split(',').collect();
            if f.len() < 5 {
                return None;
            }
            Some(Pole {
                x: f[0].parse().ok()?,
                y: f[1].parse().ok()?,
                height: if f[2].is_empty() {
                    None
                } else {
                    Some(f[2].parse().ok()?)
                },
                tilt: f[3].parse().ok()?,
                rotation: f[4].parse().ok()?,
                ldt: f.get(5).and_then(|s| s.parse().ok()).unwrap_or(0),
            })
        })
        .collect()
}

impl Params {
    /// The starting design for a luminaire (no link).
    pub fn new(ldt: Option<&Eulumdat>) -> Self {
        let d = Defaults::of(ldt);
        let mut p = Self {
            layout: GridPreset::Grid2x3,
            arrangement: ArrangementType::Single,
            height: d.height,
            arm: 0.0,
            droop: 0.0,
            width: d.width,
            depth: d.depth,
            rotation: 0.0,
            proration: 1.0,
            resolution: 40,
            bay: false,
            polygon: None,
            poles: Vec::new(),
        };
        p.regenerate();
        p
    }

    /// The design a link (`#designer?…` keys) holds, over the defaults.
    pub fn from_link(ldt: Option<&Eulumdat>, get: impl Fn(&str) -> Option<String>) -> Self {
        let mut p = Self::new(ldt);
        let num = |k: &str| get(k).and_then(|v| v.parse::<f64>().ok());
        if let Some(v) = get("layout") {
            p.layout = layout_of(&v);
        }
        if let Some(v) = get("arr") {
            p.arrangement = arrangement_of(&v);
        }
        p.height = num("h").unwrap_or(p.height).clamp(1.0, 40.0);
        p.arm = num("arm").unwrap_or(p.arm).clamp(0.0, 5.0);
        p.droop = num("droop").unwrap_or(p.droop).clamp(0.0, 45.0);
        p.width = num("w").unwrap_or(p.width).clamp(1.0, 1000.0);
        p.depth = num("d").unwrap_or(p.depth).clamp(1.0, 1000.0);
        p.rotation = num("rot").unwrap_or(p.rotation);
        p.proration = num("pf").unwrap_or(p.proration).clamp(0.1, 1.0);
        p.resolution = get("res")
            .and_then(|v| v.parse().ok())
            .unwrap_or(p.resolution)
            .clamp(10, 120);
        p.bay = get("bay").is_some_and(|v| v == "1");
        p.polygon = get("poly").and_then(|s| {
            let v: Vec<(f64, f64)> = s
                .split(';')
                .filter_map(|pt| {
                    let mut it = pt.split(',');
                    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
                })
                .collect();
            (v.len() >= 3).then_some(v)
        });
        let poles = get("poles").map(|s| poles_of(&s)).unwrap_or_default();
        if poles.is_empty() {
            p.regenerate();
        } else {
            p.poles = poles;
        }
        p
    }

    /// The link's keys (in the web's order; defaults left out where it
    /// left them out).
    pub fn link_pairs(&self) -> Vec<(String, String)> {
        let mut out = vec![
            ("layout".to_string(), layout_key(self.layout)),
            ("arr".into(), arrangement_key(self.arrangement).into()),
            ("h".into(), format!("{:.2}", self.height)),
            ("arm".into(), format!("{:.2}", self.arm)),
            ("droop".into(), format!("{:.1}", self.droop)),
            ("w".into(), format!("{:.1}", self.width)),
            ("d".into(), format!("{:.1}", self.depth)),
            ("rot".into(), format!("{:.0}", self.rotation)),
        ];
        if (self.proration - 1.0).abs() > 0.01 {
            out.push(("pf".into(), format!("{:.2}", self.proration)));
        }
        if self.resolution != 40 {
            out.push(("res".into(), self.resolution.to_string()));
        }
        if self.bay {
            out.push(("bay".into(), "1".into()));
        }
        if !self.poles.is_empty() {
            out.push(("poles".into(), poles_text(&self.poles)));
        }
        if let Some(poly) = &self.polygon {
            out.push((
                "poly".into(),
                poly.iter()
                    .map(|(x, y)| format!("{x:.1},{y:.1}"))
                    .collect::<Vec<_>>()
                    .join(";"),
            ));
        }
        out
    }

    pub fn area_polygon(&self) -> Option<AreaPolygon> {
        self.polygon.clone().map(AreaPolygon::new)
    }

    /// The poles of the layout, anew (in the polygon when there is one).
    pub fn regenerate(&mut self) {
        let poly = self.area_polygon();
        let positions = match (self.layout, &poly) {
            (GridPreset::Perimeter(n), Some(p)) => {
                area::layout::generate_perimeter_positions_polygon(n, p)
            }
            (GridPreset::Perimeter(n), None) => {
                area::layout::generate_perimeter_positions(n, self.width, self.depth)
            }
            (layout, Some(p)) => {
                let (rows, cols) = layout.rows_cols();
                area::layout::generate_pole_positions_in_polygon(rows, cols, p)
            }
            (layout, None) => {
                let (rows, cols) = layout.rows_cols();
                area::layout::generate_pole_positions(rows, cols, self.width, self.depth)
            }
        };
        self.poles = positions.into_iter().map(|(x, y)| Pole::at(x, y)).collect();
    }

    /// A grid of poles at an optimizer row's spacing and height.
    pub fn apply_row(&mut self, row: &OptimizationRow) {
        self.height = row.mounting_height;
        let spacing = row.optimal_spacing.max(0.5);
        let cols = (self.width / spacing).ceil().max(1.0) as usize;
        let rows = (self.depth / spacing).ceil().max(1.0) as usize;
        let positions = match self.area_polygon() {
            Some(p) => area::layout::generate_pole_positions_in_polygon(rows, cols, &p),
            None => area::layout::generate_pole_positions(rows, cols, self.width, self.depth),
        };
        self.poles = positions.into_iter().map(|(x, y)| Pole::at(x, y)).collect();
    }

    fn pole_config(&self) -> PoleConfig {
        PoleConfig {
            arrangement: self.arrangement,
            arm_length: self.arm,
            arm_droop: self.droop,
        }
    }

    /// The luminaires on the poles, and each one's type.
    pub fn placements(&self) -> (Vec<LuminairePlace>, Vec<usize>) {
        let positions: Vec<(f64, f64)> = self.poles.iter().map(|p| (p.x, p.y)).collect();
        let mut placements = area::layout::generate_placements(
            &positions,
            self.height,
            &self.pole_config(),
            self.rotation,
        );
        let per = self.arrangement.luminaires_per_pole();
        let mut types = Vec::with_capacity(placements.len());
        for (i, pole) in self.poles.iter().enumerate() {
            let start = i * per;
            let end = (start + per).min(placements.len());
            for lum in &mut placements[start..end] {
                if let Some(h) = pole.height {
                    lum.mounting_height = h;
                }
                lum.tilt_angle += pole.tilt;
                lum.rotation = (lum.rotation + pole.rotation).rem_euclid(360.0);
                types.push(pole.ldt);
            }
        }
        (placements, types)
    }

    /// The illuminance on the ground (one bay with its neighbours in bay
    /// view; the polygon's inside when there is one).
    pub fn compute(&self, ldt: &Eulumdat, extras: &[Arc<Eulumdat>]) -> AreaResult {
        if self.bay && self.poles.len() >= 2 {
            return self.bay_result(ldt);
        }
        let (placements, types) = self.placements();
        if let Some(poly) = self.area_polygon() {
            return compute_area_illuminance_polygon(
                ldt,
                &placements,
                &poly,
                self.resolution,
                self.proration,
            );
        }
        if types.iter().any(|&t| t > 0) && !extras.is_empty() {
            let mut all: Vec<&Eulumdat> = vec![ldt];
            all.extend(extras.iter().map(|e| e.as_ref()));
            // (a type beyond the list is the luminaire in work)
            let types: Vec<usize> = types
                .iter()
                .map(|&t| if t < all.len() { t } else { 0 })
                .collect();
            return compute_area_illuminance_mixed(
                &all,
                &placements,
                &types,
                self.width,
                self.depth,
                self.resolution,
                self.proration,
            );
        }
        compute_area_illuminance(
            ldt,
            &placements,
            self.width,
            self.depth,
            self.resolution,
            self.proration,
        )
    }

    /// One repeating bay: the middle of a 3 × 3 block of bays of the
    /// poles' spacing.
    fn bay_result(&self, ldt: &Eulumdat) -> AreaResult {
        let mut xs: Vec<f64> = self.poles.iter().map(|p| p.x).collect();
        let mut ys: Vec<f64> = self.poles.iter().map(|p| p.y).collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        ys.sort_by(|a, b| a.total_cmp(b));
        xs.dedup_by(|a, b| (*a - *b).abs() < 0.1);
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.1);
        let bay_w = if xs.len() > 1 {
            xs[1] - xs[0]
        } else {
            self.width
        };
        let bay_d = if ys.len() > 1 {
            ys[1] - ys[0]
        } else {
            self.depth
        };
        let poles = area::layout::generate_pole_positions(3, 3, bay_w * 3.0, bay_d * 3.0);
        let placements = area::layout::generate_placements(
            &poles,
            self.height,
            &self.pole_config(),
            self.rotation,
        );
        let n = self.resolution;
        let full = compute_area_illuminance(
            ldt,
            &placements,
            bay_w * 3.0,
            bay_d * 3.0,
            n * 3,
            self.proration,
        );
        let mut grid = vec![vec![0.0_f64; n]; n];
        let (mut min, mut max, mut sum) = (f64::MAX, 0.0_f64, 0.0_f64);
        for (r, row) in grid.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                let lux = full.lux_grid[n + r][n + c];
                *cell = lux;
                min = min.min(lux);
                max = max.max(lux);
                sum += lux;
            }
        }
        if min == f64::MAX {
            min = 0.0;
        }
        let avg = sum / (n * n).max(1) as f64;
        AreaResult {
            lux_grid: grid,
            min_lux: min,
            avg_lux: avg,
            max_lux: max,
            uniformity_min_avg: if avg > 0.0 { min / avg } else { 0.0 },
            uniformity_avg_min: if min > 0.0 { avg / min } else { f64::INFINITY },
            uniformity_min_max: if max > 0.0 { min / max } else { 0.0 },
            area_width: bay_w,
            area_depth: bay_d,
            grid_resolution: n,
            mask: None,
        }
    }

    /// The optimizer's rows for a target (spacings at each height).
    #[allow(clippy::too_many_arguments)]
    pub fn optimize(
        &self,
        ldt: &Eulumdat,
        target_lux: f64,
        target_u0: f64,
        height_min: f64,
        height_max: f64,
        height_step: f64,
    ) -> Vec<OptimizationRow> {
        let criteria = OptimizationCriteria {
            target_min_lux: target_lux,
            target_uniformity: (target_u0 > 0.01).then_some(target_u0),
            height_range: (height_min.min(height_max), height_max.max(height_min)),
            height_step: height_step.max(0.5),
            spacing_range: (10.0, self.width.min(self.depth).max(10.0)),
            arrangement: self.arrangement,
        };
        area::optimize_spacing(
            ldt,
            &criteria,
            &self.pole_config(),
            self.width,
            self.depth,
            20,
            self.proration,
        )
    }

    /// The contours of some optimizer rows (a grid of poles at each row's
    /// height and spacing) over the illuminance view.
    pub fn overlays(
        &self,
        ldt: &Eulumdat,
        rows: &[OptimizationRow],
        chosen: &[usize],
        units: UnitSystem,
    ) -> Vec<ContourOverlay> {
        chosen
            .iter()
            .filter_map(|&i| {
                let row = rows.get(i)?;
                let spacing = row.optimal_spacing.max(0.5);
                let cols = (self.width / spacing).ceil().max(1.0) as usize;
                let rws = (self.depth / spacing).ceil().max(1.0) as usize;
                let poles =
                    area::layout::generate_pole_positions(rws, cols, self.width, self.depth);
                let placements = area::layout::generate_placements(
                    &poles,
                    row.mounting_height,
                    &self.pole_config(),
                    self.rotation,
                );
                Some(ContourOverlay {
                    result: compute_area_illuminance(
                        ldt,
                        &placements,
                        self.width,
                        self.depth,
                        20,
                        self.proration,
                    ),
                    label: format!(
                        "{:.0} {}",
                        units.convert_meters(row.mounting_height),
                        units.distance_label()
                    ),
                    color: OVERLAY_COLOURS[i % OVERLAY_COLOURS.len()].to_string(),
                })
            })
            .collect()
    }

    /// The plan picture's frame: the area (or the polygon's box) in a
    /// picture [`PLAN_W`] wide, its height of the area's own shape
    /// (200–760 pixels).
    pub fn frame(&self) -> PlanFrame {
        let (x0, y0, w, d) = match self.area_polygon() {
            Some(p) => {
                let (x0, y0, x1, y1) = p.bounding_box();
                (x0, y0, (x1 - x0).max(0.1), (y1 - y0).max(0.1))
            }
            None => (0.0, 0.0, self.width.max(0.1), self.depth.max(0.1)),
        };
        let plot_w = PLAN_W - 2.0 * MARGIN;
        let height = (2.0 * MARGIN + plot_w * d / w).clamp(200.0, 760.0);
        let plot_h = height - 2.0 * MARGIN;
        let (sx, sy) = (plot_w / w, plot_h / d);
        PlanFrame {
            ox: MARGIN - x0 * sx,
            oy: MARGIN - y0 * sy,
            sx,
            sy,
            width: PLAN_W,
            height,
        }
    }

    /// The scene the Light scene builds from the design: the poles and
    /// their luminaires (a pole's further type is `extras[type − 1]`), the
    /// motion detectors.
    pub fn scene_plan(
        &self,
        sensors: Vec<(f64, f64)>,
        sensor_height: f64,
        extras: Vec<eulumdat_scene::scene::PlanPhotometry>,
    ) -> eulumdat_scene::scene::ScenePlan {
        use eulumdat_scene::glam::{Vec2, Vec3};
        use eulumdat_scene::scene::{PlanLuminaire, ScenePlan};
        let (placements, types) = self.placements();
        let wall = self.arrangement == ArrangementType::WallMounted;
        let luminaires = placements
            .iter()
            .zip(&types)
            .map(|(lum, &kind)| {
                let (ex, ey) = lum.effective_position();
                PlanLuminaire {
                    position: Vec3::new(ex as f32, lum.mounting_height as f32, ey as f32),
                    rotation_deg: lum.rotation as f32,
                    tilt_deg: lum.tilt_angle as f32,
                    pole: (!wall).then(|| Vec2::new(lum.x as f32, lum.y as f32)),
                    pendant: false,
                    // (a type without its file is the main luminaire)
                    photometry: if kind <= extras.len() { kind as u8 } else { 0 },
                    role: Default::default(),
                }
            })
            .collect();
        let (outline, name) = match &self.polygon {
            Some(poly) => (
                poly.iter()
                    .map(|&(x, y)| Vec2::new(x as f32, y as f32))
                    .collect(),
                format!("{:.0} m²", AreaPolygon::new(poly.clone()).area()),
            ),
            None => {
                let (w, d) = (self.width as f32, self.depth as f32);
                (
                    vec![
                        Vec2::new(0.0, 0.0),
                        Vec2::new(w, 0.0),
                        Vec2::new(w, d),
                        Vec2::new(0.0, d),
                    ],
                    format!("{w:.0} × {d:.0} m"),
                )
            }
        };
        ScenePlan {
            name,
            indoor: false,
            outline,
            height: 0.0,
            reflectances: [0.0, 0.0, 0.1],
            plane: 0.0,
            luminaires,
            sensors: sensors
                .into_iter()
                .map(|(x, y)| Vec2::new(x as f32, y as f32))
                .collect(),
            sensor_height: sensor_height as f32,
            note: None,
            photometries: extras,
            emergency: None,
            emergency_mode: false,
            street: false,
            floor: None,
        }
    }
}

/// Where the plan picture puts the area: pixels = origin + metres × scale
/// (the two scales differ when the area is very long and the picture's
/// height was held to its range).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanFrame {
    pub ox: f64,
    pub oy: f64,
    pub sx: f64,
    pub sy: f64,
    pub width: f64,
    pub height: f64,
}

impl PlanFrame {
    pub fn to_px(&self, x: f64, y: f64) -> [f64; 2] {
        [self.ox + x * self.sx, self.oy + y * self.sy]
    }

    pub fn to_m(&self, px: f64, py: f64) -> (f64, f64) {
        ((px - self.ox) / self.sx, (py - self.oy) / self.sy)
    }
}

/// The illuminance grid as CSV (in the user's units).
pub fn grid_csv(r: &AreaResult, u: UnitSystem) -> String {
    let (dl, il) = (u.distance_label(), u.illuminance_label());
    let n = r.grid_resolution.max(1);
    let (dx, dy) = (r.area_width / n as f64, r.area_depth / n as f64);
    let mut csv = format!("Y({dl})\\X({dl})");
    for c in 0..n {
        csv.push_str(&format!(",{:.2}", u.convert_meters((c as f64 + 0.5) * dx)));
    }
    csv.push('\n');
    for (row, cells) in r.lux_grid.iter().enumerate().take(n) {
        csv.push_str(&format!("{:.2}", u.convert_meters((row as f64 + 0.5) * dy)));
        for lux in cells.iter().take(n) {
            csv.push_str(&format!(",{:.1}", u.convert_lux(*lux)));
        }
        csv.push('\n');
    }
    csv.push_str(&format!("\nMin ({il}),{:.1}\n", u.convert_lux(r.min_lux)));
    csv.push_str(&format!("Avg ({il}),{:.1}\n", u.convert_lux(r.avg_lux)));
    csv.push_str(&format!("Max ({il}),{:.1}\n", u.convert_lux(r.max_lux)));
    csv.push_str(&format!("U0 (min/avg),{:.3}\n", r.uniformity_min_avg));
    csv.push_str(&format!("Ud (min/max),{:.3}\n", r.uniformity_min_max));
    csv
}

/// The optimizer's rows as CSV.
pub fn optimizer_csv(rows: &[OptimizationRow], u: UnitSystem) -> String {
    let (dl, il) = (u.distance_label(), u.illuminance_label());
    let mut csv =
        format!("Height ({dl}),Spacing ({dl}),Min ({il}),Avg ({il}),Max ({il}),U0,Ud,Poles,Pass\n");
    for row in rows {
        csv.push_str(&format!(
            "{:.1},{:.1},{:.1},{:.1},{:.1},{:.3},{:.3},{},{}\n",
            u.convert_meters(row.mounting_height),
            u.convert_meters(row.optimal_spacing),
            u.convert_lux(row.min_lux),
            u.convert_lux(row.avg_lux),
            u.convert_lux(row.max_lux),
            row.uniformity_min_avg,
            row.uniformity_min_max,
            row.poles_needed,
            if row.meets_criteria { "Yes" } else { "No" },
        ));
    }
    csv
}

/// The design's report (Typst; English, as the web's): the luminaire, the
/// area, the results, the plan, the illuminance view and the room view.
pub fn report_typst(
    ldt: &Eulumdat,
    r: &AreaResult,
    pictures: [&str; 3],
    rows: &[OptimizationRow],
    u: UnitSystem,
) -> String {
    let [plan_svg, iso_svg, room_svg] = pictures;
    let (dl, il) = (u.distance_label(), u.illuminance_label());
    let name = if ldt.luminaire_name.trim().is_empty() {
        "Luminaire"
    } else {
        ldt.luminaire_name.trim()
    };
    let esc_text = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('*', "\\*")
            .replace('_', "\\_")
            .replace('#', "\\#")
            .replace('$', "\\$")
            .replace('@', "\\@")
            .replace('<', "\\<")
    };
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut typ = eulumdat::report_style::Head {
        title: "Area Lighting Design Report",
        margin: "1.5cm",
        ..Default::default()
    }
    .preamble();
    typ.push_str("= Area Lighting Design Report\n\n");
    typ.push_str(&format!("*Luminaire:* {}\n\n", esc_text(name)));
    typ.push_str(&format!(
        "*Area:* {:.0} {dl} × {:.0} {dl}\n\n",
        u.convert_meters(r.area_width),
        u.convert_meters(r.area_depth),
    ));
    typ.push_str("== Illuminance Results\n\n#table(\n  columns: 6,\n  align: center,\n");
    typ.push_str(&format!(
        "  [Min ({il})], [*{:.1}*], [Avg ({il})], [*{:.1}*], [Max ({il})], [*{:.1}*],\n",
        u.convert_lux(r.min_lux),
        u.convert_lux(r.avg_lux),
        u.convert_lux(r.max_lux),
    ));
    typ.push_str(&format!(
        "  [U#sub[0] (min/avg)], [*{:.3}*], [U#sub[d] (min/max)], [*{:.3}*], [Avg/Min], [*{}*],\n)\n\n",
        r.uniformity_min_avg,
        r.uniformity_min_max,
        if r.uniformity_avg_min.is_finite() {
            format!("{:.1}", r.uniformity_avg_min)
        } else {
            "∞".to_string()
        },
    ));
    for (title, svg) in [
        ("Plan View", plan_svg),
        ("Illuminance Heatmap", iso_svg),
        ("Room View", room_svg),
    ] {
        if svg.is_empty() {
            continue;
        }
        if title == "Room View" {
            typ.push_str("#pagebreak()\n\n");
        }
        typ.push_str(&format!(
            "== {title}\n\n#align(center)[#image(bytes(\"{}\"), width: 95%)]\n\n",
            esc(svg)
        ));
    }
    if !rows.is_empty() {
        typ.push_str(&format!(
            "== Optimizer Results\n\n#table(\n  columns: 8,\n  align: center,\n  [Height ({dl})], [Spacing ({dl})], [Min ({il})], [Avg ({il})], [Max ({il})], [U#sub[0]], [Poles], [Pass],\n"
        ));
        for row in rows {
            typ.push_str(&format!(
                "  [{:.0}], [{:.0}], [{:.0}], [{:.0}], [{:.0}], [{:.2}], [{}], [{}],\n",
                u.convert_meters(row.mounting_height),
                u.convert_meters(row.optimal_spacing),
                u.convert_lux(row.min_lux),
                u.convert_lux(row.avg_lux),
                u.convert_lux(row.max_lux),
                row.uniformity_min_avg,
                row.poles_needed,
                if row.meets_criteria { "Yes" } else { "No" },
            ));
        }
        typ.push_str(")\n\n");
    }
    typ.push_str("#v(1fr)\n#align(center)[#text(size: 8pt, fill: style-muted)[candelabra.eu]]\n");
    typ
}

#[cfg(test)]
mod tests {
    use super::*;

    fn road() -> Eulumdat {
        Eulumdat::parse(include_str!(
            "../../eulumdat-scene/samples/road_luminaire.ldt"
        ))
        .unwrap()
    }

    #[test]
    fn the_link_round_trips_and_keeps_the_webs_format() {
        let ldt = road();
        let mut p = Params::new(Some(&ldt));
        assert_eq!(p.poles.len(), 6, "a 2 × 3 grid");
        p.poles[1].height = Some(12.0);
        p.poles[2].ldt = 1;
        p.polygon = Some(vec![(0.0, 0.0), (30.0, 0.0), (30.0, 20.0)]);
        p.bay = true;
        let pairs = p.link_pairs();
        let get = |k: &str| pairs.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
        let back = Params::from_link(Some(&ldt), get);
        assert_eq!(back.poles.len(), p.poles.len());
        assert_eq!(back.poles[1].height, Some(12.0));
        assert_eq!(back.poles[2].ldt, 1);
        assert_eq!(back.polygon.as_ref().map(Vec::len), Some(3));
        assert!(back.bay);
        assert_eq!(
            layout_of(&layout_key(GridPreset::Perimeter(12))),
            GridPreset::Perimeter(12)
        );
        assert_eq!(
            arrangement_of(arrangement_key(ArrangementType::Quad)),
            ArrangementType::Quad
        );
    }

    #[test]
    fn illuminance_bay_polygon_and_mixed() {
        let ldt = road();
        let mut p = Params::new(Some(&ldt));
        let r = p.compute(&ldt, &[]);
        assert!(r.avg_lux > 0.0 && r.min_lux <= r.avg_lux && r.avg_lux <= r.max_lux);
        // twice the luminaires on a pole: more light
        p.arrangement = ArrangementType::BackToBack;
        assert!(p.compute(&ldt, &[]).avg_lux > r.avg_lux);
        p.arrangement = ArrangementType::Single;
        // one bay
        p.bay = true;
        let bay = p.compute(&ldt, &[]);
        assert!(bay.area_width < p.width && bay.avg_lux > 0.0);
        p.bay = false;
        // a second type on one pole: the mixed sum
        let extra = Arc::new(road());
        p.poles[0].ldt = 1;
        let mixed = p.compute(&ldt, &[extra]);
        assert!(
            (mixed.avg_lux - r.avg_lux).abs() < 1e-6,
            "the same luminaire twice"
        );
        // a polygon: the poles in it, the grid inside only
        p.polygon = Some(vec![(5.0, 5.0), (40.0, 5.0), (40.0, 30.0), (5.0, 30.0)]);
        p.regenerate();
        assert!(p.poles.iter().all(|q| q.x >= 5.0 && q.x <= 40.0));
        let poly = p.compute(&ldt, &[]);
        assert!(poly.mask.is_some());
        // the frame: pixels and metres back and forth
        let f = p.frame();
        let px = f.to_px(10.0, 20.0);
        let (x, y) = f.to_m(px[0], px[1]);
        assert!((x - 10.0).abs() < 1e-9 && (y - 20.0).abs() < 1e-9);
        assert!(
            (f.to_px(5.0, 5.0)[0] - MARGIN).abs() < 1e-9,
            "the polygon's box fills the plan"
        );
    }

    #[test]
    fn the_optimizer_and_its_rows() {
        let ldt = road();
        let mut p = Params::new(Some(&ldt));
        let rows = p.optimize(&ldt, 10.0, 0.0, 8.0, 12.0, 2.0);
        assert!(!rows.is_empty());
        let overlays = p.overlays(&ldt, &rows, &[0], UnitSystem::Metric);
        assert_eq!(overlays.len(), 1);
        p.apply_row(&rows[0]);
        assert_eq!(p.height, rows[0].mounting_height);
        assert!(!p.poles.is_empty());
        assert!(optimizer_csv(&rows, UnitSystem::Metric).lines().count() > rows.len());
        let r = p.compute(&ldt, &[]);
        let csv = grid_csv(&r, UnitSystem::Metric);
        assert!(csv.contains("U0 (min/avg)"));
        let typ = report_typst(
            &ldt,
            &r,
            ["<svg/>", "<svg/>", ""],
            &rows,
            UnitSystem::Metric,
        );
        assert!(typ.contains("Area Lighting Design Report") && typ.contains("Plan View"));
        assert!(typ.contains("Optimizer Results"));
        let plan = p.scene_plan(vec![(1.0, 2.0)], 4.0, Vec::new());
        assert_eq!(plan.luminaires.len(), p.poles.len());
        assert_eq!(plan.sensors.len(), 1);
    }
}
