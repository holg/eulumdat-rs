//! The start page (the dashboard): the shared screen `overview` of
//! eulumdat-app (what to do with the luminaire in work, the project's
//! luminaires in one of three layouts, their diagrams, the sensors, every
//! tool as a card). Where it leads the web goes: an editor tab, the
//! Compare tab (luminaires or sensors), the sensor page, the projects'
//! overlay, the chart dialog, the web's own pages (the Bevy demos, the
//! quiz, the landing page).

use eulumdat_app::screens::overview::{intent, Overview, CAP_HOST_SENSORS, CAP_WEB_PAGES};
use eulumdat_app::screens::{interior::CAP_LIGHT_SCENE, skyglow::CAP_SKYGLOW, tm25::CAP_TM25};
use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs, Screen};
use leptos::prelude::*;

use crate::components::app::{Tab, ViewMode};
use crate::components::sensor_view::{SensorFiles, SensorUi};
use crate::screen::ScreenHandle;

/// What the shell offers the overview: its Light scene tab, its own pages,
/// the project's sensors.
const CAPS: [&str; 5] = [
    CAP_LIGHT_SCENE,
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

/// Go to one of the site's pages (beside the app).
fn go_to(href: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.location().set_href(href);
    }
}

/// The start page. `view_mode` / `tab`: where a tool is shown.
pub fn overview_page(set_view_mode: WriteSignal<ViewMode>, set_tab: WriteSignal<Tab>) -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let sensor_files = use_context::<SensorFiles>();
    let sensor_ui = use_context::<SensorUi>();
    let compare = use_context::<super::compare::CompareRequests>();
    let spectral_view = use_context::<super::spectral::SpectralViewRequest>();
    let projects = crate::components::projects_ui::ctx();
    let page_env = super::page_env();

    let env = super::untrack(page_env).with_caps(&CAPS);
    let screen = ScreenHandle::new(env.clone(), Overview::open(&env, &layout_link()));
    let screen = super::at_home(screen, move || page_env().with_caps(&CAPS));
    // the project's sensors are the app's while the start page shows
    if let Some(files) = sensor_files {
        Effect::new(move |_| {
            let list = files.0.get();
            let app = super::app();
            if app.read(|s| s.sensors != list) {
                app.update(|s| s.sensors = list);
            }
        });
    }
    let show = move |tab: Tab| {
        set_view_mode.set(ViewMode::Editor);
        set_tab.set(tab);
    };
    screen.on_effect(move |effect| {
        if let ShellEffect::Intent { name, .. } = effect {
            if name == intent::LOAD_DEMO_SENSORS {
                if let Some(files) = sensor_files {
                    crate::components::sensor_view::add_demo(files.0);
                }
            }
            return;
        }
        let ShellEffect::Navigate { route, link } = effect else {
            return;
        };
        let get = |k: &str| link.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
        match route.as_str() {
            "overview" => {}
            // the web's own pages
            "welcome" => go_to("../"),
            "quiz" => go_to("quiz.html"),
            "skyglow" => go_to(&match get("scene") {
                Some(scene) => format!("?wasm=skyglow_demo&scene={scene}"),
                None => "?wasm=skyglow_demo".to_string(),
            }),
            "tm25" => go_to("?wasm=tm25"),
            "projects" | "project-editor" => {
                if let Some(ctx) = projects {
                    ctx.editing
                        .set(get("project").filter(|_| route == "project-editor"));
                    ctx.overview.set(true);
                }
            }
            "chart-digitizer" => super::open_chart_link(link.clone()),
            // the sensor picked, on its page
            "sensors" => {
                if let (Some(files), Some(ui)) = (sensor_files, sensor_ui) {
                    if let Some(name) = get("pick") {
                        let at = files
                            .0
                            .with_untracked(|v| v.iter().position(|f| f.name == name));
                        ui.use_loaded.set(false);
                        ui.selected.set(at.unwrap_or(0));
                    }
                }
                show(Tab::SensorTab);
            }
            "sensor-compare" => {
                if let Some(c) = compare {
                    if !c.sensors_mode.get_untracked() {
                        c.sensors_mode.set(true);
                    }
                    // (two named on the start page: those two)
                    if let (Some(a), Some(b)) = (get("a"), get("b")) {
                        c.pair.set(Some((a, b)));
                    }
                }
                show(Tab::CompareTab);
            }
            "compare" => {
                if let Some(c) = compare {
                    if c.sensors_mode.get_untracked() {
                        c.sensors_mode.set(false);
                    }
                }
                show(Tab::CompareTab);
            }
            route => {
                // the Spectral tab's view a card asks for (colour quality)
                if route == "spectral" {
                    if let (Some(request), Some(view)) = (spectral_view, get("spectralview")) {
                        request.0.set(Some(view));
                    }
                }
                if let Some(tab) = super::tab_of_route(route, link) {
                    show(tab);
                }
            }
        }
    });
    view! { <div class="overview-page">{screen.view()}</div> }.into_any()
}
