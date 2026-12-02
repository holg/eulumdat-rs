//! The web shell around shared screens: what only this platform can do for
//! a screen (the address bar, the clipboard, downloads), and a page that
//! shows one screen by itself.

use std::sync::Arc;

use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs, Resource};
use leptos::prelude::*;

use crate::components::file_handler;
use crate::screen::{web_env, ScreenHandle};

/// The link keys after `#` in the address bar (`#scene=office&mode=points`).
pub fn hash_pairs() -> LinkPairs {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    hash.trim_start_matches('#')
        .split('&')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            let v = js_sys::decode_uri_component(v)
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_else(|| v.to_string());
            Some((k.to_string(), v))
        })
        .collect()
}

/// The pairs as the address bar's fragment (`#key=value&…`).
fn hash_of(pairs: &LinkPairs) -> String {
    let text = pairs
        .iter()
        .map(|(k, v)| {
            let v = js_sys::encode_uri_component(v)
                .as_string()
                .unwrap_or_else(|| v.clone());
            format!("{k}={v}")
        })
        .collect::<Vec<_>>()
        .join("&");
    format!("#{text}")
}

/// What the shell does for a screen that the renderer does not do by
/// itself (`screen::services`: files, the clipboard, saving, messages, kept
/// values): a report made with the browser's Typst, the screen's link in the
/// address bar. False for what it does not know (a fragment's intents are
/// its host's; another screen to go to is the page's that shows screens).
pub fn run_effect<S: 'static>(handle: &ScreenHandle<S>, effect: &ShellEffect) -> bool {
    match effect {
        ShellEffect::Report { name, typst } => {
            // Typst in the browser; the screen hears when it is done
            let Some(Resource::Text { text: source, .. }) = handle.resource(typst) else {
                handle.data(
                    "report",
                    serde_json::json!({"ok": false, "error": "no source"}),
                );
                return true;
            };
            let (handle, name) = (handle.clone(), name.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let answer = match crate::components::app::compile_typst_to_pdf(&source).await {
                    Ok(pdf) => {
                        file_handler::download_bytes(&name, &pdf, "application/pdf");
                        serde_json::json!({"ok": true})
                    }
                    Err(error) => {
                        web_sys::console::error_1(&format!("report failed: {error}").into());
                        // the Typst source still gives a report (compiled elsewhere)
                        file_handler::download_file(
                            &name.replace(".pdf", ".typ"),
                            &source,
                            "text/plain",
                        );
                        serde_json::json!({"ok": false, "error": error})
                    }
                };
                handle.data("report", answer);
            });
        }
        ShellEffect::SetLink { pairs } => crate::link_state::write_hash(&hash_of(pairs)),
        _ => return false,
    }
    true
}

/// The editor's intensity table: the shared screen `intensity-table` with
/// the editor's luminaire. A changed value makes the luminaire another one,
/// which the editor takes.
pub fn intensity_table(
    ldc: ReadSignal<eulumdat::Eulumdat>,
    set_ldc: WriteSignal<eulumdat::Eulumdat>,
) -> AnyView {
    use eulumdat_app::screens::intensity::IntensityTable;
    let (language, _) = crate::i18n::use_language();
    let locale = crate::i18n::use_locale();
    let dark =
        crate::components::theme::use_theme().mode == crate::components::theme::ThemeMode::Dark;
    let env = move || web_env(language.get().code(), Arc::new(locale.get()), dark);
    let screen = ScreenHandle::new(untrack(env), IntensityTable::hosted());
    Effect::new({
        let screen = screen.clone();
        move |first: Option<()>| {
            let env = env();
            if first.is_some() {
                screen.set_env(env);
            }
        }
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let ldt = ldc.get();
            screen.update(move |m| {
                if m.ldt.as_deref() != Some(&ldt) {
                    m.ldt = Some(Arc::new(ldt));
                }
            });
        }
    });
    screen.on_change(move |m: &IntensityTable| {
        if let Some(ldt) = &m.ldt {
            if ldc.with_untracked(|now| now != &**ldt) {
                set_ldc.set((**ldt).clone());
            }
        }
    });
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            run_effect(&screen, effect);
        }
    });
    screen.view()
}

/// Start the page: `?screen=<route>` shows one shared screen by itself (the
/// gallery, a tool being worked on), anything else the app.
pub fn mount() {
    let screen = crate::i18n::get_url_param("screen");
    leptos::mount::mount_to_body(move || match screen.clone() {
        Some(route) => view! {
            <crate::I18nProvider>
                {screen_page(route)}
            </crate::I18nProvider>
        }
        .into_any(),
        None => view! {
            <crate::I18nProvider>
                <crate::App />
            </crate::I18nProvider>
        }
        .into_any(),
    });
}

/// One screen by itself, as the whole page: `/app/?screen=<route>#key=value&…`
/// (add `&wire=1` to send its events and patches through JSON). For working
/// on a shared screen and for checking a renderer against the gallery.
pub fn screen_page(route: String) -> AnyView {
    let (language, _) = crate::i18n::use_language();
    let locale = crate::i18n::use_locale();
    let dark = crate::components::theme::detect_system_theme()
        == crate::components::theme::ThemeMode::Dark;
    let env = move || web_env(language.get().code(), Arc::new(locale.get()), dark);
    let Some(handle) = ScreenHandle::open(&route, untrack(env), &hash_pairs()) else {
        return view! { <p class="shell-missing">"There is no screen “"{route}"”."</p> }.into_any();
    };
    Effect::new({
        let handle = handle.clone();
        move |first: Option<()>| {
            let env = env();
            if first.is_some() {
                handle.set_env(env);
            }
        }
    });
    // what the shell cannot do itself is listed under the screen (a
    // fragment's intents; checks read them there)
    let asked = RwSignal::new(Vec::<String>::new());
    handle.on_effect({
        let (handle, here) = (handle.clone(), route.clone());
        move |effect| {
            // another screen (or this one in another state): another page
            if let ShellEffect::Navigate { route, link } = effect {
                if let Some(window) = web_sys::window() {
                    let location = window.location();
                    // (the page's other switches stay: `wire=1`)
                    let before = location.search().unwrap_or_default();
                    let search = if *route == here {
                        before.clone()
                    } else {
                        let rest: Vec<&str> = before
                            .trim_start_matches('?')
                            .split('&')
                            .filter(|kv| !kv.is_empty() && !kv.starts_with("screen="))
                            .collect();
                        let mut search = format!("?screen={route}");
                        for kv in rest {
                            search.push('&');
                            search.push_str(kv);
                        }
                        search
                    };
                    let _ = location.set_href(&format!("{search}{}", hash_of(link)));
                    if search == before {
                        // only the fragment is another: the page stays, so
                        // it is loaded again to open in that state
                        let _ = location.reload();
                    }
                }
                return;
            }
            if !run_effect(&handle, effect) {
                let text = serde_json::to_string(effect).unwrap_or_default();
                asked.update(|list| list.push(text));
            }
        }
    });
    // the screen's link follows what the user does
    handle.on_event({
        let handle = handle.clone();
        move || {
            let link = handle.link();
            if !link.is_empty() {
                crate::link_state::write_hash(&hash_of(&link));
            }
        }
    });
    let theme = if dark { "theme-dark" } else { "theme-light" };
    view! {
        <div class=format!("{theme} shell-page")>
            <main class="shell-screen">{handle.view()}</main>
            <pre class="shell-asked" data-count=move || asked.with(Vec::len).to_string()>
                {move || asked.get().join("\n")}
            </pre>
        </div>
    }
    .into_any()
}
