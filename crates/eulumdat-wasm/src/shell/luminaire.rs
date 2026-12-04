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
use eulumdat_app::screens::ppfd::Ppfd;
use eulumdat_app::screens::spectral::Spectral;
use eulumdat_app::screens::validation::Validation;
use eulumdat_app::ui::Resource;
use leptos::prelude::*;

use super::fragment;
use crate::components::app::UnitSystemSignal;
use crate::screen::ScreenHandle;

/// The page with a picture that the editor shows now (its menus save the
/// picture as a file).
#[derive(Clone)]
enum Shown {
    Diagrams(ScreenHandle<Diagrams>),
    Ppfd(ScreenHandle<Ppfd>),
    Spectral(ScreenHandle<Spectral>),
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    /// Counts what the menus must look at again: another page, another view.
    static SHOWN_REV: ArcRwSignal<u64> = ArcRwSignal::new(0);
    /// Told of the app's changes (a page's luminaire arrives after the page).
    static FOLLOW: RefCell<Option<eulumdat_app::app::Watch>> = const { RefCell::new(None) };
}

/// The menus look again when the app's luminaire changed (once the screens
/// have taken it).
fn follow_app() {
    FOLLOW.with(|follow| {
        if follow.borrow().is_some() {
            return;
        }
        let watch = super::app().watch(|| {
            set_timeout(shown_changed, std::time::Duration::ZERO);
        });
        *follow.borrow_mut() = Some(watch);
    });
}

/// This page's picture is what the menus save, until the page is gone.
fn show(page: Shown) {
    let mine = |shown: &Option<Shown>, page: &Shown| match (shown, page) {
        (Some(Shown::Diagrams(a)), Shown::Diagrams(b)) => a.same(b),
        (Some(Shown::Ppfd(a)), Shown::Ppfd(b)) => a.same(b),
        (Some(Shown::Spectral(a)), Shown::Spectral(b)) => a.same(b),
        _ => false,
    };
    SHOWN.with(|shown| *shown.borrow_mut() = Some(page.clone()));
    follow_app();
    shown_changed();
    on_cleanup(move || {
        let gone = SHOWN.with(|shown| {
            let mut shown = shown.borrow_mut();
            let gone = mine(&shown, &page);
            if gone {
                *shown = None;
            }
            gone
        });
        if gone {
            shown_changed();
        }
    });
}

pub(super) fn shown_changed() {
    SHOWN_REV.with(|rev| rev.update(|n| *n += 1));
}

/// The Spectral page's picture is what the menus save while it is shown.
pub(super) fn show_spectral(screen: ScreenHandle<Spectral>) {
    show(Shown::Spectral(screen));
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
/// picture shown ([`shown_picture`]). A link that names one of the views as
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
    show(Shown::Diagrams(screen.clone()));
    // the menus name the view: told when it is another
    let last = std::sync::Mutex::new(screen.model(|m| m.view));
    screen.on_change(move |m: &Diagrams| {
        let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::replace(&mut *last, m.view) != m.view {
            shown_changed();
        }
    });
    // the 3D view turns once by itself, until the user takes it
    let taken = (views == [View::Butterfly]).then(|| turn_once(&screen));
    let take = move || {
        if let Some(taken) = &taken {
            taken.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    };
    let (by_pointer, by_wheel, by_key) = (take.clone(), take.clone(), take);
    view! {
        <div
            class="diagram-page"
            on:pointerdown=move |_| by_pointer()
            on:wheel=move |_| by_wheel()
            on:keydown=move |_| by_key()
        >
            {screen.view()}
        </div>
    }
    .into_any()
}

/// The 3D view turns by itself when it is opened: quickly at first, then
/// slowly, once around (the screen itself has no clock: this is the web's
/// own touch). It stops when what is returned is set: the user did
/// something on the page.
fn turn_once(screen: &ScreenHandle<Diagrams>) -> Arc<std::sync::atomic::AtomicBool> {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use std::time::Duration;

    let taken = Arc::new(AtomicBool::new(false));
    let handle = Arc::new(Mutex::new(None::<IntervalHandle>));
    let stop = {
        let handle = handle.clone();
        move || {
            let interval = handle.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(interval) = interval {
                interval.clear();
            }
        }
    };
    let turned = Cell::new(0.0_f64);
    let tick = {
        let (screen, stop, taken) = (screen.clone(), stop.clone(), taken.clone());
        move || {
            let done = turned.get();
            if taken.load(Ordering::Relaxed) || done >= 360.0 {
                stop();
                return;
            }
            // (about 50° a second for the first third, then 10°)
            let step = if done < 120.0 { 2.0 } else { 0.4 };
            turned.set(done + step);
            screen.update(move |m| {
                if m.luminaire().is_some() {
                    m.turn = (m.turn + step).rem_euclid(360.0);
                }
            });
        }
    };
    if let Ok(interval) = set_interval_with_handle(tick, Duration::from_millis(40)) {
        *handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(interval);
        on_cleanup(stop);
    }
    taken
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

/// The picture the editor's menus save now: its name for a menu and its
/// file's name (none: no page with a picture is shown, or it has nothing
/// to draw). Read in a menu, it is read again when the page or its view
/// changes.
pub fn shown_picture(locale: &eulumdat_i18n::Locale) -> Option<(String, &'static str)> {
    SHOWN_REV.with(|rev| rev.track());
    match SHOWN.with(|shown| shown.borrow().clone())? {
        Shown::Diagrams(screen) => {
            let view = screen.model(|m| m.luminaire().is_some().then_some(m.view))?;
            Some((view.title(locale), view.file()))
        }
        Shown::Ppfd(screen) => screen
            .model(|m| m.document().is_some())
            .then(|| (Ppfd::title(locale), Ppfd::FILE)),
        // (a view of the host's own has no picture of the screen's)
        Shown::Spectral(screen) => screen
            .model(|m| m.shown_file())
            .map(|file| (locale.ui.tabs.spectral.clone(), file)),
    }
}

/// That picture as a file: on white, with what the user set.
pub fn shown_picture_svg() -> Option<String> {
    let file = match SHOWN.with(|shown| shown.borrow().clone())? {
        Shown::Diagrams(screen) => screen.resource("file"),
        Shown::Ppfd(screen) => screen.resource("file"),
        Shown::Spectral(screen) => screen.resource("file"),
    };
    match file? {
        Resource::Text { text, .. } => Some(text),
        _ => None,
    }
}

/// The photon flux density under the app's luminaire as a grow light (the
/// editor's Greenhouse tab); the editor's menus save its picture.
pub fn ppfd_page() -> AnyView {
    let screen = fragment(Ppfd::page());
    show(Shown::Ppfd(screen.clone()));
    view! { <div class="ppfd-page">{screen.view()}</div> }.into_any()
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
