//! The Candelabra application core: what the web app (Leptos) and the
//! native apps (SwiftUI, through `eulumdat-app-ffi`) share beyond the
//! domain crates. App state as plain data, file formats of the app
//! (projects), and the app's use cases, so no app re-implements another's
//! logic. No browser or OS code here: platform needs come in as parameters
//! or small traits.
//!
//! - [`project`]: projects and the `*.candelabra.json` file format, share
//!   links.
//! - [`library`]: the old library of opened files and content ids.

pub mod library;
pub mod project;
