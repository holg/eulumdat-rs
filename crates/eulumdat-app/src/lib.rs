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
//! - [`sky_viz`]: pictures of the sky for a place and a moment (SVG).
//! - [`spectral`]: the spectral Monte Carlo traces of the sky and of a
//!   luminaire, and what they give.
//! - [`weighting`]: spectral weighting as its views and reports word and
//!   draw it.

pub mod app;
pub mod chart;
pub mod config;
pub mod demo;
pub mod emergency_plan;
pub mod floor_plan;
/// A luminaire file as a GLDF container (gldf-rs-app's).
#[cfg(feature = "gldf")]
pub use gldf_rs_app::gldf_export;
#[cfg(feature = "gldf")]
pub mod gldf_host;
pub mod goniometer;
pub mod interior_design;
/// An L3D model as a picture, the same on every platform (l3d-rs's).
#[cfg(feature = "gldf")]
pub use l3d_rs_app::l3d_render;
pub mod ldc_chart;
pub mod library;
pub mod links;
pub mod observer;
pub mod ocr_reader;
pub mod outdoor;
pub mod picture_theme;
pub mod project;
pub mod project_files;
pub mod projects;
pub mod screens;
pub mod sensor_plan;
pub mod sensors;
pub mod settings;
pub mod sky_viz;
pub mod spectral;
pub mod theme_tokens;
pub mod tier;
/// The screen protocol: nodes, the builder, sessions, events, patches,
/// effects (gldf-rs-ui's: one runtime for Candelabra, the GLDF app and the
/// L3D app).
pub use gldf_rs_ui::ui;
pub mod weighting;
pub mod weighting_compare;
pub mod workplane_weighting;

/// The strings of the app's languages (a screen's [`ui::Env`] holds one).
pub use eulumdat_i18n as i18n;
