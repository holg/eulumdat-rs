//! The tools' screens, written once for every platform. Each module holds
//! a screen's model, its `view` and its handlers (see [`crate::ui`]).
//!
//! - [`light_scene`]: the Light scene's control panel (a fragment hosted
//!   next to the viewer).
//! - [`sensors`]: presence and motion detectors (plan, diagrams, ranges).
//! - [`intensity`]: a luminaire's intensity table, every value a cell to
//!   edit (a fragment in the editor's Data tab).
//! - [`interior_plan`]: the Interior designer's plan with luminaires to
//!   drag (a fragment hosted in the designer; by itself with the room's
//!   size and the results).
//! - [`picture`]: a chart picture's curves by their colours (the first
//!   slice of the chart digitizer: a file by token, jobs, a box dragged).
//! - [`gallery`]: every node kind on one screen, what a renderer is built
//!   and tested against.

use crate::ui::{DynSession, Env, LinkPairs, Screen, Session};

pub mod gallery;
pub mod intensity;
pub mod interior_plan;
pub mod light_scene;
pub mod picture;
pub mod sensors;

/// The routes [`open`] knows.
pub const ROUTES: &[&str] = &[
    light_scene::LightScenePanel::ROUTE,
    sensors::SensorScreen::ROUTE,
    interior_plan::InteriorPlan::ROUTE,
    intensity::IntensityTable::ROUTE,
    picture::PictureColours::ROUTE,
    gallery::Gallery::ROUTE,
];

/// Open a screen by its route, in the state of a link.
pub fn open(route: &str, env: Env, link: &LinkPairs) -> Option<Box<dyn DynSession>> {
    fn boxed<S: Screen>(env: Env, link: &LinkPairs) -> Box<dyn DynSession> {
        Box::new(Session::<S>::open(env, link))
    }
    match route {
        light_scene::LightScenePanel::ROUTE => {
            Some(boxed::<light_scene::LightScenePanel>(env, link))
        }
        sensors::SensorScreen::ROUTE => Some(boxed::<sensors::SensorScreen>(env, link)),
        interior_plan::InteriorPlan::ROUTE => Some(boxed::<interior_plan::InteriorPlan>(env, link)),
        intensity::IntensityTable::ROUTE => Some(boxed::<intensity::IntensityTable>(env, link)),
        picture::PictureColours::ROUTE => Some(boxed::<picture::PictureColours>(env, link)),
        gallery::Gallery::ROUTE => Some(boxed::<gallery::Gallery>(env, link)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_opens() {
        for route in ROUTES {
            let session = open(route, Env::new("en"), &Vec::new()).expect(route);
            assert_eq!(session.route(), *route);
            assert!(!session.snapshot().changed.is_empty());
        }
        assert!(open("nothing", Env::new("en"), &Vec::new()).is_none());
    }
}
