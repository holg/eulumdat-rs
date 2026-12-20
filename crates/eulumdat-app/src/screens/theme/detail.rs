//! The theme editor's finer detail: the value every name has with the
//! draft, worked out as a colour where it can be; the palette of the names
//! shown; how well each text reads on its ground; and the look of the PDF
//! reports (`report-style.typ`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{contrast_of, Draft};
use crate::theme_tokens::{self, Token};

/// Text colours and the grounds they stand on.
pub const PAIRS: [(&str, &str); 16] = [
    ("--text-primary", "--background"),
    ("--text-primary", "--surface"),
    ("--text-secondary", "--surface"),
    ("--text-muted", "--surface"),
    ("--text-muted", "--background"),
    ("--on-primary", "--primary-color"),
    ("--primary-color", "--surface"),
    ("--tab-inactive", "--surface"),
    ("--success-color", "--surface"),
    ("--warning-color", "--surface"),
    ("--error-color", "--surface"),
    ("--diagram-text", "--diagram-bg"),
    ("--diagram-text-secondary", "--diagram-bg"),
    ("--diagram-text-muted", "--diagram-bg"),
    ("--view-text", "--view-background"),
    ("--view-text-muted", "--view-background"),
];

/// A text on its ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub text: &'static str,
    pub ground: &'static str,
    /// WCAG 2 contrast; `None` where a value cannot be worked out here.
    pub ratio: Option<f64>,
}

fn hex_part(text: &str) -> Option<f64> {
    u8::from_str_radix(text, 16).ok().map(|v| v as f64 / 255.0)
}

/// The parts of a function's arguments at its top level, split at commas.
fn arguments(inner: &str) -> Vec<&str> {
    let (mut depth, mut start, mut parts) = (0usize, 0usize, Vec::new());
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(inner[start..].trim());
    parts
}

/// `text` without a trailing percentage, and that percentage (0–1).
fn with_share(text: &str) -> (&str, Option<f64>) {
    let t = text.trim();
    if let Some(body) = t.strip_suffix('%') {
        if let Some(at) = body.rfind(|c: char| c.is_whitespace() || c == ')') {
            if let Ok(p) = body[at + 1..].trim().parse::<f64>() {
                return (t[..=at].trim(), Some(p / 100.0));
            }
        }
    }
    (t, None)
}

impl Draft {
    /// The lines that set `name` with this draft, if any does.
    fn line_of(&self, name: &str, dark: bool) -> Option<String> {
        let start = format!("{name}:");
        let find = |lines: Vec<String>| {
            lines.iter().find(|l| l.starts_with(&start)).map(|l| {
                l[start.len()..]
                    .trim()
                    .trim_end_matches(';')
                    .trim()
                    .to_string()
            })
        };
        find(self.once()).or_else(|| find(self.colours(dark)))
    }

    /// Whether the draft gives `name` a value of its own in one appearance.
    pub fn sets(&self, name: &str, dark: bool) -> bool {
        self.line_of(name, dark).is_some()
    }

    /// The value `name` has with this draft in one appearance, as written
    /// (the usual one where the draft sets none).
    pub fn effective(&self, name: &str, dark: bool) -> String {
        self.line_of(name, dark)
            .or_else(|| theme_tokens::token(name).map(|t| t.usual(dark).to_string()))
            .unwrap_or_default()
    }

    /// A value as a colour (0–1 each), where it can be worked out without a
    /// browser: hex, `rgb()`, `var()` of the theme's names, `color-mix()`
    /// in sRGB, black and white. Transparency is left out.
    pub fn colour_of(&self, value: &str, dark: bool, depth: usize) -> Option<[f64; 3]> {
        let v = value.trim();
        if depth > 6 || v.is_empty() {
            return None;
        }
        if let Some(hex) = v.strip_prefix('#') {
            if !hex.is_ascii() {
                return None;
            }
            return match hex.len() {
                3 | 4 => {
                    let one = |i: usize| hex_part(&hex[i..i + 1].repeat(2));
                    Some([one(0)?, one(1)?, one(2)?])
                }
                6 | 8 => Some([
                    hex_part(&hex[0..2])?,
                    hex_part(&hex[2..4])?,
                    hex_part(&hex[4..6])?,
                ]),
                _ => None,
            };
        }
        let lower = v.to_ascii_lowercase();
        match lower.as_str() {
            "white" => return Some([1.0; 3]),
            "black" => return Some([0.0; 3]),
            _ => {}
        }
        let inner = |name: &str| {
            lower
                .starts_with(name)
                .then(|| v[name.len()..].strip_suffix(')'))
                .flatten()
        };
        if let Some(inner) = inner("rgba(").or_else(|| inner("rgb(")) {
            let numbers: Vec<f64> = inner
                .split([',', ' ', '/'])
                .filter(|p| !p.is_empty())
                .filter_map(|p| p.trim().parse().ok())
                .collect();
            return (numbers.len() >= 3).then(|| {
                [
                    (numbers[0] / 255.0).clamp(0.0, 1.0),
                    (numbers[1] / 255.0).clamp(0.0, 1.0),
                    (numbers[2] / 255.0).clamp(0.0, 1.0),
                ]
            });
        }
        if let Some(inner) = inner("var(") {
            let parts = arguments(inner);
            let name = parts.first()?.trim();
            let own = self.effective(name, dark);
            return self
                .colour_of(&own, dark, depth + 1)
                .or_else(|| self.colour_of(parts.get(1)?, dark, depth + 1));
        }
        if let Some(inner) = inner("color-mix(") {
            let parts = arguments(inner);
            if parts.len() != 3 || !parts[0].to_ascii_lowercase().contains("srgb") {
                return None;
            }
            let (a, pa) = with_share(parts[1]);
            let (b, pb) = with_share(parts[2]);
            let share = match (pa, pb) {
                (Some(p), _) => p,
                (None, Some(q)) => 1.0 - q,
                (None, None) => 0.5,
            }
            .clamp(0.0, 1.0);
            let (a, b) = (
                self.colour_of(a, dark, depth + 1)?,
                self.colour_of(b, dark, depth + 1)?,
            );
            return Some([
                a[0] * share + b[0] * (1.0 - share),
                a[1] * share + b[1] * (1.0 - share),
                a[2] * share + b[2] * (1.0 - share),
            ]);
        }
        None
    }

    /// The colour a name has with this draft, where it can be worked out.
    pub fn colour(&self, name: &str, dark: bool) -> Option<[f64; 3]> {
        self.colour_of(&self.effective(name, dark), dark, 0)
    }

    /// How well each text reads on its ground, in one appearance.
    pub fn pairs(&self, dark: bool) -> Vec<Pair> {
        PAIRS
            .iter()
            .map(|(text, ground)| Pair {
                text,
                ground,
                ratio: match (self.colour(text, dark), self.colour(ground, dark)) {
                    (Some(a), Some(b)) => Some(contrast_of(a, b)),
                    _ => None,
                },
            })
            .collect()
    }
}

/// `#rrggbb` of a colour.
pub fn hex(c: [f64; 3]) -> String {
    let p = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", p(c[0]), p(c[1]), p(c[2]))
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        text.to_string()
    } else {
        let mut s: String = text.chars().take(most - 1).collect();
        s.push('…');
        s
    }
}

/// The names shown as a palette: each with a swatch of the value it has
/// with the draft, its name (marked where the draft sets it) and the value.
/// Text is drawn in the ink of where it is shown; the swatches are the
/// colours themselves (the picture is not themed again).
pub fn palette_svg(draft: &Draft, names: &[&Token], dark: bool) -> (String, (f64, f64)) {
    const ROW: f64 = 24.0;
    const COLUMN: f64 = 400.0;
    let columns = if names.len() > 8 { 2 } else { 1 };
    let rows = names.len().div_ceil(columns).max(1);
    let (w, h) = (COLUMN * columns as f64, ROW * rows as f64 + 6.0);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" data-colours=\"own\" \
         font-family=\"ui-monospace, Menlo, Consolas, monospace\" font-size=\"11\">"
    );
    for (i, token) in names.iter().enumerate() {
        let side = dark && !token.once;
        let (x, y) = ((i / rows) as f64 * COLUMN, (i % rows) as f64 * ROW + 4.0);
        let value = draft.effective(&token.name, side);
        let set = draft.sets(&token.name, side);
        if token.is_colour() {
            // (a value a renderer without CSS cannot read: worked out here)
            let fill = if value.is_empty() {
                None
            } else if value.starts_with('#') || value.to_ascii_lowercase().starts_with("rgb") {
                Some(value.clone())
            } else {
                Some(
                    draft
                        .colour_of(&value, side, 0)
                        .map_or_else(|| value.clone(), hex),
                )
            };
            match fill {
                Some(fill) => svg.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"34\" height=\"16\" rx=\"3\" fill=\"{}\" \
                     stroke=\"currentColor\" stroke-opacity=\"0.35\"/>",
                    x + 2.0,
                    y,
                    xml(&fill)
                )),
                None => svg.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"34\" height=\"16\" rx=\"3\" fill=\"none\" \
                     stroke=\"currentColor\" stroke-opacity=\"0.35\" stroke-dasharray=\"3 2\"/>",
                    x + 2.0,
                    y
                )),
            }
        }
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" fill=\"currentColor\"{}>{}{}</text>",
            x + 44.0,
            y + 12.0,
            if set { " font-weight=\"bold\"" } else { "" },
            if set { "● " } else { "" },
            xml(token.name.trim_start_matches("--"))
        ));
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" fill=\"currentColor\" fill-opacity=\"0.65\">{}</text>",
            x + 222.0,
            y + 12.0,
            xml(&cut(if value.is_empty() { "–" } else { &value }, 26))
        ));
    }
    svg.push_str("</svg>");
    (svg, (w, h))
}

/// The colours of a report style: (name, usual value, what it is for).
pub const REPORT_COLOURS: [(&str, &str, &str); 7] = [
    ("style-accent", "#1d4ed8", "Links and marked values"),
    (
        "style-muted",
        "#aaaaaa",
        "Page headers, foot lines, captions",
    ),
    (
        "style-note",
        "#646464",
        "Small print under tables and pictures",
    ),
    ("style-rule", "#cccccc", "Table lines"),
    (
        "style-rule-strong",
        "#aaaaaa",
        "The stronger lines round a table",
    ),
    ("style-panel", "#f0f0f0", "Fill of boxes and table heads"),
    ("style-panel-edge", "#e0e0e0", "Their edge"),
];

/// Papers to choose from.
pub const PAPERS: [&str; 5] = ["a4", "us-letter", "a3", "a5", "us-legal"];

/// What the editor sets of the reports' look; empty = the usual.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportStyle {
    /// A colour name of the style → `#rrggbb`.
    pub colours: BTreeMap<String, String>,
    /// A foot line for every report.
    pub footer: String,
    /// A font for every report.
    pub font: String,
    /// A paper of [`PAPERS`].
    pub paper: String,
}

fn typst_string(text: &str) -> String {
    format!(
        "\"{}\"",
        text.trim()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace(['\n', '\r'], " ")
    )
}

impl ReportStyle {
    pub fn is_usual(&self) -> bool {
        *self == Self::default()
    }

    /// The style file: the built-in one with the values set here.
    pub fn file(&self) -> String {
        let mut set: Vec<(String, String)> = self
            .colours
            .iter()
            .filter(|(_, v)| super::rgb(v).is_some())
            .map(|(name, v)| {
                (
                    name.clone(),
                    format!("rgb(\"{}\")", v.trim().to_lowercase()),
                )
            })
            .collect();
        if !self.footer.trim().is_empty() {
            set.push((
                "style-footer".into(),
                format!("[#{}]", typst_string(&self.footer)),
            ));
        }
        if !self.font.trim().is_empty() {
            set.push(("style-font".into(), typst_string(&self.font)));
        }
        if PAPERS.contains(&self.paper.as_str()) && self.paper != "a4" {
            set.push(("style-paper".into(), typst_string(&self.paper)));
        }
        let mut out = String::new();
        for line in eulumdat::report_style::DEFAULT.lines() {
            let own = set.iter().find(|(name, _)| {
                line.strip_prefix("#let ")
                    .and_then(|rest| rest.strip_prefix(name.as_str()))
                    .is_some_and(|rest| rest.starts_with(" = "))
            });
            match own {
                Some((name, value)) => out.push_str(&format!("#let {name} = {value}")),
                None => out.push_str(line),
            }
            out.push('\n');
        }
        out
    }

    /// A one-page report that wears the style, to look at it.
    pub fn sample(&self) -> String {
        let head = eulumdat::report_style::Head {
            title: "Sample report",
            header: Some("Sample report"),
            footer: Some("The report's own foot line"),
            ..Default::default()
        };
        format!(
            "{}\n{}\n{}",
            self.file().trim_end(),
            head.call(),
            r#"= Sample report

This page wears the report style as the editor wrote it.
#text(fill: style-accent)[A marked value: 566 lx.]
#link("https://example.org")[#text(fill: style-accent)[A link]]

#text(fill: style-muted, size: 9pt)[A caption, in the muted colour.]

#table(
  columns: (1fr, auto, auto),
  stroke: 0.5pt + style-rule,
  fill: (x, y) => if y == 0 { style-panel },
  table.header([*Room*], [*Eₘ*], [*U₀*]),
  [Office], [512 lx], [0.62],
  [Corridor], [118 lx], [0.45],
  [Meeting room], [540 lx], [0.66],
)
#text(fill: style-note, size: 8pt)[Small print under the table.]

#rect(stroke: 0.8pt + style-rule-strong, inset: 8pt, width: 100%)[A table's stronger frame.]

#box(fill: style-panel, stroke: 0.5pt + style-panel-edge, inset: 8pt, radius: 2pt)[A box: panel fill and panel edge.]
"#
        )
    }
}
