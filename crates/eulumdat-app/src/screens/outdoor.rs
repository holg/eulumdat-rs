//! The Outdoor designer (route `outdoor`): poles with their luminaires on
//! an area (a rectangle, or a polygon drawn on the plan), the illuminance
//! on the ground, the spacing optimizer and its heights compared, motion
//! detectors, the site map (OpenStreetMap) under the plan, the natural
//! light of a moment, the exports and the report. By itself it works on the
//! app's luminaire and sensors; the web hosts it in its editor.
//!
//! The sums and the link are [`crate::outdoor`]; the parts are the
//! designers' shared ones (`s/` sensors, `m/` site map, `n/` natural
//! light, their results `sr/`, `nr/`).

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::area::{AreaResult, AreaSvg, ArrangementType, GridPreset, OptimizationRow};
use eulumdat::diagram::SvgTheme;
use eulumdat::scene3d::{
    build_exterior_scene, fit_scale, render_scene_svg, CameraPreset, SceneCamera,
};
use eulumdat::sensor::coverage::overlay_svg_xy;
use eulumdat::{Eulumdat, UnitSystem};
use eulumdat_scene::scene::{PlanPhotometry, ScenePlan};

use super::light_scene::Place;
use super::natural_light::{self, NaturalLight, NaturalLightResults};
use super::sensor_planning::{self, SensorPlanResults, SensorPlanning, Site};
use super::sensors::add_demo_sensors;
use super::site_map::{self, SiteMapPart, SiteSettings};
use super::{svg_theme, CAP_CSS_VARIABLES};
use crate::app::Luminaire;
use crate::outdoor::{self, Defaults, Params, PlanFrame, Pole};
use crate::sensor_plan::Settings;
use crate::sensors::SensorEntry;
use crate::ui::node::{Align, Claims, DrawOp, Space};
use crate::ui::{
    fill, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, PointerPhase, Resource, Row, Screen,
    Tone, Ui,
};

/// What the screen asks its host (or the shell) to do.
pub mod intent {
    /// Show the design in the Light scene: the host takes
    /// [`super::OutdoorDesigner::scene_plan`] (capability `light_scene`).
    pub const OPEN_LIGHT_SCENE: &str = "open_light_scene";
    /// Copy the page's link (hosted: the host knows its address).
    pub const COPY_LINK: &str = "copy_link";
    /// Add the demo sensors to the host's list (hosted only).
    pub const LOAD_DEMO_SENSORS: &str = "load_demo_sensors";
}

/// The shell can show a design in the Light scene.
pub const CAP_LIGHT_SCENE: &str = "light_scene";
/// Kept between runs: the design saved with "Save" (as the web's link).
pub const CONFIG_KEY: &str = "designer_config";
/// Files a further luminaire type can come from.
pub const LUMINAIRE_FILES: [&str; 4] = [".ldt", ".ies", ".xml", ".json"];

const ISO: (f64, f64) = (600.0, 450.0);
const ROOM: (f64, f64) = (600.0, 420.0);
const SCENE: (f64, f64) = (600.0, 450.0);

/// A further luminaire type, for some poles.
#[derive(Clone)]
pub struct Extra {
    pub name: String,
    pub ldt: Arc<Eulumdat>,
}

/// The view under the illuminance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    Room,
    #[default]
    Scene,
}

/// The spacing optimizer: what it looks for, what it found.
#[derive(Clone)]
pub struct Optimizer {
    pub target: f64,
    /// 0 = no uniformity asked.
    pub u0: f64,
    pub h_min: f64,
    pub h_max: f64,
    pub step: f64,
    pub rows: Arc<Vec<OptimizationRow>>,
    /// The row last applied.
    pub chosen: Option<usize>,
    /// Rows whose contours are drawn over the illuminance.
    pub overlays: Vec<usize>,
    pub running: bool,
    /// Counts the runs (the rows' resources follow it).
    pub rev: u64,
}

/// What a drag on the plan moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Moving {
    #[default]
    Poles,
    Sensors,
}

#[derive(Clone)]
pub struct OutdoorDesigner {
    /// The web's editor holds it: its luminaire, its sensors, its place
    /// picker and its address.
    pub hosted: bool,
    pub ldt: Option<Arc<Eulumdat>>,
    pub units: UnitSystem,
    pub p: Params,
    pub extras: Vec<Extra>,
    pub selected: Option<usize>,
    pub moving: Moving,
    /// The polygon tool is on: taps add corners.
    pub drawing: bool,
    pub wip: Vec<(f64, f64)>,
    undo: Vec<Vec<Pole>>,
    redo: Vec<Vec<Pole>>,
    /// A pole is being dragged (the layout before it is kept once it moves).
    dragged: Option<(usize, bool)>,
    /// The illuminance view shows each cell's value.
    pub values: bool,
    pub view: View,
    pub cones: bool,
    pub camera: CameraPreset,
    pub azimuth: f64,
    pub elevation: f64,
    grab: Option<([f64; 2], f64, f64)>,
    pub opt: Optimizer,
    /// The motion detectors' height (m).
    pub sensor_height: f64,
    pub sensors: SensorPlanning,
    pub sensor_results: SensorPlanResults,
    pub map: SiteMapPart,
    pub natural: NaturalLight,
    pub natural_results: NaturalLightResults,
    pub report_busy: bool,
    pub report_failed: bool,
    pub notice: Option<String>,
    /// Files being read (token, name).
    reading: Vec<(String, String)>,
    /// Which place a picker was asked for (`pick_site` / `pick_place`).
    asked: Option<String>,
    result: Option<Arc<AreaResult>>,
    result_of: u64,
    /// Counts the results (pictures follow it).
    rev: u64,
}

impl OutdoorDesigner {
    /// The designer as a link (`#designer?…` keys) has it, for a luminaire.
    pub fn from_link(env: &Env, link: &LinkPairs, hosted: bool) -> Self {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let ldt = if hosted {
            None
        } else {
            env.app.luminaire().map(|l| l.ldt)
        };
        let p = Params::from_link(ldt.as_deref(), get);
        let d = Defaults::of(ldt.as_deref());
        let sensor_height = get("sh")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(d.height.min(6.0))
            .clamp(1.0, 30.0);
        let mut settings = Settings::outdoor();
        settings.take_link(get);
        let mut site = SiteSettings::default();
        site.take_stored(env);
        site.take_link(get);
        let camera = CameraPreset::FrontRight.to_camera(1.0, 1.0, 1.0);
        Self {
            hosted,
            units: env.app.read(|app| app.units),
            ldt,
            p,
            extras: Vec::new(),
            selected: None,
            moving: Moving::Poles,
            drawing: false,
            wip: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            dragged: None,
            values: false,
            view: View::Scene,
            cones: true,
            camera: CameraPreset::FrontRight,
            azimuth: camera.azimuth,
            elevation: camera.elevation,
            grab: None,
            opt: Optimizer {
                target: 20.0,
                u0: 0.0,
                h_min: d.opt_height_min,
                h_max: d.opt_height_max,
                step: 2.0,
                rows: Arc::new(Vec::new()),
                chosen: None,
                overlays: Vec::new(),
                running: false,
                rev: 0,
            },
            sensor_height,
            sensors: SensorPlanning::hosted(settings),
            sensor_results: SensorPlanResults::default(),
            map: SiteMapPart::hosted(site),
            natural: NaturalLight::hosted(None),
            natural_results: NaturalLightResults::default(),
            report_busy: false,
            report_failed: false,
            notice: None,
            reading: Vec::new(),
            asked: None,
            result: None,
            result_of: 0,
            rev: 0,
        }
    }

    /// The luminaire to design with. A first design nobody changed yet
    /// follows it (its height and area are guessed from the luminaire).
    pub fn set_luminaire(&mut self, ldt: Option<Arc<Eulumdat>>) {
        let same = match (&self.ldt, &ldt) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        if self.p == Params::new(self.ldt.as_deref()) {
            let d = Defaults::of(ldt.as_deref());
            self.p = Params::new(ldt.as_deref());
            (self.opt.h_min, self.opt.h_max) = (d.opt_height_min, d.opt_height_max);
            self.undo.clear();
            self.redo.clear();
            self.selected = None;
        }
        self.ldt = ldt;
    }

    /// The illuminance of the design (made in `derive`).
    pub fn result(&self) -> Option<&AreaResult> {
        self.result.as_deref()
    }

    /// The link's keys: the design, the motion detectors (with their
    /// height), the site map.
    pub fn link_pairs(&self) -> LinkPairs {
        let mut pairs = self.p.link_pairs();
        let split = |query: &str| {
            query
                .split('&')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<Vec<_>>()
        };
        if let Some(q) = self.sensors.link_query() {
            pairs.extend(split(&q));
            pairs.push(("sh".into(), format!("{:.1}", self.sensor_height)));
        }
        if let Some(q) = self.map.link_query() {
            pairs.extend(split(&q));
        }
        pairs
    }

    /// The link as the web writes it after `#designer?`.
    pub fn query(&self) -> String {
        self.link_pairs()
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&")
    }

    /// The design in the Light scene: poles, luminaires (further types as
    /// their own photometries), motion detectors.
    pub fn scene_plan(&self) -> Option<ScenePlan> {
        self.ldt.as_ref()?;
        let sensors = self
            .sensors
            .plan()
            .map(|plan| plan.cov.positions.iter().map(|s| (s.x, s.y)).collect())
            .unwrap_or_default();
        let extras = self
            .extras
            .iter()
            .map(|e| PlanPhotometry {
                name: e.name.clone(),
                ldt: e.ldt.to_ldt(),
            })
            .collect();
        Some(self.p.scene_plan(sensors, self.sensor_height, extras))
    }

    /// The plan picture's frame.
    pub fn frame(&self) -> PlanFrame {
        self.p.frame()
    }

    fn keep_undo(&mut self) {
        self.undo.push(self.p.poles.clone());
        if self.undo.len() > outdoor::MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn regenerate(&mut self) {
        self.keep_undo();
        self.p.regenerate();
        self.selected = None;
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.p.poles, prev));
            self.selected = None;
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.p.poles, next));
            self.selected = None;
        }
    }

    /// The plan's extent in metres (the rectangle, or the polygon's box).
    fn extent(&self) -> (f64, f64, f64, f64) {
        match self.p.area_polygon() {
            Some(poly) => poly.bounding_box(),
            None => (0.0, 0.0, self.p.width, self.p.depth),
        }
    }

    fn clamp(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (x0, y0, x1, y1) = self.extent();
        (x.clamp(x0, x1), y.clamp(y0, y1))
    }

    /// A tap of the polygon tool (plan metres).
    fn polygon_tap(&mut self, x: f64, y: f64) {
        if self.wip.len() >= 3 {
            let (fx, fy) = self.wip[0];
            let close = self.p.width.max(self.p.depth) * 0.03;
            if (x - fx).hypot(y - fy) < close {
                self.close_polygon();
                return;
            }
        }
        self.wip.push(self.clamp((x, y)));
    }

    fn close_polygon(&mut self) {
        if self.wip.len() >= 3 {
            self.p.polygon = Some(std::mem::take(&mut self.wip));
            self.regenerate();
        }
        self.wip.clear();
        self.drawing = false;
    }

    /// The selected pole to a place given as shares of the area.
    fn pole_to(&mut self, fx: f64, fy: f64) {
        let Some(i) = self.selected.filter(|&i| i < self.p.poles.len()) else {
            return;
        };
        self.keep_undo();
        let (x0, y0, x1, y1) = self.extent();
        self.p.poles[i].x = x0 + (x1 - x0) * fx;
        self.p.poles[i].y = y0 + (y1 - y0) * fy;
    }

    fn apply_row(&mut self, i: usize) {
        let Some(row) = self.opt.rows.get(i).cloned() else {
            return;
        };
        self.keep_undo();
        self.p.apply_row(&row);
        self.opt.chosen = Some(i);
        self.selected = None;
    }

    /// Run the optimizer beside the UI.
    fn optimize(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(ldt) = self.ldt.clone() else {
            return;
        };
        self.opt.running = true;
        let p = self.p.clone();
        let o = self.opt.clone();
        cx.spawn(
            "optimize",
            move |_job| p.optimize(&ldt, o.target, o.u0, o.h_min, o.h_max, o.step),
            |m, rows, _| {
                m.opt.running = false;
                m.opt.rows = Arc::new(rows);
                m.opt.chosen = None;
                m.opt.overlays.clear();
                m.opt.rev += 1;
            },
        );
    }

    /// The saved design back (the web's "Load": its link, kept as text).
    fn load_saved(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(saved) = cx.env.stored.get(CONFIG_KEY).cloned() else {
            cx.toast(cx.env.locale.area_designer.screen.nothing_saved.clone());
            return;
        };
        let query = saved.trim_start_matches("#designer?").to_string();
        let pairs: Vec<(String, String)> = query
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_string(), percent_decode(v)))
            .collect();
        let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        self.keep_undo();
        let keep = self.p.clone();
        self.p = Params::from_link(self.ldt.as_deref(), get);
        if get("poles").is_none() && get("layout").is_none() {
            self.p = keep;
        }
        self.selected = None;
        cx.toast(cx.env.locale.area_designer.screen.loaded.clone());
    }

    /// A file of a further luminaire type was read.
    fn take_extra(&mut self, name: &str, bytes: &[u8]) {
        match Luminaire::from_file(name, bytes) {
            Ok(luminaire) => {
                self.extras.push(Extra {
                    name: name.to_string(),
                    ldt: luminaire.ldt,
                });
                self.notice = None;
            }
            Err(error) => self.notice = Some(format!("{name}\u{1}{error}")),
        }
    }

    /// The poles' and luminaires' marks over the base picture (picture
    /// pixels), the polygon being drawn, the sensors to drag.
    fn overlay(&self, frame: &PlanFrame) -> Vec<DrawOp> {
        let mut ops = Vec::new();
        let (placements, _) = self.p.placements();
        let per = self.p.arrangement.luminaires_per_pole().max(1);
        let poles_draggable = !self.drawing && !self.map.s.moving && self.moving == Moving::Poles;
        for (i, pole) in self.p.poles.iter().enumerate() {
            let selected = self.selected == Some(i);
            let (fill, stroke) = if selected {
                ("#ffa50080", "#ff7800")
            } else {
                ("#4682e666", "#3264c8")
            };
            for lum in placements.iter().skip(i * per).take(per) {
                let (ex, ey) = lum.effective_position();
                let at = frame.to_px(ex, ey);
                let a = lum.rotation.to_radians();
                ops.push(DrawOp::Path {
                    points: vec![at, [at[0] + 10.0 * a.sin(), at[1] - 10.0 * a.cos()]],
                    closed: false,
                    stroke: format!("{stroke}99"),
                    fill: String::new(),
                    width: 1.0,
                    width_in: Space::World,
                    dash: Vec::new(),
                });
                ops.push(DrawOp::Circle {
                    at,
                    r: 3.0,
                    r_in: Space::World,
                    stroke: stroke.into(),
                    fill: fill.into(),
                });
            }
            let at = frame.to_px(pole.x, pole.y);
            let colour = if selected { "#ffa500" } else { "#4682e6" };
            if poles_draggable {
                ops.push(DrawOp::Handle {
                    id: format!("p{i}"),
                    at,
                    r: if selected { 7.0 } else { 6.0 },
                    label: String::new(),
                    color: colour.into(),
                    draggable: true,
                    active: selected,
                });
            } else {
                ops.push(DrawOp::Circle {
                    at,
                    r: 5.0,
                    r_in: Space::World,
                    stroke: "#3264c8".into(),
                    fill: colour.into(),
                });
            }
            ops.push(DrawOp::Text {
                at: [at[0] + 8.0, at[1] - 6.0],
                text: (i + 1).to_string(),
                size: 9.0,
                align: Align::Start,
                color: String::new(),
            });
        }
        // the polygon being drawn
        if !self.wip.is_empty() {
            ops.push(DrawOp::Path {
                points: self.wip.iter().map(|&(x, y)| frame.to_px(x, y)).collect(),
                closed: false,
                stroke: "#ff0000".into(),
                fill: String::new(),
                width: 1.5,
                width_in: Space::Px,
                dash: vec![4.0, 3.0],
            });
            for (i, &(x, y)) in self.wip.iter().enumerate() {
                ops.push(DrawOp::Circle {
                    at: frame.to_px(x, y),
                    r: if i == 0 { 5.0 } else { 3.5 },
                    r_in: Space::Px,
                    stroke: "#ff0000".into(),
                    fill: "#dc3232b3".into(),
                });
            }
        }
        // the motion detectors, to drag
        if self.moving == Moving::Sensors && !self.drawing && !self.map.s.moving {
            if let Some(plan) = self.sensors.plan() {
                for (i, s) in plan.cov.positions.iter().enumerate() {
                    ops.push(DrawOp::Handle {
                        id: format!("s{i}"),
                        at: frame.to_px(s.x, s.y),
                        r: 9.0,
                        label: String::new(),
                        color: "#00000000".into(),
                        draggable: true,
                        active: false,
                    });
                }
            }
        }
        ops
    }

    /// The plan picture without poles: the area, its grid, the map under
    /// it, the detectors' areas (`poles`: with them, for a file).
    fn plan_svg(&self, theme: &SvgTheme, poles: bool) -> String {
        let frame = self.frame();
        let (placements, _) = self.p.placements();
        let positions: Vec<(usize, f64, f64)> = if poles {
            self.p
                .poles
                .iter()
                .enumerate()
                .map(|(i, p)| (i, p.x, p.y))
                .collect()
        } else {
            Vec::new()
        };
        let placements = if poles { placements } else { Vec::new() };
        let per = self.p.arrangement.luminaires_per_pole();
        let plan = self.sensors.plan().cloned();
        let show_all = self.sensors.s.show_all;
        let overlay = |ox: f64, oy: f64, sx: f64, sy: f64| {
            plan.as_ref()
                .map(|p| {
                    overlay_svg_xy(
                        &p.cov,
                        ox,
                        oy,
                        sx,
                        sy,
                        &p.shown(show_all),
                        Some(p.motion),
                        false,
                    )
                })
                .unwrap_or_default()
        };
        let (x0, y0, x1, y1) = self.extent();
        let anchor = (self.p.width / 2.0, self.p.depth / 2.0);
        let map = self.map.s.map(anchor);
        let underlay = move |ox: f64, oy: f64, sx: f64, sy: f64| {
            map.as_ref()
                .map(|m| m.svg((x0, y0, x1, y1), (ox, oy, sx, sy), 1.6, 48))
                .unwrap_or_default()
        };
        match self.p.area_polygon() {
            Some(poly) => AreaSvg::plan_view_with_polygon_layers(
                &positions,
                &placements,
                &poly,
                frame.width,
                frame.height,
                theme,
                if poles { self.selected } else { None },
                per,
                self.units,
                &underlay,
                &overlay,
            ),
            None => AreaSvg::plan_view_with_poles_layers(
                &positions,
                &placements,
                self.p.width,
                self.p.depth,
                frame.width,
                frame.height,
                theme,
                if poles { self.selected } else { None },
                per,
                self.units,
                &underlay,
                &overlay,
            ),
        }
    }

    fn iso_svg(&self, theme: &SvgTheme, values: bool, overlays: bool) -> String {
        let (Some(r), Some(ldt)) = (self.result(), self.ldt.as_deref()) else {
            return String::new();
        };
        if overlays && !self.opt.overlays.is_empty() {
            let sets = self
                .p
                .overlays(ldt, &self.opt.rows, &self.opt.overlays, self.units);
            return AreaSvg::iso_view_with_overlays(r, &sets, ISO.0, ISO.1, theme, self.units);
        }
        AreaSvg::iso_view_opts(r, ISO.0, ISO.1, theme, self.units, values)
    }

    fn room_svg(&self, theme: &SvgTheme) -> String {
        let (Some(r), Some(ldt)) = (self.result(), self.ldt.as_deref()) else {
            return String::new();
        };
        let (placements, _) = self.p.placements();
        AreaSvg::room_view(
            r,
            &placements,
            ldt,
            self.p.height,
            self.p.proration,
            ROOM.0,
            ROOM.1,
            theme,
            self.units,
        )
    }

    fn scene_svg(&self) -> String {
        let Some(r) = self.result() else {
            return String::new();
        };
        let (placements, _) = self.p.placements();
        let faces = build_exterior_scene(r, &placements, self.cones);
        let camera = SceneCamera {
            azimuth: self.azimuth,
            elevation: self.elevation,
            scale: 1.0,
            center: (SCENE.0 / 2.0, SCENE.1 / 2.0),
        };
        let scale = fit_scale(
            r.area_width,
            r.area_depth,
            self.p.height,
            SCENE.0,
            SCENE.1,
            &camera,
        );
        render_scene_svg(
            &faces,
            &SceneCamera { scale, ..camera },
            SCENE.0,
            SCENE.1,
            "#f8f9fa",
        )
    }

    /// The report (Typst): pictures on white.
    fn report(&self) -> String {
        let (Some(r), Some(ldt)) = (self.result(), self.ldt.as_deref()) else {
            return String::new();
        };
        let light = SvgTheme::light();
        outdoor::report_typst(
            ldt,
            r,
            [
                &self.plan_svg(&light, true),
                &self.iso_svg(&light, false, false),
                &self.room_svg(&light),
            ],
            &self.opt.rows,
            self.units,
        )
    }

    /// The illuminance anew when the design changed.
    fn compute(&mut self) {
        let Some(ldt) = self.ldt.clone() else {
            self.result = None;
            return;
        };
        let key = key_of(&(
            format!("{:?}", self.p),
            Arc::as_ptr(&ldt) as usize,
            self.extras
                .iter()
                .map(|e| Arc::as_ptr(&e.ldt) as usize)
                .collect::<Vec<_>>(),
        ));
        if key == self.result_of && self.result.is_some() {
            return;
        }
        self.result_of = key;
        self.result = Some(Arc::new(self.p.compute(&ldt, &self.extras_ldts())));
        self.rev += 1;
    }

    fn extras_ldts(&self) -> Vec<Arc<Eulumdat>> {
        self.extras.iter().map(|e| e.ldt.clone()).collect()
    }
}

/// `%xx` escapes of a link's value read back.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(b) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A label without its colon ("Height:" names a control that shows its
/// own value).
fn plain(text: &str) -> String {
    text.trim_end_matches(':').trim_end().to_string()
}

impl Screen for OutdoorDesigner {
    const ROUTE: &'static str = "outdoor";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(env, link, false)
    }

    fn link(&self) -> LinkPairs {
        self.link_pairs()
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        // what the parts asked of their host (the designer)
        for (name, arg) in cx.take_intents(&[
            sensor_planning::intent::LOAD_DEMO_SENSORS,
            site_map::intent::PICK_SITE,
            natural_light::intent::PICK_PLACE,
        ]) {
            if name == sensor_planning::intent::LOAD_DEMO_SENSORS {
                if self.hosted {
                    cx.intent(intent::LOAD_DEMO_SENSORS);
                } else {
                    add_demo_sensors(&cx.env.app);
                }
            } else {
                // the shell's place picker answers with a `place`
                self.asked = Some(name.clone());
                cx.intent_with(&name, arg);
            }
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
            self.set_luminaire(luminaire);
            self.units = units;
            if self.sensors.sensors != sensors {
                self.sensors.sensors = sensors;
            }
            if self.sensors.s.wants_demo() && !self.sensors.sensors.iter().any(SensorEntry::is_demo)
            {
                add_demo_sensors(&cx.env.app);
                self.sensors.sensors = cx.env.app.read(|app| app.sensors.clone());
            }
        }
        // the motion detectors: over the area, at their height (the part
        // sets the height in its section)
        if let Some(site) = &self.sensors.site {
            self.sensor_height = site.mount;
        }
        let site = Site {
            length: self.p.width,
            width: self.p.depth,
            mount: self.sensor_height,
            workplane: 0.0,
            outline: self.p.polygon.clone().map(Arc::new),
            luminaires: Arc::new(self.p.poles.iter().map(|p| (p.x, p.y)).collect()),
            power_w: 0.0,
        };
        if self.sensors.site.as_ref() != Some(&site) {
            self.sensors.site = Some(site);
        }
        cx.with_part(
            |m: &mut Self| &mut m.sensors,
            |sub| self.sensors.derive(sub),
        );
        self.sensor_results = SensorPlanResults {
            plan: self.sensors.plan().cloned(),
            energy: None,
            show_all: self.sensors.s.show_all,
            outdoor: true,
        };
        if self.sensors.plan().is_none() {
            self.moving = Moving::Poles;
        }
        // the illuminance
        self.compute();
        // the site map, the natural light
        cx.with_part(|m: &mut Self| &mut m.map, |sub| self.map.derive(sub));
        cx.with_part(
            |m: &mut Self| &mut m.natural,
            |sub| self.natural.derive(sub),
        );
        let (min, avg) = self.result().map_or((0.0, 0.0), |r| (r.min_lux, r.avg_lux));
        self.natural_results = NaturalLightResults {
            ground_lux: self.natural.ground_lux(),
            min_lux: min,
            avg_lux: avg,
            target: self.opt.target,
        };
    }

    fn data(&mut self, name: &str, data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        match name {
            "report" => {
                self.report_busy = false;
                self.report_failed = data["ok"].as_bool() != Some(true);
            }
            // a place from the shell's picker: the site's spot (the natural
            // light takes it too), or the natural light's place
            "place" => {
                let Ok(place) = serde_json::from_value::<Place>(data.clone()) else {
                    return;
                };
                if self.asked.as_deref() == Some(site_map::intent::PICK_SITE) {
                    self.map
                        .set_site(place.lat, place.lon, Some(place.label.clone()));
                }
                self.natural.set_place(place);
                self.asked = None;
            }
            _ => {}
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, _cx: &mut Cx<'_, Self>) {
        let Some(i) = self
            .reading
            .iter()
            .position(|(token, _)| name == format!("file:{token}"))
        else {
            return;
        };
        let (_, file) = self.reading.remove(i);
        if !bytes.is_empty() {
            self.take_extra(&file, &bytes);
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let a = &env.locale.area_designer;
        if !self.hosted {
            ui.screen().title(&a.title);
        }
        self.toolbar(ui);
        if self.ldt.is_none() {
            ui.notice("no_luminaire", &env.locale.goniosim.select_luminaire)
                .tone(Tone::Warning);
        }
        if let Some(note) = &self.notice {
            let (name, error) = note.split_once('\u{1}').unwrap_or((note.as_str(), ""));
            ui.notice(
                "read_error",
                fill(
                    &a.screen.read_error,
                    &[("{name}", name.to_string()), ("{error}", error.to_string())],
                ),
            )
            .tone(Tone::Error);
        }
        ui.split(|ui| self.sidebar(ui), |ui| self.main(ui));
    }
}

impl OutdoorDesigner {
    /// The design's settings and the actions on it.
    fn toolbar(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (a, d) = (&env.locale.area_designer, &env.locale.designer);
        let units = self.units;
        let unit = units.distance_label();
        ui.group("design", |ui| {
            ui.grid(190.0, |ui| {
                let layouts = [
                    ("single", &a.layout.single),
                    ("pair", &a.layout.pair),
                    ("row3", &a.layout.row_of_3),
                    ("grid2x2", &a.layout.grid_2x2),
                    ("grid2x3", &a.layout.grid_2x3),
                    ("grid3x3", &a.layout.grid_3x3),
                    ("perimeter", &a.layout.perimeter),
                ];
                let current = match self.p.layout {
                    GridPreset::Perimeter(_) => "perimeter".to_string(),
                    other => outdoor::layout_key(other),
                };
                ui.choice(
                    "layout",
                    plain(&a.layout.label),
                    &current,
                    layouts
                        .iter()
                        .map(|(key, label)| Opt::new(*key, label.as_str()))
                        .collect(),
                )
                .on_change(|m, key, _| {
                    m.p.layout = outdoor::layout_of(key);
                    m.regenerate();
                });
                if let GridPreset::Perimeter(n) = self.p.layout {
                    ui.number("perimeter", plain(&a.params.poles), n as f64)
                        .range(3.0..=30.0)
                        .step(1.0)
                        .decimals(0)
                        .on_change(|m, v, _| {
                            m.p.layout = GridPreset::Perimeter(v.round() as usize);
                            m.regenerate();
                        });
                }
                let arrangements = [
                    (ArrangementType::Single, &a.arrangement.single),
                    (ArrangementType::BackToBack, &a.arrangement.back_to_back),
                    (ArrangementType::TwinArm, &a.arrangement.twin_arm),
                    (ArrangementType::Quad, &a.arrangement.quad),
                    (ArrangementType::WallMounted, &a.arrangement.wall_mounted),
                ];
                ui.choice(
                    "arrangement",
                    plain(&a.arrangement.label),
                    outdoor::arrangement_key(self.p.arrangement),
                    arrangements
                        .iter()
                        .map(|(kind, label)| {
                            Opt::new(outdoor::arrangement_key(*kind), label.as_str())
                        })
                        .collect(),
                )
                .on_change(|m, key, _| m.p.arrangement = outdoor::arrangement_of(key));
                // lengths in the user's unit, kept in metres
                let length = |ui: &mut Ui<'_, Self>,
                              id: &str,
                              label: &str,
                              metres: f64,
                              range: (f64, f64),
                              step: f64,
                              set: fn(&mut Params, f64)| {
                    ui.slider(
                        id,
                        plain(label),
                        units.convert_meters(metres),
                        units.convert_meters(range.0)..=units.convert_meters(range.1),
                    )
                    .step(step)
                    .unit(unit)
                    .on_change(move |m, v, _| set(&mut m.p, units.to_meters(v)));
                };
                length(
                    ui,
                    "height",
                    &d.height,
                    self.p.height,
                    (2.0, 20.0),
                    0.5,
                    |p, v| p.height = v,
                );
                length(
                    ui,
                    "arm",
                    &a.params.arm,
                    self.p.arm,
                    (0.0, 3.0),
                    0.1,
                    |p, v| p.arm = v,
                );
                ui.slider("droop", plain(&a.params.droop), self.p.droop, 0.0..=30.0)
                    .step(1.0)
                    .unit("°")
                    .on_change(|m, v, _| m.p.droop = v);
                length(
                    ui,
                    "width",
                    &a.params.area_w,
                    self.p.width,
                    (5.0, 200.0),
                    1.0,
                    |p, v| p.width = v,
                );
                length(
                    ui,
                    "depth",
                    &a.params.area_d,
                    self.p.depth,
                    (5.0, 200.0),
                    1.0,
                    |p, v| p.depth = v,
                );
                ui.slider("rotation", plain(&d.rotation), self.p.rotation, 0.0..=355.0)
                    .step(5.0)
                    .unit("°")
                    .on_change(|m, v, _| m.p.rotation = v);
                ui.slider(
                    "proration",
                    plain(&a.params.proration),
                    self.p.proration,
                    0.1..=1.0,
                )
                .step(0.05)
                .on_change(|m, v, _| m.p.proration = v);
                ui.choice(
                    "resolution",
                    plain(&d.resolution),
                    &self.p.resolution.to_string(),
                    outdoor::RESOLUTIONS
                        .iter()
                        .map(|n| Opt::new(n.to_string(), format!("{n} × {n}")))
                        .collect(),
                )
                .on_change(|m, key, _| {
                    if let Ok(n) = key.parse::<usize>() {
                        m.p.resolution = n;
                    }
                });
                ui.toggle("bay", &a.screen.single_bay, self.p.bay)
                    .help(&a.screen.single_bay_tip)
                    .on_change(|m, on, _| m.p.bay = on);
            });
            ui.row(|ui| {
                // the area's outline: draw / cancel / back to the rectangle
                let label = if self.drawing {
                    format!("{} ({})", a.polygon.cancel, self.wip.len())
                } else if self.p.polygon.is_some() {
                    format!("▭ {}", a.polygon.clear)
                } else {
                    format!("✏️ {}", a.polygon.draw)
                };
                ui.button("polygon", label)
                    .fact(
                        "state",
                        if self.drawing {
                            "drawing"
                        } else if self.p.polygon.is_some() {
                            "polygon"
                        } else {
                            "rectangle"
                        },
                    )
                    .hook("outdoor-polygon")
                    .on_press(|m, _| {
                        if m.drawing {
                            m.drawing = false;
                            m.wip.clear();
                        } else if m.p.polygon.is_some() {
                            m.p.polygon = None;
                            m.regenerate();
                        } else {
                            m.drawing = true;
                            m.wip.clear();
                            m.selected = None;
                        }
                    });
                if env.has(CAP_LIGHT_SCENE) {
                    ui.button("scene", &env.locale.ui.light_scene.open_in_light_scene)
                        .help(&env.locale.ui.light_scene.open_in_light_scene_tip)
                        .enabled(self.result.is_some())
                        .hook("outdoor-open-scene")
                        .on_press(|_, cx| cx.intent(intent::OPEN_LIGHT_SCENE));
                }
                ui.button("share", &d.share_link).on_press(|m, cx| {
                    if m.hosted {
                        cx.intent(intent::COPY_LINK);
                    } else {
                        cx.effect(Effect::CopyText {
                            text: crate::config::get()
                                .app_link(&format!("#designer?{}", m.query())),
                        });
                    }
                    cx.toast(cx.env.locale.designer.copied.clone());
                });
                ui.button("save", &d.save).on_press(|m, cx| {
                    let text = format!("#designer?{}", m.query());
                    cx.store(CONFIG_KEY, Some(&text));
                    cx.toast(cx.env.locale.area_designer.screen.saved.clone());
                });
                ui.button("load", &d.load)
                    .on_press(|m, cx| m.load_saved(cx));
                ui.button("undo", format!("↶ {}", d.undo))
                    .enabled(!self.undo.is_empty())
                    .on_press(|m, _| m.undo());
                ui.button("redo", format!("↷ {}", d.redo))
                    .enabled(!self.redo.is_empty())
                    .on_press(|m, _| m.redo());
            })
            .wrap()
            .id("actions");
            if self.p.arrangement == ArrangementType::WallMounted {
                ui.hint(&a.wall_mounted_hint).id("wall_hint");
            }
        })
        .hook("outdoor-design");
    }

    /// The selected pole, further types, the optimizer, the parts.
    fn sidebar(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (a, d) = (&env.locale.area_designer, &env.locale.designer);
        let units = self.units;
        ui.section("pole", &a.pole.selected, |ui| {
            match self
                .selected
                .and_then(|i| self.p.poles.get(i).map(|p| (i, p)))
            {
                Some((i, pole)) => {
                    ui.label(format!("{}{}", a.pole.pole_n, i + 1))
                        .id("name")
                        .tone(Tone::Accent);
                    let unit = units.distance_label();
                    ui.grid(150.0, |ui| {
                        ui.number("x", plain(&a.pole.x), units.convert_meters(pole.x))
                            .step(0.1)
                            .decimals(2)
                            .unit(unit)
                            .on_change(move |m, v, _| {
                                if let Some(p) = m.p.poles.get_mut(i) {
                                    p.x = units.to_meters(v);
                                }
                            });
                        ui.number("y", plain(&a.pole.y), units.convert_meters(pole.y))
                            .step(0.1)
                            .decimals(2)
                            .unit(unit)
                            .on_change(move |m, v, _| {
                                if let Some(p) = m.p.poles.get_mut(i) {
                                    p.y = units.to_meters(v);
                                }
                            });
                        ui.number(
                            "height",
                            plain(&d.height),
                            units.convert_meters(pole.height.unwrap_or(self.p.height)),
                        )
                        .range(units.convert_meters(1.0)..=units.convert_meters(40.0))
                        .step(0.5)
                        .decimals(1)
                        .unit(unit)
                        .on_change(move |m, v, _| {
                            if let Some(p) = m.p.poles.get_mut(i) {
                                p.height = Some(units.to_meters(v));
                            }
                        });
                        ui.number("tilt", plain(&d.tilt), pole.tilt)
                            .range(-90.0..=90.0)
                            .step(1.0)
                            .decimals(0)
                            .unit("°")
                            .on_change(move |m, v, _| {
                                if let Some(p) = m.p.poles.get_mut(i) {
                                    p.tilt = v;
                                }
                            });
                        ui.number("rotation", plain(&d.rotation), pole.rotation)
                            .range(-360.0..=360.0)
                            .step(5.0)
                            .decimals(0)
                            .unit("°")
                            .on_change(move |m, v, _| {
                                if let Some(p) = m.p.poles.get_mut(i) {
                                    p.rotation = v;
                                }
                            });
                        if !self.extras.is_empty() {
                            let mut options = vec![Opt::new("0", &a.pole.primary)];
                            options.extend(
                                self.extras
                                    .iter()
                                    .enumerate()
                                    .map(|(k, e)| Opt::new((k + 1).to_string(), &e.name)),
                            );
                            ui.choice(
                                "type",
                                plain(&a.pole.ldt),
                                &pole.ldt.min(self.extras.len()).to_string(),
                                options,
                            )
                            .on_change(move |m, key, _| {
                                if let (Ok(t), Some(p)) =
                                    (key.parse::<usize>(), m.p.poles.get_mut(i))
                                {
                                    p.ldt = t;
                                }
                            });
                        }
                    });
                    // quick places in the area
                    ui.label(&a.presets.title).id("presets_title");
                    let presets = [
                        ("tl", &a.presets.top_left, 0.0, 0.0),
                        ("t", &a.presets.top, 0.5, 0.0),
                        ("tr", &a.presets.top_right, 1.0, 0.0),
                        ("l", &a.presets.left, 0.0, 0.5),
                        ("c", &a.presets.center, 0.5, 0.5),
                        ("r", &a.presets.right, 1.0, 0.5),
                        ("bl", &a.presets.bottom_left, 0.0, 1.0),
                        ("b", &a.presets.bottom, 0.5, 1.0),
                        ("br", &a.presets.bottom_right, 1.0, 1.0),
                    ];
                    ui.grid(90.0, |ui| {
                        for (id, label, fx, fy) in presets {
                            ui.button(id, label.as_str())
                                .on_press(move |m, _| m.pole_to(fx, fy));
                        }
                    })
                    .id("presets");
                    let own = pole.height.is_some()
                        || pole.tilt != 0.0
                        || pole.rotation != 0.0
                        || pole.ldt != 0;
                    ui.button("reset", &a.pole.reset_overrides)
                        .enabled(own)
                        .on_press(move |m, _| {
                            if let Some(p) = m.p.poles.get_mut(i) {
                                *p = Pole::at(p.x, p.y);
                            }
                        });
                }
                None => {
                    ui.hint(&a.pole.click_to_select).id("none");
                }
            }
        })
        .hook("outdoor-pole");
        // further luminaire types for some poles
        ui.section("mixed", &a.mixed.title, |ui| {
            ui.hint(&a.mixed.description).id("about");
            ui.file_pick("add", &a.screen.add_files)
                .accept(&LUMINAIRE_FILES)
                .multiple()
                .on_file(|m, file, cx| {
                    m.reading
                        .push((file.token.to_string(), file.name.to_string()));
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
            for (k, extra) in self.extras.iter().enumerate() {
                ui.row(|ui| {
                    ui.label(format!("{} · {}", k + 1, extra.name)).id("name");
                    ui.button("remove", &d.remove).on_press(move |m, _| {
                        if k < m.extras.len() {
                            m.extras.remove(k);
                            // the poles of that type go back to the main one,
                            // later types move up
                            for p in &mut m.p.poles {
                                if p.ldt == k + 1 {
                                    p.ldt = 0;
                                } else if p.ldt > k + 1 {
                                    p.ldt -= 1;
                                }
                            }
                        }
                    });
                })
                .id(&format!("x{k}"));
            }
        })
        .closed()
        .fact("types", self.extras.len())
        .hook("outdoor-mixed");
        self.optimizer(ui);
        ui.scope(
            "s",
            |m: &Self| &m.sensors,
            |m: &mut Self| &mut m.sensors,
            |ui| self.sensors.view(ui),
        );
        ui.scope(
            "m",
            |m: &Self| &m.map,
            |m: &mut Self| &mut m.map,
            |ui| self.map.view(ui),
        );
        ui.scope(
            "n",
            |m: &Self| &m.natural,
            |m: &mut Self| &mut m.natural,
            |ui| self.natural.view(ui),
        );
    }

    /// The spacing optimizer and the heights it found, compared.
    fn optimizer(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (a, d) = (&env.locale.area_designer, &env.locale.designer);
        let o = &a.optimizer;
        let units = self.units;
        let (dl, il) = (units.distance_label(), units.illuminance_label());
        ui.section("optimizer", &o.title, |ui| {
            ui.grid(140.0, |ui| {
                ui.number(
                    "target",
                    plain(&o.target),
                    units.convert_lux(self.opt.target),
                )
                .range(0.1..=10000.0)
                .step(1.0)
                .decimals(1)
                .unit(il)
                .on_change(move |m, v, _| {
                    m.opt.target = if units == UnitSystem::Metric {
                        v
                    } else {
                        v / units.convert_lux(1.0)
                    }
                });
                ui.number("u0", plain(&o.uniformity), self.opt.u0)
                    .range(0.0..=1.0)
                    .step(0.05)
                    .decimals(2)
                    .on_change(|m, v, _| m.opt.u0 = v);
                ui.number(
                    "h_min",
                    format!("{} ↓", plain(&o.heights)),
                    units.convert_meters(self.opt.h_min),
                )
                .range(units.convert_meters(1.0)..=units.convert_meters(40.0))
                .step(0.5)
                .decimals(1)
                .unit(dl)
                .on_change(move |m, v, _| m.opt.h_min = units.to_meters(v));
                ui.number(
                    "h_max",
                    format!("{} ↑", plain(&o.heights)),
                    units.convert_meters(self.opt.h_max),
                )
                .range(units.convert_meters(1.0)..=units.convert_meters(40.0))
                .step(0.5)
                .decimals(1)
                .unit(dl)
                .on_change(move |m, v, _| m.opt.h_max = units.to_meters(v));
                ui.number("step", plain(&o.step), units.convert_meters(self.opt.step))
                    .range(units.convert_meters(0.5)..=units.convert_meters(10.0))
                    .step(0.5)
                    .decimals(1)
                    .unit(dl)
                    .on_change(move |m, v, _| m.opt.step = units.to_meters(v));
            });
            ui.button(
                "run",
                if self.opt.running {
                    &o.running
                } else {
                    &o.optimize
                },
            )
            .primary()
            .enabled(self.ldt.is_some() && !self.opt.running)
            .hook("outdoor-optimize")
            .on_press(|m, cx| m.optimize(cx));
            let rows = &self.opt.rows;
            if rows.is_empty() {
                return;
            }
            if !rows.iter().any(|r| r.meets_criteria) {
                ui.notice("none_found", &a.screen.none_found)
                    .tone(Tone::Warning);
            }
            let columns = vec![
                Column::new("h", format!("{} ({dl})", o.ht)).end(),
                Column::new("s", format!("{} ({dl})", o.spc)).end(),
                Column::new("min", format!("{} ({il})", d.min)).end(),
                Column::new("avg", format!("{} ({il})", d.avg)).end(),
                Column::new("u0", &a.stats.u0).end(),
                Column::new("poles", &o.poles_col).end(),
                Column::new("ok", ""),
            ];
            let table_rows = rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    Row::new(
                        i.to_string(),
                        vec![
                            format!("{:.1}", units.convert_meters(r.mounting_height)),
                            format!("{:.1}", units.convert_meters(r.optimal_spacing)),
                            format!("{:.1}", units.convert_lux(r.min_lux)),
                            format!("{:.1}", units.convert_lux(r.avg_lux)),
                            format!("{:.2}", r.uniformity_min_avg),
                            r.poles_needed.to_string(),
                            if r.meets_criteria {
                                "✓".into()
                            } else {
                                String::new()
                            },
                        ],
                    )
                    .tone(if r.meets_criteria {
                        Tone::Good
                    } else {
                        Tone::Normal
                    })
                })
                .collect();
            ui.table("rows", columns, table_rows)
                .selection(
                    self.opt
                        .chosen
                        .map(|i| vec![i.to_string()])
                        .unwrap_or_default(),
                )
                .fact("rows", rows.len())
                .fact("passing", rows.iter().filter(|r| r.meets_criteria).count())
                .hook("outdoor-opt-rows")
                .on_select(|m, keys, _| {
                    if let Some(i) = keys.first().and_then(|k| k.parse::<usize>().ok()) {
                        m.apply_row(i);
                    }
                });
            ui.hint(&a.screen.apply_hint).id("apply_hint");
        })
        .hook("outdoor-optimizer");
        // the heights compared: their contours over the illuminance
        ui.section("compare", &a.height_compare.title, |ui| {
            if self.opt.rows.is_empty() {
                ui.hint(&a.screen.run_first).id("run_first");
                return;
            }
            ui.hint(&a.screen.compare_hint).id("about");
            let options = self
                .opt
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    Opt::new(
                        i.to_string(),
                        format!(
                            "{:.1} {}{}",
                            units.convert_meters(r.mounting_height),
                            units.distance_label(),
                            if r.meets_criteria { " ✓" } else { "" }
                        ),
                    )
                    .color(outdoor_colour(i))
                })
                .collect();
            ui.choice_multi(
                "heights",
                "",
                self.opt.overlays.iter().map(|i| i.to_string()).collect(),
                options,
            )
            .chips()
            .on_change_multi(|m, keys, _| {
                m.opt.overlays = keys.iter().filter_map(|k| k.parse().ok()).collect();
            });
            if let Some(i) = self.opt.chosen {
                if let Some(r) = self.opt.rows.get(i) {
                    ui.hint(fill(
                        &a.screen.card_footer,
                        &[
                            (
                                "{s}",
                                format!(
                                    "{:.1} {}",
                                    units.convert_meters(r.optimal_spacing),
                                    units.distance_label()
                                ),
                            ),
                            ("{n}", r.poles_needed.to_string()),
                        ],
                    ))
                    .id("chosen");
                }
            }
        })
        .closed()
        .hook("outdoor-compare");
    }

    /// The plan, the illuminance and its numbers, the exports, the views.
    fn main(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (a, d) = (&env.locale.area_designer, &env.locale.designer);
        let z = &env.locale.zonal_designer;
        let theme_key = (env.dark, env.has(CAP_CSS_VARIABLES));
        ui.row(|ui| {
            ui.heading(&d.plan_view).id("plan_title");
            if self.sensors.plan().is_some() {
                ui.choice(
                    "moving",
                    &z.sensors.move_title,
                    match self.moving {
                        Moving::Poles => "poles",
                        Moving::Sensors => "sensors",
                    },
                    vec![
                        Opt::new("poles", format!("💡 {}", z.sensors.move_poles)),
                        Opt::new("sensors", format!("📡 {}", z.sensors.move_sensors)),
                    ],
                )
                .segmented()
                .on_change(|m, key, _| {
                    m.moving = if key == "sensors" {
                        Moving::Sensors
                    } else {
                        Moving::Poles
                    }
                });
            }
        })
        .wrap()
        .id("plan_head");
        // the plan: its base stays while poles move (they are drawn over it)
        let frame = self.frame();
        let plan_key = key_of(&(
            format!(
                "{:?}|{:?}|{}|{}",
                self.p.polygon, frame, self.p.width, self.p.depth
            ),
            theme_key,
            self.units == UnitSystem::Metric,
            format!(
                "{:?}",
                self.map.s.map((self.p.width / 2.0, self.p.depth / 2.0))
            ),
            self.sensors.plan().map_or(0, |p| Arc::as_ptr(p) as usize),
            self.sensors.s.show_all,
        ));
        let base = ui.resource("plan_svg", plan_key, |m, env| {
            Resource::svg(m.plan_svg(&svg_theme(env), false))
        });
        let map_moving = self.map.s.moving;
        let claims = if self.drawing {
            Claims::Tap
        } else if map_moving {
            Claims::Drag
        } else {
            Claims::Tap
        };
        ui.graphic("plan", [0.0, 0.0, frame.width, frame.height])
            .base(base)
            .overlay(self.overlay(&frame))
            .zoom()
            .claims(claims)
            .cursor(if self.drawing {
                "crosshair"
            } else if map_moving {
                "move"
            } else {
                ""
            })
            .alt(&d.plan_view)
            .hook("outdoor-plan")
            .fact("poles", self.p.poles.len())
            .fact(
                "selected",
                self.selected.map_or(String::new(), |i| (i + 1).to_string()),
            )
            .fact("polygon", self.p.polygon.as_ref().map_or(0, Vec::len))
            .on_handle(|m, grab, _| {
                let frame = m.frame();
                let at = frame.to_m(grab.x, grab.y);
                if let Some(i) = grab
                    .handle
                    .strip_prefix('p')
                    .and_then(|i| i.parse::<usize>().ok())
                {
                    match grab.phase {
                        PointerPhase::Down => {
                            m.selected = Some(i);
                            m.dragged = Some((i, false));
                        }
                        PointerPhase::Move | PointerPhase::Up => {
                            if !matches!(m.dragged, Some((j, _)) if j == i) {
                                m.dragged = Some((i, false));
                            }
                            if let Some((_, moved)) = m.dragged {
                                if !moved {
                                    m.keep_undo();
                                    m.dragged = Some((i, true));
                                }
                            }
                            let (x, y) = m.clamp(at);
                            if let Some(p) = m.p.poles.get_mut(i) {
                                (p.x, p.y) = (x, y);
                            }
                            if grab.phase == PointerPhase::Up {
                                m.dragged = None;
                            }
                        }
                        _ => m.dragged = None,
                    }
                } else if let Some(i) = grab
                    .handle
                    .strip_prefix('s')
                    .and_then(|i| i.parse::<usize>().ok())
                {
                    if matches!(grab.phase, PointerPhase::Move | PointerPhase::Up) {
                        let (x, y) = m.clamp(at);
                        m.sensors.moved(i, x, y);
                    }
                }
            })
            .on_pointer(|m, p, _| {
                let frame = m.frame();
                let at = frame.to_m(p.x, p.y);
                if m.drawing {
                    match p.phase {
                        PointerPhase::Tap => m.polygon_tap(at.0, at.1),
                        PointerPhase::DoubleTap => m.close_polygon(),
                        _ => {}
                    }
                    return;
                }
                if m.map.s.moving {
                    let anchor = (m.p.width / 2.0, m.p.depth / 2.0);
                    match p.phase {
                        PointerPhase::Down => {
                            m.map.drag_from(at);
                        }
                        PointerPhase::Move => m.map.drag_to(at, anchor),
                        PointerPhase::Up => {
                            m.map.drag_to(at, anchor);
                            m.map.drag_end();
                        }
                        PointerPhase::Cancel => m.map.drag_end(),
                        _ => {}
                    }
                    return;
                }
                // a tap beside every pole: none is selected
                if p.phase == PointerPhase::Tap {
                    m.selected = None;
                }
            });
        let per = self.p.arrangement.luminaires_per_pole();
        ui.hint(fill(
            &a.screen.placement,
            &[
                ("{poles}", self.p.poles.len().to_string()),
                ("{per}", per.to_string()),
                ("{total}", (self.p.poles.len() * per).to_string()),
            ],
        ))
        .id("placement");
        if self.drawing {
            ui.hint(&a.screen.polygon_hint).id("polygon_hint");
        } else {
            ui.hint(&a.screen.plan_hint).id("plan_hint");
        }
        if let Some(plan) = self.sensors.plan() {
            if plan.moved > 0 {
                ui.row(|ui| {
                    ui.hint(fill(&z.sensors.moved, &[("{n}", plan.moved.to_string())]))
                        .id("count");
                    ui.button("reset", format!("↺ {}", z.sensors.reset_moved))
                        .on_press(|m, _| m.sensors.s.moves = Default::default());
                })
                .id("sensors_moved");
            }
        }
        ui.scope(
            "sr",
            |m: &Self| &m.sensor_results,
            |m: &mut Self| &mut m.sensor_results,
            |ui| self.sensor_results.view(ui),
        );
        // the illuminance on the ground
        ui.row(|ui| {
            ui.heading(&a.combined).id("iso_title");
            ui.toggle("values", &a.screen.show_values, self.values)
                .enabled(self.opt.overlays.is_empty())
                .on_change(|m, on, _| m.values = on);
        })
        .wrap()
        .id("iso_head");
        let iso_key = key_of(&(
            self.rev,
            self.values,
            self.opt.rev,
            self.opt.overlays.clone(),
            theme_key,
            self.units == UnitSystem::Metric,
        ));
        let iso = ui.resource("iso_svg", iso_key, |m, env| {
            Resource::svg(m.iso_svg(&svg_theme(env), m.values, true))
        });
        if let Some(r) = self.result() {
            ui.graphic("iso", [0.0, 0.0, ISO.0, ISO.1])
                .base(iso)
                .zoom()
                .alt(&a.combined)
                .hook("outdoor-iso");
            self.stats(ui, r);
        }
        ui.scope(
            "nr",
            |m: &Self| &m.natural_results,
            |m: &mut Self| &mut m.natural_results,
            |ui| self.natural_results.view(ui),
        );
        self.exports(ui);
        self.views(ui);
    }

    fn stats(&self, ui: &mut Ui<'_, Self>, r: &AreaResult) {
        let env = ui.env();
        let (a, d) = (&env.locale.area_designer, &env.locale.designer);
        let u = self.units;
        let il = u.illuminance_label();
        let lux = |v: f64| format!("{:.1} {il}", u.convert_lux(v));
        let avg_min = if r.uniformity_avg_min.is_finite() {
            format!("{:.1}", r.uniformity_avg_min)
        } else {
            "∞".to_string()
        };
        let columns = (0..6)
            .map(|i| {
                let column = Column::new(format!("c{i}"), "");
                if i % 2 == 1 {
                    column.end()
                } else {
                    column
                }
            })
            .collect();
        ui.table(
            "stats",
            columns,
            vec![
                Row::new(
                    "lux",
                    vec![
                        d.min.clone(),
                        lux(r.min_lux),
                        d.avg.clone(),
                        lux(r.avg_lux),
                        d.max.clone(),
                        lux(r.max_lux),
                    ],
                ),
                Row::new(
                    "uniformity",
                    vec![
                        a.stats.u0.clone(),
                        format!("{:.3}", r.uniformity_min_avg),
                        a.stats.ud.clone(),
                        format!("{:.3}", r.uniformity_min_max),
                        a.stats.avg_min.clone(),
                        avg_min,
                    ],
                ),
            ],
        )
        .fact("min", format!("{:.4}", r.min_lux))
        .fact("avg", format!("{:.4}", r.avg_lux))
        .fact("max", format!("{:.4}", r.max_lux))
        .fact("u0", format!("{:.3}", r.uniformity_min_avg))
        .hook("outdoor-stats");
    }

    fn exports(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (a, d) = (&env.locale.area_designer, &env.locale.designer);
        let designed = self.result.is_some();
        ui.group("export", |ui| {
            let csv = ui.resource(
                "csv",
                key_of(&(self.rev, self.units == UnitSystem::Metric)),
                |m, _| Resource::Text {
                    mime: "text/csv".into(),
                    text: m
                        .result()
                        .map(|r| outdoor::grid_csv(r, m.units))
                        .unwrap_or_default(),
                },
            );
            let iso_file = ui.resource(
                "iso_file",
                key_of(&(
                    self.rev,
                    self.opt.rev,
                    self.opt.overlays.clone(),
                    self.units == UnitSystem::Metric,
                )),
                |m, _| Resource::svg(m.iso_svg(&SvgTheme::light(), false, true)),
            );
            let plan_file = ui.resource(
                "plan_file",
                key_of(&(
                    format!("{:?}|{:?}", self.p, self.selected),
                    self.units == UnitSystem::Metric,
                )),
                |m, _| Resource::svg(m.plan_svg(&SvgTheme::light(), true)),
            );
            let opt_csv = ui.resource(
                "opt_csv",
                key_of(&(self.opt.rev, self.units == UnitSystem::Metric)),
                |m, _| Resource::Text {
                    mime: "text/csv".into(),
                    text: outdoor::optimizer_csv(&m.opt.rows, m.units),
                },
            );
            let typst = ui.resource(
                "typst",
                key_of(&(
                    self.rev,
                    self.opt.rev,
                    format!("{:?}", self.p),
                    self.units == UnitSystem::Metric,
                )),
                |m, _| Resource::text(m.report()),
            );
            ui.row(|ui| {
                let save = |ui: &mut Ui<'_, Self>,
                            id: &str,
                            label: &str,
                            file: &'static str,
                            mime: &'static str,
                            res: String,
                            enabled: bool| {
                    ui.button(id, label)
                        .enabled(enabled)
                        .on_press(move |_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: file.into(),
                                mime: mime.into(),
                                resource: res.clone(),
                            })
                        });
                };
                save(
                    ui,
                    "csv",
                    &d.export_csv,
                    "illuminance_grid.csv",
                    "text/csv",
                    csv.id.clone(),
                    designed,
                );
                save(
                    ui,
                    "iso",
                    &a.export_iso_svg,
                    "illuminance_iso.svg",
                    "image/svg+xml",
                    iso_file.id.clone(),
                    designed,
                );
                save(
                    ui,
                    "plan",
                    &a.export_plan_svg,
                    "area_plan.svg",
                    "image/svg+xml",
                    plan_file.id.clone(),
                    true,
                );
                save(
                    ui,
                    "optimizer",
                    &a.export_optimizer,
                    "optimizer_results.csv",
                    "text/csv",
                    opt_csv.id.clone(),
                    !self.opt.rows.is_empty(),
                );
                let report = typst.id.clone();
                ui.button(
                    "report",
                    if self.report_busy {
                        &d.exporting_pdf
                    } else {
                        &d.export_pdf
                    },
                )
                .primary()
                .enabled(designed && !self.report_busy)
                .hook("outdoor-report")
                .on_press(move |m, cx| {
                    m.report_busy = true;
                    m.report_failed = false;
                    cx.effect(Effect::Report {
                        name: "area_design_report.pdf".into(),
                        typst: report.clone(),
                    });
                });
            })
            .wrap()
            .id("buttons");
            if self.report_failed {
                ui.notice("report_failed", &env.locale.ui.weighting.pdf_failed)
                    .tone(Tone::Warning);
            }
        })
        .hook("outdoor-export");
    }

    /// The area seen from the side (room view) or in 3D.
    fn views(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (a, d) = (&env.locale.area_designer, &env.locale.designer);
        let z = &env.locale.zonal_designer;
        let Some(_) = self.result() else {
            return;
        };
        let theme_key = (env.dark, env.has(CAP_CSS_VARIABLES));
        ui.group("views", |ui| {
            ui.choice(
                "view",
                "",
                match self.view {
                    View::Room => "room",
                    View::Scene => "scene",
                },
                vec![
                    Opt::new("room", &d.room_view),
                    Opt::new("scene", &a.screen.scene_3d),
                ],
            )
            .segmented()
            .on_change(|m, key, _| {
                m.view = if key == "room" {
                    View::Room
                } else {
                    View::Scene
                };
            });
            match self.view {
                View::Room => {
                    let room = ui.resource(
                        "room_svg",
                        key_of(&(self.rev, theme_key, self.units == UnitSystem::Metric)),
                        |m, env| Resource::svg(m.room_svg(&svg_theme(env))),
                    );
                    ui.graphic("room", [0.0, 0.0, ROOM.0, ROOM.1])
                        .base(room)
                        .zoom()
                        .alt(&d.room_view)
                        .hook("outdoor-room");
                    let file = ui.resource(
                        "room_file",
                        key_of(&(self.rev, self.units == UnitSystem::Metric)),
                        |m, _| Resource::svg(m.room_svg(&SvgTheme::light())),
                    );
                    let id = file.id.clone();
                    ui.button("save_room", &a.export_room_svg)
                        .on_press(move |_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: "area_room.svg".into(),
                                mime: "image/svg+xml".into(),
                                resource: id.clone(),
                            })
                        });
                }
                View::Scene => {
                    ui.row(|ui| {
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
                        ui.hint(&a.screen.turn_hint).id("hint");
                    })
                    .wrap()
                    .id("scene_options");
                    let picture = ui.resource(
                        "scene_svg",
                        key_of(&(
                            self.rev,
                            self.azimuth.to_bits(),
                            self.elevation.to_bits(),
                            self.cones,
                        )),
                        |m, _| Resource::svg(m.scene_svg()),
                    );
                    let id = picture.id.clone();
                    // dragged: across turns the scene, up and down tilts it
                    ui.graphic("scene", [0.0, 0.0, SCENE.0, SCENE.1])
                        .base(picture)
                        .claims(Claims::Drag)
                        .cursor("grab")
                        .zoom()
                        .fact("azimuth", format!("{:.0}", self.azimuth))
                        .fact("elevation", format!("{:.0}", self.elevation))
                        .hook("outdoor-scene")
                        .on_pointer(|m, p, _| match p.phase {
                            PointerPhase::Down => {
                                m.grab = Some(([p.x, p.y], m.azimuth, m.elevation))
                            }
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
                    ui.button("save_scene", &a.export_3d_svg)
                        .on_press(move |_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: "area_3d_scene.svg".into(),
                                mime: "image/svg+xml".into(),
                                resource: id.clone(),
                            })
                        });
                }
            }
        })
        .fact(
            "view",
            match self.view {
                View::Room => "room",
                View::Scene => "scene",
            },
        )
        .hook("outdoor-views");
    }
}

/// The colour of an optimizer row's contours (as `#rrggbb`).
fn outdoor_colour(i: usize) -> String {
    const COLOURS: [&str; 8] = [
        "#ff5050", "#50c8ff", "#ffc83c", "#78ff78", "#c878ff", "#ff9650", "#50ffc8", "#ff50c8",
    ];
    COLOURS[i % COLOURS.len()].to_string()
}

#[cfg(test)]
mod tests;
