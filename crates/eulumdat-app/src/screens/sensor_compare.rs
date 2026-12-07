//! Two presence or motion detectors compared under the same conditions
//! (mounting height, walking on the floor, seated presence on the
//! workplane): their detection areas overlaid, polar and cartesian
//! overlays of the detection volumes, the range over the mounting height,
//! how many of each a room needs, the numbers with Δ %, a report.
//!
//! The numbers and pictures are the core's (`eulumdat::sensor::compare`);
//! the sensors are the app's ([`crate::app::AppCtx`]) or a host's
//! ([`SensorCompare::hosted`]).

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::diagram::{CartesianDiagram, PolarDiagram, SvgTheme};
use eulumdat::sensor::compare::{
    height_chart_svg, plan_overlay_svg, room_check, CompareConditions, HeightChartLabels,
    RoomCheck, SensorComparison, SideValues,
};
use eulumdat::sensor::coverage::{CoverageRoom, DEFAULT_WALL_MARGIN};
use eulumdat::sensor::en15193::{OccupancyControl, SpaceType};
use eulumdat::sensor::{diagrams, DetectionVolume, Motion, Quality, SensorFile};
use eulumdat::Significance;
use eulumdat_i18n::UiSensor;

use super::sensors::add_demo_sensors;
use super::svg_theme;
use crate::app::Opened;
use crate::sensors::{demo_sensor_index, demo_sensor_name, demo_sensors, SensorData, SensorEntry};
use crate::ui::{
    fmt, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui,
};

/// What the screen asks of a host that brings the sensors.
pub mod intent {
    /// Put the demo sensors into the host's sensor list.
    pub const LOAD_DEMO_SENSORS: &str = super::super::sensors::intent::LOAD_DEMO_SENSORS;
    /// A file was picked or dropped: the host opens it its own way (it may
    /// be a GLDF, a luminaire). Argument: `{"token": "…", "name": "…"}`.
    pub const OPEN_FILE: &str = "open_file";
    /// Copy a link to this comparison. Argument: `{"hash": "#tab=…"}`.
    pub const COPY_LINK: &str = "copy_link";
}

/// Where a link to a comparison leads when no host says otherwise.
const SITE: &str = "https://candelabra.eu/app/";

/// A view of the comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Plan,
    Polar,
    Cartesian,
    Height,
    Room,
}

impl View {
    pub const ALL: [View; 5] = [
        View::Plan,
        View::Polar,
        View::Cartesian,
        View::Height,
        View::Room,
    ];

    /// Its name in links (`sview=`).
    pub fn id(self) -> &'static str {
        match self {
            View::Plan => "plan",
            View::Polar => "polar",
            View::Cartesian => "cartesian",
            View::Height => "height",
            View::Room => "room",
        }
    }

    pub fn from_id(id: &str) -> Option<View> {
        View::ALL.into_iter().find(|v| v.id() == id)
    }

    /// It has a cut through one C-plane.
    fn cut(self) -> bool {
        matches!(self, View::Plan | View::Polar | View::Cartesian)
    }

    /// The picture's size as it is made (none: the room check is a table).
    fn size(self) -> Option<(f64, f64)> {
        match self {
            View::Plan => Some((520.0, 520.0)),
            View::Polar => Some((500.0, 500.0)),
            View::Cartesian => Some((640.0, 400.0)),
            View::Height => Some((680.0, 400.0)),
            View::Room => None,
        }
    }
}

fn motion_label(l: &UiSensor, m: Motion) -> String {
    match m {
        Motion::Tangential => l.tangential.clone(),
        Motion::Radial => l.radial.clone(),
        Motion::Presence => l.presence.clone(),
    }
}

fn motion_id(m: Motion) -> &'static str {
    match m {
        Motion::Tangential => "tangential",
        Motion::Radial => "radial",
        Motion::Presence => "presence",
    }
}

fn motion_of(id: &str) -> Option<Motion> {
    Motion::ALL.into_iter().find(|m| motion_id(*m) == id)
}

fn quality_mark(q: Option<Quality>) -> &'static str {
    match q {
        Some(Quality::Interpolated) => " (i)",
        Some(Quality::Extrapolated) => " (e)",
        _ => "",
    }
}

/// What is computed from the two sensors and the conditions.
#[derive(Clone, Default)]
struct Computed {
    /// The pair and conditions it was made for.
    of: Option<(SensorData, SensorData, u64)>,
    a: Option<Arc<SensorFile>>,
    b: Option<Arc<SensorFile>>,
    comparison: Option<Arc<SensorComparison>>,
    /// Motion types both have (polar and cartesian need both volumes).
    shared: Vec<Motion>,
    sensxml: bool,
    /// Both volumes of the motion type shown, and that type.
    volumes: Option<(Motion, Arc<DetectionVolume>, Arc<DetectionVolume>)>,
    /// The room check and what it was made for.
    room: Option<(u64, Option<RoomCheck>, Option<RoomCheck>)>,
    /// Counts what the pictures depend on beyond the inputs.
    shown: u64,
}

/// The screen's state.
#[derive(Clone)]
pub struct SensorCompare {
    /// A host brings the sensors (its own list; the app's else).
    pub hosted: bool,
    pub sensors: Vec<SensorEntry>,
    /// The two compared, by name (held to sensors that are listed).
    pub a: Option<String>,
    pub b: Option<String>,
    /// A sensor to compare with as soon as it is listed (it was just
    /// opened), and a pair to compare.
    pending: Option<String>,
    pending_pair: Option<(String, String)>,
    /// The link named demo sensors (`sa`, `sb`): they must be at hand.
    demo_link: bool,
    pub view: View,
    /// Mounting height and workplane (m), SensXML planning shapes.
    pub mount: f64,
    pub workplane: f64,
    pub planning: bool,
    /// The C-plane of the cut (°) and the motion type of the overlays.
    pub c_plane: f64,
    pub motion: Motion,
    /// Range over height: from, to (m).
    pub h_min: f64,
    pub h_max: f64,
    /// Room check.
    pub room_l: f64,
    pub room_w: f64,
    pub room_motion: Motion,
    pub control: OccupancyControl,
    pub space: SpaceType,
    pub price: Option<f64>,
    pub report_busy: bool,
    /// Files the shell is reading for the app: name, token.
    reading: Vec<(String, String)>,
    /// What went wrong with the last file.
    pub error: String,
    computed: Computed,
}

impl Default for SensorCompare {
    fn default() -> Self {
        Self {
            hosted: false,
            sensors: Vec::new(),
            a: None,
            b: None,
            pending: None,
            pending_pair: None,
            demo_link: false,
            view: View::default(),
            mount: 3.0,
            workplane: 0.8,
            planning: false,
            c_plane: 0.0,
            motion: Motion::Tangential,
            h_min: 2.0,
            h_max: 15.0,
            room_l: 10.0,
            room_w: 8.0,
            room_motion: Motion::Presence,
            control: OccupancyControl::AutoOnAutoOff,
            space: SpaceType::OfficeOverall,
            price: None,
            report_busy: false,
            reading: Vec::new(),
            error: String::new(),
            computed: Computed::default(),
        }
    }
}

impl SensorCompare {
    /// A screen whose sensors the host brings (`sensors`).
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// The state a link asks for (`sa=demo0&sb=demo2&smount=3&swp=0.8&
    /// scplane=30&sview=polar`); the demo sensors it names are given back
    /// by [`Self::wants_demo`].
    pub fn from_link(link: &LinkPairs) -> Self {
        let mut s = Self::default();
        let demo = |v: &str| {
            v.strip_prefix("demo")
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(demo_sensor_name)
                .map(str::to_string)
        };
        let number = |v: &str| v.parse::<f64>().ok().filter(|v| v.is_finite());
        // (`a`, `b`: two sensors at hand by their names, e.g. from the
        // overview)
        let mut named: (Option<String>, Option<String>) = (None, None);
        for (key, value) in link {
            match key.as_str() {
                "sa" => s.a = demo(value),
                "sb" => s.b = demo(value),
                "a" => named.0 = Some(value.clone()),
                "b" => named.1 = Some(value.clone()),
                "sview" => s.view = View::from_id(value).unwrap_or_default(),
                "smount" => s.mount = number(value).map_or(s.mount, |v| v.clamp(1.0, 20.0)),
                "swp" => s.workplane = number(value).map_or(s.workplane, |v| v.clamp(0.0, 3.0)),
                "scplane" => s.c_plane = number(value).map_or(0.0, |v| v.rem_euclid(360.0)),
                _ => {}
            }
        }
        s.demo_link = s.a.is_some() || s.b.is_some();
        if let (Some(a), Some(b)) = (&s.a, &s.b) {
            s.pending_pair = Some((a.clone(), b.clone()));
        }
        if let (Some(a), Some(b)) = named {
            s.pending_pair = Some((a, b));
        }
        s
    }

    /// The link names demo sensors: they must be at hand.
    pub fn wants_demo(&self) -> bool {
        self.demo_link
    }

    /// Compare with this sensor as soon as it is listed (it was just
    /// opened): it becomes B, unless it is A.
    pub fn pick(&mut self, name: impl Into<String>) {
        self.pending = Some(name.into());
    }

    /// Compare these two as soon as both are listed.
    pub fn pair(&mut self, a: impl Into<String>, b: impl Into<String>) {
        self.pending_pair = Some((a.into(), b.into()));
    }

    pub fn comparison(&self) -> Option<&SensorComparison> {
        self.computed.comparison.as_deref()
    }

    /// The room check of both (when the room view is shown).
    pub fn room(&self) -> Option<(Option<RoomCheck>, Option<RoomCheck>)> {
        self.computed.room.map(|(_, a, b)| (a, b))
    }

    /// A file was picked or dropped: a host opens it its own way (it may be
    /// a GLDF or a luminaire); alone, the shell reads it for the app.
    fn take_file(&mut self, name: &str, token: &str, cx: &mut Cx<'_, Self>) {
        self.error.clear();
        if self.hosted {
            cx.intent_with(
                intent::OPEN_FILE,
                serde_json::json!({ "token": token, "name": name }),
            );
        } else {
            self.reading.push((name.to_string(), token.to_string()));
            cx.effect(Effect::ReadFile {
                token: token.to_string(),
            });
        }
    }

    fn conditions(&self) -> CompareConditions {
        CompareConditions {
            mount: self.mount,
            walk_plane: 0.0,
            presence_plane: self.workplane,
            planning: self.planning,
        }
    }

    fn entry(&self, name: &Option<String>) -> Option<&SensorEntry> {
        let name = name.as_ref()?;
        self.sensors.iter().find(|e| &e.name == name)
    }

    /// The link to this comparison (demo sensors only travel in one).
    pub fn share_hash(&self) -> Option<String> {
        let index = |name: &Option<String>| name.as_deref().and_then(demo_sensor_index);
        let (a, b) = (index(&self.a)?, index(&self.b)?);
        Some(format!(
            "#tab=compare&cmpkind=sensors&sa=demo{a}&sb=demo{b}&smount={:.1}&swp={:.2}&scplane={:.0}&sview={}",
            self.mount,
            self.workplane,
            self.c_plane,
            self.view.id()
        ))
    }

    /// Hold A and B to listed sensors and take what was asked for.
    fn pin(&mut self) {
        let names: Vec<String> = self.sensors.iter().map(|e| e.name.clone()).collect();
        let listed = |n: &Option<String>| n.as_ref().is_some_and(|n| names.contains(n));
        if !listed(&self.a) {
            self.a = names.first().cloned();
        }
        if !listed(&self.b) {
            self.b = names.get(1).or(names.first()).cloned();
        }
        if let Some((a, b)) = &self.pending_pair {
            if names.contains(a) && names.contains(b) {
                self.a = Some(a.clone());
                self.b = Some(b.clone());
                self.pending_pair = None;
            }
        }
        if let Some(pick) = &self.pending {
            if names.contains(pick) {
                if self.a.as_ref() != Some(pick) {
                    self.b = Some(pick.clone());
                }
                self.pending = None;
            }
        }
    }

    fn compute(&mut self) {
        let (Some(ea), Some(eb)) = (self.entry(&self.a).cloned(), self.entry(&self.b).cloned())
        else {
            self.computed = Computed::default();
            return;
        };
        let key = key_of(&(
            &ea.name,
            &eb.name,
            self.mount.to_bits(),
            self.workplane.to_bits(),
            self.planning,
        ));
        let same = self
            .computed
            .of
            .as_ref()
            .is_some_and(|(a, b, k)| *a == ea.data && *b == eb.data && *k == key);
        if !same {
            let (a, b) = (Arc::new(ea.data.to_core()), Arc::new(eb.data.to_core()));
            let comparison = SensorComparison::new(&a, &b, &self.conditions(), &ea.name, &eb.name);
            let shared = comparison
                .rows
                .iter()
                .filter(|r| r.a.is_some() && r.b.is_some())
                .map(|r| r.motion)
                .collect();
            self.computed = Computed {
                of: Some((ea.data.clone(), eb.data.clone(), key)),
                sensxml: a.is_sensxml() || b.is_sensxml(),
                a: Some(a),
                b: Some(b),
                comparison: Some(Arc::new(comparison)),
                shared,
                volumes: None,
                room: None,
                shown: self.computed.shown + 1,
            };
        }
        // the volumes of the motion type shown (polar, cartesian)
        let motion = if self.computed.shared.contains(&self.motion) {
            Some(self.motion)
        } else {
            self.computed.shared.first().copied()
        };
        let wanted = matches!(self.view, View::Polar | View::Cartesian)
            .then_some(motion)
            .flatten();
        if self.computed.volumes.as_ref().map(|v| v.0) != wanted {
            self.computed.volumes = wanted.and_then(|m| {
                let (a, b) = (self.computed.a.as_ref()?, self.computed.b.as_ref()?);
                Some((
                    m,
                    Arc::new(a.motion_volume(m, self.planning)?),
                    Arc::new(b.motion_volume(m, self.planning)?),
                ))
            });
            self.computed.shown += 1;
        }
        // the room check, where it is shown
        if self.view == View::Room {
            let room_key = key_of(&(
                key,
                self.room_l.to_bits(),
                self.room_w.to_bits(),
                motion_id(self.room_motion),
                self.control.key(),
                self.space.key(),
            ));
            if self.computed.room.map(|r| r.0) != Some(room_key) {
                let c = self.conditions();
                let room = CoverageRoom {
                    length: self.room_l,
                    width: self.room_w,
                    mount_height: c.mount,
                    walk_plane: c.walk_plane,
                    presence_plane: c.presence_plane,
                    margin: DEFAULT_WALL_MARGIN,
                };
                let control = Some((self.control, self.space, true));
                let check = |file: &Option<Arc<SensorFile>>| {
                    file.as_ref().and_then(|f| {
                        room_check(f, &room, c.planning, self.room_motion, 100, control)
                    })
                };
                let (ra, rb) = (check(&self.computed.a), check(&self.computed.b));
                self.computed.room = Some((room_key, ra, rb));
            }
        }
    }

    /// The picture of the view shown.
    fn svg(&self, env: &Env, theme: &SvgTheme) -> String {
        let (Some(a), Some(b)) = (&self.computed.a, &self.computed.b) else {
            return String::new();
        };
        let theme = diagrams::sensor_theme(theme);
        let (la, lb) = (
            self.a.clone().unwrap_or_default(),
            self.b.clone().unwrap_or_default(),
        );
        let l = &env.locale.ui.sensor;
        let label = |m: Motion| motion_label(l, m);
        let Some((w, h)) = self.view.size() else {
            return String::new();
        };
        match self.view {
            View::Plan => plan_overlay_svg(
                a,
                b,
                &self.conditions(),
                &Motion::ALL,
                w,
                &theme,
                &label,
                Some(self.c_plane),
            ),
            View::Polar => self
                .computed
                .volumes
                .as_ref()
                .map(|(_, va, vb)| {
                    PolarDiagram::to_overlay_svg(
                        &PolarDiagram::from_eulumdat_for_plane(va.ldt(), self.c_plane),
                        &PolarDiagram::from_eulumdat_for_plane(vb.ldt(), self.c_plane),
                        w,
                        h,
                        &theme,
                        &la,
                        &lb,
                    )
                })
                .unwrap_or_default(),
            View::Cartesian => self
                .computed
                .volumes
                .as_ref()
                .map(|(_, va, vb)| {
                    CartesianDiagram::to_overlay_svg(
                        &CartesianDiagram::from_eulumdat_for_plane(va.ldt(), self.c_plane, w, h),
                        &CartesianDiagram::from_eulumdat_for_plane(vb.ldt(), self.c_plane, w, h),
                        w,
                        h,
                        &theme,
                        &la,
                        &lb,
                    )
                })
                .unwrap_or_default(),
            View::Height => {
                let s = &env.locale.ui.sensor_compare;
                let labels = HeightChartLabels {
                    x_axis: s.height_x.clone(),
                    y_axis: s.height_y.clone(),
                    measured: s.measured.clone(),
                };
                let (lo, hi) = (self.h_min, self.h_max);
                height_chart_svg(
                    a,
                    b,
                    &self.conditions(),
                    &Motion::ALL,
                    (lo.min(hi - 0.5), hi.max(lo + 0.5)),
                    w,
                    h,
                    &theme,
                    &labels,
                    &label,
                    &la,
                    &lb,
                )
            }
            View::Room => String::new(),
        }
    }

    /// The report's Typst source.
    fn report(&self, env: &Env) -> String {
        let (Some(a), Some(b)) = (&self.computed.a, &self.computed.b) else {
            return String::new();
        };
        let demo = |name: &Option<String>| name.as_deref().and_then(demo_sensor_index).is_some();
        let options = eulumdat_typst::SensorCompareOptions {
            label_a: self.a.clone().unwrap_or_default(),
            label_b: self.b.clone().unwrap_or_default(),
            conditions: self.conditions(),
            c_plane: self.c_plane,
            motion: self.motion,
            heights: (self.h_min, self.h_max),
            room: Some(eulumdat_typst::CompareRoom {
                length: self.room_l,
                width: self.room_w,
                motion: self.room_motion,
                control: self.control,
                space: self.space,
                hold_ok: true,
                price: self.price,
            }),
            date: env.today.clone(),
            demo: demo(&self.a) || demo(&self.b),
        };
        eulumdat_typst::generate_sensor_comparison_report(a, b, &options)
    }
}

impl Screen for SensorCompare {
    const ROUTE: &'static str = "sensor-compare";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let screen = Self::from_link(link);
        if screen.wants_demo() {
            add_demo_sensors(&env.app);
        }
        screen
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            self.sensors = cx.env.app.read(|app| app.sensors.clone());
        }
        self.pin();
        self.compute();
    }

    fn link(&self) -> LinkPairs {
        let Some(hash) = self.share_hash() else {
            return vec![("sview".to_string(), self.view.id().to_string())];
        };
        hash.trim_start_matches('#')
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .filter(|(k, _)| !matches!(*k, "tab" | "cmpkind"))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        // a file read for the app: a sensor joins its list and is compared
        let Some(at) = self
            .reading
            .iter()
            .position(|(_, token)| name == format!("file:{token}"))
        else {
            return;
        };
        let (file, _) = self.reading.remove(at);
        if bytes.is_empty() {
            self.error = format!("{file}: could not be read");
            return;
        }
        match cx.env.app.open_file(&file, &bytes) {
            Ok(Opened::Sensor) => self.pick(file),
            // (a luminaire, a spectrum, a project, a 3D model: the app's
            // now, nothing to compare here)
            Ok(Opened::Luminaire | Opened::Spectrum | Opened::Project | Opened::Model) => {}
            Err(why) => self.error = why,
        }
    }

    fn data(&mut self, name: &str, _data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        if name == "report" {
            self.report_busy = false;
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let s = &t.ui.sensor_compare;
        let ls = &t.ui.sensor;
        // (a host with projects also takes GLDF containers)
        let accept: &[&str] = if self.hosted {
            &[".ldt", ".xml", ".json", ".gldf"]
        } else {
            &[".ldt", ".xml"]
        };
        {
            let screen = ui
                .screen()
                .accept(accept)
                .on_file(|m, file, cx| m.take_file(file.name, file.token, cx));
            if !self.hosted {
                screen.title(&s.title);
            }
        }
        if self.hosted {
            ui.heading(&s.title).id("heading");
        }
        ui.hint(&s.intro).id("intro");

        // ---- the two, and where more come from
        let options = || -> Vec<Opt> {
            self.sensors
                .iter()
                .map(|e| Opt::new(&e.name, &e.name))
                .collect()
        };
        ui.row(|ui| {
            ui.choice(
                "a",
                format!("A · {}", s.sensor_a),
                self.a.as_deref().unwrap_or_default(),
                options(),
            )
            .on_change(|m, name, _| m.a = Some(name.to_string()));
            ui.button("swap", "⇄").help(&s.swap).on_press(|m, _| {
                std::mem::swap(&mut m.a, &mut m.b);
            });
            ui.choice(
                "b",
                format!("B · {}", s.sensor_b),
                self.b.as_deref().unwrap_or_default(),
                options(),
            )
            .on_change(|m, name, _| m.b = Some(name.to_string()));
        })
        .wrap()
        .id("pick");
        ui.row(|ui| {
            ui.hint(&s.drop_hint).id("drop_hint");
            ui.file_pick("open", &s.open_files)
                .accept(accept)
                .multiple()
                .on_file(|m, file, cx| m.take_file(file.name, file.token, cx));
            ui.button("demo", &ls.demo).on_press(|m, cx| {
                if m.hosted {
                    for demo in demo_sensors() {
                        if !m.sensors.iter().any(|e| e.name == demo.name) {
                            m.sensors.push(demo);
                        }
                    }
                    cx.intent(intent::LOAD_DEMO_SENSORS);
                } else {
                    add_demo_sensors(&cx.env.app);
                }
            });
        })
        .wrap()
        .id("more");
        if !self.error.is_empty() {
            ui.notice("error", &self.error).tone(Tone::Error);
        }
        if self.sensors.len() < 2 {
            ui.notice("need_two", &s.need_two);
        }
        let Some(comparison) = self.comparison() else {
            return;
        };

        // ---- the conditions both are read under
        ui.grid(230.0, |ui| {
            ui.slider("mount", &s.mount, self.mount, 1.0..=15.0)
                .step(0.1)
                .unit("m")
                .live()
                .on_change(|m, v, _| m.mount = v);
            ui.number("workplane", &s.workplane, self.workplane)
                .range(0.0..=3.0)
                .step(0.05)
                .unit("m")
                .on_change(|m, v, _| m.workplane = v);
        })
        .id("conditions");
        if self.computed.sensxml {
            ui.toggle("planning", &ls.planning, self.planning)
                .on_change(|m, on, _| m.planning = on);
        }

        // ---- the view and what it lets the user set
        let views = View::ALL
            .into_iter()
            .map(|v| {
                Opt::new(
                    v.id(),
                    match v {
                        View::Plan => &s.view_plan,
                        View::Polar => &s.view_polar,
                        View::Cartesian => &s.view_cartesian,
                        View::Height => &s.view_height,
                        View::Room => &s.view_room,
                    },
                )
            })
            .collect();
        ui.choice("view", "", self.view.id(), views)
            .chips()
            .on_change(|m, key, _| {
                if let Some(view) = View::from_id(key) {
                    m.view = view;
                }
            });
        if self.view.cut() {
            ui.grid(230.0, |ui| {
                ui.slider("cplane", &t.diagram.axis.c_plane, self.c_plane, 0.0..=355.0)
                    .step(5.0)
                    .shown_as(format!("C {:.0}°", self.c_plane))
                    .live()
                    .on_change(|m, v, _| m.c_plane = v);
            })
            .id("cut");
            if self.view != View::Plan && !self.computed.shared.is_empty() {
                let shown = self.computed.volumes.as_ref().map(|v| v.0);
                let motions = self
                    .computed
                    .shared
                    .iter()
                    .map(|m| Opt::new(motion_id(*m), motion_label(ls, *m)))
                    .collect();
                ui.choice(
                    "motion",
                    &s.motion,
                    shown.map(motion_id).unwrap_or_default(),
                    motions,
                )
                .segmented()
                .on_change(|m, key, _| {
                    if let Some(motion) = motion_of(key) {
                        m.motion = motion;
                    }
                });
            }
        }
        if self.view == View::Height {
            ui.grid(150.0, |ui| {
                ui.number("h_min", format!("{} ≥", s.heights), self.h_min)
                    .range(0.5..=30.0)
                    .step(0.5)
                    .unit("m")
                    .on_change(|m, v, _| m.h_min = v);
                ui.number("h_max", format!("{} ≤", s.heights), self.h_max)
                    .range(1.0..=40.0)
                    .step(0.5)
                    .unit("m")
                    .on_change(|m, v, _| m.h_max = v);
            })
            .id("heights");
        }
        if self.view == View::Room {
            let z = &t.zonal_designer.sensors;
            ui.grid(170.0, |ui| {
                ui.number("room_l", &s.room_length, self.room_l)
                    .range(1.0..=200.0)
                    .step(0.5)
                    .unit("m")
                    .on_change(|m, v, _| m.room_l = v);
                ui.number("room_w", &s.room_width, self.room_w)
                    .range(1.0..=200.0)
                    .step(0.5)
                    .unit("m")
                    .on_change(|m, v, _| m.room_w = v);
                let motions = Motion::ALL
                    .into_iter()
                    .map(|m| Opt::new(motion_id(m), motion_label(ls, m)))
                    .collect();
                ui.choice(
                    "room_motion",
                    &s.plan_for,
                    motion_id(self.room_motion),
                    motions,
                )
                .on_change(|m, key, _| {
                    if let Some(motion) = motion_of(key) {
                        m.room_motion = motion;
                    }
                });
                let controls = OccupancyControl::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, c)| {
                        Opt::new(
                            c.key(),
                            z.controls
                                .get(i)
                                .cloned()
                                .unwrap_or_else(|| c.label().to_string()),
                        )
                    })
                    .collect();
                ui.choice("control", &z.control, self.control.key(), controls)
                    .on_change(|m, key, _| {
                        if let Some(control) = OccupancyControl::from_key(key) {
                            m.control = control;
                        }
                    });
                let spaces = SpaceType::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, sp)| {
                        Opt::new(
                            sp.key(),
                            z.spaces
                                .get(i)
                                .cloned()
                                .unwrap_or_else(|| sp.label().to_string()),
                        )
                    })
                    .collect();
                ui.choice("space", &z.space, self.space.key(), spaces)
                    .on_change(|m, key, _| {
                        if let Some(space) = SpaceType::from_key(key) {
                            m.space = space;
                        }
                    });
                // (empty: no price, no cost line)
                let price = self.price.map_or(String::new(), |p| format!("{p}"));
                ui.text("price", &s.price, &price).on_change(|m, text, _| {
                    m.price = crate::ui::parse_number(text).filter(|p| *p >= 0.0);
                });
            })
            .id("room_set");
        }

        // ---- the picture, or the room check's table
        if let Some(size) = self.view.size() {
            let key = key_of(&(
                self.computed.shown,
                self.view,
                self.c_plane.to_bits(),
                (self.h_min.to_bits(), self.h_max.to_bits()),
                (env.dark, &env.lang),
            ));
            ui.svg("diagram", size, key, |m, env| {
                Resource::svg(m.svg(env, &svg_theme(env)))
            })
            .wheel_zoom()
            .height(560.0)
            .fact("view", self.view.id());
        } else if let Some((ra, rb)) = self.room() {
            let number = |v: f64, places: usize| fmt::number(v, places, env.decimal_comma);
            // fewer sensors is the better one
            let better = match (&ra, &rb) {
                (Some(a), Some(b)) if a.count != b.count => Some(b.count < a.count),
                _ => None,
            };
            let column = |r: &Option<RoomCheck>, best: bool| -> Vec<String> {
                let Some(r) = r else {
                    return vec![s.not_detected.clone(); 6];
                };
                vec![
                    format!(
                        "{} ({} × {}{}){}{}",
                        r.count,
                        r.nx,
                        r.ny,
                        if r.rotation != 0.0 {
                            format!(", {}", s.turned)
                        } else {
                            String::new()
                        },
                        if r.reached {
                            String::new()
                        } else {
                            format!(" · {}", s.not_reached)
                        },
                        if best { " ✓" } else { "" }
                    ),
                    format!("{} %", number(r.covered * 100.0, 1)),
                    format!("{} %", number(r.overlap * 100.0, 1)),
                    format!("{} m²", number(r.m2_per_sensor, 1)),
                    r.fo.map(|f| number(f.f_o, 2)).unwrap_or_default(),
                    self.price
                        .map(|p| number(p * r.count as f64, 0))
                        .unwrap_or_else(|| "–".into()),
                ]
            };
            let (ca, cb) = (
                column(&ra, better == Some(false)),
                column(&rb, better == Some(true)),
            );
            let names = [
                &s.row_sensors,
                &s.row_covered,
                &s.row_overlap,
                &s.row_m2,
                &s.row_fo,
                &s.row_cost,
            ];
            let ids = ["sensors", "covered", "overlap", "m2", "fo", "cost"];
            let rows = (0..6)
                .map(|i| Row::new(ids[i], vec![names[i].clone(), ca[i].clone(), cb[i].clone()]))
                .collect();
            let name = |n: &Option<String>| n.clone().unwrap_or_default();
            ui.table(
                "room",
                vec![
                    Column::new("what", " "),
                    Column::new("a", format!("A · {}", name(&self.a))).end(),
                    Column::new("b", format!("B · {}", name(&self.b))).end(),
                ],
                rows,
            )
            .fact(
                "better",
                match better {
                    Some(true) => "b",
                    Some(false) => "a",
                    None => "",
                },
            );
        }
        ui.hint(match self.view {
            View::Plan => &s.plan_note,
            View::Polar | View::Cartesian => &s.angular_note,
            View::Height => &s.height_note,
            View::Room => &s.room_note,
        })
        .id("view_note");

        // ---- the numbers
        let cell = |v: Option<SideValues>, value: fn(&SideValues) -> f64, unit: &str| match v {
            Some(x) if x.detected => format!(
                "{} {unit}{}",
                fmt::number(value(&x), 2, env.decimal_comma),
                quality_mark(x.quality)
            ),
            Some(_) => s.not_detected.clone(),
            None => s.no_data.clone(),
        };
        let percent = |d: Option<f64>| d.map_or("–".to_string(), |d| format!("{d:+.0} %"));
        let rows = comparison
            .rows
            .iter()
            .map(|r| {
                Row::new(
                    motion_id(r.motion),
                    vec![
                        motion_label(ls, r.motion),
                        format!("{} m", fmt::number(r.plane, 2, env.decimal_comma)),
                        cell(r.a, |x| x.max_range, "m"),
                        cell(r.b, |x| x.max_range, "m"),
                        percent(r.delta_pct(|x| x.max_range)),
                        cell(r.a, |x| x.area_m2, "m²"),
                        cell(r.b, |x| x.area_m2, "m²"),
                        percent(r.delta_pct(|x| x.area_m2)),
                    ],
                )
                .tone(match r.area_significance() {
                    Some(Significance::Minor) => Tone::Accent,
                    Some(Significance::Moderate) => Tone::Warning,
                    Some(Significance::Major) => Tone::Error,
                    _ => Tone::Normal,
                })
            })
            .collect();
        ui.table(
            "numbers",
            vec![
                Column::new("motion", &s.col_motion),
                Column::new("plane", &s.col_plane).end(),
                Column::new("range_a", format!("A · {}", s.col_range)).end(),
                Column::new("range_b", format!("B · {}", s.col_range)).end(),
                Column::new("range_delta", &s.delta).end(),
                Column::new("area_a", format!("A · {}", s.col_area)).end(),
                Column::new("area_b", format!("B · {}", s.col_area)).end(),
                Column::new("area_delta", &s.delta).end(),
            ],
            rows,
        );
        ui.hint(&s.quality_note).id("quality_note");

        // ---- the report, a link
        let hash = self.share_hash();
        ui.row(|ui| {
            ui.button(
                "report",
                if self.report_busy {
                    "…".to_string()
                } else {
                    format!("📄 {}", s.report)
                },
            )
            .primary()
            .enabled(!self.report_busy)
            .on_press(|m, cx| {
                m.report_busy = true;
                cx.effect(Effect::Report {
                    name: "sensor_comparison.pdf".into(),
                    typst: "typst".into(),
                });
            });
            let copied = s.copied.clone();
            ui.button("share", format!("🔗 {}", s.share))
                .enabled(hash.is_some())
                .on_press(move |m, cx| {
                    let Some(hash) = m.share_hash() else {
                        return;
                    };
                    if m.hosted {
                        cx.intent_with(intent::COPY_LINK, serde_json::json!({ "hash": hash }));
                    } else {
                        cx.effect(Effect::CopyText {
                            text: format!("{SITE}{hash}"),
                        });
                    }
                    cx.toast(&copied);
                });
        })
        .wrap()
        .id("out");
        ui.resource(
            "typst",
            key_of(&(
                self.computed.shown,
                self.c_plane.to_bits(),
                (self.h_min.to_bits(), self.h_max.to_bits()),
                (self.room_l.to_bits(), self.room_w.to_bits()),
                (motion_id(self.motion), motion_id(self.room_motion)),
                (self.control.key(), self.space.key()),
                self.price.map(f64::to_bits),
                &env.today,
            )),
            |m, env| Resource::text(m.report(env)),
        );
        if hash.is_none() {
            ui.hint(&s.link_note).id("link_note");
        }
        ui.hint(&s.method).id("method");
    }
}

#[cfg(test)]
mod tests;
