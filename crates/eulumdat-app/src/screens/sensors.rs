//! The Sensors screen: presence and motion detectors.
//!
//! A sensor LDT is a detection volume in metres: it gets the plan view and
//! the shape diagrams that stay meaningful (polar, cartesian, heatmap, 3D),
//! all with range wording. SensXML holds detection areas per mounting
//! height: its plan view is the data itself, its angular views are drawn
//! from a volume rebuilt from the measured heights.
//!
//! The sensors come from the app (an opened GLDF, a dropped file, the
//! project) or are the demo sensors; the loaded luminaire file can be read
//! as a sensor LDT.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::diagram::{PolarDiagram, SvgTheme};
use eulumdat::sensor::{
    diagrams, DetectionVolume, Motion, MountingHint, Quality, SensorDiagram, SensorPlanSvg,
    SensorPlanTrace, REFERENCE_DEPTH, TRACE_COLORS,
};
use eulumdat::Eulumdat;
use eulumdat_i18n::UiSensor;

use crate::sensors::{demo_sensors, SensorData, SensorEntry};
use crate::ui::{
    fill, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui,
};

/// What the screen asks its host to do.
pub mod intent {
    /// Put the demo sensors into the app's sensor list (the screen shows
    /// them at once; a host with projects keeps them).
    pub const LOAD_DEMO_SENSORS: &str = "load_demo_sensors";
    /// Open the file that was taken for a sensor as a luminaire instead.
    pub const OPEN_AS_LUMINAIRE: &str = "open_as_luminaire";
}

pub use super::CAP_CSS_VARIABLES;

/// A luminaire's spectrum for the report's colour chapter, with its name.
pub type ReportSpectrum = (Arc<eulumdat::atla::SpectralDistribution>, String);

/// One line of the table: what a motion type gives at the chosen height.
#[derive(Clone, Debug, PartialEq)]
struct MotionRow {
    motion: Motion,
    max_range: f64,
    area: f64,
    diameter: f64,
    quality: Option<Quality>,
    /// Sensor LDT: depth (m below the sensor) where this volume ends.
    depth_limit: Option<f64>,
}

/// What is computed from the chosen sensor and the inputs.
#[derive(Clone, Default)]
struct Computed {
    /// What it was computed for.
    key: u64,
    rows: Vec<MotionRow>,
    traces: Vec<SensorPlanTrace>,
    /// SensXML: the detection volume rebuilt for the angular views.
    rebuilt: Option<Arc<DetectionVolume>>,
    /// C-planes of the volume shown (none for a rotationally symmetric one).
    c_planes: Vec<f64>,
}

/// The Sensors screen's state.
#[derive(Clone)]
pub struct SensorScreen {
    /// A host brings the sensors and the luminaire (the web's editor until
    /// it has moved); else they are the app's ([`crate::app::AppCtx`]).
    pub hosted: bool,
    // ---- from the app
    /// The app's sensors.
    pub sensors: Vec<SensorEntry>,
    /// The loaded luminaire file as it was read (not through an ATLA round
    /// trip: that recomputes the direct ratios, which are a sensor's
    /// parameters) and the name it goes by; shown as a sensor with
    /// `use_loaded`.
    pub loaded_file: Option<(String, Arc<Eulumdat>)>,
    /// The loaded luminaire, for a report that covers both (with its
    /// spectrum when it has one).
    pub luminaire: Option<Arc<Eulumdat>>,
    pub spectrum: Option<ReportSpectrum>,
    /// A file that was taken for a sensor LDT: its name (a note offers to
    /// open it as a luminaire instead).
    pub recognised: Option<String>,
    // ---- the user's
    /// The chosen sensor's name (`None`: the first).
    pub selected: Option<String>,
    pub use_loaded: bool,
    pub kind: SensorDiagram,
    /// Depth below the sensor (sensor LDT) or mounting height (SensXML), m.
    pub height: f64,
    /// SensXML: idealised planning shapes instead of the measured data.
    pub planning: bool,
    /// SensXML: the motion type of the angular views.
    pub motion: Motion,
    /// C-plane of the polar / cartesian views and the cut on the plan
    /// (`None`: the C0–C180 / C90–C270 overview).
    pub c_plane: Option<f64>,
    /// A report is being made.
    pub report_busy: bool,
    computed: Computed,
    /// `loaded_file` as a sensor, made when it is wanted, and the file it
    /// was made from.
    loaded: Option<SensorEntry>,
    loaded_from: usize,
}

impl Default for SensorScreen {
    fn default() -> Self {
        Self {
            hosted: false,
            sensors: Vec::new(),
            loaded_file: None,
            luminaire: None,
            spectrum: None,
            recognised: None,
            selected: None,
            use_loaded: false,
            kind: SensorDiagram::Plan,
            height: REFERENCE_DEPTH,
            planning: false,
            motion: Motion::Tangential,
            c_plane: None,
            report_busy: false,
            computed: Computed::default(),
            loaded: None,
            loaded_from: 0,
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

fn motion_key(m: Motion) -> &'static str {
    match m {
        Motion::Tangential => "tangential",
        Motion::Radial => "radial",
        Motion::Presence => "presence",
    }
}

fn quality_label(l: &UiSensor, q: Quality) -> String {
    match q {
        Quality::Measured => l.measured.clone(),
        Quality::Interpolated => l.interpolated.clone(),
        Quality::Extrapolated => l.extrapolated.clone(),
    }
}

fn view_key(k: SensorDiagram) -> &'static str {
    match k {
        SensorDiagram::Plan => "plan",
        SensorDiagram::Polar => "polar",
        SensorDiagram::Cartesian => "cartesian",
        SensorDiagram::Heatmap => "heatmap",
        SensorDiagram::Volume3d => "3d",
    }
}

fn view_from_key(key: &str) -> Option<SensorDiagram> {
    Some(match key {
        "plan" => SensorDiagram::Plan,
        "polar" => SensorDiagram::Polar,
        "cartesian" => SensorDiagram::Cartesian,
        "heatmap" => SensorDiagram::Heatmap,
        "3d" | "volume" => SensorDiagram::Volume3d,
        _ => return None,
    })
}

fn view_label(l: &UiSensor, k: SensorDiagram) -> String {
    match k {
        SensorDiagram::Plan => l.view_plan.clone(),
        SensorDiagram::Polar => l.view_polar.clone(),
        SensorDiagram::Cartesian => l.view_cartesian.clone(),
        SensorDiagram::Heatmap => l.view_heatmap.clone(),
        SensorDiagram::Volume3d => l.view_3d.clone(),
    }
}

/// `"Demo · high-bay (SensXML)"` → `"Demo_high-bay_SensXML"`.
fn file_stem(name: &str) -> String {
    let raw: String = name
        .rsplit('/')
        .next()
        .unwrap_or("sensor")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut stem = raw.trim_matches('_').to_string();
    while stem.contains("__") {
        stem = stem.replace("__", "_");
    }
    if stem.is_empty() {
        "sensor".into()
    } else {
        stem
    }
}

/// The colours and labels of the diagrams: the web's own theme through CSS
/// variables, else the light or dark set.
fn svg_theme(env: &Env) -> SvgTheme {
    diagrams::sensor_theme(&super::svg_theme(env))
}

/// The demo sensors join the app's sensors (those it has not yet).
pub fn add_demo_sensors(app: &crate::app::AppCtx) {
    let missing: Vec<SensorEntry> = app.read(|a| {
        demo_sensors()
            .into_iter()
            .filter(|demo| !a.sensors.iter().any(|e| e.name == demo.name))
            .collect()
    });
    if !missing.is_empty() {
        app.update(|a| a.sensors.extend(missing));
    }
}

impl SensorScreen {
    /// The screen inside a host that brings the sensors and the luminaire.
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// The sensors on offer: the app's, then the loaded file when wanted.
    pub fn entries(&self) -> Vec<&SensorEntry> {
        let mut all: Vec<&SensorEntry> = self.sensors.iter().collect();
        if self.use_loaded {
            all.extend(self.loaded.as_ref());
        }
        all
    }

    /// The sensor shown.
    pub fn current(&self) -> Option<&SensorEntry> {
        let all = self.entries();
        self.selected
            .as_ref()
            .and_then(|name| all.iter().find(|e| e.name == *name).copied())
            .or(all.first().copied())
    }

    /// The sensor shown is the loaded luminaire file itself.
    fn current_is_loaded(&self) -> bool {
        match (self.current(), &self.loaded) {
            (Some(current), Some(loaded)) => self.use_loaded && current == loaded,
            _ => false,
        }
    }

    /// The volume the angular views draw: the sensor LDT's, or the one
    /// rebuilt from a SensXML file.
    fn volume(&self) -> Option<Arc<DetectionVolume>> {
        match &self.current()?.data {
            SensorData::Ldt(v) => Some(v.clone()),
            SensorData::Xml(_) => self.computed.rebuilt.clone(),
        }
    }

    /// The C-plane in use (none when the volume has no planes to choose).
    fn c_plane_shown(&self) -> Option<f64> {
        self.c_plane.filter(|_| !self.computed.c_planes.is_empty())
    }

    /// Nothing is detected at this height: no plan to draw.
    fn nothing(&self) -> bool {
        self.kind == SensorDiagram::Plan && self.computed.traces.is_empty()
    }

    /// The loaded file as a sensor: read when it is wanted and when the
    /// file is another one.
    fn refresh_loaded(&mut self) {
        let wanted = self.loaded_file.as_ref().filter(|_| self.use_loaded);
        let Some((name, ldt)) = wanted else {
            self.loaded = None;
            return;
        };
        // the same file (the same `Arc`) is read once
        let from = Arc::as_ptr(ldt) as usize;
        let same =
            self.loaded_from == from && self.loaded.as_ref().is_some_and(|e| e.name == *name);
        if !same {
            self.loaded = Some(SensorEntry::from_ldt(name, (**ldt).clone()));
            self.loaded_from = from;
        }
    }

    fn compute(&mut self, env: &Env) {
        self.refresh_loaded();
        let Some(current) = self.current().cloned() else {
            self.computed = Computed::default();
            return;
        };
        let angular = self.kind != SensorDiagram::Plan;
        let key = key_of(&(
            current.name.as_str(),
            current.data.identity(),
            self.height.to_bits(),
            self.planning,
            // the rebuilt volume depends on the motion type
            (current.data.is_xml() && angular).then_some(motion_key(self.motion)),
            env.lang.as_str(),
        ));
        if key == self.computed.key {
            return;
        }
        let l = &env.locale.ui.sensor;
        let mut rows = Vec::new();
        let mut traces = Vec::new();
        for (i, m) in Motion::ALL.iter().enumerate() {
            let found = match &current.data {
                SensorData::Ldt(v) => v.motion_footprint(*m, self.height, 1.0).map(|f| (f, None)),
                SensorData::Xml(x) => x
                    .footprint(*m, self.height, self.planning)
                    .map(|(f, q)| (f, Some(q))),
            };
            let Some((footprint, quality)) = found else {
                continue;
            };
            rows.push(MotionRow {
                motion: *m,
                max_range: footprint.max_range,
                area: footprint.area_m2,
                diameter: footprint.equivalent_diameter(),
                quality,
                depth_limit: match &current.data {
                    SensorData::Ldt(v) => v.motion_depth_limit(*m),
                    SensorData::Xml(_) => None,
                },
            });
            if !footprint.is_empty() {
                traces.push(SensorPlanTrace {
                    label: format!("{} · {:.2} m", motion_label(l, *m), self.height),
                    color: TRACE_COLORS[i].to_string(),
                    footprint,
                });
            }
        }
        let rebuilt = match &current.data {
            SensorData::Xml(x) if angular => x
                .to_detection_volume(self.motion, self.planning)
                .map(Arc::new),
            _ => None,
        };
        let c_planes = match (&current.data, &rebuilt) {
            (SensorData::Ldt(v), _) => PolarDiagram::available_c_planes(v.ldt()),
            (SensorData::Xml(_), Some(v)) => PolarDiagram::available_c_planes(v.ldt()),
            _ => Vec::new(),
        };
        self.computed = Computed {
            key,
            rows,
            traces,
            rebuilt,
            c_planes,
        };
    }

    /// The diagram shown, as SVG.
    fn diagram_svg(&self, env: &Env) -> String {
        let theme = svg_theme(env);
        let plane = self.c_plane_shown();
        match self.kind {
            SensorDiagram::Plan if self.computed.traces.is_empty() => String::new(),
            SensorDiagram::Plan => {
                SensorPlanSvg::render_with_cut(&self.computed.traces, 520.0, &theme, plane)
            }
            other => match self.volume() {
                Some(v) => {
                    diagrams::render_at_plane(&v, other, 560.0, 480.0, self.height, &theme, plane)
                }
                None => String::new(),
            },
        }
    }

    /// The report's Typst source and file name: the sensor alone when no
    /// luminaire is loaded (or the loaded file is the sensor), else the
    /// luminaire's report with a "Sensors" chapter.
    pub fn report(&self, env: &Env) -> Option<(String, String)> {
        let current = self.current()?;
        let options = eulumdat_typst::SensorReportOptions {
            name: current.name.clone(),
            height: self.height,
            planning: self.planning,
            date: env.today.clone(),
            demo: current.is_demo(),
        };
        let source = match &current.data {
            SensorData::Ldt(v) => eulumdat_typst::SensorSource::Ldt(v),
            SensorData::Xml(x) => eulumdat_typst::SensorSource::Xml(x),
        };
        match self
            .luminaire
            .as_ref()
            .filter(|_| !self.current_is_loaded())
        {
            None => Some((
                eulumdat_typst::generate_sensor_report(&source, &options),
                format!("{}_sensor_report.pdf", file_stem(&current.name)),
            )),
            Some(luminaire) => {
                let sections = eulumdat_typst::ReportOptions::default().sections;
                let mut report = eulumdat_typst::generate_typst_with_files(luminaire, &sections).0;
                if let Some((spd, name)) = &self.spectrum {
                    report = eulumdat_typst::append_colour_quality_chapter(&report, spd, name);
                }
                Some((
                    eulumdat_typst::append_sensor_chapter(&report, &[(source, options)]),
                    "photometric_report.pdf".to_string(),
                ))
            }
        }
    }
}

impl Screen for SensorScreen {
    const ROUTE: &'static str = "sensors";

    /// `sensor=demo` shows the demo sensors, `sensor=ldt` the loaded file
    /// as a sensor, `pick=<name>` one of the app's sensors (the Project
    /// menu); `sensorview=plan|polar|cartesian|heatmap|3d`, `height=2.5`,
    /// `cplane=90`.
    fn open(env: &Env, link: &LinkPairs) -> Self {
        let mut s = Self::default();
        for (key, value) in link {
            match (key.as_str(), value.as_str()) {
                ("sensor", "ldt" | "loaded") => s.use_loaded = true,
                // (the demo sensors join the app's: every tool has them)
                ("sensor", "demo") => add_demo_sensors(&env.app),
                ("pick", name) => s.selected = Some(name.to_string()),
                ("sensorview", view) => s.kind = view_from_key(view).unwrap_or(s.kind),
                ("height", h) => {
                    if let Ok(h) = h.parse::<f64>() {
                        s.height = h.clamp(1.0, 20.0);
                    }
                }
                ("cplane", c) => {
                    if let Ok(c) = c.parse::<f64>() {
                        s.c_plane = Some(c.rem_euclid(360.0));
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            // the app's sensors and its luminaire (as a report's second
            // part, and to look at as a sensor)
            let (sensors, luminaire) = cx
                .env
                .app
                .read(|a| (a.sensors.clone(), a.luminaire.clone()));
            self.sensors = sensors;
            let same = match (&self.luminaire, &luminaire) {
                (Some(mine), Some(l)) => Arc::ptr_eq(mine, &l.ldt),
                (None, None) => true,
                _ => false,
            };
            if !same {
                self.loaded_file = luminaire.as_ref().map(|l| (l.name.clone(), l.ldt.clone()));
                self.luminaire = luminaire.map(|l| l.ldt);
            }
        }
        self.compute(cx.env);
    }

    fn link(&self) -> LinkPairs {
        let mut pairs = Vec::new();
        if self.use_loaded {
            pairs.push(("sensor".to_string(), "ldt".to_string()));
        } else if !self.sensors.is_empty() && self.sensors.iter().all(SensorEntry::is_demo) {
            pairs.push(("sensor".to_string(), "demo".to_string()));
        }
        pairs.push(("sensorview".to_string(), view_key(self.kind).to_string()));
        pairs.push((
            "height".to_string(),
            format!("{}", (self.height * 10.0).round() / 10.0),
        ));
        if let Some(c) = self.c_plane_shown() {
            pairs.push(("cplane".to_string(), format!("{c:.0}")));
        }
        pairs
    }

    fn data(&mut self, name: &str, _data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        // the shell is done with the report (made or failed)
        if name == "report" {
            self.report_busy = false;
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let locale = ui.locale();
        let l = &locale.ui.sensor;
        ui.screen().title(&l.title);
        ui.hint(&l.intro);
        if let Some(name) = &self.recognised {
            ui.notice(
                "recognised",
                fill(&l.recognised, &[("{name}", name.clone())]),
            )
            .tone(Tone::Accent)
            .action(crate::ui::Action::new("open", &l.open_as_luminaire))
            .action(crate::ui::Action::new("keep", "✕"))
            .on_action(|m, action, cx| {
                m.recognised = None;
                if action == "open" {
                    cx.intent(intent::OPEN_AS_LUMINAIRE);
                }
            });
        }
        // the choices beside what they show (on a narrow screen: above it)
        ui.split(
            |ui| {
                self.sources(ui, l);
                if let Some(current) = self.current() {
                    self.controls(ui, locale, current);
                }
            },
            |ui| match self.current() {
                None => {
                    ui.hint(&l.none).id("none");
                }
                Some(current) => self.results(ui, l, current),
            },
        );
    }
}

impl SensorScreen {
    /// Which sensor, the demo sensors, the report, the loaded file.
    fn sources(&self, ui: &mut Ui<'_, Self>, l: &UiSensor) {
        let entries = self.entries();
        let current = self.current().map(|e| e.name.as_str()).unwrap_or("");
        ui.choice(
            "source",
            &l.source,
            current,
            entries.iter().map(|e| Opt::new(&e.name, &e.name)).collect(),
        )
        .enabled(!entries.is_empty())
        .on_change(|m, name, _| m.selected = Some(name.to_string()));
        ui.row(|ui| {
            ui.button("demo", &l.demo).on_press(|m, cx| {
                if !m.hosted {
                    add_demo_sensors(&cx.env.app);
                    return;
                }
                for demo in demo_sensors() {
                    if !m.sensors.iter().any(|e| e.name == demo.name) {
                        m.sensors.push(demo);
                    }
                }
                cx.intent(intent::LOAD_DEMO_SENSORS);
            });
            ui.button(
                "report",
                if self.report_busy {
                    "…"
                } else {
                    l.report.as_str()
                },
            )
            .icon(if self.report_busy { "" } else { "📄" })
            .primary()
            .enabled(!self.report_busy && self.current().is_some())
            .on_press(|m, cx| {
                let Some((_, name)) = m.report(cx.env) else {
                    return;
                };
                m.report_busy = true;
                cx.effect(Effect::Report {
                    name,
                    typst: "report".into(),
                });
            });
        })
        .wrap();
        ui.resource(
            "report",
            key_of(&(
                self.computed.key,
                self.luminaire.is_some(),
                self.spectrum.is_some(),
            )),
            |m, env| Resource::text(m.report(env).map(|(source, _)| source).unwrap_or_default()),
        );
        ui.toggle("use_loaded", &l.use_loaded, self.use_loaded)
            .enabled(self.loaded_file.is_some())
            .on_change(|m, on, _| m.use_loaded = on);
    }

    /// The diagram, the ranges and what the file says about itself.
    fn results(&self, ui: &mut Ui<'_, Self>, l: &UiSensor, current: &SensorEntry) {
        let is_xml = current.data.is_xml();
        if is_xml && self.kind != SensorDiagram::Plan {
            if let SensorData::Xml(x) = &current.data {
                let heights: Vec<String> = x
                    .heights(self.motion)
                    .iter()
                    .map(|h| format!("{h} m"))
                    .collect();
                ui.hint(fill(&l.derived, &[("{h}", heights.join(", "))]))
                    .id("derived");
            }
        }
        if self.nothing() {
            ui.hint(&l.nothing_detected).id("nothing");
        } else {
            let size = if self.kind == SensorDiagram::Plan {
                (520.0, 520.0)
            } else {
                (560.0, 480.0)
            };
            let key = key_of(&(
                self.computed.key,
                view_key(self.kind),
                self.c_plane_shown().map(f64::to_bits),
                motion_key(self.motion),
                ui.env().dark,
                ui.env().has(CAP_CSS_VARIABLES),
            ));
            ui.svg("diagram", size, key, |m, env| {
                Resource::svg(m.diagram_svg(env))
            })
            .height(size.1 as f32)
            .zoom()
            .alt(view_label(l, self.kind))
            .hook("sensor-diagram");
        }
        self.table(ui, l, is_xml);
        for (i, line) in self.info(l, current).into_iter().enumerate() {
            ui.hint(line).id(&format!("info{i}"));
        }
        ui.hint(&l.not_applicable).id("not_applicable");
        if self.entries().iter().any(|e| e.is_demo()) {
            ui.hint(&l.demo_note).id("demo_note");
        }
    }
}

impl SensorScreen {
    /// View, height, planning shapes, motion type and C-plane.
    fn controls(
        &self,
        ui: &mut Ui<'_, Self>,
        locale: &eulumdat_i18n::Locale,
        current: &SensorEntry,
    ) {
        let l = &locale.ui.sensor;
        let is_xml = current.data.is_xml();
        ui.choice(
            "view",
            &l.view,
            view_key(self.kind),
            SensorDiagram::ALL
                .iter()
                .map(|k| Opt::new(view_key(*k), view_label(l, *k)))
                .collect(),
        )
        .segmented()
        .on_change(|m, key, _| m.kind = view_from_key(key).unwrap_or(m.kind));
        // as deep as the data goes: the deepest measured height (SensXML)
        // or where the volume ends (sensor LDT), at least 8 m
        let deepest = match &current.data {
            SensorData::Xml(x) => {
                Motion::ALL
                    .iter()
                    .filter_map(|m| x.heights(*m).last().copied())
                    .fold(0.0, f64::max)
                    + 2.0
            }
            SensorData::Ldt(v) => {
                v.motion_depth_limit(Motion::Tangential)
                    .unwrap_or(0.0)
                    .ceil()
                    + 1.0
            }
        }
        .clamp(8.0, 20.0);
        ui.slider(
            "height",
            if is_xml { &l.height_xml } else { &l.height_ldt },
            self.height,
            1.0..=deepest,
        )
        .step(0.1)
        .unit("m")
        .help(&l.height_hint)
        .live()
        .on_change(|m, v, _| m.height = v);
        if is_xml {
            ui.toggle("planning", &l.planning, self.planning)
                .on_change(|m, on, _| m.planning = on);
            if self.kind != SensorDiagram::Plan {
                ui.choice(
                    "motion",
                    &l.motion,
                    motion_key(self.motion),
                    Motion::ALL
                        .iter()
                        .map(|m| Opt::new(motion_key(*m), motion_label(l, *m)))
                        .collect(),
                )
                .segmented()
                .on_change(|m, key, _| {
                    if let Some(motion) = Motion::ALL.iter().find(|x| motion_key(**x) == key) {
                        m.motion = *motion;
                    }
                });
            }
        }
        let planes = &self.computed.c_planes;
        let applies = matches!(
            self.kind,
            SensorDiagram::Plan | SensorDiagram::Polar | SensorDiagram::Cartesian
        );
        if planes.is_empty() || !applies {
            return;
        }
        match self.c_plane {
            Some(c) => {
                // the slider walks the file's planes
                let nearest = planes
                    .iter()
                    .enumerate()
                    .min_by(|a, b| {
                        let off = |x: f64| ((x - c + 540.0).rem_euclid(360.0) - 180.0).abs();
                        off(*a.1).total_cmp(&off(*b.1))
                    })
                    .map_or(0, |(i, _)| i);
                ui.row(|ui| {
                    ui.slider(
                        "cplane",
                        &locale.diagram.axis.c_plane,
                        nearest as f64,
                        0.0..=(planes.len() - 1) as f64,
                    )
                    .step(1.0)
                    .shown_as(format!("C {:.0}°", planes[nearest]))
                    .live()
                    .on_change(|m, v, _| {
                        if let Some(plane) = m.computed.c_planes.get(v.round() as usize) {
                            m.c_plane = Some(*plane);
                        }
                    });
                    ui.button("cplane_off", "✕")
                        .plain()
                        .on_press(|m, _| m.c_plane = None);
                })
                .id("cplane_row");
            }
            None => {
                ui.button("cplane_on", &locale.ui.butterfly.c_plane_selector)
                    .on_press(|m, _| m.c_plane = m.computed.c_planes.first().copied());
            }
        }
    }

    /// Range, area and diameter per motion type.
    fn table(&self, ui: &mut Ui<'_, Self>, l: &UiSensor, with_quality: bool) {
        let mut columns = vec![
            Column::new("motion", &l.motion),
            Column::new("range", &l.max_range).end(),
            Column::new("area", &l.area).end(),
            Column::new("diameter", &l.diameter).end(),
        ];
        if with_quality {
            columns.push(Column::new("quality", &l.quality));
        }
        let rows = Motion::ALL
            .iter()
            .map(|m| {
                let mut cells = vec![motion_label(l, *m)];
                let mut tone = Tone::Normal;
                match self.computed.rows.iter().find(|r| r.motion == *m) {
                    Some(r) if r.max_range <= 0.0 => {
                        let mut text = l.not_detected.clone();
                        if let Some(d) = r.depth_limit {
                            text = format!(
                                "{text} · {}",
                                fill(&l.volume_ends, &[("{d}", format!("{d:.2}"))])
                            );
                        }
                        cells.push(text);
                        tone = Tone::Muted;
                    }
                    Some(r) => {
                        cells.push(format!("{:.2} m", r.max_range));
                        cells.push(format!("{:.1} m²", r.area));
                        cells.push(format!("{:.2} m", r.diameter));
                        if with_quality {
                            cells.push(r.quality.map(|q| quality_label(l, q)).unwrap_or_default());
                        }
                    }
                    None => {
                        cells.push(l.no_data.clone());
                        tone = Tone::Muted;
                    }
                }
                cells.resize(columns.len(), String::new());
                Row {
                    key: motion_key(*m).to_string(),
                    cells,
                    tone,
                }
            })
            .collect();
        ui.table("ranges", columns, rows).hook("area-stats-table");
    }

    /// What the file says about itself.
    fn info(&self, l: &UiSensor, current: &SensorEntry) -> Vec<String> {
        match &current.data {
            SensorData::Ldt(v) => {
                let p = v.params();
                let mount = match p.mounting_hint() {
                    MountingHint::Wall => l.wall.clone(),
                    MountingHint::Ceiling => l.ceiling.clone(),
                    MountingHint::WallOrCeiling => l.wall_ceiling.clone(),
                    MountingHint::Other(n) => n.to_string(),
                };
                let raw: Vec<String> = p.raw.iter().map(|x| format!("{x}")).collect();
                let mut lines = vec![
                    format!("{}: {mount}", l.mounting),
                    format!("{}: [{}]", l.parameters, raw.join(", ")),
                ];
                let warnings: Vec<String> = current
                    .data
                    .to_core()
                    .warnings()
                    .iter()
                    .map(|w| w.message())
                    .collect();
                if !warnings.is_empty() {
                    lines.push(format!("{}: {}", l.warnings, warnings.join("; ")));
                }
                lines
            }
            SensorData::Xml(x) => {
                let mut lines = vec![format!(
                    "{} {} · SensXML {} · {} · {}",
                    x.header.manufacturer.clone().unwrap_or_default(),
                    x.header.product_name.clone().unwrap_or_default(),
                    x.version.clone().unwrap_or_default(),
                    x.header.laboratory.clone().unwrap_or_default(),
                    x.sensor.measurement_type.clone().unwrap_or_default(),
                )];
                if let Some(mounting) = x.sensor.mounting_type {
                    let mount = match mounting {
                        1 => l.wall.clone(),
                        2 => l.ceiling.clone(),
                        3 => l.wall_ceiling.clone(),
                        n => n.to_string(),
                    };
                    lines.push(format!("{}: {mount}", l.mounting));
                }
                for m in Motion::ALL {
                    let heights = x.heights(m);
                    if !heights.is_empty() {
                        let heights: Vec<String> =
                            heights.iter().map(|h| format!("{h} m")).collect();
                        lines.push(format!("{}: {}", motion_label(l, m), heights.join(", ")));
                    }
                }
                if !x.warnings.is_empty() {
                    lines.push(format!("{}: {}", l.warnings, x.warnings.join("; ")));
                }
                lines
            }
        }
    }
}

#[cfg(test)]
mod tests;
