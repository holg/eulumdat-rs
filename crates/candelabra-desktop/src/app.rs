//! The desktop app around the screens: the list of tools (the app core's
//! catalogue), the screen shown, the state all tools share (the luminaire
//! in work), and what only the platform can do for a screen (reports, the
//! clipboard, links, saving files).

use std::sync::mpsc::{channel, Receiver};

use eulumdat_app::app::{AppCtx, Opened};
use eulumdat_app::screens::catalog::{catalog, Group, Tool};
use eulumdat_app::ui::{Effect, Env, LinkPairs, Resource};

use crate::screen::ScreenUi;

/// A report being made: its file name and where the PDF arrives.
struct Report {
    name: String,
    pdf: Receiver<Result<Vec<u8>, String>>,
}

/// The app's state.
pub struct DesktopApp {
    env: Env,
    /// The tools offered (the developer's gallery with them).
    pub developer: bool,
    screen: Option<ScreenUi>,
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
            reports: Vec::new(),
            note: String::new(),
            save_dir: None,
            wire: false,
            assets: Vec::new(),
            store: None,
            toasts: Vec::new(),
            link: Vec::new(),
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

    /// Reports are still being made.
    pub fn busy(&self) -> bool {
        !self.reports.is_empty()
    }

    /// The whole window: the tools on the left, the screen beside them.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        if dark != self.env.dark {
            // the diagrams follow the theme
            self.env.dark = dark;
            if let Some(screen) = &mut self.screen {
                screen.set_env(self.env.clone());
            }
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
                let current = self.screen.as_ref().map(ScreenUi::route);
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

    /// What the screen asked for since the last frame.
    pub fn run_effects(&mut self, ctx: &egui::Context) {
        let Some(screen) = &mut self.screen else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let mut go: Option<(String, LinkPairs)> = None;
        for effect in screen.take_effects() {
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
                        self.reports.push(Report { name, pdf: rx });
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
                        _ => continue,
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
                Effect::Navigate { route, link } => go = Some((route, link)),
                // (no address bar here: kept for whoever asks)
                Effect::SetLink { pairs } => self.link = pairs,
                // bytes for the screen are the renderer's own business
                Effect::ReadFile { .. } | Effect::Fetch { .. } => {}
                // a fragment's host would know: here it is only said
                Effect::Intent { name, arg } => self.note = format!("{name} {arg}"),
            }
        }
        if let Some((route, link)) = go {
            if !self.open(&route, &link) {
                self.note = format!("no screen {route}");
            }
        }
    }

    /// Reports that are made: saved, and their screen told.
    fn finish_reports(&mut self, ctx: &egui::Context) {
        let mut done = Vec::new();
        self.reports.retain(|report| match report.pdf.try_recv() {
            Ok(result) => {
                done.push((report.name.clone(), result));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                done.push((report.name.clone(), Err("the report's work ended".into())));
                false
            }
        });
        for (name, result) in done {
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
            if let Some(screen) = &mut self.screen {
                screen.tell("report", answer);
            }
            ctx.request_repaint();
        }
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
