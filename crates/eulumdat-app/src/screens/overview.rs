//! The workbench's overview (the web's start page, its dashboard): what to
//! do with the luminaire in work, the luminaires at hand in a table with
//! their key values (pick one and it is every tool's), its diagrams, the
//! sensors at hand, and every tool of the app as a card.
//!
//! The luminaires are the project's in use; the Demo project's are the
//! app's samples (and the last file opened where the shell keeps no
//! projects).

use std::sync::{Arc, OnceLock};

use eulumdat::bug_rating::BugRating;
use eulumdat::{Eulumdat, PhotometricSummary};

use crate::app::Luminaire;
use crate::screens::app_bar::{display_name, report_typst};
use crate::screens::catalog::{catalog, Group};
use crate::screens::diagrams::{Diagrams, View};
use crate::screens::luminaire::sample;
use crate::screens::sensors::add_demo_sensors;
use crate::sensors::demo_sensors;
use crate::ui::{fill, fmt, Column, Cx, Effect, Env, LinkPairs, Resource, Row, Screen, Tone, Ui};

/// The diagrams of the luminaire in work (the web's start page shows the
/// same).
pub const VIEWS: [View; 5] = [
    View::Polar,
    View::Cartesian,
    View::IsoView,
    View::Isolux,
    View::Bug,
];

/// The report's Typst source.
const REPORT_TYPST: &str = "report_typst";

/// A luminaire's row: what the table shows and what it sorts by.
#[derive(Clone, Debug)]
pub struct LuminaireRow {
    /// `sample:<id>` or `file`.
    pub key: String,
    pub name: String,
    pub cct: String,
    pub cri: String,
    pub bug: String,
    pub power_w: f64,
    pub flux_lm: f64,
    pub lor_pct: f64,
    /// Half the peak, through the peak (none for an up-light).
    pub beam_deg: Option<f64>,
}

impl LuminaireRow {
    pub fn of(key: &str, ldt: &Eulumdat) -> Self {
        let name = [
            ldt.luminaire_name.trim(),
            ldt.identification.trim(),
            ldt.luminaire_number.trim(),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_default()
        .to_string();
        let bug = BugRating::from_eulumdat(ldt);
        let lamp = ldt.lamp_sets.first();
        Self {
            key: key.to_string(),
            name,
            cct: lamp
                .map(|l| l.color_appearance.trim().to_string())
                .unwrap_or_default(),
            cri: lamp
                .map(|l| l.color_rendering_group.trim().to_string())
                .unwrap_or_default(),
            bug: format!("B{} U{} G{}", bug.b, bug.u, bug.g),
            power_w: ldt.wattage(),
            flux_lm: ldt.luminous_flux(),
            lor_pct: ldt.light_output_ratio,
            beam_deg: PhotometricSummary::from_eulumdat(ldt).beam_angle,
        }
    }

    /// The table's cells (numbers in the user's way of writing them).
    fn cells(&self, env: &Env) -> Vec<String> {
        let n = |v: f64, digits: usize| fmt::number(v, digits, env.decimal_comma);
        vec![
            self.name.clone(),
            self.cct.clone(),
            format!("{} W", n(self.power_w, 0)),
            format!("{} lm", n(self.flux_lm, 0)),
            format!("{} %", n(self.lor_pct, 0)),
            self.bug.clone(),
            self.cri.clone(),
            self.beam_deg
                .map_or_else(|| "–".to_string(), |a| format!("{}°", n(a, 0))),
        ]
    }
}

/// The samples' rows (made once: they do not change).
fn sample_rows() -> &'static [LuminaireRow] {
    static ROWS: OnceLock<Vec<LuminaireRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        crate::demo::samples()
            .iter()
            .filter_map(|s| {
                let l = s.luminaire()?;
                let mut row = LuminaireRow::of(&format!("sample:{}", s.id), &l.ldt);
                // (a file without a name: the Demo's title for it)
                if row.name.is_empty() {
                    row.name = s.title.to_string();
                }
                Some(row)
            })
            .collect()
    })
}

/// The sample a luminaire is (by the file it was made from).
fn sample_of(l: &Luminaire) -> Option<&'static str> {
    crate::demo::of_file(&l.name).map(|s| s.id)
}

/// The overview's state.
#[derive(Clone)]
pub struct Overview {
    /// The diagrams of the luminaire in work, as parts.
    cards: Vec<Diagrams>,
    luminaire: Option<Luminaire>,
    /// The last file opened that is no sample (the table keeps it while a
    /// sample is looked at).
    opened: Option<Luminaire>,
    opened_row: Option<LuminaireRow>,
    /// The project in use (not the Demo): its luminaires' rows, the item
    /// open, and what they were made of (project id, last change).
    project_rows: Option<Vec<LuminaireRow>>,
    project_active: Option<String>,
    project_key: (String, u64),
    sensors: Vec<String>,
    sort: String,
    descending: bool,
    report_busy: bool,
}

impl Default for Overview {
    fn default() -> Self {
        Self {
            cards: VIEWS.iter().map(|v| Diagrams::card(*v)).collect(),
            luminaire: None,
            opened: None,
            opened_row: None,
            project_rows: None,
            project_active: None,
            project_key: (String::new(), 0),
            sensors: Vec::new(),
            sort: String::new(),
            descending: false,
            report_busy: false,
        }
    }
}

impl Overview {
    /// The table's rows in the order asked for.
    pub fn rows(&self) -> Vec<LuminaireRow> {
        let mut rows: Vec<LuminaireRow> = match &self.project_rows {
            Some(rows) => rows.clone(),
            None => {
                let mut rows: Vec<LuminaireRow> = self.opened_row.iter().cloned().collect();
                rows.extend(sample_rows().iter().cloned());
                rows
            }
        };
        let by = |r: &LuminaireRow| -> f64 {
            match self.sort.as_str() {
                "power" => r.power_w,
                "lumens" => r.flux_lm,
                "lor" => r.lor_pct,
                "beam" => r.beam_deg.unwrap_or(f64::INFINITY),
                _ => 0.0,
            }
        };
        match self.sort.as_str() {
            "" => {}
            "name" | "cct" | "cri" | "bug" => {
                let text = |r: &LuminaireRow| match self.sort.as_str() {
                    "name" => r.name.to_lowercase(),
                    "cct" => r.cct.clone(),
                    "cri" => r.cri.clone(),
                    _ => r.bug.clone(),
                };
                rows.sort_by_key(text);
                if self.descending {
                    rows.reverse();
                }
            }
            _ => {
                rows.sort_by(|a, b| by(a).total_cmp(&by(b)));
                if self.descending {
                    rows.reverse();
                }
            }
        }
        rows
    }

    /// The key of the row that is the luminaire in work.
    fn selected(&self) -> Option<String> {
        if self.project_rows.is_some() {
            return self.project_active.as_ref().map(|id| format!("item:{id}"));
        }
        let l = self.luminaire.as_ref()?;
        Some(match sample_of(l) {
            Some(id) => format!("sample:{id}"),
            None => "file".to_string(),
        })
    }

    /// A row picked: its luminaire is every tool's.
    fn pick(&mut self, key: &str, cx: &mut Cx<'_, Self>) {
        if let Some(item) = key.strip_prefix("item:") {
            let _ = cx.env.app.open_item(item);
            return;
        }
        let chosen = if key == "file" {
            self.opened.clone()
        } else {
            key.strip_prefix("sample:").and_then(sample)
        };
        if let Some(l) = chosen {
            cx.env.app.set_luminaire(l);
        }
    }

    fn go(route: &str, cx: &mut Cx<'_, Self>) {
        cx.effect(Effect::Navigate {
            route: route.to_string(),
            link: Vec::new(),
        });
    }
}

impl Screen for Overview {
    const ROUTE: &'static str = "overview";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        let (luminaire, sensors, units) = cx.env.app.read(|a| {
            (
                a.luminaire.clone(),
                a.sensors.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
                a.units,
            )
        });
        // a file of the user's own stays in the table while samples are looked at
        if let Some(l) = luminaire.as_ref().filter(|l| sample_of(l).is_none()) {
            let same = self
                .opened
                .as_ref()
                .is_some_and(|o| Arc::ptr_eq(&o.ldt, &l.ldt));
            if !same {
                self.opened_row = Some(LuminaireRow::of("file", &l.ldt));
                self.opened = Some(l.clone());
            }
        }
        // the project in use: its luminaires (made again when it changed)
        let project = cx.env.app.read(|a| {
            a.projects
                .current()
                .map(|p| ((p.id.clone(), p.modified_at.to_bits()), p.clone()))
        });
        match project {
            Some((key, p)) => {
                if self.project_rows.is_none() || self.project_key != key {
                    let rows = p
                        .luminaires()
                        .filter_map(|item| {
                            let l = crate::projects::luminaire_of(item).ok()?;
                            let mut row = LuminaireRow::of(&format!("item:{}", item.id), &l.ldt);
                            // (named as the project names it)
                            row.name = item.name.clone();
                            Some(row)
                        })
                        .collect();
                    self.project_rows = Some(rows);
                    self.project_key = key;
                }
                self.project_active = p.active_luminaire().map(|i| i.id.clone());
            }
            None => {
                self.project_rows = None;
                self.project_active = None;
            }
        }
        let ldt = luminaire.as_ref().map(|l| l.ldt.clone());
        for card in &mut self.cards {
            card.units = units;
            card.show(ldt.clone());
        }
        self.luminaire = luminaire;
        self.sensors = sensors;
    }

    fn data(&mut self, name: &str, data: &serde_json::Value, cx: &mut Cx<'_, Self>) {
        if name != "report" {
            return;
        }
        self.report_busy = false;
        if !data.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let error = data
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            cx.effect(Effect::Toast {
                text: fill(
                    &cx.env.locale.ui.app_bar.report_failed,
                    &[("{error}", error)],
                ),
                tone: Tone::Error,
            });
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let g = &t.dashboard.guide;
        let tools = catalog(env, false);
        let title_of = |route: &str| {
            tools
                .iter()
                .find(|tool| tool.route == route)
                .map(|tool| format!("{} {}", tool.icon, tool.title))
                .unwrap_or_default()
        };
        ui.screen().title(&t.ui.app_bar.overview);

        // ---- what to do with the luminaire in work
        ui.group("guide", |ui| {
            ui.heading(&g.title).id("title");
            ui.hint(&g.step1).id("step");
            let selected = self
                .luminaire
                .as_ref()
                .map_or_else(|| g.nothing_selected.clone(), display_name);
            ui.value("selected", g.selected.trim_end_matches(':'), selected)
                .fact("luminaire", self.luminaire.is_some());
            let has = self.luminaire.is_some();
            ui.row(|ui| {
                ui.button("editor", format!("📈 {}", g.open_editor))
                    .primary()
                    .help(&g.open_editor_desc)
                    .enabled(has)
                    .on_press(|_, cx| Self::go("diagrams", cx));
                ui.button("interior", title_of("interior"))
                    .enabled(has)
                    .on_press(|_, cx| Self::go("interior", cx));
                ui.button("street", title_of("street"))
                    .enabled(has)
                    .on_press(|_, cx| Self::go("street", cx));
                ui.button("compare", format!("↔️ {}", g.compare))
                    .help(&g.compare_hint)
                    .enabled(has)
                    .on_press(|_, cx| Self::go("compare", cx));
                let pdf = if self.report_busy {
                    t.ui.header.generating_pdf.clone()
                } else {
                    format!("📄 {}", g.pdf)
                };
                ui.button("report", pdf)
                    .enabled(has && !self.report_busy)
                    .on_press(|m, cx| {
                        if let Some(l) = &m.luminaire {
                            m.report_busy = true;
                            cx.effect(Effect::Report {
                                name: format!("{}.pdf", crate::screens::app_bar::file_base(l)),
                                typst: REPORT_TYPST.to_string(),
                            });
                        }
                    });
            })
            .wrap()
            .id("actions");
        });
        let rev = self
            .luminaire
            .as_ref()
            .map_or(0, |l| Arc::as_ptr(&l.doc) as usize as u64);
        ui.resource(REPORT_TYPST, rev, |m, _| {
            Resource::text(m.luminaire.as_ref().map(report_typst).unwrap_or_default())
        });

        // ---- the luminaires at hand
        let c = &t.dashboard.columns;
        ui.section("luminaires", &t.dashboard.projects.luminaires_title, |ui| {
            let columns = vec![
                Column::new("name", &c.name).sortable(),
                Column::new("cct", &c.cct).sortable(),
                Column::new("power", &c.power).end().sortable(),
                Column::new("lumens", &c.lumens).end().sortable(),
                Column::new("lor", &c.lor).end().sortable(),
                Column::new("bug", &c.bug).sortable(),
                Column::new("cri", &c.cri).sortable(),
                Column::new("beam", &c.beam).end().sortable(),
            ];
            let rows: Vec<Row> = self
                .rows()
                .iter()
                .map(|r| Row::new(&r.key, r.cells(env)))
                .collect();
            let count = rows.len();
            let table = ui
                .table("table", columns, rows)
                .on_select(|m, keys, cx| {
                    if let Some(key) = keys.first() {
                        m.pick(key, cx);
                    }
                })
                .on_sort(|m, column, descending, _| {
                    m.sort = column.to_string();
                    m.descending = descending;
                })
                .fact("rows", count);
            let table = match self.selected() {
                Some(key) => table.selection(vec![key]),
                None => table.selection(Vec::new()),
            };
            if !self.sort.is_empty() {
                table.sorted(&self.sort, self.descending);
            }
            ui.hint(&t.dashboard.click_to_select).id("pick");
            // the diagrams of the one picked
            if self.luminaire.is_some() {
                ui.grid(260.0, |ui| {
                    for (i, view) in VIEWS.iter().enumerate() {
                        let id = view.id();
                        ui.group(id, |ui| {
                            ui.heading(view.title(t)).id("title");
                            ui.scope(
                                "card",
                                move |m: &Self| &m.cards[i],
                                move |m: &mut Self| &mut m.cards[i],
                                |ui| self.cards[i].view(ui),
                            );
                        });
                    }
                })
                .id("cards");
            }
        });

        // ---- the sensors at hand
        let pm = &t.dashboard.projects;
        ui.section("sensors", &pm.sensors_title, |ui| {
            if self.sensors.is_empty() {
                ui.hint(&t.ui.sensor.none).id("empty");
            } else {
                ui.grid(220.0, |ui| {
                    for (i, name) in self.sensors.iter().enumerate() {
                        let name = name.clone();
                        ui.card(&format!("s{i}"), &name)
                            .icon("📡")
                            .on_press(move |_, cx| {
                                cx.effect(Effect::Navigate {
                                    route: "sensors".into(),
                                    link: vec![("pick".into(), name.clone())],
                                })
                            });
                    }
                })
                .id("list");
            }
            let demos_missing = demo_sensors()
                .iter()
                .any(|d| !self.sensors.contains(&d.name));
            if demos_missing {
                ui.button("demo", format!("📡 {}", t.ui.sensor.demo))
                    .on_press(|_, cx| add_demo_sensors(&cx.env.app));
            }
        });

        // ---- every tool
        for group in Group::ALL {
            if matches!(group, Group::Start | Group::Developer) {
                continue;
            }
            let of_group: Vec<_> = tools.iter().filter(|tool| tool.group == group).collect();
            if of_group.is_empty() {
                continue;
            }
            let id = serde_json::to_value(group)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            ui.section(&format!("tools_{id}"), group.title(env), |ui| {
                ui.grid(240.0, |ui| {
                    for tool in of_group {
                        let route = tool.route;
                        ui.card(route, &tool.title)
                            .icon(tool.icon)
                            .subtitle(&tool.about)
                            .on_press(move |_, cx| Self::go(route, cx));
                    }
                })
                .id("cards");
            });
        }
    }
}

#[cfg(test)]
mod tests;
