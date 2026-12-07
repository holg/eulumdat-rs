//! The web's top panel: the shared part `app-bar` of eulumdat-app (the
//! File and Project menus, appearance, units, photometric observer,
//! language, Help) beside the site's name. The web answers what the panel
//! asks: its own File › Open (it reads more kinds than the app core: GLDF
//! containers, pictures and PDFs for the digitizer, ray files …), its own
//! File items (the shown diagram as SVG, PNG, JPEG), the appearance and the
//! language, and where a menu leads ([`super::nav::Nav`]). The units and
//! the observer the panel sets are the app's: the page follows them.

use eulumdat::UnitSystem;
use eulumdat_app::app::CandelabraExt;
use eulumdat_app::screens::app_bar::{intent, AppBar, CAP_HOST_OPEN};
use eulumdat_app::screens::overview::{intent as overview_intent, CAP_HOST_SENSORS};
use eulumdat_app::ui::{Effect as ShellEffect, Opt, Screen};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::screen::ScreenHandle;
use crate::shell::page::{OpenFiles, Tab, ViewMode};
use crate::shell::sensor_view::SensorFiles;
use crate::shell::theme::ThemeMode;

/// What the web offers the panel: its own File › Open, the project's
/// sensors.
const CAPS: [&str; 2] = [CAP_HOST_OPEN, CAP_HOST_SENSORS];

/// The files the web's File › Open takes (everything it can read).
const OPENS: &str = ".ldt,.LDT,.ies,.IES,.gldf,.GLDF,.xml,.XML,.json,.JSON,.spdx,.SPDX,.spd,.SPD,.csv,.CSV,.oxl,.OXL,.oxc,.OXC,.png,.PNG,.jpg,.JPG,.jpeg,.JPEG,.webp,.WEBP,.pdf,.PDF,.tm25ray,.TM25RAY,.ray,.RAY";

/// The appearance kept by the panel (`eulumdat_theme`), else the system's.
pub fn initial_theme() -> ThemeMode {
    let kept = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item("eulumdat_theme").ok().flatten());
    match kept.as_deref() {
        Some("dark") => ThemeMode::Dark,
        Some("light") => ThemeMode::Light,
        _ => crate::shell::branding::first_theme()
            .unwrap_or_else(crate::shell::theme::detect_system_theme),
    }
}

/// What the page lends the panel.
pub struct AppBarLinks {
    pub set_theme: WriteSignal<ThemeMode>,
    pub set_view_mode: WriteSignal<ViewMode>,
    pub set_tab: WriteSignal<Tab>,
    /// The web's own File items (their groups set), and what one does.
    pub items: Signal<Vec<Opt>>,
    pub on_item: Callback<String>,
}

/// The top panel.
pub fn app_bar(links: AppBarLinks) -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let nav = super::nav::Nav::new(links.set_view_mode, links.set_tab);
    let open_files = use_context::<OpenFiles>();
    let sensor_files = use_context::<SensorFiles>();
    let units = use_context::<(ReadSignal<UnitSystem>, WriteSignal<UnitSystem>)>();
    let observer = use_context::<crate::shell::observer_ui::ObserverSetting>();
    let (_, set_language) = crate::i18n::use_language();
    let page_env = super::page_env();

    let env = super::untrack(page_env).with_caps(&CAPS);
    let screen = ScreenHandle::new(env.clone(), AppBar::open(&env, &Vec::new()));
    let screen = super::at_home(screen, move || page_env().with_caps(&CAPS));
    // the web's own File items follow the page (the tab shown, the language)
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let items = links.items.get();
            screen.update(move |m| {
                if m.host_items != items {
                    m.host_items = items;
                }
            });
        }
    });
    // the units and the observer the panel sets are the page's too
    let app = super::app();
    let watch = app.watch({
        let app = app.clone();
        move || {
            let app = app.clone();
            set_timeout(
                move || {
                    let (u, o) = app.read(|s| (s.units, s.observer));
                    if let Some((read, write)) = units {
                        if read.try_get_untracked().is_some_and(|now| now != u) {
                            write.set(u);
                        }
                    }
                    if let Some(setting) = observer {
                        if setting.0.try_get_untracked().is_some_and(|now| now != o) {
                            setting.0.set(o);
                        }
                    }
                },
                std::time::Duration::ZERO,
            );
        }
    });
    let watch = StoredValue::new_local(Some(watch));
    on_cleanup(move || {
        let _ = watch.try_update_value(|w| w.take());
    });
    // the web's own File › Open: a file chooser of everything it reads
    let input = NodeRef::<leptos::html::Input>::new();
    screen.on_effect(move |effect| match effect {
        ShellEffect::Intent { name, arg } => match name.as_str() {
            intent::SET_THEME => {
                let dark = arg.get("theme").and_then(|t| t.as_str()) == Some("dark");
                links.set_theme.set(if dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                });
            }
            intent::SET_LANGUAGE => {
                if let Some(code) = arg.get("lang").and_then(|l| l.as_str()) {
                    set_language.set(eulumdat_i18n::Language::from_code(code));
                }
            }
            intent::OPEN_FILES => {
                if let Some(el) = input.get_untracked() {
                    el.click();
                }
            }
            intent::HOST_ITEM => {
                if let Some(key) = arg.get("key").and_then(|k| k.as_str()) {
                    links.on_item.run(key.to_string());
                }
            }
            overview_intent::LOAD_DEMO_SENSORS => super::overview::add_demo_sensors(sensor_files),
            _ => {}
        },
        ShellEffect::Navigate { route, link } => nav.go(route, link),
        _ => {}
    });
    let on_change = move |ev: leptos::ev::Event| {
        let Some(el) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let files: Vec<web_sys::File> = el
            .files()
            .map(|list| (0..list.length()).filter_map(|i| list.get(i)).collect())
            .unwrap_or_default();
        // (the same file can be picked again)
        el.set_value("");
        if let Some(open) = open_files {
            open.open(files);
        }
    };
    view! {
        <div class="app-bar-host">
            {screen.view()}
            <input node_ref=input type="file" accept=OPENS multiple style="display: none;"
                aria-label="Open files" on:change=on_change />
        </div>
    }
    .into_any()
}
