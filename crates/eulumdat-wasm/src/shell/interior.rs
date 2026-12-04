//! The editor's Interior designer: the shared screen `interior` of
//! eulumdat-app (one room or the whole floor: the plan, the sensor
//! planning, the emergency planning, the room from a building model, the
//! observer comparison, the floor of the project). The page brings the
//! editor's luminaire, its units and the project's sensors, keeps the
//! design in the address bar (`#interior?…`), keeps it while other tabs
//! are shown, and opens the Light scene with the design or the floor.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use eulumdat::Eulumdat;
use eulumdat_app::screens::floor::OPEN_FLOOR_SCENE;
use eulumdat_app::screens::interior::{intent, InteriorDesigner, CAP_LIGHT_SCENE};
use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs};
use leptos::prelude::*;

use super::fragment_with;
use crate::components::app::{use_unit_system, OpenFiles, OpenLightScene};
use crate::components::bevy_scene::save_designer_interior_to_storage;
use crate::components::sensor_view::{add_demo, SensorFiles, SensorUi};
use crate::components::zonal_sensors::InteriorRequests;
use crate::screen::ScreenHandle;

thread_local! {
    /// The design as it was left (another tab shown, the Light scene and
    /// back) and the link it wrote last: shown again unless the address
    /// asks for another design.
    static LEFT: RefCell<Option<(InteriorDesigner, String)>> = const { RefCell::new(None) };
    /// The designer shown now (and its mount): a floor opened from the
    /// project goes into it.
    static SHOWN: RefCell<Option<(u64, ScreenHandle<InteriorDesigner>)>> = const { RefCell::new(None) };
    static MOUNTS: Cell<u64> = const { Cell::new(0) };
}

/// Show a floor of the project in use (the project menu, the project
/// editor): the designer shown takes it, else the next one opens with it.
pub fn open_floor(id: &str) {
    set_interior_hash(&format!("#interior?floor={id}"));
    let shown = SHOWN.with(|s| s.borrow().as_ref().map(|(_, screen)| screen.clone()));
    if let Some(screen) = shown {
        let id = id.to_string();
        screen.update(move |m| m.open_floor(Some(id)));
    }
}

/// The keys of the page's `#interior?…` link.
fn link_pairs() -> LinkPairs {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    let Some(query) = hash.strip_prefix("#interior?") else {
        return Vec::new();
    };
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(k, v)| {
            let decoded = js_sys::decode_uri_component(v)
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_else(|| v.to_string());
            (k.to_string(), decoded)
        })
        .collect()
}

/// Write the Interior link without a reload (a floor opens a room with the
/// room's own link before the designer starts).
pub fn set_interior_hash(hash: &str) {
    if let Some(history) = web_sys::window().and_then(|w| w.history().ok()) {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(hash));
    }
}

/// The page's address to the clipboard.
fn copy_page_link() {
    if let Some(window) = web_sys::window() {
        if let Ok(href) = window.location().href() {
            let _ = window.navigator().clipboard().write_text(&href);
        }
    }
}

/// The Interior designer for the editor's luminaire.
pub fn interior_designer(ldc: ReadSignal<Eulumdat>) -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let units = use_unit_system();
    let files = use_context::<SensorFiles>()
        .map(|f| f.0)
        .unwrap_or_else(|| RwSignal::new(Vec::new()));
    let shown_ui = use_context::<SensorUi>();
    let requests = use_context::<InteriorRequests>();
    let open_scene = use_context::<OpenLightScene>();
    let open_files = use_context::<OpenFiles>();
    let page_env = super::page_env();

    let link = link_pairs();
    let env = super::env_now();
    // the design as it was left, unless the address asks for another one
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    let left = LEFT
        .with(|left| left.borrow_mut().take())
        .filter(|(_, wrote)| !hash.starts_with("#interior?") || hash == *wrote);
    let resumed = left.is_some();
    let mut model = match left {
        Some((model, _)) => model.resumed(),
        None => InteriorDesigner::from_link(&env, &link, true),
    };
    // a plan starts with the standard of the user's language and region,
    // unless its link names one
    if !resumed && !link.iter().any(|(k, _)| k == "emstd") {
        model
            .emergency
            .s
            .set_standard(&super::emergency_standard(&env.lang));
    }
    // a link's demo sensor: the list is to have them
    if model.sensors.s.wants_demo() {
        add_demo(files);
    }
    let caps: &'static [&'static str] = if open_scene.is_some() {
        &[CAP_LIGHT_SCENE]
    } else {
        &[]
    };
    let screen = fragment_with(model, caps);

    // the page follows the design: its link and the copy the Bevy 3D
    // viewer reads
    let written = StoredValue::new(String::new());
    let designed = StoredValue::new(0usize);
    let sync: Arc<dyn Fn() + Send + Sync> = Arc::new({
        let screen = screen.clone();
        move || {
            // (the room's keys, or `floor=1` while the floor is shown)
            let (query, result) = screen.model(|m| {
                let link: Vec<String> = eulumdat_app::ui::Screen::link(m)
                    .into_iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect();
                (link.join("&"), m.plan.result_shared())
            });
            let hash = format!("#interior?{query}");
            if written.try_get_value().as_deref() != Some(hash.as_str()) {
                let _ = written.try_set_value(hash.clone());
                set_interior_hash(&hash);
            }
            let of = result.as_ref().map_or(0, |r| Arc::as_ptr(r) as usize);
            if designed.try_get_value() != Some(of) {
                let _ = designed.try_set_value(of);
                if let Some(result) = result {
                    screen.model(|m| {
                        save_designer_interior_to_storage(
                            &m.params().room(),
                            &result.layout,
                            &m.params().reflectances,
                            &result.cavity,
                            result.ppb.as_ref(),
                        )
                    });
                }
            }
        }
    });
    screen.on_event({
        let sync = sync.clone();
        move || sync()
    });

    // the editor's luminaire and the page's units
    Effect::new({
        let (screen, sync) = (screen.clone(), sync.clone());
        move |_| {
            let (ldt, units) = (Arc::new(ldc.get()), units.get());
            screen.update(move |m| {
                m.plan.ldt = Some(ldt);
                m.plan.units = units;
            });
            sync();
        }
    });
    // the project's sensors, and the one the Sensors page shows
    Effect::new({
        let (screen, sync) = (screen.clone(), sync.clone());
        move |_| {
            let list = files.get();
            let shown = shown_ui
                .filter(|ui| !ui.use_loaded.get())
                .and_then(|ui| list.get(ui.selected.get()).map(|f| f.name.clone()));
            screen.update(move |m| {
                if m.sensors.sensors != list {
                    m.sensors.sensors = list;
                }
                if m.sensors.shown != shown {
                    m.sensors.shown = shown;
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
                        m.sensors.s.follow = false;
                        m.sensors.s.selected = Some(name);
                    });
                    sync();
                }
            }
        });
    }
    // what the designer asks of its page
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            let ShellEffect::Intent { name, arg } = effect else {
                return;
            };
            match name.as_str() {
                intent::OPEN_LIGHT_SCENE => {
                    if let (Some(open), Some(plan)) = (open_scene, screen.model(|m| m.scene_plan()))
                    {
                        open.0.run(plan);
                    }
                }
                // the floor's rooms with their luminaires, walls and doors
                OPEN_FLOOR_SCENE => {
                    let env = super::untrack(page_env);
                    if let (Some(open), Some(plan)) =
                        (open_scene, screen.model(|m| m.floor.scene_plan(&env)))
                    {
                        open.0.run(plan);
                    }
                }
                // a building model's photometry becomes the editor's luminaire
                intent::OPEN_LUMINAIRE => {
                    let text =
                        |key: &str| arg.get(key).and_then(|v| v.as_str()).unwrap_or_default();
                    let parts = js_sys::Array::of1(&wasm_bindgen::JsValue::from_str(text("text")));
                    if let (Ok(file), Some(open)) = (
                        web_sys::File::new_with_str_sequence(&parts, text("name")),
                        open_files,
                    ) {
                        open.open(vec![file]);
                    }
                }
                intent::COPY_LINK => copy_page_link(),
                intent::LOAD_DEMO_SENSORS => add_demo(files),
                _ => {}
            }
        }
    });
    // a link that opens the observer comparison also brings it into view
    if link.iter().any(|(k, v)| k == "obs" && v == "1") {
        set_timeout(
            || {
                if let Some(panel) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.query_selector(".observer-panel").ok().flatten())
                {
                    panel.scroll_into_view();
                }
            },
            std::time::Duration::from_millis(2500),
        );
    }
    // shown now (a floor opened from the project goes into it); kept as it
    // is left
    let mount = MOUNTS.with(|m| {
        m.set(m.get() + 1);
        m.get()
    });
    SHOWN.with(|s| *s.borrow_mut() = Some((mount, screen.clone())));
    on_cleanup({
        let screen = screen.clone();
        move || {
            let model = screen.model(|m| m.clone());
            let wrote = written.try_get_value().unwrap_or_default();
            LEFT.with(|left| *left.borrow_mut() = Some((model, wrote)));
            SHOWN.with(|s| {
                let mut s = s.borrow_mut();
                if s.as_ref().is_some_and(|(m, _)| *m == mount) {
                    *s = None;
                }
            });
        }
    });
    view! { <div class="interior-designer">{screen.view()}</div> }.into_any()
}
