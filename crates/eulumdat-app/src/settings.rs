//! The app's own settings, kept between runs among the shells' stored
//! values (the web's localStorage as `eulumdat_<key>`, a native app's
//! defaults): the appearance, the units, the photometric observer, the
//! language, the welcome page at start and where the menus go.
//!
//! The keys of the units, the observer and the language are the web's, so
//! a setting means the same on every shell.

use crate::app::CandelabraExt;
use std::collections::BTreeMap;

use eulumdat::UnitSystem;
use eulumdat_spectrum::observer::Observer;

use crate::app::AppCtx;

/// The stored keys.
pub mod key {
    /// `light` | `dark`; none: as the system is.
    pub const THEME: &str = "theme";
    /// `metric` | `imperial` (the web's `eulumdat_unit_system`).
    pub const UNITS: &str = "unit_system";
    /// `v2` | `v10` (the web's `eulumdat_observer`).
    pub const OBSERVER: &str = "observer";
    /// A language code, `de`, `pt-BR` … (the web's `eulumdat_language`).
    pub const LANGUAGE: &str = "language";
    /// `0`: the welcome page does not open at start; none: it does.
    pub const WELCOME: &str = "welcome_at_start";
    /// `menubar`: the File and Project menus are in the system's menu bar
    /// (the Mac); none: in the window's top panel.
    pub const MENUS: &str = "menus";
}

/// Light or dark, or as the system is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn id(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "system" => Some(Theme::System),
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        }
    }

    /// Dark under this setting, when the system's is `system_dark`.
    pub fn dark(self, system_dark: bool) -> bool {
        match self {
            Theme::System => system_dark,
            Theme::Light => false,
            Theme::Dark => true,
        }
    }
}

/// Where the File and Project menus are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuPlace {
    /// In the window's top panel (as on the web).
    #[default]
    Window,
    /// In the system's menu bar (the Mac).
    MenuBar,
}

impl MenuPlace {
    pub fn id(self) -> &'static str {
        match self {
            MenuPlace::Window => "window",
            MenuPlace::MenuBar => "menubar",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "window" => Some(MenuPlace::Window),
            "menubar" => Some(MenuPlace::MenuBar),
            _ => None,
        }
    }
}

pub fn units_id(units: UnitSystem) -> &'static str {
    match units {
        UnitSystem::Metric => "metric",
        UnitSystem::Imperial => "imperial",
    }
}

pub fn units_from_id(id: &str) -> Option<UnitSystem> {
    match id.to_ascii_lowercase().as_str() {
        "metric" | "si" => Some(UnitSystem::Metric),
        "imperial" | "imp" => Some(UnitSystem::Imperial),
        _ => None,
    }
}

/// The settings as they were kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: Theme,
    pub units: UnitSystem,
    pub observer: Observer,
    /// The language chosen; `None`: the system's.
    pub language: Option<String>,
    /// The welcome page opens at start.
    pub welcome_at_start: bool,
    pub menus: MenuPlace,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            units: UnitSystem::Metric,
            observer: Observer::V2,
            language: None,
            welcome_at_start: true,
            menus: MenuPlace::Window,
        }
    }
}

impl Settings {
    /// From the stored values (what is not there or not understood keeps
    /// its usual value).
    pub fn from_stored(stored: &BTreeMap<String, String>) -> Self {
        let get = |k: &str| stored.get(k).map(String::as_str);
        let usual = Self::default();
        Self {
            theme: get(key::THEME)
                .and_then(Theme::from_id)
                .unwrap_or(usual.theme),
            units: get(key::UNITS)
                .and_then(units_from_id)
                .unwrap_or(usual.units),
            observer: get(key::OBSERVER)
                .and_then(Observer::from_id)
                .unwrap_or(usual.observer),
            language: get(key::LANGUAGE)
                .map(str::trim)
                .filter(|code| !code.is_empty())
                .map(|code| eulumdat_i18n::Language::from_code(code).code().to_string()),
            welcome_at_start: get(key::WELCOME) != Some("0"),
            menus: get(key::MENUS)
                .and_then(MenuPlace::from_id)
                .unwrap_or(usual.menus),
        }
    }

    /// The tools' part of them into the app's state: the units and the
    /// observer.
    pub fn apply(&self, app: &AppCtx) {
        let (units, observer) = app.read(|s| (s.units, s.observer));
        if units != self.units || observer != self.observer {
            app.update(|s| {
                s.units = self.units;
                s.observer = self.observer;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn nothing_kept_is_the_usual() {
        assert_eq!(Settings::from_stored(&BTreeMap::new()), Settings::default());
        let s = Settings::default();
        assert!(s.welcome_at_start);
        assert_eq!(s.menus, MenuPlace::Window);
        assert!(!s.theme.dark(false) && s.theme.dark(true));
    }

    #[test]
    fn the_web_s_values_read() {
        let s = Settings::from_stored(&stored(&[
            ("theme", "dark"),
            ("unit_system", "imperial"),
            ("observer", "v10"),
            ("language", "pt-BR"),
            ("welcome_at_start", "0"),
            ("menus", "menubar"),
        ]));
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.units, UnitSystem::Imperial);
        assert_eq!(s.observer, Observer::V10);
        assert_eq!(s.language.as_deref(), Some("pt-BR"));
        assert!(!s.welcome_at_start);
        assert_eq!(s.menus, MenuPlace::MenuBar);
        // what is not understood keeps the usual value
        let odd = Settings::from_stored(&stored(&[("theme", "sepia"), ("unit_system", "x")]));
        assert_eq!((odd.theme, odd.units), (Theme::System, UnitSystem::Metric));
    }

    #[test]
    fn applied_to_the_app() {
        let app = AppCtx::new();
        let s = Settings::from_stored(&stored(&[("unit_system", "imperial"), ("observer", "v10")]));
        s.apply(&app);
        assert_eq!(
            app.read(|a| (a.units, a.observer)),
            (UnitSystem::Imperial, Observer::V10)
        );
    }
}
