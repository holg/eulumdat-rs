//! The globe of geodb-rs (crate `candelabra-globe`): drawn into a texture
//! on the app's own wgpu device, the shared panel
//! ([`GlobePanel`]) beside it.
//! Drag turns the globe, the wheel and a pinch zoom, a click flies there and
//! lists the cities around, a double click zooms in a step. When a tool
//! asked for a place, "Use this place" hands it back.

use std::sync::mpsc;
use std::sync::Arc;
use std::time::Instant;

use candelabra_globe::EarthTexture;
use candelabra_globe::{Globe, Host, Picked};
use eulumdat_app::screens::globe::GlobePanel;
use eulumdat_app::screens::light_scene::Place;
use eulumdat_app::ui::{Effect, Env, LinkPairs};

use crate::paint::{Gpu, Painter};
use crate::screen::ScreenUi;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const PANEL_WIDTH: f32 = 340.0;

struct Target {
    view: wgpu::TextureView,
    size: [u32; 2],
    id: egui::TextureId,
}

/// What the globe asks of the app after a frame.
pub enum Outcome {
    /// Another screen (the daylight sky at the place chosen).
    Go(String, LinkPairs),
    /// The place for the tool that asked.
    Picked(Place),
    /// Closed without a place.
    Cancelled,
}

/// The globe tool: the panel, the host of the globe, its texture.
pub struct GlobeTool {
    pub panel: ScreenUi,
    host: Host,
    /// The earth texture from the worker (it decodes the database and
    /// bakes the earth once per run).
    worker: Option<mpsc::Receiver<Arc<EarthTexture>>>,
    earth: Option<Arc<EarthTexture>>,
    target: Option<Target>,
    /// The picture's size in points and the pixels per point, as laid out.
    wanted: (f32, f32, f32),
    last: Option<Instant>,
}

impl GlobeTool {
    /// `asking`: the name of the tool that asked for a place.
    pub fn new(env: &Env, link: &LinkPairs, asking: Option<String>) -> Self {
        use eulumdat_app::ui::Screen;
        let mut model = GlobePanel::open(env, link);
        model.asking = asking;
        let panel = ScreenUi::with_model(env.clone(), model);
        let (send, worker) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(candelabra_globe::prepare());
        });
        Self {
            panel,
            host: Host::default(),
            worker: Some(worker),
            earth: None,
            target: None,
            wanted: (800.0, 600.0, 2.0),
            last: None,
        }
    }

    pub fn set_env(&mut self, env: Env) {
        self.panel.set_env(env);
    }

    /// Still preparing the earth, or the camera glides (scripted pictures
    /// wait for it).
    pub fn busy(&self) -> bool {
        self.host
            .globe
            .as_ref()
            .is_none_or(|g| g.busy() || g.loading_tiles())
    }

    /// The host's changes to the panel (only when there are some: an
    /// update draws the panel again).
    fn host_update(&mut self, change: impl FnOnce(&mut Host, &mut GlobePanel) -> bool) {
        let Some(mut model) = self.panel.model(|m: &GlobePanel| m.clone()) else {
            return;
        };
        if change(&mut self.host, &mut model) {
            self.panel.update::<GlobePanel>(|m| *m = model);
        }
    }

    /// The panel's events followed: its search run, its intents answered.
    fn follow_panel(&mut self) -> Option<Outcome> {
        self.host_update(|host, m| host.follow(m));
        let mut out = None;
        for effect in self.panel.take_effects() {
            match effect {
                Effect::Intent { name, arg } => match self.host.intent(&name, &arg) {
                    Some(Picked::Place(place)) => out = Some(Outcome::Picked(place)),
                    Some(Picked::Cancelled) => out = Some(Outcome::Cancelled),
                    None => {}
                },
                Effect::Navigate { route, link } => out = Some(Outcome::Go(route, link)),
                _ => {}
            }
        }
        out
    }

    /// The picture with the panel beside it.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Outcome> {
        let full = ui.available_rect_before_wrap();
        let split = (full.right() - PANEL_WIDTH).max(full.left() + 64.0);
        let rect = egui::Rect::from_min_max(full.min, egui::pos2(split - 8.0, full.bottom()));
        let side = egui::Rect::from_min_max(egui::pos2(split, full.top()), full.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("globe_panel")
                .auto_shrink([false, false])
                .show(ui, |ui| self.panel.show(ui));
        });
        let out = self.follow_panel();
        let ppp = ui.ctx().pixels_per_point();
        self.wanted = (rect.width().max(64.0), rect.height().max(64.0), ppp);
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
                    .rect_filled(rect, 0.0, egui::Color32::from_rgb(4, 6, 14));
            }
        }
        if let Some(globe) = self.host.globe.as_mut() {
            if response.dragged() {
                let d = response.drag_delta();
                globe.drag(f64::from(d.x), f64::from(d.y));
            }
            if response.hovered() {
                let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
                if scroll != 0.0 {
                    globe.zoom(0.997_f64.powf(f64::from(scroll)));
                }
                if zoom != 1.0 {
                    globe.zoom(1.0 / f64::from(zoom));
                }
            }
            if response.clicked() || response.double_clicked() {
                if let Some(at) = response.interact_pointer_pos() {
                    let p = at - rect.min;
                    globe.tap(f64::from(p.x), f64::from(p.y), response.double_clicked());
                }
            }
            // the leading cities' names over the picture
            let painter = ui.painter_at(rect);
            for (name, x, y) in globe.labels() {
                let at = rect.min + egui::vec2(x + 7.0, y);
                painter.text(
                    at + egui::vec2(1.0, 1.0),
                    egui::Align2::LEFT_CENTER,
                    &name,
                    egui::FontId::proportional(12.0),
                    egui::Color32::from_black_alpha(200),
                );
                painter.text(
                    at,
                    egui::Align2::LEFT_CENTER,
                    &name,
                    egui::FontId::proportional(12.0),
                    egui::Color32::from_rgb(255, 236, 200),
                );
            }
            if globe.changed() || response.dragged() {
                ui.ctx().request_repaint();
            } else if globe.busy() || globe.loading_tiles() {
                // the camera settling, the cities or the detail tiles on
                // their way: look again soon
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
        } else {
            // the earth is still being baked
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        out
    }

    /// The globe drawn into the texture (on egui's device) when it changed;
    /// the panel hears of the centre and the cities around.
    pub fn draw(&mut self, gpu: &Gpu, painter: &mut Painter) {
        if self.earth.is_none() {
            if let Some(earth) = self.worker.as_ref().and_then(|w| w.try_recv().ok()) {
                self.earth = Some(earth);
                self.worker = None;
            }
        }
        let (w, h, ppp) = self.wanted;
        let pixels = [
            ((w * ppp).round() as u32).max(1),
            ((h * ppp).round() as u32).max(1),
        ];
        if let (None, Some(earth)) = (&self.host.globe, &self.earth) {
            self.host.globe = Some(Globe::new(
                &gpu.device,
                &gpu.queue,
                FORMAT,
                earth.clone(),
                (pixels[0], pixels[1]),
                ppp,
            ));
            // the layers and a place a link asked for, now that there is a globe
            self.host_update(|host, m| host.follow(m));
        }
        let Some(globe) = self.host.globe.as_mut() else {
            self.host_update(|host, m| host.publish(m));
            return;
        };
        let mut resized = false;
        if self.target.as_ref().map(|t| t.size) != Some(pixels) {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("globe"),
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
            let view = texture.create_view(&Default::default());
            let id = match &self.target {
                Some(t) => {
                    painter.update_texture(&gpu.device, &view, t.id);
                    t.id
                }
                None => painter.register_texture(&gpu.device, &view),
            };
            self.target = Some(Target {
                view,
                size: pixels,
                id,
            });
            resized = true;
        }
        globe.resize(pixels[0], pixels[1], ppp);
        let now = Instant::now();
        let dt = self
            .last
            .map_or(1.0 / 60.0, |t| now.duration_since(t).as_secs_f64());
        self.last = Some(now);
        globe.update(dt.min(0.1));
        if let Some(t) = &self.target {
            if resized || globe.changed() {
                globe.render(&t.view);
            }
        }
        self.host_update(|host, m| host.publish(m));
    }
}
