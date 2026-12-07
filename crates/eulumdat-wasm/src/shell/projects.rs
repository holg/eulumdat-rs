//! The web's projects are the app's: `eulumdat_app::projects::Projects` in
//! the shared app state, kept in this browser by
//! `crate::projects::WebStorage` (IndexedDB). Every change goes there;
//! the dashboard's [`ProjectsCtx`] keeps signals that mirror it (by its
//! revision), and follows the changes shared screens make.

use eulumdat_app::app::CandelabraExt;
use std::cell::{Cell, RefCell};

use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs};
use leptos::prelude::*;

use crate::projects::{Project, DEMO_ID};
use crate::screen::ScreenHandle;
use crate::shell::page::ViewMode;
use crate::shell::projects_ui::ProjectsCtx;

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

/// Opening an item of a project the way the header's 📁 menu does it (an
/// editor tab, the sensor page, a floor, a scene): `(project, item)`.
#[derive(Clone, Copy)]
pub struct OpenProjectItem(pub Callback<(String, String)>);

/// "All projects" and the project editor: the shared screens `projects` and
/// `project-editor` (eulumdat-app) in the overlay the header's 📁 menu and
/// the project bar open (`ProjectsCtx::overview`, `editing`). Where they
/// lead the web goes: an item opened as from the menu, the chart dialog,
/// the editor showing the luminaire in work.
pub fn projects_overlay(
    open_item: OpenProjectItem,
    (view_mode, set_view_mode): (ReadSignal<ViewMode>, WriteSignal<ViewMode>),
) -> AnyView {
    // a luminaire opened in a project: the editor shows it
    let show_editor = move || {
        if view_mode.get_untracked() != ViewMode::Editor {
            set_view_mode.set(ViewMode::Editor);
        }
    };
    let Some(ctx) = crate::shell::projects_ui::ctx() else {
        return ().into_any();
    };
    let close = move || {
        ctx.close_overview();
        set_timeout(move || ctx.editing.set(None), std::time::Duration::ZERO);
    };
    (move || {
        if !ctx.overview.get() {
            return ().into_any();
        }
        let editing = ctx.editing.get();
        let (route, link): (&str, LinkPairs) = match &editing {
            Some(p) => ("project-editor", vec![("project".into(), p.clone())]),
            None => ("projects", Vec::new()),
        };
        let env = super::page_env();
        let Some(screen) = ScreenHandle::open(route, super::untrack(env), &link) else {
            return ().into_any();
        };
        let screen = super::at_home(screen, env);
        screen.on_effect(move |effect| {
            let ShellEffect::Navigate { route, link } = effect else {
                return;
            };
            let get = |k: &str| link.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
            let project = || {
                get("project").unwrap_or_else(|| {
                    super::app().read(|s| s.projects.current_id().to_string())
                })
            };
            match route.as_str() {
                "projects" => ctx.editing.set(None),
                "project-editor" => ctx.editing.set(Some(project())),
                "chart-digitizer" => {
                    close();
                    super::open_chart_link(link.clone());
                }
                // the luminaire is the one in work (the app's, in the editor)
                "luminaire" => {
                    close();
                    show_editor();
                }
                "interior" => {
                    close();
                    if let Some(floor) = get("floor") {
                        open_item.0.run((project(), format!("floor-{floor}")));
                    }
                }
                "sensors" => {
                    close();
                    let named = get("pick").and_then(|name| {
                        super::app().read(|s| {
                            s.projects.current().and_then(|p| {
                                p.items
                                    .iter()
                                    .find(|i| i.name == name)
                                    .map(|i| i.id.clone())
                            })
                        })
                    });
                    if let Some(item) = named {
                        open_item.0.run((project(), item));
                    }
                }
                _ => close(),
            }
        });
        view! {
            <div class="modal-overlay projects-overview"
                on:click=move |ev| {
                    let on_backdrop = ev
                        .target()
                        .zip(ev.current_target())
                        .is_some_and(|(t, c)| t == c);
                    if on_backdrop {
                        close();
                    }
                }>
                <div class="modal-content projects-dialog">
                    <button class="chart-dialog-close projects-close" on:click=move |_| close()>"✕"</button>
                    {move || ctx.notice.get().map(|n| view! { <p class="projects-overview-notice">{n}</p> })}
                    {screen.view()}
                </div>
            </div>
        }
        .into_any()
    })
    .into_any()
}
