//! Greenhouse Demo — "Vom Schweinestall zum Gewächshaus"
//!
//! An old Münsterland pig barn (brick socle, stepped west gable, gabled
//! roof) rebuilt as a modern glasshouse: everything above the 90 cm brick
//! socle is glazing, four long growing benches fill the nave, and rows of
//! horticultural LED fixtures hang from the roof structure.
//!
//! The point of the demo is the **spectral** stack in 3D:
//!
//! - **Daylight** — real solar position for the site (Lüdinghausen by
//!   default), clear-sky (Perez) or overcast (CIE) availability, daylight
//!   CCT, all from `eulumdat-daylight`; the sky itself is Bevy's physically
//!   based `Atmosphere`.
//! - **Glazing as a spectral material** — float glass, twin-wall
//!   polycarbonate, diffusing film or a green shade net, each with a τ(λ)
//!   curve. The same curve drives the visual tint *and* the photon transport.
//! - **Grow lights with measured SPDs** — four TM-33 / ATLA templates
//!   (full-spectrum white, red/blue, high-blue seedling, 730 nm far-red).
//!   The Bevy light colour is computed from the SPD's chromaticity (CIE XYZ →
//!   linear sRGB), not from a nominal CCT — red/blue spectra are nowhere near
//!   the Planckian locus.
//! - **Canopy PPFD** — an analytic point-by-point calculation over the bench
//!   plane (LDT sampling + inverse square + daylight through the envelope),
//!   converted lux → µmol·m⁻²·s⁻¹ *per source spectrum* (`eulumdat-spectrum`),
//!   rendered as a heat-map overlay with live statistics (avg/min/max,
//!   uniformity, DLI, mixed-light CCT, electric share).
//! - **Spectral Monte Carlo** (press `M`) — the CPU tracer from
//!   `eulumdat-goniosim` re-traces the canopy with one wavelength per photon:
//!   sun disc + sky dome (D-series spectrum) + every LED fixture, through the
//!   spectral glazing, onto a spectral plane detector. Per-cell X/Y/Z/PAR
//!   channels give lux, PPFD and CCT of the mixed light — the reference the
//!   analytic estimate is compared against, plus a daylight factor.
//!
//! Controls:
//!
//! ```text
//! WASD / Q / E        — Move camera (Shift = faster)
//! Right-drag / Arrows — Look around
//! R                   — Reset camera
//! [ / ]               — Hour −/+ 30 min          , / .  — Month −/+
//! K                   — Clear ↔ overcast sky      G      — Cycle glazing
//! 1 – 4               — Grow-light preset          0      — Grow lights off
//! - / =               — Dim −/+ 10 %
//! T                   — Toggle PPFD heat-map      L      — Toggle luminaire models
//! P                   — Toggle photometric solids
//! M                   — Run the spectral Monte Carlo trace
//! ```
//!
//! Run:
//!   cargo run --bin greenhouse-demo -p eulumdat-bevy --features post-process,bevy-ui --release
//!
//! WASM: built by `scripts/build-wasm-split.sh` as its own lazy bundle and
//! opened from the editor with `?wasm=greenhouse_demo` (WebGPU only — the
//! atmosphere and bloom passes need compute + storage textures).
//!
//! The demo itself is `eulumdat_bevy::greenhouse` (a plugin the native apps
//! run in a view of their own); this is its binary and web bundle.

use bevy::prelude::*;
use eulumdat_bevy::greenhouse::{DebugFlags, GreenhousePlugin};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    let debug = {
        let args: Vec<String> = std::env::args().collect();
        if args.iter().any(|a| a == "--selftest") {
            // Headless check of the science path: analytic canopy grid +
            // spectral Monte Carlo for a few presets, no window needed.
            eulumdat_bevy::greenhouse::selftest();
            return;
        }
        let value_of = |flag: &str| {
            args.iter()
                .position(|a| a == flag)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        DebugFlags {
            no_atmosphere: args.iter().any(|a| a == "--no-atmo"),
            screenshot: value_of("--screenshot"),
            screenshot_frame: value_of("--frames")
                .and_then(|v| v.parse().ok())
                .unwrap_or(90),
            outside: args.iter().any(|a| a == "--outside"),
        }
    };
    #[cfg(target_arch = "wasm32")]
    let debug = DebugFlags::default();

    #[allow(unused_mut)]
    let mut window = Window {
        title: "Greenhouse Demo — Vom Schweinestall zum Gewächshaus".into(),
        resolution: (1280u32, 720u32).into(),
        present_mode: bevy::window::PresentMode::Fifo,
        ..default()
    };
    #[cfg(target_arch = "wasm32")]
    {
        window.canvas = Some("#greenhouse-canvas".into());
        window.fit_canvas_to_parent = true;
    }
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins(GreenhousePlugin { debug })
        .run();
}
