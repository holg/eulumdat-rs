//! Detectors planned in a room or on an open area: where they go (the
//! fewest on a regular grid that detect 95 %, a grid of the planner's, one
//! at every luminaire or pole), what they detect on the floor and at the
//! workplane, what stays undetected, and indoors the energy that presence
//! control saves (EN 15193-1 Annex E).
//!
//! The arithmetic is `eulumdat::sensor::coverage` and
//! `eulumdat::sensor::en15193`. Here are the planner's settings with their
//! link keys (`sensor`, `splace`, `snx`, `sny`, `smargin`, `smotion`,
//! `splan`, `sall`, `srot`, `sctl`, `sspace`, `shold`, `shours`, `smove`),
//! the placement, the estimate and the report's section.

use eulumdat::sensor::coverage::{
    auto_grid_oriented_in, coverage_in, grid_positions, overlay_svg, rotated, square_grid,
    Coverage, CoverageRoom, PlaneAreas, SensorPosition, DEFAULT_WALL_MARGIN,
};
use eulumdat::sensor::en15193::{
    annual_kwh, assess, FoAssessment, FoInput, OccupancyControl, SpaceType, MAX_GROUP_M2,
    MIN_COVERAGE,
};
use eulumdat::sensor::{Motion, SensorFile};
use eulumdat::zonal::RoomPreset;

/// Most sensors the automatic placement tries.
pub const MAX_AUTO_SENSORS: usize = 100;
/// Default annual operating hours (an assumption the planner can change).
pub const DEFAULT_HOURS: f64 = 2500.0;

/// How the sensors are placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Fewest sensors on a regular grid that detect ≥ 95 %.
    Auto,
    /// `nx` × `ny` grid.
    Grid,
    /// One sensor at every luminaire (integrated sensors).
    Luminaires,
}

impl Placement {
    pub const ALL: [Placement; 3] = [Placement::Auto, Placement::Grid, Placement::Luminaires];

    pub fn key(self) -> &'static str {
        match self {
            Placement::Auto => "auto",
            Placement::Grid => "grid",
            Placement::Luminaires => "lum",
        }
    }

    pub fn from_key(k: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == k)
    }
}

pub fn motion_key(m: Motion) -> &'static str {
    match m {
        Motion::Tangential => "tangential",
        Motion::Radial => "radial",
        Motion::Presence => "presence",
    }
}

pub fn motion_from_key(k: &str) -> Option<Motion> {
    Motion::ALL.into_iter().find(|m| motion_key(*m) == k)
}

pub fn motion_label(l: &eulumdat_i18n::UiSensor, m: Motion) -> String {
    match m {
        Motion::Tangential => l.tangential.clone(),
        Motion::Radial => l.radial.clone(),
        Motion::Presence => l.presence.clone(),
    }
}

/// The EN 15193-1 space type that fits a room preset.
pub fn space_for_preset(p: RoomPreset) -> SpaceType {
    match p {
        RoomPreset::OpenOffice => SpaceType::OpenPlan,
        RoomPreset::PrivateOffice => SpaceType::CellularOffice1,
        RoomPreset::Classroom => SpaceType::Classroom,
        RoomPreset::Corridor => SpaceType::OfficeCorridor,
        RoomPreset::ConferenceRoom => SpaceType::ConferenceRoom,
        RoomPreset::Restroom => SpaceType::Toilet,
        RoomPreset::ParkingGarage => SpaceType::CarParkPublic,
        // homes are not in EN 15193-1 Annex E: the general row
        RoomPreset::Warehouse
        | RoomPreset::Retail
        | RoomPreset::Workshop
        | RoomPreset::LivingRoom
        | RoomPreset::Bedroom
        | RoomPreset::Kitchen => SpaceType::OfficeOverall,
    }
}

/// The motion type to plan for in a room preset: walking where people pass
/// through, seated presence where they sit or stand still.
pub fn motion_for_preset(p: RoomPreset) -> Motion {
    match p {
        RoomPreset::Corridor
        | RoomPreset::Warehouse
        | RoomPreset::Retail
        | RoomPreset::ParkingGarage => Motion::Tangential,
        _ => Motion::Presence,
    }
}

/// Items moved by hand: (index in the computed layout, x, y) in metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    /// The layout the moves belong to (e.g. "3x3", "auto:9").
    pub key: String,
    pub list: Vec<(usize, f64, f64)>,
}

impl Moves {
    /// The moves for layout `key` (none if they belong to another one).
    pub fn for_key(&self, key: &str) -> &[(usize, f64, f64)] {
        if self.key == key {
            &self.list
        } else {
            &[]
        }
    }

    /// Item `i` of layout `key` is now at (x, y).
    pub fn set(&mut self, key: &str, i: usize, x: f64, y: f64) {
        if self.key != key {
            self.key = key.to_string();
            self.list.clear();
        }
        match self.list.iter_mut().find(|e| e.0 == i) {
            Some(e) => (e.1, e.2) = (x, y),
            None => self.list.push((i, x, y)),
        }
    }

    /// Put the moved items of layout `key` at their places.
    pub fn apply(&self, key: &str, positions: &mut [(f64, f64)]) {
        for &(i, x, y) in self.for_key(key) {
            if let Some(p) = positions.get_mut(i) {
                *p = (x, y);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Link value `key~i:x:y,i:x:y` (cm precision), `None` when nothing moved.
    pub fn encode(&self) -> Option<String> {
        if self.list.is_empty() {
            return None;
        }
        let items: Vec<String> = self
            .list
            .iter()
            .map(|(i, x, y)| format!("{i}:{x:.2}:{y:.2}"))
            .collect();
        Some(format!("{}~{}", self.key, items.join(",")))
    }

    /// Read a link value written by [`Self::encode`] (bad parts are skipped).
    pub fn decode(s: &str) -> Self {
        let Some((key, items)) = s.split_once('~') else {
            return Self::default();
        };
        let list = items
            .split(',')
            .filter_map(|it| {
                let mut p = it.split(':');
                let i = p.next()?.parse().ok()?;
                let x: f64 = p.next()?.parse().ok()?;
                let y: f64 = p.next()?.parse().ok()?;
                (x.is_finite() && y.is_finite()).then_some((i, x, y))
            })
            .collect();
        Self {
            key: key.to_string(),
            list,
        }
    }
}

/// Index of the position nearest to `p`, if it is within `max` (m).
pub fn nearest(positions: &[(f64, f64)], p: (f64, f64), max: f64) -> Option<usize> {
    positions
        .iter()
        .enumerate()
        .map(|(i, q)| (i, (q.0 - p.0).hypot(q.1 - p.1)))
        .filter(|&(_, d)| d <= max)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// What the planner chose (plain data; its link keys are those of the
/// designers' links).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Name of the chosen sensor (`None`: none chosen here).
    pub selected: Option<String>,
    /// Until a sensor is chosen here (or a link names one) the designer
    /// uses the sensor the app shows, else the newest.
    pub follow: bool,
    pub placement: Placement,
    pub nx: usize,
    pub ny: usize,
    /// Wall margin left out of the evaluated area (m; 0 outdoors).
    pub margin: f64,
    /// Motion type the placement and the gap shading are for.
    pub motion: Motion,
    /// SensXML: use the idealised planning shapes.
    pub planning: bool,
    /// Draw the footprints of every motion type, not only the planned one.
    pub show_all: bool,
    /// Sensor C0 direction for grid / luminaire placement: 0° = along the
    /// length, 90° = along the width (automatic placement tries both).
    pub rotation: f64,
    pub control: OccupancyControl,
    pub space: SpaceType,
    pub hold_ok: bool,
    pub hours: f64,
    /// Sensors moved by hand on the plan (for the layout [`Placed::key`]).
    pub moves: Moves,
    /// An open area: detection on the ground, no walls, no energy estimate.
    pub outdoor: bool,
}

impl Settings {
    /// A room of a kind: planned for the motion and the EN 15193-1 space
    /// that fit it.
    pub fn indoor(preset: RoomPreset) -> Self {
        Self::new(false, motion_for_preset(preset), space_for_preset(preset))
    }

    /// An open area: one sensor per pole, planned for walking across.
    pub fn outdoor() -> Self {
        Self::new(true, Motion::Tangential, SpaceType::ALL[0])
    }

    fn new(outdoor: bool, motion: Motion, space: SpaceType) -> Self {
        Self {
            selected: None,
            // (a build may start without a sensor: `defaults.sensors`)
            follow: !crate::config::get().no_sensor_at_start(),
            placement: if outdoor {
                Placement::Luminaires
            } else {
                Placement::Auto
            },
            nx: 2,
            ny: 2,
            margin: if outdoor { 0.0 } else { DEFAULT_WALL_MARGIN },
            motion,
            planning: false,
            show_all: false,
            rotation: 0.0,
            control: OccupancyControl::AutoOnAutoOff,
            space,
            hold_ok: true,
            hours: DEFAULT_HOURS,
            moves: Moves::default(),
            outdoor,
        }
    }

    /// Take what a link says (`get` reads a key of the designer's link).
    /// Only the demo sensors travel in a link (`sensor=demo<n>`);
    /// `sensor=none`: none here, whatever the app shows.
    pub fn take_link(&mut self, get: impl Fn(&str) -> Option<String>) {
        let num = |k: &str| get(k).and_then(|v| v.parse::<f64>().ok());
        let sensor = get("sensor");
        let named = sensor
            .as_deref()
            .and_then(|v| v.strip_prefix("demo")?.parse::<usize>().ok())
            .and_then(crate::sensors::demo_sensor_name)
            .map(str::to_string);
        let none = sensor.as_deref() == Some("none");
        if named.is_some() || none {
            self.follow = false;
            self.selected = named;
        }
        if let Some(p) = get("splace").and_then(|v| Placement::from_key(&v)) {
            self.placement = p;
        }
        if let Some(v) = num("snx") {
            self.nx = (v as usize).clamp(1, 30);
        }
        if let Some(v) = num("sny") {
            self.ny = (v as usize).clamp(1, 30);
        }
        if !self.outdoor {
            if let Some(v) = num("smargin") {
                self.margin = v.clamp(0.0, 5.0);
            }
        }
        if let Some(m) = get("smotion").and_then(|v| motion_from_key(&v)) {
            self.motion = m;
        }
        self.planning = get("splan").is_some_and(|v| v == "1") || self.planning;
        self.show_all = get("sall").is_some_and(|v| v == "1") || self.show_all;
        if get("srot").is_some_and(|v| v == "90") {
            self.rotation = 90.0;
        }
        if let Some(c) = get("sctl").and_then(|v| OccupancyControl::from_key(&v)) {
            self.control = c;
        }
        if let Some(s) = get("sspace").and_then(|v| SpaceType::from_key(&v)) {
            self.space = s;
        }
        if let Some(v) = get("shold") {
            self.hold_ok = v != "0";
        }
        if let Some(v) = num("shours") {
            self.hours = v.clamp(0.0, 8760.0);
        }
        if let Some(v) = get("smove") {
            self.moves = Moves::decode(&v);
        }
    }

    /// A link names a demo sensor: the host is to have them in its list.
    pub fn wants_demo(&self) -> bool {
        self.selected
            .as_deref()
            .is_some_and(|name| crate::sensors::demo_sensor_index(name).is_some())
    }

    /// The link's keys for the sensor `current` (the one in use: the
    /// planner's choice, or the one followed). `None` when no sensor is in
    /// use and none was refused (`sensor=none` keeps a refusal).
    pub fn link_query(&self, current: Option<&str>) -> Option<String> {
        let Some(name) = current else {
            return (!self.follow).then(|| "sensor=none".to_string());
        };
        let mut parts = Vec::new();
        if let Some(i) = crate::sensors::demo_sensor_index(name) {
            parts.push(format!("sensor=demo{i}"));
        }
        parts.push(format!("splace={}", self.placement.key()));
        if self.placement == Placement::Grid {
            parts.push(format!("snx={}&sny={}", self.nx, self.ny));
        }
        if self.placement != Placement::Auto && self.rotation != 0.0 {
            parts.push("srot=90".into());
        }
        if !self.outdoor {
            parts.push(format!("smargin={:.2}", self.margin));
        }
        parts.push(format!("smotion={}", motion_key(self.motion)));
        if self.planning {
            parts.push("splan=1".into());
        }
        if self.show_all {
            parts.push("sall=1".into());
        }
        if !self.outdoor {
            parts.push(format!("sctl={}", self.control.key()));
            parts.push(format!("sspace={}", self.space.key()));
            if !self.hold_ok {
                parts.push("shold=0".into());
            }
            parts.push(format!("shours={:.0}", self.hours));
        }
        if let Some(m) = self.moves.encode() {
            parts.push(format!("smove={m}"));
        }
        Some(parts.join("&"))
    }
}

/// Cut a sensor at the mounting height for the floor and the workplane
/// (the slow step for a sensor LDT; it does not depend on the room's size,
/// the margin or the layout).
pub fn cut(sensor: &SensorFile, planning: bool, mount: f64, workplane: f64) -> PlaneAreas {
    let room = CoverageRoom {
        length: 1.0,
        width: 1.0,
        mount_height: mount,
        walk_plane: 0.0,
        presence_plane: workplane,
        margin: 0.0,
    };
    PlaneAreas::new(sensor, &room, planning)
}

/// What the automatic placement found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutoOutcome {
    /// `nx` × `ny` sensors turned by the rotation (degrees).
    Found(usize, usize, f64),
    /// No grid up to the limit reaches the target; this many are shown.
    Failed(usize),
}

/// A computed sensor layout.
#[derive(Clone)]
pub struct SensorPlan {
    pub name: String,
    pub cov: Coverage,
    /// Motion type planned for (has data in the file).
    pub motion: Motion,
    /// Motion types in the file.
    pub motions: Vec<Motion>,
    pub auto: Option<AutoOutcome>,
    pub is_sensxml: bool,
    pub warnings: Vec<String>,
    /// Layout key of the hand moves ([`Moves`]) and how many are applied.
    pub move_key: String,
    pub moved: usize,
}

impl PartialEq for SensorPlan {
    /// Recomputed means changed (the memo inputs decide).
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

impl SensorPlan {
    /// Coverage of the planned motion type (0–1).
    pub fn planned_coverage(&self) -> f64 {
        self.cov
            .get(self.motion)
            .map(|m| m.covered_fraction)
            .unwrap_or(0.0)
    }

    /// Motion types drawn on the plan.
    pub fn shown(&self, all: bool) -> Vec<Motion> {
        if all {
            self.motions.clone()
        } else {
            vec![self.motion]
        }
    }

    /// SVG elements for `ZonalSvg::room_plan_with_overlay`.
    pub fn overlay(&self, ox: f64, oy: f64, scale: f64, all: bool) -> String {
        overlay_svg(
            &self.cov,
            ox,
            oy,
            scale,
            &self.shown(all),
            Some(self.motion),
        )
    }
}

/// EN 15193-1 estimate for a plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SensorEnergy {
    pub fo: FoAssessment,
    pub power_w: f64,
    pub hours: f64,
    pub kwh_manual: f64,
    pub kwh: f64,
    pub m2_per_sensor: f64,
    pub coverage: f64,
    /// The chosen control uses presence detection (conditions apply).
    pub uses_detection: bool,
}

impl SensorEnergy {
    pub fn saving_pct(&self) -> f64 {
        if self.kwh_manual > 0.0 {
            (1.0 - self.kwh / self.kwh_manual) * 100.0
        } else {
            0.0
        }
    }
}

/// Where the sensors go before any was moved by hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub positions: Vec<SensorPosition>,
    /// Motion type planned for (has data in the file).
    pub motion: Motion,
    /// Motion types in the file.
    pub motions: Vec<Motion>,
    pub auto: Option<AutoOutcome>,
    /// The layout the hand moves belong to ([`Moves::key`]).
    pub key: String,
}

/// Place the sensors (`areas` from [`cut`]). `inside`: the area's outline
/// (always true for a room); `luminaires`: positions for "one per
/// luminaire" (only read for that placement).
pub fn place(
    settings: &Settings,
    areas: &PlaneAreas,
    room: &CoverageRoom,
    inside: &dyn Fn(f64, f64) -> bool,
    luminaires: impl FnOnce() -> Vec<(f64, f64)>,
) -> Placed {
    let motions = areas.motions();
    let wanted = settings.motion;
    let motion = if motions.contains(&wanted) {
        wanted
    } else {
        motions.first().copied().unwrap_or(Motion::Tangential)
    };
    let placement = settings.placement;
    let grid = |nx, ny| grid_positions(room.length, room.width, nx, ny);
    let (positions, auto): (Vec<SensorPosition>, Option<AutoOutcome>) = match placement {
        Placement::Grid => (
            rotated(grid(settings.nx, settings.ny), settings.rotation),
            None,
        ),
        Placement::Luminaires => (
            luminaires()
                .into_iter()
                .map(|(x, y)| SensorPosition {
                    x,
                    y,
                    rotation_deg: settings.rotation,
                })
                .collect(),
            None,
        ),
        Placement::Auto => {
            let detected = areas.get(motion).is_some();
            match auto_grid_oriented_in(
                areas,
                room,
                inside,
                motion,
                MIN_COVERAGE,
                MAX_AUTO_SENSORS,
                &[0.0, 90.0],
            ) {
                Some((nx, ny, rot)) => (
                    rotated(grid(nx, ny), rot),
                    Some(AutoOutcome::Found(nx, ny, rot)),
                ),
                // Nothing detected at this height: one sensor shows why.
                None if !detected => (grid(1, 1), None),
                None => {
                    let (nx, ny) = square_grid(room.length, room.width, MAX_AUTO_SENSORS);
                    (grid(nx, ny), Some(AutoOutcome::Failed(nx * ny)))
                }
            }
        }
    };
    // A grid over the bounds of a shaped room / area: sensors off the
    // floor see nothing useful.
    let positions = if placement == Placement::Luminaires {
        positions
    } else {
        let inside: Vec<SensorPosition> = positions
            .iter()
            .copied()
            .filter(|s| inside(s.x, s.y))
            .collect();
        if inside.is_empty() {
            positions
        } else {
            inside
        }
    };
    let key = format!("{}:{}", placement.key(), positions.len());
    Placed {
        positions,
        motion,
        motions,
        auto,
        key,
    }
}

/// The placed sensors with the hand moves applied, and their coverage.
pub fn finish(
    settings: &Settings,
    placed: &Placed,
    sensor: &SensorFile,
    areas: &PlaneAreas,
    room: &CoverageRoom,
    inside: &dyn Fn(f64, f64) -> bool,
    name: String,
) -> SensorPlan {
    let f = sensor;
    let mut positions = placed.positions.clone();
    let moved = {
        let list = settings.moves.for_key(&placed.key);
        for &(i, x, y) in list {
            if let Some(p) = positions.get_mut(i) {
                (p.x, p.y) = (x, y);
            }
        }
        list.iter().filter(|e| e.0 < positions.len()).count()
    };
    let cov = coverage_in(areas, room, &positions, inside);
    SensorPlan {
        name,
        cov,
        motion: placed.motion,
        motions: placed.motions.clone(),
        auto: placed.auto,
        is_sensxml: f.is_sensxml(),
        warnings: f.warnings().iter().map(|w| w.message()).collect(),
        move_key: placed.key.clone(),
        moved,
    }
}

/// The EN 15193-1 estimate (one control group per sensor).
pub fn compute_energy(settings: &Settings, plan: &SensorPlan, power_w: f64) -> SensorEnergy {
    let m2 = plan.cov.m2_per_sensor();
    let coverage = plan.planned_coverage();
    let fo = assess(&FoInput {
        control: settings.control,
        space: settings.space,
        hold_time_ok: settings.hold_ok,
        group_m2: m2,
        m2_per_sensor: m2,
        coverage,
    });
    let hours = settings.hours;
    SensorEnergy {
        fo,
        power_w,
        hours,
        kwh_manual: annual_kwh(power_w, hours, fo.f_o_manual),
        kwh: annual_kwh(power_w, hours, fo.f_o),
        m2_per_sensor: m2,
        coverage,
        uses_detection: settings.control.uses_detection(),
    }
}

/// Typst escape for text in content blocks.
fn typ_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(
            c,
            '\\' | '#' | '*' | '_' | '[' | ']' | '$' | '@' | '<' | '>' | '`' | '~' | '/'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// "Presence sensors" section for the interior PDF (English, like the
/// rest of that report). `plan_svg` is the plan with the sensor overlay.
pub fn typst_section(plan: &SensorPlan, energy: Option<&SensorEnergy>, plan_svg: &str) -> String {
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let name = |m: Motion| match m {
        Motion::Tangential => "Walking across (tangential)",
        Motion::Radial => "Walking towards (radial)",
        Motion::Presence => "Seated presence",
    };
    let mut t = String::from("#pagebreak()\n\n== Presence Sensors\n\n");
    let n = plan.cov.positions.len();
    t.push_str(&format!(
        "*Sensor:* {}  |  *Sensors:* {n}  |  *Mounting height:* {:.2} m  |  *Wall margin:* {:.2} m  |  *Floor area per sensor:* {:.1} m#super[2]\n\n",
        typ_text(&plan.name),
        plan.cov.room.mount_height,
        plan.cov.room.margin,
        plan.cov.m2_per_sensor()
    ));
    let rot = plan
        .cov
        .positions
        .first()
        .map(|p| p.rotation_deg)
        .unwrap_or(0.0);
    if rot != 0.0 {
        t.push_str(&format!(
            "Sensors turned by {rot:.0}° (C0 along the room width).\n\n"
        ));
    }
    match plan.auto {
        Some(AutoOutcome::Found(nx, ny, _)) => t.push_str(&format!(
            "Automatic placement: {nx} × {ny} is the smallest grid that detects ≥ {:.0} % of the evaluated area ({}).\n\n",
            MIN_COVERAGE * 100.0,
            name(plan.motion).to_lowercase()
        )),
        Some(AutoOutcome::Failed(c)) => t.push_str(&format!(
            "Automatic placement: no grid of up to {c} sensors reaches {:.0} %.\n\n",
            MIN_COVERAGE * 100.0
        )),
        None => {}
    }
    for w in &plan.warnings {
        t.push_str(&format!("_Warning: {}_\n\n", typ_text(w)));
    }
    t.push_str("#table(\n  columns: 5,\n  align: (left, center, center, center, center),\n");
    t.push_str("  [*Motion*], [*Plane*], [*Covered*], [*Overlap*], [*Ø per sensor*],\n");
    for mc in &plan.cov.motions {
        let plane = if mc.motion == Motion::Presence {
            "workplane"
        } else {
            "floor"
        };
        let mark = if mc.motion == plan.motion {
            " (planned)"
        } else {
            ""
        };
        match &mc.area {
            Some(a) => t.push_str(&format!(
                "  [{}{mark}], [{plane} {:.2} m], [{:.1} %], [{:.1} %], [{:.1} m],\n",
                name(mc.motion),
                mc.plane_height,
                mc.covered_fraction * 100.0,
                mc.overlap_fraction * 100.0,
                a.diameter()
            )),
            None => t.push_str(&format!(
                "  [{}{mark}], [{plane} {:.2} m], [not detected], [–], [–],\n",
                name(mc.motion),
                mc.plane_height
            )),
        }
    }
    t.push_str(")\n\n");
    t.push_str(&format!(
        "#align(center)[#image(bytes(\"{}\"), width: 85%)]\n\n",
        escape(plan_svg)
    ));
    t.push_str("#text(size: 8pt)[Red: not detected (planned motion type). Dashed: evaluated area. Purple rings: sensors.]\n\n");
    if let Some(e) = energy {
        t.push_str("=== Energy Estimate (EN 15193-1)\n\n");
        t.push_str("#table(\n  columns: 3,\n  align: (left, center, center),\n");
        t.push_str("  [], [*F#sub[O]*], [*Energy (kWh/a)*],\n");
        t.push_str(&format!(
            "  [Manual switching], [{:.2}], [{:.0}],\n",
            e.fo.f_o_manual, e.kwh_manual
        ));
        t.push_str(&format!(
            "  [With presence control], [*{:.2}*], [*{:.0}*],\n",
            e.fo.f_o, e.kwh
        ));
        t.push_str(&format!(
            "  [Saving], [], [*{:.0} %* ({:.0} kWh/a)],\n)\n\n",
            e.saving_pct(),
            e.kwh_manual - e.kwh
        ));
        t.push_str(&format!(
            "Installed power {:.0} W × {:.0} h/a (assumed operating hours) · F#sub[OC] {:.2} · F#sub[A] {:.2}\n\n",
            e.power_w, e.hours, e.fo.f_oc, e.fo.f_a
        ));
        let ok = |b: bool| if b { "met" } else { "*not met*" };
        t.push_str(&format!(
            "- Hold time ≤ 15 min: {}\n- Control group ≤ {:.0} m#super[2] ({:.1} m#super[2] per sensor): {}\n- Detection covers ≥ {:.0} % of the area ({:.1} %): {}\n\n",
            ok(e.fo.hold_time_ok),
            MAX_GROUP_M2,
            e.m2_per_sensor,
            ok(e.fo.group_ok),
            MIN_COVERAGE * 100.0,
            e.coverage * 100.0,
            ok(e.fo.coverage_ok)
        ));
        if !e.fo.credited {
            t.push_str("_Not all conditions are met: counted as manual switching._\n\n");
        }
    }
    t.push_str("#text(size: 8pt)[Coverage: the detection area of each sensor at the mounting height, cut at the floor (walking) and at the workplane (seated presence); wall margin excluded, walls stop detection. F#sub[O] from EN 15193-1 Annex E (F#sub[OC] by control type, F#sub[A] by space type; open plan interpolated between 10 and 30 m#super[2] per sensor), one control group per sensor, without daylight or constant-illuminance factors.]\n\n");
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::{demo_sensor_name, demo_sensors};

    /// The landing page's classroom (10 × 8 × 3 m, workplane 0.8 m) with the
    /// demo ceiling detector.
    fn classroom(settings: &Settings) -> (SensorPlan, SensorEnergy) {
        let entry = demo_sensors().remove(0);
        let core = entry.data.to_core();
        let areas = cut(&core, settings.planning, 3.0, 0.8);
        let room = CoverageRoom {
            length: 10.0,
            width: 8.0,
            mount_height: 3.0,
            walk_plane: 0.0,
            presence_plane: 0.8,
            margin: settings.margin,
        };
        let inside = |x: f64, y: f64| (0.0..=10.0).contains(&x) && (0.0..=8.0).contains(&y);
        let luminaires = || vec![(2.5, 2.0), (7.5, 2.0), (2.5, 6.0), (7.5, 6.0)];
        let placed = place(settings, &areas, &room, &inside, luminaires);
        let plan = finish(settings, &placed, &core, &areas, &room, &inside, entry.name);
        let energy = compute_energy(settings, &plan, 24.0 * 30.0);
        (plan, energy)
    }

    #[test]
    fn the_classroom_is_planned_as_the_landing_page_says() {
        let settings = Settings::indoor(RoomPreset::Classroom);
        assert_eq!(
            (settings.motion, settings.space, settings.placement),
            (Motion::Presence, SpaceType::Classroom, Placement::Auto)
        );
        let (plan, energy) = classroom(&settings);
        // 3 × 3 sensors detect 98 % of seated presence; 11 % saved
        assert_eq!(plan.auto, Some(AutoOutcome::Found(3, 3, 0.0)));
        assert_eq!(plan.cov.positions.len(), 9);
        assert_eq!(format!("{:.0}", plan.planned_coverage() * 100.0), "98");
        assert_eq!(plan.move_key, "auto:9");
        assert!(energy.fo.credited && energy.uses_detection);
        assert_eq!(format!("{:.0}", energy.saving_pct()), "11");
        assert_eq!(energy.hours, DEFAULT_HOURS);
        // the report's section names what was planned
        let section = typst_section(&plan, Some(&energy), "<svg/>");
        assert!(section.contains("== Presence Sensors") && section.contains("3 × 3"));
        assert!(section.contains("Energy Estimate (EN 15193-1)"));
    }

    #[test]
    fn grids_luminaires_and_hand_moves() {
        let mut settings = Settings::indoor(RoomPreset::Classroom);
        settings.placement = Placement::Grid;
        (settings.nx, settings.ny) = (2, 1);
        let (plan, _) = classroom(&settings);
        assert_eq!((plan.cov.positions.len(), plan.auto), (2, None));
        assert_eq!(plan.move_key, "grid:2");
        let before = plan.planned_coverage();
        assert!(before < 0.95, "{before}");
        // a sensor moved by hand: its place, and what is detected, change
        settings.moves.set("grid:2", 0, 1.0, 1.0);
        let (moved, _) = classroom(&settings);
        assert_eq!(moved.moved, 1);
        assert_eq!(
            (moved.cov.positions[0].x, moved.cov.positions[0].y),
            (1.0, 1.0)
        );
        assert_ne!(moved.planned_coverage(), before);
        // moves of another layout are not applied (and kept)
        settings.nx = 3;
        let (other, _) = classroom(&settings);
        assert_eq!((other.move_key.as_str(), other.moved), ("grid:3", 0));
        assert_eq!(settings.moves.key, "grid:2");
        // one per luminaire, turned
        settings.placement = Placement::Luminaires;
        settings.rotation = 90.0;
        let (plan, energy) = classroom(&settings);
        assert_eq!(plan.cov.positions.len(), 4);
        assert!(plan.cov.positions.iter().all(|p| p.rotation_deg == 90.0));
        assert_eq!(plan.move_key, "lum:4");
        // too few sensors: no credit for presence control
        settings.placement = Placement::Grid;
        (settings.nx, settings.ny) = (1, 1);
        let (_, energy_one) = classroom(&settings);
        assert!(!energy_one.fo.credited && energy_one.saving_pct().abs() < 1e-9);
        assert!(energy.kwh_manual > 0.0);
    }

    /// A build may start its designers without a sensor.
    #[test]
    fn no_sensor_at_start_by_the_config() {
        let mut c = crate::config::Config::default();
        c.defaults.sensors = "none".into();
        let s = crate::config::with(c, || Settings::indoor(RoomPreset::Classroom));
        assert!(!s.follow && s.selected.is_none());
        assert_eq!(s.link_query(None).as_deref(), Some("sensor=none"));
        assert!(Settings::indoor(RoomPreset::Classroom).follow);
        assert!(crate::config::Config::parse(r#"{"defaults":{"sensors":"demo"}}"#).is_err());
    }

    #[test]
    fn settings_travel_in_a_link() {
        let demo = demo_sensor_name(0).unwrap();
        let mut s = Settings::indoor(RoomPreset::Corridor);
        assert_eq!(s.motion, Motion::Tangential);
        // while the app's sensor is followed the link names it only if it
        // is a demo sensor
        let query = s.link_query(Some(demo)).unwrap();
        assert!(
            query.starts_with("sensor=demo0&splace=auto&smargin=0.50&smotion=tangential"),
            "{query}"
        );
        assert!(
            query.contains("sctl=") && query.contains("sspace=") && query.contains("shours=2500")
        );
        assert_eq!(
            s.link_query(Some("my.ldt")).unwrap().split('&').next(),
            Some("splace=auto")
        );
        // no sensor in use: nothing, unless that was the planner's choice
        assert_eq!(s.link_query(None), None);
        s.follow = false;
        assert_eq!(s.link_query(None).as_deref(), Some("sensor=none"));
        // everything a planner can set
        s.selected = Some(demo.to_string());
        s.placement = Placement::Grid;
        (s.nx, s.ny, s.rotation) = (4, 2, 90.0);
        s.margin = 0.25;
        s.motion = Motion::Radial;
        (s.planning, s.show_all, s.hold_ok) = (true, true, false);
        s.hours = 3200.0;
        s.moves.set("grid:8", 3, 1.5, 2.25);
        let query = s.link_query(Some(demo)).unwrap();
        let get = |key: &str| {
            query
                .split('&')
                .filter_map(|kv| kv.split_once('='))
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        };
        let mut back = Settings::indoor(RoomPreset::Corridor);
        back.take_link(get);
        assert_eq!(back, s);
        assert!(back.wants_demo());
        // `sensor=none` keeps a refusal
        let mut none = Settings::indoor(RoomPreset::Classroom);
        none.take_link(|k| (k == "sensor").then(|| "none".to_string()));
        assert!(!none.follow && none.selected.is_none() && !none.wants_demo());
        // outdoors: one per pole, no margin, no energy keys
        let out = Settings::outdoor();
        assert_eq!(
            (out.placement, out.margin, out.motion),
            (Placement::Luminaires, 0.0, Motion::Tangential)
        );
        let query = out.link_query(Some(demo)).unwrap();
        assert!(
            !query.contains("smargin") && !query.contains("sctl") && !query.contains("shours"),
            "{query}"
        );
        let mut out2 = Settings::outdoor();
        out2.take_link(|k| (k == "smargin").then(|| "2".to_string()));
        assert_eq!(out2.margin, 0.0);
    }

    #[test]
    fn moves_belong_to_their_layout() {
        let mut m = Moves::default();
        m.set("3x3", 4, 1.0, 2.0);
        m.set("3x3", 4, 1.5, 2.5);
        m.set("3x3", 0, 0.5, 0.5);
        assert_eq!(m.list.len(), 2);
        let mut pos = vec![(0.0, 0.0); 9];
        m.apply("3x3", &mut pos);
        assert_eq!(pos[4], (1.5, 2.5));
        assert_eq!(pos[0], (0.5, 0.5));
        // another layout: nothing applies, and a move there starts over
        assert!(m.for_key("4x3").is_empty());
        m.set("4x3", 1, 3.0, 3.0);
        assert_eq!(m.list, vec![(1, 3.0, 3.0)]);
        // an index past the layout is ignored
        m.set("4x3", 99, 1.0, 1.0);
        let mut pos = vec![(0.0, 0.0); 12];
        m.apply("4x3", &mut pos);
        assert_eq!(pos[1], (3.0, 3.0));
        // as a link value, and back
        let mut m = Moves::default();
        assert_eq!(m.encode(), None);
        m.set("auto:9", 2, 1.234, 5.0);
        m.set("auto:9", 7, 0.0, 8.0);
        let text = m.encode().unwrap();
        assert_eq!(text, "auto:9~2:1.23:5.00,7:0.00:8.00");
        let back = Moves::decode(&text);
        assert_eq!(back.key, "auto:9");
        assert_eq!(back.list, vec![(2, 1.23, 5.0), (7, 0.0, 8.0)]);
        assert_eq!(Moves::decode("junk"), Moves::default());
        assert_eq!(Moves::decode("k~1:x:2,3:1:1").list, vec![(3, 1.0, 1.0)]);
        // the item nearest to a point, within reach
        let pos = [(0.0, 0.0), (2.0, 0.0), (2.2, 0.1)];
        assert_eq!(nearest(&pos, (2.15, 0.0), 0.5), Some(2));
        assert_eq!(nearest(&pos, (1.0, 1.0), 0.5), None);
    }
}
