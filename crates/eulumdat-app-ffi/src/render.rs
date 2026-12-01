//! SVG → pixels (resvg): how the app shows the diagrams the core draws, the
//! same pictures as the web and the PDF reports.

use std::sync::{Arc, OnceLock};

use resvg::{tiny_skia, usvg};

use crate::CandelabraError;

/// Premultiplied RGBA, rows top to bottom.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// The fonts (loaded once): the system's for now; the app will hand its
/// bundled fonts in (iOS has no readable system font folder).
fn fonts() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    })
    .clone()
}

/// The SVG drawn at `width` × `height` pixels (its view box stretched to
/// fit, aspect kept, centred).
#[uniffi::export]
pub fn render_svg(svg: String, width: u32, height: u32) -> Result<RgbaImage, CandelabraError> {
    if width == 0 || height == 0 || width > 16384 || height > 16384 {
        return Err(CandelabraError::InvalidInput {
            field: "size".into(),
            message: format!("{width} × {height}"),
        });
    }
    let opt = usvg::Options {
        fontdb: fonts(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(&svg, &opt).map_err(|e| CandelabraError::Parse {
        message: e.to_string(),
    })?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(CandelabraError::Internal {
        message: "no pixmap".into(),
    })?;
    let size = tree.size();
    let k = (width as f32 / size.width()).min(height as f32 / size.height());
    let (dx, dy) = (
        (width as f32 - size.width() * k) / 2.0,
        (height as f32 - size.height() * k) / 2.0,
    );
    resvg::render(
        &tree,
        tiny_skia::Transform::from_row(k, 0.0, 0.0, k, dx, dy),
        &mut pixmap.as_mut(),
    );
    Ok(RgbaImage {
        width,
        height,
        pixels: pixmap.take(),
    })
}
