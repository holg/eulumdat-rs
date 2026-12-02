//! Shared screens (`eulumdat_app::ui`) drawn with egui.
//!
//! egui draws every frame anew, so this renderer is a walk of the node
//! table: each node becomes widgets, what the user did this frame becomes
//! events, and the events go to the session after the walk (the tree does
//! not change while it is drawn). What a control shows while the user is at
//! it (a slider being dragged, text being typed) is kept here as a draft;
//! everything else is the node's.
//!
//! In process the session's own types are used; `wire` sends every event
//! and patch through JSON, as to a renderer in another language.

use std::collections::HashMap;

use egui::{Color32, RichText};
use eulumdat_app::ui::node::*;
use eulumdat_app::ui::{
    DynSession, Effect, Env, EventKind, LinkPairs, Patch, Phase, PointerPhase, Resource, Screen,
    Session, UiEvent, Value, ROOT,
};

/// What a control shows while the user is at it.
enum Draft {
    Number(f64),
    Text(String),
}

/// SVG resources as textures, by resource, revision and size.
#[derive(Default)]
struct Pictures {
    made: HashMap<(String, u64, [u32; 2], bool), egui::TextureHandle>,
    fonts: Option<std::sync::Arc<resvg::usvg::fontdb::Database>>,
}

impl Pictures {
    fn fonts(&mut self) -> std::sync::Arc<resvg::usvg::fontdb::Database> {
        self.fonts
            .get_or_insert_with(|| {
                let mut db = resvg::usvg::fontdb::Database::new();
                db.load_system_fonts();
                std::sync::Arc::new(db)
            })
            .clone()
    }

    /// The SVG of `res` at `size` pixels, text drawn in the theme's ink.
    fn get(
        &mut self,
        ctx: &egui::Context,
        session: &dyn DynSession,
        res: &eulumdat_app::ui::ResRef,
        size: [u32; 2],
        dark: bool,
    ) -> Option<egui::TextureHandle> {
        let key = (res.id.clone(), res.rev, size, dark);
        if let Some(texture) = self.made.get(&key) {
            return Some(texture.clone());
        }
        let Some(Resource::Text { mime, text }) = session.resource(&res.id) else {
            return None;
        };
        if mime != "image/svg+xml" || size[0] == 0 || size[1] == 0 {
            return None;
        }
        use resvg::{tiny_skia, usvg};
        let ink = if dark { "#9aa4b2" } else { "#5b6472" };
        let options = usvg::Options {
            fontdb: self.fonts(),
            style_sheet: Some(format!("svg {{ color: {ink}; }}")),
            ..Default::default()
        };
        let tree = usvg::Tree::from_str(&text, &options).ok()?;
        let mut pixmap = tiny_skia::Pixmap::new(size[0], size[1])?;
        let k = (size[0] as f32 / tree.size().width()).min(size[1] as f32 / tree.size().height());
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(k, k),
            &mut pixmap.as_mut(),
        );
        let image = egui::ColorImage::from_rgba_premultiplied(
            [size[0] as usize, size[1] as usize],
            pixmap.data(),
        );
        let texture = ctx.load_texture(
            format!("{}@{}", res.id, res.rev),
            image,
            egui::TextureOptions::LINEAR,
        );
        // older revisions and sizes of the same resource go
        self.made.retain(|k, _| k.0 != res.id);
        self.made.insert(key, texture.clone());
        Some(texture)
    }
}

/// A shared screen in an egui app.
pub struct ScreenUi {
    session: Box<dyn DynSession>,
    nodes: HashMap<NodeId, Node>,
    root: NodeId,
    seq: u64,
    /// Events and patches go through JSON.
    pub wire: bool,
    drafts: HashMap<NodeId, Draft>,
    /// Sections the renderer keeps folded or open.
    folded: HashMap<NodeId, bool>,
    /// The button that asked "sure?" and until when it waits.
    armed: Option<(NodeId, f64)>,
    /// Typed text of a live field waiting for its pause: node, text, due.
    waiting: Option<(NodeId, String, f64)>,
    pictures: Pictures,
    effects: Vec<Effect>,
}

impl ScreenUi {
    pub fn new(session: Box<dyn DynSession>) -> Self {
        let mut ui = Self {
            session,
            nodes: HashMap::new(),
            root: ROOT.to_string(),
            seq: 0,
            wire: false,
            drafts: HashMap::new(),
            folded: HashMap::new(),
            armed: None,
            waiting: None,
            pictures: Pictures::default(),
            effects: Vec::new(),
        };
        let first = ui.session.snapshot();
        ui.apply(first);
        ui
    }

    /// Open a screen by its route, in the state of a link.
    pub fn open(route: &str, env: Env, link: &LinkPairs) -> Option<Self> {
        eulumdat_app::screens::open(route, env, link).map(Self::new)
    }

    /// A screen with its model (a fragment whose host brings the state).
    pub fn with_model<S: Screen>(env: Env, model: S) -> Self {
        Self::new(Box::new(Session::with_model(env, model)))
    }

    pub fn route(&self) -> &'static str {
        self.session.route()
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.get(id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// The screen's state as link keys.
    pub fn link(&self) -> LinkPairs {
        self.session.link()
    }

    /// What the screen asked its shell to do since the last call.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// Change the model from the host; false when the screen is another.
    pub fn update<S: Screen>(&mut self, change: impl FnOnce(&mut S)) -> bool {
        let Some(typed) = self.session.as_any_mut().downcast_mut::<Session<S>>() else {
            return false;
        };
        let patch = typed.update(|m, _| change(m));
        self.apply(patch);
        self.effects.extend(self.session.take_effects());
        true
    }

    /// Read the model.
    pub fn model<S: Screen, R>(&self, read: impl FnOnce(&S) -> R) -> Option<R> {
        self.session
            .as_any()
            .downcast_ref::<Session<S>>()
            .map(|s| read(s.model()))
    }

    /// Tell the screen something from its shell (the answer to an effect).
    pub fn tell(&mut self, name: &str, data: serde_json::Value) {
        self.send(UiEvent::new(
            ROOT,
            EventKind::Data {
                name: name.to_string(),
                data,
            },
        ));
    }

    /// Another language or appearance.
    pub fn set_env(&mut self, env: Env) {
        let patch = self.session.set_env(env);
        self.apply(patch);
    }

    /// A resource a node names.
    pub fn resource(&self, id: &str) -> Option<Resource> {
        self.session.resource(id)
    }

    fn apply(&mut self, patch: Patch) {
        self.root = patch.root;
        for node in patch.changed {
            self.nodes.insert(node.id.clone(), node);
        }
        for id in patch.removed {
            self.nodes.remove(&id);
            self.drafts.remove(&id);
            self.folded.remove(&id);
        }
    }

    /// Send an event to the screen and take in what changed.
    pub fn send(&mut self, mut event: UiEvent) {
        fn through_json<T: serde::Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
            let text = serde_json::to_string(value).expect("the protocol's types are JSON");
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("wire mode: {e} in {text}"))
        }
        self.seq += 1;
        event.seq = self.seq;
        if self.wire {
            event = through_json(&event);
        }
        let mut patch = self.session.dispatch(event);
        if self.wire {
            patch = through_json(&patch);
        }
        self.apply(patch);
        self.effects.extend(self.session.take_effects());
    }

    /// Draw the screen and take what the user did.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|i| i.time);
        let mut events = Vec::new();
        {
            let mut walk = Walk {
                nodes: &self.nodes,
                session: &*self.session,
                drafts: &mut self.drafts,
                folded: &mut self.folded,
                armed: &mut self.armed,
                waiting: &mut self.waiting,
                pictures: &mut self.pictures,
                events: &mut events,
                now,
            };
            walk.node(ui, &self.root);
            walk.send_waiting_when_due(ui.ctx());
        }
        if !events.is_empty() {
            for event in events {
                self.send(event);
            }
            ui.ctx().request_repaint();
        }
    }
}

/// How long a button that asked "sure?" waits for its second click (s).
const CONFIRM_SECS: f64 = 4.0;

/// The fill of a primary button (white text reads on it in both themes).
const PRIMARY: Color32 = Color32::from_rgb(37, 99, 235);

/// One frame's walk of the tree.
struct Walk<'a> {
    nodes: &'a HashMap<NodeId, Node>,
    session: &'a dyn DynSession,
    drafts: &'a mut HashMap<NodeId, Draft>,
    folded: &'a mut HashMap<NodeId, bool>,
    armed: &'a mut Option<(NodeId, f64)>,
    waiting: &'a mut Option<(NodeId, String, f64)>,
    pictures: &'a mut Pictures,
    events: &'a mut Vec<UiEvent>,
    now: f64,
}

fn tone_color(ui: &egui::Ui, tone: Tone) -> Option<Color32> {
    let dark = ui.visuals().dark_mode;
    Some(match tone {
        Tone::Normal => return None,
        Tone::Muted => ui.visuals().weak_text_color(),
        Tone::Accent => ui.visuals().hyperlink_color,
        Tone::Good => {
            if dark {
                Color32::from_rgb(74, 222, 128)
            } else {
                Color32::from_rgb(22, 163, 74)
            }
        }
        Tone::Warning => {
            if dark {
                Color32::from_rgb(251, 191, 36)
            } else {
                Color32::from_rgb(217, 119, 6)
            }
        }
        Tone::Error => {
            if dark {
                Color32::from_rgb(248, 113, 113)
            } else {
                Color32::from_rgb(220, 38, 38)
            }
        }
    })
}

fn with_icon(icon: &str, text: &str) -> String {
    if icon.is_empty() {
        text.to_string()
    } else {
        format!("{icon} {text}")
    }
}

fn color_of(text: &str, fallback: Color32) -> Color32 {
    let hex = text.trim_start_matches('#');
    if hex.len() == 6 {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    fallback
}

impl Walk<'_> {
    fn change(&mut self, node: &str, value: Value, phase: Phase) {
        self.events
            .push(UiEvent::new(node, EventKind::Change { value, phase }));
    }

    fn press(&mut self, node: &str, item: &str) {
        self.events.push(UiEvent::new(
            node,
            EventKind::Press {
                item: item.to_string(),
            },
        ));
    }

    /// Typed text of a live field goes when its pause is over (or at once
    /// when another event is on its way).
    fn send_waiting_when_due(&mut self, ctx: &egui::Context) {
        let Some((_, _, due)) = self.waiting.as_ref() else {
            return;
        };
        if *due <= self.now || !self.events.is_empty() {
            let (node, text, _) = self.waiting.take().expect("checked above");
            // before the events of this frame: the order the user made
            self.events.insert(
                0,
                UiEvent::new(
                    node,
                    EventKind::Change {
                        value: Value::Text(text),
                        phase: Phase::Live,
                    },
                ),
            );
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(due - self.now));
        }
    }

    fn children(&mut self, ui: &mut egui::Ui, node: &Node) {
        for child in &node.children {
            self.node(ui, child);
        }
    }

    fn node(&mut self, ui: &mut egui::Ui, id: &str) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        ui.push_id(id, |ui| {
            if !node.enabled {
                ui.disable();
            }
            // every kind of the protocol, no wildcard: a new kind does not
            // compile until it is drawn here
            match &node.kind {
                Kind::Screen(p) => self.screen(ui, node, p),
                Kind::Split(_) => self.split(ui, node),
                Kind::Section(p) => self.section(ui, node, p),
                Kind::Stack(p) => self.stack(ui, node, p),
                Kind::Tabs(p) => self.tabs(ui, node, p),
                Kind::List(p) => {
                    self.children(ui, node);
                    if node.children.is_empty() && !p.empty.is_empty() {
                        ui.weak(&p.empty);
                    }
                }
                Kind::Divider => {
                    ui.separator();
                }
                Kind::Number(p) => self.number(ui, node, p),
                Kind::Choice(p) => self.choice(ui, node, p),
                Kind::Toggle(p) => {
                    let mut on = p.value;
                    let response = ui.checkbox(&mut on, node.label.as_str());
                    if response.changed() {
                        self.change(&node.id, Value::Bool(on), Phase::Commit);
                    }
                    hover(response, &node.help);
                }
                Kind::Text(p) => self.text(ui, node, p),
                Kind::TextArea(p) => self.text_area(ui, node, p),
                Kind::Button(p) => self.button(ui, node, p),
                Kind::FilePick(p) => {
                    if ui.button(p.title.as_str()).clicked() {
                        self.pick_files(node, p);
                    }
                }
                Kind::Label(p) => {
                    let mut text = RichText::new(p.text.as_str());
                    text = match p.style {
                        LabelStyle::Title => text.heading().strong(),
                        LabelStyle::Heading => text.strong(),
                        LabelStyle::Body => text,
                        LabelStyle::Caption => text.small(),
                        LabelStyle::Mono => text.monospace(),
                    };
                    if let Some(color) = tone_color(ui, node.tone) {
                        text = text.color(color);
                    }
                    if matches!(node.tone, Tone::Good | Tone::Error) {
                        text = text.strong();
                    }
                    ui.add(egui::Label::new(text).wrap());
                }
                Kind::Value(p) => self.value(ui, node, p),
                Kind::Notice(p) => self.notice(ui, node, p),
                Kind::Progress(p) => {
                    ui.horizontal(|ui| {
                        match p.fraction {
                            Some(f) => {
                                ui.add(egui::ProgressBar::new(f).desired_width(160.0));
                            }
                            None => {
                                ui.spinner();
                            }
                        }
                        if !p.text.is_empty() {
                            ui.weak(&p.text);
                        }
                        if p.cancellable && ui.small_button("✕").clicked() {
                            self.press(&node.id, "");
                        }
                    });
                }
                Kind::Table(p) => self.table(ui, node, p),
                Kind::Card(p) => {
                    let text = with_icon(&p.icon, &p.title);
                    let label = if p.subtitle.is_empty() {
                        text
                    } else {
                        format!("{text}\n{}", p.subtitle)
                    };
                    let badge = if p.badge.is_empty() {
                        String::new()
                    } else {
                        format!("  · {}", p.badge)
                    };
                    if ui
                        .add(
                            egui::Button::new(format!("{label}{badge}"))
                                .min_size(egui::vec2(120.0, 44.0)),
                        )
                        .clicked()
                    {
                        self.press(&node.id, "");
                    }
                }
                Kind::Document(p) => {
                    ui.label(format!("📄 {}", p.name));
                }
                Kind::Graphic(p) => self.graphic(ui, node, p),
                Kind::Viewport(p) => {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.weak(format!("[{}]", p.engine));
                    });
                }
                Kind::Dialog(p) => self.dialog(ui, node, p),
            }
        });
    }

    // -------------------------------------------------------------- layout

    fn screen(&mut self, ui: &mut egui::Ui, node: &Node, p: &ScreenProps) {
        if !p.title.is_empty() || !p.actions.is_empty() {
            ui.horizontal(|ui| {
                ui.heading(&p.title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.actions(ui, &node.id, p.actions.iter().rev());
                });
            });
            ui.add_space(4.0);
        }
        self.children(ui, node);
    }

    fn actions<'b>(
        &mut self,
        ui: &mut egui::Ui,
        node: &str,
        actions: impl Iterator<Item = &'b Action>,
    ) {
        for action in actions {
            let button = egui::Button::new(with_icon(&action.icon, &action.title));
            if ui.add_enabled(action.enabled, button).clicked() {
                self.press(node, &action.id);
            }
        }
    }

    fn split(&mut self, ui: &mut egui::Ui, node: &Node) {
        // side panel and main area; one above the other in a narrow window
        let (Some(side), true) = (node.children.first(), ui.available_width() > 640.0) else {
            self.children(ui, node);
            return;
        };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                self.node(ui, side);
            });
            ui.separator();
            ui.vertical(|ui| {
                for child in node.children.iter().skip(1) {
                    self.node(ui, child);
                }
            });
        });
    }

    fn section(&mut self, ui: &mut egui::Ui, node: &Node, p: &SectionProps) {
        let title = RichText::new(node.label.to_uppercase()).small().weak();
        if !p.collapsible {
            ui.separator();
            ui.label(title);
            self.children(ui, node);
            return;
        }
        // folded or not: the screen's when it keeps it, else kept here
        let open = p
            .open
            .unwrap_or_else(|| *self.folded.entry(node.id.clone()).or_insert(p.start_open));
        ui.separator();
        let response = egui::CollapsingHeader::new(title)
            .id_salt("fold")
            .open(Some(open))
            .show(ui, |ui| self.children(ui, node));
        if response.header_response.clicked() {
            match p.open {
                Some(owned) => self
                    .events
                    .push(UiEvent::new(&node.id, EventKind::Open { open: !owned })),
                None => {
                    self.folded.insert(node.id.clone(), !open);
                }
            }
        }
    }

    fn stack(&mut self, ui: &mut egui::Ui, node: &Node, p: &StackProps) {
        match p.axis {
            Axis::Row if p.wrap => {
                ui.horizontal_wrapped(|ui| self.children(ui, node));
            }
            Axis::Row => {
                ui.horizontal(|ui| self.children(ui, node));
            }
            Axis::Column => {
                ui.vertical(|ui| {
                    if p.tight {
                        ui.spacing_mut().item_spacing.y = 1.0;
                    }
                    self.children(ui, node);
                });
            }
            Axis::Grid => {
                let column = if p.min_column > 0.0 {
                    p.min_column
                } else {
                    160.0
                };
                ui.horizontal_wrapped(|ui| {
                    for child in &node.children {
                        ui.allocate_ui(egui::vec2(column, 0.0), |ui| {
                            ui.set_min_width(column);
                            self.node(ui, child);
                        });
                    }
                });
            }
        }
    }

    fn tabs(&mut self, ui: &mut egui::Ui, node: &Node, p: &TabsProps) {
        ui.horizontal(|ui| {
            for option in &p.options {
                let label = with_icon(&option.icon, &option.label);
                let button = egui::Button::selectable(p.value == option.key, label)
                    .frame_when_inactive(true);
                if ui.add_enabled(option.enabled, button).clicked() && p.value != option.key {
                    self.change(&node.id, Value::Text(option.key.clone()), Phase::Commit);
                }
            }
        });
        ui.separator();
        self.children(ui, node);
    }

    fn dialog(&mut self, ui: &mut egui::Ui, node: &Node, p: &DialogProps) {
        let ctx = ui.ctx().clone();
        let response = egui::Modal::new(egui::Id::unique(("dialog", &node.id))).show(&ctx, |ui| {
            ui.set_min_width(280.0);
            ui.heading(&node.label);
            ui.add_space(4.0);
            self.children(ui, node);
            if !p.actions.is_empty() {
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.actions(ui, &node.id, p.actions.iter().rev());
                });
            }
        });
        // closed by a click outside or Escape
        if response.should_close() && p.dismissable {
            self.events.push(UiEvent::new(&node.id, EventKind::Dismiss));
        }
    }

    // ------------------------------------------------------------ controls

    fn number(&mut self, ui: &mut egui::Ui, node: &Node, p: &NumberProps) {
        let shown = if p.unit.is_empty() {
            p.text.clone()
        } else {
            format!("{} {}", p.text, p.unit)
        };
        match p.widget {
            NumberWidget::Slider => {
                let name = ui
                    .horizontal(|ui| {
                        let name = ui.weak(&node.label).id;
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(shown).monospace());
                        });
                        name
                    })
                    .inner;
                let (low, high) = (
                    p.min.unwrap_or(0.0),
                    p.max.unwrap_or(100.0).max(p.min.unwrap_or(0.0)),
                );
                let mut value = match self.drafts.get(&node.id) {
                    Some(Draft::Number(v)) => *v,
                    _ => p.value,
                }
                .clamp(low, high);
                let before = value;
                ui.spacing_mut().slider_width = ui.available_width().min(520.0);
                let mut slider = egui::Slider::new(&mut value, low..=high).show_value(false);
                if let Some(step) = p.step.filter(|s| *s > 0.0) {
                    slider = slider.step_by(step);
                }
                let response = hover(ui.add(slider).labelled_by(name), &node.help);
                if response.dragged() || response.has_focus() {
                    // the thumb is the user's while they hold it
                    self.drafts.insert(node.id.clone(), Draft::Number(value));
                }
                if value != before && p.live {
                    self.change(&node.id, Value::Num(value), Phase::Live);
                }
                if response.drag_stopped() || (value != before && !response.dragged()) {
                    self.change(&node.id, Value::Num(value), Phase::Commit);
                    self.drafts.remove(&node.id);
                } else if !response.dragged() && !response.has_focus() {
                    self.drafts.remove(&node.id);
                }
            }
            NumberWidget::Field => {
                ui.horizontal(|ui| {
                    let name = (!node.label.is_empty()).then(|| ui.weak(&node.label).id);
                    let (response, text) =
                        self.field(ui, node, &p.text, "", !p.error.is_empty(), 90.0);
                    let response = match name {
                        Some(name) => response.labelled_by(name),
                        None => response,
                    };
                    let response = hover(
                        response,
                        if p.error.is_empty() {
                            &node.help
                        } else {
                            &p.error
                        },
                    );
                    if response.changed() && p.live {
                        self.change(&node.id, Value::Text(text.clone()), Phase::Live);
                    }
                    if response.lost_focus() && text != p.text {
                        self.change(&node.id, Value::Text(text), Phase::Commit);
                    }
                    if !p.unit.is_empty() {
                        ui.weak(&p.unit);
                    }
                });
            }
            NumberWidget::Stepper => {
                ui.horizontal(|ui| {
                    ui.weak(&node.label);
                    let step = p.step.filter(|s| *s > 0.0).unwrap_or(1.0);
                    if ui.small_button("−").clicked() {
                        self.change(&node.id, Value::Num(p.value - step), Phase::Commit);
                    }
                    ui.label(RichText::new(shown).monospace());
                    if ui.small_button("+").clicked() {
                        self.change(&node.id, Value::Num(p.value + step), Phase::Commit);
                    }
                });
            }
        }
    }

    /// A one-line field: the node's text unless the user is typing in it.
    fn field(
        &mut self,
        ui: &mut egui::Ui,
        node: &Node,
        text: &str,
        hint: &str,
        invalid: bool,
        width: f32,
    ) -> (egui::Response, String) {
        let mut draft = match self.drafts.get(&node.id) {
            Some(Draft::Text(t)) => t.clone(),
            _ => text.to_string(),
        };
        let response = ui
            .scope(|ui| {
                if invalid {
                    let red = tone_color(ui, Tone::Error).unwrap_or(Color32::RED);
                    let visuals = &mut ui.visuals_mut().widgets;
                    visuals.inactive.bg_stroke = egui::Stroke::new(1.5, red);
                    visuals.hovered.bg_stroke = egui::Stroke::new(1.5, red);
                }
                ui.add(
                    egui::TextEdit::singleline(&mut draft)
                        .hint_text(hint.to_string())
                        .desired_width(width),
                )
            })
            .inner;
        if response.has_focus() {
            self.drafts
                .insert(node.id.clone(), Draft::Text(draft.clone()));
        } else {
            self.drafts.remove(&node.id);
        }
        (response, draft)
    }

    fn choice(&mut self, ui: &mut egui::Ui, node: &Node, p: &ChoiceProps) {
        let is_on = |option: &Opt| {
            if p.multi {
                p.values.contains(&option.key)
            } else {
                p.value == option.key
            }
        };
        let mut picked: Option<String> = None;
        match p.widget {
            ChoiceWidget::Menu if !p.multi => {
                ui.horizontal(|ui| {
                    if !node.label.is_empty() {
                        ui.weak(&node.label);
                    }
                    let current = p
                        .options
                        .iter()
                        .find(|o| o.key == p.value)
                        .map_or("", |o| o.label.as_str());
                    // named by its label, or by what it shows when it has none
                    let name = if node.label.is_empty() {
                        current
                    } else {
                        node.label.as_str()
                    };
                    egui::ComboBox::from_id_salt("menu")
                        .selected_text(current)
                        .width(ui.available_width().min(260.0))
                        .show_ui(ui, |ui| {
                            let mut group = "";
                            for option in &p.options {
                                if option.group != group {
                                    group = &option.group;
                                    if !group.is_empty() {
                                        ui.weak(group);
                                    }
                                }
                                let button = egui::Button::selectable(
                                    is_on(option),
                                    with_icon(&option.icon, &option.label),
                                );
                                if ui.add_enabled(option.enabled, button).clicked() {
                                    picked = Some(option.key.clone());
                                }
                            }
                        })
                        .response
                        .widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name)
                        });
                });
            }
            ChoiceWidget::Radio if !p.multi => {
                if !node.label.is_empty() {
                    ui.weak(&node.label);
                }
                for option in &p.options {
                    ui.add_enabled_ui(option.enabled, |ui| {
                        if ui.radio(is_on(option), option.label.as_str()).clicked() {
                            picked = Some(option.key.clone());
                        }
                    });
                }
            }
            _ => {
                ui.horizontal_wrapped(|ui| {
                    if !node.label.is_empty() {
                        ui.weak(&node.label);
                    }
                    for option in &p.options {
                        let mut label = RichText::new(with_icon(&option.icon, &option.label));
                        if !option.color.is_empty() {
                            label = label.color(color_of(&option.color, ui.visuals().text_color()));
                        }
                        let button = egui::Button::selectable(is_on(option), label)
                            .frame_when_inactive(true);
                        if ui.add_enabled(option.enabled, button).clicked() {
                            picked = Some(option.key.clone());
                        }
                    }
                });
            }
        }
        let Some(key) = picked else {
            return;
        };
        if p.multi {
            let mut keys = p.values.clone();
            match keys.iter().position(|k| *k == key) {
                Some(i) => {
                    keys.remove(i);
                }
                None => keys.push(key),
            }
            self.change(&node.id, Value::List(keys), Phase::Commit);
        } else if key != p.value {
            self.change(&node.id, Value::Text(key), Phase::Commit);
        }
    }

    fn text(&mut self, ui: &mut egui::Ui, node: &Node, p: &TextProps) {
        ui.horizontal(|ui| {
            let name = (!node.label.is_empty()).then(|| ui.weak(&node.label).id);
            let width = ui.available_width().clamp(80.0, 260.0);
            let (response, text) = self.field(
                ui,
                node,
                &p.value,
                &p.placeholder,
                !p.error.is_empty(),
                width,
            );
            let response = match name {
                Some(name) => response.labelled_by(name),
                None => response,
            };
            let response = hover(
                response,
                if p.error.is_empty() {
                    &node.help
                } else {
                    &p.error
                },
            );
            if response.changed() && p.live {
                if p.debounce_ms > 0 {
                    // told after a pause in the typing
                    *self.waiting = Some((
                        node.id.clone(),
                        text.clone(),
                        self.now + f64::from(p.debounce_ms) / 1000.0,
                    ));
                } else {
                    self.change(&node.id, Value::Text(text.clone()), Phase::Live);
                }
            }
            if response.lost_focus() && text != p.value {
                if self.waiting.as_ref().is_some_and(|w| w.0 == node.id) {
                    *self.waiting = None;
                }
                self.change(&node.id, Value::Text(text), Phase::Commit);
            }
        });
    }

    fn text_area(&mut self, ui: &mut egui::Ui, node: &Node, p: &TextAreaProps) {
        let name = (!node.label.is_empty()).then(|| ui.weak(&node.label).id);
        let mut draft = match self.drafts.get(&node.id) {
            Some(Draft::Text(t)) => t.clone(),
            _ => p.text.clone(),
        };
        let mut edit = egui::TextEdit::multiline(&mut draft)
            .desired_rows(p.rows.max(3) as usize)
            .desired_width(ui.available_width().min(520.0))
            .hint_text(p.placeholder.clone());
        if p.mono {
            edit = edit.code_editor();
        }
        let response = ui.add(edit);
        let response = match name {
            Some(name) => response.labelled_by(name),
            None => response,
        };
        if response.has_focus() {
            self.drafts
                .insert(node.id.clone(), Draft::Text(draft.clone()));
        } else {
            self.drafts.remove(&node.id);
        }
        if response.changed() && p.debounce_ms > 0 {
            *self.waiting = Some((
                node.id.clone(),
                draft.clone(),
                self.now + f64::from(p.debounce_ms) / 1000.0,
            ));
        }
        if response.lost_focus() && draft != p.text {
            if self.waiting.as_ref().is_some_and(|w| w.0 == node.id) {
                *self.waiting = None;
            }
            self.change(&node.id, Value::Text(draft), Phase::Commit);
        }
        for remark in &p.diagnostics {
            let tone = match remark.level {
                DiagLevel::Error => Tone::Error,
                DiagLevel::Warning => Tone::Warning,
                DiagLevel::Info => Tone::Muted,
            };
            let mut text = RichText::new(format!("{}  {}", remark.line, remark.message)).small();
            if let Some(color) = tone_color(ui, tone) {
                text = text.color(color);
            }
            ui.label(text);
        }
    }

    fn button(&mut self, ui: &mut egui::Ui, node: &Node, p: &ButtonProps) {
        if !p.menu.is_empty() {
            let title = with_icon(&p.icon, &p.title);
            ui.menu_button(title, |ui| {
                for item in &p.menu {
                    let button = egui::Button::new(with_icon(&item.icon, &item.label));
                    if ui.add_enabled(item.enabled, button).clicked() {
                        self.press(&node.id, &item.key);
                        ui.close();
                    }
                }
            });
            return;
        }
        // asked "sure?": the question is the button until pressed again
        let waiting = self
            .armed
            .as_ref()
            .is_some_and(|(id, until)| *id == node.id && *until > self.now);
        let title = if waiting {
            p.confirm.clone()
        } else {
            with_icon(&p.icon, &p.title)
        };
        let mut text = RichText::new(title);
        let mut button = match p.style {
            ButtonStyle::Primary => {
                text = text.color(Color32::WHITE);
                egui::Button::new(text).fill(PRIMARY)
            }
            ButtonStyle::Danger => {
                if let Some(red) = tone_color(ui, Tone::Error) {
                    text = text.color(red);
                }
                egui::Button::new(text)
            }
            ButtonStyle::Link => {
                text = text.color(ui.visuals().hyperlink_color).underline();
                egui::Button::new(text).frame(false)
            }
            ButtonStyle::Plain => egui::Button::new(text).frame(false),
            ButtonStyle::Default => egui::Button::new(text),
        };
        if p.style == ButtonStyle::Primary && !node.enabled {
            button = button.fill(PRIMARY.gamma_multiply(0.5));
        }
        let response = hover(ui.add(button), &node.help);
        if !response.clicked() {
            return;
        }
        if !p.confirm.is_empty() && !waiting {
            *self.armed = Some((node.id.clone(), self.now + CONFIRM_SECS));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(CONFIRM_SECS));
            return;
        }
        *self.armed = None;
        self.press(&node.id, "");
    }

    /// The system's file dialog; each picked file's path is its token.
    fn pick_files(&mut self, node: &Node, p: &FilePickProps) {
        let mut dialog = rfd::FileDialog::new();
        let extensions: Vec<&str> = p
            .accept
            .iter()
            .filter_map(|a| a.strip_prefix('.'))
            .collect();
        if !extensions.is_empty() {
            dialog = dialog.add_filter("", &extensions);
        }
        let picked = if p.multiple {
            dialog.pick_files().unwrap_or_default()
        } else {
            dialog.pick_file().into_iter().collect()
        };
        for path in picked {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            self.events.push(UiEvent::new(
                &node.id,
                EventKind::File {
                    token: path.to_string_lossy().into_owned(),
                    name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    size,
                },
            ));
        }
    }

    // -------------------------------------------------------------- output

    fn value(&mut self, ui: &mut egui::Ui, node: &Node, p: &ValueProps) {
        let shown = if p.unit.is_empty() {
            p.text.clone()
        } else {
            format!("{} {}", p.text, p.unit)
        };
        let mut text = RichText::new(shown);
        if let Some(color) = tone_color(ui, node.tone) {
            text = text.color(color);
        }
        match p.style {
            ValueStyle::Row => {
                ui.horizontal(|ui| {
                    ui.weak(&node.label);
                    ui.label(text.monospace());
                });
                if !p.detail.is_empty() {
                    ui.label(RichText::new(&p.detail).small().weak());
                }
            }
            ValueStyle::Card | ValueStyle::Big => {
                let content = |ui: &mut egui::Ui| {
                    ui.label(RichText::new(&node.label).small().weak());
                    ui.label(if p.style == ValueStyle::Big {
                        text.heading().strong()
                    } else {
                        text.strong()
                    });
                    if !p.detail.is_empty() {
                        ui.label(RichText::new(&p.detail).small().weak());
                    }
                };
                if p.style == ValueStyle::Card {
                    egui::Frame::group(ui.style()).show(ui, content);
                } else {
                    ui.vertical(content);
                }
            }
        }
    }

    fn notice(&mut self, ui: &mut egui::Ui, node: &Node, p: &NoticeProps) {
        let mut frame = egui::Frame::group(ui.style());
        if let Some(color) = tone_color(ui, node.tone).filter(|_| node.tone != Tone::Muted) {
            frame = frame.stroke(egui::Stroke::new(1.0, color));
        }
        frame.show(ui, |ui| {
            if !node.label.is_empty() {
                ui.strong(&node.label);
            }
            ui.add(egui::Label::new(RichText::new(&p.text).small()).wrap());
            if !p.actions.is_empty() {
                ui.horizontal(|ui| self.actions(ui, &node.id, p.actions.iter()));
            }
        });
    }

    fn table(&mut self, ui: &mut egui::Ui, node: &Node, p: &TableProps) {
        let align = |i: usize| match p.columns.get(i).map(|c| c.align) {
            Some(Align::End) => egui::Layout::right_to_left(egui::Align::Center),
            Some(Align::Center) => {
                egui::Layout::centered_and_justified(egui::Direction::LeftToRight)
            }
            _ => egui::Layout::left_to_right(egui::Align::Center),
        };
        egui::Grid::new("table")
            .striped(true)
            .spacing(egui::vec2(14.0, 3.0))
            .show(ui, |ui| {
                for (i, column) in p.columns.iter().enumerate() {
                    ui.with_layout(align(i), |ui| {
                        let sorted = p.sort == column.key;
                        let mark = if !sorted {
                            ""
                        } else if p.descending {
                            " ▼"
                        } else {
                            " ▲"
                        };
                        let title = RichText::new(format!("{}{mark}", column.title))
                            .small()
                            .weak();
                        if column.sortable {
                            if ui.add(egui::Button::new(title).frame(false)).clicked() {
                                self.events.push(UiEvent::new(
                                    &node.id,
                                    EventKind::Sort {
                                        column: column.key.clone(),
                                        descending: sorted && !p.descending,
                                    },
                                ));
                            }
                        } else {
                            ui.label(title);
                        }
                    });
                }
                ui.end_row();
                if p.rows.is_empty() && !p.empty.is_empty() {
                    ui.weak(&p.empty);
                    ui.end_row();
                }
                for row in &p.rows {
                    let picked = p.selection.contains(&row.key);
                    let color = tone_color(ui, row.tone);
                    for (i, cell) in row.cells.iter().enumerate() {
                        ui.with_layout(align(i), |ui| {
                            let mut text = RichText::new(cell);
                            if let Some(color) = color {
                                text = text.color(color);
                            }
                            if p.selectable {
                                if ui.add(egui::Button::selectable(picked, text)).clicked() {
                                    self.events.push(UiEvent::new(
                                        &node.id,
                                        EventKind::Select {
                                            keys: vec![row.key.clone()],
                                        },
                                    ));
                                }
                            } else {
                                ui.label(text);
                            }
                        });
                    }
                    ui.end_row();
                }
            });
    }

    // ------------------------------------------------------------ graphics

    fn graphic(&mut self, ui: &mut egui::Ui, node: &Node, p: &GraphicProps) {
        let [wx, wy, ww, wh] = p.world;
        if ww <= 0.0 || wh <= 0.0 {
            return;
        }
        let mut width = ui.available_width().min(900.0);
        if p.height > 0.0 {
            width = width.min(p.height * (ww / wh) as f32);
        }
        let size = egui::vec2(width, width * (wh / ww) as f32);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let scale = f64::from(rect.width()) / ww;
        let to_screen = |at: [f64; 2]| {
            egui::pos2(
                rect.left() + ((at[0] - wx) * scale) as f32,
                rect.top() + ((at[1] - wy) * scale) as f32,
            )
        };
        let to_world = |pos: egui::Pos2| {
            [
                wx + f64::from(pos.x - rect.left()) / scale,
                wy + f64::from(pos.y - rect.top()) / scale,
            ]
        };
        if let Some(base) = &p.base {
            let ppp = ui.ctx().pixels_per_point();
            let pixels = [
                (rect.width() * ppp).round() as u32,
                (rect.height() * ppp).round() as u32,
            ];
            let dark = ui.visuals().dark_mode;
            if let Some(texture) = self
                .pictures
                .get(ui.ctx(), self.session, base, pixels, dark)
            {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
            }
        }
        // what is drawn over the base, and the handles to grab
        let painter = ui.painter_at(rect);
        let text_color = ui.visuals().text_color();
        let mut grabbed = false;
        for (i, op) in p.overlay.iter().enumerate() {
            match op {
                DrawOp::Path {
                    points,
                    closed,
                    stroke,
                    fill,
                    width,
                    width_in,
                    ..
                } => {
                    let screen: Vec<egui::Pos2> = points.iter().map(|p| to_screen(*p)).collect();
                    let line = if *width_in == Space::Px {
                        *width as f32
                    } else {
                        (*width * scale) as f32
                    }
                    .max(if stroke.is_empty() { 0.0 } else { 1.0 });
                    let stroke = egui::Stroke::new(line, color_of(stroke, text_color));
                    if *closed {
                        let fill = if fill.is_empty() {
                            Color32::TRANSPARENT
                        } else {
                            color_of(fill, text_color)
                        };
                        painter.add(egui::Shape::closed_line(screen.clone(), stroke));
                        if fill != Color32::TRANSPARENT {
                            painter.add(egui::Shape::convex_polygon(
                                screen,
                                fill,
                                egui::Stroke::NONE,
                            ));
                        }
                    } else {
                        painter.add(egui::Shape::line(screen, stroke));
                    }
                }
                DrawOp::Circle {
                    at,
                    r,
                    r_in,
                    stroke,
                    fill,
                } => {
                    let radius = if *r_in == Space::Px {
                        *r as f32
                    } else {
                        (*r * scale) as f32
                    };
                    if !fill.is_empty() {
                        painter.circle_filled(to_screen(*at), radius, color_of(fill, text_color));
                    }
                    if !stroke.is_empty() {
                        painter.circle_stroke(
                            to_screen(*at),
                            radius,
                            egui::Stroke::new(1.0, color_of(stroke, text_color)),
                        );
                    }
                }
                DrawOp::Text {
                    at,
                    text,
                    size,
                    align,
                    color,
                } => {
                    let anchor = match align {
                        Align::Start => egui::Align2::LEFT_BOTTOM,
                        Align::Center => egui::Align2::CENTER_BOTTOM,
                        Align::End => egui::Align2::RIGHT_BOTTOM,
                    };
                    let font =
                        egui::FontId::proportional(if *size > 0.0 { *size as f32 } else { 11.0 });
                    painter.text(
                        to_screen(*at),
                        anchor,
                        text,
                        font,
                        color_of(color, text_color),
                    );
                }
                DrawOp::Image { .. } => {}
                DrawOp::Handle {
                    id,
                    at,
                    r,
                    label,
                    color,
                    draggable,
                    active,
                } => {
                    let radius = if *r > 0.0 { *r as f32 } else { 8.0 };
                    let center = to_screen(*at);
                    // a finger needs more room than is drawn
                    let hit = egui::Rect::from_center_size(
                        center,
                        egui::Vec2::splat((radius * 2.0).max(22.0)),
                    );
                    let sense = if *draggable {
                        egui::Sense::click_and_drag()
                    } else {
                        egui::Sense::click()
                    };
                    let handle = ui.interact(hit, ui.scope_id().with(("handle", i)), sense);
                    let fill = color_of(color, ui.visuals().selection.bg_fill);
                    painter.circle_filled(center, radius, fill);
                    if *active || handle.hovered() || handle.dragged() {
                        painter.circle_stroke(
                            center,
                            radius + 2.0,
                            egui::Stroke::new(1.5, text_color),
                        );
                    }
                    if !label.is_empty() {
                        painter.text(
                            center,
                            egui::Align2::CENTER_CENTER,
                            label,
                            egui::FontId::proportional(radius),
                            Color32::WHITE,
                        );
                    }
                    let phase = if handle.drag_started() {
                        Some(PointerPhase::Down)
                    } else if handle.dragged() {
                        Some(PointerPhase::Move)
                    } else if handle.drag_stopped() {
                        Some(PointerPhase::Up)
                    } else if handle.clicked() {
                        Some(PointerPhase::Tap)
                    } else {
                        None
                    };
                    if let (Some(phase), Some(pos)) =
                        (phase, handle.interact_pointer_pos().or(Some(center)))
                    {
                        grabbed = true;
                        let [x, y] = to_world(pos);
                        self.events.push(UiEvent::new(
                            &node.id,
                            EventKind::Handle {
                                handle: id.clone(),
                                phase,
                                x,
                                y,
                            },
                        ));
                    }
                }
            }
        }
        // a tap on empty space goes to the screen when it asks for taps
        if !grabbed && response.clicked() && matches!(p.claims, Claims::Tap | Claims::All) {
            if let Some(pos) = response.interact_pointer_pos() {
                let [x, y] = to_world(pos);
                self.events.push(UiEvent::new(
                    &node.id,
                    EventKind::Pointer {
                        phase: PointerPhase::Tap,
                        x,
                        y,
                        px_per_unit: scale,
                        button: 0,
                        mods: 0,
                    },
                ));
            }
        }
        if !p.alt.is_empty() {
            response.on_hover_text(&p.alt);
        }
    }
}

/// The node's explanation as a tooltip.
fn hover(response: egui::Response, help: &str) -> egui::Response {
    if help.is_empty() {
        response
    } else {
        response.on_hover_text(help)
    }
}
