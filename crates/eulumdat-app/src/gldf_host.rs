//! Candelabra as the app around gldf-rs-app's screens (the GLDF editor, its
//! 3D variant panel, l3d-rs's L3D editor): they read and set Candelabra's
//! luminaire, open files the way Candelabra does (projects, sensors,
//! spectra), and offer the ways to Candelabra's tools (diagrams, sensors,
//! the spectral views, the Light scene).
//!
//! [`install`] before such a screen opens; [`crate::screens::open`] does.

use std::sync::Arc;

use gldf_rs_app::app as gldf;

use crate::app::{AppCtx, CandelabraExt, Luminaire, Opened};
use crate::ui::{Env, Screen};

/// Candelabra's state, as gldf-rs-app's screens ask for it.
struct Candelabra;

fn to_gldf(l: Luminaire) -> gldf::Luminaire {
    gldf::Luminaire {
        name: l.name,
        doc: l.doc,
        ldt: l.ldt,
        lamp_set: l.lamp_set,
        body: l.body,
    }
}

fn from_gldf(l: gldf::Luminaire) -> Luminaire {
    Luminaire {
        name: l.name,
        doc: l.doc,
        ldt: l.ldt,
        lamp_set: l.lamp_set,
        body: l.body,
    }
}

impl gldf::AppHost for Candelabra {
    fn luminaire(&self, app: &AppCtx) -> Option<gldf::Luminaire> {
        CandelabraExt::luminaire(app).map(to_gldf)
    }

    fn set_luminaire(&self, app: &AppCtx, luminaire: gldf::Luminaire) {
        CandelabraExt::set_luminaire(app, from_gldf(luminaire));
    }

    fn attach_spectrum(&self, app: &AppCtx, name: &str, text: &str) -> Result<(), String> {
        CandelabraExt::attach_spectrum(app, name, text)
    }

    fn open_file(&self, app: &AppCtx, name: &str, bytes: &[u8]) -> Result<gldf::Opened, String> {
        Ok(match CandelabraExt::open_file(app, name, bytes)? {
            // (a project file opened from a GLDF screen: its luminaire is
            // the one in work)
            Opened::Luminaire | Opened::Project => gldf::Opened::Luminaire,
            Opened::Sensor => gldf::Opened::Sensor,
            Opened::Spectrum => gldf::Opened::Spectrum,
            Opened::Model => gldf::Opened::Model,
        })
    }
}

/// Candelabra's tools a GLDF screen may send the user to: those every
/// shell has, and the Light scene where the shell draws it.
fn routes(env: &Env) -> Vec<&'static str> {
    let mut routes = vec![
        crate::screens::diagrams::Diagrams::ROUTE,
        crate::screens::sensors::SensorScreen::ROUTE,
        crate::screens::spectral::Spectral::ROUTE,
    ];
    if env.has(crate::screens::interior::CAP_LIGHT_SCENE) {
        routes.push(crate::screens::catalog::LIGHT_SCENE);
    }
    routes
}

/// Candelabra's state as gldf-rs-app's screens ask for it.
pub fn host() -> Arc<dyn gldf::AppHost> {
    Arc::new(Candelabra)
}

/// A shell's own tools a GLDF screen may send the user to (the web's tab of
/// the Light scene), beside those every shell has.
pub fn offer(app: &AppCtx, routes: &[&'static str]) {
    gldf_rs_app::screens::add_routes(app, routes);
}

/// Make Candelabra the app around gldf-rs-app's screens in this app (its
/// state answers them, its tools are offered). Safe to call often.
pub fn install(env: &Env) {
    gldf::set_host(&env.app, host());
    gldf_rs_app::screens::add_routes(&env.app, &routes(env));
}

#[cfg(test)]
mod tests {
    use super::*;
    use gldf_rs_app::app::AppExt;

    const ROAD: &str = include_str!("../../eulumdat-scene/samples/road_luminaire.ldt");

    #[test]
    fn gldf_screens_see_and_set_candelabras_luminaire() {
        let env = Env::new("en");
        install(&env);
        let app = &env.app;
        // what Candelabra opened, the GLDF screens see …
        CandelabraExt::open_file(app, "road.ldt", ROAD.as_bytes()).unwrap();
        let seen = AppExt::luminaire(app).expect("the luminaire in work");
        assert_eq!(seen.name, "road.ldt");
        // … and what they set, Candelabra's tools show
        let mut changed = seen.clone();
        changed.name = "from a GLDF variant".into();
        AppExt::set_luminaire(app, changed);
        assert_eq!(
            CandelabraExt::luminaire(app).map(|l| l.name).as_deref(),
            Some("from a GLDF variant")
        );
        assert_eq!(CandelabraExt::ldt(app).1, 2);
        // their file opening is Candelabra's (a sensor joins its sensors)
        let sensor = include_bytes!("../demo/demo_ceiling_360.ldt");
        assert_eq!(
            AppExt::open_file(app, "ceiling.ldt", sensor),
            Ok(gldf::Opened::Sensor)
        );
        assert_eq!(app.read(|s| s.sensors.len()), 1);
        // and they offer Candelabra's tools
        let mut env = Env::new("en");
        env.app = app.clone();
        assert!(gldf_rs_app::screens::has_route(&env, "diagrams"));
        assert!(gldf_rs_app::screens::has_route(&env, "sensors"));
    }
}
