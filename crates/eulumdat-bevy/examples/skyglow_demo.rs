//! Skyglow Demo: Darkness Preservation Simulator
//!
//! A Bevy example showcasing skyglow (upward-scattered light pollution)
//! and darkness preservation. The two-mode toggle compares a polluting
//! road luminaire against a fully-shielded preservation-grade fixture
//! at the same target illuminance.
//!
//! Originally a pitch demo for L'Observatoire de la Nuit; the name was
//! generalized to "skyglow" (the IES/IDA term) so the demo works as a
//! vendor-neutral outreach piece for IDA chapters, amateur astronomy
//! clubs, and dark-sky tourism organizations.
//!
//! Controls:
//!
//! ```text
//! Space       — Toggle simulation mode (pollution ↔ preserved)
//! WASD        — Move camera
//! Arrow keys  — Rotate camera (look around)
//! Q / E       — Up / Down
//! Right-click + drag — Look around (mouse)
//! Scroll      — Zoom
//! R           — Reset camera
//! P           — Toggle photometric solid visualization
//! 1 / 2 / 3 / 4 — Switch scene (Sponza / Urban / Bistro / Burg Vischering)
//! Z           — Burg Vischering: raise / lower the drawbridge
//! [ / ]       — Decrease / increase uplight %
//! - / =       — Decrease / increase intensity
//! 9 / 0       — Decrease / increase haze
//! ```
//!
//! Run:
//!   cargo run --example skyglow_demo -p eulumdat-bevy --features post-process,bevy-ui --release

use bevy::prelude::*;
use eulumdat_bevy::skyglow::{parse_cam, DebugFlags, SkyglowPlugin};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    let (debug_flags, scene) = {
        let args: Vec<String> = std::env::args().collect();
        let value = |key: &str| {
            args.iter()
                .find_map(|a| a.strip_prefix(key).map(str::to_string))
        };
        let flags = DebugFlags {
            no_sky: args.iter().any(|a| a == "--no-sky"),
            no_matfix: args.iter().any(|a| a == "--no-matfix"),
            no_lights: args.iter().any(|a| a == "--no-lights"),
            shot: value("--shot="),
            cam: value("--cam=").and_then(|v| parse_cam(&v)),
        };
        let scene = args.iter().skip(1).find(|a| !a.starts_with("--")).cloned();
        if flags.no_sky {
            println!("DEBUG: --no-sky — sky objects disabled");
        }
        if flags.no_matfix {
            println!("DEBUG: --no-matfix — material fixes disabled");
        }
        if flags.no_lights {
            println!("DEBUG: --no-lights — photometric lights disabled");
        }
        (flags, scene)
    };
    #[cfg(target_arch = "wasm32")]
    let (debug_flags, scene) = {
        // Read scene from URL: ?wasm=skyglow_demo&scene=sponza (or bistro)
        #[cfg(feature = "wasm-bindgen")]
        let scene: Option<String> =
            js_sys::eval("new URLSearchParams(window.location.search).get('scene')")
                .ok()
                .and_then(|v| v.as_string());
        #[cfg(not(feature = "wasm-bindgen"))]
        let scene: Option<String> = None;
        // Camera from the link: &cam=x,y,z,lx,ly,lz (position, look-at), the
        // same six numbers as the native --cam=
        #[cfg(feature = "wasm-bindgen")]
        let cam = js_sys::eval("new URLSearchParams(window.location.search).get('cam')")
            .ok()
            .and_then(|v| v.as_string())
            .and_then(|v| parse_cam(&v));
        #[cfg(not(feature = "wasm-bindgen"))]
        let cam = None;
        (
            DebugFlags {
                no_sky: false,
                no_matfix: false,
                no_lights: false,
                shot: None,
                cam,
            },
            scene,
        )
    };

    #[cfg(not(target_arch = "wasm32"))]
    let start_preserved = std::env::args().any(|a| a == "--preserved");
    #[cfg(target_arch = "wasm32")]
    let start_preserved = false;
    #[cfg(not(target_arch = "wasm32"))]
    let start_drawbridge_up = std::env::args().any(|a| a == "--drawbridge-up");
    #[cfg(target_arch = "wasm32")]
    let start_drawbridge_up = false;

    #[allow(unused_mut)]
    let mut window = Window {
        title: "Skyglow Demo — Darkness Preservation Simulator".into(),
        resolution: (1280u32, 720u32).into(),
        present_mode: bevy::window::PresentMode::Fifo,
        ..default()
    };
    #[cfg(target_arch = "wasm32")]
    {
        window.canvas = Some("#skyglow-canvas".into());
        window.fit_canvas_to_parent = true;
    }

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins(SkyglowPlugin {
            scene,
            preserved: start_preserved,
            drawbridge_up: start_drawbridge_up,
            debug: debug_flags,
        })
        .run();
}
