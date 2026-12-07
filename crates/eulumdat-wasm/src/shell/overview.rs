//! The start page (the dashboard): the shared screen `overview` of
//! eulumdat-app (what to do with the luminaire in work, the project's
//! luminaires in one of three layouts, their diagrams, the sensors, every
//! tool as a card). Where it leads the web goes ([`super::nav::Nav`]).

use eulumdat_app::app::CandelabraExt;
use eulumdat_app::screens::overview::{intent, Overview, CAP_HOST_SENSORS, CAP_WEB_PAGES};
use eulumdat_app::screens::{
    catalog::CAP_GREENHOUSE, interior::CAP_LIGHT_SCENE, scene3d::CAP_SCENE3D, skyglow::CAP_SKYGLOW,
    tm25::CAP_TM25,
};
use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs, Screen};
use leptos::prelude::*;

use crate::screen::ScreenHandle;
use crate::shell::page::{Tab, ViewMode};
use crate::shell::sensor_view::SensorFiles;

/// What the shell offers the overview: its Light scene tab, its own pages,
/// the project's sensors.
pub(crate) const CAPS: [&str; 7] = [
    CAP_LIGHT_SCENE,
    CAP_SCENE3D,
    CAP_GREENHOUSE,
    CAP_SKYGLOW,
    CAP_TM25,
    CAP_WEB_PAGES,
    CAP_HOST_SENSORS,
];

/// The page's `?template=` / `?dashboard=` (the layout asked for).
fn layout_link() -> LinkPairs {
    ["template", "dashboard"]
        .into_iter()
        .filter_map(|key| crate::i18n::get_url_param(key).map(|v| (key.to_string(), v)))
        .collect()
}

/// The project's sensors are the app's (the web keeps them in its
/// project): the start page and the top panel list them. Called once by
/// the page.
pub fn follow_sensors() {
    if let Some(files) = use_context::<SensorFiles>() {
        Effect::new(move |_| {
            let list = files.0.get();
            let app = super::app();
            if app.read(|s| s.sensors != list) {
                app.update(|s| s.sensors = list);
            }
        });
    }
}

/// Add the demo sensors to the project in use (what the start page and the
/// top panel ask with [`intent::LOAD_DEMO_SENSORS`]).
pub fn add_demo_sensors(files: Option<SensorFiles>) {
    if let Some(files) = files {
        crate::shell::sensor_view::add_demo(files.0);
    }
}

/// The start page. `view_mode` / `tab`: where a tool is shown.
pub fn overview_page(set_view_mode: WriteSignal<ViewMode>, set_tab: WriteSignal<Tab>) -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let nav = super::nav::Nav::new(set_view_mode, set_tab);
    let sensor_files = use_context::<SensorFiles>();
    let page_env = super::page_env();

    let env = super::untrack(page_env).with_caps(&CAPS);
    let screen = ScreenHandle::new(env.clone(), Overview::open(&env, &layout_link()));
    let screen = super::at_home(screen, move || page_env().with_caps(&CAPS));
    screen.on_effect(move |effect| match effect {
        ShellEffect::Intent { name, .. } if name == intent::LOAD_DEMO_SENSORS => {
            add_demo_sensors(sensor_files)
        }
        ShellEffect::Navigate { route, link } => nav.go(route, link),
        _ => {}
    });
    view! { <div class="overview-page">{screen.view()}</div> }.into_any()
}
