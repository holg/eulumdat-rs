//! The web shell around shared screens: what only this platform can do for
//! a screen (the address bar, the clipboard, downloads), and a page that
//! shows one screen by itself.

use eulumdat_app::app::CandelabraExt;
use std::sync::Arc;

use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs, Resource, Screen};
use leptos::prelude::*;

use crate::screen::{web_env, ScreenHandle};

mod app_bar;
mod app_bridge;
pub(crate) mod bevy_scene;
pub mod branding;
mod chart;
mod compare;
mod daylight;
mod emergency;
pub mod exports;
pub mod file_handler;
pub mod form;
mod goniometer;
pub mod greenhouse_demo;
pub mod i18n;
mod interior;
mod lisp;
pub mod location_picker;
mod luminaire;
mod nav;
pub(crate) mod observer_ui;
mod outdoor;
mod overview;
pub(crate) mod page;
pub mod projects;
pub mod projects_ui;
pub mod rt_scene;
pub mod rt_viewer;
mod sensor_plan;
pub mod sensor_view;
pub mod skyglow_demo;
mod spectral;
mod spectrum_lab;
mod street;
mod tabs;
pub mod templates;
pub mod theme;
pub mod tm25_viewer;
mod weighting;
pub(crate) mod zonal_sensors;

pub use app_bar::{app_bar, initial_theme, AppBarLinks};
pub use app_bridge::{app, bridge};
pub use chart::{chart_dialog, is_chart_file, open_chart_file, open_chart_link, register_paste};
pub use compare::{compare_tab, link_wants_sensors, template_luminaire, CompareRequests};
pub use daylight::daylight_page;
pub(crate) use daylight::place_of;
pub use emergency::emergency_standard;
pub use goniometer::{goniometer_page, goniometer_tab};
pub use interior::{interior_designer, open_floor, set_interior_hash};
pub use lisp::tool_tab;
pub use luminaire::{
    bim_page, data_page, diagram_card, diagram_page, diagram_zoomed, ppfd_page, shown_picture,
    shown_picture_svg, validation,
};
pub use outdoor::{outdoor_designer, request_site_map};
pub use overview::{follow_sensors, overview_page};
pub use sensor_plan::{sensor_plan_results, sensor_planner, SensorPlanLinks, SensorPlanner};
pub use spectral::{spectral_tab, SpectralViewRequest};
pub use spectrum_lab::spectrum_lab_page;
pub use street::street_tab;
pub use tabs::{link_key_tab, tab_label, tab_link_id, tab_of_route, tool_of_tab};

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
            let make = async move {
                let answer = match crate::shell::page::compile_typst_to_pdf(&source).await {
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
            };
            // a moment later: the compiler keeps the page busy, and the
            // screen saying that the report is being made is drawn first
            set_timeout(
                move || wasm_bindgen_futures::spawn_local(make),
                std::time::Duration::from_millis(60),
            );
        }
        ShellEffect::SetLink { pairs } => crate::link_state::write_hash(&hash_of(pairs)),
        _ => return false,
    }
    true
}

/// A tool of the app inside one of the app's own views: the shared screen
/// of that route, working on what the app works on (its luminaire, through
/// [`bridge`]). `class` names the element around it for the page's styles.
pub fn tool(route: &str, class: &'static str) -> AnyView {
    let env = page_env();
    let Some(screen) = ScreenHandle::open(route, untrack(env), &Vec::new()) else {
        return view! { <p class="shell-missing">"There is no screen “"{route.to_string()}"”."</p> }
            .into_any();
    };
    let screen = at_home(screen, env);
    view! { <div class=class>{screen.view()}</div> }.into_any()
}

/// A shared screen as a part of one of the app's own views: it runs in the
/// page's language and appearance and follows them, and what it asks of the
/// shell is done ([`run_effect`]). The host brings its state with
/// `update` and hears of the user's changes with `on_change`.
pub(crate) fn fragment<S: Screen + Clone>(model: S) -> ScreenHandle<S> {
    let env = page_env();
    at_home(ScreenHandle::new(untrack(env), model), env)
}

/// A fragment in a shell that can do more for it (`caps`: a picker of
/// places).
pub(crate) fn fragment_with<S: Screen + Clone>(
    model: S,
    caps: &'static [&'static str],
) -> ScreenHandle<S> {
    let page = page_env();
    let env = move || page().with_caps(caps);
    at_home(ScreenHandle::new(untrack(env), model), env)
}

/// The page's environment as it is now (to make a screen's first state:
/// today's date).
pub(crate) fn env_now() -> eulumdat_app::ui::Env {
    untrack(page_env())
}

/// The screen's state goes into the address bar's link (its keys beside the
/// tab's), and leaves it with the screen. It is written after what the user
/// does; a host calls what this gives back after a change of its own.
pub(crate) fn follow_link<S: Screen + Clone>(
    screen: &ScreenHandle<S>,
) -> impl Fn() + Clone + Send + Sync + 'static {
    let written = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let write = {
        let (screen, written) = (screen.clone(), written.clone());
        move || {
            let link = screen.link();
            let mut written = written.lock().unwrap_or_else(|e| e.into_inner());
            for key in written.iter() {
                if !link.iter().any(|(k, _)| k == key) {
                    crate::link_state::set(key, None);
                }
            }
            *written = link.iter().map(|(k, _)| k.clone()).collect();
            for (key, value) in link {
                crate::link_state::set(&key, Some(value));
            }
        }
    };
    write();
    screen.on_event(write.clone());
    on_cleanup(move || {
        let keys = written.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        crate::link_state::remove(&keys);
    });
    write
}

/// Where a screen runs in this page: the app's language, its appearance.
fn page_env() -> impl Fn() -> eulumdat_app::ui::Env + Copy + 'static {
    use crate::shell::theme::{theme_signal, ThemeMode};
    let (language, _) = crate::i18n::use_language();
    let locale = crate::i18n::use_locale();
    // (followed: the ☀ button switches it while screens are shown)
    let theme = theme_signal();
    move || {
        let dark = theme.is_some_and(|mode| mode.get() == ThemeMode::Dark);
        web_env(language.get().code(), Arc::new(locale.get()), dark)
    }
}

/// The screen follows the page's language, and the shell does what it asks.
fn at_home<S: 'static>(
    screen: ScreenHandle<S>,
    env: impl Fn() -> eulumdat_app::ui::Env + 'static,
) -> ScreenHandle<S> {
    Effect::new({
        let screen = screen.clone();
        move |first: Option<()>| {
            let env = env();
            if first.is_some() {
                screen.set_env(env);
            }
        }
    });
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            run_effect(&screen, effect);
        }
    });
    // the photometric observer chosen in the page's header is the app's
    if let Some(setting) = use_context::<crate::shell::observer_ui::ObserverSetting>() {
        Effect::new(move |_| {
            let observer = setting.0.get();
            let app = app();
            if app.read(|s| s.observer) != observer {
                app.update(|s| s.observer = observer);
            }
        });
    }
    screen
}

/// Start the page: `?screen=<route>` shows one shared screen by itself (the
/// gallery, a tool being worked on), anything else the app.
pub fn mount() {
    // (the build's own settings first: they decide what is shown)
    wasm_bindgen_futures::spawn_local(async {
        branding::load().await;
        mount_now();
    });
}

fn mount_now() {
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
    let dark = initial_theme() == crate::shell::theme::ThemeMode::Dark;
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
            <a class="shell-back" href="./">{format!("← {}", branding::name())}</a>
            <main class="shell-screen">{handle.view()}</main>
            <pre class="shell-asked" data-count=move || asked.with(Vec::len).to_string()>
                {move || asked.get().join("\n")}
            </pre>
        </div>
    }
    .into_any()
}
