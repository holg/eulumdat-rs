//! The desktop app around the screens: the list of tools (from the app
//! core's registry), the screen shown, and what only the platform can do
//! for a screen (reports, the clipboard, links, saving files).

use std::sync::mpsc::{channel, Receiver};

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
    routes: Vec<&'static str>,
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
}

impl DesktopApp {
    pub fn new(env: Env) -> Self {
        Self {
            env,
            routes: eulumdat_app::screens::ROUTES.to_vec(),
            screen: None,
            reports: Vec::new(),
            note: String::new(),
            save_dir: None,
            wire: false,
            assets: Vec::new(),
        }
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
        let mut wanted: Option<&'static str> = None;
        egui::Panel::left("tools")
            .resizable(false)
            .exact_size(150.0)
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.strong("Candelabra");
                ui.add_space(6.0);
                let current = self.screen.as_ref().map(ScreenUi::route);
                for route in &self.routes {
                    let button = egui::Button::selectable(current == Some(*route), *route);
                    if ui.add(button).clicked() {
                        wanted = Some(*route);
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
                Effect::SaveFile { name, resource, .. } => {
                    let bytes = match screen.resource(&resource) {
                        Some(Resource::Text { text, .. }) => text.into_bytes(),
                        Some(Resource::Bytes { bytes, .. }) => bytes,
                        _ => continue,
                    };
                    self.note = save(&self.save_dir, &name, &bytes);
                }
                Effect::Toast { text, .. } => self.note = text,
                // a screen's link, a fragment's intents: nothing to do here yet
                other => self.note = serde_json::to_string(&other).unwrap_or_default(),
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
