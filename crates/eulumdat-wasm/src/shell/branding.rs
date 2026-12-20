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
    // (the page may name its settings file: `<meta name="candelabra-config"
    // content=".mysite.json">`)
    let named = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.query_selector("meta[name=\"candelabra-config\"]")
                .ok()
                .flatten()
        })
        .and_then(|m| m.get_attribute("content"))
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    if let Some(name) = &named {
        config::set_file_name(name);
    }
    let file = config::file_name();
    if let Some(text) = beside(&file).await {
        match Config::parse(&text) {
            Ok(c) => config::set(c),
            Err(e) => say(&format!("{file}: {e}. The usual values are used instead.")),
        }
    }
    // what the site settings' editor tried out on this device, on top
    let tried = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(ADMIN_DRAFT).ok().flatten());
    if let Some(text) = tried {
        if let Ok(c) = Config::parse(&text) {
            config::try_out(c);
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
    // The look worn: what the theme editor kept in this browser (a look of
    // the site's own by its name, the editor's own settings on top), else
    // the look the config starts with.
    let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
    let kept = |key: &str| {
        storage
            .as_ref()
            .and_then(|s| s.get_item(key).ok().flatten())
    };
    let look = match kept(DRAFT) {
        Some(json) => serde_json::from_str::<serde_json::Value>(&json)
            .ok()
            .and_then(|v| v["look"].as_str().map(str::to_string))
            .unwrap_or_default(),
        None => config.defaults.look.clone(),
    };
    let file = config.look_file(&look).unwrap_or("").to_string();
    wear_draft(&kept(DRAFT_CSS).unwrap_or_default(), &file);
}

/// Where the theme editor's settings and the theme text made from them are
/// kept (the screen's stored values `theme_draft`, `theme_draft_css`).
const DRAFT: &str = "eulumdat_theme_draft";
/// The settings the site settings' editor tried out (its stored value
/// `admin_draft`).
const ADMIN_DRAFT: &str = "eulumdat_admin_draft";
const DRAFT_CSS: &str = "eulumdat_theme_draft_css";

/// Wears a look over the build's own `theme.css`: a theme file of the
/// site's own (`file`; empty = none) and the theme editor's text on top
/// (`css`; empty = nothing). Both come after the build's style sheets.
pub fn wear_draft(css: &str, file: &str) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(head) = document.head() else {
        return;
    };
    let text = document.get_element_by_id("theme-draft").or_else(|| {
        let style = document.create_element("style").ok()?;
        style.set_id("theme-draft");
        head.append_child(&style).ok()?;
        Some(style)
    });
    let Some(text) = text else {
        return;
    };
    text.set_text_content(Some(css));
    // the file: a style sheet link before the text
    let link = document.get_element_by_id("theme-look");
    if file.is_empty() {
        if let Some(link) = link {
            link.remove();
        }
        return;
    }
    let link = link.or_else(|| {
        let link = document.create_element("link").ok()?;
        link.set_id("theme-look");
        let _ = link.set_attribute("rel", "stylesheet");
        head.insert_before(&link, Some(&text)).ok()?;
        Some(link)
    });
    if let Some(link) = link {
        if link.get_attribute("href").as_deref() != Some(file) {
            let _ = link.set_attribute("href", file);
        }
    }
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
    hide(&document, config);
    start(config);
}

/// The style rules that hide what the config leaves out (written anew
/// when the settings change).
fn hide(document: &web_sys::Document, config: &Config) {
    let css = hidden_css(config);
    let style = document.get_element_by_id("config-tools").or_else(|| {
        let style = document.create_element("style").ok()?;
        style.set_id("config-tools");
        document.head()?.append_child(&style).ok()?;
        Some(style)
    });
    if let Some(style) = style {
        style.set_text_content(Some(&css));
    }
}

/// The settings in use changed (the site settings' editor tries them out):
/// the page hides what they leave out.
pub fn reapply() {
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        hide(&document, &config::get());
    }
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
    // (the product database's tab only where one is set up)
    if !config.shows("products") && !config.tools.hide.iter().any(|r| r == "products") {
        css.push_str("[data-tool=\"products\"]{display:none !important}\n");
    }
    for r in &config.tools.hide {
        css.push_str(&format!(
            "[data-tool=\"{}\"]{{display:none !important}}\n",
            attr(r)
        ));
    }
    // the parts of the page around the tools: the config's, and for this
    // visit the link's (`?hide=header,tabs`)
    let asked = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|s| web_sys::UrlSearchParams::new_with_str(&s).ok())
        .and_then(|p| p.get("hide"))
        .unwrap_or_default();
    let parts = config
        .layout
        .hide
        .iter()
        .map(String::as_str)
        .chain(asked.split(',').map(str::trim));
    for part in parts {
        let selector = match part {
            "header" => ".app > .header",
            "file-line" => ".app > .file-info",
            "drop-zone" => ".app > .drop-zone",
            "tabs" => ".app .main-tabs",
            "sub-tabs" => ".app .sub-tabs",
            "back" => ".app .editor-back-bar",
            _ => continue,
        };
        css.push_str(&format!("{selector}{{display:none !important}}\n"));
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
