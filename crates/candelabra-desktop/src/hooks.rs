//! What a build of the app with more in it adds before it starts
//! ([`crate::run::main`]): the local binary `local/candelabra-gldf` hosts
//! gldf.icu's 3D viewer (gldf-bevy, from the gldf-rs checkout beside this
//! one), which the published crates cannot carry yet.

use std::sync::OnceLock;

/// Plugins for a Bevy tool's app: true when it put them in (the shell then
/// adds none of its own).
pub type BevyPlugins = fn(&crate::skyglow::Wanted, &mut bevy_app::App) -> bool;

static BEVY: OnceLock<BevyPlugins> = OnceLock::new();

/// Register the plugins (once, before [`crate::run::main`]).
pub fn set_bevy(plugins: BevyPlugins) {
    let _ = BEVY.set(plugins);
}

/// The plugins a build registered.
pub fn bevy() -> Option<BevyPlugins> {
    BEVY.get().copied()
}
