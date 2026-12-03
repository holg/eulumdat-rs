//! The bridge between the native apps (SwiftUI on iPhone, iPad and Mac;
//! later Kotlin) and the Rust app core: uniffi namespace `candelabra`.
//!
//! The app links one static library holding this namespace and the older
//! `eulumdat_ffi` one (whose records are reused here). Long work runs as a
//! [`job::Job`] on Rust threads (progress, cancel, async `wait`); diagrams
//! come as SVG and are rasterised by [`render::render_svg`]. The tools'
//! screens come from shared Rust as [`screens::ScreenSession`]s: the app's
//! renderer draws their nodes.

uniffi::setup_scaffolding!("candelabra");

// the older namespace lives in the same library
pub use eulumdat_ffi;

pub mod bevy_view;
pub mod error;
pub mod globe;
pub mod job;
pub mod light_scene;
pub mod luminaire;
pub mod ocr;
pub mod project;
pub mod render;
pub mod report;
pub mod screens;

pub use error::CandelabraError;

/// The library's version (the workspace version), for the app's About.
#[uniffi::export]
pub fn library_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
