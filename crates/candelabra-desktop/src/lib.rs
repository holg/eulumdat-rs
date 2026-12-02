//! Candelabra's desktop app (Windows, Linux, macOS): the shared screens of
//! `eulumdat-app` drawn with egui.
//!
//! - [`screen`]: the renderer (one for every screen).
//! - [`app`]: the app around the screens (the list of tools, what the
//!   platform does for a screen).
//! - [`paint`]: egui drawn with wgpu, into the window or into a picture.

pub mod app;
pub mod paint;
pub mod screen;

/// Fonts of the system that carry the symbols the app's texts use (✓ ✕ ▲
/// ◌ …), tried in this order; the first found is added.
const SYMBOL_FONTS: [&str; 6] = [
    "Apple Symbols",
    "Segoe UI Symbol",
    "Noto Sans Symbols2",
    "Noto Sans Symbols",
    "DejaVu Sans",
    "Arial Unicode MS",
];

/// What an egui context needs before a screen is drawn in it: fonts for the
/// characters egui's own lack. The system's fonts are found by script when
/// they are first needed (Chinese, Cyrillic, emoji); a symbol font is added
/// up front (symbols belong to no script). What nothing can draw shows as a
/// box, never as an error.
pub fn setup(ctx: &egui::Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily, MissingGlyphPolicy};
    ctx.set_missing_glyph_policy(MissingGlyphPolicy::Tofu);
    ctx.add_font_provider(std::sync::Arc::new(
        egui_system_font_provider::SystemFontProvider::new(),
    ));
    let mut fonts = fontdb::Database::new();
    fonts.load_system_fonts();
    for family in SYMBOL_FONTS {
        let query = fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            ..Default::default()
        };
        let Some(bytes) = fonts
            .query(&query)
            .and_then(|id| fonts.with_face_data(id, |data, _| data.to_vec()))
        else {
            continue;
        };
        ctx.add_font(FontInsert::new(
            "symbols",
            egui::FontData::from_owned(bytes),
            vec![
                InsertFontFamily {
                    family: egui::FontFamily::Proportional,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: egui::FontFamily::Monospace,
                    priority: FontPriority::Lowest,
                },
            ],
        ));
        break;
    }
}
