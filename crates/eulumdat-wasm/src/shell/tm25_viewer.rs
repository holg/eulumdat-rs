//! Host page of the lazily loaded TM-25 ray file viewer (`?wasm=tm25`): the
//! Bevy bundle draws into `#tm25-canvas`, the shared panel
//! (`eulumdat_app::screens::tm25::Tm25Panel`, the same the native apps show
//! beside their viewer) floats over it. The panel's settings go to the
//! bundle as JSON in `localStorage["tm25_settings"]`; what the bundle
//! publishes (`tm25_status`, `tm25_exports`, `tm25_progress`,
//! `tm25_luminance`, `tm25_camera_view`) comes back into the panel; the
//! chosen file is handed over through the loader's IndexedDB stash
//! (`tm25StashFile` / `tm25TakeFile`). What only this page does: the
//! loader's states, a file dropped anywhere, `?url=` and `?autoload=1`.

use std::sync::{Arc, Mutex};

use eulumdat_app::screens::tm25::{intent, Tm25Panel, ViewerState, SAMPLE, SAMPLE_NAME};
use eulumdat_app::ui::{Effect as ShellEffect, Resource, Screen};
use leptos::prelude::*;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = loadTm25Viewer)]
    fn load_tm25_viewer() -> js_sys::Promise;
    #[wasm_bindgen(js_name = isTm25Loaded)]
    fn is_tm25_loaded() -> bool;
    #[wasm_bindgen(js_name = isTm25Loading)]
    fn is_tm25_loading() -> bool;
    #[wasm_bindgen(js_name = tm25StashFile)]
    pub fn tm25_stash_file(file: &web_sys::File) -> js_sys::Promise;
}

/// True for file names the ray viewer opens: `.tm25ray`, and `.ray`
/// (LightTools binary; other `.ray` dialects are rejected by magic on load).
pub fn is_tm25_file(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".tm25ray") || n.ends_with(".ray")
}

/// Stash `file` for the viewer and navigate to `?wasm=tm25`.
pub fn open_in_viewer(file: web_sys::File) {
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = wasm_bindgen_futures::JsFuture::from(tm25_stash_file(&file)).await {
            web_sys::console::error_1(&format!("tm25StashFile failed: {e:?}").into());
            return;
        }
        if let Some(loc) = web_sys::window().map(|w| w.location()) {
            let _ = loc.set_search("?wasm=tm25");
        }
    });
}

/// Fetch `url` and wrap the bytes in a `File` named after its last path
/// segment, so a linked sample loads exactly like a dropped one
/// (`?wasm=tm25&url=https://…/sample.TM25RAY`; cross-origin URLs need CORS).
async fn fetch_as_file(url: &str) -> Result<web_sys::File, String> {
    let window = web_sys::window().ok_or("no window")?;
    let resp_val = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(|e| format!("fetch failed: {e:?}"))?;
    let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| "not a Response")?;
    if !resp.ok() {
        return Err(format!("{} {}", resp.status(), resp.status_text()));
    }
    let blob_val =
        wasm_bindgen_futures::JsFuture::from(resp.blob().map_err(|e| format!("no body: {e:?}"))?)
            .await
            .map_err(|e| format!("read failed: {e:?}"))?;
    let blob: web_sys::Blob = blob_val.dyn_into().map_err(|_| "body is not a Blob")?;
    let name = url
        .rsplit('/')
        .next()
        .and_then(|n| n.split(['?', '#']).next())
        .filter(|n| !n.is_empty())
        .unwrap_or("sample.TM25RAY");
    let parts = js_sys::Array::of1(&blob);
    web_sys::File::new_with_blob_sequence(&parts.into(), name)
        .map_err(|e| format!("cannot wrap as File: {e:?}"))
}

/// Bytes as a `File` (the sample, the mixer's file).
fn file_of(name: &str, bytes: &[u8]) -> Option<web_sys::File> {
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::of1(&array.buffer());
    web_sys::File::new_with_buffer_source_sequence(&parts, name).ok()
}

/// Put `bytes` back into the loader's IndexedDB stash under `key`, so a
/// file the viewer stashed can be saved again.
fn restash_bytes(key: &str, bytes: &[u8]) {
    if let Some(window) = web_sys::window() {
        if let Ok(f) = js_sys::Reflect::get(&window, &"tm25StashFile".into())
            .and_then(|f| f.dyn_into::<js_sys::Function>())
        {
            let arr = js_sys::Uint8Array::from(bytes);
            let _ = f.call2(&window, &arr, &key.into());
        }
    }
}

/// Download a LightTools `.ray` the viewer stashed under `key` (see
/// `eulumdat_bevy::tm25::LIGHTTOOLS_STASH_KEY` and
/// `LIGHTTOOLS_SAMPLED_STASH_KEY`), then put it back.
fn download_lighttools(key: String, filename: String) {
    wasm_bindgen_futures::spawn_local(async move {
        match crate::shell::take_tm25_stash(&key).await {
            Some(bytes) => {
                super::file_handler::download_bytes(&filename, &bytes, "application/octet-stream");
                restash_bytes(&key, &bytes);
            }
            None => web_sys::console::warn_1(&format!("no {key} export stashed").into()),
        }
    });
}

/// A query parameter of the page, if present and non-empty.
fn query_param(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(key).filter(|u| !u.is_empty())
}

fn backend_unsupported() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"tm25Backend".into()).ok())
        .and_then(|v| v.as_string())
        .is_some_and(|s| s == "unsupported")
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn stored(key: &str) -> Option<String> {
    storage()?.get_item(key).ok()?
}

#[derive(Clone, Copy, PartialEq)]
enum LoadState {
    NotLoaded,
    Loading,
    Loaded,
    Unsupported,
    Error,
}

/// What the bundle published last (so only changes go to the panel).
#[derive(Default)]
struct Seen {
    status: String,
    exports: String,
    luminance: String,
    camera: String,
}

#[component]
pub fn Tm25Viewer() -> impl IntoView {
    use crate::shell::theme::{detect_system_theme, ThemeMode};
    // the page's appearance is the system's
    let (mode, _) = signal(detect_system_theme());
    provide_context(mode);

    let (load_state, set_load_state) = signal(LoadState::NotLoaded);
    let (error_msg, set_error_msg) = signal::<Option<String>>(None);
    let (file_name, set_file_name) = signal::<Option<String>>(None);
    let seen = Arc::new(Mutex::new(Seen::default()));
    let file_input = NodeRef::<leptos::html::Input>::new();

    // (the bundle beside it reads the files: the panel follows it)
    let env = super::env_now().with_caps(&[eulumdat_app::screens::tm25::CAP_TM25]);
    let screen = super::fragment(Tm25Panel::open(&env, &Vec::new()));

    // the panel's settings → the bundle (it polls them)
    let write_settings = {
        let screen = screen.clone();
        let last = Arc::new(Mutex::new(String::new()));
        move || {
            let json = screen
                .model(|m| serde_json::to_string(&m.settings))
                .unwrap_or_default();
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            if *last != json {
                if let Some(st) = storage() {
                    let _ = st.set_item("tm25_settings", &json);
                }
                *last = json;
            }
        }
    };
    write_settings();
    screen.on_event(write_settings);

    let start_loading = move || {
        if !matches!(
            load_state.get_untracked(),
            LoadState::NotLoaded | LoadState::Error
        ) {
            return;
        }
        set_load_state.set(LoadState::Loading);
        set_error_msg.set(None);
        // (a fresh status for this session)
        if let Some(st) = storage() {
            let _ = st.remove_item("tm25_status");
            let _ = st.remove_item("tm25_progress");
        }
        wasm_bindgen_futures::spawn_local(async move {
            match wasm_bindgen_futures::JsFuture::from(load_tm25_viewer()).await {
                Ok(_) => set_load_state.set(LoadState::Loaded),
                Err(e) => {
                    if backend_unsupported() {
                        set_load_state.set(LoadState::Unsupported);
                    } else {
                        set_error_msg.set(Some(format!("{e:?}")));
                        set_load_state.set(LoadState::Error);
                    }
                }
            }
        });
    };

    // a file for the viewer: stashed, the bundle started (it takes it)
    let take_file = {
        let screen = screen.clone();
        let seen = seen.clone();
        move |file: web_sys::File| {
            let name = file.name();
            set_file_name.set(Some(name.clone()));
            *seen.lock().unwrap_or_else(|e| e.into_inner()) = Seen::default();
            if let Some(st) = storage() {
                for key in ["tm25_exports", "tm25_status", "tm25_luminance"] {
                    let _ = st.remove_item(key);
                }
            }
            screen.update(|m| m.new_file(name));
            wasm_bindgen_futures::spawn_local(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(tm25_stash_file(&file)).await;
            });
            start_loading();
        }
    };

    // what the bundle publishes → the panel, twice a second
    {
        let (screen, seen) = (screen.clone(), seen.clone());
        let tick = Closure::<dyn FnMut()>::new(move || {
            let mut said = ViewerState {
                file: file_name.get_untracked(),
                ..ViewerState::default()
            };
            let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
            let mut changed = false;
            let take = |key: &str, last: &mut String| -> Option<String> {
                let now = stored(key).unwrap_or_default();
                (now != *last).then(|| {
                    *last = now.clone();
                    now
                })
            };
            if let Some(json) = take("tm25_status", &mut seen.status).filter(|j| !j.is_empty()) {
                said.status = Some(json);
                changed = true;
            }
            if let Some(json) = take("tm25_exports", &mut seen.exports).filter(|j| !j.is_empty()) {
                said.exports = Some(json);
                changed = true;
            }
            if let Some(json) = take("tm25_luminance", &mut seen.luminance) {
                said.luminance = Some(json);
                changed = true;
            }
            if let Some(json) = take("tm25_camera_view", &mut seen.camera) {
                said.camera_view = Some(json);
                changed = true;
            }
            // reading: the bundle's progress until its status is there
            let reading = matches!(load_state.get_untracked(), LoadState::Loading)
                || (file_name.get_untracked().is_some() && seen.status.is_empty());
            said.busy = reading && !matches!(load_state.get_untracked(), LoadState::Error);
            said.progress = stored("tm25_progress").and_then(|p| {
                let (done, total) = p.split_once('/')?;
                Some((done.trim().parse().ok()?, total.trim().parse().ok()?))
            });
            said.error = error_msg.get_untracked();
            let now = screen.model(|m| (m.loading, m.error.clone(), m.file.clone()));
            let loading_now = said.busy.then(|| {
                said.progress
                    .filter(|(_, total)| *total > 0)
                    .map(|(done, total)| done as f32 / total as f32)
            });
            if changed
                || now.0 != loading_now
                || now.1 != said.error.clone().unwrap_or_default()
                || (said.file.is_some() && now.2 != said.file)
            {
                screen.update(move |m| {
                    m.take_viewer(said);
                });
            }
        });
        if let Some(w) = web_sys::window() {
            let _ = w.set_interval_with_callback_and_timeout_and_arguments_0(
                tick.as_ref().unchecked_ref(),
                500,
            );
        }
        tick.forget();
    }

    // what the panel asks of this page
    {
        let take_file = take_file.clone();
        let handle = screen.clone();
        screen.on_effect(move |effect: &ShellEffect| {
            match effect {
                ShellEffect::Intent { name, arg } => {
                    let text = |k: &str| {
                        arg.get(k)
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string()
                    };
                    match name.as_str() {
                        intent::OPEN => {
                            if let Some(input) = file_input.get_untracked() {
                                input.click();
                            }
                        }
                        intent::SAMPLE => {
                            if let Some(file) = file_of(SAMPLE_NAME, SAMPLE) {
                                take_file(file);
                            }
                        }
                        intent::SAVE => {
                            let kind = text("kind");
                            let stem = handle
                                .model(|m| m.exports.as_ref().map(|e| e.name.clone()))
                                .unwrap_or_else(|| "rays".into());
                            let name = if kind == "lighttools_sampled" {
                                format!("{stem}_sampled.ray")
                            } else {
                                format!("{stem}.ray")
                            };
                            download_lighttools(kind, name);
                        }
                        intent::OPEN_MIX => {
                            if let Some(Resource::Bytes { bytes, .. }) =
                                handle.resource(&text("resource"))
                            {
                                if let Some(file) = file_of(&text("name"), &bytes) {
                                    take_file(file);
                                }
                            }
                        }
                        // the goniometer's page takes the kept rays the
                        // bundle stashed (`gonio`)
                        intent::GONIOMETER => {
                            if let Some(loc) = web_sys::window().map(|w| w.location()) {
                                let _ = loc.set_search("?wasm=goniosim&source=tm25");
                            }
                        }
                        _ => {}
                    }
                }
                // "Use as the luminaire": the editor opens the far field
                // (with its spectrum, as ATLA) at its diagrams
                ShellEffect::Navigate { .. } => {
                    let Some((name, xml)) = handle.model(|m| {
                        m.exports
                            .as_ref()
                            .map(|e| (format!("{}.xml", e.name), e.atla_xml.clone()))
                    }) else {
                        return;
                    };
                    if let Some(st) = storage() {
                        let pending = serde_json::json!({ "name": name, "content": xml });
                        let _ = st.set_item(super::page::PENDING_FILE_KEY, &pending.to_string());
                    }
                    if let Some(loc) = web_sys::window().map(|w| w.location()) {
                        let _ = loc.set_href("./#tab=diagrams");
                    }
                }
                _ => {}
            }
        });
    }

    // `?wasm=tm25&autoload=1&name=…`: another page on this origin (the
    // tm25.eu viewer) stashed its file; the bundle takes it from the stash
    if query_param("autoload").is_some() {
        let name = query_param("name").unwrap_or_else(|| "ray file".into());
        set_file_name.set(Some(name.clone()));
        screen.update(|m| m.new_file(name));
        start_loading();
    }
    // `?wasm=tm25&url=…`: that file, as if it had been dropped
    if let Some(url) = query_param("url") {
        let take_file = take_file.clone();
        let screen = screen.clone();
        wasm_bindgen_futures::spawn_local(async move {
            match fetch_as_file(&url).await {
                Ok(file) => take_file(file),
                Err(e) => screen.update(move |m| m.error = format!("{url}: {e}")),
            }
        });
    }

    let on_file_input = {
        let take_file = take_file.clone();
        move |ev: leptos::ev::Event| {
            let input: web_sys::HtmlInputElement = ev.target().unwrap().unchecked_into();
            if let Some(file) = input.files().and_then(|f| f.get(0)) {
                take_file(file);
            }
            input.set_value("");
        }
    };
    let on_drop = move |ev: leptos::ev::DragEvent| {
        ev.prevent_default();
        if let Some(file) = ev
            .data_transfer()
            .and_then(|d| d.files())
            .and_then(|f| f.get(0))
        {
            take_file(file);
        }
    };

    let theme = if mode.get_untracked() == ThemeMode::Dark {
        "theme-dark"
    } else {
        "theme-light"
    };
    view! {
        <div
            class=format!("{theme} tm25-page")
            on:dragover=move |ev: leptos::ev::DragEvent| ev.prevent_default()
            on:drop=on_drop
        >
            <canvas id="tm25-canvas" class="tm25-canvas" />
            <input
                node_ref=file_input
                type="file"
                class="tm25-file-input"
                accept=".tm25ray,.TM25RAY,.ray,.RAY"
                on:change=on_file_input
            />
            <aside class="tm25-panel shell-screen">{screen.view()}</aside>
            {move || match load_state.get() {
                LoadState::NotLoaded | LoadState::Loaded => ().into_any(),
                LoadState::Loading => view! {
                    <div class="tm25-loader">"Loading the viewer…"</div>
                }
                .into_any(),
                LoadState::Unsupported => view! {
                    <div class="tm25-loader tm25-loader-error">
                        "The TM-25 viewer needs WebGPU: Chrome / Edge 113+, Safari 26+, or Firefox with WebGPU on."
                    </div>
                }
                .into_any(),
                LoadState::Error => view! {
                    <div class="tm25-loader tm25-loader-error">
                        {move || format!("The viewer did not load: {}", error_msg.get().unwrap_or_default())}
                    </div>
                }
                .into_any(),
            }}
        </div>
    }
}
