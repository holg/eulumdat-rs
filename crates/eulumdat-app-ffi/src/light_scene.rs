//! The Light scene natively: the same viewer (`eulumdat_scene::viewer`) and
//! path tracer (`eulumdat_rt::lightscene`) as the web, drawing on Metal into
//! a `CAMetalLayer` the app's view owns (spike S2).
//!
//! The app calls [`LightSceneSession::attach`] with the layer's pointer and
//! its size in pixels, then [`LightSceneSession::frame`] once per display
//! refresh (CADisplayLink), and [`LightSceneSession::detach`] before the
//! layer goes away. When a frame reports `lost`, the app attaches again.
//!
//! Two locks: the viewer (camera, settings; held only to read a frame's
//! input and to store its results) and the GPU (held by a frame for its
//! whole time). So a touch that turns the camera never waits for the GPU,
//! and `frame` may run on a render thread of its own. Lock order: GPU
//! before viewer.
//!
//! The scene's controls are the shared screen `light-scene-panel`
//! ([`LightSceneSession::panel`]): the app's renderer draws it, what the
//! user sets there reaches the viewer, and the viewer's status shows in
//! it. Lock order with the panel: the panel's session before the viewer,
//! and never a frame's locks while the panel is told.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use eulumdat_app::screens::light_scene::{intent, planned, LightScenePanel, PlanInfo};
use eulumdat_app::ui::{Effect, Session};
use eulumdat_rt::lightscene::SceneRenderer;
use eulumdat_scene::scene::{SceneKind, ScenePlan};
use eulumdat_scene::sync::{Status, SyncSettings};
use eulumdat_scene::viewer::{Settings, Viewer};

use crate::screens::ScreenSession;
use crate::CandelabraError;

/// How often the panel hears of the viewer's status.
const STATUS_EVERY: Duration = Duration::from_millis(300);

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: SceneRenderer,
    /// `ies_version` of the table on the GPU.
    ies_uploaded: Option<u64>,
}

struct ViewState {
    viewer: Viewer,
    /// The panel's settings (the same keys as the web's links).
    sync: SyncSettings,
    adapter_name: Option<String>,
    /// The view in points and its pixels per point (as the web's CSS size
    /// and device pixel ratio).
    points: (f32, f32, f32),
}

/// What a frame did.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FrameStatus {
    /// A picture was drawn and shown.
    pub presented: bool,
    /// Samples per pixel so far.
    pub samples: u32,
    /// The picture has all its samples (the app may stop asking for frames).
    pub converged: bool,
    /// The GPU device was lost: detach and attach again.
    pub lost: bool,
}

impl FrameStatus {
    fn idle(samples: u32, lost: bool) -> Self {
        Self {
            presented: false,
            samples,
            converged: false,
            lost,
        }
    }
}

/// The Light scene: a luminaire in one of the scenes, path traced.
#[derive(uniffi::Object)]
pub struct LightSceneSession {
    view: Mutex<ViewState>,
    gpu: Mutex<Option<Gpu>>,
    lost: Arc<AtomicBool>,
    /// The control panel bound to this viewer, and when it last heard of
    /// the status.
    panel: Mutex<Option<Weak<ScreenSession>>>,
    status_sent: Mutex<Option<Instant>>,
    /// The scene's document id (saving it again replaces it).
    doc_id: String,
    /// The app's luminaire the viewer has (its document's address).
    luminaire_of: Mutex<usize>,
}

impl LightSceneSession {
    /// Change the settings and hand them to the viewer; gives them when
    /// they changed.
    fn apply_quietly(
        &self,
        change: impl FnOnce(&mut SyncSettings) -> bool,
    ) -> Option<SyncSettings> {
        let mut v = self.view.lock().unwrap();
        let mut sync = v.sync.clone();
        if !change(&mut sync) {
            return None;
        }
        v.viewer.apply_sync(&sync);
        v.sync = sync.clone();
        Some(sync)
    }

    /// As `apply_quietly`, and the panel shows the new settings.
    fn apply(&self, change: impl FnOnce(&mut SyncSettings) -> bool) -> bool {
        let Some(sync) = self.apply_quietly(change) else {
            return false;
        };
        if let Some(panel) = self.bound_panel() {
            panel.update::<LightScenePanel>(|m| m.s = sync);
        }
        true
    }

    fn bound_panel(&self) -> Option<Arc<ScreenSession>> {
        self.panel.lock().unwrap().as_ref().and_then(Weak::upgrade)
    }

    /// The viewer's status for the panel, a few times a second.
    fn tell_panel(&self, status: Status) {
        let Some(panel) = self.bound_panel() else {
            return;
        };
        {
            let mut sent = self.status_sent.lock().unwrap();
            if sent.is_some_and(|t| t.elapsed() < STATUS_EVERY) {
                return;
            }
            *sent = Some(Instant::now());
        }
        panel.update::<LightScenePanel>(|m| m.status = status);
    }

    /// Keep the scene in the app's project in use (a new project in the
    /// Demo); saving again replaces it.
    fn save_scene(&self) {
        use eulumdat_app::project::{ItemKind, ProjectItem};
        let Some(panel) = self.bound_panel() else {
            return;
        };
        let name = panel
            .read::<LightScenePanel, _>(|m| m.scene_name.clone())
            .unwrap_or_default();
        let app = crate::screens::app();
        let doc = {
            let v = self.view.lock().unwrap();
            let name = if name.trim().is_empty() {
                v.viewer.status().name
            } else {
                name.trim().to_string()
            };
            v.viewer.scene_doc(
                &v.sync,
                &self.doc_id,
                &name,
                app.luminaire().map(|l| l.name),
            )
        };
        let Ok(json) = serde_json::to_string(&doc) else {
            return;
        };
        let name = doc.name.clone();
        let item = ProjectItem::new(
            &name,
            json,
            ItemKind::Scene,
            eulumdat_app::library::LibrarySource::LocalFile,
            eulumdat_app::projects::now(),
        );
        app.update(|s| s.projects.put(item));
        let project = app.read(|s| {
            s.projects
                .current()
                .map(|p| p.name.clone())
                .unwrap_or_default()
        });
        panel.update::<LightScenePanel>(|m| {
            m.scene_name = name;
            m.scene_saved = true;
            m.project_name = project;
        });
    }

    /// Start the picture and the measurement anew.
    fn restart(&self) {
        let mut v = self.view.lock().unwrap();
        v.viewer.reset_token += 1;
        v.viewer.probe_reset_token += 1;
    }
}

#[uniffi::export]
impl LightSceneSession {
    /// The street scene with the first sample luminaire.
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        let mut viewer = Viewer::new(Settings::default());
        viewer.load_sample(0);
        let mut sync = SyncSettings::for_scene(SceneKind::Street);
        // native shells start on High (the web on Balanced)
        sync.apply_quality("high");
        viewer.apply_sync(&sync);
        Arc::new(Self {
            view: Mutex::new(ViewState {
                viewer,
                sync,
                adapter_name: None,
                points: (1.0, 1.0, 1.0),
            }),
            gpu: Mutex::new(None),
            lost: Arc::new(AtomicBool::new(false)),
            panel: Mutex::new(None),
            status_sent: Mutex::new(None),
            doc_id: format!("{:x}", eulumdat_app::projects::now() as u64),
            luminaire_of: Mutex::new(0),
        })
    }

    /// The scene's control panel: the shared screen `light-scene-panel`
    /// bound to this viewer. What the user sets in it reaches the viewer,
    /// the viewer's status shows in it, and "restart" is answered here.
    /// `env` as for [`ScreenSession::set_env`].
    pub fn panel(self: Arc<Self>, env: String) -> Result<Arc<ScreenSession>, CandelabraError> {
        let env = crate::screens::env_from_json(&env)?;
        let (sync, status) = {
            let v = self.view.lock().unwrap();
            (v.sync.clone(), v.viewer.status())
        };
        let session = ScreenSession::with_model(
            env,
            LightScenePanel {
                s: sync,
                status,
                gpu: true,
                ..Default::default()
            },
        );
        // the panel's settings → the viewer (the panel's session is locked
        // here: only the viewer is touched)
        let scene = Arc::downgrade(&self);
        session.set_after(Box::new(move |s| {
            let (Some(scene), Some(typed)) = (
                scene.upgrade(),
                s.as_any().downcast_ref::<Session<LightScenePanel>>(),
            ) else {
                return;
            };
            let wanted = &typed.model().s;
            scene.apply_quietly(|s| {
                if s == wanted {
                    false
                } else {
                    *s = wanted.clone();
                    true
                }
            });
        }));
        let scene = Arc::downgrade(&self);
        session.set_effect_hook(Box::new(move |effect| match effect {
            Effect::Intent { name, .. } if name == intent::RESTART_TRACER => {
                if let Some(scene) = scene.upgrade() {
                    scene.restart();
                }
                true
            }
            Effect::Intent { name, .. } if name == intent::LOAD_DEMO_SENSORS => {
                eulumdat_app::screens::sensors::add_demo_sensors(&crate::screens::app());
                true
            }
            // (answered after the panel's lock is let go: it reads the panel)
            Effect::Intent { name, .. } if name == intent::SAVE_SCENE => {
                if let Some(scene) = scene.upgrade() {
                    std::thread::spawn(move || scene.save_scene());
                }
                true
            }
            _ => false,
        }));
        *self.panel.lock().unwrap() = Some(Arc::downgrade(&session));
        Ok(session)
    }

    /// Light the scene with the app's luminaire (the one every tool works
    /// on). False when the app has none.
    pub fn use_app_luminaire(&self) -> bool {
        let Some(l) = crate::screens::app().luminaire() else {
            return false;
        };
        // (the same one again: the picture goes on)
        let at = Arc::as_ptr(&l.ldt) as usize;
        let mut of = self.luminaire_of.lock().unwrap();
        if *of != at {
            *of = at;
            let mut view = self.view.lock().unwrap();
            view.viewer.load(&l.name, (*l.ldt).clone(), None);
            // its 3D body (a GLDF variant's model), else none
            let body = l
                .body
                .as_deref()
                .and_then(|b| eulumdat_scene::l3d::mesh_source_from_l3d(b))
                .and_then(|s| eulumdat_scene::mesh::LuminaireMesh::from_source(&s))
                .map(Arc::new);
            view.viewer.set_mesh(body);
        }
        true
    }

    /// A designer's plan (a `ScenePlan` as JSON, what
    /// [`ScreenSession::scene_plan`] gives): the planned scene.
    pub fn set_plan(&self, json: String) -> Result<(), CandelabraError> {
        let plan: ScenePlan =
            serde_json::from_str(&json).map_err(|e| CandelabraError::InvalidInput {
                field: "plan".into(),
                message: e.to_string(),
            })?;
        let plan = Arc::new(plan);
        let (info, name) = (PlanInfo::of(&plan), plan.name.clone());
        self.view
            .lock()
            .unwrap()
            .viewer
            .set_plan(Some(plan.clone()));
        self.apply(|s| {
            *s = planned(s, &plan);
            true
        });
        if let Some(panel) = self.bound_panel() {
            panel.update::<LightScenePanel>(|m| {
                m.plan = Some(info);
                m.scene_name = name;
                m.can_go_back = true;
            });
        }
        Ok(())
    }

    /// Light the scene with an LDT / IES text.
    pub fn load_luminaire(&self, name: String, content: String) -> Result<(), CandelabraError> {
        let ldt = crate::luminaire::parse(&content)?;
        self.view.lock().unwrap().viewer.load(&name, ldt, None);
        Ok(())
    }

    /// Show another scene: "street", "parking", "facade", "office", "greenhouse".
    pub fn set_scene(&self, id: String) -> Result<(), CandelabraError> {
        let kind = match id.as_str() {
            "street" => SceneKind::Street,
            "parking" => SceneKind::Parking,
            "facade" => SceneKind::Facade,
            "office" => SceneKind::Office,
            "greenhouse" => SceneKind::Greenhouse,
            _ => {
                return Err(CandelabraError::InvalidInput {
                    field: "scene".into(),
                    message: id,
                })
            }
        };
        self.apply(|s| {
            *s = s.switched_to(kind);
            true
        });
        Ok(())
    }

    /// Quality: "quick", "balanced" or "high" (with its bounces and samples).
    pub fn set_quality(&self, id: String) {
        self.apply(|s| {
            s.apply_quality(&id);
            true
        });
    }

    /// Settings from a link's keys, as on the web
    /// (`scene=parking&mode=points&height=8&quality=quick`). False when no
    /// key was known.
    pub fn apply_link(&self, query: String) -> bool {
        let pairs: Vec<(String, String)> = query
            .trim_start_matches(['#', '?'])
            .split('&')
            .filter_map(|kv| {
                let (k, v) = kv.split_once('=')?;
                Some((k.to_string(), v.to_string()))
            })
            .collect();
        self.apply(|s| s.apply_query(&pairs))
    }

    /// Draw into the `CAMetalLayer` at `layer` (its pointer), `width` ×
    /// `height` pixels at `scale` pixels per point. Gives the GPU's name.
    ///
    /// The layer must stay alive until [`LightSceneSession::detach`].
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
        // the adapter's own limits: wgpu's defaults ask for 16 inter-stage
        // variables, Apple's iOS GPUs offer 15 (the tracer needs far fewer)
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("candelabra light scene"),
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| gpu_err(e.to_string()))?;
        // wgpu's default handler panics; a GPU error must not take the app down
        device.on_uncaptured_error(Arc::new(|e: wgpu::Error| {
            eprintln!("light scene GPU error: {e}");
        }));
        self.lost.store(false, Ordering::Release);
        let lost = self.lost.clone();
        device.set_device_lost_callback(move |reason, msg| {
            eprintln!("light scene device lost: {reason:?} {msg}");
            lost.store(true, Ordering::Release);
        });
        let caps = surface.get_capabilities(&adapter);
        // an sRGB view: the tracer's linear output is encoded on write
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let renderer = SceneRenderer::new(&device, format);
        let adapter_name = adapter.get_info().name;
        let mut gpu = self.gpu.lock().unwrap();
        {
            let mut v = self.view.lock().unwrap();
            let s = scale.max(0.5);
            v.points = (width as f32 / s, height as f32 / s, s);
            v.viewer.resize(width as f32 / s, height as f32 / s, s);
            v.adapter_name = Some(adapter_name.clone());
        }
        *gpu = Some(Gpu {
            surface,
            device,
            queue,
            config,
            renderer,
            ies_uploaded: None,
        });
        Ok(adapter_name)
    }

    /// The layer's new size in pixels.
    pub fn resize(&self, width: u32, height: u32, scale: f32) {
        let mut gpu = self.gpu.lock().unwrap();
        {
            let s = scale.max(0.5);
            let mut v = self.view.lock().unwrap();
            v.points = (width as f32 / s, height as f32 / s, s);
            v.viewer.resize(width as f32 / s, height as f32 / s, s);
        }
        if let Some(g) = gpu.as_mut() {
            g.config.width = width.max(1);
            g.config.height = height.max(1);
            g.surface.configure(&g.device, &g.config);
        }
    }

    /// One display refresh: advance, trace a pass, show it.
    pub fn frame(&self, dt: f32) -> FrameStatus {
        let mut gpu = self.gpu.lock().unwrap();
        let lost = self.lost.load(Ordering::Acquire);
        let Some(g) = gpu.as_mut() else {
            return FrameStatus::idle(0, lost);
        };
        if lost {
            return FrameStatus::idle(g.renderer.samples(), true);
        }
        // may wait for a free drawable: the viewer is not locked meanwhile
        let texture = match g.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                g.surface.configure(&g.device, &g.config);
                return FrameStatus::idle(g.renderer.samples(), false);
            }
            _ => return FrameStatus::idle(g.renderer.samples(), false),
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        // the viewer is locked only to read the frame and to store its
        // results, never while the GPU works (on an A10X one pass of High
        // takes a second: a touch or the UI's next call must not wait that)
        let (input, table) = {
            let mut v = self.view.lock().unwrap();
            // as the web: slow frames lower the traced resolution, and the
            // traced size follows the quality in effect (Quick while the
            // camera moves) every frame; the surface keeps its pixels, the
            // picture is scaled up when shown
            v.viewer.note_frame_time(dt * 1000.0);
            let (w, h, s) = v.points;
            v.viewer.resize(w, h, s);
            v.viewer.update(dt.min(0.1));
            let input = v.viewer.frame_input();
            // the table goes up only when it changed (another luminaire)
            let table = (g.ies_uploaded != Some(input.ies_version))
                .then(|| v.viewer.ies_table().cloned())
                .flatten();
            (input, table)
        };
        g.renderer
            .render(&g.device, &g.queue, &input, table.as_ref(), &view);
        if table.is_some() {
            g.ies_uploaded = Some(input.ies_version);
        }
        let probes = g.renderer.take_probe_values(&g.device);
        let status = {
            let mut v = self.view.lock().unwrap();
            if let Some(values) = probes {
                v.viewer.probe_values = values;
            }
            v.viewer.samples = g.renderer.samples();
            v.viewer.probe_samples = g.renderer.probe_samples();
            v.viewer.status()
        };
        g.queue.present(texture);
        let done = FrameStatus {
            presented: true,
            samples: status.samples,
            converged: status.samples >= status.max_samples,
            lost: false,
        };
        // the panel is told after the frame's locks are let go
        drop(gpu);
        self.tell_panel(status);
        done
    }

    /// Drag: turn the camera round its target (points).
    pub fn orbit(&self, dx: f32, dy: f32) {
        self.view.lock().unwrap().viewer.orbit(dx, dy);
    }

    /// Two-finger drag / right drag: move the camera (points).
    pub fn pan(&self, dx: f32, dy: f32, view_height: f32) {
        self.view.lock().unwrap().viewer.pan(dx, dy, view_height);
    }

    /// Pinch / scroll: `factor` > 1 moves closer.
    pub fn zoom(&self, factor: f32) {
        self.view.lock().unwrap().viewer.zoom(factor);
    }

    /// A line for the panel: GPU, luminaire, samples.
    pub fn status_line(&self) -> String {
        let v = self.view.lock().unwrap();
        let s = v.viewer.status();
        format!(
            "{} · {} · {:.0} lm · {} · {}/{} samples",
            v.adapter_name.as_deref().unwrap_or("no GPU"),
            s.name,
            s.lumens,
            v.sync.quality,
            s.samples,
            s.max_samples
        )
    }

    /// Stop drawing (before the layer goes away, or after `lost`).
    pub fn detach(&self) {
        *self.gpu.lock().unwrap() = None;
    }
}
