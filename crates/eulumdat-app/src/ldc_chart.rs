//! A light distribution and a datasheet's values from a chart (the chart
//! digitizer's "Light distribution" and "Data"; the web dialog's logic,
//! shared): an intensity table (`eulumdat_digitize::ldc::LdcTable`) becomes
//! an LDT marked as digitized (typical values from a picture, not a
//! measurement); the values a datasheet states (`eulumdat_digitize::
//! datasheet`), one chosen per field, fill it.

use std::collections::BTreeMap;

use eulumdat::{Eulumdat, LampSet, PhotometricCalculations, Symmetry, TypeIndicator};
use eulumdat_digitize::datasheet::{Fact, Field};
use eulumdat_digitize::ldc::{self, HalfPlanes, Unit};

/// A file name part from a luminaire name.
pub fn file_stem(name: &str) -> String {
    let t: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let t = t.trim_matches('_').to_string();
    if t.is_empty() {
        "luminaire".into()
    } else {
        t
    }
}

/// What the chosen values give the LDT beyond name, manufacturer, flux
/// and power.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LdtExtras {
    pub cct: Option<f64>,
    pub cri: Option<f64>,
    /// length, width, height in mm (a round luminaire: diameter, 0, height)
    pub dims_mm: Option<[f64; 3]>,
    pub article: Option<String>,
}

/// What the user typed for the luminaire.
#[derive(Default)]
pub struct LdtMeta<'a> {
    pub name: &'a str,
    pub manufacturer: &'a str,
    pub source: &'a str,
    pub lamp_lm: f64,
    pub watts: f64,
    pub today: &'a str,
    /// From the datasheet ("Data"): CCT, CRI, dimensions, article number.
    pub extras: LdtExtras,
}

/// The EULUMDAT colour rendering group of a CRI (Ra): 1A ≥ 90, 1B ≥ 80,
/// 2A ≥ 70, 2B ≥ 60, 3 ≥ 40, else 4.
pub fn cri_group(ra: f64) -> &'static str {
    match ra {
        r if r >= 90.0 => "1A",
        r if r >= 80.0 => "1B",
        r if r >= 70.0 => "2A",
        r if r >= 60.0 => "2B",
        r if r >= 40.0 => "3",
        _ => "4",
    }
}

/// The LDT of a digitized table: 24 C-planes of 15° (one row when
/// rotationally symmetric), γ as in the table, a point source, LOR and
/// downward flux from the table itself, direct ratios computed.
pub fn ldt_from_table(t: &ldc::LdcTable, m: &LdtMeta<'_>) -> Eulumdat {
    let rotational = t.symmetry == 1;
    let c_angles: Vec<f64> = (0..24).map(|k| k as f64 * 15.0).collect();
    let g_step = t.g_angles.get(1).map(|g| g - t.g_angles[0]).unwrap_or(5.0);
    let source = if m.source.trim().is_empty() {
        "a datasheet graphic".to_string()
    } else {
        m.source.trim().to_string()
    };
    let mut l = Eulumdat {
        identification: m.manufacturer.trim().to_string(),
        type_indicator: if rotational {
            TypeIndicator::PointSourceSymmetric
        } else {
            TypeIndicator::PointSourceOther
        },
        symmetry: if rotational {
            Symmetry::VerticalAxis
        } else {
            Symmetry::None
        },
        num_c_planes: 24,
        c_plane_distance: 15.0,
        num_g_planes: t.g_angles.len(),
        g_plane_distance: g_step,
        measurement_report_number: "digitized, not a measurement".into(),
        luminaire_name: m.name.trim().to_string(),
        luminaire_number: m.extras.article.clone().unwrap_or_default(),
        file_name: format!("{}.ldt", file_stem(m.name)),
        date_user: format!("{} / digitized from {source} with Candelabra", m.today),
        downward_flux_fraction: 100.0,
        light_output_ratio: 100.0,
        conversion_factor: 1.0,
        lamp_sets: vec![LampSet {
            num_lamps: 1,
            lamp_type: "LED".into(),
            total_luminous_flux: m.lamp_lm.max(0.0),
            color_appearance: m.extras.cct.map(|k| format!("{k:.0}K")).unwrap_or_default(),
            color_rendering_group: m
                .extras
                .cri
                .map(|ra| cri_group(ra).to_string())
                .unwrap_or_default(),
            wattage_with_ballast: m.watts.max(0.0),
        }],
        c_angles: if rotational {
            c_angles
        } else {
            t.c_angles.clone()
        },
        g_angles: t.g_angles.clone(),
        intensities: t.intensities.clone(),
        ..Default::default()
    };
    if let Some([length, width, height]) = m.extras.dims_mm {
        l.length = length;
        l.width = width;
        l.height = height;
    }
    // the table's own flux: LOR (cd/klm per 1000 lm), downward share
    let per_klm = PhotometricCalculations::calculated_luminous_flux(&l);
    l.light_output_ratio = (per_klm / 10.0 * 10.0).round() / 10.0;
    l.downward_flux_fraction =
        (PhotometricCalculations::downward_flux(&l, 90.0) * 10.0).round() / 10.0;
    l.direct_ratios = PhotometricCalculations::calculate_direct_ratios(&l, "1.25");
    l
}

/// A small polar diagram of the result (light theme, like a datasheet).
pub fn preview_svg(l: &Eulumdat) -> String {
    let d = eulumdat::diagram::PolarDiagram::from_eulumdat(l);
    d.to_svg(260.0, 260.0, &eulumdat::diagram::SvgTheme::light())
}

/// The curves read for the two plane pairs (C0–C180, optional C90–C270).
#[derive(Clone, Debug, PartialEq)]
pub struct LdcCurves {
    pub first: HalfPlanes,
    pub second: Option<HalfPlanes>,
}

/// What the chart tells about its intensity unit: polar or not, whether the
/// values come with a scale (ring numbers, y numbers), the words in the box.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct UnitHint {
    pub polar: bool,
    pub has_scale: bool,
    pub texts: Vec<String>,
}

/// The unit "automatic" stands for: no scale → relative; "cd/klm",
/// "cd/1000 lm" → cd/klm; "%" → relative; "cd" → candela (only with a lamp
/// flux to divide by); else cd/klm for polar diagrams (luminaire
/// datasheets), relative for intensity over the angle (LED datasheets).
pub fn auto_unit(h: &UnitHint, lamp_lm: f64) -> Unit {
    if !h.has_scale {
        return Unit::Relative;
    }
    let texts: Vec<String> = h
        .texts
        .iter()
        .map(|t| t.to_lowercase().replace([' ', '\u{a0}'], ""))
        .collect();
    let any = |f: &dyn Fn(&str) -> bool| texts.iter().any(|t| f(t));
    if any(&|t| t.contains("klm") || t.contains("1000lm") || t.contains("cd/1000")) {
        return Unit::CdPerKlm;
    }
    if any(&|t| t.contains('%')) {
        return Unit::Relative;
    }
    if lamp_lm > 0.0 && any(&|t| t == "cd" || t.contains("(cd)") || t.contains("[cd]")) {
        return Unit::Candela;
    }
    if h.polar {
        Unit::CdPerKlm
    } else {
        Unit::Relative
    }
}

/// A unit's key (`relative`, `cdklm`, `cd`).
pub fn unit_key(u: Unit) -> &'static str {
    match u {
        Unit::Relative => "relative",
        Unit::CdPerKlm => "cdklm",
        Unit::Candela => "cd",
    }
}

/// The unit of a key (`auto` and anything else: none).
pub fn unit_of(key: &str) -> Option<Unit> {
    match key {
        "relative" => Some(Unit::Relative),
        "cdklm" => Some(Unit::CdPerKlm),
        "cd" => Some(Unit::Candela),
        _ => None,
    }
}

/// An LDT built from the curves, ready for the actions.
#[derive(Clone, Debug, PartialEq)]
pub struct LdcBuilt {
    pub ldt: Eulumdat,
    pub text: String,
    pub svg: String,
    pub peak: f64,
    pub unit: Unit,
}

/// The table in `unit` (candela without a lamp flux: relative), the LDT and
/// its preview.
pub fn build(c: &LdcCurves, unit: Unit, m: &LdtMeta<'_>) -> LdcBuilt {
    let unit = if unit == Unit::Candela && m.lamp_lm <= 0.0 {
        Unit::Relative
    } else {
        unit
    };
    let t = ldc::table(&c.first, c.second.as_ref(), unit, m.lamp_lm);
    let ldt = ldt_from_table(&t, m);
    let peak = t
        .intensities
        .iter()
        .flatten()
        .fold(0.0f64, |a, b| a.max(*b));
    LdcBuilt {
        text: ldt.to_ldt(),
        svg: preview_svg(&ldt),
        ldt,
        peak,
        unit,
    }
}

/// Whether half planes read nothing (no value on either side).
pub fn is_empty(h: &HalfPlanes) -> bool {
    h.right.iter().chain(&h.left).all(Option::is_none)
}

// ------------------------------------------------------------- datasheet

/// The field's name in the UI language.
pub fn field_name(t: &eulumdat_i18n::UiDigitize, f: Field) -> String {
    match f {
        Field::ProductName => &t.field_name,
        Field::Manufacturer => &t.field_manufacturer,
        Field::ArticleNumber => &t.field_article,
        Field::LuminousFlux => &t.field_flux,
        Field::Power => &t.field_power,
        Field::Efficacy => &t.field_efficacy,
        Field::Cct => &t.field_cct,
        Field::Cri => &t.field_cri,
        Field::BeamAngle => &t.field_beam,
        Field::Length => &t.field_length,
        Field::Width => &t.field_width,
        Field::Height => &t.field_height,
        Field::Diameter => &t.field_diameter,
        Field::Weight => &t.field_weight,
        Field::IpCode => &t.field_ip,
        Field::IkCode => &t.field_ik,
        Field::ProtectionClass => &t.field_class,
        Field::Voltage => &t.field_voltage,
        Field::Lifetime => &t.field_lifetime,
        Field::Ugr => &t.field_ugr,
        Field::LampBase => &t.field_base,
        Field::LampCount => &t.field_lamps,
        Field::SpecialCri(n) => return t.field_ri.replace("{n}", &n.to_string()),
        Field::Rf => &t.field_rf,
        Field::Rg => &t.field_rg,
        Field::ChromaticityX => &t.field_x,
        Field::ChromaticityY => &t.field_y,
        Field::Duv => &t.field_duv,
        Field::PeakWavelength => &t.field_peak,
        Field::DominantWavelength => &t.field_dominant,
        Field::Fwhm => &t.field_fwhm,
        Field::SpRatio => &t.field_sp,
        Field::RadiantFlux => &t.field_radiant,
        Field::Current => &t.field_current,
        Field::PowerFactor => &t.field_pf,
    }
    .clone()
}

/// The first candidate of each field (the extractor ranks them).
pub fn default_choice(facts: &[Fact]) -> BTreeMap<Field, usize> {
    let mut out = BTreeMap::new();
    for (i, f) in facts.iter().enumerate() {
        out.entry(f.field).or_insert(i);
    }
    out
}

/// The chosen value of a field.
pub fn chosen<'a>(
    facts: &'a [Fact],
    choice: &BTreeMap<Field, usize>,
    f: Field,
) -> Option<&'a Fact> {
    choice.get(&f).and_then(|i| facts.get(*i))
}

/// The extras of a choice.
pub fn extras(facts: &[Fact], choice: &BTreeMap<Field, usize>) -> LdtExtras {
    let num = |f: Field| chosen(facts, choice, f).and_then(|x| x.value.number());
    let dims = match (num(Field::Diameter), num(Field::Length), num(Field::Width)) {
        (Some(d), _, _) => Some([d, 0.0, num(Field::Height).unwrap_or(0.0)]),
        (None, Some(l), w) => Some([l, w.unwrap_or(0.0), num(Field::Height).unwrap_or(0.0)]),
        _ => None,
    };
    LdtExtras {
        cct: num(Field::Cct),
        cri: num(Field::Cri),
        dims_mm: dims,
        article: chosen(facts, choice, Field::ArticleNumber).map(|x| x.value.text()),
    }
}

/// The facts grouped by field, in the extractor's order.
pub fn groups(facts: &[Fact]) -> Vec<(Field, Vec<usize>)> {
    let mut groups: Vec<(Field, Vec<usize>)> = Vec::new();
    for (i, f) in facts.iter().enumerate() {
        match groups.last_mut() {
            Some((g, v)) if *g == f.field => v.push(i),
            _ => groups.push((f.field, vec![i])),
        }
    }
    groups
}

#[cfg(test)]
mod tests;
