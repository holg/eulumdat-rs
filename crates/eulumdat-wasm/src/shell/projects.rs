//! The web's projects are the app's: `eulumdat_app::projects::Projects` in
//! the shared app state, kept in this browser by
//! [`crate::projects::WebStorage`] (IndexedDB). Every change goes there;
//! the dashboard's [`ProjectsCtx`] keeps signals that mirror it (by its
//! revision), and follows the changes shared screens make.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;

use crate::components::projects_ui::ProjectsCtx;
use crate::projects::{Project, DEMO_ID};

thread_local! {
    /// The app's projects as mirrored last (their revision).
    static MIRRORED: Cell<Option<u64>> = const { Cell::new(None) };
    /// Told of the app's changes for as long as the page lives.
    static WATCH: RefCell<Option<eulumdat_app::app::Watch>> = const { RefCell::new(None) };
}

/// The context follows the app's projects: changes made elsewhere (shared
/// screens) reach its signals; a new project is called in the user's
/// language.
pub fn follow(ctx: ProjectsCtx) {
    #[cfg(target_arch = "wasm32")]
    eulumdat_app::projects::set_clock(js_sys::Date::now);
    let app = super::app();
    let watch = app.watch(move || {
        set_timeout(move || refresh(ctx), std::time::Duration::ZERO);
    });
    WATCH.with(|w| *w.borrow_mut() = Some(watch));
    Effect::new(move |_| {
        let untitled = ctx.names.get().0;
        let app = super::app();
        if app.read(|s| s.projects.untitled != untitled) {
            app.update(|s| s.projects.untitled = untitled);
        }
    });
}

/// The stored projects (read from IndexedDB) become the app's; `start` is
/// the one in use when the page was left (or the library's). Files opened
/// while they were read went into the app's projects already: they join
/// them. True when nothing was opened meanwhile (the Demo still shows).
#[cfg(target_arch = "wasm32")]
pub async fn install(ctx: ProjectsCtx, mut stored: Vec<Project>, start: Option<String>) -> bool {
    let app = super::app();
    let (early, early_current) = app.read(|s| {
        (
            s.projects.list().to_vec(),
            s.projects.current_id().to_string(),
        )
    });
    for p in early {
        if !stored.iter().any(|x| x.id == p.id) {
            crate::projects::save(&p).await;
            stored.push(p);
        }
    }
    stored.sort_by(|a, b| b.modified_at.total_cmp(&a.modified_at));
    let still_demo = early_current == DEMO_ID;
    let current = if still_demo {
        start.filter(|id| stored.iter().any(|p| &p.id == id))
    } else {
        Some(early_current)
    };
    let mut kept = eulumdat_app::projects::Projects::kept_in(std::sync::Arc::new(
        crate::projects::WebStorage::new(stored, current),
    ));
    kept.untitled = ctx.names.get_untracked().0;
    app.update(|s| {
        s.projects = kept;
        s.keeps_projects = true;
    });
    MIRRORED.with(|m| m.set(None));
    refresh(ctx);
    still_demo
}

/// The signals follow the app's projects (when they changed).
pub fn refresh(ctx: ProjectsCtx) {
    let app = super::app();
    let rev = app.read(|s| s.projects.rev());
    if MIRRORED.with(Cell::get) == Some(rev) {
        return;
    }
    MIRRORED.with(|m| m.set(Some(rev)));
    let (list, current) = app.read(|s| {
        (
            s.projects.list().to_vec(),
            s.projects.current_id().to_string(),
        )
    });
    let _ = ctx.projects.try_set(list);
    if ctx.current_id.try_get_untracked().as_deref() != Some(current.as_str()) {
        let _ = ctx.current_id.try_set(current);
    }
}

/// Change a stored project with `f` and write it; `touch`: count it as a
/// change (its time, the top of the list).
pub fn edit(ctx: ProjectsCtx, id: &str, touch: bool, f: impl FnOnce(&mut Project)) {
    if id == DEMO_ID {
        return;
    }
    super::app().update(|s| {
        s.projects.edit(id, touch, f);
    });
    refresh(ctx);
}

/// A new project (made here: a copy, one shared, a project file), stored
/// and the one in use.
pub fn start(ctx: ProjectsCtx, p: Project) {
    super::app().update(|s| {
        s.projects.start(p);
    });
    refresh(ctx);
}

/// Use another project (the Demo: [`DEMO_ID`]).
pub fn choose(ctx: ProjectsCtx, id: &str) {
    super::app().update(|s| {
        s.projects.choose(id);
    });
    refresh(ctx);
}

/// Delete a stored project (the Demo shows when it was in use).
pub fn delete(ctx: ProjectsCtx, id: &str) {
    super::app().update(|s| {
        s.projects.delete(id);
    });
    refresh(ctx);
}
