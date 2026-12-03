//! Detectors planned in the Interior and the Outdoor designer: the shared
//! fragments `sensor-planning` (the sidebar's section; it makes the plan)
//! and `sensor-plan-results` (the tables under the plan) of eulumdat-app.
//! A designer brings its room or area and takes the plan for its drawing,
//! its link and its report.

use std::sync::Arc;

use eulumdat::zonal::RoomPreset;
use eulumdat_app::screens::sensor_planning::{intent, SensorPlanResults, SensorPlanning, Site};
use eulumdat_app::sensor_plan::{
    motion_for_preset, space_for_preset, Moves, SensorEnergy, SensorPlan, Settings,
};
use eulumdat_app::ui::Effect as ShellEffect;
use leptos::prelude::*;

use super::fragment;
use crate::components::sensor_view::{add_demo, SensorFiles, SensorUi};
use crate::components::zonal_sensors::InteriorRequests;
use crate::screen::ScreenHandle;

/// What a designer shares with its sensor planning.
pub struct SensorPlanLinks {
    /// The settings a link brought.
    pub settings: Settings,
    /// The room or area as the planning needs it.
    pub site: Signal<Option<Site>>,
    /// The plan (where the sensors are, what they detect): the designer
    /// draws it and reports it.
    pub plan: RwSignal<Option<Arc<SensorPlan>>>,
    /// The energy estimate (indoors).
    pub energy: RwSignal<Option<SensorEnergy>>,
    /// The settings as the designer's link has them.
    pub link: RwSignal<Option<String>>,
    /// Every motion type's footprint is drawn.
    pub show_all: RwSignal<bool>,
    /// Outdoors: the sensors' height (the planner sets it in the section).
    pub height: Option<RwSignal<f64>>,
}

/// The sensor planning of a designer.
#[derive(Clone)]
pub struct SensorPlanner {
    screen: ScreenHandle<SensorPlanning>,
    sync: Arc<dyn Fn() + Send + Sync>,
}

impl SensorPlanner {
    /// The sidebar's section.
    pub fn view(&self) -> AnyView {
        view! { <div class="zonal-sidebar-section sensor-planning">{self.screen.view()}</div> }
            .into_any()
    }

    /// A sensor of the layout in work was moved on the designer's plan.
    pub fn moved(&self, index: usize, x: f64, y: f64) {
        self.screen.update(move |m| m.moved(index, x, y));
        (self.sync)();
    }

    /// The sensors go back to where the layout puts them.
    pub fn reset_moves(&self) {
        self.screen.update(|m| m.s.moves = Moves::default());
        (self.sync)();
    }

    /// Another kind of room: what is planned for and the space type follow.
    pub fn preset(&self, preset: RoomPreset) {
        self.screen.update(move |m| {
            m.s.space = space_for_preset(preset);
            m.s.motion = motion_for_preset(preset);
        });
        (self.sync)();
    }
}

/// The sensor planning of a designer: its section for the sidebar, and
/// what it makes written into the designer's signals.
pub fn sensor_planner(links: SensorPlanLinks) -> SensorPlanner {
    // (contexts are taken now: a handler cannot look them up)
    let files = use_context::<SensorFiles>()
        .map(|f| f.0)
        .unwrap_or_else(|| RwSignal::new(Vec::new()));
    let shown_ui = use_context::<SensorUi>();
    let requests = use_context::<InteriorRequests>();
    let SensorPlanLinks {
        settings,
        site,
        plan,
        energy,
        link,
        show_all,
        height,
    } = links;
    // a link's demo sensor: the list is to have them
    if settings.wants_demo() {
        add_demo(files);
    }
    show_all.set(settings.show_all);
    let screen = fragment(SensorPlanning::hosted(settings));

    // what the planning made goes to the designer (only what is another)
    let seen = StoredValue::new(u64::MAX);
    let sync: Arc<dyn Fn() + Send + Sync> = Arc::new({
        let screen = screen.clone();
        move || {
            let (rev, made, estimate, query, all, mount) = screen.model(|m| {
                (
                    m.plan_rev(),
                    m.plan().cloned(),
                    m.energy(),
                    m.link_query(),
                    m.s.show_all,
                    m.site.as_ref().map(|s| s.mount),
                )
            });
            if seen.try_get_value() != Some(rev) {
                let _ = seen.try_set_value(rev);
                let _ = plan.try_set(made);
            }
            if energy.try_get_untracked().flatten() != estimate {
                let _ = energy.try_set(estimate);
            }
            if link.try_get_untracked().flatten() != query {
                let _ = link.try_set(query);
            }
            if show_all.try_get_untracked() != Some(all) {
                let _ = show_all.try_set(all);
            }
            if let (Some(height), Some(mount)) = (height, mount) {
                if height.try_get_untracked() != Some(mount) {
                    let _ = height.try_set(mount);
                }
            }
        }
    });
    screen.on_event({
        let sync = sync.clone();
        move || sync()
    });

    // the app's sensors, and the one the Sensors tab shows
    Effect::new({
        let (screen, sync) = (screen.clone(), sync.clone());
        move |_| {
            let list = files.get();
            let shown = shown_ui
                .filter(|ui| !ui.use_loaded.get())
                .and_then(|ui| list.get(ui.selected.get()).map(|f| f.name.clone()));
            screen.update(move |m| {
                if m.sensors != list {
                    m.sensors = list;
                }
                if m.shown != shown {
                    m.shown = shown;
                }
            });
            sync();
        }
    });
    // the designer's room or area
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
    // a sensor picked elsewhere in the app (the header's project menu)
    if let Some(requests) = requests {
        Effect::new({
            let (screen, sync) = (screen.clone(), sync.clone());
            move |_| {
                if let Some(name) = requests.pick.get() {
                    requests.pick.set(None);
                    screen.update(move |m| {
                        m.s.follow = false;
                        m.s.selected = Some(name);
                    });
                    sync();
                }
            }
        });
    }
    screen.on_effect(move |effect| {
        if matches!(effect, ShellEffect::Intent { name, .. } if name == intent::LOAD_DEMO_SENSORS) {
            add_demo(files);
        }
    });
    SensorPlanner { screen, sync }
}

/// The tables under a designer's plan: what its sensors detect, indoors the
/// energy estimate.
pub fn sensor_plan_results(
    plan: RwSignal<Option<Arc<SensorPlan>>>,
    energy: Signal<Option<SensorEnergy>>,
    show_all: RwSignal<bool>,
    outdoor: bool,
) -> AnyView {
    let screen = fragment(SensorPlanResults {
        plan: None,
        energy: None,
        show_all: false,
        outdoor,
    });
    Effect::new({
        let screen = screen.clone();
        move |_| {
            let (now, estimate, all) = (plan.get(), energy.get(), show_all.get());
            screen.update(move |m| {
                m.plan = now;
                m.energy = estimate;
                m.show_all = all;
            });
        }
    });
    view! { <div class="sensor-plan-results">{screen.view()}</div> }.into_any()
}
