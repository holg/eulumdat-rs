//! Two luminaires compared: the one in work and a second one, in ten views
//! (two as one overlaid picture, eight side by side), with the numbers that
//! differ and how much, and as a report.
//!
//! The comparison and the pictures are the core's
//! (`eulumdat::PhotometricComparison`, `eulumdat::diagram`). Both
//! luminaires are the app's ([`crate::app::AppCtx`]: the luminaire in work
//! and `other`, so another tool can hand over what to compare with); the
//! second one is chosen here from a file, from what the host offers
//! (a project's luminaires) or from the built-in ones.

use std::sync::Arc;

use eulumdat::diagram::{
    ButterflyDiagram, CartesianDiagram, ConeDiagram, ConeDiagramLabels, FloodlightCartesianDiagram,
    HeatmapDiagram, IsocandelaDiagram, IsoluxDiagram, IsoluxParams, PolarDiagram, SvgTheme, YScale,
};
use eulumdat::{
    BugDiagram, Eulumdat, PhotometricComparison, Significance, SymmetryHandler, UnitSystem,
};

use super::luminaire::{sample, SAMPLES};
use super::svg_theme;
use crate::app::Luminaire;
use crate::ui::{
    fmt, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui,
};

/// What the screen asks of a host that offers luminaires to compare with.
pub mod intent {
    /// The user chose one of [`super::Compare::others`]: the host makes it
    /// the app's `other` luminaire. Its argument: `{"id": "…"}`.
    pub const PICK_OTHER: &str = "pick_other";
}

/// A way to look at the two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Polar,
    Cartesian,
    Heatmap,
    Butterfly,
    Cone,
    Isocandela,
    Isolux,
    Floodlight,
    Bug,
    Lcs,
}

impl Mode {
    pub const ALL: [Mode; 10] = [
        Mode::Polar,
        Mode::Cartesian,
        Mode::Heatmap,
        Mode::Butterfly,
        Mode::Cone,
        Mode::Isocandela,
        Mode::Isolux,
        Mode::Floodlight,
        Mode::Bug,
        Mode::Lcs,
    ];

    /// Its name in links (`diagram=<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Mode::Polar => "polar",
            Mode::Cartesian => "cartesian",
            Mode::Heatmap => "heatmap",
            Mode::Butterfly => "3d",
            Mode::Cone => "cone",
            Mode::Isocandela => "isocandela",
            Mode::Isolux => "isolux",
            Mode::Floodlight => "floodlight",
            Mode::Bug => "bug",
            Mode::Lcs => "lcs",
        }
    }

    pub fn from_id(id: &str) -> Option<Mode> {
        match id {
            "butterfly" => Some(Mode::Butterfly),
            "vh" => Some(Mode::Floodlight),
            _ => Mode::ALL.into_iter().find(|m| m.id() == id),
        }
    }

    fn title(self, locale: &eulumdat_i18n::Locale) -> String {
        let t = &locale.ui.tabs;
        match self {
            Mode::Polar => &t.polar,
            Mode::Cartesian => &t.cartesian,
            Mode::Heatmap => &t.heatmap,
            Mode::Butterfly => &t.diagram_3d,
            Mode::Cone => &t.cone,
            Mode::Isocandela => &t.floodlight_isocandela,
            Mode::Isolux => &t.floodlight_isolux,
            Mode::Floodlight => &t.floodlight,
            Mode::Bug => &t.bug_rating,
            Mode::Lcs => &t.lcs,
        }
        .clone()
    }

    /// Both in one picture (else one picture each, side by side).
    pub fn overlaid(self) -> bool {
        matches!(self, Mode::Polar | Mode::Cartesian)
    }

    /// The size of a picture as it is made.
    fn size(self) -> (f64, f64) {
        match self {
            Mode::Polar => (500.0, 500.0),
            Mode::Cartesian => (600.0, 400.0),
            Mode::Heatmap | Mode::Lcs => (400.0, 300.0),
            _ => (400.0, 350.0),
        }
    }
}

/// A luminaire a host offers to compare with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    pub id: String,
    pub name: String,
}

/// The screen's state.
#[derive(Clone)]
pub struct Compare {
    a: Option<Luminaire>,
    b: Option<Luminaire>,
    /// Counts the pairs shown (the pictures' key).
    shown: u64,
    pub units: UnitSystem,
    /// What the host offers to compare with (none: the built-in ones).
    pub others: Vec<Other>,
    pub mode: Mode,
    /// Polar / cartesian: the C-plane cut of each (°), and whether one
    /// slider moves both.
    pub c_a: f64,
    pub c_b: f64,
    pub linked: bool,
    /// Cone: the mounting height (m).
    pub cone_height: f64,
    /// Isolux: mounting height (m), tilt (°), half the area's side (m).
    pub iso_height: f64,
    pub tilt: f64,
    pub area: f64,
    /// The file that is being read: its name and token.
    reading: Option<(String, String)>,
    /// Why the last file could not be opened.
    pub error: String,
    /// The report is being made.
    pub report_busy: bool,
    /// The numbers, for the pair and language they were made for.
    computed: Option<(u64, Arc<PhotometricComparison>)>,
}

impl Default for Compare {
    fn default() -> Self {
        Self {
            a: None,
            b: None,
            shown: 0,
            units: UnitSystem::default(),
            others: Vec::new(),
            mode: Mode::default(),
            c_a: 0.0,
            c_b: 0.0,
            linked: true,
            cone_height: 3.0,
            iso_height: 10.0,
            tilt: 0.0,
            area: 20.0,
            reading: None,
            error: String::new(),
            report_busy: false,
            computed: None,
        }
    }
}

/// The C-planes a cut can go through (0° up to 180°).
fn half_planes(ldt: &Eulumdat) -> Vec<f64> {
    SymmetryHandler::expand_c_angles(ldt)
        .into_iter()
        .filter(|c| *c < 180.0)
        .collect()
}

/// The plane of `planes` nearest to `c`.
fn nearest(planes: &[f64], c: f64) -> f64 {
    planes
        .iter()
        .copied()
        .min_by(|x, y| (x - c).abs().total_cmp(&(y - c).abs()))
        .unwrap_or(0.0)
}

impl Compare {
    pub fn first(&self) -> Option<&Luminaire> {
        self.a.as_ref()
    }

    pub fn second(&self) -> Option<&Luminaire> {
        self.b.as_ref()
    }

    /// The numbers of the pair shown.
    pub fn comparison(&self) -> Option<&PhotometricComparison> {
        self.computed.as_ref().map(|(_, c)| &**c)
    }

    /// The names the two go by.
    fn names(&self, env: &Env) -> (String, String) {
        let t = &env.locale.ui.compare;
        let name = |l: &Option<Luminaire>, or: &String| {
            l.as_ref()
                .map(|l| l.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| or.clone())
        };
        (name(&self.a, &t.file_a), name(&self.b, &t.file_b))
    }

    /// One picture: the overlay, or the first (`second: false`) or second
    /// luminaire's own.
    fn svg(&self, env: &Env, theme: &SvgTheme, second: bool) -> String {
        let (Some(a), Some(b)) = (&self.a, &self.b) else {
            return String::new();
        };
        let (a, b) = (&*a.ldt, &*b.ldt);
        let (w, h) = self.mode.size();
        let units = self.units;
        match self.mode {
            Mode::Polar => {
                let (la, lb) = self.names(env);
                PolarDiagram::to_overlay_svg(
                    &PolarDiagram::from_eulumdat_for_plane(a, self.c_a),
                    &PolarDiagram::from_eulumdat_for_plane(b, self.c_b),
                    w,
                    h,
                    theme,
                    &la,
                    &lb,
                )
            }
            Mode::Cartesian => {
                let (la, lb) = self.names(env);
                CartesianDiagram::to_overlay_svg(
                    &CartesianDiagram::from_eulumdat_for_plane(a, self.c_a, w, h),
                    &CartesianDiagram::from_eulumdat_for_plane(b, self.c_b, w, h),
                    w,
                    h,
                    theme,
                    &la,
                    &lb,
                )
            }
            _ => {
                let ldt = if second { b } else { a };
                match self.mode {
                    Mode::Heatmap => HeatmapDiagram::from_eulumdat(ldt, w, h).to_svg(w, h, theme),
                    Mode::Butterfly => {
                        ButterflyDiagram::from_eulumdat(ldt, w, h, 60.0).to_svg(w, h, theme)
                    }
                    Mode::Cone => ConeDiagram::from_eulumdat(ldt, self.cone_height)
                        .to_svg_with_units(w, h, theme, &ConeDiagramLabels::default(), units),
                    Mode::Isocandela => {
                        IsocandelaDiagram::from_eulumdat(ldt, w, h).to_svg(w, h, theme)
                    }
                    Mode::Isolux => {
                        let params = IsoluxParams {
                            mounting_height: self.iso_height,
                            tilt_angle: self.tilt,
                            area_half_width: self.area,
                            area_half_depth: self.area,
                            grid_resolution: 60,
                        };
                        IsoluxDiagram::from_eulumdat_with_units(ldt, w, h, params, units)
                            .to_svg_with_units(w, h, theme, units)
                    }
                    Mode::Floodlight => {
                        FloodlightCartesianDiagram::from_eulumdat(ldt, w, h, YScale::Linear)
                            .to_svg(w, h, theme)
                    }
                    Mode::Bug => BugDiagram::from_eulumdat(ldt).to_svg(w, h, theme),
                    _ => BugDiagram::from_eulumdat(ldt).to_lcs_svg(w, h, theme),
                }
            }
        }
    }

    /// What the pictures depend on.
    fn key(&self, env: &Env) -> u64 {
        key_of(&(
            self.shown,
            self.mode,
            (self.c_a.to_bits(), self.c_b.to_bits()),
            self.cone_height.to_bits(),
            (
                self.iso_height.to_bits(),
                self.tilt.to_bits(),
                self.area.to_bits(),
            ),
            (self.units == UnitSystem::Imperial, env.dark, &env.lang),
        ))
    }

    /// The report's Typst source.
    fn report(&self, env: &Env) -> String {
        let (Some(a), Some(b)) = (&self.a, &self.b) else {
            return String::new();
        };
        let (la, lb) = self.names(env);
        eulumdat_typst::generate_comparison_report(&a.ldt, &b.ldt, &la, &lb)
    }

    /// Read a picked or dropped file: the shell is asked for its bytes.
    fn read(&mut self, name: &str, token: &str, cx: &mut Cx<'_, Self>) {
        self.reading = Some((name.to_string(), token.to_string()));
        self.error.clear();
        cx.effect(Effect::ReadFile {
            token: token.to_string(),
        });
    }
}

/// The files it takes as the second luminaire.
const ACCEPT: [&str; 4] = [".ldt", ".ies", ".xml", ".json"];

impl Screen for Compare {
    const ROUTE: &'static str = "compare";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let mut compare = Self::default();
        let number = |v: &str| v.parse::<f64>().ok().filter(|v| v.is_finite());
        for (key, value) in link {
            match key.as_str() {
                "diagram" => compare.mode = Mode::from_id(value).unwrap_or_default(),
                // a built-in luminaire to compare with
                "compare" => {
                    if let Some(other) = sample(value) {
                        env.app.set_other(Some(other));
                    }
                }
                "ca" => compare.c_a = number(value).map_or(0.0, |v| v.clamp(0.0, 180.0)),
                "cb" => compare.c_b = number(value).map_or(0.0, |v| v.clamp(0.0, 180.0)),
                "linked" => compare.linked = value != "0",
                _ => {}
            }
        }
        compare
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        let (a, b, units) = cx
            .env
            .app
            .read(|app| (app.luminaire.clone(), app.other.clone(), app.units));
        self.units = units;
        let same = |x: &Option<Luminaire>, y: &Option<Luminaire>| match (x, y) {
            (Some(x), Some(y)) => Arc::ptr_eq(&x.ldt, &y.ldt) && x.name == y.name,
            (None, None) => true,
            _ => false,
        };
        if !same(&self.a, &a) || !same(&self.b, &b) {
            self.a = a;
            self.b = b;
            self.shown += 1;
            // a cut one of them does not have is its nearest
            if let (Some(a), Some(b)) = (&self.a, &self.b) {
                self.c_a = nearest(&half_planes(&a.ldt), self.c_a);
                self.c_b = nearest(&half_planes(&b.ldt), self.c_b);
            }
        }
        // the numbers, once per pair, unit and language
        let key = key_of(&(self.shown, self.units == UnitSystem::Imperial, &cx.env.lang));
        match (&self.a, &self.b) {
            (Some(a), Some(b)) => {
                if !self.computed.as_ref().is_some_and(|(of, _)| *of == key) {
                    let (la, lb) = self.names(cx.env);
                    let comparison = PhotometricComparison::from_eulumdat_with_units_and_locale(
                        &a.ldt,
                        &b.ldt,
                        &la,
                        &lb,
                        self.units,
                        &cx.env.locale,
                    );
                    self.computed = Some((key, Arc::new(comparison)));
                }
            }
            _ => self.computed = None,
        }
    }

    fn link(&self) -> LinkPairs {
        let mut link = vec![("diagram".to_string(), self.mode.id().to_string())];
        // (only a built-in luminaire travels in a link)
        if let Some(b) = &self.b {
            if let Some(sample) = SAMPLES.iter().find(|s| s.2 == b.name) {
                link.push(("compare".to_string(), sample.0.to_string()));
            }
        }
        if self.mode.overlaid() && (self.c_a != 0.0 || self.c_b != 0.0) {
            link.push(("ca".to_string(), format!("{:.0}", self.c_a)));
            link.push(("cb".to_string(), format!("{:.0}", self.c_b)));
        }
        if !self.linked {
            link.push(("linked".to_string(), "0".to_string()));
        }
        link
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some((file, token)) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        if bytes.is_empty() {
            self.error = format!("{file}: could not be read");
            return;
        }
        match Luminaire::from_file(&file, &bytes) {
            Ok(other) => cx.env.app.set_other(Some(other)),
            Err(why) => self.error = why,
        }
    }

    fn data(&mut self, name: &str, _data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        // the shell is done with the report (made or not)
        if name == "report" {
            self.report_busy = false;
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let c = &t.ui.compare;
        ui.screen()
            .title(&t.ui.tabs.compare)
            .accept(&ACCEPT)
            .on_file(|m, file, cx| m.read(file.name, file.token, cx));
        if self.a.is_none() {
            ui.notice("empty", &t.goniosim.select_luminaire);
            return;
        }
        let (name_a, name_b) = self.names(env);

        // ---- what to compare with
        ui.section("with", &c.title, |ui| {
            ui.hint(&c.drop_hint).id("drop_hint");
            ui.row(|ui| {
                ui.file_pick("open", &c.browse)
                    .accept(&ACCEPT)
                    .on_file(|m, file, cx| m.read(file.name, file.token, cx));
                // the host's luminaires, or the built-in ones
                let hosted = !self.others.is_empty();
                let options: Vec<Opt> = if hosted {
                    self.others
                        .iter()
                        .map(|o| Opt::new(&o.id, &o.name))
                        .collect()
                } else {
                    SAMPLES
                        .iter()
                        .map(|(id, name, _, _)| Opt::new(*id, *name))
                        .collect()
                };
                // (shown as chosen while it is the one compared with)
                let chosen = self
                    .b
                    .as_ref()
                    .and_then(|b| {
                        if hosted {
                            self.others
                                .iter()
                                .find(|o| o.name == b.name)
                                .map(|o| o.id.clone())
                        } else {
                            SAMPLES
                                .iter()
                                .find(|s| s.2 == b.name)
                                .map(|s| s.0.to_string())
                        }
                    })
                    .unwrap_or_default();
                let label = if hosted {
                    &c.select_template
                } else {
                    &t.ui.header.templates
                };
                ui.choice("other", label, &chosen, options)
                    .on_change(move |m, id, cx| {
                        m.error.clear();
                        if hosted {
                            cx.effect(Effect::Intent {
                                name: intent::PICK_OTHER.into(),
                                arg: serde_json::json!({ "id": id }),
                            });
                        } else if let Some(other) = sample(id) {
                            cx.env.app.set_other(Some(other));
                        }
                    });
            })
            .wrap()
            .id("pick");
            if self.reading.is_some() {
                ui.progress("reading", &t.ui.messages.loading);
            }
            if !self.error.is_empty() {
                ui.notice("error", &self.error).tone(Tone::Error);
            }
            if self.b.is_some() {
                ui.row(|ui| {
                    ui.value(
                        "second",
                        c.file_b_label.trim_end_matches([':', ' ']),
                        &name_b,
                    );
                    ui.button("clear", "✕")
                        .help(&c.clear)
                        .on_press(|_, cx| cx.env.app.set_other(None));
                })
                .wrap()
                .id("chosen");
            }
        });
        let Some(comparison) = self.comparison() else {
            ui.notice("none", &c.empty_hint).title(&c.empty_title);
            return;
        };

        // ---- how alike they are, and the report
        let score = comparison.similarity_score;
        ui.row(|ui| {
            ui.value(
                "similarity",
                &c.similarity,
                format!("{} %", fmt::number(score * 100.0, 1, env.decimal_comma)),
            )
            .card()
            .tone(if score > 0.9 {
                Tone::Good
            } else if score > 0.7 {
                Tone::Warning
            } else {
                Tone::Error
            });
            ui.button(
                "report",
                if self.report_busy {
                    &c.exporting
                } else {
                    &c.export_pdf
                },
            )
            .primary()
            .enabled(!self.report_busy)
            .on_press(|m, cx| {
                m.report_busy = true;
                cx.effect(Effect::Report {
                    name: "comparison_report.pdf".into(),
                    typst: "typst".into(),
                });
            });
            ui.button("typst_file", &c.export_typ).on_press(|_, cx| {
                cx.effect(Effect::SaveFile {
                    name: "comparison_report.typ".into(),
                    mime: "text/plain".into(),
                    resource: "typst".into(),
                })
            });
        })
        .wrap()
        .id("head");
        ui.resource("typst", key_of(&(self.shown, &env.lang)), |m, env| {
            Resource::text(m.report(env))
        });

        // ---- the view and what it lets the user set
        let modes = Mode::ALL
            .into_iter()
            .map(|m| Opt::new(m.id(), m.title(t)))
            .collect();
        ui.choice("mode", "", self.mode.id(), modes)
            .chips()
            .on_change(|m, key, _| {
                if let Some(mode) = Mode::from_id(key) {
                    m.mode = mode;
                }
            });
        let units = self.units;
        let range = |metric: (f64, f64, f64), imperial: (f64, f64, f64)| match units {
            UnitSystem::Metric => metric,
            UnitSystem::Imperial => imperial,
        };
        match self.mode {
            Mode::Polar | Mode::Cartesian => {
                let planes_a = self
                    .a
                    .as_ref()
                    .map(|a| half_planes(&a.ldt))
                    .unwrap_or_default();
                let planes_b = self
                    .b
                    .as_ref()
                    .map(|b| half_planes(&b.ldt))
                    .unwrap_or_default();
                let at = |planes: &[f64], c: f64| {
                    planes
                        .iter()
                        .position(|p| (p - c).abs() < 0.01)
                        .unwrap_or(0) as f64
                };
                ui.grid(230.0, |ui| {
                    let (pa, pb) = (planes_a.clone(), planes_b.clone());
                    ui.slider(
                        "c_a",
                        &c.file_a_c_plane,
                        at(&planes_a, self.c_a),
                        0.0..=(planes_a.len().max(1) - 1) as f64,
                    )
                    .step(1.0)
                    .shown_as(format!("C {:.0}°", self.c_a))
                    .live()
                    .on_change(move |m, i, _| {
                        let Some(c) = pa.get(i.round() as usize).copied() else {
                            return;
                        };
                        m.c_a = c;
                        if m.linked {
                            m.c_b = nearest(&pb, c);
                        }
                    });
                    let (pa, pb) = (planes_a.clone(), planes_b.clone());
                    ui.slider(
                        "c_b",
                        &c.file_b_c_plane,
                        at(&planes_b, self.c_b),
                        0.0..=(planes_b.len().max(1) - 1) as f64,
                    )
                    .step(1.0)
                    .shown_as(format!("C {:.0}°", self.c_b))
                    .live()
                    .on_change(move |m, i, _| {
                        let Some(c) = pb.get(i.round() as usize).copied() else {
                            return;
                        };
                        m.c_b = c;
                        if m.linked {
                            m.c_a = nearest(&pa, c);
                        }
                    });
                })
                .id("cuts");
                ui.toggle("linked", &c.link_sliders, self.linked)
                    .on_change(|m, on, _| m.linked = on);
            }
            Mode::Cone => {
                let (lo, hi, step) = range((1.0, 15.0, 0.5), (3.0, 50.0, 1.0));
                ui.grid(230.0, |ui| {
                    ui.slider(
                        "cone_height",
                        &t.diagram.cone.mounting_height,
                        units.convert_meters(self.cone_height),
                        lo..=hi,
                    )
                    .step(step)
                    .unit(units.distance_label())
                    .live()
                    .on_change(move |m, v, _| m.cone_height = units.to_meters(v));
                })
                .id("set");
            }
            Mode::Isolux => {
                let f = &t.ui.floodlight;
                ui.grid(230.0, |ui| {
                    let (lo, hi, step) = range((3.0, 30.0, 0.5), (10.0, 100.0, 1.0));
                    ui.slider(
                        "iso_height",
                        &f.mounting_height,
                        units.convert_meters(self.iso_height),
                        lo..=hi,
                    )
                    .step(step)
                    .unit(units.distance_label())
                    .live()
                    .on_change(move |m, v, _| m.iso_height = units.to_meters(v));
                    ui.slider("tilt", &f.tilt_angle, self.tilt, 0.0..=80.0)
                        .step(1.0)
                        .unit("°")
                        .live()
                        .on_change(|m, v, _| m.tilt = v);
                    let (lo, hi, step) = range((10.0, 100.0, 5.0), (30.0, 300.0, 10.0));
                    ui.slider(
                        "area",
                        &f.area_size,
                        units.convert_meters(self.area),
                        lo..=hi,
                    )
                    .step(step)
                    .unit(units.distance_label())
                    .live()
                    .on_change(move |m, v, _| m.area = units.to_meters(v));
                })
                .id("set");
            }
            _ => {}
        }

        // ---- the pictures
        let size = self.mode.size();
        let key = self.key(env);
        if self.mode.overlaid() {
            ui.svg("overlay", size, key, |m, env| {
                Resource::svg(m.svg(env, &svg_theme(env), false))
            })
            .wheel_zoom()
            .height(560.0)
            .alt(self.mode.title(t))
            .fact("mode", self.mode.id());
        } else {
            ui.grid(340.0, |ui| {
                ui.column(|ui| {
                    ui.label(&name_a).id("name_a");
                    ui.svg("a", size, key, |m, env| {
                        Resource::svg(m.svg(env, &svg_theme(env), false))
                    })
                    .zoom()
                    .alt(&name_a)
                    .fact("mode", self.mode.id());
                });
                ui.column(|ui| {
                    ui.label(&name_b).id("name_b");
                    ui.svg("b", size, key, |m, env| {
                        Resource::svg(m.svg(env, &svg_theme(env), true))
                    })
                    .zoom()
                    .alt(&name_b);
                });
            })
            .id("pair");
        }

        // ---- the numbers
        let number = |v: f64, unit: &str| {
            if v.is_finite() {
                let unit = if unit.is_empty() {
                    String::new()
                } else {
                    format!(" {unit}")
                };
                format!("{}{unit}", fmt::number(v, 1, env.decimal_comma))
            } else {
                "–".to_string()
            }
        };
        let signed = |v: f64| {
            if v.is_finite() {
                let sign = if v > 0.0 { "+" } else { "" };
                format!("{sign}{}", fmt::number(v, 1, env.decimal_comma))
            } else {
                "–".to_string()
            }
        };
        let rows = comparison
            .metrics
            .iter()
            .map(|m| {
                Row::new(
                    &m.key,
                    vec![
                        m.name.clone(),
                        number(m.value_a, &m.unit),
                        number(m.value_b, &m.unit),
                        signed(m.delta),
                        format!("{} %", signed(m.delta_percent)),
                    ],
                )
                .tone(match m.significance {
                    Significance::Negligible => Tone::Normal,
                    Significance::Minor => Tone::Accent,
                    Significance::Moderate => Tone::Warning,
                    Significance::Major => Tone::Error,
                })
            })
            .collect();
        ui.table(
            "metrics",
            vec![
                Column::new("metric", &c.metric),
                Column::new("a", &c.file_a).end(),
                Column::new("b", &c.file_b).end(),
                Column::new("delta", &c.delta).end(),
                Column::new("percent", &c.percent).end(),
            ],
            rows,
        )
        .fact("similarity", format!("{:.3}", score));
    }
}

#[cfg(test)]
mod tests;
