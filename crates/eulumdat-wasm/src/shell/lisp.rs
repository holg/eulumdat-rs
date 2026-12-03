//! A shared tool as a tab of the editor (Data → λ Lisp console, BIM → GLDF
//! editor): the screen on the app's state; when it shows another tool (a
//! script's `APP-SHOW`, "Open in Candelabra") the editor switches to that
//! tool's tab. The tools keep their state in the app (one console, one
//! GLDF document), so they are as they were when they come back.

use leptos::prelude::*;

use crate::components::app::Tab;
use crate::screen::ScreenHandle;
use eulumdat_app::ui::Effect as ShellEffect;

/// The tool of `route` in an element of `class`; another tool it shows is
/// answered with `set_tab`.
pub fn tool_tab(route: &'static str, class: &'static str, set_tab: WriteSignal<Tab>) -> AnyView {
    let env = super::page_env();
    let Some(screen) = ScreenHandle::open(route, untrack(env), &Vec::new()) else {
        return view! { <p class="shell-missing">"There is no “"{route}"” in this build."</p> }
            .into_any();
    };
    let screen = super::at_home(screen, env);
    screen.on_effect(move |effect| {
        if let ShellEffect::Navigate { route, link } = effect {
            match super::tab_of_route(route, link) {
                Some(tab) => set_tab.set(tab),
                // a screen the editor has no tab for: its own page
                None => {
                    if let Some(window) = web_sys::window() {
                        let _ = window
                            .location()
                            .set_href(&format!("?screen={route}{}", super::hash_of(link)));
                    }
                }
            }
        }
    });
    view! { <div class=class>{screen.view()}</div> }.into_any()
}
