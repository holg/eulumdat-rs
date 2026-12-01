//! The Bevy apps inside the native app's own view (spike S1): the same
//! plugins as the web bundles (here the TM-25 ray viewer), no winit
//! (eulumdat-bevy without its `winit` feature). The
//! app hands over its `UIView` / `NSView` (backed by a `CAMetalLayer`);
//! Bevy renders into it like into a winit window, and the app drives it:
//! one [`BevyView::frame`] per display refresh, touches as mouse messages
//! (the viewers already read mouse input: left drag orbit, right drag pan,
//! wheel zoom).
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

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::input::mouse::{MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::ButtonState;
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{
    ExitCondition, PrimaryWindow, RawHandleWrapper, RawHandleWrapperHolder, WindowResolution,
    WindowWrapper,
};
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

/// Puts the view on the primary window before the renderer starts (it reads
/// the handle once, while its plugin is added), as winit does for a window.
struct HostWindowPlugin(RawHandleWrapper);

impl Plugin for HostWindowPlugin {
    fn build(&self, app: &mut App) {
        let world = app.world_mut();
        let mut q =
            world.query_filtered::<(Entity, &RawHandleWrapperHolder), With<PrimaryWindow>>();
        let Ok((entity, holder)) = q.single(world) else {
            return;
        };
        let holder = holder.clone();
        *holder.0.lock().unwrap() = Some(self.0.clone());
        world.entity_mut(entity).insert(self.0.clone());
    }
}

struct Hosted {
    app: App,
    window: Entity,
    frames: u64,
    last_frame_ms: f64,
}

thread_local! {
    static APPS: RefCell<HashMap<u64, Hosted>> = RefCell::new(HashMap::new());
}
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
/// Bevy's log subscriber is global: only the first app installs it.
static LOG_INSTALLED: AtomicBool = AtomicBool::new(false);

/// A Bevy app drawing into one of the app's views.
#[derive(uniffi::Object)]
pub struct BevyView {
    id: u64,
    thread: ThreadId,
}

impl BevyView {
    fn with<R>(&self, f: impl FnOnce(&mut Hosted) -> R) -> Option<R> {
        if std::thread::current().id() != self.thread {
            eprintln!("BevyView used from another thread than the one that made it");
            return None;
        }
        APPS.with(|apps| apps.borrow_mut().get_mut(&self.id).map(f))
    }

    fn input(&self, f: impl FnOnce(&mut World, Entity)) {
        self.with(|h| f(h.app.world_mut(), h.window));
    }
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
        let opt = |k: &str| options.split(',').any(|o| o.trim() == k);
        let (width, height, scale) = if opt("half") {
            (width / 2, height / 2, scale / 2.0)
        } else {
            (width, height, scale)
        };
        let ptr =
            NonNull::new(view as usize as *mut c_void).ok_or(CandelabraError::InvalidInput {
                field: "view".into(),
                message: "null".into(),
            })?;
        let wrapper = RawHandleWrapper::new(&WindowWrapper::new(HostView(ptr))).map_err(|e| {
            CandelabraError::Internal {
                message: format!("view handle: {e}"),
            }
        })?;
        let mut resolution = WindowResolution::new(width.max(1), height.max(1));
        resolution.set_scale_factor(scale.max(0.5));
        let window = Window {
            resolution,
            present_mode: bevy::window::PresentMode::Fifo,
            ..default()
        };
        let mut plugins = DefaultPlugins
            .build()
            .disable::<TerminalCtrlCHandlerPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
            .set(WindowPlugin {
                primary_window: Some(window),
                exit_condition: ExitCondition::DontExit,
                close_when_requested: false,
                ..default()
            })
            .add_before::<RenderPlugin>(HostWindowPlugin(wrapper));
        let mut wgpu_settings = bevy::render::settings::WgpuSettings::default();
        let mut custom = false;
        if opt("webgpu") {
            wgpu_settings.priority = bevy::render::settings::WgpuSettingsPriority::WebGPU;
            custom = true;
        }
        if let Some(limits) = without_culling_limits() {
            wgpu_settings.constrained_limits = Some(limits);
            custom = true;
        }
        if custom {
            plugins = plugins.set(RenderPlugin {
                render_creation: wgpu_settings.into(),
                ..default()
            });
        }
        if opt("nogpupre") {
            plugins = plugins.set(bevy::pbr::PbrPlugin {
                use_gpu_instance_buffer_builder: false,
                ..default()
            });
        }
        if LOG_INSTALLED.swap(true, Ordering::SeqCst) {
            plugins = plugins.disable::<LogPlugin>();
        } else {
            plugins = plugins.set(LogPlugin {
                filter: "wgpu=warn,naga=warn".into(),
                // iOS logs only to os_log: stderr too, so a console run
                // (devicectl --console, Xcode) shows Bevy's and wgpu's errors
                custom_layer: |_| {
                    #[cfg(target_os = "ios")]
                    {
                        use bevy::log::tracing_subscriber::Layer;
                        Some(
                            bevy::log::tracing_subscriber::fmt::layer()
                                .with_ansi(false)
                                .with_writer(std::io::stderr)
                                .boxed(),
                        )
                    }
                    #[cfg(not(target_os = "ios"))]
                    None
                },
                ..default()
            });
        }
        let mut app = App::new();
        app.add_plugins(plugins)
            .add_plugins(eulumdat_bevy::tm25::Tm25ViewerPlugin)
            .insert_resource(eulumdat_bevy::tm25::Tm25StartFile(Some(path)));
        if opt("msaa0") {
            app.add_systems(Update, msaa_off);
        }
        // the renderer comes up asynchronously
        while app.plugins_state() == PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
        }
        app.finish();
        app.cleanup();
        let window = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<Entity, With<PrimaryWindow>>();
            q.single(world).map_err(|e| CandelabraError::Internal {
                message: format!("no window: {e}"),
            })?
        };
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        APPS.with(|apps| {
            apps.borrow_mut().insert(
                id,
                Hosted {
                    app,
                    window,
                    frames: 0,
                    last_frame_ms: 0.0,
                },
            )
        });
        Ok(Arc::new(Self {
            id,
            thread: std::thread::current().id(),
        }))
    }

    /// One display refresh: run the app once (update, render, present).
    pub fn frame(&self) {
        self.with(|h| {
            let t = Instant::now();
            h.app.update();
            h.frames += 1;
            h.last_frame_ms = t.elapsed().as_secs_f64() * 1000.0;
        });
    }

    /// The view's new size in pixels.
    pub fn resize(&self, width: u32, height: u32, scale: f32) {
        self.input(|world, window| {
            if let Some(mut w) = world.get_mut::<Window>(window) {
                w.resolution.set_scale_factor(scale.max(0.5));
                w.resolution
                    .set_physical_resolution(width.max(1), height.max(1));
            }
        });
    }

    /// A drag starts: `button` 0 = orbit (one finger), 1 = pan (two).
    pub fn drag_begin(&self, button: u8) {
        self.input(|world, window| {
            world.write_message(MouseButtonInput {
                button: mouse_button(button),
                state: ButtonState::Pressed,
                window,
            });
        });
    }

    /// The drag moved by `dx`, `dy` points.
    pub fn drag(&self, dx: f32, dy: f32) {
        self.input(|world, _| {
            world.write_message(MouseMotion {
                delta: Vec2::new(dx, dy),
            });
        });
    }

    /// The drag ended.
    pub fn drag_end(&self, button: u8) {
        self.input(|world, window| {
            world.write_message(MouseButtonInput {
                button: mouse_button(button),
                state: ButtonState::Released,
                window,
            });
        });
    }

    /// Pinch / scroll: `amount` > 0 moves closer (in wheel lines).
    pub fn zoom(&self, amount: f32) {
        self.input(|world, window| {
            world.write_message(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: amount,
                window,
                phase: TouchPhase::Moved,
            });
        });
    }

    /// Save the next frame as a PNG at `path` (written a few frames later).
    pub fn screenshot(&self, path: String) {
        self.with(|h| {
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            h.app
                .world_mut()
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        });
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

fn msaa_off(mut commands: Commands, cameras: Query<Entity, Added<Camera>>) {
    for c in &cameras {
        commands.entity(c).insert(bevy::render::view::Msaa::Off);
    }
}

fn mouse_button(b: u8) -> MouseButton {
    match b {
        0 => MouseButton::Left,
        1 => MouseButton::Right,
        _ => MouseButton::Middle,
    }
}
