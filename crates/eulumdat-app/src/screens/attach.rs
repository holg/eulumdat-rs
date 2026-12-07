//! Attaching a spectrum file to the app's luminaire: the part the spectral
//! tools share. Alone, the shell reads the file and the app's state takes
//! it ([`crate::app::AppCtx::attach_spectrum`]); a host that keeps spectra
//! with its luminaires (a project) is asked by an intent instead.

use crate::app::CandelabraExt;
use crate::ui::{fill, Cx, Effect, Tone, Ui};

/// A spectrum file was picked for the luminaire: the host attaches it its
/// own way. Argument: `{"token": "…", "name": "…"}`.
pub const ATTACH_SPECTRUM: &str = "attach_spectrum";
/// A chart (picture or PDF) to take a spectrum from: the host opens its
/// digitizer (capability [`CAP_CHART_IMPORT`]). Argument as above.
pub const IMPORT_CHART: &str = "import_chart";
/// The shell can turn a chart picture into a spectrum.
pub const CAP_CHART_IMPORT: &str = "chart_import";
/// Spectrum files that can be attached.
pub const SPECTRUM_FILES: [&str; 4] = [".spd", ".csv", ".spdx", ".txt"];
/// Charts a digitizer takes.
pub const CHART_FILES: [&str; 6] = [".pdf", ".png", ".jpg", ".jpeg", ".webp", "image/*"];

/// What a screen keeps while a spectrum file is attached.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpectrumAttach {
    /// The host attaches spectrum files itself ([`ATTACH_SPECTRUM`]).
    pub host_attaches: bool,
    /// What could not be read, and the file attached last.
    pub error: String,
    pub attached: String,
    /// The file the shell is reading: name, token.
    reading: Option<(String, String)>,
}

impl SpectrumAttach {
    /// A spectrum file was picked. True when the host was asked (its
    /// luminaire comes back with the spectrum).
    pub fn take<M: ?Sized>(&mut self, name: &str, token: &str, cx: &mut Cx<'_, M>) -> bool {
        self.error.clear();
        self.attached.clear();
        if self.host_attaches {
            cx.intent_with(
                ATTACH_SPECTRUM,
                serde_json::json!({ "token": token, "name": name }),
            );
            true
        } else {
            self.reading = Some((name.to_string(), token.to_string()));
            cx.effect(Effect::ReadFile {
                token: token.to_string(),
            });
            false
        }
    }

    /// Bytes from the shell (`Screen::bytes`): true when they were the file
    /// asked for and the app's luminaire has its spectrum now.
    pub fn bytes<M: ?Sized>(&mut self, name: &str, bytes: &[u8], cx: &mut Cx<'_, M>) -> bool {
        let Some((file, token)) = self.reading.clone() else {
            return false;
        };
        if name != format!("file:{token}") {
            return false;
        }
        self.reading = None;
        if bytes.is_empty() {
            self.error = format!("{file}: could not be read");
            return false;
        }
        let text = crate::app::text_of(bytes);
        match cx.env.app.attach_spectrum(&file, &text) {
            Ok(()) => {
                self.attached = file;
                true
            }
            Err(why) => {
                let failed = &cx.env.locale.ui.spectrum_attach.failed;
                self.error = fill(failed, &[("{file}", file), ("{error}", why)]);
                false
            }
        }
    }

    /// What happened to the last file (ids `error`, `attached`).
    pub fn notices<M: 'static>(&self, ui: &mut Ui<'_, M>, luminaire: &str) {
        if !self.error.is_empty() {
            ui.notice("error", &self.error).tone(Tone::Error);
        }
        if !self.attached.is_empty() {
            let said = &ui.locale().ui.spectrum_attach.attached_local;
            ui.notice(
                "attached",
                fill(
                    said,
                    &[
                        ("{file}", self.attached.clone()),
                        ("{luminaire}", luminaire.to_string()),
                    ],
                ),
            )
            .tone(Tone::Good);
        }
    }
}
