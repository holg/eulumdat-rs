//! gldf.icu's 3D variant viewer (gldf-bevy's `GldfViewerPlugin`) in the
//! desktop app: the viewer in a window of its own (driven by the app's event
//! loop, like the TM-25 viewer), the shared panel (`gldf-3d-panel`, the
//! variant) in the main window. It shows the app's GLDF document (the GLDF
//! editor's) as it would be saved; an edit there opens the viewer again.

use std::sync::Arc;

use eulumdat_app::screens::gldf::doc_of;
use eulumdat_app::screens::gldf3d::Gldf3dPanel;
use eulumdat_app::ui::{Effect, Env, LinkPairs, Screen};

use crate::screen::ScreenUi;
use crate::skyglow::{Shared, Wanted};

/// The tool: its panel, the document's bytes, whether the window is open.
pub struct Gldf3dTool {
    pub panel: ScreenUi,
    env: Env,
    /// The user closed the viewer's window (until the panel opens it again).
    closed: bool,
    /// The document as saved, for its revision.
    saved: Option<Shared>,
    /// The panel's effects the app answers (another screen).
    pub pending: Vec<Effect>,
}

impl Gldf3dTool {
    pub fn new(env: &Env, link: &LinkPairs) -> Self {
        let mut tool = Self {
            panel: ScreenUi::with_model(env.clone(), Gldf3dPanel::open(env, link)),
            env: env.clone(),
            closed: false,
            saved: None,
            pending: Vec::new(),
        };
        tool.follow();
        tool
    }

    pub fn set_env(&mut self, env: Env) {
        self.panel.set_env(env.clone());
        self.env = env;
    }

    /// The document as it would be saved, made again when it changed.
    fn follow(&mut self) {
        let doc = doc_of(&self.env);
        let doc = doc.lock().unwrap_or_else(|e| e.into_inner());
        if !doc.open {
            self.saved = None;
            return;
        }
        if self.saved.as_ref().is_some_and(|s| s.rev == doc.rev) {
            return;
        }
        self.saved = doc.state.save_to_buf().ok().map(|bytes| Shared {
            rev: doc.rev,
            bytes: Arc::new(bytes),
        });
    }

    /// What the event loop is to run: the chosen variant of the document.
    pub fn wanted(&self) -> Option<Wanted> {
        if self.closed {
            return None;
        }
        let gldf = self.saved.clone()?;
        let variant = self.panel.model(|m: &Gldf3dPanel| m.variant)?;
        let name = doc_of(&self.env)
            .lock()
            .map(|d| d.name.clone())
            .unwrap_or_default();
        Some(Wanted::Gldf {
            gldf,
            variant,
            title: format!("Candelabra · {name} · {}", variant + 1),
        })
    }

    pub fn window_closed(&mut self) {
        self.closed = true;
    }

    /// The panel, and a line about the viewer's window.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.follow();
        let t = &self.env.locale.ui.tm25;
        if self.closed && ui.button(format!("🎬 {}", t.open_window)).clicked() {
            self.closed = false;
        }
        egui::ScrollArea::vertical()
            .id_salt("gldf3d_panel")
            .auto_shrink([false, false])
            .show(ui, |ui| self.panel.show(ui));
        self.pending.extend(self.panel.take_effects());
    }
}
