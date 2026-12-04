//! The chart digitizer as the web's dialog: the shared screen
//! `chart-digitizer` (eulumdat-app) in an overlay, opened by a file
//! (dropped, picked, pasted) or by a link (the project editor: a project's
//! document, its luminaire, a digitization done again). Where it leads
//! (the editor's diagrams, the project editor) the web shows.

use std::cell::{Cell, RefCell};

use eulumdat_app::screens::chart::ChartDigitizer;
use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs, Screen};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::components::app::Tab;
use crate::screen::ScreenHandle;

/// What the dialog opens with.
enum Opening {
    File(web_sys::File),
    Link(LinkPairs),
}

thread_local! {
    static WANTED: RefCell<Option<Opening>> = const { RefCell::new(None) };
    static SHOWN: Cell<Option<RwSignal<u32>>> = const { Cell::new(None) };
}

fn show(opening: Option<Opening>) {
    WANTED.with(|w| *w.borrow_mut() = opening);
    if let Some(shown) = SHOWN.with(Cell::get) {
        shown.update(|n| *n = n.wrapping_add(1));
    }
}

/// Chart files the dialog reads (pictures, PDFs).
pub fn is_chart_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".pdf", ".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Open the dialog on a file (dropped, picked, pasted).
pub fn open_chart_file(file: web_sys::File) {
    show(Some(Opening::File(file)));
}

/// Open the dialog in a link's state (`project`, `luminaire`, `doc`,
/// `again`, `kind`; empty: its own file picker).
pub fn open_chart_link(link: LinkPairs) {
    show(Some(Opening::Link(link)));
}

/// Close it (once the click that asked is over: its listeners go with it).
fn close() {
    set_timeout(|| show(None), std::time::Duration::ZERO);
}

/// The dialog, mounted once by the editor. `set_tab`: the editor's tab a
/// result leads to (a light distribution's diagrams).
pub fn chart_dialog(set_tab: WriteSignal<Tab>) -> AnyView {
    let shown = RwSignal::new(0u32);
    SHOWN.with(|s| s.set(Some(shown)));
    let projects = crate::components::projects_ui::ctx();
    (move || {
        shown.track();
        let Some(opening) = WANTED.with(|w| w.borrow_mut().take()) else {
            return ().into_any();
        };
        let env = super::env_now();
        let link = match &opening {
            Opening::Link(link) => link.clone(),
            Opening::File(_) => Vec::new(),
        };
        let screen = ScreenHandle::new(env.clone(), ChartDigitizer::open(&env, &link));
        // where the screen leads: an editor tab, the project editor
        screen.on_effect(move |effect| {
            let ShellEffect::Navigate { route, link } = effect else {
                return;
            };
            close();
            if route == "project-editor" {
                if let Some(ctx) = projects {
                    let project = link
                        .iter()
                        .find(|(k, _)| k == "project")
                        .map(|(_, v)| v.clone());
                    ctx.editing.set(project);
                    ctx.overview.set(true);
                }
                return;
            }
            if let Some(tab) = super::tab_of_route(route, link) {
                set_tab.set(tab);
            }
        });
        if let Opening::File(file) = opening {
            screen.give_file(file);
        }
        view! {
            <div class="modal-overlay chart-overlay"
                on:click=move |ev| {
                    // a click on the backdrop itself closes
                    let on_backdrop = ev
                        .target()
                        .zip(ev.current_target())
                        .is_some_and(|(t, c)| t == c);
                    if on_backdrop {
                        close();
                    }
                }>
                <div class="modal-content chart-dialog">
                    <button class="chart-dialog-close" title="✕" on:click=|_| close()>"✕"</button>
                    {screen.view()}
                </div>
            </div>
        }
        .into_any()
    })
    .into_any()
}

/// A pasted screenshot (Ctrl+V / ⌘V anywhere outside text fields) opens
/// the dialog. Registered once by the app.
pub fn register_paste() {
    use wasm_bindgen::closure::Closure;
    let handler =
        Closure::<dyn Fn(web_sys::ClipboardEvent)>::new(move |ev: web_sys::ClipboardEvent| {
            // pasting into a text field stays a text paste
            if let Some(el) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.active_element())
            {
                let tag = el.tag_name().to_ascii_uppercase();
                if tag == "INPUT"
                    || tag == "TEXTAREA"
                    || el.get_attribute("contenteditable").is_some()
                {
                    return;
                }
            }
            let Some(items) = ev.clipboard_data().map(|d| d.items()) else {
                return;
            };
            for i in 0..items.length() {
                let Some(item) = items.get(i) else { continue };
                if item.kind() == "file" && item.type_().starts_with("image/") {
                    if let Ok(Some(file)) = item.get_as_file() {
                        ev.prevent_default();
                        // a pasted file is called image.png: give it a date
                        let name = format!("pasted-chart-{}.png", js_sys::Date::now() as u64);
                        let named = web_sys::File::new_with_blob_sequence(
                            &js_sys::Array::of1(&file),
                            &name,
                        )
                        .unwrap_or(file);
                        open_chart_file(named);
                        return;
                    }
                }
            }
        });
    if let Some(w) = web_sys::window() {
        let _ = w.add_event_listener_with_callback("paste", handler.as_ref().unchecked_ref());
    }
    handler.forget();
}
