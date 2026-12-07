//! eulumdat-bevy's 3D scene viewer (a room, a road, a parking lot, an
//! outdoor area lit by the app's luminaire; the web's 3D Scene tab) in the
//! desktop app: the viewer runs in a window of its own (driven by the app's
//! event loop), the shared panel (`scene3d-panel`) in the main window. The
//! viewer follows the panel's settings and the app's luminaire.

use eulumdat_app::app::CandelabraExt;
use eulumdat_app::screens::scene3d::Scene3dPanel;
use eulumdat_app::ui::{Env, LinkPairs, Screen};
use eulumdat_bevy::host::HostedApp;

use crate::screen::ScreenUi;

/// The 3D scene tool: its panel and what the viewer has.
pub struct Scene3dTool {
    pub panel: ScreenUi,
    env: Env,
    /// The user closed the viewer's window (until the panel opens it again).
    closed: bool,
    /// The settings (JSON) and the luminaire (the app's revision) the
    /// viewer has.
    sent: Option<String>,
    luminaire: Option<u64>,
}

impl Scene3dTool {
    pub fn new(env: &Env, link: &LinkPairs) -> Self {
        Self {
            panel: ScreenUi::with_model(env.clone(), Scene3dPanel::open(env, link)),
            env: env.clone(),
            closed: false,
            sent: None,
            luminaire: None,
        }
    }

    pub fn set_env(&mut self, env: Env) {
        self.panel.set_env(env.clone());
        self.env = env;
    }

    /// The viewer for the event loop (none after the user closed its window).
    pub fn wanted(&self) -> Option<crate::skyglow::Wanted> {
        if self.closed {
            return None;
        }
        let f = &self.env.locale.dashboard.features;
        let name = self.env.app.luminaire().map(|l| l.name).unwrap_or_default();
        Some(crate::skyglow::Wanted::Scene3d {
            title: format!("Candelabra · {} · {name}", f.scene_3d_title),
        })
    }

    pub fn window_closed(&mut self) {
        self.closed = true;
    }

    /// The panel, and a line about the viewer's window.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let t = &self.env.locale.ui.tm25;
        ui.horizontal(|ui| {
            ui.weak(&t.window_note);
            if self.closed && ui.button(format!("🧊 {}", t.open_window)).clicked() {
                self.closed = false;
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("scene3d_panel")
            .auto_shrink([false, false])
            .show(ui, |ui| self.panel.show(ui));
        let _ = self.panel.take_effects();
    }

    /// After a frame of the viewer: the panel's settings and the app's
    /// luminaire into it.
    pub fn follow(&mut self, hosted: &mut HostedApp) {
        let world = hosted.app.world_mut();
        if let Some(json) = self.panel.model(|m: &Scene3dPanel| m.settings.to_json()) {
            if self.sent.as_ref() != Some(&json) {
                eulumdat_bevy::viewer::host::set_settings_json(world, &json);
                self.sent = Some(json);
            }
        }
        let app = &self.env.app;
        let rev = app.read(|s| s.luminaire_rev);
        if self.luminaire != Some(rev) {
            if let Some(l) = app.luminaire() {
                eulumdat_bevy::viewer::host::set_luminaire(world, (*l.ldt).clone());
            }
            self.luminaire = Some(rev);
        }
    }
}
