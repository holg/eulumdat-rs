//! The editor's Spectrum Lab tab: the shared screen `spectrum-lab`
//! (eulumdat-app) on the editor's luminaire. Spectrum files go through the
//! editor's own attaching (they stay with the luminaire in the project),
//! charts to the digitizer.

use eulumdat_app::screens::spectrum_lab::{intent, SpectrumLab, CAP_CHART_IMPORT};
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;

use super::fragment_with;
use crate::components::app::{AttachSpectrum, RtLinkParams};

/// The Spectrum Lab tab.
pub fn spectrum_lab_page() -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let attach = use_context::<AttachSpectrum>();
    // a link's preset (`spd=luxeon-90-cri-4000k`)
    let link = use_context::<RtLinkParams>()
        .map(|p| p.0.get_value())
        .unwrap_or_default();
    let mut model = SpectrumLab::from_link(&link);
    model.page = true;
    model.attach.host_attaches = attach.is_some();
    // (charts open the shared digitizer's dialog)
    let caps: &'static [&'static str] = &[CAP_CHART_IMPORT];
    let screen = fragment_with(model, caps);
    // (what the app's luminaire changes reaches the link by itself)
    let _ = super::follow_link(&screen);
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            let ShellEffect::Intent { name, arg } = effect else {
                return;
            };
            let token = arg.get("token").and_then(|v| v.as_str());
            let Some(file) = token.and_then(|token| screen.take_file(token)) else {
                return;
            };
            match name.as_str() {
                intent::ATTACH_SPECTRUM => {
                    let Some(attach) = attach else {
                        return;
                    };
                    let name = file.name();
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Ok(text) = gloo_file::futures::read_as_text(&file.into()).await {
                            attach.0.run((name, text));
                        }
                    });
                }
                intent::IMPORT_CHART => crate::shell::open_chart_file(file),
                _ => {}
            }
        }
    });
    view! { <div class="spectrum-lab-page">{screen.view()}</div> }.into_any()
}
