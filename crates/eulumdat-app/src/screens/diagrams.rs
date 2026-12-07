//! The luminaire's diagrams: its light distribution in every usual view.
//!
//! One screen for the editor's diagram tabs (polar, cartesian, beam angle,
//! 3D butterfly, heatmap, cone with its illuminance table, the floodlight
//! views V-H, isolux, ISO view and isocandela, BUG rating, LCS). The
//! pictures are the core's (`eulumdat::diagram`); this screen chooses the
//! view, offers what each view lets the user set, and saves the picture.
//!
//! The luminaire is the app's ([`crate::app::AppCtx`]); a host that has one
//! of its own (the web's editor until it has moved) brings it with
//! [`Diagrams::show`].

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::diagram::{
    ButterflyDiagram, CartesianDiagram, ConeDiagram, ConeDiagramLabels, ConeIlluminanceTable,
    FloodlightCartesianDiagram, HeatmapDiagram, IsocandelaDiagram, IsoluxDiagram, IsoluxParams,
    IsometricConfig, PolarDiagram, SvgTheme, YScale,
};
use eulumdat::{
    BugDiagram, Eulumdat, PhotometricCalculations, PhotometricSummary, SymmetryHandler, UnitSystem,
};
use eulumdat_i18n::Locale;

use super::svg_theme;
use crate::ui::node::Claims;
use crate::ui::{
    key_of, Column, Cx, Effect, Env, LinkPairs, Opt, PointerPhase, Resource, Row, Screen, Tone, Ui,
};

/// A view of the light distribution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Polar,
    Cartesian,
    Beam,
    Butterfly,
    Heatmap,
    Cone,
    Vh,
    Isolux,
    /// The footprint in discrete bands with a stepped legend (as on the
    /// sheets of the building trade).
    IsoluxBands,
    IsoView,
    Isocandela,
    Bug,
    Lcs,
}

impl View {
    pub const ALL: [View; 13] = [
        View::Polar,
        View::Cartesian,
        View::Beam,
        View::Butterfly,
        View::Heatmap,
        View::Cone,
        View::Vh,
        View::Isolux,
        View::IsoluxBands,
        View::IsoView,
        View::Isocandela,
        View::Bug,
        View::Lcs,
    ];

    /// Its name in links (the editor's tab ids).
    pub fn id(self) -> &'static str {
        match self {
            View::Polar => "polar",
            View::Cartesian => "cartesian",
            View::Beam => "beam",
            View::Butterfly => "3d",
            View::Heatmap => "heatmap",
            View::Cone => "cone",
            View::Vh => "vh",
            View::Isolux => "isolux",
            View::IsoluxBands => "isolux-bands",
            View::IsoView => "iso-view",
            View::Isocandela => "isocandela",
            View::Bug => "bug",
            View::Lcs => "lcs",
        }
    }

    pub fn from_id(id: &str) -> Option<View> {
        View::ALL.into_iter().find(|v| v.id() == id)
    }

    /// Its short name (a chip, a tab).
    pub fn title(self, locale: &Locale) -> String {
        let t = &locale.ui.tabs;
        match self {
            View::Polar => &t.polar,
            View::Cartesian => &t.cartesian,
            View::Beam => &t.beam_angle,
            View::Butterfly => &t.diagram_3d,
            View::Heatmap => &t.heatmap,
            View::Cone => &t.cone,
            View::Vh => &t.floodlight_vh,
            View::Isolux => &t.floodlight_isolux,
            View::IsoluxBands => {
                return format!(
                    "{} ({})",
                    t.floodlight_isolux, locale.dashboard.templates.aec
                )
            }
            View::IsoView => &t.iso_view,
            View::Isocandela => &t.floodlight_isocandela,
            View::Bug => &t.bug_rating,
            View::Lcs => &t.lcs,
        }
        .clone()
    }

    /// Its full name (a page's heading).
    pub fn heading(self, locale: &Locale) -> String {
        let (t, d) = (&locale.ui.diagram, &locale.diagram.title);
        match self {
            View::Polar => &d.polar,
            View::Cartesian => &d.cartesian,
            View::Cone => &d.cone,
            View::Butterfly => &t.title_3d,
            View::Heatmap => &t.title_heatmap,
            View::Vh => &t.title_floodlight_vh,
            View::Isolux => &t.title_isolux,
            View::IsoView => &t.title_iso_view,
            View::Isocandela => &t.title_isocandela,
            View::Bug => &t.title_bug,
            View::Lcs => &t.title_lcs,
            View::Beam | View::IsoluxBands => return self.title(locale),
        }
        .clone()
    }

    /// One line on what it shows (the standard it follows), where there
    /// is something to say.
    pub fn about(self, locale: &Locale) -> Option<String> {
        let t = &locale.ui;
        // (the web's older lines go on about the mouse: "… | Scroll to zoom")
        let first = |line: &String| line.split(" | ").next().unwrap_or_default().to_string();
        let line = match self {
            View::Vh => first(&t.floodlight.vh_subtitle),
            View::Isolux | View::IsoluxBands => first(&t.floodlight.isolux_subtitle),
            View::IsoView => first(&t.diagram.desc_iso_view),
            View::Isocandela => first(&t.floodlight.isocandela_subtitle),
            View::Bug => first(&t.spectral.bug_subtitle),
            View::Lcs => first(&t.spectral.lcs_subtitle),
            View::Beam => first(&t.diagram.beam_angle_tooltip),
            _ => String::new(),
        };
        Some(line).filter(|l| !l.is_empty())
    }

    /// The group it stands in (the editor's tab groups).
    fn group(self, locale: &Locale) -> String {
        let t = &locale.ui.tabs;
        match self {
            View::Vh | View::Isolux | View::IsoluxBands | View::IsoView | View::Isocandela => {
                &t.floodlight
            }
            View::Bug | View::Lcs => &t.analysis,
            _ => &t.diagrams,
        }
        .clone()
    }

    /// The picture's size as it is made (its shape on the screen).
    fn size(self, bug_details: bool) -> (f64, f64) {
        match self {
            View::Polar | View::Beam => (500.0, 500.0),
            View::Cartesian => (500.0, 380.0),
            View::Butterfly => (500.0, 450.0),
            View::Heatmap => (700.0, 500.0),
            View::Cone => (500.0, 400.0),
            View::Vh => (600.0, 400.0),
            View::Isolux | View::IsoView | View::Isocandela => (600.0, 500.0),
            View::IsoluxBands => (500.0, 500.0),
            View::Bug if bug_details => (550.0, 350.0),
            View::Bug => (400.0, 350.0),
            View::Lcs => (510.0, 315.0),
        }
    }

    /// The saved picture's file name.
    pub fn file(self) -> &'static str {
        match self {
            View::Polar => "polar_diagram.svg",
            View::Cartesian => "cartesian_diagram.svg",
            View::Beam => "beam_angle_diagram.svg",
            View::Butterfly => "butterfly_diagram.svg",
            View::Heatmap => "intensity_heatmap.svg",
            View::Cone => "cone_diagram.svg",
            View::Vh => "floodlight_vh.svg",
            View::Isolux => "isolux_footprint.svg",
            View::IsoluxBands => "isolux_bands.svg",
            View::IsoView => "isolux_iso_view.svg",
            View::Isocandela => "isocandela.svg",
            View::Bug => "bug_rating.svg",
            View::Lcs => "lcs_classification.svg",
        }
    }
}

/// How much stands around the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frame {
    /// The tool by itself: the chooser, the view's settings, the picture
    /// to zoom, its file to save.
    #[default]
    Tool,
    /// A page of a host with its own navigation: the view's heading and
    /// what it is, its settings, the picture to zoom.
    Page,
    /// A picture among others: the view's settings and the picture, still.
    Card,
}

/// The screen's state.
#[derive(Clone)]
pub struct Diagrams {
    ldt: Option<Arc<Eulumdat>>,
    /// Counts the luminaires shown (a picture's key).
    shown: u64,
    /// The luminaire is the host's, not the app's.
    pub hosted: bool,
    /// The views on offer (none: all of them). With one view there is no
    /// chooser.
    pub offered: Vec<View>,
    /// How much stands around the picture.
    pub frame: Frame,
    pub units: UnitSystem,
    pub view: View,
    /// The C-plane cut shown instead of the usual picture (polar,
    /// cartesian, cone).
    pub c_plane: Option<f64>,
    /// Cone: the mounting height (m).
    pub height: f64,
    /// Isolux: mounting height (m), tilt (°), half the area's side (m).
    pub iso_height: f64,
    pub tilt: f64,
    pub area: f64,
    /// V-H: a logarithmic intensity axis.
    pub log_scale: bool,
    /// BUG: with the zones' lumens.
    pub bug_details: bool,
    /// 3D: the solid turned about its vertical axis (°), and how steeply
    /// it is looked at from above (°).
    pub turn: f64,
    pub view_tilt: f64,
    /// 3D: where a drag on the picture began, and the view then.
    grab: Option<([f64; 2], f64, f64)>,
}

/// The 3D view as it is first shown.
const VIEW_TILT: f64 = 60.0;

impl Default for Diagrams {
    fn default() -> Self {
        Self {
            ldt: None,
            shown: 0,
            hosted: false,
            offered: Vec::new(),
            frame: Frame::Tool,
            units: UnitSystem::default(),
            view: View::default(),
            c_plane: None,
            height: 3.0,
            iso_height: 10.0,
            tilt: 0.0,
            area: 20.0,
            log_scale: false,
            bug_details: false,
            turn: 0.0,
            view_tilt: VIEW_TILT,
            grab: None,
        }
    }
}

impl Diagrams {
    /// A screen whose luminaire the host brings ([`Self::show`]).
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// A page of a host: these views (the first one shown), the host's
    /// luminaire.
    pub fn page(views: &[View]) -> Self {
        Self {
            hosted: true,
            offered: views.to_vec(),
            frame: Frame::Page,
            view: views.first().copied().unwrap_or_default(),
            ..Self::default()
        }
    }

    /// One view as a picture among others, with the host's luminaire.
    pub fn card(view: View) -> Self {
        Self {
            hosted: true,
            offered: vec![view],
            frame: Frame::Card,
            view,
            ..Self::default()
        }
    }

    /// The views the user can choose from.
    pub fn views(&self) -> Vec<View> {
        if self.offered.is_empty() {
            View::ALL.to_vec()
        } else {
            self.offered.clone()
        }
    }

    /// The luminaire to draw (a host's; the app's comes by itself).
    pub fn show(&mut self, ldt: Option<Arc<Eulumdat>>) {
        let same = match (&self.ldt, &ldt) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.ldt = ldt;
            self.shown += 1;
            // a cut the new luminaire does not have is none
            if let (Some(c), Some(ldt)) = (self.c_plane, &self.ldt) {
                if !self.planes(ldt).iter().any(|p| (p - c).abs() < 1e-6) {
                    self.c_plane = None;
                }
            }
        }
    }

    pub fn luminaire(&self) -> Option<&Arc<Eulumdat>> {
        self.ldt.as_ref()
    }

    /// The C-planes the view's slider steps through (none: no slider).
    fn planes(&self, ldt: &Eulumdat) -> Vec<f64> {
        match self.view {
            View::Polar => PolarDiagram::available_c_planes(ldt),
            View::Cartesian | View::Cone if ConeDiagram::has_c_plane_variation(ldt) => {
                SymmetryHandler::expand_c_angles(ldt)
                    .into_iter()
                    .filter(|a| *a <= 360.0)
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// The picture, in `theme`.
    fn svg(&self, env: &Env, theme: &SvgTheme) -> String {
        let Some(ldt) = self.ldt.as_deref() else {
            return String::new();
        };
        let (w, h) = self.view.size(self.bug_details);
        let units = self.units;
        match self.view {
            View::Polar => PolarDiagram::render_svg(ldt, self.c_plane, w, h, theme),
            View::Cartesian => {
                let summary = PhotometricSummary::from_eulumdat(ldt);
                match self.c_plane {
                    Some(c) => CartesianDiagram::from_eulumdat_for_plane(ldt, c, w, h),
                    None => CartesianDiagram::from_eulumdat(ldt, w, h, 8),
                }
                .to_svg_with_summary(w, h, theme, &summary)
            }
            View::Beam => {
                let analysis = PhotometricCalculations::beam_field_analysis(ldt);
                PolarDiagram::from_eulumdat(ldt).to_svg_with_beam_field_angles(
                    w,
                    h,
                    theme,
                    &analysis,
                    analysis.is_batwing,
                )
            }
            View::Butterfly => {
                ButterflyDiagram::render_svg_turned(ldt, w, h, self.view_tilt, self.turn, theme)
            }
            View::Heatmap => {
                let summary = PhotometricSummary::from_eulumdat(ldt);
                HeatmapDiagram::from_eulumdat(ldt, w, h).to_svg_with_summary(w, h, theme, &summary)
            }
            View::Cone => {
                let cone = match self.c_plane {
                    Some(c) => ConeDiagram::from_eulumdat_for_plane(ldt, self.height, c),
                    None => ConeDiagram::from_eulumdat(ldt, self.height),
                };
                let t = &env.locale.diagram.cone;
                let labels = ConeDiagramLabels {
                    beam_angle: t.beam_angle.clone(),
                    field_angle: t.field_angle.clone(),
                    mounting_height: t.mounting_height.clone(),
                    beam_diameter: t.beam_diameter.clone(),
                    field_diameter: t.field_diameter.clone(),
                    intensity_50: t.intensity_50.clone(),
                    intensity_10: t.intensity_10.clone(),
                    floor: t.floor.clone(),
                    meter: t.meter.clone(),
                    c_plane_label: t.c_plane.clone(),
                };
                cone.to_svg_with_units(w, h, theme, &labels, units)
            }
            View::Vh => {
                let scale = if self.log_scale {
                    YScale::Logarithmic
                } else {
                    YScale::Linear
                };
                FloodlightCartesianDiagram::from_eulumdat(ldt, w, h, scale).to_svg(w, h, theme)
            }
            View::Isolux | View::IsoluxBands => {
                let params = IsoluxParams {
                    mounting_height: self.iso_height,
                    tilt_angle: self.tilt,
                    area_half_width: self.area,
                    area_half_depth: self.area,
                    grid_resolution: 60,
                };
                let diagram = IsoluxDiagram::from_eulumdat_with_units(ldt, w, h, params, units);
                if self.view == View::Isolux {
                    diagram.to_svg_with_units(w, h, theme, units)
                } else {
                    diagram.to_svg_aec(w, h, theme, units)
                }
            }
            View::IsoView => {
                let params = IsoluxParams {
                    mounting_height: 10.0,
                    tilt_angle: 0.0,
                    area_half_width: 30.0,
                    area_half_depth: 15.0,
                    grid_resolution: 50,
                };
                let label = &env.locale.ui.diagram.title_iso_view;
                let title = if !ldt.luminaire_name.is_empty() {
                    format!("{label} {}", ldt.luminaire_name)
                } else if !ldt.identification.is_empty() {
                    format!("{label} {}", ldt.identification)
                } else {
                    label.clone()
                };
                IsoluxDiagram::from_eulumdat_with_units(ldt, w, h, params, units).to_svg_isometric(
                    w,
                    h,
                    theme,
                    &IsometricConfig::default(),
                    units,
                    ldt,
                    &title,
                )
            }
            View::Isocandela => IsocandelaDiagram::from_eulumdat(ldt, w, h).to_svg(w, h, theme),
            View::Bug => {
                let diagram = BugDiagram::from_eulumdat(ldt);
                if self.bug_details {
                    diagram.to_svg_with_details(w, h, theme)
                } else {
                    diagram.to_svg(w, h, theme)
                }
            }
            View::Lcs => BugDiagram::from_eulumdat(ldt).to_lcs_svg(w, h, theme),
        }
    }

    /// What the picture depends on.
    fn key(&self, env: &Env) -> u64 {
        key_of(&(
            self.shown,
            self.view,
            self.c_plane.map(f64::to_bits),
            self.height.to_bits(),
            (
                self.iso_height.to_bits(),
                self.tilt.to_bits(),
                self.area.to_bits(),
            ),
            (self.log_scale, self.bug_details),
            (self.turn.to_bits(), self.view_tilt.to_bits()),
            (self.units == UnitSystem::Imperial, env.dark, &env.lang),
        ))
    }
}

/// The range of a height or a size slider in the user's units.
fn range(units: UnitSystem, metric: (f64, f64, f64), imperial: (f64, f64, f64)) -> (f64, f64, f64) {
    match units {
        UnitSystem::Metric => metric,
        UnitSystem::Imperial => imperial,
    }
}

/// An illuminance as the table writes it (more digits for small values).
fn illuminance(lux: f64, units: UnitSystem, env: &Env) -> String {
    let v = units.convert_lux(lux);
    let digits = if v >= 100.0 {
        0
    } else if v >= 10.0 {
        1
    } else {
        2
    };
    crate::ui::fmt::number(v, digits, env.decimal_comma)
}

impl Screen for Diagrams {
    const ROUTE: &'static str = "diagrams";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let mut d = Self::default();
        let number = |v: &str| v.parse::<f64>().ok().filter(|v| v.is_finite());
        for (key, value) in link {
            match key.as_str() {
                "diagram" => d.view = View::from_id(value).unwrap_or_default(),
                "cplane" => d.c_plane = number(value).filter(|v| (0.0..=360.0).contains(v)),
                "height" => d.height = number(value).map_or(d.height, |v| v.clamp(1.0, 15.0)),
                "isoheight" => {
                    d.iso_height = number(value).map_or(d.iso_height, |v| v.clamp(3.0, 30.0))
                }
                "tilt" => d.tilt = number(value).map_or(d.tilt, |v| v.clamp(0.0, 80.0)),
                "area" => d.area = number(value).map_or(d.area, |v| v.clamp(10.0, 100.0)),
                "log" => d.log_scale = value == "1",
                "details" => d.bug_details = value == "1",
                "turn" => d.turn = number(value).map_or(d.turn, |v| v.rem_euclid(360.0)),
                "viewtilt" => {
                    d.view_tilt = number(value).map_or(d.view_tilt, |v| v.clamp(10.0, 85.0))
                }
                _ => {}
            }
        }
        d
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            let (ldt, units) = cx
                .env
                .app
                .read(|s| (s.luminaire.as_ref().map(|l| l.ldt.clone()), s.units));
            self.units = units;
            self.show(ldt);
        }
    }

    fn link(&self) -> LinkPairs {
        let d = Self::default();
        let mut link = vec![("diagram".to_string(), self.view.id().to_string())];
        let mut add = |key: &str, value: String| link.push((key.to_string(), value));
        if let Some(c) = self.c_plane {
            add("cplane", format!("{c:.0}"));
        }
        match self.view {
            View::Cone if self.height != d.height => add("height", format!("{}", self.height)),
            View::Isolux | View::IsoluxBands => {
                if self.iso_height != d.iso_height {
                    add("isoheight", format!("{}", self.iso_height));
                }
                if self.tilt != d.tilt {
                    add("tilt", format!("{}", self.tilt));
                }
                if self.area != d.area {
                    add("area", format!("{}", self.area));
                }
            }
            View::Butterfly => {
                if self.turn != d.turn {
                    add("turn", format!("{:.0}", self.turn));
                }
                if self.view_tilt != d.view_tilt {
                    add("viewtilt", format!("{:.0}", self.view_tilt));
                }
            }
            View::Vh if self.log_scale => add("log", "1".into()),
            View::Bug if self.bug_details => add("details", "1".into()),
            _ => {}
        }
        link
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        if !self.hosted {
            ui.screen().title(&t.ui.tabs.diagrams);
        }
        let Some(ldt) = self.ldt.clone() else {
            ui.notice("empty", &t.goniosim.select_luminaire);
            return;
        };
        let offered = self.views();
        if self.frame == Frame::Page {
            ui.heading(self.view.heading(t)).id("heading");
        }
        if offered.len() > 1 {
            let options = offered
                .iter()
                .map(|v| Opt::new(v.id(), v.title(t)).group(v.group(t)))
                .collect();
            let chooser = ui.choice("view", "", self.view.id(), options);
            // (a few views side by side: a switch; many: chips that wrap)
            if offered.len() <= 4 {
                chooser.segmented()
            } else {
                chooser.chips()
            }
            .on_change(|m, key, _| {
                if let Some(view) = View::from_id(key).filter(|v| m.views().contains(v)) {
                    m.view = view;
                    // (each view has its own cuts)
                    m.c_plane = None;
                }
            });
        }
        if self.frame != Frame::Card {
            if let Some(about) = self.view.about(t) {
                ui.hint(about).id("about");
            }
        }

        // ---- what the view lets the user set: sliders side by side, then
        // the switches and buttons in a row
        let planes = self.planes(&ldt);
        let units = self.units;
        let cut = self.c_plane.map(|c| {
            (
                c,
                planes
                    .iter()
                    .position(|p| (p - c).abs() < 1e-6)
                    .unwrap_or(0),
            )
        });
        let footprint = matches!(self.view, View::Isolux | View::IsoluxBands);
        // (a card is a still picture: its 3D view is the usual one)
        let turnable = self.view == View::Butterfly && self.frame != Frame::Card;
        if matches!(self.view, View::Cone) || footprint || cut.is_some() || turnable {
            ui.grid(230.0, |ui| {
                if turnable {
                    let s = &t.ui.light_scene;
                    ui.slider("turn", &s.rotation, self.turn, 0.0..=360.0)
                        .step(1.0)
                        .unit("°")
                        .live()
                        .on_change(|m, v, _| m.turn = v);
                    ui.slider("view_tilt", &s.tilt, self.view_tilt, 10.0..=85.0)
                        .step(1.0)
                        .unit("°")
                        .live()
                        .on_change(|m, v, _| m.view_tilt = v);
                }
                if matches!(self.view, View::Cone) {
                    let (lo, hi, step) = range(units, (1.0, 15.0, 0.5), (3.0, 50.0, 1.0));
                    ui.slider(
                        "height",
                        &t.diagram.cone.mounting_height,
                        units.convert_meters(self.height),
                        lo..=hi,
                    )
                    .step(step)
                    .unit(units.distance_label())
                    .live()
                    .on_change(move |m, v, _| m.height = units.to_meters(v));
                }
                if footprint {
                    let f = &t.ui.floodlight;
                    let (lo, hi, step) = range(units, (3.0, 30.0, 0.5), (10.0, 100.0, 1.0));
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
                    let (lo, hi, step) = range(units, (10.0, 100.0, 5.0), (30.0, 300.0, 10.0));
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
                }
                // a cut through one C-plane, stepped through
                if let Some((c, at)) = cut {
                    let all = planes.clone();
                    ui.slider(
                        "cplane",
                        &t.diagram.axis.c_plane,
                        at as f64,
                        0.0..=(planes.len().max(1) - 1) as f64,
                    )
                    .step(1.0)
                    .shown_as(format!("C {c:.0}°"))
                    .live()
                    .on_change(move |m, i, _| {
                        m.c_plane = all.get(i.round() as usize).copied();
                    });
                }
            })
            .id("set");
        }
        ui.row(|ui| {
            if matches!(self.view, View::Vh) {
                let f = &t.ui.floodlight;
                ui.choice(
                    "scale",
                    "",
                    if self.log_scale { "log" } else { "linear" },
                    vec![
                        Opt::new("linear", &f.linear_scale),
                        Opt::new("log", &f.log_scale),
                    ],
                )
                .segmented()
                .on_change(|m, key, _| m.log_scale = key == "log");
            }
            if matches!(self.view, View::Bug) {
                let b = &t.ui.bug_rating;
                ui.toggle("details", &b.show_details, self.bug_details)
                    .on_change(|m, on, _| m.bug_details = on);
            }
            if turnable && (self.turn != 0.0 || self.view_tilt != VIEW_TILT) {
                ui.button("reset_view", &t.ui.light_scene.reset_view)
                    .on_press(|m, _| {
                        m.turn = 0.0;
                        m.view_tilt = VIEW_TILT;
                    });
            }
            if !planes.is_empty() {
                if cut.is_some() {
                    ui.button("cplane_off", format!("✕ {}", t.diagram.cone.all_planes))
                        .on_press(|m, _| m.c_plane = None);
                } else {
                    let first = planes[0];
                    ui.button("cplane_on", &t.ui.butterfly.c_plane_selector)
                        .on_press(move |m, _| m.c_plane = Some(first));
                }
            }
            // (a host with its own menus saves the file from there)
            if self.frame == Frame::Tool {
                let name = self.view.file();
                ui.button("save", &t.ui.file.export_svg)
                    .on_press(move |_, cx| {
                        cx.effect(Effect::SaveFile {
                            name: name.into(),
                            mime: "image/svg+xml".into(),
                            resource: "file".into(),
                        })
                    });
            }
        })
        .wrap()
        .id("bar");

        // ---- the picture
        let size = self.view.size(self.bug_details);
        let key = self.key(env);
        let picture = ui.svg("diagram", size, key, |m, env| {
            Resource::svg(m.svg(env, &svg_theme(env)))
        });
        let picture = match self.frame {
            Frame::Tool => picture.wheel_zoom().height(560.0),
            Frame::Page => picture.wheel_zoom().height(640.0),
            // (as wide as its place, and the wheel scrolls the page)
            Frame::Card => picture,
        };
        // the 3D view is turned by dragging it: across turns the solid,
        // up and down tilts the view
        let picture = if turnable {
            picture
                .claims(Claims::Drag)
                .cursor("grab")
                .on_pointer(|m, p, _| match p.phase {
                    PointerPhase::Down => m.grab = Some(([p.x, p.y], m.turn, m.view_tilt)),
                    PointerPhase::Move | PointerPhase::Up => {
                        let Some((from, turn, tilt)) = m.grab else {
                            return;
                        };
                        // (the picture is 500 units wide: once across is a half turn)
                        m.turn = (turn + (p.x - from[0]) * 0.36).rem_euclid(360.0).round();
                        m.view_tilt = (tilt + (p.y - from[1]) * 0.2).clamp(10.0, 85.0).round();
                        if p.phase == PointerPhase::Up {
                            m.grab = None;
                        }
                    }
                    PointerPhase::Cancel => m.grab = None,
                    _ => {}
                })
        } else {
            picture
        };
        let picture = picture
            .alt(self.view.title(t))
            .fact("view", self.view.id())
            .fact(
                "cplane",
                self.c_plane.map_or(String::new(), |c| format!("{c:.0}")),
            );
        if turnable {
            picture.fact("turn", format!("{:.0}", self.turn));
        }
        // the same picture as a file: on paper white, whatever the screen
        // wears (it goes into reports and data sheets)
        ui.resource("file", key, |m, env| {
            Resource::svg(m.svg(env, &SvgTheme::light_with_locale(&env.locale)))
        });

        // ---- what belongs under the picture
        if turnable {
            ui.hint(&t.ui.butterfly.drag_hint).id("drag_hint");
        }
        match self.view {
            View::Cone => self.cone_table(ui, &ldt),
            View::Vh => {
                let f = &t.ui.floodlight;
                let nema = PhotometricCalculations::nema_classification(&ldt);
                ui.value("nema", &f.nema_classification, &nema.designation)
                    .detail(format!(
                        "10 % of I_max through the beam axis · I_max {:.0} cd/klm",
                        nema.i_max
                    ));
                ui.table(
                    "spread",
                    vec![
                        Column::new("plane", ""),
                        Column::new("spread", "").end(),
                        Column::new("type", ""),
                    ],
                    vec![
                        Row::new(
                            "h",
                            vec![
                                f.h_plane.clone(),
                                eulumdat::format_angle(nema.horizontal_spread),
                                format!("Type {}", nema.horizontal_type),
                            ],
                        ),
                        Row::new(
                            "v",
                            vec![
                                f.v_plane.clone(),
                                eulumdat::format_angle(nema.vertical_spread),
                                format!("Type {}", nema.vertical_type),
                            ],
                        ),
                    ],
                );
            }
            View::Bug => {
                let b = &t.ui.bug_rating;
                let rating = BugDiagram::from_eulumdat(&ldt).rating;
                let worst = rating.b.max(rating.u).max(rating.g);
                ui.value(
                    "rating",
                    if self.bug_details {
                        &b.title_detailed
                    } else {
                        &b.title
                    },
                    format!("B{} U{} G{}", rating.b, rating.u, rating.g),
                )
                .tone(match worst {
                    0 | 1 => Tone::Good,
                    2 => Tone::Normal,
                    3 => Tone::Warning,
                    _ => Tone::Error,
                });
                ui.hint(if self.bug_details {
                    &b.footer_detailed
                } else {
                    &b.footer_basic
                })
                .id("footer");
            }
            View::Lcs => {
                ui.hint(&t.ui.lcs.footer).id("footer");
            }
            _ => {}
        }
    }
}

impl Diagrams {
    /// Cone: beam and field diameters and illuminances over heights.
    fn cone_table(&self, ui: &mut Ui<'_, Self>, ldt: &Eulumdat) {
        let env = ui.env();
        let t = &ui.locale().diagram.cone.illuminance_table;
        let units = self.units;
        let step = if self.height <= 3.0 {
            0.5
        } else if self.height <= 8.0 {
            1.0
        } else {
            2.0
        };
        let table = match self.c_plane {
            Some(c) => ConeIlluminanceTable::from_eulumdat_for_plane(ldt, step, self.height, c),
            None => ConeIlluminanceTable::from_eulumdat(ldt, step, self.height),
        };
        if table.total_flux <= 0.0 {
            ui.notice("no_flux", &t.no_flux);
            return;
        }
        let (m, lx) = (units.distance_label(), units.illuminance_label());
        let length = |v: f64| crate::ui::fmt::number(units.convert_meters(v), 2, env.decimal_comma);
        let rows = table
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let diameter = |v: Option<f64>| v.map_or("—".to_string(), length);
                let lux =
                    |v: Option<f64>| v.map_or("—".to_string(), |e| illuminance(e, units, env));
                Row::new(
                    format!("h{i}"),
                    vec![
                        length(row.height),
                        format!(
                            "{} / {}",
                            diameter(row.beam_diameter),
                            diameter(row.field_diameter)
                        ),
                        illuminance(row.e_nadir, units, env),
                        lux(row.e_beam_c0),
                        lux(row.e_beam_c90),
                    ],
                )
            })
            .collect();
        ui.section("illuminance", &t.title, |ui| {
            ui.table(
                "table",
                vec![
                    Column::new("height", format!("{} ({m})", t.height)).end(),
                    Column::new("diameter", format!("{} ({m})", t.beam_field_diameter)).end(),
                    Column::new("nadir", format!("{} ({lx})", t.e_nadir)).end(),
                    Column::new("c0", format!("{} ({lx})", t.e_c0)).end(),
                    Column::new("c90", format!("{} ({lx})", t.e_c90)).end(),
                ],
                rows,
            );
        });
    }
}

#[cfg(test)]
mod tests;
