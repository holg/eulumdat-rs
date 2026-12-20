//! The Interior designer: a room lit by the zonal cavity method. The room
//! and its surfaces, how many luminaires reach a target (or what a number
//! of them gives), where they hang, the point-by-point illuminance, the
//! cavity section and the table of coefficients; presence sensors,
//! emergency lighting, the observer comparison; a room taken from an IFC
//! model; and what the design is handed on as (a report, the Light scene,
//! an IFC model, a link).
//!
//! One screen made of parts that are screens themselves: the plan
//! ([`InteriorPlan`]), the sensor planning, the emergency planning, the
//! room from an IFC model, the observer comparison. The designer is their
//! host: what they ask of a host it answers itself (in `derive`), so they
//! are the same parts whether a web page hosts them one by one or this
//! screen holds them all.
//!
//! The link is the designer's (`#interior?…`): the room's keys
//! ([`RoomParams`]), `view`, and the parts' keys.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::diagram::SvgTheme;
use eulumdat::scene3d::{
    build_interior_scene, fit_scale, render_scene_svg, CameraPreset, SceneCamera,
};
use eulumdat::zonal::{
    compute_cavity_ratios, LightLossFactor, LlfPreset, PlanFrame, ReflectancePreset, RoomParams,
    RoomPreset, SolveMode, ZonalResult, ZonalSvg,
};
use eulumdat::{Eulumdat, PhotometricCalculations};
use eulumdat_scene::scene::ScenePlan;

use super::emergency_planning::{EmSite, EmergencyPlanning, EmergencyResults, Part};
use super::floor::{self, FloorPart};
use super::ifc_room::{self, IfcRoom, IfcRoomChoice};
use super::interior_observer::InteriorObserver;
use super::interior_plan::{self, InteriorPlan, Mark};
use super::room_products::{self, RoomProducts};
use super::sensor_planning::{self, SensorPlanResults, SensorPlanning, Site};
use super::sensors::add_demo_sensors;
use crate::app::Luminaire;
use crate::emergency_plan::{self, EmLuminaire, EmSettings, EmTool};
use crate::interior_design::{DesignEmergency, DesignSensors, InteriorDesign};
use crate::sensor_plan::{motion_for_preset, space_for_preset, Moves, Settings};
use crate::sensors::SensorEntry;
use crate::ui::node::Claims;
use crate::ui::{
    fill, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, PointerPhase, Resource, Row, Screen,
    Tone, Ui,
};
use crate::weighting::SpectrumOrigin;
use crate::workplane_weighting::{self, AtWorkplane, Weigh};

/// What the screen asks its host to do.
pub mod intent {
    /// Show the design in the Light scene: the host takes
    /// [`super::InteriorDesigner::scene_plan`] (capability
    /// [`super::CAP_LIGHT_SCENE`]).
    pub const OPEN_LIGHT_SCENE: &str = "open_light_scene";
    /// A room's own luminaire (from a building model) is to be the
    /// luminaire in work: `{"name", "text"}` (an LDT). Hosted only; by
    /// itself the screen makes it the app's.
    pub const OPEN_LUMINAIRE: &str = "open_luminaire";
    /// Copy the page's link (hosted: the host knows its address).
    pub const COPY_LINK: &str = "copy_link";
    /// Add the demo sensors to the host's list (hosted only).
    pub const LOAD_DEMO_SENSORS: &str = "load_demo_sensors";
}

/// The shell can show a design in the Light scene.
pub const CAP_LIGHT_SCENE: &str = "light_scene";

/// The size of the 3D room's picture.
const ROOM_3D: (f64, f64) = (600.0, 450.0);

/// What the panel under the plan shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Heatmap,
    Table,
    Room3d,
    Section,
    Cu,
}

impl View {
    pub const ALL: [View; 5] = [
        View::Heatmap,
        View::Table,
        View::Room3d,
        View::Section,
        View::Cu,
    ];

    /// The view's key in the link (`view=`).
    pub fn id(self) -> &'static str {
        match self {
            View::Heatmap => "heatmap",
            View::Table => "table",
            View::Room3d => "3d",
            View::Section => "section",
            View::Cu => "cu",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.id() == id)
    }

    /// The point-by-point grid is what it shows.
    fn point_by_point(self) -> bool {
        matches!(self, View::Heatmap | View::Table | View::Room3d)
    }
}

/// What the luminaire box tells of the luminaire.
#[derive(Clone, Debug, Default, PartialEq)]
struct LuminaireFacts {
    name: String,
    flux: f64,
    watts: f64,
    dff: f64,
    /// Flux in six zones of 30° (% of the output), from nadir upwards.
    zones: [f64; 6],
    ies_type: String,
    throw: String,
    cutoff: String,
    bug: String,
    lz: String,
}

impl LuminaireFacts {
    fn of(ldt: &Eulumdat) -> Self {
        let zones = PhotometricCalculations::zonal_lumens_30deg(ldt);
        let class = eulumdat::iesna_classify(ldt);
        let bug = eulumdat::BugRating::from_eulumdat(ldt);
        Self {
            name: ldt.luminaire_name.clone(),
            flux: ldt.luminous_flux(),
            watts: ldt.wattage(),
            dff: ldt.downward_flux_fraction,
            zones: [
                zones.zone_0_30,
                zones.zone_30_60,
                zones.zone_60_90,
                zones.zone_90_120,
                zones.zone_120_150,
                zones.zone_150_180,
            ],
            ies_type: format!(
                "{}{}",
                class.lateral_type,
                if class.applicability == eulumdat::IesnaApplicability::Applicable {
                    ""
                } else {
                    " *"
                }
            ),
            throw: class.longitudinal.to_string(),
            cutoff: class.cutoff.to_string(),
            lz: bug
                .most_restrictive_zone()
                .map_or("None".to_string(), |z| z.to_string()),
            bug: bug.to_string(),
        }
    }

    /// The zones as bars: downward ones blue, upward ones amber.
    fn zones_svg(&self) -> String {
        const NAMES: [&str; 6] = [
            "0–30°",
            "30–60°",
            "60–90°",
            "90–120°",
            "120–150°",
            "150–180°",
        ];
        let mut out = String::new();
        for (i, (share, name)) in self.zones.iter().zip(NAMES).enumerate() {
            let y = 4.0 + i as f64 * 16.0;
            let colour = if i < 3 { "#3b82f6" } else { "#f59e0b" };
            out.push_str(&format!(
                r##"<text x="0" y="{:.0}" font-size="10" fill="currentColor" opacity="0.75">{name}</text><rect x="62" y="{y:.0}" width="110" height="9" rx="3" fill="currentColor" opacity="0.12"/><rect x="62" y="{y:.0}" width="{:.1}" height="9" rx="3" fill="{colour}"/><text x="218" y="{:.0}" font-size="10" text-anchor="end" fill="currentColor">{share:.1}%</text>"##,
                y + 8.5,
                share.clamp(0.0, 100.0) * 1.1,
                y + 8.5
            ));
        }
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 220 100" width="220" height="100" font-family="sans-serif">{out}</svg>"#
        )
    }
}

/// What was made, and what for.
#[derive(Clone, Default)]
struct Computed {
    /// The luminaire the facts are of (its address), and the facts.
    facts_of: usize,
    facts: Option<Arc<LuminaireFacts>>,
    /// Counts the designs (a key of the pictures).
    design_of: usize,
    rev: u64,
}

/// What the designer shows: one room, or a whole floor of rooms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Room,
    Floor,
}

/// The Interior designer.
#[derive(Clone)]
pub struct InteriorDesigner {
    /// A host brings the luminaire and the sensors, and does what a host
    /// does (the Light scene, the link's place).
    pub hosted: bool,
    pub mode: Mode,
    /// The floor (made when it is first shown).
    pub floor: FloorPart,
    /// The room of the floor in work: what changes here goes into it.
    pub editing: Option<String>,
    /// The plan; its `params` are the room and its link.
    pub plan: InteriorPlan,
    /// The loss factors (the preset's until a slider was moved).
    pub lld: f64,
    pub ldd: f64,
    pub bf: f64,
    pub rsdd: f64,
    pub view: View,
    /// The heatmap prints its values.
    pub show_values: bool,
    /// The 3D room: cavity lines, light cones, the camera.
    pub cavities: bool,
    pub cones: bool,
    pub camera: CameraPreset,
    pub azimuth: f64,
    pub elevation: f64,
    grab: Option<([f64; 2], f64, f64)>,
    /// The outline tool: on, and the corners so far (m).
    pub drawing: bool,
    pub wip: Vec<(f64, f64)>,
    pub sensors: SensorPlanning,
    sensor_results: SensorPlanResults,
    pub emergency: EmergencyPlanning,
    emergency_results: EmergencyResults,
    emergency_legend: EmergencyResults,
    pub ifc: IfcRoom,
    /// Luminaires of the product database for this room.
    pub products: RoomProducts,
    pub observer: InteriorObserver,
    /// The weighting curve the workplane's light is weighed with (asked
    /// for from the spectral weighting, or by a link's `wplane`).
    pub weigh: Option<Weigh>,
    /// What it gives for the design (an estimate).
    weighed: Option<AtWorkplane>,
    report_busy: bool,
    report_failed: bool,
    computed: Computed,
}

/// The point of a closed outline nearest to (x, y).
fn nearest_on_outline(poly: &[(f64, f64)], x: f64, y: f64) -> (f64, f64) {
    let n = poly.len();
    let mut best = (f64::INFINITY, (x, y));
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t =
            (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
        let q = (a.0 + t * dx, a.1 + t * dy);
        let d = (q.0 - x).hypot(q.1 - y);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

impl InteriorDesigner {
    /// The designer in the state of a link (`get` reads a key).
    pub fn from_link(env: &Env, link: &LinkPairs, hosted: bool) -> Self {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let query: Vec<String> = link.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut params = RoomParams::from_query(&query.join("&"));
        // (the parts keep their own keys)
        params.rest.clear();
        let llf = params.llf();
        let mut sensors = Settings::indoor(params.preset);
        sensors.take_link(get);
        let mut emergency = EmSettings::new(emergency_plan::standard_for_language(
            &env.lang,
            env.stored("region").unwrap_or(&env.lang),
        ));
        emergency.take_link(get);
        let mut observer = InteriorObserver::hosted();
        observer.take_settings(link);
        // the view: the 3D room unless the link asks for another
        let view = get("view")
            .and_then(|v| View::from_id(&v))
            .unwrap_or(View::Room3d);
        let camera = CameraPreset::FrontRight.to_camera(1.0, 1.0, 1.0);
        let mut plan = InteriorPlan::hosted();
        plan.params = params;
        // `floor=1`: the whole floor; `floor=<id>`: that floor of the project
        let floor_key = get("floor").filter(|v| v != "0");
        let mode = if floor_key.is_some() {
            Mode::Floor
        } else {
            Mode::Room
        };
        Self {
            hosted,
            mode,
            floor: FloorPart::wanting(floor_key.filter(|v| v != "1")),
            editing: None,
            plan,
            lld: llf.lld,
            ldd: llf.ldd,
            bf: llf.ballast_factor,
            rsdd: llf.rsdd,
            view,
            show_values: false,
            cavities: false,
            cones: true,
            camera: CameraPreset::FrontRight,
            azimuth: camera.azimuth,
            elevation: camera.elevation,
            grab: None,
            drawing: false,
            wip: Vec::new(),
            sensors: SensorPlanning::hosted(sensors),
            sensor_results: SensorPlanResults::default(),
            emergency: EmergencyPlanning::hosted(emergency),
            emergency_results: EmergencyResults::default(),
            emergency_legend: EmergencyResults {
                part: Part::Legend,
                ..EmergencyResults::default()
            },
            ifc: IfcRoom::hosted(),
            products: RoomProducts::hosted(),
            observer,
            weigh: link
                .iter()
                .find(|(k, _)| k == workplane_weighting::LINK_KEY)
                .and_then(|(_, token)| Weigh::of_token(env, token)),
            weighed: None,
            report_busy: false,
            report_failed: false,
            computed: Computed::default(),
        }
    }

    /// A design kept while its page was away, shown again: what was under
    /// way then (a report, a file being read) is not waited for.
    pub fn resumed(mut self) -> Self {
        self.report_busy = false;
        self.report_failed = false;
        self.grab = None;
        self.ifc = self.ifc.resumed();
        self.floor = self.floor.resumed();
        self
    }

    /// Show a floor of the project in use (`None`: its newest), read again
    /// from the project.
    pub fn open_floor(&mut self, id: Option<String>) {
        self.mode = Mode::Floor;
        self.editing = None;
        self.floor = FloorPart::wanting(id.filter(|id| id != "1"));
    }

    /// The room and its link's keys.
    pub fn params(&self) -> &RoomParams {
        &self.plan.params
    }

    /// The design as it stands (`None` without a luminaire).
    pub fn result(&self) -> Option<&ZonalResult> {
        self.plan.result()
    }

    /// The loss factors in use.
    pub fn llf(&self) -> LightLossFactor {
        LightLossFactor::new(self.lld, self.ldd, self.bf, self.rsdd)
    }

    /// The link's query (`preset=…&l=…`, without `#interior?`): the room,
    /// the view, the parts' keys.
    pub fn query(&self) -> String {
        let mut params = self.plan.params.clone();
        let mut rest = vec![("view".to_string(), self.view.id().to_string())];
        let mut add = |query: Option<String>| {
            for pair in query.unwrap_or_default().split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    rest.push((k.to_string(), v.to_string()));
                }
            }
        };
        add(self.sensors.link_query());
        add(self.emergency.link_query());
        rest.extend(self.observer.setting_pairs());
        // (a curve of the user's own with a name a link cannot carry
        // plainly stays out of it)
        if let Some(weigh) = self
            .weigh
            .as_ref()
            .filter(|w| !w.token.contains(['&', '=', '#', '%', ' ']))
        {
            rest.push((
                workplane_weighting::LINK_KEY.to_string(),
                weigh.token.clone(),
            ));
        }
        params.rest = rest;
        params.to_query()
    }

    /// The design, to hand on: with what the parts made of it.
    fn with_design<R>(
        &self,
        words: Option<&eulumdat_i18n::UiObserver>,
        run: impl FnOnce(&InteriorDesign<'_>) -> R,
    ) -> Option<R> {
        let (ldt, result, cu) = (
            self.plan.ldt.as_ref()?,
            self.plan.result()?,
            self.plan.cu()?,
        );
        let room = self.plan.params.room();
        let llf = self.llf();
        let energy = self.sensors.energy();
        Some(run(&InteriorDesign {
            name: self.plan.params.preset.label(),
            ldt,
            room: &room,
            reflectances: &self.plan.params.reflectances,
            llf: &llf,
            result,
            cu,
            units: self.plan.units,
            sensors: self.sensors.plan().map(|plan| DesignSensors {
                plan,
                energy: energy.as_ref(),
                show_all: self.sensors.s.show_all,
            }),
            emergency: self.emergency.result().map(|result| DesignEmergency {
                result,
                settings: &self.emergency.s,
            }),
            observer: self
                .observer
                .comparison()
                .filter(|_| self.observer.include)
                .zip(words),
            weighting: self.weighed.as_ref(),
        }))
    }

    /// The design as the Light scene shows it (what a host takes on
    /// [`intent::OPEN_LIGHT_SCENE`]).
    pub fn scene_plan(&self) -> Option<ScenePlan> {
        self.with_design(None, |design| design.scene_plan())
    }

    /// Another kind of room: its size, its target, what its sensors are
    /// planned for.
    fn set_preset(&mut self, preset: RoomPreset) {
        let room = preset.to_room();
        let p = &mut self.plan.params;
        p.preset = preset;
        p.shape = None;
        p.fixed = None;
        p.length = room.length;
        p.width = room.width;
        p.height = room.height;
        p.workplane = room.workplane_height;
        p.suspension = room.suspension_length;
        p.target = preset.target_lux();
        self.sensors.s.space = space_for_preset(preset);
        self.sensors.s.motion = motion_for_preset(preset);
    }

    /// A room of a building model becomes the room in work.
    fn take_room(&mut self, choice: IfcRoomChoice, cx: &mut Cx<'_, Self>) {
        let room = &choice.plan;
        let (l, w) = (room.length.max(0.5), room.width.max(0.5));
        let p = &mut self.plan.params;
        p.length = l;
        p.width = w;
        p.height = room.height.max(2.0);
        // an axis-aligned rectangle needs no outline
        let rect = room.outline.len() == 4
            && room.outline.iter().all(|&(x, y)| {
                (x.abs() < 0.02 || (x - room.length).abs() < 0.02)
                    && (y.abs() < 0.02 || (y - room.width).abs() < 0.02)
            });
        p.shape = (!rect).then(|| room.outline.iter().map(|&(x, y)| (x / l, y / w)).collect());
        p.moves = None;
        if choice.luminaires {
            // the normal luminaires (emergency ones are the emergency
            // planning's own business)
            let normal: Vec<_> = room.luminaires.iter().filter(|m| !m.emergency).collect();
            p.fixed = Some(normal.iter().map(|m| (m.x, m.y)).collect());
            // mounting height = the median luminaire height
            let mut z: Vec<f64> = normal.iter().map(|m| m.z).collect();
            z.sort_by(f64::total_cmp);
            if let Some(&mid) = z.get(z.len() / 2) {
                p.suspension = (room.height - mid).max(0.0);
            }
        } else {
            p.fixed = None;
        }
        if choice.exits {
            // each exit on the room's edge, a hand's width inside, facing in
            let doors: Vec<(f64, f64)> = room
                .doors
                .iter()
                .filter(|d| d.exit)
                .map(|d| nearest_on_outline(&room.outline, d.x, d.y))
                .collect();
            self.emergency.s.points = emergency_plan::exit_points(&room.outline, &doors);
        }
        if let Some((name, text)) = choice.photometry {
            if self.hosted {
                cx.intent_with(
                    intent::OPEN_LUMINAIRE,
                    serde_json::json!({ "name": name, "text": text }),
                );
            } else if let Ok(ldt) = Eulumdat::parse(&text) {
                cx.env.app.set_luminaire(Luminaire::from_ldt(name, ldt));
            }
        }
    }

    /// A tap on the plan while a tool is on (room metres; `px_per_m`:
    /// pixels per metre on the screen): the emergency planning's tools
    /// first, then the room's outline.
    fn plan_tap(&mut self, x: f64, y: f64, px_per_m: f64) {
        if self.emergency.tap(x, y) || !self.drawing {
            return;
        }
        // each tap adds a corner (10 cm grid, straight to the previous
        // corner and to the bounds when close); the first corner closes it
        let p = &mut self.plan.params;
        let (l, w) = (p.length, p.width);
        let (x, y) = (x.clamp(0.0, l), y.clamp(0.0, w));
        let snap = |v: f64, max: f64| {
            let v = (v.clamp(0.0, max) * 10.0).round() / 10.0;
            if v < 0.3 {
                0.0
            } else if max - v < 0.3 {
                max
            } else {
                v
            }
        };
        let (mut px, mut py) = (snap(x, l), snap(y, w));
        if let Some(&(lx, ly)) = self.wip.last() {
            if (px - lx).abs() < 0.3 {
                px = lx;
            }
            if (py - ly).abs() < 0.3 {
                py = ly;
            }
        }
        if self.wip.len() >= 3 {
            let (fx, fy) = self.wip[0];
            if (x - fx).hypot(y - fy) < (14.0 / px_per_m.max(1e-6)).max(0.3) {
                // closed: the outline's own bounds become the room
                let (x0, x1) = self
                    .wip
                    .iter()
                    .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
                let (y0, y1) = self
                    .wip
                    .iter()
                    .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
                let (bw, bd) = ((x1 - x0).max(0.5), (y1 - y0).max(0.5));
                p.shape = Some(
                    self.wip
                        .iter()
                        .map(|&(px, py)| ((px - x0) / bw, (py - y0) / bd))
                        .collect(),
                );
                p.length = bw;
                p.width = bd;
                self.wip.clear();
                self.drawing = false;
                return;
            }
        }
        self.wip.push((px, py));
    }

    /// What a part asked of its host.
    fn answer(&mut self, name: &str, arg: &serde_json::Value, cx: &mut Cx<'_, Self>) {
        let num = |key: &str| arg.get(key).and_then(|v| v.as_f64());
        match name {
            interior_plan::intent::TAP => {
                if let (Some(x), Some(y)) = (num("x"), num("y")) {
                    self.plan_tap(x, y, num("px_per_m").unwrap_or(1.0));
                }
            }
            // the second tap of a double tap ends an escape route
            interior_plan::intent::DOUBLE_TAP => self.emergency.double_tap(),
            // a sensor or an emergency luminaire was dragged
            interior_plan::intent::MOVE_MARK => {
                let (Some(x), Some(y), Some(i)) = (num("x"), num("y"), num("index")) else {
                    return;
                };
                match arg.get("kind").and_then(|k| k.as_str()) {
                    Some(interior_plan::SENSORS) => self.sensors.moved(i as usize, x, y),
                    Some(interior_plan::EMERGENCY) => self.emergency.moved(i as usize, x, y),
                    _ => {}
                }
            }
            interior_plan::intent::RESET_MARKS => {
                self.sensors.s.moves = Moves::default();
                self.emergency.s.moves = Moves::default();
            }
            ifc_room::intent::TAKE_ROOM => {
                if let Some(choice) = self.ifc.choice() {
                    self.take_room(choice, cx);
                }
            }
            sensor_planning::intent::LOAD_DEMO_SENSORS => {
                if self.hosted {
                    cx.intent(intent::LOAD_DEMO_SENSORS);
                } else {
                    add_demo_sensors(&cx.env.app);
                }
            }
            floor::intent::DESIGN_ROOM => {
                if let Some(id) = arg.get("room").and_then(|v| v.as_str()) {
                    self.design_room(id, cx);
                }
            }
            _ => {}
        }
    }

    /// A room of the floor in the designer: its design (the room's link),
    /// its luminaire the app's; what changes goes back into the floor.
    fn design_room(&mut self, id: &str, cx: &mut Cx<'_, Self>) {
        let Some(room) = self.floor.room(id).cloned() else {
            return;
        };
        if let Some(item) = &room.luminaire {
            // (a luminaire gone from the project: the one in work stays)
            let _ = cx.env.app.open_item(item);
        }
        let mut next = Self::from_link(cx.env, &crate::links::pairs(&room.design), self.hosted);
        next.mode = Mode::Floor;
        next.editing = Some(id.to_string());
        next.floor = std::mem::take(&mut self.floor);
        *self = next;
    }

    /// One room or the whole floor; while a room of the floor is in work,
    /// the way back to the floor.
    fn mode_bar(&self, ui: &mut Ui<'_, Self>) {
        let f = &ui.locale().zonal_designer.floor;
        match &self.editing {
            Some(id) => {
                let room = self
                    .floor
                    .room(id)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                let back = fill(
                    &f.back_to_floor,
                    &[("{name}", self.floor.floor.name.clone())],
                );
                ui.row(|ui| {
                    ui.button("floor_back", back)
                        .hook("floor-back")
                        .on_press(|m, _| {
                            m.editing = None;
                            m.mode = Mode::Floor;
                        });
                    ui.hint(fill(&f.designing, &[("{room}", room)]))
                        .id("designing");
                })
                .wrap()
                .id("modes");
            }
            None => {
                ui.choice(
                    "modes",
                    "",
                    if self.mode == Mode::Floor {
                        "floor"
                    } else {
                        "room"
                    },
                    vec![
                        Opt::new("room", &f.mode_room),
                        Opt::new("floor", &f.mode_floor),
                    ],
                )
                .segmented()
                .hook("interior-modes")
                .on_change(|m, key, _| {
                    m.mode = if key == "floor" {
                        Mode::Floor
                    } else {
                        Mode::Room
                    };
                });
            }
        }
    }

    /// The designer's layers under the plan's luminaires, and what of them
    /// can be dragged.
    fn plan_layers(&mut self) {
        let room = self.plan.params.room();
        let f = PlanFrame::for_room(&room);
        let em = self.emergency.result().cloned();
        let floor = self.emergency.floor().cloned();
        let apart = em
            .as_ref()
            .is_some_and(|er| er.source.which != EmLuminaire::Room);
        let mut layers = String::new();
        if let (Some(grid), Some(er)) = (&floor, &em) {
            // the floor in the emergency light
            layers.push_str(&emergency_plan::floor_svg(
                grid,
                &emergency_plan::floor_bands(&er.limits),
                f.ox,
                f.oy,
                f.scale,
            ));
        }
        let mut marks = Vec::new();
        let mut moved = 0;
        if let Some(plan) = self.sensors.plan() {
            layers.push_str(&plan.overlay(f.ox, f.oy, f.scale, self.sensors.s.show_all));
            marks.extend(
                plan.cov
                    .positions
                    .iter()
                    .enumerate()
                    .map(|(index, s)| Mark {
                        kind: interior_plan::SENSORS.to_string(),
                        index,
                        x: s.x,
                        y: s.y,
                    }),
            );
            moved += plan.moved;
        }
        layers.push_str(&emergency_plan::overlay(
            em.as_deref(),
            &self.emergency.s.routes,
            &self.emergency.s.wip,
            f.ox,
            f.oy,
            f.scale,
            true,
        ));
        if let Some(er) = &em {
            if apart {
                marks.extend(er.positions.iter().enumerate().map(|(index, p)| Mark {
                    kind: interior_plan::EMERGENCY.to_string(),
                    index,
                    x: p.0,
                    y: p.1,
                }));
            }
            moved += er.moved;
        }
        let plan = &mut self.plan;
        if *plan.layers != *layers {
            plan.layers = layers.into();
        }
        plan.marks = marks;
        plan.marks_moved = moved;
        // emergency conditions: the normal luminaires are off (unless they
        // are the emergency lighting)
        plan.luminaires_off = floor.is_some() && apart;
        // a tool takes the taps: an escape route, a point, the outline
        plan.tool = self.emergency.s.tool != EmTool::Off || self.drawing;
        plan.drawing = if self.drawing {
            self.wip.clone()
        } else {
            Vec::new()
        };
    }

    /// The 3D room as a picture.
    fn room_3d(&self) -> String {
        let Some(result) = self.plan.result() else {
            return String::new();
        };
        let room = self.plan.params.room();
        let reflectances = &self.plan.params.reflectances;
        let cavity = compute_cavity_ratios(&room, reflectances);
        let faces = build_interior_scene(
            &room,
            &result.layout,
            reflectances,
            &cavity,
            result.ppb.as_ref(),
            self.cavities,
            self.cones,
        );
        let (w, h) = ROOM_3D;
        let camera = SceneCamera {
            azimuth: self.azimuth,
            elevation: self.elevation,
            scale: 1.0,
            center: (w / 2.0, h / 2.0),
        };
        let scale = fit_scale(room.length, room.width, room.height, w, h, &camera);
        render_scene_svg(&faces, &SceneCamera { scale, ..camera }, w, h, "#f8f9fa")
    }
}

impl Screen for InteriorDesigner {
    const ROUTE: &'static str = "interior";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(env, link, false)
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        // what the parts asked of their host (the designer is the host)
        for (name, arg) in cx.take_intents(&[
            interior_plan::intent::TAP,
            interior_plan::intent::DOUBLE_TAP,
            interior_plan::intent::MOVE_MARK,
            interior_plan::intent::RESET_MARKS,
            ifc_room::intent::TAKE_ROOM,
            sensor_planning::intent::LOAD_DEMO_SENSORS,
            floor::intent::DESIGN_ROOM,
        ]) {
            self.answer(&name, &arg, cx);
        }
        // by itself: the app's luminaire, its units, its sensors
        if !self.hosted {
            let (luminaire, units, sensors) = cx.env.app.read(|app| {
                (
                    app.luminaire.as_ref().map(|l| l.ldt.clone()),
                    app.units,
                    app.sensors.clone(),
                )
            });
            let same = match (&self.plan.ldt, &luminaire) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            if !same {
                self.plan.ldt = luminaire;
            }
            self.plan.units = units;
            if self.sensors.sensors != sensors {
                self.sensors.sensors = sensors;
            }
            if self.sensors.s.wants_demo() && !self.sensors.sensors.iter().any(SensorEntry::is_demo)
            {
                add_demo_sensors(&cx.env.app);
                self.sensors.sensors = cx.env.app.read(|app| app.sensors.clone());
            }
        }
        // the design: the plan makes it, with the grid a view asks for
        self.plan.point_by_point = self.view.point_by_point();
        // (factors of one's own stay in the link as the maintenance factor)
        let llf = self.llf();
        self.plan.params.set_llf(&llf);
        self.plan.llf = Some(llf);
        cx.with_part(|m: &mut Self| &mut m.plan, |sub| self.plan.derive(sub));
        let result = self.plan.result_shared();
        let design_of = result.as_ref().map_or(0, |r| Arc::as_ptr(r) as usize);
        if design_of != self.computed.design_of {
            self.computed.design_of = design_of;
            self.computed.rev += 1;
        }
        let p = &self.plan.params;
        let room = p.room();
        let positions = Arc::new(
            result
                .as_ref()
                .map_or_else(Vec::new, |r| r.layout.positions()),
        );
        // the sensors: where they are planned, and what the plan shows
        let watts = self.plan.ldt.as_ref().map_or(0.0, |l| l.wattage());
        self.sensors.site = result.as_ref().map(|r| Site {
            length: p.length,
            width: p.width,
            mount: p.height,
            workplane: p.workplane,
            outline: p.shape_m().map(Arc::new),
            luminaires: positions.clone(),
            power_w: watts * r.layout.count as f64,
        });
        cx.with_part(
            |m: &mut Self| &mut m.sensors,
            |sub| self.sensors.derive(sub),
        );
        self.sensor_results = SensorPlanResults {
            plan: self.sensors.plan().cloned(),
            energy: self.sensors.energy(),
            show_all: self.sensors.s.show_all,
            outdoor: false,
        };
        // the emergency lighting in the same room
        let outline = Arc::new(p.shape_m().unwrap_or_else(|| {
            vec![
                (0.0, 0.0),
                (p.length, 0.0),
                (p.length, p.width),
                (0.0, p.width),
            ]
        }));
        let site = EmSite {
            length: p.length,
            width: p.width,
            height: p.height,
            outline,
            luminaires: positions,
        };
        if self.emergency.site.as_ref() != Some(&site) {
            self.emergency.site = Some(site);
        }
        let same = match (&self.emergency.loaded, &self.plan.ldt) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.emergency.loaded = self.plan.ldt.clone();
        }
        cx.with_part(
            |m: &mut Self| &mut m.emergency,
            |sub| self.emergency.derive(sub),
        );
        let em = self.emergency.result().cloned();
        self.emergency_results.result = em.clone();
        self.emergency_legend.result = em;
        self.emergency_legend.floor = self.emergency.floor().and_then(|grid| grid.min_max());
        // the plan again, with the parts' layers and marks on it
        self.plan_layers();
        cx.with_part(|m: &mut Self| &mut m.plan, |sub| self.plan.derive(sub));
        // the room of a building model
        cx.with_part(|m: &mut Self| &mut m.ifc, |sub| self.ifc.derive(sub));
        // the room the product database is asked about
        {
            let p = &self.plan.params;
            self.products.show(room_products::Asked {
                length: p.length,
                width: p.width,
                height: p.height,
                workplane: p.workplane,
                target: p.target,
                maintenance: self.llf().total(),
                room_type: room_products::room_type(p.preset),
            });
        }
        // the observer comparison of the design
        if let (Some(ldt), Some(result)) = (self.plan.ldt.clone(), result) {
            self.observer.show(ldt, room, result);
        }
        cx.with_part(
            |m: &mut Self| &mut m.observer,
            |sub| self.observer.derive(sub),
        );
        // a weighting at the workplane: the curve the spectral weighting
        // handed over, the app's luminaire's spectrum, the design's light
        if cx.env.app.read(|app| app.weigh_at_workplane.is_some()) {
            self.weigh = cx.env.app.update(|app| app.weigh_at_workplane.take());
        }
        self.weighed = match (
            &self.weigh,
            cx.env.app.read(|app| app.luminaire.clone()),
            self.plan.ldt.as_ref(),
            self.plan.result(),
        ) {
            (Some(weigh), Some(l), Some(ldt), Some(r)) => {
                AtWorkplane::of_design(&l.doc, ldt, &self.plan.params.room(), r, &weigh.curve)
            }
            _ => None,
        };
        // what the luminaire box tells
        let of = self
            .plan
            .ldt
            .as_ref()
            .map_or(0, |l| Arc::as_ptr(l) as usize);
        if of != self.computed.facts_of {
            self.computed.facts = self
                .plan
                .ldt
                .as_ref()
                .map(|l| Arc::new(LuminaireFacts::of(l)));
            self.computed.facts_of = of;
        }
        // the floor: the room in work goes back into it (not while a
        // slider is still moving: the floor computes its rooms again)
        if self.mode == Mode::Floor && !cx.live() {
            if let Some(id) = self.editing.clone() {
                let query = self.query();
                self.floor.room_designed(&id, &query);
            }
            cx.with_part(|m: &mut Self| &mut m.floor, |sub| self.floor.derive(sub));
        }
    }

    fn link(&self) -> LinkPairs {
        if self.mode == Mode::Floor && self.editing.is_none() {
            return vec![("floor".into(), "1".into())];
        }
        self.query()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        // a plan of the floor (or the text recognition's files), else a
        // building model's file for the room
        if self.mode == Mode::Floor && self.editing.is_none() {
            cx.with_part(
                |m: &mut Self| &mut m.floor,
                |sub| self.floor.bytes(name, bytes, sub),
            );
            return;
        }
        if RoomProducts::takes(name) {
            cx.with_part(
                |m: &mut Self| &mut m.products,
                |sub| self.products.bytes(name, bytes, sub),
            );
            return;
        }
        cx.with_part(
            |m: &mut Self| &mut m.ifc,
            |sub| self.ifc.bytes(name, bytes, sub),
        );
    }

    fn data(&mut self, name: &str, data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        if name == "report" {
            self.report_busy = false;
            self.report_failed = data["ok"].as_bool() != Some(true);
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let z = &env.locale.zonal_designer;
        if !self.hosted {
            ui.screen().title(&z.title);
        }
        self.mode_bar(ui);
        if self.mode == Mode::Floor && self.editing.is_none() {
            ui.scope(
                "f",
                |m: &Self| &m.floor,
                |m: &mut Self| &mut m.floor,
                |ui| self.floor.view(ui),
            );
            return;
        }
        self.toolbar(ui);
        if self.plan.ldt.is_none() {
            ui.notice("no_luminaire", &env.locale.goniosim.select_luminaire)
                .tone(Tone::Warning);
        }
        ui.split(|ui| self.sidebar(ui), |ui| self.main(ui));
    }
}

/// A label without its colon ("Length:" names a control here, where the
/// control shows its own value).
fn plain(text: &str) -> String {
    text.trim_end_matches(':').trim_end().to_string()
}

impl InteriorDesigner {
    /// The room: what it is, its size, what is solved for, its surfaces,
    /// and which view shows.
    fn toolbar(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (d, z) = (&env.locale.designer, &env.locale.zonal_designer);
        let polygon = &env.locale.area_designer.polygon;
        let p = &self.plan.params;
        ui.group("room", |ui| {
            ui.grid(190.0, |ui| {
                ui.choice(
                    "preset",
                    plain(&z.room),
                    &p.preset.index().to_string(),
                    RoomPreset::all()
                        .iter()
                        .map(|preset| Opt::new(preset.index().to_string(), preset.label()))
                        .collect(),
                )
                .on_change(|m, key, _| {
                    if let Some(preset) = key
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| RoomPreset::all().iter().find(|p| p.index() == i))
                    {
                        m.set_preset(*preset);
                    }
                });
                // the room's outline: draw / cancel / back to the rectangle
                let outline = if self.drawing {
                    format!("{} ({})", polygon.cancel, self.wip.len())
                } else if p.shape.is_some() {
                    format!("▭ {}", polygon.clear)
                } else {
                    format!("✏️ {}", polygon.draw)
                };
                ui.button("outline", outline)
                    .fact(
                        "state",
                        if self.drawing {
                            "drawing"
                        } else if p.shape.is_some() {
                            "shaped"
                        } else {
                            "rectangle"
                        },
                    )
                    .hook("interior-outline")
                    .on_press(|m, _| {
                        if m.drawing {
                            m.drawing = false;
                            m.wip.clear();
                        } else if m.plan.params.shape.is_some() {
                            m.plan.params.shape = None;
                        } else {
                            m.wip.clear();
                            m.drawing = true;
                        }
                    });
                ui.slider("length", plain(&d.length), p.length, 2.0..=50.0)
                    .step(0.5)
                    .unit("m")
                    .live()
                    .on_change(|m, v, _| m.plan.params.length = v.max(2.0));
                ui.slider("width", plain(&d.width), p.width, 2.0..=50.0)
                    .step(0.5)
                    .unit("m")
                    .live()
                    .on_change(|m, v, _| m.plan.params.width = v.max(2.0));
                ui.slider("height", plain(&d.height), p.height, 2.0..=12.0)
                    .step(0.1)
                    .unit("m")
                    .live()
                    .on_change(|m, v, _| m.plan.params.height = v.max(2.0));
                ui.slider("workplane", plain(&z.workplane), p.workplane, 0.0..=1.5)
                    .step(0.05)
                    .unit("m")
                    .live()
                    .on_change(|m, v, _| m.plan.params.workplane = v.max(0.0));
                ui.slider("suspension", plain(&z.suspension), p.suspension, 0.0..=1.5)
                    .step(0.05)
                    .unit("m")
                    .live()
                    .on_change(|m, v, _| m.plan.params.suspension = v.max(0.0));
                ui.choice(
                    "mode",
                    plain(&z.mode.label),
                    match p.mode {
                        SolveMode::TargetToCount => "target",
                        SolveMode::CountToIlluminance => "count",
                        SolveMode::TargetToLpd => "lpd",
                    },
                    vec![
                        Opt::new("target", &z.mode.target_to_count),
                        Opt::new("count", &z.mode.count_to_illuminance),
                        Opt::new("lpd", &z.mode.target_lpd),
                    ],
                )
                .on_change(|m, key, _| {
                    m.plan.params.mode = match key {
                        "count" => SolveMode::CountToIlluminance,
                        "lpd" => SolveMode::TargetToLpd,
                        _ => SolveMode::TargetToCount,
                    };
                });
                match p.mode {
                    SolveMode::TargetToCount => {
                        ui.number("target", plain(&z.target), p.target)
                            .range(10.0..=5000.0)
                            .step(25.0)
                            .decimals(0)
                            .unit("lux")
                            .on_change(|m, v, _| m.plan.params.target = v.max(10.0));
                    }
                    SolveMode::CountToIlluminance => {
                        ui.number("count", plain(&z.count), p.count as f64)
                            .range(1.0..=500.0)
                            .step(1.0)
                            .decimals(0)
                            .on_change(|m, v, _| m.plan.params.count = v.round().max(1.0) as usize);
                    }
                    SolveMode::TargetToLpd => {
                        ui.number("lpd", plain(&z.lpd), p.lpd)
                            .range(1.0..=50.0)
                            .step(0.5)
                            .decimals(1)
                            .unit("W/m²")
                            .on_change(|m, v, _| m.plan.params.lpd = v.max(1.0));
                    }
                }
                let presets = ReflectancePreset::all();
                ui.choice(
                    "reflectances",
                    &z.reflectances.title,
                    &presets
                        .iter()
                        .position(|r| *r == p.reflectance_preset)
                        .unwrap_or(0)
                        .to_string(),
                    presets
                        .iter()
                        .enumerate()
                        .map(|(i, preset)| Opt::new(i.to_string(), preset.label()))
                        .collect(),
                )
                .on_change(|m, key, _| {
                    if let Some(preset) = key
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| ReflectancePreset::all().get(i))
                    {
                        m.plan.params.reflectance_preset = *preset;
                        m.plan.params.reflectances = preset.to_reflectances();
                    }
                });
            })
            .id("controls");
        })
        .hook("interior-room");
        ui.choice(
            "view",
            "",
            self.view.id(),
            vec![
                Opt::new("heatmap", &z.views.heatmap),
                Opt::new("table", "Schedule"),
                Opt::new("3d", &z.views.room_3d),
                Opt::new("section", &z.views.section),
                Opt::new("cu", &z.views.cu_table),
            ],
        )
        .segmented()
        .hook("interior-view")
        .on_change(|m, key, _| {
            if let Some(view) = View::from_id(key) {
                m.view = view;
            }
        });
    }

    /// The sidebar: a room from a building model, the luminaire, the
    /// surfaces and loss factors, the sensors, the emergency lighting, the
    /// 3D view's options, what the design is handed on as.
    fn sidebar(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (d, z) = (&env.locale.designer, &env.locale.zonal_designer);
        ui.scope(
            "i",
            |m: &Self| &m.ifc,
            |m: &mut Self| &mut m.ifc,
            |ui| self.ifc.view(ui),
        );
        ui.scope(
            "rp",
            |m: &Self| &m.products,
            |m: &mut Self| &mut m.products,
            |ui| self.products.view(ui),
        );
        if let Some(fixed) = &self.plan.params.fixed {
            ui.group("fixed", |ui| {
                ui.hint(fill(&z.ifc.fixed_note, &[("{n}", fixed.len().to_string())]))
                    .id("note");
                ui.button("back", &z.ifc.back_to_grid)
                    .on_press(|m, _| m.plan.params.fixed = None);
            })
            .hook("interior-fixed");
        }
        // the luminaire
        ui.section("luminaire", &d.luminaire, |ui| {
            let Some(facts) = &self.computed.facts else {
                return;
            };
            ui.value("name", plain(&z.info.name), &facts.name);
            ui.grid(96.0, |ui| {
                ui.value(
                    "lumens",
                    plain(&z.info.lumens),
                    format!("{:.0} lm", facts.flux),
                );
                ui.value(
                    "power",
                    plain(&z.info.power),
                    format!("{:.1} W", facts.watts),
                );
                ui.value("dff", plain(&z.info.dff), format!("{:.1}%", facts.dff));
                ui.value(
                    "smh",
                    plain(&z.info.smh),
                    self.plan
                        .result()
                        .map_or(String::new(), |r| format!("{:.2}", r.spacing_criterion)),
                );
            })
            .id("numbers");
            let (down, up): (f64, f64) =
                (facts.zones[..3].iter().sum(), facts.zones[3..].iter().sum());
            ui.hint(format!("↓ 0–90°: {down:.1}%   ↑ 90–180°: {up:.1}%"))
                .id("flux");
            ui.svg(
                "zones",
                (220.0, 100.0),
                key_of(&self.computed.facts_of),
                |m, _| {
                    Resource::svg(
                        m.computed
                            .facts
                            .as_ref()
                            .map_or_else(String::new, |f| f.zones_svg()),
                    )
                },
            )
            .height(100.0);
            ui.grid(96.0, |ui| {
                ui.value("ies_type", "IES Type", &facts.ies_type);
                ui.value("throw", "Throw", &facts.throw);
                ui.value("cutoff", "Cutoff", &facts.cutoff);
                ui.value("bug", "BUG", &facts.bug);
                ui.value("lz", "LZ min", &facts.lz);
            })
            .id("classes");
        })
        .hook("interior-luminaire");
        // the surfaces
        let r = &self.plan.params.reflectances;
        ui.section("refl", &z.reflectances.title, |ui| {
            ui.slider(
                "ceiling",
                plain(&z.reflectances.ceiling),
                r.ceiling * 100.0,
                0.0..=100.0,
            )
            .step(5.0)
            .unit("%")
            .live()
            .on_change(|m, v, _| m.plan.params.reflectances.ceiling = v / 100.0);
            ui.slider(
                "wall",
                plain(&z.reflectances.wall),
                r.wall * 100.0,
                0.0..=100.0,
            )
            .step(5.0)
            .unit("%")
            .live()
            .on_change(|m, v, _| m.plan.params.reflectances.wall = v / 100.0);
            ui.slider(
                "floor",
                plain(&z.reflectances.floor),
                r.floor * 100.0,
                0.0..=100.0,
            )
            .step(5.0)
            .unit("%")
            .live()
            .on_change(|m, v, _| m.plan.params.reflectances.floor = v / 100.0);
        });
        // the loss factors
        ui.section("llf", &z.llf.title, |ui| {
            let presets = LlfPreset::all();
            ui.choice(
                "preset",
                &z.llf.preset,
                &presets
                    .iter()
                    .position(|l| *l == self.plan.params.llf_preset)
                    .unwrap_or(0)
                    .to_string(),
                presets
                    .iter()
                    .enumerate()
                    .map(|(i, preset)| Opt::new(i.to_string(), preset.label()))
                    .collect(),
            )
            .on_change(|m, key, _| {
                if let Some(preset) = key
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| LlfPreset::all().get(i))
                {
                    let llf = preset.to_llf();
                    m.plan.params.llf_preset = *preset;
                    (m.lld, m.ldd, m.bf, m.rsdd) = (llf.lld, llf.ldd, llf.ballast_factor, llf.rsdd);
                }
            });
            ui.slider("lld", plain(&z.llf.lld), self.lld * 100.0, 50.0..=100.0)
                .step(1.0)
                .unit("%")
                .live()
                .on_change(|m, v, _| m.lld = v / 100.0);
            ui.slider("ldd", plain(&z.llf.ldd), self.ldd * 100.0, 50.0..=100.0)
                .step(1.0)
                .unit("%")
                .live()
                .on_change(|m, v, _| m.ldd = v / 100.0);
            ui.slider("bf", plain(&z.llf.bf), self.bf * 100.0, 50.0..=100.0)
                .step(1.0)
                .unit("%")
                .live()
                .on_change(|m, v, _| m.bf = v / 100.0);
            ui.value(
                "total",
                plain(&z.llf.total),
                format!("{:.3}", self.lld * self.ldd * self.bf * self.rsdd),
            );
        });
        ui.scope(
            "s",
            |m: &Self| &m.sensors,
            |m: &mut Self| &mut m.sensors,
            |ui| self.sensors.view(ui),
        );
        ui.scope(
            "e",
            |m: &Self| &m.emergency,
            |m: &mut Self| &mut m.emergency,
            |ui| self.emergency.view(ui),
        );
        // the 3D room's options
        if self.view == View::Room3d {
            ui.section("view3d", &z.options_3d, |ui| {
                ui.toggle("cavities", &z.cavity_lines, self.cavities)
                    .on_change(|m, on, _| m.cavities = on);
                ui.toggle("cones", &z.light_cones, self.cones)
                    .on_change(|m, on, _| m.cones = on);
                let presets = CameraPreset::all();
                ui.choice(
                    "camera",
                    &z.camera,
                    &presets
                        .iter()
                        .position(|c| *c == self.camera)
                        .unwrap_or(0)
                        .to_string(),
                    presets
                        .iter()
                        .enumerate()
                        .map(|(i, preset)| Opt::new(i.to_string(), preset.label()))
                        .collect(),
                )
                .on_change(|m, key, _| {
                    if let Some(preset) = key
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| CameraPreset::all().get(i))
                    {
                        let camera = preset.to_camera(1.0, 1.0, 1.0);
                        m.camera = *preset;
                        (m.azimuth, m.elevation) = (camera.azimuth, camera.elevation);
                    }
                });
                ui.hint(format!(
                    "Az: {:.0}°  El: {:.0}°",
                    self.azimuth, self.elevation
                ))
                .id("angles");
            });
        }
        self.exports(ui);
    }

    /// What the design is handed on as.
    fn exports(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (d, z) = (&env.locale.designer, &env.locale.zonal_designer);
        let designed = self.plan.result().is_some();
        ui.section("export", &env.locale.ui.tabs.export, |ui| {
            if env.has(CAP_LIGHT_SCENE) {
                ui.button("scene", &env.locale.ui.light_scene.open_in_light_scene)
                    .help(&env.locale.ui.light_scene.open_in_light_scene_tip)
                    .enabled(designed)
                    .hook("interior-open-scene")
                    .on_press(|_, cx| cx.intent(intent::OPEN_LIGHT_SCENE));
            }
            #[cfg(feature = "ifc-export")]
            {
                ui.resource("ifc", self.computed.rev, |m, env| Resource::Text {
                    mime: "application/x-step".into(),
                    text: m
                        .with_design(Some(&env.locale.ui.observer), |design| design.ifc().1)
                        .unwrap_or_default(),
                });
                let name = format!(
                    "{}.ifc",
                    self.plan
                        .params
                        .preset
                        .label()
                        .chars()
                        .map(|c| if c.is_alphanumeric() {
                            c.to_ascii_lowercase()
                        } else {
                            '_'
                        })
                        .collect::<String>()
                );
                ui.button("ifc", &z.ifc.export_ifc)
                    .help(&z.ifc.export_ifc_tip)
                    .enabled(designed)
                    .on_press(move |_, cx| {
                        cx.effect(Effect::SaveFile {
                            name: name.clone(),
                            mime: "application/x-step".into(),
                            resource: "export/ifc".into(),
                        })
                    });
            }
            ui.button("share", &d.share_link).on_press(|m, cx| {
                if m.hosted {
                    cx.intent(intent::COPY_LINK);
                } else {
                    cx.effect(Effect::CopyText {
                        text: crate::config::get().app_link(&format!("#interior?{}", m.query())),
                    });
                }
                cx.toast(cx.env.locale.designer.copied.clone());
            });
            // the reports (made when they are asked for)
            ui.resource("typst", self.computed.rev, |m, env| {
                Resource::text(
                    m.with_design(Some(&env.locale.ui.observer), |design| design.report())
                        .unwrap_or_default(),
                )
            });
            ui.button(
                "report",
                if self.report_busy {
                    &d.exporting_pdf
                } else {
                    &z.export_pdf
                },
            )
            .enabled(designed && !self.report_busy)
            .primary()
            .hook("interior-report")
            .on_press(|m, cx| {
                m.report_busy = true;
                m.report_failed = false;
                cx.effect(Effect::Report {
                    name: "zonal_design_report.pdf".into(),
                    typst: "export/typst".into(),
                });
            });
            // the emergency lighting alone, for the chosen standard
            if let Some(er) = self.emergency.result() {
                ui.resource("em_typst", self.computed.rev, |m, _| {
                    Resource::text(
                        m.with_design(None, |design| design.emergency_report())
                            .flatten()
                            .map_or_else(String::new, |(_, typst)| typst),
                    )
                });
                let file = format!("emergency_lighting_{}.pdf", er.limits.id);
                ui.button(
                    "em_report",
                    fill(
                        &z.emergency.report_pdf,
                        &[("{std}", er.limits.name.clone())],
                    ),
                )
                .enabled(!self.report_busy)
                .hook("interior-em-report")
                .on_press(move |m, cx| {
                    m.report_busy = true;
                    m.report_failed = false;
                    cx.effect(Effect::Report {
                        name: file.clone(),
                        typst: "export/em_typst".into(),
                    });
                });
            }
            if self.report_failed {
                ui.notice("report_failed", &env.locale.ui.weighting.pdf_failed)
                    .tone(Tone::Warning);
            }
        })
        .hook("interior-export");
    }

    /// The plan with what was planned on it, the results, and the view.
    fn main(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (d, z) = (&env.locale.designer, &env.locale.zonal_designer);
        ui.row(|ui| {
            ui.heading(&d.plan_view).id("plan_title");
            // normal lighting / emergency conditions
            if self.emergency.result().is_some() {
                ui.choice(
                    "conditions",
                    "",
                    if self.emergency.s.show {
                        "emergency"
                    } else {
                        "normal"
                    },
                    vec![
                        Opt::new("normal", &z.emergency.view_normal),
                        Opt::new("emergency", &z.emergency.view_emergency),
                    ],
                )
                .segmented()
                .hook("interior-conditions")
                .on_change(|m, key, _| m.emergency.s.show = key == "emergency");
            }
        })
        .id("plan_head");
        ui.scope(
            "p",
            |m: &Self| &m.plan,
            |m: &mut Self| &mut m.plan,
            |ui| self.plan.view(ui),
        );
        ui.scope(
            "el",
            |m: &Self| &m.emergency_legend,
            |m: &mut Self| &mut m.emergency_legend,
            |ui| self.emergency_legend.view(ui),
        );
        // the room's outline: how to draw it / what it is
        let room = self.plan.params.room();
        if self.drawing {
            ui.hint(&z.sensors.outline_hint).id("outline_hint");
        } else if room.outline.is_some() {
            ui.hint(fill(
                &z.sensors.outline_area,
                &[
                    ("{a}", format!("{:.1}", room.area())),
                    ("{p}", format!("{:.1}", room.perimeter())),
                ],
            ))
            .id("outline_area");
        }
        if let Some(r) = self.plan.result() {
            self.results(ui, r);
        }
        ui.scope(
            "sr",
            |m: &Self| &m.sensor_results,
            |m: &mut Self| &mut m.sensor_results,
            |ui| self.sensor_results.view(ui),
        );
        ui.scope(
            "er",
            |m: &Self| &m.emergency_results,
            |m: &mut Self| &mut m.emergency_results,
            |ui| self.emergency_results.view(ui),
        );
        ui.scope(
            "o",
            |m: &Self| &m.observer,
            |m: &mut Self| &mut m.observer,
            |ui| self.observer.view(ui),
        );
        if let Some(r) = self.plan.result() {
            self.panel(ui, r);
        }
    }

    /// The design in numbers.
    fn results(&self, ui: &mut Ui<'_, Self>, r: &ZonalResult) {
        let env = ui.env();
        let (d, z) = (&env.locale.designer, &env.locale.zonal_designer);
        let moved = r.layout.is_moved();
        let spacing = if moved {
            z.sensors.spacing_moved.clone()
        } else {
            format!(
                "{} {:.2}×{:.2}",
                if r.layout.spacing_ok { "✓" } else { "⚠" },
                r.layout.s_mh_x,
                r.layout.s_mh_y
            )
        };
        let cells = |pairs: Vec<(&str, String)>| -> Vec<String> {
            pairs
                .into_iter()
                .flat_map(|(name, value)| [name.to_string(), value])
                .collect()
        };
        let columns = || {
            (0..6)
                .map(|i| {
                    let column = Column::new(format!("c{i}"), "");
                    if i % 2 == 1 {
                        column.end()
                    } else {
                        column
                    }
                })
                .collect::<Vec<_>>()
        };
        ui.table(
            "results",
            columns(),
            vec![
                Row::new(
                    "design",
                    cells(vec![
                        (
                            z.results.luminaires.as_str(),
                            if moved {
                                format!("{} ({})", r.layout.count, z.sensors.spacing_moved)
                            } else {
                                format!("{} ({}×{})", r.layout.count, r.layout.rows, r.layout.cols)
                            },
                        ),
                        (
                            z.results.achieved.as_str(),
                            format!("{:.0} lux", r.achieved_illuminance),
                        ),
                        (z.results.cu.as_str(), format!("{:.1}%", r.cu * 100.0)),
                    ]),
                ),
                Row::new(
                    "cavity",
                    cells(vec![
                        (z.results.rcr.as_str(), format!("{:.2}", r.cavity.rcr)),
                        (z.results.lpd.as_str(), format!("{:.1} W/m²", r.lpd)),
                        (z.results.spacing.as_str(), spacing),
                    ]),
                )
                .tone(if moved || r.layout.spacing_ok {
                    Tone::Normal
                } else {
                    Tone::Warning
                }),
            ],
        )
        .fact("luminaires", r.layout.count)
        .fact("achieved", format!("{:.1}", r.achieved_illuminance))
        .fact("spacing_ok", r.layout.spacing_ok)
        .fact("moved", moved)
        .hook("interior-results");
        // the point-by-point grid
        if let Some(ppb) = &r.ppb {
            ui.table(
                "points",
                columns(),
                vec![
                    Row::new(
                        "lux",
                        cells(vec![
                            (d.min.as_str(), format!("{:.0} lux", ppb.min_lux)),
                            (d.avg.as_str(), format!("{:.0} lux", ppb.avg_lux)),
                            (d.max.as_str(), format!("{:.0} lux", ppb.max_lux)),
                        ]),
                    ),
                    Row::new(
                        "uniformity",
                        cells(vec![
                            ("U₀ (min/avg)", format!("{:.3}", ppb.uniformity_min_avg)),
                            ("Ud (min/max)", format!("{:.3}", ppb.uniformity_min_max)),
                            ("", String::new()),
                        ]),
                    ),
                ],
            )
            .fact("min", format!("{:.1}", ppb.min_lux))
            .fact("avg", format!("{:.1}", ppb.avg_lux))
            .fact("u0", format!("{:.3}", ppb.uniformity_min_avg))
            .hook("interior-points");
        }
        self.weighting_view(ui);
    }

    /// The weighting at the workplane: an estimate, or that it is unknown
    /// for a spectrum that ends before the curve's range.
    fn weighting_view(&self, ui: &mut Ui<'_, Self>) {
        let Some(at) = &self.weighed else {
            return;
        };
        let env = ui.env();
        let (w, z) = (
            &env.locale.ui.weighting,
            &env.locale.zonal_designer.weighting,
        );
        let rows = at.rows(w, z);
        ui.group("weighting", |ui| {
            ui.row(|ui| {
                ui.heading(fill(&z.title, &[("{curve}", at.name(w))]))
                    .id("title");
                ui.button("remove", &z.remove)
                    .on_press(|m, _| m.weigh = None);
            });
            if let Some(unknown) = at.unknown(w) {
                ui.hint(unknown).id("unknown");
                return;
            }
            ui.label(at.per_lux_line(w)).id("per_lux");
            ui.table(
                "values",
                vec![
                    Column::new("quantity", &z.quantity),
                    Column::new("per_lux", &z.per_lux).end(),
                    Column::new("direct", &z.direct).end(),
                    Column::new("total", &z.with_reflections).end(),
                ],
                rows.iter()
                    .map(|r| {
                        Row::new(
                            &r.key,
                            vec![
                                r.label.clone(),
                                r.per_lx.clone(),
                                r.direct.clone(),
                                r.total.clone(),
                            ],
                        )
                    })
                    .collect(),
            )
            .fact("curve", at.curve.id().unwrap_or("custom"))
            .fact("rows", rows.len())
            .fact(
                "total",
                rows.first()
                    .map_or(String::new(), |r| format!("{:.3}", r.value)),
            )
            .fact("direct-lx", format!("{:.1}", at.direct_lx))
            .fact("total-lx", format!("{:.1}", at.total_lx))
            .hook("interior-weighting");
            ui.hint(fill(
                &z.at,
                &[
                    ("{direct}", format!("{:.0}", at.direct_lx)),
                    ("{total}", format!("{:.0}", at.total_lx)),
                ],
            ))
            .id("at");
            match at.origin {
                SpectrumOrigin::Measured => {}
                SpectrumOrigin::Synthesized => {
                    ui.hint(&w.source_synth).id("origin");
                }
                SpectrumOrigin::Sample => {
                    ui.hint(&w.source_sample).id("origin");
                }
            }
            ui.hint(&z.note).id("note");
            if let Some(note) = at.preset_note(w) {
                ui.hint(note).id("preset_note");
            }
            ui.hint(&w.general_note).id("general_note");
        });
    }

    /// The view chosen: the heatmap, the schedule, the 3D room, the cavity
    /// section or the table of coefficients.
    fn panel(&self, ui: &mut Ui<'_, Self>, r: &ZonalResult) {
        let env = ui.env();
        let z = &env.locale.zonal_designer;
        let units = self.plan.units;
        let key = key_of(&(self.computed.rev, units == eulumdat::UnitSystem::Imperial));
        ui.group("panel", |ui| match self.view {
            View::Heatmap => {
                ui.row(|ui| {
                    ui.heading(&z.heatmap_title).id("title");
                    ui.toggle("values", "Show values", self.show_values)
                        .on_change(|m, on, _| m.show_values = on);
                });
                if r.ppb.is_some() {
                    ui.svg(
                        "heatmap",
                        (550.0, 450.0),
                        key_of(&(key, self.show_values)),
                        |m, _| {
                            Resource::svg(m.plan.result().and_then(|r| r.ppb.as_ref()).map_or_else(
                                String::new,
                                |ppb| {
                                    ZonalSvg::illuminance_view_opts(
                                        ppb,
                                        &m.plan.params.room(),
                                        &SvgTheme::light(),
                                        m.plan.units,
                                        m.show_values,
                                    )
                                },
                            ))
                        },
                    )
                    .zoom();
                } else {
                    ui.hint(&z.computing_heatmap).id("computing");
                }
            }
            View::Table => {
                ui.heading("Illuminance Schedule").id("title");
                if r.ppb.is_some() {
                    ui.svg("schedule", (550.0, 450.0), key, |m, _| {
                        Resource::svg(m.plan.result().and_then(|r| r.ppb.as_ref()).map_or_else(
                            String::new,
                            |ppb| {
                                ZonalSvg::illuminance_table(
                                    ppb,
                                    &m.plan.params.room(),
                                    &SvgTheme::light(),
                                    m.plan.units,
                                )
                            },
                        ))
                    })
                    .zoom();
                } else {
                    ui.hint(&z.computing_heatmap).id("computing");
                }
            }
            View::Section => {
                ui.heading(&z.cavity_section).id("title");
                ui.svg("section", (400.0, 300.0), key, |m, _| {
                    Resource::svg(m.plan.result().map_or_else(String::new, |r| {
                        ZonalSvg::section_view(
                            &m.plan.params.room(),
                            &r.cavity,
                            &SvgTheme::light(),
                            m.plan.units,
                        )
                    }))
                });
            }
            View::Cu => {
                ui.heading(&z.cu_table_title).id("title");
                ui.svg("cu", (760.0, 300.0), key, |m, _| {
                    Resource::svg(match (m.plan.result(), m.plan.cu()) {
                        (Some(r), Some(cu)) => ZonalSvg::cu_table_svg(
                            cu,
                            r.cavity.rcr,
                            r.cavity.rho_cc_eff,
                            m.plan.params.reflectances.wall,
                            &SvgTheme::light(),
                        ),
                        _ => String::new(),
                    })
                })
                .zoom();
            }
            View::Room3d => {
                ui.row(|ui| {
                    ui.heading(&z.room_view_3d).id("title");
                    ui.hint(&z.room_view_hint).id("hint");
                });
                let picture = ui.resource(
                    "room3d_svg",
                    key_of(&(
                        key,
                        self.azimuth.to_bits(),
                        self.elevation.to_bits(),
                        self.cavities,
                        self.cones,
                    )),
                    |m, _| Resource::svg(m.room_3d()),
                );
                // dragged: across turns the room, up and down tilts the view
                ui.graphic("room3d", [0.0, 0.0, ROOM_3D.0, ROOM_3D.1])
                    .base(picture)
                    .claims(Claims::Drag)
                    .cursor("grab")
                    .zoom()
                    .fact("azimuth", format!("{:.0}", self.azimuth))
                    .fact("elevation", format!("{:.0}", self.elevation))
                    .hook("interior-room3d")
                    .on_pointer(|m, p, _| match p.phase {
                        PointerPhase::Down => m.grab = Some(([p.x, p.y], m.azimuth, m.elevation)),
                        PointerPhase::Move | PointerPhase::Up => {
                            let Some((from, azimuth, elevation)) = m.grab else {
                                return;
                            };
                            m.azimuth = azimuth - (p.x - from[0]) * 0.5;
                            m.elevation = (elevation + (p.y - from[1]) * 0.5).clamp(0.0, 89.0);
                            if p.phase == PointerPhase::Up {
                                m.grab = None;
                            }
                        }
                        PointerPhase::Cancel => m.grab = None,
                        _ => {}
                    });
                ui.button("save_3d", &z.export_3d_svg).on_press(|_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: "zonal_3d_room.svg".into(),
                        mime: "image/svg+xml".into(),
                        resource: "panel/room3d_svg".into(),
                    })
                });
            }
        })
        .fact("view", self.view.id())
        .hook("interior-panel");
    }
}

#[cfg(test)]
mod tests;
