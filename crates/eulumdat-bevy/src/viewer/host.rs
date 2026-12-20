//! The 3D viewer in a host's own view or window (the native apps' 3D scene
//! tool): the host sets its settings (the same JSON the web page writes
//! into the browser's storage: `eulumdat_app::screens::scene3d`) and its
//! luminaire; the viewer rebuilds its lights when either changes.

use bevy::prelude::*;
use eulumdat::Eulumdat;

use super::ViewerSettings;

/// Show the viewer with these settings (JSON). Whether they could be read.
pub fn set_settings_json(world: &mut World, json: &str) -> bool {
    let Some(current) = world.get_resource::<ViewerSettings>() else {
        return false;
    };
    let Some(next) = super::wasm_sync::parse_viewer_settings_json(json, current) else {
        return false;
    };
    world.insert_resource(next);
    true
}

/// Draw the luminaire as this 3D body (the Light scene's triangles of a
/// product's model); `None`: the box of the file's dimensions again.
pub fn set_body(world: &mut World, tris: Option<&[eulumdat_scene::mesh::GpuTri]>) {
    super::body::set_body(world, tris);
}

/// Light the scene with this luminaire.
pub fn set_luminaire(world: &mut World, ldt: Eulumdat) {
    if let Some(mut settings) = world.get_resource_mut::<ViewerSettings>() {
        settings.ldc_data = Some(ldt);
    }
}
