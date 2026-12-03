//! Moving luminaires and sensors on a plan by dragging (Interior designer
//! and outdoor area designer).
//!
//! A layout is computed (grid, automatic placement, …); the items the user
//! moved are kept as [`Moves`](eulumdat_app::sensor_plan::Moves) on top of it, valid for the layout they were
//! made in (`key`). A different layout (another count, another placement)
//! drops them.

/// What a drag on the plan moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveWhat {
    Luminaires,
    Sensors,
    /// Emergency luminaires (Interior designer).
    Emergency,
}

pub use eulumdat_app::sensor_plan::nearest;

/// The viewBox point under the pointer for the first `<svg>` in
/// `container` (viewBox `w` × `h`, `preserveAspectRatio` "meet", the
/// default: scaled uniformly and centred).
pub fn viewbox_point(
    container: &web_sys::Element,
    client_x: f64,
    client_y: f64,
    w: f64,
    h: f64,
) -> Option<(f64, f64)> {
    let svg = container.query_selector("svg").ok().flatten()?;
    let rect = svg.get_bounding_client_rect();
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return None;
    }
    let scale = (rect.width() / w).min(rect.height() / h);
    let off_x = (rect.width() - w * scale) / 2.0;
    let off_y = (rect.height() - h * scale) / 2.0;
    Some((
        (client_x - rect.left() - off_x) / scale,
        (client_y - rect.top() - off_y) / scale,
    ))
}
