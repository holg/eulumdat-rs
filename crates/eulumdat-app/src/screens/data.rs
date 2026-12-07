//! The luminaire's data: what its file's header says (who made it, its size,
//! its lamps, the direct ratios) and what follows from its light
//! distribution (flux and efficacy, beam, classifications, glare).
//!
//! Every field of the header can be changed; a change is the luminaire's
//! (every other tool shows it). The luminaire is the app's
//! ([`crate::app::AppCtx`]); a host with one of its own brings it with
//! [`LuminaireData::show`] and takes the changed one from the model.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::{
    BugRating, Eulumdat, GldfPhotometricData, IesnaApplicability, LampSet, PhotometricCalculations,
    PhotometricSummary, Symmetry, TypeIndicator, UnitSystem,
};

use crate::ui::{fmt, Cx, Env, LinkPairs, Opt, Screen, Ui};

/// A part of the data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// Who made it, what it is called, how it was measured.
    General,
    /// What follows from the light distribution.
    Summary,
    /// Its size, its luminous area, its optical values.
    Dimensions,
    LampSets,
    DirectRatios,
}

impl Part {
    pub const ALL: [Part; 5] = [
        Part::General,
        Part::Dimensions,
        Part::LampSets,
        Part::DirectRatios,
        Part::Summary,
    ];

    /// Its name in links.
    pub fn id(self) -> &'static str {
        match self {
            Part::General => "general",
            Part::Summary => "summary",
            Part::Dimensions => "dimensions",
            Part::LampSets => "lamps",
            Part::DirectRatios => "direct-ratios",
        }
    }

    pub fn from_id(id: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.id() == id)
    }

    fn title(self, env: &Env) -> String {
        let t = &env.locale;
        match self {
            Part::General => &t.ui.tabs.general,
            Part::Summary => &t.luminaire.summary.title,
            Part::Dimensions => &t.ui.tabs.dimensions,
            Part::LampSets => &t.ui.tabs.lamp_sets,
            Part::DirectRatios => &t.ui.tabs.direct_ratios,
        }
        .clone()
    }
}

/// The room indices the direct ratios stand for.
pub const ROOM_INDICES: [&str; 10] = [
    "0.60", "0.80", "1.00", "1.25", "1.50", "2.00", "2.50", "3.00", "4.00", "5.00",
];

/// The longest text a header line holds (lamp set texts: 40).
const LINE: usize = 80;
const LAMP_LINE: usize = 40;

/// What is computed from the light distribution, as it reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Computed {
    pub luminaire_efficacy: f64,
    pub beam: String,
    pub field: String,
    pub spacing: (f64, f64),
    pub cie_flux_code: String,
    pub photometric_code: String,
    pub cut_off_angle: f64,
    pub ies_type: String,
    /// The IES roadway classes are for outdoor luminaires.
    pub ies_applies: bool,
    pub longitudinal: String,
    pub cutoff: String,
    pub bug: String,
    pub dark_sky_zone: String,
    /// Share of the luminaire's light in 0–30°, 30–60°, 60–90°, 90–180° (%).
    pub zones: [f64; 4],
    /// cd/m² at 65°, 0 when it cannot be said.
    pub luminance: f64,
    /// UGR crosswise (C90) and endwise (C0), room 4H × 8H, 70/50/20.
    pub ugr: Option<(f64, f64)>,
}

impl Computed {
    pub fn of(ldt: &Eulumdat) -> Self {
        let summary = PhotometricSummary::from_eulumdat(ldt);
        let gldf = GldfPhotometricData::from_eulumdat(ldt);
        let class = eulumdat::iesna_classify(ldt);
        let bug = BugRating::from_eulumdat(ldt);
        // 50 % / 10 % of the peak, in the section through the peak
        let angles = |whole: Option<f64>, c0: Option<f64>, c90: Option<f64>| {
            format!(
                "{} ({}) · C0–C180 {} · C90–C270 {}",
                eulumdat::format_angle(whole),
                summary.peak_section.label(),
                eulumdat::format_angle(c0),
                eulumdat::format_angle(c90)
            )
        };
        Self {
            luminaire_efficacy: summary.luminaire_efficacy,
            beam: angles(
                summary.beam_angle,
                summary.sections.c0_c180.beam,
                summary.sections.c90_c270.beam,
            ),
            field: angles(
                summary.field_angle,
                summary.sections.c0_c180.field,
                summary.sections.c90_c270.field,
            ),
            spacing: (summary.spacing_c0, summary.spacing_c90),
            cie_flux_code: summary.cie_flux_codes.to_string(),
            photometric_code: gldf.photometric_code.clone(),
            cut_off_angle: gldf.cut_off_angle,
            ies_type: class.lateral_type.to_string(),
            ies_applies: class.applicability == IesnaApplicability::Applicable,
            longitudinal: class.longitudinal.to_string(),
            cutoff: class.cutoff.to_string(),
            bug: bug.to_string(),
            dark_sky_zone: bug
                .most_restrictive_zone()
                .map(|z| format!("{z} — {}", z.description()))
                .unwrap_or_else(|| "Exceeds LZ4".to_string()),
            zones: [
                summary.zonal_lumens.zone_0_30,
                summary.zonal_lumens.zone_30_60,
                summary.zonal_lumens.zone_60_90,
                summary.zonal_lumens.upward_total(),
            ],
            luminance: gldf.luminaire_luminance,
            ugr: gldf
                .ugr_4h_8h_705020
                .as_ref()
                .map(|ugr| (ugr.crosswise, ugr.endwise)),
        }
    }
}

/// The screen's state.
#[derive(Clone, Default)]
pub struct LuminaireData {
    ldt: Option<Arc<Eulumdat>>,
    /// The luminaire is the host's, not the app's: a change stays in the
    /// model for the host to take.
    pub hosted: bool,
    /// The parts shown (none: all of them, each a section).
    pub parts: Vec<Part>,
    pub units: UnitSystem,
    /// The lamp set shown.
    pub lamp_set: usize,
    /// The summary of the luminaire it was made for.
    computed: Option<(Arc<Eulumdat>, Arc<Computed>)>,
}

impl LuminaireData {
    /// These parts only, without headings of their own (a page of a host
    /// that has its own navigation), on the app's luminaire.
    pub fn page(parts: &[Part]) -> Self {
        Self {
            parts: parts.to_vec(),
            ..Self::default()
        }
    }

    /// A screen whose luminaire the host brings ([`Self::show`]).
    pub fn hosted(parts: &[Part]) -> Self {
        Self {
            hosted: true,
            ..Self::page(parts)
        }
    }

    /// The luminaire to show (a host's; the app's comes by itself).
    pub fn show(&mut self, ldt: Option<Arc<Eulumdat>>) {
        let same = match (&self.ldt, &ldt) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.ldt = ldt;
        }
    }

    pub fn luminaire(&self) -> Option<&Arc<Eulumdat>> {
        self.ldt.as_ref()
    }

    pub fn computed(&self) -> Option<&Computed> {
        self.computed.as_ref().map(|(_, c)| &**c)
    }

    fn shows(&self, part: Part) -> bool {
        self.parts.is_empty() || self.parts.contains(&part)
    }

    /// Change the luminaire: the app's, or the host's in the model.
    fn edit(&mut self, cx: &mut Cx<'_, Self>, change: impl FnOnce(&mut Eulumdat)) {
        if self.hosted {
            if let Some(ldt) = &mut self.ldt {
                let mut changed = (**ldt).clone();
                change(&mut changed);
                if changed != **ldt {
                    *ldt = Arc::new(changed);
                }
            }
        } else {
            cx.env.app.edit_ldt(change);
        }
    }

    /// Show another lamp set (the app's tools look at the same one).
    fn choose_lamp_set(&mut self, cx: &mut Cx<'_, Self>, index: usize) {
        self.lamp_set = index;
        if !self.hosted {
            cx.env.app.update(|app| {
                if let Some(luminaire) = &mut app.luminaire {
                    luminaire.lamp_set = index;
                }
            });
        }
    }
}

/// A header text as the file can hold it.
fn line(text: &str, longest: usize) -> String {
    text.chars().take(longest).collect()
}

impl Screen for LuminaireData {
    const ROUTE: &'static str = "luminaire-data";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let mut data = Self::default();
        for (key, value) in link {
            match key.as_str() {
                // one part alone: `part=dimensions`
                "part" => data.parts = Part::from_id(value).into_iter().collect(),
                // (the lamp set looked at is the app's: every tool shows it)
                "lampset" => {
                    let at = value.parse::<usize>().map_or(0, |n| n.saturating_sub(1));
                    env.app.update(|app| {
                        if let Some(luminaire) = &mut app.luminaire {
                            luminaire.lamp_set =
                                at.min(luminaire.ldt.lamp_sets.len().saturating_sub(1));
                        }
                    });
                }
                _ => {}
            }
        }
        data
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            let (luminaire, units) = cx.env.app.read(|app| (app.luminaire.clone(), app.units));
            self.units = units;
            if let Some(luminaire) = &luminaire {
                self.lamp_set = luminaire.lamp_set;
            }
            self.show(luminaire.map(|l| l.ldt));
        }
        let Some(ldt) = &self.ldt else {
            self.computed = None;
            return;
        };
        // (a lamp set that is gone is none)
        self.lamp_set = self.lamp_set.min(ldt.lamp_sets.len().saturating_sub(1));
        // the summary, once per luminaire and only where it is shown
        if self.shows(Part::Summary) {
            if !self
                .computed
                .as_ref()
                .is_some_and(|(of, _)| Arc::ptr_eq(of, ldt))
            {
                self.computed = Some((ldt.clone(), Arc::new(Computed::of(ldt))));
            }
        } else {
            self.computed = None;
        }
    }

    fn link(&self) -> LinkPairs {
        let mut link = Vec::new();
        if let [part] = self.parts[..] {
            link.push(("part".to_string(), part.id().to_string()));
        }
        if self.lamp_set > 0 {
            link.push(("lampset".to_string(), (self.lamp_set + 1).to_string()));
        }
        link
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        // by itself (all parts): the tool's title, each part a section
        let alone = self.parts.is_empty();
        if alone && !self.hosted {
            ui.screen().title(&t.ui.tabs.info);
        }
        let Some(ldt) = self.ldt.clone() else {
            ui.notice("empty", &t.goniosim.select_luminaire);
            return;
        };
        for part in Part::ALL {
            if !self.shows(part) {
                continue;
            }
            let ldt = ldt.clone();
            let body = move |ui: &mut Ui<'_, Self>| match part {
                Part::General => self.general(ui, &ldt),
                Part::Summary => self.summary(ui, &ldt),
                Part::Dimensions => self.dimensions(ui, &ldt),
                Part::LampSets => self.lamp_sets(ui, &ldt),
                Part::DirectRatios => self.direct_ratios(ui, &ldt),
            };
            if alone {
                // (the long summary is closed until it is asked for)
                let section = ui.section(part.id(), part.title(env), body).collapsible();
                if part == Part::Summary {
                    section.closed();
                }
            } else {
                if part == Part::Summary {
                    ui.heading(part.title(env)).id("summary_title");
                }
                ui.group(part.id(), body);
            }
        }
    }
}

impl LuminaireData {
    fn general(&self, ui: &mut Ui<'_, Self>, ldt: &Eulumdat) {
        let t = ui.locale();
        let info = &t.luminaire.info;
        ui.text("identification", &info.identification, &ldt.identification)
            .on_change(|m, text, cx| {
                let text = line(text, LINE);
                m.edit(cx, |l| l.identification = text);
            });
        ui.grid(240.0, |ui| {
            let types = vec![
                Opt::new("1", &info.type_indicator_1),
                Opt::new("2", &info.type_indicator_2),
                Opt::new("3", &info.type_indicator_3),
            ];
            ui.choice(
                "type",
                &info.type_indicator,
                &ldt.type_indicator.as_int().to_string(),
                types,
            )
            .on_change(|m, key, cx| {
                if let Some(kind) = key
                    .parse()
                    .ok()
                    .and_then(|n| TypeIndicator::from_int(n).ok())
                {
                    m.edit(cx, |l| l.type_indicator = kind);
                }
            });
            let symmetries = vec![
                Opt::new("0", &info.symmetry_0),
                Opt::new("1", &info.symmetry_1),
                Opt::new("2", &info.symmetry_2),
                Opt::new("3", &info.symmetry_3),
                Opt::new("4", &info.symmetry_4),
            ];
            ui.choice(
                "symmetry",
                &info.symmetry,
                &ldt.symmetry.as_int().to_string(),
                symmetries,
            )
            .on_change(|m, key, cx| {
                if let Some(symmetry) = key.parse().ok().and_then(|n| Symmetry::from_int(n).ok()) {
                    m.edit(cx, |l| l.symmetry = symmetry);
                }
            });
        })
        .id("kind");
        // the angle grid is the table's: said here, changed there
        ui.grid(150.0, |ui| {
            ui.value("c_planes", &info.num_c_planes, ldt.num_c_planes.to_string())
                .card();
            ui.value(
                "c_distance",
                &info.c_plane_distance,
                format!("{}°", ui.num(ldt.c_plane_distance, 1)),
            )
            .card();
            ui.value("g_planes", &info.num_g_planes, ldt.num_g_planes.to_string())
                .card();
            ui.value(
                "g_distance",
                &info.g_plane_distance,
                format!("{}°", ui.num(ldt.g_plane_distance, 1)),
            )
            .card();
        })
        .id("grid");
        ui.text(
            "report",
            &info.measurement_report,
            &ldt.measurement_report_number,
        )
        .on_change(|m, text, cx| {
            let text = line(text, LINE);
            m.edit(cx, |l| l.measurement_report_number = text);
        });
        ui.grid(240.0, |ui| {
            ui.text("name", &info.luminaire_name, &ldt.luminaire_name)
                .on_change(|m, text, cx| {
                    let text = line(text, LINE);
                    m.edit(cx, |l| l.luminaire_name = text);
                });
            ui.text("number", &info.luminaire_number, &ldt.luminaire_number)
                .on_change(|m, text, cx| {
                    let text = line(text, LINE);
                    m.edit(cx, |l| l.luminaire_number = text);
                });
            ui.text("file_name", &info.file_name, &ldt.file_name)
                .on_change(|m, text, cx| {
                    let text = line(text, LINE);
                    m.edit(cx, |l| l.file_name = text);
                });
            ui.text("date_user", &info.date_user, &ldt.date_user)
                .on_change(|m, text, cx| {
                    let text = line(text, LINE);
                    m.edit(cx, |l| l.date_user = text);
                });
        })
        .id("names");
    }

    fn dimensions(&self, ui: &mut Ui<'_, Self>, ldt: &Eulumdat) {
        let t = ui.locale();
        let (physical, optical) = (&t.luminaire.physical, &t.luminaire.optical);
        let units = self.units;
        let unit = units.dimension_label();
        // a length of the file (mm) in the user's unit, and back
        let places = usize::from(units == UnitSystem::Imperial);
        let length = move |ui: &mut Ui<'_, Self>,
                           id: &str,
                           label: &str,
                           mm: f64,
                           set: fn(&mut Eulumdat, f64)| {
            ui.number(id, label, units.convert_mm(mm))
                .step(0.1)
                .decimals(places)
                .unit(unit)
                .on_change(move |m, v, cx| {
                    let mm = units.to_mm(v);
                    m.edit(cx, |l| set(l, mm));
                });
        };
        ui.heading(&physical.dimensions).id("size_title");
        ui.grid(170.0, |ui| {
            length(
                ui,
                "length",
                &physical.length_diameter,
                ldt.length,
                |l, v| l.length = v,
            );
            length(ui, "width", &physical.width_b, ldt.width, |l, v| {
                l.width = v
            });
            length(ui, "height", &physical.height_h, ldt.height, |l, v| {
                l.height = v
            });
        })
        .id("size");
        ui.heading(&physical.luminous_area).id("area_title");
        ui.grid(170.0, |ui| {
            length(
                ui,
                "area_length",
                &physical.luminous_length,
                ldt.luminous_area_length,
                |l, v| l.luminous_area_length = v,
            );
            length(
                ui,
                "area_width",
                &physical.luminous_width,
                ldt.luminous_area_width,
                |l, v| l.luminous_area_width = v,
            );
        })
        .id("area");
        // ("… (mm)" is written with its unit: the unit shown is the user's)
        let heights = physical
            .luminous_height_c_planes
            .replace(" (mm)", "")
            .replace("(mm)", "");
        ui.heading(heights.trim()).id("heights_title");
        ui.grid(130.0, |ui| {
            length(ui, "hc0", "HC0", ldt.height_c0, |l, v| l.height_c0 = v);
            length(ui, "hc90", "HC90", ldt.height_c90, |l, v| l.height_c90 = v);
            length(ui, "hc180", "HC180", ldt.height_c180, |l, v| {
                l.height_c180 = v
            });
            length(ui, "hc270", "HC270", ldt.height_c270, |l, v| {
                l.height_c270 = v
            });
        })
        .id("heights");
        ui.heading(&optical.title).id("optical_title");
        let value =
            |ui: &mut Ui<'_, Self>, id: &str, label: &str, v: f64, set: fn(&mut Eulumdat, f64)| {
                ui.number(id, label, v)
                    .step(0.1)
                    .on_change(move |m, v, cx| m.edit(cx, |l| set(l, v)));
            };
        ui.grid(170.0, |ui| {
            value(
                ui,
                "downward",
                &optical.downward_flux_fraction,
                ldt.downward_flux_fraction,
                |l, v| l.downward_flux_fraction = v,
            );
            value(
                ui,
                "lor",
                &optical.light_output_ratio,
                ldt.light_output_ratio,
                |l, v| l.light_output_ratio = v,
            );
            value(
                ui,
                "conversion",
                &optical.conversion_factor,
                ldt.conversion_factor,
                |l, v| l.conversion_factor = v,
            );
            value(ui, "tilt", &optical.tilt_angle, ldt.tilt_angle, |l, v| {
                l.tilt_angle = v
            });
        })
        .id("optical");
    }

    fn lamp_sets(&self, ui: &mut Ui<'_, Self>, ldt: &Eulumdat) {
        let t = ui.locale();
        let l = &t.luminaire.lamp_set;
        let at = self.lamp_set;
        ui.row(|ui| {
            let sets = (0..ldt.lamp_sets.len())
                .map(|i| {
                    Opt::new(
                        i.to_string(),
                        fmt::fill(&l.set_n, &[("{n}", (i + 1).to_string())]),
                    )
                })
                .collect();
            ui.choice("set", "", &at.to_string(), sets)
                .segmented()
                .on_change(|m, key, cx| {
                    if let Ok(index) = key.parse() {
                        m.choose_lamp_set(cx, index);
                    }
                });
            ui.button("add", format!("+ {}", l.title))
                .on_press(|m, cx| {
                    let count = m.ldt.as_ref().map_or(0, |l| l.lamp_sets.len());
                    m.edit(cx, |l| {
                        l.lamp_sets.push(LampSet {
                            num_lamps: 1,
                            lamp_type: "LED".to_string(),
                            total_luminous_flux: 1000.0,
                            color_appearance: "3000K".to_string(),
                            color_rendering_group: "80".to_string(),
                            wattage_with_ballast: 10.0,
                        })
                    });
                    m.choose_lamp_set(cx, count);
                });
        })
        .wrap()
        .id("sets");
        let Some(set) = ldt.lamp_sets.get(at) else {
            return;
        };
        // a change of the lamp set that is shown
        fn lamp(
            m: &mut LuminaireData,
            cx: &mut Cx<'_, LuminaireData>,
            change: impl FnOnce(&mut LampSet),
        ) {
            let at = m.lamp_set;
            m.edit(cx, |l| {
                if let Some(set) = l.lamp_sets.get_mut(at) {
                    change(set);
                }
            });
        }
        ui.grid(170.0, |ui| {
            // (a negative count says: absolute photometry)
            ui.number("count", &l.num_lamps, f64::from(set.num_lamps))
                .step(1.0)
                .decimals(0)
                .on_change(|m, v, cx| lamp(m, cx, |s| s.num_lamps = v.round() as i32));
            ui.number("flux", &l.luminous_flux, set.total_luminous_flux)
                .step(1.0)
                .decimals(usize::from(set.total_luminous_flux.fract() != 0.0))
                .on_change(|m, v, cx| lamp(m, cx, |s| s.total_luminous_flux = v));
            ui.number("wattage", &l.wattage, set.wattage_with_ballast)
                .step(0.1)
                .on_change(|m, v, cx| lamp(m, cx, |s| s.wattage_with_ballast = v));
        })
        .id("numbers");
        ui.text("lamp_type", &l.lamp_type, &set.lamp_type)
            .on_change(|m, text, cx| {
                let text = line(text, LAMP_LINE);
                lamp(m, cx, |s| s.lamp_type = text);
            });
        ui.grid(240.0, |ui| {
            ui.text("colour", &l.color_appearance, &set.color_appearance)
                .on_change(|m, text, cx| {
                    let text = line(text, LAMP_LINE);
                    lamp(m, cx, |s| s.color_appearance = text);
                });
            ui.text("rendering", &l.color_rendering, &set.color_rendering_group)
                .on_change(|m, text, cx| {
                    let text = line(text, LAMP_LINE);
                    lamp(m, cx, |s| s.color_rendering_group = text);
                });
        })
        .id("colours");
        if ldt.lamp_sets.len() > 1 {
            ui.button("remove", &l.remove)
                .confirm(format!("{}?", l.remove))
                .on_press(|m, cx| {
                    let at = m.lamp_set;
                    m.edit(cx, |l| {
                        if l.lamp_sets.len() > 1 && at < l.lamp_sets.len() {
                            l.lamp_sets.remove(at);
                        }
                    });
                    m.choose_lamp_set(cx, at.saturating_sub(1));
                });
        }
    }

    fn direct_ratios(&self, ui: &mut Ui<'_, Self>, ldt: &Eulumdat) {
        let t = ui.locale();
        let d = &t.luminaire.direct_ratios;
        ui.hint(&d.description).id("about");
        ui.grid(110.0, |ui| {
            for (i, k) in ROOM_INDICES.iter().enumerate() {
                let value = ldt.direct_ratios.get(i).copied().unwrap_or(0.0);
                ui.number(&format!("k{i}"), format!("k = {k}"), value)
                    .range(0.0..=1.0)
                    .step(0.001)
                    .on_change(move |m, v, cx| {
                        m.edit(cx, |l| {
                            if let Some(ratio) = l.direct_ratios.get_mut(i) {
                                *ratio = v;
                            }
                        })
                    });
            }
        })
        .id("ratios");
        ui.button("calculate", &d.calculate).on_press(|m, cx| {
            m.edit(cx, |l| {
                let ratios = PhotometricCalculations::calculate_direct_ratios(l, "1.00");
                for (ratio, new) in l.direct_ratios.iter_mut().zip(ratios) {
                    *ratio = new;
                }
            })
        });
    }

    fn summary(&self, ui: &mut Ui<'_, Self>, ldt: &Eulumdat) {
        let env = ui.env();
        let t = ui.locale();
        let (s, p) = (&t.luminaire.summary, &t.luminaire.photometric);
        let Some(c) = self.computed() else {
            return;
        };
        let amount = |v: f64, places: usize, unit: &str| {
            format!("{} {unit}", fmt::number(v, places, env.decimal_comma))
        };
        let percent = |v: f64| format!("{} %", fmt::number(v, 1, env.decimal_comma));
        ui.hint(&s.description).id("about");
        ui.grid(170.0, |ui| {
            ui.value(
                "flux",
                &p.total_lamp_flux,
                amount(ldt.luminous_flux(), 0, "lm"),
            )
            .card();
            ui.value("power", &p.total_wattage, amount(ldt.wattage(), 1, "W"))
                .card();
            ui.value(
                "lamp_efficacy",
                &p.lamp_efficacy,
                amount(ldt.luminous_efficacy(), 1, "lm/W"),
            )
            .card();
            ui.value(
                "efficacy",
                &p.luminaire_efficacy,
                amount(c.luminaire_efficacy, 1, "lm/W"),
            )
            .card();
            ui.value("lor", &p.lor, percent(ldt.light_output_ratio))
                .card();
            ui.value(
                "dlor_ulor",
                "DLOR / ULOR",
                format!(
                    "{} / {}",
                    percent(ldt.downward_flux_fraction),
                    percent(100.0 - ldt.downward_flux_fraction)
                ),
            )
            .card();
        })
        .id("flux_cards");

        ui.heading(&s.beam_characteristics).id("beam_title");
        ui.value(
            "peak",
            &p.max_intensity,
            amount(ldt.max_intensity(), 1, "cd/klm"),
        );
        ui.value("beam", &p.beam_angle_50, &c.beam);
        ui.value("field", &p.field_angle_10, &c.field);
        ui.value(
            "spacing",
            &p.spacing_criterion,
            format!("{} × {}", ui.num(c.spacing.0, 2), ui.num(c.spacing.1, 2)),
        );

        ui.heading(&p.cie_class).id("cie_title");
        ui.value("cie_flux_code", "CIE Flux Code", &c.cie_flux_code);
        ui.value("photometric_code", &p.photometric_code, &c.photometric_code);
        ui.value(
            "cut_off",
            &p.cutoff_angle,
            format!("{}°", ui.num(c.cut_off_angle, 1)),
        );

        ui.heading("IES Distribution").id("ies_title");
        ui.grid(170.0, |ui| {
            let kind = ui.value("ies_type", "IES Type", &c.ies_type).card();
            if !c.ies_applies {
                kind.detail("(indoor)");
            }
            ui.value("longitudinal", "Longitudinal", &c.longitudinal)
                .card();
            ui.value("cutoff", "Cutoff", &c.cutoff).card();
            ui.value("bug", "BUG Rating", &c.bug).card();
        })
        .id("ies_cards");
        ui.value("dark_sky", "Dark-Sky Zone", &c.dark_sky_zone);

        ui.heading(&s.zonal_lumens).id("zones_title");
        ui.grid(130.0, |ui| {
            for (id, label, share) in [
                ("zone_0_30", "0–30°", c.zones[0]),
                ("zone_30_60", "30–60°", c.zones[1]),
                ("zone_60_90", "60–90°", c.zones[2]),
                ("zone_90_180", "90–180°", c.zones[3]),
            ] {
                ui.value(id, label, percent(share)).card();
            }
        })
        .id("zone_cards");

        ui.heading(&s.glare_assessment).id("glare_title");
        let none = "N/A".to_string();
        ui.grid(170.0, |ui| {
            ui.value(
                "luminance",
                &s.luminaire_luminance,
                if c.luminance > 0.0 {
                    amount(c.luminance, 0, "cd/m²")
                } else {
                    none.clone()
                },
            )
            .card();
            let ugr =
                |v: Option<f64>| v.map_or(none.clone(), |v| fmt::number(v, 1, env.decimal_comma));
            ui.value("ugr_cross", "UGR Crosswise (C90)", ugr(c.ugr.map(|u| u.0)))
                .card();
            ui.value("ugr_end", "UGR Endwise (C0)", ugr(c.ugr.map(|u| u.1)))
                .card();
            ui.value("room", &s.room_config, "4H × 8H, 70/50/20").card();
        })
        .id("glare_cards");
    }
}

#[cfg(test)]
mod tests;
