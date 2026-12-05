//! The desktop app around the screens: the top panel (the shared part
//! `app-bar`: File and Project menus, appearance, units, observer,
//! language, Help), the list of tools (the app core's catalogue), the screen
//! shown, the state all tools share (the luminaire in work), and what only
//! the platform can do for a screen (reports, the clipboard, links, saving
//! files).

use std::sync::mpsc::{channel, Receiver};

use eulumdat_app::app::{AppCtx, Opened};
use eulumdat_app::screens::app_bar::{intent, AppBar};
use eulumdat_app::screens::catalog::{catalog, Group, Tool};
use eulumdat_app::settings::{Settings, Theme};
use eulumdat_app::ui::{Effect, Env, LinkPairs, Resource, Screen};

use crate::screen::ScreenUi;

/// A report being made: its file name, where the PDF arrives, and whether
/// the top panel asked for it (else the screen shown).
struct Report {
    name: String,
    pdf: Receiver<Result<Vec<u8>, String>>,
    of_bar: bool,
    /// Asked by the TM-25 tool's panel.
    of_tm25: bool,
}

/// The app's state.
pub struct DesktopApp {
    env: Env,
    /// The tools offered (the developer's gallery with them).
    pub developer: bool,
    screen: Option<ScreenUi>,
    /// The top panel (opened with the first frame, after the kept values
    /// are read).
    bar: Option<ScreenUi>,
    reports: Vec<Report>,
    /// A line about the last thing done for a screen (a report saved).
    pub note: String,
    /// Reports are written here without asking (scripted runs); else the
    /// user is asked where to save.
    pub save_dir: Option<std::path::PathBuf>,
    /// Events and patches go through JSON.
    pub wire: bool,
    /// Folders with the app's own files, looked in before the usual ones
    /// (`--assets DIR`).
    pub assets: Vec<std::path::PathBuf>,
    /// The file the small values screens keep between runs are written to
    /// (they are in the environment's `stored`); `None`: kept for this run
    /// only.
    pub store: Option<std::path::PathBuf>,
    /// Passing messages of a screen and until when they show (s).
    toasts: Vec<(String, f64)>,
    /// The open screen's state as link keys, as it last said them.
    pub link: LinkPairs,
    /// The Light scene, when it is the tool shown (the shell draws it).
    pub light: Option<crate::light_scene::LightSceneTool>,
    /// A designer's plan for the Light scene, taken when it opens.
    plan: Option<eulumdat_scene::scene::ScenePlan>,
    /// The globe, when it is the tool shown (the shell draws it).
    pub globe: Option<crate::globe::GlobeTool>,
    /// The Skyglow demo's panel, when it is the tool shown (the demo runs
    /// in a window of the event loop's).
    pub skyglow: Option<crate::skyglow::SkyglowTool>,
    /// The TM-25 viewer's panel, when it is the tool shown (the viewer runs
    /// in a window of the event loop's).
    pub tm25: Option<crate::tm25::Tm25Tool>,
    /// The 3D scene viewer's panel, when it is the tool shown (the viewer
    /// runs in a window of its own).
    pub scene3d: Option<crate::scene3d::Scene3dTool>,
    /// The greenhouse demo, when it is the tool shown (in a window of its
    /// own).
    pub greenhouse: Option<crate::greenhouse::GreenhouseTool>,
    /// gldf.icu's 3D viewer (where gldf-bevy is built in).
    pub gldf3d: Option<crate::gldf3d::Gldf3dTool>,
    /// The tool that asked for a place, put aside while the globe picks
    /// one (its state kept as it was).
    parked: Option<Parked>,
}

/// A tool put aside while the globe picks a place for it.
struct Parked {
    screen: Option<ScreenUi>,
    light: Option<crate::light_scene::LightSceneTool>,
}

/// How long a passing message shows (s).
const TOAST_SECS: f64 = 4.0;

/// The values kept in `file` (a JSON object of strings); nothing when it is
/// not there or not that.
pub fn read_store(file: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Where the app keeps its small values on this system.
pub fn store_file() -> Option<std::path::PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(std::path::PathBuf::from);
    let folder = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else if cfg!(windows) {
        var("APPDATA")?
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(folder.join("Candelabra").join("store.json"))
}

impl DesktopApp {
    pub fn new(env: Env) -> Self {
        Self {
            env,
            developer: true,
            screen: None,
            bar: None,
            reports: Vec::new(),
            note: String::new(),
            save_dir: None,
            wire: false,
            assets: Vec::new(),
            store: None,
            toasts: Vec::new(),
            link: Vec::new(),
            light: None,
            plan: None,
            globe: None,
            skyglow: None,
            tm25: None,
            scene3d: None,
            greenhouse: None,
            gldf3d: None,
            parked: None,
        }
    }

    /// Keep the screens' small values in `file`: what it holds now is the
    /// environment's from here on.
    pub fn keep_in(&mut self, file: std::path::PathBuf) {
        self.env.stored = read_store(&file);
        self.store = Some(file);
    }

    /// Show the screen of `route`, in the state of a link.
    pub fn open(&mut self, route: &str, link: &LinkPairs) -> bool {
        self.globe = None;
        self.skyglow = None;
        self.scene3d = None;
        self.greenhouse = None;
        self.tm25 = None;
        {
            self.gldf3d = None;
        }
        self.parked = None;
        // gldf.icu's 3D viewer is the shell's own (its window, the panel here)
        if route == eulumdat_app::screens::catalog::GLDF_3D {
            self.screen = None;
            self.light = None;
            self.gldf3d = Some(crate::gldf3d::Gldf3dTool::new(&self.env, link));
            return true;
        }
        // the TM-25 viewer is the shell's own (the rays drawn beside the
        // panel by the Light scene's engine)
        if route == eulumdat_app::screens::catalog::TM25 {
            self.screen = None;
            self.light = None;
            let mut tool = crate::tm25::Tm25Tool::new(&self.env, link);
            tool.save_dir = self.save_dir.clone();
            self.tm25 = Some(tool);
            return true;
        }
        // the greenhouse demo is the shell's own (its window)
        if route == eulumdat_app::screens::catalog::GREENHOUSE {
            self.screen = None;
            self.light = None;
            self.greenhouse = Some(crate::greenhouse::GreenhouseTool::new(&self.env));
            return true;
        }
        // the 3D scene viewer is the shell's own (its window, the panel here)
        if route == eulumdat_app::screens::catalog::SCENE3D {
            self.screen = None;
            self.light = None;
            self.scene3d = Some(crate::scene3d::Scene3dTool::new(&self.env, link));
            return true;
        }
        // the Skyglow demo is the shell's own (its window, the panel here)
        if route == eulumdat_app::screens::catalog::SKYGLOW {
            self.screen = None;
            self.light = None;
            self.skyglow = Some(crate::skyglow::SkyglowTool::new(&self.env, link));
            return true;
        }
        // the globe is the shell's own
        if route == eulumdat_app::screens::catalog::GLOBE {
            self.screen = None;
            self.light = None;
            self.globe = Some(crate::globe::GlobeTool::new(&self.env, link, None));
            return true;
        }
        // the Light scene is the shell's own
        if route == eulumdat_app::screens::catalog::LIGHT_SCENE {
            self.screen = None;
            let mut light = crate::light_scene::LightSceneTool::new(&self.env, link);
            if let Some(plan) = self.plan.take() {
                light.set_plan(plan);
            }
            self.light = Some(light);
            return true;
        }
        self.light = None;
        self.screen = ScreenUi::open(route, self.env.clone(), link);
        if let Some(screen) = &mut self.screen {
            screen.wire = self.wire;
            screen.assets.splice(0..0, self.assets.iter().cloned());
        }
        self.screen.is_some()
    }

    /// What the tools share: the luminaire in work, the sensors at hand.
    pub fn app(&self) -> &AppCtx {
        &self.env.app
    }

    /// The settings kept (the appearance and the language the app starts
    /// in, the units and the observer of the tools).
    pub fn settings(&self) -> Settings {
        Settings::from_stored(&self.env.stored)
    }

    /// Keep the user's projects in `folder` (files the app owns); opened
    /// files join the project in use from now on.
    pub fn use_projects(&mut self, folder: std::path::PathBuf) {
        let mut projects = eulumdat_app::projects::Projects::kept_in(std::sync::Arc::new(
            eulumdat_app::projects::Folder::new(folder),
        ));
        projects.untitled = self.env.locale.dashboard.projects.untitled.clone();
        self.env.app.set_projects(projects);
    }

    /// Every screen in another language (the top panel's language menu).
    pub fn set_language(&mut self, code: &str) {
        let mut env = Env::new(code);
        env.dark = self.env.dark;
        env.compact = self.env.compact;
        env.decimal_comma = self.env.decimal_comma;
        env.today = self.env.today.clone();
        env.caps = self.env.caps.clone();
        env.stored = self.env.stored.clone();
        env.app = self.env.app.clone();
        self.env = env;
        let untitled = self.env.locale.dashboard.projects.untitled.clone();
        self.env.app.update(|s| s.projects.untitled = untitled);
        for screen in [&mut self.screen, &mut self.bar].into_iter().flatten() {
            screen.set_env(self.env.clone());
        }
        if let Some(light) = &mut self.light {
            light.set_env(self.env.clone());
        }
        if let Some(globe) = &mut self.globe {
            globe.set_env(self.env.clone());
        }
        if let Some(skyglow) = &mut self.skyglow {
            skyglow.set_env(self.env.clone());
        }
        if let Some(tm25) = &mut self.tm25 {
            tm25.set_env(self.env.clone());
        }
        if let Some(scene3d) = &mut self.scene3d {
            scene3d.set_env(self.env.clone());
        }
        if let Some(greenhouse) = &mut self.greenhouse {
            greenhouse.set_env(self.env.clone());
        }
        if let Some(gldf3d) = &mut self.gldf3d {
            gldf3d.set_env(self.env.clone());
        }
    }

    /// The Bevy demo the event loop is to run in its own window (the
    /// Skyglow tool's, while it is shown).
    pub fn bevy_wanted(&self) -> Option<crate::skyglow::Wanted> {
        let wanted = self
            .skyglow
            .as_ref()
            .and_then(crate::skyglow::SkyglowTool::wanted)
            .or_else(|| {
                self.scene3d
                    .as_ref()
                    .and_then(crate::scene3d::Scene3dTool::wanted)
            })
            .or_else(|| {
                self.greenhouse
                    .as_ref()
                    .and_then(crate::greenhouse::GreenhouseTool::wanted)
            });
        let wanted = wanted.or_else(|| {
            self.gldf3d
                .as_ref()
                .and_then(crate::gldf3d::Gldf3dTool::wanted)
        });
        wanted
    }

    /// The user closed the demo's window.
    pub fn bevy_window_closed(&mut self) {
        if let Some(skyglow) = &mut self.skyglow {
            skyglow.window_closed();
        }
        if let Some(scene3d) = &mut self.scene3d {
            scene3d.window_closed();
        }
        if let Some(greenhouse) = &mut self.greenhouse {
            greenhouse.window_closed();
        }
        if let Some(gldf3d) = &mut self.gldf3d {
            gldf3d.window_closed();
        }
    }

    /// A line on what a tool the shell draws itself has (timed runs print
    /// it: a check without looking at the window).
    pub fn tool_report(&self) -> Option<String> {
        let tm25 = self.tm25.as_ref()?;
        tm25.panel
            .model(|m: &eulumdat_app::screens::tm25::Tm25Panel| {
                let info = m.info.as_ref().map_or("not read".to_string(), |i| {
                    format!(
                        "{} rays, {} kept, {:.3} {}, spectrum {}",
                        i.rays,
                        i.kept,
                        i.flux,
                        i.unit,
                        if i.spectrum.is_empty() {
                            "none"
                        } else {
                            &i.spectrum
                        }
                    )
                });
                let files = m.exports.as_ref().map_or(String::new(), |e| {
                    format!(
                        ", files: ldt {} B, ies {} B, atla {} B{}{}",
                        e.ldt.len(),
                        e.ies.len(),
                        e.atla_xml.len(),
                        if e.spd.is_some() { ", spd" } else { "" },
                        if e.lighttools {
                            ", LightTools .ray"
                        } else {
                            ""
                        }
                    )
                });
                format!(
                    "tm25: {} · {info}{files}{}",
                    m.file.as_deref().unwrap_or("no file"),
                    if m.error.is_empty() {
                        String::new()
                    } else {
                        format!(" · error {}", m.error)
                    }
                )
            })
    }

    /// The tool of the Bevy window follows its app (the 3D scene's
    /// settings into it). Whether the main window should draw again.
    pub fn follow_bevy(&mut self, hosted: &mut eulumdat_bevy::host::HostedApp) -> bool {
        if let Some(tool) = &mut self.scene3d {
            tool.follow(hosted);
        }
        false
    }

    /// A tool asked for a place: it is put aside, the globe picks one.
    fn ask_place(&mut self) {
        let route = match (&self.light, &self.screen) {
            (Some(_), _) => eulumdat_app::screens::catalog::LIGHT_SCENE.to_string(),
            (None, Some(s)) => s.route().to_string(),
            _ => return,
        };
        let title = self
            .tools()
            .into_iter()
            .find(|t| t.route == route)
            .map_or(route, |t| t.title);
        self.parked = Some(Parked {
            screen: self.screen.take(),
            light: self.light.take(),
        });
        self.globe = Some(crate::globe::GlobeTool::new(
            &self.env,
            &Vec::new(),
            Some(title),
        ));
    }

    /// Back to the tool that asked, with the place when one was chosen.
    fn back_with(&mut self, place: Option<eulumdat_app::screens::light_scene::Place>) {
        self.globe = None;
        let Some(parked) = self.parked.take() else {
            return;
        };
        self.screen = parked.screen;
        self.light = parked.light;
        let Some(place) = place.and_then(|p| serde_json::to_value(p).ok()) else {
            return;
        };
        if let Some(light) = &mut self.light {
            light.panel.tell("place", place);
        } else if let Some(screen) = &mut self.screen {
            screen.tell("place", place);
        }
    }

    /// The top panel, opened when it is first wanted.
    fn bar(&mut self) -> Option<&mut ScreenUi> {
        if self.bar.is_none() {
            self.bar = ScreenUi::open(AppBar::ROUTE, self.env.clone(), &Vec::new());
            if let Some(bar) = &mut self.bar {
                bar.wire = self.wire;
            }
        }
        self.bar.as_mut()
    }

    /// The tools on offer, in the user's language.
    pub fn tools(&self) -> Vec<Tool> {
        catalog(&self.env, self.developer)
    }

    /// Open a file for the app (a document handed to it, a file dropped on
    /// a screen that takes none): a luminaire becomes the one in work, a
    /// sensor joins the sensors. Says what happened in the note.
    pub fn open_file(&mut self, path: &std::path::Path) -> bool {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let opened = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| self.env.app.open_file(&name, &bytes));
        match opened {
            Ok(Opened::Luminaire) => {
                self.note = name;
                true
            }
            Ok(Opened::Sensor) => {
                self.note = format!("{}: {name}", self.env.locale.ui.sensor.tab);
                true
            }
            Ok(Opened::Spectrum | Opened::Project) => {
                self.note = name;
                true
            }
            Err(why) => {
                self.note = why;
                false
            }
        }
    }

    pub fn screen(&self) -> Option<&ScreenUi> {
        self.screen.as_ref()
    }

    pub fn screen_mut(&mut self) -> Option<&mut ScreenUi> {
        self.screen.as_mut()
    }

    /// Reports are still being made, a picture of a tool is due.
    pub fn busy(&self) -> bool {
        !self.reports.is_empty()
            || self
                .globe
                .as_ref()
                .is_some_and(crate::globe::GlobeTool::busy)
            || self.tm25.as_ref().is_some_and(crate::tm25::Tm25Tool::busy)
    }

    /// The whole window: the top panel, the tools on the left, the screen
    /// beside them.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        if dark != self.env.dark {
            // the diagrams follow the theme
            self.env.dark = dark;
            for screen in [&mut self.screen, &mut self.bar].into_iter().flatten() {
                screen.set_env(self.env.clone());
            }
            if let Some(light) = &mut self.light {
                light.set_env(self.env.clone());
            }
        }
        if let Some(bar) = self.bar() {
            egui::Panel::top("app_bar").show(ui, |ui| {
                ui.add_space(4.0);
                bar.show(ui);
                ui.add_space(2.0);
            });
        }
        // files dropped on the window that the screen shown does not take
        // are the app's: a luminaire to work on, a sensor
        let dropped: Vec<std::path::PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        for path in dropped {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !self.screen.as_ref().is_some_and(|s| s.takes_file(&name)) {
                self.open_file(&path);
            }
        }
        let mut wanted: Option<&'static str> = None;
        let tools = self.tools();
        let luminaire = self.env.app.luminaire().map(|l| l.name);
        egui::Panel::left("tools")
            .resizable(false)
            .exact_size(190.0)
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.strong("Candelabra");
                // the luminaire all tools work on
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(luminaire.as_deref().unwrap_or("–"))
                            .small()
                            .weak(),
                    )
                    .truncate(),
                );
                let gldf3d = self.gldf3d.is_some();
                let current = match (&self.light, &self.globe, &self.skyglow) {
                    _ if gldf3d => Some(eulumdat_app::screens::catalog::GLDF_3D),
                    _ if self.tm25.is_some() => Some(eulumdat_app::screens::catalog::TM25),
                    _ if self.scene3d.is_some() => Some(eulumdat_app::screens::catalog::SCENE3D),
                    _ if self.greenhouse.is_some() => {
                        Some(eulumdat_app::screens::catalog::GREENHOUSE)
                    }
                    (_, _, Some(_)) => Some(eulumdat_app::screens::catalog::SKYGLOW),
                    (_, Some(_), None) => Some(eulumdat_app::screens::catalog::GLOBE),
                    (Some(_), None, None) => Some(eulumdat_app::screens::catalog::LIGHT_SCENE),
                    (None, None, None) => self.screen.as_ref().map(ScreenUi::route),
                };
                for group in Group::ALL {
                    let of_group: Vec<&Tool> = tools.iter().filter(|t| t.group == group).collect();
                    if of_group.is_empty() {
                        continue;
                    }
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(
                        egui::RichText::new(group.title(&self.env)).small().weak(),
                    ));
                    for tool in of_group {
                        let label = format!("{} {}", tool.icon, tool.title);
                        let button = egui::Button::selectable(current == Some(tool.route), label);
                        if ui.add(button).on_hover_text(&tool.about).clicked() {
                            wanted = Some(tool.route);
                        }
                    }
                }
                if !self.note.is_empty() {
                    ui.add_space(12.0);
                    ui.add(egui::Label::new(egui::RichText::new(&self.note).small().weak()).wrap());
                }
            });
        egui::CentralPanel::default().show(ui, |ui| self.content(ui));
        if let Some(route) = wanted {
            self.open(route, &Vec::new());
        }
        self.run_effects(ui.ctx());
        self.finish_reports(ui.ctx());
        self.show_toasts(ui.ctx());
    }

    /// The screen's passing messages, at the foot of the window.
    fn show_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.toasts.retain(|(_, until)| *until > now);
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("toasts"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -24.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                for (text, _) in &self.toasts {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(text.as_str());
                    });
                }
            });
        // (they go by themselves)
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }

    /// The screen alone (no list of tools), scrolled.
    pub fn content(&mut self, ui: &mut egui::Ui) {
        if let Some(skyglow) = &mut self.skyglow {
            skyglow.show(ui);
            return;
        }
        if let Some(tm25) = &mut self.tm25 {
            tm25.show(ui);
            return;
        }
        if let Some(scene3d) = &mut self.scene3d {
            scene3d.show(ui);
            return;
        }
        if let Some(greenhouse) = &mut self.greenhouse {
            greenhouse.show(ui);
            return;
        }
        if let Some(gldf3d) = &mut self.gldf3d {
            gldf3d.show(ui);
            return;
        }
        if let Some(globe) = &mut self.globe {
            match globe.show(ui) {
                Some(crate::globe::Outcome::Go(route, link)) => {
                    self.open(&route, &link);
                }
                Some(crate::globe::Outcome::Picked(place)) => self.back_with(Some(place)),
                Some(crate::globe::Outcome::Cancelled) => self.back_with(None),
                None => {}
            }
            return;
        }
        if let Some(light) = &mut self.light {
            let app = self.env.app.clone();
            let go = light.show(ui, &app);
            if std::mem::take(&mut light.wants_place) {
                self.ask_place();
            } else if let Some((route, link)) = go {
                self.open(&route, &link);
            }
            return;
        }
        match &mut self.screen {
            Some(screen) => {
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| screen.show(ui));
            }
            None => {
                ui.weak("Choose a tool on the left.");
            }
        }
    }

    /// What the top panel and the screen asked for since the last frame.
    pub fn run_effects(&mut self, ctx: &egui::Context) {
        let mut go: Option<(String, LinkPairs)> = None;
        let mut language: Option<String> = None;
        let mut place = false;
        for of_bar in [true, false] {
            let slot = if of_bar {
                &mut self.bar
            } else {
                &mut self.screen
            };
            let Some(mut screen) = slot.take() else {
                continue;
            };
            for effect in screen.take_effects() {
                match self.answer(effect, &mut screen, of_bar, ctx) {
                    Some(Asked::Go(route, link)) => go = Some((route, link)),
                    Some(Asked::Language(code)) => language = Some(code),
                    Some(Asked::Place) => place = true,
                    None => {}
                }
            }
            // (put back unless a language change replaced the slot)
            let slot = if of_bar {
                &mut self.bar
            } else {
                &mut self.screen
            };
            if slot.is_none() {
                *slot = Some(screen);
            }
        }
        // the TM-25 panel's files and navigation, answered as a screen's
        if let Some(mut tool) = self.tm25.take() {
            for effect in std::mem::take(&mut tool.pending) {
                let reports = self.reports.len();
                if let Some(Asked::Go(route, link)) =
                    self.answer(effect, &mut tool.panel, false, ctx)
                {
                    go = Some((route, link));
                }
                // (a report it asked for is told to it)
                for report in self.reports.iter_mut().skip(reports) {
                    report.of_tm25 = true;
                }
            }
            if self.tm25.is_none() {
                self.tm25 = Some(tool);
            }
        }
        // the 3D viewer's panel: another screen (the GLDF editor)
        if let Some(mut tool) = self.gldf3d.take() {
            for effect in std::mem::take(&mut tool.pending) {
                if let Some(Asked::Go(route, link)) =
                    self.answer(effect, &mut tool.panel, false, ctx)
                {
                    go = Some((route, link));
                }
            }
            if self.gldf3d.is_none() {
                self.gldf3d = Some(tool);
            }
        }
        if let Some(code) = language {
            self.set_language(&code);
        }
        if place {
            self.ask_place();
        }
        if let Some((route, link)) = go {
            if !self.open(&route, &link) {
                self.note = format!("no screen {route}");
            }
        }
    }

    /// One effect of the panel or the screen; what the app must do after
    /// the screens are back in their places.
    fn answer(
        &mut self,
        effect: Effect,
        screen: &mut ScreenUi,
        of_bar: bool,
        ctx: &egui::Context,
    ) -> Option<Asked> {
        let now = ctx.input(|i| i.time);
        match effect {
            Effect::Report { name, typst } => match screen.resource(&typst) {
                // Typst compiles on a thread of its own
                Some(Resource::Text { text: source, .. }) => {
                    let (tx, rx) = channel();
                    let repaint = ctx.clone();
                    std::thread::spawn(move || {
                        let pdf =
                            eulumdat_typst::compile_to_pdf(&source).map_err(|e| e.to_string());
                        let _ = tx.send(pdf);
                        repaint.request_repaint();
                    });
                    self.reports.push(Report {
                        name,
                        pdf: rx,
                        of_bar,
                        of_tm25: false,
                    });
                }
                _ => screen.tell(
                    "report",
                    serde_json::json!({"ok": false, "error": "no source"}),
                ),
            },
            Effect::CopyText { text } => ctx.copy_text(text),
            Effect::OpenUrl { url } => ctx.open_url(egui::OpenUrl::new_tab(url)),
            // (a desktop shares a file by saving it where the user says)
            Effect::SaveFile {
                name,
                mime,
                resource,
            }
            | Effect::Share {
                name,
                mime,
                resource,
            } => {
                // (a picture drawn as SVG and wanted as a PNG is drawn)
                let drawn = (mime == "image/png")
                    .then(|| screen.picture_png(&resource, 2.0))
                    .flatten();
                let bytes = match (drawn, screen.resource(&resource)) {
                    (Some(png), _) => png,
                    (None, Some(Resource::Text { text, .. })) => text.into_bytes(),
                    (None, Some(Resource::Bytes { bytes, .. })) => bytes,
                    _ => return None,
                };
                self.note = save(&self.save_dir, &name, &bytes);
            }
            Effect::Toast { text, .. } => {
                self.toasts.push((text, now + TOAST_SECS));
                ctx.request_repaint();
            }
            Effect::Store { key, value } => {
                match value {
                    Some(value) => self.env.stored.insert(key, value),
                    None => self.env.stored.remove(&key),
                };
                if let Some(file) = &self.store {
                    if let Some(folder) = file.parent() {
                        let _ = std::fs::create_dir_all(folder);
                    }
                    let text = serde_json::to_string_pretty(&self.env.stored);
                    if let Err(error) = std::fs::write(file, text.unwrap_or_default()) {
                        self.note = format!("{}: {error}", file.display());
                    }
                }
            }
            Effect::OpenFile {
                node,
                accept,
                multiple,
            } => screen.pick_files(&node, &accept, multiple),
            Effect::Navigate { route, link } => return Some(Asked::Go(route, link)),
            // (no address bar here: kept for whoever asks)
            Effect::SetLink { pairs } => {
                if !of_bar {
                    self.link = pairs;
                }
            }
            // bytes for the screen are the renderer's own business
            Effect::ReadFile { .. } | Effect::Fetch { .. } => {}
            Effect::Intent { name, arg } => {
                let text = |key: &str| {
                    arg.get(key)
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string()
                };
                match name.as_str() {
                    // the top panel's: the appearance, the language
                    intent::SET_THEME if of_bar => {
                        ctx.set_theme(theme_preference(
                            Theme::from_id(&text("theme")).unwrap_or_default(),
                        ));
                    }
                    intent::SET_LANGUAGE if of_bar => return Some(Asked::Language(text("lang"))),
                    // a place from the globe (Daylight & Sky, the moon …)
                    "pick_place" | "pick_site" if !of_bar => return Some(Asked::Place),
                    // a designer's design in the Light scene
                    "open_light_scene" | "open_floor_scene" => {
                        if let Some(plan) = self.scene_plan_of(&name, &arg, screen) {
                            self.plan = Some(plan);
                            return Some(Asked::Go(
                                eulumdat_app::screens::catalog::LIGHT_SCENE.to_string(),
                                Vec::new(),
                            ));
                        }
                    }
                    // a fragment's host would know: here it is only said
                    _ => self.note = format!("{name} {arg}"),
                }
            }
        }
        None
    }

    /// The plan a designer asks the Light scene to show (the Interior
    /// designer's room or floor, the Street designer's street).
    fn scene_plan_of(
        &self,
        name: &str,
        arg: &serde_json::Value,
        screen: &ScreenUi,
    ) -> Option<eulumdat_scene::scene::ScenePlan> {
        use eulumdat_app::screens::interior::InteriorDesigner;
        if name == "open_floor_scene" {
            return screen
                .model(|m: &InteriorDesigner| m.floor.scene_plan(&self.env))
                .flatten();
        }
        if let Some(plan) = screen.model(|m: &InteriorDesigner| m.scene_plan()) {
            return plan;
        }
        if let Some(plan) =
            screen.model(|m: &eulumdat_app::screens::outdoor::OutdoorDesigner| m.scene_plan())
        {
            return plan;
        }
        let ldt = self.env.app.luminaire()?.ldt;
        eulumdat_app::screens::street::scene_plan_of(arg, &ldt)
    }

    /// One pass of the Light scene's tracer (after a frame was drawn: the
    /// next one shows it).
    pub fn trace(&mut self, gpu: &crate::paint::Gpu, painter: &mut crate::paint::Painter) {
        if let Some(light) = &mut self.light {
            light.trace(gpu, painter);
        }
        if let Some(globe) = &mut self.globe {
            globe.draw(gpu, painter);
        }
        if let Some(tm25) = &mut self.tm25 {
            tm25.draw(gpu, painter);
        }
    }

    /// Reports that are made: saved, and their screen told.
    fn finish_reports(&mut self, ctx: &egui::Context) {
        let mut done = Vec::new();
        self.reports.retain(|report| match report.pdf.try_recv() {
            Ok(result) => {
                done.push((report.name.clone(), result, report.of_bar, report.of_tm25));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                done.push((
                    report.name.clone(),
                    Err("the report's work ended".into()),
                    report.of_bar,
                    report.of_tm25,
                ));
                false
            }
        });
        for (name, result, of_bar, of_tm25) in done {
            let answer = match result {
                Ok(pdf) => {
                    self.note = save(&self.save_dir, &name, &pdf);
                    serde_json::json!({"ok": true})
                }
                Err(error) => {
                    self.note = format!("{name}: {error}");
                    serde_json::json!({"ok": false, "error": error})
                }
            };
            if of_tm25 {
                if let Some(tool) = &mut self.tm25 {
                    tool.panel.tell("report", answer);
                }
                ctx.request_repaint();
                continue;
            }
            let screen = if of_bar {
                &mut self.bar
            } else {
                &mut self.screen
            };
            if let Some(screen) = screen {
                screen.tell("report", answer);
            }
            ctx.request_repaint();
        }
    }
}

/// What a screen's effect leaves the app to do once the screens are back.
enum Asked {
    Go(String, LinkPairs),
    Language(String),
    /// The screen asks for a place (the globe picks it).
    Place,
}

/// The window's appearance for a kept setting.
pub fn theme_preference(theme: Theme) -> egui::ThemePreference {
    match theme {
        Theme::System => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    }
}

/// Write `bytes` as `name`: into `dir` when given, else where the user says.
fn save(dir: &Option<std::path::PathBuf>, name: &str, bytes: &[u8]) -> String {
    let path = match dir {
        Some(dir) => Some(dir.join(name)),
        None => rfd::FileDialog::new().set_file_name(name).save_file(),
    };
    match path {
        Some(path) => match std::fs::write(&path, bytes) {
            Ok(()) => format!("{} ({} kB)", path.display(), bytes.len() / 1024),
            Err(e) => format!("{}: {e}", path.display()),
        },
        None => String::new(),
    }
}
