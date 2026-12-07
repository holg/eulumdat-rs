//! The template files of the Demo project: the web editor's lazy-loaded
//! module (`get_template_content`, feature `web`) and the native apps' Demo
//! (`TEMPLATES`, `content`). First written by `eulumdat-templates build`;
//! the demo and vendor entries were added by hand since (the generator does
//! not know them), so check its output against this file before using it.

#[cfg(feature = "web")]
use wasm_bindgen::prelude::*;

/// A template file's format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Ldt,
    IesLm63,
    AtlaXml,
    AtlaJson,
}

/// One template of the Demo project.
#[derive(Clone, Copy, Debug)]
pub struct TemplateInfo {
    pub id: &'static str,
    /// What the web's Demo project calls it.
    pub name: &'static str,
    pub description: &'static str,
    pub format: Format,
    /// Its file name (the ending tells the format).
    pub file: &'static str,
}

/// Every template, in the Demo project's order (the web editor's
/// `ALL_TEMPLATES`).
pub const TEMPLATES: &[TemplateInfo] = &[
    TemplateInfo {
        id: "aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-cie",
        name: "AEC_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_CIE.IES",
        description: "Well suited for compare",
        format: Format::IesLm63,
        file: "S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_CIE.IES",
    },
    TemplateInfo {
        id: "aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-iesna",
        name: "AEC_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_IESNA.ies",
        description: "Well suited for compare",
        format: Format::IesLm63,
        file: "S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_IESNA.ies",
    },
    TemplateInfo {
        id: "atla-grow-light-rb",
        name: "_atla_tm-33-18_grow_light_rb.xml",
        description: "",
        format: Format::AtlaXml,
        file: "_atla_tm-33-18_grow_light_rb.xml",
    },
    TemplateInfo {
        id: "atla-grow-light",
        name: "_atla_tm-33-18_grow_light.xml",
        description: "",
        format: Format::AtlaXml,
        file: "_atla_tm-33-18_grow_light.xml",
    },
    TemplateInfo {
        id: "atla-halogen-lamp",
        name: "_atla_tm-33-18_halogen_lamp.xml",
        description: "",
        format: Format::AtlaXml,
        file: "_atla_tm-33-18_halogen_lamp.xml",
    },
    TemplateInfo {
        id: "atla-heat-lamp",
        name: "_atla_tm-33-18_heat_lamp.xml",
        description: "",
        format: Format::AtlaXml,
        file: "_atla_tm-33-18_heat_lamp.xml",
    },
    TemplateInfo {
        id: "atla-incandescent",
        name: "_atla_tm-33-18_incandescent.xml",
        description: "",
        format: Format::AtlaXml,
        file: "_atla_tm-33-18_incandescent.xml",
    },
    TemplateInfo {
        id: "atla-uv-blacklight",
        name: "_atla_tm-33-18_uv_blacklight.xml",
        description: "",
        format: Format::AtlaXml,
        file: "_atla_tm-33-18_uv_blacklight.xml",
    },
    TemplateInfo {
        id: "italo-1-5p5-s05-3-140-3m",
        name: "ITALO 1 5P5 S05 3.140-3M.IES",
        description: "",
        format: Format::IesLm63,
        file: "ITALO 1 5P5 S05 3.140-3M.IES",
    },
    TemplateInfo {
        id: "wiki-batwing",
        name: "wiki-batwing.ldt",
        description: "The Example from the WIKI to illustrate the point...",
        format: Format::Ldt,
        file: "wiki-batwing.ldt",
    },
    TemplateInfo {
        id: "wiki-spotlight",
        name: "wiki-spotlight.ldt",
        description: "The Example from the WIKI to illustrate the point...",
        format: Format::Ldt,
        file: "wiki-spotlight.ldt",
    },
    TemplateInfo {
        id: "wiki-flood",
        name: "wiki-flood.ldt",
        description: "The Example from the WIKI to illustrate the point...",
        format: Format::Ldt,
        file: "wiki-flood.ldt",
    },
    TemplateInfo {
        id: "road-luminaire",
        name: "road_luminaire.ldt",
        description: "",
        format: Format::Ldt,
        file: "road_luminaire.ldt",
    },
    TemplateInfo {
        id: "projector",
        name: "projector.ldt",
        description: "",
        format: Format::Ldt,
        file: "projector.ldt",
    },
    TemplateInfo {
        id: "floor-uplight",
        name: "floor_uplight.ldt",
        description: "",
        format: Format::Ldt,
        file: "floor_uplight.ldt",
    },
    TemplateInfo {
        id: "fluorescent-luminaire",
        name: "fluorescent_luminaire.ldt",
        description: "",
        format: Format::Ldt,
        file: "fluorescent_luminaire.ldt",
    },
    TemplateInfo {
        id: "demo-two-lamp-sets",
        name: "demo_two_lamp_sets.ldt",
        description: "Two lamp sets (LED110 + LED120)",
        format: Format::Ldt,
        file: "demo_two_lamp_sets.ldt",
    },
    TemplateInfo {
        id: "demo-led-3000k",
        name: "Demo LED 3000 K (with spectrum)",
        description: "White LED downlight with a spectrum: colour quality (TM-30, CRI)",
        format: Format::AtlaXml,
        file: "demo_led_3000k.xml",
    },
    TemplateInfo {
        id: "demo-led-2700k-nir",
        name: "Demo LED 2700 K with 850 nm (spectrum to 950 nm)",
        description: "Warm white LED lamp with a near-infrared emitter, synthetic: for the near-infrared weighting",
        format: Format::AtlaXml,
        file: "demo_led_2700k_nir.xml",
    },
    #[cfg(feature = "vendor-templates")]
    TemplateInfo {
        id: "ams-osram-gy-cs8pm1-23",
        name: "ams-OSRAM OSLON SSL 80 GY CS8PM1.23 (with spectrum)",
        description: "Bare LED: ams-OSRAM EULUMDAT (LightTools simulation, 2017) and the spectrum of its TM-25 ray file",
        format: Format::AtlaXml,
        file: "ams-osram_oslon-ssl-80_gy-cs8pm1-23.xml",
    },
    #[cfg(feature = "vendor-templates")]
    TemplateInfo {
        id: "cree-xe-g-amber",
        name: "Cree XLamp XE-G Amber (with spectrum)",
        description: "Bare LED: spatial distribution and spectrum digitized from datasheet CLD-DS275 Rev 7F (typical, not a measurement)",
        format: Format::AtlaXml,
        file: "cree_xlamp_xe-g_amber.xml",
    },
    #[cfg(feature = "vendor-templates")]
    TemplateInfo {
        id: "cree-xe-g-pc-amber",
        name: "Cree XLamp XE-G PC Amber (with spectrum)",
        description: "Bare LED: spectrum digitized from datasheet CLD-DS275 Rev 7F; spatial distribution and flux borrowed from the XE-G Amber",
        format: Format::AtlaXml,
        file: "cree_xlamp_xe-g_pc-amber.xml",
    },
    TemplateInfo {
        id: "tm-32-24-road-luminaire-bim",
        name: "tm-32-24_road_luminaire_bim.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-32-24_road_luminaire_bim.xml",
    },
    TemplateInfo {
        id: "atla-fluorescent-json",
        name: "_atla_tm-33-18_fluorescent.json",
        description: "",
        format: Format::AtlaJson,
        file: "_atla_tm-33-18_fluorescent.json",
    },
    TemplateInfo {
        id: "atla-fluorescent-xml",
        name: "_atla_tm-33-18_fluorescent.xml",
        description: "",
        format: Format::AtlaXml,
        file: "_atla_tm-33-18_fluorescent.xml",
    },
    TemplateInfo {
        id: "tm-32-24-office-downlight-bim",
        name: "tm-32-24_office_downlight_bim.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-32-24_office_downlight_bim.xml",
    },
    TemplateInfo {
        id: "tm-33-23-far-red-supplemental",
        name: "tm-33-23_far_red_supplemental.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-33-23_far_red_supplemental.xml",
    },
    TemplateInfo {
        id: "tm-33-23-horticultural-led",
        name: "tm-33-23_horticultural_led.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-33-23_horticultural_led.xml",
    },
    TemplateInfo {
        id: "tm-33-23-minimal",
        name: "tm-33-23_minimal.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-33-23_minimal.xml",
    },
    TemplateInfo {
        id: "tm-33-23-seedling-propagation",
        name: "tm-33-23_seedling_propagation.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-33-23_seedling_propagation.xml",
    },
    TemplateInfo {
        id: "tm-33-23-uv-supplemental",
        name: "tm-33-23_uv_supplemental.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-33-23_uv_supplemental.xml",
    },
    TemplateInfo {
        id: "tm-33-23-with-custom-data",
        name: "tm-33-23_with_custom_data.xml",
        description: "",
        format: Format::AtlaXml,
        file: "tm-33-23_with_custom_data.xml",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-1200w-757-asym-50x110wal",
        name: "4058075580695_FL_MAX_LUM_1200W_757_ASYM_50X110WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580695_FL_MAX_LUM_1200W_757_ASYM_50X110WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-600w-757-sym-60-wal",
        name: "4058075580602_FL_MAX_LUM_600W_757_SYM_60_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580602_FL_MAX_LUM_600W_757_SYM_60_WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-900w-757-sym-30-wal",
        name: "4058075580633_FL_MAX_LUM_900W_757_SYM_30_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580633_FL_MAX_LUM_900W_757_SYM_30_WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvancefl-max-lum-900w-757-sym-60-wal",
        name: "4058075580640_FL_MAX_LUM_900W_757_SYM_60_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580640_FL_MAX_LUM_900W_757_SYM_60_WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-900w-757-asym-50x110-wal",
        name: "4058075580657_FL_MAX_LUM_900W_757_ASYM_50X110_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580657_FL_MAX_LUM_900W_757_ASYM_50X110_WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-1200w-757-sym-10-wal",
        name: "4058075580664_FL_MAX_LUM_1200W_757_SYM_10_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580664_FL_MAX_LUM_1200W_757_SYM_10_WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-1200w-757-sym-30-wal",
        name: "4058075580671_FL_MAX_LUM_1200W_757_SYM_30_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580671_FL_MAX_LUM_1200W_757_SYM_30_WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-1200w-757-sym-60-wal",
        name: "4058075580688_FL_MAX_LUM_1200W_757_SYM_60_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580688_FL_MAX_LUM_1200W_757_SYM_60_WAL.ldt",
    },
    TemplateInfo {
        id: "Ledvance-fl-max-lum-600w-757-sym-30-wal",
        name: "4058075580596_FL_MAX_LUM_600W_757_SYM_30_WAL.ldt",
        description: "",
        format: Format::Ldt,
        file: "4058075580596_FL_MAX_LUM_600W_757_SYM_30_WAL.ldt",
    },
    TemplateInfo {
        id: "0-0-0",
        name: "0-0-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-0-0.ldt",
    },
    TemplateInfo {
        id: "0-0-1",
        name: "0-0-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-0-1.ldt",
    },
    TemplateInfo {
        id: "0-0-2",
        name: "0-0-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-0-2.ldt",
    },
    TemplateInfo {
        id: "0-1-0",
        name: "0-1-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-1-0.ldt",
    },
    TemplateInfo {
        id: "0-1-1",
        name: "0-1-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-1-1.ldt",
    },
    TemplateInfo {
        id: "0-1-2",
        name: "0-1-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-1-2.ldt",
    },
    TemplateInfo {
        id: "0-2-0",
        name: "0-2-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-2-0.ldt",
    },
    TemplateInfo {
        id: "0-2-1",
        name: "0-2-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-2-1.ldt",
    },
    TemplateInfo {
        id: "0-2-2",
        name: "0-2-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-2-2.ldt",
    },
    TemplateInfo {
        id: "0-3-0",
        name: "0-3-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-3-0.ldt",
    },
    TemplateInfo {
        id: "0-3-1",
        name: "0-3-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-3-1.ldt",
    },
    TemplateInfo {
        id: "0-3-2",
        name: "0-3-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-3-2.ldt",
    },
    TemplateInfo {
        id: "0-4-0",
        name: "0-4-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-4-0.ldt",
    },
    TemplateInfo {
        id: "0-4-1",
        name: "0-4-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-4-1.ldt",
    },
    TemplateInfo {
        id: "0-4-2",
        name: "0-4-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "0-4-2.ldt",
    },
    TemplateInfo {
        id: "1-0-0",
        name: "1-0-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-0-0.ldt",
    },
    TemplateInfo {
        id: "1-0-1",
        name: "1-0-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-0-1.ldt",
    },
    TemplateInfo {
        id: "1-0-2",
        name: "1-0-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-0-2.ldt",
    },
    TemplateInfo {
        id: "1-1-0",
        name: "1-1-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-1-0.ldt",
    },
    TemplateInfo {
        id: "1-1-1",
        name: "1-1-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-1-1.ldt",
    },
    TemplateInfo {
        id: "1-1-2",
        name: "1-1-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-1-2.ldt",
    },
    TemplateInfo {
        id: "1-2-0",
        name: "1-2-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-2-0.ldt",
    },
    TemplateInfo {
        id: "1-2-1",
        name: "1-2-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-2-1.ldt",
    },
    TemplateInfo {
        id: "1-2-2",
        name: "1-2-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-2-2.ldt",
    },
    TemplateInfo {
        id: "1-3-0",
        name: "1-3-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-3-0.ldt",
    },
    TemplateInfo {
        id: "1-3-1",
        name: "1-3-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-3-1.ldt",
    },
    TemplateInfo {
        id: "1-3-2",
        name: "1-3-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-3-2.ldt",
    },
    TemplateInfo {
        id: "1-4-0",
        name: "1-4-0.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-4-0.ldt",
    },
    TemplateInfo {
        id: "1-4-1",
        name: "1-4-1.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-4-1.ldt",
    },
    TemplateInfo {
        id: "1-4-2",
        name: "1-4-2.ldt",
        description: "",
        format: Format::Ldt,
        file: "1-4-2.ldt",
    },
];

/// Get template file content by ID (the web editor's module).
/// Returns None if the ID is not recognized.
#[cfg_attr(feature = "web", wasm_bindgen)]
pub fn get_template_content(id: &str) -> Option<String> {
    content(id).map(str::to_string)
}

/// A template file's text by ID.
pub fn content(id: &str) -> Option<&'static str> {
    Some(match id {
        "aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-cie" => include_str!("../templates/S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_CIE.IES"),
        "aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-iesna" => include_str!("../templates/S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_IESNA.ies"),
        "atla-grow-light-rb" => include_str!("../templates/_atla_tm-33-18_grow_light_rb.xml"),
        "atla-grow-light" => include_str!("../templates/_atla_tm-33-18_grow_light.xml"),
        "atla-halogen-lamp" => include_str!("../templates/_atla_tm-33-18_halogen_lamp.xml"),
        "atla-heat-lamp" => include_str!("../templates/_atla_tm-33-18_heat_lamp.xml"),
        "atla-incandescent" => include_str!("../templates/_atla_tm-33-18_incandescent.xml"),
        "atla-uv-blacklight" => include_str!("../templates/_atla_tm-33-18_uv_blacklight.xml"),
        "italo-1-5p5-s05-3-140-3m" => include_str!("../templates/ITALO 1 5P5 S05 3.140-3M.IES"),
        "wiki-batwing" => include_str!("../templates/wiki-batwing.ldt"),
        "wiki-spotlight" => include_str!("../templates/wiki-spotlight.ldt"),
        "wiki-flood" => include_str!("../templates/wiki-flood.ldt"),
        "road-luminaire" => include_str!("../templates/road_luminaire.ldt"),
        "projector" => include_str!("../templates/projector.ldt"),
        "floor-uplight" => include_str!("../templates/floor_uplight.ldt"),
        "fluorescent-luminaire" => include_str!("../templates/fluorescent_luminaire.ldt"),
        "demo-two-lamp-sets" => include_str!("../templates/demo_two_lamp_sets.ldt"),
        "demo-led-3000k" => include_str!("../templates/demo_led_3000k.xml"),
        "demo-led-2700k-nir" => include_str!("../templates/demo_led_2700k_nir.xml"),
        #[cfg(feature = "vendor-templates")]
        "ams-osram-gy-cs8pm1-23" => include_str!("../templates-restricted/ams-osram_oslon-ssl-80_gy-cs8pm1-23.xml"),
        #[cfg(feature = "vendor-templates")]
        "cree-xe-g-amber" => include_str!("../templates-restricted/cree_xlamp_xe-g_amber.xml"),
        #[cfg(feature = "vendor-templates")]
        "cree-xe-g-pc-amber" => include_str!("../templates-restricted/cree_xlamp_xe-g_pc-amber.xml"),
        "tm-32-24-road-luminaire-bim" => include_str!("../templates/tm-32-24_road_luminaire_bim.xml"),
        "atla-fluorescent-json" => include_str!("../templates/_atla_tm-33-18_fluorescent.json"),
        "atla-fluorescent-xml" => include_str!("../templates/_atla_tm-33-18_fluorescent.xml"),
        "tm-32-24-office-downlight-bim" => include_str!("../templates/tm-32-24_office_downlight_bim.xml"),
        "tm-33-23-far-red-supplemental" => include_str!("../templates/tm-33-23_far_red_supplemental.xml"),
        "tm-33-23-horticultural-led" => include_str!("../templates/tm-33-23_horticultural_led.xml"),
        "tm-33-23-minimal" => include_str!("../templates/tm-33-23_minimal.xml"),
        "tm-33-23-seedling-propagation" => include_str!("../templates/tm-33-23_seedling_propagation.xml"),
        "tm-33-23-uv-supplemental" => include_str!("../templates/tm-33-23_uv_supplemental.xml"),
        "tm-33-23-with-custom-data" => include_str!("../templates/tm-33-23_with_custom_data.xml"),
        "Ledvance-fl-max-lum-1200w-757-asym-50x110wal" => include_str!("../templates/4058075580695_FL_MAX_LUM_1200W_757_ASYM_50X110WAL.ldt"),
        "Ledvance-fl-max-lum-600w-757-sym-60-wal" => include_str!("../templates/4058075580602_FL_MAX_LUM_600W_757_SYM_60_WAL.ldt"),
        "Ledvance-fl-max-lum-900w-757-sym-30-wal" => include_str!("../templates/4058075580633_FL_MAX_LUM_900W_757_SYM_30_WAL.ldt"),
        "Ledvancefl-max-lum-900w-757-sym-60-wal" => include_str!("../templates/4058075580640_FL_MAX_LUM_900W_757_SYM_60_WAL.ldt"),
        "Ledvance-fl-max-lum-900w-757-asym-50x110-wal" => include_str!("../templates/4058075580657_FL_MAX_LUM_900W_757_ASYM_50X110_WAL.ldt"),
        "Ledvance-fl-max-lum-1200w-757-sym-10-wal" => include_str!("../templates/4058075580664_FL_MAX_LUM_1200W_757_SYM_10_WAL.ldt"),
        "Ledvance-fl-max-lum-1200w-757-sym-30-wal" => include_str!("../templates/4058075580671_FL_MAX_LUM_1200W_757_SYM_30_WAL.ldt"),
        "Ledvance-fl-max-lum-1200w-757-sym-60-wal" => include_str!("../templates/4058075580688_FL_MAX_LUM_1200W_757_SYM_60_WAL.ldt"),
        "Ledvance-fl-max-lum-600w-757-sym-30-wal" => include_str!("../templates/4058075580596_FL_MAX_LUM_600W_757_SYM_30_WAL.ldt"),
        "0-0-0" => include_str!("../templates/0-0-0.ldt"),
        "0-0-1" => include_str!("../templates/0-0-1.ldt"),
        "0-0-2" => include_str!("../templates/0-0-2.ldt"),
        "0-1-0" => include_str!("../templates/0-1-0.ldt"),
        "0-1-1" => include_str!("../templates/0-1-1.ldt"),
        "0-1-2" => include_str!("../templates/0-1-2.ldt"),
        "0-2-0" => include_str!("../templates/0-2-0.ldt"),
        "0-2-1" => include_str!("../templates/0-2-1.ldt"),
        "0-2-2" => include_str!("../templates/0-2-2.ldt"),
        "0-3-0" => include_str!("../templates/0-3-0.ldt"),
        "0-3-1" => include_str!("../templates/0-3-1.ldt"),
        "0-3-2" => include_str!("../templates/0-3-2.ldt"),
        "0-4-0" => include_str!("../templates/0-4-0.ldt"),
        "0-4-1" => include_str!("../templates/0-4-1.ldt"),
        "0-4-2" => include_str!("../templates/0-4-2.ldt"),
        "1-0-0" => include_str!("../templates/1-0-0.ldt"),
        "1-0-1" => include_str!("../templates/1-0-1.ldt"),
        "1-0-2" => include_str!("../templates/1-0-2.ldt"),
        "1-1-0" => include_str!("../templates/1-1-0.ldt"),
        "1-1-1" => include_str!("../templates/1-1-1.ldt"),
        "1-1-2" => include_str!("../templates/1-1-2.ldt"),
        "1-2-0" => include_str!("../templates/1-2-0.ldt"),
        "1-2-1" => include_str!("../templates/1-2-1.ldt"),
        "1-2-2" => include_str!("../templates/1-2-2.ldt"),
        "1-3-0" => include_str!("../templates/1-3-0.ldt"),
        "1-3-1" => include_str!("../templates/1-3-1.ldt"),
        "1-3-2" => include_str!("../templates/1-3-2.ldt"),
        "1-4-0" => include_str!("../templates/1-4-0.ldt"),
        "1-4-1" => include_str!("../templates/1-4-1.ldt"),
        "1-4-2" => include_str!("../templates/1-4-2.ldt"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The web's ordered list (`ALL_TEMPLATES`) as ids, read from its
    /// generated file.
    fn web_order() -> Vec<&'static str> {
        let web = include_str!("../../eulumdat-wasm/src/shell/templates.rs");
        // the consts: name → id
        let mut ids = std::collections::HashMap::new();
        for block in web.split("pub const ").skip(1) {
            let Some((name, rest)) = block.split_once(": Template = Template {") else {
                continue;
            };
            let id = rest
                .split("id: \"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .expect("an id");
            ids.insert(name.trim(), id);
        }
        let all = web
            .split("pub const ALL_TEMPLATES")
            .nth(1)
            .expect("the list");
        let all = &all[..all.find("];").expect("its end")];
        all.lines()
            .filter_map(|l| l.trim().strip_prefix('&'))
            .map(|n| ids[n.trim_end_matches(',')])
            .collect()
    }

    /// Every listed template has its file, each id once, and the list is
    /// the web editor's, in its order (the vendor templates only with their
    /// feature).
    #[test]
    fn the_list_is_the_web_editors() {
        for t in TEMPLATES {
            let text = content(t.id).unwrap_or_else(|| panic!("{}", t.id));
            assert!(!text.trim().is_empty(), "{}", t.id);
            assert_eq!(TEMPLATES.iter().filter(|o| o.id == t.id).count(), 1);
            let ending = t.file.rsplit('.').next().unwrap_or_default().to_lowercase();
            let fits = match t.format {
                Format::Ldt => ending == "ldt",
                Format::IesLm63 => ending == "ies",
                Format::AtlaXml => ending == "xml",
                Format::AtlaJson => ending == "json",
            };
            assert!(fits, "{}: {} as {:?}", t.id, t.file, t.format);
        }
        let ours: Vec<&str> = TEMPLATES.iter().map(|t| t.id).collect();
        let order = web_order();
        let theirs: Vec<&str> = order
            .iter()
            .copied()
            .filter(|id| ours.contains(id))
            .collect();
        assert_eq!(ours, theirs);
        let vendor = [
            "ams-osram-gy-cs8pm1-23",
            "cree-xe-g-amber",
            "cree-xe-g-pc-amber",
        ];
        for id in order.iter().filter(|id| !ours.contains(id)) {
            assert!(vendor.contains(id), "{id} is missing here");
        }
        assert_eq!(
            get_template_content("road-luminaire").as_deref(),
            content("road-luminaire")
        );
        assert!(content("no-such-template").is_none());
    }
}
