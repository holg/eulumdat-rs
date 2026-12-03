//! Emergency lighting in the Interior designer: the shared fragments
//! `emergency-planning` (the sidebar's section; it lays the luminaires out
//! and checks the plan against the chosen standard) and `emergency-results`
//! (the rows under the plan, the legend of the floor in the emergency
//! light) of eulumdat-app. The designer brings its room and its luminaire,
//! passes the taps on its plan on, and takes the result for its drawing,
//! its link, its report and the Light scene.

use std::sync::Arc;

use eulumdat::emergency::FloorGrid;
use eulumdat::Eulumdat;
use eulumdat_app::emergency_plan::{
    standard_for_language, EmResult, EmSettings, EmTool, PointDraft,
};
use eulumdat_app::screens::emergency_planning::{
    EmSite, EmergencyPlanning, EmergencyResults, Part,
};
use eulumdat_app::sensor_plan::Moves;
use leptos::prelude::*;

use super::fragment;
use crate::screen::ScreenHandle;

/// The standard a plan starts with when its link names none: from the UI
/// language, else the browser's region (en-US → NFPA 101 …), else EN
/// 1838:2024 (the current edition; links name `emstd=en1838` for 2013).
pub fn emergency_standard(ui_code: &str) -> String {
    let browser = web_sys::window()
        .and_then(|w| w.navigator().language())
        .unwrap_or_default();
    standard_for_language(ui_code, &browser).to_string()
}

/// What the designer shares with its emergency planning.
pub struct EmergencyLinks {
    /// The settings a link brought.
    pub settings: EmSettings,
    /// The room as the planning needs it.
    pub site: Signal<Option<EmSite>>,
    /// The designer's luminaire ("the loaded luminaire", the room's own).
    pub loaded: Signal<Eulumdat>,
    /// The layout and its check: the designer draws and reports it.
    pub result: RwSignal<Option<Arc<EmResult>>>,
    /// The floor in the emergency light, while the plan shows it.
    pub floor: RwSignal<Option<Arc<FloorGrid>>>,
    /// The settings as they are now (the routes, what is being drawn, the
    /// view), for the designer's plan and what it hands on.
    pub state: RwSignal<EmSettings>,
    /// The settings as the designer's link has them.
    pub link: RwSignal<Option<String>>,
}

/// The emergency planning of a designer.
#[derive(Clone)]
pub struct EmergencyPlanner {
    screen: ScreenHandle<EmergencyPlanning>,
    sync: Arc<dyn Fn() + Send + Sync>,
}

impl EmergencyPlanner {
    /// The sidebar's section.
    pub fn view(&self) -> AnyView {
        view! { <div class="zonal-sidebar-section emergency-planning">{self.screen.view()}</div> }
            .into_any()
    }

    /// A tap on the designer's plan (room metres). `true`: a tool of the
    /// planning was on and took it (a point of a route, a point of
    /// emphasis).
    pub fn tap(&self, x: f64, y: f64) -> bool {
        if self.screen.model(|m| m.s.tool == EmTool::Off) {
            return false;
        }
        self.screen.update(move |m| {
            m.tap(x, y);
        });
        (self.sync)();
        true
    }

    /// The second tap of a double tap ends the route being drawn.
    pub fn double_tap(&self) {
        self.screen.update(|m| m.double_tap());
        (self.sync)();
    }

    /// An emergency luminaire of the layout in work was moved on the plan.
    pub fn moved(&self, index: usize, x: f64, y: f64) {
        self.screen.update(move |m| m.moved(index, x, y));
        (self.sync)();
    }

    /// The luminaires go back to where the layout puts them.
    pub fn reset_moves(&self) {
        self.screen.update(|m| m.s.moves = Moves::default());
        (self.sync)();
    }

    /// The points of emphasis of a room taken from a building model.
    pub fn set_points(&self, points: Vec<PointDraft>) {
        self.screen.update(move |m| m.s.points = points);
        (self.sync)();
    }

    /// The plan shows normal lighting or emergency conditions.
    pub fn show(&self, emergency: bool) {
        self.screen.update(move |m| m.s.show = emergency);
        (self.sync)();
    }
}

/// The emergency planning of a designer: its section for the sidebar, and
/// what it makes written into the designer's signals.
pub fn emergency_planner(links: EmergencyLinks) -> EmergencyPlanner {
    let EmergencyLinks {
        settings,
        site,
        loaded,
        result,
        floor,
        state,
        link,
    } = links;
    let screen = fragment(EmergencyPlanning::hosted(settings));

    // what the planning made goes to the designer (only what is another)
    let seen = StoredValue::new((u64::MAX, u64::MAX));
    let sync: Arc<dyn Fn() + Send + Sync> = Arc::new({
        let screen = screen.clone();
        move || {
            let (revs, made, lit, query, now) = screen.model(|m| {
                (
                    (m.rev(), m.floor_rev()),
                    m.result().cloned(),
                    m.floor().cloned(),
                    m.link_query(),
                    m.s.clone(),
                )
            });
            let (result_seen, floor_seen) = seen.try_get_value().unwrap_or((u64::MAX, u64::MAX));
            if result_seen != revs.0 {
                let _ = result.try_set(made);
            }
            if floor_seen != revs.1 {
                let _ = floor.try_set(lit);
            }
            let _ = seen.try_set_value(revs);
            if state.try_with_untracked(|s| *s != now).unwrap_or(false) {
                let _ = state.try_set(now);
            }
            if link.try_get_untracked().flatten() != query {
                let _ = link.try_set(query);
            }
        }
    });
    screen.on_event({
        let sync = sync.clone();
        move || sync()
    });

    // the designer's luminaire
    Effect::new({
        let (screen, sync) = (screen.clone(), sync.clone());
        move |_| {
            let ldt = Arc::new(loaded.get());
            screen.update(move |m| m.loaded = Some(ldt));
            sync();
        }
    });
    // the designer's room
    Effect::new({
        let (screen, sync) = (screen.clone(), sync.clone());
        move |_| {
            let now = site.get();
            screen.update(move |m| {
                if m.site != now {
                    m.site = now;
                }
            });
            sync();
        }
    });
    EmergencyPlanner { screen, sync }
}

/// The rows under a designer's plan: what the chosen standard asks for and
/// what the plan reaches.
pub fn emergency_results(result: RwSignal<Option<Arc<EmResult>>>) -> AnyView {
    let screen = fragment(EmergencyResults {
        part: Part::Checks,
        result: None,
        floor: None,
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let now = result.get();
            screen.update(move |m| m.result = now);
        }
    });
    view! { <div class="emergency-results">{screen.view()}</div> }.into_any()
}

/// The legend under a plan that shows the floor in the emergency light.
pub fn emergency_legend(
    result: RwSignal<Option<Arc<EmResult>>>,
    floor: RwSignal<Option<Arc<FloorGrid>>>,
) -> AnyView {
    let screen = fragment(EmergencyResults {
        part: Part::Legend,
        result: None,
        floor: None,
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let now = result.get();
            let range = floor.with(|g| g.as_ref().and_then(|g| g.min_max()));
            screen.update(move |m| {
                m.result = now;
                m.floor = range;
            });
        }
    });
    view! { <div class="emergency-legend">{screen.view()}</div> }.into_any()
}
