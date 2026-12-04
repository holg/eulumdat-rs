//! The editor's Outdoor designer: the shared screen `outdoor` of
//! eulumdat-app (poles on an area, the illuminance, the optimizer, the
//! motion detectors, the site map, the natural light). The page brings the
//! editor's luminaire, its units and the project's sensors, keeps the
//! design in the address bar (`#designer?…`), opens the globe for a site or
//! a place, and opens the Light scene with the design.

use std::sync::Arc;

use eulumdat::Eulumdat;
use eulumdat_app::screens::light_scene::CAP_PLACE_PICKER;
use eulumdat_app::screens::natural_light;
use eulumdat_app::screens::outdoor::{intent, OutdoorDesigner, CAP_LIGHT_SCENE};
use eulumdat_app::screens::site_map::{self, DEFAULT_SITE};
use eulumdat_app::ui::{Effect as ShellEffect, LinkPairs};
use leptos::prelude::*;

use super::daylight::place_of;
use super::fragment_with;
use crate::components::app::{use_unit_system, OpenLightScene};
use crate::components::bevy_scene::save_designer_exterior_to_storage;
use crate::components::location_picker::{GlobePicker, PickedPlace};
use crate::components::sensor_view::{add_demo, SensorFiles, SensorUi};
use crate::components::zonal_sensors::InteriorRequests;

const REQUEST_KEY: &str = "eulumdat_sitemap_request";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Ask the Outdoor designer to show its site map when it opens next (the
/// dashboard's "Site map" tile, `#tab=maps`).
pub fn request_site_map() {
    if let Some(s) = storage() {
        let _ = s.set_item(REQUEST_KEY, "1");
    }
}

/// Whether the site map was asked for (the request is used up).
fn take_request() -> bool {
    let Some(s) = storage() else {
        return false;
    };
    let asked = s.get_item(REQUEST_KEY).ok().flatten().is_some();
    let _ = s.remove_item(REQUEST_KEY);
    asked
}

/// The keys of the page's `#designer?…` link.
fn link_pairs() -> LinkPairs {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    let Some(query) = hash.strip_prefix("#designer?") else {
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

/// Write the designer's link without a reload.
fn set_hash(hash: &str) {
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

/// The Outdoor designer for the editor's luminaire.
pub fn outdoor_designer(ldc: ReadSignal<Eulumdat>) -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let units = use_unit_system();
    let files = use_context::<SensorFiles>()
        .map(|f| f.0)
        .unwrap_or_else(|| RwSignal::new(Vec::new()));
    let shown_ui = use_context::<SensorUi>();
    let requests = use_context::<InteriorRequests>();
    let open_scene = use_context::<OpenLightScene>();

    let link = link_pairs();
    let env = super::env_now();
    let mut model = OutdoorDesigner::from_link(&env, &link, true);
    model.set_luminaire(Some(Arc::new(ldc.get_untracked())));
    // the place picked last on the globe is the natural light's
    model.natural.place = PickedPlace::load_last().map(|p| place_of(&p));
    // the dashboard's "Site map" tile asked for the map
    if take_request() {
        model.map.s.on = true;
    }
    // a link's demo sensor: the list is to have them
    if model.sensors.s.wants_demo() {
        add_demo(files);
    }
    // asked for the map without a site: straight to the globe
    let site_globe = RwSignal::new(model.map.s.on && model.map.s.site.is_none());
    let place_globe = RwSignal::new(false);
    let caps: &'static [&'static str] = if open_scene.is_some() {
        &[CAP_LIGHT_SCENE, CAP_PLACE_PICKER]
    } else {
        &[CAP_PLACE_PICKER]
    };
    let screen = fragment_with(model, caps);

    // the page follows the design: its link, and the copy the Bevy 3D
    // viewer reads
    let written = StoredValue::new(String::new());
    let computed = StoredValue::new(0usize);
    let sync: Arc<dyn Fn() + Send + Sync> = Arc::new({
        let screen = screen.clone();
        move || {
            let hash = format!("#designer?{}", screen.model(|m| m.query()));
            if written.try_get_value().as_deref() != Some(hash.as_str()) {
                let _ = written.try_set_value(hash.clone());
                set_hash(&hash);
            }
            let of = screen.model(|m| m.result().map_or(0, |r| std::ptr::from_ref(r) as usize));
            if computed.try_get_value() != Some(of) {
                let _ = computed.try_set_value(of);
                screen.model(|m| {
                    if let Some(r) = m.result() {
                        save_designer_exterior_to_storage(r, &m.p.placements().0);
                    }
                });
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
                m.set_luminaire(Some(ldt));
                m.units = units;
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
            let ShellEffect::Intent { name, .. } = effect else {
                return;
            };
            match name.as_str() {
                intent::OPEN_LIGHT_SCENE => {
                    if let (Some(open), Some(plan)) = (open_scene, screen.model(|m| m.scene_plan()))
                    {
                        open.0.run(plan);
                    }
                }
                intent::COPY_LINK => copy_page_link(),
                intent::LOAD_DEMO_SENSORS => add_demo(files),
                site_map::intent::PICK_SITE => site_globe.set(true),
                natural_light::intent::PICK_PLACE => place_globe.set(true),
                _ => {}
            }
        }
    });
    // the globes: a site (close in, its exact spot) or a place
    let site_at = Signal::derive({
        let screen = screen.clone();
        move || {
            site_globe.track();
            screen.model(|m| m.map.s.site.unwrap_or(DEFAULT_SITE))
        }
    });
    let place_at = Signal::derive({
        let screen = screen.clone();
        move || {
            place_globe.track();
            screen.model(|m| {
                m.natural
                    .place
                    .as_ref()
                    .map(|p| (p.lat, p.lon))
                    .or(m.map.s.site)
                    .unwrap_or(DEFAULT_SITE)
            })
        }
    });
    let on_site = Callback::new({
        let (screen, sync) = (screen.clone(), sync.clone());
        move |picked: PickedPlace| {
            // the exact spot looked at, the place's name; the natural light
            // is there too
            let (lat, lon) = picked.view.unwrap_or((picked.lat, picked.lon));
            let (label, place) = (picked.label(), place_of(&picked));
            screen.update(move |m| {
                m.map.set_site(lat, lon, Some(label));
                m.natural.set_place(place);
            });
            sync();
        }
    });
    let on_place = Callback::new({
        let (screen, sync) = (screen.clone(), sync.clone());
        move |picked: PickedPlace| {
            let place = place_of(&picked);
            screen.update(move |m| m.natural.set_place(place));
            sync();
        }
    });
    sync();
    view! {
        <div class="outdoor-designer">{screen.view()}</div>
        <GlobePicker open=site_globe street=true at=site_at on_pick=on_site />
        <GlobePicker open=place_globe at=place_at on_pick=on_place />
    }
    .into_any()
}
