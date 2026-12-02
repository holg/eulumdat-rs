//! A screen and its running session: events in, patches out.
//!
//! A screen is plain data with three phases. `derive` refreshes what is
//! computed from the inputs (and is the only place that computes), `view`
//! describes the screen from the data (cheap, no computation), and the
//! handlers registered by `view` change the data when an event arrives.
//! After each event the session runs derive → view, compares the nodes with
//! the ones before and hands the renderer only what changed.

use std::any::Any;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use eulumdat_i18n::Locale;

use super::builder::{Build, Ui};
use super::effect::Effect;
use super::event::{EventKind, Phase, UiEvent, Value};
use super::node::{Kind, Node, NodeId, ScreenProps};
use super::patch::{Patch, Table};
use super::resource::Resource;

/// A screen's state as link keys (`[("scene", "office"), ("height", "2.6")]`).
pub type LinkPairs = Vec<(String, String)>;

/// The id of every screen's root node (reserved).
pub const ROOT: &str = "root";

/// Where a screen runs: language, appearance, what the platform can do.
#[derive(Clone)]
pub struct Env {
    pub locale: Arc<Locale>,
    /// Language code (`"en"`, `"de"`, `"zh"` …).
    pub lang: String,
    pub dark: bool,
    /// A narrow screen (a phone).
    pub compact: bool,
    /// Numbers read with a decimal comma.
    pub decimal_comma: bool,
    /// The local date, `"YYYY-MM-DD"` (shared code has no clock; the shell
    /// keeps it current).
    pub today: String,
    /// What the platform offers: `"webgpu"`, `"share"`, `"camera"` …
    pub caps: Vec<String>,
}

impl Env {
    pub fn new(lang: &str) -> Self {
        Self::with_locale(lang, Arc::new(Locale::for_code(lang)))
    }

    /// With strings that are already loaded.
    pub fn with_locale(lang: &str, locale: Arc<Locale>) -> Self {
        Self {
            locale,
            lang: lang.to_string(),
            dark: false,
            compact: false,
            decimal_comma: false,
            today: String::new(),
            caps: Vec::new(),
        }
    }

    pub fn with_caps(mut self, caps: &[&str]) -> Self {
        self.caps = caps.iter().map(|c| c.to_string()).collect();
        self
    }

    pub fn has(&self, cap: &str) -> bool {
        self.caps.iter().any(|c| c == cap)
    }
}

/// What a handler (or `derive`) can do besides changing the model.
pub struct Cx<'a, M: ?Sized> {
    pub env: &'a Env,
    /// The event's phase: `Live` while a slider is dragged or text typed.
    pub phase: Phase,
    pub(crate) effects: &'a mut Vec<Effect>,
    pub(crate) rejected: &'a mut Option<String>,
    pub(crate) _model: PhantomData<fn(&mut M)>,
}

impl<M: ?Sized> Cx<'_, M> {
    /// Ask the shell for something.
    pub fn effect(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    /// Ask the host of a fragment for something by name.
    pub fn intent(&mut self, name: &str) {
        self.effects.push(Effect::intent(name));
    }

    pub fn intent_with(&mut self, name: &str, arg: impl Into<serde_json::Value>) {
        self.effects.push(Effect::intent_with(name, arg));
    }

    /// What the user typed cannot be taken: the control keeps it, marked,
    /// with this message, until a value is accepted.
    pub fn reject(&mut self, message: impl Into<String>) {
        *self.rejected = Some(message.into());
    }

    /// The user is still at it (dragging, typing).
    pub fn live(&self) -> bool {
        self.phase == Phase::Live
    }

    /// The same context for a sub-model's handlers.
    pub fn scoped<S: ?Sized>(&mut self) -> Cx<'_, S> {
        Cx {
            env: self.env,
            phase: self.phase,
            effects: self.effects,
            rejected: self.rejected,
            _model: PhantomData,
        }
    }
}

/// One tool's screen: its data and how it shows.
pub trait Screen: Sized + Send + 'static {
    /// The screen's route id (`"light-scene"`, `"sensor"` …).
    const ROUTE: &'static str;

    /// A new screen from a link's keys.
    fn open(env: &Env, link: &LinkPairs) -> Self;

    /// Refresh what is computed from the inputs. Runs after every event,
    /// before `view`.
    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {}

    /// Describe the screen. No computation here: read the model.
    fn view(&self, ui: &mut Ui<'_, Self>);

    /// The state worth keeping in a link.
    fn link(&self) -> LinkPairs {
        Vec::new()
    }

    /// Data from the host for the screen itself (a viewport's status, the
    /// answer to an effect).
    fn data(&mut self, _name: &str, _data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {}
}

/// A handler a control registers: the model, the node as it stands (its
/// range, its options), the event.
pub type Handler<M> = Box<dyn Fn(&mut M, &Node, &UiEvent, &mut Cx<'_, M>) + Send>;

/// Makes a resource when a renderer asks for it.
pub type ResMaker<M> = Box<dyn Fn(&M, &Env) -> Resource + Send>;

/// A running screen.
pub struct Session<S: Screen> {
    env: Env,
    model: S,
    table: Table,
    handlers: HashMap<NodeId, Vec<Handler<S>>>,
    resources: HashMap<String, (u64, ResMaker<S>)>,
    /// Typed text a control's handler refused: (what was typed, why).
    rejected: HashMap<NodeId, (String, String)>,
    rev: u64,
    ack: u64,
    effects: Vec<Effect>,
}

impl<S: Screen> Session<S> {
    /// Open the screen and build its first tree.
    pub fn open(env: Env, link: &LinkPairs) -> Self {
        let model = S::open(&env, link);
        Self::with_model(env, model)
    }

    /// A session around a model made elsewhere (a fragment whose host
    /// brings the state).
    pub fn with_model(env: Env, model: S) -> Self {
        let mut session = Self {
            env,
            model,
            table: Table::default(),
            handlers: HashMap::new(),
            resources: HashMap::new(),
            rejected: HashMap::new(),
            rev: 0,
            ack: 0,
            effects: Vec::new(),
        };
        session.cycle();
        session
    }

    pub fn model(&self) -> &S {
        &self.model
    }

    pub fn env(&self) -> &Env {
        &self.env
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// The highest event `seq` seen.
    pub fn ack(&self) -> u64 {
        self.ack
    }

    /// The nodes as they stand.
    pub fn table(&self) -> &Table {
        &self.table
    }

    /// The whole tree (what a renderer starts from).
    pub fn snapshot(&self) -> Patch {
        Patch {
            rev: self.rev,
            ack: self.ack,
            root: self.table.root.clone(),
            changed: self.table.nodes.clone(),
            removed: Vec::new(),
        }
    }

    /// An event from the renderer; gives what changed.
    pub fn dispatch(&mut self, event: UiEvent) -> Patch {
        self.ack = self.ack.max(event.seq);
        let mut effects = std::mem::take(&mut self.effects);
        let mut rejected = None;
        {
            let phase = match &event.kind {
                EventKind::Change { phase, .. } => *phase,
                _ => Phase::Commit,
            };
            let mut cx = Cx {
                env: &self.env,
                phase,
                effects: &mut effects,
                rejected: &mut rejected,
                _model: PhantomData,
            };
            match (self.handlers.get(&event.node), self.table.get(&event.node)) {
                (Some(handlers), Some(node)) => {
                    for handler in handlers {
                        handler(&mut self.model, node, &event, &mut cx);
                    }
                }
                _ => {
                    if event.node == ROOT || event.node.is_empty() {
                        if let EventKind::Data { name, data } = &event.kind {
                            self.model.data(name, data, &mut cx);
                        }
                    }
                    // otherwise the node is gone (an event that was under
                    // way while the screen changed) or takes no events:
                    // dropped
                }
            }
        }
        self.effects = effects;
        if let EventKind::Change { value, .. } = &event.kind {
            match rejected {
                Some(why) => {
                    let typed = match value {
                        Value::Text(t) => t.clone(),
                        Value::Num(v) => v.to_string(),
                        _ => String::new(),
                    };
                    self.rejected.insert(event.node.clone(), (typed, why));
                }
                None => {
                    self.rejected.remove(&event.node);
                }
            }
        }
        self.cycle()
    }

    /// Change the model from the host (a fragment's inputs); gives what
    /// changed.
    pub fn update(&mut self, change: impl FnOnce(&mut S, &mut Cx<'_, S>)) -> Patch {
        let mut effects = std::mem::take(&mut self.effects);
        let mut rejected = None;
        {
            let mut cx = Cx {
                env: &self.env,
                phase: Phase::Commit,
                effects: &mut effects,
                rejected: &mut rejected,
                _model: PhantomData,
            };
            change(&mut self.model, &mut cx);
        }
        self.effects = effects;
        self.cycle()
    }

    /// Another language or appearance.
    pub fn set_env(&mut self, env: Env) -> Patch {
        self.env = env;
        self.cycle()
    }

    /// What the screen asked its shell to do since the last call.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// A resource a node named.
    pub fn resource(&self, id: &str) -> Option<Resource> {
        self.resources
            .get(id)
            .map(|(_, make)| make(&self.model, &self.env))
    }

    pub fn link(&self) -> LinkPairs {
        self.model.link()
    }

    fn cycle(&mut self) -> Patch {
        let mut effects = std::mem::take(&mut self.effects);
        let mut rejected = None;
        {
            let mut cx = Cx {
                env: &self.env,
                phase: Phase::Commit,
                effects: &mut effects,
                rejected: &mut rejected,
                _model: PhantomData,
            };
            self.model.derive(&mut cx);
        }
        self.effects = effects;

        let mut build = Build::new(Node::new(ROOT, Kind::Screen(ScreenProps::default())));
        {
            let mut ui = Ui::root(&mut build, &self.env);
            self.model.view(&mut ui);
        }
        // text a handler refused stays in its control, marked
        if !self.rejected.is_empty() {
            let nodes = &mut build.nodes;
            self.rejected.retain(|id, (typed, why)| {
                let Some(node) = nodes.iter_mut().find(|n| n.id == *id) else {
                    return false;
                };
                match &mut node.kind {
                    Kind::Number(p) => {
                        p.text = typed.clone();
                        p.error = why.clone();
                    }
                    Kind::Text(p) => {
                        p.value = typed.clone();
                        p.error = why.clone();
                    }
                    _ => return false,
                }
                true
            });
        }
        let table = Table::new(ROOT.to_string(), build.nodes);
        let (changed, removed) = table.diff(&self.table);
        if !changed.is_empty() || !removed.is_empty() {
            self.rev += 1;
        }
        self.table = table;
        self.handlers = build.handlers;
        self.resources = build.resources;
        Patch {
            rev: self.rev,
            ack: self.ack,
            root: ROOT.to_string(),
            changed,
            removed,
        }
    }
}

/// A session without its screen type: what the registry, the FFI and the
/// generic renderers hold.
pub trait DynSession: Send {
    fn route(&self) -> &'static str;
    fn snapshot(&self) -> Patch;
    fn dispatch(&mut self, event: UiEvent) -> Patch;
    fn set_env(&mut self, env: Env) -> Patch;
    fn take_effects(&mut self) -> Vec<Effect>;
    fn resource(&self, id: &str) -> Option<Resource>;
    fn link(&self) -> LinkPairs;
    fn rev(&self) -> u64;
    fn ack(&self) -> u64;
    /// The typed session (`Session<S>`), for a host that knows the screen.
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<S: Screen> DynSession for Session<S> {
    fn route(&self) -> &'static str {
        S::ROUTE
    }
    fn snapshot(&self) -> Patch {
        Session::snapshot(self)
    }
    fn dispatch(&mut self, event: UiEvent) -> Patch {
        Session::dispatch(self, event)
    }
    fn set_env(&mut self, env: Env) -> Patch {
        Session::set_env(self, env)
    }
    fn take_effects(&mut self) -> Vec<Effect> {
        Session::take_effects(self)
    }
    fn resource(&self, id: &str) -> Option<Resource> {
        Session::resource(self, id)
    }
    fn link(&self) -> LinkPairs {
        Session::link(self)
    }
    fn rev(&self) -> u64 {
        Session::rev(self)
    }
    fn ack(&self) -> u64 {
        Session::ack(self)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
