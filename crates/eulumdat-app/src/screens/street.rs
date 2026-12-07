//! The street designer: a road section lit by the app's luminaire on poles
//! (their spacing, height, arrangement), the illuminance on the roadway as
//! a plan, the check against the standard of a region (ANSI/IES RP-8,
//! EN 13201, CJJ 45, each with the questions its class selection asks) and
//! against the model lighting ordinance, advice on what fails, an optimizer
//! that looks for the cheapest layout that passes, the observer comparison
//! for the road, and the exports (pictures, the optimizer's table, a
//! report).
//!
//! The arithmetic is `eulumdat::street` and `eulumdat::standards`. Every
//! value is a maintained one ([`MF`]).

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::area::AreaResult;
use eulumdat::bug_rating::LightingZone;
use eulumdat::diagram::principal_planes_svg;
use eulumdat::standards::cjj45::{Cjj45Class, Cjj45Standard};
use eulumdat::standards::en13201::{En13201Class, En13201Standard};
use eulumdat::standards::en13201_selector::{
    AmbientLuminance, CParamsEn13201, DesignSpeed, FacialRecognition, JunctionDensity,
    NavigationalTask, PParamsEn13201, ParkedVehicles, PedestrianSpeed, Separation,
    TrafficComposition, TrafficVolume, UserDensity,
};
use eulumdat::standards::mlo::MloStandard;
use eulumdat::standards::rp8::{PedestrianConflict, RoadClass, Rp8Selection, Rp8Standard};
use eulumdat::standards::{ComplianceResult, DesignResult, LightingStandard};
use eulumdat::street::advisor::advise;
use eulumdat::street::report::{generate_street_report, StreetReportInput};
use eulumdat::street::{
    layout_tradeoff_chart, layout_tradeoff_marker_at, optimize_layout_all, pareto_front_tradeoff,
    plan_view_heatmap, Arrangement, FailureOverlay, LayoutTradeoffOptions, OptimizationCandidate,
    OptimizerBounds, OptimizerObjective, PlanViewOptions, StreetLayout, StreetTheme,
};
use eulumdat::UnitSystem;
use eulumdat_spectrum::observer::{self, NetReference, Observer};

use super::svg_theme;
use crate::app::Luminaire;
use crate::observer::{cct_of, luminaire_spectrum, DOI_URL};
use crate::ui::node::Claims;
use crate::ui::{
    key_of, Column, Cx, Effect, Env, LinkPairs, Opt, PointerPhase, Resource, Row, Screen, Tone, Ui,
};

/// The maintenance factor of every calculation here (compliance, plan,
/// optimizer); a Light scene of the street shows the same maintained values.
pub const MF: f64 = 0.8;

/// The operating time the observer comparison starts with (h per year).
pub const DEFAULT_HOURS: f64 = 4000.0;

/// The shell shows a designed street in its Light scene
/// ([`intent::OPEN_LIGHT_SCENE`]).
pub const CAP_LIGHT_SCENE: &str = "light_scene";

/// What the screen asks its host to do.
pub mod intent {
    /// The designed street as a planned scene of the Light scene:
    /// `{"layout": StreetLayout, "mf": 0.8}`.
    pub const OPEN_LIGHT_SCENE: &str = "open_light_scene";
}

/// The pictures' sizes (their own units).
const PLAN: (f64, f64) = (800.0, 280.0);
const PLANES: (f64, f64) = (720.0, 380.0);
const TRADEOFF: (f64, f64) = (560.0, 340.0);

/// Which region's standard the design is checked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standard {
    Rp8,
    En13201,
    Cjj45,
}

impl Standard {
    pub const ALL: [Standard; 3] = [Self::Rp8, Self::En13201, Self::Cjj45];

    /// Its id in a link (`standard=`).
    pub fn id(self) -> &'static str {
        match self {
            Self::Rp8 => "rp8",
            Self::En13201 => "en13201",
            Self::Cjj45 => "cjj45",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Its name in a report.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rp8 => "ANSI/IES RP-8",
            Self::En13201 => "DIN EN 13201",
            Self::Cjj45 => "CJJ 45",
        }
    }
}

/// EN 13201 comes in two families (Annex A.2 / A.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnFamily {
    /// Conflict areas.
    C,
    /// Pedestrian and low-speed areas.
    P,
}

/// The road grades of CJJ 45-2015 (Table 3.3.2): expressways and major
/// arterials share class I.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CjjRoadGrade {
    Expressway,
    MajorArterial,
    MinorArterial,
    Branch,
    Residential,
}

impl CjjRoadGrade {
    pub fn class(self) -> Cjj45Class {
        match self {
            Self::Expressway | Self::MajorArterial => Cjj45Class::ClassI,
            Self::MinorArterial => Cjj45Class::ClassII,
            Self::Branch => Cjj45Class::ClassIII,
            Self::Residential => Cjj45Class::ClassIV,
        }
    }
}

/// Which cells of the plan are marked as failing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threshold {
    Off,
    Rp8,
    En13201,
    Cjj45,
    Custom,
}

impl Threshold {
    const ALL: [Threshold; 5] = [
        Self::Off,
        Self::Rp8,
        Self::En13201,
        Self::Cjj45,
        Self::Custom,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Rp8 => "rp8",
            Self::En13201 => "en13201",
            Self::Cjj45 => "cjj45",
            Self::Custom => "custom",
        }
    }
}

/// What the optimizer found: every passing layout, cheapest first, the
/// Pareto front among them (fewest poles against most light) and the three
/// cheapest.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub all: Vec<OptimizationCandidate>,
    pub frontier: Vec<usize>,
}

impl Found {
    pub fn top(&self) -> &[OptimizationCandidate] {
        &self.all[..self.all.len().min(3)]
    }
}

/// The luminaire's light under both observers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ObserverRatio {
    /// R = LER10 / LER.
    ratio: f64,
    cct: Option<f64>,
    /// The spectrum was made from the colour temperature.
    synthesized: bool,
}

/// What follows from the luminaire and the layout.
#[derive(Clone, Default)]
struct Computed {
    /// The luminaire and layout it was made for.
    ldt_of: usize,
    layout: Option<StreetLayout>,
    /// The roadway alone (what the standards rate), and with the sidewalks
    /// (what the plan shows).
    road: Option<Arc<AreaResult>>,
    walk: Option<Arc<AreaResult>>,
    /// Counts the results (a key of pictures).
    rev: u64,
}

/// The screen's state.
#[derive(Clone)]
pub struct StreetDesigner {
    /// A page of a host with a title of its own.
    pub page: bool,
    luminaire: Option<Luminaire>,
    units: UnitSystem,
    observer: Observer,
    // ---- the design
    pub layout: StreetLayout,
    pub standard: Standard,
    pub rp8_road: RoadClass,
    pub rp8_ped: PedestrianConflict,
    pub en_family: EnFamily,
    pub en_c: CParamsEn13201,
    pub en_p: PParamsEn13201,
    pub cjj_grade: CjjRoadGrade,
    // ---- the plan
    pub threshold: Threshold,
    pub custom_ratio: f64,
    pub show_grid: bool,
    /// The luminaire along and across the road (C0–C180 / C90–C270) is shown.
    pub planes: bool,
    // ---- the optimizer
    pub objective: OptimizerObjective,
    /// What the optimizer tries: spacings, heights, arrangements.
    pub bounds: OptimizerBounds,
    optimizing: bool,
    found: Option<Arc<Found>>,
    found_rev: u64,
    pub tradeoff: bool,
    // ---- the observer comparison
    pub obs_open: bool,
    pub hours: f64,
    pub reference: NetReference,
    spectrum: Option<ObserverRatio>,
    spectrum_of: usize,
    // ---- the report
    report_busy: bool,
    report_failed: bool,
    computed: Computed,
    compliance: Arc<Vec<ComplianceResult>>,
}

impl Default for StreetDesigner {
    fn default() -> Self {
        Self {
            page: false,
            luminaire: None,
            units: UnitSystem::default(),
            observer: Observer::V2,
            layout: StreetLayout::default(),
            standard: Standard::Rp8,
            rp8_road: RoadClass::Collector,
            rp8_ped: PedestrianConflict::Medium,
            en_family: EnFamily::C,
            en_c: CParamsEn13201::default(),
            en_p: PParamsEn13201::default(),
            cjj_grade: CjjRoadGrade::MinorArterial,
            threshold: Threshold::Off,
            custom_ratio: 0.4,
            show_grid: false,
            planes: false,
            objective: OptimizerObjective::PoleCountPerKm,
            bounds: OptimizerBounds {
                maintenance_factor: MF,
                ..OptimizerBounds::default()
            },
            optimizing: false,
            found: None,
            found_rev: 0,
            tradeoff: false,
            obs_open: false,
            hours: DEFAULT_HOURS,
            reference: NetReference::IlluminantA,
            spectrum: None,
            spectrum_of: 0,
            report_busy: false,
            report_failed: false,
            computed: Computed::default(),
            compliance: Arc::default(),
        }
    }
}

/// A menu over the variants of a setting.
fn pick<M: 'static, T: Copy + PartialEq + Send + 'static>(
    ui: &mut Ui<'_, M>,
    id: &str,
    label: &str,
    now: T,
    options: Vec<(T, &'static str, String)>,
    set: impl Fn(&mut M, T) + Send + 'static,
) {
    let chosen = options
        .iter()
        .find(|o| o.0 == now)
        .map_or("", |o| o.1)
        .to_string();
    let keys: Vec<(T, &'static str)> = options.iter().map(|o| (o.0, o.1)).collect();
    ui.choice(
        id,
        label,
        &chosen,
        options
            .into_iter()
            .map(|(_, key, title)| Opt::new(key, title))
            .collect(),
    )
    .on_change(move |m, key, _| {
        if let Some((value, _)) = keys.iter().find(|k| k.1 == key) {
            set(m, *value);
        }
    });
}

fn arrangement_id(a: Arrangement) -> &'static str {
    match a {
        Arrangement::SingleSide => "single_side",
        Arrangement::Opposite => "opposite",
        Arrangement::Staggered => "staggered",
    }
}

/// The optimizer's passing layouts as CSV.
pub fn optimizer_csv(candidates: &[OptimizationCandidate]) -> String {
    let mut out = String::from(
        "spacing_m,mounting_height_m,arrangement,poles_per_km,avg_lux,min_lux,uniformity,flux_per_km\n",
    );
    for c in candidates {
        out.push_str(&format!(
            "{:.1},{:.1},{},{:.2},{:.2},{:.2},{:.3},{:.0}\n",
            c.pole_spacing_m,
            c.mounting_height_m,
            arrangement_id(c.arrangement),
            c.poles_per_km,
            c.design.avg_illuminance_lux,
            c.design.min_illuminance_lux,
            c.design.uniformity_overall,
            c.flux_per_km,
        ));
    }
    out
}

/// The same as JSON, each layout marked when it lies on the Pareto front.
pub fn optimizer_json(candidates: &[OptimizationCandidate], frontier: &[usize]) -> String {
    let list: Vec<serde_json::Value> = candidates
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let round = |v: f64, places: i32| {
                let k = 10f64.powi(places);
                (v * k).round() / k
            };
            serde_json::json!({
                "spacing_m": round(c.pole_spacing_m, 1),
                "mounting_height_m": round(c.mounting_height_m, 1),
                "arrangement": arrangement_id(c.arrangement),
                "poles_per_km": round(c.poles_per_km, 2),
                "avg_lux": round(c.design.avg_illuminance_lux, 2),
                "min_lux": round(c.design.min_illuminance_lux, 2),
                "uniformity": round(c.design.uniformity_overall, 3),
                "flux_per_km": round(c.flux_per_km, 0),
                "pareto_front": frontier.contains(&i),
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "candidates": list })).unwrap_or_default()
}

impl StreetDesigner {
    /// A page of a host (its own title above).
    pub fn page(link: &LinkPairs) -> Self {
        Self {
            page: true,
            ..Self::from_link(link)
        }
    }

    /// The state a link asks for (`standard=en13201`, `obs=1`).
    pub fn from_link(link: &LinkPairs) -> Self {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let mut s = Self::default();
        if let Some(standard) = get("standard").and_then(Standard::from_id) {
            s.standard = standard;
        }
        s.obs_open = get("obs") == Some("1");
        s
    }

    /// A model a host kept while the screen was away, shown again: the
    /// design stays, what only lasts while a screen is open is forgotten.
    pub fn resumed(mut self) -> Self {
        self.optimizing = false;
        self.report_busy = false;
        self.report_failed = false;
        self
    }

    pub fn rp8(&self) -> Rp8Selection {
        Rp8Selection {
            road_class: self.rp8_road,
            pedestrian_conflict: self.rp8_ped,
        }
    }

    /// The EN 13201 class the answers lead to.
    pub fn en_class(&self) -> En13201Class {
        match self.en_family {
            EnFamily::C => self.en_c.recommended_class(),
            EnFamily::P => self.en_p.recommended_class(),
        }
    }

    pub fn cjj_class(&self) -> Cjj45Class {
        self.cjj_grade.class()
    }

    /// The illuminance on the roadway.
    pub fn road(&self) -> Option<&AreaResult> {
        self.computed.road.as_deref()
    }

    /// The checks of the design: the lighting ordinance for the luminaire
    /// itself, then the chosen standard.
    pub fn compliance(&self) -> &[ComplianceResult] {
        &self.compliance
    }

    /// What the optimizer found.
    pub fn found(&self) -> Option<&Found> {
        self.found.as_deref()
    }

    /// The cells the plan marks.
    fn overlay(&self) -> Option<FailureOverlay> {
        match self.threshold {
            Threshold::Off => None,
            Threshold::Rp8 => Some(self.rp8().failure_overlay()),
            Threshold::En13201 => Some(self.en_class().failure_overlay()),
            Threshold::Cjj45 => Some(self.cjj_class().failure_overlay()),
            Threshold::Custom => Some(FailureOverlay::ratio(self.custom_ratio.clamp(0.0, 1.0))),
        }
    }

    /// What the marking means, in words.
    fn overlay_text(&self, env: &Env) -> String {
        let t = &env.locale.street.threshold;
        match self.overlay() {
            None => String::new(),
            Some(FailureOverlay::RatioFloor { min_over_avg }) => t
                .below_ratio
                .replace("{pct}", &format!("{:.0}", min_over_avg * 100.0)),
            Some(FailureOverlay::AbsoluteLux { min_lux }) => t.below_lux.replace(
                "{lux}",
                &format!(
                    "{:.1} {}",
                    self.units.convert_lux(min_lux),
                    self.units.illuminance_label()
                ),
            ),
        }
    }

    fn theme(dark: bool) -> StreetTheme {
        if dark {
            StreetTheme::Dark
        } else {
            StreetTheme::Light
        }
    }

    /// The plan with its illuminance, as a picture.
    fn plan_svg(&self, dark: bool) -> String {
        let (Some(road), layout) = (&self.computed.road, &self.layout) else {
            return String::new();
        };
        let area = self.computed.walk.as_ref().unwrap_or(road);
        plan_view_heatmap(
            layout,
            area,
            PLAN.0,
            PLAN.1,
            PlanViewOptions {
                theme: Self::theme(dark),
                failure_overlay: self.overlay(),
                show_grid_points: self.show_grid,
            },
        )
    }

    fn tradeoff_svg(&self, dark: bool) -> String {
        match &self.found {
            Some(found) if !found.all.is_empty() => layout_tradeoff_chart(
                &found.all,
                &found.frontier,
                TRADEOFF.0,
                TRADEOFF.1,
                LayoutTradeoffOptions {
                    theme: Self::theme(dark),
                    highlight_idx: None,
                },
            ),
            _ => String::new(),
        }
    }

    /// The design passes the chosen standard.
    fn fits(
        standard: Standard,
        rp8: Rp8Selection,
        en: En13201Class,
        cjj: Cjj45Class,
    ) -> impl Fn(&DesignResult) -> bool {
        move |design| {
            match standard {
                Standard::Rp8 => Rp8Standard.check_design(&rp8, design),
                Standard::En13201 => En13201Standard.check_design(&en, design),
                Standard::Cjj45 => Cjj45Standard.check_design(&cjj, design),
            }
            .is_some_and(|r| r.passed())
        }
    }

    /// A layout the optimizer found becomes the design's.
    fn apply(&mut self, candidate: &OptimizationCandidate) {
        self.layout.pole_spacing_m = candidate.pole_spacing_m;
        self.layout.mounting_height_m = candidate.mounting_height_m;
        self.layout.arrangement = candidate.arrangement;
    }

    /// Look for the layouts that pass, beside the UI.
    fn optimize(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(ldt) = self.luminaire.as_ref().map(|l| l.ldt.clone()) else {
            return;
        };
        let (layout, objective, bounds) = (self.layout.clone(), self.objective, self.bounds);
        let fit = Self::fits(self.standard, self.rp8(), self.en_class(), self.cjj_class());
        self.optimizing = true;
        cx.spawn(
            "optimize",
            move |_job| {
                let mut all = optimize_layout_all(&ldt, &layout, &bounds, objective, fit);
                all.sort_by(|a, b| {
                    a.cost
                        .partial_cmp(&b.cost)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                // (the front's numbers are places in the sorted list)
                let frontier = pareto_front_tradeoff(&all);
                Found { all, frontier }
            },
            |m, found, _| {
                m.optimizing = false;
                m.found = Some(Arc::new(found));
                m.found_rev += 1;
            },
        );
    }

    /// The luminaire's name as a report has it.
    fn luminaire_name(&self) -> String {
        match &self.luminaire {
            Some(l) if !l.ldt.luminaire_name.is_empty() => l.ldt.luminaire_name.clone(),
            _ => "(unnamed luminaire)".to_string(),
        }
    }

    /// The report's Typst source (pictures for paper).
    fn report(&self) -> String {
        let (Some(luminaire), Some(road)) = (&self.luminaire, &self.computed.road) else {
            return String::new();
        };
        let plan = self.plan_svg(false);
        let planes = self
            .planes
            .then(|| principal_planes_svg(&luminaire.ldt, PLANES.0, PLANES.1, &Default::default()));
        let tradeoff = Some(self.tradeoff_svg(false)).filter(|svg| !svg.is_empty());
        let name = self.luminaire_name();
        generate_street_report(&StreetReportInput {
            luminaire_name: &name,
            standard_name: self.standard.name(),
            layout: &self.layout,
            area: road,
            compliance: &self.compliance,
            plan_svg: Some(&plan),
            principal_planes_svg: planes.as_deref(),
            tradeoff_svg: tradeoff.as_deref(),
            optimizer_top: self.found.as_ref().map_or(&[], |f| f.top()),
        })
    }

    fn compute(&mut self) {
        let Some(ldt) = self.luminaire.as_ref().map(|l| l.ldt.clone()) else {
            if self.computed.road.is_some() {
                self.computed = Computed {
                    rev: self.computed.rev + 1,
                    ..Computed::default()
                };
            }
            self.compliance = Arc::default();
            return;
        };
        let of = Arc::as_ptr(&ldt) as usize;
        if of != self.computed.ldt_of || self.computed.layout.as_ref() != Some(&self.layout) {
            self.computed = Computed {
                ldt_of: of,
                layout: Some(self.layout.clone()),
                road: Some(Arc::new(self.layout.compute(&ldt, MF))),
                walk: Some(Arc::new(self.layout.compute_with_sidewalks(&ldt, MF))),
                rev: self.computed.rev + 1,
            };
        }
        let Some(road) = &self.computed.road else {
            return;
        };
        let design = self.layout.design_result(road);
        let mut checks = Vec::new();
        // the ordinance rates the luminaire, whatever the region
        checks.extend(MloStandard.check_file(&LightingZone::LZ2, &ldt));
        checks.extend(match self.standard {
            Standard::Rp8 => Rp8Standard.check_design(&self.rp8(), &design),
            Standard::En13201 => En13201Standard.check_design(&self.en_class(), &design),
            Standard::Cjj45 => Cjj45Standard.check_design(&self.cjj_class(), &design),
        });
        if *self.compliance != checks {
            self.compliance = Arc::new(checks);
        }
    }

    // ---- the view's parts ----------------------------------------------

    fn tree(&self, ui: &mut Ui<'_, Self>) {
        let t = &ui.locale().street;
        match self.standard {
            Standard::Rp8 => {
                let r = &t.rp8_tree;
                ui.section("tree", &r.legend, |ui| {
                    ui.grid(240.0, |ui| {
                        pick(
                            ui,
                            "road",
                            &r.road_class,
                            self.rp8_road,
                            vec![
                                (RoadClass::Major, "major", r.major.clone()),
                                (RoadClass::Collector, "collector", r.collector.clone()),
                                (RoadClass::Local, "local", r.local.clone()),
                            ],
                            |m: &mut Self, v| m.rp8_road = v,
                        );
                        pick(
                            ui,
                            "pedestrians",
                            &r.pedestrian_conflict,
                            self.rp8_ped,
                            vec![
                                (PedestrianConflict::High, "high", r.ped_high.clone()),
                                (PedestrianConflict::Medium, "medium", r.ped_medium.clone()),
                                (PedestrianConflict::Low, "low", r.ped_low.clone()),
                            ],
                            |m: &mut Self, v| m.rp8_ped = v,
                        );
                    });
                });
            }
            Standard::En13201 => {
                let e = &t.en13201_tree;
                ui.section("tree", &e.legend, |ui| {
                    ui.grid(240.0, |ui| {
                        pick(
                            ui,
                            "family",
                            &e.family,
                            self.en_family,
                            vec![
                                (EnFamily::C, "c", e.family_c.clone()),
                                (EnFamily::P, "p", e.family_p.clone()),
                            ],
                            |m: &mut Self, v| m.en_family = v,
                        );
                        let ambient = |now: AmbientLuminance| {
                            (
                                now,
                                vec![
                                    (AmbientLuminance::High, "high", e.amb_high.clone()),
                                    (
                                        AmbientLuminance::Moderate,
                                        "moderate",
                                        e.amb_moderate.clone(),
                                    ),
                                    (AmbientLuminance::Low, "low", e.amb_low.clone()),
                                ],
                            )
                        };
                        match self.en_family {
                            EnFamily::C => {
                                let c = self.en_c;
                                pick(
                                    ui,
                                    "speed",
                                    &e.design_speed,
                                    c.design_speed,
                                    vec![
                                        (
                                            DesignSpeed::VeryHigh,
                                            "very_high",
                                            e.speed_very_high.clone(),
                                        ),
                                        (DesignSpeed::High, "high", e.speed_high.clone()),
                                        (
                                            DesignSpeed::Moderate,
                                            "moderate",
                                            e.speed_moderate.clone(),
                                        ),
                                        (DesignSpeed::Low, "low", e.speed_low.clone()),
                                    ],
                                    |m: &mut Self, v| m.en_c.design_speed = v,
                                );
                                pick(
                                    ui,
                                    "volume",
                                    &e.traffic_volume,
                                    c.traffic_volume,
                                    vec![
                                        (
                                            TrafficVolume::VeryHigh,
                                            "very_high",
                                            e.vol_very_high.clone(),
                                        ),
                                        (TrafficVolume::High, "high", e.vol_high.clone()),
                                        (
                                            TrafficVolume::Moderate,
                                            "moderate",
                                            e.vol_moderate.clone(),
                                        ),
                                        (TrafficVolume::Low, "low", e.vol_low.clone()),
                                        (
                                            TrafficVolume::VeryLow,
                                            "very_low",
                                            e.vol_very_low.clone(),
                                        ),
                                    ],
                                    |m: &mut Self, v| m.en_c.traffic_volume = v,
                                );
                                pick(
                                    ui,
                                    "composition",
                                    &e.traffic_composition,
                                    c.traffic_composition,
                                    vec![
                                        (TrafficComposition::Mixed, "mixed", e.comp_mixed.clone()),
                                        (
                                            TrafficComposition::MixedMotorDominant,
                                            "mixed_motor",
                                            e.comp_mixed_motor.clone(),
                                        ),
                                        (
                                            TrafficComposition::MotorOnly,
                                            "motor_only",
                                            e.comp_motor_only.clone(),
                                        ),
                                    ],
                                    |m: &mut Self, v| m.en_c.traffic_composition = v,
                                );
                                pick(
                                    ui,
                                    "separation",
                                    &e.separation,
                                    c.separation,
                                    vec![
                                        (Separation::Separated, "yes", e.sep_yes.clone()),
                                        (Separation::NotSeparated, "no", e.sep_no.clone()),
                                    ],
                                    |m: &mut Self, v| m.en_c.separation = v,
                                );
                                pick(
                                    ui,
                                    "junctions",
                                    &e.junction_density,
                                    c.junction_density,
                                    vec![
                                        (JunctionDensity::High, "high", e.jd_high.clone()),
                                        (
                                            JunctionDensity::Moderate,
                                            "moderate",
                                            e.jd_moderate.clone(),
                                        ),
                                    ],
                                    |m: &mut Self, v| m.en_c.junction_density = v,
                                );
                                pick(
                                    ui,
                                    "parked",
                                    &e.parked_vehicles,
                                    c.parked_vehicles,
                                    vec![
                                        (ParkedVehicles::Present, "yes", e.parked_yes.clone()),
                                        (ParkedVehicles::NotPresent, "no", e.parked_no.clone()),
                                    ],
                                    |m: &mut Self, v| m.en_c.parked_vehicles = v,
                                );
                                let (now, options) = ambient(c.ambient_luminance);
                                pick(
                                    ui,
                                    "ambient",
                                    &e.ambient_luminance,
                                    now,
                                    options,
                                    |m: &mut Self, v| m.en_c.ambient_luminance = v,
                                );
                                pick(
                                    ui,
                                    "task",
                                    &e.navigational_task,
                                    c.navigational_task,
                                    vec![
                                        (
                                            NavigationalTask::VeryDifficult,
                                            "very_difficult",
                                            e.nav_very_difficult.clone(),
                                        ),
                                        (
                                            NavigationalTask::Difficult,
                                            "difficult",
                                            e.nav_difficult.clone(),
                                        ),
                                        (NavigationalTask::Easy, "easy", e.nav_easy.clone()),
                                    ],
                                    |m: &mut Self, v| m.en_c.navigational_task = v,
                                );
                            }
                            EnFamily::P => {
                                let p = self.en_p;
                                pick(
                                    ui,
                                    "walking",
                                    &e.pedestrian_speed,
                                    p.pedestrian_speed,
                                    vec![
                                        (
                                            PedestrianSpeed::WalkingOnly,
                                            "walking",
                                            e.pspeed_walking.clone(),
                                        ),
                                        (
                                            PedestrianSpeed::SlowMixed,
                                            "slow_mixed",
                                            e.pspeed_slow_mixed.clone(),
                                        ),
                                        (
                                            PedestrianSpeed::LowSpeedMotor,
                                            "low_motor",
                                            e.pspeed_low_motor.clone(),
                                        ),
                                    ],
                                    |m: &mut Self, v| m.en_p.pedestrian_speed = v,
                                );
                                pick(
                                    ui,
                                    "density",
                                    &e.user_density,
                                    p.user_density,
                                    vec![
                                        (UserDensity::High, "high", e.ud_high.clone()),
                                        (UserDensity::Moderate, "moderate", e.ud_moderate.clone()),
                                        (UserDensity::Low, "low", e.ud_low.clone()),
                                    ],
                                    |m: &mut Self, v| m.en_p.user_density = v,
                                );
                                let (now, options) = ambient(p.ambient_luminance);
                                pick(
                                    ui,
                                    "ambient",
                                    &e.ambient_luminance,
                                    now,
                                    options,
                                    |m: &mut Self, v| m.en_p.ambient_luminance = v,
                                );
                                pick(
                                    ui,
                                    "faces",
                                    &e.facial_recognition,
                                    p.facial_recognition,
                                    vec![
                                        (
                                            FacialRecognition::Necessary,
                                            "necessary",
                                            e.fr_necessary.clone(),
                                        ),
                                        (FacialRecognition::Useful, "useful", e.fr_useful.clone()),
                                        (
                                            FacialRecognition::NotNeeded,
                                            "not_needed",
                                            e.fr_not_needed.clone(),
                                        ),
                                    ],
                                    |m: &mut Self, v| m.en_p.facial_recognition = v,
                                );
                            }
                        }
                    });
                    // the weighting sum of the answers and the class it gives
                    let vws = match self.en_family {
                        EnFamily::C => self.en_c.vws(),
                        EnFamily::P => self.en_p.vws(),
                    };
                    let class = self.en_class().to_string();
                    ui.value("class", format!("Vws = {vws}"), &class)
                        .fact("class", &class)
                        .fact("vws", vws)
                        .hook("street-en-class");
                });
            }
            Standard::Cjj45 => {
                let c = &t.cjj45_tree;
                ui.section("tree", &c.legend, |ui| {
                    pick(
                        ui,
                        "grade",
                        &c.road_grade,
                        self.cjj_grade,
                        vec![
                            (CjjRoadGrade::Expressway, "expressway", c.expressway.clone()),
                            (
                                CjjRoadGrade::MajorArterial,
                                "major_arterial",
                                c.major_arterial.clone(),
                            ),
                            (
                                CjjRoadGrade::MinorArterial,
                                "minor_arterial",
                                c.minor_arterial.clone(),
                            ),
                            (CjjRoadGrade::Branch, "branch", c.branch.clone()),
                            (
                                CjjRoadGrade::Residential,
                                "residential",
                                c.residential.clone(),
                            ),
                        ],
                        |m: &mut Self, v| m.cjj_grade = v,
                    );
                });
            }
        }
    }

    fn geometry(&self, ui: &mut Ui<'_, Self>) {
        let l = &ui.locale().street.layout;
        let a = &ui.locale().street.arrangement;
        let units = self.units;
        let unit = units.distance_label();
        // a length in the user's unit, kept in metres
        let length = |ui: &mut Ui<'_, Self>,
                      id: &str,
                      label: &str,
                      metres: f64,
                      range: (f64, f64),
                      set: fn(&mut StreetLayout, f64)| {
            ui.number(id, label, units.convert_meters(metres))
                .range(units.convert_meters(range.0)..=units.convert_meters(range.1))
                .step(0.1)
                .decimals(2)
                .unit(unit)
                .on_change(move |m, v, _| set(&mut m.layout, units.to_meters(v)));
        };
        ui.section("layout", &l.legend, |ui| {
            ui.grid(200.0, |ui| {
                length(
                    ui,
                    "length",
                    &l.length,
                    self.layout.length_m,
                    (10.0, 5000.0),
                    |s, v| s.length_m = v,
                );
                length(
                    ui,
                    "lane_width",
                    &l.lane_width,
                    self.layout.lane_width_m,
                    (2.0, 8.0),
                    |s, v| s.lane_width_m = v,
                );
                ui.number("lanes", &l.num_lanes, self.layout.num_lanes as f64)
                    .range(1.0..=12.0)
                    .step(1.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.layout.num_lanes = v.round().max(1.0) as usize);
                length(
                    ui,
                    "spacing",
                    &l.pole_spacing,
                    self.layout.pole_spacing_m,
                    (3.0, 300.0),
                    |s, v| s.pole_spacing_m = v,
                );
                length(
                    ui,
                    "height",
                    &l.mounting_height,
                    self.layout.mounting_height_m,
                    (2.0, 60.0),
                    |s, v| s.mounting_height_m = v,
                );
                length(
                    ui,
                    "overhang",
                    &l.overhang,
                    self.layout.overhang_m,
                    (-5.0, 15.0),
                    |s, v| s.overhang_m = v,
                );
                ui.number("tilt", &l.tilt, self.layout.tilt_deg)
                    .range(-45.0..=45.0)
                    .step(0.5)
                    .decimals(1)
                    .unit("°")
                    .on_change(|m, v, _| m.layout.tilt_deg = v);
                length(
                    ui,
                    "offset",
                    &l.pole_offset,
                    self.layout.pole_offset_m,
                    (0.0, 20.0),
                    |s, v| s.pole_offset_m = v,
                );
                length(
                    ui,
                    "sidewalk",
                    &l.sidewalk_width,
                    self.layout.sidewalk_width_m,
                    (0.0, 20.0),
                    |s, v| s.sidewalk_width_m = v.max(0.0),
                );
            });
            pick(
                ui,
                "arrangement",
                l.arrangement_label.trim_end_matches(':').trim(),
                self.layout.arrangement,
                vec![
                    (
                        Arrangement::SingleSide,
                        "single_side",
                        a.single_side.clone(),
                    ),
                    (Arrangement::Opposite, "opposite", a.opposite.clone()),
                    (Arrangement::Staggered, "staggered", a.staggered.clone()),
                ],
                |m: &mut Self, v| m.layout.arrangement = v,
            );
        });
    }

    fn plan(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.street;
        let Some(road) = &self.computed.road else {
            ui.hint(&t.placeholder).id("none");
            return;
        };
        let units = self.units;
        ui.row(|ui| {
            ui.choice(
                "threshold",
                t.threshold.label.trim_end_matches(':').trim(),
                self.threshold.id(),
                Threshold::ALL
                    .into_iter()
                    .map(|s| {
                        Opt::new(
                            s.id(),
                            match s {
                                Threshold::Off => &t.threshold.off,
                                Threshold::Rp8 => &t.threshold.rp8,
                                Threshold::En13201 => &t.threshold.en13201,
                                Threshold::Cjj45 => &t.threshold.cjj45,
                                Threshold::Custom => &t.threshold.custom,
                            },
                        )
                    })
                    .collect(),
            )
            .on_change(|m, key, _| {
                if let Some(threshold) = Threshold::ALL.into_iter().find(|s| s.id() == key) {
                    m.threshold = threshold;
                }
            });
            if self.threshold == Threshold::Custom {
                ui.slider(
                    "ratio",
                    t.threshold.ratio.trim_end_matches(':').trim(),
                    self.custom_ratio,
                    0.1..=0.7,
                )
                .step(0.05)
                .live()
                .on_change(|m, v, _| m.custom_ratio = v);
            }
            let note = self.overlay_text(env);
            if !note.is_empty() {
                ui.label(note).id("threshold_note").tone(Tone::Warning);
            }
            ui.toggle("grid", &t.plan_overlays.grid_points, self.show_grid)
                .on_change(|m, on, _| m.show_grid = on);
            ui.button("save_plan", "⬇ SVG")
                .help(&t.exports.plan_svg)
                .on_press(|_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: "street-plan-view.svg".into(),
                        mime: "image/svg+xml".into(),
                        resource: "plan".into(),
                    })
                });
        })
        .wrap()
        .id("plan_tools");
        ui.label(format!(
            "{} {:.1} · {} {:.1} · {} {:.1} {}",
            t.stats.avg,
            units.convert_lux(road.avg_lux),
            t.stats.min,
            units.convert_lux(road.min_lux),
            t.stats.max,
            units.convert_lux(road.max_lux),
            units.illuminance_label(),
        ))
        .id("stats")
        .fact("avg", format!("{:.3}", road.avg_lux))
        .fact("min", format!("{:.3}", road.min_lux))
        .fact("max", format!("{:.3}", road.max_lux))
        .hook("street-stats");
        let key = key_of(&(
            self.computed.rev,
            self.threshold.id(),
            self.custom_ratio.to_bits(),
            self.show_grid,
            // (the class a marking follows)
            self.rp8_road as u8,
            self.rp8_ped as u8,
            self.en_class().to_string(),
            self.cjj_grade as u8,
            env.dark,
        ));
        ui.svg("plan", PLAN, key, |m, env| {
            Resource::svg(m.plan_svg(env.dark))
        })
        .zoom()
        .hook("street-plan");
    }

    fn planes_part(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.street;
        if self.luminaire.is_none() {
            return;
        }
        ui.row(|ui| {
            ui.button(
                "planes",
                if self.planes {
                    &t.principal_planes.hide
                } else {
                    &t.principal_planes.show
                },
            )
            .on_press(|m, _| m.planes = !m.planes);
            ui.button("save_planes", "⬇ SVG")
                .help(&t.exports.principal_planes_svg)
                .on_press(|_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: "street-principal-planes.svg".into(),
                        mime: "image/svg+xml".into(),
                        resource: "planes_file".into(),
                    })
                });
        })
        .wrap()
        .id("planes_tools");
        let key = key_of(&(self.computed.ldt_of, env.dark, &env.lang));
        if self.planes {
            ui.svg("planes_chart", PLANES, key, |m, env| {
                Resource::svg(m.luminaire.as_ref().map_or_else(String::new, |l| {
                    principal_planes_svg(&l.ldt, PLANES.0, PLANES.1, &svg_theme(env))
                }))
            })
            .zoom();
        }
        // (the file is there whether the picture is shown or not)
        ui.resource("planes_file", key_of(&self.computed.ldt_of), |m, _| {
            Resource::svg(m.luminaire.as_ref().map_or_else(String::new, |l| {
                principal_planes_svg(&l.ldt, PLANES.0, PLANES.1, &Default::default())
            }))
        });
    }

    fn checks(&self, ui: &mut Ui<'_, Self>) {
        let t = &ui.locale().street;
        if self.compliance.is_empty() {
            return;
        }
        let c = &t.compliance;
        ui.section("compliance", &c.heading, |ui| {
            for (i, result) in self.compliance.iter().enumerate() {
                let passed = result.passed();
                ui.group(&format!("r{i}"), |ui| {
                    ui.heading(format!(
                        "{} · {} · {}",
                        result.region,
                        result.standard,
                        if passed { &c.pass } else { &c.fail }
                    ))
                    .id("title")
                    .tone(if passed { Tone::Good } else { Tone::Error });
                    ui.table(
                        "items",
                        vec![
                            Column::new("criterion", &c.criterion),
                            Column::new("required", &c.required),
                            Column::new("achieved", &c.achieved),
                            Column::new("ok", ""),
                        ],
                        result
                            .items
                            .iter()
                            .enumerate()
                            .map(|(n, item)| {
                                Row::new(
                                    format!("i{n}"),
                                    vec![
                                        item.parameter.clone(),
                                        item.required.clone(),
                                        item.achieved.clone(),
                                        if item.passed { "✓" } else { "✗" }.to_string(),
                                    ],
                                )
                                .tone(if item.passed {
                                    Tone::Good
                                } else {
                                    Tone::Error
                                })
                            })
                            .collect(),
                    );
                })
                .fact("passed", passed)
                .hook("street-check");
            }
        });
        // what to change where something fails
        let tips = advise(&self.compliance);
        if !tips.is_empty() {
            ui.section("advisor", &t.advisor.heading, |ui| {
                for (i, tip) in tips.iter().enumerate() {
                    ui.notice(&format!("tip{i}"), &tip.message)
                        .title(&tip.parameter)
                        .tone(Tone::Warning);
                }
            });
        }
    }

    fn observer_part(&self, ui: &mut Ui<'_, Self>) {
        let t = &ui.locale().ui.observer;
        ui.section("observer", &t.panel_title, |ui| {
            // (a folded panel draws nothing)
            if !self.obs_open {
                return;
            }
            ui.hint(&t.street_label).id("label");
            ui.button("method", &t.method)
                .link()
                .hook("observer-citation")
                .on_press(|_, cx| {
                    cx.effect(Effect::OpenUrl {
                        url: DOI_URL.to_string(),
                    })
                });
            ui.grid(230.0, |ui| {
                ui.number("hours", &t.hours, self.hours)
                    .range(1.0..=8760.0)
                    .step(100.0)
                    .decimals(0)
                    .on_change(|m, hours, _| m.hours = hours);
                pick(
                    ui,
                    "reference",
                    &t.reference,
                    self.reference,
                    vec![
                        (
                            NetReference::IlluminantA,
                            NetReference::IlluminantA.id(),
                            t.ref_a.clone(),
                        ),
                        (
                            NetReference::Fluorescent,
                            NetReference::Fluorescent.id(),
                            t.ref_fl.clone(),
                        ),
                        (
                            NetReference::None,
                            NetReference::None.id(),
                            t.ref_none.clone(),
                        ),
                    ],
                    |m: &mut Self, v| m.reference = v,
                );
            })
            .id("settings");
            let (Some(s), Some(luminaire)) = (self.spectrum, &self.luminaire) else {
                ui.hint(&t.no_spectrum).id("none");
                return;
            };
            if s.synthesized {
                ui.hint(t.synthesized.replace(
                    "{cct}",
                    &s.cct.map(|c| format!("{c:.0}")).unwrap_or_default(),
                ))
                .id("synthesized");
            }
            if let Some(road) = &self.computed.road {
                let class = if self.standard == Standard::En13201 {
                    self.en_class().to_string()
                } else {
                    "–".to_string()
                };
                ui.label(
                    t.class_values
                        .replace("{class}", &class)
                        .replace("{e}", &format!("{:.1}", road.avg_lux))
                        .replace("{emin}", &format!("{:.1}", road.min_lux))
                        .replace("{e10}", &format!("{:.1}", road.avg_lux * s.ratio))
                        .replace("{emin10}", &format!("{:.1}", road.min_lux * s.ratio)),
                )
                .id("class")
                .hook("street-observer-class");
            }
            if self.observer != Observer::V2 {
                ui.hint(&t.compliance_note).id("ten");
            }
            // luminaires and energy per km of road
            let per_km = if self.layout.length_m > 0.0 {
                self.layout.placements().len() as f64 * 1000.0 / self.layout.length_m
            } else {
                0.0
            };
            let watts = match luminaire.ldt.wattage() {
                w if w > 0.0 => w,
                _ => luminaire.ldt.luminous_flux() / 100.0,
            };
            let energy = per_km * watts * self.hours / 1000.0;
            ui.label(format!(
                "{} · {}",
                t.per_km
                    .replace("{n}", &format!("{per_km:.1}"))
                    .replace("{p}", &format!("{watts:.1}")),
                t.energy_base.replace("{v}", &format!("{energy:.0}")),
            ))
            .id("energy")
            .fact("per-km", format!("{per_km:.3}"))
            .fact("kwh", format!("{energy:.1}"));
            let gross = observer::delta_phi_from_ratio(s.ratio);
            let mut scenarios = vec![("gross", t.gross.clone(), gross)];
            if let Some(reference) = self.reference.source(s.cct) {
                let name = if reference.id == "A" {
                    t.ref_a.clone()
                } else {
                    format!("{} ({})", t.ref_fl, reference.id)
                };
                scenarios.push((
                    "net",
                    t.net.replace("{ref}", &name),
                    observer::delta_phi_net(reference.ratio, s.ratio),
                ));
            }
            let mut table = ui.table(
                "scenarios",
                vec![
                    Column::new("scenario", &t.col_scenario),
                    Column::new("delta", &t.col_delta).end(),
                    Column::new("equivalent", &t.col_equiv).end(),
                    Column::new("dimming", &t.col_dim).end(),
                    Column::new("energy", &t.col_energy).end(),
                ],
                scenarios
                    .iter()
                    .map(|(key, label, d)| {
                        Row::new(
                            *key,
                            vec![
                                label.clone(),
                                format!("{d:.2} %"),
                                format!("{:.1} / km", observer::flux_equivalent_count(per_km, *d)),
                                format!("{:.3}", observer::dimming_fraction(*d)),
                                t.energy_value
                                    .replace(
                                        "{v}",
                                        &format!("{:.0}", observer::delta_consumption(energy, *d)),
                                    )
                                    .replace("{pct}", &format!("{d:.2}")),
                            ],
                        )
                    })
                    .collect(),
            );
            for (key, _, d) in &scenarios {
                table = table.fact(&format!("delta-{key}"), format!("{d:.4}"));
            }
            table.hook("street-observer-table");
            for (id, note) in [
                ("equiv_note", &t.equiv_note),
                ("street_note", &t.street_note),
                ("dim_note", &t.dim_note),
                ("bounds", &t.bounds),
                ("calc_note", &t.calc_note),
                ("compliance_note", &t.compliance_note),
            ] {
                ui.hint(note).id(id);
            }
        })
        .collapsible()
        .open(self.obs_open)
        .on_open(|m, open, _| m.obs_open = open)
        .hook("street-observer-panel");
    }

    fn optimizer_part(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.street;
        let o = &t.optimizer;
        let units = self.units;
        ui.section("optimizer", &o.legend, |ui| {
            ui.row(|ui| {
                pick(
                    ui,
                    "objective",
                    &o.objective_label,
                    self.objective,
                    vec![
                        (
                            OptimizerObjective::PoleCountPerKm,
                            "poles",
                            o.obj_pole_count.clone(),
                        ),
                        (
                            OptimizerObjective::TotalFluxPerKm,
                            "flux",
                            o.obj_flux.clone(),
                        ),
                        (
                            OptimizerObjective::SafetyMargin,
                            "safety",
                            o.obj_safety.clone(),
                        ),
                    ],
                    |m: &mut Self, v| m.objective = v,
                );
                ui.button("run", if self.optimizing { &o.running } else { &o.run })
                    .primary()
                    .enabled(!self.optimizing && self.luminaire.is_some())
                    .on_press(|m, cx| m.optimize(cx));
            })
            .wrap()
            .id("controls");
            let top = self.found.as_ref().map_or(&[][..], |f| f.top());
            if top.is_empty() {
                ui.hint(&o.no_results).id("none");
            } else {
                let unit = units.distance_label();
                ui.list("results", |ui| {
                    for (i, c) in top.iter().enumerate() {
                        ui.item(&format!("c{i}"), |ui| {
                            ui.label(format!(
                                "{} {:.1} {unit} · {} {:.1} {unit} · {}",
                                o.col_spacing,
                                units.convert_meters(c.pole_spacing_m),
                                o.col_height,
                                units.convert_meters(c.mounting_height_m),
                                match c.arrangement {
                                    Arrangement::SingleSide => &t.arrangement.single_side,
                                    Arrangement::Opposite => &t.arrangement.opposite,
                                    Arrangement::Staggered => &t.arrangement.staggered,
                                },
                            ))
                            .id("layout");
                            ui.hint(format!(
                                "{} {:.1} · {} {:.0} lm · {} {:.2}",
                                o.col_poles,
                                c.poles_per_km,
                                o.col_flux,
                                c.flux_per_km,
                                o.col_uniformity,
                                c.design.uniformity_overall,
                            ))
                            .id("numbers");
                            ui.button("apply", &o.apply).on_press(move |m, _| {
                                let candidate =
                                    m.found.as_ref().and_then(|f| f.all.get(i).cloned());
                                if let Some(candidate) = candidate {
                                    m.apply(&candidate);
                                }
                            });
                        })
                        .fact("spacing", format!("{:.1}", c.pole_spacing_m))
                        .fact("height", format!("{:.1}", c.mounting_height_m))
                        .fact("arrangement", arrangement_id(c.arrangement))
                        .hook("street-candidate");
                    }
                })
                .fact("passing", self.found.as_ref().map_or(0, |f| f.all.len()));
            }
            // every passing layout: poles against light
            if self.found.as_ref().is_some_and(|f| !f.all.is_empty()) {
                ui.row(|ui| {
                    ui.button(
                        "tradeoff",
                        if self.tradeoff {
                            &o.tradeoff_hide
                        } else {
                            &o.tradeoff_show
                        },
                    )
                    .on_press(|m, _| m.tradeoff = !m.tradeoff);
                    ui.button("save_tradeoff", "⬇ SVG")
                        .help(&t.exports.tradeoff_svg)
                        .on_press(|_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: "street-tradeoff.svg".into(),
                                mime: "image/svg+xml".into(),
                                resource: "optimizer/chart".into(),
                            })
                        });
                })
                .wrap()
                .id("tradeoff_tools");
                let key = key_of(&(self.found_rev, env.dark));
                let chart = ui.resource("chart", key, |m, env| {
                    Resource::svg(m.tradeoff_svg(env.dark))
                });
                if self.tradeoff {
                    // a layout in the chart, pressed, becomes the design's
                    ui.graphic("tradeoff_chart", [0.0, 0.0, TRADEOFF.0, TRADEOFF.1])
                        .base(chart)
                        .claims(Claims::Tap)
                        .cursor("pointer")
                        .on_pointer(|m, pointer, _| {
                            if pointer.phase != PointerPhase::Tap {
                                return;
                            }
                            let picked = m.found.as_ref().and_then(|f| {
                                layout_tradeoff_marker_at(
                                    &f.all, TRADEOFF.0, TRADEOFF.1, pointer.x, pointer.y,
                                )
                                .and_then(|i| f.all.get(i).cloned())
                            });
                            if let Some(candidate) = picked {
                                m.apply(&candidate);
                            }
                        });
                }
            }
        });
    }

    fn exports_part(&self, ui: &mut Ui<'_, Self>) {
        let x = &ui.locale().street.exports;
        let has_plan = self.computed.road.is_some();
        let has_found = self.found.as_ref().is_some_and(|f| !f.all.is_empty());
        let save = |name: &'static str, mime: &'static str, resource: &'static str| {
            move |_: &mut Self, cx: &mut Cx<'_, Self>| {
                cx.effect(Effect::SaveFile {
                    name: name.into(),
                    mime: mime.into(),
                    resource: resource.into(),
                })
            }
        };
        ui.section("exports", &x.heading, |ui| {
            ui.row(|ui| {
                ui.button("plan_svg", &x.plan_svg)
                    .enabled(has_plan)
                    .on_press(save("street-plan-view.svg", "image/svg+xml", "plan"));
                ui.button("planes_svg", &x.principal_planes_svg)
                    .enabled(self.luminaire.is_some())
                    .on_press(save(
                        "street-principal-planes.svg",
                        "image/svg+xml",
                        "planes_file",
                    ));
                ui.button("tradeoff_svg", &x.tradeoff_svg)
                    .enabled(has_found)
                    .on_press(save(
                        "street-tradeoff.svg",
                        "image/svg+xml",
                        "optimizer/chart",
                    ));
                ui.button("csv", &x.optimizer_csv)
                    .enabled(has_found)
                    .on_press(save("street-optimizer.csv", "text/csv", "exports/csv"));
                ui.button("json", &x.optimizer_json)
                    .enabled(has_found)
                    .on_press(save(
                        "street-optimizer.json",
                        "application/json",
                        "exports/json",
                    ));
                ui.button("report", &x.report_pdf)
                    .enabled(has_plan && !self.report_busy)
                    .on_press(|m, cx| {
                        m.report_busy = true;
                        m.report_failed = false;
                        cx.effect(Effect::Report {
                            name: "street-report.pdf".into(),
                            typst: "exports/typst".into(),
                        });
                    });
            })
            .wrap()
            .id("files");
            if self.report_failed {
                ui.notice("report_failed", &ui.locale().ui.weighting.pdf_failed)
                    .tone(Tone::Warning);
            }
            let found = key_of(&self.found_rev);
            ui.resource("csv", found, |m, _| Resource::Text {
                mime: "text/csv".into(),
                text: m
                    .found
                    .as_ref()
                    .map_or_else(String::new, |f| optimizer_csv(&f.all)),
            });
            ui.resource("json", found, |m, _| Resource::Text {
                mime: "application/json".into(),
                text: m
                    .found
                    .as_ref()
                    .map_or_else(String::new, |f| optimizer_json(&f.all, &f.frontier)),
            });
            // (made when it is asked for: it draws the pictures for paper)
            ui.resource(
                "typst",
                key_of(&(
                    self.computed.rev,
                    self.found_rev,
                    self.planes,
                    self.threshold.id(),
                    self.custom_ratio.to_bits(),
                    self.show_grid,
                    self.standard.id(),
                    self.rp8_road as u8,
                    self.rp8_ped as u8,
                    self.en_class().to_string(),
                    self.cjj_grade as u8,
                )),
                |m, _| Resource::text(m.report()),
            );
        });
    }
}

impl Screen for StreetDesigner {
    const ROUTE: &'static str = "street";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(link)
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        let (luminaire, units, observer) = cx
            .env
            .app
            .read(|app| (app.luminaire.clone(), app.units, app.observer));
        self.units = units;
        self.observer = observer;
        // the spectrum's two observers, once per luminaire
        match &luminaire {
            Some(l) => {
                let of = Arc::as_ptr(&l.doc) as usize;
                if of != self.spectrum_of {
                    self.spectrum_of = of;
                    self.spectrum = luminaire_spectrum(&l.doc).and_then(|(spd, synthesized)| {
                        Some(ObserverRatio {
                            ratio: observer::ratio(&spd)?,
                            cct: synthesized.or_else(|| cct_of(&spd)),
                            synthesized: synthesized.is_some(),
                        })
                    });
                }
            }
            None => {
                self.spectrum = None;
                self.spectrum_of = 0;
            }
        }
        // another luminaire: what was found for the old one is gone
        let same = match (&self.luminaire, &luminaire) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.ldt, &b.ldt),
            (None, None) => true,
            _ => false,
        };
        if !same && self.found.is_some() {
            self.found = None;
            self.found_rev += 1;
            self.tradeoff = false;
            self.optimizing = false;
            cx.cancel("optimize");
        }
        self.luminaire = luminaire;
        self.compute();
    }

    fn link(&self) -> LinkPairs {
        let mut pairs = Vec::new();
        if self.standard != Standard::Rp8 {
            pairs.push(("standard".to_string(), self.standard.id().to_string()));
        }
        if self.obs_open {
            pairs.push(("obs".to_string(), "1".to_string()));
        }
        pairs
    }

    fn data(&mut self, name: &str, data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        if name == "report" {
            self.report_busy = false;
            self.report_failed = data["ok"].as_bool() != Some(true);
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.street;
        if !self.page {
            ui.screen().title(&t.title);
        }
        // the luminaire the street is lit with
        match &self.luminaire {
            Some(l) => {
                let name = if l.ldt.luminaire_name.is_empty() {
                    t.source.unnamed.clone()
                } else {
                    l.ldt.luminaire_name.clone()
                };
                ui.label(format!("{}{name}", t.source.using))
                    .id("source")
                    .tone(Tone::Accent)
                    .hook("street-source");
            }
            None => {
                ui.hint(&t.source.hint_none).id("source");
            }
        }
        ui.choice(
            "standard",
            &t.standard_selector.legend,
            self.standard.id(),
            Standard::ALL
                .into_iter()
                .map(|s| {
                    Opt::new(
                        s.id(),
                        match s {
                            Standard::Rp8 => &t.standard_selector.rp8,
                            Standard::En13201 => &t.standard_selector.en13201,
                            Standard::Cjj45 => &t.standard_selector.cjj45,
                        },
                    )
                })
                .collect(),
        )
        .on_change(|m, key, _| {
            if let Some(standard) = Standard::from_id(key) {
                m.standard = standard;
            }
        });
        self.tree(ui);
        self.geometry(ui);
        // the designed street in the shell's Light scene (maintained values
        // like here)
        if env.has(CAP_LIGHT_SCENE) && self.luminaire.is_some() {
            let s = &env.locale.ui.light_scene;
            ui.button("scene", &s.open_in_light_scene)
                .primary()
                .help(&s.open_in_light_scene_tip)
                .on_press(|m, cx| {
                    cx.intent_with(
                        intent::OPEN_LIGHT_SCENE,
                        serde_json::json!({"layout": m.layout, "mf": MF}),
                    );
                });
        }
        self.plan(ui);
        self.planes_part(ui);
        self.checks(ui);
        self.observer_part(ui);
        self.optimizer_part(ui);
        self.exports_part(ui);
    }
}

/// The street as a planned scene of the Light scene: the roadway, the
/// poles and arms where the layout puts them, `ldt` (the luminaire in
/// work) at `mf` times its flux (the designer's maintained values). What a
/// host makes of [`intent::OPEN_LIGHT_SCENE`]'s `{layout, mf}`.
pub fn scene_plan(
    layout: &eulumdat::street::StreetLayout,
    mf: f64,
    ldt: &eulumdat::Eulumdat,
) -> eulumdat_scene::scene::ScenePlan {
    use eulumdat::street::Arrangement;
    use eulumdat_scene::scene::{plan_from_street, PlanPhotometry};
    let arrangement = match layout.arrangement {
        Arrangement::SingleSide => "single-sided",
        Arrangement::Opposite => "opposite",
        Arrangement::Staggered => "staggered",
    };
    let name = format!(
        "{} × {:.1} m lanes · {:.0} m spacing · {arrangement}",
        layout.num_lanes, layout.lane_width_m, layout.pole_spacing_m
    );
    let mut plan = plan_from_street(layout, name);
    let flux = eulumdat::emergency::luminaire_flux_lm(ldt);
    if mf < 0.999 && flux > 0.0 {
        plan.photometries.push(PlanPhotometry {
            name: format!("{} × MF {mf:.2}", ldt.luminaire_name.trim()),
            ldt: eulumdat::emergency::at_flux(ldt, mf * flux).to_ldt(),
        });
        for luminaire in &mut plan.luminaires {
            luminaire.photometry = 1;
        }
        plan.note = Some(format!(
            "Maintained values (MF {mf:.2}), like the Street designer."
        ));
    }
    plan
}

/// [`scene_plan`] from the intent's argument (`{layout, mf}`).
pub fn scene_plan_of(
    arg: &serde_json::Value,
    ldt: &eulumdat::Eulumdat,
) -> Option<eulumdat_scene::scene::ScenePlan> {
    let layout: eulumdat::street::StreetLayout =
        serde_json::from_value(arg.get("layout")?.clone()).ok()?;
    let mf = arg
        .get("mf")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(0.1, 1.0);
    Some(scene_plan(&layout, mf, ldt))
}

#[cfg(test)]
mod tests;
