//! PDF reports of the spectral weighting view ("One source" and "Compare
//! sources"): shared parts. The layout is `eulumdat_typst::weighting_report`;
//! the views assemble their content and call [`make_pdf`].
//!
//! References: the curve's own source, licence, attribution and changes
//! (its `# key: value` metadata, as the view shows them), then the
//! illuminants and observers the numbers rest on. Our wording; DOIs only
//! where the repository's data files record them.

use super::weighting_view::{fill, info_line, preset_name};
use eulumdat_i18n::{Locale, UiWeighting};
use eulumdat_spectrum::weighting::WeightingCurve;
use eulumdat_typst::{Block, Field};
use leptos::prelude::*;

/// Version line of the footer.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

const REF_A: &str = "CIE standard illuminant A: a Planckian radiator of 2848 K with c₂ = 1.435 × 10⁻² m·K (2856 K with today's c₂), calculated from its defining formula (CIE 015:2018 Colorimetry, 4th edition; ISO/CIE 11664-2).";
const REF_D65: &str = "CIE standard illuminant D65 and the α-opic quantities of CIE S 026/E:2018 (System for metrology of optical radiation for ipRGC-influenced responses to light); D65 values from the CIE S 026 α-opic Toolbox v1.049a.";
const REF_BLACKBODY: &str =
    "Blackbody (Planckian radiator): Planck's law with c₂ = 1.438 776 9 × 10⁻² m·K.";
const REF_V: &str = "Photopic luminous efficiency V(λ): the CIE 1931 2° colour-matching function ȳ(λ), 380–780 nm at 5 nm (CIE 015:2018).";
const REF_V10: &str = "CIE 10° supplementary observer V10(λ): ȳ10(λ) of the CIE dataset \"CIE 1964 colour-matching functions, 10 degree observer\", https://doi.org/10.25039/CIE.DS.sqksu2n5 (CC BY-SA 4.0), every fifth value, 380–780 nm.";
const REF_FRYC: &str = "Fryc I, Listowski M, Supronowicz R, Fryc J, Mozyrska D (2026). Installation-level quantification of the systematic difference in indoor LED lighting energy demand between the CIE 2° standard and CIE 10° supplementary photometric observers. Scientific Reports. https://doi.org/10.1038/s41598-026-79196-5 (method of δΦv and R).";

/// Which illuminants and observers a report rests on.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Needs {
    pub illuminant_a: bool,
    pub d65: bool,
    pub blackbody: bool,
    /// V10(λ) and the observer comparison (δΦv) of Fryc et al. 2026.
    pub observer_10: bool,
}

/// The language of the report: the UI's, except Chinese, which the
/// browser's Typst cannot set (it has no CJK font): English then.
pub(crate) fn report_locale(l: &Locale) -> Locale {
    if l.meta.code.to_ascii_lowercase().starts_with("zh") {
        Locale::english()
    } else {
        l.clone()
    }
}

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

/// Footer line.
pub(crate) fn footer(t: &UiWeighting) -> String {
    fill(&t.report_generated, &[("{version}", VERSION.to_string())])
}

/// A file name part from a curve id or name.
pub(crate) fn file_part(s: &str) -> String {
    let p: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let p = p.trim_matches('_').to_string();
    if p.is_empty() {
        "curve".into()
    } else {
        p
    }
}

/// The curve's section: name, kind · reference · basis, where it comes
/// from (the same lines as the view), the licence status.
pub(crate) fn curve_blocks(t: &UiWeighting, c: &WeightingCurve) -> Vec<Block> {
    let mut b = vec![
        Block::Heading(t.report_curve.clone()),
        Block::Paragraph(preset_name(t, c)),
        Block::Note(info_line(t, c)),
    ];
    let fields: Vec<Field> = [
        ("purpose", &t.meta_purpose),
        ("source", &t.meta_source),
        ("medium", &t.meta_medium),
        ("range", &t.meta_range),
        ("licence", &t.meta_licence),
        ("attribution", &t.meta_attribution),
        ("changes", &t.meta_changes),
    ]
    .into_iter()
    .filter_map(|(k, label)| c.meta(k).map(|v| Field::new(label.clone(), v)))
    .collect();
    if !fields.is_empty() {
        b.push(Block::Fields(fields));
    }
    match c.meta("permission_status") {
        Some("requested") => b.push(Block::Warning(t.permission_warning.clone())),
        Some("granted") => b.push(Block::Note(t.permission_granted_note.clone())),
        _ => {}
    }
    b
}

/// The curve as a reference line: name, source, licence, attribution,
/// changes; a curve without a source says it was entered by the user.
pub(crate) fn curve_reference(t: &UiWeighting, c: &WeightingCurve) -> String {
    let name = preset_name(t, c);
    let Some(source) = c.meta("source") else {
        return fill(&t.report_user_curve, &[("{name}", name)]);
    };
    let stop = |s: &str| {
        let s = s.trim();
        if s.ends_with('.') || s.ends_with("…") {
            s.to_string()
        } else {
            format!("{s}.")
        }
    };
    let mut out = format!("{name}: {}", stop(source));
    if let Some(l) = c.meta("licence") {
        out.push_str(&format!(" {}: {}", t.meta_licence, stop(l)));
    }
    if let Some(a) = c.meta("attribution") {
        out.push_str(&format!(" {}", stop(a)));
    }
    if let Some(ch) = c.meta("changes") {
        out.push_str(&format!(" {}: {}", t.meta_changes, stop(ch)));
    }
    out
}

/// The reference list: the curve, then what the numbers rest on.
pub(crate) fn references(t: &UiWeighting, c: &WeightingCurve, n: Needs) -> Vec<String> {
    let mut r = vec![curve_reference(t, c)];
    if n.illuminant_a {
        r.push(REF_A.into());
    }
    if n.d65 {
        r.push(REF_D65.into());
    }
    if n.blackbody {
        r.push(REF_BLACKBODY.into());
    }
    r.push(REF_V.into());
    if n.observer_10 {
        r.push(REF_V10.into());
        r.push(REF_FRYC.into());
    }
    r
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

#[cfg(test)]
mod tests {
    use super::*;
    use eulumdat_spectrum::weighting::builtin_curve;

    #[test]
    fn curve_references_carry_source_licence_and_attribution() {
        let t = Locale::english().ui.weighting;
        let ppix = builtin_curve("ppix").unwrap();
        let r = curve_reference(&t, &ppix);
        assert!(r.contains("Sernicola"), "{r}");
        assert!(
            r.contains("https://doi.org/10.3389/fmed.2021.796884"),
            "{r}"
        );
        assert!(r.contains("CC BY 4.0"), "{r}");
        // PhotochemCAD: the attribution text is required with the data
        let uro1 = builtin_curve("uro1").unwrap();
        let attribution = uro1.meta("attribution").unwrap();
        assert!(curve_reference(&t, &uro1).contains(attribution.trim().trim_end_matches('.')));
        // every built-in curve names its source
        for c in eulumdat_spectrum::weighting::builtin_curves() {
            assert!(c.meta("source").is_some(), "{:?}", c.id());
        }
        // a curve typed in without a source
        let own =
            WeightingCurve::from_text("mine", "380 0\n400 0.5\n450 1\n500 0.5\n600 0.2\n700 0\n")
                .unwrap();
        assert_eq!(
            curve_reference(&t, &own),
            "mine: curve entered by the user; no source given."
        );
    }

    #[test]
    fn references_follow_what_the_report_uses() {
        let t = Locale::english().ui.weighting;
        let c = builtin_curve("melanopic").unwrap();
        let plain = references(&t, &c, Needs::default());
        assert_eq!(plain.len(), 2); // curve + V(λ)
        let all = references(
            &t,
            &c,
            Needs {
                illuminant_a: true,
                d65: true,
                blackbody: true,
                observer_10: true,
            },
        );
        assert_eq!(all.len(), 7);
        assert!(all.iter().any(|r| r.contains("10.1038/s41598-026-79196-5")));
        assert!(all.iter().any(|r| r.contains("10.25039/CIE.DS.sqksu2n5")));
    }

    #[test]
    fn chinese_reports_fall_back_to_english() {
        let zh = Locale::for_code("zh");
        assert_eq!(report_locale(&zh).meta.code, "en");
        let de = Locale::for_code("de");
        assert_eq!(report_locale(&de).meta.code, "de");
    }
}
