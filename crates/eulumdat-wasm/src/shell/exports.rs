//! The luminaire in work saved from the web's File menu in the formats the
//! core writes (TM-33-23 / TM-32-24, TM-27 SPDX, ATLA S001, GLDF): the
//! writing is the core's, the download the browser's. (The native apps save
//! through the shared app bar.)

use eulumdat::atla::{self, LuminaireOpticalData};

use crate::components::file_handler;

/// A format of the File menu's luminaire section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    Tm33Xml,
    Tm33Json,
    /// The spectrum alone, of this lamp set (the first when it has none).
    Spdx(usize),
    AtlaXml,
    AtlaJson,
    /// A GLDF container (gldf-rs, as gldf.icu makes one).
    Gldf,
}

/// Save `doc` as `format`, the file named `base` and the format's ending;
/// `today` (YYYY-MM-DD) goes into the files that carry a date.
pub fn save(doc: &LuminaireOpticalData, base: &str, format: Export, today: &str) {
    let today = Some(today.to_string()).filter(|d| !d.is_empty());
    let tm33 = || atla::tm33::WriteOptions {
        today: today.clone(),
        creator: None,
    };
    let said = |what: &str, why: String| {
        web_sys::console::error_1(&format!("{what} export failed: {why}").into());
    };
    match format {
        Export::Tm33Xml => match atla::tm33::write_xml(doc, &tm33()) {
            Ok(text) => file_handler::download_atla_xml(&format!("{base}.xml"), &text),
            Err(e) => said("TM-33-23 XML", e.to_string()),
        },
        Export::Tm33Json => match atla::tm33::write_json(doc, &tm33()) {
            Ok(text) => file_handler::download_atla_json(&format!("{base}.json"), &text),
            Err(e) => said("TM-33-23 JSON", e.to_string()),
        },
        Export::Spdx(lamp_set) => {
            let opts = atla::spdx::WriteOptions {
                today: today.clone(),
            };
            let k = lamp_set.min(doc.emitters.len().saturating_sub(1));
            match atla::spdx::write(doc, k, &opts).or_else(|| atla::spdx::write(doc, 0, &opts)) {
                Some(text) => {
                    file_handler::download_file(&format!("{base}.spdx"), &text, "application/xml")
                }
                None => web_sys::console::warn_1(&"No spectrum to export".into()),
            }
        }
        Export::AtlaXml => {
            match atla::xml::write_with_schema(doc, atla::SchemaVersion::AtlaS001, Some(2)) {
                Ok(text) => file_handler::download_atla_xml(&format!("{base}.atla.xml"), &text),
                Err(e) => said("ATLA XML", e.to_string()),
            }
        }
        Export::AtlaJson => match atla::json::write(doc) {
            Ok(text) => file_handler::download_atla_json(&format!("{base}.atla.json"), &text),
            Err(e) => said("ATLA JSON", e.to_string()),
        },
        Export::Gldf => {
            match eulumdat_app::gldf_export::document_gldf(base, doc, &doc.to_eulumdat()) {
                Ok(bytes) => {
                    file_handler::download_bytes(&format!("{base}.gldf"), &bytes, "application/zip")
                }
                Err(e) => said("GLDF", e),
            }
        }
    }
}
