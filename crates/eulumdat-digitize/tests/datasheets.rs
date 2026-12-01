//! Luminaire data read from real datasheets, when they are on this machine
//! (vendor documents, never in git; skipped when missing):
//! - SLV DORISA 50 (`SLV_1000780_datasheet_de_DE.pdf`, in the sibling
//!   repository light-other-rs, or `SLV_DORISA_PDF`): saved through macOS's
//!   PDF writer, its fonts carry no ToUnicode map and its Type0 fonts point
//!   at the wrong objects; German labels, values in their own cells.
//! - Cree XLamp Element G feature sheet (`docs/`, or `ELEMENT_G_PDF`): a
//!   product table with two header rows.
#![cfg(feature = "pdf")]

use eulumdat_digitize::datasheet::{facts_of_file, Fact, Field};
use eulumdat_digitize::pdf::PdfFile;

fn open(env: &str, default: &str) -> Option<PdfFile> {
    let path =
        std::env::var(env).unwrap_or_else(|_| format!("{}/{default}", env!("CARGO_MANIFEST_DIR")));
    let bytes = std::fs::read(&path).ok()?;
    Some(PdfFile::open(&bytes).unwrap())
}

fn first(facts: &[Fact], f: Field) -> Option<String> {
    facts.iter().find(|x| x.field == f).map(|x| x.value.text())
}

#[test]
fn slv_dorisa_datasheet() {
    let Some(file) = open(
        "SLV_DORISA_PDF",
        "../../../light-other-rs/tests/data/SLV 1000780/SLV_1000780_datasheet_de_DE.pdf",
    ) else {
        eprintln!("SLV DORISA datasheet not here, skipped");
        return;
    };
    let f = facts_of_file(&file, 10);
    for (field, want) in [
        (Field::ProductName, "DORISA 50"),
        (Field::Manufacturer, "SLV GmbH"),
        (Field::ArticleNumber, "1000780"),
        (Field::LuminousFlux, "370"),
        (Field::Power, "6.6"),
        (Field::Cct, "4000"),
        (Field::Cri, "80"),
        (Field::BeamAngle, "110"),
        (Field::Length, "500"),
        (Field::Width, "120"),
        (Field::Height, "40"),
        (Field::Weight, "0.397"),
        (Field::IpCode, "IP44"),
        (Field::ProtectionClass, "II"),
        (Field::Lifetime, "30000"),
    ] {
        assert_eq!(first(&f, field).as_deref(), Some(want), "{field:?}");
    }
    // the value points back at its text and label
    let flux = f.iter().find(|x| x.field == Field::LuminousFlux).unwrap();
    assert!(flux.labelled && flux.context.contains("Lumen"), "{flux:?}");
    assert_eq!(flux.source, "370 lm");
}

#[test]
fn cree_element_g_table() {
    let Some(file) = open(
        "ELEMENT_G_PDF",
        "../../docs/XLamp-Element.G-FeatureSheet.pdf",
    ) else {
        eprintln!("Cree Element G feature sheet not here, skipped");
        return;
    };
    let f = facts_of_file(&file, 10);
    let flux_of = |context: &str| -> Vec<String> {
        f.iter()
            .filter(|x| x.field == Field::LuminousFlux && x.context == context)
            .map(|x| x.value.text())
            .collect()
    };
    // row · product (upper header) · current (lower header)
    assert_eq!(flux_of("Amber · XE-G · Max Flux @ 1A"), ["156"]);
    assert_eq!(flux_of("PC Amber · XE-B · Max Flux @ 1A"), ["230"]);
    assert_eq!(flux_of("White · XE-G · Max Flux @ 3A"), ["960"]);
    assert!(first(&f, Field::ProductName).is_some_and(|n| n.contains("ELEMENT")));
}
