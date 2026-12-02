//! The editor's views of a luminaire as shared screens: its data (the Info
//! tabs), its diagrams (a page of the editor, a card of the dashboard) and
//! what is wrong with its data. The screens are `eulumdat_app::screens::
//! {data, diagrams, validation}`; here they get the luminaire of whoever
//! shows them.

use std::cell::RefCell;
use std::sync::Arc;

use eulumdat::Eulumdat;
use eulumdat_app::screens::bim::Bim;
use eulumdat_app::screens::data::{LuminaireData, Part};
use eulumdat_app::screens::diagrams::{Diagrams, View};
use eulumdat_app::screens::validation::Validation;
use eulumdat_app::ui::Resource;
use leptos::prelude::*;

use super::fragment;
use crate::components::app::UnitSystemSignal;
use crate::screen::ScreenHandle;

thread_local! {
    /// The diagram page the editor shows now (its menus save the picture).
    static SHOWN: RefCell<Option<ScreenHandle<Diagrams>>> = const { RefCell::new(None) };
    /// Counts what the menus must look at again: another page, another view.
    static SHOWN_REV: ArcRwSignal<u64> = ArcRwSignal::new(0);
}

fn shown_changed() {
    SHOWN_REV.with(|rev| rev.update(|n| *n += 1));
}

/// A diagrams screen fed with a luminaire and the page's units.
fn diagrams(ldc: ReadSignal<Eulumdat>, model: Diagrams) -> ScreenHandle<Diagrams> {
    let screen = fragment(model);
    let units = use_context::<UnitSystemSignal>().map(|(units, _)| units);
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let ldt = ldc.get();
            let units = units.map(|u| u.get()).unwrap_or_default();
            screen.update(move |m| {
                if m.luminaire().map(|shown| &**shown) != Some(&ldt) {
                    m.show(Some(Arc::new(ldt)));
                }
                m.units = units;
            });
        }
    });
    screen
}

/// A page of the editor: these views of its luminaire (one alone, or a few
/// to switch between), the picture to zoom. The editor's menus save the
/// picture shown ([`shown_diagram`]). A link that names one of the views as
/// its tab (`#tab=cartesian`) opens on it.
pub fn diagram_page(ldc: ReadSignal<Eulumdat>, views: &[View]) -> AnyView {
    let mut model = Diagrams::page(views);
    let asked = super::hash_pairs()
        .into_iter()
        .find(|(key, _)| key == "tab")
        .and_then(|(_, id)| View::from_id(&id));
    if let Some(view) = asked.filter(|v| views.contains(v)) {
        model.view = view;
    }
    let screen = diagrams(ldc, model);
    SHOWN.with(|shown| *shown.borrow_mut() = Some(screen.clone()));
    shown_changed();
    // the menus name the view: told when it is another
    let last = std::sync::Mutex::new(screen.model(|m| m.view));
    screen.on_change(move |m: &Diagrams| {
        let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::replace(&mut *last, m.view) != m.view {
            shown_changed();
        }
    });
    on_cleanup({
        let screen = screen.clone();
        move || {
            let mine = SHOWN.with(|shown| {
                let mut shown = shown.borrow_mut();
                let mine = shown.as_ref().is_some_and(|s| s.same(&screen));
                if mine {
                    *shown = None;
                }
                mine
            });
            if mine {
                shown_changed();
            }
        }
    });
    view! { <div class="diagram-page">{screen.view()}</div> }.into_any()
}

/// One view as a picture among others (the dashboard's detail row): what
/// the view lets the user set and the picture, as wide as its place.
pub fn diagram_card(ldc: ReadSignal<Eulumdat>, view: View) -> AnyView {
    let screen = diagrams(ldc, Diagrams::card(view));
    view! { <div class="diagram-card">{screen.view()}</div> }.into_any()
}

/// One view large, to zoom (the dashboard's overlay).
pub fn diagram_zoomed(ldc: ReadSignal<Eulumdat>, view: View) -> AnyView {
    let screen = diagrams(ldc, Diagrams::page(&[view]));
    view! { <div class="diagram-page">{screen.view()}</div> }.into_any()
}

/// The view of the diagram page the editor shows (none: no such page, or
/// nothing to draw). Read in a menu, it is read again when the view changes.
pub fn shown_diagram() -> Option<View> {
    SHOWN_REV.with(|rev| rev.track());
    let screen = SHOWN.with(|shown| shown.borrow().clone())?;
    screen.model(|m| m.luminaire().is_some().then_some(m.view))
}

/// The picture of that page as a file: on white, with what the user set.
pub fn shown_diagram_svg() -> Option<String> {
    let screen = SHOWN.with(|shown| shown.borrow().clone())?;
    match screen.resource("file")? {
        Resource::Text { text, .. } => Some(text),
        _ => None,
    }
}

/// A page of the editor with these parts of the luminaire's data, every
/// field to change. The luminaire is the app's: a change made here is the
/// editor's through the bridge, and keeps what an LDT cannot hold.
pub fn data_page(parts: &[Part]) -> AnyView {
    let screen = fragment(LuminaireData::page(parts));
    view! { <div class="data-page">{screen.view()}</div> }.into_any()
}

/// The BIM parameters of the app's luminaire (the editor's, through the
/// bridge), listed and saved; without BIM data it points to the templates
/// that have some.
pub fn bim_page() -> AnyView {
    let screen = fragment(Bim::default().with_templates());
    view! { <div class="bim-page">{screen.view()}</div> }.into_any()
}

/// What is wrong or missing in the editor's luminaire.
pub fn validation(ldc: ReadSignal<Eulumdat>) -> AnyView {
    let screen = fragment(Validation::hosted());
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let ldt = ldc.get();
            screen.update(move |m| {
                if m.luminaire().map(|shown| &**shown) != Some(&ldt) {
                    m.show(Some(Arc::new(ldt)));
                }
            });
        }
    });
    view! { <div class="validation-page">{screen.view()}</div> }.into_any()
}
