//! The app's shared state on the web, and the bridge between it and the
//! editor's own signals.
//!
//! Shared screens read the luminaire from the app's state
//! (`eulumdat_app::app::AppCtx`); the editor's older views read the
//! editor's signals. Until the last of them has moved, both are kept in
//! step here: what the editor loads or edits becomes the app's luminaire,
//! and what a shared screen opens or changes becomes the editor's.

use std::sync::Arc;
use std::time::Duration;

use eulumdat::atla::LuminaireOpticalData;
use eulumdat::UnitSystem;
use eulumdat_app::app::{AppCtx, Luminaire, Watch};
use leptos::prelude::*;

thread_local! {
    static APP: AppCtx = AppCtx::new();
    /// Keeps the bridge told for as long as the page lives.
    static WATCH: std::cell::RefCell<Option<Watch>> = const { std::cell::RefCell::new(None) };
}

/// The page's app state: every shared screen's environment carries it.
pub fn app() -> AppCtx {
    APP.with(Clone::clone)
}

/// What tells one document from another: its LDT (kept exact by the
/// document it was made from) and everything else it holds (a spectrum,
/// header fields, BIM blocks), as its JSON's hash.
fn fingerprint(doc: &LuminaireOpticalData) -> u64 {
    eulumdat_app::ui::key_of(&serde_json::to_string(doc).unwrap_or_default())
}

/// Keep the editor's luminaire, its file name, the lamp set looked at and
/// the units in step with the app's, both ways. Called once, by the editor,
/// with its signals (read and write side of each).
pub fn bridge(
    (doc, set_doc): (
        ReadSignal<LuminaireOpticalData>,
        WriteSignal<LuminaireOpticalData>,
    ),
    (file, set_file): (ReadSignal<Option<String>>, WriteSignal<Option<String>>),
    (lamp_set, set_lamp_set): (ReadSignal<usize>, WriteSignal<usize>),
    units: ReadSignal<UnitSystem>,
) {
    let app = app();
    // the editor → the app
    Effect::new({
        let app = app.clone();
        move |_| {
            let (doc, name) = (doc.get(), file.get().unwrap_or_default());
            let ldt = doc.to_eulumdat();
            let same = app.luminaire().is_some_and(|l| {
                l.name == name && *l.ldt == ldt && fingerprint(&l.doc) == fingerprint(&doc)
            });
            if !same {
                app.set_luminaire(Luminaire {
                    name,
                    doc: Arc::new(doc),
                    ldt: Arc::new(ldt),
                    lamp_set: lamp_set.get_untracked(),
                });
            }
        }
    });
    Effect::new({
        let app = app.clone();
        move |_| {
            let at = lamp_set.get();
            if app.luminaire().is_some_and(|l| l.lamp_set != at) {
                app.update(|s| {
                    if let Some(luminaire) = &mut s.luminaire {
                        luminaire.lamp_set = at;
                    }
                });
            }
        }
    });
    Effect::new({
        let app = app.clone();
        move |_| {
            let units = units.get();
            if app.read(|s| s.units) != units {
                app.update(|s| s.units = units);
            }
        }
    });
    // the app → the editor: after the event that changed it is over (the
    // change may come from inside one of the editor's own effects)
    let watch = app.watch({
        let app = app.clone();
        move || {
            let app = app.clone();
            set_timeout(
                move || {
                    let Some(luminaire) = app.luminaire() else {
                        return;
                    };
                    let name = Some(luminaire.name.clone()).filter(|n| !n.is_empty());
                    if file.get_untracked() != name {
                        set_file.set(name);
                    }
                    let same = doc.with_untracked(|doc| {
                        doc.to_eulumdat() == *luminaire.ldt
                            && fingerprint(doc) == fingerprint(&luminaire.doc)
                    });
                    if !same {
                        set_doc.set((*luminaire.doc).clone());
                    }
                    if lamp_set.get_untracked() != luminaire.lamp_set {
                        set_lamp_set.set(luminaire.lamp_set);
                    }
                },
                Duration::ZERO,
            );
        }
    });
    WATCH.with(|w| *w.borrow_mut() = Some(watch));
}
