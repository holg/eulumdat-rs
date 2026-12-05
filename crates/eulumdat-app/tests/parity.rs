//! `docs/parity.md`: where the move to shared screens stands.
//!
//! The page is written from what the code says: the screens of the registry
//! (their titles, the node kinds and engines they use), the web's older
//! components that are still to move (the ratchet's baseline), and what
//! each platform's renderer and shell do (declared below, next to an
//! exhaustive list of the protocol's effects, so a new effect cannot be
//! forgotten here).
//!
//! The test fails when the page is not what would be written now; rewrite
//! it with `PARITY=update cargo test -p eulumdat-app --test parity`.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use eulumdat_app::screens;
use eulumdat_app::ui::{Effect, Env, Kind, PROTOCOL};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository")
}

/// One of every effect. (The match below does not compile when the
/// protocol gets another one: add it here and to each shell's column.)
fn every_effect() -> Vec<Effect> {
    let all = vec![
        Effect::OpenFile {
            node: String::new(),
            accept: Vec::new(),
            multiple: false,
        },
        Effect::ReadFile {
            token: String::new(),
        },
        Effect::Fetch {
            id: String::new(),
            url: String::new(),
        },
        Effect::SaveFile {
            name: String::new(),
            mime: String::new(),
            resource: String::new(),
        },
        Effect::Share {
            name: String::new(),
            mime: String::new(),
            resource: String::new(),
        },
        Effect::Report {
            name: String::new(),
            typst: String::new(),
        },
        Effect::CopyText {
            text: String::new(),
        },
        Effect::OpenUrl { url: String::new() },
        Effect::Toast {
            text: String::new(),
            tone: Default::default(),
        },
        Effect::Store {
            key: String::new(),
            value: None,
        },
        Effect::Navigate {
            route: String::new(),
            link: Vec::new(),
        },
        Effect::SetLink { pairs: Vec::new() },
        Effect::intent(""),
    ];
    for effect in &all {
        match effect {
            Effect::OpenFile { .. }
            | Effect::ReadFile { .. }
            | Effect::Fetch { .. }
            | Effect::SaveFile { .. }
            | Effect::Share { .. }
            | Effect::Report { .. }
            | Effect::CopyText { .. }
            | Effect::OpenUrl { .. }
            | Effect::Toast { .. }
            | Effect::Store { .. }
            | Effect::Navigate { .. }
            | Effect::SetLink { .. }
            | Effect::Intent { .. } => {}
        }
    }
    all
}

/// An effect's name on the wire.
fn fx(effect: &Effect) -> String {
    serde_json::to_value(effect).expect("JSON")["fx"]
        .as_str()
        .expect("an effect has its name")
        .to_string()
}

struct Shell {
    name: &'static str,
    /// Where its renderer and shell live.
    code: &'static str,
    /// How it is known that it draws every node kind.
    kinds: &'static str,
    /// What it does for each effect, by the effect's wire name.
    effects: &'static [(&'static str, &'static str)],
    /// Engines of `viewport` nodes it hosts.
    engines: &'static [(&'static str, &'static str)],
    tests: &'static str,
}

const SHELLS: [Shell; 5] = [
    Shell {
        name: "Web (Leptos)",
        code: "`crates/eulumdat-wasm/src/screen` (renderer), `…/src/shell`",
        kinds: "all: a `match` on the kind without a wildcard",
        effects: &[
            ("open_file", "the browser's file dialog"),
            ("read_file", "the picked `File`"),
            ("fetch", "beside the app; any URL"),
            ("save_file", "a download"),
            ("share", "the share sheet; a download where files cannot be shared"),
            ("report", "Typst (wasm) in the browser, then a download"),
            ("copy_text", "the clipboard"),
            ("open_url", "a new tab"),
            ("toast", "at the foot of the page"),
            ("store", "localStorage, `eulumdat_<key>`"),
            ("navigate", "the page of one screen: another page. In the editor: the tool's tab, else its own page (`?screen=`), the web's demo pages"),
            ("set_link", "the address bar"),
            ("intent", "the host (the older view a fragment lives in)"),
        ],
        engines: &[
            ("light_scene", "the Light scene tab draws beside its panel; the TM-25 page's rays with the same engine (`eulumdat_rt::rays`, WebGPU) under the shared panel (not yet through a `viewport` node)"),
            ("bevy:*", "lazy bundles: the 3D Scene tab, the Skyglow and greenhouse pages; the 3D scene with its shared panel (not yet through a `viewport` node)"),
        ],
        tests: "`crates/eulumdat-wasm/checks` in a browser (real mouse and key input), in process and with `?wire=1`",
    },
    Shell {
        name: "SwiftUI",
        code: "`swift/CandelabraKit/Sources/CandelabraUI`",
        kinds: "all: a `switch` without default; the golden files are read with no kind unknown",
        effects: &[
            ("open_file", "the system's file importer"),
            ("read_file", "the picked URL, inside its security scope"),
            ("fetch", "the app's resources; any URL"),
            ("save_file", "the system's file exporter"),
            ("share", "the file exporter (a share sheet: not yet)"),
            ("report", "Typst in Rust (`makeReport`); where the PDF goes is the app's"),
            ("copy_text", "the pasteboard"),
            ("open_url", "the system"),
            ("toast", "`.toasts(of:)` on what fills the window"),
            ("store", "the app's defaults, `candelabra.kept.<key>`"),
            ("navigate", "the app shell (`AppShell`): the tool's screen"),
            ("set_link", "not kept (no address bar)"),
            ("intent", "the app: appearance, language, menus, the Light scene's, the globe's and the Bevy tools' hand-overs"),
        ],
        engines: &[
            ("light_scene", "a Metal layer drawn by Rust (`LightSceneSession`), a tool of the shell on the Mac, iPhone and iPad (frames on a thread of their own there); the TM-25 rays the same way (`RaySession`) (not yet through a `viewport` node)"),
            ("bevy:*", "`BevyView` in the app's view (Mac, iPhone, iPad): Skyglow, 3D scene (the greenhouse demo hosted but not offered: it draws nothing natively yet)"),
        ],
        tests: "`swift test` (the store against the real session; the golden files)",
    },
    Shell {
        name: "egui (desktop)",
        code: "`crates/candelabra-desktop`",
        kinds: "all: a `match` on the kind without a wildcard",
        effects: &[
            ("open_file", "the system's file dialog"),
            ("read_file", "the file at the picked path, handed over open (a stream: `Screen::stream`)"),
            ("fetch", "the app's asset folders (nothing from the net)"),
            ("save_file", "the system's save dialog"),
            ("share", "saved (a desktop shares a file by saving it)"),
            ("report", "Typst in Rust on a thread, then saved"),
            ("copy_text", "the clipboard"),
            ("open_url", "the system's browser"),
            ("toast", "at the foot of the window"),
            ("store", "`store.json` in the system's config folder"),
            ("navigate", "opens the screen"),
            ("set_link", "kept (no address bar)"),
            ("intent", "the app: appearance, language, the Light scene's, the globe's and the Bevy tools' hand-overs"),
        ],
        engines: &[
            ("light_scene", "a texture on the app's own wgpu device, a tool of the shell; the TM-25 rays the same way (`eulumdat_rt::rays`), drawn when something changed (not yet through a `viewport` node)"),
            ("bevy:*", "a second window of the app's event loop: Skyglow, 3D scene (GLDF 3D in the local build; the greenhouse demo hosted but not offered: it draws nothing natively yet)"),
        ],
        tests: "`cargo test -p candelabra-desktop` (real pointer and key input through the accessibility tree)",
    },
    Shell {
        name: "Compose (Android)",
        code: "`EulumdatAndroid/app/src/main/java/eu/trahe/candelabra/ui`",
        kinds: "all: a `when` on the kind with no other branch; the golden files are read with no kind unknown",
        effects: &[
            ("open_file", "the system's document picker"),
            ("read_file", "the picked content URI, handed over as an open file descriptor (`give_fd`; its bytes where the provider has none)"),
            ("fetch", "the APK's assets (nothing from the net)"),
            ("save_file", "the system's create-document dialog (an SVG picture as PNG when asked)"),
            ("share", "the share sheet, through the app's file provider"),
            ("report", "Typst in Rust (`startReport`), then the create-document dialog"),
            ("copy_text", "the clipboard"),
            ("open_url", "the system"),
            ("toast", "a system toast"),
            ("store", "the app's shared preferences, `candelabra.kept`"),
            ("navigate", "opens the screen (Back returns)"),
            ("set_link", "not kept (no address bar)"),
            ("intent", "the app: appearance, language, the Light scene's and the globe's hand-overs"),
        ],
        engines: &[
            ("light_scene", "a SurfaceView drawn by Rust (`LightSceneSession` on Vulkan or GL), a tool of the shell; the TM-25 rays the same way (`RaySession`) (not yet through a `viewport` node)"),
            ("bevy:*", "not yet"),
        ],
        tests: "`./gradlew testDebugUnitTest` (the golden files); `EulumdatAndroid/checks` drive the app with adb",
    },
    Shell {
        name: "ArkUI (HarmonyOS)",
        code: "`EulumdatHarmonyOS/Eulumdat/entry/src/main/ets/candelabra` (renderer, shell); `…/cpp/candelabra_napi.cpp` over the C surface `cnd_*`",
        kinds: "all: one branch per kind in `NodeView`; the ArkTS compiler checks the types",
        effects: &[
            ("open_file", "the system's document picker"),
            ("read_file", "the picked document URI"),
            ("fetch", "the app's raw files (nothing from the net)"),
            ("save_file", "the system's save dialog (an SVG picture as PNG when asked)"),
            ("share", "saved (a share sheet: not yet)"),
            ("report", "Typst in Rust on a worker thread (`cnd_report`), then the save dialog"),
            ("copy_text", "the pasteboard"),
            ("open_url", "the system (`openLink`)"),
            ("toast", "a system toast"),
            ("store", "the app's preferences, `candelabra.kept`"),
            ("navigate", "opens the screen (Back returns)"),
            ("set_link", "not kept (no address bar)"),
            ("intent", "the app: appearance, language"),
        ],
        engines: &[
            ("light_scene", "not yet"),
            ("bevy:*", "not yet; the TM-25 panel reads ray files itself there (`tm25-panel`, no 3D view of the rays)"),
        ],
        tests: "`scripts/build-harmonyos.sh` (compiled; not yet run on a device)",
    },
];

/// The web's older components by size: (file, lines).
fn legacy() -> Vec<(String, usize)> {
    let text = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/legacy_baseline.txt"),
    )
    .expect("the ratchet's baseline");
    let mut files: Vec<(String, usize)> = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let (file, lines) = l.rsplit_once(' ')?;
            Some((file.to_string(), lines.parse().ok()?))
        })
        .collect();
    files.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    files
}

fn page() -> String {
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Shared screens: where things stand\n");
    let _ = writeln!(
        w,
        "Written by `cargo test -p eulumdat-app --test parity` from the code (`PARITY=update` \
         rewrites it; the test fails when it is stale). Do not edit by hand.\n"
    );
    let _ = writeln!(
        w,
        "A tool's screen is written once (`crates/eulumdat-app/src/screens`) and drawn by one \
         renderer per platform; protocol v{PROTOCOL} is what crosses between them \
         (`crates/eulumdat-app/tests/golden`).\n"
    );

    // ---------------------------------------------------------- screens
    let _ = writeln!(w, "## Screens written once ({})\n", screens::ROUTES.len());
    let _ = writeln!(
        w,
        "| Route | Title | Nodes | Node kinds it uses | Engines |"
    );
    let _ = writeln!(w, "|---|---|---:|---|---|");
    let mut used = BTreeSet::new();
    for route in screens::ROUTES {
        let session =
            screens::open(route, Env::new("en"), &Vec::new()).expect("a registered screen");
        let nodes = session.snapshot().changed;
        let title = nodes
            .iter()
            .find_map(|n| match &n.kind {
                Kind::Screen(p) if !p.title.is_empty() => Some(p.title.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "(a fragment: its host gives the title)".into());
        let kinds: BTreeSet<&str> = nodes.iter().map(|n| n.kind.name()).collect();
        let engines: BTreeSet<String> = nodes
            .iter()
            .filter_map(|n| match &n.kind {
                Kind::Viewport(p) => Some(format!("`{}`", p.engine)),
                _ => None,
            })
            .collect();
        used.extend(kinds.iter().copied());
        let _ = writeln!(
            w,
            "| `{route}` | {title} | {} | {} | {} |",
            nodes.len(),
            kinds.into_iter().collect::<Vec<_>>().join(", "),
            if engines.is_empty() {
                "–".to_string()
            } else {
                engines.into_iter().collect::<Vec<_>>().join(", ")
            }
        );
    }
    let _ = writeln!(
        w,
        "\n(As each opens without a link. {} of the protocol's {} node kinds are used by them.)\n",
        used.len(),
        Kind::NAMES.len()
    );

    // -------------------------------------------------------- renderers
    let _ = writeln!(w, "## Renderers and shells\n");
    let _ = writeln!(w, "| | {} |", SHELLS.map(|s| s.name).join(" | "));
    let _ = writeln!(w, "|---|{}", "---|".repeat(SHELLS.len()));
    let _ = writeln!(w, "| Code | {} |", SHELLS.map(|s| s.code).join(" | "));
    let _ = writeln!(
        w,
        "| The {} node kinds | {} |",
        Kind::NAMES.len(),
        SHELLS.map(|s| s.kinds).join(" | ")
    );
    let _ = writeln!(w, "| Tested by | {} |", SHELLS.map(|s| s.tests).join(" | "));
    let _ = writeln!(
        w,
        "\nArkUI (HarmonyOS) is compiled, not yet run on a device.\n"
    );

    let _ = writeln!(w, "### What each does for a screen's effects\n");
    let _ = writeln!(w, "| Effect | {} |", SHELLS.map(|s| s.name).join(" | "));
    let _ = writeln!(w, "|---|{}", "---|".repeat(SHELLS.len()));
    for effect in every_effect() {
        let name = fx(&effect);
        let cells = SHELLS.map(|s| {
            s.effects
                .iter()
                .find(|(fx, _)| *fx == name)
                .map_or("**not declared**", |(_, how)| *how)
        });
        let _ = writeln!(w, "| `{name}` | {} |", cells.join(" | "));
    }

    let _ = writeln!(w, "\n### Engines of `viewport` nodes\n");
    let _ = writeln!(w, "| Engine | {} |", SHELLS.map(|s| s.name).join(" | "));
    let _ = writeln!(w, "|---|{}", "---|".repeat(SHELLS.len()));
    for engine in ["light_scene", "bevy:*"] {
        let cells = SHELLS.map(|s| {
            s.engines
                .iter()
                .find(|(e, _)| *e == engine)
                .map_or("–", |(_, how)| *how)
        });
        let _ = writeln!(w, "| `{engine}` | {} |", cells.join(" | "));
    }

    // ----------------------------------------------------------- legacy
    let files = legacy();
    let total: usize = files.iter().map(|f| f.1).sum();
    let _ = writeln!(w, "\n## Still to move: the web's older components\n");
    if files.is_empty() {
        let _ = writeln!(
            w,
            "None. Every Leptos view of the web is the renderer of shared screens \
             (`crates/eulumdat-wasm/src/screen`) or the web's shell \
             (`crates/eulumdat-wasm/src/shell`: its chrome and the hosts of its engines); \
             the ratchet (`crates/eulumdat-app/tests/legacy_ratchet.rs`) keeps it so."
        );
        return out;
    }
    let _ = writeln!(
        w,
        "{} files, {} lines of Leptos views (`crates/eulumdat-app/tests/legacy_baseline.txt`; the \
         ratchet lets the numbers only go down). The largest:\n",
        files.len(),
        total
    );
    let _ = writeln!(w, "| File | Lines |");
    let _ = writeln!(w, "|---|---:|");
    for (file, lines) in files.iter().take(25) {
        let _ = writeln!(w, "| `{file}` | {lines} |");
    }
    let rest: usize = files.iter().skip(25).map(|f| f.1).sum();
    if files.len() > 25 {
        let _ = writeln!(w, "| {} more | {rest} |", files.len() - 25);
    }
    out
}

#[test]
fn every_effect_is_declared_for_every_shell() {
    let names: BTreeSet<String> = every_effect().iter().map(fx).collect();
    assert_eq!(names.len(), every_effect().len(), "each effect once");
    for shell in &SHELLS {
        let declared: BTreeSet<String> =
            shell.effects.iter().map(|(fx, _)| fx.to_string()).collect();
        assert_eq!(declared, names, "{}", shell.name);
    }
}

/// The page describes the default build. A workspace test run unifies the
/// features the shells turn on (an IFC export button, the Help's pictures,
/// the Demo's templates): the screens are then not the page's, and this
/// comparison is left to `cargo test -p eulumdat-app`.
#[test]
fn the_page_is_what_the_code_says() {
    if cfg!(any(
        feature = "ifc-export",
        feature = "welcome-pictures",
        feature = "templates",
        feature = "vendor-spectra",
        feature = "gldf",
        feature = "lisp",
        feature = "gldf-lisp"
    )) {
        eprintln!("docs/parity.md describes the default build: compared without features only");
        return;
    }
    let path = repository().join("docs/parity.md");
    let now = page();
    if std::env::var("PARITY").is_ok_and(|v| v == "update") {
        std::fs::write(&path, &now).expect("docs/parity.md is written");
        eprintln!("wrote {}", path.display());
        return;
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        kept == now,
        "docs/parity.md is stale: PARITY=update cargo test -p eulumdat-app --test parity"
    );
}
