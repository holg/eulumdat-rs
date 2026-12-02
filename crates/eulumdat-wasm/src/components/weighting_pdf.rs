//! PDF reports of the spectral weighting view ("One source" and "Compare
//! sources"): shared parts. The layout is `eulumdat_typst::weighting_report`;
//! the views assemble their content and call [`make_pdf`].
//!
//! References: the curve's own source, licence, attribution and changes
//! (its `# key: value` metadata, as the view shows them), then the
//! illuminants and observers the numbers rest on. Our wording; DOIs only
//! where the repository's data files record them.

pub(crate) use eulumdat_app::weighting::{
    curve_blocks, file_part, footer, references, report_locale, Needs,
};
use leptos::prelude::*;

/// Today as YYYY-MM-DD (browser clock; a fixed date in native tests,
/// where there is no browser).
pub(crate) fn today() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let iso = js_sys::Date::new_0()
            .to_iso_string()
            .as_string()
            .unwrap_or_default();
        iso.get(..10).unwrap_or("").to_string()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        "2026-01-01".to_string()
    }
}

/// Compile a report with the typst CLI when it is installed (native tests);
/// `Ok(false)` when there is no CLI.
#[cfg(test)]
pub(crate) fn typst_cli_compiles(source: &str, name: &str) -> Result<bool, String> {
    let Ok(v) = std::process::Command::new("typst")
        .arg("--version")
        .output()
    else {
        return Ok(false);
    };
    if !v.status.success() {
        return Ok(false);
    }
    // the workspace's git-ignored tmp/, where the PDFs can be looked at
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/test-weighting-pdf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let typ = dir.join(format!("{name}.typ"));
    std::fs::write(&typ, source).map_err(|e| e.to_string())?;
    let out = std::process::Command::new("typst")
        .arg("compile")
        .arg(&typ)
        .arg(dir.join(format!("{name}.pdf")))
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(true)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

/// Compile the Typst source in the browser and download the PDF; when that
/// fails, download the source instead and say so (`status`).
pub(crate) fn make_pdf(
    source: String,
    file: String,
    busy: RwSignal<bool>,
    status: RwSignal<Option<String>>,
    failed_note: String,
) {
    busy.set(true);
    status.set(None);
    wasm_bindgen_futures::spawn_local(async move {
        match super::app::compile_typst_to_pdf(&source).await {
            Ok(pdf) => super::file_handler::download_bytes(&file, &pdf, "application/pdf"),
            Err(e) => {
                web_sys::console::error_1(&format!("weighting PDF failed: {e}").into());
                super::file_handler::download_file(
                    &file.replace(".pdf", ".typ"),
                    &source,
                    "text/plain",
                );
                status.set(Some(failed_note));
            }
        }
        busy.set(false);
    });
}
