//! A shared tool as a tab of the editor (Data → λ Lisp console, BIM → GLDF
//! editor, the 3D view of its variants, the L3D editor): the screen on the
//! app's state; when it shows another tool (a script's `APP-SHOW`, "Open in
//! Candelabra", a variant in 3D) the editor switches to that tool's tab,
//! which opens in the state of the link it was sent with. The tools keep
//! their state in the app (one console, one GLDF document), so they are as
//! they were when they come back.

use std::cell::RefCell;

use leptos::prelude::*;

use crate::screen::ScreenHandle;
use crate::shell::page::Tab;
use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs};

thread_local! {
    /// The link a tool's tab was sent to with (by route), taken when it
    /// opens.
    static SENT: RefCell<Vec<(String, LinkPairs)>> = const { RefCell::new(Vec::new()) };
}

/// The tool of `route` in an element of `class`; another tool it shows is
/// answered with `set_tab`.
pub fn tool_tab(route: &'static str, class: &'static str, set_tab: WriteSignal<Tab>) -> AnyView {
    let env = super::page_env();
    let link = SENT
        .with(|sent| {
            let mut sent = sent.borrow_mut();
            let at = sent.iter().position(|(r, _)| r == route)?;
            Some(sent.remove(at).1)
        })
        // (else the address the page was opened with, when it names this
        // tool: `#tab=products&q=downlight&env=interior`)
        .unwrap_or_else(|| {
            let pairs = super::hash_pairs();
            let id = super::tab_of_route(route, &[]).and_then(super::tab_link_id);
            let here = pairs
                .iter()
                .any(|(k, v)| k == "tab" && Some(v.as_str()) == id);
            if here {
                pairs
                    .into_iter()
                    .filter(|(k, _)| k != "tab" && k != "sample")
                    .collect()
            } else {
                Vec::new()
            }
        });
    // (the web has a tab for the Light scene: the GLDF editor may send a
    // variant there)
    eulumdat_app::gldf_host::offer(&untrack(env).app, &["light-scene"]);
    let Some(screen) = ScreenHandle::open(route, untrack(env), &link) else {
        return view! { <p class="shell-missing">"There is no “"{route}"” in this build."</p> }
            .into_any();
    };
    let screen = super::at_home(screen, env);
    screen.on_effect(move |effect| {
        // the theme editor's draft, worn at once
        if let ShellEffect::Intent { name, arg } = effect {
            if name == eulumdat_app::screens::theme::intent::APPLY {
                super::branding::wear_draft(
                    arg["css"].as_str().unwrap_or(""),
                    arg["file"].as_str().unwrap_or(""),
                );
            }
        }
        // the site settings tried out: the page shown by them
        if let ShellEffect::Intent { name, .. } = effect {
            if name == eulumdat_app::screens::admin::intent::APPLY {
                super::branding::reapply();
            }
        }
        if let ShellEffect::Navigate { route, link } = effect {
            match super::tab_of_route(route, link) {
                Some(tab) => {
                    if !link.is_empty() {
                        SENT.with(|sent| {
                            let mut sent = sent.borrow_mut();
                            sent.retain(|(r, _)| r != route);
                            sent.push((route.clone(), link.clone()));
                        });
                    }
                    set_tab.set(tab)
                }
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
