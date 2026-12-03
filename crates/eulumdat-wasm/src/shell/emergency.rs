//! The standard an emergency lighting plan starts with in this browser.

use eulumdat_app::emergency_plan::standard_for_language;

/// The standard a plan starts with when its link names none: from the UI
/// language, else the browser's region (en-US → NFPA 101 …), else EN
/// 1838:2024 (the current edition; links name `emstd=en1838` for 2013).
pub fn emergency_standard(ui_code: &str) -> String {
    let browser = web_sys::window()
        .and_then(|w| w.navigator().language())
        .unwrap_or_default();
    standard_for_language(ui_code, &browser).to_string()
}
