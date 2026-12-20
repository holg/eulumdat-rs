//! The editor's tabs as links (`#tab=<id>` and the keys each tab owns) and
//! the tab a shared screen's route is shown in (a Lisp script's
//! `APP-SHOW`). Moved here from the editor's own component: the
//! navigation goes over to the app's catalogue step by step.

use crate::shell::page::Tab;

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
        Tab::ProductsTab => "products",
        Tab::ThemeTab => "theme",
        Tab::AdminTab => "admin",
        Tab::GldfTab => "gldf",
        Tab::Gldf3dTab => "gldf-3d",
        Tab::L3dTab => "l3d",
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
        "outdoor" => Tab::AreaDesignerTab,
        "interior" | "interior-plan" => Tab::ZonalDesignerTab,
        "sensors" => Tab::SensorTab,
        "light-scene" | "light-scene-panel" => Tab::SceneRtTab,
        "scene3d" | "scene3d-panel" => Tab::Scene3DTab,
        "lisp-console" => Tab::LispTab,
        "products" => Tab::ProductsTab,
        "theme-editor" => Tab::ThemeTab,
        "admin" => Tab::AdminTab,
        "gldf" => Tab::GldfTab,
        "gldf-3d-panel" => Tab::Gldf3dTab,
        "l3d" => Tab::L3dTab,
        _ => return None,
    })
}

/// The catalogue tool a sub-tab stands for (`candelabra.config.json` leaves
/// tools out by these names); `None` for a view of a tool with several.
pub fn tool_of_tab(tab: Tab) -> Option<&'static str> {
    Some(match tab {
        Tab::Intensity => "intensity-table",
        Tab::LispTab => "lisp-console",
        Tab::ProductsTab => "products",
        Tab::ThemeTab => "theme-editor",
        Tab::AdminTab => "admin",
        Tab::Spectral => "spectral",
        Tab::Greenhouse => "ppfd",
        Tab::BimTab => "bim",
        Tab::GldfTab => "gldf",
        Tab::Gldf3dTab => "gldf-3d-panel",
        Tab::L3dTab => "l3d",
        Tab::SceneRtTab => "light-scene",
        Tab::Scene3DTab => "scene3d",
        _ => return None,
    })
}

/// A tab's name in the editor's tab bar.
pub fn tab_label(tab: Tab, locale: &eulumdat_i18n::Locale) -> String {
    match tab {
        Tab::General => locale.ui.tabs.general.clone(),
        Tab::Dimensions => locale.ui.tabs.dimensions.clone(),
        Tab::LampSets => locale.ui.tabs.lamp_sets.clone(),
        Tab::DirectRatios => locale.ui.tabs.direct_ratios.clone(),
        Tab::Intensity => locale.ui.tabs.intensity.clone(),
        Tab::LispTab => locale.ui.lisp.title.clone(),
        Tab::ProductsTab => locale.ui.products.title.clone(),
        Tab::ThemeTab => locale.ui.theme_editor.title.clone(),
        Tab::AdminTab => locale.ui.admin.title.clone(),
        Tab::Diagram2D => locale.ui.tabs.diagram_2d.clone(),
        Tab::Diagram3D => locale.ui.tabs.diagram_3d.clone(),
        Tab::Heatmap => locale.ui.tabs.heatmap.clone(),
        Tab::Cone => locale.ui.tabs.cone.clone(),
        Tab::Spectral => locale.ui.tabs.spectral.clone(),
        Tab::Greenhouse => locale.ui.tabs.greenhouse.clone(),
        Tab::BugRating => locale.ui.tabs.bug_rating.clone(),
        Tab::Lcs => locale.ui.tabs.lcs.clone(),
        Tab::FloodlightVH => locale.ui.tabs.floodlight_vh.clone(),
        Tab::FloodlightIsolux => locale.ui.tabs.floodlight_isolux.clone(),
        Tab::FloodlightIsoView => locale.ui.tabs.iso_view.clone(),
        Tab::FloodlightIsocandela => locale.ui.tabs.floodlight_isocandela.clone(),
        Tab::ValidationTab => locale.ui.tabs.validation.clone(),
        Tab::CompareTab => locale.ui.tabs.compare.clone(),
        Tab::BimTab => locale.ui.tabs.bim.clone(),
        Tab::Scene3DTab => locale.ui.tabs.scene_3d.clone(),
        Tab::SceneRtTab => locale.ui.tabs.scene_rt.clone(),
        Tab::AreaDesignerTab => locale.ui.tabs.area_designer.clone(),
        Tab::ZonalDesignerTab => locale.ui.tabs.zonal_designer.clone(),
        Tab::GonioSimTab => locale.goniosim.title.clone(),
        Tab::SpectrumDemoTab => locale.spectrum_lab.title.clone(),
        Tab::DaylightSkyTab => locale.spectrum_lab.sky_tab_title.clone(),
        Tab::StreetDesignTab => locale.ui.tabs.street_design.clone(),
        Tab::SensorTab => locale.ui.sensor.tab.clone(),
        Tab::GldfTab => locale.ui.gldf.title.clone(),
        // (gldf-rs-app's own words, as gldf.icu says them)
        Tab::Gldf3dTab => {
            eulumdat_app::screens::gldf::g("gldf.bevy_viewer.title", &locale.meta.code)
        }
        Tab::L3dTab => eulumdat_app::screens::gldf::g("l3d.title", &locale.meta.code),
    }
}
