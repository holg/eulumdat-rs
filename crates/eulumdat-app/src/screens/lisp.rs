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

use std::sync::{Arc, Mutex, MutexGuard};

use eulumdat_lisp::acadlisp::{Expr, ForeignContext, Interpreter};
use eulumdat_lisp::{AppCommand, EulumdatState};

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

/// The app's Lisp environment: the interpreter (made on the first run),
/// the code being written, what was run.
#[derive(Default)]
pub struct Console {
    interp: Option<Interpreter>,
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
fn ldt_sample(ctx: &mut ForeignContext, args: &[Expr]) -> Expr {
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
    let Some(state) = ctx.user_data.downcast_mut::<EulumdatState>() else {
        return Expr::Nil;
    };
    state.ldt = Some((*l.ldt).clone());
    state.name = l.name.clone();
    state.changed = true;
    Expr::T
}

fn interpreter() -> Interpreter {
    let mut interp = eulumdat_lisp::create_interpreter();
    interp.register_fn("LDT-SAMPLE", ldt_sample);
    interp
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

    /// Run `code` on the app's luminaire; do what it asks of the app.
    pub fn run(&mut self, code: &str, cx: &mut Cx<'_, Self>) {
        let code = code.trim().to_string();
        if code.is_empty() {
            return;
        }
        let luminaire = cx.env.app.luminaire();
        // (the console is let go before the app is told: a watcher may look)
        let (value, output, changed, commands) = {
            let mut console = self.console();
            let interp = console.interp.get_or_insert_with(interpreter);
            if let Some(state) = eulumdat_lisp::state(interp) {
                // the script starts on the app's luminaire
                state.ldt = luminaire.as_ref().map(|l| (*l.ldt).clone());
                state.name = luminaire
                    .as_ref()
                    .map(|l| l.name.clone())
                    .unwrap_or_default();
                state.changed = false;
                state.commands.clear();
            }
            let value = interp.eval_str(&code).map(|v| v.to_string());
            let output = interp.take_output();
            let state = eulumdat_lisp::state(interp);
            let changed = state
                .as_ref()
                .filter(|s| s.changed)
                .and_then(|s| s.ldt.clone().map(|l| (s.name.clone(), l)));
            let commands = state
                .map(|s| std::mem::take(&mut s.commands))
                .unwrap_or_default();
            (value, output, changed, commands)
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
