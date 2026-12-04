//! The viewer in a host that runs it in a view of its own (the native apps'
//! TM-25 tool): its settings in, its state and files out, where the web
//! page uses the browser's storage for both.

use bevy::prelude::*;

use super::{
    exports_json, status_json, subset_lighttools_bytes, subset_lighttools_sampled_bytes,
    subset_tm25_bytes, HostViews, LoadChannel, Tm25Data, Tm25Settings,
};

/// What the viewer has, for its host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostState {
    /// The file being read or shown (its name).
    pub file: Option<String>,
    /// A file is being read; how far (rays read, rays in the file).
    pub busy: bool,
    pub progress: Option<(u64, u64)>,
    /// Why the last file could not be read.
    pub error: Option<String>,
    /// Files loaded, changes of the status (a file, a new map on the
    /// target plane) and of the camera's view (the luminance map), counted.
    pub seen: (u64, u64, u64),
    /// The loaded file's status as the web page gets it (JSON); only when
    /// it changed since the count the host asked with.
    pub status: Option<String>,
    /// The loaded file's files (JSON); only for a file the host has not
    /// had yet.
    pub exports: Option<String>,
    /// The luminance map seen from the camera (JSON, empty: none) and how
    /// many rays head towards it (JSON, empty: the camera view is off); only
    /// when they changed since the count the host asked with.
    pub luminance: Option<String>,
    pub camera_view: Option<String>,
}

/// The viewer's state; `seen` = the counts of [`HostState::seen`] the host
/// has already.
pub fn host_state(world: &World, seen: (u64, u64, u64)) -> HostState {
    let mut state = HostState::default();
    if let Some(chan) = world.get_resource::<LoadChannel>() {
        state.file = chan.file.clone();
        state.busy = chan.busy;
        state.progress = chan.progress;
        state.error = chan.error.clone();
    }
    if let Some(views) = world.get_resource::<HostViews>() {
        state.seen.2 = views.changes;
        if views.changes != seen.2 {
            state.luminance = Some(views.luminance.clone().unwrap_or_default());
            state.camera_view = Some(views.camera.clone().unwrap_or_default());
        }
    }
    if let Some(data) = world.get_resource::<Tm25Data>() {
        state.seen.0 = data.loads;
        state.seen.1 = data.changes;
        if let Some(l) = &data.loaded {
            if data.changes != seen.1 {
                state.status = Some(status_json(l, data.irradiance.as_ref()));
            }
            if data.loads != seen.0 {
                state.exports = Some(exports_json(l));
            }
        }
    }
    state
}

/// Show the viewer with these settings (from the host's panel).
pub fn set_settings(world: &mut World, settings: Tm25Settings) {
    let changed = world
        .get_resource::<Tm25Settings>()
        .is_none_or(|now| *now != settings);
    if changed {
        world.insert_resource(settings);
        if let Some(mut data) = world.get_resource_mut::<Tm25Data>() {
            data.dirty = true;
        }
    }
}

/// A file only the viewer has: `lighttools` (the kept rays as a LightTools
/// `.ray`), `lighttools_sampled` (with a wavelength drawn per ray) or
/// `gonio` (the kept rays as a TM-25 file, flux rescaled to the file's: the
/// goniometer's near-field source).
pub fn host_file(world: &World, kind: &str) -> Option<Vec<u8>> {
    let l = world.get_resource::<Tm25Data>()?.loaded.as_ref()?;
    let bytes = match kind {
        "lighttools" => subset_lighttools_bytes(l),
        "lighttools_sampled" => subset_lighttools_sampled_bytes(l),
        "gonio" => subset_tm25_bytes(l),
        _ => return None,
    };
    (!bytes.is_empty()).then_some(bytes)
}
