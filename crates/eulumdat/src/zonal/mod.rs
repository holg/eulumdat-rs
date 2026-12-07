//! Zonal Cavity Method — interior lighting design.
//!
//! Implements the IES Zonal Cavity Method for calculating the number
//! of luminaires needed to achieve a target illuminance in a rectangular
//! room. Provides point-by-point overlay for uniformity assessment.

mod compute;
pub mod floor;
pub mod floor3d;
pub mod placed;
mod presets;
mod svg;

pub use compute::{
    compute_cavity_ratios, compute_ppb_overlay, compute_zonal, direct_average,
    effective_cavity_reflectance, find_best_layout, find_layout_in_room, interpolate_cu,
    smallest_layout, CavityResults, LayoutCheck, LightLossFactor, LuminaireLayout, PpbResult,
    Reflectances, Room, SolveMode, ZonalResult,
};
pub use floor::{
    design_room, layout_key, FloorDesign, FloorEmergency, FloorPlanRef, FloorRoom, FloorTotals,
    RoomParams, RoomSummary,
};
pub use placed::{design_placed, PlacedLuminaire, PlacedPhotometry, PlacedResult};
pub use presets::{LlfPreset, ReflectancePreset, RoomPreset};
pub use svg::{PlanFrame, ZonalSvg};
