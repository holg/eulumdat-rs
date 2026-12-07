//! What an interior design is handed on as: its report (Typst), the plan
//! the Light scene shows, an IFC model. The design itself is the zonal
//! method's (`eulumdat::zonal`), with what the planning parts made of it
//! (presence sensors, emergency lighting) and the observer comparison.
//!
//! One description of the design ([`InteriorDesign`]) for every export, so
//! that each shell hands on the same thing.

use eulumdat::diagram::SvgTheme;
use eulumdat::zonal::{LightLossFactor, Reflectances, Room, ZonalResult, ZonalSvg};
use eulumdat::{CuTable, Eulumdat, UnitSystem};
use eulumdat_i18n::UiObserver;
use eulumdat_scene::glam::{Vec2, Vec3};
use eulumdat_scene::scene::{
    EmStandard, LampRole, PlanEmergency, PlanLuminaire, PlanPhotometry, PlanPoint, ScenePlan,
};

use crate::emergency_plan::{self, EmLuminaire, EmResult, EmSettings};
use crate::observer::{interior_typst, InteriorComparison};
use crate::sensor_plan::{self, SensorEnergy, SensorPlan};

/// The presence sensors of a design.
#[derive(Clone, Copy)]
pub struct DesignSensors<'a> {
    pub plan: &'a SensorPlan,
    /// The energy estimate (EN 15193-1).
    pub energy: Option<&'a SensorEnergy>,
    /// The footprints of every motion type are drawn.
    pub show_all: bool,
}

/// The emergency lighting of a design.
#[derive(Clone, Copy)]
pub struct DesignEmergency<'a> {
    /// The layout and its check.
    pub result: &'a EmResult,
    /// The planning's settings: the routes, the points, the view.
    pub settings: &'a EmSettings,
}

/// An interior design as it stands.
#[derive(Clone, Copy)]
pub struct InteriorDesign<'a> {
    /// What the room is ("Open Office").
    pub name: &'a str,
    pub ldt: &'a Eulumdat,
    /// The room, with its outline when it has one.
    pub room: &'a Room,
    pub reflectances: &'a Reflectances,
    pub llf: &'a LightLossFactor,
    pub result: &'a ZonalResult,
    pub cu: &'a CuTable,
    pub units: UnitSystem,
    pub sensors: Option<DesignSensors<'a>>,
    pub emergency: Option<DesignEmergency<'a>>,
    /// The observer comparison for the report, in the user's language.
    pub observer: Option<(&'a InteriorComparison, &'a UiObserver)>,
    /// A spectral weighting at the workplane (asked for from the spectral
    /// weighting).
    pub weighting: Option<&'a crate::workplane_weighting::AtWorkplane>,
}

/// A design with everything it is made of, owned: what a designer gathers
/// when the design is handed on (its state lives in many places).
#[derive(Clone)]
pub struct DesignParts {
    pub name: String,
    pub ldt: Eulumdat,
    pub room: Room,
    pub reflectances: Reflectances,
    pub llf: LightLossFactor,
    pub result: ZonalResult,
    pub cu: CuTable,
    pub units: UnitSystem,
    /// The sensors planned, their energy estimate, every footprint drawn.
    pub sensors: Option<(std::sync::Arc<SensorPlan>, Option<SensorEnergy>, bool)>,
    /// The emergency lighting's check and the planning's settings.
    pub emergency: Option<(std::sync::Arc<EmResult>, EmSettings)>,
    /// The observer comparison (when it is to be in the report) and its
    /// words in the user's language.
    pub observer: Option<(InteriorComparison, UiObserver)>,
    /// A spectral weighting at the workplane (an estimate).
    pub weighting: Option<crate::workplane_weighting::AtWorkplane>,
}

impl DesignParts {
    /// The design, to hand on.
    pub fn design(&self) -> InteriorDesign<'_> {
        InteriorDesign {
            name: &self.name,
            ldt: &self.ldt,
            room: &self.room,
            reflectances: &self.reflectances,
            llf: &self.llf,
            result: &self.result,
            cu: &self.cu,
            units: self.units,
            sensors: self
                .sensors
                .as_ref()
                .map(|(plan, energy, show_all)| DesignSensors {
                    plan,
                    energy: energy.as_ref(),
                    show_all: *show_all,
                }),
            emergency: self
                .emergency
                .as_ref()
                .map(|(result, settings)| DesignEmergency { result, settings }),
            observer: self.observer.as_ref().map(|(c, words)| (c, words)),
            weighting: self.weighting.as_ref(),
        }
    }
}

/// A string inside a Typst string literal.
fn quoted(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// A file name of a room's name ("open_office").
#[cfg(feature = "ifc-export")]
fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

impl InteriorDesign<'_> {
    /// The room's floor outline (the drawn shape, else the rectangle).
    pub fn floor_outline(&self) -> Vec<(f64, f64)> {
        self.room.outline.clone().unwrap_or_else(|| {
            vec![
                (0.0, 0.0),
                (self.room.length, 0.0),
                (self.room.length, self.room.width),
                (0.0, self.room.width),
            ]
        })
    }

    /// The emergency-lighting part of a report: the plan with routes and
    /// luminaires, the floor in emergency mode and the rows of the chosen
    /// standard. Starts with a page break.
    fn emergency_section(&self) -> Option<String> {
        let em = self.emergency?;
        let (room, layout, units) = (self.room, &self.result.layout, self.units);
        let (er, routes) = (em.result, &em.settings.routes);
        let theme = SvgTheme::light();
        let svg = ZonalSvg::room_plan_with_overlay(room, layout, &theme, units, &|ox, oy, s| {
            emergency_plan::overlay(Some(er), routes, &[], ox, oy, s, false)
        });
        // the floor in emergency mode, normal lighting off
        let grid = emergency_plan::floor(er, &self.floor_outline());
        let floor_svg = ZonalSvg::room_plan_styled(
            room,
            layout,
            &theme,
            units,
            &|ox, oy, s| {
                let mut o = emergency_plan::floor_svg(
                    &grid,
                    &emergency_plan::floor_bands(&er.limits),
                    ox,
                    oy,
                    s,
                );
                o.push_str(&emergency_plan::overlay(
                    Some(er),
                    routes,
                    &[],
                    ox,
                    oy,
                    s,
                    false,
                ));
                o
            },
            None,
            er.source.which != EmLuminaire::Room,
        );
        Some(emergency_plan::typst_section(
            er,
            &svg,
            Some((&floor_svg, &grid)),
        ))
    }

    /// The emergency lighting alone as a report (Typst), and the file's
    /// name without its ending (`emergency_lighting_<standard>`).
    pub fn emergency_report(&self) -> Option<(String, String)> {
        let em = self.emergency?;
        let section = self.emergency_section()?;
        Some((
            format!("emergency_lighting_{}", em.result.limits.id),
            emergency_plan::report_typst(em.result, self.room, &section),
        ))
    }

    /// The design's report (Typst; English like its diagrams): room,
    /// cavities, results, plan, section, the point-by-point heatmap when
    /// it was computed, the sensors, the emergency lighting, the observer
    /// comparison, the CU table.
    pub fn report(&self) -> String {
        let (ldt, room, r, units) = (self.ldt, self.room, self.result, self.units);
        let theme = SvgTheme::light();
        let plan_svg = ZonalSvg::room_plan(room, &r.layout, &theme, units);
        let section_svg = ZonalSvg::section_view(room, &r.cavity, &theme, units);
        let cu_svg = ZonalSvg::cu_table_svg(
            self.cu,
            r.cavity.rcr,
            r.cavity.rho_cc_eff,
            self.reflectances.wall,
            &theme,
        );
        let name = if ldt.luminaire_name.is_empty() {
            "Luminaire"
        } else {
            &ldt.luminaire_name
        };

        let mut typ = eulumdat::report_style::Head {
            title: "Interior Lighting Design Report",
            margin: "1.5cm",
            font: Some("Helvetica"),
            ..Default::default()
        }
        .preamble();
        typ.push_str("= Interior Lighting Design Report\n=== Zonal Cavity Method\n\n");
        typ.push_str(&format!("*Luminaire:* {name}\n\n"));
        typ.push_str(&format!(
            "*Lumens:* {:.0} lm  |  *Power:* {:.1} W  |  *DFF:* {:.1}%  |  *S/MH:* {:.2}\n\n",
            ldt.luminous_flux(),
            ldt.wattage(),
            ldt.downward_flux_fraction,
            r.spacing_criterion
        ));

        typ.push_str("== Room Parameters\n\n");
        typ.push_str("#table(\n  columns: 6,\n  align: center,\n");
        typ.push_str(&format!(
            "  [Length], [*{:.1} m*], [Width], [*{:.1} m*], [Height], [*{:.1} m*],\n",
            room.length, room.width, room.height
        ));
        typ.push_str(&format!(
            "  [Workplane], [*{:.2} m*], [Suspension], [*{:.2} m*], [Area], [*{:.1} m#super[2]*],\n)\n\n",
            room.workplane_height,
            room.suspension_length,
            room.area()
        ));
        if let Some(o) = room.outline.as_ref() {
            typ.push_str(&format!(
                "Room outline with {} corners, {:.1} m of walls; length and width are its bounds.\n\n",
                o.len(),
                room.perimeter()
            ));
        }

        typ.push_str("#table(\n  columns: 6,\n  align: center,\n");
        typ.push_str(&format!(
            "  [Ceiling], [*{:.0}%*], [Wall], [*{:.0}%*], [Floor], [*{:.0}%*],\n",
            self.reflectances.ceiling * 100.0,
            self.reflectances.wall * 100.0,
            self.reflectances.floor * 100.0
        ));
        typ.push_str(&format!(
            "  [LLD], [*{:.0}%*], [LDD], [*{:.0}%*], [Total LLF], [*{:.3}*],\n)\n\n",
            self.llf.lld * 100.0,
            self.llf.ldd * 100.0,
            r.llf_total
        ));

        typ.push_str("== Cavity Analysis\n\n");
        typ.push_str("#table(\n  columns: 6,\n  align: center,\n");
        typ.push_str(&format!(
            "  [RCR], [*{:.2}*], [CCR], [*{:.2}*], [FCR], [*{:.2}*],\n",
            r.cavity.rcr, r.cavity.ccr, r.cavity.fcr
        ));
        typ.push_str(&format!(
            "  [ρ#sub[cc,eff]], [*{:.0}%*], [ρ#sub[fc,eff]], [*{:.0}%*], [CU], [*{:.1}%*],\n)\n\n",
            r.cavity.rho_cc_eff * 100.0,
            r.cavity.rho_fc_eff * 100.0,
            r.cu * 100.0
        ));

        typ.push_str("== Results\n\n");
        typ.push_str("#table(\n  columns: 6,\n  align: center,\n");
        let arrangement = if r.layout.is_moved() {
            "moved by hand".to_string()
        } else {
            format!("{}×{}", r.layout.rows, r.layout.cols)
        };
        typ.push_str(&format!(
            "  [Luminaires], [*{} ({})*], [Target], [*{:.0} lux*], [Achieved], [*{:.0} lux*],\n",
            r.layout.count, arrangement, r.target_illuminance, r.achieved_illuminance
        ));
        let spacing_status = if r.layout.is_moved() {
            "grid moved by hand"
        } else if r.layout.spacing_ok {
            "OK"
        } else {
            "EXCEEDS"
        };
        typ.push_str(&format!(
            "  [LPD], [*{:.1} W/m#super[2]*], [S/MH], [*{:.2} × {:.2}*], [Spacing], [*{}*],\n)\n\n",
            r.lpd, r.layout.s_mh_x, r.layout.s_mh_y, spacing_status
        ));

        typ.push_str("== Room Plan\n\n");
        typ.push_str(&format!(
            "#align(center)[#image(bytes(\"{}\"), width: 90%)]\n\n",
            quoted(&plan_svg)
        ));

        typ.push_str("== Cavity Section\n\n");
        typ.push_str(&format!(
            "#align(center)[#image(bytes(\"{}\"), width: 80%)]\n\n",
            quoted(&section_svg)
        ));

        if let Some(ppb) = &r.ppb {
            let heatmap_svg = ZonalSvg::illuminance_view(ppb, room, &theme, units);
            typ.push_str("#pagebreak()\n\n");
            typ.push_str("== Illuminance Heatmap (Point-by-Point)\n\n");
            typ.push_str("#table(\n  columns: 6,\n  align: center,\n");
            typ.push_str(&format!(
                "  [Min], [*{:.0} lux*], [Avg], [*{:.0} lux*], [Max], [*{:.0} lux*],\n",
                ppb.min_lux, ppb.avg_lux, ppb.max_lux
            ));
            typ.push_str(&format!(
                "  [U#sub[0] (min/avg)], [*{:.3}*], [U#sub[d] (min/max)], [*{:.3}*], [], [],\n)\n\n",
                ppb.uniformity_min_avg, ppb.uniformity_min_max
            ));
            typ.push_str(&format!(
                "#align(center)[#image(bytes(\"{}\"), width: 95%)]\n\n",
                quoted(&heatmap_svg)
            ));
        }

        if let Some(sensors) = self.sensors {
            let svg =
                ZonalSvg::room_plan_with_overlay(room, &r.layout, &theme, units, &|ox, oy, s| {
                    sensors.plan.overlay(ox, oy, s, sensors.show_all)
                });
            typ.push_str(&sensor_plan::typst_section(
                sensors.plan,
                sensors.energy,
                &svg,
            ));
        }
        if let Some(section) = self.emergency_section() {
            typ.push_str(&section);
        }
        if let Some((comparison, words)) = self.observer {
            typ.push_str(&interior_typst(comparison, words));
        }
        if let Some(weighting) = self.weighting {
            // (English like the rest of this report)
            let en = eulumdat_i18n::Locale::english();
            typ.push_str(&weighting.typst(&en.ui.weighting, &en.zonal_designer.weighting));
        }

        typ.push_str("#pagebreak()\n\n");
        typ.push_str("== Coefficient of Utilization Table\n\n");
        typ.push_str(&format!(
            "#align(center)[#image(bytes(\"{}\"), width: 100%)]\n\n",
            quoted(&cu_svg)
        ));
        typ
    }

    /// The design as the Light scene shows it: the room with its
    /// reflectances, the luminaires where the layout has them, the
    /// workplane, the sensors, and the emergency lighting (in emergency
    /// mode the normal luminaires go off and the emergency ones light; the
    /// room's own luminaires light at their emergency share).
    pub fn scene_plan(&self) -> ScenePlan {
        let room = self.room;
        let (l, w, h) = (room.length as f32, room.width as f32, room.height as f32);
        let sus = room.suspension_length as f32;
        // luminous face below the ceiling (clear of it when surface mounted)
        let y = (h - sus).min(h - 0.12);
        let em = self.emergency.map(|e| e.result);
        let room_mode = em.is_some_and(|r| r.source.which == EmLuminaire::Room);
        // the scene shows the emergency light with the plan's maintenance
        // factor, like the check
        let mf = em.map_or(1.0, |r| r.report.settings.maintenance_factor);
        let normal_role = match em {
            Some(r) if room_mode => LampRole::Combined {
                emergency: (mf * r.source.flux / r.source.own_flux.max(1e-9)) as f32,
            },
            _ => LampRole::Normal,
        };
        let mut luminaires: Vec<PlanLuminaire> = self
            .result
            .layout
            .positions()
            .into_iter()
            .map(|(x, z)| PlanLuminaire {
                position: Vec3::new(x as f32, y, z as f32),
                rotation_deg: 0.0,
                tilt_deg: 0.0,
                pole: None,
                pendant: sus > 0.02,
                photometry: 0,
                role: normal_role,
            })
            .collect();
        let mut photometries = Vec::new();
        if let Some(r) = em.filter(|_| !room_mode) {
            let ldt = eulumdat::emergency::at_flux(&r.source.ldt, mf * r.source.flux);
            photometries.push(PlanPhotometry {
                name: format!(
                    "{} (emergency, {:.0} lm × MF {mf:.2})",
                    r.source.name, r.source.flux
                ),
                ldt: ldt.to_ldt(),
            });
            // emergency luminaires sit at their mounting height (surface)
            let ey = (r.source.height as f32 - 0.05).min(h - 0.05);
            luminaires.extend(r.positions.iter().map(|&(x, z, rot)| PlanLuminaire {
                position: Vec3::new(x as f32, ey, z as f32),
                rotation_deg: rot as f32,
                tilt_deg: 0.0,
                pole: None,
                pendant: false,
                photometry: 1,
                role: LampRole::Emergency,
            }));
        }
        let outline: Vec<Vec2> = self
            .floor_outline()
            .iter()
            .map(|&(x, y)| Vec2::new(x as f32, y as f32))
            .collect();
        let emergency = self.emergency.map(|e| {
            let (r, planned) = (e.result, e.settings);
            PlanEmergency {
                route_stairs: planned
                    .routes
                    .iter()
                    .map(|rt| rt.place == eulumdat::emergency::PlaceCategory::StairsOrRefuge)
                    .collect(),
                standard: scene_standard(r, planned),
                routes: planned
                    .routes
                    .iter()
                    .map(|rt| {
                        (
                            rt.path
                                .iter()
                                .map(|&(x, y)| Vec2::new(x as f32, y as f32))
                                .collect(),
                            rt.width as f32,
                        )
                    })
                    .collect(),
                open_area: planned.open_area.then(|| outline.clone()),
                points: planned
                    .points
                    .iter()
                    .zip(r.report.points.iter())
                    .map(|(p, res)| PlanPoint {
                        position: Vec2::new(p.x as f32, p.y as f32),
                        height: r.report.settings.emphasis_height_m as f32,
                        facing_deg: p.facing as f32,
                        symbol: emergency_plan::kind_icon(p.kind).to_string(),
                        vertical: res.vertical_lx.is_some(),
                    })
                    .collect(),
            }
        });
        let name = match &room.outline {
            Some(_) => format!("{} {:.1} m²", self.name, room.area()),
            None => format!("{} {l:.1} × {w:.1} m", self.name),
        };
        ScenePlan {
            name,
            indoor: true,
            outline,
            height: h,
            reflectances: [
                self.reflectances.ceiling as f32,
                self.reflectances.wall as f32,
                self.reflectances.floor as f32,
            ],
            plane: room.workplane_height as f32,
            luminaires,
            sensors: self.sensors.map_or(Vec::new(), |s| {
                s.plan
                    .cov
                    .positions
                    .iter()
                    .map(|p| Vec2::new(p.x as f32, p.y as f32))
                    .collect()
            }),
            sensor_height: h,
            note: None,
            photometries,
            emergency_mode: self.emergency.is_some_and(|e| e.settings.show),
            emergency,
            street: false,
            floor: None,
        }
    }

    /// The design as an IFC4 model: the room, the luminaires with their
    /// LDT (emergency luminaires as a second type) and the exits. The
    /// file's name (`open_office.ifc`) and its text.
    #[cfg(feature = "ifc-export")]
    pub fn ifc(&self) -> (String, String) {
        use eulumdat_ifc::export::{room_to_ifc, ExportOptions, ExportPhotometry};
        use eulumdat_ifc::{PlanLuminaire, PlanOpening, RoomPlan};
        let room = self.room;
        let h = room.height;
        let lum_name = {
            let n = self.ldt.luminaire_name.trim();
            if n.is_empty() {
                "Luminaire".to_string()
            } else {
                n.to_string()
            }
        };
        let z = (h - room.suspension_length).max(0.0);
        let mut luminaires: Vec<PlanLuminaire> = self
            .result
            .layout
            .positions()
            .into_iter()
            .map(|(x, y)| PlanLuminaire {
                x,
                y,
                z,
                rotation_deg: 0.0,
                photometry: Some(0),
                name: lum_name.clone(),
                emergency: false,
            })
            .collect();
        let mut photometries = vec![ExportPhotometry {
            name: lum_name,
            ldt: self.ldt.to_ldt(),
        }];
        let em = self.emergency.map(|e| e.result);
        if let Some(r) = em.filter(|r| r.source.which != EmLuminaire::Room) {
            let mf = r.report.settings.maintenance_factor;
            photometries.push(ExportPhotometry {
                name: format!("{} (emergency)", r.source.name),
                ldt: eulumdat::emergency::at_flux(&r.source.ldt, mf * r.source.flux).to_ldt(),
            });
            let ez = r.source.height.min(h);
            luminaires.extend(r.positions.iter().map(|&(x, y, rot)| PlanLuminaire {
                x,
                y,
                z: ez,
                rotation_deg: rot,
                photometry: Some(1),
                name: format!("{} (emergency)", r.source.name),
                emergency: true,
            }));
        }
        let doors: Vec<PlanOpening> = self
            .emergency
            .iter()
            .flat_map(|e| e.settings.points.iter())
            .filter(|p| p.kind == eulumdat::emergency::EmphasisKind::Exit)
            .enumerate()
            .map(|(i, p)| PlanOpening {
                x: p.x,
                y: p.y,
                width: 1.0,
                height: 2.1,
                sill: 0.0,
                fire_exit: true,
                exit: true,
                name: format!("Exit {}", i + 1),
            })
            .collect();
        let plan = RoomPlan {
            name: self.name.to_string(),
            length: room.length,
            width: room.width,
            height: h,
            area: room.area(),
            outline: self.floor_outline(),
            luminaires,
            doors,
            windows: Vec::new(),
            origin: [0.0; 3],
        };
        let ifc = room_to_ifc(
            &plan,
            &photometries,
            &ExportOptions {
                project: self.name.to_string(),
                ..ExportOptions::default()
            },
        );
        (format!("{}.ifc", file_name(self.name)), ifc)
    }
}

/// What the plan's standard requires, for the check in the Light scene.
fn scene_standard(r: &EmResult, planned: &EmSettings) -> EmStandard {
    use eulumdat::emergency::PlaceCategory as P;
    let l = &r.limits;
    let finite = |v: f64| if v.is_finite() { v as f32 } else { 0.0 };
    let rl = l.route_limits(P::EscapeCorridor);
    let al = l.area_limits(planned.open_place);
    EmStandard {
        name: l.name.clone(),
        route_centre_lx: rl.centre_min_lx as f32,
        route_band_lx: rl.band_min_lx as f32,
        route_ratio: finite(rl.max_ratio),
        route_avg_lx: rl.avg_min_lx as f32,
        route_band_share: rl.band_share as f32,
        route_edge_max_m: finite(rl.edge_max_m),
        ratio_over_band: rl.ratio_over_band,
        area_avg_lx: al.avg_min_lx as f32,
        stairs_lx: l.route_limits(P::StairsOrRefuge).band_min_lx as f32,
        area_lx: al.min_lx as f32,
        area_ratio: finite(al.max_ratio),
        area_border_m: al.border_m as f32,
        vertical_lx: if l.checks_emphasis() {
            l.emphasis_min_vertical_lx as f32
        } else {
            0.0
        },
        lux_max: emergency_plan::floor_bands(l)[5] as f32,
    }
}

#[cfg(test)]
mod tests;
