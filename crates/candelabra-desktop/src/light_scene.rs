//! The Light scene in the desktop app: the same viewer
//! (`eulumdat_scene::viewer`) and path tracer (`eulumdat_rt::lightscene`)
//! as the web and the Apple apps, tracing into a texture on egui's own wgpu
//! device, shown beside the shared panel `light-scene-panel`.
//!
//! The panel's settings go to the viewer after each of its events, the
//! viewer's status goes to the panel a few times a second. A pass is traced
//! once per frame (`trace`, after the window's frame was drawn: the next
//! frame shows it), and frames keep coming until the picture has all its
//! samples.

use eulumdat_app::app::CandelabraExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eulumdat_app::app::AppCtx;
use eulumdat_app::screens::light_scene::{intent, LightScenePanel, PlanInfo};
use eulumdat_app::ui::{Effect, Env, LinkPairs};
use eulumdat_rt::lightscene::SceneRenderer;
use eulumdat_scene::scene::{SceneKind, ScenePlan};
use eulumdat_scene::sync::SyncSettings;
use eulumdat_scene::viewer::{Settings, ViewMode, Viewer};

use crate::paint::{Gpu, Painter};
use crate::screen::ScreenUi;

/// The traced picture's texture: sRGB, so the tracer's linear output is
/// encoded on write and egui reads it back as it is meant.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// How often the panel hears of the viewer's status.
const STATUS_EVERY: Duration = Duration::from_millis(300);

/// Width of the panel beside the picture (points).
const PANEL_WIDTH: f32 = 340.0;

struct Target {
    view: wgpu::TextureView,
    size: [u32; 2],
    id: egui::TextureId,
}

/// The Light scene: the viewer, its tracer and texture, the shared panel.
pub struct LightSceneTool {
    viewer: Viewer,
    sync: SyncSettings,
    pub panel: ScreenUi,
    renderer: Option<SceneRenderer>,
    target: Option<Target>,
    ies_uploaded: Option<u64>,
    /// The picture's size in points and its pixels per point, as laid out.
    wanted: (f32, f32, f32),
    /// The app's luminaire the viewer has (its document's address).
    luminaire_of: usize,
    status_sent: Option<Instant>,
    last: Option<Instant>,
    /// The scene's document id (saving it again replaces it).
    doc_id: String,
    /// The sensors the panel was told of.
    sensors_told: Vec<String>,
    /// The panel's sensor choice the viewer has.
    sensor_of: Option<String>,
    /// The panel asked for a place (the moon's): the app opens the globe.
    pub wants_place: bool,
}

impl LightSceneTool {
    /// The scene of a link (`scene=office&mode=points` …, the web's keys),
    /// lit by the app's luminaire.
    pub fn new(env: &Env, link: &LinkPairs) -> Self {
        let mut viewer = Viewer::new(Settings::default());
        let mut sync = SyncSettings::for_scene(SceneKind::Street);
        // native shells start on High (the web on Balanced)
        sync.apply_quality("high");
        sync.apply_query(link);
        viewer.apply_sync(&sync);
        let panel = ScreenUi::with_model(
            env.clone(),
            LightScenePanel {
                s: sync.clone(),
                status: viewer.status(),
                gpu: true,
                ..Default::default()
            },
        );
        let mut tool = Self {
            viewer,
            sync,
            panel,
            renderer: None,
            target: None,
            ies_uploaded: None,
            wanted: (800.0, 600.0, 2.0),
            luminaire_of: 0,
            status_sent: None,
            last: None,
            doc_id: format!("{:x}", eulumdat_app::projects::now() as u64),
            sensors_told: Vec::new(),
            sensor_of: None,
            wants_place: false,
        };
        tool.follow_app(&env.app);
        tool
    }

    /// The panel's language and look.
    pub fn set_env(&mut self, env: Env) {
        self.panel.set_env(env);
    }

    /// A designer's plan (the Interior or Street designer, a floor): the
    /// planned scene, the designed lighting first.
    pub fn set_plan(&mut self, plan: ScenePlan) {
        let plan = Arc::new(plan);
        self.viewer.set_plan(Some(plan.clone()));
        let sync = eulumdat_app::screens::light_scene::planned(&self.sync, &plan);
        self.viewer.apply_sync(&sync);
        self.sync = sync.clone();
        let info = PlanInfo::of(&plan);
        let name = plan.name.clone();
        self.panel.update::<LightScenePanel>(|m| {
            m.s = sync;
            m.plan = Some(info);
            m.scene_name = name;
            m.can_go_back = true;
        });
    }

    /// The app's luminaire lights the scene; the app's sensors are offered.
    fn follow_app(&mut self, app: &AppCtx) {
        match app.luminaire() {
            Some(l) => {
                let at = Arc::as_ptr(&l.ldt) as usize;
                if at != self.luminaire_of {
                    self.luminaire_of = at;
                    self.viewer.load(&l.name, (*l.ldt).clone(), None);
                    // its 3D body (a GLDF variant's model), else none
                    self.viewer.set_mesh(body_mesh(l.body.as_deref()));
                }
            }
            None if self.luminaire_of == 0 => {
                self.luminaire_of = 1;
                self.viewer.load_sample(0);
            }
            None => {}
        }
        let names: Vec<String> = app.read(|s| s.sensors.iter().map(|e| e.name.clone()).collect());
        if names != self.sensors_told {
            self.sensors_told = names.clone();
            self.panel
                .update::<LightScenePanel>(|m| m.sensor_names = names);
        }
        // the sensor chosen in the panel goes to the viewer
        let choice = self
            .panel
            .model(|m: &LightScenePanel| m.sensor_choice.clone())
            .flatten()
            .or_else(|| self.sensors_told.first().cloned());
        if choice != self.sensor_of {
            self.sensor_of = choice.clone();
            let file = choice.and_then(|name| {
                app.read(|s| {
                    s.sensors
                        .iter()
                        .find(|e| e.name == name)
                        .map(|e| (e.name.clone(), Arc::new(e.data.to_core())))
                })
            });
            self.viewer.set_sensor_file(file);
        }
    }

    /// The panel's settings to the viewer (after its events), and what the
    /// panel asked of its host: (route, link) to go to, if any.
    fn follow_panel(&mut self, app: &AppCtx) -> Option<(String, LinkPairs)> {
        if let Some(s) = self.panel.model(|m: &LightScenePanel| m.s.clone()) {
            if s != self.sync {
                self.viewer.apply_sync(&s);
                self.sync = s;
            }
        }
        let mut go = None;
        for effect in self.panel.take_effects() {
            if let Effect::Intent { name, arg } = effect {
                match name.as_str() {
                    intent::RESTART_TRACER => {
                        self.viewer.reset_token += 1;
                        self.viewer.probe_reset_token += 1;
                    }
                    intent::LOAD_DEMO_SENSORS => {
                        eulumdat_app::screens::sensors::add_demo_sensors(app);
                    }
                    intent::SAVE_SCENE => self.save(app),
                    intent::PICK_PLACE => self.wants_place = true,
                    intent::BACK_TO_DESIGNER => {
                        let route = match arg.as_str() {
                            Some("street") => "street",
                            _ => "interior",
                        };
                        go = Some((route.to_string(), Vec::new()));
                    }
                    _ => {}
                }
            }
        }
        go
    }

    /// Keep the scene in the project in use (a new project in the Demo);
    /// saving again replaces it.
    fn save(&mut self, app: &AppCtx) {
        use eulumdat_app::project::{ItemKind, ProjectItem};
        let name = self
            .panel
            .model(|m: &LightScenePanel| m.scene_name.clone())
            .unwrap_or_default();
        let name = if name.trim().is_empty() {
            self.viewer.status().name
        } else {
            name.trim().to_string()
        };
        let luminaire = app.luminaire().map(|l| l.name);
        let doc = self
            .viewer
            .scene_doc(&self.sync, &self.doc_id, &name, luminaire);
        let Ok(json) = serde_json::to_string(&doc) else {
            return;
        };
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
        self.panel.update::<LightScenePanel>(|m| {
            m.scene_name = name;
            m.scene_saved = true;
            m.project_name = project;
        });
    }

    /// The picture with the panel beside it. Gives a (route, link) the
    /// panel asked to go to.
    pub fn show(&mut self, ui: &mut egui::Ui, app: &AppCtx) -> Option<(String, LinkPairs)> {
        self.follow_app(app);
        // the picture left, the panel right (each its own rectangle)
        let full = ui.available_rect_before_wrap();
        let split = (full.right() - PANEL_WIDTH).max(full.left() + 64.0);
        let rect = egui::Rect::from_min_max(full.min, egui::pos2(split - 8.0, full.bottom()));
        let side = egui::Rect::from_min_max(egui::pos2(split, full.top()), full.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("light_scene_panel")
                .auto_shrink([false, false])
                .show(ui, |ui| self.panel.show(ui));
        });
        let go = self.follow_panel(app);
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
                    .rect_filled(rect, 0.0, egui::Color32::from_gray(20));
            }
        }
        // drag turns the camera, a right drag (or shift) moves it, the
        // wheel and a pinch zoom
        if response.dragged() {
            let d = response.drag_delta();
            let pan = response.dragged_by(egui::PointerButton::Secondary)
                || ui.input(|i| i.modifiers.shift);
            if pan {
                self.viewer.pan(d.x, d.y, rect.height());
            } else {
                self.viewer.orbit(d.x, d.y);
            }
        }
        if response.hovered() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            if scroll != 0.0 {
                self.viewer.zoom(1.003_f32.powf(scroll));
            }
            if zoom != 1.0 {
                self.viewer.zoom(zoom);
            }
        }
        // the measurement points with their values
        if self.viewer.settings.mode == ViewMode::Points {
            let painter = ui.painter_at(rect);
            for p in self.viewer.overlay(rect.width(), rect.height()) {
                let at = rect.min + egui::vec2(p.x, p.y);
                let [r, g, b] = p.color;
                let fill = egui::Color32::from_rgba_unmultiplied(
                    (r * 255.0) as u8,
                    (g * 255.0) as u8,
                    (b * 255.0) as u8,
                    237,
                );
                let stroke = egui::Stroke::new(1.0, egui::Color32::from_black_alpha(180));
                match &p.text {
                    None => {
                        painter.circle(at, p.radius, fill, stroke);
                    }
                    Some(text) => {
                        let r = egui::Rect::from_center_size(at, egui::vec2(2.0 * p.radius, 15.0));
                        painter.rect(r, 7.5, fill, stroke, egui::StrokeKind::Middle);
                        painter.text(
                            at,
                            egui::Align2::CENTER_CENTER,
                            text,
                            egui::FontId::proportional(10.5),
                            if p.light_text {
                                egui::Color32::from_rgb(0xf5, 0xf7, 0xfa)
                            } else {
                                egui::Color32::from_rgb(0x0d, 0x0d, 0x10)
                            },
                        );
                    }
                }
            }
        }
        // how far the picture is
        let s = self.viewer.status();
        let line = format!("{} · {}/{}", s.name, s.samples, s.max_samples);
        ui.painter().text(
            rect.left_bottom() + egui::vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            line,
            egui::FontId::proportional(12.0),
            egui::Color32::from_white_alpha(220),
        );
        // frames go on while the picture fills, or the camera glides
        if s.samples < s.max_samples || self.viewer.interacting() {
            ui.ctx().request_repaint();
        }
        go
    }

    /// One pass of the tracer into the texture (on egui's device).
    pub fn trace(&mut self, gpu: &Gpu, painter: &mut Painter) {
        let (w, h, ppp) = self.wanted;
        let pixels = [
            ((w * ppp).round() as u32).max(1),
            ((h * ppp).round() as u32).max(1),
        ];
        let renderer = self
            .renderer
            .get_or_insert_with(|| SceneRenderer::new(&gpu.device, FORMAT));
        if self.target.as_ref().map(|t| t.size) != Some(pixels) {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("light scene"),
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
        }
        let Some(target) = &self.target else {
            return;
        };
        let now = Instant::now();
        let dt = self
            .last
            .map_or(1.0 / 60.0, |t| now.duration_since(t).as_secs_f32());
        self.last = Some(now);
        // as the web: slow frames lower the traced resolution, the traced
        // size follows the quality in effect
        self.viewer.note_frame_time(dt * 1000.0);
        self.viewer.resize(w, h, ppp);
        self.viewer.update(dt.min(0.1));
        let input = self.viewer.frame_input();
        let table = (self.ies_uploaded != Some(input.ies_version))
            .then(|| self.viewer.ies_table().cloned())
            .flatten();
        renderer.render(
            &gpu.device,
            &gpu.queue,
            &input,
            table.as_ref(),
            &target.view,
        );
        if table.is_some() {
            self.ies_uploaded = Some(input.ies_version);
        }
        if let Some(values) = renderer.take_probe_values(&gpu.device) {
            self.viewer.probe_values = values;
        }
        self.viewer.samples = renderer.samples();
        self.viewer.probe_samples = renderer.probe_samples();
        // the panel hears of the status a few times a second
        if self.status_sent.is_none_or(|t| t.elapsed() >= STATUS_EVERY) {
            self.status_sent = Some(Instant::now());
            let status = self.viewer.status();
            self.panel.update::<LightScenePanel>(|m| m.status = status);
        }
    }

    /// The traced picture has all its samples.
    pub fn converged(&self) -> bool {
        let s = self.viewer.status();
        s.samples >= s.max_samples
    }
}

/// The Light scene's luminaire body from an L3D file's bytes.
pub(crate) fn body_mesh(l3d: Option<&Vec<u8>>) -> Option<Arc<eulumdat_scene::mesh::LuminaireMesh>> {
    let source = eulumdat_scene::l3d::mesh_source_from_l3d(l3d?)?;
    eulumdat_scene::mesh::LuminaireMesh::from_source(&source).map(Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (no GPU needed: the tracer starts with the first frame)
    #[test]
    fn a_link_and_a_designers_plan() {
        let env = Env::new("en");
        let link = vec![
            ("scene".to_string(), "office".to_string()),
            ("mode".to_string(), "points".to_string()),
        ];
        let tool = LightSceneTool::new(&env, &link);
        let (scene, mode) = tool
            .panel
            .model(|m: &LightScenePanel| (m.s.scene.clone(), m.s.mode.clone()))
            .unwrap();
        assert_eq!((scene.as_str(), mode.as_str()), ("office", "points"));
        assert_eq!(tool.viewer.settings.mode, ViewMode::Points);
        // a room of the Interior designer
        let mut tool = LightSceneTool::new(&env, &Vec::new());
        let plan = ScenePlan {
            name: "Classroom".into(),
            ..Default::default()
        };
        tool.set_plan(plan);
        let (scene, name, plan) = tool
            .panel
            .model(|m: &LightScenePanel| {
                (m.s.scene.clone(), m.scene_name.clone(), m.plan.is_some())
            })
            .unwrap();
        assert_eq!(scene, "planned");
        assert_eq!(name, "Classroom");
        assert!(plan);
    }
}
