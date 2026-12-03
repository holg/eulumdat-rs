//! The Lisp console in the editor (Data → λ Lisp console): the shared
//! screen on the app's luminaire. A script's `APP-SHOW` switches the
//! editor's tab; the console (one per app) is as it was when it comes back.

use leptos::prelude::*;

use crate::components::app::Tab;
use crate::screen::ScreenHandle;
use eulumdat_app::ui::Effect as ShellEffect;

/// The console, its `APP-SHOW` answered with `set_tab`.
pub fn lisp_tab(set_tab: WriteSignal<Tab>) -> AnyView {
    let env = super::page_env();
    let Some(screen) = ScreenHandle::open("lisp-console", untrack(env), &Vec::new()) else {
        return view! { <p class="shell-missing">"There is no Lisp console in this build."</p> }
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
    view! { <div class="lisp-tab">{screen.view()}</div> }.into_any()
}
