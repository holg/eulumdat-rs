//! The editor's 3D Scene tab: eulumdat-bevy's viewer (a room, a road, a
//! parking lot, an outdoor area lit by the luminaire) as a lazily loaded
//! bundle on `#bevy-canvas`, and beside it the shared panel
//! `eulumdat_app::screens::scene3d::Scene3dPanel` (the same the native
//! apps show beside their viewer). The panel's settings and the editor's
//! luminaire reach the bundle through the browser's storage
//! (`eulumdat_viewer_settings` + its timestamp; the LDT is written by the
//! editor); the designers hand their rooms over the same way.

use eulumdat_app::screens::scene3d::Scene3dPanel;
use eulumdat_app::ui::Screen;
use leptos::prelude::*;
use wasm_bindgen::prelude::*;

use crate::i18n::use_locale;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = loadBevyViewer)]
    fn load_bevy_viewer() -> js_sys::Promise;

    #[wasm_bindgen(js_name = isBevyLoaded)]
    fn is_bevy_loaded() -> bool;

    #[wasm_bindgen(js_name = isBevyLoading)]
    fn is_bevy_loading() -> bool;
}

/// The panel's settings for the bundle (it polls the timestamp).
fn save_settings(json: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item("eulumdat_viewer_settings", json);
        let _ = storage.set_item(
            "eulumdat_viewer_settings_timestamp",
            &js_sys::Date::now().to_string(),
        );
    }
}

/// Save exterior designer data (AreaResult + placements) to localStorage for Bevy sync.
pub fn save_designer_exterior_to_storage(
    area_result: &eulumdat::area::AreaResult,
    placements: &[eulumdat::area::LuminairePlace],
) {
    if let Some(window) = web_sys::window() {
        if let Ok(Some(storage)) = window.local_storage() {
            let placements_json = serde_json::to_string(placements).unwrap_or_default();
            let result_json = serde_json::to_string(area_result).unwrap_or_default();
            let json = format!(
                r#"{{"area_result":{},"placements":{}}}"#,
                result_json, placements_json
            );
            let _ = storage.set_item("eulumdat_designer_exterior", &json);
            let timestamp = js_sys::Date::now().to_string();
            let _ = storage.set_item("eulumdat_designer_timestamp", &timestamp);
        }
    }
}

/// Save interior designer data (Room + Layout + Reflectances + Cavity + PPB) to localStorage for Bevy sync.
pub fn save_designer_interior_to_storage(
    room: &eulumdat::zonal::Room,
    layout: &eulumdat::zonal::LuminaireLayout,
    reflectances: &eulumdat::zonal::Reflectances,
    cavity: &eulumdat::zonal::CavityResults,
    ppb: Option<&eulumdat::zonal::PpbResult>,
) {
    if let Some(window) = web_sys::window() {
        if let Ok(Some(storage)) = window.local_storage() {
            let room_json = serde_json::to_string(room).unwrap_or_default();
            let layout_json = serde_json::to_string(layout).unwrap_or_default();
            let refl_json = serde_json::to_string(reflectances).unwrap_or_default();
            let cavity_json = serde_json::to_string(cavity).unwrap_or_default();
            let ppb_json = match ppb {
                Some(p) => serde_json::to_string(p).unwrap_or("null".to_string()),
                None => "null".to_string(),
            };
            let json = format!(
                r#"{{"room":{},"layout":{},"reflectances":{},"cavity":{},"ppb":{}}}"#,
                room_json, layout_json, refl_json, cavity_json, ppb_json
            );
            let _ = storage.set_item("eulumdat_designer_interior", &json);
            let timestamp = js_sys::Date::now().to_string();
            let _ = storage.set_item("eulumdat_designer_timestamp", &timestamp);
        }
    }
}

/// Loading state for the Bevy viewer
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BevyLoadState {
    NotLoaded,
    Loading,
    Loaded,
    Error,
}

/// The 3D Scene tab: the shared panel, the canvas the bundle draws on.
#[component]
pub fn BevySceneViewer() -> impl IntoView {
    let locale = use_locale();
    let (load_state, set_load_state) = signal(BevyLoadState::NotLoaded);
    let (error_msg, set_error_msg) = signal::<Option<String>>(None);
    let (show_controls, set_show_controls) = signal(true);

    let panel = super::fragment(Scene3dPanel::open(&super::env_now(), &super::hash_pairs()));
    // the settings → the bundle, after every change (and once now)
    let write = {
        let panel = panel.clone();
        let last = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        move || {
            let json = panel.model(|m| m.settings.to_json());
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            if *last != json {
                save_settings(&json);
                *last = json;
            }
        }
    };
    write();
    panel.on_event(write);

    // Check if already loaded on mount
    Effect::new(move |_| {
        if is_bevy_loaded() {
            set_load_state.set(BevyLoadState::Loaded);
        } else if is_bevy_loading() {
            set_load_state.set(BevyLoadState::Loading);
        }
    });

    let start_loading = move |_| {
        if load_state.get() != BevyLoadState::NotLoaded {
            return;
        }
        set_load_state.set(BevyLoadState::Loading);
        wasm_bindgen_futures::spawn_local(async move {
            match wasm_bindgen_futures::JsFuture::from(load_bevy_viewer()).await {
                Ok(_) => set_load_state.set(BevyLoadState::Loaded),
                Err(e) => {
                    let msg = format!("{e:?}");
                    web_sys::console::error_1(&format!("Bevy load error: {msg}").into());
                    set_error_msg.set(Some(msg));
                    set_load_state.set(BevyLoadState::Error);
                }
            }
        });
    };

    view! {
        <div class="bevy-scene-container">
            <aside class="scene3d-panel" class:folded=move || !show_controls.get()>
                <button
                    class="scene3d-fold"
                    on:click=move |_| set_show_controls.update(|v| *v = !*v)
                >
                    {move || if show_controls.get() {
                        format!("◀ {}", locale.get().ui.bevy_scene.hide)
                    } else {
                        "▶".to_string()
                    }}
                </button>
                <div class="scene3d-panel-body" class:hidden=move || !show_controls.get()>
                    {panel.view()}
                </div>
            </aside>
            <div class="scene3d-stage">
                <canvas id="bevy-canvas" class="scene3d-canvas" />
                {move || {
                    let l = locale.get();
                    match load_state.get() {
                        BevyLoadState::NotLoaded => view! {
                            <div class="bevy-overlay scene3d-overlay clickable" on:click=start_loading>
                                <div class="scene3d-overlay-icon">"🧊"</div>
                                <div class="scene3d-overlay-title">{l.ui.bevy_scene.title.clone()}</div>
                                <div class="scene3d-overlay-note">{l.ui.bevy_scene.click_to_load.clone()}</div>
                                <button class="scene3d-overlay-button">{l.ui.bevy_scene.load_button.clone()}</button>
                            </div>
                        }
                        .into_any(),
                        BevyLoadState::Loading => view! {
                            <div class="bevy-overlay scene3d-overlay">
                                <div class="scene3d-overlay-title">{l.ui.bevy_scene.loading.clone()}</div>
                                <div class="scene3d-overlay-note">{l.ui.bevy_scene.downloading.clone()}</div>
                            </div>
                        }
                        .into_any(),
                        BevyLoadState::Loaded => view! {
                            <div class="scene3d-keys">{l.ui.bevy_scene.controls_hint.clone()}</div>
                        }
                        .into_any(),
                        BevyLoadState::Error => view! {
                            <div class="bevy-overlay scene3d-overlay">
                                <div class="scene3d-overlay-title scene3d-error">{l.ui.bevy_scene.load_failed.clone()}</div>
                                <div class="scene3d-overlay-note">{move || error_msg.get().unwrap_or_default()}</div>
                                <button
                                    class="scene3d-overlay-button"
                                    on:click=move |_| {
                                        set_load_state.set(BevyLoadState::NotLoaded);
                                        set_error_msg.set(None);
                                    }
                                >{l.ui.bevy_scene.try_again.clone()}</button>
                            </div>
                        }
                        .into_any(),
                    }
                }}
            </div>
        </div>
    }
}

/// The luminaire's 3D body for the 3D Scene viewer, which reads it from the
/// browser's storage as it reads the luminaire (`eulumdat_current_body`:
/// base64 of twelve numbers a triangle, `eulumdat_body_timestamp`: when it
/// changed). Called once by the editor; follows the Light scene's body.
pub fn follow_body(body: RwSignal<Option<std::sync::Arc<eulumdat_scene::mesh::LuminaireMesh>>>) {
    /// More would not fit the browser's storage beside everything else.
    const MAX_TRIS: usize = 20_000;
    Effect::new(move |_| {
        let mesh = body.get();
        let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
            return;
        };
        let text = mesh
            .filter(|m| !m.tris.is_empty() && m.tris.len() <= MAX_TRIS)
            .map(|m| {
                use base64::Engine;
                let mut bytes = Vec::with_capacity(m.tris.len() * 48);
                for t in &m.tris {
                    for v in t.v0.iter().chain(&t.e1).chain(&t.e2) {
                        bytes.extend_from_slice(&v.to_le_bytes());
                    }
                }
                base64::engine::general_purpose::STANDARD.encode(bytes)
            });
        let kept = match &text {
            Some(text) => storage.set_item("eulumdat_current_body", text).is_ok(),
            None => false,
        };
        if !kept {
            let _ = storage.remove_item("eulumdat_current_body");
        }
        let _ = storage.set_item("eulumdat_body_timestamp", &js_sys::Date::now().to_string());
    });
}
