//! The tools of the app, as every shell lists them: a shell builds its
//! navigation from this, so a tool that is written appears everywhere.

use serde::Serialize;

use crate::ui::Env;

/// Where a tool stands in the app's navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Where the app starts: its Help, the overview of the workbench.
    Start,
    /// The luminaire itself: where it comes from, its data.
    Luminaire,
    /// What its light distribution says.
    Analysis,
    /// Planning with it.
    Design,
    /// Tools around data sheets and files.
    Tools,
    /// For those who build renderers.
    Developer,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Start,
        Group::Luminaire,
        Group::Analysis,
        Group::Design,
        Group::Tools,
        Group::Developer,
    ];

    /// Its heading in the user's language.
    pub fn title(self, env: &Env) -> String {
        let t = &env.locale.dashboard.groups;
        match self {
            Group::Start => t.start.clone(),
            Group::Luminaire => t.luminaire.clone(),
            Group::Analysis => t.analysis.clone(),
            Group::Design => t.design.clone(),
            Group::Tools => t.tools.clone(),
            Group::Developer => "Developer".into(),
        }
    }
}

/// The Light scene's route: a tool the shell draws itself (the path tracer
/// on its GPU, the shared `light-scene-panel` beside it); in the catalogue
/// only for shells with the capability `light_scene`.
pub const LIGHT_SCENE: &str = "light-scene";

/// Tools a shell draws itself (no shared screen of that route).
pub const SHELL_ROUTES: [&str; 6] = [LIGHT_SCENE, GLOBE, SKYGLOW, TM25, SCENE3D, GREENHOUSE];

/// The greenhouse demo of eulumdat-bevy ("vom Schweinestall zum
/// Gewächshaus": daylight through glazing, grow lights, canopy PPFD, the
/// spectral Monte Carlo): run by the shell, its own panel inside it.
pub const GREENHOUSE: &str = "greenhouse";

/// A shell that runs the greenhouse demo (the web: its own page).
pub const CAP_GREENHOUSE: &str = "greenhouse";

/// eulumdat-bevy's 3D scene viewer (a room, a road, a parking lot, an
/// outdoor area lit by the luminaire): run by the shell, the shared panel
/// ([`super::scene3d::Scene3dPanel`]) beside it.
pub const SCENE3D: &str = "scene3d";

/// The Skyglow demo: run by the shell (eulumdat-bevy in a view of its own),
/// the shared panel ([`super::skyglow::SkyglowPanel`]) beside it.
pub const SKYGLOW: &str = "skyglow";

/// The TM-25 ray viewer (what tm25.eu shows): run by the shell (eulumdat-bevy
/// in a view of its own), the shared panel ([`super::tm25::Tm25Panel`])
/// beside it. A shell without the viewer lists the panel by itself
/// (`tm25-panel`: it reads ray files itself, no 3D view of the rays).
pub const TM25: &str = "tm25";

/// The capability a shell route needs (a shell without it has no such tool).
pub fn shell_capability(route: &str) -> Option<&'static str> {
    match route {
        LIGHT_SCENE => Some(super::interior::CAP_LIGHT_SCENE),
        GLOBE => Some(super::globe::CAP_GLOBE),
        SKYGLOW => Some(super::skyglow::CAP_SKYGLOW),
        TM25 => Some(super::tm25::CAP_TM25),
        SCENE3D => Some(super::scene3d::CAP_SCENE3D),
        GREENHOUSE => Some(CAP_GREENHOUSE),
        _ => None,
    }
}

/// The 3D view of a variant of the GLDF editor's document (gldf-rs-app's
/// panel: the variant's model as a picture that turns).
#[cfg(feature = "gldf")]
pub const GLDF_3D: &str = <super::gldf3d::Gldf3dPanel as crate::ui::Screen>::ROUTE;

/// The globe of geodb-rs: drawn by the shell (its own wgpu view), the shared
/// panel ([`super::globe::GlobePanel`]) beside it.
pub const GLOBE: &str = "globe";

/// One tool: a screen a shell can open by its route.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tool {
    pub route: &'static str,
    pub title: String,
    /// A sign for it where a shell shows one.
    pub icon: &'static str,
    pub group: Group,
    /// One line on what it does.
    pub about: String,
    /// It works on the app's luminaire (a shell may dim it until one is
    /// opened).
    pub needs_luminaire: bool,
    /// A paid tool that is not bought here ([`crate::tier`]): it opens the
    /// Pro screen; a shell shows a lock on it.
    pub locked: bool,
}

/// The tools a shell offers, in the order of its navigation. Screens that
/// are only parts of others (a panel beside a view of its own) are not
/// tools; the developer's gallery is listed when `developer` is set.
pub fn catalog(env: &Env, developer: bool) -> Vec<Tool> {
    let mut tools = catalog_all(env, developer);
    let config = crate::config::get();
    tools.retain(|t| config.shows(t.route));
    tools
}

/// Every tool of the shell, whatever the site's settings leave out (the
/// admin lists them to choose from).
pub fn catalog_all(env: &Env, developer: bool) -> Vec<Tool> {
    let t = &env.locale;
    let f = &t.dashboard.features;
    // (the Help's words: the Skyglow demo is named there)
    let words = super::welcome::Words::of(&env.lang);
    let tool = |route, title: &str, icon, group, about: &str, needs_luminaire| Tool {
        route,
        title: title.to_string(),
        icon,
        group,
        about: about.to_string(),
        needs_luminaire,
        locked: false,
    };
    let mut tools = vec![
        tool(
            "welcome",
            &t.ui.app_bar.help,
            "❓",
            Group::Start,
            &t.ui.app_bar.help_tip,
            false,
        ),
        tool(
            "overview",
            &t.ui.app_bar.overview,
            "🏠",
            Group::Start,
            &t.ui.app_bar.overview_tip,
            false,
        ),
        tool(
            "projects",
            &t.dashboard.projects_overview.all_projects,
            "🗂",
            Group::Start,
            &t.ui.app_bar.projects_note,
            false,
        ),
        tool(
            "luminaire",
            &t.ui.header.file_menu.section_luminaire,
            "💡",
            Group::Luminaire,
            &t.dashboard.guide.step1,
            false,
        ),
        tool(
            "luminaire-data",
            &t.ui.tabs.info,
            "📋",
            Group::Luminaire,
            &t.ui.app_bar.info_tip,
            true,
        ),
        tool(
            "intensity-table",
            &t.ui.tabs.intensity,
            "🔢",
            Group::Luminaire,
            &t.ui.app_bar.intensity_tip,
            true,
        ),
        tool(
            "bim",
            &t.ui.tabs.bim,
            "🏗",
            Group::Luminaire,
            &t.ui.bim.info_text,
            true,
        ),
        tool(
            "diagrams",
            &t.ui.tabs.diagrams,
            "📈",
            Group::Analysis,
            &f.editor_desc,
            true,
        ),
        tool(
            "ppfd",
            &t.ui.diagram.title_greenhouse,
            "🌱",
            Group::Analysis,
            &super::ppfd::about(env),
            true,
        ),
        tool(
            "spectral",
            &t.ui.tabs.spectral,
            "🎨",
            Group::Analysis,
            &f.spectral_desc,
            true,
        ),
        tool(
            "weighting",
            &t.ui.weighting.subtab,
            "⚖️",
            Group::Analysis,
            &t.ui.weighting.intro,
            true,
        ),
        tool(
            "spectrum-lab",
            &t.spectrum_lab.title,
            "🌈",
            Group::Analysis,
            &f.spectrum_lab_desc,
            false,
        ),
        tool(
            "goniometer",
            &f.gonio_title,
            "🔬",
            Group::Analysis,
            &f.gonio_desc,
            true,
        ),
        tool(
            "compare",
            &t.ui.tabs.compare,
            // (with the emoji selector: a plain arrow is drawn in the text's
            // colour and all but vanishes in a dimmed list)
            "\u{2194}\u{FE0F}",
            Group::Analysis,
            &t.ui.compare.empty_hint,
            true,
        ),
        tool(
            "validation",
            &f.validation_title,
            "✅",
            Group::Analysis,
            &f.validation_desc,
            true,
        ),
        tool(
            "interior",
            &f.interior_title,
            "🏠",
            Group::Design,
            &f.interior_desc,
            true,
        ),
        tool(
            "outdoor",
            &f.area_title,
            "🌳",
            Group::Design,
            &f.area_desc,
            true,
        ),
        tool(
            "street",
            &f.street_title,
            "🛣",
            Group::Design,
            &f.street_desc,
            true,
        ),
        tool(
            LIGHT_SCENE,
            &f.light_scene_title,
            "🎬",
            Group::Design,
            &f.light_scene_desc,
            false,
        ),
        tool(
            SCENE3D,
            &f.scene_3d_title,
            "🧊",
            Group::Design,
            &f.scene_3d_desc,
            true,
        ),
        tool(
            "sensors",
            &f.sensor_title,
            "📡",
            Group::Design,
            &f.sensor_desc,
            false,
        ),
        tool(
            "sensor-compare",
            &t.ui.sensor_compare.title,
            "🆚",
            Group::Design,
            &t.ui.sensor_compare.intro,
            false,
        ),
        tool(
            "daylight-sky",
            &t.spectrum_lab.sky_tab_title,
            "🌇",
            Group::Design,
            &f.daylight_desc,
            false,
        ),
        tool(
            GLOBE,
            &t.ui.globe.title,
            "🌍",
            Group::Design,
            &t.ui.globe.about,
            false,
        ),
        tool(
            GREENHOUSE,
            &f.greenhouse_title,
            "🌱",
            Group::Design,
            &f.greenhouse_desc,
            false,
        ),
        tool(
            SKYGLOW,
            &words.get("a3_4"),
            "🌌",
            Group::Tools,
            &words.get("a3_4s"),
            false,
        ),
        tool(
            TM25,
            &words.get("a4_3"),
            "✨",
            Group::Tools,
            &words.get("a4_3s"),
            false,
        ),
        tool(
            "chart-digitizer",
            &f.digitizer_title,
            "🖼",
            Group::Tools,
            &f.digitizer_desc,
            false,
        ),
        tool(
            "quiz",
            &f.quiz_title,
            "🎓",
            Group::Tools,
            &f.quiz_desc,
            false,
        ),
    ];
    // gldf.icu's editor (the shells that carry gldf-rs)
    #[cfg(feature = "gldf")]
    tools.push(tool(
        "gldf",
        // (the title carries its icon on the screen itself)
        t.ui.gldf.title.trim_start_matches('📦').trim(),
        "📦",
        Group::Luminaire,
        &t.ui.gldf.about,
        false,
    ));
    // gldf-rs-app's 3D view of the GLDF document's variants, and l3d-rs's
    // L3D editor (the luminaire's 3D model: parts, joints, light emitting
    // objects, geometry files), as gldf.icu titles them
    #[cfg(feature = "gldf")]
    {
        let title = super::gldf::g("gldf.bevy_viewer.title", &env.lang);
        let about = super::gldf::g("gldf.bevy_viewer.model_description", &env.lang);
        tools.push(tool(
            GLDF_3D,
            title.trim_start_matches('🎬').trim(),
            "🎬",
            Group::Luminaire,
            &about,
            false,
        ));
        let title = super::gldf::g("l3d.title", &env.lang);
        let about = super::gldf::g("l3d.about", &env.lang);
        tools.push(tool(
            <super::l3d::L3dEditor as crate::ui::Screen>::ROUTE,
            title.trim_start_matches('🧊').trim(),
            "🧊",
            Group::Luminaire,
            &about,
            false,
        ));
    }
    // a product database to pick luminaires from, where one is set up
    // (`candelabra.config.json`; `config.shows` leaves it out otherwise)
    tools.push(tool(
        "products",
        t.ui.products.title.trim_start_matches('🗄').trim(),
        "🗄",
        Group::Luminaire,
        &t.ui.products.about,
        false,
    ));
    // AutoLISP on the luminaire (the shells that carry acadlisp)
    #[cfg(feature = "lisp")]
    tools.push(tool(
        "lisp-console",
        t.ui.lisp.title.trim_start_matches('λ').trim(),
        "λ",
        Group::Tools,
        &t.ui.lisp.about,
        false,
    ));
    // the TM-25 panel reads ray files itself where no viewer runs beside it
    // (no 3D view of the rays there, everything else)
    if !env.has(super::tm25::CAP_TM25) {
        for t in tools.iter_mut().filter(|t| t.route == TM25) {
            t.route = <super::tm25::Tm25Panel as crate::ui::Screen>::ROUTE;
        }
    }
    // the shell's own tools (the Light scene, the globe, the Bevy tools: an
    // engine of the shell, the shared panel beside it) only where it has them
    tools.retain(|t| shell_capability(t.route).is_none_or(|cap| env.has(cap)));
    // (what the build's owner left out: `candelabra.config.json`)
    // Pro, where the shell sells it and it is not bought: its tools locked,
    // and what it is as the first tool after the Help
    if crate::tier::selling(env) {
        for t in &mut tools {
            t.locked = crate::tier::locked(env, t.route);
        }
        let at = tools.iter().position(|t| t.route != "welcome").unwrap_or(0);
        tools.insert(
            at,
            Tool {
                route: "pro",
                title: env.locale.ui.pro.title.clone(),
                icon: "⭐",
                group: Group::Start,
                about: env.locale.ui.pro.about.clone(),
                needs_luminaire: false,
                locked: false,
            },
        );
    }
    if developer {
        tools.push(tool(
            "gallery",
            "Gallery",
            "🧩",
            Group::Developer,
            "Every node kind of the protocol, wired",
            false,
        ));
    }
    tools
}

/// What a native shell writes itself (its window's and menu bar's
/// titles), in the user's language: the app's name, and the standard
/// titles of the Mac's menu bar.
pub fn shell_strings(env: &Env) -> serde_json::Value {
    let t = &env.locale.ui;
    let a = &t.app_bar;
    serde_json::json!({
        "app": crate::config::get().name_or(&t.header.title),
        "about": t.header.about,
        "help": a.help,
        "hide": a.mac_hide,
        "hide_others": a.mac_hide_others,
        "show_all": a.mac_show_all,
        "quit": a.mac_quit,
        "edit": a.mac_edit,
        "undo": a.mac_undo,
        "redo": a.mac_redo,
        "cut": a.mac_cut,
        "copy": a.mac_copy,
        "paste": a.mac_paste,
        "select_all": a.mac_select_all,
        "window": a.mac_window,
        "minimize": a.mac_minimize,
        "zoom": a.mac_zoom,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::{open, ROUTES};

    #[test]
    fn every_tool_is_a_screen_that_opens_and_every_screen_is_listed_or_a_part() {
        // parts of other screens: no tools of their own (the TM-25 panel
        // is a tool by itself where no viewer runs: so here, without
        // capabilities)
        const PARTS: [&str; 18] = [
            "app-bar",
            "skyglow-panel",
            "scene3d-panel",
            "globe-panel",
            // (the digitizer's first prototype: kept for its tests)
            "picture-colours",
            "floor",
            "project-editor",
            "light-scene-panel",
            "interior-plan",
            "interior-observer",
            "sensor-planning",
            "sensor-plan-results",
            "emergency-planning",
            "emergency-results",
            "ifc-room",
            "natural-light",
            "natural-light-results",
            "site-map",
        ];
        for lang in ["en", "de", "zh"] {
            let env = Env::new(lang);
            let tools = catalog(&env, true);
            // (a shell with a Light scene of its own gets that tool too)
            assert!(tools.iter().all(|t| t.route != LIGHT_SCENE));
            let with = catalog(&env.clone().with_caps(&["light_scene"]), true);
            assert!(with.iter().any(|t| t.route == LIGHT_SCENE));
            // the TM-25 viewer where the shell runs one, else the panel
            // reading ray files itself; never both
            let has = |tools: &[Tool], route: &str| tools.iter().any(|t| t.route == route);
            assert!(has(&tools, "tm25-panel") && !has(&tools, TM25));
            let viewer = catalog(
                &env.clone().with_caps(&[super::super::tm25::CAP_TM25]),
                true,
            );
            assert!(has(&viewer, TM25) && !has(&viewer, "tm25-panel"));
            let mut routes: Vec<&str> = tools.iter().map(|t| t.route).collect();
            for tool in &tools {
                assert!(ROUTES.contains(&tool.route), "{}", tool.route);
                assert!(
                    !tool.title.is_empty() && !tool.about.is_empty(),
                    "{lang} {}",
                    tool.route
                );
                assert!(open(tool.route, env.clone(), &Vec::new()).is_some());
            }
            routes.extend(PARTS.iter());
            // (the product database is a tool only where one is set up)
            assert!(!has(&tools, "products"));
            routes.push("products");
            // (the theme editor is a demonstration the File menu opens)
            routes.push("theme-editor");
            // (the site settings too)
            routes.push("admin");
            // (Pro is a tool only where the shell sells it)
            assert!(!has(&tools, "pro"));
            routes.push("pro");
            routes.sort_unstable();
            let mut all = ROUTES.to_vec();
            all.sort_unstable();
            assert_eq!(routes, all, "a screen that is neither a tool nor a part");
            // without the developer's switch the gallery is not offered
            assert!(catalog(&env, false).iter().all(|t| t.route != "gallery"));
            // every group has its heading
            for group in Group::ALL {
                assert!(!group.title(&env).is_empty());
            }
        }
    }

    #[test]
    fn the_catalogue_goes_over_the_wire() {
        let json = serde_json::to_value(catalog(&Env::new("en"), false)).unwrap();
        // the app starts with its Help and the overview, then the
        // luminaire's tools
        let start: Vec<&str> = json
            .as_array()
            .unwrap()
            .iter()
            .take_while(|t| t["group"] == "start")
            .map(|t| t["route"].as_str().unwrap())
            .collect();
        assert_eq!(start, ["welcome", "overview", "projects"]);
        let first = &json[start.len()];
        assert_eq!(first["route"], "luminaire");
        assert_eq!(first["group"], "luminaire");
        assert_eq!(json[start.len() + 2]["needs_luminaire"], true);
    }
}
