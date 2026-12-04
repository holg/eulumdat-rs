//! PDF reports natively (spike S3): the same Typst source as the web,
//! compiled by Typst in Rust (no CLI, no WebAssembly). Fonts are Typst's
//! own, the folders the app adds (bundled fonts) and the system's, opened
//! only when a report uses them.

use std::sync::Arc;
use std::time::Instant;

use crate::job::{JobOutput, Work};
use crate::CandelabraError;

/// Fonts in this folder join the reports' fonts (the app's bundled fonts).
/// Call before the first report.
#[uniffi::export]
pub fn add_report_font_dir(path: String) {
    eulumdat_typst::add_font_dir(path);
}

/// The luminaire report of an LDT / IES text as PDF (`bytes`); `text` is a
/// line with the timings: source, fonts, compile (ms), faces in the book and
/// faces opened.
#[uniffi::export]
pub fn start_luminaire_report(content: String) -> Arc<Work> {
    Work::spawn(move |ctx| {
        ctx.set_phase("source");
        let ldt = crate::luminaire::parse(&content)?;
        let t0 = Instant::now();
        let options = eulumdat_typst::ReportOptions::default();
        let (source, _) = eulumdat_typst::generate_typst_with_files(&ldt, &options.sections);
        let t1 = Instant::now();
        if ctx.cancelled() {
            return Err(CandelabraError::Cancelled);
        }
        ctx.set_phase("fonts");
        ctx.set_progress(0.1);
        let store = eulumdat_typst::font_store();
        let t2 = Instant::now();
        ctx.set_phase("compile");
        ctx.set_progress(0.2);
        let pdf =
            eulumdat_typst::compile_to_pdf(&source).map_err(|e| CandelabraError::Internal {
                message: e.to_string(),
            })?;
        let t3 = Instant::now();
        let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
        Ok(JobOutput {
            text: format!(
                "source {:.0} ms · fonts {:.0} ms · compile {:.0} ms · {} faces, {} opened · {} kB",
                ms(t0, t1),
                ms(t1, t2),
                ms(t2, t3),
                store.len(),
                store.loaded(),
                pdf.len() / 1024
            ),
            bytes: pdf,
        })
    })
}
