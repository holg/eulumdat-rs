//! Luminaires (grows into `LuminaireSession`): for now the spike's two
//! checks, a diagram from the core and a record of the older namespace.

use eulumdat::diagram::{PolarDiagram, SvgTheme};

use crate::CandelabraError;

pub(crate) fn parse(content: &str) -> Result<eulumdat::Eulumdat, CandelabraError> {
    let trimmed = content.trim_start();
    let r = if trimmed.starts_with("IESNA") || trimmed.starts_with("IES") {
        eulumdat::IesParser::parse(content).map_err(|e| e.to_string())
    } else {
        eulumdat::Eulumdat::parse(content).map_err(|e| e.to_string())
    };
    r.map_err(|message| CandelabraError::Parse { message })
}

/// The polar diagram of an LDT / IES text as SVG.
#[uniffi::export]
pub fn polar_svg(content: String, size: f64, dark: bool) -> Result<String, CandelabraError> {
    let ldt = parse(&content)?;
    let theme = if dark {
        SvgTheme::dark()
    } else {
        SvgTheme::light()
    };
    Ok(PolarDiagram::from_eulumdat(&ldt).to_svg(size, size, &theme))
}

/// The luminaire as the older namespace's record (one library, two
/// namespaces: the record crosses as `eulumdat_ffi`'s type).
#[uniffi::export]
pub fn luminaire_record(content: String) -> Result<eulumdat_ffi::Eulumdat, CandelabraError> {
    eulumdat_ffi::parse_ldt(content).map_err(|e| CandelabraError::Parse {
        message: e.to_string(),
    })
}
