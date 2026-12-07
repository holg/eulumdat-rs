//! What the owner of a build sets beside it, without its code: the file
//! `candelabra.config.json` next to the app. A shell reads it once before it
//! shows anything and hands it over with [`set`]; everything else asks
//! [`get`]. Without a file every value is the usual one.
//!
//! The colours and fonts are not here: they are the theme file's
//! (`theme.css`) and the report style's (`report-style.typ`).
//! `docs/theming.md` describes all three.

use std::sync::{Arc, OnceLock, RwLock};

use serde::{Deserialize, Serialize};

/// The file's name beside the app.
pub const FILE: &str = "candelabra.config.json";
/// The `version` this code reads.
pub const VERSION: u32 = 1;

/// The file's contents. A key the file leaves out keeps its usual value; a
/// key this code does not know is an error (a typing mistake should not
/// pass silently).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The file format: [`VERSION`].
    pub version: u32,
    /// The product's name: in the header, the page's title and the About box.
    pub name: String,
    /// A picture before the name in the header (an address, as the page
    /// would load it); empty = none.
    pub logo: String,
    /// Where the name in the header leads; empty = nowhere.
    pub home: String,
    /// The address of the app, for links that are copied to share.
    pub site: String,
    /// The tool shown first when a link asks for nothing (a catalogue route,
    /// e.g. `interior`); empty = the overview.
    pub start: String,
    /// What a first visit starts with.
    pub defaults: Defaults,
    /// Which tools the navigation offers.
    pub tools: Tools,
    /// The PDF reports.
    pub report: Report,
}

/// What a first visit starts with; what the user chooses later is kept and
/// wins. Empty = as the device says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Defaults {
    /// A language code: en, de, fr, es, it, ru, pt-BR, zh.
    pub language: String,
    /// `si` or `imperial`.
    pub units: String,
    /// `light` or `dark`.
    pub theme: String,
}

/// Which tools the navigation offers, by their catalogue routes. A hidden
/// tool is not listed anywhere; a link that names it still opens it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tools {
    /// Only these, when not empty.
    pub only: Vec<String>,
    /// Not these.
    pub hide: Vec<String>,
}

/// The PDF reports.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Report {
    /// A report style of one's own (an address beside the app, e.g.
    /// `report-style.typ`); empty = the one built in.
    pub style: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: VERSION,
            name: "Candelabra".into(),
            logo: String::new(),
            home: "../".into(),
            site: "https://candelabra.eu/app/".into(),
            start: String::new(),
            defaults: Defaults::default(),
            tools: Tools::default(),
            report: Report::default(),
        }
    }
}

impl Config {
    /// Reads the file's text. The error says what is wrong in plain words
    /// (serde's message names the key and the line).
    pub fn parse(text: &str) -> Result<Self, String> {
        let c: Config = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if c.version != VERSION {
            return Err(format!(
                "version {} is not read by this build (it reads version {VERSION})",
                c.version
            ));
        }
        if c.name.trim().is_empty() {
            return Err("name is empty".into());
        }
        if !matches!(c.defaults.units.as_str(), "" | "si" | "imperial") {
            return Err(format!(
                "defaults.units is \"{}\"; it can be \"si\" or \"imperial\"",
                c.defaults.units
            ));
        }
        if !matches!(c.defaults.theme.as_str(), "" | "light" | "dark") {
            return Err(format!(
                "defaults.theme is \"{}\"; it can be \"light\" or \"dark\"",
                c.defaults.theme
            ));
        }
        Ok(c)
    }

    /// The file with every key at its usual value, as shipped with a build.
    pub fn default_text() -> String {
        let mut s = serde_json::to_string_pretty(&Config::default()).unwrap_or_default();
        s.push('\n');
        s
    }

    /// Whether the navigation offers the tool of `route`.
    pub fn shows(&self, route: &str) -> bool {
        (self.tools.only.is_empty() || self.tools.only.iter().any(|r| r == route))
            && !self.tools.hide.iter().any(|r| r == route)
    }

    /// A link into the app to share: `site` + `rest` (`#interior?…`).
    pub fn app_link(&self, rest: &str) -> String {
        let site = self.site.trim();
        let sep = if site.is_empty() || site.ends_with('/') {
            ""
        } else {
            "/"
        };
        format!("{site}{sep}{rest}")
    }

    /// The product's name where the app shows it: the file's when it gives
    /// one of its own, else `ours` (the name in the user's language).
    pub fn name_or<'a>(&'a self, ours: &'a str) -> &'a str {
        if self.renamed() {
            &self.name
        } else {
            ours
        }
    }

    /// The app's texts under the file's name: every text that names the
    /// product, but the About box and the credit line of reports, which keep
    /// our wording. Unchanged when the file gives no name of its own.
    pub fn renamed_texts(&self, texts: eulumdat_i18n::Locale) -> eulumdat_i18n::Locale {
        if !self.renamed() {
            return texts;
        }
        fn walk(v: &mut serde_json::Value, ours: &str, name: &str) {
            match v {
                serde_json::Value::String(s) if s.contains(ours) => *s = s.replace(ours, name),
                serde_json::Value::Array(a) => a.iter_mut().for_each(|v| walk(v, ours, name)),
                serde_json::Value::Object(o) => {
                    for (key, v) in o.iter_mut() {
                        if key != "about" && key != "report_generated" {
                            walk(v, ours, name);
                        }
                    }
                }
                _ => {}
            }
        }
        let ours = Config::default().name;
        let Ok(mut value) = serde_json::to_value(&texts) else {
            return texts;
        };
        walk(&mut value, &ours, &self.name);
        serde_json::from_value(value).unwrap_or(texts)
    }

    /// Whether the product goes by another name than ours.
    pub fn renamed(&self) -> bool {
        self.name != Config::default().name
    }
}

fn slot() -> &'static RwLock<Arc<Config>> {
    static SLOT: OnceLock<RwLock<Arc<Config>>> = OnceLock::new();
    SLOT.get_or_init(|| RwLock::new(Arc::new(Config::default())))
}

/// The build's settings.
pub fn get() -> Arc<Config> {
    slot()
        .read()
        .map(|c| c.clone())
        .unwrap_or_else(|_| Arc::new(Config::default()))
}

/// Puts `config` in use (a shell, once, before it shows anything).
pub fn set(config: Config) {
    if let Ok(mut c) = slot().write() {
        *c = Arc::new(config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_is_the_usual_values() {
        assert_eq!(
            Config::parse(&Config::default_text()),
            Ok(Config::default())
        );
        assert_eq!(Config::parse("{}"), Ok(Config::default()));
    }

    #[test]
    fn a_file_of_ones_own() {
        let c = Config::parse(
            r#"{"name": "ACME Light", "home": "", "site": "https://light.acme.example",
                "defaults": {"units": "imperial", "theme": "dark"},
                "tools": {"hide": ["street", "quiz"]},
                "report": {"style": "report-style.typ"}}"#,
        )
        .unwrap();
        assert!(c.renamed());
        assert!(!c.shows("street") && c.shows("interior"));
        assert_eq!(
            c.app_link("#interior?l=8"),
            "https://light.acme.example/#interior?l=8"
        );
        let only = Config::parse(r#"{"tools": {"only": ["interior", "diagrams"]}}"#).unwrap();
        assert!(only.shows("interior") && !only.shows("street"));
    }

    #[test]
    fn the_texts_under_another_name() {
        let ours = eulumdat_i18n::Locale::for_code("en");
        assert_eq!(Config::default().renamed_texts(ours.clone()), ours);
        let acme = Config::parse(r#"{"name": "ACME Light"}"#).unwrap();
        let t = acme.renamed_texts(ours.clone());
        assert_eq!(t.ui.header.title, "ACME Light");
        assert_eq!(t.ui.app_bar.showcase, "Everything in ACME Light");
        // (the About box keeps our wording)
        assert_eq!(t.ui.about, ours.ui.about);
    }

    #[test]
    fn mistakes_are_said() {
        let e = Config::parse(r#"{"nmae": "ACME"}"#).unwrap_err();
        assert!(e.contains("nmae"), "{e}");
        assert!(Config::parse(r#"{"version": 2}"#)
            .unwrap_err()
            .contains("version 2"));
        assert!(Config::parse(r#"{"defaults": {"units": "metric"}}"#)
            .unwrap_err()
            .contains("imperial"));
        assert!(Config::parse(r#"{"name": " "}"#).is_err());
    }
}
