//! The page's appearance: light or dark, chosen by the user (the ☀ button)
//! and at first by the system's preference. The colours themselves are CSS
//! variables of the theme's class; pictures of shared screens are drawn in
//! them and follow by themselves.

use leptos::prelude::*;

/// Theme mode
#[derive(Clone, Copy, PartialEq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    pub fn toggle(&self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
    }

    pub fn class_name(&self) -> &'static str {
        match self {
            ThemeMode::Light => "theme-light",
            ThemeMode::Dark => "theme-dark",
        }
    }
}

/// Gives everything below it the page's theme, as it changes.
#[component]
pub fn ThemeProvider(mode: ReadSignal<ThemeMode>, children: Children) -> impl IntoView {
    provide_context(mode);
    children()
}

/// The page's theme, to follow: read (`get`) in an effect or a view it is
/// read again when the user switches it. `None` outside the app (a screen
/// shown by itself).
pub fn theme_signal() -> Option<ReadSignal<ThemeMode>> {
    use_context::<ReadSignal<ThemeMode>>()
}

/// The page's theme now (not followed: see [`theme_signal`]).
pub fn use_theme() -> ThemeMode {
    theme_signal()
        .map(|mode| mode.get_untracked())
        .unwrap_or_default()
}

/// Detect system color scheme preference (standalone function)
pub fn detect_system_theme() -> ThemeMode {
    // Use eval to check prefers-color-scheme since match_media needs specific feature flag
    if let Ok(result) = js_sys::eval(
        "window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches",
    ) {
        if result.as_bool().unwrap_or(false) {
            return ThemeMode::Dark;
        }
    }
    ThemeMode::Light
}
