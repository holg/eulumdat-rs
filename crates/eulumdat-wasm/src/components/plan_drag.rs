//! The point of a plan picture under the pointer (the floor view's plan;
//! the designers' plans are shared screens now, their renderer maps the
//! pointer).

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
