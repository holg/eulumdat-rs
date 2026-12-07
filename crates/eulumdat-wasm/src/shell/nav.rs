//! Where a shared screen leads, on the web: `Effect::Navigate` of the start
//! page, the top panel's menus and the overlays turned into the editor's
//! tabs, the sensor page, the Compare tab (luminaires or sensors), a floor
//! of the Interior designer, the projects' overlay, the chart dialog, a
//! saved Light scene, and the web's own pages (the landing page, the quiz,
//! the Bevy demos).

use eulumdat_app::app::CandelabraExt;
use eulumdat_app::ui::LinkPairs;
use leptos::prelude::*;

use crate::shell::page::{Tab, ViewMode};
use crate::shell::sensor_view::{SensorFiles, SensorUi};

/// Go to one of the site's pages (beside the app).
fn go_to(href: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.location().set_href(href);
    }
}

/// What the web needs to go where a screen leads. Made where the page is
/// set up (its contexts are taken then: a handler cannot look them up).
#[derive(Clone, Copy)]
pub struct Nav {
    set_view_mode: WriteSignal<ViewMode>,
    set_tab: WriteSignal<Tab>,
    sensor_files: Option<SensorFiles>,
    sensor_ui: Option<SensorUi>,
    compare: Option<super::compare::CompareRequests>,
    spectral_view: Option<super::spectral::SpectralViewRequest>,
    projects: Option<crate::shell::projects_ui::ProjectsCtx>,
    open_item: Option<super::projects::OpenProjectItem>,
}

impl Nav {
    pub fn new(set_view_mode: WriteSignal<ViewMode>, set_tab: WriteSignal<Tab>) -> Self {
        Self {
            set_view_mode,
            set_tab,
            sensor_files: use_context::<SensorFiles>(),
            sensor_ui: use_context::<SensorUi>(),
            compare: use_context::<super::compare::CompareRequests>(),
            spectral_view: use_context::<super::spectral::SpectralViewRequest>(),
            projects: crate::shell::projects_ui::ctx(),
            open_item: use_context::<super::projects::OpenProjectItem>(),
        }
    }

    /// The editor on this tab.
    fn show(&self, tab: Tab) {
        self.set_view_mode.set(ViewMode::Editor);
        self.set_tab.set(tab);
    }

    /// Go where `route` (with `link`) leads.
    pub fn go(&self, route: &str, link: &LinkPairs) {
        let get = |k: &str| link.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
        match route {
            "overview" => self.set_view_mode.set(ViewMode::Dashboard),
            // the web's own pages
            "welcome" => go_to("../"),
            "quiz" => go_to("?screen=quiz"),
            "skyglow" => go_to(&match get("scene") {
                Some(scene) => format!("?wasm=skyglow_demo&scene={scene}"),
                None => "?wasm=skyglow_demo".to_string(),
            }),
            "tm25" => go_to("?wasm=tm25"),
            "greenhouse" => go_to("?wasm=greenhouse_demo"),
            "projects" | "project-editor" => {
                if let Some(ctx) = self.projects {
                    ctx.editing
                        .set(get("project").filter(|_| route == "project-editor"));
                    ctx.overview.set(true);
                }
            }
            "chart-digitizer" => super::open_chart_link(link.clone()),
            // the sensor named, on its page
            "sensors" => {
                if let (Some(files), Some(ui)) = (self.sensor_files, self.sensor_ui) {
                    if let Some(name) = get("pick") {
                        let at = files
                            .0
                            .with_untracked(|v| v.iter().position(|f| f.name == name));
                        ui.use_loaded.set(false);
                        ui.selected.set(at.unwrap_or(0));
                    }
                }
                self.show(Tab::SensorTab);
            }
            "sensor-compare" => {
                if let Some(c) = self.compare {
                    if !c.sensors_mode.get_untracked() {
                        c.sensors_mode.set(true);
                    }
                    // (two named: those two)
                    if let (Some(a), Some(b)) = (get("a"), get("b")) {
                        c.pair.set(Some((a, b)));
                    }
                }
                self.show(Tab::CompareTab);
            }
            "compare" => {
                if let Some(c) = self.compare {
                    if c.sensors_mode.get_untracked() {
                        c.sensors_mode.set(false);
                    }
                }
                self.show(Tab::CompareTab);
            }
            // a floor of the project: the Interior designer shows it
            "interior" if get("floor").is_some_and(|f| f != "1") => {
                if let Some(floor) = get("floor") {
                    super::open_floor(&floor);
                }
                self.show(Tab::ZonalDesignerTab);
            }
            // a saved Light scene of the project (its item): opened as the
            // project menu opens it
            "light-scene" if get("scene").is_some() => {
                if let (Some(open), Some(item)) = (self.open_item, get("scene")) {
                    let project = super::app().read(|s| s.projects.current_id().to_string());
                    open.0.run((project, item));
                }
            }
            route => {
                // the Spectral tab's view a card asks for (colour quality)
                if route == "spectral" {
                    if let (Some(request), Some(view)) = (self.spectral_view, get("spectralview")) {
                        request.0.set(Some(view));
                    }
                }
                if let Some(tab) = super::tab_of_route(route, link) {
                    self.show(tab);
                } else {
                    // a screen the editor has no tab for: its own page
                    let hash = crate::link_state::encode(link);
                    go_to(&if hash.is_empty() {
                        format!("?screen={route}")
                    } else {
                        format!("?screen={route}#{hash}")
                    });
                }
            }
        }
    }
}

/// The routes [`Nav::go`] answers itself; every other one is shown in the
/// editor's tab of [`super::tab_of_route`].
#[cfg(test)]
const OWN_ROUTES: [&str; 12] = [
    "greenhouse",
    "overview",
    "welcome",
    "quiz",
    "skyglow",
    "tm25",
    "projects",
    "project-editor",
    "chart-digitizer",
    "sensors",
    "sensor-compare",
    "compare",
];

#[cfg(test)]
mod tests {
    use eulumdat_app::screens::catalog::catalog;
    use eulumdat_app::ui::Env;

    /// Every tool the web's start page and top panel offer has a place in
    /// the web (a tool the editor forgot led nowhere: "outdoor" did).
    #[test]
    fn every_tool_of_the_catalogue_has_a_place() {
        let env = Env::new("en").with_caps(&crate::shell::overview::CAPS);
        for developer in [false, true] {
            for tool in catalog(&env, developer) {
                let route = tool.route;
                assert!(
                    super::OWN_ROUTES.contains(&route)
                        || crate::shell::tab_of_route(route, &[]).is_some()
                        // (the developer's gallery: its own page)
                        || route == "gallery",
                    "the web has no place for the tool {route}"
                );
            }
        }
    }
}
