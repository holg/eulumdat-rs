//! The Bevy apps inside the native app's own view: the same plugins as the
//! web bundles (the TM-25 ray viewer, the Skyglow demo), hosted by
//! `eulumdat_bevy::host` (no winit). The app hands over its `UIView` /
//! `NSView` (backed by a `CAMetalLayer`); Bevy renders into it like into a
//! winit window, and the app drives it: one [`BevyView::frame`] per display
//! refresh, the pointer, buttons, wheel and keys as Bevy's own messages.
//!
//! A Bevy `App` belongs to the thread that made it (non-send resources), so
//! the apps live in a thread-local table and every call must come from that
//! thread (the main thread, as winit does it on iOS).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::ThreadId;
use std::time::Instant;

use eulumdat_bevy::host::{App, HostOptions, HostedApp, WindowHandles};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WindowHandle,
};

use crate::CandelabraError;

/// The app's view as a window for Bevy.
struct HostView(NonNull<c_void>);

// SAFETY: the pointer is only handed to wgpu, which uses it on the threads
// Bevy uses for a winit window too; the app keeps the view alive until close.
unsafe impl Send for HostView {}
unsafe impl Sync for HostView {}

impl HasWindowHandle for HostView {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        #[cfg(target_os = "ios")]
        let raw = RawWindowHandle::UiKit(raw_window_handle::UiKitWindowHandle::new(self.0));
        #[cfg(target_os = "macos")]
        let raw = RawWindowHandle::AppKit(raw_window_handle::AppKitWindowHandle::new(self.0));
        #[cfg(not(any(target_os = "ios", target_os = "macos")))]
        return Err(HandleError::NotSupported);
        // SAFETY: the view outlives the app (see `BevyView::close`)
        #[cfg(any(target_os = "ios", target_os = "macos"))]
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl HasDisplayHandle for HostView {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        #[cfg(target_os = "ios")]
        let raw = RawDisplayHandle::UiKit(raw_window_handle::UiKitDisplayHandle::new());
        #[cfg(target_os = "macos")]
        let raw = RawDisplayHandle::AppKit(raw_window_handle::AppKitDisplayHandle::new());
        #[cfg(not(any(target_os = "ios", target_os = "macos")))]
        return Err(HandleError::NotSupported);
        #[cfg(any(target_os = "ios", target_os = "macos"))]
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}

thread_local! {
    static APPS: RefCell<HashMap<u64, HostedApp>> = RefCell::new(HashMap::new());
}
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
/// Bevy's log subscriber is global: only the first app installs it.
static LOG_INSTALLED: AtomicBool = AtomicBool::new(false);

/// A Bevy app drawing into one of the app's views.
#[derive(uniffi::Object)]
pub struct BevyView {
    id: u64,
    thread: ThreadId,
    /// What the TM-25 viewer and its panel have handed each other.
    tm25: std::sync::Mutex<Tm25Follow>,
    /// The 3D scene's settings and luminaire the viewer has.
    scene3d: std::sync::Mutex<Scene3dFollow>,
}

/// The 3D scene's settings (JSON) and the app's luminaire (its revision)
/// the viewer has.
#[derive(Default)]
struct Scene3dFollow {
    settings: String,
    luminaire: Option<u64>,
}

/// The TM-25 viewer's loads and status changes its panel has, and the
/// settings the viewer has.
#[derive(Default)]
struct Tm25Follow {
    seen: (u64, u64, u64),
    sent: Option<serde_json::Value>,
}

impl BevyView {
    fn with<R>(&self, f: impl FnOnce(&mut HostedApp) -> R) -> Option<R> {
        if std::thread::current().id() != self.thread {
            eprintln!("BevyView used from another thread than the one that made it");
            return None;
        }
        APPS.with(|apps| apps.borrow_mut().get_mut(&self.id).map(f))
    }
}

/// A Bevy app in the view at `view` (the options as for [`BevyView::tm25`]).
fn host(
    view: u64,
    (width, height, scale): (u32, u32, f32),
    options: &str,
    assets: Option<String>,
    add: impl FnOnce(&mut App),
) -> Result<Arc<BevyView>, CandelabraError> {
    let opt = |k: &str| options.split(',').any(|o| o.trim() == k);
    let (width, height, scale) = if opt("half") {
        (width / 2, height / 2, scale / 2.0)
    } else {
        (width, height, scale)
    };
    let ptr = NonNull::new(view as usize as *mut c_void).ok_or(CandelabraError::InvalidInput {
        field: "view".into(),
        message: "null".into(),
    })?;
    let handle =
        WindowHandles::new(&bevy::window::WindowWrapper::new(HostView(ptr))).map_err(|e| {
            CandelabraError::Internal {
                message: format!("view handle: {e}"),
            }
        })?;
    let options = HostOptions {
        assets,
        webgpu: opt("webgpu"),
        limits: without_culling_limits(),
        no_gpu_preprocessing: opt("nogpupre"),
        msaa_off: opt("msaa0"),
        // (a log subscriber is global: the first app's)
        log: !LOG_INSTALLED.swap(true, Ordering::SeqCst),
    };
    let hosted = HostedApp::new(handle, (width, height, scale), &options, add)
        .map_err(|message| CandelabraError::Internal { message })?;
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    APPS.with(|apps| apps.borrow_mut().insert(id, hosted));
    Ok(Arc::new(BevyView {
        id,
        thread: std::thread::current().id(),
        tm25: Default::default(),
        scene3d: Default::default(),
    }))
}

#[uniffi::export]
impl BevyView {
    /// The TM-25 ray viewer in the view at `view` (a `UIView` / `NSView`
    /// pointer whose layer is a `CAMetalLayer`), `width` × `height` pixels at
    /// `scale` pixels per point, showing the ray file at `path`. Call from
    /// the main thread; every later call from the same thread.
    ///
    /// `options` (comma separated, for measuring): `msaa0` no multisampling,
    /// `webgpu` WebGPU's features and limits (as in a browser), `nogpupre`
    /// meshes batched on the CPU, `half` half the pixels.
    #[uniffi::constructor]
    pub fn tm25(
        view: u64,
        width: u32,
        height: u32,
        scale: f32,
        path: String,
        options: String,
    ) -> Result<Arc<Self>, CandelabraError> {
        host(view, (width, height, scale), &options, None, move |app| {
            app.add_plugins(eulumdat_bevy::tm25::Tm25ViewerPlugin)
                .insert_resource(eulumdat_bevy::tm25::Tm25StartFile(Some(path)));
        })
    }

    /// The Skyglow demo in the view at `view` (as [`BevyView::tm25`]):
    /// `scene` = `sponza`, `bistro`, `vischering` or the urban street;
    /// `assets` = the folder with its scene files (Vischering.glb …; empty:
    /// Bevy's own lookup). `options` as for the TM-25 viewer, and
    /// `preserved`: start in the preserved-darkness mode.
    #[uniffi::constructor]
    pub fn skyglow(
        view: u64,
        width: u32,
        height: u32,
        scale: f32,
        scene: String,
        assets: String,
        options: String,
    ) -> Result<Arc<Self>, CandelabraError> {
        let preserved = options.split(',').any(|o| o.trim() == "preserved");
        let assets = (!assets.is_empty()).then_some(assets);
        host(view, (width, height, scale), &options, assets, move |app| {
            app.add_plugins(eulumdat_bevy::skyglow::SkyglowPlugin {
                scene: (!scene.is_empty()).then_some(scene),
                preserved,
                ..Default::default()
            });
        })
    }

    /// eulumdat-bevy's 3D scene viewer in the view at `view` (as
    /// [`BevyView::tm25`]): a room, a road, a parking lot or an outdoor area
    /// lit by the app's luminaire; its panel ([`scene3d_panel`]) and the
    /// app follow it ([`BevyView::scene3d_follow`]).
    #[uniffi::constructor]
    pub fn scene3d(
        view: u64,
        width: u32,
        height: u32,
        scale: f32,
        options: String,
    ) -> Result<Arc<Self>, CandelabraError> {
        let ldt = crate::screens::app().luminaire().map(|l| (*l.ldt).clone());
        host(view, (width, height, scale), &options, None, move |app| {
            app.add_plugins(eulumdat_bevy::viewer::EulumdatViewerPlugin {
                initial_ldc: ldt,
                ..Default::default()
            });
        })
    }

    /// eulumdat-bevy's greenhouse demo in the view at `view` (as
    /// [`BevyView::tm25`]; its own panel is inside it).
    #[uniffi::constructor]
    pub fn greenhouse(
        view: u64,
        width: u32,
        height: u32,
        scale: f32,
        options: String,
    ) -> Result<Arc<Self>, CandelabraError> {
        host(view, (width, height, scale), &options, None, |app| {
            app.add_plugins(eulumdat_bevy::greenhouse::GreenhousePlugin::default());
        })
    }

    /// The 3D scene viewer follows its panel (the settings) and the app (its
    /// luminaire). Call a few times a second, on the view's thread.
    pub fn scene3d_follow(&self, panel: Arc<crate::screens::ScreenSession>) {
        use eulumdat_app::screens::scene3d::Scene3dPanel;
        let settings = panel
            .read(|m: &Scene3dPanel| m.settings.to_json())
            .unwrap_or_default();
        let app = crate::screens::app();
        let luminaire = app.luminaire();
        let rev = app.read(|s| s.luminaire_rev);
        let mut follow = self.scene3d.lock().unwrap();
        self.with(|h| {
            let world = h.app.world_mut();
            if !settings.is_empty() && follow.settings != settings {
                eulumdat_bevy::viewer::host::set_settings_json(world, &settings);
                follow.settings = settings;
            }
            if follow.luminaire != Some(rev) {
                if let Some(l) = &luminaire {
                    eulumdat_bevy::viewer::host::set_luminaire(world, (*l.ldt).clone());
                }
                follow.luminaire = Some(rev);
            }
        });
    }

    /// One display refresh: run the app once (update, render, present).
    pub fn frame(&self) {
        self.with(HostedApp::frame);
    }

    /// The view's new size in pixels.
    pub fn resize(&self, width: u32, height: u32, scale: f32) {
        self.with(|h| h.resize(width, height, scale));
    }

    /// A drag starts: `button` 0 = orbit (one finger), 1 = pan (two).
    pub fn drag_begin(&self, button: u8) {
        self.with(|h| h.button(button, true));
    }

    /// The drag moved by `dx`, `dy` points.
    pub fn drag(&self, dx: f32, dy: f32) {
        self.with(|h| h.motion(dx, dy));
    }

    /// The drag ended.
    pub fn drag_end(&self, button: u8) {
        self.with(|h| h.button(button, false));
    }

    /// Pinch / scroll: `amount` > 0 moves closer (in wheel lines).
    pub fn zoom(&self, amount: f32) {
        self.with(|h| h.wheel(amount));
    }

    /// The pointer is at (x, y) points from the top left (bevy_ui's buttons
    /// and sliders follow it).
    pub fn pointer(&self, x: f32, y: f32) {
        self.with(|h| h.pointer(x, y));
    }

    /// A key went down or up: `code` as the web names it (`KeyW`, `Space`,
    /// `ArrowUp`, `Digit1`, `BracketLeft`, `Minus`, `Equal` …).
    pub fn key(&self, code: String, pressed: bool) {
        self.with(|h| h.key(&code, pressed));
    }

    /// The TM-25 viewer and its panel ([`tm25_panel`]) follow each other:
    /// the panel's settings into the viewer, what the viewer read (the file,
    /// how far, its numbers and files) into the panel. Call a few times a
    /// second, on the view's thread.
    pub fn tm25_follow(&self, panel: Arc<crate::screens::ScreenSession>) {
        use eulumdat_app::screens::tm25::{Tm25Panel, ViewerState};
        let settings = panel.read(|m: &Tm25Panel| m.settings.clone());
        let mut follow = self.tm25.lock().unwrap();
        let state = self.with(|h| {
            let world = h.app.world_mut();
            if let Some(json) = settings.and_then(|s| serde_json::to_value(s).ok()) {
                if follow.sent.as_ref() != Some(&json) {
                    if let Ok(s) = serde_json::from_value(json.clone()) {
                        eulumdat_bevy::tm25::set_settings(world, s);
                    }
                    follow.sent = Some(json);
                }
            }
            eulumdat_bevy::tm25::host_state(world, follow.seen)
        });
        let Some(state) = state else {
            return;
        };
        follow.seen = state.seen;
        drop(follow);
        let said = ViewerState {
            file: state.file,
            busy: state.busy,
            progress: state.progress,
            error: state.error,
            status: state.status,
            exports: state.exports,
            luminance: state.luminance,
            camera_view: state.camera_view,
        };
        // (the panel's renderer is told only when something shows)
        panel.update(|m: &mut Tm25Panel| {
            m.take_viewer(said);
        });
    }

    /// A file only the TM-25 viewer has: `kind` = `lighttools` (the rays
    /// kept, as a LightTools `.ray`), `lighttools_sampled` (a wavelength
    /// drawn per ray) or `gonio` (the rays kept as a TM-25 file: the
    /// goniometer's source, [`crate::screens::app_hand_rays_to_goniometer`]).
    /// Empty when there is none.
    pub fn tm25_file(&self, kind: String) -> Vec<u8> {
        self.with(|h| eulumdat_bevy::tm25::host_file(h.app.world(), &kind))
            .flatten()
            .unwrap_or_default()
    }

    /// Save the next frame as a PNG at `path` (written a few frames later).
    pub fn screenshot(&self, path: String) {
        self.with(|h| h.screenshot(path));
    }

    /// Frames run and the last one's time.
    pub fn status_line(&self) -> String {
        self.with(|h| {
            format!(
                "{} frames · last update {:.1} ms",
                h.frames, h.last_frame_ms
            )
        })
        .unwrap_or_default()
    }

    /// End the app (before the view goes away).
    pub fn close(&self) {
        if std::thread::current().id() == self.thread {
            let t = Instant::now();
            let app = APPS.with(|apps| apps.borrow_mut().remove(&self.id));
            drop(app);
            eprintln!(
                "bevy view closed in {:.0} ms",
                t.elapsed().as_secs_f64() * 1000.0
            );
        }
    }
}

/// Bevy 0.19 turns on occlusion culling without asking whether the GPU can
/// read and write `R32Float` storage textures, which its depth pyramid
/// needs; Apple3 GPUs (A9, A10, the A10X iPad Pro) cannot: the pipeline
/// fails validation, Bevy's error handler stops rendering, the view stays
/// black. Such a GPU gets at most 11 storage textures per stage, below the
/// 12 Bevy requires for culling: it then preprocesses without culling.
fn without_culling_limits() -> Option<wgpu::Limits> {
    static LIMITS: std::sync::OnceLock<Option<wgpu::Limits>> = std::sync::OnceLock::new();
    LIMITS
        .get_or_init(|| {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = wgpu::Backends::METAL;
            let instance = wgpu::Instance::new(desc);
            let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
            let read_write = adapter
                .get_texture_format_features(wgpu::TextureFormat::R32Float)
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::STORAGE_READ_WRITE);
            if read_write {
                return None;
            }
            let mut limits = adapter.limits();
            limits.max_storage_textures_per_shader_stage =
                limits.max_storage_textures_per_shader_stage.min(11);
            Some(limits)
        })
        .clone()
}

/// The scenes of the Skyglow demo whose files are in `assets` (the urban
/// street needs none).
#[uniffi::export]
pub fn skyglow_scenes(assets: String) -> Vec<String> {
    use eulumdat_app::screens::skyglow::{scene_files, SCENES};
    let folder = std::path::Path::new(&assets);
    SCENES
        .iter()
        .filter(|s| scene_files(s).iter().all(|f| folder.join(f).is_file()))
        .map(|s| s.to_string())
        .collect()
}

/// The 3D scene viewer's panel (`scene3d-panel`) in the state of `link`
/// (`scene3d=road` …).
#[uniffi::export]
pub fn scene3d_panel(
    env: String,
    link: String,
) -> Result<Arc<crate::screens::ScreenSession>, CandelabraError> {
    use eulumdat_app::screens::scene3d::Scene3dPanel;
    use eulumdat_app::ui::Screen;
    let env = crate::screens::env_from_json(&env)?;
    let model = Scene3dPanel::open(&env, &eulumdat_app::links::pairs(&link));
    Ok(crate::screens::ScreenSession::with_model(env, model))
}

/// The Skyglow demo's panel (`skyglow-panel`) in the state of `link`
/// (`scene=…`, `credits=1`), offering the scenes whose files are in
/// `assets`. `env` as for [`crate::screens::ScreenSession::set_env`].
#[uniffi::export]
pub fn skyglow_panel(
    env: String,
    link: String,
    assets: String,
) -> Result<Arc<crate::screens::ScreenSession>, CandelabraError> {
    use eulumdat_app::screens::skyglow::SkyglowPanel;
    use eulumdat_app::ui::Screen;
    let env = crate::screens::env_from_json(&env)?;
    let mut model = SkyglowPanel::open(&env, &eulumdat_app::links::pairs(&link));
    model.available = skyglow_scenes(assets);
    if !model.available.contains(&model.scene) {
        model.scene = "urban".into();
    }
    Ok(crate::screens::ScreenSession::with_model(env, model))
}

/// The TM-25 viewer's panel (`tm25-panel`): bind it to the view with
/// [`BevyView::tm25_follow`]. `env` as for
/// [`crate::screens::ScreenSession::set_env`].
#[uniffi::export]
pub fn tm25_panel(env: String) -> Result<Arc<crate::screens::ScreenSession>, CandelabraError> {
    use eulumdat_app::screens::tm25::Tm25Panel;
    let env = crate::screens::env_from_json(&env)?;
    Ok(crate::screens::ScreenSession::with_model(
        env,
        Tm25Panel::default(),
    ))
}

/// The TM-25 viewer's sample ray file written where it can be opened by
/// its path; the path (empty when it could not be written).
#[uniffi::export]
pub fn tm25_sample_path() -> String {
    eulumdat_app::screens::tm25::sample_file()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}
