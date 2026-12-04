//! The TM-25 ray viewer (eulumdat-bevy's `Tm25ViewerPlugin`, what tm25.eu
//! shows on the web) in the desktop app: the viewer runs in a window of its
//! own (driven by the app's event loop), the shared panel (`tm25-panel`)
//! in the main window. The panel's settings go into the viewer; what the
//! viewer read (its status and files) comes back into the panel.

use eulumdat_app::screens::tm25::{intent, Tm25Panel, Tm25View, ViewerState};
use eulumdat_app::ui::{Effect, Env, LinkPairs, Screen};
use eulumdat_bevy::host::HostedApp;

use crate::screen::ScreenUi;

/// The TM-25 tool: its panel, the file it shows, what it asked to save.
pub struct Tm25Tool {
    pub panel: ScreenUi,
    env: Env,
    path: Option<std::path::PathBuf>,
    /// The user closed the viewer's window (until a file is opened again).
    closed: bool,
    /// The viewer's loads, status and camera-view changes the panel has,
    /// and the settings the viewer has.
    seen: (u64, u64, u64),
    sent: Option<Tm25View>,
    /// A file only the viewer has, asked for (`lighttools` …).
    save: Option<String>,
    /// The kept rays are asked for by the goniometer.
    to_goniometer: bool,
    /// Where files are written without asking (scripted runs).
    pub save_dir: Option<std::path::PathBuf>,
    /// The panel's effects the app answers (saving a text file, another
    /// screen).
    pub pending: Vec<Effect>,
}

impl Tm25Tool {
    pub fn new(env: &Env, link: &LinkPairs) -> Self {
        let mut tool = Self {
            panel: ScreenUi::with_model(env.clone(), Tm25Panel::open(env, link)),
            env: env.clone(),
            path: None,
            closed: false,
            seen: (0, 0, 0),
            sent: None,
            save: None,
            to_goniometer: false,
            save_dir: None,
            pending: Vec::new(),
        };
        // a file named in the link (scripted runs: `file=…`, `sample=1`)
        if let Some((_, file)) = link.iter().find(|(k, _)| k == "file") {
            tool.open(std::path::PathBuf::from(file));
        } else if link.iter().any(|(k, _)| k == "sample") {
            if let Ok(path) = eulumdat_app::screens::tm25::sample_file() {
                tool.open(path);
            }
        }
        tool
    }

    pub fn set_env(&mut self, env: Env) {
        self.panel.set_env(env.clone());
        self.env = env;
    }

    /// Show this ray file (the viewer opens again with it).
    pub fn open(&mut self, path: std::path::PathBuf) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.path = Some(path);
        self.closed = false;
        self.seen = (0, 0, 0);
        self.sent = None;
        self.panel.update::<Tm25Panel>(|m| m.new_file(name));
    }

    /// The viewer for the event loop (none before a file, or after the user
    /// closed its window).
    pub fn wanted(&self) -> Option<crate::skyglow::Wanted> {
        let path = self.path.as_ref().filter(|_| !self.closed)?;
        let words = eulumdat_app::screens::welcome::Words::of(&self.env.lang);
        Some(crate::skyglow::Wanted::Tm25 {
            path: path.to_string_lossy().into_owned(),
            title: format!(
                "Candelabra · {} · {}",
                words.get("a4_3"),
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
        })
    }

    pub fn window_closed(&mut self) {
        self.closed = true;
    }

    /// The panel, and a line about the viewer's window.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let t = &self.env.locale.ui.tm25;
        if self.path.is_some() {
            ui.horizontal(|ui| {
                ui.weak(&t.window_note);
                if self.closed && ui.button(format!("✨ {}", t.open_window)).clicked() {
                    self.closed = false;
                }
            });
        }
        egui::ScrollArea::vertical()
            .id_salt("tm25_panel")
            .auto_shrink([false, false])
            .show(ui, |ui| self.panel.show(ui));
        for effect in self.panel.take_effects() {
            match effect {
                Effect::Intent { name, arg } if name == intent::OPEN => {
                    let picked = rfd::FileDialog::new()
                        .add_filter("TM-25 / LightTools", &["TM25RAY", "tm25ray", "ray", "RAY"])
                        .pick_file();
                    if let Some(path) = picked {
                        self.open(path);
                    }
                    let _ = arg;
                }
                Effect::Intent { name, .. } if name == intent::SAMPLE => {
                    if let Ok(path) = eulumdat_app::screens::tm25::sample_file() {
                        self.open(path);
                    }
                }
                Effect::Intent { name, arg } if name == intent::SAVE => {
                    self.save = arg.get("kind").and_then(|k| k.as_str()).map(str::to_string);
                }
                // the mixer's file: written where the viewer can stream it
                Effect::Intent { name, arg } if name == intent::OPEN_MIX => {
                    let text = |k: &str| arg.get(k).and_then(|v| v.as_str()).unwrap_or_default();
                    let bytes = match self.panel.resource(text("resource")) {
                        Some(eulumdat_app::ui::Resource::Bytes { bytes, .. }) => bytes,
                        _ => Vec::new(),
                    };
                    if !bytes.is_empty() {
                        let dir = std::env::temp_dir().join("candelabra");
                        let path = dir.join(text("name"));
                        if std::fs::create_dir_all(&dir).is_ok()
                            && std::fs::write(&path, bytes).is_ok()
                        {
                            self.open(path);
                        }
                    }
                }
                Effect::Intent { name, .. } if name == intent::GONIOMETER => {
                    self.to_goniometer = true;
                }
                other => self.pending.push(other),
            }
        }
    }

    /// After a frame of the viewer: the panel's settings into it, what it
    /// read into the panel, a file only it has saved. Whether the panel
    /// changed.
    pub fn follow(&mut self, hosted: &mut HostedApp) -> bool {
        let world = hosted.app.world_mut();
        if let Some(view) = self.panel.model(|m: &Tm25Panel| m.settings.clone()) {
            if self.sent.as_ref() != Some(&view) {
                let settings = serde_json::to_value(&view)
                    .ok()
                    .and_then(|v| serde_json::from_value(v).ok());
                if let Some(settings) = settings {
                    eulumdat_bevy::tm25::set_settings(world, settings);
                }
                self.sent = Some(view);
            }
        }
        let state = eulumdat_bevy::tm25::host_state(world, self.seen);
        self.seen = state.seen;
        let said = ViewerState {
            file: state.file,
            busy: state.busy,
            progress: state.progress,
            error: state.error,
            status: state.status,
            exports: state.exports,
            luminance: state.luminance,
            camera_view: state.camera_view,
        };
        let changed = self.panel.model(|m: &Tm25Panel| {
            let mut copy = m.clone();
            copy.take_viewer(said).then_some(copy)
        });
        let shown = matches!(changed, Some(Some(_)));
        if let Some(Some(model)) = changed {
            self.panel.update::<Tm25Panel>(|m| *m = model);
        }
        // the kept rays to the goniometer, which is shown next
        if std::mem::take(&mut self.to_goniometer) {
            if let Some(bytes) = eulumdat_bevy::tm25::host_file(world, "gonio") {
                let name = self
                    .panel
                    .model(|m: &Tm25Panel| m.file.clone())
                    .flatten()
                    .unwrap_or_else(|| "rays.TM25RAY".into());
                eulumdat_app::screens::goniometer::hand_over(&self.env.app, &name, bytes);
                self.pending.push(Effect::Navigate {
                    route: "goniometer".into(),
                    link: Vec::new(),
                });
            }
        }
        if let Some(kind) = self.save.take() {
            if let Some(bytes) = eulumdat_bevy::tm25::host_file(world, &kind) {
                let stem = self
                    .panel
                    .model(|m: &Tm25Panel| m.exports.as_ref().map(|e| e.name.clone()))
                    .flatten()
                    .unwrap_or_else(|| "rays".into());
                let name = match kind.as_str() {
                    "lighttools_sampled" => format!("{stem}_sampled.ray"),
                    _ => format!("{stem}.ray"),
                };
                let path = match &self.save_dir {
                    Some(dir) => Some(dir.join(&name)),
                    None => rfd::FileDialog::new().set_file_name(&name).save_file(),
                };
                if let Some(path) = path {
                    let _ = std::fs::write(path, bytes);
                }
            }
        }
        shown
    }
}
