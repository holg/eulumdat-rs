//! What the build's owner set beside it: `candelabra.config.json` (name,
//! logo, first-visit values, which tools are offered, the first tool) and
//! the report style it names. Read once, before anything is shown.
//! `theme.css` needs nothing here: the page loads it after the app's styles.

use eulumdat_app::config::{self, Config};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};

use crate::shell::theme::ThemeMode;

/// The text of a file beside the app, or `None` when there is none.
/// Never from the browser's cache: the owner edits these files in place.
async fn beside(name: &str) -> Option<String> {
    use wasm_bindgen_futures::JsFuture;
    let window = web_sys::window()?;
    let opts = web_sys::RequestInit::new();
    opts.set_method("GET");
    opts.set_cache(web_sys::RequestCache::NoStore);
    let request = web_sys::Request::new_with_str_and_init(name, &opts).ok()?;
    let response: web_sys::Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .ok()?
        .dyn_into()
        .ok()?;
    if !response.ok() {
        return None;
    }
    // (a server that answers every path with the app's page is no file)
    let kind = response.headers().get("content-type").ok().flatten();
    if kind.is_some_and(|k| k.starts_with("text/html")) {
        return None;
    }
    JsFuture::from(response.text().ok()?)
        .await
        .ok()?
        .as_string()
}

fn say(problem: &str) {
    web_sys::console::error_1(&JsValue::from_str(problem));
}

/// Reads the config file and what it names, and puts them in use.
pub async fn load() {
    if let Some(text) = beside(config::FILE).await {
        match Config::parse(&text) {
            Ok(c) => config::set(c),
            Err(e) => say(&format!(
                "{}: {e}. The usual values are used instead.",
                config::FILE
            )),
        }
    }
    let config = config::get();
    let style = config.report.style.trim();
    if !style.is_empty() {
        match beside(style).await {
            Some(text) => {
                let missing = eulumdat::report_style::missing(&text);
                if missing.is_empty() {
                    eulumdat::report_style::set(Some(text));
                } else {
                    say(&format!(
                        "{style} does not define {}. The reports keep the built-in style.",
                        missing.join(", ")
                    ));
                }
            }
            None => say(&format!(
                "{style} (report.style in {}) was not found. The reports keep the built-in style.",
                config::FILE
            )),
        }
    }
    apply(&config);
}

/// The parts of the config the page itself carries: its title, the tools
/// left out of the tab bar, the first tool.
fn apply(config: &Config) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if config.renamed() {
        let ours = Config::default().name;
        document.set_title(&document.title().replace(&ours, &config.name));
    }
    let css = hidden_css(config);
    if !css.is_empty() {
        if let (Ok(style), Some(head)) = (document.create_element("style"), document.head()) {
            style.set_id("config-tools");
            style.set_text_content(Some(&css));
            let _ = head.append_child(&style);
        }
    }
    start(config);
}

/// Hides what the navigation marks with `data-tool` and the config leaves out.
fn hidden_css(config: &Config) -> String {
    let mut css = String::new();
    if !config.tools.only.is_empty() {
        let kept: String = config
            .tools
            .only
            .iter()
            .map(|r| format!(":not([data-tool=\"{}\"])", attr(r)))
            .collect();
        css.push_str(&format!("[data-tool]{kept}{{display:none !important}}\n"));
    }
    for r in &config.tools.hide {
        css.push_str(&format!(
            "[data-tool=\"{}\"]{{display:none !important}}\n",
            attr(r)
        ));
    }
    css
}

fn attr(route: &str) -> String {
    route
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

/// A visit that asks for nothing opens the config's first tool: as the link
/// to its tab, or as its own page when the editor has no tab for it.
fn start(config: &Config) {
    let route = config.start.trim();
    if route.is_empty() {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let empty = |s: Result<String, JsValue>| s.map(|s| s.len() <= 1).unwrap_or(false);
    if !empty(location.search()) || !empty(location.hash()) {
        return;
    }
    match crate::shell::tab_of_route(route, &[]).and_then(crate::shell::tab_link_id) {
        Some(id) => {
            if let Ok(history) = window.history() {
                let _ =
                    history.replace_state_with_url(&JsValue::NULL, "", Some(&format!("#tab={id}")));
            }
        }
        None if eulumdat_app::screens::ROUTES.contains(&route) => {
            let _ = location.set_search(&format!("?screen={route}"));
        }
        None => say(&format!(
            "{}: start \"{route}\" is no tool of this build.",
            config::FILE
        )),
    }
}

/// The product's name in the header: the config's logo and name, a link
/// when the config says where it leads.
pub fn brand(ours: Signal<String>) -> AnyView {
    let config = config::get();
    let name = {
        let config = config.clone();
        move || config.name_or(&ours.get()).to_string()
    };
    let logo = (!config.logo.trim().is_empty()).then(|| {
        view! { <img class="brand-logo" src=config.logo.clone() alt="" /> }
    });
    let title = config.name.clone();
    if config.home.trim().is_empty() {
        view! { <span class="brand-link" title=title>{logo}{name}</span> }.into_any()
    } else {
        view! { <a class="brand-link" href=config.home.clone() title=title>{logo}{name}</a> }
            .into_any()
    }
}

/// The product's name, for a page that is not the editor.
pub fn name() -> String {
    config::get().name.clone()
}

/// A first visit's appearance, when the config names one.
pub fn first_theme() -> Option<ThemeMode> {
    match config::get().defaults.theme.as_str() {
        "dark" => Some(ThemeMode::Dark),
        "light" => Some(ThemeMode::Light),
        _ => None,
    }
}

/// A first visit's language, when the config names one.
pub fn first_language() -> Option<eulumdat_i18n::Language> {
    let config = config::get();
    let code = config.defaults.language.trim();
    (!code.is_empty()).then(|| eulumdat_i18n::Language::from_code(code))
}

/// Whether a first visit starts in imperial units.
pub fn first_imperial() -> bool {
    config::get().defaults.units == "imperial"
}
