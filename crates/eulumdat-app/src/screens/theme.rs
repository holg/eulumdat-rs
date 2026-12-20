//! The theme editor makes `theme.css` (`docs/theming.md`): a ready-made
//! look or an accent, a ground, a font, the corners; then every name of the
//! theme by itself, for either appearance; an existing theme file can be
//! opened to go on with it. What is set is written as the theme file, to
//! save or to copy.
//!
//! It is no tool of the catalogue: the File menu opens it where the shell
//! wears CSS ([`super::CAP_CSS_VARIABLES`], the web). The shell shows the
//! draft at once (intent [`intent::APPLY`]) and again at its next start (the
//! stored value [`key::CSS`]); nothing else is changed, and "Back to the
//! usual look" removes both.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod detail;
pub use detail::ReportStyle;

use super::CAP_CSS_VARIABLES;
use crate::theme_tokens;
use crate::ui::fmt::fill;
use crate::ui::node::{Column, Opt, Row, Tone};
use crate::ui::{key_of, Cx, Effect, Env, LinkPairs, Resource, Screen, Ui};

/// What the screen asks of its shell.
pub mod intent {
    /// `{"css": "<theme.css text>", "file": "<a theme file beside the app>"}`:
    /// wear the file (a look of the site's own; empty: none) and the text
    /// on top of it, over the build's own theme file.
    pub const APPLY: &str = "apply_theme";
}

/// The values the screen keeps between visits.
pub mod key {
    /// The editor's settings (JSON of [`super::Draft`]).
    pub const DRAFT: &str = "theme_draft";
    /// The theme file made from them: the shell wears it at its start.
    pub const CSS: &str = "theme_draft_css";
    /// The reports' look as set here (JSON of [`super::ReportStyle`]).
    pub const REPORT: &str = "theme_report";
}

/// The file's name beside the app.
pub const FILE: &str = "theme.css";

/// The group that lists every name.
const ALL: &str = "all";

/// How many names a group and a search list.
fn listed_names(group: &str, find: &str) -> usize {
    theme_tokens::tokens()
        .iter()
        .filter(|token| group == ALL || theme_tokens::group(&token.name) == group)
        .filter(|token| {
            find.is_empty()
                || token.name.contains(find)
                || theme_tokens::note(&token.name)
                    .to_lowercase()
                    .contains(find)
        })
        .count()
}

/// A ground: the page and what lies on it.
struct Ground {
    key: &'static str,
    background: &'static str,
    surface: &'static str,
}

const fn ground(key: &'static str, background: &'static str, surface: &'static str) -> Ground {
    Ground {
        key,
        background,
        surface,
    }
}

/// The usual look's own values (`docs/theming.md`), for the contrast shown.
struct Usual {
    accent: &'static str,
    on_accent: &'static str,
    text: &'static str,
    background: &'static str,
}

const LIGHT: Usual = Usual {
    accent: "#2563eb",
    on_accent: "#ffffff",
    text: "#1e293b",
    background: "#f8fafc",
};
const DARK: Usual = Usual {
    accent: "#60a5fa",
    on_accent: "#ffffff",
    text: "#f1f5f9",
    background: "#0f172a",
};

const ACCENTS_LIGHT: [&str; 6] = [
    "#0a7d4b", "#b45309", "#be123c", "#7c3aed", "#0e7490", "#111827",
];
const ACCENTS_DARK: [&str; 6] = [
    "#4fd39a", "#fbbf24", "#fb7185", "#a78bfa", "#22d3ee", "#e5e7eb",
];
const GROUNDS_LIGHT: [Ground; 4] = [
    ground("paper", "#faf7f2", "#fffdf9"),
    ground("mint", "#f1f6f3", "#ffffff"),
    ground("lilac", "#f5f3fb", "#ffffff"),
    ground("grey", "#eeeeee", "#fafafa"),
];
const GROUNDS_DARK: [Ground; 4] = [
    ground("black", "#000000", "#121212"),
    ground("forest", "#0c1512", "#15231d"),
    ground("brown", "#17120d", "#241c14"),
    ground("plum", "#15111f", "#211a30"),
];

/// Text on an accent: the darker of the two when white does not read.
const ON_LIGHT: &str = "#ffffff";
const ON_DARK: &str = "#0f172a";

/// Fonts to choose from (key, the stack).
const FONTS: [(&str, &str); 3] = [
    ("serif", "Georgia, \"Times New Roman\", serif"),
    (
        "rounded",
        "ui-rounded, \"SF Pro Rounded\", \"Nunito\", \"Varela Round\", system-ui, sans-serif",
    ),
    (
        "mono",
        "ui-monospace, \"SF Mono\", Menlo, Consolas, monospace",
    ),
];

/// The corner tokens and their usual sizes (px).
const CORNERS: [(&str, f64); 5] = [
    ("--radius-small", 4.0),
    ("--radius-medium", 6.0),
    ("--radius-large", 8.0),
    ("--radius-xlarge", 10.0),
    ("--radius-dialog", 12.0),
];

/// The colours of one appearance; empty = the usual.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// `#rrggbb`.
    pub accent: String,
    /// A ground's key.
    pub ground: String,
}

/// What the editor sets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    /// The name of a look of the site's own (`looks` in
    /// `candelabra.config.json`) worn under what is set here; empty = the
    /// build's own look.
    pub look: String,
    pub light: Look,
    pub dark: Look,
    /// A font's key; empty = the usual.
    pub font: String,
    /// Text size in percent of the usual.
    pub size: f64,
    /// Corners as a multiple of the usual (0 = square).
    pub corners: f64,
    /// Names of the theme set one by one: on top of everything above.
    pub tokens: Tokens,
    /// Rules of an opened theme file that set no name of the theme (hooks,
    /// `@import`s): kept as they are, written after the names.
    pub extra: String,
}

/// Values set by name: per appearance, and once for both.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tokens {
    pub light: BTreeMap<String, String>,
    pub dark: BTreeMap<String, String>,
    pub once: BTreeMap<String, String>,
}

impl Tokens {
    pub fn len(&self) -> usize {
        self.light.len() + self.dark.len() + self.once.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// What opening a theme file gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opened {
    /// Values taken.
    pub taken: usize,
    /// Names the theme does not have (left out).
    pub unknown: Vec<String>,
    /// Rules kept as they are.
    pub kept: usize,
}

/// `lines` with the values of `set` on top: a name set twice keeps the
/// later value, in the earlier place.
fn with_set(mut lines: Vec<String>, set: &BTreeMap<String, String>) -> Vec<String> {
    for (name, value) in set {
        let line = format!("{name}: {value};");
        let start = format!("{name}:");
        match lines.iter_mut().find(|l| l.starts_with(&start)) {
            Some(old) => *old = line,
            None => lines.push(line),
        }
    }
    lines
}

/// The rules of a style sheet at its top level: (selector or at-rule's
/// head, body between its braces; `None` for a statement ending in `;`).
fn rules(css: &str) -> Vec<(String, Option<String>)> {
    // without comments
    let mut text = String::new();
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        text.push_str(&rest[..at]);
        rest = rest[at..]
            .find("*/")
            .map_or("", |end| &rest[at + end + 2..]);
    }
    text.push_str(rest);
    let mut out = Vec::new();
    let mut head = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ';' => {
                if !head.trim().is_empty() {
                    out.push((head.trim().to_string(), None));
                }
                head.clear();
            }
            '{' => {
                let mut depth = 1;
                let mut body = String::new();
                for c in chars.by_ref() {
                    match c {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                    body.push(c);
                }
                out.push((head.trim().to_string(), Some(body)));
                head.clear();
            }
            _ => head.push(c),
        }
    }
    out
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            look: String::new(),
            light: Look::default(),
            dark: Look::default(),
            font: String::new(),
            size: 100.0,
            corners: 1.0,
            tokens: Tokens::default(),
            extra: String::new(),
        }
    }
}

/// `#rgb` or `#rrggbb` as its three parts, 0–1.
pub fn rgb(colour: &str) -> Option<[f64; 3]> {
    let hex = colour.trim().strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let part = |text: &str| u8::from_str_radix(text, 16).ok().map(|v| v as f64 / 255.0);
    match hex.len() {
        3 => {
            let one = |i: usize| part(&hex[i..i + 1].repeat(2));
            Some([one(0)?, one(1)?, one(2)?])
        }
        6 => Some([part(&hex[0..2])?, part(&hex[2..4])?, part(&hex[4..6])?]),
        _ => None,
    }
}

/// The contrast of two colours (parts 0–1) as WCAG 2 measures it (1–21).
pub fn contrast_of(a: [f64; 3], b: [f64; 3]) -> f64 {
    let luminance = |[r, g, b]: [f64; 3]| {
        let linear = |v: f64| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The contrast of two colours written as hex.
pub fn contrast(a: &str, b: &str) -> Option<f64> {
    Some(contrast_of(rgb(a)?, rgb(b)?))
}

/// The text colour that reads better on `accent`.
fn on_accent(accent: &str) -> &'static str {
    let light = contrast(accent, ON_LIGHT).unwrap_or(21.0);
    let dark = contrast(accent, ON_DARK).unwrap_or(1.0);
    if light >= dark {
        ON_LIGHT
    } else {
        ON_DARK
    }
}

impl Draft {
    /// A ready-made look.
    pub fn preset(id: &str) -> Option<Draft> {
        let look = |accent: &str, ground: &str| Look {
            accent: accent.into(),
            ground: ground.into(),
        };
        Some(match id {
            "usual" => Draft::default(),
            "forest" => Draft {
                light: look("#0a7d4b", "mint"),
                dark: look("#4fd39a", "forest"),
                ..Draft::default()
            },
            "workshop" => Draft {
                light: look("#b45309", "paper"),
                dark: look("#fbbf24", "brown"),
                corners: 0.5,
                ..Draft::default()
            },
            "rose" => Draft {
                light: look("#be123c", "lilac"),
                dark: look("#fb7185", "plum"),
                font: "rounded".into(),
                corners: 2.0,
                ..Draft::default()
            },
            "ink" => Draft {
                light: look("#111827", "grey"),
                dark: look("#e5e7eb", "black"),
                font: "serif".into(),
                corners: 0.0,
                ..Draft::default()
            },
            _ => return None,
        })
    }

    /// What a visitor wears who has chosen nothing: the site's own look
    /// when the config names one (`defaults.look`), else the build's.
    pub fn usual() -> Draft {
        Draft {
            look: crate::config::get().defaults.look.trim().to_string(),
            ..Draft::default()
        }
    }

    /// A look of the site's own, with nothing set on top.
    pub fn of_look(name: &str) -> Draft {
        Draft {
            look: name.trim().to_string(),
            ..Draft::default()
        }
    }

    /// The theme file of the site's look worn underneath, if any.
    pub fn look_file(&self) -> Option<String> {
        crate::config::get()
            .look_file(&self.look)
            .map(str::to_string)
    }

    pub const PRESETS: [&'static str; 5] = ["usual", "forest", "workshop", "rose", "ink"];

    /// The ready-made look these settings are, if any.
    pub fn preset_id(&self) -> &'static str {
        Self::PRESETS
            .into_iter()
            .find(|id| Self::preset(id).as_ref() == Some(self))
            .unwrap_or("")
    }

    fn look(&self, dark: bool) -> &Look {
        if dark {
            &self.dark
        } else {
            &self.light
        }
    }

    fn look_mut(&mut self, dark: bool) -> &mut Look {
        if dark {
            &mut self.dark
        } else {
            &mut self.light
        }
    }

    /// The lines of one appearance's block.
    fn colours(&self, dark: bool) -> Vec<String> {
        let look = self.look(dark);
        let mut lines = Vec::new();
        if rgb(&look.accent).is_some() {
            let accent = look.accent.trim();
            lines.push(format!("--primary-color: {accent};"));
            lines.push(
                "--primary-hover: color-mix(in srgb, var(--primary-color) 85%, black);".into(),
            );
            lines.push("--tab-active: var(--primary-color);".into());
            lines.push(format!("--on-primary: {};", on_accent(accent)));
        }
        let grounds: &[Ground] = if dark { &GROUNDS_DARK } else { &GROUNDS_LIGHT };
        if let Some(g) = grounds.iter().find(|g| g.key == look.ground) {
            lines.push(format!("--background: {};", g.background));
            lines.push(format!("--surface: {};", g.surface));
            lines.push(if dark {
                "--surface-elevated: color-mix(in srgb, var(--surface) 88%, white);".into()
            } else {
                "--surface-elevated: var(--surface);".to_string()
            });
            lines.push(
                "--border: color-mix(in srgb, var(--text-primary) 16%, var(--surface));".into(),
            );
            lines.push("--diagram-bg: var(--surface);".into());
            lines.push("--diagram-surface: var(--background);".into());
        }
        with_set(
            lines,
            if dark {
                &self.tokens.dark
            } else {
                &self.tokens.light
            },
        )
    }

    /// The settings a theme file holds: every name of the theme it sets, by
    /// appearance; other rules kept as they are.
    pub fn from_css(css: &str) -> (Draft, Opened) {
        let mut draft = Draft::default();
        let mut opened = Opened::default();
        let mut head = String::new();
        let mut extra = String::new();
        for (selector, body) in rules(css) {
            let Some(body) = body else {
                // (`@import`, `@charset`: before every rule)
                head.push_str(&selector);
                head.push_str(";\n");
                opened.kept += 1;
                continue;
            };
            let parts: Vec<&str> = selector.split(',').map(str::trim).collect();
            let root = |p: &&str| matches!(*p, ":root" | "html");
            let map = if parts.contains(&".theme-light")
                && parts.iter().all(|p| *p == ".theme-light" || root(p))
            {
                &mut draft.tokens.light
            } else if parts.iter().all(|p| *p == ".theme-dark") {
                &mut draft.tokens.dark
            } else if parts.iter().all(root) {
                &mut draft.tokens.once
            } else {
                extra.push_str(&format!("{selector} {{{body}}}\n"));
                opened.kept += 1;
                continue;
            };
            let mut others = Vec::new();
            for declaration in body.split(';') {
                let Some((name, value)) = declaration.split_once(':') else {
                    continue;
                };
                let (name, value) = (name.trim(), value.trim());
                if !name.starts_with("--") {
                    others.push(format!("{name}: {value};"));
                } else if theme_tokens::token(name).is_some() && theme_tokens::safe(value) {
                    map.insert(name.to_string(), value.to_string());
                    opened.taken += 1;
                } else if !opened.unknown.iter().any(|n| n == name) {
                    opened.unknown.push(name.to_string());
                }
            }
            if !others.is_empty() {
                extra.push_str(&format!("{selector} {{ {} }}\n", others.join(" ")));
                opened.kept += 1;
            }
        }
        draft.extra = format!("{head}{extra}");
        (draft, opened)
    }

    /// The statements of [`Draft::extra`] that must come first in a file
    /// (`@import`, `@charset`), and the rest.
    fn extra_parts(&self) -> (String, String) {
        let (mut first, mut rest) = (String::new(), String::new());
        for line in self.extra.lines() {
            let l = line.trim_start();
            if l.starts_with("@import") || l.starts_with("@charset") {
                first.push_str(line);
                first.push('\n');
            } else {
                rest.push_str(line);
                rest.push('\n');
            }
        }
        (first, rest)
    }

    /// The lines set once, for both appearances.
    fn once(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some((_, stack)) = FONTS.iter().find(|(key, _)| *key == self.font) {
            lines.push(format!("--font-family: {stack};"));
        }
        if (self.size - 100.0).abs() > 0.5 {
            lines.push(format!("--font-size: {:.0}%;", self.size));
        }
        if (self.corners - 1.0).abs() > 0.01 {
            for (name, px) in CORNERS {
                lines.push(format!("{name}: {}px;", (px * self.corners).round()));
            }
        }
        with_set(lines, &self.tokens.once)
    }

    /// The theme file; empty when nothing is set.
    pub fn css(&self) -> String {
        let blocks = [
            (":root", self.once()),
            (".theme-light", self.colours(false)),
            (".theme-dark", self.colours(true)),
        ];
        let (first, rest) = self.extra_parts();
        let mut css = first;
        for (selector, lines) in blocks {
            if lines.is_empty() {
                continue;
            }
            css.push_str(selector);
            css.push_str(" {\n");
            for line in lines {
                css.push_str("    ");
                css.push_str(&line);
                css.push('\n');
            }
            css.push_str("}\n");
        }
        css.push_str(&rest);
        css
    }

    /// The contrast of the text on the accent and of the text on the ground,
    /// for one appearance.
    pub fn contrasts(&self, dark: bool) -> (f64, f64) {
        let usual = if dark { &DARK } else { &LIGHT };
        let look = self.look(dark);
        let on = if rgb(&look.accent).is_some() {
            contrast(&look.accent, on_accent(&look.accent))
        } else {
            contrast(usual.accent, usual.on_accent)
        };
        let grounds: &[Ground] = if dark { &GROUNDS_DARK } else { &GROUNDS_LIGHT };
        let background = grounds
            .iter()
            .find(|g| g.key == look.ground)
            .map_or(usual.background, |g| g.background);
        (
            on.unwrap_or(1.0),
            contrast(usual.text, background).unwrap_or(1.0),
        )
    }
}

/// The screen's state.
#[derive(Clone, Default)]
pub struct ThemeEditor {
    pub draft: Draft,
    /// What is typed as an own accent (kept while it is no colour yet).
    own: String,
    copied: bool,
    /// The appearance whose names are edited; `None` = the one worn.
    side: Option<bool>,
    /// The group of names shown.
    group: String,
    /// The names' section is open.
    names_open: bool,
    /// A name whose typed value the file cannot hold.
    bad: String,
    /// A theme file being read: (its name, the token of its pick).
    reading: Option<(String, String)>,
    /// What the last opened file gave, or that it could not be read.
    opened: Option<(String, Result<Opened, ()>)>,
    /// Only names (or uses) holding this are listed.
    find: String,
    /// The look of the PDF reports.
    pub report: ReportStyle,
    /// A report colour whose typed value is none.
    report_bad: String,
    /// The sample report is being made.
    report_busy: bool,
}

impl ThemeEditor {
    /// The draft changed: kept, and worn by the shell at once.
    /// A theme file's text becomes the draft.
    pub fn open_css(&mut self, name: &str, css: &str, cx: &mut Cx<'_, Self>) {
        let (draft, opened) = Draft::from_css(css);
        if opened.taken == 0 && opened.kept == 0 {
            self.opened = Some((name.to_string(), Err(())));
            return;
        }
        self.draft = draft;
        self.own.clear();
        self.bad.clear();
        self.names_open = true;
        self.opened = Some((name.to_string(), Ok(opened)));
        self.changed(cx);
    }

    /// The reports' look changed: kept.
    fn report_changed(&mut self, cx: &mut Cx<'_, Self>) {
        if self.report.is_usual() {
            cx.store(key::REPORT, None);
        } else {
            let json = serde_json::to_string(&self.report).unwrap_or_default();
            cx.store(key::REPORT, Some(&json));
        }
    }

    fn changed(&mut self, cx: &mut Cx<'_, Self>) {
        self.copied = false;
        let css = self.draft.css();
        if self.draft == Draft::usual() {
            cx.store(key::DRAFT, None);
            cx.store(key::CSS, None);
        } else {
            let json = serde_json::to_string(&self.draft).unwrap_or_default();
            cx.store(key::DRAFT, Some(&json));
            cx.store(key::CSS, Some(&css));
        }
        cx.intent_with(
            intent::APPLY,
            serde_json::json!({ "css": css, "file": self.draft.look_file().unwrap_or_default() }),
        );
    }

    /// The file as it is saved: with a line on where it came from.
    pub fn file(&self) -> String {
        let css = self.draft.css();
        // (a look of the site's own underneath: its file first)
        let under = self
            .draft
            .look_file()
            .map(|file| format!("@import url(\"{file}\");\n"))
            .unwrap_or_default();
        if css.is_empty() && under.is_empty() {
            return "/* theme.css: nothing is set, the usual look. */\n".into();
        }
        format!("/* theme.css, made with the theme editor. Names: docs/theming.md */\n{under}{css}")
    }
}

impl Screen for ThemeEditor {
    const ROUTE: &'static str = "theme-editor";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let mut draft = env
            .stored(key::DRAFT)
            .and_then(|json| serde_json::from_str::<Draft>(json).ok())
            .unwrap_or_else(Draft::usual);
        // (a link shows a ready-made look: `preset=forest`)
        for (name, value) in link {
            if name == "preset" {
                if let Some(preset) = Draft::preset(value) {
                    draft = preset;
                } else if crate::config::get().look_file(value).is_some() {
                    draft = Draft::of_look(value);
                }
            }
        }
        draft.size = draft.size.clamp(85.0, 125.0);
        draft.corners = draft.corners.clamp(0.0, 2.0);
        // (a look the site no longer has)
        if draft.look_file().is_none() {
            draft.look.clear();
        }
        let report = env
            .stored(key::REPORT)
            .and_then(|json| serde_json::from_str::<ReportStyle>(json).ok())
            .unwrap_or_default();
        Self {
            draft,
            report,
            ..Self::default()
        }
    }

    fn data(&mut self, name: &str, _data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        // the shell is done with the sample report (made or not)
        if name == "report" {
            self.report_busy = false;
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some((file, token)) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        match String::from_utf8(bytes) {
            Ok(text) if !text.trim().is_empty() => self.open_css(&file, &text, cx),
            _ => self.opened = Some((file, Err(()))),
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &ui.locale().ui.theme_editor;
        let dark = env.dark;
        ui.screen().title(&t.title);
        ui.hint(&t.intro).id("intro");
        if !env.has(CAP_CSS_VARIABLES) {
            ui.notice("web_only", &t.web_only);
        }

        // ---- ready-made looks
        // (the build's own look, the site's own looks, then the built-in ones)
        let config = crate::config::get();
        let names = [
            &t.preset_usual,
            &t.preset_forest,
            &t.preset_workshop,
            &t.preset_rose,
            &t.preset_ink,
        ];
        let mut presets = vec![Opt::new("usual", &t.preset_usual)];
        presets.extend(
            config
                .looks
                .iter()
                .map(|l| Opt::new(format!("look:{}", l.name.trim()), l.name.trim())),
        );
        presets.extend(
            Draft::PRESETS
                .iter()
                .zip(names)
                .skip(1)
                .map(|(id, name)| Opt::new(*id, name)),
        );
        let chosen =
            if !self.draft.look.is_empty() && self.draft == Draft::of_look(&self.draft.look) {
                format!("look:{}", self.draft.look)
            } else {
                self.draft.preset_id().to_string()
            };
        ui.choice("preset", &t.presets, &chosen, presets)
            .chips()
            .hook("theme-presets")
            .on_change(|m, id, cx| {
                let picked = match id.strip_prefix("look:") {
                    Some(name) => crate::config::get()
                        .look_file(name)
                        .map(|_| Draft::of_look(name)),
                    None => Draft::preset(id),
                };
                if let Some(preset) = picked {
                    m.draft = preset;
                    m.own.clear();
                    m.changed(cx);
                }
            });

        // ---- an existing theme file, to go on with it
        ui.row(|ui| {
            ui.file_pick("open", &t.open)
                .accept(&[".css", "text/css", "text/plain"])
                .on_file(|m, file, cx| {
                    m.reading = Some((file.name.to_string(), file.token.to_string()));
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
            ui.hint(&t.open_hint).id("open_hint");
        })
        .wrap()
        .id("open_row");
        match &self.opened {
            Some((file, Ok(o))) => {
                let mut text = fill(
                    &t.opened,
                    &[("{n}", o.taken.to_string()), ("{file}", file.clone())],
                );
                if o.kept > 0 {
                    text.push(' ');
                    text.push_str(&fill(&t.opened_kept, &[("{n}", o.kept.to_string())]));
                }
                ui.notice("opened", text)
                    .tone(Tone::Good)
                    .fact("taken", o.taken)
                    .fact("kept", o.kept)
                    .fact("unknown", o.unknown.len());
                if !o.unknown.is_empty() {
                    ui.notice(
                        "opened_unknown",
                        fill(&t.opened_unknown, &[("{names}", o.unknown.join(", "))]),
                    )
                    .tone(Tone::Warning);
                }
            }
            Some((file, Err(()))) => {
                ui.notice(
                    "open_failed",
                    fill(&t.open_failed, &[("{file}", file.clone())]),
                )
                .tone(Tone::Warning);
            }
            None => {}
        }

        // ---- the colours of the appearance worn
        let look = self.draft.look(dark);
        let title = if dark {
            &t.colours_dark
        } else {
            &t.colours_light
        };
        ui.section("colours", title, |ui| {
            ui.hint(&t.appearance_hint).id("appearance_hint");
            let accents: &[&str] = if dark { &ACCENTS_DARK } else { &ACCENTS_LIGHT };
            let mut options = vec![Opt::new("usual", &t.usual)];
            options.extend(accents.iter().map(|hex| Opt::new(*hex, *hex).color(*hex)));
            let chosen = if look.accent.is_empty() {
                "usual"
            } else {
                look.accent.as_str()
            };
            ui.choice("accent", &t.accent, chosen, options)
                .chips()
                .on_change(move |m, key, cx| {
                    m.draft.look_mut(dark).accent = if key == "usual" {
                        String::new()
                    } else {
                        key.to_string()
                    };
                    m.own.clear();
                    m.changed(cx);
                });
            let typed = if self.own.is_empty() && !accents.contains(&look.accent.as_str()) {
                look.accent.as_str()
            } else {
                self.own.as_str()
            };
            ui.text("own", &t.own, typed)
                .placeholder("#0a7d4b")
                .on_change(move |m, text, cx| {
                    let text = text.trim();
                    m.own = text.to_string();
                    if rgb(text).is_some() {
                        m.draft.look_mut(dark).accent = text.to_lowercase();
                        m.own.clear();
                        m.changed(cx);
                    }
                });
            if !self.own.is_empty() {
                ui.notice("not_colour", &t.not_colour).tone(Tone::Warning);
            }
            let grounds: &[Ground] = if dark { &GROUNDS_DARK } else { &GROUNDS_LIGHT };
            let mut options = vec![Opt::new("usual", &t.usual)];
            options.extend(
                grounds
                    .iter()
                    .map(|g| Opt::new(g.key, g.background).color(g.background)),
            );
            let chosen = if look.ground.is_empty() {
                "usual"
            } else {
                look.ground.as_str()
            };
            ui.choice("ground", &t.ground, chosen, options)
                .chips()
                .on_change(move |m, key, cx| {
                    m.draft.look_mut(dark).ground = if key == "usual" {
                        String::new()
                    } else {
                        key.to_string()
                    };
                    m.changed(cx);
                });
            // how well the texts read with it
            // (under a look of the site's own the colours not set here are
            // its file's: unknown to the editor)
            let known = self.draft.look.is_empty();
            let (on, text) = self.draft.contrasts(dark);
            let tone = |ratio: f64| {
                if ratio >= 4.5 {
                    Tone::Good
                } else {
                    Tone::Warning
                }
            };
            let shown = |ratio: f64| format!("{} : 1", ui.num(ratio, 1));
            let (on_text, text_text) = (shown(on), shown(text));
            if known {
                ui.grid(170.0, |ui| {
                    ui.value("contrast_accent", &t.contrast_accent, on_text)
                        .card()
                        .tone(tone(on))
                        .fact("ratio", format!("{on:.2}"));
                    ui.value("contrast_text", &t.contrast_text, text_text)
                        .card()
                        .tone(tone(text))
                        .fact("ratio", format!("{text:.2}"));
                })
                .id("contrast");
                ui.hint(&t.contrast_note).id("contrast_note");
            }
        })
        .fact("appearance", if dark { "dark" } else { "light" });

        // ---- font and corners, for both appearances
        ui.section("shape", &t.shape, |ui| {
            let mut fonts = vec![Opt::new("usual", &t.font_usual)];
            let names = [&t.font_serif, &t.font_rounded, &t.font_mono];
            fonts.extend(
                FONTS
                    .iter()
                    .zip(names)
                    .map(|((key, _), name)| Opt::new(*key, name)),
            );
            let chosen = if self.draft.font.is_empty() {
                "usual"
            } else {
                self.draft.font.as_str()
            };
            ui.choice("font", &t.font, chosen, fonts)
                .segmented()
                .on_change(|m, key, cx| {
                    m.draft.font = if key == "usual" {
                        String::new()
                    } else {
                        key.to_string()
                    };
                    m.changed(cx);
                });
            ui.slider("size", &t.size, self.draft.size, 85.0..=125.0)
                .step(5.0)
                .unit("%")
                .live()
                .on_change(|m, v, cx| {
                    m.draft.size = v;
                    m.changed(cx);
                });
            ui.slider("corners", &t.corners, self.draft.corners, 0.0..=2.0)
                .step(0.25)
                .unit("×")
                .live()
                .on_change(|m, v, cx| {
                    m.draft.corners = v;
                    m.changed(cx);
                });
        });

        // ---- every name of the theme, one by one
        let side = self.side.unwrap_or(dark);
        let group = if self.group == ALL || theme_tokens::GROUPS.contains(&self.group.as_str()) {
            self.group.as_str()
        } else {
            theme_tokens::GROUPS[0]
        };
        // (under a look of the site's own the values not set here are its
        // file's: unknown to the editor)
        let known = self.draft.look.is_empty();
        let set_count = self.draft.tokens.len();
        let names_title = if set_count == 0 {
            t.names.clone()
        } else {
            format!(
                "{} ({})",
                t.names,
                fill(&t.names_set, &[("{n}", set_count.to_string())])
            )
        };
        ui.section("names", names_title, |ui| {
            ui.hint(&t.names_hint).id("hint");
            let group_names = [
                &t.g_accent,
                &t.g_page,
                &t.g_text,
                &t.g_status,
                &t.g_diagram,
                &t.g_data,
                &t.g_view,
                &t.g_shape,
            ];
            let mut groups: Vec<Opt> = theme_tokens::GROUPS
                .iter()
                .zip(group_names)
                .map(|(key, name)| Opt::new(*key, name))
                .collect();
            groups.push(Opt::new(ALL, &t.g_all));
            ui.choice("group", &t.group, group, groups)
                .chips()
                .on_change(|m, key, _| {
                    m.group = key.to_string();
                    m.bad.clear();
                });
            ui.text("find", &t.find, &self.find)
                .placeholder("surface")
                .on_change(|m, text, _| m.find = text.trim().to_lowercase());
            let find = self.find.as_str();
            let shown: Vec<&theme_tokens::Token> = theme_tokens::tokens()
                .iter()
                .filter(|token| group == ALL || theme_tokens::group(&token.name) == group)
                .filter(|token| {
                    find.is_empty()
                        || token.name.contains(find)
                        || theme_tokens::note(&token.name)
                            .to_lowercase()
                            .contains(find)
                })
                .collect();
            // (names set once need no appearance)
            if shown.iter().any(|token| !token.once) {
                ui.choice(
                    "side",
                    &t.side,
                    if side { "dark" } else { "light" },
                    vec![
                        Opt::new("light", &t.side_light),
                        Opt::new("dark", &t.side_dark),
                    ],
                )
                .segmented()
                .on_change(|m, key, _| {
                    m.side = Some(key == "dark");
                    m.bad.clear();
                });
                if side != dark {
                    ui.hint(&t.side_hint).id("side_hint");
                }
            }
            if group == "data" {
                ui.hint(&t.data_hint).id("data_hint");
            }
            // the values the names have now, to look at
            if !shown.is_empty() {
                if known {
                    let (_, size) = detail::palette_svg(&self.draft, &shown, side);
                    let picture_key = key_of(&format!(
                        "{}|{side}|{group}|{find}",
                        serde_json::to_string(&self.draft).unwrap_or_default()
                    ));
                    let (g, f) = (group.to_string(), find.to_string());
                    ui.svg("palette", size, picture_key, move |m, _| {
                        let names: Vec<&theme_tokens::Token> = theme_tokens::tokens()
                            .iter()
                            .filter(|token| g == ALL || theme_tokens::group(&token.name) == g)
                            .filter(|token| {
                                f.is_empty()
                                    || token.name.contains(&f)
                                    || theme_tokens::note(&token.name).to_lowercase().contains(&f)
                            })
                            .collect();
                        Resource::svg(detail::palette_svg(&m.draft, &names, side).0)
                    })
                    .alt(&t.names)
                    .height(size.1 as f32)
                    .hook("theme-palette");
                } else {
                    ui.hint(&t.unknown_under_look).id("unknown_under_look");
                }
            }
            ui.grid(250.0, |ui| {
                for token in shown {
                    let set = if token.once {
                        &self.draft.tokens.once
                    } else if side {
                        &self.draft.tokens.dark
                    } else {
                        &self.draft.tokens.light
                    };
                    let value = set.get(&token.name).map_or("", String::as_str);
                    let name = token.name.clone();
                    let (once, colour) = (token.once, token.is_colour());
                    let usual = token.usual(side);
                    ui.text(token.name.trim_start_matches("--"), &token.name, value)
                        .placeholder(if usual.is_empty() { "#rrggbb" } else { usual })
                        .help(theme_tokens::note(&token.name))
                        .on_change(move |m, text, cx| {
                            let text = text.trim();
                            let set = if once {
                                &mut m.draft.tokens.once
                            } else if side {
                                &mut m.draft.tokens.dark
                            } else {
                                &mut m.draft.tokens.light
                            };
                            if text.is_empty() {
                                set.remove(&name);
                            } else if theme_tokens::safe(text)
                                && (!colour || theme_tokens::colour_like(text))
                            {
                                set.insert(name.clone(), text.to_string());
                            } else {
                                m.bad = name.clone();
                                return;
                            }
                            m.bad.clear();
                            m.changed(cx);
                        });
                }
            })
            .id("values");
            if !self.bad.is_empty() {
                ui.notice("bad", fill(&t.bad_value, &[("{name}", self.bad.clone())]))
                    .tone(Tone::Warning);
            }
            if !self.draft.extra.trim().is_empty() {
                ui.hint(&t.extra_kept).id("extra_kept");
                ui.mono(self.draft.extra.trim_end()).id("extra");
            }
        })
        .open(self.names_open)
        .on_open(|m, open, _| m.names_open = open)
        .hook("theme-names")
        .fact("set", set_count)
        .fact("side", if side { "dark" } else { "light" })
        .fact("group", group)
        .fact("listed", listed_names(group, &self.find));

        // ---- how well every text reads on its ground
        ui.section("contrasts", &t.contrasts, |ui| {
            ui.hint(&t.contrasts_hint).id("hint");
            if !known {
                ui.hint(&t.unknown_under_look).id("unknown_under_look");
                return;
            }
            let pairs = self.draft.pairs(side);
            let rows: Vec<Row> = pairs
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let (ratio, verdict, tone) = match p.ratio {
                        Some(r) if r >= 4.5 => (r, &t.reads_yes, Tone::Normal),
                        Some(r) if r >= 3.0 => (r, &t.reads_large, Tone::Warning),
                        Some(r) => (r, &t.reads_no, Tone::Error),
                        None => (0.0, &t.reads_unknown, Tone::Muted),
                    };
                    Row::new(
                        format!("p{i}"),
                        vec![
                            p.text.trim_start_matches("--").to_string(),
                            p.ground.trim_start_matches("--").to_string(),
                            if p.ratio.is_some() {
                                format!("{} : 1", ui.num(ratio, 1))
                            } else {
                                "–".into()
                            },
                            verdict.clone(),
                        ],
                    )
                    .tone(tone)
                })
                .collect();
            let low = pairs
                .iter()
                .filter(|p| p.ratio.is_some_and(|r| r < 4.5))
                .count();
            ui.table(
                "pairs",
                vec![
                    Column::new("text", &t.col_text),
                    Column::new("ground", &t.col_ground),
                    Column::new("ratio", &t.col_ratio).end(),
                    Column::new("reads", &t.col_reads),
                ],
                rows,
            )
            .hook("theme-contrasts")
            .fact("side", if side { "dark" } else { "light" })
            .fact("low", low);
        })
        .collapsible()
        .closed();

        // ---- a few things that wear it, to look at while changing
        ui.section("sample", &t.sample, |ui| {
            ui.row(|ui| {
                ui.button("primary", &t.sample_primary).primary();
                ui.button("plain", &t.sample_button);
            })
            .wrap()
            .id("buttons");
            ui.grid(220.0, |ui| {
                ui.text("field", &t.sample_field, "").placeholder("…");
                ui.slider("slider", &t.sample_slider, 40.0, 0.0..=100.0)
                    .unit("%");
                ui.toggle("switch", &t.sample_switch, true);
                ui.choice(
                    "choice",
                    &t.sample_choice,
                    "b",
                    vec![Opt::new("a", "A"), Opt::new("b", "B"), Opt::new("c", "C")],
                )
                .chips();
            })
            .id("controls");
            ui.grid(170.0, |ui| {
                ui.value("card", &t.sample_card, "566 lx").card();
                ui.value("card_good", &t.sample_card, "0.62")
                    .card()
                    .tone(Tone::Good);
                ui.value("card_warning", &t.sample_card, "0.38")
                    .card()
                    .tone(Tone::Warning);
                ui.value("card_error", &t.sample_card, "0.12")
                    .card()
                    .tone(Tone::Error);
            })
            .id("cards");
            // a diagram: the curves, grid and texts of the diagram names
            if let Some(l) = crate::demo::luminaire("fluorescent-luminaire") {
                let ldt = l.ldt.clone();
                ui.svg("diagram", (440.0, 440.0), 1, move |_, env| {
                    let polar = eulumdat::diagram::PolarDiagram::from_eulumdat(&ldt);
                    Resource::svg(polar.to_svg(440.0, 440.0, &super::svg_theme(env)))
                })
                .alt(&t.sample_diagram)
                .height(320.0)
                .hook("theme-sample-diagram");
            }
            ui.notice("ok", &t.sample_ok).tone(Tone::Good);
            ui.notice("warning", &t.sample_warning).tone(Tone::Warning);
            // (a text, not a notice: nothing failed here)
            ui.label(format!("✗ {}", t.sample_error))
                .id("failed")
                .tone(Tone::Error);
        });

        // ---- the PDF reports
        let report_key = key_of(&serde_json::to_string(&self.report).unwrap_or_default());
        ui.resource("report_style", report_key, |m, _| {
            Resource::text(m.report.file())
        });
        ui.resource("report_sample", report_key, |m, _| {
            Resource::text(m.report.sample())
        });
        ui.section("report", &t.report, |ui| {
            ui.hint(&t.report_hint).id("hint");
            ui.grid(250.0, |ui| {
                for (name, usual, note) in detail::REPORT_COLOURS {
                    let value = self.report.colours.get(name).map_or("", String::as_str);
                    ui.text(name, name, value)
                        .placeholder(usual)
                        .help(note)
                        .on_change(move |m, text, cx| {
                            let text = text.trim();
                            if text.is_empty() {
                                m.report.colours.remove(name);
                            } else if rgb(text).is_some() {
                                m.report
                                    .colours
                                    .insert(name.to_string(), text.to_lowercase());
                            } else {
                                m.report_bad = name.to_string();
                                return;
                            }
                            m.report_bad.clear();
                            m.report_changed(cx);
                        });
                }
                ui.text("style-footer", "style-footer", &self.report.footer)
                    .placeholder("ACME Lighting · acme.example")
                    .help("A foot line for every report; empty keeps each report's own")
                    .on_change(|m, text, cx| {
                        m.report.footer = text.trim().chars().take(160).collect();
                        m.report_changed(cx);
                    });
                ui.text("style-font", "style-font", &self.report.font)
                    .placeholder("Inter")
                    .help("A font for every report; empty keeps each report's own")
                    .on_change(|m, text, cx| {
                        m.report.font = text.trim().chars().take(80).collect();
                        m.report_changed(cx);
                    });
                let paper = if detail::PAPERS.contains(&self.report.paper.as_str()) {
                    self.report.paper.as_str()
                } else {
                    "a4"
                };
                ui.choice(
                    "style-paper",
                    "style-paper",
                    paper,
                    detail::PAPERS.iter().map(|p| Opt::new(*p, *p)).collect(),
                )
                .on_change(|m, key, cx| {
                    m.report.paper = if key == "a4" {
                        String::new()
                    } else {
                        key.to_string()
                    };
                    m.report_changed(cx);
                });
            })
            .id("values");
            if !self.report_bad.is_empty() {
                ui.notice(
                    "bad",
                    fill(&t.bad_value, &[("{name}", self.report_bad.clone())]),
                )
                .tone(Tone::Warning);
            }
            ui.row(|ui| {
                ui.button("save", &t.report_save).on_press(|_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: "report-style.typ".into(),
                        mime: "text/plain".into(),
                        resource: "report_style".into(),
                    })
                });
                ui.button(
                    "try",
                    if self.report_busy {
                        &t.report_making
                    } else {
                        &t.report_try
                    },
                )
                .enabled(!self.report_busy)
                .on_press(|m, cx| {
                    m.report_busy = true;
                    cx.effect(Effect::Report {
                        name: "sample_report.pdf".into(),
                        typst: "report_sample".into(),
                    });
                });
                ui.button("reset", &t.reset)
                    .enabled(!self.report.is_usual())
                    .on_press(|m, cx| {
                        m.report = ReportStyle::default();
                        m.report_bad.clear();
                        m.report_changed(cx);
                    });
            })
            .wrap()
            .id("actions");
        })
        .collapsible()
        .closed()
        .hook("theme-report")
        .fact("set", !self.report.is_usual());

        // ---- the file
        let key = key_of(&serde_json::to_string(&self.draft).unwrap_or_default());
        ui.resource("css", key, |m, _| Resource::text(m.file()));
        let css = self.draft.css();
        ui.section("file", &t.file, |ui| {
            ui.hint(&t.file_hint).id("hint");
            if css.is_empty() {
                ui.hint(&t.nothing).id("nothing");
            } else {
                ui.mono(&css).id("css").hook("theme-css");
            }
            ui.row(|ui| {
                ui.button("save", &t.save).primary().on_press(|_, cx| {
                    cx.effect(Effect::SaveFile {
                        name: FILE.into(),
                        mime: "text/css".into(),
                        resource: "css".into(),
                    })
                });
                ui.button("copy", if self.copied { &t.copied } else { &t.copy })
                    .on_press(|m, cx| {
                        cx.effect(Effect::CopyText { text: m.file() });
                        m.copied = true;
                    });
                ui.button("reset", &t.reset)
                    .enabled(self.draft != Draft::usual())
                    .on_press(|m, cx| {
                        m.draft = Draft::usual();
                        m.own.clear();
                        m.changed(cx);
                    });
            })
            .wrap()
            .id("actions");
        })
        .fact("set", !css.is_empty())
        .fact("look", &self.draft.look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Session, UiEvent, Value};

    fn change(session: &mut Session<ThemeEditor>, node: &str, value: Value) {
        session.dispatch(UiEvent::change(node, value));
    }

    #[test]
    fn colours_and_contrast() {
        assert_eq!(rgb("#fff"), Some([1.0, 1.0, 1.0]));
        assert!(rgb("#12345").is_none() && rgb("green").is_none() && rgb("#ägg").is_none());
        let c = contrast("#ffffff", "#000000").unwrap();
        assert!((c - 21.0).abs() < 1e-9);
        // text on a chosen accent is the one that reads
        for accent in ACCENTS_LIGHT.iter().chain(&ACCENTS_DARK) {
            assert!(
                contrast(accent, on_accent(accent)).unwrap() >= 4.5,
                "{accent}"
            );
        }
        // the text reads on every ground
        for preset in Draft::PRESETS {
            let draft = Draft::preset(preset).unwrap();
            for dark in [false, true] {
                let (on, text) = draft.contrasts(dark);
                assert!(text >= 4.5, "{preset} {dark}");
                if preset != "usual" {
                    assert!(on >= 4.5, "{preset} {dark}");
                }
            }
        }
    }

    #[test]
    fn the_file_names_only_tokens_of_the_contract() {
        let page = include_str!("../../../../docs/theming.md");
        for preset in Draft::PRESETS {
            let draft = Draft::preset(preset).unwrap();
            assert_eq!(draft.preset_id(), preset);
            let css = draft.css();
            assert_eq!(css.is_empty(), preset == "usual");
            for line in css.lines().filter(|l| l.trim_start().starts_with("--")) {
                let name = line.trim_start().split(':').next().unwrap();
                assert!(page.contains(&format!("`{name}`")), "{name} is no token");
            }
        }
    }

    #[test]
    fn a_look_is_set_kept_and_taken_back() {
        let env = Env::new("en").with_caps(&[CAP_CSS_VARIABLES]);
        let mut session = Session::<ThemeEditor>::open(env.clone(), &Vec::new());
        assert!(session.table().problems().is_empty());
        change(&mut session, "preset", Value::Text("forest".into()));
        let effects = session.take_effects();
        let applied = effects.iter().find_map(|e| match e {
            Effect::Intent { name, arg } if name == intent::APPLY => {
                arg["css"].as_str().map(str::to_string)
            }
            _ => None,
        });
        let css = applied.expect("the shell is asked to wear it");
        assert!(css.contains(".theme-light {") && css.contains("--primary-color: #0a7d4b;"));
        assert!(css.contains(".theme-dark {") && css.contains("--primary-color: #4fd39a;"));
        // an own accent, typed
        change(&mut session, "colours/own", Value::Text("#ABC".into()));
        assert_eq!(session.model().draft.light.accent, "#abc");
        change(&mut session, "colours/own", Value::Text("#12".into()));
        assert!(session.table().get("colours/not_colour").is_some());
        assert_eq!(session.model().draft.light.accent, "#abc");
        // font and corners
        change(&mut session, "shape/font", Value::Text("serif".into()));
        change(&mut session, "shape/corners", Value::Num(0.0));
        let css = session.model().draft.css();
        assert!(css.contains("--font-family: Georgia") && css.contains("--radius-dialog: 0px;"));
        // kept: the next visit opens with it
        let kept = serde_json::to_string(&session.model().draft).unwrap();
        let mut again = env.clone();
        again.stored.insert(key::DRAFT.into(), kept);
        let reopened = Session::<ThemeEditor>::open(again, &Vec::new());
        assert_eq!(reopened.model().draft, session.model().draft);
        // and taken back
        session.take_effects();
        session.dispatch(UiEvent::press("file/reset"));
        assert_eq!(session.model().draft, Draft::default());
        let effects = session.take_effects();
        assert!(effects.iter().any(|e| matches!(
            e,
            Effect::Intent { name, arg } if name == intent::APPLY && arg["css"] == ""
        )));
        // a link shows a ready-made look
        let link = vec![("preset".to_string(), "ink".to_string())];
        let linked = Session::<ThemeEditor>::open(env, &link);
        assert_eq!(linked.model().draft.preset_id(), "ink");
    }

    #[test]
    fn names_one_by_one_for_either_appearance() {
        let env = Env::new("en").with_caps(&[CAP_CSS_VARIABLES]);
        let mut session = Session::<ThemeEditor>::open(env, &Vec::new());
        session.dispatch(UiEvent::new(
            "names",
            crate::ui::EventKind::Open { open: true },
        ));
        assert!(session.table().problems().is_empty());
        // the accent group, the appearance worn (light)
        change(
            &mut session,
            "names/primary-color",
            Value::Text("#0a7d4b".into()),
        );
        change(&mut session, "names/side", Value::Text("dark".into()));
        assert!(session.table().get("names/side_hint").is_some());
        change(
            &mut session,
            "names/primary-color",
            Value::Text("#4fd39a".into()),
        );
        // a name set once, in another group
        change(&mut session, "names/group", Value::Text("view".into()));
        assert!(session.table().get("names/side").is_none());
        change(
            &mut session,
            "names/view-background",
            Value::Text("#101820".into()),
        );
        change(&mut session, "names/group", Value::Text("data".into()));
        change(
            &mut session,
            "names/data-blue",
            Value::Text("#005f73".into()),
        );
        // what a file cannot hold is not taken
        change(
            &mut session,
            "names/data-red",
            Value::Text("red; } body {".into()),
        );
        assert!(session.table().get("names/bad").is_some());
        change(&mut session, "names/data-red", Value::Text("12px".into()));
        let d = &session.model().draft;
        assert_eq!(d.tokens.light["--primary-color"], "#0a7d4b");
        assert_eq!(d.tokens.dark["--primary-color"], "#4fd39a");
        assert_eq!(d.tokens.once.len(), 2);
        let css = d.css();
        assert!(
            css.contains(":root {\n    --data-blue: #005f73;\n    --view-background: #101820;\n}"),
            "{css}"
        );
        assert!(
            css.contains(".theme-light {\n    --primary-color: #0a7d4b;\n}"),
            "{css}"
        );
        assert!(
            css.contains(".theme-dark {\n    --primary-color: #4fd39a;\n}"),
            "{css}"
        );
        // a name on top of a ready-made look replaces the look's value
        let mut draft = Draft::preset("forest").unwrap();
        draft
            .tokens
            .light
            .insert("--primary-color".into(), "#123456".into());
        let css = draft.css();
        assert!(
            css.contains("--primary-color: #123456;") && !css.contains("#0a7d4b"),
            "{css}"
        );
        // emptied: the usual again
        change(&mut session, "names/data-blue", Value::Text(String::new()));
        assert!(!session
            .model()
            .draft
            .tokens
            .once
            .contains_key("--data-blue"));
        assert_eq!(session.table().get("names").unwrap().facts["set"], "3");
    }

    #[test]
    fn a_theme_file_opened_and_written_again() {
        let file = r#"/* ours */
@import url("fonts.css");
:root { --font-family: "Inter", sans-serif; --radius-medium: 2px; --brand-gap: 4px; }
:root, .theme-light {
    --primary-color: #0a7d4b; /* green */
    --background: #f1f6f3;
    color: red;
}
.theme-dark { --primary-color: #4fd39a; --no-such-name: 1; }
.header h1 { letter-spacing: 0.02em; }
@media (max-width: 600px) { .tabs { display: none; } }
"#;
        let (draft, opened) = Draft::from_css(file);
        assert_eq!(opened.taken, 5);
        assert_eq!(opened.unknown, ["--brand-gap", "--no-such-name"]);
        assert_eq!(opened.kept, 4);
        assert_eq!(draft.tokens.light["--background"], "#f1f6f3");
        assert_eq!(draft.tokens.once["--font-family"], "\"Inter\", sans-serif");
        let css = draft.css();
        assert!(
            css.starts_with("@import url(\"fonts.css\");\n:root {"),
            "{css}"
        );
        assert!(css.contains(".header h1 {") && css.contains("@media (max-width: 600px) {"));
        assert!(css.contains(".tabs { display: none; }"), "{css}");
        // written and opened again: the same
        let (again, _) = Draft::from_css(&css);
        assert_eq!(again.tokens, draft.tokens);
        assert_eq!(again.css(), css);
        // through the screen: a picked file
        let env = Env::new("en").with_caps(&[CAP_CSS_VARIABLES]);
        let mut session = Session::<ThemeEditor>::open(env, &Vec::new());
        session.update(|m, cx| m.open_css("ours.css", file, cx));
        assert!(session.table().problems().is_empty());
        assert_eq!(session.table().get("opened").unwrap().facts["taken"], "5");
        assert!(session.table().get("opened_unknown").is_some());
        assert!(session.table().get("names/extra").is_some());
        let effects = session.take_effects();
        assert!(effects.iter().any(|e| matches!(
            e,
            Effect::Intent { name, arg } if name == intent::APPLY
                && arg["css"].as_str().is_some_and(|c| c.contains("#4fd39a"))
        )));
        // a file with nothing of the theme changes nothing
        session.update(|m, cx| m.open_css("notes.txt", "hello", cx));
        assert!(session.table().get("open_failed").is_some());
        assert_eq!(session.model().draft.tokens.len(), 5);
    }

    #[test]
    fn values_worked_out_and_how_they_read() {
        let mut d = Draft::usual();
        assert_eq!(d.effective("--primary-color", false), "#2563eb");
        assert_eq!(d.effective("--primary-color", true), "#60a5fa");
        assert!(!d.sets("--primary-color", false));
        // a mix and a reference are worked out
        let ring = d.colour("--focus-ring", false);
        assert!(ring.is_none(), "a mix with transparent has no colour");
        d.tokens.light.insert(
            "--border".into(),
            "color-mix(in srgb, var(--text-primary) 50%, white)".into(),
        );
        let border = d.colour("--border", false).expect("mixed");
        let text = d.colour("--text-primary", false).expect("text");
        assert!((border[0] - (text[0] + 1.0) / 2.0).abs() < 1e-9);
        assert_eq!(detail::hex([1.0, 0.0, 0.5]), "#ff0080");
        // the usual look's main texts read in both appearances
        for dark in [false, true] {
            let pairs = Draft::usual().pairs(dark);
            assert_eq!(pairs.len(), detail::PAIRS.len());
            for p in &pairs[..4] {
                assert!(
                    p.ratio.unwrap() >= 4.5,
                    "{} on {} ({dark})",
                    p.text,
                    p.ground
                );
            }
            assert!(pairs.iter().all(|p| p.ratio.is_some()));
        }
        // and one made unreadable is found
        d.tokens
            .light
            .insert("--text-muted".into(), "#ffffff".into());
        let pairs = d.pairs(false);
        assert!(pairs[3].ratio.unwrap() < 1.1);
        // a ready-made look's own lines count
        let forest = Draft::preset("forest").expect("forest");
        assert!(forest.sets("--primary-color", false));
        assert_eq!(forest.effective("--primary-color", false), "#0a7d4b");
        // the palette lists every name given
        let names: Vec<&theme_tokens::Token> = theme_tokens::tokens().iter().collect();
        let (svg, (_, h)) = detail::palette_svg(&forest, &names, false);
        assert!(svg.contains("data-colours=\"own\""));
        assert!(svg.contains("● primary-color"));
        assert!(svg.matches("<rect").count() > 60);
        assert!(h > 24.0 * 40.0);
    }

    #[test]
    fn every_name_found_and_explained() {
        let env = Env::new("en").with_caps(&[CAP_CSS_VARIABLES]);
        let mut session = Session::<ThemeEditor>::open(env, &Vec::new());
        session.dispatch(UiEvent::new(
            "names",
            crate::ui::EventKind::Open { open: true },
        ));
        change(&mut session, "names/group", Value::Text("all".into()));
        assert!(session.table().problems().is_empty());
        let all = theme_tokens::tokens().len();
        let listed = |s: &Session<ThemeEditor>| {
            s.table()
                .nodes
                .iter()
                .filter(|n| {
                    n.id.strip_prefix("names/")
                        .is_some_and(|name| theme_tokens::token(&format!("--{name}")).is_some())
                })
                .count()
        };
        assert_eq!(listed(&session), all);
        assert!(session.table().get("names/palette").is_some());
        assert_eq!(
            session.table().get("names/dialog").map(|_| ()),
            None,
            "ids are the names without their dashes"
        );
        let field = session.table().get("names/radius-dialog").expect("field");
        assert_eq!(field.help, "Corners of dialogs");
        // a search by what a name is used for
        change(&mut session, "names/find", Value::Text("Dialog".into()));
        let few = listed(&session);
        assert!((2..=5).contains(&few), "{few}");
        assert!(session.table().get("names/radius-dialog").is_some());
        assert!(session.table().get("names/scrim").is_some());
        change(&mut session, "names/find", Value::Text("zzz".into()));
        assert_eq!(listed(&session), 0);
        assert!(session.table().get("names/palette").is_none());
        assert!(session.table().problems().is_empty());
    }

    #[test]
    fn the_reports_look() {
        let env = Env::new("en").with_caps(&[CAP_CSS_VARIABLES]);
        let mut session = Session::<ThemeEditor>::open(env, &Vec::new());
        session.dispatch(UiEvent::new(
            "report",
            crate::ui::EventKind::Open { open: true },
        ));
        assert!(session.table().problems().is_empty());
        // nothing set: the built-in style, line for line
        assert_eq!(
            session.model().report.file().trim_end(),
            eulumdat::report_style::DEFAULT.trim_end()
        );
        change(
            &mut session,
            "report/style-accent",
            Value::Text("#0A7D4B".into()),
        );
        change(
            &mut session,
            "report/style-rule",
            Value::Text("grey".into()),
        );
        assert!(session.table().get("report/bad").is_some());
        change(&mut session, "report/style-rule", Value::Text("".into()));
        assert!(session.table().get("report/bad").is_none());
        change(
            &mut session,
            "report/style-footer",
            Value::Text("ACME \"Lighting\" · acme.example".into()),
        );
        change(
            &mut session,
            "report/style-font",
            Value::Text("Inter".into()),
        );
        change(
            &mut session,
            "report/style-paper",
            Value::Text("us-letter".into()),
        );
        let file = session.model().report.file();
        assert!(
            file.contains("#let style-accent = rgb(\"#0a7d4b\")\n"),
            "{file}"
        );
        assert!(file.contains("#let style-rule = luma(204)\n"));
        assert!(file.contains("#let style-footer = [#\"ACME \\\"Lighting\\\" · acme.example\"]\n"));
        assert!(file.contains("#let style-font = \"Inter\"\n"));
        assert!(file.contains("#let style-paper = \"us-letter\"\n"));
        assert!(eulumdat::report_style::missing(&file).is_empty());
        // kept for the next visit, and the sample wears it
        let mut again = Env::new("en").with_caps(&[CAP_CSS_VARIABLES]);
        again.stored.insert(
            key::REPORT.into(),
            serde_json::to_string(&session.model().report).unwrap(),
        );
        let reopened = Session::<ThemeEditor>::open(again, &Vec::new());
        assert_eq!(reopened.model().report, session.model().report);
        let sample = session.model().report.sample();
        assert!(sample.starts_with(file.trim_end()));
        assert!(sample.contains("#show: report.with("));
        // compiled where typst is installed
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/test-theme");
        let _ = std::fs::create_dir_all(&dir);
        let source = dir.join("sample_report.typ");
        if std::fs::write(&source, &sample).is_ok() {
            if let Ok(out) = std::process::Command::new("typst")
                .arg("compile")
                .arg(&source)
                .output()
            {
                assert!(
                    out.status.success(),
                    "{}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
        // back to the usual
        session.dispatch(UiEvent::press("report/reset"));
        assert!(session.model().report.is_usual());
    }

    #[test]
    fn every_language() {
        for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
            for dark in [false, true] {
                let mut env = Env::new(lang);
                env.dark = dark;
                let session = Session::<ThemeEditor>::open(env, &Vec::new());
                assert!(session.table().problems().is_empty(), "{lang}");
            }
        }
    }
}
