//! The Skyglow demo (eulumdat-bevy's `SkyglowPlugin`) in the desktop app:
//! the demo runs in a window of its own (Bevy wants its own surface; the
//! app's event loop drives it, see `main.rs`), the shared panel
//! (`skyglow-panel`: scene, keys, the castle's credits) in the main window.

use eulumdat_app::screens::skyglow::{scene_files, SkyglowPanel, SCENES};
use eulumdat_app::ui::{Effect, Env, LinkPairs, Screen};

use crate::screen::ScreenUi;

/// The folder with the scene files: `CANDELABRA_BEVY_ASSETS`, beside the
/// program (`assets/bevy`), the app bundle's resources, else the
/// repository's (a build from the source).
pub fn assets() -> Option<std::path::PathBuf> {
    let mut folders = Vec::new();
    if let Some(dir) = std::env::var_os("CANDELABRA_BEVY_ASSETS") {
        folders.push(std::path::PathBuf::from(dir));
    }
    if let Some(exe) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
    {
        folders.push(exe.join("assets").join("bevy"));
        folders.push(exe.join("../Resources/bevy-assets"));
    }
    folders.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../eulumdat-bevy/assets"));
    folders.into_iter().find(|f| f.is_dir())
}

/// The scenes whose files are in `folder`.
fn available(folder: Option<&std::path::Path>) -> Vec<String> {
    SCENES
        .iter()
        .filter(|s| {
            let files = scene_files(s);
            files.is_empty() || folder.is_some_and(|f| files.iter().all(|n| f.join(n).is_file()))
        })
        .map(|s| s.to_string())
        .collect()
}

/// What the app's event loop is asked to run in a Bevy tool's window.
#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    /// The Skyglow demo with a scene (its files in `assets`).
    Skyglow {
        scene: String,
        assets: Option<String>,
        title: String,
    },
    /// The TM-25 viewer with a ray file.
    Tm25 { path: String, title: String },
    /// eulumdat-bevy's 3D scene viewer, lit by the app's luminaire.
    Scene3d { title: String },
    /// eulumdat-bevy's greenhouse demo.
    Greenhouse { title: String },
    /// gldf.icu's 3D viewer with a variant of a GLDF (the GLDF editor's
    /// document as it would be saved; another revision opens it again).
    Gldf {
        gldf: Shared,
        variant: usize,
        title: String,
    },
}

/// A file's bytes shared with the event loop, the same when made for the
/// same revision (compared without reading them: the loop asks every frame).
#[derive(Clone)]
pub struct Shared {
    pub rev: u64,
    pub bytes: std::sync::Arc<Vec<u8>>,
}

impl PartialEq for Shared {
    fn eq(&self, other: &Self) -> bool {
        self.rev == other.rev && std::sync::Arc::ptr_eq(&self.bytes, &other.bytes)
    }
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "rev {} ({} bytes)", self.rev, self.bytes.len())
    }
}

impl Wanted {
    /// The window's title.
    pub fn title(&self) -> &str {
        match self {
            Self::Skyglow { title, .. }
            | Self::Tm25 { title, .. }
            | Self::Scene3d { title }
            | Self::Greenhouse { title }
            | Self::Gldf { title, .. } => title,
        }
    }
}

/// The Skyglow tool: its panel and the demo it wants shown.
pub struct SkyglowTool {
    pub panel: ScreenUi,
    env: Env,
    assets: Option<std::path::PathBuf>,
    /// The user closed the demo's window (until the panel opens it again).
    closed: bool,
}

impl SkyglowTool {
    pub fn new(env: &Env, link: &LinkPairs) -> Self {
        let assets = assets();
        let mut model = SkyglowPanel::open(env, link);
        model.available = available(assets.as_deref());
        if !model.available.contains(&model.scene) {
            model.scene = "urban".into();
        }
        Self {
            panel: ScreenUi::with_model(env.clone(), model),
            env: env.clone(),
            assets,
            closed: false,
        }
    }

    pub fn set_env(&mut self, env: Env) {
        self.panel.set_env(env.clone());
        self.env = env;
    }

    /// The demo for the event loop (none after the user closed its window).
    pub fn wanted(&self) -> Option<Wanted> {
        if self.closed {
            return None;
        }
        let scene = self.panel.model(|m: &SkyglowPanel| m.scene.clone())?;
        let words = eulumdat_app::screens::welcome::Words::of(&self.env.lang);
        Some(Wanted::Skyglow {
            title: format!(
                "Candelabra · {} · {}",
                words.get("a3_4"),
                SkyglowPanel::scene_name(&self.env, &scene)
            ),
            scene,
            assets: self
                .assets
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
        })
    }

    /// The user closed the demo's window.
    pub fn window_closed(&mut self) {
        self.closed = true;
    }

    /// The panel, and a line about the demo's window.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let t = &self.env.locale.ui.skyglow;
        ui.horizontal(|ui| {
            ui.weak(&t.window_note);
            if self.closed && ui.button(format!("🌌 {}", t.open_window)).clicked() {
                self.closed = false;
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("skyglow_panel")
            .auto_shrink([false, false])
            .show(ui, |ui| self.panel.show(ui));
        for effect in self.panel.take_effects() {
            // a scene chosen: the demo opens again with it
            if let Effect::Intent { name, .. } = effect {
                if name == eulumdat_app::screens::skyglow::intent::SCENE {
                    self.closed = false;
                }
            }
        }
    }
}
