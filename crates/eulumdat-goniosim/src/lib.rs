//! eulumdat-goniosim — CPU Monte Carlo photon tracer for virtual goniophotometry.
//!
//! Pure Rust crate for tracing photons through luminaire geometry and collecting
//! them on a virtual goniophotometer sphere. This is the **reference implementation**
//! that produces numerically correct results. Any future GPU tracer must validate
//! against it.
//!
//! # Two-Layer Material System
//!
//! Users work with [`MaterialParams`] using manufacturer datasheet values
//! (reflectance %, IOR, transmittance %, thickness, diffusion %).
//! The tracer converts them to internal physics representations automatically.
//!
//! # Example
//!
//! ```rust,no_run
//! use eulumdat_goniosim::*;
//!
//! // Build a scene: LED + white housing + opal PMMA cover
//! let scene = SceneBuilder::new()
//!     .source(Source::Led {
//!         position: nalgebra::Point3::origin(),
//!         direction: nalgebra::Unit::new_unchecked(
//!             nalgebra::Vector3::new(0.0, 0.0, -1.0),
//!         ),
//!         half_angle_deg: 60.0,
//!         flux_lm: 1000.0,
//!     })
//!     .reflector(catalog::white_paint(), ReflectorPlacement {
//!         distance_mm: 25.0,
//!         length_mm: 50.0,
//!         side: ReflectorSide::Surround,
//!     })
//!     .cover(catalog::opal_pmma_3mm(), CoverPlacement {
//!         distance_mm: 40.0,
//!         width_mm: 60.0,
//!         height_mm: 60.0,
//!     })
//!     .build();
//!
//! // Trace 1M photons
//! let config = TracerConfig {
//!     num_photons: 1_000_000,
//!     ..TracerConfig::default()
//! };
//! let result = Tracer::trace(&scene, &config);
//!
//! // Export to EULUMDAT
//! let ldt = detector_to_eulumdat(
//!     &result.detector,
//!     1000.0,
//!     &ExportConfig::default(),
//! );
//! let ldt_string = ldt.to_ldt();
//! ```

pub mod catalog;
pub mod daylight;
pub mod detector;
pub mod export;
pub mod geometry;
pub mod illuminance;
pub mod material;
pub mod nightlight;
pub mod ray;
pub mod scene;
pub mod source;
pub mod spectrum;
pub mod tracer;

/// Material index type.
pub type MaterialId = usize;

// Re-export dependencies for downstream crates (e.g. eulumdat-wasm)
pub use nalgebra;
pub use rand;
pub use rand_xoshiro;

// Re-exports for convenience
pub use catalog::material_catalog;
pub use daylight::{sun_source, world_to_sim, PlaneDetector, SkyDomeSource};
pub use detector::Detector;
pub use export::{
    detector_steps, detector_to_eulumdat, detector_to_eulumdat_at_angles,
    detector_to_eulumdat_with_lamp_flux, simulate, simulate_cover, simulation_result,
    traced_luminaire, transmittance_curve, Cover, CoverSimulation, ExportConfig, Simulation,
    COVER_HALF_SIZE_M,
};
pub use geometry::{Primitive, SceneObject};
pub use illuminance::{daylight_factor_grid, trace_illuminance, IlluminanceResult};
pub use material::{Interaction, Material, MaterialParams, SpectralOverride};
pub use nightlight::{
    moon_illuminance, moon_source, moon_spectrum, night_sky_source, DarkSkyReport, MOON_CCT_K,
};
pub use ray::{HitRecord, Photon, Ray};
pub use scene::{
    bare_isotropic, bare_lambertian, led_housing_with_cover, led_with_housing,
    roundtrip_validation, CoverPlacement, ReflectorPlacement, ReflectorSide, Scene, SceneBuilder,
};
pub use source::{RayColour, RaySetSource, Source};
pub use spectrum::{
    luminous_efficacy_at, spectral_band_centres, ChannelWeights, DetectorMode, SourceSpectrum,
    SpectralDetector, WeightedChannels, SPECTRAL_BANDS, SPECTRAL_START_NM, SPECTRAL_STEP_NM,
};
pub use tracer::{
    PhotonTrail, ProgressInfo, TraceRun, Tracer, TracerConfig, TracerResult, TracerStats,
    TrailEvent, TrailPoint,
};
