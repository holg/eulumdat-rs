//! The Interior designer's plan: the room from above with its luminaires,
//! which can be dragged; the design follows while one moves.
//!
//! A fragment. Inside the Interior designer it is the plan and its move
//! bar: the designer brings the room and the luminaire, gets the hand moves
//! back, and is told the taps while one of its tools is on. By itself (its
//! own page, the native apps) it also has the room's size and the results.
//!
//! The plan is a picture that stays the same while a luminaire moves (the
//! room, the grid's lines, the labels); the luminaires lie over it as
//! handles in the room's own metres.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::diagram::SvgTheme;
use eulumdat::units::UnitSystem;
use eulumdat::zonal::{
    design_room, layout_key, LightLossFactor, LuminaireLayout, PlanFrame, RoomParams, SolveMode,
    ZonalResult, ZonalSvg,
};
use eulumdat::{CuTable, Eulumdat};

use crate::ui::node::{Claims, DrawOp, Space};
use crate::ui::{
    fill, fnv1a, key_of, Cx, Env, LinkPairs, Opt, PointerPhase, Resource, Screen, Tone, Ui,
};

/// What the screen asks its host to do.
pub mod intent {
    /// A tap on the plan while a tool of the host is on:
    /// `{"x", "y", "px_per_m"}` (room metres; pixels per metre then).
    pub const TAP: &str = "plan_tap";
    /// The second tap of a double tap (both were told as taps).
    pub const DOUBLE_TAP: &str = "plan_double_tap";
    /// A mark of the host was dragged: `{"kind", "index", "x", "y"}`.
    pub const MOVE_MARK: &str = "plan_move_mark";
    /// The host's marks go back to where it computed them.
    pub const RESET_MARKS: &str = "plan_reset_marks";
}

/// How high the plan is drawn at most (points).
const PLAN_HEIGHT: f32 = 420.0;

/// What a drag moves: the luminaires, or the host's marks of one kind.
pub const LUMINAIRES: &str = "luminaires";
/// Kinds of marks the move bar knows by name.
pub const SENSORS: &str = "sensor";
pub const EMERGENCY: &str = "emergency";

/// Something of the host that lies on the plan and can be dragged (a
/// sensor, an emergency luminaire). The host draws it (in `layers`) and
/// keeps its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub kind: String,
    /// Its number among the host's marks of that kind.
    pub index: usize,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Default)]
struct Computed {
    /// What the design was made for.
    key: u64,
    result: Option<Arc<ZonalResult>>,
    /// The luminaire's utilisation table, and the luminaire it is of.
    cu: Option<(Arc<Eulumdat>, Arc<CuTable>)>,
    /// The plan under the luminaires, what it was drawn for and its
    /// revision.
    base: Arc<String>,
    base_for: u64,
    base_rev: u64,
}

/// The plan's state.
#[derive(Clone)]
pub struct InteriorPlan {
    // ---- from the app or the host
    /// The luminaire the room is lit with.
    pub ldt: Option<Arc<Eulumdat>>,
    /// The room and its design (the Interior designer's link).
    pub params: RoomParams,
    /// The light loss factors when they are not the preset's.
    pub llf: Option<LightLossFactor>,
    pub units: UnitSystem,
    /// Inside the Interior designer: the plan and the move bar only.
    pub hosted: bool,
    /// The host's layers under the luminaires: SVG in the plan's own frame
    /// ([`PlanFrame`]).
    pub layers: Arc<str>,
    /// The host's things that can be dragged, and how many of them are off
    /// their computed places.
    pub marks: Vec<Mark>,
    pub marks_moved: usize,
    /// The luminaires are shown switched off (emergency conditions).
    pub luminaires_off: bool,
    /// A tool of the host takes the taps on the plan.
    pub tool: bool,
    /// The outline a tool of the host is drawing (m).
    pub drawing: Vec<(f64, f64)>,
    /// The host shows the point-by-point grid of the design (its heatmap,
    /// its uniformity): the result has it.
    pub point_by_point: bool,
    // ---- the user's
    /// What a drag moves: [`LUMINAIRES`] or a kind of the marks.
    pub moving: String,
    computed: Computed,
}

impl Default for InteriorPlan {
    fn default() -> Self {
        Self {
            ldt: None,
            params: RoomParams::of_preset(eulumdat::zonal::RoomPreset::Classroom),
            llf: None,
            units: UnitSystem::Metric,
            hosted: false,
            layers: Arc::from(""),
            marks: Vec::new(),
            marks_moved: 0,
            luminaires_off: false,
            tool: false,
            drawing: Vec::new(),
            point_by_point: false,
            moving: LUMINAIRES.to_string(),
            computed: Computed::default(),
        }
    }
}

/// A luminaire to show the screen with when it is opened by itself.
fn sample_luminaire() -> Option<Arc<Eulumdat>> {
    let sample = eulumdat_scene::viewer::SAMPLES
        .iter()
        .find(|s| s.name == "Fluorescent")?;
    Eulumdat::parse(sample.content).ok().map(Arc::new)
}

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|v| v.to_bits()).collect()
}

fn pairs(points: &[(f64, f64)]) -> Vec<[u64; 2]> {
    points
        .iter()
        .map(|p| [p.0.to_bits(), p.1.to_bits()])
        .collect()
}

/// What of a layout the plan's picture shows (not where moved luminaires
/// are: those are drawn over it).
fn shape_of(layout: &LuminaireLayout) -> impl std::hash::Hash {
    (
        [layout.rows, layout.cols, layout.count],
        bits(&[
            layout.spacing_x,
            layout.spacing_y,
            layout.offset_x,
            layout.offset_y,
            layout.s_mh_x,
            layout.s_mh_y,
        ]),
        layout.spacing_ok,
        layout.is_moved(),
    )
}

impl InteriorPlan {
    /// The plan as the Interior designer hosts it.
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// The design as it stands (`None` without a luminaire).
    pub fn result(&self) -> Option<&ZonalResult> {
        self.computed.result.as_deref()
    }

    /// The design, to share with another part.
    pub fn result_shared(&self) -> Option<Arc<ZonalResult>> {
        self.computed.result.clone()
    }

    /// The luminaire's table of coefficients of utilisation.
    pub fn cu(&self) -> Option<&Arc<CuTable>> {
        self.computed.cu.as_ref().map(|(_, cu)| cu)
    }

    /// What a drag moves now: the kind asked for while there is something
    /// of it, else the luminaires.
    pub fn moving(&self) -> &str {
        if self.marks.iter().any(|m| m.kind == self.moving) {
            &self.moving
        } else {
            LUMINAIRES
        }
    }

    /// Luminaires that are off their computed places.
    pub fn luminaires_moved(&self) -> usize {
        self.result().map_or(0, |r| {
            r.layout
                .moved
                .iter()
                .filter(|m| m.0 < r.layout.count)
                .count()
        })
    }

    /// Luminaire `i` of the layout is now at (x, y), inside the room.
    pub fn move_luminaire(&mut self, i: usize, x: f64, y: f64) {
        let Some(result) = self.result() else {
            return;
        };
        if i >= result.layout.count {
            return;
        }
        // the moves belong to the layout they are made in
        let key = layout_key(&result.layout);
        let (x, y) = (
            x.clamp(0.0, self.params.length),
            y.clamp(0.0, self.params.width),
        );
        match &mut self.params.moves {
            Some((of, list)) if *of == key => match list.iter_mut().find(|m| m.0 == i) {
                Some(m) => (m.1, m.2) = (x, y),
                None => list.push((i, x, y)),
            },
            moves => *moves = Some((key, vec![(i, x, y)])),
        }
    }

    fn compute(&mut self, env: &Env) {
        let Some(ldt) = self.ldt.clone() else {
            self.computed = Computed::default();
            return;
        };
        let cu = match &self.computed.cu {
            Some((of, cu)) if Arc::ptr_eq(of, &ldt) => cu.clone(),
            _ => {
                let cu = Arc::new(CuTable::calculate(&ldt));
                self.computed.cu = Some((ldt.clone(), cu.clone()));
                cu
            }
        };
        let p = &self.params;
        let llf = self.llf.clone().unwrap_or_else(|| p.llf());
        // point by point when the screen shows its results itself, or its
        // host shows them
        let ppb = !self.hosted || self.point_by_point;
        let mode = match p.mode {
            SolveMode::TargetToCount => 0u8,
            SolveMode::CountToIlluminance => 1,
            SolveMode::TargetToLpd => 2,
        };
        let key = key_of(&(
            // (the luminaire is held by `cu`: its address is its own)
            Arc::as_ptr(&ldt) as usize,
            bits(&[
                p.length,
                p.width,
                p.height,
                p.workplane,
                p.suspension,
                p.target,
                p.lpd,
                p.reflectances.ceiling,
                p.reflectances.wall,
                p.reflectances.floor,
                llf.lld,
                llf.ldd,
                llf.ballast_factor,
                llf.rsdd,
            ]),
            (mode, p.count, ppb),
            p.shape.as_deref().map(pairs),
            p.fixed.as_deref().map(pairs),
            p.moves.as_ref().map(|(of, list)| {
                (
                    of,
                    list.iter()
                        .map(|m| (m.0, m.1.to_bits(), m.2.to_bits()))
                        .collect::<Vec<_>>(),
                )
            }),
        ));
        if key != self.computed.key || self.computed.result.is_none() {
            let result = design_room(
                &ldt,
                &p.room(),
                &p.reflectances,
                &llf,
                p.target,
                &cu,
                p.mode,
                p.count,
                p.lpd,
                p.fixed.as_deref(),
                p.moves.as_ref().map(|(k, l)| (k.as_str(), l.as_slice())),
                ppb,
            );
            self.computed.result = Some(Arc::new(result));
            self.computed.key = key;
        }
        // the picture under the luminaires: drawn again only when what it
        // shows is another (a luminaire that moves is not in it)
        let Some(result) = self.computed.result.clone() else {
            return;
        };
        let dark = env.dark && !self.hosted;
        let base_for = key_of(&(
            bits(&[p.length, p.width]),
            p.shape.as_deref().map(pairs),
            shape_of(&result.layout),
            self.units == UnitSystem::Imperial,
            dark,
            fnv1a(self.layers.as_bytes()),
        ));
        if base_for != self.computed.base_for || self.computed.base.is_empty() {
            let theme = if dark {
                SvgTheme::dark()
            } else {
                SvgTheme::light()
            };
            let layers = self.layers.clone();
            let svg = ZonalSvg::room_plan_without_luminaires(
                &p.room(),
                &result.layout,
                &theme,
                self.units,
                &|_, _, _| layers.to_string(),
            );
            self.computed.base_rev = fnv1a(svg.as_bytes()) >> 11;
            self.computed.base = Arc::new(svg);
            self.computed.base_for = base_for;
        }
    }

    // ------------------------------------------------------------------ view

    fn room_controls(&self, ui: &mut Ui<'_, Self>) {
        let locale = ui.locale();
        let (d, z) = (&locale.designer, &locale.zonal_designer);
        let label = |text: &str| text.trim_end_matches(':').to_string();
        ui.grid(220.0, |ui| {
            ui.slider("length", label(&d.length), self.params.length, 2.0..=50.0)
                .step(0.5)
                .unit("m")
                .live()
                .on_change(|m, v, _| m.params.length = v);
            ui.slider("width", label(&d.width), self.params.width, 2.0..=50.0)
                .step(0.5)
                .unit("m")
                .live()
                .on_change(|m, v, _| m.params.width = v);
            ui.slider("height", label(&d.height), self.params.height, 2.0..=12.0)
                .step(0.1)
                .unit("m")
                .live()
                .on_change(|m, v, _| m.params.height = v);
            ui.slider(
                "target",
                label(&z.target),
                self.params.target,
                50.0..=1500.0,
            )
            .step(50.0)
            .unit("lx")
            .live()
            .on_change(|m, v, _| m.params.target = v);
        })
        .id("room");
    }

    fn plan(&self, ui: &mut Ui<'_, Self>, result: &ZonalResult) {
        let locale = ui.locale();
        let room = self.params.room();
        let frame = PlanFrame::for_room(&room);
        let base = ui.resource("base", self.computed.base_rev, |m, _| {
            Resource::svg(m.computed.base.as_str())
        });
        let moving = self.moving();
        let dark = ui.env().dark && !self.hosted;
        let edge = if dark { "#e2e8f0" } else { "#1e293b" };
        let accent = if result.layout.spacing_ok {
            "#22c55e"
        } else {
            "#ef4444"
        };
        let mut ops = Vec::new();
        // the outline a tool of the host is drawing
        if !self.drawing.is_empty() {
            ops.push(DrawOp::Path {
                points: self.drawing.iter().map(|p| [p.0, p.1]).collect(),
                closed: false,
                stroke: "#dc2626".into(),
                fill: String::new(),
                width: 2.0,
                width_in: Space::Px,
                dash: vec![5.0, 3.0],
            });
            for (i, p) in self.drawing.iter().enumerate() {
                ops.push(DrawOp::Circle {
                    at: [p.0, p.1],
                    // the first corner closes the outline: a larger target
                    r: if i == 0 { 6.0 } else { 4.0 },
                    r_in: Space::Px,
                    stroke: "#991b1b".into(),
                    fill: "#dc2626bf".into(),
                });
            }
        }
        // the luminaires: to drag, or as they are while something else is
        // (a tool of the host gets every tap: nothing is grabbed then)
        for (i, (x, y)) in result.layout.positions().into_iter().enumerate() {
            let grab = moving == LUMINAIRES && !self.tool;
            if self.luminaires_off {
                ops.push(DrawOp::Circle {
                    at: [x, y],
                    r: 4.5,
                    r_in: Space::Px,
                    stroke: "#cbd5e1".into(),
                    fill: String::new(),
                });
            } else if !grab {
                ops.push(DrawOp::Circle {
                    at: [x, y],
                    r: 5.0,
                    r_in: Space::Px,
                    stroke: edge.into(),
                    fill: accent.into(),
                });
            }
            if grab {
                ops.push(DrawOp::Handle {
                    id: format!("l{i}"),
                    at: [x, y],
                    r: 5.0,
                    label: String::new(),
                    color: if self.luminaires_off {
                        "#00000000".into()
                    } else {
                        accent.into()
                    },
                    draggable: true,
                    active: false,
                });
            }
        }
        // the host's marks of the kind that is being moved (it draws them:
        // the handle is a ring round each)
        for mark in self.marks.iter().filter(|m| m.kind == moving && !self.tool) {
            ops.push(DrawOp::Handle {
                id: format!("{}:{}", mark.kind, mark.index),
                at: [mark.x, mark.y],
                r: 9.0,
                label: String::new(),
                color: "#00000000".into(),
                draggable: true,
                active: false,
            });
        }
        ui.graphic("plan", frame.world())
            .base(base)
            .overlay(ops)
            .zoom()
            .claims(if self.tool { Claims::Tap } else { Claims::None })
            .cursor(if self.tool { "crosshair" } else { "" })
            .alt(&locale.designer.plan_view)
            .height(PLAN_HEIGHT)
            .hook("zonal-plan")
            .fact("luminaires", result.layout.count)
            .fact("layout", layout_key(&result.layout))
            .on_handle(|m, grab, cx| {
                if !matches!(grab.phase, PointerPhase::Move | PointerPhase::Up) {
                    return;
                }
                let luminaire = grab
                    .handle
                    .strip_prefix('l')
                    .and_then(|i| i.parse::<usize>().ok());
                match (luminaire, grab.handle.split_once(':')) {
                    (Some(i), _) => m.move_luminaire(i, grab.x, grab.y),
                    (None, Some((kind, index))) => {
                        let Ok(index) = index.parse::<usize>() else {
                            return;
                        };
                        cx.intent_with(
                            intent::MOVE_MARK,
                            serde_json::json!({
                                "kind": kind,
                                "index": index,
                                "x": grab.x.clamp(0.0, m.params.length),
                                "y": grab.y.clamp(0.0, m.params.width),
                            }),
                        );
                    }
                    _ => {}
                }
            })
            .on_pointer(|m, p, cx| {
                if !m.tool {
                    return;
                }
                let name = match p.phase {
                    PointerPhase::Tap => intent::TAP,
                    PointerPhase::DoubleTap => intent::DOUBLE_TAP,
                    _ => return,
                };
                cx.intent_with(
                    name,
                    serde_json::json!({"x": p.x, "y": p.y, "px_per_m": p.px_per_unit}),
                );
            });
    }

    fn move_bar(&self, ui: &mut Ui<'_, Self>) {
        let locale = ui.locale();
        let s = &locale.zonal_designer.sensors;
        let has = |kind: &str| self.marks.iter().any(|m| m.kind == kind);
        let moved = self.luminaires_moved() + self.marks_moved;
        ui.row(|ui| {
            if has(SENSORS) || has(EMERGENCY) {
                let mut options = vec![Opt::new(LUMINAIRES, format!("💡 {}", s.move_luminaires))];
                if has(SENSORS) {
                    options.push(Opt::new(SENSORS, format!("📡 {}", s.move_sensors)));
                }
                if has(EMERGENCY) {
                    options.push(Opt::new(
                        EMERGENCY,
                        format!("🚨 {}", locale.zonal_designer.emergency.move_label),
                    ));
                }
                ui.choice("moving", &s.move_title, self.moving(), options)
                    .segmented()
                    .on_change(|m, key, _| m.moving = key.to_string());
            }
            if moved > 0 {
                ui.label(fill(&s.moved, &[("{n}", moved.to_string())]))
                    .id("moved")
                    .tone(Tone::Accent);
                ui.button("reset", format!("↺ {}", s.reset_moved))
                    .on_press(|m, cx| {
                        m.params.moves = None;
                        if m.marks_moved > 0 {
                            cx.intent(intent::RESET_MARKS);
                        }
                    });
            }
            ui.hint(&s.drag_hint).id("drag_hint");
        })
        .wrap()
        .id("move_bar")
        .hook("zonal-move-bar");
    }

    fn results(&self, ui: &mut Ui<'_, Self>, result: &ZonalResult) {
        let locale = ui.locale();
        let z = &locale.zonal_designer;
        let layout = &result.layout;
        ui.grid(150.0, |ui| {
            let arrangement = if layout.is_moved() {
                z.sensors.spacing_moved.clone()
            } else {
                format!("{}×{}", layout.rows, layout.cols)
            };
            ui.value("count", &z.results.luminaires, layout.count.to_string())
                .detail(arrangement)
                .card();
            ui.value(
                "achieved",
                &z.results.achieved,
                ui.num(result.achieved_illuminance, 0),
            )
            .unit("lx")
            .card();
            if let Some(ppb) = &result.ppb {
                let range = format!("{} – {} lx", ui.num(ppb.min_lux, 0), ui.num(ppb.max_lux, 0));
                ui.value("average", "Eₘ", ui.num(ppb.avg_lux, 0))
                    .unit("lx")
                    .detail(range)
                    .card();
                ui.value("uniformity", "U₀", ui.num(ppb.uniformity_min_avg, 2))
                    .card();
            }
            ui.value("lpd", &z.results.lpd, ui.num(result.lpd, 1))
                .unit("W/m²")
                .card();
            ui.value(
                "spacing",
                &z.results.spacing,
                if layout.spacing_ok {
                    &z.results.ok
                } else {
                    &z.results.exceeds
                },
            )
            .tone(if layout.spacing_ok {
                Tone::Good
            } else {
                Tone::Warning
            })
            .card();
        })
        .id("results");
    }
}

impl Screen for InteriorPlan {
    const ROUTE: &'static str = "interior-plan";

    /// By itself: the room of the Interior designer's link (`preset`, `l`,
    /// `w`, `h`, `target`, `lmove` …) with a sample luminaire.
    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let query: Vec<String> = link.iter().map(|(k, v)| format!("{k}={v}")).collect();
        Self {
            ldt: sample_luminaire(),
            params: RoomParams::from_query(&query.join("&")),
            ..Self::default()
        }
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        // by itself: the app's luminaire once it has one (a sample till then)
        if !self.hosted {
            if let Some(ldt) = cx.env.app.ldt().0 {
                if !self
                    .ldt
                    .as_ref()
                    .is_some_and(|mine| Arc::ptr_eq(mine, &ldt))
                {
                    self.ldt = Some(ldt);
                }
            }
        }
        self.compute(cx.env);
    }

    fn link(&self) -> LinkPairs {
        self.params
            .to_query()
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let Some(result) = self.computed.result.clone() else {
            return;
        };
        if !self.hosted {
            let title = ui.locale().designer.plan_view.clone();
            ui.screen().title(title);
            self.room_controls(ui);
        }
        self.plan(ui, &result);
        self.move_bar(ui);
        if !self.hosted {
            self.results(ui, &result);
        }
    }
}

#[cfg(test)]
mod tests;
