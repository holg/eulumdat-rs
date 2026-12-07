//! PPFD under a grow light: the photon flux density on the canopy at
//! mounting distances up to a height the user sets, with the luminaire's
//! photon flux, efficacy and beam.
//!
//! The estimate and its picture are the core's
//! (`eulumdat::atla::greenhouse::GreenhouseDiagram`); the document is the
//! app's luminaire's ([`crate::app::AppCtx`]) or a host's ([`Ppfd::show`]).

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::atla::greenhouse::{GreenhouseDiagram, GreenhouseLabels, GreenhouseTheme};
use eulumdat::atla::LuminaireOpticalData;
use eulumdat::UnitSystem;

use crate::ui::{fmt, key_of, Column, Cx, Effect, Env, LinkPairs, Resource, Row, Screen, Ui};

/// The picture's size as it is made.
const SIZE: (f64, f64) = (600.0, 450.0);
/// The height the distances go up to at first (m), and its bounds.
const HEIGHT: f64 = 2.0;
const HEIGHTS: (f64, f64) = (0.5, 6.0);

/// The diagram's own words in the user's language.
fn labels(env: &Env) -> GreenhouseLabels {
    match env.lang.as_str() {
        "de" => GreenhouseLabels::german(),
        "zh" => GreenhouseLabels::chinese(),
        "fr" => GreenhouseLabels::french(),
        "it" => GreenhouseLabels::italian(),
        "ru" => GreenhouseLabels::russian(),
        "es" => GreenhouseLabels::spanish(),
        "pt-BR" => GreenhouseLabels::portuguese_brazil(),
        _ => GreenhouseLabels::default(),
    }
}

/// What the tool shows, in a line ("Greenhouse PPFD at Distance").
pub fn about(env: &Env) -> String {
    env.locale.ui.app_bar.ppfd_tip.clone()
}

/// The screen's state.
#[derive(Clone)]
pub struct Ppfd {
    doc: Option<Arc<LuminaireOpticalData>>,
    /// Counts the documents shown (the picture's key).
    shown: u64,
    /// The document is the host's, not the app's.
    pub hosted: bool,
    /// A page of a host with its own menus: no file button (the host
    /// saves the picture), the view's name as a heading.
    pub page: bool,
    pub units: UnitSystem,
    /// The greatest mounting distance looked at (m).
    pub max_height: f64,
}

impl Default for Ppfd {
    fn default() -> Self {
        Self {
            doc: None,
            shown: 0,
            hosted: false,
            page: false,
            units: UnitSystem::default(),
            max_height: HEIGHT,
        }
    }
}

impl Ppfd {
    /// A page of a host (its menus save the picture), on the app's
    /// luminaire.
    pub fn page() -> Self {
        Self {
            page: true,
            ..Self::default()
        }
    }

    /// A screen whose document the host brings ([`Self::show`]).
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// The document to show (a host's; the app's comes by itself).
    pub fn show(&mut self, doc: Option<Arc<LuminaireOpticalData>>) {
        let same = match (&self.doc, &doc) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.doc = doc;
            self.shown += 1;
        }
    }

    pub fn document(&self) -> Option<&Arc<LuminaireOpticalData>> {
        self.doc.as_ref()
    }

    /// The estimate for the document shown.
    pub fn diagram(&self) -> Option<GreenhouseDiagram> {
        self.doc
            .as_deref()
            .map(|doc| GreenhouseDiagram::from_atla_with_height(doc, self.max_height))
    }

    /// The picture, light or dark.
    fn svg(&self, env: &Env, dark: bool) -> String {
        let Some(diagram) = self.diagram() else {
            return String::new();
        };
        let theme = if dark {
            GreenhouseTheme::dark()
        } else {
            GreenhouseTheme::light()
        };
        diagram.to_svg_with_labels(SIZE.0, SIZE.1, &theme, &labels(env))
    }

    /// The saved picture's file name.
    pub const FILE: &'static str = "greenhouse_ppfd.svg";

    /// Its name (a tab, a menu).
    pub fn title(locale: &eulumdat_i18n::Locale) -> String {
        locale.ui.tabs.greenhouse.clone()
    }
}

impl Screen for Ppfd {
    const ROUTE: &'static str = "ppfd";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let mut ppfd = Self::default();
        for (key, value) in link {
            if key == "maxheight" {
                if let Some(v) = value.parse::<f64>().ok().filter(|v| v.is_finite()) {
                    ppfd.max_height = v.clamp(HEIGHTS.0, HEIGHTS.1);
                }
            }
        }
        ppfd
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            let (luminaire, units) = cx.env.app.read(|app| (app.luminaire.clone(), app.units));
            self.units = units;
            self.show(luminaire.map(|l| l.doc));
        }
    }

    fn link(&self) -> LinkPairs {
        if self.max_height == HEIGHT {
            Vec::new()
        } else {
            vec![("maxheight".to_string(), format!("{}", self.max_height))]
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        if !self.hosted && !self.page {
            ui.screen().title(&t.ui.diagram.title_greenhouse);
        }
        let Some(diagram) = self.diagram() else {
            ui.notice("empty", &t.goniosim.select_luminaire);
            return;
        };
        if self.page {
            ui.heading(&t.ui.diagram.title_greenhouse).id("heading");
        }
        let units = self.units;
        let (lo, hi, step) = match units {
            UnitSystem::Metric => (HEIGHTS.0, HEIGHTS.1, 0.5),
            UnitSystem::Imperial => (2.0, 20.0, 1.0),
        };
        ui.row(|ui| {
            ui.slider(
                "max_height",
                &t.diagram.greenhouse.max_height,
                units.convert_meters(self.max_height),
                lo..=hi,
            )
            .step(step)
            .unit(units.distance_label())
            .live()
            .on_change(move |m, v, _| {
                m.max_height = units.to_meters(v).clamp(HEIGHTS.0, HEIGHTS.1 + 0.1)
            });
            if !self.page {
                ui.button("save", &t.ui.file.export_svg).on_press(|_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: Self::FILE.into(),
                        mime: "image/svg+xml".into(),
                        resource: "file".into(),
                    })
                });
            }
        })
        .wrap()
        .id("bar");

        let key = key_of(&(self.shown, self.max_height.to_bits(), env.dark, &env.lang));
        ui.svg("diagram", SIZE, key, |m, env| {
            Resource::svg(m.svg(env, env.dark))
        })
        .wheel_zoom()
        .height(if self.page { 600.0 } else { 520.0 })
        .alt(&labels(env).title)
        .fact("ppf", format!("{:.0}", diagram.ppf));
        // the same picture as a file: on white, whatever the screen wears
        ui.resource("file", key, |m, env| Resource::svg(m.svg(env, false)));

        // ---- the numbers of the picture, to read and to copy
        let l = labels(env);
        let number = |v: f64, places: usize| fmt::number(v, places, env.decimal_comma);
        ui.grid(150.0, |ui| {
            ui.value("ppf", &l.ppf, format!("{} µmol/s", number(diagram.ppf, 0)))
                .card();
            ui.value(
                "efficacy",
                &l.efficacy,
                format!("{} µmol/J", number(diagram.efficacy, 2)),
            )
            .card();
            ui.value("power", &l.power, format!("{} W", number(diagram.watts, 0)))
                .card();
            ui.value(
                "beam",
                &l.beam,
                format!("{}°", number(diagram.beam_angle, 0)),
            )
            .card();
        })
        .id("cards");
        let length = units.distance_label();
        ui.table(
            "levels",
            vec![
                Column::new(
                    "distance",
                    format!("{} ({length})", t.diagram.cone.mounting_height),
                )
                .end(),
                Column::new("ppfd", format!("PPFD ({})", l.unit)).end(),
                Column::new(
                    "coverage",
                    format!("{} ({length})", t.diagram.cone.beam_diameter),
                )
                .end(),
            ],
            diagram
                .ppfd_levels
                .iter()
                .enumerate()
                .map(|(i, level)| {
                    Row::new(
                        format!("d{i}"),
                        vec![
                            number(units.convert_meters(level.distance_m), 2),
                            number(level.ppfd, 0),
                            number(units.convert_meters(level.coverage_m), 2),
                        ],
                    )
                })
                .collect(),
        );
    }
}

#[cfg(test)]
mod tests;
