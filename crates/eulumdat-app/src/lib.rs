//! The Candelabra application core: what the web app (Leptos) and the
//! native apps (SwiftUI, through `eulumdat-app-ffi`) share beyond the
//! domain crates. App state as plain data, file formats of the app
//! (projects), and the app's use cases, so no app re-implements another's
//! logic. No browser or OS code here: platform needs come in as parameters
//! or small traits.
//!
//! - [`app`]: what the tools of a running app share (the luminaire in
//!   work, the sensors at hand, the units).
//! - [`project`]: projects and the `*.candelabra.json` file format, share
//!   links.
//! - [`library`]: the old library of opened files and content ids.
//! - [`ui`]: screens described once and drawn by every platform's renderer
//!   (the nodes, the builder, sessions, patches).
//! - [`screens`]: the tools' screens.
//! - [`sensors`]: sensor files as the app holds them, the demo sensors.

pub mod app;
pub mod library;
pub mod project;
pub mod screens;
pub mod sensors;
pub mod ui;

/// The strings of the app's languages (a screen's [`ui::Env`] holds one).
pub use eulumdat_i18n as i18n;
