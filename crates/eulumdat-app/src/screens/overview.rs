//! The workbench's overview (the web's start page, its dashboard): what to
//! do with the luminaire in work, the luminaires at hand in a table with
//! their key values (pick one and it is every tool's; compare it with
//! another; remove it from the project), its diagrams, the sensors at
//! hand, and every tool of the app as a card. Three layouts (the web's
//! dashboard templates) choose the columns and the diagrams.
//!
//! The luminaires are the project's in use; the Demo project's are the
//! app's samples (and the last file opened where the shell keeps no
//! projects).

use crate::app::CandelabraExt;
use std::sync::{Arc, OnceLock};

use eulumdat::bug_rating::BugRating;
use eulumdat::{Eulumdat, PhotometricSummary};

use crate::app::Luminaire;
use crate::screens::app_bar::{display_name, report_typst};
use crate::screens::catalog::catalog;
use crate::screens::diagrams::{Diagrams, View};
use crate::screens::luminaire::sample;
use crate::screens::sensors::add_demo_sensors;
use crate::sensors::demo_sensors;
use crate::ui::{fill, fmt, Column, Cx, Effect, Env, LinkPairs, Resource, Row, Screen, Tone, Ui};

/// The diagrams of the luminaire in work in the standard layout.
pub const VIEWS: [View; 5] = [
    View::Polar,
    View::Cartesian,
    View::IsoView,
    View::Isolux,
    View::Bug,
];

/// The report's Typst source.
const REPORT_TYPST: &str = "report_typst";

/// Stored value: the layout chosen (the web's `eulumdat_dashboard_template`).
pub const LAYOUT_KEY: &str = "dashboard_template";

/// Stored value: the sample picked last in the Demo project (it opens again
/// with the Demo).
pub const DEMO_LUMINAIRE_KEY: &str = "demo_luminaire";

/// The shell serves the web's own pages (the Bevy demos): the overview
/// offers them as cards that open those pages.
pub const CAP_WEB_PAGES: &str = "web_pages";

/// The shell keeps the sensors (its project's list): the demo sensors are
/// asked of it ([`intent::LOAD_DEMO_SENSORS`]).
pub const CAP_HOST_SENSORS: &str = "host_sensors";

/// What the overview asks of a shell with [`CAP_HOST_SENSORS`].
pub mod intent {
    /// Add the demo sensors to the project in use.
    pub const LOAD_DEMO_SENSORS: &str = "load_demo_sensors";
}

/// What the table shows and the diagrams under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// Name, colour, power, flux, LOR, BUG, CRI, beam; polar, Cartesian,
    /// isometric view, isolux, BUG.
    #[default]
    Standard,
    /// For architects and engineers: the light distribution and its
    /// optics; isometric view, polar, isolux bands, BUG; other diagram
    /// sets on request.
    Aec,
    /// The AEC columns with the number of lamps; isocandela, polar,
    /// isolux, BUG.
    Alternative,
    /// A layout of the site's own (`overview.layouts` in
    /// `candelabra.config.json`), by its place there.
    Own(usize),
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Standard, Layout::Aec, Layout::Alternative];

    /// The layouts the site offers: the built-in ones it keeps, then its
    /// own. Never none (the standard one where nothing is left).
    pub fn offered() -> Vec<Layout> {
        let config = crate::config::get();
        let mut all: Vec<Layout> = Self::ALL
            .into_iter()
            .filter(|l| config.overview.offers(&l.key()))
            .collect();
        all.extend((0..config.overview.layouts.len()).map(Layout::Own));
        if all.is_empty() {
            all.push(Layout::Standard);
        }
        all
    }

    /// The layout a visit starts with that kept none.
    pub fn first() -> Layout {
        let offered = Self::offered();
        let wanted = Self::from_key(crate::config::get().overview.layout.trim());
        if offered.contains(&wanted) {
            wanted
        } else {
            offered[0]
        }
    }

    /// The site's own layout, when this is one (and the site still has it).
    fn own(self) -> Option<crate::config::ListLayout> {
        match self {
            Layout::Own(i) => crate::config::get().overview.layouts.get(i).cloned(),
            _ => None,
        }
    }

    /// `default`, `aec`, `alternative`, or the name of a layout of the
    /// site's own.
    pub fn key(self) -> String {
        match self {
            Layout::Standard => "default".into(),
            Layout::Aec => "aec".into(),
            Layout::Alternative => "alternative".into(),
            Layout::Own(_) => self
                .own()
                .map_or_else(|| "default".into(), |l| l.name.trim().to_string()),
        }
    }

    pub fn from_key(key: &str) -> Self {
        let own = crate::config::get()
            .overview
            .layouts
            .iter()
            .position(|l| l.name.trim() == key.trim());
        if let Some(i) = own {
            return Layout::Own(i);
        }
        match key.to_ascii_lowercase().as_str() {
            "aec" => Layout::Aec,
            "alternative" => Layout::Alternative,
            _ => Layout::Standard,
        }
    }

    fn label(self, t: &eulumdat_i18n::Locale) -> String {
        let l = &t.dashboard.templates;
        match self {
            Layout::Standard => &l.standard,
            Layout::Aec => &l.aec,
            Layout::Alternative => &l.alternative,
            Layout::Own(_) => return self.key(),
        }
        .clone()
    }

    /// The table's columns.
    fn columns(self) -> Vec<Col> {
        if let Some(own) = self.own() {
            let columns: Vec<Col> = own
                .columns
                .iter()
                .filter_map(|k| Col::from_key(k))
                .collect();
            if !columns.is_empty() {
                return columns;
            }
        }
        let columns: &[Col] = match self {
            Layout::Standard | Layout::Own(_) => &[
                Col::Name,
                Col::Cct,
                Col::Power,
                Col::Lumens,
                Col::Lor,
                Col::Bug,
                Col::Cri,
                Col::Beam,
            ],
            Layout::Aec => &[
                Col::Name,
                Col::Optics,
                Col::Cct,
                Col::Power,
                Col::Lumens,
                Col::Bug,
                Col::Cri,
            ],
            Layout::Alternative => &[
                Col::Name,
                Col::Optics,
                Col::Modules,
                Col::Cct,
                Col::Power,
                Col::Lumens,
                Col::Bug,
                Col::Cri,
            ],
        };
        columns.to_vec()
    }

    /// Whether the diagram sets (overview, beam angles, cone) can be chosen.
    fn has_sets(self) -> bool {
        matches!(self, Layout::Aec | Layout::Alternative)
    }

    /// The diagrams under the table.
    fn views(self, set: DiagramSet) -> Vec<View> {
        if crate::config::get().overview.hides("diagrams") {
            return Vec::new();
        }
        if let Some(own) = self.own() {
            return own
                .diagrams
                .iter()
                .filter_map(|d| View::from_id(d))
                .collect();
        }
        match (self, set) {
            (Layout::Standard | Layout::Own(_), _) => VIEWS.to_vec(),
            (_, DiagramSet::Beam) => vec![View::Beam, View::Beam],
            (_, DiagramSet::Cone) => vec![View::Cone],
            (Layout::Aec, DiagramSet::Overview) => {
                vec![View::IsoView, View::Polar, View::IsoluxBands, View::Bug]
            }
            (Layout::Alternative, DiagramSet::Overview) => {
                vec![View::Isocandela, View::Polar, View::Isolux, View::Bug]
            }
        }
    }
}

/// Which diagrams the AEC and alternative layouts show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiagramSet {
    #[default]
    Overview,
    /// Two beam angle diagrams side by side (two C-planes).
    Beam,
    /// The beam's intensities over the distance.
    Cone,
}

impl DiagramSet {
    const ALL: [DiagramSet; 3] = [DiagramSet::Overview, DiagramSet::Beam, DiagramSet::Cone];

    fn key(self) -> &'static str {
        match self {
            DiagramSet::Overview => "overview",
            DiagramSet::Beam => "beam",
            DiagramSet::Cone => "cone",
        }
    }

    fn label(self, t: &eulumdat_i18n::Locale) -> String {
        let m = &t.dashboard.modes;
        match self {
            DiagramSet::Overview => &m.overview,
            DiagramSet::Beam => &m.beam_angles,
            DiagramSet::Cone => &m.beam_intensities,
        }
        .clone()
    }
}

/// A column of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Col {
    Name,
    Cct,
    Power,
    Lumens,
    Lor,
    Bug,
    Cri,
    Beam,
    /// The beam's width in words (narrow … very wide).
    Optics,
    /// How many lamps.
    Modules,
}

impl Col {
    fn key(self) -> &'static str {
        match self {
            Col::Name => "name",
            Col::Cct => "cct",
            Col::Power => "power",
            Col::Lumens => "lumens",
            Col::Lor => "lor",
            Col::Bug => "bug",
            Col::Cri => "cri",
            Col::Beam => "beam",
            Col::Optics => "optics",
            Col::Modules => "modules",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        [
            Col::Name,
            Col::Cct,
            Col::Power,
            Col::Lumens,
            Col::Lor,
            Col::Bug,
            Col::Cri,
            Col::Beam,
            Col::Optics,
            Col::Modules,
        ]
        .into_iter()
        .find(|c| c.key() == key)
    }

    fn column(self, layout: Layout, t: &eulumdat_i18n::Locale) -> Column {
        let c = &t.dashboard.columns;
        let title = match self {
            // (the AEC layouts call it the light distribution)
            Col::Name if layout.has_sets() => &c.light_dist,
            Col::Name => &c.name,
            Col::Cct => &c.cct,
            Col::Power => &c.power,
            Col::Lumens => &c.lumens,
            Col::Lor => &c.lor,
            Col::Bug => &c.bug,
            Col::Cri => &c.cri,
            Col::Beam => &c.beam,
            Col::Optics => &c.optics,
            Col::Modules => &c.modules,
        };
        let column = Column::new(self.key(), title).sortable();
        match self {
            Col::Power | Col::Lumens | Col::Lor | Col::Beam | Col::Modules => column.end(),
            _ => column,
        }
    }
}

/// The beam's width in words: under 30° narrow, under 60° medium, under
/// 100° wide, else very wide.
fn optics_word(beam: Option<f64>, t: &eulumdat_i18n::Locale) -> String {
    let o = &t.dashboard.optics;
    match beam {
        None => "–".to_string(),
        Some(b) if b < 30.0 => o.narrow.clone(),
        Some(b) if b < 60.0 => o.medium.clone(),
        Some(b) if b < 100.0 => o.wide.clone(),
        Some(_) => o.very_wide.clone(),
    }
}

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
    /// How many lamps (all lamp sets).
    pub modules: u32,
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
            modules: ldt
                .lamp_sets
                .iter()
                .map(|l| l.num_lamps.unsigned_abs())
                .sum(),
        }
    }

    /// The table's cells in a layout (numbers in the user's way of
    /// writing them).
    fn cells(&self, layout: Layout, env: &Env) -> Vec<String> {
        let n = |v: f64, digits: usize| fmt::number(v, digits, env.decimal_comma);
        layout
            .columns()
            .iter()
            .map(|col| match col {
                Col::Name => self.name.clone(),
                Col::Cct => self.cct.clone(),
                Col::Power => format!("{} W", n(self.power_w, 0)),
                Col::Lumens => format!("{} lm", n(self.flux_lm, 0)),
                Col::Lor => format!("{} %", n(self.lor_pct, 0)),
                Col::Bug => self.bug.clone(),
                Col::Cri => self.cri.clone(),
                Col::Beam => self
                    .beam_deg
                    .map_or_else(|| "–".to_string(), |a| format!("{}°", n(a, 0))),
                Col::Optics => optics_word(self.beam_deg, &env.locale),
                Col::Modules => match self.modules {
                    0 => "–".to_string(),
                    m => m.to_string(),
                },
            })
            .collect()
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
    /// The table's columns and the diagrams under it.
    pub layout: Layout,
    pub set: DiagramSet,
    /// The diagrams of the luminaire in work, as parts.
    cards: Vec<(View, Diagrams)>,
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
    /// The showcase of every tool is unfolded (a kept value).
    showcase_open: bool,
    /// The two sensors to compare, as chosen.
    pair: (Option<String>, Option<String>),
}

impl Default for Overview {
    fn default() -> Self {
        Self {
            layout: Layout::Standard,
            set: DiagramSet::Overview,
            cards: VIEWS.iter().map(|v| (*v, Diagrams::card(*v))).collect(),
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
            showcase_open: true,
            pair: (None, None),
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
                "beam" | "optics" => r.beam_deg.unwrap_or(f64::INFINITY),
                "modules" => r.modules as f64,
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
        if let Some(l) = self.luminaire_of(key, cx.env) {
            // (the Demo opens its last sample again)
            if let Some(id) = key.strip_prefix("sample:") {
                cx.store(DEMO_LUMINAIRE_KEY, Some(id));
            }
            cx.env.app.set_luminaire(l);
        }
    }

    /// The luminaire of a row.
    fn luminaire_of(&self, key: &str, env: &Env) -> Option<Luminaire> {
        if key == "file" {
            return self.opened.clone();
        }
        if let Some(id) = key.strip_prefix("sample:") {
            return sample(id);
        }
        let id = key.strip_prefix("item:")?;
        let item = env.app.read(|s| {
            s.projects
                .current()
                .and_then(|p| p.items.iter().find(|i| i.id == id).cloned())
        })?;
        crate::projects::luminaire_of(&item).ok()
    }

    /// The project in use when it is the user's (not the Demo): its id.
    fn own_project(env: &Env) -> Option<String> {
        env.app.read(|s| {
            s.projects
                .current()
                .map(|p| p.id.clone())
                .filter(|id| id != crate::project::DEMO_ID)
        })
    }

    /// The diagrams the layout shows; the cards follow (a diagram already
    /// shown keeps its settings).
    fn sync_cards(&mut self) {
        let views = self.layout.views(self.set);
        if self.cards.iter().map(|c| c.0).eq(views.iter().copied()) {
            return;
        }
        let mut old = std::mem::take(&mut self.cards);
        self.cards = views
            .into_iter()
            .map(|v| match old.iter().position(|c| c.0 == v) {
                Some(i) => old.remove(i),
                None => (v, Diagrams::card(v)),
            })
            .collect();
    }

    /// The two sensors to compare: the ones chosen while they are listed,
    /// else the first two.
    fn sensor_pair(&self) -> (String, String) {
        let listed = |n: &Option<String>| n.clone().filter(|n| self.sensors.contains(n));
        let a = listed(&self.pair.0).unwrap_or_else(|| self.sensors[0].clone());
        let b = listed(&self.pair.1).unwrap_or_else(|| {
            self.sensors
                .iter()
                .find(|n| **n != a)
                .cloned()
                .unwrap_or_default()
        });
        (a, b)
    }

    /// The project in use: chosen, renamed; all projects, a new one, its
    /// editor.
    fn project_bar(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let pm = &t.dashboard.projects;
        let (list, current, demo) = env.app.read(|s| {
            (
                s.projects
                    .list()
                    .iter()
                    .map(|p| (p.id.clone(), p.name.clone()))
                    .collect::<Vec<_>>(),
                s.projects.current_id().to_string(),
                s.projects
                    .current()
                    .is_none_or(|p| p.id == crate::project::DEMO_ID),
            )
        });
        let mut options = vec![crate::ui::Opt::new(crate::project::DEMO_ID, &pm.demo)];
        options.extend(
            list.iter()
                .filter(|(id, _)| id != crate::project::DEMO_ID)
                .map(|(id, name)| crate::ui::Opt::new(id.clone(), name.clone())),
        );
        ui.row(|ui| {
            ui.choice("project", format!("📁 {}", pm.project), &current, options)
                .hook("overview-project")
                .on_change(|_, id, cx| cx.env.app.choose_project(id));
            if !demo {
                let name = list
                    .iter()
                    .find(|(id, _)| *id == current)
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default();
                let id = current.clone();
                ui.text("project_name", "", &name)
                    .help(&pm.name_hint)
                    .on_change(move |_, name, cx| {
                        cx.env.app.update(|s| s.projects.rename(&id, name));
                    });
                ui.button("edit_project", format!("✎ {}", t.ui.app_bar.edit_project))
                    .on_press(|_, cx| {
                        cx.effect(Effect::Navigate {
                            route: "project-editor".into(),
                            link: Vec::new(),
                        })
                    });
            }
            ui.button(
                "all_projects",
                format!("🗂 {}", t.dashboard.projects_overview.all_projects),
            )
            .on_press(|_, cx| Self::go("projects", cx));
            ui.button("new_project", format!("＋ {}", pm.new))
                .on_press(|_, cx| {
                    let id = cx.env.app.update(|s| {
                        let untitled = s.projects.untitled.clone();
                        s.projects.create(&untitled)
                    });
                    cx.env.app.choose_project(&id);
                });
        })
        .wrap()
        .id("project_bar");
        if demo {
            ui.hint(&pm.demo_note).id("project_note");
        } else if self.project_rows.as_ref().is_some_and(|r| r.is_empty()) {
            ui.hint(&pm.empty).id("project_note");
        }
    }

    /// The card's group id: the view's, twice shown with a number.
    fn card_id(&self, i: usize) -> String {
        let view = self.cards[i].0;
        let before = self.cards[..i].iter().filter(|c| c.0 == view).count();
        match before {
            0 => view.id().to_string(),
            n => format!("{}-{}", view.id(), n + 1),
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

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let layout = get("template")
            .or_else(|| get("dashboard"))
            .or_else(|| env.stored(LAYOUT_KEY))
            .map(Layout::from_key)
            .filter(|l| Layout::offered().contains(l))
            .unwrap_or_else(Layout::first);
        let mut overview = Self {
            layout,
            showcase_open: env
                .stored
                .get(showcase::SHOWCASE_KEY)
                .is_none_or(|v| v != "0"),
            ..Self::default()
        };
        overview.sync_cards();
        overview
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        // (the site's layouts can change under a screen that is open: the
        // admin tries them out)
        if !Layout::offered().contains(&self.layout) {
            self.layout = Layout::first();
            self.sort.clear();
        }
        self.sync_cards();
        let (luminaire, sensors, units) = cx.env.app.read(|a| {
            (
                a.luminaire.clone(),
                a.sensors.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
                a.units,
            )
        });
        // a file of the user's own stays in the table while samples are
        // looked at (a document of no file, a shell's start, is none)
        if let Some(l) = luminaire
            .as_ref()
            .filter(|l| sample_of(l).is_none() && !l.name.is_empty())
        {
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
        self.sync_cards();
        for (_, card) in &mut self.cards {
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
        let site = crate::config::get();
        if !site.overview.hides("guide") {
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
                    // (a tool the build leaves out has no button here either)
                    if !title_of("interior").is_empty() {
                        ui.button("interior", title_of("interior"))
                            .enabled(has)
                            .on_press(|_, cx| Self::go("interior", cx));
                    }
                    // (a tool the build leaves out has no button here either)
                    if !title_of("outdoor").is_empty() {
                        ui.button("outdoor", title_of("outdoor"))
                            .enabled(has)
                            .on_press(|_, cx| Self::go("outdoor", cx));
                    }
                    // (a tool the build leaves out has no button here either)
                    if !title_of("street").is_empty() {
                        ui.button("street", title_of("street"))
                            .enabled(has)
                            .on_press(|_, cx| Self::go("street", cx));
                    }
                    if env.has(crate::screens::interior::CAP_LIGHT_SCENE) {
                        ui.button("light_scene", format!("💡 {}", g.light_scene))
                            .help(&g.light_scene_desc)
                            .enabled(has)
                            .on_press(|_, cx| Self::go(crate::screens::catalog::LIGHT_SCENE, cx));
                    }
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
        }
        let rev = self
            .luminaire
            .as_ref()
            .map_or(0, |l| Arc::as_ptr(&l.doc) as usize as u64);
        ui.resource(REPORT_TYPST, rev, |m, _| {
            Resource::text(m.luminaire.as_ref().map(report_typst).unwrap_or_default())
        });

        // ---- every tool, like the landing page shows them
        if !site.overview.hides("showcase") {
            self.showcase(ui, &tools, env);
        }

        // ---- the luminaires at hand
        ui.section("luminaires", &t.dashboard.projects.luminaires_title, |ui| {
            if !site.hides(crate::config::PROJECT_MENU) {
                self.project_bar(ui);
            }
            let offered = Layout::offered();
            let switch = offered.len() > 1 && !site.overview.hides("layout-switch");
            if switch || self.layout.has_sets() {
                ui.row(|ui| {
                    if switch {
                        ui.choice(
                            "layout",
                            "",
                            &self.layout.key(),
                            offered
                                .iter()
                                .map(|l| crate::ui::Opt::new(l.key(), l.label(t)))
                                .collect(),
                        )
                        .segmented()
                        .hook("overview-layout")
                        .on_change(|m, key, cx| {
                            m.layout = Layout::from_key(key);
                            // (a sort by a column the layout has not is dropped)
                            if !m.layout.columns().iter().any(|c| c.key() == m.sort) {
                                m.sort.clear();
                            }
                            m.sync_cards();
                            cx.store(LAYOUT_KEY, Some(&m.layout.key()));
                        });
                    }
                    if self.layout.has_sets() {
                        ui.choice(
                            "diagram_set",
                            "",
                            self.set.key(),
                            DiagramSet::ALL
                                .iter()
                                .map(|d| crate::ui::Opt::new(d.key(), d.label(t)))
                                .collect(),
                        )
                        .chips()
                        .on_change(|m, key, _| {
                            m.set = DiagramSet::ALL
                                .into_iter()
                                .find(|d| d.key() == key)
                                .unwrap_or_default();
                            m.sync_cards();
                        });
                    }
                })
                .wrap()
                .id("layouts");
            }
            let columns: Vec<Column> = self
                .layout
                .columns()
                .iter()
                .map(|c| c.column(self.layout, t))
                .collect();
            let shown = self.rows();
            let rows: Vec<Row> = shown
                .iter()
                .map(|r| Row::new(&r.key, r.cells(self.layout, env)))
                .collect();
            let count = rows.len();
            // the luminaire picked first (the list can be long): what to do
            // with it (compare it, take it out of the project), its diagrams
            let picked = self.selected();
            let pm = &t.dashboard.projects;
            ui.row(|ui| {
                let others: Vec<crate::ui::Opt> = shown
                    .iter()
                    .filter(|r| Some(&r.key) != picked.as_ref())
                    .map(|r| crate::ui::Opt::new(r.key.clone(), r.name.clone()))
                    .collect();
                ui.button("compare_with", format!("↔️ {} …", g.compare))
                    .help(&g.compare_hint)
                    .menu(others)
                    .enabled(picked.is_some() && count > 1)
                    .on_item(|m, key, cx| {
                        let other = m.luminaire_of(key, cx.env);
                        if other.is_some() {
                            cx.env.app.set_other(other);
                            Self::go("compare", cx);
                        }
                    });
                let own = Self::own_project(env);
                if let (Some(project), Some(item)) = (
                    own.clone(),
                    picked
                        .as_deref()
                        .and_then(|k| k.strip_prefix("item:"))
                        .map(str::to_string),
                ) {
                    let pe = &t.dashboard.project_editor;
                    let name = shown
                        .iter()
                        .find(|r| Some(&r.key) == picked.as_ref())
                        .map(|r| r.name.clone())
                        .unwrap_or_default();
                    ui.button("remove", format!("🗑 {}", pe.remove_title))
                        .danger()
                        .confirm(fill(&pe.confirm_remove, &[("{name}", name)]))
                        .on_press(move |_, cx| {
                            cx.env
                                .app
                                .update(|s| s.projects.remove_item(&project, &item));
                        });
                }
                if let Some(project) = own.filter(|_| count > 0 && self.project_rows.is_some()) {
                    let all = fill(&pm.clear_luminaires, &[("{n}", count.to_string())]);
                    ui.button("clear", all.clone())
                        .danger()
                        .confirm(all)
                        .on_press(move |_, cx| {
                            cx.env.app.update(|s| {
                                let items: Vec<String> = s
                                    .projects
                                    .current()
                                    .map(|p| p.luminaires().map(|i| i.id.clone()).collect())
                                    .unwrap_or_default();
                                for item in items {
                                    s.projects.remove_item(&project, &item);
                                }
                            });
                        });
                }
            })
            .wrap()
            .id("row_actions");
            // the diagrams of the one picked
            if self.luminaire.is_some() {
                ui.grid(260.0, |ui| {
                    for i in 0..self.cards.len() {
                        let view = self.cards[i].0;
                        ui.group(&self.card_id(i), |ui| {
                            ui.row(|ui| {
                                ui.heading(view.title(t)).id("title");
                                // the diagram's own page (to zoom, to set it)
                                ui.button("open", "⤢")
                                    .help(&t.dashboard.zoom_diagram)
                                    .on_press(move |_, cx| {
                                        cx.effect(Effect::Navigate {
                                            route: "diagrams".into(),
                                            link: vec![
                                                ("diagram".into(), view.id().into()),
                                                ("view".into(), view.id().into()),
                                            ],
                                        })
                                    });
                            })
                            .id("head");
                            ui.scope(
                                "card",
                                move |m: &Self| &m.cards[i].1,
                                move |m: &mut Self| &mut m.cards[i].1,
                                |ui| self.cards[i].1.view(ui),
                            );
                        });
                    }
                })
                .id("cards");
            }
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
            if !self.sort.is_empty() && Col::from_key(&self.sort).is_some() {
                table.sorted(&self.sort, self.descending);
            }
            let counted = fill(&t.dashboard.luminaires_count, &[("{0}", count.to_string())])
                .replace("{}", &count.to_string());
            ui.hint(format!("{counted} · {}", t.dashboard.click_to_select))
                .id("pick");
        });

        // ---- the sensors at hand
        let pm = &t.dashboard.projects;
        if site.overview.hides("sensors") {
            return;
        }
        ui.section("sensors", &pm.sensors_title, |ui| {
            if self.sensors.is_empty() {
                ui.hint(&t.ui.sensor.none).id("empty");
            } else {
                ui.grid(220.0, |ui| {
                    for (i, name) in self.sensors.iter().enumerate() {
                        let opened = name.clone();
                        ui.card(&format!("s{i}"), name)
                            .icon("📡")
                            .on_press(move |_, cx| {
                                cx.effect(Effect::Navigate {
                                    route: "sensors".into(),
                                    link: vec![("pick".into(), opened.clone())],
                                })
                            });
                    }
                })
                .id("list");
            }
            if self.sensors.len() >= 2 {
                let (a, b) = self.sensor_pair();
                let opts: Vec<crate::ui::Opt> = self
                    .sensors
                    .iter()
                    .map(|n| crate::ui::Opt::new(n.clone(), n.clone()))
                    .collect();
                ui.row(|ui| {
                    ui.choice("pair_a", "A", &a, opts.clone())
                        .on_change(|m, key, _| m.pair.0 = Some(key.to_string()));
                    ui.choice("pair_b", "B", &b, opts)
                        .on_change(|m, key, _| m.pair.1 = Some(key.to_string()));
                    let label = fill(
                        &pm.compare_selected,
                        &[("{a}", a.clone()), ("{b}", b.clone())],
                    );
                    ui.button("compare", label)
                        .enabled(a != b)
                        .on_press(move |_, cx| {
                            cx.effect(Effect::Navigate {
                                route: "sensor-compare".into(),
                                link: vec![("a".into(), a.clone()), ("b".into(), b.clone())],
                            })
                        });
                })
                .wrap()
                .id("pair");
            }
            let demos_missing = demo_sensors()
                .iter()
                .any(|d| !self.sensors.contains(&d.name));
            if demos_missing {
                ui.button("demo", format!("📡 {}", t.ui.sensor.demo))
                    .on_press(|_, cx| {
                        if cx.env.has(CAP_HOST_SENSORS) {
                            cx.intent(intent::LOAD_DEMO_SENSORS);
                        } else {
                            add_demo_sensors(&cx.env.app);
                        }
                    });
            }
        });
    }
}

mod showcase;

#[cfg(test)]
mod tests;
