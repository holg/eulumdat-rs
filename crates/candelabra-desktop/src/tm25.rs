//! The TM-25 ray viewer in the desktop app: the shared panel (`tm25-panel`)
//! reads the ray file (in pieces, beside the UI), the rays are drawn beside
//! it on egui's own wgpu device by the Light scene's engine
//! (`eulumdat_rt::rays`): in the app's window, and only when something
//! changed (the panel's rays or settings, the camera, the size).
//!
//! A drag turns the camera, a right drag (or shift) moves it, the wheel and
//! a pinch zoom; the panel's "reset camera" brings it home. The camera's
//! direction goes to the panel for its luminance map.

use std::sync::Arc;

use eulumdat_app::screens::tm25::{Tm25Panel, Tm25View};
use eulumdat_app::ui::{Effect, Env, LinkPairs, UiEvent};
use eulumdat_rt::rays::{RayCamera, RayView};

use crate::paint::{Gpu, Painter};
use crate::screen::ScreenUi;

/// The picture's texture: sRGB (the colours are linear).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Width of the panel beside the picture (points): what it starts with,
/// and what it can be dragged to.
const PANEL_WIDTH: f32 = 440.0;
const PANEL_WIDTHS: std::ops::RangeInclusive<f32> = 320.0..=760.0;

struct Target {
    view: wgpu::TextureView,
    size: [u32; 2],
    id: egui::TextureId,
}

/// What the picture shows, taken from the panel.
#[derive(Clone, Default)]
struct Wanted {
    rays: Option<Arc<eulumdat_tm25::viewer::LoadedRays>>,
    settings: Tm25View,
    plane: Option<Arc<eulumdat_tm25::viewer::IrradianceGrid>>,
}

/// The TM-25 tool: its panel, the view and its camera.
pub struct Tm25Tool {
    pub panel: ScreenUi,
    env: Env,
    view: Option<RayView>,
    camera: RayCamera,
    target: Option<Target>,
    /// The picture's size in points and its pixels per point, as laid out.
    size: (f32, f32, f32),
    wanted: Wanted,
    /// The rays the camera was put home for, the panel's reset count seen.
    homed: Option<usize>,
    reset_seen: u32,
    /// The camera's direction the panel has.
    told: Option<[f32; 3]>,
    /// A picture is due.
    dirty: bool,
    /// Where files are written without asking (scripted runs).
    pub save_dir: Option<std::path::PathBuf>,
    /// The panel's effects the app answers (saving a file, another screen,
    /// the report).
    pub pending: Vec<Effect>,
}

impl Tm25Tool {
    pub fn new(env: &Env, link: &LinkPairs) -> Self {
        let mut tool = Self {
            panel: ScreenUi::with_model(env.clone(), Tm25Panel::beside_a_view()),
            env: env.clone(),
            view: None,
            camera: RayCamera::default(),
            target: None,
            size: (800.0, 600.0, 2.0),
            wanted: Wanted::default(),
            homed: None,
            reset_seen: 0,
            told: None,
            dirty: true,
            save_dir: None,
            pending: Vec::new(),
        };
        // a file named in the link (scripted runs: `file=…`, `sample=1`)
        if let Some((_, file)) = link.iter().find(|(k, _)| k == "file") {
            tool.open(std::path::PathBuf::from(file));
        } else if link.iter().any(|(k, _)| k == "sample") {
            tool.panel.send(UiEvent::press("sample"));
        }
        tool
    }

    pub fn set_env(&mut self, env: Env) {
        self.panel.set_env(env.clone());
        self.env = env;
    }

    /// Read this ray file (as if picked in the panel).
    pub fn open(&mut self, path: std::path::PathBuf) {
        let event = crate::screen::file_event("open", &path);
        self.panel.send(event);
    }

    /// The picture with the panel beside it.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        // the panel right (its edge dragged to make it wider), the picture
        // in what is left
        egui::Panel::right("tm25_panel")
            .resizable(true)
            .default_size(PANEL_WIDTH)
            .size_range(PANEL_WIDTHS)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("tm25_panel_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.panel.show(ui));
            });
        let rect = ui.available_rect_before_wrap();
        self.pending.extend(self.panel.take_effects());
        self.follow_panel();
        let ppp = ui.ctx().pixels_per_point();
        let size = (rect.width().max(64.0), rect.height().max(64.0), ppp);
        if size != self.size {
            self.size = size;
            self.dirty = true;
        }
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        match &self.target {
            Some(t) => {
                ui.painter().image(
                    t.id,
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            None => {
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_rgb(13, 15, 20));
            }
        }
        // a drag turns the camera, a right drag (or shift) moves it, the
        // wheel and a pinch zoom
        if response.dragged() {
            let d = response.drag_delta();
            let pan = response.dragged_by(egui::PointerButton::Secondary)
                || ui.input(|i| i.modifiers.shift);
            if pan {
                self.camera.pan(d.x, d.y);
            } else {
                self.camera.orbit(d.x, d.y);
            }
            self.dirty = true;
        }
        if response.hovered() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            if scroll != 0.0 {
                self.camera.zoom(0.998_f32.powf(scroll));
                self.dirty = true;
            }
            if zoom != 1.0 {
                self.camera.zoom(1.0 / zoom);
                self.dirty = true;
            }
        }
        // the camera's direction for the panel's luminance map
        if self.wanted.settings.show_camera_view {
            let towards = self.camera.towards_tm25();
            let moved = self.told.is_none_or(|d| {
                d[0] * towards[0] + d[1] * towards[1] + d[2] * towards[2]
                    < 0.5f32.to_radians().cos()
            });
            if moved {
                self.told = Some(towards);
                self.panel.update::<Tm25Panel>(|m| {
                    m.set_camera_dir(towards);
                });
            }
        }
        if self.dirty {
            ui.ctx().request_repaint();
        }
    }

    /// What the panel has: its rays (the camera goes home for new ones or
    /// when the panel asks), its settings, its plane.
    fn follow_panel(&mut self) {
        let Some(wanted) = self.panel.model(|m: &Tm25Panel| Wanted {
            rays: m.rays.as_ref().map(|r| r.0.clone()),
            settings: m.settings.clone(),
            plane: m.plane.clone(),
        }) else {
            return;
        };
        let id = wanted.rays.as_ref().map(|r| Arc::as_ptr(r) as usize);
        let reset = wanted.settings.reset_camera;
        if id != self.homed || reset != self.reset_seen {
            if let Some(l) = &wanted.rays {
                self.camera = RayCamera::home(l);
            }
            self.homed = id;
            self.reset_seen = reset;
            self.dirty = true;
        }
        self.wanted = wanted;
    }

    /// A picture into the texture when one is due (on egui's device, after
    /// the window's frame: the next frame shows it).
    pub fn draw(&mut self, gpu: &Gpu, painter: &mut Painter) {
        let (w, h, ppp) = self.size;
        let pixels = [
            ((w * ppp).round() as u32).clamp(1, 8192),
            ((h * ppp).round() as u32).clamp(1, 8192),
        ];
        let view = self
            .view
            .get_or_insert_with(|| RayView::new(&gpu.device, FORMAT, 4));
        let Wanted {
            rays,
            settings,
            plane,
        } = &self.wanted;
        if view.show(
            &gpu.device,
            &gpu.queue,
            rays.as_ref(),
            settings,
            plane.as_ref(),
        ) {
            self.dirty = true;
        }
        if self.target.as_ref().map(|t| t.size) != Some(pixels) {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tm25 rays"),
                size: wgpu::Extent3d {
                    width: pixels[0],
                    height: pixels[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let texture_view = texture.create_view(&Default::default());
            let id = match &self.target {
                Some(t) => {
                    painter.update_texture(&gpu.device, &texture_view, t.id);
                    t.id
                }
                None => painter.register_texture(&gpu.device, &texture_view),
            };
            self.target = Some(Target {
                view: texture_view,
                size: pixels,
                id,
            });
            self.dirty = true;
        }
        if !self.dirty {
            return;
        }
        if let Some(target) = &self.target {
            view.render(&gpu.device, &gpu.queue, &target.view, pixels, &self.camera);
            self.dirty = false;
        }
    }

    /// A picture is due (scripted pictures wait for it).
    pub fn busy(&self) -> bool {
        self.dirty || self.panel.working()
    }
}
