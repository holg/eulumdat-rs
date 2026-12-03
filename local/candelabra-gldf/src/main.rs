//! Candelabra's desktop app with gldf.icu's 3D variant viewer: gldf-bevy
//! (Bevy 0.20, ../gldf-rs) registered as the plugins of the app's GLDF tool
//! (`🎬 3D variant viewer`), then the app itself, with all its options.
//!
//!   scripts/candelabra-gldf.sh [file.gldf] [--screen gldf-3d] …

use candelabra_desktop::skyglow::Wanted;

/// The viewer for the GLDF tool's window: the variant's scene.
fn gldf_viewer(wanted: &Wanted, app: &mut bevy_app::App) -> bool {
    let Wanted::Gldf { gldf, variant, .. } = wanted else {
        return false;
    };
    let scene = gldf_bevy::scene_bundle::load_scene_from_bytes(gldf.bytes.to_vec(), *variant)
        .unwrap_or_else(|e| {
            eprintln!("gldf-bevy: {e:#}");
            Default::default()
        });
    app.add_plugins(gldf_bevy::GldfViewerPlugin::new(scene));
    true
}

fn main() {
    candelabra_desktop::hooks::set_bevy(gldf_viewer);
    candelabra_desktop::run::main();
}
