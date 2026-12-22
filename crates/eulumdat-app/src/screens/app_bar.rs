//! The app's top panel: the File and Project menus, the appearance, the
//! units, the photometric observer, the language and Help. A part every
//! shell shows above its tools (the native apps; the web's header moves onto
//! it with the rest of the shell).
//!
//! Units and observer are the tools' (the app's state, every open screen
//! follows); appearance and language are the shell's (intents
//! [`intent::SET_THEME`], [`intent::SET_LANGUAGE`]). All of them are kept
//! between runs under the keys of [`crate::settings`], and the panel puts
//! the units and the observer kept into the app's state when it opens.
//!
//! Everything is in one wrapping row `bar` (each thing at its own size). The
//! menus are the menu buttons `file` and `project`. A shell that can put
//! them into the system's menu bar (capability [`CAP_MENU_BAR`], the Mac)
//! offers that choice in the File menu ([`intent::SET_MENUS`]); it then
//! builds its menu bar from those two buttons' items, sends their presses to
//! this panel, and leaves [`MENUS`] out of the panel it draws.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::atla::tm33;
use eulumdat::UnitSystem;
use eulumdat_spectrum::observer::Observer;

use crate::app::{new_document, Luminaire, Opened};
use crate::screens::luminaire::sample;
use crate::screens::sensors::add_demo_sensors;
use crate::sensors::demo_sensors;
use crate::settings::{self, key, MenuPlace, Settings, Theme};
use crate::ui::{fill, key_of, Cx, Effect, Env, LinkPairs, Opt, Resource, Screen, Tone, Ui, ROOT};

/// The shell can put the File and Project menus into the system's menu
/// bar (the Mac).
pub const CAP_MENU_BAR: &str = "menu_bar";

/// The shell opens files itself (more kinds than the app core takes: the
/// web's GLDF containers, pictures for the digitizer, ray files …): File ›
/// Open asks it ([`intent::OPEN_FILES`]).
pub const CAP_HOST_OPEN: &str = "host_open";

/// What the panel asks of its shell.
pub mod intent {
    /// `{"theme": "light" | "dark"}`: show the app in this appearance.
    pub const SET_THEME: &str = "set_theme";
    /// `{"lang": "de"}`: show every screen in this language.
    pub const SET_LANGUAGE: &str = "set_language";
    /// `{"menus": "window" | "menubar"}`: where the File and Project menus
    /// are (only offered with [`super::CAP_MENU_BAR`]).
    pub const SET_MENUS: &str = "set_menus";
    /// Open files (with [`super::CAP_HOST_OPEN`]): the shell asks for them.
    pub const OPEN_FILES: &str = "open_files";
    /// `{"key": …}`: one of the shell's own File menu items
    /// ([`super::AppBar::host_items`]) was chosen.
    pub const HOST_ITEM: &str = "host_item";
}

/// The files File › Open takes: luminaires (EULUMDAT, IES, TM-33 / ATLA),
/// sensors (sensor LDT, SensXML) and spectra to attach (SPD, SPDX, CSV).
pub const OPENS: [&str; 7] = [".ldt", ".ies", ".xml", ".json", ".spd", ".spdx", ".csv"];

/// The theme editor's route (a demonstration of `theme.css`).
const THEME_EDITOR: &str = <super::theme::ThemeEditor as crate::ui::Screen>::ROUTE;

/// The name `candelabra.config.json` leaves the API documentation's menu
/// entry out by (`tools.hide`).
const API_DOCS: &str = "api-docs";

/// The calculation API's documentation page (Swagger UI): beside the
/// endpoint the config names for product suggestions
/// (`products.suggest`: `…/api/v1/catalogs/<id>/suggest`).
pub fn api_docs(config: &crate::config::Config) -> Option<String> {
    let suggest = config.products.suggest.trim();
    let at = suggest.find("/api/v1/")?;
    Some(format!("{}/api/v1/docs/", &suggest[..at]))
}

/// The source code.
pub const SOURCE_URL: &str = "https://github.com/holg/eulumdat-rs";

/// The privacy policy (the page reads `?lang=`; the stores ask for a link
/// to it inside the app).
pub const PRIVACY_URL: &str = "https://candelabra.eu/privacy.html";

/// The privacy policy in the user's language.
pub fn privacy_url(lang: &str) -> String {
    if lang.is_empty() || lang == "en" {
        PRIVACY_URL.to_string()
    } else {
        format!("{PRIVACY_URL}?lang={lang}")
    }
}

/// The nodes of the two menus (what a shell with the menus in its menu bar
/// leaves out of the panel).
pub const MENUS: [&str; 2] = ["file", "project"];

/// The route of the welcome page, which Help opens when the app has it.
const WELCOME: &str = "welcome";

/// The resource of the report's Typst source.
const REPORT_TYPST: &str = "report_typst";

/// The resource of the project file.
const PROJECT_FILE: &str = "file_project";

/// The panel's state.
#[derive(Clone, Default)]
pub struct AppBar {
    /// Files being read: their names and tokens.
    reading: Vec<(String, String)>,
    /// A report is being made.
    report_busy: bool,
    /// The about box is open.
    pub about: bool,
    // ---- what the app has, as of the last refresh
    luminaire: Option<Luminaire>,
    sensors: Vec<String>,
    units: UnitSystem,
    observer: Observer,
    /// The project in use: its id and name (`None`: the Demo), its
    /// luminaires and sensors (kind, item id, name), the one open.
    project: Option<(String, String)>,
    items: Vec<(crate::project::ItemKind, String, String)>,
    active: Option<String>,
    /// The shell keeps projects (else the menu is the Demo's only).
    keeps_projects: bool,
    /// The shell's own File menu items (with their groups), after the
    /// luminaire's: chosen, they are [`intent::HOST_ITEM`].
    pub host_items: Vec<Opt>,
}

/// A luminaire's report as Typst source: the photometric report, with the
/// colour-quality chapter when it carries a spectrum.
pub fn report_typst(l: &Luminaire) -> String {
    let report = eulumdat_typst::generate_typst_with_files(
        &l.ldt,
        &eulumdat_typst::ReportOptions::default().sections,
    )
    .0;
    let spectrum = l
        .doc
        .emitters
        .iter()
        .find_map(|e| e.spectral_distribution.as_ref());
    match spectrum {
        Some(spd) => {
            let name = l
                .doc
                .header
                .description
                .clone()
                .or_else(|| l.doc.header.catalog_number.clone())
                .unwrap_or_default();
            eulumdat_typst::append_colour_quality_chapter(&report, spd, &name)
        }
        None => report,
    }
}

/// The luminaire's name for the menu: its own, else the file's.
pub fn display_name(l: &Luminaire) -> String {
    [l.ldt.luminaire_name.trim(), l.ldt.luminaire_number.trim()]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| l.name.clone())
}

/// What the saved files are called: the file the luminaire came from
/// (without folders and ending), else its name or number.
pub fn file_base(l: &Luminaire) -> String {
    let last = l.name.rsplit(['/', '\\']).next().unwrap_or(&l.name);
    let stem = match last.rfind('.') {
        Some(i) if i > 0 => &last[..i],
        _ => last,
    };
    let stem = stem.trim();
    if !stem.is_empty() {
        return stem.to_string();
    }
    let own = display_name(l);
    if own.trim().is_empty() {
        "luminaire".to_string()
    } else {
        own
    }
}

/// The luminaire as a GLDF container (a resource of its own: bytes).
#[cfg(feature = "gldf")]
const FILE_GLDF: &str = "file_gldf";

/// The formats File saves the luminaire in: menu key, resource, ending,
/// media type.
pub const FORMATS: [(&str, &str, &str, &str); 8] = [
    ("ldt", "file_ldt", "ldt", "text/plain"),
    ("ies", "file_ies", "ies", "text/plain"),
    ("ies_rotated", "file_ies_rotated", "ies", "text/plain"),
    ("tm33_xml", "file_tm33_xml", "xml", "application/xml"),
    ("tm33_json", "file_tm33_json", "json", "application/json"),
    ("spdx", "file_spdx", "spdx", "application/xml"),
    ("atla_xml", "file_atla_xml", "atla.xml", "application/xml"),
    (
        "atla_json",
        "file_atla_json",
        "atla.json",
        "application/json",
    ),
];

impl AppBar {
    /// The luminaire written in one of [`FORMATS`] (empty when it cannot be).
    pub fn export(&self, format: &str, env: &Env) -> String {
        let Some(l) = &self.luminaire else {
            return String::new();
        };
        let today = Some(env.today.clone()).filter(|d| !d.is_empty());
        match format {
            "ldt" => l.ldt.to_ldt(),
            "ies" => eulumdat::IesExporter::export(&l.ldt),
            "ies_rotated" => eulumdat::IesExporter::export_with_options(
                &l.ldt,
                &eulumdat::IesExportOptions {
                    rotate_c_planes: -90.0,
                    ..Default::default()
                },
            ),
            "tm33_xml" | "tm33_json" => {
                let opts = tm33::WriteOptions {
                    today,
                    creator: None,
                };
                let written = if format == "tm33_xml" {
                    tm33::write_xml(&l.doc, &opts)
                } else {
                    tm33::write_json(&l.doc, &opts)
                };
                written.unwrap_or_default()
            }
            "spdx" => {
                let opts = eulumdat::atla::spdx::WriteOptions { today };
                let k = l.lamp_set.min(l.doc.emitters.len().saturating_sub(1));
                eulumdat::atla::spdx::write(&l.doc, k, &opts)
                    .or_else(|| eulumdat::atla::spdx::write(&l.doc, 0, &opts))
                    .unwrap_or_default()
            }
            "atla_xml" => eulumdat::atla::xml::write_with_schema(
                &l.doc,
                eulumdat::atla::SchemaVersion::AtlaS001,
                Some(2),
            )
            .unwrap_or_default(),
            "atla_json" => eulumdat::atla::json::write(&l.doc).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// The luminaire as a GLDF container (through its TM-33 document when
    /// it holds what an LDT cannot: a spectrum, BIM data).
    #[cfg(feature = "gldf")]
    pub fn gldf(&self) -> Vec<u8> {
        let Some(l) = &self.luminaire else {
            return Vec::new();
        };
        crate::gldf_export::document_gldf(&file_base(l), &l.doc, &l.ldt).unwrap_or_default()
    }

    /// The luminaire's report as Typst source ([`report_typst`]).
    pub fn report(&self) -> String {
        self.luminaire
            .as_ref()
            .map(report_typst)
            .unwrap_or_default()
    }

    /// A picked or dropped file: the shell is asked for its bytes.
    fn read(&mut self, name: &str, token: &str, cx: &mut Cx<'_, Self>) {
        self.reading.push((name.to_string(), token.to_string()));
        cx.effect(Effect::ReadFile {
            token: token.to_string(),
        });
    }

    /// An item of the File menu.
    fn file_item(&mut self, item: &str, cx: &mut Cx<'_, Self>) {
        let t = &cx.env.locale;
        // (the shell's own items)
        if self.host_items.iter().any(|o| o.key == item) {
            cx.intent_with(intent::HOST_ITEM, serde_json::json!({ "key": item }));
            return;
        }
        match item {
            "open" if cx.env.has(CAP_HOST_OPEN) => cx.intent(intent::OPEN_FILES),
            "open" => cx.effect(Effect::OpenFile {
                node: ROOT.to_string(),
                accept: OPENS.iter().map(|e| e.to_string()).collect(),
                multiple: true,
            }),
            "new" => {
                let name = t.ui.header.new.clone();
                cx.env
                    .app
                    .set_luminaire(Luminaire::from_doc(name, new_document()));
            }
            "report" => {
                if let Some(l) = &self.luminaire {
                    self.report_busy = true;
                    cx.effect(Effect::Report {
                        name: format!("{}.pdf", file_base(l)),
                        typst: REPORT_TYPST.to_string(),
                    });
                }
            }
            "menus" => {
                let now = Settings::from_stored(&cx.env.stored).menus;
                let next = match now {
                    MenuPlace::Window => MenuPlace::MenuBar,
                    MenuPlace::MenuBar => MenuPlace::Window,
                };
                let stored = (next == MenuPlace::MenuBar).then(|| next.id());
                cx.store(key::MENUS, stored);
                cx.intent_with(intent::SET_MENUS, serde_json::json!({ "menus": next.id() }));
            }
            "project_file" => {
                if let Some((_, name)) = &self.project {
                    cx.effect(Effect::SaveFile {
                        name: crate::config::get().project_file(name),
                        mime: "application/json".into(),
                        resource: PROJECT_FILE.into(),
                    });
                }
            }
            "github" => cx.effect(Effect::OpenUrl {
                url: SOURCE_URL.to_string(),
            }),
            "theme" => cx.effect(Effect::Navigate {
                route: THEME_EDITOR.to_string(),
                link: Vec::new(),
            }),
            "admin" => cx.effect(Effect::Navigate {
                route: super::admin::ROUTE.to_string(),
                link: Vec::new(),
            }),
            "api_docs" => {
                if let Some(url) = api_docs(&crate::config::get()) {
                    cx.effect(Effect::OpenUrl { url });
                }
            }
            "privacy" => cx.effect(Effect::OpenUrl {
                url: privacy_url(&cx.env.lang),
            }),
            "about" => self.about = true,
            #[cfg(feature = "gldf")]
            "gldf" => {
                if let Some(l) = &self.luminaire {
                    cx.effect(Effect::SaveFile {
                        name: format!("{}.gldf", file_base(l)),
                        mime: "application/zip".into(),
                        resource: FILE_GLDF.into(),
                    });
                }
            }
            format => {
                let Some((_, resource, ending, mime)) = FORMATS.iter().find(|f| f.0 == format)
                else {
                    return;
                };
                let Some(l) = &self.luminaire else { return };
                cx.effect(Effect::SaveFile {
                    name: format!("{}.{ending}", file_base(l)),
                    mime: mime.to_string(),
                    resource: resource.to_string(),
                });
            }
        }
    }

    /// An item of the Project menu.
    fn project_item(&mut self, item: &str, cx: &mut Cx<'_, Self>) {
        let go = |route: &str, cx: &mut Cx<'_, Self>| {
            cx.effect(Effect::Navigate {
                route: route.to_string(),
                link: Vec::new(),
            })
        };
        match item {
            "all" => return go("projects", cx),
            "edit" => return go("project-editor", cx),
            "new_project" => {
                let id = cx.env.app.update(|s| {
                    let untitled = s.projects.untitled.clone();
                    s.projects.create(&untitled)
                });
                cx.env.app.choose_project(&id);
                return go("project-editor", cx);
            }
            _ => {}
        }
        #[cfg(feature = "gldf")]
        if let Some(id) = item.strip_prefix("demo_file:") {
            match crate::demo::open_file(&cx.env.app, id) {
                Ok(route) => go(route, cx),
                Err(why) => cx.effect(Effect::Toast {
                    text: why,
                    tone: Tone::Error,
                }),
            }
            return;
        }
        if let Some(id) = item.strip_prefix("item:") {
            // a floor: the Interior designer shows it
            if let Some(floor) = id.strip_prefix("floor-") {
                cx.effect(Effect::Navigate {
                    route: "interior".to_string(),
                    link: vec![("floor".to_string(), floor.to_string())],
                });
                return;
            }
            let sensor = self
                .items
                .iter()
                .find(|i| i.1 == id)
                .filter(|i| i.0 == crate::project::ItemKind::Sensor)
                .map(|i| i.2.clone());
            match cx.env.app.open_item(id) {
                Ok(_) => {
                    if let Some(name) = sensor {
                        cx.effect(Effect::Navigate {
                            route: "sensors".to_string(),
                            link: vec![("pick".to_string(), name)],
                        });
                    }
                }
                Err(why) => cx.effect(Effect::Toast {
                    text: why,
                    tone: Tone::Error,
                }),
            }
        } else if let Some(id) = item.strip_prefix("sample:") {
            if let Some(l) = sample(id) {
                let said = fill(
                    &cx.env.locale.ui.app_bar.opened,
                    &[("{name}", display_name(&l))],
                );
                cx.env.app.set_luminaire(l);
                cx.toast(said);
            }
        } else if let Some(name) = item.strip_prefix("sensor:") {
            cx.effect(Effect::Navigate {
                route: "sensors".to_string(),
                link: vec![("pick".to_string(), name.to_string())],
            });
        } else if item == "demo_sensors" {
            // (a shell that keeps the sensors in its project adds them there)
            if cx.env.has(crate::screens::overview::CAP_HOST_SENSORS) {
                cx.intent(crate::screens::overview::intent::LOAD_DEMO_SENSORS);
            } else {
                add_demo_sensors(&cx.env.app);
            }
        }
    }
}

impl Screen for AppBar {
    const ROUTE: &'static str = "app-bar";

    fn open(env: &Env, _link: &LinkPairs) -> Self {
        // the units and the observer kept are the tools' from the start
        Settings::from_stored(&env.stored).apply(&env.app);
        Self::default()
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        let (luminaire, sensors, units, observer) = cx.env.app.read(|a| {
            (
                a.luminaire.clone(),
                a.sensors.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
                a.units,
                a.observer,
            )
        });
        self.luminaire = luminaire;
        self.sensors = sensors;
        self.units = units;
        self.observer = observer;
        let (project, items, active, keeps) = cx.env.app.read(|a| match a.projects.current() {
            Some(p) => (
                Some((p.id.clone(), p.name.clone())),
                p.items
                    .iter()
                    .map(|i| (i.kind, i.id.clone(), i.name.clone()))
                    .collect(),
                p.active.clone(),
                a.keeps_projects,
            ),
            None => (None, Vec::new(), None, a.keeps_projects),
        });
        self.project = project;
        self.items = items;
        self.active = active;
        self.keeps_projects = keeps;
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

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some(i) = self
            .reading
            .iter()
            .position(|(_, token)| name == format!("file:{token}"))
        else {
            return;
        };
        let (file, _) = self.reading.remove(i);
        let t = &cx.env.locale;
        let failed = |why: String| {
            fill(
                &t.ui.app_bar.open_failed,
                &[("{name}", file.clone()), ("{error}", why)],
            )
        };
        let said = if bytes.is_empty() {
            Err(failed(t.ui.messages.no_file.clone()))
        } else {
            match cx.env.app.open_file(&file, &bytes) {
                Ok(Opened::Luminaire) => {
                    Ok(fill(&t.ui.app_bar.opened, &[("{name}", file.clone())]))
                }
                Ok(Opened::Model) => {
                    cx.effect(Effect::Navigate {
                        route: "l3d".into(),
                        link: Vec::new(),
                    });
                    Ok(fill(&t.ui.app_bar.opened, &[("{name}", file.clone())]))
                }
                Ok(Opened::Sensor) => Ok(format!("{}: {file}", t.ui.sensor.tab)),
                Ok(Opened::Spectrum) => {
                    let luminaire = cx
                        .env
                        .app
                        .luminaire()
                        .map(|l| display_name(&l))
                        .unwrap_or_default();
                    Ok(fill(
                        &t.ui.spectrum_attach.attached,
                        &[("{file}", file.clone()), ("{luminaire}", luminaire)],
                    ))
                }
                Ok(Opened::Project) => {
                    let name = cx
                        .env
                        .app
                        .read(|s| s.projects.current().map(|p| p.name.clone()))
                        .unwrap_or_default();
                    Ok(fill(
                        &t.ui.app_bar.opened,
                        &[("{name}", format!("📁 {name}"))],
                    ))
                }
                Err(why) => Err(failed(why)),
            }
        };
        match said {
            Ok(text) => cx.toast(text),
            Err(text) => cx.effect(Effect::Toast {
                text,
                tone: Tone::Error,
            }),
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        ui.screen()
            .accept(&OPENS)
            .on_file(|m, file, cx| m.read(file.name, file.token, cx));

        // the report's source and the saved files, made when they are fetched
        let rev = self
            .luminaire
            .as_ref()
            .map_or(0, |l| Arc::as_ptr(&l.doc) as usize as u64);
        ui.resource(REPORT_TYPST, rev, |m, _| Resource::text(m.report()));
        let project_key = key_of(&(&self.project, self.items.len()));
        ui.resource(PROJECT_FILE, project_key, |_, env| {
            Resource::text(env.app.read(|s| {
                s.projects
                    .current()
                    .map(crate::project::export_json)
                    .unwrap_or_default()
            }))
        });
        #[cfg(feature = "gldf")]
        ui.resource(FILE_GLDF, key_of(&rev), |m, _| {
            Resource::bytes("application/zip", m.gldf())
        });
        for (format, resource, _, _) in FORMATS {
            let key = key_of(&(rev, env.today.as_str()));
            ui.resource(resource, key, move |m, env| {
                Resource::text(m.export(format, env))
            });
        }

        ui.row(|ui| {
            // (`candelabra.config.json` may take the menus away: a host
            // that loads and keeps the work itself)
            let config = crate::config::get();
            if config.hides(crate::config::FILE_MENU) {
                // what the File menu held about the app itself stays
                ui.button("about_app", "ⓘ")
                    .help(&env.locale.ui.header.about)
                    .on_press(|m, _| m.about = true);
            } else {
                self.file_menu(ui, env);
            }
            if !config.hides(crate::config::PROJECT_MENU) {
                self.project_menu(ui, env);
            }
            self.settings(ui, env);
        })
        .wrap()
        .id("bar");

        if self.about {
            let about = &t.ui.about;
            ui.dialog("about", &about.title, |ui| {
                ui.label(&about.subtitle);
                ui.label(&about.desc_parsing);
                ui.label(&about.desc_diagrams);
                ui.label(&about.desc_platforms);
                ui.hint(fill(
                    &t.ui.app_bar.version,
                    &[("{version}", env!("CARGO_PKG_VERSION").to_string())],
                ))
                .id("version");
            })
            .modal()
            .action(crate::ui::node::Action::new("source", &t.ui.header.github))
            .action(crate::ui::node::Action::new(
                "privacy",
                &t.ui.app_bar.privacy,
            ))
            .action(crate::ui::node::Action::new("close", &about.close))
            .on_action(|m, action, cx| {
                if action == "source" {
                    cx.effect(Effect::OpenUrl {
                        url: SOURCE_URL.to_string(),
                    });
                }
                if action == "privacy" {
                    cx.effect(Effect::OpenUrl {
                        url: privacy_url(&cx.env.lang),
                    });
                }
                m.about = false;
            })
            .on_dismiss(|m, _| m.about = false);
        }
    }
}

impl AppBar {
    fn file_menu(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let t = &env.locale;
        let fm = &t.ui.header.file_menu;
        let mut items = vec![
            Opt::new("open", &t.ui.header.open),
            Opt::new("new", &t.ui.header.new),
        ];
        // the project in use as one file
        if self.keeps_projects {
            let group = match &self.project {
                Some((_, name)) => format!("{} · {name}", fm.section_project),
                None => format!("{} · {}", fm.section_project, t.dashboard.projects.demo),
            };
            let item = Opt::new("project_file", format!("💾 {}", fm.export_project)).group(group);
            items.push(if self.project.is_some() {
                item
            } else {
                item.disabled()
            });
        }
        // the luminaire in work, in every format
        let group = match &self.luminaire {
            Some(l) => format!("{} · {}", fm.section_luminaire, display_name(l)),
            None => format!("{} · {}", fm.section_luminaire, t.ui.app_bar.no_luminaire),
        };
        let has = self.luminaire.is_some();
        let contents = self
            .luminaire
            .as_ref()
            .map(|l| tm33::contents(&l.doc))
            .unwrap_or_default();
        let item = |key: &str, label: &str| {
            let o = Opt::new(key, label).group(&group);
            if has {
                o
            } else {
                o.disabled()
            }
        };
        items.push(item("ldt", &fm.ldt));
        items.push(item("ies", &fm.ies));
        items.push(item("ies_rotated", &t.ui.app_bar.ies_rotated));
        let (xml, json) = if contents.bim {
            (&fm.tm32_xml, &fm.tm32_json)
        } else {
            (&fm.tm33_xml, &fm.tm33_json)
        };
        items.push(item("tm33_xml", xml));
        items.push(item("tm33_json", json));
        if contents.spectrum {
            items.push(item("spdx", &fm.tm27));
        }
        items.push(item("atla_xml", &format!("{} (XML)", fm.atla)));
        items.push(item("atla_json", &format!("{} (JSON)", fm.atla)));
        #[cfg(feature = "gldf")]
        items.push(item("gldf", &t.ui.app_bar.gldf));
        let report = if self.report_busy {
            Opt::new("report", &t.ui.header.generating_pdf)
                .group(&group)
                .disabled()
        } else {
            item("report", &t.ui.header.export_pdf)
        };
        items.push(report);
        // the shell's own
        items.extend(self.host_items.iter().cloned());
        // the app itself
        let config = crate::config::get();
        let app = config.name_or(&t.ui.header.title);
        if env.has(CAP_MENU_BAR) {
            let label = match Settings::from_stored(&env.stored).menus {
                MenuPlace::Window => &t.ui.app_bar.menus_menubar,
                MenuPlace::MenuBar => &t.ui.app_bar.menus_window,
            };
            items.push(Opt::new("menus", label).group(app));
        }
        // the theme editor, a demonstration, where the shell wears CSS
        if env.has(super::CAP_CSS_VARIABLES) && config.shows(THEME_EDITOR) {
            items.push(Opt::new("theme", &t.ui.theme_editor.menu).group(app));
        }
        // the site's settings, where the shell reads them
        if env.has(super::CAP_CSS_VARIABLES) && config.shows(super::admin::ROUTE) {
            items.push(Opt::new("admin", &t.ui.admin.menu).group(app));
        }
        // the calculation API's documentation, where one is set up
        if api_docs(&config).is_some() && config.shows(API_DOCS) {
            items.push(Opt::new("api_docs", &t.ui.app_bar.api_docs).group(app));
        }
        items.push(Opt::new("github", &t.ui.header.github).group(app));
        items.push(Opt::new("privacy", &t.ui.app_bar.privacy).group(app));
        items.push(Opt::new("about", &t.ui.header.about).group(app));
        ui.button("file", &t.ui.header.file)
            .menu(items)
            .on_item(|m, item, cx| m.file_item(item, cx));
    }

    fn project_menu(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let t = &env.locale;
        let pm = &t.dashboard.projects;
        let mut items: Vec<Opt> = Vec::new();
        // the projects themselves
        if self.keeps_projects {
            items.push(Opt::new(
                "all",
                format!("🗂 {}…", t.dashboard.projects_overview.all_projects),
            ));
            if self.project.is_some() {
                items.push(Opt::new("edit", &t.ui.app_bar.edit_project));
            }
            items.push(Opt::new("new_project", &t.dashboard.projects_overview.new));
        }
        let luminaires = format!("💡 {}", pm.luminaires_title);
        let sensors = format!("📡 {}", pm.sensors_title);
        let floors = format!("🏢 {}", pm.floors_title);
        match &self.project {
            // a project of the user's: its own luminaires and sensors
            Some(_) => {
                use crate::project::ItemKind;
                for (kind, id, name) in &self.items {
                    let group = match kind {
                        ItemKind::Luminaire => &luminaires,
                        ItemKind::Sensor => &sensors,
                        ItemKind::Floor => &floors,
                        _ => continue,
                    };
                    let o = Opt::new(format!("item:{id}"), name).group(group);
                    items.push(if self.active.as_deref() == Some(id.as_str()) {
                        o.icon("✓")
                    } else {
                        o
                    });
                }
                if !self
                    .items
                    .iter()
                    .any(|i| matches!(i.0, ItemKind::Luminaire | ItemKind::Sensor))
                {
                    items.push(Opt::new("empty", &pm.empty).disabled());
                }
            }
            // the Demo: the samples and the sensors at hand
            None => {
                let shown = self.luminaire.as_ref().map(|l| l.name.as_str());
                items.extend(crate::demo::samples().iter().map(|s| {
                    let group = format!("💡 {}", s.group.title(&t.ui.app_bar));
                    let o = Opt::new(format!("sample:{}", s.id), s.title).group(&group);
                    if shown == Some(s.file) {
                        o.icon("✓")
                    } else {
                        o
                    }
                }));
                #[cfg(feature = "gldf")]
                {
                    let group = format!("📦 {}", t.ui.app_bar.demo_models);
                    items.extend(crate::demo::FILES.iter().map(|f| {
                        Opt::new(format!("demo_file:{}", f.id), f.title(&t.ui.app_bar))
                            .group(&group)
                    }));
                }
                items.extend(
                    self.sensors
                        .iter()
                        .map(|name| Opt::new(format!("sensor:{name}"), name).group(&sensors)),
                );
                let demos_missing = demo_sensors()
                    .iter()
                    .any(|d| !self.sensors.contains(&d.name));
                if demos_missing {
                    items.push(Opt::new("demo_sensors", &t.ui.sensor.demo).group(&sensors));
                }
            }
        }
        let title = match &self.project {
            Some((_, name)) => format!("📁 {name}"),
            None => format!("📁 {}", pm.demo),
        };
        ui.button("project", title)
            .menu(items)
            .on_item(|m, item, cx| m.project_item(item, cx));
    }

    fn settings(&self, ui: &mut Ui<'_, Self>, env: &Env) {
        let t = &env.locale;
        let h = &t.ui.header;
        let (icon, tip) = if env.dark {
            ("☀️", &h.switch_to_light)
        } else {
            ("🌙", &h.switch_to_dark)
        };
        ui.button("theme", icon).help(tip).on_press(|_, cx| {
            let next = if cx.env.dark {
                Theme::Light
            } else {
                Theme::Dark
            };
            cx.store(key::THEME, Some(next.id()));
            cx.intent_with(intent::SET_THEME, serde_json::json!({ "theme": next.id() }));
        });
        let (units, tip) = match self.units {
            UnitSystem::Metric => (&h.unit_si, &h.switch_to_imperial),
            UnitSystem::Imperial => (&h.unit_imp, &h.switch_to_metric),
        };
        ui.button("units", units).help(tip).on_press(|m, cx| {
            let next = match m.units {
                UnitSystem::Metric => UnitSystem::Imperial,
                UnitSystem::Imperial => UnitSystem::Metric,
            };
            m.units = next;
            cx.env.app.update(|s| s.units = next);
            cx.store(key::UNITS, Some(settings::units_id(next)));
        });
        let o = &t.ui.observer;
        ui.choice(
            "observer",
            "",
            self.observer.id(),
            vec![Opt::new("v2", &o.v2), Opt::new("v10", &o.v10)],
        )
        .menu()
        .help(&o.setting)
        .on_change(|m, id, cx| {
            if let Some(next) = Observer::from_id(id) {
                m.observer = next;
                cx.env.app.update(|s| s.observer = next);
                cx.store(key::OBSERVER, Some(next.id()));
            }
        });
        let languages = eulumdat_i18n::Language::all()
            .iter()
            .map(|l| Opt::new(l.code(), l.native_name()))
            .collect();
        ui.choice("language", "", &env.lang, languages)
            .menu()
            .help(&t.ui.app_bar.language)
            .on_change(|_, code, cx| {
                cx.store(key::LANGUAGE, Some(code));
                cx.intent_with(intent::SET_LANGUAGE, serde_json::json!({ "lang": code }));
            });
        if crate::screens::ROUTES.contains(&WELCOME) {
            ui.button("help", format!("? {}", t.ui.app_bar.help))
                .help(&t.ui.app_bar.help_tip)
                .on_press(|_, cx| {
                    cx.effect(Effect::Navigate {
                        route: WELCOME.to_string(),
                        link: Vec::new(),
                    })
                });
        }
    }
}

#[cfg(test)]
mod tests;
