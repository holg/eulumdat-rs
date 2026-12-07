//! The floor's escape routes (the emergency lighting of the whole floor:
//! routes drawn through it, exits and equipment placed, the luminaires
//! placed and checked against the standard chosen, walls stopping light,
//! doors where routes cross them) and the floor in 3D (its model as IFC,
//! glTF and OBJ, the Light scene when the shell has one).

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::emergency::floor::{auto_layout_floor, Door, FloorInput};
use eulumdat::emergency::{
    evaluate, floor_grid_with, luminaire_flux_lm, spacing_table, EmergencyLuminaire,
    EmergencyReport, EmphasisKind, EmphasisPoint, EscapeRoute, Limits, PlaceCategory, Settings,
    Subject, Wall,
};
use eulumdat::zonal::floor3d::{FloorModel, RoomFixtures};
use eulumdat::zonal::FloorEmergency;
use eulumdat::Eulumdat;
use eulumdat_digitize::floorplan::rooms;

use super::{FloorPart, Tool};
use crate::emergency_plan::{
    check_row, demo_ldt, facing_from_walls, floor_bands, floor_svg, kind_from_key, kind_icon,
    kind_key, kind_label, place_label, standard_for_language, POINT_KINDS,
};
use crate::floor_plan as fp;
use crate::ui::node::{Align, DrawOp, Space};
use crate::ui::{fill, key_of, Column, Cx, Effect, Env, Opt, Resource, Row, Tone, Ui};

/// Asked of the host: show the floor in the Light scene (capability
/// [`crate::screens::interior::CAP_LIGHT_SCENE`]): the host takes
/// [`FloorPart::scene_plan`].
pub const OPEN_FLOOR_SCENE: &str = "open_floor_scene";

/// The floor's emergency lighting, placed and checked.
pub struct EmOut {
    pub positions: Vec<(f64, f64, f64)>,
    pub report: EmergencyReport,
    pub limits: Limits,
    pub doors: Vec<Door>,
    pub walls: Vec<Wall>,
    pub ldt: Arc<Eulumdat>,
    pub flux: f64,
    pub height: f64,
    pub mf: f64,
}

impl EmOut {
    /// The emergency luminaires as the core takes them.
    fn luminaires(&self) -> Vec<EmergencyLuminaire<'_>> {
        self.positions
            .iter()
            .map(|&(x, y, r)| EmergencyLuminaire {
                ldt: &self.ldt,
                flux_lm: self.flux,
                x,
                y,
                height: self.height,
                rotation: r,
                ra: None,
            })
            .collect()
    }

    /// The checks not met.
    pub fn failed(&self) -> usize {
        self.report
            .checks
            .iter()
            .filter(|c| c.pass == Some(false))
            .count()
    }
}

/// The checks as the table and the report show them (open areas named by
/// their room).
fn check_rows(
    t: &eulumdat_i18n::ZonalEmergency,
    out: &EmOut,
) -> Vec<(String, String, String, Option<bool>)> {
    out.report
        .checks
        .iter()
        .map(|c| {
            let mut r = check_row(t, &out.report, &out.limits, c);
            if let Subject::Area(i) = c.subject {
                if let Some(a) = out.report.open_areas.get(i) {
                    r.0 = format!("{} · {}", a.name, r.0);
                }
            }
            r
        })
        .collect()
}

/// A route's length (m).
fn length(path: &[(f64, f64)]) -> f64 {
    path.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

impl FloorPart {
    /// The floor's emergency settings, made when first asked for.
    fn emergency_mut(&mut self, env: &Env) -> &mut FloorEmergency {
        let standard = standard_for_language(&env.lang, env.stored("region").unwrap_or(&env.lang));
        self.floor
            .emergency
            .get_or_insert_with(|| FloorEmergency::new(standard))
    }

    /// The emergency luminaire chosen (`route`, `open`: the demo optics;
    /// `loaded`: the app's luminaire; else a project luminaire).
    fn em_luminaire(&mut self, env: &Env, key: &str) -> Option<Arc<Eulumdat>> {
        match key {
            "route" | "open" => demo_ldt(key),
            "loaded" => self.kept.loaded.as_ref().map(|l| l.1.ldt.clone()),
            id => self.lum(env, Some(id)).map(|l| l.ldt),
        }
    }

    /// Place and check the floor's emergency lighting when its routes,
    /// points, settings or rooms changed (a renamed room changes nothing).
    pub(super) fn compute_escape(&mut self, env: &Env) {
        let Some(e) = self
            .floor
            .emergency
            .clone()
            .filter(|e| !e.routes.is_empty() || !e.points.is_empty())
        else {
            self.kept.em = None;
            self.kept.em_grid = None;
            return;
        };
        let Some(ldt) = self.em_luminaire(env, &e.luminaire.clone()) else {
            self.kept.em = None;
            return;
        };
        let f = &self.floor;
        let key = key_of(&(
            serde_json::to_string(&e).unwrap_or_default(),
            f.height.to_bits(),
            Arc::as_ptr(&ldt) as usize,
            format!("{:?}", f.doors),
            f.rooms
                .iter()
                .map(|r| format!("{:?}{}", r.outline, r.params().preset.index()))
                .collect::<String>(),
        ));
        if self.kept.em.as_ref().is_some_and(|k| k.0 == key) {
            return;
        }
        let limits = Limits::by_id(&e.standard).unwrap_or_else(Limits::en1838);
        let settings = Settings {
            maintenance_factor: e.maintenance_factor,
            ..Settings::default()
        };
        let flux = e.flux_lm.unwrap_or_else(|| luminaire_flux_lm(&ldt));
        let height = e.height.unwrap_or(f.height);
        let width = e.routes.iter().map(|r| r.width).fold(1.0, f64::max);
        let Some(row) = spacing_table(&ldt, flux, &[height], width, &limits, &settings)
            .into_iter()
            .next()
        else {
            self.kept.em = None;
            return;
        };
        let (walls, doors) = f.walls_and_doors();
        let areas = f.emergency_areas();
        let input = FloorInput {
            ldt: &ldt,
            flux_lm: flux,
            height,
            ra: None,
            spacing: &row,
            routes: &e.routes,
            areas: &areas,
            walls: &walls,
            points: &e.points,
        };
        let positions = auto_layout_floor(&input, &limits, &settings);
        let report = evaluate(&input.plan(&limits, &positions), &limits, &settings);
        self.kept.em = Some((
            key,
            Arc::new(EmOut {
                positions,
                report,
                limits,
                doors,
                walls,
                ldt: ldt.clone(),
                flux,
                height,
                mf: e.maintenance_factor,
            }),
        ));
        self.kept.em_grid = None;
    }

    /// The floor's emergency lighting as placed and checked.
    pub fn escape(&self) -> Option<&EmOut> {
        self.kept.em.as_ref().map(|e| e.1.as_ref())
    }

    /// The floor in emergency mode (false colours), when shown.
    pub(super) fn compute_escape_grid(&mut self) {
        let Some((key, out)) = self.kept.em.clone().filter(|_| self.em_view) else {
            self.kept.em_grid = None;
            return;
        };
        if self.kept.em_grid.as_ref().is_some_and(|g| g.0 == key) {
            return;
        }
        let outlines: Vec<Vec<(f64, f64)>> =
            self.floor.rooms.iter().map(|r| r.outline.clone()).collect();
        let grid = floor_grid_with(&out.luminaires(), &out.walls, &outlines, 0.25, out.mf);
        self.kept.em_grid = Some((key, Arc::new(grid)));
    }

    /// The emergency map under the rooms (in the plan's base picture).
    pub(super) fn escape_underlay(&self) -> Option<String> {
        let (grid, out) = (self.kept.em_grid.as_ref()?, self.escape()?);
        let bands = floor_bands(&out.limits);
        Some(format!(
            "<g opacity=\"0.85\">{}</g>",
            floor_svg(&grid.1, &bands, 0.0, 0.0, 1.0)
        ))
    }

    /// A key of what the emergency map shows.
    pub(super) fn escape_underlay_key(&self) -> u64 {
        self.kept.em_grid.as_ref().map_or(0, |g| g.0)
    }

    /// A tap of the route tool: a point of the route (5 cm grid); a tap on
    /// the last point ends it.
    pub(super) fn route_tap(&mut self, p: (f64, f64), px: f64, env: &Env) {
        let q = ((p.0 * 20.0).round() / 20.0, (p.1 * 20.0).round() / 20.0);
        let end = self.wip.len() >= 2
            && self
                .wip
                .last()
                .is_some_and(|l| (l.0 - q.0).hypot(l.1 - q.1) <= 12.0 / px);
        if end {
            self.finish_route(env);
        } else {
            self.wip.push(q);
        }
    }

    /// The route drawn so far joins the floor's routes.
    pub(super) fn finish_route(&mut self, env: &Env) {
        let pts = std::mem::take(&mut self.wip);
        self.tool = Tool::None;
        self.status = None;
        if pts.len() < 2 {
            return;
        }
        let (width, place) = (self.route_width, self.route_place);
        let e = self.emergency_mut(env);
        let n = e.routes.len() + 1;
        e.routes.push(EscapeRoute {
            name: n.to_string(),
            path: pts,
            width,
            place,
        });
    }

    /// A point of emphasis where the tap is, facing into its room.
    pub(super) fn point_tap(&mut self, p: (f64, f64), kind: EmphasisKind, env: &Env) {
        let facing = self
            .floor
            .rooms
            .iter()
            .find(|r| rooms::inside(&r.outline, p))
            .map(|r| facing_from_walls(&r.outline, p.0, p.1).rem_euclid(360.0));
        self.emergency_mut(env).points.push(EmphasisPoint {
            kind,
            x: p.0,
            y: p.1,
            z: None,
            facing,
        });
        self.tool = Tool::None;
        self.status = None;
    }

    /// The routes, doors, emergency luminaires and points on the plan.
    pub(super) fn escape_overlay(&self, ops: &mut Vec<DrawOp>) {
        let Some(e) = &self.floor.emergency else {
            return;
        };
        let out = self.escape();
        for (i, r) in e.routes.iter().enumerate() {
            let pass = out.and_then(|o| o.report.routes.get(i)).map(|x| x.pass());
            let points: Vec<[f64; 2]> = r.path.iter().map(|p| [p.0, p.1]).collect();
            ops.push(DrawOp::Path {
                points: points.clone(),
                closed: false,
                stroke: if pass == Some(false) {
                    "#d1242f59"
                } else {
                    "#00924a59"
                }
                .into(),
                fill: String::new(),
                width: r.width,
                width_in: Space::World,
                dash: Vec::new(),
            });
            ops.push(DrawOp::Path {
                points,
                closed: false,
                stroke: "#ffffff".into(),
                fill: String::new(),
                width: 1.5,
                width_in: Space::Px,
                dash: vec![6.0, 4.0],
            });
        }
        if let Some(out) = out {
            for d in &out.doors {
                let (hx, hy) = (d.along.0 * d.width / 2.0, d.along.1 * d.width / 2.0);
                ops.push(DrawOp::Path {
                    points: vec![
                        [d.centre.0 - hx, d.centre.1 - hy],
                        [d.centre.0 + hx, d.centre.1 + hy],
                    ],
                    closed: false,
                    stroke: "#d97706".into(),
                    fill: String::new(),
                    width: 3.0,
                    width_in: Space::Px,
                    dash: Vec::new(),
                });
            }
            for &(x, y, _) in &out.positions {
                ops.push(DrawOp::Circle {
                    at: [x, y],
                    r: 6.0,
                    r_in: Space::Px,
                    stroke: "#00924a".into(),
                    fill: "#ffffff".into(),
                });
                ops.push(DrawOp::Text {
                    at: [x, y],
                    text: "E".into(),
                    size: 8.0,
                    align: Align::Center,
                    color: "#00924a".into(),
                });
            }
        }
        for p in &e.points {
            ops.push(DrawOp::Text {
                at: [p.x, p.y],
                text: kind_icon(p.kind).to_string(),
                size: 16.0,
                align: Align::Center,
                color: String::new(),
            });
        }
    }

    /// The escape routes: the standard, the luminaire, the routes and
    /// points drawn, the view in emergency mode, the checks.
    pub(super) fn escape_section(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let (t, e) = (
            &env.locale.zonal_designer.floor,
            &env.locale.zonal_designer.emergency,
        );
        let Some(cfg) = &self.floor.emergency else {
            ui.section("escape", &t.em_title, |ui| {
                ui.hint(&t.em_intro).id("intro");
                ui.button("start", &t.em_start)
                    .primary()
                    .enabled(!self.floor.rooms.is_empty())
                    .hook("floor-em-start")
                    .on_press(|m, cx| {
                        m.emergency_mut(cx.env);
                    });
            })
            .closed()
            .hook("floor-em");
            return;
        };
        let limits = Limits::by_id(&cfg.standard).unwrap_or_else(Limits::en1838);
        let out = self.escape();
        ui.section("escape", &t.em_title, |ui| {
            ui.hint(&t.em_intro).id("intro");
            // the standard checked against, the luminaire, its flux, height, MF
            let groups = [
                ("europe", &e.group_europe),
                ("americas", &e.group_americas),
                ("asia", &e.group_asia),
            ];
            let mut standards = Vec::new();
            for (group, title) in groups {
                standards.extend(
                    Limits::all()
                        .into_iter()
                        .filter(|l| l.group() == group)
                        .map(|l| Opt::new(&l.id, e.std_label(&l.id)).group(title)),
                );
            }
            let loaded = self
                .kept
                .loaded
                .as_ref()
                .map(|l| l.1.ldt.luminaire_name.clone())
                .unwrap_or_default();
            let mut luminaires = vec![
                Opt::new("route", &e.lum_demo_route),
                Opt::new("open", &e.lum_demo_open),
                Opt::new("loaded", fill(&e.lum_loaded, &[("{name}", loaded)])),
            ];
            luminaires.extend(env.app.read(|s| {
                s.projects
                    .current()
                    .map(|p| {
                        p.luminaires()
                            .map(|i| Opt::new(i.id.clone(), i.name.clone()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            }));
            ui.grid(220.0, |ui| {
                ui.choice("standard", &e.standard, &cfg.standard, standards)
                    .hook("floor-em-standard")
                    .on_change(|m, key, cx| m.emergency_mut(cx.env).standard = key.to_string());
                ui.choice("luminaire", &e.luminaire, &cfg.luminaire, luminaires)
                    .hook("floor-em-luminaire")
                    .on_change(|m, key, cx| m.emergency_mut(cx.env).luminaire = key.to_string());
                let flux = cfg.flux_lm.or_else(|| out.map(|o| o.flux)).unwrap_or(0.0);
                ui.number("flux", &e.flux, flux)
                    .range(0.0..=100_000.0)
                    .step(10.0)
                    .decimals(0)
                    .hook("floor-em-flux")
                    .on_change(|m, v, cx| {
                        m.emergency_mut(cx.env).flux_lm = (v > 0.0).then_some(v);
                    });
                ui.number("height", &e.height, cfg.height.unwrap_or(self.floor.height))
                    .range(1.5..=20.0)
                    .step(0.1)
                    .decimals(2)
                    .hook("floor-em-height")
                    .on_change(|m, v, cx| m.emergency_mut(cx.env).height = Some(v));
                ui.number("mf", &e.mf, cfg.maintenance_factor)
                    .range(0.3..=1.0)
                    .step(0.05)
                    .decimals(2)
                    .hook("floor-em-mf")
                    .on_change(|m, v, cx| m.emergency_mut(cx.env).maintenance_factor = v);
            })
            .id("settings");
            if cfg.flux_lm.is_none() {
                if let Some(o) = out {
                    ui.hint(fill(&e.flux_auto, &[("{lm}", format!("{:.0}", o.flux))]))
                        .id("flux_auto");
                }
            }
            ui.hint(e.std_note(&cfg.standard)).id("std_note");
            // the routes: drawn on the plan, their width and place
            let drawing = self.tool == Tool::Route;
            ui.row(|ui| {
                let draw = format!("{}{}", if drawing { "● " } else { "" }, e.draw_route);
                ui.button("route", draw)
                    .hook("floor-em-route")
                    .fact("on", drawing)
                    .on_press(|m, cx| {
                        m.wip.clear();
                        if m.tool == Tool::Route {
                            m.tool = Tool::None;
                            m.status = None;
                        } else {
                            m.tool = Tool::Route;
                            let hint = cx.env.locale.zonal_designer.emergency.route_hint.clone();
                            m.say(hint, Tone::Normal);
                        }
                    });
                if drawing {
                    ui.button("finish", &e.finish)
                        .primary()
                        .enabled(self.wip.len() >= 2)
                        .hook("floor-em-finish")
                        .on_press(|m, cx| m.finish_route(cx.env));
                }
                ui.number("width", &e.width, self.route_width)
                    .range(0.6..=10.0)
                    .step(0.1)
                    .decimals(1)
                    .hook("floor-em-width")
                    .on_change(|m, v, _| m.route_width = v);
                if limits.places.is_some() {
                    ui.choice(
                        "place",
                        "",
                        self.route_place.key(),
                        [PlaceCategory::EscapeCorridor, PlaceCategory::StairsOrRefuge]
                            .into_iter()
                            .map(|p| Opt::new(p.key(), place_label(e, p)))
                            .collect(),
                    )
                    .hook("floor-em-place")
                    .on_change(|m, key, _| {
                        m.route_place = PlaceCategory::from_key(key).unwrap_or_default();
                    });
                }
            })
            .wrap()
            .id("routes_bar");
            // points of emphasis: the kinds the standard checks, and exits
            let point = match self.tool {
                Tool::Point(k) => kind_key(k),
                _ => "-",
            };
            let mut kinds = vec![Opt::new("-", "–")];
            kinds.extend(
                POINT_KINDS
                    .into_iter()
                    .filter(|k| limits.checks_kind(*k) || *k == EmphasisKind::Exit)
                    .map(|k| {
                        Opt::new(
                            kind_key(k),
                            format!("{} {}", kind_icon(k), kind_label(e, k)),
                        )
                    }),
            );
            ui.choice("point", &e.points, point, kinds)
                .hook("floor-em-point")
                .on_change(|m, key, cx| match kind_from_key(key) {
                    Some(k) => {
                        m.wip.clear();
                        m.tool = Tool::Point(k);
                        let hint = cx.env.locale.zonal_designer.emergency.point_hint.clone();
                        m.say(hint, Tone::Normal);
                    }
                    None => {
                        if matches!(m.tool, Tool::Point(_)) {
                            m.tool = Tool::None;
                            m.status = None;
                        }
                    }
                });
            // what is drawn
            ui.list("items", |ui| {
                for (i, r) in cfg.routes.iter().enumerate() {
                    ui.item(&format!("r{i}"), |ui| {
                        ui.row(|ui| {
                            ui.label(format!(
                                "🟩 {} {} · {:.1} m · {:.1} m",
                                e.routes,
                                r.name,
                                length(&r.path),
                                r.width
                            ))
                            .id("name");
                            ui.button("remove", "✕")
                                .help(&e.remove)
                                .on_press(move |m, cx| {
                                    let e = m.emergency_mut(cx.env);
                                    if i < e.routes.len() {
                                        e.routes.remove(i);
                                    }
                                });
                        })
                        .id("row");
                    });
                }
                for (i, p) in cfg.points.iter().enumerate() {
                    ui.item(&format!("p{i}"), |ui| {
                        ui.row(|ui| {
                            ui.label(format!("{} {}", kind_icon(p.kind), kind_label(e, p.kind)))
                                .id("name");
                            ui.button("remove", "✕")
                                .help(&e.remove)
                                .on_press(move |m, cx| {
                                    let e = m.emergency_mut(cx.env);
                                    if i < e.points.len() {
                                        e.points.remove(i);
                                    }
                                });
                        })
                        .id("row");
                    });
                }
            })
            .hook("floor-em-items");
            ui.choice(
                "view",
                "",
                if self.em_view { "emergency" } else { "normal" },
                vec![
                    Opt::new("normal", &e.view_normal),
                    Opt::new("emergency", &e.view_emergency),
                ],
            )
            .segmented()
            .hook("floor-em-view")
            .on_change(|m, key, _| m.em_view = key == "emergency");
            // the results
            let Some(out) = out else {
                ui.hint(&t.em_none).id("none").hook("floor-em-none");
                return;
            };
            let rows = check_rows(e, out);
            let failed = out.failed();
            let verdict = if failed == 0 {
                t.em_all_pass.clone()
            } else {
                fill(&t.em_not_met, &[("{n}", failed.to_string())])
            };
            ui.label(format!(
                "{} · {verdict}",
                fill(
                    &t.em_summary,
                    &[
                        ("{n}", out.positions.len().to_string()),
                        ("{doors}", out.doors.len().to_string()),
                    ],
                )
            ))
            .id("summary")
            .tone(if failed == 0 { Tone::Good } else { Tone::Error })
            .hook("floor-em-summary")
            .fact("luminaires", out.positions.len())
            .fact("failed", failed)
            .fact("doors", out.doors.len());
            let columns = vec![
                Column::new("what", &e.col_what),
                Column::new("value", &e.col_value).end(),
                Column::new("required", &e.col_required).end(),
                Column::new("pass", "").end(),
            ];
            let table: Vec<Row> = rows
                .into_iter()
                .enumerate()
                .map(|(i, (what, value, req, pass))| {
                    let row = Row::new(
                        format!("c{i}"),
                        vec![
                            what,
                            value,
                            req,
                            match pass {
                                Some(true) => "✓",
                                Some(false) => "✗",
                                None => "",
                            }
                            .to_string(),
                        ],
                    );
                    if pass == Some(false) {
                        row.tone(Tone::Error)
                    } else {
                        row
                    }
                })
                .collect();
            ui.table("checks", columns, table)
                .hook("floor-em-checks")
                .fact("checks", out.report.checks.len());
        })
        .open(true)
        .hook("floor-em");
    }

    /// The rooms' luminaires as a list of types: (name, LDT text), and each
    /// room's index into it.
    fn luminaire_types(&self, env: &Env) -> (Vec<(String, String)>, Vec<Option<usize>>) {
        let mut types: Vec<(String, String, String)> = Vec::new();
        let mut index = Vec::new();
        for r in &self.floor.rooms {
            let key = r.luminaire.clone().unwrap_or_default();
            let i = match types.iter().position(|t| t.0 == key) {
                Some(i) => Some(i),
                None => {
                    let lum = match &r.luminaire {
                        Some(id) => self.kept.lums.get(id).cloned().flatten(),
                        None => None,
                    }
                    .or_else(|| self.kept.loaded.as_ref().map(|l| l.1.clone()));
                    lum.map(|lum| {
                        let name = if lum.ldt.luminaire_name.trim().is_empty() {
                            env.locale.zonal_designer.floor.loaded_luminaire.clone()
                        } else {
                            lum.ldt.luminaire_name.clone()
                        };
                        types.push((key, name, lum.ldt.to_ldt()));
                        types.len() - 1
                    })
                }
            };
            index.push(i);
        }
        (types.into_iter().map(|t| (t.1, t.2)).collect(), index)
    }

    /// The floor as a 3D model: walls at the storey height, doors where
    /// routes cross them, the rooms' and the emergency luminaires.
    pub fn model(&self) -> Option<FloorModel> {
        if self.floor.rooms.is_empty() {
            return None;
        }
        let f = &self.floor;
        let normal: Vec<RoomFixtures> = f
            .rooms
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                let out = self.result(&r.id)?;
                let p = r.params();
                Some((k, out.positions.clone(), p.height - p.suspension))
            })
            .collect();
        let out = self.escape();
        let emergency = out.map(|o| o.positions.clone()).unwrap_or_default();
        let em_h = out.map_or(f.height, |o| o.height);
        Some(FloorModel::build(f, f.height, &normal, &emergency, em_h))
    }

    /// The floor's file names: its name in lower case, `_` for the rest.
    fn file_base(&self) -> String {
        let base: String = self
            .floor
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        if base.is_empty() {
            "floor".into()
        } else {
            base
        }
    }

    /// The floor as the Light scene shows it (rooms' luminaires as types
    /// 1, 2, …, the emergency luminaire at flux × MF, routes and points).
    pub fn scene_plan(&self, env: &Env) -> Option<eulumdat_scene::scene::ScenePlan> {
        use eulumdat_scene::glam::Vec2;
        use eulumdat_scene::scene::{
            plan_from_floor, EmStandard, PlanEmergency, PlanPhotometry, PlanPoint,
        };
        let model = self.model()?;
        let (types, index) = self.luminaire_types(env);
        let mut photometries: Vec<PlanPhotometry> = types
            .iter()
            .map(|(name, ldt)| PlanPhotometry {
                name: name.clone(),
                ldt: ldt.clone(),
            })
            .collect();
        let room_photometry: Vec<u8> = index
            .iter()
            .map(|i| i.map_or(0, |i| (i + 1) as u8))
            .collect();
        let mut emergency_type = 0u8;
        let emergency = match (self.floor.emergency.as_ref(), self.escape()) {
            (Some(e), Some(o)) => {
                let ldt = eulumdat::emergency::at_flux(&o.ldt, o.mf * o.flux);
                photometries.push(PlanPhotometry {
                    name: format!(
                        "{} (emergency, {:.0} lm × MF {:.2})",
                        o.ldt.luminaire_name, o.flux, o.mf
                    ),
                    ldt: ldt.to_ldt(),
                });
                emergency_type = photometries.len() as u8;
                Some(PlanEmergency {
                    routes: e
                        .routes
                        .iter()
                        .map(|r| {
                            (
                                r.path
                                    .iter()
                                    .map(|p| Vec2::new(p.0 as f32, p.1 as f32))
                                    .collect(),
                                r.width as f32,
                            )
                        })
                        .collect(),
                    route_stairs: e
                        .routes
                        .iter()
                        .map(|r| r.place == PlaceCategory::StairsOrRefuge)
                        .collect(),
                    standard: EmStandard::from_limits(
                        &o.limits,
                        PlaceCategory::CrowdedPlace,
                        floor_bands(&o.limits)[5] as f32,
                    ),
                    open_area: None,
                    points: e
                        .points
                        .iter()
                        .map(|p| PlanPoint {
                            position: Vec2::new(p.x as f32, p.y as f32),
                            height: p.z.unwrap_or(1.2) as f32,
                            facing_deg: p.facing.unwrap_or(90.0) as f32,
                            symbol: kind_icon(p.kind).to_string(),
                            vertical: p.kind.needs_vertical_illuminance(),
                        })
                        .collect(),
                })
            }
            _ => None,
        };
        Some(plan_from_floor(
            &model,
            self.floor.name.clone(),
            photometries,
            &room_photometry,
            emergency_type,
            emergency,
        ))
    }

    /// The floor as an IFC storey (spaces, walls, doors, exits, the
    /// luminaires with their photometry).
    #[cfg(feature = "ifc-export")]
    pub fn ifc(&self, env: &Env) -> Option<String> {
        use eulumdat_ifc::export::{floor_to_ifc, ExportOptions, ExportPhotometry};
        let m = self.model()?;
        let (types, index) = self.luminaire_types(env);
        let mut ph: Vec<ExportPhotometry> = types
            .into_iter()
            .map(|(name, ldt)| ExportPhotometry { name, ldt })
            .collect();
        let em_index = self.escape().map(|o| {
            ph.push(ExportPhotometry {
                name: format!("{} (emergency)", o.ldt.luminaire_name),
                ldt: eulumdat::emergency::at_flux(&o.ldt, o.flux).to_ldt(),
            });
            ph.len() - 1
        });
        let name = self.floor.name.clone();
        Some(floor_to_ifc(
            &m,
            &name,
            &index,
            em_index,
            &ph,
            &ExportOptions {
                project: name.clone(),
                ..ExportOptions::default()
            },
        ))
    }

    /// The floor in 3D: its storey height, the Light scene (when the shell
    /// has one), the model as IFC, glTF and OBJ.
    pub(super) fn model_section(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.floor;
        let has_rooms = !self.floor.rooms.is_empty();
        let key = key_of(&(
            serde_json::to_string(&self.floor).unwrap_or_default(),
            self.results
                .iter()
                .map(|r| Arc::as_ptr(&r.1) as usize)
                .collect::<Vec<_>>(),
            self.kept.em.as_ref().map_or(0, |e| e.0),
        ));
        let base = self.file_base();
        let glb = ui.resource("model_glb", key, |m, _| {
            Resource::bytes(
                "model/gltf-binary",
                m.model().map(|m| m.to_glb()).unwrap_or_default(),
            )
        });
        let mtl = format!("{base}.mtl");
        let obj_name = format!("{base}.obj");
        let zip = ui.resource("model_obj", key, move |m, _| {
            let Some(model) = m.model() else {
                return Resource::bytes("application/zip", Vec::new());
            };
            let (obj, mtl_text) = model.to_obj(&mtl);
            Resource::bytes(
                "application/zip",
                fp::zip_stored(&[
                    (obj_name.as_str(), obj.as_bytes()),
                    (mtl.as_str(), mtl_text.as_bytes()),
                ]),
            )
        });
        #[cfg(feature = "ifc-export")]
        let ifc = ui.resource("model_ifc", key, |m, env| Resource::Text {
            mime: "application/x-step".into(),
            text: m.ifc(env).unwrap_or_default(),
        });
        ui.section("model", &t.d3_title, |ui| {
            ui.hint(&t.d3_note).id("note");
            ui.row(|ui| {
                ui.number("height", &t.d3_height, self.floor.height)
                    .range(2.0..=20.0)
                    .step(0.05)
                    .decimals(2)
                    .unit("m")
                    .hook("floor-3d-height")
                    .on_change(|m, h, _| m.floor.height = h.clamp(2.0, 20.0));
                if env.has(crate::screens::interior::CAP_LIGHT_SCENE) {
                    ui.button("scene", &t.d3_light_scene)
                        .primary()
                        .enabled(has_rooms)
                        .hook("floor-3d-scene")
                        .on_press(|_, cx| cx.intent(OPEN_FLOOR_SCENE));
                }
                #[cfg(feature = "ifc-export")]
                {
                    let name = format!("{base}.ifc");
                    ui.button("ifc", &t.d3_ifc)
                        .enabled(has_rooms)
                        .hook("floor-3d-ifc")
                        .on_press(move |_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: name.clone(),
                                mime: "application/x-step".into(),
                                resource: ifc.id.clone(),
                            })
                        });
                }
                let name = format!("{base}.glb");
                ui.button("glb", &t.d3_glb)
                    .enabled(has_rooms)
                    .hook("floor-3d-glb")
                    .on_press(move |_, cx| {
                        cx.effect(Effect::SaveFile {
                            name: name.clone(),
                            mime: "model/gltf-binary".into(),
                            resource: glb.id.clone(),
                        })
                    });
                let name = format!("{base}_obj.zip");
                ui.button("obj", &t.d3_obj)
                    .enabled(has_rooms)
                    .hook("floor-3d-obj")
                    .on_press(move |_, cx| {
                        cx.effect(Effect::SaveFile {
                            name: name.clone(),
                            mime: "application/zip".into(),
                            resource: zip.id.clone(),
                        })
                    });
            })
            .wrap()
            .id("actions");
        })
        .closed()
        .hook("floor-3d");
    }

    /// The escape routes for the floor's report: its title, summary, the
    /// checks, and what the plan picture draws.
    pub(super) fn report_escape(&self, env: &Env) -> Option<fp::ReportEscape> {
        let out = self.escape()?;
        let (t, e) = (
            &env.locale.zonal_designer.floor,
            &env.locale.zonal_designer.emergency,
        );
        let cfg = self.floor.emergency.as_ref()?;
        let failed = out.failed();
        Some(fp::ReportEscape {
            title: format!(
                "{} · {}",
                t.em_title.trim_start_matches('🚨').trim(),
                out.limits.name
            ),
            summary: format!(
                "{} · {}",
                fill(
                    &t.em_summary,
                    &[
                        ("{n}", out.positions.len().to_string()),
                        ("{doors}", out.doors.len().to_string()),
                    ],
                ),
                if failed == 0 {
                    t.em_all_pass.clone()
                } else {
                    fill(&t.em_not_met, &[("{n}", failed.to_string())])
                }
            ),
            headings: [
                e.col_what.clone(),
                e.col_value.clone(),
                e.col_required.clone(),
            ],
            rows: check_rows(e, out),
            routes: cfg
                .routes
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let ok = out.report.routes.get(i).is_none_or(|x| x.pass());
                    (r.path.clone(), r.width, ok)
                })
                .collect(),
            doors: out
                .doors
                .iter()
                .map(|d| {
                    let (hx, hy) = (d.along.0 * d.width / 2.0, d.along.1 * d.width / 2.0);
                    (
                        (d.centre.0 - hx, d.centre.1 - hy),
                        (d.centre.0 + hx, d.centre.1 + hy),
                    )
                })
                .collect(),
            luminaires: out.positions.iter().map(|p| (p.0, p.1)).collect(),
        })
    }

    /// A route or a point of emphasis tap (the tools of this section).
    pub(super) fn escape_tap(&mut self, p: (f64, f64), px: f64, cx: &mut Cx<'_, Self>) {
        match self.tool {
            Tool::Route => self.route_tap(p, px, cx.env),
            Tool::Point(kind) => self.point_tap(p, kind, cx.env),
            _ => {}
        }
    }
}
