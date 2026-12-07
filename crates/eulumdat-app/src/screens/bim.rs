//! The luminaire's BIM parameters (ANSI/IES TM-32-24), as its document
//! carries them: listed by group, saved as a table (CSV) or a report (text).
//!
//! The parameters are the core's (`eulumdat::atla::BimParameters`); the
//! document is the app's luminaire's ([`crate::app::AppCtx`]) or a host's
//! ([`Bim::show`]).

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::atla::{BimParameters, LuminaireOpticalData};

use crate::ui::{key_of, Column, Cx, Effect, Env, LinkPairs, Resource, Row, Screen, Tone, Ui};

/// Whether a document has enough BIM data to speak of (three parameters:
/// maker, name and flux are in nearly every file).
pub fn has_bim_data(doc: &LuminaireOpticalData) -> bool {
    BimParameters::from_atla(doc).populated_count() >= 3
}

/// What a document's BIM parameters come to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub count: usize,
    pub summary: String,
    /// The groups in the standard's order: name, then name / value rows.
    pub groups: Vec<(String, Vec<(String, String)>)>,
    pub csv: String,
    pub report: String,
}

impl Found {
    pub fn of(doc: &LuminaireOpticalData) -> Self {
        let params = BimParameters::from_atla(doc);
        let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for (group, key, value, unit) in params.to_table_rows() {
            if groups.last().is_none_or(|(name, _)| name != group) {
                groups.push((group.to_string(), Vec::new()));
            }
            let value = if unit.is_empty() {
                value
            } else {
                format!("{value} {unit}")
            };
            if let Some((_, rows)) = groups.last_mut() {
                rows.push((key.to_string(), value));
            }
        }
        Self {
            count: params.populated_count(),
            summary: params.summary(),
            groups,
            csv: params.to_csv(),
            report: params.to_text_report(),
        }
    }

    /// Enough to show ([`has_bim_data`]).
    pub fn any(&self) -> bool {
        self.count >= 3
    }
}

/// The screen's state.
#[derive(Clone, Default)]
pub struct Bim {
    doc: Option<Arc<LuminaireOpticalData>>,
    /// The document is the host's, not the app's.
    pub hosted: bool,
    /// The app around it has templates with BIM data to point to.
    pub templates: bool,
    /// The parameters of the document they were read from.
    found: Option<(Arc<LuminaireOpticalData>, Arc<Found>)>,
    /// Counts the documents shown (the saved files' key).
    shown: u64,
}

impl Bim {
    /// A screen whose document the host brings ([`Self::show`]).
    pub fn hosted() -> Self {
        Self {
            hosted: true,
            ..Self::default()
        }
    }

    /// In an app that offers templates with BIM data: without data, the
    /// screen points to them.
    pub fn with_templates(mut self) -> Self {
        self.templates = true;
        self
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

    pub fn found(&self) -> Option<&Found> {
        self.found.as_ref().map(|(_, f)| &**f)
    }
}

/// A group's name as an id (`"Electrical Data"` → `electrical-data`).
fn slug(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.ends_with('-') {
            id.push('-');
        }
    }
    id.trim_matches('-').to_string()
}

impl Screen for Bim {
    const ROUTE: &'static str = "bim";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        if !self.hosted {
            self.show(cx.env.app.luminaire().map(|l| l.doc));
        }
        // read once per document
        match &self.doc {
            Some(doc) => {
                if !self
                    .found
                    .as_ref()
                    .is_some_and(|(of, _)| Arc::ptr_eq(of, doc))
                {
                    self.found = Some((doc.clone(), Arc::new(Found::of(doc))));
                }
            }
            None => self.found = None,
        }
    }

    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let t = ui.locale();
        let b = &t.ui.bim;
        if !self.hosted {
            ui.screen().title(&b.title);
        }
        let Some(found) = self.found() else {
            ui.notice("empty", &t.goniosim.select_luminaire);
            return;
        };
        if !found.any() {
            ui.notice("none", &b.no_data_text)
                .title(&b.no_data_title)
                .tone(Tone::Muted);
            if self.templates {
                ui.hint(&b.template_hint).id("templates");
            }
            return;
        }
        if !found.summary.is_empty() {
            ui.label(&found.summary).id("summary");
        }
        for (name, rows) in &found.groups {
            ui.section(&slug(name), name, |ui| {
                ui.table(
                    "rows",
                    vec![Column::new("name", ""), Column::new("value", "")],
                    rows.iter()
                        .enumerate()
                        .map(|(i, (key, value))| {
                            Row::new(format!("r{i}"), vec![key.clone(), value.clone()])
                        })
                        .collect(),
                );
            });
        }
        // the same as files: a table for a spreadsheet, a report to read
        let key = key_of(&self.shown);
        let csv = ui.resource("csv", key, |m, _| Resource::Text {
            mime: "text/csv".into(),
            text: m.found().map(|f| f.csv.clone()).unwrap_or_default(),
        });
        let report = ui.resource("report", key, |m, _| {
            Resource::text(m.found().map(|f| f.report.clone()).unwrap_or_default())
        });
        ui.row(|ui| {
            let id = csv.id.clone();
            ui.button("save_csv", &b.export_csv).on_press(move |_, cx| {
                cx.effect(Effect::SaveFile {
                    name: "bim_parameters.csv".into(),
                    mime: "text/csv".into(),
                    resource: id.clone(),
                })
            });
            let id = report.id.clone();
            ui.button("save_report", &b.export_report)
                .on_press(move |_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: "bim_parameters.txt".into(),
                        mime: "text/plain".into(),
                        resource: id.clone(),
                    })
                });
        })
        .wrap()
        .id("save")
        .fact("parameters", found.count.to_string());
        ui.hint(&b.info_text).id("about");
    }
}

#[cfg(test)]
mod tests;
