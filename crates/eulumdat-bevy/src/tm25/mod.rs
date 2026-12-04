//! TM-25 ray file viewer: a lazily loaded bundle (`?wasm=tm25`) that shows
//! where light leaves an LED (ray segments, emission point cloud) and the
//! far-field solid derived from the rays, overlaid in the same convention as
//! the photometric solid (γ = 0 → Bevy −Y).
//!
//! Phase 1 (this module): CPU ingest with reservoir subsampling, static
//! `LineList` meshes for rays and point crosses, the reused photometric
//! solid, an orbit camera at millimetre scale, settings/status exchanged with
//! the Leptos shell through `localStorage`, files handed over through the
//! loader's IndexedDB stash (`window.tm25TakeFile`). Camera-view filtering
//! and the target-plane irradiance are phase 2 (see `docs/tm25-bevy.md`).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use serde::{Deserialize, Serialize};

mod host;
pub use host::{host_file, host_state, set_settings, HostState};

use crate::photometric::{
    photometric_solid_material, photometric_solid_mesh, PhotometricData, PhotometricMeshResolution,
};
use eulumdat_tm25::to_bevy;
#[cfg(target_arch = "wasm32")]
use eulumdat_tm25::Tm25Error;
use eulumdat_tm25::{FarField, Ray};

// What the viewer works with lives in eulumdat-tm25 (shared with the app's
// TM-25 panel, which reads files itself where no viewer runs).
pub use eulumdat_tm25::viewer::{
    camera_view_json, exports_json, jet, luminance_json, parse_header_prefix, ray_color,
    spectrum_color, spectrum_of, status_json, subset_lighttools_bytes,
    subset_lighttools_sampled_bytes, subset_tm25_bytes, ColorMode, Ingest, IrradianceGrid,
    LoadedRays, ViewSettings, DEFAULT_KEEP,
};

/// localStorage keys shared with the Leptos shell.
pub const SETTINGS_KEY: &str = "tm25_settings";
pub const STATUS_KEY: &str = "tm25_status";
pub const STATUS_TS_KEY: &str = "tm25_status_ts";

// ---------------------------------------------------------------------------
// Settings (JSON in localStorage, written by the shell)
// ---------------------------------------------------------------------------

/// The viewer's settings as a resource: eulumdat-tm25's [`ViewSettings`]
/// (the same JSON).
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize, Deref, DerefMut)]
#[serde(transparent)]
pub struct Tm25Settings(pub ViewSettings);

/// The middle of the start points in Bevy's frame.
fn centre_bevy(l: &LoadedRays) -> Vec3 {
    Vec3::from(to_bevy(l.centre()))
}

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

#[allow(dead_code)] // `Idle` is only produced by the browser poll
enum LoadMsg {
    Idle,
    Progress(u64, u64),
    Done(Box<LoadedRays>),
    Error(String),
}

#[derive(Resource)]
#[allow(dead_code)] // some fields are only read on wasm32
struct LoadChannel {
    tx: Sender<LoadMsg>,
    rx: Mutex<Receiver<LoadMsg>>,
    busy: bool,
    progress: Option<(u64, u64)>,
    error: Option<String>,
    poll_timer: f32,
    /// The name of the file being read or shown (native loads).
    file: Option<String>,
}

#[derive(Resource, Default)]
pub struct Tm25Data {
    pub loaded: Option<LoadedRays>,
    dirty: bool,
    /// Last irradiance grid, republished with the status.
    pub irradiance: Option<IrradianceGrid>,
    /// Files loaded and changes of the status (a file, a new irradiance
    /// grid), counted for a host ([`host_state`]).
    loads: u64,
    changes: u64,
}

/// The luminance map and the camera view as JSON for a host that runs the
/// viewer in a view of its own (the web page reads the same from the
/// browser's storage), with a count of their changes ([`host_state`]).
#[derive(Resource, Default)]
pub struct HostViews {
    pub luminance: Option<String>,
    pub camera: Option<String>,
    pub changes: u64,
}

#[derive(Resource, Default)]
#[allow(dead_code)] // `last_json` is only used on wasm32
struct SettingsSync {
    last_json: String,
    last_reset: u32,
}

#[derive(Resource)]
struct Orbit {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        // Emission goes to −Y, so start below the horizontal plane looking up
        // at the emitter: the ray fan spreads down and across the view like
        // a downlight, instead of pointing at the camera.
        Self {
            target: Vec3::ZERO,
            yaw: 0.7,
            pitch: -0.45,
            distance: 12.0,
        }
    }
}

#[derive(Component)]
struct Tm25Entity;

/// Entities of the camera-view highlight, rebuilt when the view direction moves.
#[derive(Component)]
struct CamViewEntity;

#[derive(Resource, Default)]
struct CamViewState {
    /// View direction (TM-25 frame, unit) used for the current highlight.
    last_dir: Option<[f32; 3]>,
    last_cone: f32,
    last_count: usize,
    last_display: usize,
    last_pixel: f32,
}

#[derive(Component)]
struct Tm25Camera;

/// Optional native start-up file (path from the command line).
#[derive(Resource, Default, Clone)]
pub struct Tm25StartFile(pub Option<String>);

pub struct Tm25ViewerPlugin;

impl Plugin for Tm25ViewerPlugin {
    fn build(&self, app: &mut App) {
        let (tx, rx) = channel();
        app.insert_resource(Tm25Settings::default())
            .insert_resource(Tm25Data::default())
            .insert_resource(SettingsSync::default())
            .insert_resource(Orbit::default())
            .insert_resource(CamViewState::default())
            .insert_resource(LoadChannel {
                tx,
                rx: Mutex::new(rx),
                busy: false,
                progress: None,
                error: None,
                poll_timer: 0.0,
                file: None,
            })
            .init_resource::<Tm25StartFile>()
            .init_resource::<HostViews>()
            .insert_resource(ClearColor(Color::srgb(0.05, 0.06, 0.08)))
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    start_native_load,
                    poll_browser_file,
                    receive_loads,
                    sync_settings,
                    keyboard,
                    rebuild_scene,
                    orbit_camera,
                    camera_view,
                    draw_gizmos,
                )
                    .chain(),
            );
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            near: 0.01,
            far: 5000.0,
            ..default()
        }),
        Transform::from_xyz(8.0, 6.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
        Tm25Camera,
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 3000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 400.0,
        ..default()
    });
}

// ---------------------------------------------------------------------------
// Loading: native
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
fn load_native_blocking(path: &str, tx: &Sender<LoadMsg>) -> Result<LoadedRays, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let total = file.metadata().map(|m| m.len()).ok();
    let mut last_report = 0u64;
    eulumdat_tm25::viewer::read_rays(
        std::io::BufReader::with_capacity(1 << 20, file),
        &file_name_of(path),
        total,
        DEFAULT_KEEP,
        |done, all| {
            if done - last_report > 1_000_000 {
                last_report = done;
                let _ = tx.send(LoadMsg::Progress(done, all));
            }
            true
        },
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn file_name_of(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_native_load(path: String, chan: &mut LoadChannel) {
    let tx = chan.tx.clone();
    chan.file = std::path::Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    chan.busy = true;
    chan.error = None;
    chan.progress = Some((0, 0));
    std::thread::spawn(move || {
        let msg = match load_native_blocking(&path, &tx) {
            Ok(l) => LoadMsg::Done(Box::new(l)),
            Err(e) => LoadMsg::Error(e),
        };
        let _ = tx.send(msg);
    });
}

/// Native: command-line file at start-up, then drag-and-drop.
fn start_native_load(
    #[allow(unused_mut)] mut chan: ResMut<LoadChannel>,
    #[allow(unused_mut)] mut start: ResMut<Tm25StartFile>,
    #[allow(unused_variables, unused_mut)] mut drops: MessageReader<bevy::window::FileDragAndDrop>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(path) = start.0.take() {
            spawn_native_load(path, &mut chan);
        }
        for ev in drops.read() {
            if let bevy::window::FileDragAndDrop::DroppedFile { path_buf, .. } = ev {
                if !chan.busy {
                    spawn_native_load(path_buf.to_string_lossy().to_string(), &mut chan);
                }
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (&mut chan, &mut start);
    }
}

// ---------------------------------------------------------------------------
// Loading: browser
// ---------------------------------------------------------------------------

/// Browser: ask the loader for a stashed `File` (`window.tm25TakeFile()`),
/// stream it through `Blob.slice` in 4 MiB pieces.
fn poll_browser_file(mut chan: ResMut<LoadChannel>, time: Res<Time>) {
    #[cfg(target_arch = "wasm32")]
    {
        if chan.busy {
            return;
        }
        chan.poll_timer += time.delta_secs();
        if chan.poll_timer < 0.5 {
            return;
        }
        chan.poll_timer = 0.0;
        chan.busy = true;
        let tx = chan.tx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let msg = match load_browser_file().await {
                Ok(Some(l)) => LoadMsg::Done(Box::new(l)),
                Ok(None) => LoadMsg::Idle,
                Err(e) => LoadMsg::Error(e),
            };
            let _ = tx.send(msg);
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (&mut chan, &time);
    }
}

#[cfg(target_arch = "wasm32")]
async fn load_browser_file() -> Result<Option<LoadedRays>, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    let window = web_sys::window().ok_or("no window")?;
    let take = js_sys::Reflect::get(&window, &"tm25TakeFile".into())
        .map_err(|_| "tm25TakeFile missing")?;
    let Ok(take) = take.dyn_into::<js_sys::Function>() else {
        return Ok(None); // loader not present (dev shell)
    };
    let promise: js_sys::Promise = take
        .call0(&window)
        .map_err(|e| format!("{e:?}"))?
        .dyn_into()
        .map_err(|_| "tm25TakeFile did not return a Promise")?;
    let val = JsFuture::from(promise)
        .await
        .map_err(|e| format!("{e:?}"))?;
    if val.is_null() || val.is_undefined() {
        return Ok(None);
    }
    let name = js_sys::Reflect::get(&val, &"name".into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| "ray file".to_string());
    let blob: web_sys::Blob = val.dyn_into().map_err(|_| "stashed value is not a Blob")?;
    let size = blob.size();
    let read = |start: f64, end: f64| {
        let blob = blob.clone();
        async move {
            let part = blob
                .slice_with_f64_and_f64(start, end)
                .map_err(|e| format!("{e:?}"))?;
            let buf = JsFuture::from(part.array_buffer())
                .await
                .map_err(|e| format!("{e:?}"))?;
            Ok::<Vec<u8>, String>(js_sys::Uint8Array::new(&buf).to_vec())
        }
    };
    // Header prefix, grown on demand.
    let mut need = (1u64 << 20).min(size as u64) as f64;
    let (header, prefix) = loop {
        let prefix = read(0.0, need).await?;
        match parse_header_prefix(&prefix, &name, Some(size as u64)) {
            Ok(h) => break (h, prefix),
            Err(Tm25Error::Truncated { needed, .. }) if (needed as f64) > need && need < size => {
                need = (needed as f64).min(size);
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    eulumdat_tm25::check_file_size(&header, size as u64)?;
    let mut ingest = Ingest::new(header.clone(), DEFAULT_KEEP, 1);
    let rs = header.record_size() as f64;
    let mut offset = header.ray_start as f64;
    if prefix.len() as f64 > offset {
        // Only whole records from the prefix; the rest is re-read below.
        let whole = ((prefix.len() as f64 - offset) / rs).floor() * rs;
        ingest.feed(&prefix[offset as usize..(offset + whole) as usize]);
        offset += whole;
    }
    let step = ((4u64 << 20) as f64 / rs).floor() * rs;
    // End of the ray block, not of the file: a LightTools file has a trailer.
    let block_end = (header.ray_start as f64 + header.ray_block_size() as f64).min(size);
    while offset < block_end {
        let end = (offset + step).min(block_end);
        let bytes = read(offset, end).await?;
        ingest.feed(&bytes);
        offset = end;
        publish_progress(ingest.count(), header.n_rays);
    }
    Ok(Some(ingest.finish(name)))
}

#[cfg(target_arch = "wasm32")]
fn publish_progress(done: u64, total: u64) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item("tm25_progress", &format!("{done}/{total}"));
    }
}

fn receive_loads(
    mut chan: ResMut<LoadChannel>,
    mut data: ResMut<Tm25Data>,
    mut orbit: ResMut<Orbit>,
) {
    let msgs: Vec<LoadMsg> = {
        let rx = chan.rx.lock().unwrap();
        rx.try_iter().collect()
    };
    for m in msgs {
        match m {
            LoadMsg::Idle => chan.busy = false,
            LoadMsg::Progress(a, b) => chan.progress = Some((a, b)),
            LoadMsg::Error(e) => {
                error!("TM-25 load failed: {e}");
                chan.error = Some(e.clone());
                chan.busy = false;
                chan.progress = None;
                publish_status(&format!("{{\"error\":{}}}", json_str(&e)));
            }
            LoadMsg::Done(l) => {
                info!(
                    "TM-25 loaded {}: {} rays, {:?}, kept {}",
                    l.name,
                    l.ray_count,
                    l.flux_kind(),
                    l.rays.len()
                );
                orbit.target = centre_bevy(&l);
                orbit.distance = l.extent_mm() * 4.0;
                publish_status(&status_json(&l, None));
                publish_exports(&l);
                data.irradiance = None;
                data.loaded = Some(*l);
                data.dirty = true;
                data.loads += 1;
                data.changes += 1;
                chan.busy = false;
                chan.progress = None;
                chan.error = None;
            }
        }
    }
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Key of the export bundle for the shell's download buttons.
pub const EXPORTS_KEY: &str = "tm25_exports";
/// IndexedDB key (via the loader's `tm25StashFile`) of the ray subset that
/// the virtual goniometer picks up.
pub const GONIO_STASH_KEY: &str = "gonio";
/// IndexedDB key of the same subset as a LightTools binary ray file, for the
/// shell's download button (binary, so not in the localStorage JSON).
pub const LIGHTTOOLS_STASH_KEY: &str = "lighttools";
/// IndexedDB key of the subset as a LightTools file with a wavelength per
/// ray drawn from the shared spectral table: the explicit second option,
/// since LightTools cannot reassign a spectrum that is hard-wired into rays.
pub const LIGHTTOOLS_SAMPLED_STASH_KEY: &str = "lighttools_sampled";

fn publish_exports(l: &LoadedRays) {
    let json = exports_json(l);
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item(EXPORTS_KEY, &json);
        }
        // Hand the subset to the goniometer (TM-25) and to the LightTools
        // download button (.ray) through the loader's IndexedDB stash.
        if let Some(window) = web_sys::window() {
            use wasm_bindgen::JsCast;
            if let Ok(f) = js_sys::Reflect::get(&window, &"tm25StashFile".into())
                .and_then(|f| f.dyn_into::<js_sys::Function>())
            {
                for (key, bytes) in [
                    (GONIO_STASH_KEY, subset_tm25_bytes(l)),
                    (LIGHTTOOLS_STASH_KEY, subset_lighttools_bytes(l)),
                    (
                        LIGHTTOOLS_SAMPLED_STASH_KEY,
                        subset_lighttools_sampled_bytes(l),
                    ),
                ] {
                    if !bytes.is_empty() {
                        let arr = js_sys::Uint8Array::from(bytes.as_slice());
                        let _ = f.call2(&window, &arr, &key.into());
                    }
                }
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        debug!("tm25 exports: {} bytes", json.len());
    }
}

fn publish_status(json: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item(STATUS_KEY, json);
            let _ = storage.set_item(STATUS_TS_KEY, &js_sys::Date::now().to_string());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        debug!("tm25 status: {json}");
    }
}

// ---------------------------------------------------------------------------
// Settings from the shell
// ---------------------------------------------------------------------------

fn sync_settings(
    mut settings: ResMut<Tm25Settings>,
    mut sync: ResMut<SettingsSync>,
    mut data: ResMut<Tm25Data>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
            return;
        };
        let Ok(Some(json)) = storage.get_item(SETTINGS_KEY) else {
            return;
        };
        if json == sync.last_json {
            return;
        }
        sync.last_json = json.clone();
        match serde_json::from_str::<Tm25Settings>(&json) {
            Ok(s) => {
                if s != *settings {
                    *settings = s;
                    data.dirty = true;
                }
            }
            Err(e) => warn!("tm25_settings: {e}"),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (&mut settings, &mut data);
    }
    let _ = &mut sync;
}

fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<Tm25Settings>,
    mut data: ResMut<Tm25Data>,
) {
    let mut changed = false;
    if keys.just_pressed(KeyCode::Digit1) {
        settings.show_rays = !settings.show_rays;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        settings.show_points = !settings.show_points;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Digit3) {
        settings.show_solid = !settings.show_solid;
        changed = true;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        settings.color_mode = settings.color_mode.next();
        changed = true;
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        settings.ray_length_mm = (settings.ray_length_mm * 1.5).min(50.0);
        changed = true;
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        settings.ray_length_mm = (settings.ray_length_mm / 1.5).max(0.5);
        changed = true;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        settings.reset_camera = settings.reset_camera.wrapping_add(1);
    }
    if changed {
        data.dirty = true;
    }
}

// ---------------------------------------------------------------------------
// Scene
// ---------------------------------------------------------------------------

/// The ray-derived far field as a `PhotometricData` so the existing solid
/// mesh code draws it (γ = 0 on −Y, like an LDT).
#[derive(Clone, Debug)]
pub struct RaySolid {
    pub far_field: FarField,
    pub half_gamma_rad: f64,
}

impl PhotometricData for RaySolid {
    fn sample(&self, c_angle: f64, g_angle: f64) -> f64 {
        self.far_field.sample(c_angle, g_angle)
    }
    fn max_intensity(&self) -> f64 {
        self.far_field.max_intensity()
    }
    fn total_flux(&self) -> f64 {
        self.far_field.total_flux
    }
    fn light_output_ratio(&self) -> f64 {
        1.0
    }
    fn downward_fraction(&self) -> f64 {
        self.far_field.forward_fraction()
    }
    fn dimensions(&self) -> (f32, f32, f32) {
        (0.003, 0.003, 0.001)
    }
    fn color_temperature(&self) -> Option<f32> {
        None
    }
    fn cri(&self) -> Option<f32> {
        None
    }
    fn beam_angle(&self) -> f64 {
        self.half_gamma_rad
    }
}

fn line_mesh(positions: Vec<[f32; 3]>, colors: Vec<[f32; 4]>) -> Mesh {
    Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn additive_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    }
}

fn rebuild_scene(
    mut commands: Commands,
    mut data: ResMut<Tm25Data>,
    settings: Res<Tm25Settings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    existing: Query<Entity, With<Tm25Entity>>,
) {
    if !data.dirty {
        return;
    }
    data.dirty = false;
    for e in &existing {
        commands.entity(e).despawn();
    }
    // Irradiance plane first: it updates the status the shell shows.
    let plane = if settings.show_plane {
        data.loaded.as_ref().map(|l| {
            let half = if settings.plane_size_mm > 0.0 {
                settings.plane_size_mm
            } else {
                IrradianceGrid::auto_half_mm(l, settings.plane_z_mm)
            };
            IrradianceGrid::compute(l, settings.plane_z_mm, half, settings.plane_cells)
        })
    } else {
        None
    };
    if let Some(l) = data.loaded.as_ref() {
        publish_status(&status_json(l, plane.as_ref()));
    }
    data.irradiance = plane.clone();
    data.changes += 1;
    let Some(l) = data.loaded.as_ref() else {
        return;
    };
    if let Some(g) = &plane {
        let mut img = Image::new(
            Extent3d {
                width: g.n as u32,
                height: g.n as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            g.to_rgba(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        img.sampler = bevy::image::ImageSampler::nearest();
        let image = images.add(img);
        let material = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(image),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        // TM-25 plane z = d is Bevy y = −d; TM-25 x → X, y → Z. The mesh
        // UVs run u with +X and v with +Z, matching row = y, column = x.
        let size = 2.0 * g.half_mm;
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(size, size))),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, -g.z_mm, 0.0),
            Tm25Entity,
        ));
    }
    let spectrum = spectrum_color(l.header.shared_spectrum());
    let n = settings.display_count.min(l.rays.len());
    // Evenly strided subset of the (already random) analysis set.
    let stride = if n > 0 {
        l.rays.len() as f64 / n as f64
    } else {
        1.0
    };
    let subset: Vec<&Ray> = (0..n)
        .map(|i| &l.rays[(i as f64 * stride) as usize])
        .collect();

    // Additive blending sums every overlapping segment, so the alpha must
    // shrink with the count or dense bundles saturate to white: ~0.17 at 5k,
    // ~0.05 at 50k, floor at 0.03.
    let n_f = subset.len().max(1) as f32;
    let ray_alpha = (12.0 / n_f.sqrt()).clamp(0.03, 0.8);
    let point_alpha = (25.0 / n_f.sqrt()).clamp(0.05, 1.0);

    if settings.show_rays && !subset.is_empty() {
        let mut pos = Vec::with_capacity(subset.len() * 2);
        let mut col = Vec::with_capacity(subset.len() * 2);
        for r in &subset {
            let p0 = to_bevy(r.position());
            let d = to_bevy(r.direction());
            let len = settings.ray_length_mm;
            let p1 = [p0[0] + d[0] * len, p0[1] + d[1] * len, p0[2] + d[2] * len];
            let c = ray_color(r, l, settings.color_mode, spectrum);
            pos.push(p0);
            pos.push(p1);
            col.push([c[0], c[1], c[2], ray_alpha]);
            col.push([c[0], c[1], c[2], 0.0]);
        }
        commands.spawn((
            Mesh3d(meshes.add(line_mesh(pos, col))),
            MeshMaterial3d(materials.add(additive_material())),
            Tm25Entity,
        ));
    }

    if settings.show_points && !subset.is_empty() {
        let s = settings.point_size_mm.max(0.001);
        let mut pos = Vec::with_capacity(subset.len() * 6);
        let mut col = Vec::with_capacity(subset.len() * 6);
        for r in &subset {
            let p = to_bevy(r.position());
            let c = ray_color(r, l, settings.color_mode, spectrum);
            let c4 = [c[0], c[1], c[2], point_alpha];
            for axis in 0..3 {
                let mut a = p;
                let mut b = p;
                a[axis] -= s;
                b[axis] += s;
                pos.push(a);
                pos.push(b);
                col.push(c4);
                col.push(c4);
            }
        }
        commands.spawn((
            Mesh3d(meshes.add(line_mesh(pos, col))),
            MeshMaterial3d(materials.add(additive_material())),
            Tm25Entity,
        ));
    }

    if settings.show_solid {
        // Per-bin Monte Carlo noise folds a raw 10°×5° grid over itself
        // (back faces, sawtooth holes), so smooth it first and sample
        // bilinearly; the pole bins get their azimuthal average.
        let solid = RaySolid {
            far_field: l.far_field.smoothed(1, 1, 12.0),
            half_gamma_rad: l
                .far_field
                .half_intensity_gamma()
                .unwrap_or(60.0)
                .to_radians(),
        };
        let mesh = photometric_solid_mesh(
            &solid,
            PhotometricMeshResolution::High,
            settings.solid_scale_mm,
        );
        // Bevy sorts transparent *entities*, not the triangles inside a
        // mesh, and this mesh's index order runs column by column in C, so
        // ordinary alpha blending draws whole C sectors back-over-front and
        // they read as sawtooth holes. Alpha-to-coverage (with the default
        // 4× MSAA) is order independent and writes depth.
        let mut material = photometric_solid_material();
        material.alpha_mode = AlphaMode::AlphaToCoverage;
        material.cull_mode = None;
        material.double_sided = true;
        material.base_color = Color::srgba(1.0, 1.0, 1.0, 0.8);
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(material)),
            Transform::from_translation(centre_bevy(l)),
            Tm25Entity,
        ));
    }
}

// ---------------------------------------------------------------------------
// Camera
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn orbit_camera(
    mut orbit: ResMut<Orbit>,
    settings: Res<Tm25Settings>,
    mut sync: ResMut<SettingsSync>,
    data: Res<Tm25Data>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut motion: MessageReader<MouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    mut cam: Query<&mut Transform, With<Tm25Camera>>,
) {
    if settings.reset_camera != sync.last_reset {
        sync.last_reset = settings.reset_camera;
        let mut o = Orbit::default();
        if let Some(l) = data.loaded.as_ref() {
            o.target = centre_bevy(l);
            o.distance = l.extent_mm() * 4.0;
        }
        *orbit = o;
    }
    let mut delta = Vec2::ZERO;
    for m in motion.read() {
        delta += m.delta;
    }
    if buttons.pressed(MouseButton::Left) {
        orbit.yaw -= delta.x * 0.005;
        orbit.pitch = (orbit.pitch + delta.y * 0.005).clamp(-1.5, 1.5);
    } else if buttons.pressed(MouseButton::Right) || buttons.pressed(MouseButton::Middle) {
        let right = Vec3::new(orbit.yaw.cos(), 0.0, -orbit.yaw.sin());
        let up = Vec3::Y;
        let k = orbit.distance * 0.0015;
        orbit.target += (-right * delta.x + up * delta.y) * k;
    }
    for w in wheel.read() {
        let amount = match w.unit {
            MouseScrollUnit::Line => w.y * 0.1,
            MouseScrollUnit::Pixel => w.y * 0.005,
        };
        orbit.distance = (orbit.distance * (1.0 - amount).clamp(0.5, 2.0)).clamp(0.2, 5000.0);
    }
    let (sy, cy) = orbit.yaw.sin_cos();
    let (sp, cp) = orbit.pitch.sin_cos();
    let offset = Vec3::new(cp * sy, sp, cp * cy) * orbit.distance;
    for mut t in &mut cam {
        *t = Transform::from_translation(orbit.target + offset).looking_at(orbit.target, Vec3::Y);
    }
}

/// View 4: highlight rays that would reach the camera. Rebuilt whenever
/// the orbit direction moves by more than ~0.5° or the cone changes, over
/// the whole analysis set (200k rays), so it sharpens with more rays.
#[allow(clippy::too_many_arguments)]
fn camera_view(
    mut commands: Commands,
    data: Res<Tm25Data>,
    settings: Res<Tm25Settings>,
    orbit: Res<Orbit>,
    mut state: ResMut<CamViewState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    existing: Query<Entity, With<CamViewEntity>>,
    mut views: ResMut<HostViews>,
) {
    let clear = |commands: &mut Commands| {
        for e in &existing {
            commands.entity(e).despawn();
        }
    };
    let Some(l) = data.loaded.as_ref() else {
        if state.last_dir.is_some() {
            clear(&mut commands);
            state.last_dir = None;
        }
        return;
    };
    if !settings.show_camera_view {
        if state.last_dir.is_some() {
            clear(&mut commands);
            state.last_dir = None;
            publish_camera_view(&mut views, 0, 0, 0.0);
            publish_luminance(&mut views, None);
        }
        return;
    }
    // Direction from the source towards the camera, in the TM-25 frame.
    let (sy, cy) = orbit.yaw.sin_cos();
    let (sp, cp) = orbit.pitch.sin_cos();
    let v_bevy = Vec3::new(cp * sy, sp, cp * cy).normalize();
    let v = eulumdat_tm25::from_bevy(v_bevy.to_array());
    let cone = settings.camera_cone_deg.clamp(0.5, 60.0);
    let pixel = settings.luminance_pixel_mm.clamp(0.005, 5.0);
    let moved = match state.last_dir {
        Some(d) => (d[0] * v[0] + d[1] * v[1] + d[2] * v[2]) < (0.5f32).to_radians().cos(),
        None => true,
    };
    if !moved
        && (state.last_cone - cone).abs() < 1e-3
        && state.last_display == settings.display_count
        && (state.last_pixel - pixel).abs() < 1e-6
    {
        return;
    }
    state.last_dir = Some(v);
    state.last_cone = cone;
    state.last_display = settings.display_count;
    state.last_pixel = pixel;
    clear(&mut commands);
    // Luminance map of the kept rays from this direction (docs/luminance.md).
    publish_luminance(
        &mut views,
        eulumdat_tm25::luminance_map(&l.rays, l.flux_kind(), v, cone, pixel, 96).as_ref(),
    );

    let cos_cone = cone.to_radians().cos();
    let s = settings.point_size_mm.max(0.001) * 2.0;
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let mut n = 0usize;
    for r in &l.rays {
        if r.kx * v[0] + r.ky * v[1] + r.kz * v[2] >= cos_cone {
            n += 1;
            let p = to_bevy(r.position());
            for axis in 0..3 {
                let mut a = p;
                let mut b = p;
                a[axis] -= s;
                b[axis] += s;
                pos.push(a);
                pos.push(b);
                col.push([1.0, 0.95, 0.6, 0.9]);
                col.push([1.0, 0.95, 0.6, 0.9]);
            }
        }
    }
    state.last_count = n;
    publish_camera_view(&mut views, n, l.rays.len(), cone);
    if !pos.is_empty() {
        commands.spawn((
            Mesh3d(meshes.add(line_mesh(pos, col))),
            MeshMaterial3d(materials.add(additive_material())),
            CamViewEntity,
        ));
    }
}

/// The luminance map for the shell: in the host's [`HostViews`], and on the
/// web in `localStorage["tm25_luminance"]`.
fn publish_luminance(views: &mut HostViews, m: Option<&eulumdat_tm25::LuminanceMap>) {
    let json = m.map(luminance_json);
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        match &json {
            None => {
                let _ = storage.remove_item("tm25_luminance");
            }
            Some(json) => {
                let _ = storage.set_item("tm25_luminance", json);
            }
        }
    }
    if views.luminance != json {
        views.luminance = json;
        views.changes += 1;
    }
}

/// How many of the kept rays head towards the camera: in the host's
/// [`HostViews`], and on the web in `localStorage["tm25_camera_view"]`.
fn publish_camera_view(views: &mut HostViews, selected: usize, total: usize, cone: f32) {
    let json = camera_view_json(selected, total, cone);
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item("tm25_camera_view", &json);
    }
    let json = (total > 0).then_some(json);
    if views.camera != json {
        views.camera = json;
        views.changes += 1;
    }
}

fn draw_gizmos(mut gizmos: Gizmos, data: Res<Tm25Data>) {
    // TM-25 axes in Bevy space: x → +X, y → +Z, z (emission) → −Y.
    gizmos.line(Vec3::ZERO, Vec3::X, Color::srgb(0.9, 0.2, 0.2));
    gizmos.line(Vec3::ZERO, Vec3::Z, Color::srgb(0.2, 0.9, 0.2));
    gizmos.line(Vec3::ZERO, -Vec3::Y, Color::srgb(0.3, 0.5, 1.0));
    if let Some(l) = data.loaded.as_ref() {
        // Bounding box of the start points, and a 1 mm scale bar beside it.
        let mn = Vec3::from(to_bevy(l.min));
        let mx = Vec3::from(to_bevy(l.max));
        let lo = mn.min(mx);
        let hi = mn.max(mx);
        let box_color = Color::srgba(1.0, 1.0, 1.0, 0.25);
        let corner = |i: usize| {
            Vec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            )
        };
        for i in 0..8usize {
            for bit in [1usize, 2, 4] {
                if i & bit == 0 {
                    gizmos.line(corner(i), corner(i | bit), box_color);
                }
            }
        }
        let bar = Vec3::new(lo.x, lo.y - 0.3, hi.z + 0.3);
        gizmos.line(bar, bar + Vec3::X, Color::WHITE);
        gizmos.line(bar, bar + Vec3::Y * 0.1, Color::WHITE);
        gizmos.line(bar + Vec3::X, bar + Vec3::X + Vec3::Y * 0.1, Color::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use eulumdat_tm25::FluxKind;

    #[test]
    fn solid_mesh_has_no_collapsed_sector() {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let path = std::path::PathBuf::from(home).join(
            "Downloads/rayfile_SU_CULCP1_VC_20260512_IES_TM25/rayfile_SU_CULCP1_VC_100k_20260512_IES_TM25.TM25RAY",
        );
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let f = eulumdat_tm25::Tm25File::parse(&bytes).unwrap();
        let rays: Vec<Ray> = f.rays.iter().collect();
        let ff = FarField::from_rays(&rays, 10.0, 5.0, FluxKind::Radiometric);
        let solid = RaySolid {
            far_field: ff.smoothed(1, 1, 12.0),
            half_gamma_rad: 1.0,
        };
        let mesh = photometric_solid_mesh(&solid, PhotometricMeshResolution::High, 8.0);
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        let (num_c, num_g) = (72usize, 73usize);
        assert_eq!(pos.len(), num_c * num_g);
        // Radius per column at γ = 45° (gi = 18) must be uniform-ish.
        let radii: Vec<f32> = (0..num_c)
            .map(|ci| {
                let p = pos[ci * num_g + 18];
                (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
            })
            .collect();
        let (mn, mx) = radii
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &r| (a.min(r), b.max(r)));
        println!("γ=45°: radius min {mn:.3} max {mx:.3}");
        assert!(mn > 0.5 * mx, "collapsed sector: {radii:?}");
        // Adjacent vertices along C must stay close (no spikes).
        let mut worst = 0.0f32;
        for gi in 1..num_g - 1 {
            for ci in 0..num_c {
                let a = pos[ci * num_g + gi];
                let b = pos[((ci + 1) % num_c) * num_g + gi];
                let d =
                    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                worst = worst.max(d);
            }
        }
        println!("longest C-neighbour edge {worst:.3} mm");
        assert!(worst < 2.0, "spike edge {worst}");
        let idx = mesh.indices().expect("indices").len();
        println!("indices {idx}");
        let nan: Vec<(usize, usize)> = (0..num_c)
            .flat_map(|ci| (0..num_g).map(move |gi| (ci, gi)))
            .filter(|&(ci, gi)| pos[ci * num_g + gi].iter().any(|v| !v.is_finite()))
            .collect();
        println!("non-finite vertices: {}", nan.len());
        assert!(nan.is_empty(), "{:?}", &nan[..nan.len().min(20)]);
        if let Some(VertexAttributeValues::Float32x3(nrm)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        {
            let bad = nrm
                .iter()
                .filter(|n| n.iter().any(|v| !v.is_finite()))
                .count();
            println!("non-finite normals: {bad}");
        }
        if let Some(VertexAttributeValues::Float32x4(col)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            let bad = col
                .iter()
                .filter(|c| c.iter().any(|v| !v.is_finite()))
                .count();
            println!("non-finite colours: {bad}");
        }
    }
}
