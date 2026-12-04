//! eulumdat-bevy's greenhouse demo (daylight through glazing, grow lights,
//! canopy PPFD, the spectral Monte Carlo; its own panel inside it) in the
//! desktop app: the demo runs in a window of its own, the main window says
//! what it is.

use eulumdat_app::ui::Env;

/// The greenhouse tool: what the main window shows while the demo runs.
pub struct GreenhouseTool {
    env: Env,
    /// The user closed the demo's window (until it is opened again).
    closed: bool,
}

impl GreenhouseTool {
    pub fn new(env: &Env) -> Self {
        Self {
            env: env.clone(),
            closed: false,
        }
    }

    pub fn set_env(&mut self, env: Env) {
        self.env = env;
    }

    /// The demo for the event loop (none after the user closed its window).
    pub fn wanted(&self) -> Option<crate::skyglow::Wanted> {
        (!self.closed).then(|| crate::skyglow::Wanted::Greenhouse {
            title: format!(
                "Candelabra · {}",
                self.env.locale.dashboard.features.greenhouse_title
            ),
        })
    }

    pub fn window_closed(&mut self) {
        self.closed = true;
    }

    /// What it is, and a line about the demo's window.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let f = &self.env.locale.dashboard.features;
        let t = &self.env.locale.ui.tm25;
        ui.heading(format!("🌱 {}", f.greenhouse_title));
        ui.label(&f.greenhouse_desc);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.weak(&t.window_note);
            if self.closed && ui.button(format!("🌱 {}", t.open_window)).clicked() {
                self.closed = false;
            }
        });
    }
}
