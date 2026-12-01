//! Typst compiled in Rust (feature `compile`, the native apps' path): the
//! luminaire report of a template becomes a PDF without the typst CLI.
#![cfg(feature = "compile")]

use std::time::Instant;

#[test]
fn luminaire_report_compiles_natively() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../eulumdat-wasm/templates/road_luminaire.ldt"
    ))
    .unwrap();
    let ldt = eulumdat::Eulumdat::parse(&text).unwrap();
    let options = eulumdat_typst::ReportOptions::default();
    let (source, _) = eulumdat_typst::generate_typst_with_files(&ldt, &options.sections);
    let t = Instant::now();
    let pdf = eulumdat_typst::compile_to_pdf(&source).unwrap();
    let first = t.elapsed();
    let store = eulumdat_typst::font_store();
    eprintln!(
        "first compile {:.0} ms, {} kB, {} faces in the book, {} opened",
        first.as_secs_f64() * 1000.0,
        pdf.len() / 1024,
        store.len(),
        store.loaded()
    );
    if let Some(out) = std::env::var_os("NATIVE_PDF_OUT") {
        std::fs::write(out, &pdf).unwrap();
    }
    assert!(pdf.starts_with(b"%PDF"));
    assert!(pdf.len() > 20_000);
    // fonts are opened lazily: a report needs a handful, not all the system's
    assert!(store.loaded() < 40, "{} faces opened", store.loaded());
    let t = Instant::now();
    let again = eulumdat_typst::compile_to_pdf(&source).unwrap();
    eprintln!(
        "second compile {:.0} ms",
        t.elapsed().as_secs_f64() * 1000.0
    );
    assert!(again.starts_with(b"%PDF"));
}
