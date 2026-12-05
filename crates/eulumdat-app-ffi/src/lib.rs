//! The bridge between the native apps (SwiftUI on iPhone, iPad and Mac;
//! Compose on Android) and the Rust app core: uniffi namespace `candelabra`.
//!
//! The app links one static library holding this namespace and the older
//! `eulumdat_ffi` one (whose records are reused here). Long work runs as a
//! [`job::Work`] on Rust threads (progress, cancel, async `wait`); diagrams
//! come as SVG and are rasterised by [`render::render_svg`]. The tools'
//! screens come from shared Rust as [`screens::ScreenSession`]s: the app's
//! renderer draws their nodes.

uniffi::setup_scaffolding!("candelabra");

// the older namespace lives in the same library
pub use eulumdat_ffi;

#[cfg(all(target_os = "android", any(feature = "light-scene", feature = "globe")))]
mod android;
#[cfg(feature = "bevy-apps")]
pub mod bevy_view;
pub mod c_abi;
pub mod error;
#[cfg(feature = "globe")]
pub mod globe;
pub mod job;
#[cfg(feature = "light-scene")]
pub mod light_scene;
pub mod luminaire;
pub mod ocr;
pub mod project;
#[cfg(feature = "light-scene")]
pub mod rays;
pub mod render;
pub mod report;
pub mod screens;
#[cfg(any(feature = "light-scene", feature = "globe"))]
mod view;

pub use error::CandelabraError;

/// Something the app's developer should see (a GPU error, a lost device):
/// stderr, on Android the system log.
#[allow(dead_code)]
pub(crate) fn note(text: &str) {
    #[cfg(all(target_os = "android", any(feature = "light-scene", feature = "globe")))]
    android::log(text);
    #[cfg(not(all(target_os = "android", any(feature = "light-scene", feature = "globe"))))]
    eprintln!("{text}");
}

/// The library's version (the workspace version), for the app's About.
#[uniffi::export]
pub fn library_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
