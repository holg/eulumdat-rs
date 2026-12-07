//! Detectors planned in a room or on an open area, as two parts of a
//! designer: [`SensorPlanning`] (which sensor, how it is placed, what it is
//! planned for, indoors the inputs of the energy estimate; it also makes
//! the plan) and [`SensorPlanResults`] (what the plan detects, the
//! estimate). The arithmetic and the wording of the report are
//! [`crate::sensor_plan`].
//!
//! Fragments: a designer brings the room or area ([`Site`]) and the
//! sensors on offer, takes the plan for its drawing and its link, and
//! hands it to the results. By themselves they plan a room of a link (the
//! Interior designer's keys) with the app's sensors.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::area::AreaPolygon;
use eulumdat::sensor::coverage::{CoverageRoom, PlaneAreas};
use eulumdat::sensor::en15193::{OccupancyControl, SpaceType, MIN_COVERAGE};
use eulumdat::sensor::{Motion, SensorFile, TRACE_COLORS};

use super::sensors::add_demo_sensors;
use crate::sensor_plan::{
    compute_energy, cut, finish, motion_from_key, motion_key, motion_label, place, AutoOutcome,
    Placed, Placement, SensorEnergy, SensorPlan, Settings,
};
use crate::sensors::{demo_sensors, SensorEntry};
use crate::ui::{fill, key_of, Column, Cx, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui};

/// What the fragments ask their host to do.
pub mod intent {
    /// Add the demo sensors to the host's list.
    pub const LOAD_DEMO_SENSORS: &str = "load_demo_sensors";
}

/// Where the sensors are planned: a room (or an open area's bounds), from
/// (0, 0).
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    /// Along x and along y (m).
    pub length: f64,
    pub width: f64,
    /// Height of the sensors above the floor (m).
    pub mount: f64,
    /// Plane of seated presence (m; the ground outdoors).
    pub workplane: f64,
    /// The floor's outline inside the bounds (`None`: all of it).
    pub outline: Option<Arc<Vec<(f64, f64)>>>,
    /// Where the luminaires (the poles) are: "one per luminaire".
    pub luminaires: Arc<Vec<(f64, f64)>>,
    /// Installed power (W) for the energy estimate.
    pub power_w: f64,
}

impl Site {
    fn room(&self, margin: f64) -> CoverageRoom {
        CoverageRoom {
            length: self.length,
            width: self.width,
            mount_height: self.mount,
            walk_plane: 0.0,
            presence_plane: self.workplane,
            margin,
        }
    }

    /// A point lies on the floor (inside the outline; in a room without
    /// one, inside the walls; an open area without one has no edge).
    fn inside(&self, outdoor: bool) -> impl Fn(f64, f64) -> bool + '_ {
        let polygon = self
            .outline
            .as_ref()
            .map(|o| AreaPolygon::new(o.as_ref().clone()));
        move |x, y| match &polygon {
            Some(p) => p.contains(x, y),
            None => {
                outdoor || ((0.0..=self.length).contains(&x) && (0.0..=self.width).contains(&y))
            }
        }
    }
}

/// What was made, and what for.
#[derive(Clone, Default)]
struct Computed {
    /// The sensor's areas at the site's heights (the slow step).
    cut_key: u64,
    areas: Option<Arc<PlaneAreas>>,
    core: Option<Arc<SensorFile>>,
    /// Where the sensors go before any was moved by hand.
    placed_key: u64,
    placed: Option<Arc<Placed>>,
    plan_key: u64,
    plan: Option<Arc<SensorPlan>>,
    energy: Option<SensorEnergy>,
    /// Counts the plans (a key for a host).
    rev: u64,
}

/// The settings part.
#[derive(Clone)]
pub struct SensorPlanning {
    /// A designer brings the site and the sensors.
    pub hosted: bool,
    pub s: Settings,
    /// The sensors on offer.
    pub sensors: Vec<SensorEntry>,
    /// The sensor the app shows (used while none is chosen here).
    pub shown: Option<String>,
    pub site: Option<Site>,
    computed: Computed,
}

impl SensorPlanning {
    /// The part of a designer.
    pub fn hosted(settings: Settings) -> Self {
        Self {
            hosted: true,
            s: settings,
            sensors: Vec::new(),
            shown: None,
            site: None,
            computed: Computed::default(),
        }
    }

    /// The sensor in use: the planner's choice, or while none was made the
    /// one the app shows, else the newest.
    pub fn current(&self) -> Option<&str> {
        if !self.s.follow {
            return self
                .s
                .selected
                .as_deref()
                .filter(|name| self.sensors.iter().any(|e| e.name == *name));
        }
        self.shown
            .as_deref()
            .filter(|name| self.sensors.iter().any(|e| e.name == *name))
            .or(self.sensors.first().map(|e| e.name.as_str()))
    }

    /// The plan: where the sensors are, what they detect.
    pub fn plan(&self) -> Option<&Arc<SensorPlan>> {
        self.computed.plan.as_ref()
    }

    /// The energy estimate (indoors).
    pub fn energy(&self) -> Option<SensorEnergy> {
        self.computed.energy
    }

    /// Counts the plans made (a host sees that there is another).
    pub fn plan_rev(&self) -> u64 {
        self.computed.rev
    }

    /// The settings as a designer's link has them.
    pub fn link_query(&self) -> Option<String> {
        self.s.link_query(self.current())
    }

    /// A sensor of the layout in work was moved by hand.
    pub fn moved(&mut self, index: usize, x: f64, y: f64) {
        if let Some(plan) = &self.computed.plan {
            let key = plan.move_key.clone();
            self.s.moves.set(&key, index, x, y);
        }
    }

    fn compute(&mut self) {
        let chosen = self
            .current()
            .and_then(|name| self.sensors.iter().find(|e| e.name == name))
            .cloned();
        let (Some(entry), Some(site)) = (chosen, self.site.clone()) else {
            if self.computed.plan.is_some() {
                self.computed = Computed {
                    rev: self.computed.rev + 1,
                    ..Computed::default()
                };
            }
            return;
        };
        let c = &mut self.computed;
        // the sensor cut at the site's heights
        let cut_key = key_of(&(
            entry.data.identity(),
            self.s.planning,
            site.mount.to_bits(),
            site.workplane.to_bits(),
        )) | 1;
        if cut_key != c.cut_key {
            let core = entry.data.to_core();
            c.areas = Some(Arc::new(cut(
                &core,
                self.s.planning,
                site.mount,
                site.workplane,
            )));
            c.core = Some(Arc::new(core));
            c.cut_key = cut_key;
        }
        let (Some(areas), Some(core)) = (c.areas.clone(), c.core.clone()) else {
            return;
        };
        let room = site.room(self.s.margin);
        let inside = site.inside(self.s.outdoor);
        // the placement (a sensor moved by hand does not run it again)
        let outline_key = site.outline.as_ref().map(|o| {
            o.iter()
                .map(|p| (p.0.to_bits(), p.1.to_bits()))
                .collect::<Vec<_>>()
        });
        let luminaires_key = (self.s.placement == Placement::Luminaires).then(|| {
            site.luminaires
                .iter()
                .map(|p| (p.0.to_bits(), p.1.to_bits()))
                .collect::<Vec<_>>()
        });
        let placed_key = key_of(&(
            cut_key,
            site.length.to_bits(),
            site.width.to_bits(),
            self.s.margin.to_bits(),
            self.s.placement.key(),
            (self.s.nx, self.s.ny),
            self.s.rotation.to_bits(),
            motion_key(self.s.motion),
            outline_key,
            luminaires_key,
        )) | 1;
        if placed_key != c.placed_key {
            c.placed = Some(Arc::new(place(&self.s, &areas, &room, &inside, || {
                site.luminaires.as_ref().clone()
            })));
            c.placed_key = placed_key;
        }
        let Some(placed) = c.placed.clone() else {
            return;
        };
        // the moves made by hand, and what is detected
        let moves_key = self.s.moves.encode();
        let plan_key = key_of(&(placed_key, moves_key, &entry.name)) | 1;
        if plan_key != c.plan_key {
            c.plan = Some(Arc::new(finish(
                &self.s,
                &placed,
                &core,
                &areas,
                &room,
                &inside,
                entry.name.clone(),
            )));
            c.plan_key = plan_key;
            c.rev += 1;
        }
        c.energy = match (&c.plan, self.s.outdoor) {
            (Some(plan), false) => Some(compute_energy(&self.s, plan, site.power_w)),
            _ => None,
        };
    }
}

impl Screen for SensorPlanning {
    const ROUTE: &'static str = "sensor-planning";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        // by itself: the link's room (the Interior designer's keys), the
        // app's sensors
        let query: Vec<String> = link.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let params = eulumdat::zonal::RoomParams::from_query(&query.join("&"));
        let mut settings = Settings::indoor(params.preset);
        settings.take_link(|key| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()));
        let room = params.room();
        Self {
            hosted: false,
            s: settings,
            sensors: Vec::new(),
            shown: None,
            site: Some(Site {
                length: room.length,
                width: room.width,
                mount: room.height,
                workplane: room.workplane_height,
                outline: None,
                luminaires: Arc::default(),
                power_w: 0.0,
            }),
            computed: Computed::default(),
        }
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            let sensors = cx.env.app.read(|app| app.sensors.clone());
            if sensors != self.sensors {
                self.sensors = sensors;
            }
            if self.s.wants_demo() && !self.sensors.iter().any(SensorEntry::is_demo) {
                add_demo_sensors(&cx.env.app);
                self.sensors = cx.env.app.read(|app| app.sensors.clone());
            }
        }
        self.compute();
    }

    fn link(&self) -> LinkPairs {
        if self.hosted {
            return Vec::new();
        }
        self.link_query()
            .unwrap_or_default()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.sensors;
        let ls = &env.locale.ui.sensor;
        let outdoor = self.s.outdoor;
        if !self.hosted {
            ui.screen().title(&t.title);
        }
        ui.section("sensors", &t.title, |ui| {
            ui.hint(if outdoor { &t.outdoor_intro } else { &t.intro })
                .id("intro");
            // which sensor
            let current = self.current();
            let mut options = vec![Opt::new("-", &t.none)];
            options.extend(
                self.sensors
                    .iter()
                    .map(|e| Opt::new(format!("s:{}", e.name), &e.name)),
            );
            ui.choice(
                "sensor",
                &t.sensor,
                &current.map_or("-".to_string(), |name| format!("s:{name}")),
                options,
            )
            .hook("sensor-plan-sensor")
            .on_change(|m, key, _| {
                m.s.follow = false;
                m.s.selected = key.strip_prefix("s:").map(str::to_string);
            });
            if self.sensors.is_empty() {
                ui.hint(&t.no_files).id("no_files");
            }
            let demos = demo_sensors();
            if !demos
                .iter()
                .all(|d| self.sensors.iter().any(|e| e.name == d.name))
            {
                ui.button("demo", &t.load_demo).on_press(|m, cx| {
                    let first = m.current().is_none();
                    if m.hosted {
                        cx.intent(intent::LOAD_DEMO_SENSORS);
                    } else {
                        add_demo_sensors(&cx.env.app);
                    }
                    // (the first demo is then the one in use)
                    if first {
                        m.s.follow = false;
                        m.s.selected = demo_sensors().first().map(|d| d.name.clone());
                    }
                });
            }
            if current.is_none() {
                return;
            }
            let plan = self.computed.plan.as_deref();
            // how they are placed
            ui.choice(
                "placement",
                &t.placement,
                self.s.placement.key(),
                Placement::ALL
                    .into_iter()
                    .map(|p| {
                        Opt::new(
                            p.key(),
                            match p {
                                Placement::Auto => &t.place_auto,
                                Placement::Grid => &t.place_grid,
                                Placement::Luminaires if outdoor => &t.on_poles,
                                Placement::Luminaires => &t.place_luminaires,
                            },
                        )
                    })
                    .collect(),
            )
            .on_change(|m, key, _| {
                if let Some(p) = Placement::from_key(key) {
                    m.s.placement = p;
                }
            });
            if self.s.placement == Placement::Grid {
                ui.grid(120.0, |ui| {
                    ui.number("nx", &t.along_length, self.s.nx as f64)
                        .range(1.0..=30.0)
                        .step(1.0)
                        .decimals(0)
                        .on_change(|m, v, _| m.s.nx = v.round().clamp(1.0, 30.0) as usize);
                    ui.number("ny", &t.along_width, self.s.ny as f64)
                        .range(1.0..=30.0)
                        .step(1.0)
                        .decimals(0)
                        .on_change(|m, v, _| m.s.ny = v.round().clamp(1.0, 30.0) as usize);
                })
                .id("grid");
            }
            if self.s.placement != Placement::Auto {
                ui.choice(
                    "orientation",
                    &t.orientation,
                    if self.s.rotation == 0.0 { "0" } else { "90" },
                    vec![
                        Opt::new("0", format!("0° · {}", t.along_length)),
                        Opt::new("90", format!("90° · {}", t.along_width)),
                    ],
                )
                .on_change(|m, key, _| m.s.rotation = if key == "90" { 90.0 } else { 0.0 });
            }
            // what for
            if let Some(plan) = plan {
                ui.choice(
                    "motion",
                    &t.plan_for,
                    motion_key(plan.motion),
                    plan.motions
                        .iter()
                        .map(|m| Opt::new(motion_key(*m), motion_label(ls, *m)))
                        .collect(),
                )
                .on_change(|m, key, _| {
                    if let Some(motion) = motion_from_key(key) {
                        m.s.motion = motion;
                    }
                });
            }
            ui.toggle("show_all", &t.show_all, self.s.show_all)
                .on_change(|m, on, _| m.s.show_all = on);
            if plan.is_some_and(|p| p.is_sensxml) {
                ui.toggle("planning", &ls.planning, self.s.planning)
                    .on_change(|m, on, _| m.s.planning = on);
            }
            if !outdoor {
                ui.number("margin", &t.margin, self.s.margin)
                    .range(0.0..=5.0)
                    .step(0.1)
                    .decimals(1)
                    .unit("m")
                    .on_change(|m, v, _| m.s.margin = v);
            }
            match (&self.site, outdoor) {
                // outdoors the sensors' height is the planner's
                (Some(site), true) => {
                    ui.number("height", &t.sensor_height, site.mount)
                        .range(1.0..=30.0)
                        .step(0.5)
                        .decimals(1)
                        .unit("m")
                        .on_change(|m, v, _| {
                            if let Some(site) = &mut m.site {
                                site.mount = v;
                            }
                        });
                }
                (Some(site), false) => {
                    ui.hint(fill(&t.mounting, &[("{h}", format!("{:.2}", site.mount))]))
                        .id("mounting");
                }
                _ => {}
            }
            // what the automatic placement found
            let pct = format!("{:.0}", MIN_COVERAGE * 100.0);
            match plan.and_then(|p| p.auto) {
                Some(AutoOutcome::Found(nx, ny, rot)) => {
                    let n = plan.map_or(nx * ny, |p| p.cov.positions.len());
                    let mut text = fill(
                        &t.auto_result,
                        &[
                            ("{n}", n.to_string()),
                            ("{nx}", nx.to_string()),
                            ("{ny}", ny.to_string()),
                            ("{pct}", pct),
                        ],
                    );
                    if rot != 0.0 {
                        text.push_str(&format!(" · {} {rot:.0}°", t.orientation));
                    }
                    ui.label(text)
                        .id("auto")
                        .tone(Tone::Good)
                        .fact("nx", nx)
                        .fact("ny", ny)
                        .hook("sensor-plan-auto");
                }
                Some(AutoOutcome::Failed(n)) => {
                    ui.label(fill(
                        &t.auto_failed,
                        &[("{n}", n.to_string()), ("{pct}", pct)],
                    ))
                    .id("auto")
                    .tone(Tone::Warning);
                }
                None => {}
            }
            for (i, warning) in plan.map_or(&[][..], |p| &p.warnings).iter().enumerate() {
                ui.notice(&format!("warning{i}"), format!("⚠ {warning}"))
                    .tone(Tone::Warning);
            }
            // the energy estimate's inputs
            if outdoor {
                return;
            }
            ui.heading(&t.energy_title).id("energy_title");
            ui.choice(
                "control",
                &t.control,
                self.s.control.key(),
                OccupancyControl::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let label = t
                            .controls
                            .get(i)
                            .cloned()
                            .unwrap_or_else(|| c.label().to_string());
                        Opt::new(c.key(), format!("{label} (F_OC {:.2})", c.f_oc()))
                    })
                    .collect(),
            )
            .on_change(|m, key, _| {
                if let Some(c) = OccupancyControl::from_key(key) {
                    m.s.control = c;
                }
            });
            ui.choice(
                "space",
                &t.space,
                self.s.space.key(),
                SpaceType::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| {
                        Opt::new(
                            s.key(),
                            t.spaces
                                .get(i)
                                .cloned()
                                .unwrap_or_else(|| s.label().to_string()),
                        )
                    })
                    .collect(),
            )
            .on_change(|m, key, _| {
                if let Some(s) = SpaceType::from_key(key) {
                    m.s.space = s;
                }
            });
            ui.toggle("hold", &t.hold_time, self.s.hold_ok)
                .on_change(|m, on, _| m.s.hold_ok = on);
            ui.number("hours", &t.hours, self.s.hours)
                .range(0.0..=8760.0)
                .step(50.0)
                .decimals(0)
                .unit("h/a")
                .on_change(|m, v, _| m.s.hours = v);
            ui.hint(&t.hours_note).id("hours_note");
        })
        .hook("sensor-planning");
    }
}

/// The results part: what a plan detects, the energy estimate.
#[derive(Clone, Default)]
pub struct SensorPlanResults {
    pub plan: Option<Arc<SensorPlan>>,
    pub energy: Option<SensorEnergy>,
    /// The footprints of every motion type are drawn on the plan.
    pub show_all: bool,
    pub outdoor: bool,
}

impl SensorPlanResults {
    /// The legend of a plan's drawing: the motion types shown, what is not
    /// detected, the evaluated area, a sensor.
    fn legend(&self, env: &Env) -> String {
        let (Some(plan), t, ls) = (
            &self.plan,
            &env.locale.zonal_designer.sensors,
            &env.locale.ui.sensor,
        ) else {
            return String::new();
        };
        let mut items: Vec<(String, String)> = plan
            .shown(self.show_all)
            .iter()
            .map(|m| {
                let i = Motion::ALL.iter().position(|x| x == m).unwrap_or(0);
                (
                    format!(r#"<rect y="3" width="14" height="10" rx="2" fill="{}" fill-opacity="0.55"/>"#, TRACE_COLORS[i]),
                    motion_label(ls, *m),
                )
            })
            .collect();
        items.push((
            r##"<rect y="3" width="14" height="10" rx="2" fill="#ef4444" fill-opacity="0.6"/>"##
                .to_string(),
            format!("{} ({})", t.legend_gap, motion_label(ls, plan.motion)),
        ));
        items.push((
            r#"<rect x="0.5" y="3.5" width="13" height="9" fill="none" stroke="currentColor" stroke-dasharray="3 2"/>"#.to_string(),
            t.legend_area.clone(),
        ));
        items.push((
            r##"<circle cx="7" cy="8" r="4.5" fill="none" stroke="#a855f7" stroke-width="2"/>"##
                .to_string(),
            t.legend_sensor.clone(),
        ));
        let mut x = 0.0;
        let mut out = String::new();
        for (mark, text) in items {
            out.push_str(&format!(
                r#"<g transform="translate({x:.0} 0)">{mark}<text x="19" y="12" font-size="11" fill="currentColor">{}</text></g>"#,
                text.replace('&', "&amp;").replace('<', "&lt;")
            ));
            x += 26.0 + text.chars().count() as f64 * 6.2;
        }
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0} 16" width="{w:.0}" height="16" font-family="sans-serif">{out}</svg>"#,
            w = x.max(100.0)
        )
    }
}

impl Screen for SensorPlanResults {
    const ROUTE: &'static str = "sensor-plan-results";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.sensors;
        let ls = &env.locale.ui.sensor;
        let Some(plan) = &self.plan else {
            return;
        };
        let n = plan.cov.positions.len();
        ui.group("sensors", |ui| {
            let key = key_of(&(
                plan.motions.len(),
                motion_key(plan.motion),
                self.show_all,
                &env.lang,
            ));
            ui.svg("legend", (640.0, 16.0), key, |m, env| {
                Resource::svg(m.legend(env))
            })
            .height(18.0);
            ui.heading(format!("{} · {}", t.title, plan.name))
                .id("title");
            let rows = plan
                .cov
                .motions
                .iter()
                .map(|mc| {
                    let plane = if self.outdoor {
                        &t.plane_ground
                    } else if mc.motion == Motion::Presence {
                        &t.plane_workplane
                    } else {
                        &t.plane_floor
                    };
                    let planned = mc.motion == plan.motion;
                    let detected = mc.area.is_some();
                    Row::new(
                        motion_key(mc.motion),
                        vec![
                            format!(
                                "{}{}",
                                motion_label(ls, mc.motion),
                                if planned { " ●" } else { "" }
                            ),
                            format!("{plane} {:.2} m", mc.plane_height),
                            if detected {
                                format!("{:.1} %", mc.covered_fraction * 100.0)
                            } else {
                                t.not_detected.clone()
                            },
                            if detected {
                                format!("{:.1} %", mc.overlap_fraction * 100.0)
                            } else {
                                "–".to_string()
                            },
                            mc.area
                                .as_ref()
                                .map_or("–".to_string(), |a| format!("{:.1} m", a.diameter())),
                        ],
                    )
                    .tone(if planned { Tone::Accent } else { Tone::Normal })
                })
                .collect();
            ui.table(
                "coverage",
                vec![
                    Column::new("motion", &t.col_motion),
                    Column::new("plane", &t.col_plane),
                    Column::new("covered", &t.col_covered).end(),
                    Column::new("overlap", &t.col_overlap).end(),
                    Column::new("diameter", &t.col_diameter).end(),
                ],
                rows,
            )
            .fact("sensors", n)
            .fact("planned", motion_key(plan.motion))
            .fact("covered", format!("{:.2}", plan.planned_coverage() * 100.0))
            .hook("sensor-plan-coverage");
            ui.hint(fill(
                &t.summary,
                &[
                    ("{n}", n.to_string()),
                    ("{a}", format!("{:.1}", plan.cov.m2_per_sensor())),
                ],
            ))
            .id("summary");
            if let Some(e) = &self.energy {
                ui.heading(&t.energy_title).id("energy_title");
                ui.table(
                    "energy",
                    vec![
                        Column::new("what", ""),
                        Column::new("fo", "F_O").end(),
                        Column::new("kwh", format!("{} (kWh/a)", t.energy)).end(),
                    ],
                    vec![
                        Row::new(
                            "manual",
                            vec![
                                t.manual.clone(),
                                format!("{:.2}", e.fo.f_o_manual),
                                format!("{:.0}", e.kwh_manual),
                            ],
                        ),
                        Row::new(
                            "sensors",
                            vec![
                                t.with_sensors.clone(),
                                format!("{:.2}", e.fo.f_o),
                                format!("{:.0}", e.kwh),
                            ],
                        )
                        .tone(Tone::Accent),
                        Row::new(
                            "saving",
                            vec![
                                t.saving.clone(),
                                String::new(),
                                format!(
                                    "{:.0} %  ({:.0} kWh/a)",
                                    e.saving_pct(),
                                    e.kwh_manual - e.kwh
                                ),
                            ],
                        )
                        .tone(Tone::Accent),
                    ],
                )
                .fact("saving", format!("{:.2}", e.saving_pct()))
                .fact("credited", e.fo.credited)
                .hook("sensor-plan-energy");
                ui.hint(format!(
                    "{} {:.0} W × {:.0} h/a · F_OC {:.2} · F_A {:.2}",
                    t.power, e.power_w, e.hours, e.fo.f_oc, e.fo.f_a
                ))
                .id("power");
                if e.uses_detection {
                    let line =
                        |ok: bool, text: String| format!("{} {text}", if ok { "✓" } else { "✗" });
                    let tone = |ok: bool| if ok { Tone::Good } else { Tone::Error };
                    ui.label(line(e.fo.hold_time_ok, t.cond_hold.clone()))
                        .id("cond_hold")
                        .tone(tone(e.fo.hold_time_ok));
                    ui.label(line(
                        e.fo.group_ok,
                        fill(&t.cond_group, &[("{a}", format!("{:.1}", e.m2_per_sensor))]),
                    ))
                    .id("cond_group")
                    .tone(tone(e.fo.group_ok));
                    ui.label(line(
                        e.fo.coverage_ok,
                        fill(
                            &t.cond_coverage,
                            &[
                                ("{min}", format!("{:.0}", MIN_COVERAGE * 100.0)),
                                ("{pct}", format!("{:.1}", e.coverage * 100.0)),
                            ],
                        ),
                    ))
                    .id("cond_coverage")
                    .tone(tone(e.fo.coverage_ok));
                }
                if !e.fo.credited {
                    ui.notice("not_credited", &t.not_credited)
                        .tone(Tone::Warning);
                }
            }
            ui.hint(if self.outdoor {
                &t.outdoor_method
            } else {
                &t.method
            })
            .id("method");
        })
        .hook("sensor-plan-results");
    }
}

#[cfg(test)]
mod tests;
