//! The tools' screens, written once for every platform. Each module holds
//! a screen's model, its `view` and its handlers (see [`crate::ui`]).
//!
//! - [`luminaire`]: the luminaire in work: a file opened, a sample taken;
//!   what it is in a few numbers.
//! - [`data`]: its data: the file's header to change, what follows from the
//!   light distribution.
//! - [`bim`]: its BIM parameters (TM-32-24), listed and saved.
//! - [`diagrams`]: its light distribution in every usual view.
//! - [`ppfd`]: the photon flux density under it as a grow light, over the
//!   mounting distance.
//! - [`compare`]: it and a second luminaire side by side, the numbers that
//!   differ, a report.
//! - [`validation`]: what is wrong or missing in its data.
//! - [`goniometer`]: it traced photon by photon, bare or behind a cover:
//!   the light distribution (and the spectrum) that comes out.
//! - [`light_scene`]: the Light scene's control panel (a fragment hosted
//!   next to the viewer).
//! - [`street`]: a road lit by it: the standard of a region, the plan,
//!   the checks, an optimizer, the exports.
//! - [`sensors`]: presence and motion detectors (plan, diagrams, ranges).
//! - [`intensity`]: a luminaire's intensity table, every value a cell to
//!   edit (a fragment in the editor's Data tab).
//! - [`interior`]: the Interior designer: a room lit by the zonal cavity
//!   method, one screen made of the parts below.
//! - [`interior_plan`]: the Interior designer's plan with luminaires to
//!   drag (a fragment hosted in the designer; by itself with the room's
//!   size and the results).
//! - [`interior_observer`]: what an interior design means under the CIE
//!   10° observer (a fragment under the designer's results).
//! - [`sensor_planning`]: detectors planned in a room or on an open area:
//!   the settings (they make the plan) and the results, two fragments of
//!   the designers.
//! - [`emergency_planning`]: emergency lighting planned in a room: the
//!   settings (they lay the luminaires out and check the plan against the
//!   chosen standard) and the results, two fragments of the Interior
//!   designer.
//! - [`ifc_room`]: a room of an IFC building model (its outline, its
//!   luminaires with their photometry, its exits), a fragment of the
//!   Interior designer.
//! - [`natural_light`]: what the sun, the twilight sky or the moon gives on
//!   open ground at a place and a moment, and what the luminaires could be
//!   dimmed to then: two fragments of the Outdoor designer.
//! - [`site_map`]: the Outdoor designer's site map (OpenStreetMap under the
//!   plan): its settings and the drag that moves it.
//! - [`picture`]: a chart picture's curves by their colours (the first
//!   slice of the chart digitizer: a file by token, jobs, a box dragged).
//! - [`gallery`]: every node kind on one screen, what a renderer is built
//!   and tested against.
//! - [`catalog`]: the tools as a shell lists them (titles, groups).

use eulumdat::diagram::SvgTheme;

use crate::ui::{DynSession, Env, LinkPairs, Screen, Session};

pub mod app_bar;
pub mod attach;
pub mod bim;
pub mod catalog;
pub mod chart;
pub mod compare;
pub mod data;
pub mod daylight;
pub mod diagrams;
pub mod emergency_planning;
pub mod floor;
/// gldf.icu's GLDF editor (gldf-rs-app's; Candelabra's state answers it:
/// [`crate::gldf_host`]).
#[cfg(feature = "gldf")]
pub use gldf_rs_app::screens::gldf;
/// The 3D view of a variant of the GLDF editor's document (gldf-rs-app's):
/// its model as a picture that turns.
#[cfg(feature = "gldf")]
pub use gldf_rs_app::screens::gldf3d;
/// l3d-rs's L3D editor (through gldf-rs-app: the GLDF product's models are
/// edited in place).
#[cfg(feature = "gldf")]
pub use gldf_rs_app::screens::l3d;
pub use gldf_rs_ui::screens::gallery;
pub mod admin;
pub mod globe;
pub mod goniometer;
pub mod ifc_room;
pub mod intensity;
pub mod interior;
pub mod interior_observer;
pub mod interior_plan;
pub mod light_scene;
#[cfg(feature = "lisp")]
pub mod lisp;
pub mod luminaire;
pub mod natural_light;
pub mod outdoor;
pub mod overview;
pub mod picture;
pub mod ppfd;
pub mod pro;
pub mod products;
pub mod project_editor;
pub mod projects;
pub mod quiz;
pub mod room_products;
pub mod scene3d;
pub mod sensor_compare;
pub mod sensor_planning;
pub mod sensors;
pub mod site_map;
pub mod skyglow;
pub mod spectral;
pub mod spectrum_lab;
pub mod street;
pub mod theme;
pub mod tm25;
pub mod validation;
pub mod weighting;
pub mod welcome;

/// The platform draws SVG in the page's own colours (CSS variables): the
/// web. Elsewhere a picture carries the light or dark set.
pub const CAP_CSS_VARIABLES: &str = "css_variables";

/// The colours and labels of the core's diagrams for where the screen
/// runs: the web's own theme through CSS variables, else the light or the
/// dark set; labels in the user's language.
pub fn svg_theme(env: &Env) -> SvgTheme {
    if env.has(CAP_CSS_VARIABLES) {
        SvgTheme::css_variables_with_locale(&env.locale)
    } else if env.dark {
        SvgTheme::dark_with_locale(&env.locale)
    } else {
        SvgTheme::light_with_locale(&env.locale)
    }
}

/// The routes [`open`] knows.
pub const ROUTES: &[&str] = &[
    app_bar::AppBar::ROUTE,
    luminaire::LuminaireHub::ROUTE,
    data::LuminaireData::ROUTE,
    bim::Bim::ROUTE,
    diagrams::Diagrams::ROUTE,
    ppfd::Ppfd::ROUTE,
    compare::Compare::ROUTE,
    validation::Validation::ROUTE,
    daylight::DaylightSky::ROUTE,
    spectral::Spectral::ROUTE,
    weighting::Weighting::ROUTE,
    spectrum_lab::SpectrumLab::ROUTE,
    goniometer::Goniometer::ROUTE,
    street::StreetDesigner::ROUTE,
    outdoor::OutdoorDesigner::ROUTE,
    light_scene::LightScenePanel::ROUTE,
    globe::GlobePanel::ROUTE,
    skyglow::SkyglowPanel::ROUTE,
    tm25::Tm25Panel::ROUTE,
    scene3d::Scene3dPanel::ROUTE,
    #[cfg(feature = "lisp")]
    lisp::LispConsole::ROUTE,
    #[cfg(feature = "gldf")]
    gldf::GldfEditor::ROUTE,
    #[cfg(feature = "gldf")]
    gldf3d::Gldf3dPanel::ROUTE,
    #[cfg(feature = "gldf")]
    l3d::L3dEditor::ROUTE,
    sensors::SensorScreen::ROUTE,
    sensor_compare::SensorCompare::ROUTE,
    sensor_planning::SensorPlanning::ROUTE,
    sensor_planning::SensorPlanResults::ROUTE,
    emergency_planning::EmergencyPlanning::ROUTE,
    emergency_planning::EmergencyResults::ROUTE,
    ifc_room::IfcRoom::ROUTE,
    natural_light::NaturalLight::ROUTE,
    natural_light::NaturalLightResults::ROUTE,
    site_map::SiteMapPart::ROUTE,
    interior::InteriorDesigner::ROUTE,
    interior_plan::InteriorPlan::ROUTE,
    floor::FloorPart::ROUTE,
    interior_observer::InteriorObserver::ROUTE,
    intensity::IntensityTable::ROUTE,
    picture::PictureColours::ROUTE,
    chart::ChartDigitizer::ROUTE,
    products::ProductSearch::ROUTE,
    theme::ThemeEditor::ROUTE,
    admin::Admin::ROUTE,
    quiz::Quiz::ROUTE,
    gallery::Gallery::ROUTE,
    welcome::Welcome::ROUTE,
    overview::Overview::ROUTE,
    pro::Pro::ROUTE,
    projects::ProjectsScreen::ROUTE,
    project_editor::ProjectEditor::ROUTE,
];

/// Open a screen by its route, in the state of a link.
pub fn open(route: &str, env: Env, link: &LinkPairs) -> Option<Box<dyn DynSession>> {
    fn boxed<S: Screen>(env: Env, link: &LinkPairs) -> Box<dyn DynSession> {
        Box::new(Session::<S>::open(env, link))
    }
    // gldf-rs-app's screens, Candelabra's state answering them
    #[cfg(feature = "gldf")]
    if [
        gldf::GldfEditor::ROUTE,
        gldf3d::Gldf3dPanel::ROUTE,
        l3d::L3dEditor::ROUTE,
    ]
    .contains(&route)
    {
        crate::gldf_host::install(&env);
        // (the Demo file only when asked for: the Project menu, or `demo=1`)
        if link.iter().any(|(k, v)| k == "demo" && v != "0") {
            crate::demo::fill_empty_editor(&env, route);
        }
        return gldf_rs_app::screens::open(route, env, link);
    }
    match route {
        app_bar::AppBar::ROUTE => Some(boxed::<app_bar::AppBar>(env, link)),
        pro::Pro::ROUTE => Some(boxed::<pro::Pro>(env, link)),
        luminaire::LuminaireHub::ROUTE => Some(boxed::<luminaire::LuminaireHub>(env, link)),
        data::LuminaireData::ROUTE => Some(boxed::<data::LuminaireData>(env, link)),
        bim::Bim::ROUTE => Some(boxed::<bim::Bim>(env, link)),
        diagrams::Diagrams::ROUTE => Some(boxed::<diagrams::Diagrams>(env, link)),
        ppfd::Ppfd::ROUTE => Some(boxed::<ppfd::Ppfd>(env, link)),
        compare::Compare::ROUTE => Some(boxed::<compare::Compare>(env, link)),
        validation::Validation::ROUTE => Some(boxed::<validation::Validation>(env, link)),
        daylight::DaylightSky::ROUTE => Some(boxed::<daylight::DaylightSky>(env, link)),
        spectral::Spectral::ROUTE => Some(boxed::<spectral::Spectral>(env, link)),
        weighting::Weighting::ROUTE => Some(boxed::<weighting::Weighting>(env, link)),
        spectrum_lab::SpectrumLab::ROUTE => Some(boxed::<spectrum_lab::SpectrumLab>(env, link)),
        goniometer::Goniometer::ROUTE => Some(boxed::<goniometer::Goniometer>(env, link)),
        street::StreetDesigner::ROUTE => Some(boxed::<street::StreetDesigner>(env, link)),
        outdoor::OutdoorDesigner::ROUTE => Some(boxed::<outdoor::OutdoorDesigner>(env, link)),
        light_scene::LightScenePanel::ROUTE => {
            Some(boxed::<light_scene::LightScenePanel>(env, link))
        }
        globe::GlobePanel::ROUTE => Some(boxed::<globe::GlobePanel>(env, link)),
        skyglow::SkyglowPanel::ROUTE => Some(boxed::<skyglow::SkyglowPanel>(env, link)),
        tm25::Tm25Panel::ROUTE => Some(boxed::<tm25::Tm25Panel>(env, link)),
        scene3d::Scene3dPanel::ROUTE => Some(boxed::<scene3d::Scene3dPanel>(env, link)),
        #[cfg(feature = "lisp")]
        lisp::LispConsole::ROUTE => Some(boxed::<lisp::LispConsole>(env, link)),
        sensors::SensorScreen::ROUTE => Some(boxed::<sensors::SensorScreen>(env, link)),
        sensor_compare::SensorCompare::ROUTE => {
            Some(boxed::<sensor_compare::SensorCompare>(env, link))
        }
        sensor_planning::SensorPlanning::ROUTE => {
            Some(boxed::<sensor_planning::SensorPlanning>(env, link))
        }
        sensor_planning::SensorPlanResults::ROUTE => {
            Some(boxed::<sensor_planning::SensorPlanResults>(env, link))
        }
        emergency_planning::EmergencyPlanning::ROUTE => {
            Some(boxed::<emergency_planning::EmergencyPlanning>(env, link))
        }
        emergency_planning::EmergencyResults::ROUTE => {
            Some(boxed::<emergency_planning::EmergencyResults>(env, link))
        }
        ifc_room::IfcRoom::ROUTE => Some(boxed::<ifc_room::IfcRoom>(env, link)),
        natural_light::NaturalLight::ROUTE => Some(boxed::<natural_light::NaturalLight>(env, link)),
        natural_light::NaturalLightResults::ROUTE => {
            Some(boxed::<natural_light::NaturalLightResults>(env, link))
        }
        site_map::SiteMapPart::ROUTE => Some(boxed::<site_map::SiteMapPart>(env, link)),
        interior::InteriorDesigner::ROUTE => Some(boxed::<interior::InteriorDesigner>(env, link)),
        interior_plan::InteriorPlan::ROUTE => Some(boxed::<interior_plan::InteriorPlan>(env, link)),
        floor::FloorPart::ROUTE => Some(boxed::<floor::FloorPart>(env, link)),
        interior_observer::InteriorObserver::ROUTE => {
            Some(boxed::<interior_observer::InteriorObserver>(env, link))
        }
        intensity::IntensityTable::ROUTE => Some(boxed::<intensity::IntensityTable>(env, link)),
        picture::PictureColours::ROUTE => Some(boxed::<picture::PictureColours>(env, link)),
        products::ProductSearch::ROUTE => Some(boxed::<products::ProductSearch>(env, link)),
        theme::ThemeEditor::ROUTE => Some(boxed::<theme::ThemeEditor>(env, link)),
        admin::Admin::ROUTE => Some(boxed::<admin::Admin>(env, link)),
        quiz::Quiz::ROUTE => Some(boxed::<quiz::Quiz>(env, link)),
        chart::ChartDigitizer::ROUTE => Some(boxed::<chart::ChartDigitizer>(env, link)),
        gallery::Gallery::ROUTE => Some(boxed::<gallery::Gallery>(env, link)),
        welcome::Welcome::ROUTE => Some(boxed::<welcome::Welcome>(env, link)),
        overview::Overview::ROUTE => Some(boxed::<overview::Overview>(env, link)),
        projects::ProjectsScreen::ROUTE => Some(boxed::<projects::ProjectsScreen>(env, link)),
        project_editor::ProjectEditor::ROUTE => {
            Some(boxed::<project_editor::ProjectEditor>(env, link))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::CandelabraExt;

    #[test]
    fn every_route_opens() {
        for route in ROUTES {
            let session = open(route, Env::new("en"), &Vec::new()).expect(route);
            assert_eq!(session.route(), *route);
            assert!(!session.snapshot().changed.is_empty());
        }
        assert!(open("nothing", Env::new("en"), &Vec::new()).is_none());
    }

    /// Every screen in every language, with a luminaire in work (a road
    /// light, and the demo LED with its measured spectrum) and the demo
    /// sensors at hand: a tree a renderer can draw (no id twice, no child
    /// missing, nothing unreachable) and no error said.
    #[test]
    fn every_route_works_with_a_luminaire_in_every_language() {
        use crate::ui::{Kind, Table, Tone};
        let mut said = Vec::new();
        for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
            for sample_id in ["road-luminaire", "demo-led-3000k"] {
                let app = crate::app::AppCtx::new();
                app.set_luminaire(luminaire::sample(sample_id).expect(sample_id));
                sensors::add_demo_sensors(&app);
                for route in ROUTES {
                    let env = Env::new(lang).in_app(&app);
                    let mut session = open(route, env, &Vec::new()).expect(route);
                    session.poll();
                    let patch = session.snapshot();
                    let table = Table::new(patch.root.clone(), patch.changed.clone());
                    let problems = table.problems();
                    assert!(problems.is_empty(), "{route} ({lang}): {problems:?}");
                    for node in &table.nodes {
                        if let Kind::Notice(n) = &node.kind {
                            if node.tone == Tone::Error {
                                said.push(format!(
                                    "{route} ({lang}, {sample_id}) {}: {}",
                                    node.id, n.text
                                ));
                            }
                        }
                    }
                }
            }
        }
        assert!(said.is_empty(), "errors said:\n{}", said.join("\n"));
    }
}
