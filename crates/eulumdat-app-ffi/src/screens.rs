//! Screens of shared Rust (`eulumdat_app::ui`) for the native renderers
//! (SwiftUI; later Compose and ArkUI).
//!
//! A [`ScreenSession`] is one running screen. The renderer starts from
//! [`ScreenSession::snapshot`], sends what the user does with
//! [`ScreenSession::dispatch`] and applies the reply; a change the screen
//! makes by itself (its host brought new data) is announced through the
//! [`SessionObserver`], and fetched with [`ScreenSession::take_changes`].
//!
//! Everything crosses as JSON text, the protocol of `eulumdat_app::ui`:
//! an event `{"seq":7,"node":"placement/height","e":"change","value":2.5,
//! "phase":"live"}`, a reply `{"patch":{"rev":12,"ack":7,"root":"root",
//! "changed":[…],"removed":[…]},"effects":[…]}`. The session is thread
//! safe: a renderer may send from a queue of its own and never block its
//! UI thread.

use eulumdat_app::app::CandelabraExt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use eulumdat_app::ui::{DynSession, Effect, Env, Patch, Resource, Screen, Session, UiEvent};

use crate::job::{JobOutput, Work};
use crate::render::{render_svg_inked, RgbaImage};
use crate::CandelabraError;

/// Told when a screen changed without the renderer having asked: fetch
/// with [`ScreenSession::take_changes`]. Called on a Rust thread; hop to
/// your own.
#[uniffi::export(with_foreign)]
pub trait SessionObserver: Send + Sync {
    fn changed(&self);
}

/// A resource a node names (an SVG's text, a file's bytes).
#[derive(Debug, Clone, uniffi::Record)]
pub struct ResourceData {
    /// `image/svg+xml`, `application/pdf`, `image/x-rgba` (then `width` ×
    /// `height` straight RGBA in `bytes`) …
    pub mime: String,
    pub text: String,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Where a screen runs, as the shell says it.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct EnvSpec {
    lang: String,
    dark: bool,
    compact: bool,
    decimal_comma: bool,
    /// `"YYYY-MM-DD"`, the device's local date.
    today: String,
    caps: Vec<String>,
    /// The small values the app kept between runs (given when a screen
    /// opens; a later `set_env` leaves them as they are).
    stored: std::collections::BTreeMap<String, String>,
}

/// `{"lang":"de","dark":true,"compact":false,"today":"2026-12-02","caps":[],"stored":{}}`.
pub(crate) fn env_from_json(json: &str) -> Result<Env, CandelabraError> {
    let spec: EnvSpec = serde_json::from_str(json).map_err(|e| CandelabraError::InvalidInput {
        field: "env".into(),
        message: e.to_string(),
    })?;
    // a language's strings are read once
    static LOCALES: OnceLock<Mutex<HashMap<String, Arc<eulumdat_app::i18n::Locale>>>> =
        OnceLock::new();
    let lang = if spec.lang.is_empty() {
        "en"
    } else {
        spec.lang.as_str()
    };
    let locale = LOCALES
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .entry(lang.to_string())
        .or_insert_with(|| Arc::new(eulumdat_app::i18n::Locale::for_code(lang)))
        .clone();
    let mut env = Env::with_locale(lang, locale);
    env.dark = spec.dark;
    env.compact = spec.compact;
    env.decimal_comma = spec.decimal_comma;
    env.today = spec.today;
    env.caps = spec.caps;
    env.stored = spec.stored;
    // every screen of this process is a tool of the one app
    env.app = app();
    Ok(env)
}

/// Add `next` to the changes waiting in `waiting`.
fn merge(waiting: &mut Option<Patch>, next: Patch) {
    let Some(all) = waiting.as_mut() else {
        *waiting = Some(next);
        return;
    };
    all.rev = next.rev;
    all.ack = next.ack;
    for node in next.changed {
        all.removed.retain(|id| *id != node.id);
        match all.changed.iter_mut().find(|n| n.id == node.id) {
            Some(slot) => *slot = node,
            None => all.changed.push(node),
        }
    }
    for id in next.removed {
        all.changed.retain(|n| n.id != id);
        if !all.removed.contains(&id) {
            all.removed.push(id);
        }
    }
}

#[derive(serde::Serialize)]
struct Reply {
    patch: Patch,
    effects: Vec<Effect>,
}

struct Inner {
    session: Box<dyn DynSession>,
    /// Changes the renderer has not fetched yet.
    waiting: Option<Patch>,
    /// Effects for the shell that have not been fetched yet.
    effects: Vec<Effect>,
}

type AfterHook = Box<dyn Fn(&mut dyn DynSession) + Send>;
type EffectHook = Box<dyn Fn(&Effect) -> bool + Send>;

/// One running screen.
#[derive(uniffi::Object)]
pub struct ScreenSession {
    inner: Mutex<Inner>,
    observer: Mutex<Option<Arc<dyn SessionObserver>>>,
    /// Runs after every event: a host in Rust that follows the model (the
    /// Light scene's viewer follows its panel).
    after: Mutex<Option<AfterHook>>,
    /// An effect a host in Rust answers itself (true = done, the shell
    /// does not get it).
    effect_hook: Mutex<Option<EffectHook>>,
    /// Pro is sold in this shell and not bought (`eulumdat_app::tier`): a
    /// paid tool's save, share and report lead to the Pro screen.
    selling: std::sync::atomic::AtomicBool,
}

impl ScreenSession {
    pub(crate) fn new(mut session: Box<dyn DynSession>) -> Arc<Self> {
        Arc::new_cyclic(|this: &std::sync::Weak<Self>| {
            // work beside the UI runs on threads; when it has something new
            // the renderer is told, and fetches it with `take_changes`
            let this = this.clone();
            session.set_runner(eulumdat_app::ui::Runner::threads(move || {
                let observer = this
                    .upgrade()
                    .and_then(|s| s.observer.lock().ok().and_then(|o| o.clone()));
                if let Some(observer) = observer {
                    observer.changed();
                }
            }));
            Self {
                inner: Mutex::new(Inner {
                    session,
                    waiting: None,
                    effects: Vec::new(),
                }),
                observer: Mutex::new(None),
                after: Mutex::new(None),
                effect_hook: Mutex::new(None),
                selling: std::sync::atomic::AtomicBool::new(false),
            }
        })
    }

    /// Whether Pro is sold and not bought here (from the screen's `env`).
    fn sells(self: Arc<Self>, env: &Env) -> Arc<Self> {
        self.selling.store(
            eulumdat_app::tier::selling(env),
            std::sync::atomic::Ordering::Relaxed,
        );
        self
    }

    /// A screen with its model (a fragment whose host brings the state).
    #[cfg_attr(
        not(any(feature = "light-scene", feature = "globe", feature = "bevy-apps")),
        allow(dead_code)
    )]
    pub(crate) fn with_model<S: Screen>(env: Env, model: S) -> Arc<Self> {
        Self::new(Box::new(Session::with_model(env, model)))
    }

    // (the Light scene's panel follows its tracer)
    #[cfg_attr(not(feature = "light-scene"), allow(dead_code))]
    pub(crate) fn set_after(&self, hook: AfterHook) {
        *self.after.lock().unwrap() = Some(hook);
    }

    #[cfg_attr(not(any(feature = "light-scene", feature = "globe")), allow(dead_code))]
    pub(crate) fn set_effect_hook(&self, hook: EffectHook) {
        *self.effect_hook.lock().unwrap() = Some(hook);
    }

    /// What the screen asked for since the last look, minus what the Rust
    /// host answered itself.
    fn collect_effects(&self, inner: &mut Inner) {
        let fresh = inner.session.take_effects();
        if fresh.is_empty() {
            return;
        }
        let hook = self.effect_hook.lock().unwrap();
        let selling = self.selling.load(std::sync::atomic::Ordering::Relaxed);
        let route = inner.session.route();
        for effect in fresh {
            if hook.as_ref().is_some_and(|h| h(&effect)) {
                continue;
            }
            // (a paid tool's output where Pro is not bought: the Pro screen)
            let effect = eulumdat_app::tier::gated(selling, route, &effect).unwrap_or(effect);
            inner.effects.push(effect);
        }
    }

    fn reply(inner: &mut Inner) -> String {
        let (rev, ack) = (inner.session.rev(), inner.session.ack());
        let patch = inner.waiting.take().unwrap_or_else(|| Patch {
            rev,
            ack,
            root: eulumdat_app::ui::ROOT.to_string(),
            changed: Vec::new(),
            removed: Vec::new(),
        });
        let reply = Reply {
            patch,
            effects: std::mem::take(&mut inner.effects),
        };
        serde_json::to_string(&reply).unwrap_or_else(|_| "{}".into())
    }

    /// Change the model from a host in Rust (new data for the screen); the
    /// renderer is told when something shows.
    #[cfg_attr(
        not(any(feature = "light-scene", feature = "globe", feature = "bevy-apps")),
        allow(dead_code)
    )]
    pub(crate) fn update<S: Screen>(&self, change: impl FnOnce(&mut S)) {
        let tell = {
            let mut inner = self.inner.lock().unwrap();
            let Some(session) = inner.session.as_any_mut().downcast_mut::<Session<S>>() else {
                return;
            };
            let patch = session.update(|m, _| change(m));
            let shows = !patch.is_empty();
            if shows {
                merge(&mut inner.waiting, patch);
            }
            self.collect_effects(&mut inner);
            shows || !inner.effects.is_empty()
        };
        if tell {
            // outside the lock: the observer may fetch at once
            let observer = self.observer.lock().unwrap().clone();
            if let Some(observer) = observer {
                observer.changed();
            }
        }
    }

    /// Read the model from a host in Rust.
    pub(crate) fn read<S: Screen, R>(&self, read: impl FnOnce(&S) -> R) -> Option<R> {
        self.read_env(|m: &S, _| read(m))
    }

    /// Read the model and the screen's environment from a host in Rust.
    pub(crate) fn read_env<S: Screen, R>(&self, read: impl FnOnce(&S, &Env) -> R) -> Option<R> {
        let inner = self.inner.lock().unwrap();
        inner
            .session
            .as_any()
            .downcast_ref::<Session<S>>()
            .map(|s| read(s.model(), s.env()))
    }

    /// Read the model from a host in Rust (the tests do).
    #[cfg(test)]
    pub(crate) fn model<S: Screen, R>(&self, read: impl FnOnce(&S) -> R) -> Option<R> {
        let inner = self.inner.lock().unwrap();
        inner
            .session
            .as_any()
            .downcast_ref::<Session<S>>()
            .map(|s| read(s.model()))
    }
}

#[uniffi::export]
impl ScreenSession {
    /// The plan a designer's screen asks the Light scene to show
    /// (`intent`: `open_light_scene` or `open_floor_scene` with its
    /// argument as JSON): a `ScenePlan` as JSON for
    /// [`crate::light_scene::LightSceneSession::set_plan`]; `None` when
    /// this screen has none.
    pub fn scene_plan(&self, intent: String, arg: String) -> Option<String> {
        use eulumdat_app::screens::interior::InteriorDesigner;
        use eulumdat_app::screens::street::StreetDesigner;
        let plan = if intent == "open_floor_scene" {
            self.read_env(|m: &InteriorDesigner, env| m.floor.scene_plan(env))
                .flatten()
        } else if let Some(plan) = self.read(|m: &InteriorDesigner| m.scene_plan()) {
            plan
        } else if let Some(plan) =
            self.read(|m: &eulumdat_app::screens::outdoor::OutdoorDesigner| m.scene_plan())
        {
            plan
        } else if self.read(|_: &StreetDesigner| ()).is_some() {
            let arg: serde_json::Value = serde_json::from_str(&arg).ok()?;
            let ldt = app().luminaire()?.ldt;
            eulumdat_app::screens::street::scene_plan_of(&arg, &ldt)
        } else {
            None
        }?;
        serde_json::to_string(&plan).ok()
    }

    /// The screen's route id (`"light-scene-panel"` …).
    pub fn route(&self) -> String {
        self.inner.lock().unwrap().session.route().to_string()
    }

    /// The whole tree, as a reply whose patch holds every node. A renderer
    /// starts from it.
    pub fn snapshot(&self) -> String {
        let mut inner = self.inner.lock().unwrap();
        inner.waiting = Some(inner.session.snapshot());
        self.collect_effects(&mut inner);
        Self::reply(&mut inner)
    }

    /// An event from the renderer (JSON); gives the reply: what changed and
    /// what the screen asks its shell to do.
    pub fn dispatch(&self, event: String) -> Result<String, CandelabraError> {
        let event: UiEvent =
            serde_json::from_str(&event).map_err(|e| CandelabraError::InvalidInput {
                field: "event".into(),
                message: e.to_string(),
            })?;
        let mut inner = self.inner.lock().unwrap();
        let patch = inner.session.dispatch(event);
        if let Some(after) = self.after.lock().unwrap().as_ref() {
            after(inner.session.as_mut());
        }
        // an empty patch still carries the event's ack
        merge(&mut inner.waiting, patch);
        self.collect_effects(&mut inner);
        Ok(Self::reply(&mut inner))
    }

    /// What changed since the last reply (after the observer's `changed`):
    /// what a host in Rust changed, what work beside the UI brought.
    pub fn take_changes(&self) -> String {
        let mut inner = self.inner.lock().unwrap();
        let patch = inner.session.poll();
        if !patch.is_empty() {
            merge(&mut inner.waiting, patch);
        }
        self.collect_effects(&mut inner);
        Self::reply(&mut inner)
    }

    /// True while the screen works beside the UI (a job runs, or its
    /// result waits for [`ScreenSession::take_changes`]).
    pub fn working(&self) -> bool {
        self.inner.lock().unwrap().session.working()
    }

    /// Bytes for the screen: a file it asked to read (the effect
    /// `read_file` with a token: `name` is `"file:<token>"`), a fetched
    /// file (`fetch` with an id: `name` is the id). Empty when the shell
    /// could not get them. Gives the reply.
    pub fn give(&self, name: String, bytes: Vec<u8>) -> String {
        let mut inner = self.inner.lock().unwrap();
        let patch = inner.session.give(&name, bytes);
        merge(&mut inner.waiting, patch);
        self.collect_effects(&mut inner);
        Self::reply(&mut inner)
    }

    /// A file the screen asked to read (`read_file`: `name` = `file:<token>`)
    /// as an open file descriptor, `size` bytes (0: asked of the file): the
    /// session reads it, in pieces where the screen can (ray files), and
    /// closes it, so a big file never passes through the app's memory as
    /// one piece. Android: `ParcelFileDescriptor.detachFd()`; Apple: a
    /// `dup()` of a `FileHandle`'s descriptor. Gives the reply.
    pub fn give_fd(&self, name: String, fd: i32, size: u64) -> String {
        #[cfg(unix)]
        let stream: Option<(u64, eulumdat_app::ui::FileStream)> = {
            use std::os::fd::FromRawFd;
            // SAFETY: the shell hands the descriptor over (detached / a
            // dup): it is open and nothing else closes it.
            let file = unsafe { std::fs::File::from_raw_fd(fd) };
            let size = if size > 0 {
                size
            } else {
                file.metadata().map_or(0, |m| m.len())
            };
            let reader = std::io::BufReader::with_capacity(1 << 20, file);
            Some((size, Box::new(reader)))
        };
        #[cfg(not(unix))]
        let stream: Option<(u64, eulumdat_app::ui::FileStream)> = {
            let _ = (fd, size);
            None
        };
        let mut inner = self.inner.lock().unwrap();
        let patch = match stream {
            Some((size, reader)) => inner.session.give_stream(&name, size, reader),
            None => inner.session.give(&name, Vec::new()),
        };
        merge(&mut inner.waiting, patch);
        self.collect_effects(&mut inner);
        Self::reply(&mut inner)
    }

    /// Another language or appearance
    /// (`{"lang":"de","dark":true,"compact":false,"today":"2026-12-02","caps":[]}`);
    /// gives the reply.
    pub fn set_env(&self, env: String) -> Result<String, CandelabraError> {
        let env = env_from_json(&env)?;
        self.selling.store(
            eulumdat_app::tier::selling(&env),
            std::sync::atomic::Ordering::Relaxed,
        );
        let mut inner = self.inner.lock().unwrap();
        let patch = inner.session.set_env(env);
        merge(&mut inner.waiting, patch);
        Ok(Self::reply(&mut inner))
    }

    /// A resource a node names (a graphic's `base`, a document's `resource`,
    /// an image of an overlay).
    pub fn resource(&self, id: String) -> Option<ResourceData> {
        let resource = self.inner.lock().unwrap().session.resource(&id)?;
        Some(match resource {
            Resource::Text { mime, text } => ResourceData {
                mime,
                text,
                bytes: Vec::new(),
                width: 0,
                height: 0,
            },
            Resource::Bytes { mime, bytes } => ResourceData {
                mime,
                text: String::new(),
                bytes,
                width: 0,
                height: 0,
            },
            Resource::Rgba {
                width,
                height,
                pixels,
            } => ResourceData {
                mime: "image/x-rgba".into(),
                text: String::new(),
                bytes: pixels,
                width,
                height,
            },
        })
    }

    /// An SVG resource as pixels, `width` × `height`; what the SVG draws in
    /// `currentColor` gets `ink` (`"#9aa4b2"`: the text colour of the
    /// renderer's theme).
    pub fn rasterize(
        &self,
        id: String,
        width: u32,
        height: u32,
        ink: String,
    ) -> Result<RgbaImage, CandelabraError> {
        let resource = self.inner.lock().unwrap().session.resource(&id);
        match resource {
            Some(Resource::Text { mime, text }) if mime == "image/svg+xml" => {
                render_svg_inked(&text, width, height, &ink)
            }
            Some(other) => Err(CandelabraError::InvalidInput {
                field: "resource".into(),
                message: format!("{id} is {}, not an SVG", other.mime()),
            }),
            None => Err(CandelabraError::InvalidInput {
                field: "resource".into(),
                message: format!("no resource {id}"),
            }),
        }
    }

    /// An SVG resource as a PNG file, `scale` times its own size: what a
    /// `save_file` effect with `image/png` asks for when the resource is a
    /// picture drawn as SVG.
    pub fn picture_png(&self, id: String, scale: f32) -> Result<Vec<u8>, CandelabraError> {
        let resource = self.inner.lock().unwrap().session.resource(&id);
        match resource {
            Some(Resource::Text { mime, text }) if mime == "image/svg+xml" => {
                crate::render::svg_png(&text, scale)
            }
            Some(other) => Err(CandelabraError::InvalidInput {
                field: "resource".into(),
                message: format!("{id} is {}, not an SVG", other.mime()),
            }),
            None => Err(CandelabraError::InvalidInput {
                field: "resource".into(),
                message: format!("no resource {id}"),
            }),
        }
    }

    /// Make the PDF a `report` effect asks for: `typst` names the resource
    /// with its Typst source. The job's `bytes` are the PDF. Afterwards the
    /// shell tells the screen ([`ScreenSession::report_done`]).
    pub fn start_report(&self, typst: String) -> Result<Arc<Work>, CandelabraError> {
        let resource = self.inner.lock().unwrap().session.resource(&typst);
        let Some(Resource::Text { text: source, .. }) = resource else {
            return Err(CandelabraError::InvalidInput {
                field: "resource".into(),
                message: format!("no Typst source {typst}"),
            });
        };
        Ok(Work::spawn(move |ctx| {
            ctx.set_phase("compile");
            ctx.set_progress(0.1);
            let pdf =
                eulumdat_typst::compile_to_pdf(&source).map_err(|e| CandelabraError::Internal {
                    message: e.to_string(),
                })?;
            Ok(JobOutput {
                text: format!("{} kB", pdf.len() / 1024),
                bytes: pdf,
            })
        }))
    }

    /// The report was made (or not): the screen stops showing it as under
    /// way. Gives the reply.
    pub fn report_done(&self, ok: bool, error: String) -> String {
        let event = UiEvent::new(
            eulumdat_app::ui::ROOT,
            eulumdat_app::ui::EventKind::Data {
                name: "report".into(),
                data: serde_json::json!({"ok": ok, "error": error}),
            },
        );
        let mut inner = self.inner.lock().unwrap();
        let patch = inner.session.dispatch(event);
        merge(&mut inner.waiting, patch);
        self.collect_effects(&mut inner);
        Self::reply(&mut inner)
    }

    /// The screen's state as link keys (`scene=office&height=2.6`).
    pub fn link(&self) -> String {
        self.inner
            .lock()
            .unwrap()
            .session
            .link()
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&")
    }

    /// Who is told about changes the screen makes by itself (`None` stops
    /// it; do so when the renderer goes away).
    pub fn set_observer(&self, observer: Option<Arc<dyn SessionObserver>>) {
        *self.observer.lock().unwrap() = observer;
    }
}

/// The routes [`open_screen`] knows.
/// The protocol the screens of this library speak (`docs/ui-protocol.md`):
/// a renderer written for another one must not draw them.
#[uniffi::export]
pub fn screen_protocol() -> u32 {
    eulumdat_app::ui::PROTOCOL
}

/// What the tools of the app share (the luminaire in work, the sensors at
/// hand): one per process, carried by every screen's environment.
pub(crate) fn app() -> eulumdat_app::app::AppCtx {
    static APP: OnceLock<eulumdat_app::app::AppCtx> = OnceLock::new();
    APP.get_or_init(eulumdat_app::app::AppCtx::new).clone()
}

/// Open a file for the app (a document the system hands it, a file the
/// shell picked): a luminaire (EULUMDAT, IES, ATLA / TM-33) becomes the one
/// every tool works on, a sensor file joins the sensors, a spectrum is
/// attached to the luminaire, a project file becomes a project. Gives
/// `"luminaire"`, `"sensor"`, `"spectrum"`, `"project"` or `"model"` (an
/// L3D file: the L3D editor's document now, route `l3d`); every open screen
/// is refreshed.
#[uniffi::export]
pub fn app_open_file(name: String, bytes: Vec<u8>) -> Result<String, CandelabraError> {
    use eulumdat_app::app::Opened;
    match app().open_file(&name, &bytes) {
        Ok(Opened::Luminaire) => Ok("luminaire".into()),
        Ok(Opened::Sensor) => Ok("sensor".into()),
        Ok(Opened::Spectrum) => Ok("spectrum".into()),
        Ok(Opened::Project) => Ok("project".into()),
        Ok(Opened::Model) => Ok("model".into()),
        Err(message) => Err(CandelabraError::Parse { message }),
    }
}

/// Keep the user's projects as files in `folder` (the app's own folder,
/// e.g. Application Support/Candelabra/projects); opened files join the
/// project in use from now on. `lang`: what a new project is called.
#[uniffi::export]
pub fn app_use_project_folder(folder: String, lang: String) {
    let mut projects = eulumdat_app::projects::Projects::kept_in(std::sync::Arc::new(
        eulumdat_app::projects::Folder::new(folder),
    ));
    projects.untitled = eulumdat_app::i18n::Locale::for_code(&lang)
        .dashboard
        .projects
        .untitled;
    app().set_projects(projects);
}

/// The language the app's shell shows (what a new project is called).
#[uniffi::export]
pub fn app_set_language(lang: String) {
    let untitled = eulumdat_app::i18n::Locale::for_code(&lang)
        .dashboard
        .projects
        .untitled;
    app().update(|s| s.projects.untitled = untitled);
}

/// The name of the luminaire in work (a file's, a sample's), if any.
#[uniffi::export]
pub fn app_luminaire_name() -> Option<String> {
    app().luminaire().map(|l| l.name)
}

/// The tools a shell offers, in the order of its navigation, as JSON:
/// `[{"route":"diagrams","title":"Diagrams","icon":"📈","group":"analysis",
/// "about":"…","needs_luminaire":true}, …]` and the groups' headings
/// (`{"tools":[…],"groups":[{"id":"analysis","title":"Analysis"}, …]}`), in
/// the language of `env`. `developer`: with the renderer's gallery.
#[uniffi::export]
pub fn screen_catalog(env: String, developer: bool) -> Result<String, CandelabraError> {
    use eulumdat_app::screens::catalog::{catalog, shell_strings, Group};
    let env = env_from_json(&env)?;
    let groups: Vec<serde_json::Value> = Group::ALL
        .iter()
        .map(|g| serde_json::json!({"id": g, "title": g.title(&env)}))
        .collect();
    Ok(serde_json::json!({
        "tools": catalog(&env, developer),
        "groups": groups,
        "shell": shell_strings(&env),
    })
    .to_string())
}

#[uniffi::export]
pub fn screen_routes() -> Vec<String> {
    eulumdat_app::screens::ROUTES
        .iter()
        .map(|r| r.to_string())
        .collect()
}

/// A link ("k=v&k=v", with or without a leading # or ?) as the screens
/// take it.
pub(crate) fn link_pairs(link: &str) -> Vec<(String, String)> {
    link.trim_start_matches(['#', '?'])
        .split('&')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            Some((k.to_string(), v.to_string()))
        })
        .collect()
}

/// Open a screen by its route, in the state of a link
/// (`scene=office&mode=points`); `env` as for [`ScreenSession::set_env`].
#[uniffi::export]
pub fn open_screen(
    route: String,
    env: String,
    link: String,
) -> Result<Arc<ScreenSession>, CandelabraError> {
    let env = env_from_json(&env)?;
    let pairs = link_pairs(&link);
    let sells = env.clone();
    eulumdat_app::screens::open(&route, env, &pairs)
        .map(|session| ScreenSession::new(session).sells(&sells))
        .ok_or(CandelabraError::InvalidInput {
            field: "route".into(),
            message: route,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn a_file_opened_for_the_app_reaches_every_screen() {
        let env = r#"{"lang":"en"}"#.to_string();
        let catalog: serde_json::Value =
            serde_json::from_str(&screen_catalog(env.clone(), false).unwrap()).unwrap();
        // the Help first, then the luminaire's tools; the shell's own titles
        assert_eq!(catalog["tools"][0]["route"], "welcome");
        assert_eq!(catalog["tools"][1]["route"], "overview");
        assert_eq!(catalog["tools"][2]["route"], "projects");
        assert_eq!(catalog["tools"][3]["route"], "luminaire");
        assert!(catalog["groups"].as_array().unwrap().len() >= 4);
        assert_eq!(catalog["shell"]["quit"], "Quit Candelabra");
        let diagrams = open_screen("diagrams".into(), env.clone(), String::new()).unwrap();
        let ids = |reply: &str| -> Vec<String> {
            let reply: serde_json::Value = serde_json::from_str(reply).unwrap();
            reply["patch"]["changed"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n["id"].as_str().unwrap().to_string())
                .collect()
        };
        // (other tests of this process may have opened a luminaire already)
        let road = include_bytes!("../../eulumdat-scene/samples/road_luminaire.ldt");
        assert_eq!(
            app_open_file("road.ldt".into(), road.to_vec()).unwrap(),
            "luminaire"
        );
        assert_eq!(app_luminaire_name().as_deref(), Some("road.ldt"));
        // the screen that was open has news: its picture is there now
        let changed = ids(&diagrams.take_changes());
        assert!(changed.iter().any(|id| id == "diagram"), "{changed:?}");
        assert!(app_open_file("notes.txt".into(), b"hello".to_vec()).is_err());
    }

    #[cfg(feature = "light-scene")]
    #[test]
    fn a_designers_design_goes_to_the_light_scene() {
        let env = r#"{"lang":"en","caps":["light_scene"]}"#.to_string();
        let road = include_bytes!("../../eulumdat-scene/samples/road_luminaire.ldt");
        app_open_file("road.ldt".into(), road.to_vec()).unwrap();
        let interior = open_screen("interior".into(), env.clone(), String::new()).unwrap();
        let plan = interior
            .scene_plan("open_light_scene".into(), "null".into())
            .expect("the room as a plan");
        let scene = crate::light_scene::LightSceneSession::new();
        assert!(scene.set_plan(plan).is_ok());
        assert!(scene.set_plan("{".into()).is_err());
        // a screen without a design has none
        let diagrams = open_screen("diagrams".into(), env, String::new()).unwrap();
        assert!(diagrams
            .scene_plan("open_light_scene".into(), "null".into())
            .is_none());
    }

    struct Count(AtomicU32);
    impl SessionObserver for Count {
        fn changed(&self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn value(json: &str) -> serde_json::Value {
        serde_json::from_str(json).unwrap()
    }

    /// A PNG of 4 × 4 orange pixels.
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 4, 8, 6,
        0, 0, 0, 169, 241, 158, 126, 0, 0, 0, 18, 73, 68, 65, 84, 120, 218, 99, 56, 97, 35, 242,
        31, 25, 51, 144, 46, 0, 0, 109, 120, 33, 113, 12, 104, 181, 250, 0, 0, 0, 0, 73, 69, 78,
        68, 174, 66, 96, 130,
    ];

    #[test]
    fn a_file_given_and_work_beside_the_ui() {
        let s = open_screen(
            "picture-colours".into(),
            r#"{"lang":"en"}"#.into(),
            String::new(),
        )
        .unwrap();
        let seen = Arc::new(Count(AtomicU32::new(0)));
        s.set_observer(Some(seen.clone()));
        s.snapshot();
        // a picked file: the shell is asked to read it
        let reply = value(
            &s.dispatch(r#"{"seq":1,"node":"open","e":"file","token":"/tmp/x.png","name":"x.png","size":70}"#.into())
                .unwrap(),
        );
        assert_eq!(reply["effects"][0]["fx"], "read_file");
        assert_eq!(reply["effects"][0]["token"], "/tmp/x.png");
        // its bytes: decoded on a thread, the renderer is told when it is done
        s.give("file:/tmp/x.png".into(), PNG.to_vec());
        let mut shown = false;
        for _ in 0..300 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            if seen.0.load(Ordering::Relaxed) == 0 {
                continue;
            }
            let changes = value(&s.take_changes());
            let nodes = changes["patch"]["changed"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if let Some(picture) = nodes.iter().find(|n| n["id"] == "picture") {
                assert_eq!(
                    picture["p"]["world"],
                    serde_json::json!([0.0, 0.0, 4.0, 4.0])
                );
                assert_eq!(picture["p"]["base_kind"], "image");
                shown = true;
                break;
            }
        }
        assert!(shown, "the picture never came");
        let file = s.resource("file".into()).expect("the picture's file");
        assert_eq!(
            (file.mime.as_str(), file.bytes.len()),
            ("image/png", PNG.len())
        );
    }

    #[test]
    fn a_screen_over_the_bridge() {
        let env = r#"{"lang":"de","dark":true,"today":"2026-12-02"}"#;
        let s = open_screen(
            "light-scene-panel".into(),
            env.into(),
            "scene=office&quality=quick".into(),
        )
        .unwrap();
        assert_eq!(s.route(), "light-scene-panel");
        assert!(open_screen("nothing".into(), env.into(), String::new()).is_err());

        let first = value(&s.snapshot());
        let nodes = first["patch"]["changed"].as_array().unwrap();
        assert!(nodes.len() > 30);
        assert_eq!(nodes[0]["id"], "root");
        // German strings
        let quality = nodes.iter().find(|n| n["id"] == "quality").unwrap();
        assert_eq!(quality["label"], "Qualität");
        assert_eq!(quality["p"]["value"], "quick");

        // an event: only what changed comes back, with its ack
        let reply = value(
            &s.dispatch(
                r#"{"seq":3,"node":"placement/height","e":"change","value":2.2,"phase":"live"}"#
                    .into(),
            )
            .unwrap(),
        );
        assert_eq!(reply["patch"]["ack"], 3);
        let changed: Vec<&str> = reply["patch"]["changed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["id"].as_str().unwrap())
            .collect();
        assert_eq!(changed, ["placement/height"]);
        assert_eq!(reply["patch"]["changed"][0]["p"]["text"], "2.20");
        assert!(reply["effects"].as_array().unwrap().is_empty());
        assert!(s.dispatch("not json".into()).is_err());

        // an intent for the shell
        let reply = value(
            &s.dispatch(r#"{"seq":4,"node":"scene/save","e":"press"}"#.into())
                .unwrap(),
        );
        assert_eq!(reply["effects"][0]["fx"], "intent");
        assert_eq!(reply["effects"][0]["name"], "save_scene");

        // the legend as pixels
        s.dispatch(r#"{"seq":5,"node":"view/mode","e":"change","value":"isolux"}"#.into())
            .unwrap();
        let svg = s.resource("view/legend".into()).unwrap();
        assert_eq!(svg.mime, "image/svg+xml");
        assert!(svg.text.contains("currentColor"));
        let picture = s
            .rasterize("view/legend".into(), 472, 236, "#ff0000".into())
            .unwrap();
        assert_eq!((picture.width, picture.height), (472, 236));
        assert!(picture.pixels.chunks(4).any(|p| p[3] > 0));
        assert!(s
            .rasterize("nothing".into(), 10, 10, String::new())
            .is_err());

        // another language
        let reply = value(&s.set_env(r#"{"lang":"en"}"#.into()).unwrap());
        let quality = reply["patch"]["changed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "quality")
            .unwrap();
        assert_eq!(quality["label"], "Quality");
        assert_eq!(s.link(), "");
    }

    #[test]
    fn the_sensors_screen_and_its_report() {
        let env = r#"{"lang":"en","today":"2026-12-02"}"#;
        let s = open_screen(
            "sensors".into(),
            env.into(),
            "sensor=demo&sensorview=polar".into(),
        )
        .unwrap();
        let first = value(&s.snapshot());
        let nodes = first["patch"]["changed"].as_array().unwrap();
        assert!(nodes
            .iter()
            .any(|n| n["id"] == "split" && n["k"] == "split"));
        // the diagram: its SVG drawn with the colours of a native theme
        let diagram = nodes.iter().find(|n| n["id"] == "diagram").unwrap();
        assert_eq!(diagram["p"]["base"]["id"], "diagram");
        let picture = s
            .rasterize("diagram".into(), 560, 480, "#5b6472".into())
            .unwrap();
        assert!(picture.pixels.chunks(4).filter(|p| p[3] > 0).count() > 10_000);
        // the report: an effect, a job, the screen told when it is done
        let reply = value(
            &s.dispatch(r#"{"seq":1,"node":"report","e":"press"}"#.into())
                .unwrap(),
        );
        assert_eq!(reply["effects"][0]["fx"], "report");
        let typst = reply["effects"][0]["typst"].as_str().unwrap().to_string();
        let button = |reply: &serde_json::Value| {
            reply["patch"]["changed"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["id"] == "report")
                .map(|n| n["enabled"] != false)
        };
        assert_eq!(button(&reply), Some(false));
        let job = s.start_report(typst).unwrap();
        let pdf = pollster::block_on(job.wait()).unwrap();
        assert!(pdf.bytes.starts_with(b"%PDF") && pdf.bytes.len() > 20_000);
        let reply = value(&s.report_done(true, String::new()));
        assert_eq!(button(&reply), Some(true));
        assert!(s.start_report("nothing".into()).is_err());
        assert_eq!(s.link(), "sensor=demo&sensorview=polar&height=2");
    }

    #[test]
    fn a_host_in_rust_and_the_observer() {
        use eulumdat_app::screens::light_scene::LightScenePanel;
        let s = ScreenSession::with_model(env_from_json("{}").unwrap(), LightScenePanel::default());
        let seen = Arc::new(Count(AtomicU32::new(0)));
        s.set_observer(Some(seen.clone()));
        s.snapshot();
        // new data from the host: the renderer is told, and fetches
        s.update::<LightScenePanel>(|m| m.status.name = "Road luminaire".into());
        assert_eq!(seen.0.load(Ordering::Relaxed), 1);
        let reply = value(&s.take_changes());
        assert_eq!(reply["patch"]["changed"][0]["id"], "summary");
        // nothing new: nothing waiting, nobody told
        s.update::<LightScenePanel>(|m| m.status.name = "Road luminaire".into());
        assert_eq!(seen.0.load(Ordering::Relaxed), 1);
        assert!(value(&s.take_changes())["patch"]["changed"]
            .as_array()
            .unwrap()
            .is_empty());
        // changes add up until they are fetched
        s.update::<LightScenePanel>(|m| m.s.sensors = 2);
        s.update::<LightScenePanel>(|m| m.s.sensors = 0);
        let reply = value(&s.take_changes());
        let removed = reply["patch"]["removed"].as_array().map_or(0, Vec::len);
        let changed: Vec<String> = reply["patch"]["changed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["id"].as_str().unwrap().to_string())
            .collect();
        // what came and went in between is neither sent nor left behind
        assert!(
            !changed.iter().any(|id| id == "sensors/motion"),
            "{changed:?}"
        );
        assert!(removed <= 12);
        assert_eq!(s.model::<LightScenePanel, _>(|m| m.s.sensors), Some(0));
        // a host that answers an effect itself
        s.set_effect_hook(Box::new(
            |e| matches!(e, Effect::Intent { name, .. } if name == "restart_tracer"),
        ));
        let reply = value(
            &s.dispatch(r#"{"seq":1,"node":"light/restart","e":"press"}"#.into())
                .unwrap(),
        );
        assert!(reply["effects"].as_array().unwrap().is_empty());
        let reply = value(
            &s.dispatch(r#"{"seq":2,"node":"scene/save","e":"press"}"#.into())
                .unwrap(),
        );
        assert_eq!(reply["effects"].as_array().unwrap().len(), 1);
    }
}
