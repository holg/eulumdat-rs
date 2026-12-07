//! The look of every PDF report, in one replaceable Typst file.
//!
//! Each report generator writes its content and starts it with
//! [`Head::preamble`]: the style file (colours, font, paper, foot line and
//! the `report` function that sets up the page) followed by one call of
//! `report` with what this report wants. The file built in is
//! [`DEFAULT`]; [`set`] puts another one in its place for the whole process,
//! so a build can be given a look of its own without its code.
//!
//! A style file must define what [`NAMES`] lists.

use std::sync::{Arc, OnceLock, RwLock};

/// The style file built in.
pub const DEFAULT: &str = include_str!("../data/report-style.typ");

/// What a style file must define: the reports use these names.
pub const NAMES: &[&str] = &[
    "style-accent",
    "style-muted",
    "style-note",
    "style-rule",
    "style-rule-strong",
    "style-panel",
    "style-panel-edge",
    "report",
];

fn slot() -> &'static RwLock<Option<Arc<str>>> {
    static SLOT: OnceLock<RwLock<Option<Arc<str>>>> = OnceLock::new();
    SLOT.get_or_init(|| RwLock::new(None))
}

/// Uses `source` as the style file of every report made from now on;
/// `None` goes back to [`DEFAULT`].
pub fn set(source: Option<String>) {
    if let Ok(mut s) = slot().write() {
        *s = source.map(Arc::from);
    }
}

/// The style file in use.
pub fn source() -> Arc<str> {
    slot()
        .read()
        .ok()
        .and_then(|s| s.clone())
        .unwrap_or_else(|| Arc::from(DEFAULT))
}

/// The names of [`NAMES`] that `source` does not define (`#let name`).
pub fn missing(source: &str) -> Vec<&'static str> {
    NAMES
        .iter()
        .copied()
        .filter(|n| {
            !source.lines().any(|l| {
                l.strip_prefix("#let ")
                    .and_then(|r| r.strip_prefix(n))
                    .is_some_and(|r| r.starts_with([' ', '(', '=']))
            })
        })
        .collect()
}

/// What one report asks of the page. Texts are Typst: `title` and `author`
/// are put into a string (escaped here), `header` and `footer` are markup
/// the caller has escaped.
#[derive(Clone, Debug)]
pub struct Head<'a> {
    pub title: &'a str,
    pub author: &'a str,
    /// At the top of every page after the first, the page number beside it.
    pub header: Option<&'a str>,
    /// The foot line.
    pub footer: Option<&'a str>,
    /// The foot line on the first page too.
    pub footer_first: bool,
    /// The foot line in the middle instead of at the right.
    pub footer_centred: bool,
    /// A Typst length or dictionary, e.g. `(x: 2cm, y: 2.5cm)`.
    pub margin: &'a str,
    /// Landscape.
    pub flipped: bool,
    /// Text size, e.g. `10pt`.
    pub size: &'a str,
    pub font: Option<&'a str>,
    pub lang: &'a str,
    /// Heading numbering, e.g. `1.1`.
    pub numbering: Option<&'a str>,
    pub justify: bool,
}

impl Default for Head<'_> {
    fn default() -> Self {
        Self {
            title: "",
            author: "",
            header: None,
            footer: None,
            footer_first: true,
            footer_centred: false,
            margin: "2cm",
            flipped: false,
            size: "10pt",
            font: None,
            lang: "en",
            numbering: None,
            justify: false,
        }
    }
}

fn string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Head<'_> {
    /// The call of `report` alone, for a source that already has the style.
    pub fn call(&self) -> String {
        let mut a = vec![
            format!("title: {}", string(self.title)),
            format!("author: {}", string(self.author)),
            format!("margin: {}", self.margin),
            format!("size: {}", self.size),
            format!("lang: {}", string(self.lang)),
        ];
        if let Some(h) = self.header {
            a.push(format!("header: [{h}]"));
        }
        if let Some(f) = self.footer {
            a.push(format!("footer: [{f}]"));
        }
        if !self.footer_first {
            a.push("footer-first: false".into());
        }
        if self.footer_centred {
            a.push("footer-align: center".into());
        }
        if self.flipped {
            a.push("flipped: true".into());
        }
        if let Some(f) = self.font {
            a.push(format!("font: {}", string(f)));
        }
        if let Some(n) = self.numbering {
            a.push(format!("numbering: {}", string(n)));
        }
        if self.justify {
            a.push("justify: true".into());
        }
        format!("#show: report.with(\n  {},\n)\n", a.join(",\n  "))
    }

    /// The start of a report: the style file in use, then the call.
    pub fn preamble(&self) -> String {
        format!("{}\n{}\n", source().trim_end(), self.call())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_style_defines_every_name() {
        assert!(missing(DEFAULT).is_empty(), "{:?}", missing(DEFAULT));
        assert_eq!(missing("#let report(body) = body\n").len(), NAMES.len() - 1);
    }

    #[test]
    fn a_head_as_a_call() {
        let h = Head {
            title: "A \"quoted\" title",
            header: Some("Sensor report"),
            footer: Some("Generated"),
            numbering: Some("1."),
            ..Head::default()
        };
        let c = h.call();
        assert!(c.starts_with("#show: report.with(\n  title: \"A \\\"quoted\\\" title\","));
        assert!(c.contains("header: [Sensor report]"));
        assert!(c.contains("numbering: \"1.\""));
        assert!(!c.contains("flipped"));
        assert!(h.preamble().contains("#let report("));
    }
}
