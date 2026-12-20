//! The names a theme file may set (`docs/theming.md`) and their usual
//! values, read from the web's own token block: `data/theme_tokens.css` is a
//! copy of the stylesheet's part up to `tokens:end` (a test keeps them
//! equal), so the theme editor offers exactly what the app wears.

use std::sync::OnceLock;

/// The token block of the web's stylesheet.
pub const CSS: &str = include_str!("../data/theme_tokens.css");

/// A name of the theme and its usual values.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// `--primary-color`.
    pub name: String,
    /// The usual value in the light appearance (for a value set once: it).
    pub light: String,
    /// The usual value in the dark appearance; the light one where the dark
    /// appearance has none of its own.
    pub dark: String,
    /// Set once for both appearances (fonts, corners, 3D views, data
    /// colours), not per appearance.
    pub once: bool,
}

impl Token {
    /// The usual value in one appearance.
    pub fn usual(&self, dark: bool) -> &str {
        if dark {
            &self.dark
        } else {
            &self.light
        }
    }

    /// Whether its usual value is a colour (not a font, a size, a shadow).
    pub fn is_colour(&self) -> bool {
        self.light.is_empty() || colour_like(&self.light)
    }
}

/// What each name is used for, as `docs/theming.md` says it (English, like
/// the names; a test keeps the two equal).
pub const NOTES: &[(&str, &str)] = &[
    ("--primary-color", "Buttons, links, the active control"),
    ("--primary-hover", "The same under the pointer"),
    ("--secondary-color", "Second-rank buttons"),
    ("--success-color", "Met, passed"),
    ("--warning-color", "Warnings"),
    ("--error-color", "Errors, failed checks"),
    ("--background", "The page"),
    ("--surface", "Panels, cards, fields"),
    (
        "--surface-elevated",
        "Menus, hovered rows, what lies on a surface",
    ),
    ("--border", "Lines round and between things"),
    ("--text-primary", "Text"),
    ("--text-secondary", "Labels, second-rank text"),
    ("--text-muted", "Hints, placeholders"),
    ("--tab-active", "The tab shown"),
    ("--tab-inactive", "The other tabs"),
    ("--diagram-bg", "A diagram's ground"),
    ("--diagram-surface", "Its plot area"),
    ("--diagram-legend-bg", "Its legend box"),
    ("--diagram-grid", "Grid lines"),
    ("--diagram-grid-minor", "Fine grid lines"),
    ("--diagram-axis", "Axes"),
    ("--diagram-text", "Diagram text"),
    ("--diagram-text-secondary", "Axis labels"),
    ("--diagram-text-muted", "Fine print"),
    ("--diagram-c0", "Curve of C0–C180"),
    ("--diagram-c90", "Curve of C90–C270"),
    ("--diagram-c45", "Curve of C45–C225"),
    ("--diagram-c135", "Curve of C135–C315"),
    ("--diagram-c0-fill", "Area under C0–C180"),
    ("--diagram-c90-fill", "Area under C90–C270"),
    ("--diagram-c45-fill", "Area under C45–C225"),
    ("--diagram-c135-fill", "Area under C135–C315"),
    ("--diagram-forward", "Forward light (BUG / LCS)"),
    ("--diagram-back", "Back light"),
    ("--diagram-uplight", "Uplight"),
    ("--rating-good", "Rating: good"),
    ("--rating-ok", "Rating: acceptable"),
    ("--rating-warn", "Rating: poor"),
    ("--rating-bad", "Rating: bad"),
    ("--rating-bg-good", "Its ground: good"),
    ("--rating-bg-ok", "acceptable"),
    ("--rating-bg-warn", "poor"),
    ("--rating-bg-bad", "bad"),
    ("--zone-fill-good", "Zone fill: fine"),
    ("--zone-fill-warn", "Zone fill: warning"),
    ("--zone-fill-danger", "Zone fill: over the limit"),
    ("--on-primary", "Text on the primary colour"),
    (
        "--primary-tint",
        "A faint wash of the primary colour (a drop area)",
    ),
    ("--focus-ring", "The ring round a focused field"),
    ("--scrim", "Behind a dialog"),
    ("--shadow-small", "Shadow of a panel"),
    ("--shadow-medium", "Shadow of a menu or note"),
    ("--shadow-large", "Shadow of a dialog"),
    ("--handle-border", "Edge of a thing dragged on a plan"),
    ("--mark-color", "Ring round the one held or chosen"),
    ("--font-family", "Every text"),
    ("--font-mono", "Code, tables of numbers, editors"),
    (
        "--font-size",
        "The size every text size is a multiple of (100% = the browser's)",
    ),
    ("--radius-small", "Corners of chips and small buttons"),
    ("--radius-medium", "Corners of fields and buttons"),
    ("--radius-large", "Corners of panels and cards"),
    ("--radius-xlarge", "Corners of large boxes"),
    ("--radius-dialog", "Corners of dialogs"),
    ("--view-background", "Behind a 3D picture or the globe"),
    ("--view-chrome", "A bar over such a picture"),
    ("--view-border", "Lines on it"),
    ("--view-text", "Text on it"),
    ("--view-text-muted", "Second-rank text on it"),
    ("--view-overlay", "A note laid over a picture"),
    (
        "--view-overlay-strong",
        "A whole-picture overlay (loading, start)",
    ),
    ("--view-accent", "The button on such an overlay"),
    ("--view-error", "An error on it"),
    ("--data-red", "Red (hue 345°–15°)"),
    ("--data-orange", "Orange (15°–45°)"),
    ("--data-yellow", "Yellow (45°–70°)"),
    ("--data-green", "Green (70°–165°)"),
    ("--data-cyan", "Cyan (165°–200°)"),
    ("--data-blue", "Blue (200°–250°)"),
    ("--data-purple", "Purple (250°–290°)"),
    ("--data-pink", "Pink (290°–345°)"),
];

/// What a name is used for; empty for a name the page does not list.
pub fn note(name: &str) -> &'static str {
    NOTES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("", |(_, text)| text)
}

/// The groups the editor shows the names in.
pub const GROUPS: [&str; 8] = [
    "accent", "page", "text", "status", "diagram", "data", "view", "shape",
];

/// The group of a name.
pub fn group(name: &str) -> &'static str {
    let n = name.trim_start_matches("--");
    if n.starts_with("diagram-") {
        "diagram"
    } else if n.starts_with("data-") {
        "data"
    } else if n.starts_with("view-") {
        "view"
    } else if n.starts_with("font-") || n.starts_with("radius-") {
        "shape"
    } else if n.starts_with("text-") {
        "text"
    } else if n.starts_with("primary-")
        || n.starts_with("tab-")
        || n == "on-primary"
        || n == "focus-ring"
        || n == "secondary-color"
    {
        "accent"
    } else if n.starts_with("success")
        || n.starts_with("warning")
        || n.starts_with("error")
        || n.starts_with("rating-")
        || n.starts_with("zone-")
    {
        "status"
    } else {
        "page"
    }
}

/// Whether `value` is written as a colour: `#rgb`, `#rrggbb`, `#rrggbbaa`,
/// `rgb(…)`, `rgba(…)`, `hsl(…)`, `color-mix(…)`, `var(…)`, or a plain word
/// (`white`, `transparent`).
pub fn colour_like(value: &str) -> bool {
    let v = value.trim();
    if let Some(hex) = v.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    let lower = v.to_ascii_lowercase();
    if [
        "rgb(",
        "rgba(",
        "hsl(",
        "hsla(",
        "color-mix(",
        "var(",
        "oklch(",
        "oklab(",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
    {
        return lower.ends_with(')');
    }
    !v.is_empty() && v.len() <= 24 && v.chars().all(|c| c.is_ascii_alphabetic())
}

/// Whether `value` can stand in a theme file as one value: one line,
/// nothing that ends the declaration or the block.
pub fn safe(value: &str) -> bool {
    let v = value.trim();
    !v.is_empty()
        && v.len() <= 200
        && !v
            .chars()
            .any(|c| matches!(c, ';' | '{' | '}' | '<' | '>' | '\n' | '\r'))
        && !v.contains("/*")
        && !v.to_ascii_lowercase().contains("url(")
}

fn parse() -> Vec<Token> {
    #[derive(PartialEq, Clone, Copy)]
    enum Block {
        None,
        Light,
        Dark,
        Once,
    }
    let mut block = Block::None;
    let mut tokens: Vec<Token> = Vec::new();
    for line in CSS.lines() {
        let l = line.trim();
        if l.ends_with('{') {
            block = if l.contains(".theme-light") {
                Block::Light
            } else if l.contains(".theme-dark") {
                Block::Dark
            } else if l.starts_with(":root") {
                Block::Once
            } else {
                Block::None
            };
            continue;
        }
        if l.starts_with('}') {
            block = Block::None;
            continue;
        }
        if block == Block::None || !l.starts_with("--") {
            continue;
        }
        let Some((name, rest)) = l.split_once(':') else {
            continue;
        };
        let value = rest.split(';').next().unwrap_or("").trim().to_string();
        let name = name.trim().to_string();
        match (block, tokens.iter_mut().find(|t| t.name == name)) {
            (Block::Dark, Some(t)) => t.dark = value,
            (Block::Light, Some(t)) => {
                t.light = value.clone();
                if t.dark.is_empty() {
                    t.dark = value;
                }
            }
            (_, Some(_)) => {}
            (b, None) => tokens.push(Token {
                name,
                light: value.clone(),
                dark: value,
                once: b == Block::Once,
            }),
        }
    }
    // the optional colours of pictures' categories: no usual value (each
    // picture's own colour holds until a theme sets one)
    for (name, _) in crate::picture_theme::FAMILIES {
        tokens.push(Token {
            name: name.to_string(),
            light: String::new(),
            dark: String::new(),
            once: true,
        });
    }
    tokens
}

/// Every name of the theme, in the stylesheet's order.
pub fn tokens() -> &'static [Token] {
    static TOKENS: OnceLock<Vec<Token>> = OnceLock::new();
    TOKENS.get_or_init(parse)
}

/// The token of a name.
pub fn token(name: &str) -> Option<&'static Token> {
    tokens().iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_and_their_usual_values() {
        let accent = token("--primary-color").unwrap();
        assert_eq!(
            (accent.light.as_str(), accent.dark.as_str()),
            ("#2563eb", "#60a5fa")
        );
        assert!(!accent.once && accent.is_colour());
        // the dark appearance has no text-on-accent of its own: the light one's
        assert_eq!(token("--on-primary").unwrap().dark, "#ffffff");
        let font = token("--font-family").unwrap();
        assert!(font.once && !font.is_colour());
        assert!(token("--view-background").unwrap().once);
        assert!(token("--data-blue").unwrap().light.is_empty());
        assert!(!token("--shadow-small").unwrap().is_colour());
        // every name has a group, every group a name
        for g in GROUPS {
            assert!(tokens().iter().any(|t| group(&t.name) == g), "{g}");
        }
        assert!(tokens().len() > 70);
    }

    #[test]
    fn values_a_file_can_hold() {
        for ok in [
            "#fff",
            "#2563eb",
            "#2563ebcc",
            "rgba(0, 0, 0, 0.5)",
            "white",
            "color-mix(in srgb, red 5%, blue)",
        ] {
            assert!(colour_like(ok) && safe(ok), "{ok}");
        }
        for no in ["#12", "#ggg", "12px", "rgb(1,2", ""] {
            assert!(!colour_like(no), "{no}");
        }
        for no in ["red; } body { display: none", "url(x)", "a\nb", "/* x"] {
            assert!(!safe(no), "{no}");
        }
        assert!(safe("0 1px 3px rgba(0, 0, 0, 0.1)") && safe("Georgia, serif"));
    }
}
