//! What the designers still share here around their sensor planning (the
//! planning itself is the shared fragment `sensor-planning` of eulumdat-app,
//! hosted by `crate::shell::sensor_planner`).

use leptos::prelude::*;

pub use eulumdat_app::sensor_plan::motion_label;

/// Fill `{key}` placeholders.
pub fn fill(s: &str, vals: &[(&str, String)]) -> String {
    let mut out = s.to_string();
    for (k, v) in vals {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Requests to the designer shown (Interior or outdoor area; context,
/// provided by `App`): use this sensor (name in the app's sensor list),
/// e.g. picked in the header's project menu.
#[derive(Clone, Copy)]
pub struct InteriorRequests {
    pub pick: RwSignal<Option<String>>,
}
