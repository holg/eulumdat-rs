//! A GLDF container of a luminaire, as gldf.icu makes one (gldf-rs): the
//! photometry (EULUMDAT, IES or TM-33) embedded, the product's header,
//! light source and emitter taken from the file. The project's luminaires
//! can be made into GLDF files the same way, one each.

use gldf_rs::convert::{ldt_to_gldf, tm33_to_gldf};
use gldf_rs::editable::EditableGldf;

/// The GLDF of a luminaire file (`name` with its ending: `.ldt`, `.ies`,
/// `.xml`), as the bytes of a `.gldf` file.
pub fn luminaire_gldf(name: &str, content: &[u8]) -> Result<Vec<u8>, String> {
    let xml = content
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|b| *b == b'<');
    let converted = if xml {
        // TM-33-23 as it is; another document (ATLA S001 …) through its LDT
        match tm33_to_gldf(content, name) {
            Ok(c) => c,
            Err(_) => {
                let l = crate::app::Luminaire::from_file(name, content)?;
                let ldt = gldf_name(name).replace(".gldf", ".ldt");
                ldt_to_gldf(l.ldt.to_ldt().as_bytes(), &ldt)?
            }
        }
    } else {
        ldt_to_gldf(content, name)?
    };
    let mut gldf = EditableGldf::from_product(converted.gldf);
    // the embedded files by the key the product names them with
    gldf.embedded_files = converted
        .files
        .into_iter()
        .filter_map(|f| {
            let content = f.content?;
            Some((f.file_id.or(f.path).or(f.name)?, content))
        })
        .collect();
    gldf.save_to_buf().map_err(|e| e.to_string())
}

/// The GLDF of a luminaire in work (`base`: its file name without ending):
/// through its TM-33 document when it holds what an LDT cannot (a
/// spectrum, BIM data), else through its LDT.
pub fn document_gldf(
    base: &str,
    doc: &eulumdat::atla::LuminaireOpticalData,
    ldt: &eulumdat::Eulumdat,
) -> Result<Vec<u8>, String> {
    use eulumdat::atla::tm33;
    let contents = tm33::contents(doc);
    if contents.spectrum || contents.bim {
        let opts = tm33::WriteOptions {
            today: None,
            creator: None,
        };
        if let Ok(xml) = tm33::write_xml(doc, &opts) {
            if let Ok(bytes) = luminaire_gldf(&format!("{base}.xml"), xml.as_bytes()) {
                return Ok(bytes);
            }
        }
    }
    luminaire_gldf(&format!("{base}.ldt"), ldt.to_ldt().as_bytes())
}

/// A file name for the GLDF of `name` (its ending replaced).
pub fn gldf_name(name: &str) -> String {
    let stem = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .trim_end_matches(".xml")
        .trim_end_matches(".atla")
        .trim_end_matches(".tm33");
    let stem = match stem.rsplit_once('.') {
        Some((s, ending)) if ending.len() <= 5 => s,
        _ => stem,
    };
    let stem = if stem.trim().is_empty() {
        "luminaire"
    } else {
        stem
    };
    format!("{stem}.gldf")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An LDT and a TM-33 document become GLDF files gldf-rs reads back,
    /// the photometry inside.
    #[test]
    fn luminaires_become_gldf_files() {
        let ldt = crate::screens::luminaire::SAMPLES[0];
        let bytes = luminaire_gldf(ldt.2, ldt.3.as_bytes()).expect("a GLDF of the LDT");
        assert!(bytes.starts_with(b"PK"), "a zip");
        let back = EditableGldf::from_buf(bytes).expect("read back");
        // the photometry inside is the LDT itself
        assert!(
            back.embedded_files
                .values()
                .any(|v| v.as_slice() == ldt.3.as_bytes()),
            "{:?}",
            back.embedded_files.keys().collect::<Vec<_>>()
        );
        let xml = crate::screens::luminaire::SAMPLES
            .iter()
            .find(|s| s.2.ends_with(".xml"))
            .expect("an ATLA / TM-33 sample");
        let bytes = luminaire_gldf(xml.2, xml.3.as_bytes()).expect("a GLDF of the document");
        assert!(EditableGldf::from_buf(bytes).is_ok());
        assert_eq!(gldf_name("road_luminaire.ldt"), "road_luminaire.gldf");
        assert_eq!(gldf_name("x.gldf/ldc/y.ies"), "y.gldf");
        assert_eq!(gldf_name("demo.atla.xml"), "demo.gldf");
    }
}
