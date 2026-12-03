//! The editor's Street Design tab: the shared screen `street`
//! (eulumdat-app) on the editor's luminaire. The designed street is handed
//! to the Light scene as a planned scene, with the luminaire at the
//! designer's maintenance factor (so the values compare).

use eulumdat::street::{Arrangement, StreetLayout};
use eulumdat_app::screens::street::{intent, StreetDesigner, CAP_LIGHT_SCENE};
use eulumdat_app::ui::Effect as ShellEffect;
use eulumdat_scene::scene::{plan_from_street, PlanPhotometry, ScenePlan};
use leptos::prelude::*;

use super::fragment_with;
use crate::components::app::{OpenLightScene, RtLinkParams};

thread_local! {
    /// The design as it was left (the tab went to another one, to the Light
    /// scene and back): shown again, it is as it was.
    static LEFT: std::cell::RefCell<Option<StreetDesigner>> = const { std::cell::RefCell::new(None) };
}

/// The link keys of the street designer among a start-up link's (they
/// open a design once per page load; later the tab shows what was left).
fn street_link() -> eulumdat_app::ui::LinkPairs {
    thread_local! {
        static USED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if USED.with(|used| used.replace(true)) {
        return Vec::new();
    }
    use_context::<RtLinkParams>()
        .map(|p| p.0.get_value())
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, _)| k == "standard" || k == "obs")
        .collect()
}

/// The Street Design tab.
pub fn street_tab() -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let open_scene = use_context::<OpenLightScene>();
    let link = street_link();
    let left = LEFT.with(|left| left.borrow_mut().take());
    let model = match left {
        Some(left) if link.is_empty() => left.resumed(),
        _ => StreetDesigner::page(&link),
    };
    let caps: &'static [&'static str] = if open_scene.is_some() {
        &[CAP_LIGHT_SCENE]
    } else {
        &[]
    };
    let screen = fragment_with(model, caps);
    let _ = super::follow_link(&screen);
    screen.on_effect(move |effect| {
        let ShellEffect::Intent { name, arg } = effect else {
            return;
        };
        if name != intent::OPEN_LIGHT_SCENE {
            return;
        }
        let Ok(layout) = serde_json::from_value::<StreetLayout>(arg["layout"].clone()) else {
            return;
        };
        let mf = arg["mf"].as_f64().unwrap_or(1.0).clamp(0.1, 1.0);
        if let (Some(open), Some(plan)) = (open_scene, street_plan(&layout, mf)) {
            open.0.run(plan);
        }
    });
    on_cleanup({
        let screen = screen.clone();
        move || {
            let model = screen.model(|m| m.clone());
            LEFT.with(|left| *left.borrow_mut() = Some(model));
        }
    });
    view! { <div class="street-page">{screen.view()}</div> }.into_any()
}

/// The street as a planned scene of the Light scene: the roadway, the
/// poles and arms where the layout puts them, the app's luminaire at
/// `mf` times its flux (the designer's maintained values).
fn street_plan(layout: &StreetLayout, mf: f64) -> Option<ScenePlan> {
    let ldt = super::app().luminaire()?.ldt;
    let arrangement = match layout.arrangement {
        Arrangement::SingleSide => "single-sided",
        Arrangement::Opposite => "opposite",
        Arrangement::Staggered => "staggered",
    };
    let name = format!(
        "{} × {:.1} m lanes · {:.0} m spacing · {arrangement}",
        layout.num_lanes, layout.lane_width_m, layout.pole_spacing_m
    );
    let mut plan = plan_from_street(layout, name);
    let flux = eulumdat::emergency::luminaire_flux_lm(&ldt);
    if mf < 0.999 && flux > 0.0 {
        plan.photometries.push(PlanPhotometry {
            name: format!("{} × MF {mf:.2}", ldt.luminaire_name.trim()),
            ldt: eulumdat::emergency::at_flux(&ldt, mf * flux).to_ldt(),
        });
        for luminaire in &mut plan.luminaires {
            luminaire.photometry = 1;
        }
        plan.note = Some(format!(
            "Maintained values (MF {mf:.2}), like the Street designer."
        ));
    }
    Some(plan)
}
