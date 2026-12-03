//! The editor's tabs as links (`#tab=<id>` and the keys each tab owns) and
//! the tab a shared screen's route is shown in (a Lisp script's
//! `APP-SHOW`). Moved here from the editor's own component: the
//! navigation goes over to the app's catalogue step by step.

use crate::components::app::Tab;

/// The `tab=` id of a tab (the start-up link reads the same ids).
pub fn tab_link_id(tab: Tab) -> Option<&'static str> {
    Some(match tab {
        Tab::General => "info",
        Tab::Dimensions => "dimensions",
        Tab::LampSets => "lamps",
        Tab::DirectRatios => "direct-ratios",
        Tab::Intensity => "intensity",
        Tab::Diagram2D => "diagrams",
        Tab::Diagram3D => "3d",
        Tab::Heatmap => "heatmap",
        Tab::Cone => "cone",
        Tab::FloodlightVH => "vh",
        Tab::FloodlightIsolux => "isolux",
        Tab::FloodlightIsoView => "iso-view",
        Tab::FloodlightIsocandela => "isocandela",
        Tab::Spectral => "spectral",
        Tab::Greenhouse => "greenhouse-tab",
        Tab::BugRating => "bug",
        Tab::Lcs => "lcs",
        Tab::ValidationTab => "validation",
        Tab::CompareTab => "compare",
        Tab::BimTab => "bim",
        Tab::Scene3DTab => "scene-3d",
        Tab::SceneRtTab => "light-scene",
        Tab::AreaDesignerTab => "area",
        Tab::ZonalDesignerTab => "interior",
        Tab::GonioSimTab => "goniosim",
        Tab::SpectrumDemoTab => "spectrum-lab",
        Tab::DaylightSkyTab => "daylight",
        Tab::StreetDesignTab => "street",
        Tab::SensorTab => "sensor",
        Tab::LispTab => "lisp",
    })
}

/// The tab a link key belongs to (`None`: every view, e.g. `sample`).
pub fn link_key_tab(key: &str) -> Option<Tab> {
    match key {
        "spectralview" | "weighting" | "wcmp" | "wcurve" | "wsrc" | "wbase" | "wbb" | "wcut" => {
            Some(Tab::Spectral)
        }
        "spd" => Some(Tab::SpectrumDemoTab),
        // the goniophotometer's cover, photon count and view
        "cover" | "photons" | "gdiagram" => Some(Tab::GonioSimTab),
        // the Daylight & Sky screen's place and moment
        "skyplace" | "skylat" | "skylon" | "skyutc" | "skydst" | "skyname" | "skydate"
        | "skytime" | "skyscene" => Some(Tab::DaylightSkyTab),
        // the street designer's own keys (`street_link_hooks`)
        "standard" | "obs" => Some(Tab::StreetDesignTab),
        _ => None,
    }
}

/// The editor's tab that shows `route` (with its link: the diagrams' `view`,
/// the luminaire data's `part`); `None` for screens the editor has no tab
/// for (they open on their own page: `?screen=<route>`).
pub fn tab_of_route(route: &str, link: &[(String, String)]) -> Option<Tab> {
    let key = |k: &str| {
        link.iter()
            .find(|(name, _)| name == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    };
    Some(match route {
        "luminaire" => Tab::General,
        "luminaire-data" => match key("part") {
            "dimensions" => Tab::Dimensions,
            "lamps" => Tab::LampSets,
            "direct-ratios" => Tab::DirectRatios,
            _ => Tab::General,
        },
        "intensity-table" => Tab::Intensity,
        "diagrams" => match key("view") {
            "3d" => Tab::Diagram3D,
            "heatmap" => Tab::Heatmap,
            "cone" => Tab::Cone,
            "vh" => Tab::FloodlightVH,
            "isolux" | "isolux-bands" => Tab::FloodlightIsolux,
            "iso-view" => Tab::FloodlightIsoView,
            "isocandela" => Tab::FloodlightIsocandela,
            "bug" => Tab::BugRating,
            "lcs" => Tab::Lcs,
            _ => Tab::Diagram2D,
        },
        "validation" => Tab::ValidationTab,
        "bim" => Tab::BimTab,
        "compare" | "sensor-compare" => Tab::CompareTab,
        "spectral" | "weighting" => Tab::Spectral,
        "ppfd" => Tab::Greenhouse,
        "spectrum-lab" => Tab::SpectrumDemoTab,
        "daylight-sky" => Tab::DaylightSkyTab,
        "goniometer" => Tab::GonioSimTab,
        "street" => Tab::StreetDesignTab,
        "interior" | "interior-plan" => Tab::ZonalDesignerTab,
        "sensors" => Tab::SensorTab,
        "light-scene" | "light-scene-panel" => Tab::SceneRtTab,
        "lisp-console" => Tab::LispTab,
        _ => return None,
    })
}
