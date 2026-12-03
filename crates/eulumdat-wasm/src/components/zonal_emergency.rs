//! What the whole-floor view takes from a room's emergency planning (the
//! planning itself is shared code: `eulumdat_app::emergency_plan` and the
//! fragments `emergency-planning` / `emergency-results`, hosted by
//! `crate::shell::emergency_planner`).

pub use crate::shell::emergency_standard as default_standard;
pub use eulumdat_app::emergency_plan::{
    check_row, demo_ldt, facing_from_walls, floor_bands, floor_svg, kind_icon, kind_label,
    place_label, POINT_KINDS,
};
