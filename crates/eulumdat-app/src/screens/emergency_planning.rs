//! Emergency lighting planned in a room, as two parts of a designer:
//! [`EmergencyPlanning`] (the standard, the emergency luminaire, the escape
//! routes drawn on the designer's plan, the room as an open area, the
//! points of emphasis; it also lays the luminaires out and checks the plan)
//! and [`EmergencyResults`] (the rows of the chosen standard, or the legend
//! of the floor in the emergency light). The arithmetic and the words are
//! [`crate::emergency_plan`].
//!
//! Fragments: a designer brings the room ([`EmSite`]) and its luminaire,
//! passes the taps on its plan on while a tool is on, takes the result for
//! its drawing, its link and its report, and hands it to the results. By
//! itself the planning takes a link's room (the Interior designer's keys)
//! and the app's luminaire.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::area::AreaPolygon;
use eulumdat::emergency::{FloorGrid, Limits, PlaceCategory};
use eulumdat::zonal::RoomParams;
use eulumdat::{CuTable, Eulumdat};

use crate::emergency_plan::{
    check_row, compute, floor, floor_bands, floor_legend_svg, floor_legend_width, kind_from_key,
    kind_icon, kind_key, kind_label, mark, place_label_in, source, standard_for_language,
    EmLuminaire, EmResult, EmSettings, EmSource, EmTool, POINT_KINDS,
};
use crate::ui::{fill, key_of, Column, Cx, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui};

/// The room the emergency lighting is planned in, from (0, 0).
#[derive(Clone, Debug, PartialEq)]
pub struct EmSite {
    /// Along x and along y (m): taps on the plan are held to them.
    pub length: f64,
    pub width: f64,
    /// The room's height (m): where the luminaires hang unless said.
    pub height: f64,
    /// The floor's outline (the drawn shape, else the rectangle).
    pub outline: Arc<Vec<(f64, f64)>>,
    /// The room's own luminaires ("the room's luminaires in emergency
    /// mode").
    pub luminaires: Arc<Vec<(f64, f64)>>,
}

impl EmSite {
    /// A rectangular room without luminaires of its own.
    pub fn rectangle(length: f64, width: f64, height: f64) -> Self {
        Self {
            length,
            width,
            height,
            outline: Arc::new(vec![
                (0.0, 0.0),
                (length, 0.0),
                (length, width),
                (0.0, width),
            ]),
            luminaires: Arc::default(),
        }
    }

    /// The floor's area (m²).
    pub fn area(&self) -> f64 {
        if self.outline.len() >= 3 {
            AreaPolygon::new(self.outline.as_ref().clone()).area()
        } else {
            0.0
        }
    }
}

/// What was made, and what for.
#[derive(Clone, Default)]
struct Computed {
    /// The emergency luminaire and what it reaches (the spacing search).
    source_key: u64,
    source: Option<Arc<EmSource>>,
    /// The layout and its check.
    result_key: u64,
    result: Option<Arc<EmResult>>,
    /// The floor in the emergency light (only while the plan shows it).
    floor_key: u64,
    floor: Option<Arc<FloorGrid>>,
    /// Count the results and the floors (keys for a host).
    rev: u64,
    floor_rev: u64,
    /// By itself: the luminaire the room was designed with.
    designed_for: usize,
}

/// The settings part.
#[derive(Clone)]
pub struct EmergencyPlanning {
    /// A designer brings the room and its luminaire.
    pub hosted: bool,
    pub s: EmSettings,
    pub site: Option<EmSite>,
    /// The designer's luminaire ("the loaded luminaire", the room's own).
    pub loaded: Option<Arc<Eulumdat>>,
    /// By itself: the link's room.
    params: Option<RoomParams>,
    computed: Computed,
}

impl EmergencyPlanning {
    /// The part of a designer.
    pub fn hosted(settings: EmSettings) -> Self {
        Self {
            hosted: true,
            s: settings,
            site: None,
            loaded: None,
            params: None,
            computed: Computed::default(),
        }
    }

    /// The emergency luminaire and what it reaches at its height.
    pub fn source(&self) -> Option<&Arc<EmSource>> {
        self.computed.source.as_ref()
    }

    /// The layout and its check against the chosen standard.
    pub fn result(&self) -> Option<&Arc<EmResult>> {
        self.computed.result.as_ref()
    }

    /// The floor in the emergency light, while the plan shows it.
    pub fn floor(&self) -> Option<&Arc<FloorGrid>> {
        self.computed.floor.as_ref()
    }

    /// Counts the results made (a host sees that there is another).
    pub fn rev(&self) -> u64 {
        self.computed.rev
    }

    /// Counts the floors made.
    pub fn floor_rev(&self) -> u64 {
        self.computed.floor_rev
    }

    /// The settings as a designer's link has them.
    pub fn link_query(&self) -> Option<String> {
        self.s.link_query()
    }

    /// An emergency luminaire of the layout in work was moved by hand.
    pub fn moved(&mut self, index: usize, x: f64, y: f64) {
        if let Some(result) = &self.computed.result {
            let key = result.move_key.clone();
            self.s.moves.set(&key, index, x, y);
        }
    }

    /// A tap on the designer's plan (room metres). `true`: a tool of the
    /// planning was on and took it.
    pub fn tap(&mut self, x: f64, y: f64) -> bool {
        match &self.site {
            Some(site) => self.s.tap(x, y, site.length, site.width, &site.outline),
            None => self.s.tool != EmTool::Off,
        }
    }

    /// The second tap of a double tap ends the route being drawn.
    pub fn double_tap(&mut self) {
        if self.s.tool == EmTool::Route {
            self.s.finish_route();
        }
    }

    fn compute(&mut self) {
        let c = &mut self.computed;
        let Some(site) = self.site.clone() else {
            if c.source.is_some() || c.result.is_some() || c.floor.is_some() {
                *c = Computed {
                    rev: c.rev + 1,
                    floor_rev: c.floor_rev + 1,
                    designed_for: c.designed_for,
                    ..Computed::default()
                };
            }
            return;
        };
        // the luminaire and its spacing (the search runs only when they
        // change)
        let own = matches!(self.s.luminaire, EmLuminaire::Loaded | EmLuminaire::Room);
        let loaded = self.loaded.as_ref().filter(|_| own);
        let source_key = key_of(&format!(
            "{:?}",
            (
                self.s.enabled,
                self.s.luminaire,
                self.s.flux,
                self.s.pct,
                self.s.height,
                self.s.mf,
                self.s.routes.iter().map(|r| r.width).fold(0.0f64, f64::max),
                self.s.width,
                self.s.end_pct,
                &self.s.standard,
                loaded.map(|l| Arc::as_ptr(l) as usize),
                site.height,
            )
        )) | 1;
        if source_key != c.source_key {
            c.source = source(&self.s, loaded, site.height).map(Arc::new);
            c.source_key = source_key;
        }
        let Some(src) = c.source.clone() else {
            if c.result.is_some() {
                c.result = None;
                c.result_key = 0;
                c.rev += 1;
            }
            if c.floor.is_some() {
                c.floor = None;
                c.floor_key = 0;
                c.floor_rev += 1;
            }
            return;
        };
        // the layout and the check of routes, areas and points
        let room_luminaires = (src.which == EmLuminaire::Room).then_some(&site.luminaires);
        let result_key = key_of(&format!(
            "{:?}",
            (
                source_key,
                &self.s.routes,
                self.s.open_area,
                self.s.open_place,
                &self.s.points,
                self.s.moves.encode(),
                &site.outline,
                room_luminaires,
            )
        )) | 1;
        if result_key != c.result_key {
            c.result = Some(Arc::new(compute(
                &self.s,
                &src,
                &site.outline,
                &site.luminaires,
            )));
            c.result_key = result_key;
            c.rev += 1;
        }
        // the floor in the emergency light
        let floor_key = if self.s.show { result_key } else { 0 };
        if floor_key != c.floor_key {
            c.floor = match (&c.result, self.s.show) {
                (Some(result), true) => Some(Arc::new(floor(result, &site.outline))),
                _ => None,
            };
            c.floor_key = floor_key;
            c.floor_rev += 1;
        }
    }
}

impl Screen for EmergencyPlanning {
    const ROUTE: &'static str = "emergency-planning";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        // by itself: the link's room (the Interior designer's keys), the
        // app's luminaire
        let query: Vec<String> = link.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let params = RoomParams::from_query(&query.join("&"));
        let mut settings = EmSettings::new(standard_for_language(&env.lang, &env.lang));
        settings.take_link(|key| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()));
        let room = params.room();
        let mut site = EmSite::rectangle(room.length, room.width, room.height);
        if let Some(outline) = &room.outline {
            site.outline = Arc::new(outline.clone());
        }
        Self {
            hosted: false,
            s: settings,
            site: Some(site),
            loaded: None,
            params: Some(params),
            computed: Computed::default(),
        }
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            // the app's luminaire, and where it hangs in the link's room
            let luminaire = cx.env.app.read(|app| app.luminaire.clone());
            let of = luminaire
                .as_ref()
                .map_or(0, |l| Arc::as_ptr(&l.ldt) as usize);
            if of != self.computed.designed_for {
                self.computed.designed_for = of;
                self.loaded = luminaire.as_ref().map(|l| l.ldt.clone());
                let positions = match (&luminaire, &self.params) {
                    (Some(l), Some(params)) => {
                        let design = params.compute(&l.ldt, &CuTable::calculate(&l.ldt), false);
                        design.layout.positions()
                    }
                    _ => Vec::new(),
                };
                if let Some(site) = &mut self.site {
                    site.luminaires = Arc::new(positions);
                }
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
        let t = &env.locale.zonal_designer.emergency;
        if !self.hosted {
            ui.screen().title(&t.title);
        }
        ui.section("emergency", format!("🚨 {}", t.title), |ui| {
            ui.hint(&t.intro).id("intro");
            ui.toggle("enable", &t.enable, self.s.enabled)
                .on_change(|m, on, _| m.s.enabled = on);
            if !self.s.enabled {
                return;
            }
            let limits = self.s.limits();
            let source = self.computed.source.as_deref();
            // the standard checked against
            let groups = [
                ("europe", &t.group_europe),
                ("americas", &t.group_americas),
                ("asia", &t.group_asia),
            ];
            let mut standards = Vec::new();
            for (group, title) in groups {
                standards.extend(
                    Limits::all()
                        .into_iter()
                        .filter(|l| l.group() == group)
                        .map(|l| Opt::new(&l.id, t.std_label(&l.id)).group(title)),
                );
            }
            ui.choice("standard", &t.standard, &self.s.standard, standards)
                .hook("emergency-standard")
                .on_change(|m, key, _| m.s.set_standard(key));
            ui.hint(t.std_note(&self.s.standard)).id("std_note");
            if let Some(end) = &limits.end_of_duration {
                // (the labels of these fields name their units)
                ui.number("end_output", &t.end_output, self.s.end_pct)
                    .range(1.0..=100.0)
                    .step(1.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.s.end_pct = v.clamp(1.0, 100.0));
                ui.hint(fill(
                    &t.end_output_hint,
                    &[
                        ("{std}", limits.name.clone()),
                        ("{h}", format!("{}", end.after_h)),
                        ("{avg}", format!("{}", end.avg_min_lx)),
                        ("{min}", format!("{}", end.min_lx)),
                    ],
                ))
                .id("end_output_hint");
            }
            // which luminaire lights in emergency mode
            let loaded_name = self
                .loaded
                .as_ref()
                .map(|l| l.luminaire_name.clone())
                .unwrap_or_default();
            ui.choice(
                "luminaire",
                &t.luminaire,
                self.s.luminaire.key(),
                EmLuminaire::ALL
                    .into_iter()
                    .map(|v| {
                        Opt::new(
                            v.key(),
                            match v {
                                EmLuminaire::DemoRoute => t.lum_demo_route.clone(),
                                EmLuminaire::DemoOpen => t.lum_demo_open.clone(),
                                EmLuminaire::Loaded => {
                                    fill(&t.lum_loaded, &[("{name}", loaded_name.clone())])
                                }
                                EmLuminaire::Room => t.lum_room.clone(),
                            },
                        )
                    })
                    .collect(),
            )
            .on_change(|m, key, _| {
                if let Some(v) = EmLuminaire::from_key(key) {
                    m.s.luminaire = v;
                    m.s.flux = None;
                }
            });
            if self.s.luminaire == EmLuminaire::Room {
                ui.number("pct", &t.pct, self.s.pct)
                    .range(1.0..=100.0)
                    .step(1.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.s.pct = v.clamp(1.0, 100.0));
            } else {
                let flux = source.map_or(self.s.flux.unwrap_or(0.0), |s| s.flux);
                ui.number("flux", &t.flux, flux)
                    .min(0.0)
                    .step(10.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.s.flux = (v > 0.0).then_some(v));
                if let Some(s) = source {
                    ui.hint(fill(
                        &t.flux_auto,
                        &[("{lm}", format!("{:.0}", s.own_flux))],
                    ))
                    .id("flux_auto");
                }
            }
            let height = source.map(|s| s.height).unwrap_or_else(|| {
                self.s
                    .height
                    .or(self.site.as_ref().map(|s| s.height))
                    .unwrap_or(3.0)
            });
            ui.number("height", &t.height, height)
                .range(0.0..=40.0)
                .step(0.1)
                .decimals(2)
                .on_change(|m, v, _| m.s.height = (v > 0.5).then_some(v));
            ui.number("mf", &t.mf, self.s.mf)
                .range(0.3..=1.0)
                .step(0.05)
                .decimals(2)
                .on_change(|m, v, _| m.s.mf = v.clamp(0.3, 1.0));
            if let Some((h, sp)) = source.and_then(|s| s.spacing.as_ref().map(|sp| (s.height, sp)))
            {
                ui.hint(fill(
                    &t.spacing_note,
                    &[
                        ("{h}", format!("{h:.1}")),
                        (
                            "{r}",
                            format!("{:.1}", sp.route_spacing_c0_m.max(sp.route_spacing_c90_m)),
                        ),
                        ("{g}", format!("{:.1}", sp.open_area_grid_m)),
                    ],
                ))
                .id("spacing_note")
                .hook("emergency-spacing");
            }

            // escape routes, drawn on the plan
            ui.heading(&t.routes).id("routes_title");
            ui.list("routes", |ui| {
                for (i, r) in self.s.routes.iter().enumerate() {
                    let length: f64 = r
                        .path
                        .windows(2)
                        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
                        .sum();
                    ui.item(&format!("r{i}"), |ui| {
                        ui.column(|ui| {
                            ui.row(|ui| {
                                ui.label(fill(
                                    &t.route_item,
                                    &[
                                        ("{n}", (i + 1).to_string()),
                                        ("{len}", format!("{length:.1}")),
                                        ("{w}", format!("{:.1}", r.width)),
                                    ],
                                ))
                                .id("name");
                                ui.button("remove", "✕").plain().help(&t.remove).on_press(
                                    move |m, _| {
                                        if i < m.s.routes.len() {
                                            m.s.routes.remove(i);
                                        }
                                    },
                                );
                            });
                            // per place (China …): what the route is decides
                            // its minimum
                            if let Some(places) = &limits.places {
                                ui.choice(
                                    "place",
                                    "",
                                    r.place.key(),
                                    places
                                        .route_places
                                        .iter()
                                        .map(|c| {
                                            Opt::new(
                                                c.key(),
                                                format!(
                                                    "{} · {} lx",
                                                    place_label_in(t, &limits.id, *c),
                                                    places.required(*c)
                                                ),
                                            )
                                        })
                                        .collect(),
                                )
                                .on_change(move |m, key, _| {
                                    if let (Some(c), Some(r)) =
                                        (PlaceCategory::from_key(key), m.s.routes.get_mut(i))
                                    {
                                        r.place = c;
                                    }
                                });
                            }
                        });
                    });
                }
            });
            ui.number("width", &t.width, self.s.width)
                .range(0.5..=20.0)
                .step(0.1)
                .decimals(1)
                .on_change(|m, v, _| m.s.width = v.clamp(0.5, 20.0));
            if self.s.tool == EmTool::Route {
                ui.hint(&t.route_hint).id("route_hint");
                ui.row(|ui| {
                    ui.button("finish", &t.finish)
                        .primary()
                        .on_press(|m, _| m.s.finish_route());
                    ui.button("cancel", &t.cancel).on_press(|m, _| {
                        m.s.wip.clear();
                        m.s.tool = EmTool::Off;
                    });
                });
            } else {
                ui.button("draw", &t.draw_route).on_press(|m, _| {
                    m.s.wip.clear();
                    m.s.tool = EmTool::Route;
                });
            }

            // the room as an open area
            ui.toggle("open_area", &t.open_area, self.s.open_area)
                .on_change(|m, on, _| m.s.open_area = on);
            match &limits.places {
                Some(places) => {
                    ui.choice(
                        "room_place",
                        &t.room_place,
                        self.s.open_place.key(),
                        places
                            .area_places
                            .iter()
                            .map(|c| {
                                Opt::new(
                                    c.key(),
                                    format!(
                                        "{} · {} lx",
                                        place_label_in(t, &limits.id, *c),
                                        places.required(*c)
                                    ),
                                )
                            })
                            .collect(),
                    )
                    .on_change(|m, key, _| {
                        if let Some(c) = PlaceCategory::from_key(key) {
                            m.s.open_place = c;
                        }
                    });
                }
                None => {
                    let area = format!("{:.1}", self.site.as_ref().map_or(0.0, EmSite::area));
                    let above = limits.anti_panic.applies_above_m2;
                    ui.hint(if above > 0.0 {
                        fill(
                            &t.open_area_hint,
                            &[("{a}", area), ("{limit}", format!("{above}"))],
                        )
                    } else {
                        fill(&t.room_floor_hint, &[("{a}", area)])
                    })
                    .id("open_hint");
                }
            }

            // points of emphasis, placed by a tap on the plan
            ui.heading(&t.points).id("points_title");
            let mut kinds = vec![Opt::new("off", "–")];
            kinds.extend(POINT_KINDS.into_iter().map(|k| {
                Opt::new(
                    kind_key(k),
                    format!("{} {}", kind_icon(k), kind_label(t, k)),
                )
            }));
            ui.choice(
                "place",
                &t.place,
                match self.s.tool {
                    EmTool::Point(kind) => kind_key(kind),
                    _ => "off",
                },
                kinds,
            )
            .hook("emergency-place")
            .on_change(|m, key, _| {
                m.s.wip.clear();
                m.s.tool = kind_from_key(key).map_or(EmTool::Off, EmTool::Point);
            });
            if matches!(self.s.tool, EmTool::Point(_)) {
                ui.hint(&t.point_hint).id("point_hint");
                ui.button("done", &t.done)
                    .on_press(|m, _| m.s.tool = EmTool::Off);
            }
            ui.list("points", |ui| {
                for (i, p) in self.s.points.iter().enumerate() {
                    ui.item(&format!("p{i}"), |ui| {
                        ui.row(|ui| {
                            ui.label(format!(
                                "{} {}",
                                kind_icon(p.kind),
                                fill(
                                    &t.point_item,
                                    &[
                                        ("{kind}", kind_label(t, p.kind)),
                                        ("{x}", format!("{:.1}", p.x)),
                                        ("{y}", format!("{:.1}", p.y)),
                                    ],
                                )
                            ))
                            .id("name");
                            ui.button("remove", "✕").plain().help(&t.remove).on_press(
                                move |m, _| {
                                    if i < m.s.points.len() {
                                        m.s.points.remove(i);
                                    }
                                },
                            );
                        });
                    });
                }
            });
        })
        .hook("emergency-planning");
    }
}

/// Which part of the results a host shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// The rows of the chosen standard.
    #[default]
    Checks,
    /// The legend of the floor in the emergency light.
    Legend,
}

/// The results part: what the chosen standard asks for and what the plan
/// reaches; or, under a plan that shows the floor in the emergency light,
/// its legend.
#[derive(Clone, Default)]
pub struct EmergencyResults {
    pub part: Part,
    pub result: Option<Arc<EmResult>>,
    /// The least and the most light on the floor (lx), while the plan
    /// shows it.
    pub floor: Option<(f64, f64)>,
}

impl EmergencyResults {
    /// The legend's picture: the bands of the floor map in their colours.
    fn legend(&self) -> String {
        self.result
            .as_ref()
            .map(|r| floor_legend_svg(&floor_bands(&r.limits)))
            .unwrap_or_default()
    }
}

impl Screen for EmergencyResults {
    const ROUTE: &'static str = "emergency-results";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.zonal_designer.emergency;
        let Some(r) = &self.result else {
            return;
        };
        let limits = &r.limits;
        if self.part == Part::Legend {
            let Some((least, most)) = self.floor else {
                return;
            };
            ui.group("floor", |ui| {
                let width = floor_legend_width(&floor_bands(limits));
                ui.svg("bands", (width, 18.0), key_of(&limits.id), |m, _| {
                    Resource::svg(m.legend())
                })
                .height(18.0);
                let mut text = fill(
                    &t.floor_legend,
                    &[
                        ("{mf}", format!("{:.2}", r.source.mf)),
                        ("{min}", format!("{least:.2}")),
                        ("{max}", format!("{most:.1}")),
                    ],
                );
                if r.source.which != EmLuminaire::Room {
                    text.push(' ');
                    text.push_str(&t.lum_off);
                }
                ui.hint(text).id("range");
            })
            .fact("min", format!("{least:.3}"))
            .fact("max", format!("{most:.3}"))
            .hook("emergency-legend");
            return;
        }
        let report = &r.report;
        let pass = report.pass();
        let checked = r.has_checks();
        ui.group("emergency", |ui| {
            ui.heading(format!("🚨 {} · {}", t.results_title, limits.name))
                .id("title");
            ui.label(if !checked {
                &t.nothing
            } else if pass {
                &t.pass
            } else {
                &t.fail
            })
            .id("verdict")
            .tone(if pass && checked {
                Tone::Good
            } else {
                Tone::Error
            })
            .hook("emergency-verdict");
            ui.hint(format!(
                "{} · {}",
                r.source.name,
                fill(
                    &t.count,
                    &[
                        ("{n}", r.positions.len().to_string()),
                        ("{lm}", format!("{:.0}", r.source.flux)),
                        ("{h}", format!("{:.2}", r.source.height)),
                    ],
                )
            ))
            .id("summary");
            let rows: Vec<Row> = report
                .checks
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let (what, value, required, ok) = check_row(t, report, limits, c);
                    Row::new(
                        format!("c{i}"),
                        vec![
                            what,
                            value,
                            required,
                            ok.map(mark).unwrap_or_default().to_string(),
                        ],
                    )
                    .tone(match ok {
                        Some(false) => Tone::Error,
                        _ => Tone::Normal,
                    })
                })
                .collect();
            let failed = report
                .checks
                .iter()
                .filter(|c| c.pass == Some(false))
                .count();
            ui.table(
                "checks",
                vec![
                    Column::new("what", &t.col_what),
                    Column::new("value", &t.col_value).end(),
                    Column::new("required", &t.col_required),
                    Column::new("ok", ""),
                ],
                rows,
            )
            .fact("standard", &limits.id)
            .fact("luminaires", r.positions.len())
            .fact("checks", report.checks.len())
            .fact("failed", failed)
            .fact("pass", pass && checked)
            .hook("emergency-checks");
            ui.hint(t.std_note(&limits.id)).id("std_note");
            ui.hint(fill(&t.method, &[("{mf}", format!("{:.2}", r.source.mf))]))
                .id("method");
        })
        .hook("emergency-results");
    }
}

#[cfg(test)]
mod tests;
