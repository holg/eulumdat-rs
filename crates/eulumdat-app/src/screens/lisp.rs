//! The Lisp console: AutoLISP (acadlisp, the interpreter of gldf.icu and
//! bimifc.de) on the app's luminaire, through `eulumdat-lisp`'s functions
//! (`LDT-…`, `APP-SHOW`, `CAMERA-…`) and the app's own `LDT-SAMPLE`.
//!
//! One Lisp environment per app ([`AppCtx::kept`](crate::app::AppCtx::kept)):
//! what a script defines stays for the next, and a console opened again
//! (after `APP-SHOW` showed another tool) has its history and code as they
//! were. Each run starts on the app's luminaire; what the script loads or
//! changes becomes the app's luminaire afterwards. What it asks of the app is
//! done then: `APP-SHOW` shows a tool, `LDT-SAVE` saves a file through the
//! shell; camera moves and pauses wait for a 3D view to play them (later:
//! scripted videos).

use crate::app::CandelabraExt;
use std::sync::{Arc, Mutex, MutexGuard};

use eulumdat_lisp::acadlisp::{Expr, ForeignContext, Interpreter};
use eulumdat_lisp::AppCommand;

use crate::ui::{fill, key_of, Cx, Effect, Env, LinkPairs, Opt, Resource, Screen, Tone, Ui};

/// One run: the code, what it printed, its value (or why it failed).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub code: String,
    pub output: String,
    pub value: Result<String, String>,
    /// What it asked of the app, said in words.
    pub said: Vec<String>,
}

/// The app's Lisp environment: the interpreter (made on the first run)
/// with its luminaire functions' state, the code being written, what was
/// run.
#[derive(Default)]
pub struct Console {
    lisp: Option<(Interpreter, eulumdat_lisp::Shared)>,
    /// The code in the editor.
    pub input: String,
    /// What was run, the newest last (200 at most).
    pub history: Vec<Entry>,
    /// Files scripts saved (`LDT-SAVE`): name and text, offered as
    /// resources.
    files: Vec<(String, String)>,
    /// Camera moves and pauses waiting for a 3D view.
    pub queued: Vec<AppCommand>,
}

/// The console screen: a view of the app's [`Console`].
#[derive(Clone)]
pub struct LispConsole {
    core: Arc<Mutex<Console>>,
}

/// Where the app keeps its console.
const KEPT: &str = "lisp-console";

/// Example scripts: key, the code.
const EXAMPLES: [(&str, &str); 4] = [
    ("info", "(LDT-INFO)"),
    ("scale", "(LDT-SCALE 1.1)\n(LDT-MAX)"),
    ("show", "(APP-SHOW \"diagrams\" \"view\" \"polar\")"),
    (
        "camera",
        "(CAMERA-SET 0 1.6 8  0 0 0)\n(SLEEP 500)\n(CAMERA-ANIMATE 6 3 6  0 0 0  2000)",
    ),
];

/// The app's samples as a function of the console: `(LDT-SAMPLE "id")`
/// (without an id: the road luminaire).
fn ldt_sample(state: &eulumdat_lisp::Shared, ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
    let id = match args.first() {
        Some(Expr::String(s)) => s.clone(),
        Some(Expr::Symbol(s)) => s.name().to_lowercase(),
        _ => "road-luminaire".to_string(),
    };
    let Some(l) = crate::demo::luminaire(&id) else {
        ctx.output
            .push(format!("(LDT-SAMPLE {id:?}): no such sample\n"));
        return Expr::Nil;
    };
    let mut s = eulumdat_lisp::state(state);
    s.ldt = Some((*l.ldt).clone());
    s.name = l.name.clone();
    s.changed = true;
    Expr::T
}

/// The interpreter: gldf.icu's GLDF functions (gldf-rs-lisp, where the
/// shell carries GLDF), the luminaire functions, the app's samples.
fn interpreter() -> (Interpreter, eulumdat_lisp::Shared) {
    #[cfg(feature = "gldf-lisp")]
    let mut interp = gldf_rs_lisp::create_gldf_interpreter();
    #[cfg(not(feature = "gldf-lisp"))]
    let mut interp = Interpreter::new();
    let state = eulumdat_lisp::register(&mut interp);
    let samples = state.clone();
    interp.register_fn("LDT-SAMPLE", move |ctx, args| {
        ldt_sample(&samples, ctx, args)
    });
    (interp, state)
}

/// A command as the script would have written it (what the console says
/// it waits with).
fn as_lisp(c: &AppCommand) -> String {
    // (as Lisp writes numbers: a point, no needless zeros)
    let n = |v: &f64| format!("{v}");
    let xyz = |v: &[f64; 3]| v.iter().map(n).collect::<Vec<_>>().join(" ");
    match c {
        AppCommand::CameraSet { eye, target } => {
            format!("(CAMERA-SET {}  {})", xyz(eye), xyz(target))
        }
        AppCommand::CameraAnimate {
            eye,
            target,
            duration_ms,
        } => format!(
            "(CAMERA-ANIMATE {}  {}  {})",
            xyz(eye),
            xyz(target),
            n(duration_ms)
        ),
        AppCommand::Sleep { duration_ms } => format!("(SLEEP {})", n(duration_ms)),
        AppCommand::Show { route, .. } => format!("(APP-SHOW {route:?})"),
        AppCommand::Save { name, .. } => format!("(LDT-SAVE {name:?})"),
    }
}

impl LispConsole {
    /// A console of its own (not the app's: tests, a second window).
    pub fn alone() -> Self {
        Self {
            core: Arc::new(Mutex::new(Console::default())),
        }
    }

    /// The app's console.
    pub fn of(env: &Env) -> Self {
        Self {
            core: env.app.kept::<Mutex<Console>>(KEPT),
        }
    }

    /// The console's state (for reading; a run goes through [`run`]).
    ///
    /// [`run`]: LispConsole::run
    pub fn console(&self) -> MutexGuard<'_, Console> {
        self.core.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Run `code` on the app's luminaire (and the app's GLDF product);
    /// do what it asks of the app.
    pub fn run(&mut self, code: &str, cx: &mut Cx<'_, Self>) {
        let code = code.trim().to_string();
        if code.is_empty() {
            return;
        }
        let luminaire = cx.env.app.luminaire();
        // (the console is let go before the app is told: a watcher may look)
        let (value, output, changed, commands, gldf) = {
            let mut console = self.console();
            let lisp = console.lisp.get_or_insert_with(interpreter);
            let (interp, shared) = (&mut lisp.0, &lisp.1);
            {
                // the script starts on the app's luminaire
                let mut s = eulumdat_lisp::state(shared);
                s.ldt = luminaire.as_ref().map(|l| (*l.ldt).clone());
                s.name = luminaire
                    .as_ref()
                    .map(|l| l.name.clone())
                    .unwrap_or_default();
                s.changed = false;
                s.commands.clear();
            }
            #[cfg(feature = "gldf-lisp")]
            gldf::before(interp, cx.env);
            let value = interp.eval_str(&code).map(|v| v.to_string());
            let output = interp.take_output();
            let (changed, commands) = {
                let mut s = eulumdat_lisp::state(shared);
                let changed = s
                    .changed
                    .then(|| s.ldt.clone().map(|l| (s.name.clone(), l)))
                    .flatten();
                (changed, std::mem::take(&mut s.commands))
            };
            #[cfg(feature = "gldf-lisp")]
            let gldf = gldf::taken(interp);
            #[cfg(not(feature = "gldf-lisp"))]
            let gldf = ();
            (value, output, changed, commands, gldf)
        };
        // what it loaded or changed is the app's luminaire now
        if let Some((name, ldt)) = changed {
            let name = if name.is_empty() {
                "script.ldt".to_string()
            } else {
                name
            };
            cx.env
                .app
                .set_luminaire(crate::app::Luminaire::from_ldt(name, ldt));
        }
        let t = &cx.env.locale.ui.lisp;
        let mut said = Vec::new();
        let mut effects = Vec::new();
        // what it did to the GLDF product: through the GLDF editor's reducer
        #[cfg(feature = "gldf-lisp")]
        said.extend(gldf::after(gldf, cx.env));
        #[cfg(not(feature = "gldf-lisp"))]
        let () = gldf;
        let mut console = self.console();
        for c in commands {
            match c {
                AppCommand::Show { route, link } => {
                    said.push(fill(&t.shown, &[("{route}", route.clone())]));
                    effects.push(Effect::Navigate { route, link });
                }
                AppCommand::Save { name, text } => {
                    said.push(fill(&t.saved, &[("{name}", name.clone())]));
                    console.files.push((name.clone(), text));
                    effects.push(Effect::SaveFile {
                        name,
                        mime: "text/plain".into(),
                        resource: format!("file{}", console.files.len() - 1),
                    });
                }
                other => {
                    said.push(fill(&t.queued, &[("{what}", as_lisp(&other))]));
                    console.queued.push(other);
                }
            }
        }
        console.history.push(Entry {
            code,
            output,
            value,
            said,
        });
        // a long session keeps the last 200 runs
        if console.history.len() > 200 {
            console.history.remove(0);
        }
        drop(console);
        for e in effects {
            cx.effect(e);
        }
    }
}

/// GLDF in the console: gldf-rs-lisp's functions read the app's GLDF
/// product (the GLDF editor's document) and their edits are the editor's
/// reducer actions, applied to that document.
#[cfg(feature = "gldf-lisp")]
mod gldf {
    use std::collections::HashMap;

    use eulumdat_lisp::acadlisp::Interpreter;
    use gldf_rs_lisp::{GldfState as LispState, SceneCommand};

    use crate::app::CandelabraExt;
    use crate::screens::gldf::doc_of;
    use crate::ui::{fill, Env};

    /// The files a script names (`{"@file":"name"}`): the luminaire in
    /// work as `luminaire.ldt`, else (natively) a path.
    struct Files(HashMap<String, Vec<u8>>);

    impl gldf_rs_editor::FileResolver for Files {
        fn resolve(&self, path: &str) -> anyhow::Result<Vec<u8>> {
            if let Some(bytes) = self.0.get(path) {
                return Ok(bytes.clone());
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                std::fs::read(path).map_err(|e| anyhow::anyhow!("{path}: {e}"))
            }
            #[cfg(target_arch = "wasm32")]
            {
                Err(anyhow::anyhow!("file not provided: {path}"))
            }
        }
    }

    /// The product the script sees: the editor's, when one is open.
    pub(super) fn before(interp: &mut Interpreter, env: &Env) {
        let Some(state) = interp.user_data.downcast_mut::<LispState>() else {
            return;
        };
        let doc = doc_of(env);
        let doc = doc.lock().unwrap_or_else(|e| e.into_inner());
        state.product = doc.open.then(|| doc.state.product.clone());
        state.log.clear();
    }

    /// What the GLDF functions asked for.
    pub(super) fn taken(interp: &mut Interpreter) -> Vec<SceneCommand> {
        interp
            .user_data
            .downcast_mut::<LispState>()
            .map(|s| std::mem::take(&mut s.log))
            .unwrap_or_default()
    }

    /// Apply the edits to the editor's document; what to say.
    pub(super) fn after(commands: Vec<SceneCommand>, env: &Env) -> Vec<String> {
        let t = &env.locale.ui.lisp;
        let mut said = Vec::new();
        if commands.is_empty() {
            return said;
        }
        let mut files = HashMap::new();
        if let Some(l) = env.app.luminaire() {
            files.insert("luminaire.ldt".to_string(), l.ldt.to_ldt().into_bytes());
        }
        let files = Files(files);
        let doc = doc_of(env);
        let mut doc = doc.lock().unwrap_or_else(|e| e.into_inner());
        let mut edits = 0;
        for c in commands {
            match c {
                SceneCommand::EditorAction { action_json } => {
                    let action = serde_json::from_str::<serde_json::Value>(&action_json)
                        .map_err(|e| e.to_string())
                        .and_then(|mut v| {
                            gldf_rs_editor::expand_file_refs(&mut v, &files)
                                .map_err(|e| format!("{e:#}"))?;
                            serde_json::from_value::<gldf_rs_editor::GldfAction>(v)
                                .map_err(|e| e.to_string())
                        });
                    match action {
                        Ok(action) => {
                            if !doc.open {
                                doc.open = true;
                                doc.name = "product.gldf".into();
                            }
                            doc.state.apply(action);
                            doc.rev += 1;
                            edits += 1;
                            if let Some(e) = doc.state.last_error.clone() {
                                said.push(format!("GLDF: {e}"));
                            }
                        }
                        Err(e) => said.push(format!("GLDF: {e}")),
                    }
                }
                SceneCommand::WizardApply { draft_json } => {
                    let draft = serde_json::from_str::<serde_json::Value>(&draft_json)
                        .map_err(|e| e.to_string())
                        .and_then(|mut v| {
                            gldf_rs_editor::expand_file_refs(&mut v, &files)
                                .map_err(|e| format!("{e:#}"))?;
                            serde_json::from_value::<gldf_rs_editor::WizardDraft>(v)
                                .map_err(|e| e.to_string())
                        });
                    match draft {
                        Ok(draft) => {
                            gldf_rs_editor::apply_wizard(&mut doc.state, &draft);
                            doc.open = true;
                            if doc.name.is_empty() {
                                doc.name = "product.gldf".into();
                            }
                            doc.rev += 1;
                            edits += 1;
                        }
                        Err(e) => said.push(format!("GLDF: {e}")),
                    }
                }
                SceneCommand::NeedFiles { names } => {
                    said.push(format!("GLDF: {}", names.join(", ")));
                }
                other => said.push(fill(&t.queued, &[("{what}", format!("{other:?}"))])),
            }
        }
        if edits > 0 {
            said.push(fill(&t.gldf_edits, &[("{n}", edits.to_string())]));
        }
        said
    }
}

impl Screen for LispConsole {
    const ROUTE: &'static str = "lisp-console";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let console = Self::of(env);
        if let Some((_, code)) = link.iter().find(|(k, _)| k == "code") {
            console.console().input = code.clone();
        }
        console
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.lisp;
        let console = self.console();
        ui.screen().title(&t.title);
        ui.hint(&t.intro).id("intro");
        // the files scripts saved, for the shell to fetch
        for (i, (_, text)) in console.files.iter().enumerate() {
            let text = text.clone();
            ui.resource(
                &format!("file{i}"),
                key_of(&(i, text.len())),
                move |_, _| Resource::text(text.clone()),
            );
        }
        // what was run
        ui.group("history", |ui| {
            if console.history.is_empty() {
                ui.hint(&t.nothing).id("nothing");
            }
            for (i, e) in console.history.iter().enumerate() {
                ui.group(&format!("r{i}"), |ui| {
                    ui.mono(format!("> {}", e.code)).id("code");
                    if !e.output.trim().is_empty() {
                        ui.mono(e.output.trim_end()).id("output");
                    }
                    match &e.value {
                        Ok(v) => {
                            ui.mono(fill(&t.value, &[("{value}", v.clone())]))
                                .id("value")
                                .tone(Tone::Good);
                        }
                        Err(why) => {
                            ui.mono(why).id("value").tone(Tone::Error);
                        }
                    }
                    for (j, s) in e.said.iter().enumerate() {
                        ui.hint(s).id(&format!("said{j}"));
                    }
                })
                .fact("ok", e.value.is_ok());
            }
        })
        .hook("lisp-history")
        .fact("runs", console.history.len());
        // the editor and what to do with it
        ui.text_area("code", "", &console.input)
            .mono()
            .rows(6)
            .debounce(200)
            .placeholder(&t.placeholder)
            .hook("lisp-code")
            .on_change(|m, text, _| m.console().input = text.to_string());
        let examples: Vec<Opt> = EXAMPLES
            .iter()
            .map(|(key, _)| {
                let label = match *key {
                    "info" => &t.example_info,
                    "scale" => &t.example_scale,
                    "show" => &t.example_show,
                    _ => &t.example_camera,
                };
                Opt::new(*key, label)
            })
            .collect();
        let has_history = !console.history.is_empty();
        drop(console);
        ui.row(|ui| {
            ui.button("run", &t.run)
                .primary()
                .hook("lisp-run")
                .on_press(|m, cx| {
                    let code = m.console().input.clone();
                    m.run(&code, cx);
                });
            ui.button("examples", &t.examples)
                .menu(examples)
                .on_item(|m, key, _| {
                    if let Some((_, code)) = EXAMPLES.iter().find(|(k, _)| *k == key) {
                        m.console().input = code.to_string();
                    }
                });
            ui.button("functions", &t.help).on_press(|m, cx| {
                let lines: Vec<String> = eulumdat_lisp::function_help()
                    .iter()
                    .map(|(_, line)| line.to_string())
                    .chain(std::iter::once(
                        "(LDT-SAMPLE \"road-luminaire\") one of the app's samples".to_string(),
                    ))
                    .chain(cfg!(feature = "gldf-lisp").then(|| {
                        "GLDF-NEW, GLDF-SET-NAME, GLDF-ADD-PHOTOMETRY \"luminaire.ldt\", \
                         GLDF-ADD-VARIANT, GLDF-MANUFACTURER … gldf.icu's GLDF functions \
                         (gldf-rs-lisp): their edits go to the GLDF editor"
                            .to_string()
                    }))
                    .collect();
                let functions = cx.env.locale.ui.lisp.functions.clone();
                m.console().history.push(Entry {
                    code: functions,
                    output: lines.join("\n"),
                    value: Ok("T".into()),
                    said: Vec::new(),
                });
            });
            ui.button("clear", &t.clear)
                .enabled(has_history)
                .on_press(|m, _| {
                    let mut console = m.console();
                    console.history.clear();
                    console.queued.clear();
                });
        })
        .wrap()
        .id("actions");
    }
}

#[cfg(test)]
mod tests;
