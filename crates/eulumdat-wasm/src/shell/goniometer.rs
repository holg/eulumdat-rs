//! The virtual goniophotometer in the web app: the shared screen
//! `goniometer` (eulumdat-app) as a tab of the editor and as a page by
//! itself (`?wasm=goniosim`, where the TM-25 viewer sends its rays).
//!
//! The browser's GPU is the screen's second engine: it traces a luminaire
//! bare or behind a plain cover in one go and renders a room lit by it.
//! The screen asks for it with an intent and is told what it found; when
//! the GPU cannot, the screen traces on the CPU.

use eulumdat_app::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::Eulumdat;
use eulumdat_app::screens::goniometer::{intent, Camera, Goniometer, CAP_GPU_TRACER};
use eulumdat_app::ui::Effect as ShellEffect;
use eulumdat_goniosim::Cover;
use eulumdat_rt::{GpuMaterial, GpuPrimitive};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::fragment_with;
use crate::screen::ScreenHandle;
use crate::shell::page::{OpenFiles, RtLinkParams};

/// The picture of the room: its size and how it is sampled.
const ROOM_PICTURE: (u32, u32) = (512, 384);
const ROOM_SAMPLES: u32 = 64;

/// The browser has WebGPU.
fn has_gpu() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w.navigator(), &"gpu".into()).ok())
        .is_some_and(|gpu| !gpu.is_undefined() && !gpu.is_null())
}

fn caps() -> &'static [&'static str] {
    if has_gpu() {
        &[CAP_GPU_TRACER]
    } else {
        &[]
    }
}

/// The Goniophotometer tab of the editor: the luminaire is the editor's;
/// a traced luminaire with its spectrum is opened the way the app opens
/// files (it joins the project).
pub fn goniometer_tab() -> AnyView {
    // (contexts are taken now: a handler cannot look them up)
    let open = use_context::<OpenFiles>();
    let link = use_context::<RtLinkParams>()
        .map(|p| p.0.get_value())
        .unwrap_or_default();
    let mut model = Goniometer::page(&super::env_now(), &link);
    model.host_opens = open.is_some();
    let screen = fragment_with(model, caps());
    let _ = super::follow_link(&screen);
    answer(&screen, open);
    view! { <div class="goniometer-page">{screen.view()}</div> }.into_any()
}

/// The goniophotometer as the whole page (`?wasm=goniosim`): samples to
/// choose from, and with `source=tm25` the rays the TM-25 viewer left.
pub fn goniometer_page() -> AnyView {
    use crate::shell::theme::{detect_system_theme, ThemeMode};
    // the page's appearance is the system's
    let (mode, _) = signal(detect_system_theme());
    provide_context(mode);
    let locale = crate::i18n::use_locale();

    let mut model = Goniometer::from_link(&super::env_now(), &super::hash_pairs());
    model.samples = true;
    let screen = fragment_with(model, caps());
    answer(&screen, None);
    // the screen's state is the page's link
    screen.on_event({
        let screen = screen.clone();
        move || crate::link_state::write_hash(&super::hash_of(&screen.link()))
    });

    // what is traced at first: the viewer's rays, else a sample
    let first_sample = || {
        let app = super::app();
        if app.luminaire().is_none() {
            if let Some(sample) = eulumdat_app::screens::luminaire::sample("fluorescent-luminaire")
            {
                app.set_luminaire(sample);
            }
        }
    };
    let from_viewer = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .is_some_and(|q| q.contains("source=tm25"));
    if from_viewer {
        let screen = screen.clone();
        wasm_bindgen_futures::spawn_local(async move {
            match take_tm25_stash("gonio").await {
                Some(bytes) => {
                    let name = web_sys::window()
                        .and_then(|w| w.local_storage().ok().flatten())
                        .and_then(|st| st.get_item("tm25_exports").ok().flatten())
                        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
                        .and_then(|v| {
                            v.get("name")
                                .and_then(|n| n.as_str())
                                .map(|n| format!("{n}.TM25RAY"))
                        })
                        .unwrap_or_else(|| "ray set.TM25RAY".to_string());
                    screen.update(move |m| m.take_rays(&name, &bytes));
                }
                None => first_sample(),
            }
        });
    } else {
        first_sample();
    }

    let theme = if mode.get_untracked() == ThemeMode::Dark {
        "theme-dark"
    } else {
        "theme-light"
    };
    view! {
        <div class=format!("{theme} shell-page goniometer-alone")>
            <header class="goniometer-alone-bar">
                <span class="goniometer-alone-note">{move || locale.get().goniosim.subtitle.clone()}</span>
                <crate::i18n::LanguageSelectorCompact />
            </header>
            <main class="shell-screen goniometer-page">{screen.view()}</main>
        </div>
    }
    .into_any()
}

/// What the screen asks its host: a trace on the GPU, a traced luminaire
/// opened as a file of the app's.
fn answer(screen: &ScreenHandle<Goniometer>, open: Option<OpenFiles>) {
    screen.on_effect({
        let screen = screen.clone();
        move |effect| {
            let ShellEffect::Intent { name, arg } = effect else {
                return;
            };
            match name.as_str() {
                intent::GPU_TRACE => {
                    let run = arg.get("run").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    wasm_bindgen_futures::spawn_local(gpu_trace(screen.clone(), run));
                }
                intent::OPEN_LUMINAIRE => {
                    let text = |key: &str| arg.get(key).and_then(|v| v.as_str());
                    let (Some(open), Some(name), Some(xml)) = (open, text("name"), text("text"))
                    else {
                        return;
                    };
                    let parts = js_sys::Array::of1(&wasm_bindgen::JsValue::from_str(xml));
                    if let Ok(file) = web_sys::File::new_with_str_sequence(&parts, name) {
                        open.open(vec![file]);
                    }
                }
                _ => {}
            }
        }
    });
}

/// Trace the screen's source on the GPU and tell the screen what came out
/// (or that the GPU could not).
async fn gpu_trace(screen: ScreenHandle<Goniometer>, run: u32) {
    let asked = screen.model(|m| {
        (m.run() == run)
            .then(|| m.source())
            .flatten()
            .map(|source| (source, m.current_cover(), m.target, m.camera))
    });
    let Some((source, cover, photons, camera)) = asked else {
        return;
    };
    match trace_on_gpu(&source, cover.as_ref(), photons).await {
        Ok((bins, cover_prims, cover_mats)) => {
            let picture = render_room(&source, &cover_prims, &cover_mats, camera).await;
            screen.update(move |m| m.gpu_done(run, photons, &bins, picture));
        }
        Err(error) => {
            web_sys::console::error_1(&format!("GPU tracer: {error}").into());
            screen.update(move |m| m.gpu_failed(run));
        }
    }
}

/// The detector's bins after `photons` from the luminaire's light
/// distribution, and the cover as the GPU has it (for the picture).
async fn trace_on_gpu(
    source: &Arc<Eulumdat>,
    cover: Option<&Cover>,
    photons: u64,
) -> Result<(Vec<Vec<f64>>, Vec<GpuPrimitive>, Vec<GpuMaterial>), String> {
    let tracer = eulumdat_rt::GpuTracer::new().await?;
    let (prims, mats) = match cover {
        Some(cover) => {
            let half = eulumdat_goniosim::COVER_HALF_SIZE_M as f32;
            let sheet = GpuPrimitive::sheet(
                [0.0, 0.0, -(cover.distance_m as f32)],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                half,
                half,
                cover.material.thickness_mm as f32 / 1000.0,
                0,
            );
            (
                vec![sheet],
                vec![GpuMaterial::from_material_params(&cover.material)],
            )
        }
        None => (Vec::new(), Vec::new()),
    };
    let (c_step, g_step) = eulumdat_goniosim::detector_steps(source);
    let flux = eulumdat::PhotometricCalculations::calculated_luminous_flux(source);
    let cdf = eulumdat_goniosim::source::LvkCdf::build(source);
    let result = tracer
        .trace_from_lvk(
            photons.min(u64::from(u32::MAX)) as u32,
            c_step as f32,
            g_step as f32,
            flux as f32,
            &cdf,
            &prims,
            &mats,
        )
        .await;
    Ok((result.bins().clone(), prims, mats))
}

/// A room lit by the luminaire, as the GPU's camera sees it: width, height
/// and RGBA pixels. `None` when the GPU has no camera to offer.
async fn render_room(
    source: &Eulumdat,
    cover_prims: &[GpuPrimitive],
    cover_mats: &[GpuMaterial],
    camera: Camera,
) -> Option<(u32, u32, Vec<u8>)> {
    let gpu = eulumdat_rt::GpuCamera::new().await.ok()?;
    let (prims, mats, source_at) = room(cover_prims, cover_mats);
    // the luminaire's intensities as a table the shader looks up
    let (c_step, g_step) = (5.0_f64, 1.0_f64);
    let g_max = source.g_angles.last().copied().unwrap_or(90.0);
    let c_steps = (360.0 / c_step) as u32;
    let g_steps = (g_max / g_step) as u32 + 1;
    let mut table = Vec::with_capacity((c_steps * g_steps) as usize);
    let mut peak = 0.0_f32;
    for ci in 0..c_steps {
        for gi in 0..g_steps {
            let value = source.sample(f64::from(ci) * c_step, f64::from(gi) * g_step) as f32;
            table.push(value);
            peak = peak.max(value);
        }
    }
    let (eye, target) = camera.view();
    let mut image = gpu
        .render_with_lvk(
            ROOM_PICTURE.0,
            ROOM_PICTURE.1,
            ROOM_SAMPLES,
            eye,
            target,
            55.0,
            &prims,
            &mats,
            500.0,
            source_at,
            &table,
            c_steps,
            g_steps,
            g_max as f32,
            peak,
        )
        .await;
    image.denoise(3);
    Some((
        image.width,
        image.height,
        image.to_srgb_bytes_with_exposure(2.5),
    ))
}

/// The room of the picture: floor, ceiling and three walls round the
/// source under the ceiling, with the cover below it. Gives the
/// primitives, their materials and where the source is.
fn room(
    cover_prims: &[GpuPrimitive],
    cover_mats: &[GpuMaterial],
) -> (Vec<GpuPrimitive>, Vec<GpuMaterial>, [f32; 3]) {
    let matt = |reflectance: f32| GpuMaterial {
        mtype: 1,
        _pad0: 0,
        _pad1: 0,
        _pad2: 0,
        reflectance,
        ior: 1.0,
        transmittance: 0.0,
        min_reflectance: 0.0,
        absorption_coeff: 0.0,
        scattering_coeff: 0.0,
        asymmetry: 0.0,
        thickness: 0.0,
    };
    // 0: the floor, 1: the walls, 2: the ceiling
    let mut mats = vec![matt(0.75), matt(0.6), matt(0.5)];
    // (half the room's width, its height)
    let (half, height) = (2.0_f32, 1.5_f32);
    let wall = |centre, normal, along| {
        GpuPrimitive::sheet(centre, normal, along, half, height * 0.5, 0.001, 1)
    };
    let mut prims = vec![
        GpuPrimitive::sheet(
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            half,
            half,
            0.001,
            0,
        ),
        GpuPrimitive::sheet(
            [0.0, height, 0.0],
            [0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0],
            half,
            half,
            0.001,
            2,
        ),
        wall([0.0, height * 0.5, -half], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        wall([-half, height * 0.5, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        wall([half, height * 0.5, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ];
    // the cover: the goniometer has it below the source on −z, the camera's
    // room is y up, so it lies under the ceiling, facing down
    let first = mats.len() as u32;
    mats.extend_from_slice(cover_mats);
    for cover in cover_prims {
        let mut cover = *cover;
        cover.material_id += first;
        cover.params[1] = height - 0.04;
        cover.params[3] = 0.0;
        cover.params[4] = -1.0;
        cover.params[5] = 0.0;
        prims.push(cover);
    }
    (prims, mats, [0.0, height - 0.04, 0.0])
}

/// Read (and clear) a value stashed by the TM-25 loader (`tm25TakeFile(key)`):
/// a `Uint8Array` or a `Blob`. `None` when nothing is there.
pub(crate) async fn take_tm25_stash(key: &str) -> Option<Vec<u8>> {
    let window = web_sys::window()?;
    let take = js_sys::Reflect::get(&window, &"tm25TakeFile".into()).ok()?;
    let take: js_sys::Function = take.dyn_into().ok()?;
    let promise: js_sys::Promise = take.call1(&window, &key.into()).ok()?.dyn_into().ok()?;
    let val = wasm_bindgen_futures::JsFuture::from(promise).await.ok()?;
    if val.is_null() || val.is_undefined() {
        return None;
    }
    if let Some(arr) = val.dyn_ref::<js_sys::Uint8Array>() {
        return Some(arr.to_vec());
    }
    let blob: web_sys::Blob = val.dyn_into().ok()?;
    let buf = wasm_bindgen_futures::JsFuture::from(blob.array_buffer())
        .await
        .ok()?;
    Some(js_sys::Uint8Array::new(&buf).to_vec())
}
