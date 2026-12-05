//! The TM-25 ray viewer's page (`?wasm=tm25`): the shared panel
//! (`eulumdat_app::screens::tm25::Tm25Panel`, the same the native apps show)
//! reads the ray file, and the rays are drawn under it with WebGPU by the
//! Light scene's engine (`eulumdat_rt::rays`, part of this bundle: no Bevy
//! bundle to load, nothing drawn while nothing changes).
//!
//! A picked or dropped ray file is read here, in 4 MiB slices of the
//! browser's `File` (a file of gigabytes never sits in memory whole); the
//! panel reads its sample and the mixer's files itself. What only this page
//! does: a file dropped anywhere, `?url=`, a file handed over through the
//! loader's stash (`tm25TakeFile`: a ray file dropped on the editor, the
//! tm25.eu page), the goniometer's rays through the stash, the far field to
//! the editor.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use eulumdat_app::screens::tm25::Tm25Panel;
use eulumdat_app::ui::Effect as ShellEffect;
use eulumdat_rt::rays::{RayCamera, RayView};
use eulumdat_tm25::viewer::{self, LoadedRays};
use leptos::prelude::*;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::screen::ScreenHandle;

#[wasm_bindgen]
extern "C" {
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

/// Fetch `url` as a `Blob` (`?wasm=tm25&url=https://…/sample.TM25RAY`;
/// cross-origin URLs need CORS) and its file name.
async fn fetch_blob(url: &str) -> Result<(web_sys::Blob, String), String> {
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
        .unwrap_or("sample.TM25RAY")
        .to_string();
    Ok((blob, name))
}

/// A query parameter of the page, if present and non-empty.
fn query_param(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(key).filter(|u| !u.is_empty())
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn has_webgpu() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w.navigator(), &JsValue::from_str("gpu")).ok())
        .is_some_and(|v| !v.is_undefined() && !v.is_null())
}

// ---------------------------------------------------------------------------
// Reading in slices
// ---------------------------------------------------------------------------

/// The bytes `start..end` of `blob`.
async fn slice(blob: &web_sys::Blob, start: f64, end: f64) -> Result<Vec<u8>, String> {
    let part = blob
        .slice_with_f64_and_f64(start, end)
        .map_err(|e| format!("{e:?}"))?;
    let buf = wasm_bindgen_futures::JsFuture::from(part.array_buffer())
        .await
        .map_err(|e| format!("{e:?}"))?;
    Ok(js_sys::Uint8Array::new(&buf).to_vec())
}

/// A ray file (TM-25 or LightTools `.ray`) read from the browser's `blob`
/// in 4 MiB slices: the header from a prefix grown until it parses, then the
/// ray block. `progress(share read)` after every slice.
async fn read_blob(
    blob: web_sys::Blob,
    name: &str,
    progress: impl Fn(f32),
) -> Result<LoadedRays, String> {
    let size = blob.size();
    let mut need = (1u64 << 20).min(size as u64) as f64;
    let (header, prefix) = loop {
        let prefix = slice(&blob, 0.0, need).await?;
        match viewer::parse_header_prefix(&prefix, name, Some(size as u64)) {
            Ok(h) => break (h, prefix),
            Err(eulumdat_tm25::Tm25Error::Truncated { needed, .. })
                if (needed as f64) > need && need < size =>
            {
                need = (needed as f64).min(size);
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    eulumdat_tm25::check_file_size(&header, size as u64)?;
    let mut ingest = viewer::Ingest::new(header.clone(), viewer::DEFAULT_KEEP, 1);
    let record = header.record_size() as f64;
    let mut offset = header.ray_start as f64;
    // the end of the ray block, not of the file: a LightTools file has a trailer
    let block_end = (header.ray_start as f64 + header.ray_block_size() as f64).min(size);
    if prefix.len() as f64 > offset {
        // only whole records of the prefix; the rest is read again below
        let whole = (((prefix.len() as f64).min(block_end) - offset) / record).floor() * record;
        ingest.feed(&prefix[offset as usize..(offset + whole) as usize]);
        offset += whole;
    }
    let step = ((4u64 << 20) as f64 / record).floor().max(1.0) * record;
    while offset < block_end {
        let end = (offset + step).min(block_end);
        let bytes = slice(&blob, offset, end).await?;
        ingest.feed(&bytes);
        offset = end;
        progress((offset / block_end) as f32);
    }
    if ingest.count() != header.n_rays {
        return Err(format!(
            "ray count mismatch: header {} vs file {}",
            header.n_rays,
            ingest.count()
        ));
    }
    Ok(ingest.finish(name.to_string()))
}

/// Read `blob` for the panel (`token`: the picked file's, empty for one of
/// this page's own): it shows the reading, how far, then the rays.
fn read_for(screen: &ScreenHandle<Tm25Panel>, token: &str, name: String, blob: web_sys::Blob) {
    {
        let (token, name) = (token.to_string(), name.clone());
        screen.update(move |m| m.reading_outside(&token, name));
    }
    let screen = screen.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let shown = Rc::new(std::cell::Cell::new(-1i32));
        let result = {
            let (screen, shown) = (screen.clone(), shown.clone());
            read_blob(blob, &name, move |share| {
                // (the panel is told once per percent)
                let pct = (share * 100.0) as i32;
                if pct != shown.get() {
                    shown.set(pct);
                    screen.update(move |m| m.read_progress(share));
                }
            })
            .await
        };
        screen.update(move |m| m.take_read(result));
    });
}

// ---------------------------------------------------------------------------
// The picture
// ---------------------------------------------------------------------------

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    view: RayView,
}

/// The picture's state, shared by the frame loop and the canvas' events.
#[derive(Default)]
struct Page {
    gpu: Option<Gpu>,
    canvas: Option<web_sys::HtmlCanvasElement>,
    camera: RayCamera,
    /// The rays the camera was put home for, the panel's reset count seen.
    homed: Option<usize>,
    reset_seen: u32,
    /// The camera's direction the panel has.
    told: Option<[f32; 3]>,
    /// A picture is due.
    dirty: bool,
    /// Pointers down: id, x, y (CSS pixels).
    pointers: Vec<(i32, f32, f32)>,
    /// A drag pans (right button, shift).
    panning: bool,
}

type PageRef = Rc<RefCell<Page>>;

/// The frame loop's callback (it asks for the next frame itself).
type FrameLoop = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

/// The canvas' GPU. The canvas surface target exists only on wasm32; CI
/// lints this crate natively too, so that build gets a stub that never runs.
#[cfg(not(target_arch = "wasm32"))]
async fn init_gpu(_canvas: web_sys::HtmlCanvasElement) -> Result<Gpu, String> {
    Err("WebGPU canvas surfaces exist only in the browser".into())
}

#[cfg(target_arch = "wasm32")]
async fn init_gpu(canvas: web_sys::HtmlCanvasElement) -> Result<Gpu, String> {
    let instance = wgpu::Instance::default();
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
        .map_err(|e| format!("surface: {e}"))?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no WebGPU adapter: {e}"))?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("tm25 rays"),
            ..Default::default()
        })
        .await
        .map_err(|e| format!("device: {e}"))?;
    let (w, h) = (canvas.width().max(1), canvas.height().max(1));
    let mut config = surface
        .get_default_config(&adapter, w, h)
        .ok_or("surface not supported")?;
    config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let srgb = config.format.add_srgb_suffix();
    config.view_formats = vec![srgb];
    surface.configure(&device, &config);
    // (wgpu's default handler panics on an uncaptured error and would stop
    // the frame loop: logged instead)
    device.on_uncaptured_error(Arc::new(|e: wgpu::Error| {
        web_sys::console::error_1(&format!("tm25 rays GPU error: {e}").into());
    }));
    let view = RayView::new(&device, srgb, 4);
    Ok(Gpu {
        device,
        queue,
        surface,
        config,
        view,
    })
}

/// One animation frame: the panel followed, the canvas' size kept, a picture
/// drawn when one is due, the camera's direction told to the panel.
fn frame(page: &PageRef, screen: &ScreenHandle<Tm25Panel>) {
    let (rays, settings, plane) = screen.model(|m| {
        (
            m.rays.as_ref().map(|r| r.0.clone()),
            m.settings.clone(),
            m.plane.clone(),
        )
    });
    let tell = {
        let mut p = page.borrow_mut();
        let p = &mut *p;
        let id = rays.as_ref().map(|r| Arc::as_ptr(r) as usize);
        if id != p.homed || settings.reset_camera != p.reset_seen {
            if let Some(l) = &rays {
                p.camera = RayCamera::home(l);
            }
            p.homed = id;
            p.reset_seen = settings.reset_camera;
            p.dirty = true;
        }
        if let (Some(gpu), Some(canvas)) = (p.gpu.as_mut(), p.canvas.as_ref()) {
            let ratio = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio());
            let w = ((canvas.client_width() as f64 * ratio).round() as u32).clamp(1, 8192);
            let h = ((canvas.client_height() as f64 * ratio).round() as u32).clamp(1, 8192);
            if (w, h) != (gpu.config.width, gpu.config.height) {
                canvas.set_width(w);
                canvas.set_height(h);
                gpu.config.width = w;
                gpu.config.height = h;
                gpu.surface.configure(&gpu.device, &gpu.config);
                p.dirty = true;
            }
            if gpu.view.show(
                &gpu.device,
                &gpu.queue,
                rays.as_ref(),
                &settings,
                plane.as_ref(),
            ) {
                p.dirty = true;
            }
            if p.dirty {
                match gpu.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(t)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                        let target = t.texture.create_view(&wgpu::TextureViewDescriptor {
                            format: gpu.config.view_formats.first().copied(),
                            ..Default::default()
                        });
                        gpu.view
                            .render(&gpu.device, &gpu.queue, &target, [w, h], &p.camera);
                        gpu.queue.present(t);
                        p.dirty = false;
                        canvas
                            .set_attribute("data-pictures", &{
                                let n: u64 = canvas
                                    .get_attribute("data-pictures")
                                    .and_then(|v| v.parse().ok())
                                    .unwrap_or(0);
                                (n + 1).to_string()
                            })
                            .ok();
                    }
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        gpu.surface.configure(&gpu.device, &gpu.config);
                    }
                    _ => {}
                }
            }
        }
        // the camera's direction for the panel's luminance map
        if settings.show_camera_view {
            let v = p.camera.towards_tm25();
            let moved = p.told.is_none_or(|d| {
                d[0] * v[0] + d[1] * v[1] + d[2] * v[2] < 0.5f32.to_radians().cos()
            });
            if moved {
                p.told = Some(v);
            }
            moved.then_some(v)
        } else {
            None
        }
    };
    if let Some(v) = tell {
        screen.update(move |m| {
            m.set_camera_dir(v);
        });
    }
}

/// The canvas' pointer events: a drag turns the camera, a right drag (or
/// shift) moves it, two fingers pinch.
fn pointer(page: &PageRef, ev: &web_sys::PointerEvent, phase: &str) {
    let mut p = page.borrow_mut();
    let (id, x, y) = (ev.pointer_id(), ev.offset_x() as f32, ev.offset_y() as f32);
    match phase {
        "down" => {
            if let Some(canvas) = &p.canvas {
                let _ = canvas.set_pointer_capture(id);
            }
            p.pointers.retain(|(i, _, _)| *i != id);
            p.pointers.push((id, x, y));
            p.panning = ev.button() == 2 || ev.shift_key();
        }
        "move" => {
            let Some(at) = p.pointers.iter().position(|(i, _, _)| *i == id) else {
                return;
            };
            if p.pointers.len() >= 2 {
                // a pinch: the distance between the first two pointers
                let dist = |a: (i32, f32, f32), b: (i32, f32, f32)| {
                    ((a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt().max(1.0)
                };
                let before = dist(p.pointers[0], p.pointers[1]);
                p.pointers[at] = (id, x, y);
                let after = dist(p.pointers[0], p.pointers[1]);
                p.camera.zoom(before / after);
            } else {
                let (_, x0, y0) = p.pointers[at];
                p.pointers[at] = (id, x, y);
                let (dx, dy) = (x - x0, y - y0);
                if p.panning || ev.shift_key() {
                    p.camera.pan(dx, dy);
                } else {
                    p.camera.orbit(dx, dy);
                }
            }
            p.dirty = true;
        }
        _ => p.pointers.retain(|(i, _, _)| *i != id),
    }
}

#[component]
pub fn Tm25Viewer() -> impl IntoView {
    use crate::shell::theme::{detect_system_theme, ThemeMode};
    // the page's appearance is the system's
    let (mode, _) = signal(detect_system_theme());
    provide_context(mode);

    let screen = super::fragment(Tm25Panel::beside_a_view());
    let page: PageRef = Rc::new(RefCell::new(Page {
        dirty: true,
        ..Page::default()
    }));
    let (gpu_note, set_gpu_note) = signal::<Option<String>>(None);
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();

    // a picked ray file is read here, in slices (the panel's sample and the
    // mixer's files it reads itself)
    {
        let handle = screen.clone();
        screen.on_read_file(move |token| {
            let Some(name) = handle.model(|m| m.rays_to_read(token)) else {
                return false;
            };
            let Some(file) = handle.take_file(token) else {
                return false;
            };
            read_for(&handle, token, name, file.into());
            true
        });
    }

    // where the panel leads: the goniometer (its page takes the kept rays
    // from the stash), the editor with the far field as its luminaire
    {
        let handle = screen.clone();
        screen.on_effect(move |effect: &ShellEffect| {
            let ShellEffect::Navigate { route, .. } = effect else {
                return;
            };
            match route.as_str() {
                "goniometer" => {
                    let kept = handle.model(|m| {
                        let bytes = m.rays.as_ref().map(|r| viewer::subset_tm25_bytes(&r.0));
                        (bytes, m.exports_raw.as_ref().map(|e| e.to_string()))
                    });
                    let (Some(bytes), exports) = kept else {
                        return;
                    };
                    if let (Some(st), Some(exports)) = (storage(), exports) {
                        // (the goniometer names the rays by it)
                        let _ = st.set_item("tm25_exports", &exports);
                    }
                    let array = js_sys::Uint8Array::from(bytes.as_slice());
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Some(window) = web_sys::window() {
                            if let Ok(stash) =
                                js_sys::Reflect::get(&window, &"tm25StashFile".into())
                                    .and_then(|f| f.dyn_into::<js_sys::Function>())
                            {
                                if let Ok(promise) = stash.call2(&window, &array, &"gonio".into()) {
                                    if let Ok(promise) = promise.dyn_into::<js_sys::Promise>() {
                                        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                                    }
                                }
                            }
                            let _ = window.location().set_search("?wasm=goniosim&source=tm25");
                        }
                    });
                }
                // "Use as the luminaire": the editor opens the far field
                // (with its spectrum, as ATLA) at its diagrams
                "diagrams" => {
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

    // a file handed over through the loader's stash (a ray file dropped on
    // the editor, the tm25.eu page), or named by `?url=`
    {
        let handle = screen.clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(url) = query_param("url") {
                match fetch_blob(&url).await {
                    Ok((blob, name)) => read_for(&handle, "", name, blob),
                    Err(e) => handle.update(move |m| m.error = format!("{url}: {e}")),
                }
                return;
            }
            let Some(window) = web_sys::window() else {
                return;
            };
            let Ok(take) = js_sys::Reflect::get(&window, &"tm25TakeFile".into())
                .and_then(|f| f.dyn_into::<js_sys::Function>())
            else {
                return;
            };
            let Ok(promise) = take
                .call0(&window)
                .and_then(|p| p.dyn_into::<js_sys::Promise>())
            else {
                return;
            };
            let Ok(value) = wasm_bindgen_futures::JsFuture::from(promise).await else {
                return;
            };
            if let Ok(blob) = value.dyn_into::<web_sys::Blob>() {
                let name = js_sys::Reflect::get(&blob, &"name".into())
                    .ok()
                    .and_then(|v| v.as_string())
                    .or_else(|| query_param("name"))
                    .unwrap_or_else(|| "ray file.TM25RAY".into());
                read_for(&handle, "", name, blob);
            }
        });
    }

    // the GPU, then a frame per animation frame
    let start = {
        let (page, screen) = (page.clone(), screen.clone());
        move |canvas: web_sys::HtmlCanvasElement| {
            if !has_webgpu() {
                set_gpu_note.set(Some(
                    "The 3D view of the rays needs WebGPU (Chrome / Edge 113+, Safari 26+, Firefox with WebGPU on); the panel works without it."
                        .into(),
                ));
                return;
            }
            page.borrow_mut().canvas = Some(canvas.clone());
            let (page, screen) = (page.clone(), screen.clone());
            wasm_bindgen_futures::spawn_local(async move {
                match init_gpu(canvas).await {
                    Ok(gpu) => {
                        page.borrow_mut().gpu = Some(gpu);
                        let tick: FrameLoop = Rc::new(RefCell::new(None));
                        let again = tick.clone();
                        *tick.borrow_mut() = Some(Closure::new(move |_: f64| {
                            frame(&page, &screen);
                            if let (Some(w), Some(c)) = (web_sys::window(), again.borrow().as_ref())
                            {
                                let _ = w.request_animation_frame(c.as_ref().unchecked_ref());
                            }
                        }));
                        if let (Some(w), Some(c)) = (web_sys::window(), tick.borrow().as_ref()) {
                            let _ = w.request_animation_frame(c.as_ref().unchecked_ref());
                        }
                        // (the loop lives as long as the page)
                        std::mem::forget(tick);
                    }
                    Err(e) => set_gpu_note.set(Some(format!("The 3D view did not start: {e}"))),
                }
            });
        }
    };
    Effect::new(move |_| {
        if let Some(canvas) = canvas_ref.get() {
            start(canvas.clone().unchecked_into());
        }
    });

    let on_drop = {
        let handle = screen.clone();
        move |ev: leptos::ev::DragEvent| {
            ev.prevent_default();
            if let Some(file) = ev
                .data_transfer()
                .and_then(|d| d.files())
                .and_then(|f| f.get(0))
                .filter(|f| is_tm25_file(&f.name()))
            {
                read_for(&handle, "", file.name(), file.into());
            }
        }
    };
    let (down, moved, up, cancel) = (page.clone(), page.clone(), page.clone(), page.clone());
    let wheel = page.clone();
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
            <canvas
                node_ref=canvas_ref
                id="tm25-canvas"
                class="tm25-canvas"
                on:pointerdown=move |ev: web_sys::PointerEvent| pointer(&down, &ev, "down")
                on:pointermove=move |ev: web_sys::PointerEvent| pointer(&moved, &ev, "move")
                on:pointerup=move |ev: web_sys::PointerEvent| pointer(&up, &ev, "up")
                on:pointercancel=move |ev: web_sys::PointerEvent| pointer(&cancel, &ev, "up")
                on:contextmenu=|ev: web_sys::MouseEvent| ev.prevent_default()
                on:wheel=move |ev: web_sys::WheelEvent| {
                    ev.prevent_default();
                    let mut p = wheel.borrow_mut();
                    p.camera.zoom((ev.delta_y() as f32 * 0.0015).exp());
                    p.dirty = true;
                }
            />
            <aside class="tm25-panel shell-screen">{screen.view()}</aside>
            {move || gpu_note.get().map(|note| view! {
                <div class="tm25-loader tm25-loader-error">{note}</div>
            })}
        </div>
    }
}
