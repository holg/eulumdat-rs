//! Conversion between ATLA and Eulumdat formats
//!
//! Provides bidirectional conversion between ATLA S001 / TM-33 / UNI 11733
//! and the traditional EULUMDAT (LDT) format.

use crate::atla::types::*;

use crate::symmetry::SymmetryHandler;
use crate::{Eulumdat, LampSet, Symmetry as EulumdatSymmetry, TypeIndicator};

/// Map an EULUMDAT lamp count to a valid TM-33 `Quantity` (a non-negative
/// integer). In EULUMDAT a `num_lamps` of `-1` is the convention for absolute
/// photometry, which has no lamp count — emit `1` rather than letting the `i32`
/// wrap to `u32::MAX` (4294967295), which produced nonsensical XML.
fn lamp_count_to_quantity(num_lamps: i32) -> u32 {
    if num_lamps <= 0 {
        1
    } else {
        num_lamps as u32
    }
}

impl From<&Eulumdat> for LuminaireOpticalData {
    /// The ATLA form of `ldt`, keeping `ldt` itself for the way back
    /// ([`LuminaireOpticalData::source_ldt`]).
    fn from(ldt: &Eulumdat) -> Self {
        let mut doc = doc_from_ldt(ldt);
        let key = ldt_from_doc(&doc).to_ldt();
        doc.source_ldt = Some(Box::new(SourceLdt {
            ldt: ldt.clone(),
            key,
        }));
        doc
    }
}

/// LDT → ATLA with the fields ATLA has.
fn doc_from_ldt(ldt: &Eulumdat) -> LuminaireOpticalData {
    let mut doc = LuminaireOpticalData::new();

    // Header
    doc.header = Header {
        manufacturer: if ldt.identification.is_empty() {
            None
        } else {
            Some(ldt.identification.clone())
        },
        catalog_number: if ldt.luminaire_number.is_empty() {
            None
        } else {
            Some(ldt.luminaire_number.clone())
        },
        description: if ldt.luminaire_name.is_empty() {
            None
        } else {
            Some(ldt.luminaire_name.clone())
        },
        laboratory: if ldt.identification.is_empty() {
            None
        } else {
            Some(ldt.identification.clone())
        },
        report_number: if ldt.measurement_report_number.is_empty() {
            None
        } else {
            Some(ldt.measurement_report_number.clone())
        },
        test_date: if ldt.date_user.is_empty() {
            None
        } else {
            Some(ldt.date_user.clone())
        },
        report_date: if ldt.date_user.is_empty() {
            None
        } else {
            Some(ldt.date_user.clone())
        },
        ..Default::default()
    };

    // Luminaire dimensions
    if ldt.length > 0.0 || ldt.width > 0.0 || ldt.height > 0.0 {
        let shape = if ldt.width == 0.0 {
            LuminousOpeningShape::Circular
        } else {
            LuminousOpeningShape::Rectangular
        };

        doc.luminaire = Some(Luminaire {
            dimensions: Some(Dimensions {
                length: ldt.length,
                width: ldt.width,
                height: ldt.height,
            }),
            luminous_openings: vec![LuminousOpening {
                shape,
                dimensions: OpeningDimensions {
                    length: ldt.luminous_area_length,
                    width: if ldt.luminous_area_width > 0.0 {
                        Some(ldt.luminous_area_width)
                    } else {
                        None
                    },
                },
                position: None,
            }],
            mounting: None,
            num_emitters: Some(
                ldt.primary_lamp_set()
                    .map_or(0, |ls| lamp_count_to_quantity(ls.num_lamps)),
            ),
        });
    }

    // The primary lamp set becomes the emitter. Further lamp sets are
    // alternative fittings (EULUMDAT line 26), not additional light
    // sources, so they must not become additive ATLA emitters; they are
    // kept aside for the round trip back to LDT.
    if ldt.lamp_sets.len() <= 1 {
        doc.emitters.push(create_emitter_from_ldt(ldt));
    } else {
        doc.emitters
            .push(create_emitter_from_lamp_set(&ldt.lamp_sets[0], Some(ldt)));
        doc.alternative_lamp_sets = ldt.lamp_sets[1..]
            .iter()
            .map(|ls| create_emitter_from_lamp_set(ls, None))
            .collect();
    }

    doc
}

/// One EULUMDAT lamp set from an ATLA emitter.
fn lamp_set_from_emitter(emitter: &Emitter) -> LampSet {
    // Restore EULUMDAT's absolute-photometry convention: -1 lamps.
    let is_absolute = emitter
        .intensity_distribution
        .as_ref()
        .and_then(|d| d.absolute_photometry)
        .unwrap_or(false);
    LampSet {
        num_lamps: if is_absolute {
            -1
        } else {
            emitter.quantity as i32
        },
        lamp_type: emitter.description.clone().unwrap_or_default(),
        total_luminous_flux: emitter
            .measured_lumens
            .or(emitter.rated_lumens)
            .unwrap_or(0.0),
        color_appearance: emitter
            .cct
            .map(|cct| format!("{}K", cct as i32))
            .unwrap_or_default(),
        color_rendering_group: emitter
            .color_rendering
            .as_ref()
            .and_then(|cr| cr.ra)
            .map(cri_to_group)
            .unwrap_or_default(),
        wattage_with_ballast: emitter.input_watts.unwrap_or(0.0),
    }
}

/// Create an emitter from a single LampSet.
/// If `ldt_for_intensity` is Some, includes the intensity distribution.
fn create_emitter_from_lamp_set(ls: &LampSet, ldt_for_intensity: Option<&Eulumdat>) -> Emitter {
    let cct = parse_cct(&ls.color_appearance);
    let color_rendering = parse_cri(&ls.color_rendering_group).map(|ra| ColorRendering {
        ra: Some(ra),
        r9: None,
        rf: None,
        rg: None,
    });

    let intensity_distribution = ldt_for_intensity.and_then(|ldt| {
        if ldt.intensities.is_empty() {
            None
        } else {
            // the angles of the stored rows: C0–C180, C90–C270 or C0–C90
            let horizontal_angles = SymmetryHandler::stored_c_angles(ldt);
            Some(IntensityDistribution {
                photometry_type: PhotometryType::TypeC,
                metric: IntensityMetric::Luminous,
                units: IntensityUnits::CandelaPerKilolumen,
                horizontal_angles,
                vertical_angles: ldt.g_angles.clone(),
                intensities: ldt.intensities.clone(),
                // num_lamps == -1 in EULUMDAT means absolute photometry.
                absolute_photometry: Some(ls.num_lamps < 0),
                ..Default::default()
            })
        }
    });

    Emitter {
        description: if ls.lamp_type.is_empty() {
            None
        } else {
            Some(ls.lamp_type.clone())
        },
        quantity: lamp_count_to_quantity(ls.num_lamps),
        rated_lumens: Some(ls.total_luminous_flux),
        measured_lumens: Some(ls.total_luminous_flux),
        input_watts: Some(ls.wattage_with_ballast),
        cct,
        color_rendering,
        intensity_distribution,
        ..Default::default()
    }
}

fn create_emitter_from_ldt(ldt: &Eulumdat) -> Emitter {
    // Flux and power of the (single) lamp set
    let total_lumens = ldt.luminous_flux();
    let total_watts = ldt.wattage();

    // Get CCT from first lamp set if available
    let cct = ldt
        .lamp_sets
        .first()
        .and_then(|ls| parse_cct(&ls.color_appearance));

    // Get CRI from first lamp set if available
    let color_rendering = ldt.lamp_sets.first().and_then(|ls| {
        parse_cri(&ls.color_rendering_group).map(|ra| ColorRendering {
            ra: Some(ra),
            r9: None,
            rf: None,
            rg: None,
        })
    });

    // Build intensity distribution. LDT files with symmetry list all C
    // angles but store only the rows of the symmetric part (C90–C270 for
    // a road light: 27 rows for 52 angles); each row gets its own angle.
    let intensity_distribution = if !ldt.intensities.is_empty() {
        let horizontal_angles = SymmetryHandler::stored_c_angles(ldt);
        // num_lamps == -1 in any lamp set signals absolute photometry.
        let is_absolute = ldt.lamp_sets.iter().any(|ls| ls.num_lamps < 0);
        Some(IntensityDistribution {
            photometry_type: PhotometryType::TypeC,
            metric: IntensityMetric::Luminous,
            units: IntensityUnits::CandelaPerKilolumen,
            horizontal_angles,
            vertical_angles: ldt.g_angles.clone(),
            intensities: ldt.intensities.clone(),
            absolute_photometry: Some(is_absolute),
            ..Default::default()
        })
    } else {
        None
    };

    // Combine lamp descriptions
    let description = if ldt.lamp_sets.is_empty() {
        None
    } else {
        let lamp_desc: Vec<String> = ldt
            .lamp_sets
            .iter()
            .filter(|ls| !ls.lamp_type.is_empty())
            // the count is the emitter's quantity; a "2x " prefix here came
            // back as part of the lamp type and grew on every round trip
            .map(|ls| ls.lamp_type.clone())
            .collect();
        if lamp_desc.is_empty() {
            None
        } else {
            Some(lamp_desc.join(", "))
        }
    };

    Emitter {
        id: None,
        description,
        quantity: ldt
            .lamp_sets
            .iter()
            .map(|ls| lamp_count_to_quantity(ls.num_lamps))
            .sum::<u32>()
            .max(1),
        rated_lumens: if total_lumens > 0.0 {
            Some(total_lumens)
        } else {
            None
        },
        measured_lumens: None,
        input_watts: if total_watts > 0.0 {
            Some(total_watts)
        } else {
            None
        },
        power_factor: None,
        cct,
        color_rendering,
        sp_ratio: None,
        data_generation: Some(DataGeneration {
            source: DataSource::Measured,
            scaled: false,
            interpolated: false,
            software: None,
            uncertainty: None,
        }),
        intensity_distribution,
        spectral_distribution: None,
        ..Default::default()
    }
}

impl From<&LuminaireOpticalData> for Eulumdat {
    /// The EULUMDAT form. A document made from an LDT gives that LDT back
    /// while it still describes the same luminaire; after an edit on the
    /// ATLA side it keeps the LDT's values ATLA has no place for.
    fn from(doc: &LuminaireOpticalData) -> Self {
        let ldt = ldt_from_doc(doc);
        match doc.source_ldt.as_deref() {
            Some(src) if ldt.to_ldt() == src.key => src.ldt.clone(),
            Some(src) => keep_ldt_only_values(ldt, &src.ldt),
            None => ldt,
        }
    }
}

/// The values of the source LDT that ATLA cannot hold, put into the
/// conversion of an edited document. Symmetry, angle list and the values
/// derived from the table only while the table is unchanged.
fn keep_ldt_only_values(mut ldt: Eulumdat, src: &Eulumdat) -> Eulumdat {
    ldt.file_name = src.file_name.clone();
    ldt.light_output_ratio = src.light_output_ratio;
    ldt.conversion_factor = src.conversion_factor;
    ldt.tilt_angle = src.tilt_angle;
    ldt.height_c0 = src.height_c0;
    ldt.height_c90 = src.height_c90;
    ldt.height_c180 = src.height_c180;
    ldt.height_c270 = src.height_c270;
    if ldt.length == src.length && ldt.width == src.width {
        ldt.type_indicator = src.type_indicator;
    }
    if ldt.intensities == src.intensities && ldt.g_angles == src.g_angles {
        ldt.symmetry = src.symmetry;
        ldt.c_angles = src.c_angles.clone();
        ldt.num_c_planes = src.num_c_planes;
        ldt.c_plane_distance = src.c_plane_distance;
        ldt.num_g_planes = src.num_g_planes;
        ldt.g_plane_distance = src.g_plane_distance;
        ldt.downward_flux_fraction = src.downward_flux_fraction;
        ldt.direct_ratios = src.direct_ratios;
    }
    // the file's own wording while it says the same ("tw/6500" = 6500 K)
    for (set, orig) in ldt.lamp_sets.iter_mut().zip(&src.lamp_sets) {
        if parse_cct(&set.color_appearance) == parse_cct(&orig.color_appearance) {
            set.color_appearance = orig.color_appearance.clone();
        }
        let group = |g: &str| parse_cri(g).map(cri_to_group);
        if group(&set.color_rendering_group) == group(&orig.color_rendering_group) {
            set.color_rendering_group = orig.color_rendering_group.clone();
        }
    }
    ldt
}

/// ATLA → LDT with the fields ATLA has.
fn ldt_from_doc(doc: &LuminaireOpticalData) -> Eulumdat {
    let mut ldt = Eulumdat::default();

    // Header -> identification fields
    if let Some(ref mfr) = doc.header.manufacturer {
        ldt.identification = mfr.clone();
    }
    if let Some(ref cat) = doc.header.catalog_number {
        ldt.luminaire_number = cat.clone();
    }
    if let Some(ref desc) = doc.header.description {
        ldt.luminaire_name = desc.clone();
    }
    if let Some(ref report) = doc.header.report_number {
        ldt.measurement_report_number = report.clone();
    }
    if let Some(ref date) = doc.header.test_date {
        ldt.date_user = date.clone();
    }

    // Luminaire dimensions
    if let Some(ref luminaire) = doc.luminaire {
        if let Some(ref dims) = luminaire.dimensions {
            ldt.length = dims.length;
            ldt.width = dims.width;
            ldt.height = dims.height;
        }

        // Luminous opening -> luminous area
        if let Some(opening) = luminaire.luminous_openings.first() {
            ldt.luminous_area_length = opening.dimensions.length;
            ldt.luminous_area_width = opening.dimensions.width.unwrap_or(0.0);
        }
    }

    // Emitters -> lamp sets. ATLA emitters are installed together while
    // EULUMDAT lamp sets are alternatives, so several emitters become one
    // lamp set with summed lamps, flux and power. Alternative fittings
    // kept from an LDT import follow as further lamp sets.
    let mut sets = doc.emitters.iter().map(lamp_set_from_emitter);
    if let Some(mut primary) = sets.next() {
        for other in sets {
            primary.num_lamps = if primary.num_lamps < 0 || other.num_lamps < 0 {
                -1
            } else {
                primary.num_lamps + other.num_lamps
            };
            primary.total_luminous_flux += other.total_luminous_flux;
            primary.wattage_with_ballast += other.wattage_with_ballast;
            if !other.lamp_type.is_empty() && other.lamp_type != primary.lamp_type {
                primary.lamp_type = if primary.lamp_type.is_empty() {
                    other.lamp_type
                } else {
                    format!("{} + {}", primary.lamp_type, other.lamp_type)
                };
            }
        }
        ldt.lamp_sets.push(primary);
    }
    ldt.lamp_sets
        .extend(doc.alternative_lamp_sets.iter().map(lamp_set_from_emitter));

    // Intensity distribution — from first emitter that has it
    if let Some(emitter) = doc
        .emitters
        .iter()
        .find(|e| e.intensity_distribution.is_some())
    {
        if let Some(ref dist) = emitter.intensity_distribution {
            ldt.g_angles = dist.vertical_angles.clone();
            ldt.intensities = dist.intensities.clone();
            ldt.num_g_planes = dist.vertical_angles.len();
            ldt.g_plane_distance = even_step(&dist.vertical_angles);

            // The rows are the stored planes of the symmetry their
            // angles cover; EULUMDAT lists every C angle (Nc), mirrored
            // from them, and Dc = 0 when they are not equidistant.
            ldt.symmetry = determine_symmetry(&dist.horizontal_angles);
            ldt.c_angles = SymmetryHandler::mirror_c_angles(ldt.symmetry, &dist.horizontal_angles);
            ldt.num_c_planes = ldt.c_angles.len().max(1);
            ldt.c_plane_distance = even_step(&ldt.c_angles);
        }
    }

    // Calculate light output ratio and downward flux fraction
    if !ldt.intensities.is_empty() && !ldt.g_angles.is_empty() {
        let (dff, lor) = calculate_flux_fractions(&ldt);
        ldt.downward_flux_fraction = dff;
        ldt.light_output_ratio = lor;

        // Recalculate direct ratios from intensity data (SHR 1.25 is standard)
        ldt.direct_ratios = crate::PhotometricCalculations::calculate_direct_ratios(&ldt, "1.25");
    }

    // Set type indicator based on dimensions
    ldt.type_indicator = if ldt.width == 0.0 {
        TypeIndicator::PointSourceSymmetric
    } else if ldt.length > ldt.width * 2.0 {
        TypeIndicator::Linear
    } else {
        TypeIndicator::PointSourceOther
    };

    ldt
}

/// Parse CCT from color appearance string
///
/// Supported formats:
/// - "3000K", "4000", "3000.0" - direct numeric
/// - "tw/6500", "TW-6500" - tunable white with CCT
/// - "ww/3000", "cw/5000" - warm/cool white with CCT
/// - "CT3000", "CCT:3000" - prefixed CCT
/// - "warm white", "daylight", "neutral" - named temperatures
/// - "LED 3000K", "3000K LED" - mixed with other text
fn parse_cct(color_appearance: &str) -> Option<f64> {
    if color_appearance.is_empty() {
        return None;
    }

    let s = color_appearance.trim();

    // Skip "n/a", "none", "unknown" etc.
    let lower = s.to_lowercase();
    if lower == "n/a" || lower == "na" || lower == "none" || lower == "unknown" || lower == "-" {
        return None;
    }

    // Extract all numeric sequences from the string
    let numbers: Vec<f64> = extract_numbers(s);

    // Find a number that looks like a CCT (1000-20000)
    for &num in &numbers {
        if (1000.0..=20000.0).contains(&num) {
            return Some(num);
        }
    }

    // Common color temperature names (only if no valid number found)
    if lower.contains("warm") || lower.contains("ww") || lower.starts_with("ww") {
        return Some(2700.0);
    }
    if lower.contains("neutral") || lower.contains("nw") || lower.starts_with("nw") {
        return Some(4000.0);
    }
    if lower.contains("cool")
        || lower.contains("cold")
        || lower.contains("cw")
        || lower.starts_with("cw")
    {
        return Some(5000.0);
    }
    if lower.contains("daylight") || lower.contains("tw") || lower.starts_with("tw") {
        return Some(6500.0);
    }

    None
}

/// Extract all numeric values from a string
fn extract_numbers(s: &str) -> Vec<f64> {
    let mut numbers = Vec::new();
    let mut current = String::new();
    let mut has_dot = false;

    for c in s.chars() {
        if c.is_ascii_digit() {
            current.push(c);
        } else if c == '.' && !has_dot && !current.is_empty() {
            current.push(c);
            has_dot = true;
        } else if !current.is_empty() {
            if let Ok(num) = current.trim_end_matches('.').parse::<f64>() {
                numbers.push(num);
            }
            current.clear();
            has_dot = false;
        }
    }

    // Don't forget the last number
    if !current.is_empty() {
        if let Ok(num) = current.trim_end_matches('.').parse::<f64>() {
            numbers.push(num);
        }
    }

    numbers
}

/// Parse CRI from color rendering group string
///
/// Supported formats:
/// - "1A", "1B", "2A", "2B", "3", "4" - CIE groups
/// - "1B/86", "1A-95" - CIE group with numeric Ra value
/// - "80", "Ra>90", "CRI 85", "Ra80", "R80" - direct numeric
/// - "80%", ">80", ">=90" - with symbols
fn parse_cri(color_rendering_group: &str) -> Option<f64> {
    if color_rendering_group.is_empty() {
        return None;
    }

    let s = color_rendering_group.trim();

    // Skip "n/a", "none", "unknown" etc.
    let lower = s.to_lowercase();
    if lower == "n/a" || lower == "na" || lower == "none" || lower == "unknown" || lower == "-" {
        return None;
    }

    let upper = s.to_uppercase();

    // Extract all numbers from the string
    let numbers = extract_numbers(s);

    // Find a number that looks like a CRI (20-100)
    // Prefer larger numbers (more precise measurement over group approximation)
    let cri_candidates: Vec<f64> = numbers
        .iter()
        .copied()
        .filter(|&n| (20.0..=100.0).contains(&n))
        .collect();

    if let Some(&cri) = cri_candidates
        .iter()
        .max_by(|a, b| a.partial_cmp(b).unwrap())
    {
        return Some(cri);
    }

    // Fall back to CIE color rendering groups
    // Check each part for group codes
    for part in upper.split(&['/', '-', ' ', ':', '(', ')'][..]) {
        let part = part.trim();
        match part {
            "1A" => return Some(90.0),
            "1B" => return Some(80.0),
            "2A" | "2" => return Some(70.0),
            "2B" => return Some(60.0),
            "3" => return Some(50.0),
            "4" => return Some(40.0),
            _ => {}
        }
    }

    // Try matching group at start of string (e.g., "1Bxxx")
    if upper.starts_with("1A") {
        return Some(90.0);
    }
    if upper.starts_with("1B") {
        return Some(80.0);
    }
    if upper.starts_with("2A") {
        return Some(70.0);
    }
    if upper.starts_with("2B") {
        return Some(60.0);
    }

    None
}

/// Convert CRI value to color rendering group
fn cri_to_group(cri: f64) -> String {
    match cri as i32 {
        90..=100 => "1A".to_string(),
        80..=89 => "1B".to_string(),
        70..=79 => "2A".to_string(),
        60..=69 => "2B".to_string(),
        40..=59 => "3".to_string(),
        _ => "4".to_string(),
    }
}

/// Symmetry of a table from the angles of its rows: one plane, C0–C90,
/// C0–C180, C90–C270, else none.
fn determine_symmetry(horizontal_angles: &[f64]) -> EulumdatSymmetry {
    if horizontal_angles.len() <= 1 {
        return EulumdatSymmetry::VerticalAxis;
    }

    let max_angle = horizontal_angles.iter().copied().fold(0.0_f64, f64::max);
    let min_angle = horizontal_angles.iter().copied().fold(360.0_f64, f64::min);

    if (max_angle - min_angle) < 1.0 {
        EulumdatSymmetry::VerticalAxis
    } else if min_angle < 0.5 && max_angle <= 90.5 {
        EulumdatSymmetry::BothPlanes
    } else if min_angle < 0.5 && max_angle <= 180.5 {
        EulumdatSymmetry::PlaneC0C180
    } else if min_angle > 89.5 && max_angle <= 270.5 {
        EulumdatSymmetry::PlaneC90C270
    } else {
        EulumdatSymmetry::None
    }
}

/// The step of equidistant angles, 0 when they are not (EULUMDAT Dc / Dg).
fn even_step(angles: &[f64]) -> f64 {
    if angles.len() < 2 {
        return 0.0;
    }
    let step = angles[1] - angles[0];
    let even = angles
        .windows(2)
        .all(|w| ((w[1] - w[0]) - step).abs() < 1e-3);
    if even && step > 0.0 {
        step
    } else {
        0.0
    }
}

/// Calculate downward flux fraction and light output ratio
fn calculate_flux_fractions(ldt: &Eulumdat) -> (f64, f64) {
    // Simple approximation based on intensity data
    // Real calculation would require proper integration

    let mut downward_flux = 0.0;
    let mut total_flux = 0.0;

    for (g_idx, &g_angle) in ldt.g_angles.iter().enumerate() {
        let sin_g = g_angle.to_radians().sin();

        for c_plane in &ldt.intensities {
            if let Some(&intensity) = c_plane.get(g_idx) {
                let flux_contribution = intensity * sin_g;
                total_flux += flux_contribution;

                // Downward: 0-90 degrees
                if g_angle <= 90.0 {
                    downward_flux += flux_contribution;
                }
            }
        }
    }

    let dff = if total_flux > 0.0 {
        (downward_flux / total_flux * 100.0).min(100.0)
    } else {
        0.0
    };

    // LOR is typically provided separately, estimate from data
    let lor = 100.0; // Default to 100% if not calculable

    (dff, lor)
}

impl LuminaireOpticalData {
    /// Convert from Eulumdat format
    pub fn from_eulumdat(ldt: &Eulumdat) -> Self {
        ldt.into()
    }

    /// Convert to Eulumdat format
    pub fn to_eulumdat(&self) -> Eulumdat {
        self.into()
    }

    /// The document after its EULUMDAT form was edited (a name, a size, a
    /// lamp set, a value of the table): what was changed is taken from
    /// `ldt`, everything else stays, also what an LDT cannot hold: the
    /// emitters' spectra and colour data, application data such as BIM
    /// blocks, the header's further fields, the schema it was read in.
    /// [`Self::to_eulumdat`] of the result is `ldt`, exactly.
    ///
    /// For the same luminaire only: another luminaire is another document
    /// ([`Self::from_eulumdat`]).
    pub fn with_eulumdat(&self, ldt: &Eulumdat) -> Self {
        let before = self.to_eulumdat();
        if before == *ldt {
            return self.clone();
        }
        let fresh = doc_from_ldt(ldt);
        let mut doc = self.clone();

        // ---- the header's lines that were changed
        if before.identification != ldt.identification {
            // (an LDT has one line for who made and who measured it)
            if doc.header.laboratory == doc.header.manufacturer {
                doc.header.laboratory = fresh.header.laboratory.clone();
            }
            doc.header.manufacturer = fresh.header.manufacturer.clone();
        }
        if before.luminaire_number != ldt.luminaire_number {
            doc.header.catalog_number = fresh.header.catalog_number.clone();
        }
        if before.luminaire_name != ldt.luminaire_name {
            doc.header.description = fresh.header.description.clone();
        }
        if before.measurement_report_number != ldt.measurement_report_number {
            doc.header.report_number = fresh.header.report_number.clone();
        }
        if before.date_user != ldt.date_user {
            doc.header.test_date = fresh.header.test_date.clone();
            doc.header.report_date = fresh.header.report_date.clone();
        }

        // ---- its size
        let size = |l: &Eulumdat| {
            [
                l.length,
                l.width,
                l.height,
                l.luminous_area_length,
                l.luminous_area_width,
            ]
        };
        let lamps = |l: &Eulumdat| l.primary_lamp_set().map(|set| set.num_lamps);
        if size(&before) != size(ldt) {
            let mounting = doc.luminaire.take().and_then(|l| l.mounting);
            doc.luminaire = fresh.luminaire.clone();
            if let Some(luminaire) = &mut doc.luminaire {
                luminaire.mounting = mounting;
            }
        } else if lamps(&before) != lamps(ldt) {
            if let (Some(luminaire), Some(new)) = (&mut doc.luminaire, &fresh.luminaire) {
                luminaire.num_emitters = new.num_emitters;
            }
        }

        // ---- its light and its lamps. Untouched, the emitters stay as
        // they are (several coloured ones too); changed, they are the
        // LDT's, and where one emitter stands for one lamp set it keeps
        // what the LDT does not say
        let light_changed = before.lamp_sets != ldt.lamp_sets
            || before.intensities != ldt.intensities
            || before.c_angles != ldt.c_angles
            || before.g_angles != ldt.g_angles
            || before.symmetry != ldt.symmetry;
        if light_changed {
            let one_to_one = self.emitters.len() == fresh.emitters.len();
            doc.emitters = fresh.emitters;
            doc.alternative_lamp_sets = fresh.alternative_lamp_sets;
            if one_to_one {
                let old = self.emitters.iter().chain(&self.alternative_lamp_sets);
                let new = doc
                    .emitters
                    .iter_mut()
                    .chain(doc.alternative_lamp_sets.iter_mut());
                for (i, (new, old)) in new.zip(old).enumerate() {
                    keep_beyond_ldt(new, old, before.lamp_sets.get(i), ldt.lamp_sets.get(i));
                }
            }
        }

        // the way back is exact: `ldt` itself, while the document stays
        let key = ldt_from_doc(&doc).to_ldt();
        doc.source_ldt = Some(Box::new(SourceLdt {
            ldt: ldt.clone(),
            key,
        }));
        doc
    }
}

/// What an emitter holds that its lamp set in an LDT does not say, kept
/// from `old` for the emitter made anew from the edited LDT. Colour
/// temperature and rendering index follow the lamp set's texts: kept as
/// they were (with all their detail) while the text is the same.
fn keep_beyond_ldt(
    new: &mut Emitter,
    old: &Emitter,
    before: Option<&LampSet>,
    after: Option<&LampSet>,
) {
    macro_rules! keep {
        ($($field:ident),*) => {
            $(if new.$field.is_none() {
                new.$field = old.$field.clone();
            })*
        };
    }
    keep!(
        id,
        catalog_number,
        power_factor,
        ballast_factor,
        duv,
        sp_ratio,
        data_generation,
        spectral_distribution,
        angular_spectral,
        angular_color,
        tilt_angles,
        regulatory
    );
    if let (Some(before), Some(after)) = (before, after) {
        if before.color_appearance == after.color_appearance {
            new.cct = old.cct;
        }
        if before.color_rendering_group == after.color_rendering_group {
            new.color_rendering = old.color_rendering.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_set_ldt() -> Eulumdat {
        let set = |lm: f64, w: f64, t: &str| LampSet {
            num_lamps: 1,
            lamp_type: t.to_string(),
            total_luminous_flux: lm,
            wattage_with_ballast: w,
            color_appearance: "4000K".to_string(),
            ..Default::default()
        };
        Eulumdat {
            c_angles: vec![0.0],
            g_angles: vec![0.0, 90.0, 180.0],
            intensities: vec![vec![300.0, 100.0, 0.0]],
            num_c_planes: 1,
            num_g_planes: 3,
            lamp_sets: vec![
                set(1983.0, 17.6, "LED Module A"),
                set(2643.0, 24.9, "LED Module B"),
            ],
            ..Default::default()
        }
    }

    /// A document with what an LDT cannot hold: a spectrum, colour detail,
    /// BIM data, header fields of its own.
    fn rich_doc() -> LuminaireOpticalData {
        let mut ldt = two_set_ldt();
        ldt.lamp_sets.truncate(1);
        ldt.identification = "ACME".into();
        ldt.luminaire_name = "Disc".into();
        ldt.length = 300.0;
        ldt.height = 40.0;
        let mut doc = LuminaireOpticalData::from_eulumdat(&ldt);
        doc.header.gtin = Some("4012345678901".into());
        doc.header.laboratory = Some("Light Lab".into());
        doc.header.comments = Some("as measured".into());
        doc.schema_version = SchemaVersion::Tm3323;
        doc.custom_data = Some(CustomData {
            namespace: Some("bim".into()),
            data: "<BIM/>".into(),
        });
        if let Some(luminaire) = &mut doc.luminaire {
            luminaire.mounting = Some("Recessed".into());
        }
        let emitter = &mut doc.emitters[0];
        emitter.spectral_distribution = Some(SpectralDistribution {
            wavelengths: vec![400.0, 500.0, 600.0],
            values: vec![0.2, 1.0, 0.6],
            ..Default::default()
        });
        emitter.color_rendering = Some(ColorRendering {
            ra: Some(82.0),
            r9: Some(12.0),
            rf: Some(83.0),
            rg: Some(98.0),
        });
        emitter.duv = Some(0.001);
        emitter.cct = Some(4000.0);
        doc
    }

    #[test]
    fn an_edited_ldt_keeps_what_an_ldt_cannot_hold() {
        let doc = rich_doc();
        let spectrum = |d: &LuminaireOpticalData| {
            d.emitters[0]
                .spectral_distribution
                .as_ref()
                .map(|s| s.values.clone())
        };
        // nothing changed: the same document
        let same = doc.with_eulumdat(&doc.to_eulumdat());
        assert_eq!(spectrum(&same), spectrum(&doc));

        // a name: the header follows, the rest stays
        let mut ldt = doc.to_eulumdat();
        ldt.luminaire_name = "Disc 2".into();
        ldt.light_output_ratio = 77.0;
        let edited = doc.with_eulumdat(&ldt);
        assert_eq!(edited.header.description.as_deref(), Some("Disc 2"));
        assert_eq!(edited.header.manufacturer.as_deref(), Some("ACME"));
        assert_eq!(edited.header.laboratory.as_deref(), Some("Light Lab"));
        assert_eq!(edited.header.gtin.as_deref(), Some("4012345678901"));
        assert_eq!(edited.header.comments.as_deref(), Some("as measured"));
        assert_eq!(edited.schema_version, SchemaVersion::Tm3323);
        assert!(edited.custom_data.is_some());
        assert_eq!(spectrum(&edited), spectrum(&doc));
        assert_eq!(
            edited.emitters[0].color_rendering.as_ref().unwrap().rf,
            Some(83.0)
        );
        // the way back is the edited LDT, exactly (also what ATLA has no place for)
        assert_eq!(edited.to_eulumdat(), ldt);

        // the maker: the laboratory was another, it stays; cleared lines stay cleared
        let mut ldt = edited.to_eulumdat();
        ldt.identification = "ACME Lighting".into();
        ldt.luminaire_name.clear();
        let edited = edited.with_eulumdat(&ldt);
        assert_eq!(edited.header.manufacturer.as_deref(), Some("ACME Lighting"));
        assert_eq!(edited.header.laboratory.as_deref(), Some("Light Lab"));
        assert_eq!(edited.header.description, None);
        assert_eq!(edited.to_eulumdat(), ldt);

        // a size: the dimensions follow, the mounting stays
        let mut ldt = edited.to_eulumdat();
        ldt.length = 450.0;
        let edited = edited.with_eulumdat(&ldt);
        let luminaire = edited.luminaire.as_ref().unwrap();
        assert_eq!(luminaire.dimensions.as_ref().unwrap().length, 450.0);
        assert_eq!(luminaire.mounting.as_deref(), Some("Recessed"));
        assert_eq!(spectrum(&edited), spectrum(&doc));
    }

    #[test]
    fn an_edited_lamp_set_or_table_keeps_the_spectrum() {
        let doc = rich_doc();
        // the flux and a value of the table: the emitter is the LDT's, with
        // the spectrum and the colour detail it had
        let mut ldt = doc.to_eulumdat();
        ldt.lamp_sets[0].total_luminous_flux = 2500.0;
        ldt.intensities[0][1] = 140.0;
        let edited = doc.with_eulumdat(&ldt);
        let emitter = &edited.emitters[0];
        assert_eq!(emitter.rated_lumens, Some(2500.0));
        assert_eq!(
            emitter.intensity_distribution.as_ref().unwrap().intensities[0][1],
            140.0
        );
        assert!(emitter.spectral_distribution.is_some());
        assert_eq!(emitter.duv, Some(0.001));
        assert_eq!(emitter.cct, Some(4000.0));
        assert_eq!(emitter.color_rendering.as_ref().unwrap().r9, Some(12.0));
        assert_eq!(edited.to_eulumdat(), ldt);

        // another colour temperature and rendering group: those follow the
        // LDT, the spectrum stays (it is the user's to replace)
        let mut ldt = edited.to_eulumdat();
        ldt.lamp_sets[0].color_appearance = "3000K".into();
        ldt.lamp_sets[0].color_rendering_group = "1A".into();
        let edited = edited.with_eulumdat(&ldt);
        let emitter = &edited.emitters[0];
        assert_eq!(emitter.cct, Some(3000.0));
        assert_eq!(emitter.color_rendering.as_ref().unwrap().rf, None);
        assert!(emitter.spectral_distribution.is_some());

        // a lamp set added: an alternative fitting, the first keeps its spectrum
        let mut ldt = edited.to_eulumdat();
        ldt.lamp_sets.push(ldt.lamp_sets[0].clone());
        let edited = edited.with_eulumdat(&ldt);
        assert_eq!(edited.emitters.len(), 1);
        assert_eq!(edited.alternative_lamp_sets.len(), 1);
        assert!(edited.emitters[0].spectral_distribution.is_some());
        assert_eq!(edited.to_eulumdat(), ldt);
    }

    #[test]
    fn several_emitters_stay_through_an_edit_of_the_header() {
        let emitter = |lm: f64, d: &str, nm: f64| Emitter {
            description: Some(d.to_string()),
            quantity: 1,
            rated_lumens: Some(lm),
            input_watts: Some(5.0),
            spectral_distribution: Some(SpectralDistribution {
                wavelengths: vec![nm - 10.0, nm, nm + 10.0],
                values: vec![0.1, 1.0, 0.1],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut doc = LuminaireOpticalData::new();
        doc.emitters = vec![emitter(600.0, "Red", 660.0), emitter(400.0, "Blue", 450.0)];
        let mut ldt = doc.to_eulumdat();
        ldt.luminaire_name = "Grow light".into();
        ldt.height = 60.0;
        let edited = doc.with_eulumdat(&ldt);
        assert_eq!(edited.emitters.len(), 2);
        assert!(edited
            .emitters
            .iter()
            .all(|e| e.spectral_distribution.is_some()));
        assert_eq!(edited.header.description.as_deref(), Some("Grow light"));
        assert_eq!(edited.to_eulumdat(), ldt);
        // their summed lamp set changed: one emitter now, as the LDT says
        // (which colour would its spectrum be?)
        let mut ldt = edited.to_eulumdat();
        ldt.lamp_sets[0].total_luminous_flux = 2000.0;
        let edited = edited.with_eulumdat(&ldt);
        assert_eq!(edited.emitters.len(), 1);
        assert!(edited.emitters[0].spectral_distribution.is_none());
        assert_eq!(edited.to_eulumdat(), ldt);
    }

    #[test]
    fn alternative_lamp_sets_are_not_additive_emitters() {
        let ldt = two_set_ldt();
        let doc = LuminaireOpticalData::from_eulumdat(&ldt);
        assert_eq!(doc.emitters.len(), 1);
        assert_eq!(doc.total_luminous_flux(), 1983.0);
        assert_eq!(doc.total_input_watts(), 17.6);
        assert!(doc.emitters[0].intensity_distribution.is_some());
        assert_eq!(doc.alternative_lamp_sets.len(), 1);

        // LDT → ATLA → LDT keeps both sets
        let back = doc.to_eulumdat();
        assert_eq!(back.lamp_sets, ldt.lamp_sets);
        assert_eq!(back.luminous_flux(), 1983.0);
    }

    #[test]
    fn several_emitters_become_one_summed_lamp_set() {
        let emitter = |lm: f64, w: f64, d: &str| Emitter {
            description: Some(d.to_string()),
            quantity: 2,
            rated_lumens: Some(lm),
            input_watts: Some(w),
            ..Default::default()
        };
        let mut doc = LuminaireOpticalData::new();
        doc.emitters = vec![emitter(600.0, 6.0, "Red"), emitter(400.0, 4.0, "Blue")];
        let ldt = doc.to_eulumdat();
        assert_eq!(ldt.lamp_sets.len(), 1);
        let ls = &ldt.lamp_sets[0];
        assert_eq!(ls.num_lamps, 4);
        assert_eq!(ls.total_luminous_flux, 1000.0);
        assert_eq!(ls.wattage_with_ballast, 10.0);
        assert_eq!(ls.lamp_type, "Red + Blue");
        assert_eq!(ldt.luminous_flux(), doc.total_luminous_flux());
    }

    #[test]
    fn test_cct_parsing() {
        // Direct numeric
        assert_eq!(parse_cct("3000K"), Some(3000.0));
        assert_eq!(parse_cct("4000"), Some(4000.0));
        assert_eq!(parse_cct("3000.0"), Some(3000.0));
        // With prefix (tw=tunable white, ww=warm white, cw=cool white)
        assert_eq!(parse_cct("tw/6500"), Some(6500.0));
        assert_eq!(parse_cct("ww/2700"), Some(2700.0));
        assert_eq!(parse_cct("cw/5000"), Some(5000.0));
        assert_eq!(parse_cct("TW-6500"), Some(6500.0));
        // Named temperatures
        assert_eq!(parse_cct("warm white"), Some(2700.0));
        assert_eq!(parse_cct("daylight"), Some(6500.0));
        assert_eq!(parse_cct("neutral"), Some(4000.0));
        // Mixed with other text
        assert_eq!(parse_cct("LED 3000K"), Some(3000.0));
        assert_eq!(parse_cct("3000K LED"), Some(3000.0));
        assert_eq!(parse_cct("CCT:4000"), Some(4000.0));
        assert_eq!(parse_cct("CT3000"), Some(3000.0));
        // Empty/invalid
        assert_eq!(parse_cct(""), None);
        assert_eq!(parse_cct("n/a"), None);
        assert_eq!(parse_cct("none"), None);
        assert_eq!(parse_cct("-"), None);
    }

    #[test]
    fn test_cri_parsing() {
        // CIE groups
        assert_eq!(parse_cri("1A"), Some(90.0));
        assert_eq!(parse_cri("1B"), Some(80.0));
        assert_eq!(parse_cri("2A"), Some(70.0));
        // With numeric value (should prefer numeric)
        assert_eq!(parse_cri("1B/86"), Some(86.0));
        assert_eq!(parse_cri("1A/95"), Some(95.0));
        assert_eq!(parse_cri("1A-95"), Some(95.0));
        // Direct numeric
        assert_eq!(parse_cri("80"), Some(80.0));
        assert_eq!(parse_cri("Ra>90"), Some(90.0));
        assert_eq!(parse_cri("CRI 85"), Some(85.0));
        assert_eq!(parse_cri("Ra80"), Some(80.0));
        assert_eq!(parse_cri("R80"), Some(80.0));
        assert_eq!(parse_cri(">80"), Some(80.0));
        assert_eq!(parse_cri(">=90"), Some(90.0));
        // Group at start
        assert_eq!(parse_cri("1Bxyz"), Some(80.0));
        // Empty/invalid
        assert_eq!(parse_cri(""), None);
        assert_eq!(parse_cri("n/a"), None);
        assert_eq!(parse_cri("none"), None);
    }

    #[test]
    fn test_cri_to_group() {
        assert_eq!(cri_to_group(95.0), "1A");
        assert_eq!(cri_to_group(85.0), "1B");
        assert_eq!(cri_to_group(75.0), "2A");
    }
}

// ============================================================================
// Schema-to-Schema Conversion (ATLA S001 <-> TM-33-23)
// ============================================================================

use crate::atla::error::{AtlaError, Result};

/// Conversion policy for S001 -> TM-33-23 migration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConversionPolicy {
    /// Strict: fail if required fields are missing
    Strict,
    /// Compatible: use defaults for missing required fields (with warnings)
    #[default]
    Compatible,
}

/// Action taken during conversion
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionAction {
    /// Value preserved as-is
    Preserved,
    /// Default value applied for missing required field
    DefaultApplied,
    /// Field renamed (e.g., InputWatts -> InputWattage)
    Renamed,
    /// Type converted (e.g., string GTIN -> integer)
    TypeConverted,
    /// Data dropped (not supported in target schema)
    Dropped,
    /// Warning issued but data preserved
    Warning,
}

/// Log entry for conversion actions
#[derive(Debug, Clone)]
pub struct ConversionLogEntry {
    /// Field path (e.g., "Header.Description", "Emitter\[0\].InputWatts")
    pub field: String,
    /// Action taken
    pub action: ConversionAction,
    /// Original value (if applicable)
    pub original_value: Option<String>,
    /// New value (if applicable)
    pub new_value: Option<String>,
    /// Human-readable message
    pub message: String,
}

impl ConversionLogEntry {
    fn new(field: &str, action: ConversionAction, message: &str) -> Self {
        Self {
            field: field.to_string(),
            action,
            original_value: None,
            new_value: None,
            message: message.to_string(),
        }
    }

    fn with_values(mut self, original: Option<&str>, new: Option<&str>) -> Self {
        self.original_value = original.map(|s| s.to_string());
        self.new_value = new.map(|s| s.to_string());
        self
    }
}

/// Convert ATLA S001 document to TM-33-23 format
///
/// # Arguments
/// * `doc` - Source document (S001 format)
/// * `policy` - How to handle missing required fields
///
/// # Returns
/// * Converted document and log of changes
/// * Error if strict mode and required fields are missing
///
/// # Required Fields in TM-33-23
/// - Header: Description, Laboratory, ReportNumber, ReportDate (xs:date)
/// - Emitter: Quantity, Description, InputWattage
pub fn atla_to_tm33(
    doc: &LuminaireOpticalData,
    policy: ConversionPolicy,
) -> Result<(LuminaireOpticalData, Vec<ConversionLogEntry>)> {
    let mut converted = doc.clone();
    let mut log = Vec::new();

    // Set target schema version
    converted.schema_version = SchemaVersion::Tm3323;
    converted.version = "1.1".to_string();

    // === Header Required Fields ===

    // Description (required in TM-33-23)
    if converted.header.description.is_none() {
        match policy {
            ConversionPolicy::Strict => {
                return Err(AtlaError::MissingElement(
                    "Header.Description is required in TM-33-23".to_string(),
                ));
            }
            ConversionPolicy::Compatible => {
                converted.header.description = Some("Not specified".to_string());
                log.push(
                    ConversionLogEntry::new(
                        "Header.Description",
                        ConversionAction::DefaultApplied,
                        "Applied default value for required field",
                    )
                    .with_values(None, Some("Not specified")),
                );
            }
        }
    }

    // Laboratory (required in TM-33-23)
    if converted.header.laboratory.is_none() {
        match policy {
            ConversionPolicy::Strict => {
                return Err(AtlaError::MissingElement(
                    "Header.Laboratory is required in TM-33-23".to_string(),
                ));
            }
            ConversionPolicy::Compatible => {
                converted.header.laboratory = Some("Not specified".to_string());
                log.push(
                    ConversionLogEntry::new(
                        "Header.Laboratory",
                        ConversionAction::DefaultApplied,
                        "Applied default value for required field",
                    )
                    .with_values(None, Some("Not specified")),
                );
            }
        }
    }

    // ReportNumber (required in TM-33-23)
    if converted.header.report_number.is_none() {
        match policy {
            ConversionPolicy::Strict => {
                return Err(AtlaError::MissingElement(
                    "Header.ReportNumber is required in TM-33-23".to_string(),
                ));
            }
            ConversionPolicy::Compatible => {
                converted.header.report_number = Some("UNKNOWN".to_string());
                log.push(
                    ConversionLogEntry::new(
                        "Header.ReportNumber",
                        ConversionAction::DefaultApplied,
                        "Applied default value for required field",
                    )
                    .with_values(None, Some("UNKNOWN")),
                );
            }
        }
    }

    // ReportDate (required in TM-33-23, xs:date format)
    if converted.header.report_date.is_none() {
        // Try to use test_date if available
        if let Some(ref test_date) = converted.header.test_date {
            // Try to parse and convert to xs:date format (YYYY-MM-DD)
            if let Some(date) = try_parse_date(test_date) {
                converted.header.report_date = Some(date.clone());
                log.push(
                    ConversionLogEntry::new(
                        "Header.ReportDate",
                        ConversionAction::TypeConverted,
                        "Converted from TestDate",
                    )
                    .with_values(Some(test_date), Some(&date)),
                );
            }
        }

        // If still none, apply default or error
        if converted.header.report_date.is_none() {
            match policy {
                ConversionPolicy::Strict => {
                    return Err(AtlaError::MissingElement(
                        "Header.ReportDate is required in TM-33-23".to_string(),
                    ));
                }
                ConversionPolicy::Compatible => {
                    // Use current date as default
                    let today = current_date_string();
                    converted.header.report_date = Some(today.clone());
                    log.push(
                        ConversionLogEntry::new(
                            "Header.ReportDate",
                            ConversionAction::DefaultApplied,
                            "Applied current date as default",
                        )
                        .with_values(None, Some(&today)),
                    );
                }
            }
        }
    }

    // GTIN: string to integer conversion
    if let Some(ref gtin_str) = converted.header.gtin {
        if converted.header.gtin_int.is_none() {
            if let Ok(gtin_int) = gtin_str.parse::<i64>() {
                converted.header.gtin_int = Some(gtin_int);
                log.push(
                    ConversionLogEntry::new(
                        "Header.GTIN",
                        ConversionAction::TypeConverted,
                        "Converted string GTIN to integer",
                    )
                    .with_values(Some(gtin_str), Some(&gtin_int.to_string())),
                );
            } else {
                log.push(ConversionLogEntry::new(
                    "Header.GTIN",
                    ConversionAction::Warning,
                    "GTIN could not be parsed as integer, will use string value",
                ));
            }
        }
    }

    // === Emitter Required Fields ===
    for (i, emitter) in converted.emitters.iter_mut().enumerate() {
        // Description (required in TM-33-23)
        if emitter.description.is_none() {
            match policy {
                ConversionPolicy::Strict => {
                    return Err(AtlaError::MissingElement(format!(
                        "Emitter[{}].Description is required in TM-33-23",
                        i
                    )));
                }
                ConversionPolicy::Compatible => {
                    emitter.description = Some("Emitter".to_string());
                    log.push(
                        ConversionLogEntry::new(
                            &format!("Emitter[{}].Description", i),
                            ConversionAction::DefaultApplied,
                            "Applied default value for required field",
                        )
                        .with_values(None, Some("Emitter")),
                    );
                }
            }
        }

        // InputWattage (required in TM-33-23) - NO sensible default
        if emitter.input_watts.is_none() {
            // This is always an error - no sensible default for power consumption
            return Err(AtlaError::MissingElement(format!(
                "Emitter[{}].InputWattage is required in TM-33-23 (no sensible default)",
                i
            )));
        } else {
            // Log the rename from InputWatts to InputWattage
            log.push(ConversionLogEntry::new(
                &format!("Emitter[{}].InputWatts", i),
                ConversionAction::Renamed,
                "Renamed to InputWattage for TM-33-23",
            ));
        }
    }

    // === Migrate CustomData ===
    // Convert single S001 CustomData to TM-33-23 CustomDataItem
    if let Some(ref cd) = converted.custom_data {
        if converted.custom_data_items.is_empty() {
            converted.custom_data_items.push(CustomDataItem {
                name: cd
                    .namespace
                    .clone()
                    .unwrap_or_else(|| "migrated".to_string()),
                unique_identifier: format!("migrated-{}", generate_uuid_stub()),
                raw_content: cd.data.clone(),
            });
            log.push(ConversionLogEntry::new(
                "CustomData",
                ConversionAction::TypeConverted,
                "Migrated S001 CustomData to TM-33-23 CustomDataItem",
            ));
        }
    }

    Ok((converted, log))
}

/// Convert TM-33-23 document to ATLA S001 format
///
/// Note: This conversion may be lossy as TM-33-23 has features not in S001:
/// - AngularSpectral data will be dropped
/// - AngularColor data will be dropped
/// - Multiple CustomData items will be merged/first-only
///
/// # Returns
/// * Converted document and log of changes (including warnings about data loss)
pub fn tm33_to_atla(doc: &LuminaireOpticalData) -> (LuminaireOpticalData, Vec<ConversionLogEntry>) {
    let mut converted = doc.clone();
    let mut log = Vec::new();

    // Set target schema version
    converted.schema_version = SchemaVersion::AtlaS001;
    converted.version = "1.0".to_string();

    // === GTIN: integer to string ===
    if let Some(gtin_int) = converted.header.gtin_int {
        if converted.header.gtin.is_none() {
            converted.header.gtin = Some(gtin_int.to_string());
            log.push(
                ConversionLogEntry::new(
                    "Header.GTIN",
                    ConversionAction::TypeConverted,
                    "Converted integer GTIN to string",
                )
                .with_values(Some(&gtin_int.to_string()), Some(&gtin_int.to_string())),
            );
        }
    }

    // === ReportDate to TestDate ===
    if converted.header.test_date.is_none() {
        if let Some(ref report_date) = converted.header.report_date {
            converted.header.test_date = Some(report_date.clone());
            log.push(ConversionLogEntry::new(
                "Header.ReportDate",
                ConversionAction::Renamed,
                "Copied to TestDate for S001 compatibility",
            ));
        }
    }

    // === Emitter Data Loss ===
    for (i, emitter) in converted.emitters.iter_mut().enumerate() {
        // AngularSpectral - not supported in S001
        if emitter.angular_spectral.is_some() {
            emitter.angular_spectral = None;
            log.push(ConversionLogEntry::new(
                &format!("Emitter[{}].AngularSpectral", i),
                ConversionAction::Dropped,
                "AngularSpectral data not supported in S001 - DATA LOSS",
            ));
        }

        // AngularColor - not supported in S001
        if emitter.angular_color.is_some() {
            emitter.angular_color = None;
            log.push(ConversionLogEntry::new(
                &format!("Emitter[{}].AngularColor", i),
                ConversionAction::Dropped,
                "AngularColor data not supported in S001 - DATA LOSS",
            ));
        }

        // Apply multiplier to intensity values (S001 doesn't have Multiplier)
        if let Some(ref mut dist) = emitter.intensity_distribution {
            if let Some(multiplier) = dist.multiplier {
                if (multiplier - 1.0).abs() > 0.0001 {
                    // Apply multiplier to all intensity values
                    for row in dist.intensities.iter_mut() {
                        for value in row.iter_mut() {
                            *value *= multiplier as f64;
                        }
                    }
                    log.push(
                        ConversionLogEntry::new(
                            &format!("Emitter[{}].IntensityDistribution.Multiplier", i),
                            ConversionAction::TypeConverted,
                            "Applied Multiplier to intensity values (S001 doesn't support Multiplier field)",
                        )
                        .with_values(Some(&multiplier.to_string()), None),
                    );
                }
                dist.multiplier = None;
            }

            // Remove symmetry field (S001 infers from angle data)
            if dist.symmetry.is_some() {
                log.push(ConversionLogEntry::new(
                    &format!("Emitter[{}].IntensityDistribution.Symm", i),
                    ConversionAction::Dropped,
                    "Symmetry field not used in S001 (inferred from angles)",
                ));
                dist.symmetry = None;
            }

            // Remove absolute_photometry field
            if dist.absolute_photometry.is_some() {
                dist.absolute_photometry = None;
            }
        }
    }

    // === CustomData: multiple to single ===
    if !converted.custom_data_items.is_empty() && converted.custom_data.is_none() {
        // Take only the first CustomData item
        let first = &converted.custom_data_items[0];
        converted.custom_data = Some(CustomData {
            namespace: Some(first.name.clone()),
            data: first.raw_content.clone(),
        });

        if converted.custom_data_items.len() > 1 {
            log.push(ConversionLogEntry::new(
                "CustomData",
                ConversionAction::Dropped,
                &format!(
                    "S001 only supports single CustomData - {} additional items dropped",
                    converted.custom_data_items.len() - 1
                ),
            ));
        } else {
            log.push(ConversionLogEntry::new(
                "CustomData",
                ConversionAction::TypeConverted,
                "Converted TM-33-23 CustomDataItem to S001 CustomData",
            ));
        }

        converted.custom_data_items.clear();
    }

    (converted, log)
}

/// Try to parse a date string and convert to xs:date format (YYYY-MM-DD)
fn try_parse_date(s: &str) -> Option<String> {
    let s = s.trim();

    // Already in YYYY-MM-DD format
    if s.len() == 10 && s.chars().nth(4) == Some('-') && s.chars().nth(7) == Some('-') {
        return Some(s.to_string());
    }

    // Try common formats: DD.MM.YYYY, DD/MM/YYYY, MM/DD/YYYY, YYYYMMDD
    // For simplicity, just check if it looks like a date
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 8 {
        // Assume YYYYMMDD or similar
        let year = &digits[0..4];
        let month = &digits[4..6];
        let day = &digits[6..8];
        if year.parse::<u32>().is_ok()
            && month
                .parse::<u32>()
                .map(|m| (1..=12).contains(&m))
                .unwrap_or(false)
            && day
                .parse::<u32>()
                .map(|d| (1..=31).contains(&d))
                .unwrap_or(false)
        {
            return Some(format!("{}-{}-{}", year, month, day));
        }
    }

    None
}

/// Get current date as YYYY-MM-DD string
fn current_date_string() -> String {
    // Simple approach without external dependencies
    "2024-01-01".to_string() // Placeholder - in real code use chrono or similar
}

/// Generate a simple UUID-like stub.
///
/// Uses the wall clock on native. On `wasm32-unknown-unknown`, `SystemTime::now()`
/// panics ("time not implemented on this platform"), so we fall back to a
/// process-local monotonic counter — good enough for a non-cryptographic stub
/// identifier and, crucially, panic-free in the browser.
fn generate_uuid_stub() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        format!("{timestamp:x}")
    }
    #[cfg(target_arch = "wasm32")]
    {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0x1000);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        format!("{n:x}")
    }
}
