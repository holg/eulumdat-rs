//! Emergency lighting planned in a room: emergency luminaires along escape
//! routes drawn on the plan and over open areas (or the room's own
//! luminaires in emergency mode), points of emphasis, the check with
//! `eulumdat::emergency` for the chosen standard, the plan's overlay, the
//! floor in the emergency light, the rows of the results and the report's
//! section.
//!
//! The arithmetic is `eulumdat::emergency`. Here are the planner's settings
//! with their link keys (`em`, `eml`, `emstd`, `emoplace`, `emflux`,
//! `empct`, `emh`, `emmf`, `emr`, `emo`, `emp`, `emmove`, `emview`,
//! `emend`), what is drawn on the plan, and the words of the results.
//! Routes, points and luminaires are plan coordinates in metres.

use std::sync::{Arc, OnceLock};

use eulumdat::emergency::{
    self, Check, EmergencyLuminaire, EmergencyReport, EmphasisKind, EmphasisPoint, EscapeRoute,
    FloorGrid, Limits, PlaceCategory, Settings, SpacingRow,
};
use eulumdat::Eulumdat;

use crate::sensor_plan::Moves;
use crate::ui::fill;

const DEMO_ROUTE: &str = include_str!("../demo/demo_em_route.ldt");
const DEMO_OPEN: &str = include_str!("../demo/demo_em_open.ldt");

fn demo(which: EmLuminaire) -> Option<Arc<Eulumdat>> {
    static ROUTE: OnceLock<Option<Arc<Eulumdat>>> = OnceLock::new();
    static OPEN: OnceLock<Option<Arc<Eulumdat>>> = OnceLock::new();
    let (cell, text) = match which {
        EmLuminaire::DemoRoute => (&ROUTE, DEMO_ROUTE),
        EmLuminaire::DemoOpen => (&OPEN, DEMO_OPEN),
        _ => return None,
    };
    cell.get_or_init(|| Eulumdat::parse(text).ok().map(Arc::new))
        .clone()
}

/// A demo emergency optic by its key ("route", "open"), parsed once.
pub fn demo_ldt(key: &str) -> Option<Arc<Eulumdat>> {
    demo(EmLuminaire::from_key(key)?)
}

/// Which luminaire lights in emergency mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmLuminaire {
    /// Synthetic demo: escape-route optic.
    DemoRoute,
    /// Synthetic demo: anti-panic optic.
    DemoOpen,
    /// The luminaire loaded in the editor (e.g. an emergency LDT).
    Loaded,
    /// The room's luminaires in emergency mode (a share of their flux).
    Room,
}

impl EmLuminaire {
    pub const ALL: [Self; 4] = [Self::DemoRoute, Self::DemoOpen, Self::Loaded, Self::Room];
    pub fn key(self) -> &'static str {
        match self {
            Self::DemoRoute => "route",
            Self::DemoOpen => "open",
            Self::Loaded => "loaded",
            Self::Room => "room",
        }
    }
    pub fn from_key(k: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.key() == k)
    }
}

/// What a click on the plan does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmTool {
    Off,
    /// Add a point to the route being drawn.
    Route,
    /// Place a point of emphasis.
    Point(EmphasisKind),
}

/// An escape route as drawn (centre line in metres).
#[derive(Clone, Debug, PartialEq)]
pub struct RouteDraft {
    pub path: Vec<(f64, f64)>,
    pub width: f64,
    /// What the route is (China: corridor 3 lx, stairs / refuge 10 lx).
    pub place: PlaceCategory,
}

/// Label of a place category in a standard (its own words when the
/// locale has them, e.g. Brazil's "level changes").
pub fn place_label_in(s: &eulumdat_i18n::ZonalEmergency, std_id: &str, p: PlaceCategory) -> String {
    s.std_place(std_id, p.key())
        .unwrap_or_else(|| place_label(s, p))
}

/// Label of a place category.
pub fn place_label(s: &eulumdat_i18n::ZonalEmergency, p: PlaceCategory) -> String {
    match p {
        PlaceCategory::EscapeCorridor => s.place_corridor.clone(),
        PlaceCategory::StairsOrRefuge => s.place_stairs.clone(),
        PlaceCategory::CrowdedPlace => s.place_crowded.clone(),
        PlaceCategory::OtherPlace => s.place_other.clone(),
    }
}

/// A point of emphasis as placed (facing into the room, degrees).
#[derive(Clone, Debug, PartialEq)]
pub struct PointDraft {
    pub kind: EmphasisKind,
    pub x: f64,
    pub y: f64,
    pub facing: f64,
}

pub const POINT_KINDS: [EmphasisKind; 8] = [
    EmphasisKind::FireEquipment,
    EmphasisKind::FirstAid,
    EmphasisKind::CallPoint,
    EmphasisKind::ExternallyLitSign,
    EmphasisKind::DoorRelease,
    EmphasisKind::EscapePlan,
    EmphasisKind::EvacuationAid,
    EmphasisKind::Exit,
];

/// The key of a kind of point in a link (`fe`, `fa`, `cp`, `sg`, `ex` …).
pub fn kind_key(k: EmphasisKind) -> &'static str {
    match k {
        EmphasisKind::FireEquipment => "fe",
        EmphasisKind::FirstAid => "fa",
        EmphasisKind::CallPoint => "cp",
        EmphasisKind::ExternallyLitSign => "sg",
        EmphasisKind::Exit => "ex",
        EmphasisKind::Stairs => "st",
        EmphasisKind::LevelChange => "lc",
        EmphasisKind::Intersection => "in",
        EmphasisKind::DoorRelease => "dr",
        EmphasisKind::EscapePlan => "ep",
        EmphasisKind::EvacuationAid => "ea",
    }
}

/// The kind of point a link's key names.
pub fn kind_from_key(k: &str) -> Option<EmphasisKind> {
    [
        EmphasisKind::FireEquipment,
        EmphasisKind::FirstAid,
        EmphasisKind::CallPoint,
        EmphasisKind::ExternallyLitSign,
        EmphasisKind::Exit,
        EmphasisKind::Stairs,
        EmphasisKind::LevelChange,
        EmphasisKind::Intersection,
        EmphasisKind::DoorRelease,
        EmphasisKind::EscapePlan,
        EmphasisKind::EvacuationAid,
    ]
    .into_iter()
    .find(|v| kind_key(*v) == k)
}

pub fn kind_icon(k: EmphasisKind) -> &'static str {
    match k {
        EmphasisKind::FireEquipment => "🧯",
        EmphasisKind::FirstAid => "⛑",
        EmphasisKind::CallPoint => "🔔",
        EmphasisKind::ExternallyLitSign => "🪧",
        EmphasisKind::Exit => "🚪",
        EmphasisKind::DoorRelease => "🔓",
        EmphasisKind::EscapePlan => "🗺",
        EmphasisKind::EvacuationAid => "♿",
        _ => "•",
    }
}

pub fn kind_label(s: &eulumdat_i18n::ZonalEmergency, k: EmphasisKind) -> String {
    match k {
        EmphasisKind::FireEquipment => s.kind_fire.clone(),
        EmphasisKind::FirstAid => s.kind_first_aid.clone(),
        EmphasisKind::CallPoint => s.kind_call.clone(),
        EmphasisKind::ExternallyLitSign => s.kind_sign.clone(),
        EmphasisKind::Exit => s.kind_exit.clone(),
        EmphasisKind::DoorRelease => s.kind_door_release.clone(),
        EmphasisKind::EscapePlan => s.kind_escape_plan.clone(),
        EmphasisKind::EvacuationAid => s.kind_evac_aid.clone(),
        other => format!("{other:?}"),
    }
}

/// The planner's settings (a designer's link has them as `em*` keys) and
/// what is being drawn on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct EmSettings {
    pub enabled: bool,
    pub luminaire: EmLuminaire,
    /// Emergency flux (lm); `None` = the file's own flux.
    pub flux: Option<f64>,
    /// The room's luminaires: emergency flux in % of the normal flux.
    pub pct: f64,
    /// Mounting height (m); `None` = the room height.
    pub height: Option<f64>,
    pub mf: f64,
    pub routes: Vec<RouteDraft>,
    /// Width of new routes (m).
    pub width: f64,
    /// The room is an open (anti-panic) area.
    pub open_area: bool,
    pub points: Vec<PointDraft>,
    /// What a tap on the plan does.
    pub tool: EmTool,
    /// The route being drawn.
    pub wip: Vec<(f64, f64)>,
    /// Emergency luminaires moved by hand.
    pub moves: Moves,
    /// Exterior planning (outdoor designer, later): no walls, no room area.
    pub outdoor: bool,
    /// The plan shows emergency conditions (normal lighting off, the
    /// floor in the emergency light); the Light scene opens that way.
    pub show: bool,
    /// The standard checked against (a [`Limits`] id).
    pub standard: String,
    /// What the room is when its floor is checked (standards with a
    /// minimum per kind of place).
    pub open_place: PlaceCategory,
    /// Output at the end of the rated duration (% of the emergency flux;
    /// standards with end-of-duration values).
    pub end_pct: f64,
}

/// The standard a plan starts with when its link names none: from the UI
/// language, else the browser's region (en-US → NFPA 101 …), else EN
/// 1838:2024 (the current edition; links name `emstd=en1838` for 2013).
/// `browser`: a language tag of the device (`en-US`), or the UI language
/// again where there is none.
pub fn standard_for_language(ui_code: &str, browser: &str) -> &'static str {
    let b = browser.to_ascii_lowercase().replace('_', "-");
    let region = b.split('-').nth(1).unwrap_or("");
    match ui_code {
        c if c.starts_with("zh") => return "gb55037",
        "pt-BR" => return "nbr10898",
        "ru" => return "sp52",
        _ => {}
    }
    match (b.split('-').next().unwrap_or(""), region) {
        ("ja", _) => "jp-bsl",
        (_, "us") => "nfpa101",
        (_, "ca") => "nbcc",
        (_, "gb") => "bs5266",
        (_, "au") => "as2293",
        (_, "nz") => "nz-f6",
        (_, "in") => "nbc-in",
        (_, "br") => "nbr10898",
        ("es", "es") => "cte-sua4",
        ("fr", "fr") => "fr-erp",
        _ => "en1838-2024",
    }
}

fn parse_pairs(s: &str) -> Vec<(f64, f64)> {
    s.split(';')
        .filter_map(|p| {
            let (x, y) = p.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect()
}

impl EmSettings {
    /// Nothing planned yet, checked against `standard` (a [`Limits`] id;
    /// one that is none becomes EN 1838:2024).
    pub fn new(standard: &str) -> Self {
        Self {
            enabled: false,
            luminaire: EmLuminaire::DemoRoute,
            flux: None,
            pct: 10.0,
            height: None,
            mf: 0.8,
            routes: Vec::new(),
            width: 2.0,
            open_area: true,
            points: Vec::new(),
            tool: EmTool::Off,
            wip: Vec::new(),
            moves: Moves::default(),
            outdoor: false,
            show: false,
            standard: Limits::by_id(standard)
                .map(|l| l.id)
                .unwrap_or_else(|| "en1838-2024".to_string()),
            open_place: PlaceCategory::CrowdedPlace,
            end_pct: 100.0,
        }
    }

    /// The settings a link names (`get` reads a key of a designer's link).
    pub fn take_link(&mut self, get: impl Fn(&str) -> Option<String>) {
        let num = |k: &str| get(k).and_then(|v| v.parse::<f64>().ok());
        if let Some(v) = get("emr") {
            self.routes = v
                .split('_')
                .filter_map(|r| {
                    // centre line ~ width [~ place]
                    let mut parts = r.split('~');
                    let path = parse_pairs(parts.next()?);
                    let w = parts.next().unwrap_or("2");
                    let place = parts
                        .next()
                        .and_then(PlaceCategory::from_key)
                        .unwrap_or_default();
                    (path.len() >= 2).then(|| RouteDraft {
                        path,
                        width: w.parse().unwrap_or(2.0f64).clamp(0.5, 20.0),
                        place,
                    })
                })
                .collect();
        }
        if let Some(v) = get("emp") {
            self.points = v
                .split('_')
                .filter_map(|p| {
                    let (k, rest) = p.split_once(':')?;
                    let n: Vec<f64> = rest.split(',').filter_map(|x| x.parse().ok()).collect();
                    Some(PointDraft {
                        kind: kind_from_key(k)?,
                        x: *n.first()?,
                        y: *n.get(1)?,
                        facing: n.get(2).copied().unwrap_or(90.0),
                    })
                })
                .collect();
        }
        if let Some(v) = get("em") {
            self.enabled = v == "1";
        }
        if let Some(v) = get("eml").and_then(|v| EmLuminaire::from_key(&v)) {
            self.luminaire = v;
        }
        if let Some(v) = num("emflux") {
            self.flux = Some(v).filter(|v| *v > 0.0);
        }
        if let Some(v) = num("empct") {
            self.pct = v.clamp(1.0, 100.0);
        }
        if let Some(v) = num("emh") {
            self.height = Some(v).filter(|v| *v > 0.5);
        }
        if let Some(v) = num("emmf") {
            self.mf = v.clamp(0.3, 1.0);
        }
        if let Some(v) = num("emw") {
            self.width = v.clamp(0.5, 20.0);
        }
        if let Some(v) = get("emo") {
            self.open_area = v != "0";
        }
        if let Some(v) = get("emmove") {
            self.moves = Moves::decode(&v);
        }
        if let Some(v) = get("emview") {
            self.show = v == "1";
        }
        // a link names the standard; else it stays the one of the language
        if let Some(l) = get("emstd").and_then(|v| Limits::by_id(&v)) {
            self.standard = l.id;
        }
        if let Some(v) = get("emoplace").and_then(|v| PlaceCategory::from_key(&v)) {
            self.open_place = v;
        }
        if let Some(v) = num("emend") {
            self.end_pct = v.clamp(1.0, 100.0);
        }
    }

    /// Switch the standard; places it does not offer become its first
    /// choice.
    pub fn set_standard(&mut self, id: &str) {
        let Some(l) = Limits::by_id(id) else {
            return;
        };
        if let Some(p) = &l.places {
            if let Some(&first) = p.route_places.first() {
                for r in self
                    .routes
                    .iter_mut()
                    .filter(|r| !p.route_places.contains(&r.place))
                {
                    r.place = first;
                }
            }
            if let Some(&first) = p.area_places.first() {
                if !p.area_places.contains(&self.open_place) {
                    self.open_place = first;
                }
            }
        }
        self.standard = l.id;
    }

    /// The link's keys, `None` when emergency planning is off.
    pub fn link_query(&self) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let mut parts = vec![
            "em=1".to_string(),
            format!("eml={}", self.luminaire.key()),
            format!("emstd={}", self.standard),
        ];
        if self.open_place != PlaceCategory::CrowdedPlace {
            parts.push(format!("emoplace={}", self.open_place.key()));
        }
        if let Some(f) = self.flux {
            parts.push(format!("emflux={f:.0}"));
        }
        if self.luminaire == EmLuminaire::Room {
            parts.push(format!("empct={:.0}", self.pct));
        }
        if let Some(h) = self.height {
            parts.push(format!("emh={h:.2}"));
        }
        if (self.mf - 0.8).abs() > 1e-9 {
            parts.push(format!("emmf={:.2}", self.mf));
        }
        if !self.routes.is_empty() {
            let r: Vec<String> = self
                .routes
                .iter()
                .map(|r| {
                    let pts: Vec<String> = r
                        .path
                        .iter()
                        .map(|(x, y)| format!("{x:.2},{y:.2}"))
                        .collect();
                    if r.place == PlaceCategory::EscapeCorridor {
                        format!("{}~{:.2}", pts.join(";"), r.width)
                    } else {
                        format!("{}~{:.2}~{}", pts.join(";"), r.width, r.place.key())
                    }
                })
                .collect();
            parts.push(format!("emr={}", r.join("_")));
        }
        if !self.open_area {
            parts.push("emo=0".into());
        }
        if !self.points.is_empty() {
            let p: Vec<String> = self
                .points
                .iter()
                .map(|p| format!("{}:{:.2},{:.2},{:.0}", kind_key(p.kind), p.x, p.y, p.facing))
                .collect();
            parts.push(format!("emp={}", p.join("_")));
        }
        if let Some(m) = self.moves.encode() {
            parts.push(format!("emmove={m}"));
        }
        if self.show {
            parts.push("emview=1".into());
        }
        if self.end_pct < 100.0 {
            parts.push(format!("emend={:.0}", self.end_pct));
        }
        Some(parts.join("&"))
    }

    /// The limits of the chosen standard.
    pub fn limits(&self) -> Limits {
        Limits::by_id(&self.standard).unwrap_or_else(Limits::en1838)
    }

    /// End the route being drawn (kept when it has two points or more).
    pub fn finish_route(&mut self) {
        let wip = std::mem::take(&mut self.wip);
        if wip.len() >= 2 {
            self.routes.push(RouteDraft {
                path: wip,
                width: self.width,
                place: PlaceCategory::default(),
            });
        }
        self.tool = EmTool::Off;
    }

    /// A tap on the plan (room metres) in a room `length` × `width` with
    /// the floor `outline`: a point of the route being drawn, or a point
    /// of emphasis facing into the room. `false` when no tool is on. A tap
    /// off the room is ignored, one near it lands on the wall.
    pub fn tap(&mut self, x: f64, y: f64, length: f64, width: f64, outline: &[(f64, f64)]) -> bool {
        if self.tool == EmTool::Off {
            return false;
        }
        if x < -0.3 || y < -0.3 || x > length + 0.3 || y > width + 0.3 {
            return true;
        }
        let (x, y) = (x.clamp(0.0, length), y.clamp(0.0, width));
        match self.tool {
            EmTool::Route => {
                let p = ((x * 10.0).round() / 10.0, (y * 10.0).round() / 10.0);
                // a double click lands twice on the same point
                if self
                    .wip
                    .last()
                    .is_none_or(|q| (q.0 - p.0).hypot(q.1 - p.1) > 0.05)
                {
                    self.wip.push(p);
                }
            }
            EmTool::Point(kind) => {
                let facing = facing_from_walls(outline, x, y);
                self.points.push(PointDraft {
                    kind,
                    x: (x * 100.0).round() / 100.0,
                    y: (y * 100.0).round() / 100.0,
                    facing,
                });
            }
            EmTool::Off => {}
        }
        true
    }
}

/// Direction a wall-mounted item faces: into the room, away from the
/// nearest edge of the outline (degrees counter-clockwise from +x).
pub fn facing_from_walls(poly: &[(f64, f64)], x: f64, y: f64) -> f64 {
    let mut best = (f64::INFINITY, 90.0);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = dx * dx + dy * dy;
        if len2 <= 0.0 {
            continue;
        }
        let t = (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0);
        let (qx, qy) = (a.0 + t * dx, a.1 + t * dy);
        let d = (x - qx).hypot(y - qy);
        if d < best.0 {
            // from the wall towards the point; on the wall: the edge's normal
            // towards the room's centre
            let (cx, cy) = poly.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
            let (cx, cy) = (cx / poly.len() as f64, cy / poly.len() as f64);
            let mut n = (-dy, dx);
            if n.0 * (cx - qx) + n.1 * (cy - qy) < 0.0 {
                n = (dy, -dx);
            }
            best = (d, n.1.atan2(n.0).to_degrees());
        }
    }
    best.1
}

/// The exits of a room as points of emphasis (`doors`: where they are on
/// the room's edge): each a hand's width inside, facing in.
pub fn exit_points(outline: &[(f64, f64)], doors: &[(f64, f64)]) -> Vec<PointDraft> {
    doors
        .iter()
        .map(|&(x, y)| {
            // (+ 0.0 turns -0 into 0 for the link)
            let facing = facing_from_walls(outline, x, y).rem_euclid(360.0) + 0.0;
            let (fs, fc) = facing.to_radians().sin_cos();
            PointDraft {
                kind: EmphasisKind::Exit,
                x: x + 0.1 * fc,
                y: y + 0.1 * fs,
                facing,
            }
        })
        .collect()
}

/// Colour rendering from an LDT's lamp data (group or number).
fn ra_of(l: &Eulumdat) -> Option<f64> {
    let g = l
        .lamp_sets
        .first()?
        .color_rendering_group
        .trim()
        .to_ascii_uppercase();
    match g.as_str() {
        "1A" => Some(90.0),
        "1B" => Some(80.0),
        "2A" => Some(70.0),
        "2B" => Some(60.0),
        "3" => Some(40.0),
        "4" => Some(20.0),
        other => other
            .parse::<f64>()
            .ok()
            .filter(|v| (0.0..=100.0).contains(v)),
    }
}

/// The emergency luminaire and what it achieves at the mounting height.
#[derive(Clone)]
pub struct EmSource {
    pub ldt: Arc<Eulumdat>,
    pub which: EmLuminaire,
    pub name: String,
    /// Flux of the file (lm).
    pub own_flux: f64,
    /// Emergency flux used (lm).
    pub flux: f64,
    pub height: f64,
    pub mf: f64,
    /// Spacing table row (not for the room's luminaires).
    pub spacing: Option<SpacingRow>,
}

impl PartialEq for EmSource {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.ldt, &o.ldt)
            && self.which == o.which
            && self.flux == o.flux
            && self.height == o.height
            && self.mf == o.mf
            && self.spacing == o.spacing
    }
}

impl std::fmt::Debug for EmSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmSource")
            .field("which", &self.which)
            .field("name", &self.name)
            .field("flux", &self.flux)
            .field("height", &self.height)
            .field("mf", &self.mf)
            .finish_non_exhaustive()
    }
}

/// The emergency luminaire of a plan (`loaded`: the designer's luminaire,
/// for "the loaded luminaire" and "the room's luminaires"). The spacing
/// search runs here, apart from the route edits.
pub fn source(
    st: &EmSettings,
    loaded: Option<&Arc<Eulumdat>>,
    room_height: f64,
) -> Option<EmSource> {
    if !st.enabled {
        return None;
    }
    let which = st.luminaire;
    let ldt = match which {
        EmLuminaire::DemoRoute | EmLuminaire::DemoOpen => demo(which)?,
        _ => loaded?.clone(),
    };
    let own_flux = emergency::luminaire_flux_lm(&ldt);
    let flux = match which {
        EmLuminaire::Room => own_flux * st.pct / 100.0,
        _ => st.flux.unwrap_or(own_flux),
    };
    if flux.is_nan() || flux <= 0.0 {
        return None;
    }
    let height = st.height.unwrap_or(room_height).max(0.5);
    let mf = st.mf;
    let width = st.routes.iter().map(|r| r.width).fold(0.0f64, f64::max);
    let width = if width > 0.0 {
        width.min(2.0)
    } else {
        st.width.min(2.0)
    };
    let settings = Settings {
        maintenance_factor: mf,
        end_output_share: st.end_pct / 100.0,
        ..Default::default()
    };
    let spacing = (which != EmLuminaire::Room).then(|| {
        emergency::spacing_table(&ldt, flux, &[height], width, &st.limits(), &settings)
            .into_iter()
            .next()
    });
    let name = if ldt.luminaire_name.trim().is_empty() {
        ldt.file_name.clone()
    } else {
        ldt.luminaire_name.clone()
    };
    Some(EmSource {
        ldt,
        which,
        name,
        own_flux,
        flux,
        height,
        mf,
        spacing: spacing.flatten(),
    })
}

/// The check of a plan.
#[derive(Clone, Debug, PartialEq)]
pub struct EmResult {
    pub report: EmergencyReport,
    /// The standard checked against.
    pub limits: Limits,
    /// Luminaires: x, y, C0 direction (deg).
    pub positions: Vec<(f64, f64, f64)>,
    pub source: EmSource,
    pub move_key: String,
    pub moved: usize,
    pub room_area: f64,
    /// Facing of each point of emphasis (deg), in the report's order.
    pub facings: Vec<f64>,
}

impl EmResult {
    /// Anything to check besides the luminaires' glare.
    pub fn has_checks(&self) -> bool {
        !self.report.routes.is_empty()
            || !self.report.open_areas.is_empty()
            || !self.report.points.is_empty()
    }
}

/// Lay out the emergency luminaires and check the plan (`poly`: the floor's
/// outline, `room_positions`: the room's own luminaires).
pub fn compute(
    st: &EmSettings,
    src: &EmSource,
    poly: &[(f64, f64)],
    room_positions: &[(f64, f64)],
) -> EmResult {
    let routes: Vec<EscapeRoute> = st
        .routes
        .iter()
        .enumerate()
        .map(|(i, r)| EscapeRoute {
            name: format!("{}", i + 1),
            path: r.path.clone(),
            width: r.width,
            place: r.place,
        })
        .collect();
    let open = st.open_area;
    let limits = st.limits();
    let settings = Settings {
        maintenance_factor: src.mf,
        end_output_share: st.end_pct / 100.0,
        ..Default::default()
    };
    let room_area = if poly.len() >= 3 {
        eulumdat::area::AreaPolygon::new(poly.to_vec()).area()
    } else {
        0.0
    };
    let points: Vec<EmphasisPoint> = st
        .points
        .iter()
        .map(|p| EmphasisPoint {
            kind: p.kind,
            x: p.x,
            y: p.y,
            z: None,
            facing: Some(p.facing),
        })
        .collect();
    let fallback = SpacingRow {
        height_m: src.height,
        e_nadir_lx: 0.0,
        route_spacing_c0_m: 0.0,
        route_spacing_c90_m: 0.0,
        route_width_m: 2.0,
        open_area_grid_m: 0.0,
        glare_i_max_cd: 0.0,
        glare_limit_cd: 0.0,
    };
    let input = emergency::AutoInput {
        ldt: &src.ldt,
        flux_lm: src.flux,
        height: src.height,
        ra: ra_of(&src.ldt),
        spacing: src.spacing.as_ref().unwrap_or(&fallback),
        routes: &routes,
        room: (poly.len() >= 3).then_some(poly),
        open_area: (open && poly.len() >= 3).then_some(poly),
        open_area_place: st.open_place,
        points: &points,
    };
    let mut pos: Vec<(f64, f64, f64)> = match src.which {
        EmLuminaire::Room => room_positions.iter().map(|&(x, y)| (x, y, 0.0)).collect(),
        _ if src.spacing.is_some() => emergency::auto_layout(&input, &limits, &settings),
        _ => Vec::new(),
    };
    let move_key = format!("{}:{}", src.which.key(), pos.len());
    let moves = st.moves.for_key(&move_key).to_vec();
    for &(i, x, y) in &moves {
        if let Some(p) = pos.get_mut(i) {
            (p.0, p.1) = (x, y);
        }
    }
    let report = emergency::evaluate(&input.plan(&pos), &limits, &settings);
    EmResult {
        report,
        limits,
        positions: pos,
        source: src.clone(),
        move_key,
        moved: moves.len(),
        room_area,
        facings: points.iter().map(|p| p.facing.unwrap_or(90.0)).collect(),
    }
}

// ─── emergency conditions on the plan ────────────────────────────────

/// Floor illuminance of the emergency lighting over the room (0.25 m
/// cells; coarser in large rooms).
pub fn floor(res: &EmResult, poly: &[(f64, f64)]) -> FloorGrid {
    let lums: Vec<EmergencyLuminaire> = res
        .positions
        .iter()
        .map(|&(x, y, rotation)| EmergencyLuminaire {
            ldt: &res.source.ldt,
            flux_lm: res.source.flux,
            x,
            y,
            height: res.source.height,
            rotation,
            ra: None,
        })
        .collect();
    emergency::floor_grid(&lums, poly, 0.25, res.source.mf)
}

/// Band edges of the floor map (lx), with the standard's own values among
/// them, so the colours tell where a minimum is met. EN 1838: the
/// open-area minimum (0.5), the route minimum (1), then steps up to the
/// top of the Light scene's false colours (5); China: its minimums (1, 3,
/// 10) and steps between.
pub fn floor_bands(limits: &Limits) -> [f64; 6] {
    match limits.id.as_str() {
        "gb55037" | "nbr10898" => [1.0, 2.0, 3.0, 5.0, 7.5, 10.0],
        "nfpa101" => [1.1, 2.5, 5.0, 10.8, 15.0, 20.0],
        "nbcc" | "nbc-in" => [1.0, 2.0, 5.0, 10.0, 15.0, 20.0],
        "as2293" | "nz-f6" => [0.2, 0.5, 1.0, 2.0, 3.0, 5.0],
        "jp-bsl" => [0.5, 1.0, 2.0, 3.0, 5.0, 10.0],
        _ => [0.5, 1.0, 2.0, 3.0, 4.0, 5.0],
    }
}

/// Colour of each band: viridis at the band's middle on a 0–5 lx scale,
/// the same ramp as the Light scene's false colours.
pub const FLOOR_COLOURS: [&str; 7] = [
    "#46085c", "#46327e", "#365c8d", "#21918c", "#44bf70", "#bddf26", "#fde725",
];

fn floor_band(bands: &[f64; 6], e: f64) -> usize {
    bands.iter().filter(|&&b| e >= b).count()
}

/// The floor map as SVG for a plan at `px = ox + x·s`, `py = oy + y·s`:
/// one rectangle per run of equal band in each row.
pub fn floor_svg(g: &FloorGrid, bands: &[f64; 6], ox: f64, oy: f64, s: f64) -> String {
    let mut out = String::from(r#"<g shape-rendering="crispEdges">"#);
    let h = g.step * s;
    for j in 0..g.ny {
        let mut i = 0;
        while i < g.nx {
            let Some(e) = g.at(i, j) else {
                i += 1;
                continue;
            };
            let band = floor_band(bands, e);
            let start = i;
            while i + 1 < g.nx && g.at(i + 1, j).is_some_and(|v| floor_band(bands, v) == band) {
                i += 1;
            }
            out.push_str(&format!(
                r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}"/>"#,
                ox + (g.x0 + start as f64 * g.step) * s,
                oy + (g.y0 + j as f64 * g.step) * s,
                (i + 1 - start) as f64 * h + 0.4,
                h + 0.4,
                FLOOR_COLOURS[band]
            ));
            i += 1;
        }
    }
    out.push_str("</g>");
    out
}

/// Band labels of the floor map's legend.
pub fn band_labels(b: &[f64; 6]) -> [String; 7] {
    let f = |v: f64| {
        if v.fract() == 0.0 {
            format!("{v:.0}")
        } else {
            format!("{v}")
        }
    };
    [
        format!("< {}", f(b[0])),
        format!("{}–{}", f(b[0]), f(b[1])),
        format!("{}–{}", f(b[1]), f(b[2])),
        format!("{}–{}", f(b[2]), f(b[3])),
        format!("{}–{}", f(b[3]), f(b[4])),
        format!("{}–{}", f(b[4]), f(b[5])),
        format!("≥ {} lx", f(b[5])),
    ]
}

/// Width of a band in the floor map's legend (its label and some air).
fn legend_band_width(label: &str) -> f64 {
    14.0 + label.chars().count() as f64 * 6.4
}

/// Width of [`floor_legend_svg`] (it is 18 high).
pub fn floor_legend_width(bands: &[f64; 6]) -> f64 {
    band_labels(bands)
        .iter()
        .map(|l| legend_band_width(l))
        .sum::<f64>()
        .round()
}

/// The legend of the floor map as a picture: the bands in their colours
/// with their lux ranges (text dark on the light bands).
pub fn floor_legend_svg(bands: &[f64; 6]) -> String {
    let labels = band_labels(bands);
    let widths: Vec<f64> = labels.iter().map(|l| legend_band_width(l)).collect();
    let mut x = 0.0;
    let mut out = String::new();
    for (k, ((label, colour), w)) in labels.iter().zip(FLOOR_COLOURS).zip(&widths).enumerate() {
        out.push_str(&format!(
            r#"<rect x="{x:.1}" y="0" width="{w:.1}" height="18" fill="{colour}"/><text data-colours="own" x="{:.1}" y="13" font-size="11" text-anchor="middle" fill="{}">{label}</text>"#,
            x + w / 2.0,
            if k >= 4 { "#111" } else { "#fff" },
            label = label.replace('<', "&lt;")
        ));
        x += w;
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {x:.0} 18" width="{x:.0}" height="18" font-family="sans-serif">{out}</svg>"#
    )
}

// ─── plan overlay ────────────────────────────────────────────────────

/// Plain-text symbol of a point of emphasis (fonts without emoji, PDF).
fn kind_letter(k: EmphasisKind) -> &'static str {
    match k {
        EmphasisKind::FireEquipment => "F",
        EmphasisKind::FirstAid => "+",
        EmphasisKind::CallPoint => "!",
        EmphasisKind::ExternallyLitSign => "S",
        EmphasisKind::Exit => "X",
        _ => "•",
    }
}

/// Safety green (ISO 3864-4 / ISO 7010 escape signs).
const SAFETY_GREEN: &str = "#00924a";

/// A polyline moved sideways by `off` (left of its direction for
/// `off > 0`), with mitred corners (limited to 3 × `off`).
fn offset_path(path: &[(f64, f64)], off: f64) -> Vec<(f64, f64)> {
    let normal = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        (len > 1e-9).then(|| (-dy / len, dx / len))
    };
    // drop repeated points first
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(path.len());
    for &p in path {
        if pts
            .last()
            .is_none_or(|q: &(f64, f64)| (q.0 - p.0).hypot(q.1 - p.1) > 1e-6)
        {
            pts.push(p);
        }
    }
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let before = (i > 0).then(|| normal(pts[i - 1], pts[i])).flatten();
            let after = (i + 1 < n).then(|| normal(pts[i], pts[i + 1])).flatten();
            let (nx, ny) = match (before, after) {
                (Some(a), Some(b)) => {
                    let (sx, sy) = (a.0 + b.0, a.1 + b.1);
                    let l = sx.hypot(sy);
                    if l < 1e-6 {
                        a
                    } else {
                        // mitre: along the bisector, 1 / cos(half the turn)
                        let (mx, my) = (sx / l, sy / l);
                        let k = (1.0 / (mx * a.0 + my * a.1).max(1.0 / 3.0)).min(3.0);
                        (mx * k, my * k)
                    }
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => (0.0, 0.0),
            };
            (pts[i].0 + nx * off, pts[i].1 + ny * off)
        })
        .collect()
}

/// SVG of routes, failing points, emergency luminaires and points of
/// emphasis, for a plan drawn at `px = ox + x·s`, `py = oy + y·s`
/// (`emoji: false` for the PDF, whose font has none).
#[allow(clippy::too_many_arguments)]
pub fn overlay(
    res: Option<&EmResult>,
    routes: &[RouteDraft],
    wip: &[(f64, f64)],
    ox: f64,
    oy: f64,
    s: f64,
    emoji: bool,
) -> String {
    let px = |x: f64| ox + x * s;
    let py = |y: f64| oy + y * s;
    let mut out = String::new();
    // escape routes: a safety-green band of the route's width with a
    // dashed centre line
    for r in routes {
        let left = offset_path(&r.path, 0.5 * r.width);
        let right = offset_path(&r.path, -0.5 * r.width);
        if left.len() < 2 {
            continue;
        }
        let ring: Vec<String> = left
            .iter()
            .chain(right.iter().rev())
            .map(|&(x, y)| format!("{:.1},{:.1}", px(x), py(y)))
            .collect();
        let centre: Vec<String> = r
            .path
            .iter()
            .map(|&(x, y)| format!("{:.1},{:.1}", px(x), py(y)))
            .collect();
        out.push_str(&format!(
            r##"<polygon points="{}" fill="{SAFETY_GREEN}" fill-opacity="0.3" stroke="{SAFETY_GREEN}" stroke-opacity="0.85" stroke-width="1" stroke-linejoin="miter"/><polyline points="{}" fill="none" stroke="#14532d" stroke-opacity="0.7" stroke-width="1.2" stroke-dasharray="5,4"/>"##,
            ring.join(" "),
            centre.join(" ")
        ));
    }
    if let Some(res) = res {
        // where a centre line misses the requirement: red over the band
        for rr in &res.report.routes {
            for w in rr.samples.windows(2) {
                let need = rr.point_min_lx();
                let ok = w[0].2 >= need && w[1].2 >= need;
                if ok {
                    continue;
                }
                out.push_str(&format!(
                    r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#dc2626" stroke-width="3" stroke-linecap="round"/>"##,
                    px(w[0].0),
                    py(w[0].1),
                    px(w[1].0),
                    py(w[1].1),
                ));
            }
            if !rr.pass_centre || !rr.pass_band || !rr.pass_end {
                let (x, y) = if rr.pass_centre {
                    rr.band.at_min
                } else {
                    rr.centre.at_min
                };
                out.push_str(&format!(
                    r##"<circle cx="{:.1}" cy="{:.1}" r="7" fill="none" stroke="#dc2626" stroke-width="2"/>"##,
                    px(x),
                    py(y)
                ));
            }
        }
        // open area points below the minimum
        for a in &res.report.open_areas {
            if !a.required {
                continue;
            }
            for &(x, y, e) in &a.samples {
                if e < a.required_lx {
                    out.push_str(&format!(
                        r##"<circle cx="{:.1}" cy="{:.1}" r="1.6" fill="#dc2626" fill-opacity="0.7"/>"##,
                        px(x),
                        py(y)
                    ));
                }
            }
        }
        // emergency luminaires (C0 direction marked)
        if res.source.which != EmLuminaire::Room {
            for &(x, y, r) in &res.positions {
                let (cx, cy) = (px(x), py(y));
                let a = r.to_radians();
                out.push_str(&format!(
                    r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#15803d" stroke-width="2"/><rect x="{:.1}" y="{:.1}" width="13" height="13" rx="2" fill="#fff" stroke="#15803d" stroke-width="2"/><text x="{:.1}" y="{:.1}" font-size="9" font-weight="700" text-anchor="middle" fill="#15803d">E</text>"##,
                    cx - a.cos() * 12.0,
                    cy - a.sin() * 12.0,
                    cx + a.cos() * 12.0,
                    cy + a.sin() * 12.0,
                    cx - 6.5,
                    cy - 6.5,
                    cx,
                    cy + 3.2
                ));
            }
        } else {
            for &(x, y, _) in &res.positions {
                out.push_str(&format!(
                    r##"<circle cx="{:.1}" cy="{:.1}" r="9" fill="none" stroke="#16a34a" stroke-width="2"/>"##,
                    px(x),
                    py(y)
                ));
            }
        }
        // points of emphasis
        for (k, p) in res.report.points.iter().enumerate() {
            let colour = match p.pass {
                Some(true) => "#16a34a",
                Some(false) => "#dc2626",
                None => "#64748b",
            };
            out.push_str(&format!(
                r##"<circle cx="{:.1}" cy="{:.1}" r="9" fill="#fff" stroke="{colour}" stroke-width="2"/><text x="{:.1}" y="{:.1}" font-size="11" text-anchor="middle">{}</text>"##,
                px(p.x),
                py(p.y),
                px(p.x),
                py(p.y) + 4.0,
                if emoji { kind_icon(p.kind) } else { kind_letter(p.kind) }
            ));
            if let Some(e) = p.vertical_lx {
                // into the room, along the way the equipment faces
                let f = res.facings.get(k).copied().unwrap_or(90.0).to_radians();
                let (lx, ly) = (px(p.x) + f.cos() * 24.0, py(p.y) + f.sin() * 20.0 + 4.0);
                let anchor = if f.cos() > 0.5 {
                    "start"
                } else if f.cos() < -0.5 {
                    "end"
                } else {
                    "middle"
                };
                out.push_str(&format!(
                    r##"<text x="{lx:.1}" y="{ly:.1}" font-size="10" font-weight="600" text-anchor="{anchor}" fill="{colour}" stroke="#fff" stroke-width="3" stroke-linejoin="round" paint-order="stroke">{e:.1} lx</text>"##
                ));
            }
        }
    }
    // the route being drawn
    if !wip.is_empty() {
        let pts: Vec<String> = wip
            .iter()
            .map(|&(x, y)| format!("{:.1},{:.1}", px(x), py(y)))
            .collect();
        out.push_str(&format!(
            r##"<polyline points="{}" fill="none" stroke="#2563eb" stroke-width="3" stroke-dasharray="6,4"/>"##,
            pts.join(" ")
        ));
        for &(x, y) in wip {
            out.push_str(&format!(
                r##"<circle cx="{:.1}" cy="{:.1}" r="4" fill="#2563eb"/>"##,
                px(x),
                py(y)
            ));
        }
    }
    out
}

// ─── results ─────────────────────────────────────────────────────────

pub fn mark(ok: bool) -> &'static str {
    if ok {
        "✓"
    } else {
        "✗"
    }
}

fn ratio(r: f64) -> String {
    if r.is_finite() {
        format!("{r:.1}")
    } else {
        "∞".into()
    }
}

/// The localized words for a band of `share` of the route width.
fn band_label(s: &eulumdat_i18n::ZonalEmergency, share: f64) -> String {
    if (share - 0.5).abs() < 1e-9 {
        s.band_half.clone()
    } else if share >= 1.0 - 1e-9 {
        s.band_full.clone()
    } else {
        fill(&s.band_pct, &[("{pct}", format!("{:.0}", share * 100.0))])
    }
}

/// One localized row of the results table: what, value, required, pass.
pub fn check_row(
    s: &eulumdat_i18n::ZonalEmergency,
    rep: &EmergencyReport,
    limits: &Limits,
    c: &Check,
) -> (String, String, String, Option<bool>) {
    use eulumdat::emergency::{CheckKind as K, Subject};
    let num = |v: f64| format!("{}", (v * 1000.0).round() / 1000.0);
    let band = band_label(s, limits.escape_route.band_share);
    let per_place = limits.places.is_some();
    // the subject's name as the labels put it in
    let route = |i: usize| {
        rep.routes.get(i).map_or(String::new(), |r| {
            let name = fill(&s.route_name, &[("{n}", r.name.clone())]);
            if per_place {
                format!("{name} ({})", place_label_in(s, &limits.id, r.place))
            } else {
                name
            }
        })
    };
    let area = |i: usize| {
        rep.open_areas.get(i).map_or(String::new(), |a| {
            if per_place {
                fill(
                    &s.room_place_name,
                    &[("{place}", place_label_in(s, &limits.id, a.place))],
                )
            } else if limits.anti_panic.applies_above_m2 > 0.0 {
                s.open_name.clone()
            } else {
                s.room_name.clone()
            }
        })
    };
    let subject = match c.subject {
        Subject::Route(i) => route(i),
        Subject::Area(i) => area(i),
        Subject::HighRisk(i) => rep
            .high_risk
            .get(i)
            .map_or(String::new(), |a| a.name.clone()),
        Subject::Point(i) => rep.points.get(i).map_or(String::new(), |p| {
            format!("{} {}", kind_icon(p.kind), kind_label(s, p.kind))
        }),
        Subject::Luminaires => String::new(),
    };
    let after = limits.end_of_duration.as_ref().map_or(0.0, |e| e.after_h);
    let end = |t: &str| {
        fill(
            t,
            &[
                ("{name}", subject.clone()),
                ("{h}", num(after)),
                (
                    "{pct}",
                    format!("{:.0}", rep.settings.end_output_share * 100.0),
                ),
            ],
        )
    };
    let named = |t: &str| fill(t, &[("{name}", subject.clone()), ("{band}", band.clone())]);
    let what = match c.kind {
        K::CentreMin => named(&s.route_centre),
        // EN 1838's "central band"; other profiles name their share
        K::BandMin if !per_place && limits.escape_route.centre_min_lx > 0.0 => named(&s.route_band),
        K::BandMin => named(&s.route_band_min),
        K::RouteAverage => named(&s.route_avg),
        K::RouteRatio if limits.escape_route.ratio_over_band => named(&s.route_ratio_band),
        K::RouteRatio => named(&s.route_ratio),
        K::RouteWidth => named(&s.route_width),
        K::AreaMin => named(&s.area_min_of),
        K::AreaAverage => named(&s.area_avg_of),
        K::AreaRatio | K::HighRiskRatio => named(&s.area_ratio_of),
        K::HighRiskMin => named(&s.area_min_of),
        K::EndAverage => end(&s.end_avg),
        K::EndMin => end(&s.end_min),
        K::Vertical if limits.emphasis_horizontal => {
            fill(&s.point_horizontal, &[("{kind}", subject.clone())])
        }
        K::Vertical => fill(&s.point_vertical, &[("{kind}", subject.clone())]),
        K::Glare => s.glare.clone(),
        K::Ra => s.ra.clone(),
        K::ExitFloor => named(&s.exit_floor),
        K::LuminaireFlux => s.lum_flux_min.clone(),
        K::RouteCount | K::AreaCount => named(&s.count_of),
        K::RouteSpacing => named(&s.route_gap),
        K::AreaFlux => named(&s.area_flux),
        K::AreaSpacing => named(&s.area_spacing),
    };
    let value = match (c.kind, c.value) {
        (_, None) => s.ra_unknown.clone(),
        (K::RouteRatio | K::AreaRatio | K::HighRiskRatio, Some(v)) => ratio(v),
        (K::Glare, Some(v)) => format!("{v:.1} cd"),
        (K::Ra, Some(v)) => format!("{v:.0}"),
        (K::RouteWidth | K::RouteSpacing, Some(v)) => format!("{v:.1} m"),
        (K::RouteCount | K::AreaCount, Some(v)) => format!("{v:.0}"),
        (K::LuminaireFlux, Some(v)) => format!("{v:.0} lm"),
        (K::AreaFlux, Some(v)) => format!("{v:.1} lm/m²"),
        (K::AreaSpacing, Some(v)) => format!("{v:.1}"),
        (_, Some(v)) => format!("{v:.2} lx"),
    };
    let required = match c.kind {
        _ if c.pass.is_none() && c.limit == 0.0 && c.kind != K::Vertical => {
            s.for_information.clone()
        }
        K::AreaMin if c.pass.is_none() => fill(
            &s.not_required_above,
            &[("{a}", num(limits.anti_panic.applies_above_m2))],
        ),
        K::Vertical if c.pass.is_none() => s.no_requirement.clone(),
        K::RouteWidth => fill(&s.route_width_req, &[("{w}", num(c.limit))]),
        K::RouteRatio | K::AreaRatio | K::HighRiskRatio => format!("≤ {}", num(c.limit)),
        K::Glare => format!("≤ {:.0} cd", c.limit),
        K::Ra | K::RouteCount | K::AreaCount => format!("≥ {}", num(c.limit)),
        K::RouteSpacing => format!("≤ {} m", num(c.limit)),
        K::LuminaireFlux => format!("≥ {} lm", num(c.limit)),
        K::AreaFlux => format!("≥ {} lm/m²", num(c.limit)),
        K::AreaSpacing => format!("≤ {}", num(c.limit)),
        _ => format!("≥ {} lx", num(c.limit)),
    };
    (what, value, required, c.pass)
}

// ─── report ──────────────────────────────────────────────────────────

fn typ_text(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('#', "\\#")
        .replace('*', "\\*")
        .replace('_', "\\_")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace('$', "\\$")
        .replace('@', "\\@")
        .replace('<', "\\<")
}

/// A PDF of the emergency lighting alone (Typst source): title with the
/// standard, the room, then `section` ([`typst_section`], its page break
/// dropped).
pub fn report_typst(r: &EmResult, room: &eulumdat::zonal::Room, section: &str) -> String {
    let standard = typ_text(&r.limits.name);
    let mut t = eulumdat::report_style::Head {
        title: "Emergency Lighting Report",
        footer: Some(&format!("Candelabra · emergency lighting · {standard}")),
        footer_centred: true,
        margin: "1.5cm",
        font: Some("Helvetica"),
        ..Default::default()
    }
    .preamble();
    t.push_str(&format!("= Emergency Lighting Report\n=== {standard}\n\n"));
    t.push_str(&format!(
        "*Room:* {:.1} × {:.1} m, {:.1} m high, {:.1} m² floor  |  *Region:* {}\n\n",
        room.length,
        room.width,
        room.height,
        room.area(),
        typ_text(&r.limits.region)
    ));
    t.push_str(
        section
            .trim_start()
            .trim_start_matches("#pagebreak()")
            .trim_start(),
    );
    t
}

/// `"Emergency Lighting (<standard>)"` section of the interior PDF (English
/// like the rest of that report).
pub fn typst_section(
    r: &EmResult,
    plan_svg: &str,
    floor_svg: Option<(&str, &FloorGrid)>,
) -> String {
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let limits = &r.limits;
    let rep = &r.report;
    let mut t = format!(
        "#pagebreak()\n\n== Emergency Lighting ({})\n\n",
        limits.name
    );
    t.push_str(&format!(
        "*Standard:* {} ({}). {}\n\n",
        typ_text(&limits.name),
        typ_text(&limits.region),
        typ_text(&limits.clauses)
    ));
    t.push_str(&format!(
        "*Emergency luminaire:* {}  |  *Luminaires:* {}  |  *Emergency flux:* {:.0} lm  |  *Mounting height:* {:.2} m  |  *Maintenance factor:* {:.2}\n\n",
        typ_text(&r.source.name),
        r.positions.len(),
        r.source.flux,
        r.source.height,
        r.source.mf
    ));
    if let Some(sp) = &r.source.spacing {
        t.push_str(&format!(
            "From the luminaire's photometry at {:.2} m: escape-route spacing up to {:.1} m (along C0), open-area grid up to {:.1} m.\n\n",
            r.source.height, sp.route_spacing_c0_m, sp.open_area_grid_m
        ));
    }
    t.push_str(&format!(
        "#align(center)[#image(bytes(\"{}\"), width: 90%)]\n\n",
        escape(plan_svg)
    ));
    t.push_str("#table(\n  columns: 4,\n  align: (left, right, right, center),\n  [*Check*], [*Value*], [*Required*], [],\n");
    let row = |t: &mut String, what: String, value: String, req: String, ok: Option<bool>| {
        t.push_str(&format!(
            "  [{}], [{}], [{}], [{}],\n",
            typ_text(&what),
            typ_text(&value),
            typ_text(&req),
            match ok {
                Some(true) => "✓",
                Some(false) => "✗",
                None => "",
            }
        ));
    };
    for c in &rep.checks {
        let [what, value, req] = rep.describe(c, limits);
        row(&mut t, what, value, req, c.pass);
    }
    t.push_str(")\n\n");
    t.push_str(&format!(
        "*Result:* {}\n\n",
        if rep.pass() {
            "all requirements met"
        } else {
            "not all requirements met"
        }
    ));
    let route_rule = if limits.escape_route.centre_min_lx > 0.0 {
        format!(
            "the centre line and the {}",
            emergency::band_words(limits.escape_route.band_share)
        )
    } else {
        format!(
            "the {}",
            emergency::band_words(limits.escape_route.band_share)
        )
    };
    let mut notes = limits.notes.join(" ");
    if limits.end_of_duration.is_some() {
        notes.push_str(&format!(
            " Output at the end of the rated duration: {:.0} % of the flux above.",
            rep.settings.end_output_share * 100.0
        ));
    }
    t.push_str(&format!(
        "_Method: direct light only, emergency flux × maintenance factor {:.2}; points every {:.1} m along routes over {}, area grid {:.2} m with a {:.1} m border; equipment at {:.1} m facing into the room. {} Not calculated: {}. Colour rendering of the emergency light: {}._\n\n",
        r.source.mf,
        rep.settings.route_step_m,
        route_rule,
        rep.settings.grid_step_m,
        limits.anti_panic.border_m,
        rep.settings.emphasis_height_m,
        typ_text(&notes),
        typ_text(&limits.not_calculated()),
        match rep.ra_unknown.is_empty() {
            _ if !rep.ra_below_limit.is_empty() => format!("below Ra {}", limits.min_ra),
            true if !r.positions.is_empty() && limits.checks_ra() => format!("Ra ≥ {}", limits.min_ra),
            _ => "not checked or unknown".to_string(),
        }
    ));
    if let Some((svg, g)) = floor_svg {
        let (lo, hi) = g.min_max().unwrap_or((0.0, 0.0));
        let bands: Vec<String> = band_labels(&floor_bands(&r.limits))
            .into_iter()
            .zip(FLOOR_COLOURS)
            .map(|(l, c)| {
                format!(
                    "#box(fill: rgb(\"{c}\"), inset: 3pt)[#text(fill: {}, size: 8pt)[{}]]",
                    if c == "#bddf26" || c == "#fde725" || c == "#44bf70" {
                        "black"
                    } else {
                        "white"
                    },
                    typ_text(&l)
                )
            })
            .collect();
        t.push_str(&format!(
            "=== Floor in emergency mode\n\nNormal lighting off; direct light of the emergency luminaires on the floor, maintenance factor {:.2}: min {:.2} lx, max {:.1} lx.\n\n#align(center)[#image(bytes(\"{}\"), width: 90%)]\n\n#align(center)[{}]\n\n",
            r.source.mf,
            lo,
            hi,
            escape(svg),
            bands.join(" ")
        ));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planned() -> (EmSettings, EmResult, Vec<(f64, f64)>) {
        let mut st = EmSettings::new("en1838");
        st.enabled = true;
        st.routes = vec![RouteDraft {
            path: vec![(1.0, 4.0), (9.0, 4.0)],
            width: 2.0,
            place: PlaceCategory::default(),
        }];
        st.points = vec![PointDraft {
            kind: EmphasisKind::FireEquipment,
            x: 0.1,
            y: 2.0,
            facing: 0.0,
        }];
        let room = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
        let src = source(&st, None, 3.0).expect("the demo optic");
        let result = compute(&st, &src, &room, &[]);
        (st, result, room)
    }

    #[test]
    fn a_languages_standard() {
        for (ui, browser, id) in [
            ("zh", "de-DE", "gb55037"),
            ("zh-CN", "", "gb55037"),
            ("pt-BR", "en-US", "nbr10898"),
            ("ru", "en-GB", "sp52"),
            ("en", "ja", "jp-bsl"),
            ("en", "ja-JP", "jp-bsl"),
            ("en", "en-US", "nfpa101"),
            ("en", "en_US", "nfpa101"),
            ("fr", "fr-CA", "nbcc"),
            ("en", "en-GB", "bs5266"),
            ("en", "en-AU", "as2293"),
            ("en", "en-NZ", "nz-f6"),
            ("en", "en-IN", "nbc-in"),
            ("en", "pt-BR", "nbr10898"),
            ("es", "es-ES", "cte-sua4"),
            ("es", "es-MX", "en1838-2024"),
            ("fr", "fr-FR", "fr-erp"),
            ("de", "de-DE", "en1838-2024"),
            ("en", "", "en1838-2024"),
        ] {
            assert_eq!(standard_for_language(ui, browser), id, "{ui} {browser}");
            assert!(Limits::by_id(id).is_some(), "{id}");
        }
        // a standard that is none: the current European one
        assert_eq!(EmSettings::new("nowhere").standard, "en1838-2024");
        assert_eq!(EmSettings::new("cn").standard, "gb55037");
    }

    #[test]
    fn a_links_keys_come_back() {
        let get = |link: &'static str| {
            move |key: &str| {
                link.split('&')
                    .filter_map(|kv| kv.split_once('='))
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.to_string())
            }
        };
        let mut st = EmSettings::new("en1838-2024");
        // nothing named: nothing changed, and nothing in the link
        st.take_link(get("l=10&w=8"));
        assert_eq!(st, EmSettings::new("en1838-2024"));
        assert_eq!(st.link_query(), None);
        let link = "em=1&eml=room&emstd=gb55037&emoplace=other&empct=25&emh=2.80&emmf=0.70&emr=1.00,1.00;5.00,1.00~1.50~stairs_2.00,2.00;2.00,6.00~2.00&emo=0&emp=cp:3.00,0.10,90_ex:0.10,4.00,0&emmove=room:4~1:2.00:3.00&emview=1&emend=60";
        st.take_link(get(link));
        assert_eq!(st.link_query().as_deref(), Some(link));
        assert_eq!(st.routes.len(), 2);
        assert_eq!(st.routes[0].place, PlaceCategory::StairsOrRefuge);
        assert_eq!(st.points[0].kind, EmphasisKind::CallPoint);
        assert!(st.show && !st.open_area && st.luminaire == EmLuminaire::Room);
        // values out of range are held, a route of one point is none, an
        // unknown standard changes nothing
        let mut st = EmSettings::new("en1838");
        st.take_link(get(
            "em=1&emmf=7&emw=99&empct=0&emr=1,1~2&emstd=nowhere&emflux=-5&emh=0.2",
        ));
        assert_eq!((st.mf, st.width, st.pct), (1.0, 20.0, 1.0));
        assert!(st.routes.is_empty() && st.flux.is_none() && st.height.is_none());
        assert_eq!(st.standard, "en1838");
        for kind in POINT_KINDS {
            assert_eq!(kind_from_key(kind_key(kind)), Some(kind));
        }
    }

    #[test]
    fn the_floor_maps_bands_and_legend() {
        for limits in Limits::all() {
            let bands = floor_bands(&limits);
            assert!(bands.windows(2).all(|w| w[0] < w[1]), "{}", limits.id);
            let labels = band_labels(&bands);
            assert!(labels[0].starts_with("< ") && labels[6].ends_with(" lx"));
            let svg = floor_legend_svg(&bands);
            assert_eq!(svg.matches("<rect").count(), 7, "{}", limits.id);
            assert_eq!(svg.matches("<text").count(), 7);
            assert!(!svg.contains("< "), "text is escaped");
        }
        let (_, result, room) = planned();
        let grid = floor(&result, &room);
        let (least, most) = grid.min_max().unwrap();
        assert!(least >= 0.0 && most > least);
        let map = floor_svg(&grid, &floor_bands(&result.limits), 10.0, 20.0, 30.0);
        assert!(map.starts_with("<g") && map.ends_with("</g>") && map.contains("<rect"));
        assert!(FLOOR_COLOURS.iter().any(|c| map.contains(c)));
    }

    #[test]
    fn the_plans_overlay_and_the_reports_section() {
        let (st, result, room) = planned();
        assert!(!result.positions.is_empty());
        assert_eq!(result.move_key, format!("route:{}", result.positions.len()));
        let drawn = overlay(Some(&result), &st.routes, &[], 0.0, 0.0, 20.0, true);
        // the route's band and centre line, a square per luminaire, the point
        assert!(drawn.contains(SAFETY_GREEN) && drawn.contains("stroke-dasharray=\"5,4\""));
        assert_eq!(drawn.matches(">E</text>").count(), result.positions.len());
        assert!(drawn.contains(kind_icon(EmphasisKind::FireEquipment)));
        // a PDF's font has no emoji
        let plain = overlay(Some(&result), &st.routes, &[], 0.0, 0.0, 20.0, false);
        assert!(!plain.contains(kind_icon(EmphasisKind::FireEquipment)) && plain.contains(">F<"));
        // the route being drawn, before anything is checked
        let drawing = overlay(None, &[], &[(1.0, 1.0), (2.0, 1.0)], 0.0, 0.0, 20.0, true);
        assert!(drawing.contains("#2563eb") && drawing.matches("<circle").count() == 2);

        let grid = floor(&result, &room);
        let section = typst_section(&result, "<svg/>", Some(("<svg/>", &grid)));
        assert!(section.starts_with("#pagebreak()\n\n== Emergency Lighting (EN 1838:2013)"));
        assert!(section.contains("#table(") && section.contains("=== Floor in emergency mode"));
        assert!(section.contains("*Result:*"));
        let room = eulumdat::zonal::Room::new(10.0, 8.0, 3.0, 0.8, 0.0);
        let report = report_typst(&result, &room, &section);
        assert!(report.contains("#show: report.with(") && !report.contains("#pagebreak()"));
        assert!(report.contains("= Emergency Lighting Report") && report.contains("80.0 m² floor"));
        // the rows of the results: what, value, required, the mark
        let locale = eulumdat_i18n::Locale::for_code("en");
        let t = &locale.zonal_designer.emergency;
        for check in &result.report.checks {
            let (what, value, required, ok) = check_row(t, &result.report, &result.limits, check);
            assert!(!what.is_empty() && !value.is_empty() && !required.is_empty());
            assert!(
                !what.contains('{') && !required.contains('{'),
                "{what} | {required}"
            );
            assert_eq!(ok, check.pass);
        }
        // every standard's rows, in every language: no placeholder is left
        // (a point of each kind, values at the end of the duration)
        let mut seen = 0;
        let outline = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
        for limits in Limits::all() {
            let mut st = st.clone();
            st.set_standard(&limits.id);
            st.end_pct = 60.0;
            st.points = POINT_KINDS
                .iter()
                .enumerate()
                .map(|(i, kind)| PointDraft {
                    kind: *kind,
                    x: 0.1,
                    y: 0.5 + i as f64,
                    facing: 0.0,
                })
                .collect();
            let Some(src) = source(&st, None, 3.0) else {
                panic!("{}: the demo optic", limits.id);
            };
            let result = compute(&st, &src, &outline, &[]);
            for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
                let locale = eulumdat_i18n::Locale::for_code(lang);
                let t = &locale.zonal_designer.emergency;
                for check in &result.report.checks {
                    let (what, value, required, _) =
                        check_row(t, &result.report, &result.limits, check);
                    for text in [&what, &value, &required] {
                        assert!(
                            !text.contains('{') && !text.contains('}'),
                            "{} {lang}: {text}",
                            limits.id
                        );
                    }
                    seen += 1;
                }
            }
        }
        assert!(seen > 500, "{seen}");
    }

    #[test]
    fn exits_face_into_the_room() {
        let room = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
        let points = exit_points(&room, &[(10.0, 4.0), (5.0, 0.0), (0.0, 2.0)]);
        assert_eq!(points.len(), 3);
        assert!(points.iter().all(|p| p.kind == EmphasisKind::Exit));
        // east wall: facing west, a hand's width inside
        assert_eq!((points[0].facing, points[0].y), (180.0, 4.0));
        assert!((points[0].x - 9.9).abs() < 1e-9);
        // the wall at y = 0: into the room is +y (90°, the plan's y runs down)
        assert_eq!(points[1].facing, 90.0);
        assert!((points[1].y - 0.1).abs() < 1e-9);
        // west wall: facing east
        assert_eq!(points[2].facing, 0.0);
        assert_eq!(facing_from_walls(&room, 5.0, 7.9).rem_euclid(360.0), 270.0);
    }
}
