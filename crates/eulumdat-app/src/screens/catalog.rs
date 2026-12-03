//! The tools of the app, as every shell lists them: a shell builds its
//! navigation from this, so a tool that is written appears everywhere.

use serde::Serialize;

use crate::ui::Env;

/// Where a tool stands in the app's navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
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
    pub const ALL: [Group; 5] = [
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
            Group::Luminaire => t.luminaire.clone(),
            Group::Analysis => t.analysis.clone(),
            Group::Design => t.design.clone(),
            Group::Tools => t.tools.clone(),
            Group::Developer => "Developer".into(),
        }
    }
}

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
}

/// The tools a shell offers, in the order of its navigation. Screens that
/// are only parts of others (a panel beside a view of its own) are not
/// tools; the developer's gallery is listed when `developer` is set.
pub fn catalog(env: &Env, developer: bool) -> Vec<Tool> {
    let t = &env.locale;
    let f = &t.dashboard.features;
    let tool = |route, title: &str, icon, group, about: &str, needs_luminaire| Tool {
        route,
        title: title.to_string(),
        icon,
        group,
        about: about.to_string(),
        needs_luminaire,
    };
    let mut tools = vec![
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
            &t.luminaire.summary.description,
            true,
        ),
        tool(
            "intensity-table",
            &t.ui.tabs.intensity,
            "🔢",
            Group::Luminaire,
            &t.ui.data_table.copy_to_clipboard,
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
            "street",
            &f.street_title,
            "🛣",
            Group::Design,
            &f.street_desc,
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
            "picture-colours",
            &f.digitizer_title,
            "🖼",
            Group::Tools,
            &f.digitizer_desc,
            false,
        ),
    ];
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::{open, ROUTES};

    #[test]
    fn every_tool_is_a_screen_that_opens_and_every_screen_is_listed_or_a_part() {
        // parts of other screens: no tools of their own
        const PARTS: [&str; 11] = [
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
            routes.extend(PARTS);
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
        assert_eq!(json[0]["route"], "luminaire");
        assert_eq!(json[0]["group"], "luminaire");
        assert_eq!(json[2]["needs_luminaire"], true);
    }
}
