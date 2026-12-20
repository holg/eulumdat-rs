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
    /// A product database to pick luminaires from.
    pub products: Products,
    /// Which parts of the page around the tools are shown.
    pub layout: Layout,
    /// The overview: its list of luminaires and what stands round it.
    pub overview: Overview,
    /// The ending of a project file that is saved (`.candelabra.json`); a
    /// project file is read whatever it is called.
    pub project_suffix: String,
    /// Looks of one's own to choose from beside the build's `theme.css`:
    /// theme files under a name (the theme editor offers them;
    /// `defaults.look` wears one from the first visit).
    pub looks: Vec<SiteLook>,
}

/// The page around the tools: what a site that shows the app inside its
/// own page leaves out. A link may leave out more for one visit
/// (`?hide=header,tabs`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    /// Parts not shown, by the names of [`LAYOUT_PARTS`].
    pub hide: Vec<String>,
}

/// The parts of the page a layout can leave out: the header (name, menus,
/// settings), the line naming the file in work, the box files are dropped
/// on (a file dropped anywhere on the app is still taken), the row of the
/// tools' tabs, the second row of a tool's views, the button back to the
/// overview.
pub const LAYOUT_PARTS: [&str; 6] = [
    "header",
    "file-line",
    "drop-zone",
    "tabs",
    "sub-tabs",
    "back",
];

/// The built-in layouts of the overview's list.
pub const LIST_LAYOUTS: [&str; 3] = ["default", "aec", "alternative"];

/// The columns a list layout can show.
pub const LIST_COLUMNS: [&str; 10] = [
    "name", "cct", "power", "lumens", "lor", "bug", "cri", "beam", "optics", "modules",
];

/// The parts of the overview a config can leave out: the guide ("what would
/// you like to do"), the showcase of the tools, the switch between the
/// list's layouts, the diagrams under the list, the sensors.
pub const OVERVIEW_PARTS: [&str; 5] = ["guide", "showcase", "layout-switch", "diagrams", "sensors"];

/// The overview: the list of the luminaires at hand in layouts to choose
/// from (three built in, any number of one's own) and the parts round it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overview {
    /// The list layout a first visit starts with: one of [`LIST_LAYOUTS`]
    /// or the name of one of `layouts`; empty = `default`.
    pub layout: String,
    /// Built-in layouts not offered, by the names of [`LIST_LAYOUTS`]
    /// (all three left out: only the site's own are offered).
    pub hide_layouts: Vec<String>,
    /// Layouts of one's own, offered after the built-in ones.
    pub layouts: Vec<ListLayout>,
    /// Parts not shown, by the names of [`OVERVIEW_PARTS`].
    pub hide: Vec<String>,
}

/// A list layout of one's own: which columns the list shows and which
/// diagrams stand under it, each in the order given.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ListLayout {
    /// What it is called (its button).
    pub name: String,
    /// Columns, by the names of [`LIST_COLUMNS`].
    pub columns: Vec<String>,
    /// Diagrams, by the ids of the diagram views (`polar`, `cartesian`,
    /// `beam`, `3d`, `heatmap`, `cone`, `vh`, `isolux`, `isolux-bands`,
    /// `iso-view`, `isocandela`, `bug`, `lcs`); empty = none.
    pub diagrams: Vec<String>,
}

impl Overview {
    /// Whether a built-in layout is offered.
    pub fn offers(&self, key: &str) -> bool {
        !self.hide_layouts.iter().any(|k| k == key)
    }

    pub fn hides(&self, part: &str) -> bool {
        self.hide.iter().any(|p| p == part)
    }
}

/// A look of one's own: a theme file under a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SiteLook {
    /// What it is called.
    pub name: String,
    /// Its theme file (an address beside the app, e.g. `themes/ours.css`):
    /// the same names as `theme.css`.
    pub file: String,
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
    /// The name of one of `looks`, worn until the user chooses another;
    /// empty = the build's own look.
    pub look: String,
    /// The presence sensor the designers plan with before the user chooses
    /// one: empty = the one at hand (the project's, in the Demo a demo
    /// sensor), `none` = none until one is chosen.
    pub sensors: String,
}

/// The name `tools.hide` takes the header's File menu away by (About stays,
/// as a button of its own).
pub const FILE_MENU: &str = "file-menu";
/// The name `tools.hide` takes the header's Project menu and the overview's
/// project bar away by.
pub const PROJECT_MENU: &str = "project-menu";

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

/// A product database (a gldf-search index) whose luminaires the app
/// offers in its "Product database" tool.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Products {
    /// Its address, e.g. `https://gldf-search.de`, or a path on the app's own
    /// site (`/pimsearch`); empty = no such tool.
    pub url: String,
    /// What the tool calls it; empty = its address.
    pub title: String,
    /// The calculation API's endpoint that suggests luminaires for a room
    /// (`…/api/v1/catalogs/<id>/suggest`); empty = the Interior designer
    /// does not offer it.
    pub suggest: String,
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
            products: Products::default(),
            layout: Layout::default(),
            overview: Overview::default(),
            project_suffix: crate::project::FILE_SUFFIX.into(),
            looks: Vec::new(),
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
        let products = c.products.url.trim();
        // (a full address, or a path on the app's own site: `/pimsearch`)
        let own_site = products.starts_with('/') && products.trim_end_matches('/').len() > 1;
        if !(products.is_empty()
            || products.starts_with("https://")
            || products.starts_with("http://")
            || own_site)
        {
            return Err(format!(
                "products.url is \"{products}\"; it starts with https://, or with / for a path on the app's own site (not the site's root)"
            ));
        }
        for look in &c.looks {
            if look.name.trim().is_empty() || look.file.trim().is_empty() {
                return Err("looks: each look has a name and a file".into());
            }
        }
        if let Some(part) = c
            .layout
            .hide
            .iter()
            .find(|p| !LAYOUT_PARTS.contains(&p.as_str()))
        {
            return Err(format!(
                "layout.hide names \"{part}\"; the parts are {}",
                LAYOUT_PARTS.join(", ")
            ));
        }
        let o = &c.overview;
        if let Some(part) = o
            .hide
            .iter()
            .find(|p| !OVERVIEW_PARTS.contains(&p.as_str()))
        {
            return Err(format!(
                "overview.hide names \"{part}\"; the parts are {}",
                OVERVIEW_PARTS.join(", ")
            ));
        }
        if let Some(key) = o
            .hide_layouts
            .iter()
            .find(|k| !LIST_LAYOUTS.contains(&k.as_str()))
        {
            return Err(format!(
                "overview.hide_layouts names \"{key}\"; the built-in layouts are {}",
                LIST_LAYOUTS.join(", ")
            ));
        }
        for (i, l) in o.layouts.iter().enumerate() {
            let name = l.name.trim();
            if name.is_empty() || LIST_LAYOUTS.contains(&name) {
                return Err(format!(
                    "overview.layouts: a layout needs a name of its own (not {})",
                    LIST_LAYOUTS.join(", ")
                ));
            }
            if o.layouts[..i].iter().any(|other| other.name.trim() == name) {
                return Err(format!(
                    "overview.layouts: two layouts are called \"{name}\""
                ));
            }
            if l.columns.is_empty() {
                return Err(format!("overview.layouts: \"{name}\" has no columns"));
            }
            if let Some(column) = l
                .columns
                .iter()
                .find(|k| !LIST_COLUMNS.contains(&k.as_str()))
            {
                return Err(format!(
                    "overview.layouts: \"{name}\" names the column \"{column}\"; the columns are {}",
                    LIST_COLUMNS.join(", ")
                ));
            }
            if let Some(d) = l
                .diagrams
                .iter()
                .find(|d| crate::screens::diagrams::View::from_id(d).is_none())
            {
                return Err(format!(
                    "overview.layouts: \"{name}\" names the diagram \"{d}\"; the diagrams are {}",
                    crate::screens::diagrams::View::ALL
                        .iter()
                        .map(|v| v.id())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        let first = o.layout.trim();
        let offered = (LIST_LAYOUTS.contains(&first) && o.offers(first))
            || o.layouts.iter().any(|l| l.name.trim() == first);
        if !(first.is_empty() || offered) {
            return Err(format!(
                "overview.layout is \"{first}\"; it is a built-in layout that is offered ({}) or the name of one of overview.layouts",
                LIST_LAYOUTS.join(", ")
            ));
        }
        let suffix = c.project_suffix.trim();
        if !(suffix.starts_with('.')
            && suffix.to_ascii_lowercase().ends_with(".json")
            && suffix.len() <= 40
            && suffix
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_')))
        {
            return Err(format!(
                "project_suffix is \"{suffix}\"; it starts with a point and ends with .json, e.g. \".candelabra.json\""
            ));
        }
        let sensors = c.defaults.sensors.trim();
        if !(sensors.is_empty() || sensors == "none") {
            return Err(format!(
                "defaults.sensors is \"{sensors}\"; it is \"none\" or empty"
            ));
        }
        let look = c.defaults.look.trim();
        if !look.is_empty() && c.look_file(look).is_none() {
            return Err(format!(
                "defaults.look is \"{look}\"; it names one of looks"
            ));
        }
        Ok(c)
    }

    /// The theme file of the look called `name`.
    pub fn look_file(&self, name: &str) -> Option<&str> {
        let name = name.trim();
        self.looks
            .iter()
            .find(|l| l.name.trim() == name)
            .map(|l| l.file.trim())
    }

    /// The file with every key at its usual value, as shipped with a build.
    pub fn default_text() -> String {
        let mut s = serde_json::to_string_pretty(&Config::default()).unwrap_or_default();
        s.push('\n');
        s
    }

    /// The ending a saved project file gets.
    pub fn project_file(&self, name: &str) -> String {
        format!("{}{}", name.trim(), self.project_suffix.trim())
    }

    /// Whether `tools.hide` names this (a menu of the header: only what is
    /// hidden by name goes, whatever `tools.only` lists).
    pub fn hides(&self, name: &str) -> bool {
        self.tools.hide.iter().any(|r| r == name)
    }

    /// Whether the designers start without a sensor (`defaults.sensors`).
    pub fn no_sensor_at_start(&self) -> bool {
        self.defaults.sensors.trim() == "none"
    }

    /// Whether the navigation offers the tool of `route`.
    pub fn shows(&self, route: &str) -> bool {
        // (the product database only where one is set up)
        if route == "products" && self.products.url.trim().is_empty() {
            return false;
        }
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

#[cfg(test)]
thread_local! {
    /// A test's own settings (tests run side by side; the build's are one).
    static IN_TEST: std::cell::RefCell<Option<Arc<Config>>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `f` with `config` as the build's settings, on this thread only.
#[cfg(test)]
pub fn with<R>(config: Config, f: impl FnOnce() -> R) -> R {
    IN_TEST.with(|c| *c.borrow_mut() = Some(Arc::new(config)));
    let out = f();
    IN_TEST.with(|c| *c.borrow_mut() = None);
    out
}

/// The build's settings.
pub fn get() -> Arc<Config> {
    #[cfg(test)]
    if let Some(c) = IN_TEST.with(|c| c.borrow().clone()) {
        return c;
    }
    slot()
        .read()
        .map(|c| c.clone())
        .unwrap_or_else(|_| Arc::new(Config::default()))
}

/// Puts `config` in use (a shell, once, before it shows anything): the
/// site's own settings.
pub fn set(config: Config) {
    let config = Arc::new(config);
    if let Ok(mut c) = site_slot().write() {
        *c = Some(config.clone());
    }
    if let Ok(mut c) = slot().write() {
        *c = config;
    }
}

fn site_slot() -> &'static std::sync::RwLock<Option<Arc<Config>>> {
    static SITE: std::sync::OnceLock<std::sync::RwLock<Option<Arc<Config>>>> =
        std::sync::OnceLock::new();
    SITE.get_or_init(|| std::sync::RwLock::new(None))
}

/// The settings the site's own file gave (what the admin goes back to),
/// whatever is tried out on top.
pub fn site() -> Arc<Config> {
    site_slot()
        .read()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_else(|| Arc::new(Config::default()))
}

/// Puts `config` in use on top of the site's own, to try it out (the
/// admin; a shell at its start with what the admin kept on this device).
pub fn try_out(config: Config) {
    #[cfg(test)]
    {
        // (tests run side by side: a try stays on its thread)
        IN_TEST.with(|c| *c.borrow_mut() = Some(Arc::new(config)));
    }
    #[cfg(not(test))]
    if let Ok(mut c) = slot().write() {
        *c = Arc::new(config);
    }
}

/// The name the site's settings file has beside the app ([`FILE`] unless
/// the page names another, e.g. `.mysite.json`).
pub fn file_name() -> String {
    name_slot()
        .read()
        .map(|n| n.clone())
        .unwrap_or_else(|_| FILE.to_string())
}

/// A shell says what the settings file is called.
pub fn set_file_name(name: &str) {
    if let Ok(mut n) = name_slot().write() {
        *n = name.to_string();
    }
}

fn name_slot() -> &'static std::sync::RwLock<String> {
    static NAME: std::sync::OnceLock<std::sync::RwLock<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| std::sync::RwLock::new(FILE.to_string()))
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
        let e = Config::parse(r#"{"layout": {"hide": ["tabs", "footer"]}}"#).unwrap_err();
        assert!(e.contains("footer") && e.contains("sub-tabs"), "{e}");
    }

    #[test]
    fn the_page_around_the_tools() {
        let c = Config::parse(
            r#"{"start": "interior", "layout": {"hide": ["file-line", "drop-zone", "tabs", "back"]}}"#,
        )
        .unwrap();
        assert_eq!(c.layout.hide.len(), 4);
        assert!(Config::default().layout.hide.is_empty());
    }
}
