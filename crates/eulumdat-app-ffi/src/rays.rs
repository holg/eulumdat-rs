//! The TM-25 rays natively, without Bevy: the Light scene's engine
//! (`eulumdat_rt::rays`) draws them into a layer the app's view owns (a
//! `CAMetalLayer` on Apple, an `ANativeWindow` on Android), the shared panel
//! (`tm25-panel`, [`Tm25Panel::beside_a_view`]) beside it. The panel reads
//! the ray file; the view follows its rays, settings and irradiance plane
//! and tells it where the camera looks from (its luminance map).
//!
//! As the globe: [`RaySession::attach`] with the layer, then
//! [`RaySession::frame`] once per display refresh (it draws only when
//! something changed), input as orbit / pan / zoom, [`RaySession::detach`]
//! before the layer goes away.
//!
//! Locks: a frame reads the panel, then takes the view's state (and draws),
//! then tells the panel the camera's direction; never two at once.

use std::sync::{Arc, Mutex, Weak};

use eulumdat_app::screens::tm25::{Tm25Panel, Tm25View};
use eulumdat_rt::rays::{RayCamera, RayView};
use eulumdat_tm25::viewer::{IrradianceGrid, LoadedRays};

use crate::screens::ScreenSession;
use crate::CandelabraError;

/// Samples per pixel: four on Apple's GPUs, one on Android (its GPUs vary,
/// the emulator draws with software GL).
#[cfg(target_os = "android")]
const MSAA: u32 = 1;
#[cfg(not(target_os = "android"))]
const MSAA: u32 = 4;

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

/// What the panel has for the view.
#[derive(Default)]
struct Shown {
    rays: Option<Arc<LoadedRays>>,
    settings: Tm25View,
    plane: Option<Arc<IrradianceGrid>>,
}

struct State {
    gpu: Option<Gpu>,
    view: Option<RayView>,
    camera: RayCamera,
    /// The layer's size in pixels.
    size: (u32, u32),
    /// The rays the camera was put home for, the panel's reset count seen.
    homed: Option<usize>,
    reset_seen: u32,
    /// The camera's direction the panel has.
    told: Option<[f32; 3]>,
    /// A picture is due.
    dirty: bool,
    /// Pictures drawn (scripted runs tell by it that the rays were drawn).
    pictures: u64,
}

/// The TM-25 rays drawn in the app's view, beside the shared panel.
#[derive(uniffi::Object)]
pub struct RaySession {
    state: Mutex<State>,
    panel: Mutex<Option<Weak<ScreenSession>>>,
}

impl RaySession {
    fn bound_panel(&self) -> Option<Arc<ScreenSession>> {
        self.panel.lock().unwrap().as_ref().and_then(Weak::upgrade)
    }
}

#[uniffi::export]
impl RaySession {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                gpu: None,
                view: None,
                camera: RayCamera::default(),
                size: (1, 1),
                homed: None,
                reset_seen: 0,
                told: None,
                dirty: true,
                pictures: 0,
            }),
            panel: Mutex::new(None),
        })
    }

    /// The panel bound to this view (`tm25-panel` with a view beside it:
    /// the display settings offered, the luminance map seen from the
    /// view's camera). `env` as for [`ScreenSession::set_env`].
    pub fn panel(self: Arc<Self>, env: String) -> Result<Arc<ScreenSession>, CandelabraError> {
        let env = crate::screens::env_from_json(&env)?;
        let session = ScreenSession::with_model(env, Tm25Panel::beside_a_view());
        *self.panel.lock().unwrap() = Some(Arc::downgrade(&session));
        Ok(session)
    }

    /// Draw into the app's view: on Apple the `CAMetalLayer` at `layer` (its
    /// pointer), on Android the `ANativeWindow` (`NativeSurface.windowOf`);
    /// `width` × `height` pixels. Gives the GPU's name.
    pub fn attach(
        &self,
        layer: u64,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<String, CandelabraError> {
        let gpu_err = |m: String| CandelabraError::Internal { message: m };
        // SAFETY: the app hands a live layer / window and keeps it until detach
        let crate::view::ViewGpu {
            surface,
            adapter,
            device,
            queue,
        } = unsafe { crate::view::open(layer, "candelabra tm25 rays") }.map_err(gpu_err)?;
        device.on_uncaptured_error(Arc::new(|e: wgpu::Error| {
            crate::note(&format!("tm25 rays GPU error: {e}"));
        }));
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let side = device.limits().max_texture_dimension_2d;
        let (width, height) = (width.clamp(1, side), height.clamp(1, side));
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let name = adapter.get_info().name;
        let _ = scale;
        let mut s = self.state.lock().unwrap();
        s.size = (width, height);
        // (what was made on another device does not draw here)
        s.view = None;
        s.gpu = Some(Gpu {
            surface,
            device,
            queue,
            config,
        });
        s.dirty = true;
        Ok(name)
    }

    /// The layer's new size in pixels.
    pub fn resize(&self, width: u32, height: u32, scale: f32) {
        let _ = scale;
        let mut s = self.state.lock().unwrap();
        let side = s
            .gpu
            .as_ref()
            .map_or(16384, |g| g.device.limits().max_texture_dimension_2d);
        let (width, height) = (width.clamp(1, side), height.clamp(1, side));
        s.size = (width, height);
        if let Some(g) = s.gpu.as_mut() {
            g.config.width = width;
            g.config.height = height;
            g.surface.configure(&g.device, &g.config);
        }
        s.dirty = true;
    }

    /// One display refresh: the panel followed, a picture drawn when
    /// something changed (the rays, the settings, the camera, the size).
    /// Whether a picture is still due (the layer was not ready).
    pub fn frame(&self) -> bool {
        let panel = self.bound_panel();
        let shown = panel
            .as_ref()
            .and_then(|p| {
                p.read(|m: &Tm25Panel| Shown {
                    rays: m.rays.as_ref().map(|r| r.0.clone()),
                    settings: m.settings.clone(),
                    plane: m.plane.clone(),
                })
            })
            .unwrap_or_default();
        let (tell, due) = {
            let mut s = self.state.lock().unwrap();
            // the camera home for new rays, or when the panel asks
            let id = shown.rays.as_ref().map(|r| Arc::as_ptr(r) as usize);
            if id != s.homed || shown.settings.reset_camera != s.reset_seen {
                if let Some(l) = &shown.rays {
                    s.camera = RayCamera::home(l);
                }
                s.homed = id;
                s.reset_seen = shown.settings.reset_camera;
                s.dirty = true;
            }
            let State {
                gpu,
                view,
                camera,
                size,
                dirty,
                pictures,
                ..
            } = &mut *s;
            if let Some(g) = gpu.as_mut() {
                let view =
                    view.get_or_insert_with(|| RayView::new(&g.device, g.config.format, MSAA));
                if view.show(
                    &g.device,
                    &g.queue,
                    shown.rays.as_ref(),
                    &shown.settings,
                    shown.plane.as_ref(),
                ) {
                    *dirty = true;
                }
                if *dirty {
                    match g.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(t)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                            let target = t.texture.create_view(&Default::default());
                            view.render(&g.device, &g.queue, &target, [size.0, size.1], camera);
                            g.queue.present(t);
                            *dirty = false;
                            *pictures += 1;
                        }
                        wgpu::CurrentSurfaceTexture::Outdated
                        | wgpu::CurrentSurfaceTexture::Lost => {
                            g.surface.configure(&g.device, &g.config);
                        }
                        _ => {}
                    }
                }
            }
            // the camera's direction for the panel's luminance map
            let tell = if shown.settings.show_camera_view {
                let v = s.camera.towards_tm25();
                let moved = s.told.is_none_or(|d| {
                    d[0] * v[0] + d[1] * v[1] + d[2] * v[2] < 0.5f32.to_radians().cos()
                });
                if moved {
                    s.told = Some(v);
                }
                moved.then_some(v)
            } else {
                None
            };
            (tell, s.dirty)
        };
        if let (Some(v), Some(p)) = (tell, panel) {
            p.update::<Tm25Panel>(|m| {
                m.set_camera_dir(v);
            });
        }
        due
    }

    /// A drag by (dx, dy) points turns the camera.
    pub fn orbit(&self, dx: f32, dy: f32) {
        let mut s = self.state.lock().unwrap();
        s.camera.orbit(dx, dy);
        s.dirty = true;
    }

    /// A drag by (dx, dy) points moves the camera (two fingers, a right
    /// drag).
    pub fn pan(&self, dx: f32, dy: f32) {
        let mut s = self.state.lock().unwrap();
        s.camera.pan(dx, dy);
        s.dirty = true;
    }

    /// Multiplies the camera's distance (< 1: closer).
    pub fn zoom(&self, factor: f32) {
        let mut s = self.state.lock().unwrap();
        s.camera.zoom(factor);
        s.dirty = true;
    }

    /// Pictures drawn so far.
    pub fn pictures(&self) -> u64 {
        self.state.lock().unwrap().pictures
    }

    /// Stop drawing (before the layer goes away).
    pub fn detach(&self) {
        let mut s = self.state.lock().unwrap();
        s.view = None;
        s.gpu = None;
    }
}
