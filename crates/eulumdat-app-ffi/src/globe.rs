//! The globe natively (geodb-rs through `candelabra-globe`): drawn on Metal
//! into a `CAMetalLayer` the app's view owns, the shared panel
//! (`globe-panel`) beside it.
//!
//! As the Light scene: [`GlobeSession::attach`] with the layer, then
//! [`GlobeSession::frame`] once per display refresh, input as drags,
//! zooms and taps, [`GlobeSession::detach`] before the layer goes away.
//! The database is decoded and the earth baked on a thread when the session
//! is made; the globe shows once that is done.
//!
//! The panel's flights are answered here; "Use this place" and "Close"
//! reach the app as the panel's intents (`globe_use` with the place,
//! `globe_cancel`): the app goes back to the tool that asked.
//!
//! Locks: the panel's hook runs while the panel is locked and takes only
//! the globe's state; a frame reads the panel, then takes the state, then
//! writes the host's fields back into the panel, never two at once.

use std::sync::{mpsc, Arc, Mutex, Weak};
use std::time::Instant;

use candelabra_globe::{EarthTexture, Globe, Host};
use eulumdat_app::screens::globe::{intent, GlobePanel};
use eulumdat_app::ui::Effect;

use crate::screens::ScreenSession;
use crate::CandelabraError;

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

struct State {
    host: Host,
    gpu: Option<Gpu>,
    worker: Option<mpsc::Receiver<Arc<EarthTexture>>>,
    earth: Option<Arc<EarthTexture>>,
    /// The layer's size in pixels and its pixels per point.
    size: (u32, u32, f32),
    last: Option<Instant>,
    /// The picture must be drawn again (attached, resized).
    dirty: bool,
}

/// A city's name at its place on the picture (points from the top left).
#[derive(Debug, Clone, uniffi::Record)]
pub struct GlobeLabel {
    pub text: String,
    pub x: f32,
    pub y: f32,
}

/// The globe: geodb-rs's renderer, its camera, the places of its database.
#[derive(uniffi::Object)]
pub struct GlobeSession {
    state: Mutex<State>,
    panel: Mutex<Option<Weak<ScreenSession>>>,
}

impl GlobeSession {
    fn bound_panel(&self) -> Option<Arc<ScreenSession>> {
        self.panel.lock().unwrap().as_ref().and_then(Weak::upgrade)
    }
}

#[uniffi::export]
impl GlobeSession {
    /// A globe; its data is made ready on a thread from here on.
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        let (send, worker) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(candelabra_globe::prepare());
        });
        Arc::new(Self {
            state: Mutex::new(State {
                host: Host::default(),
                gpu: None,
                worker: Some(worker),
                earth: None,
                size: (1, 1, 1.0),
                last: None,
                dirty: true,
            }),
            panel: Mutex::new(None),
        })
    }

    /// The globe's panel: the shared screen `globe-panel` bound to this
    /// globe. `asking`: the name of the tool that asked for a place (the
    /// panel then picks one). `env` as for [`ScreenSession::set_env`].
    pub fn panel(
        self: Arc<Self>,
        env: String,
        asking: Option<String>,
        link: String,
    ) -> Result<Arc<ScreenSession>, CandelabraError> {
        let env = crate::screens::env_from_json(&env)?;
        // opened like every screen: the kept layers, the link's place and map
        let mut model = <GlobePanel as eulumdat_app::ui::Screen>::open(
            &env,
            &crate::screens::link_pairs(&link),
        );
        model.asking = asking;
        let session = ScreenSession::with_model(env, model);
        // flights are answered here (the panel is locked: only the
        // globe's state is taken)
        let globe = Arc::downgrade(&self);
        session.set_effect_hook(Box::new(move |effect| match effect {
            Effect::Intent { name, arg } if name == intent::FLY => {
                if let Some(globe) = globe.upgrade() {
                    globe.state.lock().unwrap().host.intent(name, arg);
                }
                true
            }
            _ => false,
        }));
        *self.panel.lock().unwrap() = Some(Arc::downgrade(&session));
        Ok(session)
    }

    /// Draw into the `CAMetalLayer` at `layer` (its pointer), `width` ×
    /// `height` pixels at `scale` pixels per point. Gives the GPU's name.
    pub fn attach(
        &self,
        layer: u64,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<String, CandelabraError> {
        let gpu_err = |m: String| CandelabraError::Internal { message: m };
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::METAL;
        let instance = wgpu::Instance::new(desc);
        // SAFETY: the app hands a live CAMetalLayer and keeps it until detach
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(
                layer as usize as *mut std::ffi::c_void,
            ))
        }
        .map_err(|e| gpu_err(e.to_string()))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| gpu_err(e.to_string()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("candelabra globe"),
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| gpu_err(e.to_string()))?;
        device.on_uncaptured_error(Arc::new(|e: wgpu::Error| {
            eprintln!("globe GPU error: {e}");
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
        let mut s = self.state.lock().unwrap();
        s.size = (width, height, scale.max(0.5));
        // a globe made on another device does not draw here
        s.host.globe = None;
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
        let mut s = self.state.lock().unwrap();
        // (held to the GPU's largest texture: a layout that ran away asked
        // for billions of pixels)
        let side = s
            .gpu
            .as_ref()
            .map_or(16384, |g| g.device.limits().max_texture_dimension_2d);
        let (width, height) = (width.clamp(1, side), height.clamp(1, side));
        s.size = (width, height, scale.max(0.5));
        if let Some(g) = s.gpu.as_mut() {
            g.config.width = width;
            g.config.height = height;
            g.surface.configure(&g.device, &g.config);
        }
        s.dirty = true;
    }

    /// One display refresh: the panel followed, the camera advanced, the
    /// globe drawn when it changed. Whether more frames are wanted (the
    /// camera glides, the data is still being made).
    pub fn frame(&self, dt: f32) -> bool {
        let panel = self.bound_panel();
        let mut model = panel
            .as_ref()
            .and_then(|p| p.read(|m: &GlobePanel| m.clone()))
            .unwrap_or_default();
        let before = model.clone();
        let busy = {
            let mut s = self.state.lock().unwrap();
            if s.earth.is_none() {
                if let Some(earth) = s.worker.as_ref().and_then(|w| w.try_recv().ok()) {
                    s.earth = Some(earth);
                    s.worker = None;
                }
            }
            let (w, h, scale) = s.size;
            if let (None, Some(earth), Some(g)) = (&s.host.globe, &s.earth, &s.gpu) {
                let globe = Globe::new(
                    &g.device,
                    &g.queue,
                    g.config.format,
                    earth.clone(),
                    (w, h),
                    scale,
                );
                s.host.globe = Some(globe);
                s.dirty = true;
            }
            s.host.follow(&mut model);
            let now = Instant::now();
            let dt = s
                .last
                .map_or(f64::from(dt), |t| now.duration_since(t).as_secs_f64());
            s.last = Some(now);
            let State {
                host, gpu, dirty, ..
            } = &mut *s;
            let mut busy = true;
            if let (Some(globe), Some(g)) = (host.globe.as_mut(), gpu.as_mut()) {
                globe.resize(w, h, scale);
                globe.update(dt.min(0.1));
                if *dirty || globe.changed() {
                    match g.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(t)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                            let view = t.texture.create_view(&Default::default());
                            globe.render(&view);
                            g.queue.present(t);
                            *dirty = false;
                        }
                        wgpu::CurrentSurfaceTexture::Outdated
                        | wgpu::CurrentSurfaceTexture::Lost => {
                            g.surface.configure(&g.device, &g.config);
                        }
                        _ => {}
                    }
                }
                busy = globe.busy() || globe.changed() || globe.loading_tiles();
            }
            s.host.publish(&mut model);
            busy
        };
        // the host's fields back into the panel (what the user typed
        // meanwhile stays)
        if model != before {
            if let Some(p) = panel {
                let new_list = model.around != before.around;
                let found = (model.found != before.found).then_some(model.found);
                p.update::<GlobePanel>(|m| {
                    if new_list {
                        m.around = model.around;
                        m.chosen = None;
                    }
                    if let Some(found) = found {
                        m.found = found;
                    }
                    m.centre = model.centre;
                    m.ready = model.ready;
                });
            }
        }
        busy
    }

    /// A drag by (dx, dy) points.
    pub fn drag(&self, dx: f32, dy: f32) {
        if let Some(g) = self.state.lock().unwrap().host.globe.as_mut() {
            g.drag(f64::from(dx), f64::from(dy));
        }
    }

    /// Multiplies the altitude (< 1 zooms in).
    pub fn zoom(&self, factor: f32) {
        if let Some(g) = self.state.lock().unwrap().host.globe.as_mut() {
            g.zoom(f64::from(factor));
        }
    }

    /// A tap at (x, y) points from the top left; `twice`: a double tap
    /// (zooms in a step).
    pub fn tap(&self, x: f32, y: f32, twice: bool) {
        if let Some(g) = self.state.lock().unwrap().host.globe.as_mut() {
            g.tap(f64::from(x), f64::from(y), twice);
        }
    }

    /// The leading cities' names and where they are on the picture.
    pub fn labels(&self) -> Vec<GlobeLabel> {
        self.state
            .lock()
            .unwrap()
            .host
            .globe
            .as_ref()
            .map(|g| {
                g.labels()
                    .into_iter()
                    .map(|(text, x, y)| GlobeLabel { text, x, y })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Stop drawing (before the layer goes away).
    pub fn detach(&self) {
        let mut s = self.state.lock().unwrap();
        s.host.globe = None;
        s.gpu = None;
    }
}
