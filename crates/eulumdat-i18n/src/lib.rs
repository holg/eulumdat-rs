//! Internationalization for Eulumdat/ATLA photometric libraries
//!
//! This crate provides localized strings for:
//! - SVG diagram labels (polar, cartesian, heatmap, spectral)
//! - UI strings for web and mobile apps
//! - Report generation
//!
//! # Supported Languages
//!
//! - English (en) - default
//! - German (de)
//! - Chinese Simplified (zh)
//! - French (fr)
//! - Italian (it)
//! - Russian (ru)
//! - Spanish (es)
//! - Portuguese Brazilian (pt-BR)
//!
//! # Usage
//!
//! ```rust
//! use eulumdat_i18n::{Locale, Language};
//!
//! // Get English locale (default)
//! let en = Locale::english();
//! assert_eq!(en.diagram.axis.gamma, "Gamma (γ)");
//!
//! // Get German locale
//! let de = Locale::german();
//! assert_eq!(de.diagram.axis.intensity, "Lichtstärke (cd/klm)");
//!
//! // Get by language code
//! let locale = Locale::for_language(Language::Chinese);
//! assert_eq!(locale.diagram.placeholder.no_data, "无数据");
//! ```

use serde::{Deserialize, Serialize};

/// Supported languages
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    English,
    German,
    Chinese,
    French,
    Italian,
    Russian,
    Spanish,
    PortugueseBrazil,
}

impl Language {
    /// Get language from ISO 639-1 code
    pub fn from_code(code: &str) -> Self {
        match code.to_lowercase().as_str() {
            "en" => Self::English,
            "de" => Self::German,
            "zh" | "zh-cn" | "zh-hans" => Self::Chinese,
            "fr" => Self::French,
            "it" => Self::Italian,
            "ru" => Self::Russian,
            "es" => Self::Spanish,
            "pt" | "pt-br" => Self::PortugueseBrazil,
            _ => Self::English,
        }
    }

    /// Get ISO 639-1 code
    pub fn code(&self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
            Self::Chinese => "zh",
            Self::French => "fr",
            Self::Italian => "it",
            Self::Russian => "ru",
            Self::Spanish => "es",
            Self::PortugueseBrazil => "pt-BR",
        }
    }

    /// Get native language name
    pub fn native_name(&self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Chinese => "简体中文",
            Self::French => "Français",
            Self::Italian => "Italiano",
            Self::Russian => "Русский",
            Self::Spanish => "Español",
            Self::PortugueseBrazil => "Português (Brasil)",
        }
    }

    /// All available languages
    pub fn all() -> &'static [Language] {
        &[
            Self::English,
            Self::German,
            Self::Chinese,
            Self::French,
            Self::Italian,
            Self::Russian,
            Self::Spanish,
            Self::PortugueseBrazil,
        ]
    }
}

/// Complete locale with all translatable strings
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Locale {
    pub meta: LocaleMeta,
    pub diagram: DiagramLocale,
    pub spectral: SpectralLocale,
    pub luminaire: LuminaireLocale,
    pub validation: ValidationLocale,
    pub ui: UiLocale,
    pub report: ReportLocale,
    #[serde(default)]
    pub comparison: ComparisonLocale,
    #[serde(default)]
    pub designer: DesignerLocale,
    #[serde(default)]
    pub area_designer: AreaDesignerLocale,
    #[serde(default)]
    pub zonal_designer: ZonalDesignerLocale,
    #[serde(default)]
    pub dashboard: DashboardLocale,
    #[serde(default)]
    pub goniosim: GoniosimLocale,
    #[serde(default)]
    pub spectrum_lab: SpectrumLabLocale,
    #[serde(default)]
    pub street: StreetLocale,
    /// Flat key→string map for ad-hoc translations from sibling crates
    /// (gldf-rs, light-other-rs, etc.). Keys should be namespaced
    /// (`gldf.nav.overview`, `light_other.foo.bar`, …) so different
    /// consumers don't collide.
    #[serde(default)]
    pub extra: std::collections::HashMap<String, String>,
}

/// Locale metadata
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocaleMeta {
    pub language: String,
    pub code: String,
    pub direction: String,
}

/// Diagram-related translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramLocale {
    pub units: DiagramUnits,
    pub bug: DiagramBug,
    pub axis: DiagramAxis,
    pub plane: DiagramPlane,
    pub angle: DiagramAngle,
    pub metrics: DiagramMetrics,
    pub title: DiagramTitle,
    pub placeholder: DiagramPlaceholder,
    pub cone: DiagramCone,
    pub greenhouse: DiagramGreenhouse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramBug {
    pub forward_light: String,
    pub back_light: String,
    pub uplight: String,
    pub total: String,
    pub sum: String,
    pub zone_low: String,
    pub zone_medium: String,
    pub zone_high: String,
    pub zone_very_high: String,
    pub lumens: String,
    pub percent: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramUnits {
    pub intensity: String,
    pub intensity_short: String,
    pub candela: String,
    pub lumen: String,
    pub watt: String,
    pub lux: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramAxis {
    pub gamma: String,
    pub intensity: String,
    pub c_plane: String,
    pub gamma_angle: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramPlane {
    pub c0_c180: String,
    pub c90_c270: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramAngle {
    pub beam: String,
    pub field: String,
    pub beam_50: String,
    pub field_10: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramMetrics {
    pub cie: String,
    pub efficacy: String,
    pub max: String,
    pub sh_ratio: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramTitle {
    pub heatmap: String,
    pub polar: String,
    pub cartesian: String,
    pub cone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramPlaceholder {
    pub no_data: String,
}

/// Cone diagram translations (beam spread visualization)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramCone {
    pub beam_angle: String,
    pub field_angle: String,
    pub mounting_height: String,
    pub beam_diameter: String,
    pub field_diameter: String,
    pub intensity_50: String,
    pub intensity_10: String,
    pub floor: String,
    pub meter: String,
    pub classification: ConeClassification,
    pub c_plane: String,
    pub all_planes: String,
    pub symmetric_note: String,
    pub illuminance_table: ConeIlluminanceTableLocale,
}

/// Cone illuminance table translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConeIlluminanceTableLocale {
    pub title: String,
    pub height: String,
    pub beam_field_diameter: String,
    pub e_nadir: String,
    pub e_c0: String,
    pub e_c90: String,
    pub no_flux: String,
}

/// Beam classification labels
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConeClassification {
    pub very_narrow_spot: String,
    pub narrow_spot: String,
    pub spot: String,
    pub medium_flood: String,
    pub wide_flood: String,
    pub very_wide_flood: String,
}

/// Greenhouse diagram translations (PPFD at distance)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagramGreenhouse {
    pub max_height: String,
}

/// Spectral diagram translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralLocale {
    pub axis: SpectralAxis,
    pub title: SpectralTitle,
    pub region: SpectralRegion,
    pub warning: SpectralWarning,
    pub units: SpectralUnits,
    pub tm30: Tm30Locale,
    pub metrics: SpectralMetrics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralAxis {
    pub wavelength: String,
    pub relative_power: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralTitle {
    pub spd: String,
    pub cvg: String,
    pub hue: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralRegion {
    pub uv_a: String,
    pub visible: String,
    pub near_ir: String,
    pub blue: String,
    pub green: String,
    pub red: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralWarning {
    pub uv_thermal: String,
    pub uv_exposure: String,
    pub high_thermal: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralUnits {
    pub watts_per_nm: String,
    pub relative: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tm30Locale {
    pub rf: String,
    pub rg: String,
    pub reference: String,
    pub test: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralMetrics {
    pub energy_distribution: String,
    pub uv_percent: String,
    pub visible_percent: String,
    pub ir_percent: String,
    pub r_fr_ratio: String,
}

/// Luminaire information translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuminaireLocale {
    pub info: LuminaireInfo,
    pub physical: LuminairePhysical,
    pub optical: LuminaireOptical,
    pub photometric: LuminairePhotometric,
    pub electrical: LuminaireElectrical,
    pub lamp_set: LampSetLocale,
    pub summary: SummaryLocale,
    pub direct_ratios: DirectRatiosLocale,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuminaireInfo {
    pub manufacturer: String,
    pub catalog_number: String,
    pub description: String,
    pub luminaire_name: String,
    pub luminaire_number: String,
    pub luminaire_type: String,
    pub lamp_type: String,
    pub test_date: String,
    pub report_number: String,
    pub laboratory: String,
    pub identification: String,
    pub type_indicator: String,
    pub type_indicator_1: String,
    pub type_indicator_2: String,
    pub type_indicator_3: String,
    pub symmetry: String,
    pub symmetry_0: String,
    pub symmetry_1: String,
    pub symmetry_2: String,
    pub symmetry_3: String,
    pub symmetry_4: String,
    pub num_c_planes: String,
    pub c_plane_distance: String,
    pub num_g_planes: String,
    pub g_plane_distance: String,
    pub measurement_report: String,
    pub file_name: String,
    pub date_user: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuminairePhysical {
    pub dimensions: String,
    pub dimensions_mm: String,
    pub length: String,
    pub length_diameter: String,
    pub width: String,
    pub width_b: String,
    pub height: String,
    pub height_h: String,
    pub luminous_area: String,
    pub luminous_area_mm: String,
    pub luminous_length: String,
    pub luminous_width: String,
    pub luminous_height_c_planes: String,
    pub mounting: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuminaireOptical {
    pub title: String,
    pub downward_flux_fraction: String,
    pub light_output_ratio: String,
    pub conversion_factor: String,
    pub tilt_angle: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuminairePhotometric {
    pub total_flux: String,
    pub total_lamp_flux: String,
    pub total_wattage: String,
    pub lamp_efficacy: String,
    pub luminaire_efficacy: String,
    pub efficacy: String,
    pub lor: String,
    pub dlor: String,
    pub ulor: String,
    pub cct: String,
    pub cri: String,
    pub beam_angle: String,
    pub beam_angle_50: String,
    pub field_angle: String,
    pub field_angle_10: String,
    pub cie_class: String,
    pub symmetry: String,
    pub max_intensity: String,
    pub spacing_criterion: String,
    pub photometric_code: String,
    pub cutoff_angle: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LuminaireElectrical {
    pub power: String,
    pub voltage: String,
    pub current: String,
    pub power_factor: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LampSetLocale {
    pub title: String,
    pub set_n: String,
    pub num_lamps: String,
    pub luminous_flux: String,
    pub wattage: String,
    pub lamp_type: String,
    pub color_appearance: String,
    pub color_rendering: String,
    pub remove: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryLocale {
    pub title: String,
    pub description: String,
    pub beam_characteristics: String,
    pub zonal_lumens: String,
    pub glare_assessment: String,
    pub luminaire_luminance: String,
    pub room_config: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectRatiosLocale {
    pub description: String,
    pub calculate: String,
}

/// Validation message translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidationLocale {
    pub level: ValidationLevel,
    pub messages: ValidationMessageLocale,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidationLevel {
    pub error: String,
    pub warning: String,
    pub info: String,
}

/// Validation message translations keyed by code (W001–W046, E001–E006).
/// Messages may contain `{0}`, `{1}`, … placeholders for dynamic values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidationMessageLocale {
    pub w001: String,
    pub w002: String,
    pub w003: String,
    pub w004: String,
    pub w005: String,
    pub w006: String,
    pub w007: String,
    pub w008: String,
    pub w009: String,
    pub w010: String,
    pub w011: String,
    pub w012: String,
    pub w013: String,
    pub w014: String,
    pub w015: String,
    pub w016: String,
    pub w017: String,
    pub w018: String,
    pub w019: String,
    pub w020: String,
    pub w021: String,
    pub w022: String,
    pub w023: String,
    pub w024: String,
    pub w025: String,
    pub w026: String,
    pub w027: String,
    pub w028: String,
    pub w029: String,
    pub w030: String,
    pub w031: String,
    pub w032: String,
    pub w033: String,
    pub w034: String,
    pub w035: String,
    pub w036: String,
    pub w037: String,
    pub w038: String,
    pub w039: String,
    pub w040: String,
    pub w041: String,
    pub w042: String,
    pub w043: String,
    pub w044: String,
    pub w045: String,
    pub w046: String,
    pub w047: String,
    pub e001: String,
    pub e002: String,
    pub e003: String,
    pub e004: String,
    pub e005: String,
    pub e006: String,
}

/// UI translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiLocale {
    pub header: UiHeader,
    pub tabs: UiTabs,
    pub subtabs: UiSubtabs,
    pub dropzone: UiDropzone,
    pub diagram: UiDiagram,
    pub intensity: UiIntensity,
    pub validation: UiValidation,
    pub spectral: UiSpectral,
    pub butterfly: UiButterfly,
    pub bevy_scene: UiBevyScene,
    pub bug_rating: UiBugRating,
    pub lcs: UiLcs,
    pub floodlight: UiFloodlight,
    pub data_table: UiDataTable,
    pub validation_panel: UiValidationPanel,
    pub spectral_badges: UiSpectralBadges,
    pub actions: UiActions,
    pub file: UiFile,
    pub theme: UiTheme,
    pub language: UiLanguage,
    pub template: UiTemplate,
    pub messages: UiMessages,
    pub compare: UiCompare,
    #[serde(default)]
    pub about: UiAbout,
    #[serde(default)]
    pub bim: UiBim,
    #[serde(default)]
    pub light_scene: UiLightScene,
    #[serde(default)]
    pub sensor: UiSensor,
    #[serde(default)]
    pub colour_quality: UiColourQuality,
    #[serde(default)]
    pub weighting: UiWeighting,
    #[serde(default)]
    pub weighting_compare: UiWeightingCompare,
    #[serde(default)]
    pub observer: UiObserver,
    #[serde(default)]
    pub digitize: UiDigitize,
    #[serde(default)]
    pub spectrum_attach: UiSpectrumAttach,
    #[serde(default)]
    pub sensor_compare: UiSensorCompare,
    #[serde(default)]
    pub app_bar: UiAppBar,
    #[serde(default)]
    pub globe: UiGlobe,
    #[serde(default)]
    pub pro: UiPro,
    #[serde(default)]
    pub skyglow: UiSkyglow,
    #[serde(default)]
    pub tm25: UiTm25,
    #[serde(default)]
    pub lisp: UiLisp,
    #[serde(default)]
    pub gldf: UiGldf,
    #[serde(default)]
    pub products: UiProducts,
    #[serde(default)]
    pub theme_editor: UiThemeEditor,
    #[serde(default)]
    pub admin: UiAdmin,
}

/// The site settings (`ui.admin`): the editor of `candelabra.config.json`;
/// every missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiAdmin {
    pub title: String,
    pub menu: String,
    pub intro: String,
    pub open: String,
    pub open_hint: String,
    pub opened: String,
    pub open_failed: String,
    pub file_name: String,
    pub file_name_hint: String,
    pub identity: String,
    pub name: String,
    pub logo: String,
    pub home: String,
    pub site: String,
    pub project_suffix: String,
    pub first_visit: String,
    pub start: String,
    pub start_overview: String,
    pub language: String,
    pub as_device: String,
    pub units: String,
    pub theme: String,
    pub light: String,
    pub dark: String,
    pub look: String,
    pub look_own: String,
    pub no_sensor: String,
    pub tools: String,
    pub tools_hint: String,
    pub menus: String,
    pub menu_file: String,
    pub menu_project: String,
    pub menu_theme: String,
    pub menu_admin: String,
    pub page: String,
    pub page_hint: String,
    pub part_header: String,
    pub part_file_line: String,
    pub part_drop_zone: String,
    pub part_tabs: String,
    pub part_sub_tabs: String,
    pub part_back: String,
    pub list: String,
    pub list_hint: String,
    pub first_layout: String,
    pub builtin: String,
    pub overview_parts: String,
    pub op_guide: String,
    pub op_showcase: String,
    pub op_switch: String,
    pub op_diagrams: String,
    pub op_sensors: String,
    pub own: String,
    pub add_layout: String,
    pub new_layout: String,
    pub layout_name: String,
    pub columns: String,
    pub diagrams: String,
    pub order: String,
    pub order_hint: String,
    pub remove: String,
    pub more: String,
    pub report_style: String,
    pub products_url: String,
    pub products_title: String,
    pub products_suggest: String,
    pub looks: String,
    pub look_name: String,
    pub look_file: String,
    pub add_look: String,
    pub file: String,
    pub save: String,
    pub copy: String,
    pub copied: String,
    pub reset: String,
    pub problem: String,
    pub tried: String,
    pub reload_note: String,
    pub same: String,
}

impl Default for UiAdmin {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("⚙ Site settings"),
            menu: s("⚙ Site settings…"),
            intro: s("Makes the site's settings file: what the app is called, which tools and parts of the page are shown, how the overview's list looks. Every change is tried out at once, on this device only; the file is written below, to save and put beside the app."),
            open: s("Open a settings file…"),
            open_hint: s("An existing file to go on with."),
            opened: s("{file} opened."),
            open_failed: s("{file} could not be read: {problem}"),
            file_name: s("File name"),
            file_name_hint: s("The page reads candelabra.config.json. To use another name (e.g. .mysite.json), name it in the page: <meta name=\"candelabra-config\" content=\".mysite.json\">."),
            identity: s("Name and addresses"),
            name: s("Name of the product"),
            logo: s("Logo (address of a picture)"),
            home: s("Where the name leads"),
            site: s("Address of the app (for shared links)"),
            project_suffix: s("Ending of saved project files"),
            first_visit: s("First visit"),
            start: s("First tool"),
            start_overview: s("Overview"),
            language: s("Language"),
            as_device: s("As the device says"),
            units: s("Units"),
            theme: s("Appearance"),
            light: s("Light"),
            dark: s("Dark"),
            look: s("Look"),
            look_own: s("The build's own"),
            no_sensor: s("The designers start without a presence sensor"),
            tools: s("Tools offered"),
            tools_hint: s("A tool switched off is not listed anywhere; a link that names it still opens it."),
            menus: s("Menus and editors"),
            menu_file: s("File menu"),
            menu_project: s("Project menu and project bar"),
            menu_theme: s("Theme editor"),
            menu_admin: s("Site settings (this page)"),
            page: s("The page around the tools"),
            page_hint: s("Parts switched off are not shown. This page always opens by its link, whatever is hidden: {link}"),
            part_header: s("Top panel"),
            part_file_line: s("File line"),
            part_drop_zone: s("Drop box"),
            part_tabs: s("Tool tabs"),
            part_sub_tabs: s("View tabs"),
            part_back: s("Back button"),
            list: s("The overview and its list"),
            list_hint: s("The list of luminaires has layouts to choose from: three built in, and any number of your own with the columns and diagrams you pick."),
            first_layout: s("Layout at the first visit"),
            builtin: s("Built-in layouts offered"),
            overview_parts: s("Parts of the overview"),
            op_guide: s("Guide"),
            op_showcase: s("Tool showcase"),
            op_switch: s("Layout switch"),
            op_diagrams: s("Diagrams under the list"),
            op_sensors: s("Sensors"),
            own: s("Layouts of your own"),
            add_layout: s("+ Layout"),
            new_layout: s("Layout {n}"),
            layout_name: s("Name"),
            columns: s("Columns"),
            diagrams: s("Diagrams"),
            order: s("In this order: {list}"),
            order_hint: s("What is chosen later comes later: switch a column off and on again to move it to the end."),
            remove: s("Remove"),
            more: s("Reports, product database, looks"),
            report_style: s("Report style file"),
            products_url: s("Product database (address)"),
            products_title: s("Its name"),
            products_suggest: s("Suggestion endpoint of the calculation API"),
            looks: s("Looks to choose from"),
            look_name: s("Name"),
            look_file: s("Theme file"),
            add_look: s("+ Look"),
            file: s("The file"),
            save: s("Save {file}"),
            copy: s("Copy"),
            copied: s("Copied"),
            reset: s("Back to the site's own settings"),
            problem: s("Not applied: {problem}"),
            tried: s("Tried out on this device only. For everyone: save the file and put it beside the app."),
            reload_note: s("The name, the logo and the first-visit values show after a reload."),
            same: s("These are the site's own settings."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiHeader {
    pub title: String,
    pub file: String,
    pub new: String,
    pub open: String,
    pub templates: String,
    pub save_ldt: String,
    pub export_ies: String,
    pub atla_xml: String,
    pub atla_json: String,
    pub switch_to_dark: String,
    pub switch_to_light: String,
    #[serde(default)]
    pub skip_link: String,
    #[serde(default)]
    pub rotate_c_planes: String,
    #[serde(default)]
    pub rotate_c_planes_tooltip: String,
    #[serde(default)]
    pub export_svg_prefix: String,
    #[serde(default)]
    pub export_png: String,
    #[serde(default)]
    pub export_jpeg: String,
    #[serde(default)]
    pub export_pdf: String,
    #[serde(default)]
    pub export_pdf_tooltip: String,
    #[serde(default)]
    pub export_typ: String,
    #[serde(default)]
    pub export_typ_tooltip: String,
    #[serde(default)]
    pub generating_pdf: String,
    #[serde(default)]
    pub github: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub switch_to_imperial: String,
    #[serde(default)]
    pub switch_to_metric: String,
    #[serde(default)]
    pub unit_si: String,
    #[serde(default)]
    pub unit_imp: String,
    #[serde(default)]
    pub loading: String,
    /// File menu: sections and export names.
    #[serde(default)]
    pub file_menu: UiFileMenu,
}

/// File menu sections and export names (missing keys fall back to English).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiFileMenu {
    pub section_project: String,
    pub export_project: String,
    pub export_project_tooltip: String,
    pub include_scenes: String,
    pub project_demo_note: String,
    pub section_luminaire: String,
    pub ldt: String,
    pub ies: String,
    pub tm33_xml: String,
    pub tm33_json: String,
    pub tm32_xml: String,
    pub tm32_json: String,
    pub tm33_tooltip: String,
    pub tm32_tooltip: String,
    pub has_photometry: String,
    pub has_spectrum: String,
    pub has_colour: String,
    pub has_bim: String,
    pub has_custom: String,
    pub atla: String,
    pub atla_tooltip: String,
    pub tm27: String,
    pub tm27_hint: String,
    pub tm27_tooltip: String,
    pub section_diagram: String,
}

impl Default for UiFileMenu {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            section_project: s("Project"),
            export_project: s("Project file (.candelabra.json)"),
            export_project_tooltip: s("All files of the project in one file; open it again with File › Open…"),
            include_scenes: s("with the saved Light scenes ({n})"),
            project_demo_note: s("The Demo is built in. Open a file to start your own project."),
            section_luminaire: s("Luminaire"),
            ldt: s("EULUMDAT (.ldt)"),
            ies: s("IES LM-63 (.ies)"),
            tm33_xml: s("IES TM-33-23 (XML)"),
            tm33_json: s("IES TM-33-23 (JSON)"),
            tm32_xml: s("IES TM-33-23 / TM-32-24 (XML)"),
            tm32_json: s("IES TM-33-23 / TM-32-24 (JSON)"),
            tm33_tooltip: s("The IES format for luminaire optical data: photometry, spectrum and colour values in one file (dimensions in metres, intensities in candela)."),
            tm32_tooltip: s("TM-33-23 file that also carries the TM-32-24 BIM parameters of this luminaire (electrical, mechanical, mounting …)."),
            has_photometry: s("photometry"),
            has_spectrum: s("spectrum"),
            has_colour: s("colour values"),
            has_bim: s("TM-32-24 BIM data"),
            has_custom: s("custom data"),
            atla: s("ATLA S001 / UNI 11733"),
            atla_tooltip: s("The same data in the older European layout; most tools that read ATLA also read TM-33-23."),
            tm27: s("IES TM-27 SPDX (.spdx)"),
            tm27_hint: s("spectrum only"),
            tm27_tooltip: s("The luminaire's spectrum alone as an IES TM-27 SPDX document (TM-27-20), for spectral, colour and rendering tools."),
            section_diagram: s("Diagram and report"),
        }
    }
}

fn default_scene_rt() -> String {
    "Light scene".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiTabs {
    // Sub-tabs
    pub general: String,
    pub dimensions: String,
    pub lamp_sets: String,
    pub direct_ratios: String,
    pub intensity: String,
    pub diagram_2d: String,
    pub diagram_3d: String,
    pub heatmap: String,
    pub spectral: String,
    pub greenhouse: String,
    pub bug_rating: String,
    pub lcs: String,
    pub validation: String,
    pub scene_3d: String,
    #[serde(default = "default_scene_rt")]
    pub scene_rt: String,
    pub floodlight_vh: String,
    pub floodlight_isolux: String,
    pub floodlight_isocandela: String,
    // Main tab groups
    pub info: String,
    pub data: String,
    pub diagrams: String,
    pub analysis: String,
    pub floodlight: String,
    // Other
    pub polar: String,
    pub cartesian: String,
    pub cone: String,
    pub export: String,
    pub compare: String,
    #[serde(default)]
    pub bim: String,
    #[serde(default)]
    pub area_designer: String,
    #[serde(default)]
    pub zonal_designer: String,
    #[serde(default)]
    pub beam_angle: String,
    #[serde(default)]
    pub iso_view: String,
    #[serde(default = "default_street_design_tab")]
    pub street_design: String,
}

fn default_street_design_tab() -> String {
    "🛣️ Street Design".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiSubtabs {
    pub spd: String,
    pub tm30_cvg: String,
    pub tm30_hue: String,
    pub metrics: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiDropzone {
    pub text: String,
    pub current_file: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiDiagram {
    pub title_2d: String,
    pub title_3d: String,
    pub title_heatmap: String,
    pub title_spectral: String,
    pub title_greenhouse: String,
    pub title_bug: String,
    pub title_lcs: String,
    pub title_scene: String,
    pub title_floodlight_vh: String,
    pub title_isolux: String,
    pub title_isocandela: String,
    pub polar: String,
    pub cartesian: String,
    pub zoom_hint: String,
    pub rotate_hint: String,
    pub scene_controls: String,
    #[serde(default)]
    pub beam_angle: String,
    #[serde(default)]
    pub beam_angle_tooltip: String,
    #[serde(default)]
    pub title_iso_view: String,
    #[serde(default)]
    pub desc_iso_view: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiIntensity {
    pub title: String,
    pub table_info: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiValidation {
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiSpectral {
    pub subtitle: String,
    pub greenhouse_subtitle: String,
    pub bug_subtitle: String,
    pub lcs_subtitle: String,
    pub direct_spd: String,
    pub sample: String,
    pub load_hint: String,
    pub wavelength_range: String,
    pub peak: String,
    pub energy_distribution: String,
    pub par_distribution: String,
    pub par_total: String,
    pub hort_metrics: String,
    pub far_red: String,
    pub r_fr_hint: String,
    pub warnings: String,
    pub thermal_warning: String,
    pub uv_warning: String,
    pub cvg_legend1: String,
    pub cvg_legend2: String,
    pub hue_table: UiHueTable,
    pub hue_legend: UiHueLegend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiHueTable {
    pub hue: String,
    pub rf: String,
    pub rcs: String,
    pub rhs: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiHueLegend {
    pub rf: String,
    pub rcs: String,
    pub rhs: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiButterfly {
    pub pause: String,
    pub auto: String,
    pub reset: String,
    pub drag_hint: String,
    pub max: String,
    #[serde(default)]
    pub c_plane_selector: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiBevyScene {
    pub title: String,
    pub click_to_load: String,
    pub load_button: String,
    pub loading: String,
    pub downloading: String,
    pub load_failed: String,
    pub try_again: String,
    // Viewer controls
    pub scene_type: String,
    pub scene_room: String,
    pub scene_road: String,
    pub scene_parking: String,
    pub scene_outdoor: String,
    pub room_width: String,
    pub room_length: String,
    pub room_height: String,
    pub mounting_height: String,
    pub pendulum_length: String,
    pub show_luminaire: String,
    pub show_solid: String,
    pub show_shadows: String,
    pub controls_hint: String,
    #[serde(default)]
    pub scene_designer_exterior: String,
    #[serde(default)]
    pub scene_designer_interior: String,
    #[serde(default)]
    pub hide: String,
    #[serde(default)]
    pub road_layout: String,
    #[serde(default)]
    pub lanes: String,
    #[serde(default)]
    pub lane_width: String,
    #[serde(default)]
    pub sidewalk_width: String,
    #[serde(default)]
    pub road_length: String,
    #[serde(default)]
    pub luminaire_settings: String,
    #[serde(default)]
    pub tilt_angle: String,
    #[serde(default)]
    pub pole_spacing: String,
    #[serde(default)]
    pub show_light_cones: String,
    #[serde(default)]
    pub show_cavity_zones: String,
    #[serde(default)]
    pub exterior_hint: String,
    #[serde(default)]
    pub interior_hint: String,
    /// The road scene's width, poles and spacing (`{width}`, `{poles}`,
    /// `{spacing}`).
    #[serde(default)]
    pub road_summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiBugRating {
    pub title: String,
    pub title_detailed: String,
    pub show_details: String,
    pub hide_details: String,
    pub footer_basic: String,
    pub footer_detailed: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiLcs {
    pub footer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiFloodlight {
    pub vh_subtitle: String,
    pub isolux_subtitle: String,
    pub isocandela_subtitle: String,
    pub h_plane: String,
    pub v_plane: String,
    pub log_scale: String,
    pub linear_scale: String,
    pub mounting_height: String,
    pub tilt_angle: String,
    pub area_size: String,
    pub nema_classification: String,
    pub show_contours: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiDataTable {
    pub no_data: String,
    pub copy_to_clipboard: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiValidationPanel {
    pub all_passed: String,
    pub error_count: String,
    #[serde(default)]
    pub schema_validation: String,
    #[serde(default)]
    pub ldt_validation: String,
    #[serde(default)]
    pub valid: String,
    #[serde(default)]
    pub invalid: String,
    #[serde(default)]
    pub missing_fields: String,
    #[serde(default)]
    pub warnings: String,
    #[serde(default)]
    pub see_tm33: String,
    #[serde(default)]
    pub tm33_issues: String,
    #[serde(default)]
    pub tm32_issues: String,
    #[serde(default)]
    pub n_errors: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiSpectralBadges {
    pub ir: String,
    pub uv: String,
    pub ir_high_title: String,
    pub ir_title: String,
    pub uv_high_title: String,
    pub uv_title: String,
    pub rg: String,
    pub duv: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiActions {
    pub load: String,
    pub save: String,
    pub export: String,
    pub import: String,
    pub clear: String,
    pub reset: String,
    pub apply: String,
    pub cancel: String,
    pub close: String,
    pub download: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiFile {
    pub open: String,
    pub save_as: String,
    pub export_ldt: String,
    pub export_ies: String,
    pub export_atla: String,
    pub export_svg: String,
    pub export_pdf: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiTheme {
    pub light: String,
    pub dark: String,
    pub system: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiLanguage {
    pub select: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiTemplate {
    pub select: String,
    pub downlight: String,
    pub projector: String,
    pub linear: String,
    pub fluorescent: String,
    pub road: String,
    pub uplight: String,
    pub atla_fluorescent_xml: String,
    pub atla_fluorescent_json: String,
    pub atla_grow_light_fs: String,
    pub atla_grow_light_rb: String,
    pub halogen: String,
    pub incandescent: String,
    pub heat_lamp: String,
    pub uv_blacklight: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiMessages {
    pub loading: String,
    pub saving: String,
    pub error: String,
    pub success: String,
    pub file_loaded: String,
    pub file_saved: String,
    pub invalid_file: String,
    pub no_file: String,
}

/// Compare panel translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiCompare {
    pub title: String,
    pub drop_hint: String,
    pub browse: String,
    pub or: String,
    pub select_template: String,
    pub file_b: String,
    pub file_b_label: String,
    pub clear: String,
    pub similarity: String,
    pub export_pdf: String,
    pub export_typ: String,
    pub exporting: String,
    pub file_a_c_plane: String,
    pub file_b_c_plane: String,
    pub link_sliders: String,
    pub metric: String,
    pub file_a: String,
    pub delta: String,
    pub percent: String,
    pub empty_title: String,
    pub empty_hint: String,
}

/// Comparison locale (metric names for photometric comparison)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ComparisonLocale {
    pub metrics: ComparisonMetricLocale,
}

/// Comparison metric name translations keyed by metric key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ComparisonMetricLocale {
    pub total_lamp_flux: String,
    pub calculated_flux: String,
    pub lor: String,
    pub dlor: String,
    pub ulor: String,
    pub lamp_efficacy: String,
    pub luminaire_efficacy: String,
    pub total_wattage: String,
    pub beam_angle: String,
    pub field_angle: String,
    pub beam_angle_cie: String,
    pub field_angle_cie: String,
    pub upward_beam_angle: String,
    pub upward_field_angle: String,
    pub max_intensity: String,
    pub min_intensity: String,
    pub avg_intensity: String,
    pub spacing_c0: String,
    pub spacing_c90: String,
    pub zonal_0_30: String,
    pub zonal_30_60: String,
    pub zonal_60_90: String,
    pub zonal_90_120: String,
    pub zonal_120_150: String,
    pub zonal_150_180: String,
    pub cie_n1: String,
    pub cie_n2: String,
    pub cie_n3: String,
    pub cie_n4: String,
    pub cie_n5: String,
    pub bug_b: String,
    pub bug_u: String,
    pub bug_g: String,
    pub length: String,
    pub width: String,
    pub height: String,
}

/// About modal translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct UiAbout {
    pub title: String,
    pub subtitle: String,
    pub desc_parsing: String,
    pub desc_diagrams: String,
    pub desc_platforms: String,
    pub close: String,
}

/// BIM panel translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct UiBim {
    pub title: String,
    pub tooltip: String,
    pub export_csv: String,
    pub export_report: String,
    pub info_text: String,
    pub no_data_title: String,
    pub no_data_text: String,
    pub template_hint: String,
}

/// Shared designer labels
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DesignerLocale {
    pub height: String,
    pub width: String,
    pub length: String,
    pub rotation: String,
    pub tilt: String,
    pub resolution: String,
    pub mounting_height: String,
    pub export_csv: String,
    pub export_pdf: String,
    pub export_svg: String,
    pub exporting_pdf: String,
    pub share_link: String,
    pub copied: String,
    pub save: String,
    pub load: String,
    pub undo: String,
    pub redo: String,
    pub remove: String,
    pub plan_view: String,
    pub room_view: String,
    pub min: String,
    pub avg: String,
    pub max: String,
    pub luminaire: String,
    pub luminaires: String,
}

/// Area lighting designer translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerLocale {
    pub title: String,
    pub layout: AreaDesignerLayout,
    pub arrangement: AreaDesignerArrangement,
    pub params: AreaDesignerParams,
    pub polygon: AreaDesignerPolygon,
    pub pole: AreaDesignerPole,
    pub presets: AreaDesignerPresets,
    pub mixed: AreaDesignerMixed,
    pub optimizer: AreaDesignerOptimizer,
    pub height_compare: AreaDesignerHeightCompare,
    pub combined: String,
    pub wall_mounted_hint: String,
    pub stats: AreaDesignerStats,
    pub export_iso_svg: String,
    pub export_plan_svg: String,
    pub export_room_svg: String,
    pub export_3d_svg: String,
    pub export_optimizer: String,
    /// Moonlight over the area (English when a locale lacks it).
    #[serde(default)]
    pub moon: AreaDesignerMoon,
    /// The OpenStreetMap site map under the plan.
    #[serde(default)]
    pub sitemap: AreaDesignerSiteMap,
    /// The designer's screen of every app (English when a locale lacks it).
    #[serde(default)]
    pub screen: AreaDesignerScreen,
}

/// The Outdoor designer's own lines (the shared screen).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaDesignerScreen {
    pub plan_hint: String,
    pub placement: String,
    pub show_values: String,
    pub single_bay: String,
    pub single_bay_tip: String,
    pub scene_3d: String,
    pub turn_hint: String,
    pub card_footer: String,
    pub passes: String,
    pub polygon_hint: String,
    pub saved: String,
    pub loaded: String,
    pub nothing_saved: String,
    pub add_files: String,
    pub read_error: String,
    pub apply_hint: String,
    pub compare_hint: String,
    pub run_first: String,
    pub none_found: String,
}

impl Default for AreaDesignerScreen {
    fn default() -> Self {
        let s = |t: &str| t.to_string();
        Self {
            plan_hint: s("Tap a pole to select it, drag it to move it."),
            placement: s("{poles} poles × {per} luminaires per pole = {total} luminaires"),
            show_values: s("Show values"),
            single_bay: s("Single bay"),
            single_bay_tip: s("One repeating cell with its neighbours' light: for judging a regular spacing (the pattern is taken to repeat without end)."),
            scene_3d: s("3D scene"),
            turn_hint: s("Drag to turn the view."),
            card_footer: s("Spacing {s} · {n} poles"),
            passes: s("Passes"),
            polygon_hint: s("Tap the corners of the area; tap the first corner again or double-tap to close it."),
            saved: s("Saved on this device."),
            loaded: s("The saved design is back."),
            nothing_saved: s("Nothing saved on this device yet."),
            add_files: s("Add luminaire files…"),
            read_error: s("{name} could not be read: {error}"),
            apply_hint: s("Pick a row to lay out the poles at its height and spacing."),
            compare_hint: s("Tick heights to draw their contours over the illuminance."),
            run_first: s("Run the optimizer first."),
            none_found: s("No height and spacing reaches the target."),
        }
    }
}

/// The site map (OpenStreetMap) in the Outdoor designer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaDesignerSiteMap {
    pub title: String,
    pub show: String,
    pub desc: String,
    pub pick: String,
    pub site: String,
    pub lat: String,
    pub lon: String,
    pub opacity: String,
    pub move_map: String,
    pub move_hint: String,
    pub done: String,
    pub no_site: String,
    pub style: String,
}

impl Default for AreaDesignerSiteMap {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("🗺 Site map"),
            show: s("Show the OpenStreetMap map under the plan"),
            desc: s("Find the site on the globe (zoom in until streets and buildings show, then “Use this place”), draw the area on the map and place the poles. North is up; the site is the middle of the area."),
            pick: s("🌍 Find the site on the globe"),
            site: s("Site: {place}"),
            lat: s("Latitude"),
            lon: s("Longitude"),
            opacity: s("Map opacity"),
            move_map: s("✋ Move the map"),
            move_hint: s("Drag on the plan to move the map under the area."),
            done: s("Done"),
            no_site: s("No site yet: find it on the globe or enter its coordinates."),
            style: s("Map style"),
        }
    }
}

/// Moonlight in the Outdoor designer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaDesignerMoon {
    pub desc: String,
    pub with_moon: String,
    pub dim: String,
    pub dim_none: String,
    pub alone: String,
    pub not_needed: String,
}

impl Default for AreaDesignerMoon {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            desc: s("Natural light on open ground under a clear sky at the chosen date and time (the sun by day, the twilight sky at dusk, the moon at night), the same everywhere. The illuminance results stay the luminaires' own (codes do not count natural light); it is shown next to them."),
            with_moon: s("With the natural light then (+{lx} lx)"),
            dim: s("To keep the {target} lx minimum (optimizer target), the luminaires could run at {pct} % tonight."),
            dim_none: s("The luminaires alone stay below the {target} lx minimum; the natural light adds {lx} lx."),
            alone: s("The natural light alone gives {pct} % of the {target} lx minimum."),
            not_needed: s("The luminaires are not needed then: the natural light alone gives {lx} lx (minimum {target} lx)."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerLayout {
    pub label: String,
    pub single: String,
    pub pair: String,
    pub row_of_3: String,
    pub grid_2x2: String,
    pub grid_2x3: String,
    pub grid_3x3: String,
    pub perimeter: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerArrangement {
    pub label: String,
    pub single: String,
    pub back_to_back: String,
    pub twin_arm: String,
    pub quad: String,
    pub wall_mounted: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerParams {
    pub arm: String,
    pub droop: String,
    pub area_w: String,
    pub area_d: String,
    pub proration: String,
    pub poles: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerPolygon {
    pub cancel: String,
    pub clear: String,
    pub draw: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerPole {
    pub selected: String,
    pub pole_n: String,
    pub x: String,
    pub y: String,
    pub reset_overrides: String,
    pub click_to_select: String,
    pub ldt: String,
    pub primary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerPresets {
    pub title: String,
    pub top_left: String,
    pub top: String,
    pub top_right: String,
    pub left: String,
    pub center: String,
    pub right: String,
    pub bottom_left: String,
    pub bottom: String,
    pub bottom_right: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerMixed {
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerOptimizer {
    pub title: String,
    pub target: String,
    pub uniformity: String,
    pub heights: String,
    pub step: String,
    pub running: String,
    pub optimize: String,
    pub ht: String,
    pub spc: String,
    pub poles_col: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerHeightCompare {
    pub title: String,
    pub run_hint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AreaDesignerStats {
    pub u0: String,
    pub ud: String,
    pub avg_min: String,
}

/// Zonal cavity designer translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ZonalDesignerLocale {
    pub title: String,
    pub room: String,
    pub workplane: String,
    pub suspension: String,
    pub mode: ZonalDesignerMode,
    pub target: String,
    pub count: String,
    pub lpd: String,
    pub reflectances: ZonalDesignerReflectances,
    pub llf: ZonalDesignerLlf,
    pub views: ZonalDesignerViews,
    pub camera: String,
    pub info: ZonalDesignerInfo,
    pub results: ZonalDesignerResults,
    pub heatmap_title: String,
    pub computing_heatmap: String,
    pub cavity_section: String,
    pub cu_table_title: String,
    pub export_pdf: String,
    pub room_view_3d: String,
    pub room_view_hint: String,
    pub export_3d_svg: String,
    pub cavity_lines: String,
    pub light_cones: String,
    pub options_3d: String,
    #[serde(default)]
    pub sensors: ZonalSensors,
    #[serde(default)]
    pub emergency: ZonalEmergency,
    #[serde(default)]
    pub ifc: ZonalIfc,
    #[serde(default)]
    pub floor: ZonalFloor,
    #[serde(default)]
    pub weighting: ZonalWeighting,
}

/// Interior designer: a spectral weighting at the workplane, as an
/// estimate (opened from the spectral weighting). Missing keys fall back
/// to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZonalWeighting {
    pub open: String,
    pub title: String,
    pub quantity: String,
    pub weighted: String,
    pub weighted_photons: String,
    pub edi: String,
    pub per_lux: String,
    pub direct: String,
    pub with_reflections: String,
    pub at: String,
    pub note: String,
    pub remove: String,
}

impl Default for ZonalWeighting {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            open: s("🚪 At the workplane of a room…"),
            title: s("{curve} at the workplane (estimate)"),
            quantity: s("Quantity"),
            weighted: s("Weighted irradiance (curve peak = 1)"),
            weighted_photons: s("Weighted photon irradiance (curve peak = 1)"),
            edi: s("Equivalent daylight (D65) illuminance ({der} × illuminance)"),
            per_lux: s("Per lux"),
            direct: s("Direct light"),
            with_reflections: s("With room reflections"),
            at: s("Average on the workplane, maintained: {direct} lx of direct light, {total} lx with room reflections."),
            note: s("Estimate: the luminaire's spectrum times the calculated illuminance. Electric light only, without daylight; the same spectrum in every direction; the value with reflections assumes the room reflects every wavelength alike. Not a measurement."),
            remove: s("Remove from the design"),
        }
    }
}

/// Emergency lighting (EN 1838) in the designers. Missing keys fall back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZonalEmergency {
    pub title: String,
    pub intro: String,
    pub enable: String,
    pub luminaire: String,
    pub lum_demo_route: String,
    pub lum_demo_open: String,
    pub lum_loaded: String,
    pub lum_room: String,
    pub flux: String,
    pub flux_auto: String,
    pub pct: String,
    pub height: String,
    pub mf: String,
    pub spacing_note: String,
    pub routes: String,
    pub draw_route: String,
    pub route_hint: String,
    pub finish: String,
    pub cancel: String,
    pub width: String,
    pub route_item: String,
    pub remove: String,
    pub open_area: String,
    pub open_area_hint: String,
    pub points: String,
    pub place: String,
    pub point_hint: String,
    pub done: String,
    pub kind_fire: String,
    pub kind_first_aid: String,
    pub kind_call: String,
    pub kind_sign: String,
    pub kind_exit: String,
    pub point_item: String,
    pub results_title: String,
    pub pass: String,
    pub fail: String,
    pub count: String,
    pub col_what: String,
    pub col_value: String,
    pub col_required: String,
    pub route_centre: String,
    pub route_band: String,
    pub route_ratio: String,
    pub point_vertical: String,
    pub glare: String,
    pub ra: String,
    pub ra_unknown: String,
    pub nothing: String,
    pub method: String,
    pub move_label: String,
    pub standard: String,
    pub place_corridor: String,
    pub place_stairs: String,
    pub place_crowded: String,
    pub place_other: String,
    pub room_place: String,
    pub no_requirement: String,
    pub view_normal: String,
    pub view_emergency: String,
    pub floor_legend: String,
    pub lum_off: String,
    pub band_half: String,
    pub band_full: String,
    pub band_pct: String,
    pub route_name: String,
    pub route_band_min: String,
    pub route_avg: String,
    pub route_ratio_band: String,
    pub route_width: String,
    pub route_width_req: String,
    pub room_place_name: String,
    pub open_name: String,
    pub room_name: String,
    pub area_min_of: String,
    pub area_avg_of: String,
    pub area_ratio_of: String,
    pub end_avg: String,
    pub end_min: String,
    pub not_required_above: String,
    pub end_output: String,
    pub end_output_hint: String,
    pub room_floor_hint: String,
    pub report_pdf: String,
    pub point_horizontal: String,
    pub exit_floor: String,
    pub lum_flux_min: String,
    pub count_of: String,
    pub route_gap: String,
    pub area_flux: String,
    pub area_spacing: String,
    pub for_information: String,
    pub kind_door_release: String,
    pub kind_escape_plan: String,
    pub kind_evac_aid: String,
    pub group_europe: String,
    pub group_americas: String,
    pub group_asia: String,
    /// Profile names and notes by profile id ([`EmergencyStandardText`]);
    /// ids missing in a locale fall back to English.
    pub standards: std::collections::BTreeMap<String, EmergencyStandardText>,
}

/// Name and note of one emergency-lighting standard in the picker.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EmergencyStandardText {
    /// Shown in the picker, e.g. "EN 1838 (Europe)".
    pub label: String,
    /// One paragraph under the picker: what it checks.
    pub note: String,
    /// The standard's own words for kinds of place, by place key
    /// (`corridor`, `stairs`, `crowded`, `other`); missing = the general
    /// labels.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub places: std::collections::BTreeMap<String, String>,
}

impl ZonalEmergency {
    /// Name of a standard in the picker (English when this locale lacks it).
    pub fn std_label(&self, id: &str) -> String {
        self.std_text(id).label
    }

    /// Note of a standard (English when this locale lacks it).
    pub fn std_note(&self, id: &str) -> String {
        self.std_text(id).note
    }

    /// A standard's own word for a kind of place (English when this
    /// locale lacks it; `None` = use the general label).
    pub fn std_place(&self, id: &str, place: &str) -> Option<String> {
        self.standards
            .get(id)
            .and_then(|t| t.places.get(place).cloned())
            .or_else(|| {
                default_emergency_standards()
                    .remove(id)
                    .and_then(|t| t.places.get(place).cloned())
            })
    }

    fn std_text(&self, id: &str) -> EmergencyStandardText {
        let own = self.standards.get(id).cloned().unwrap_or_default();
        let en = default_emergency_standards().remove(id).unwrap_or_default();
        EmergencyStandardText {
            label: if own.label.is_empty() {
                en.label
            } else {
                own.label
            },
            note: if own.note.is_empty() {
                en.note
            } else {
                own.note
            },
            places: if own.places.is_empty() {
                en.places
            } else {
                own.places
            },
        }
    }
}

/// English names and notes of the emergency-lighting standards.
fn default_emergency_standards() -> std::collections::BTreeMap<String, EmergencyStandardText> {
    let t = |label: &str, note: &str, places: &[(&str, &str)]| EmergencyStandardText {
        label: label.into(),
        note: note.into(),
        places: places
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    };
    [
        ("en1838", t("EN 1838:2013 (Europe)", "Escape routes up to 2 m wide: at least 1 lx on the centre line and 0.5 lx over the central half, Emax / Emin ≤ 40. Open areas over 60 m²: 0.5 lx without a 0.5 m border, ≤ 40. 5 lx vertical at fire equipment, first aid and call points; glare limits; Ra ≥ 40. Valid until 18 June 2027.", &[])),
        ("en1838-2024", t("EN 1838:2024 (Europe)", "Escape routes: at least 1 lx over the width less a strip of min(W / 4, 0.5 m) along each side (up to 2 m: the central half), Emax / Emin ≤ 40, at least two luminaires per route and open area. Open areas over 60 m² as before; 5 lx vertical also at door releases, escape plans and evacuation aids; glare limits; Ra ≥ 40.", &[])),
        ("bs5266", t("BS 5266-1:2025 (United Kingdom)", "The values of BS EN 1838:2024 (1 lx over the route less the edge strips, open areas 0.5 lx, 5 lx at equipment). Duration 3 h for sleeping accommodation, entertainment venues, phased evacuation or early re-occupation; 1 h only with immediate evacuation.", &[])),
        ("cte-sua4", t("CTE DB SUA 4 / REBT (Spain)", "Escape routes up to 2 m: 1 lx on the axis, 0.5 lx over the central half, Emax / Emin ≤ 40. Safety equipment and distribution boards: 5 lx horizontal. Anti-panic (REBT ITC-BT-28): 0.5 lx in the whole space up to 1 m, any size, no border. Zero reflectance, Ra ≥ 40, 1 h.", &[])),
        ("fr-erp", t("ERP, arrêté du 25 juin 1980 (France)", "No lux values: evacuation luminaires at most 15 m apart along circulation routes, 45 lm or more each, two or more on routes over 15 m; ambient lighting in rooms for 100 people or more: 5 lm per m², neighbours at most 4 mounting heights apart, two or more per room. Illuminance is shown for information.", &[])),
        ("sp52", t("SP 52.13330.2016 (Russia)", "Escape routes up to 2 m: 1 lx on the axis, 0.5 lx over half the width, Emin / Emax ≥ 1 : 40. 5 lx on the floor in front of every exit and at equipment and evacuation plans. Anti-panic over 60 m² (and 30 people or more): 0.5 lx without a 0.5 m border. Glare limits, Ra ≥ 40; 100 % within 10 s, 1 h.", &[])),
        ("nfpa101", t("NFPA 101 / IBC (United States)", "Along the path of egress at floor level: average at least 1 fc (10.8 lx), at any point at least 0.1 fc (1.1 lx), max / min ≤ 40, over the route width and the room's floor. After 1.5 h the values may fall to 6.5 lx average and 0.65 lx minimum: enter the output then. Externally lit exit signs 5 fc (54 lx).", &[])),
        ("nbcc", t("NBC Canada 2020", "At floor or tread level: an average of at least 10 lx and a minimum of 1 lx over exits, public corridors, principal routes and the listed rooms; no uniformity ratio. Duration 30 min, 1 h (care, treatment, detention) or 2 h (high buildings).", &[])),
        ("nbr10898", t("ABNT NBR 10898 (Brazil)", "Horizontal on the floor: at least 3 lx on flat areas, 5 lx where the level changes (stairs, ramps, obstacles), max / min ≤ 20 along the route. Duration at least 1 h.", &[("corridor", "Flat area (corridor, hall, refuge)"), ("crowded", "Flat area (room)"), ("stairs", "Level change (stairs, ramp, obstacle)")])),
        ("gb55037", t("GB 55037-2022 (China)", "Minimum horizontal illuminance on the floor by place (GB 55037-2022 §10.1.10): stairs, front rooms and refuge spaces 10 lx, evacuation corridors and crowded places 3 lx, other places 1 lx; routes over the central half of their width, rooms over the whole floor, no uniformity ratio. Durations and switch-over times (GB 51309-2018) are not calculated.", &[])),
        ("jp-bsl", t("Building Standard Law (Japan)", "Direct light only: at least 2 lx on the floor at every point of the room and its escape corridors and stairs, corners included (fluorescent and LED sources; 1 lx for incandescent lamps). 30 min.", &[])),
        ("nbc-in", t("NBC India 2016", "Escape routes up to 2 m: at least 10 lx on the centre line and 5 lx over half the width, no uniformity ratio; rooms checked at 5 lx. Duration 1.5 h, on within 5 s.", &[])),
        ("as2293", t("AS/NZS 2293.1:2018 (Australia)", "Escape routes: at least 0.2 lx and an average of 0.5 lx on the floor, stairs 1 lx; measured away from the walls. From public summaries of the 2018 edition (the 2026 edition is not yet checked). 90 min in service.", &[])),
        ("nz-f6", t("NZBC F6/AS1 (New Zealand)", "Direct illuminance on the floor: 1 lx in exitways and at changes of level, 0.2 lx everywhere else; points within 0.5 m of walls left out. 90 min.", &[("corridor", "Exitway"), ("stairs", "Change of level"), ("other", "Elsewhere on the escape route")])),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

impl Default for ZonalEmergency {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("Emergency lighting"),
            intro: s("Escape routes, open areas and safety equipment, lit by the emergency luminaires alone: direct light, emergency flux, maintenance factor."),
            enable: s("Plan emergency lighting"),
            luminaire: s("Emergency luminaire"),
            lum_demo_route: s("Demo: escape-route optic (180 lm)"),
            lum_demo_open: s("Demo: anti-panic optic (220 lm)"),
            lum_loaded: s("Loaded luminaire: {name}"),
            lum_room: s("The room's luminaires in emergency mode"),
            flux: s("Emergency flux (lm)"),
            flux_auto: s("from the file: {lm} lm"),
            pct: s("Emergency flux (% of normal)"),
            height: s("Mounting height (m)"),
            mf: s("Maintenance factor"),
            spacing_note: s("At {h} m: escape route every {r} m, open area grid {g} m (from the luminaire's photometry)."),
            routes: s("Escape routes"),
            draw_route: s("✏️ Draw an escape route"),
            route_hint: s("Click the points of the route's centre line; double-click or “Finish” ends it."),
            finish: s("Finish"),
            cancel: s("Cancel"),
            width: s("Width (m)"),
            route_item: s("Route {n}: {len} m, {w} m wide"),
            remove: s("Remove"),
            open_area: s("Room as open (anti-panic) area"),
            open_area_hint: s("Required above {limit} m²; the room has {a} m²."),
            points: s("Points of emphasis"),
            place: s("Place on the plan:"),
            point_hint: s("Click on the plan next to the wall the equipment is on (it faces into the room)."),
            done: s("Done"),
            kind_fire: s("Fire equipment"),
            kind_first_aid: s("First aid"),
            kind_call: s("Call point"),
            kind_sign: s("Externally lit sign"),
            kind_exit: s("Exit"),
            point_item: s("{kind} at ({x}, {y})"),
            results_title: s("Emergency lighting"),
            pass: s("✓ All requirements met"),
            fail: s("✗ Not all requirements met"),
            count: s("{n} emergency luminaires, {lm} lm each, at {h} m"),
            col_what: s("Check"),
            col_value: s("Value"),
            col_required: s("Required"),
            route_centre: s("{name}: centre line min"),
            route_band: s("{name}: central band min"),
            route_ratio: s("{name}: Emax / Emin"),
            point_vertical: s("{kind}: vertical"),
            glare: s("Glare 60°–90° (highest)"),
            ra: s("Colour rendering Ra"),
            ra_unknown: s("unknown"),
            nothing: s("Draw an escape route, keep the room as open area, or place safety equipment to check it."),
            method: s("Direct light only, maintenance factor {mf}; response times and the rated duration are not calculated."),
            move_label: s("Emergency luminaires"),
            standard: s("Standard"),
            place_corridor: s("Evacuation corridor"),
            place_stairs: s("Stairs, front room, refuge"),
            place_crowded: s("Crowded place"),
            place_other: s("Other place"),
            room_place: s("The room is"),
            no_requirement: s("no requirement"),
            view_normal: s("💡 Normal lighting"),
            view_emergency: s("🚨 Emergency mode"),
            floor_legend: s("Floor in emergency mode: direct light of the emergency luminaires, maintenance factor {mf}; min {min} lx, max {max} lx."),
            lum_off: s("○ normal luminaires, off"),
            band_half: s("central half"),
            band_full: s("full width"),
            band_pct: s("central {pct} %"),
            route_name: s("Route {n}"),
            route_band_min: s("{name}: floor min ({band})"),
            route_avg: s("{name}: average ({band})"),
            route_ratio_band: s("{name}: Emax / Emin ({band})"),
            route_width: s("{name}: width"),
            route_width_req: s("≤ {w} m: split into strips or check as an open area"),
            room_place_name: s("Room ({place})"),
            open_name: s("Open area"),
            room_name: s("Room"),
            area_min_of: s("{name}: floor min"),
            area_avg_of: s("{name}: average"),
            area_ratio_of: s("{name}: Emax / Emin"),
            end_avg: s("{name}: average after {h} h ({pct} % output)"),
            end_min: s("{name}: min after {h} h ({pct} % output)"),
            not_required_above: s("not required (≤ {a} m²)"),
            end_output: s("Output at the end of the duration (%)"),
            end_output_hint: s("{std} allows lower values after {h} h: average {avg} lx, minimum {min} lx. Enter the output the luminaires still give then; constant-output LED emergency luminaires keep 100 %."),
            room_floor_hint: s("Checked over the whole floor; the room has {a} m²."),
            report_pdf: s("🚨 Emergency lighting report (PDF) · {std}"),
            point_horizontal: s("{kind}: horizontal"),
            exit_floor: s("{name}: floor 0.5 m in front"),
            lum_flux_min: s("Emergency flux per luminaire (lowest)"),
            count_of: s("{name}: luminaires"),
            route_gap: s("{name}: largest gap between luminaires"),
            area_flux: s("{name}: luminaire flux per m²"),
            area_spacing: s("{name}: nearest luminaire ÷ mounting height"),
            for_information: s("for information"),
            kind_door_release: s("Door release"),
            kind_escape_plan: s("Escape plan"),
            kind_evac_aid: s("Evacuation aid"),
            group_europe: s("Europe"),
            group_americas: s("Americas"),
            group_asia: s("Asia and Pacific"),
            standards: default_emergency_standards(),
        }
    }
}

/// Interior designer: a room from an IFC building model. Missing keys
/// fall back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZonalIfc {
    pub title: String,
    pub intro: String,
    pub open: String,
    pub reading: String,
    pub failed: String,
    pub summary: String,
    pub storey: String,
    pub room: String,
    pub room_info: String,
    pub in_room: String,
    pub use_luminaires: String,
    pub use_photometry: String,
    pub use_exits: String,
    pub apply: String,
    pub applied: String,
    pub fixed_note: String,
    pub back_to_grid: String,
    pub no_photometry: String,
    pub notes: String,
    pub export_ifc: String,
    pub export_ifc_tip: String,
}

impl Default for ZonalIfc {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("🏢 Room from an IFC model"),
            intro: s("Open a building model (IFC2x3, IFC4) and take a room from it: outline, height, the luminaires in it and the exits. The file is read on your device; nothing is uploaded."),
            open: s("Open IFC file…"),
            reading: s("Reading {name}…"),
            failed: s("Could not read this IFC file: {error}"),
            summary: s("{rooms} rooms on {storeys} storeys · {luminaires} luminaires · {doors} doors · {windows} windows"),
            storey: s("Storey"),
            room: s("Room"),
            room_info: s("{area} m² · {height} m high"),
            in_room: s("In this room: {luminaires} luminaires ({with} with photometry) · {doors} doors ({exits} exits) · {windows} windows"),
            use_luminaires: s("Luminaire positions from the model ({n})"),
            use_photometry: s("Open their photometry: {name}"),
            use_exits: s("Exits as emergency points ({n})"),
            apply: s("Use this room"),
            applied: s("Room from the model: {name}"),
            fixed_note: s("{n} luminaires placed as in the IFC model."),
            back_to_grid: s("Use the calculated layout instead"),
            no_photometry: s("The luminaires here carry no photometry; the loaded luminaire is used."),
            notes: s("Notes"),
            export_ifc: s("🏢 IFC model (.ifc)"),
            export_ifc_tip: s("The room as an IFC4 model: outline, walls, luminaires with their photometry (emergency luminaires too) and the exits, for BIM tools, bimifc.de and the import here."),
        }
    }
}

/// A whole floor in the Interior designer: plan import, rooms, table.
/// Missing keys fall back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZonalFloor {
    pub mode_room: String,
    pub mode_floor: String,
    pub intro: String,
    pub floor_label: String,
    pub new_floor: String,
    pub default_name: String,
    pub open_plan: String,
    pub reading: String,
    pub failed: String,
    pub page: String,
    pub plan_info: String,
    pub picture_info: String,
    pub scale: String,
    pub scale_units: String,
    pub scale_note: String,
    pub scale_assumed: String,
    pub scale_unknown: String,
    pub scale_set: String,
    pub set_scale: String,
    pub set_scale_hint: String,
    pub distance_m: String,
    pub apply: String,
    pub cancel: String,
    pub align: String,
    pub aligned: String,
    pub opacity: String,
    pub layers: String,
    pub close_gaps: String,
    pub find_rooms: String,
    pub found: String,
    pub none_found: String,
    pub pick_room: String,
    pub pick_hint: String,
    pub draw_room: String,
    pub draw_hint: String,
    pub room_open: String,
    pub room_small: String,
    pub on_wall: String,
    pub outside: String,
    pub clear_rooms: String,
    pub clear_confirm: String,
    pub remove_plan: String,
    pub remove_plan_confirm: String,
    pub col_room: String,
    pub col_type: String,
    pub col_area: String,
    pub col_height: String,
    pub col_luminaire: String,
    pub col_count: String,
    pub col_em: String,
    pub col_u0: String,
    pub col_power: String,
    pub col_lpd: String,
    pub loaded_luminaire: String,
    pub design_room: String,
    pub remove_room: String,
    pub totals: String,
    pub back_to_floor: String,
    pub designing: String,
    pub area_mismatch: String,
    pub storey: String,
    pub take_storey: String,
    pub pdf: String,
    pub report_title: String,
    pub report_rooms: String,
    pub report_totals: String,
    pub unnamed: String,
    pub no_rooms: String,
    pub zoom_hint: String,
    pub em_title: String,
    pub em_intro: String,
    pub em_start: String,
    pub em_summary: String,
    pub em_none: String,
    pub em_all_pass: String,
    pub em_not_met: String,
    pub em_computing: String,
    pub d3_title: String,
    pub d3_note: String,
    pub d3_height: String,
    pub d3_light_scene: String,
    pub d3_ifc: String,
    pub d3_glb: String,
    pub d3_obj: String,
    pub rd_read: String,
    pub rd_title: String,
    pub rd_loading: String,
    pub rd_reading: String,
    pub rd_done: String,
    pub rd_dims: String,
    pub rd_no_dims: String,
    pub rd_hint: String,
    pub scale_dims: String,
    pub scale_stretch: String,
    /// The scale from the stated areas of the room stamps (`{n}`).
    pub scale_stamps: String,
    /// An option of the PDF page choice (`{n}` of `{of}`).
    pub page_of: String,
    pub room_hatched: String,
    pub fx_bathtub: String,
    pub fx_shower: String,
    pub fx_toilet: String,
    pub fx_washbasin: String,
    pub fx_hob: String,
    pub fx_sink: String,
    pub fx_worktop: String,
    pub fx_appliance: String,
    pub fx_title: String,
}

impl Default for ZonalFloor {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            mode_room: s("🚪 One room"),
            mode_floor: s("🏢 Whole floor"),
            intro: s("Open a floor plan (DXF, PDF, SVG, a picture or scan of a plan, or an IFC model), check its scale, find the rooms and design each one. Plans are read on your device; nothing is uploaded."),
            floor_label: s("Floor"),
            new_floor: s("+ New floor"),
            default_name: s("Floor {n}"),
            open_plan: s("📂 Open a floor plan…"),
            reading: s("Reading {name}…"),
            failed: s("Could not read this plan: {error}"),
            page: s("Page"),
            plan_info: s("{lines} lines · {texts} texts · {layers} layers"),
            picture_info: s("A picture: its dark lines are taken as walls."),
            scale: s("Scale"),
            scale_units: s("from the file: 1 unit = 1 {unit}"),
            scale_note: s("from the note 1:{n} on the plan"),
            scale_assumed: s("assumed: 1 unit = 1 {unit} (the file names no units)"),
            scale_unknown: s("not known: set it with two points of known distance"),
            scale_set: s("set by two points"),
            set_scale: s("📏 Set the scale"),
            set_scale_hint: s("Click two points whose distance you know (a dimension line, a door width, a wall)."),
            distance_m: s("Distance (m)"),
            apply: s("Apply"),
            cancel: s("Cancel"),
            align: s("⟲ Align to the walls"),
            aligned: s("Turned by {deg}°"),
            opacity: s("Plan"),
            layers: s("Layers ({shown} of {n} shown)"),
            close_gaps: s("Close openings up to (m)"),
            find_rooms: s("🔍 Find all rooms"),
            found: s("{n} rooms found"),
            none_found: s("No closed rooms found: show the wall layers, check the scale, or draw the rooms."),
            pick_room: s("➕ Pick a room"),
            pick_hint: s("Click inside a room on the plan."),
            draw_room: s("✏️ Draw a room"),
            draw_hint: s("Click the corners; click the first corner again to close the room."),
            room_open: s("This space is not closed (it reaches the outside): show the wall layers, raise “Close openings”, or draw the room."),
            room_small: s("Too small for a room."),
            on_wall: s("That is a wall: click inside the room."),
            outside: s("That is off the plan."),
            clear_rooms: s("Remove all rooms"),
            clear_confirm: s("Click again to remove all rooms"),
            remove_plan: s("🗑 Discard the plan"),
            remove_plan_confirm: s("Click again to discard the plan and everything found on it"),
            col_room: s("Room"),
            col_type: s("Type"),
            col_area: s("m²"),
            col_height: s("Height (m)"),
            col_luminaire: s("Luminaire"),
            col_count: s("Count"),
            col_em: s("Eₘ / target (lx)"),
            col_u0: s("U₀"),
            col_power: s("W"),
            col_lpd: s("W/m²"),
            loaded_luminaire: s("Loaded luminaire"),
            design_room: s("✎ Design"),
            remove_room: s("Remove"),
            totals: s("Whole floor"),
            back_to_floor: s("‹ Floor “{name}”"),
            designing: s("Room “{room}” of the floor. Changes go into the floor."),
            area_mismatch: s("{pct} % against the area written in the room: check the scale"),
            storey: s("Storey"),
            take_storey: s("Take the whole storey ({n} rooms)"),
            pdf: s("📄 Floor report (PDF)"),
            report_title: s("Floor: {name}"),
            report_rooms: s("Rooms"),
            report_totals: s("{rooms} rooms · {area} m² · {count} luminaires · {watts} W · {lpd} W/m²"),
            unnamed: s("Room {n}"),
            no_rooms: s("No rooms yet: open a plan and find them, or draw them."),
            zoom_hint: s("Wheel: zoom · drag: move the plan · click a room: select it"),
            em_title: s("🚨 Escape routes (emergency lighting)"),
            em_intro: s("Draw the escape routes through the floor and place the exits and equipment. The emergency luminaires are placed along the routes, over the open areas and at the equipment, and checked over all rooms. Walls stop light; a door is cut where a route crosses a wall."),
            em_start: s("Plan the emergency lighting of this floor"),
            em_summary: s("{n} emergency luminaires · {doors} doors on the routes"),
            em_none: s("No escape route yet: draw one through the floor."),
            em_all_pass: s("✓ All requirements met"),
            em_not_met: s("✗ {n} requirements not met"),
            em_computing: s("Placing and checking…"),
            d3_title: s("🧊 The floor in 3D"),
            d3_note: s("All walls at one storey height, doors where the escape routes cross walls (and the model's own doors), every luminaire in place, normal and emergency."),
            d3_height: s("Storey height (m)"),
            d3_light_scene: s("🎬 Open in the Light scene"),
            d3_ifc: s("🏢 IFC model (.ifc)"),
            d3_glb: s("🧊 glTF (.glb)"),
            d3_obj: s("📦 OBJ (.zip)"),
            rd_read: s("📖 Read texts (names, dimensions)"),
            rd_title: s("Text recognition (PaddleOCR neural network, runs on your device, nothing is uploaded) reads the room names and the written dimensions."),
            rd_loading: s("Loading the text recognition…"),
            rd_reading: s("Reading the plan's texts…"),
            rd_done: s("✓ {n} texts read in {s} s"),
            rd_dims: s("{n} dimensions: {list}"),
            rd_no_dims: s("No dimensions found: set the scale by two points."),
            rd_hint: s("A picture does not say its scale: read its texts (room names and written dimensions) or set the scale by two points."),
            scale_dims: s("from {n} dimensions ({list})"),
            scale_stamps: s("from the stated areas of {n} room stamps (check it with two points)"),
            page_of: s("{n} of {of}"),
            scale_stretch: s("not to scale, sized by {n} dimensions ({list}): across {x} cm, down {y} cm per unit"),
            room_hatched: s("This area is hatched (ground, not dug out, or not part of the building): no room. Draw it if it is one."),
            fx_bathtub: s("Bathtub"),
            fx_shower: s("Shower"),
            fx_toilet: s("Toilet"),
            fx_washbasin: s("Washbasin"),
            fx_hob: s("Hob"),
            fx_sink: s("Kitchen sink"),
            fx_worktop: s("Worktop"),
            fx_appliance: s("Appliance (fridge, dishwasher)"),
            fx_title: s("In the room, recognised by shape and size (rules, part of the room's area): {list}"),
        }
    }
}

/// Presence sensors in the interior designer: coverage on the plan and the
/// EN 15193-1 energy estimate. Missing keys fall back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZonalSensors {
    pub title: String,
    pub intro: String,
    pub sensor: String,
    pub none: String,
    pub load_demo: String,
    pub no_files: String,
    pub placement: String,
    pub place_auto: String,
    pub place_grid: String,
    pub place_luminaires: String,
    pub along_length: String,
    pub along_width: String,
    pub plan_for: String,
    pub show_all: String,
    pub orientation: String,
    pub margin: String,
    pub mounting: String,
    pub auto_result: String,
    pub auto_failed: String,
    pub col_motion: String,
    pub col_plane: String,
    pub col_covered: String,
    pub col_overlap: String,
    pub col_diameter: String,
    pub plane_floor: String,
    pub plane_workplane: String,
    pub not_detected: String,
    pub summary: String,
    pub legend_gap: String,
    pub legend_area: String,
    pub legend_sensor: String,
    pub energy_title: String,
    pub control: String,
    /// Labels of the six control types (EN 15193-1 Annex E, F_OC table order).
    pub controls: Vec<String>,
    pub space: String,
    /// Labels of the nine space types (F_A table order).
    pub spaces: Vec<String>,
    pub hold_time: String,
    pub hours: String,
    pub hours_note: String,
    pub power: String,
    pub manual: String,
    pub with_sensors: String,
    pub saving: String,
    pub energy: String,
    pub cond_hold: String,
    pub cond_group: String,
    pub cond_coverage: String,
    pub not_credited: String,
    pub method: String,
    pub outline_hint: String,
    pub outline_area: String,
    pub move_title: String,
    pub move_luminaires: String,
    pub move_poles: String,
    pub move_sensors: String,
    pub moved: String,
    pub reset_moved: String,
    pub drag_hint: String,
    pub spacing_moved: String,
    pub outdoor_intro: String,
    pub on_poles: String,
    pub sensor_height: String,
    pub plane_ground: String,
    pub outdoor_method: String,
}

impl Default for ZonalSensors {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("Presence sensors"),
            intro: s("Place detectors in the room, see what they detect and estimate the energy saved with presence control (EN 15193-1)."),
            sensor: s("Sensor"),
            none: s("No sensors"),
            load_demo: s("Load demo sensors"),
            no_files: s("Open or drop sensor files (sensor LDT, SensXML, GLDF), or load the demo sensors."),
            placement: s("Placement"),
            place_auto: s("Automatic (fewest sensors)"),
            place_grid: s("Grid"),
            place_luminaires: s("One per luminaire"),
            along_length: s("Along the length"),
            along_width: s("Along the width"),
            plan_for: s("Plan for"),
            show_all: s("Show all motion types"),
            orientation: s("C0 direction"),
            margin: s("Wall margin"),
            mounting: s("Sensors in the ceiling at {h} m"),
            auto_result: s("{n} sensors ({nx} × {ny}) detect ≥ {pct} % of the area"),
            auto_failed: s("No grid of up to {n} sensors reaches {pct} %; showing {n} sensors."),
            col_motion: s("Motion"),
            col_plane: s("Plane"),
            col_covered: s("Covered"),
            col_overlap: s("Overlap"),
            col_diameter: s("Ø per sensor"),
            plane_floor: s("floor"),
            plane_workplane: s("workplane"),
            not_detected: s("not detected"),
            summary: s("{n} sensors · {a} m² floor area per sensor"),
            legend_gap: s("not detected"),
            legend_area: s("evaluated area"),
            legend_sensor: s("sensor"),
            energy_title: s("Energy estimate (EN 15193-1)"),
            control: s("Control"),
            controls: [
                "Manual on/off",
                "Manual on/off + automatic sweep-off",
                "Auto on / dimmed",
                "Auto on / auto off",
                "Manual on / dimmed",
                "Manual on / auto off",
            ]
            .map(String::from)
            .to_vec(),
            space: s("Space type"),
            spaces: [
                "Office building, overall",
                "Cellular office, 1 person",
                "Cellular office, 2–6 persons",
                "Open-plan office",
                "Office corridor (dimmed)",
                "Conference room",
                "Classroom",
                "Toilet",
                "Car park, public",
            ]
            .map(String::from)
            .to_vec(),
            hold_time: s("Lights off within 15 min of the last presence"),
            hours: s("Operating hours per year"),
            hours_note: s("Assumed value; enter the hours of your building."),
            power: s("Installed power"),
            manual: s("Manual switching"),
            with_sensors: s("With presence control"),
            saving: s("Saving"),
            energy: s("Energy"),
            cond_hold: s("Hold time ≤ 15 min"),
            cond_group: s("Control group ≤ 30 m² ({a} m² per sensor)"),
            cond_coverage: s("Detection covers ≥ {min} % of the area ({pct} %)"),
            not_credited: s("Not all conditions are met: counted as manual switching."),
            method: s("Coverage: the detection area of each sensor at the mounting height, cut at the floor (walking) and at the workplane (seated presence); wall margin excluded, walls stop detection. F_O from EN 15193-1 Annex E (F_OC by control type, F_A by space type; open plan interpolated between 10 and 30 m² per sensor), one control group per sensor, without daylight or constant-illuminance factors."),
            move_title: s("Move on the plan"),
            move_luminaires: s("Luminaires"),
            move_poles: s("Poles"),
            move_sensors: s("Sensors"),
            moved: s("{n} moved"),
            reset_moved: s("Reset positions"),
            drag_hint: s("Drag a symbol on the plan to move it."),
            spacing_moved: s("moved by hand"),
            outdoor_intro: s("Place motion detectors in the area and see what they detect on the ground."),
            on_poles: s("One per pole"),
            sensor_height: s("Sensor height"),
            plane_ground: s("ground"),
            outdoor_method: s("Coverage: the detection area of each sensor at the sensor height, cut at the ground; one height for all sensors, nothing in the area blocks detection. No energy estimate: EN 15193-1 covers buildings."),
            outline_hint: s("Click the corners on the plan (snaps to 10 cm and to straight lines); click the first corner again to close the room."),
            outline_area: s("Room outline: {a} m² floor, {p} m of walls"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ZonalDesignerMode {
    pub label: String,
    pub target_to_count: String,
    pub count_to_illuminance: String,
    pub target_lpd: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ZonalDesignerReflectances {
    pub title: String,
    pub ceiling: String,
    pub wall: String,
    pub floor: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ZonalDesignerLlf {
    pub title: String,
    pub preset: String,
    pub lld: String,
    pub ldd: String,
    pub bf: String,
    pub total: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ZonalDesignerViews {
    pub heatmap: String,
    pub room_3d: String,
    pub section: String,
    pub cu_table: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ZonalDesignerInfo {
    pub name: String,
    pub lumens: String,
    pub power: String,
    pub dff: String,
    pub smh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ZonalDesignerResults {
    pub luminaires: String,
    pub achieved: String,
    pub cu: String,
    pub rcr: String,
    pub lpd: String,
    pub spacing: String,
    pub ok: String,
    pub exceeds: String,
}

/// Projects on the dashboard (named sets of luminaires and sensors).
/// Missing keys fall back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DashboardProjects {
    pub project: String,
    pub demo: String,
    pub untitled: String,
    pub my_files: String,
    pub new: String,
    pub save_as: String,
    pub copy_suffix: String,
    pub export: String,
    pub import: String,
    pub delete: String,
    pub confirm_delete: String,
    pub demo_note: String,
    pub empty: String,
    pub import_error: String,
    pub counts: String,
    pub sensors_title: String,
    pub luminaires_title: String,
    #[serde(default = "dp_scenes_title")]
    pub scenes_title: String,
    #[serde(default = "dp_floors_title")]
    pub floors_title: String,
    pub sensor_ldt: String,
    pub sensxml: String,
    pub range: String,
    pub remove: String,
    pub clear_luminaires: String,
    pub name_hint: String,
    pub open_sensor: String,
    pub compare_hint: String,
    pub compare_selected: String,
}

impl Default for DashboardProjects {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            project: s("Project"),
            demo: s("Demo project"),
            untitled: s("Untitled project"),
            my_files: s("My files"),
            new: s("New"),
            save_as: s("Save as copy"),
            copy_suffix: s("copy"),
            export: s("Export"),
            import: s("Import…"),
            delete: s("Delete"),
            confirm_delete: s("Delete “{name}”? Click again."),
            demo_note: s("The demo project is read-only: opening a file starts a new project."),
            empty: s("This project is empty: open or drop luminaire and sensor files (LDT, IES, ATLA, GLDF, SensXML)."),
            import_error: s("{name} is not a project file."),
            counts: s("{l} luminaires · {s} sensors"),
            sensors_title: s("Sensors"),
            luminaires_title: s("Luminaires"),
            scenes_title: dp_scenes_title(),
            floors_title: dp_floors_title(),
            sensor_ldt: s("sensor LDT"),
            sensxml: s("SensXML"),
            range: s("max {r} m at {h} m"),
            remove: s("Remove"),
            clear_luminaires: s("Remove all luminaires ({n})"),
            name_hint: s("Project name"),
            open_sensor: s("All sensor views"),
            compare_hint: s("Click a sensor for its diagrams · Ctrl/⌘ + click a second one, then Compare"),
            compare_selected: s("⇄ Compare {a} with {b}"),
        }
    }
}

/// Dashboard translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DashboardLocale {
    #[serde(default)]
    pub guide: DashboardGuide,
    #[serde(default)]
    pub projects: DashboardProjects,
    #[serde(default)]
    pub projects_overview: DashboardProjectsOverview,
    #[serde(default)]
    pub project_editor: DashboardProjectEditor,
    #[serde(default)]
    pub features: DashboardFeatures,
    #[serde(default)]
    pub groups: DashboardGroups,
    pub templates: DashboardTemplates,
    pub modes: DashboardModes,
    pub columns: DashboardColumns,
    pub optics: DashboardOptics,
    pub loaded_file: String,
    pub loading_templates: String,
    pub luminaires_count: String,
    pub click_to_select: String,
    pub back: String,
    pub edit_data: String,
    pub zoom_diagram: String,
    pub open_compare: String,
    pub area_designer: String,
    pub export_pdf: String,
    pub polar_title: String,
    pub cartesian_title: String,
    pub iso_lux_title: String,
    pub iso_view_title: String,
    pub bug_title: String,
    pub iso_curve_title: String,
    pub beam_intensities_title: String,
    pub beam_angle_title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DashboardTemplates {
    pub standard: String,
    pub aec: String,
    pub alternative: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DashboardModes {
    pub overview: String,
    pub beam_angles: String,
    pub beam_intensities: String,
    pub ugr_table: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DashboardColumns {
    pub name: String,
    pub cct: String,
    pub power: String,
    pub lumens: String,
    pub lor: String,
    pub bug: String,
    pub cri: String,
    pub beam: String,
    pub light_dist: String,
    pub optics: String,
    pub modules: String,
    pub current: String,
    pub spec: String,
    pub ies: String,
    pub cad: String,
    pub bim: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DashboardOptics {
    pub narrow: String,
    pub medium: String,
    pub wide: String,
    pub very_wide: String,
}

/// Report translations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportLocale {
    pub title: String,
    pub generated: String,
    pub page: String,
    pub of: String,
    pub summary: String,
    pub details: String,
    pub appendix: String,
}

/// The goniometer's spectral controls and results (`goniosim.spectral`):
/// every missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoniosimSpectral {
    pub title: String,
    pub use_spectrum: String,
    pub no_spectrum: String,
    pub rays_colour: String,
    pub colour_none: String,
    pub colour_single: String,
    pub colour_per_ray: String,
    pub colour_shared: String,
    pub colour_tables: String,
    pub filter_title: String,
    pub filter_hint: String,
    pub filter_points: String,
    pub filter_invalid: String,
    pub cpu_note: String,
    pub chart_emitted: String,
    pub chart_detected: String,
    pub weighting_title: String,
    pub weighting_curve: String,
    pub weighting_draft: String,
    pub weighting_none: String,
    pub weighting_total: String,
    pub zone_col: String,
    pub ratio_col: String,
    pub flux_col: String,
    pub zones_note: String,
    pub open_editor: String,
    pub download_atla: String,
}

impl Default for GoniosimSpectral {
    fn default() -> Self {
        Self {
            title: "Spectrum".into(),
            use_spectrum: "Trace with the luminaire's spectrum".into(),
            no_spectrum: "No spectrum with this luminaire: the trace is monochromatic. Ray files with wavelengths or spectra bring their own colour.".into(),
            rays_colour: "Ray colour: {what}".into(),
            colour_none: "no spectral data in the file".into(),
            colour_single: "one wavelength, {nm} nm".into(),
            colour_per_ray: "a wavelength per ray, {from}–{to} nm".into(),
            colour_shared: "one spectrum for all rays".into(),
            colour_tables: "{n} spectra, one per ray".into(),
            filter_title: "Transmittance curve (optional)".into(),
            filter_hint: "One point per line: wavelength in nm, then transmittance 0–1 (or %). It replaces the cover's transmittance per wavelength; leave empty to use the slider.".into(),
            filter_points: "{n} points, {from}–{to} nm".into(),
            filter_invalid: "Curve not used: {why}".into(),
            cpu_note: "Spectral traces run on the CPU.".into(),
            chart_emitted: "Emitted".into(),
            chart_detected: "Out of the luminaire".into(),
            weighting_title: "Weighted dose".into(),
            weighting_curve: "Weighting curve".into(),
            weighting_draft: "Curve in the editor".into(),
            weighting_none: "No weighting curve yet: enter one in Analysis → Spectral → Porphyrin weighting.".into(),
            weighting_total: "Whole luminaire: {ratio} × incandescent".into(),
            zone_col: "γ zone".into(),
            ratio_col: "× incandescent".into(),
            flux_col: "Share of light".into(),
            zones_note: "Per zone of γ over all C-planes; CIE illuminant A = 1.".into(),
            open_editor: "Open in the editor with this spectrum".into(),
            download_atla: "Download with spectrum (ATLA XML)".into(),
        }
    }
}

/// The goniometer's own labels beside its diagrams (`goniosim.view`): the
/// engine, the views, a ray file as the source; every missing field falls
/// back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoniosimView {
    pub engine: String,
    pub diagram: String,
    pub render: String,
    pub camera: String,
    pub cam_corner: String,
    pub cam_top: String,
    pub cam_floor: String,
    pub cam_close: String,
    pub render_hint: String,
    pub rays_title: String,
    pub rays_open: String,
    pub rays_info: String,
    pub rays_radiometric: String,
    pub rays_photometric: String,
    pub rays_note: String,
    pub rays_remove: String,
    pub gpu_failed: String,
    pub sample: String,
    pub returned: String,
    pub filter_unused: String,
}

impl Default for GoniosimView {
    fn default() -> Self {
        Self {
            engine: "Engine".into(),
            diagram: "Diagram".into(),
            render: "Rendering".into(),
            camera: "Camera".into(),
            cam_corner: "Corner".into(),
            cam_top: "Top".into(),
            cam_floor: "Floor".into(),
            cam_close: "Close".into(),
            render_hint: "Trace with the GPU to render the room.".into(),
            rays_title: "Ray file (near field)".into(),
            rays_open: "Open a ray file…".into(),
            rays_info: "{total} rays in the file · replaying {n} · {lm} lm · {kind}".into(),
            rays_radiometric: "radiometric".into(),
            rays_photometric: "photometric".into(),
            rays_note: "Photons replay the file's rays (flux weighted) from their real start points; a cover sees the emitting area.".into(),
            rays_remove: "Use the luminaire again".into(),
            gpu_failed: "The GPU could not trace; the CPU was used.".into(),
            sample: "Sample".into(),
            returned: "Back into the luminaire".into(),
            filter_unused: "This luminaire has no spectrum: the curve has nothing to act on and is ignored.".into(),
        }
    }
}

/// Translations for the virtual goniophotometer / simulation UI.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GoniosimLocale {
    #[serde(default)]
    pub spectral: GoniosimSpectral,
    #[serde(default)]
    pub view: GoniosimView,
    #[serde(default = "default_goniosim_title")]
    pub title: String,
    #[serde(default = "default_goniosim_subtitle")]
    pub subtitle: String,
    #[serde(default = "default_goniosim_trace")]
    pub trace: String,
    #[serde(default = "default_goniosim_pause")]
    pub pause: String,
    #[serde(default = "default_goniosim_resume")]
    pub resume: String,
    #[serde(default = "default_goniosim_reset")]
    pub reset: String,
    #[serde(default = "default_goniosim_input")]
    pub input_luminaire: String,
    #[serde(default = "default_goniosim_upload")]
    pub upload: String,
    #[serde(default = "default_goniosim_cover")]
    pub cover_material: String,
    #[serde(default = "default_goniosim_no_cover")]
    pub no_cover: String,
    #[serde(default = "default_goniosim_custom")]
    pub custom: String,
    #[serde(default = "default_goniosim_reflectance")]
    pub reflectance: String,
    #[serde(default = "default_goniosim_diffusion")]
    pub diffusion: String,
    #[serde(default = "default_goniosim_transmittance")]
    pub transmittance: String,
    #[serde(default = "default_goniosim_ior")]
    pub ior: String,
    #[serde(default = "default_goniosim_thickness")]
    pub thickness: String,
    #[serde(default = "default_goniosim_distance")]
    pub distance: String,
    #[serde(default = "default_goniosim_statistics")]
    pub statistics: String,
    #[serde(default = "default_goniosim_photons")]
    pub photons: String,
    #[serde(default = "default_goniosim_detected")]
    pub detected: String,
    #[serde(default = "default_goniosim_absorbed")]
    pub absorbed: String,
    #[serde(default = "default_goniosim_export")]
    pub export_ldt: String,
    #[serde(default = "default_goniosim_original")]
    pub original_lvk: String,
    #[serde(default = "default_goniosim_simulated")]
    pub simulated: String,
    #[serde(default = "default_goniosim_select")]
    pub select_luminaire: String,
    #[serde(default = "default_goniosim_click_trace")]
    pub click_trace: String,
    #[serde(default = "default_goniosim_c_plane")]
    pub c_plane: String,
    #[serde(default = "default_goniosim_all")]
    pub all_planes: String,
    // Material names
    #[serde(default = "default_mat_clear_pmma")]
    pub mat_clear_pmma: String,
    #[serde(default = "default_mat_satin_pmma")]
    pub mat_satin_pmma: String,
    #[serde(default = "default_mat_opal_light_pmma")]
    pub mat_opal_light_pmma: String,
    #[serde(default = "default_mat_opal_pmma")]
    pub mat_opal_pmma: String,
    #[serde(default = "default_mat_clear_glass")]
    pub mat_clear_glass: String,
    #[serde(default = "default_mat_satin_glass")]
    pub mat_satin_glass: String,
}

fn default_goniosim_title() -> String {
    "Virtual Goniophotometer".into()
}
fn default_goniosim_subtitle() -> String {
    "CIE 171:2006 validated".into()
}
fn default_goniosim_trace() -> String {
    "Trace".into()
}
fn default_goniosim_pause() -> String {
    "Pause".into()
}
fn default_goniosim_resume() -> String {
    "Resume".into()
}
fn default_goniosim_reset() -> String {
    "Reset".into()
}
fn default_goniosim_input() -> String {
    "Input Luminaire".into()
}
fn default_goniosim_upload() -> String {
    "Upload .ldt / .ies".into()
}
fn default_goniosim_cover() -> String {
    "Cover Material".into()
}
fn default_goniosim_no_cover() -> String {
    "No cover (free space)".into()
}
fn default_goniosim_custom() -> String {
    "Custom".into()
}
fn default_goniosim_reflectance() -> String {
    "Reflectance".into()
}
fn default_goniosim_diffusion() -> String {
    "Diffusion".into()
}
fn default_goniosim_transmittance() -> String {
    "Transmittance".into()
}
fn default_goniosim_ior() -> String {
    "Refractive index".into()
}
fn default_goniosim_thickness() -> String {
    "Thickness".into()
}
fn default_goniosim_distance() -> String {
    "Distance".into()
}
fn default_goniosim_statistics() -> String {
    "Statistics".into()
}
fn default_goniosim_photons() -> String {
    "Photons".into()
}
fn default_goniosim_detected() -> String {
    "Detected".into()
}
fn default_goniosim_absorbed() -> String {
    "Absorbed".into()
}
fn default_goniosim_export() -> String {
    "Export .ldt".into()
}
fn default_goniosim_original() -> String {
    "Original LVK".into()
}
fn default_goniosim_simulated() -> String {
    "Simulated (through cover)".into()
}
fn default_goniosim_select() -> String {
    "Select or upload a luminaire".into()
}
fn default_goniosim_click_trace() -> String {
    "Click Trace to simulate".into()
}
fn default_goniosim_c_plane() -> String {
    "C-plane".into()
}
fn default_goniosim_all() -> String {
    "All".into()
}
fn default_mat_clear_pmma() -> String {
    "PMMA clear 3mm".into()
}
fn default_mat_satin_pmma() -> String {
    "PMMA satin 3mm".into()
}
fn default_mat_opal_light_pmma() -> String {
    "PMMA opal light 3mm".into()
}
fn default_mat_opal_pmma() -> String {
    "PMMA opal 3mm".into()
}
fn default_mat_clear_glass() -> String {
    "Glass clear 4mm".into()
}
fn default_mat_satin_glass() -> String {
    "Glass satin 4mm".into()
}

// ─────────────────────────────────────────────────────────────────────────
// Spectrum Lab (spectral Monte Carlo demo) translations
// ─────────────────────────────────────────────────────────────────────────

/// Translations for the Spectrum Lab demo tab (spectral trace → CCT, S/P,
/// melanopic, mesopic road luminance, dark-sky report). Every field has an
/// English `serde` default so missing keys fall back gracefully.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SpectrumLabLocale {
    #[serde(default = "default_slab_title")]
    pub title: String,
    #[serde(default = "default_slab_intro")]
    pub intro: String,
    #[serde(default = "default_slab_source_spectrum")]
    pub source_spectrum: String,
    #[serde(default = "default_slab_photons")]
    pub photons: String,
    #[serde(default = "default_slab_road_luminance")]
    pub road_luminance: String,
    #[serde(default = "default_slab_trace")]
    pub trace: String,
    #[serde(default = "default_slab_tracing")]
    pub tracing: String,
    #[serde(default = "default_slab_empty_hint")]
    pub empty_hint: String,
    #[serde(default = "default_slab_cct")]
    pub cct: String,
    #[serde(default = "default_slab_sp")]
    pub sp_ratio: String,
    #[serde(default = "default_slab_mel")]
    pub melanopic_der: String,
    #[serde(default = "default_slab_mesopic")]
    pub mesopic_road: String,
    #[serde(default = "default_slab_dark_sky")]
    pub dark_sky: String,
    #[serde(default = "default_slab_passes")]
    pub passes: String,
    #[serde(default = "default_slab_fails")]
    pub fails: String,
    #[serde(default = "default_slab_ulor")]
    pub ulor: String,
    #[serde(default = "default_slab_upward_cct")]
    pub upward_cct: String,
    #[serde(default = "default_slab_blue_content")]
    pub blue_content: String,
    #[serde(default = "default_slab_sp_cool")]
    pub sp_cool: String,
    #[serde(default = "default_slab_sp_neutral")]
    pub sp_neutral: String,
    #[serde(default = "default_slab_sp_warm")]
    pub sp_warm: String,
    #[serde(default = "default_slab_mel_high")]
    pub mel_high: String,
    #[serde(default = "default_slab_mel_moderate")]
    pub mel_moderate: String,
    #[serde(default = "default_slab_mel_low")]
    pub mel_low: String,
    /// Mesopic-card hint template. `{pct}` (signed % vs photopic) and `{photopic}`
    /// (the photopic luminance) are substituted.
    #[serde(default = "default_slab_mesopic_vs")]
    pub mesopic_vs: String,
    /// Footer stats template. `{photons}` and `{pct}` are substituted.
    #[serde(default = "default_slab_stats")]
    pub stats: String,
    // ── Location & datetime controls ──
    #[serde(default = "default_slab_location")]
    pub location: String,
    #[serde(default = "default_slab_date")]
    pub date: String,
    #[serde(default = "default_slab_time_of_day")]
    pub time_of_day: String,
    #[serde(default = "default_slab_mode")]
    pub mode: String,
    #[serde(default = "default_slab_mode_luminaire")]
    pub mode_luminaire: String,
    #[serde(default = "default_slab_mode_sky")]
    pub mode_sky: String,
    #[serde(default = "default_slab_sun_altitude")]
    pub sun_altitude: String,
    #[serde(default = "default_slab_sun_azimuth")]
    pub sun_azimuth: String,
    #[serde(default = "default_slab_regime_day")]
    pub regime_day: String,
    #[serde(default = "default_slab_regime_twilight")]
    pub regime_twilight: String,
    #[serde(default = "default_slab_regime_night")]
    pub regime_night: String,
    #[serde(default = "default_slab_sky_illuminance")]
    pub sky_illuminance: String,
    // ── Sky visualisation titles ──
    #[serde(default = "default_slab_viz_sky_dome")]
    pub viz_sky_dome: String,
    #[serde(default = "default_slab_viz_scene")]
    pub viz_scene: String,
    #[serde(default = "default_slab_viz_sun_path")]
    pub viz_sun_path: String,
    #[serde(default = "default_slab_viz_timeline")]
    pub viz_timeline: String,
    // ── Custom location ──
    #[serde(default = "default_slab_location_custom")]
    pub location_custom: String,
    #[serde(default = "default_slab_latitude")]
    pub latitude: String,
    #[serde(default = "default_slab_longitude")]
    pub longitude: String,
    // ── Moon phase ──
    #[serde(default = "default_slab_regime_moonlit")]
    pub regime_moonlit: String,
    #[serde(default = "default_slab_moon_below")]
    pub moon_below: String,
    #[serde(default = "default_slab_moon_new")]
    pub moon_new: String,
    #[serde(default = "default_slab_moon_waxing_crescent")]
    pub moon_waxing_crescent: String,
    #[serde(default = "default_slab_moon_first_quarter")]
    pub moon_first_quarter: String,
    #[serde(default = "default_slab_moon_waxing_gibbous")]
    pub moon_waxing_gibbous: String,
    #[serde(default = "default_slab_moon_full")]
    pub moon_full: String,
    #[serde(default = "default_slab_moon_waning_gibbous")]
    pub moon_waning_gibbous: String,
    #[serde(default = "default_slab_moon_last_quarter")]
    pub moon_last_quarter: String,
    #[serde(default = "default_slab_moon_waning_crescent")]
    pub moon_waning_crescent: String,
    // ── Daylight & Sky tab ──
    #[serde(default = "default_slab_sky_tab_title")]
    pub sky_tab_title: String,
    #[serde(default = "default_slab_sky_tab_intro")]
    pub sky_tab_intro: String,
    #[serde(default = "default_slab_sky_empty_hint")]
    pub sky_empty_hint: String,
    #[serde(default = "default_slab_globe_pick")]
    pub globe_pick: String,
    #[serde(default = "default_slab_globe_title")]
    pub globe_title: String,
    #[serde(default = "default_slab_globe_hint")]
    pub globe_hint: String,
    #[serde(default = "default_slab_globe_close")]
    pub globe_close: String,
    #[serde(default = "default_slab_moon_card_title")]
    pub moon_card_title: String,
    #[serde(default = "default_slab_moonlight_now")]
    pub moonlight_now: String,
    #[serde(default = "default_slab_moonlight_day")]
    pub moonlight_day: String,
    #[serde(default = "default_slab_moon_summary")]
    pub moon_summary: String,
    #[serde(default = "default_slab_moon_dist_close")]
    pub moon_dist_close: String,
    #[serde(default = "default_slab_moon_dist_far")]
    pub moon_dist_far: String,
    #[serde(default = "default_slab_moon_times")]
    pub moon_times: String,
    #[serde(default = "default_slab_moon_hours")]
    pub moon_hours: String,
    #[serde(default = "default_slab_moon_dark")]
    pub moon_dark: String,
    #[serde(default = "default_slab_moon_ref_note")]
    pub moon_ref_note: String,
    #[serde(default = "default_slab_moon_legend_total")]
    pub moon_legend_total: String,
    #[serde(default = "default_slab_moon_legend_moon")]
    pub moon_legend_moon: String,
    #[serde(default = "default_slab_moon_month_title")]
    pub moon_month_title: String,
    #[serde(default = "default_slab_moon_month_hint")]
    pub moon_month_hint: String,
    #[serde(default = "default_slab_scene_road")]
    pub scene_road: String,
    #[serde(default = "default_slab_scene_room")]
    pub scene_room: String,
    #[serde(default = "default_slab_scene_plaza")]
    pub scene_plaza: String,
}

fn default_slab_title() -> String {
    "Spectrum Lab".into()
}
fn default_slab_intro() -> String {
    "One spectral trace → colour-over-angle, night vision (S/P), circadian (melanopic), mesopic road luminance, and a dark-sky report. The photons that build the LDT give you every metric because weighting happens at the detector, not at emission.".into()
}
fn default_slab_source_spectrum() -> String {
    "Source spectrum".into()
}
fn default_slab_photons() -> String {
    "Photons".into()
}
fn default_slab_road_luminance() -> String {
    "Road luminance (cd/m²)".into()
}
fn default_slab_trace() -> String {
    "▶ Trace".into()
}
fn default_slab_tracing() -> String {
    "Tracing…".into()
}
fn default_slab_empty_hint() -> String {
    "Pick a spectrum and press Trace to run the spectral Monte Carlo engine.".into()
}
fn default_slab_cct() -> String {
    "Correlated colour temp".into()
}
fn default_slab_sp() -> String {
    "S/P ratio (night vision)".into()
}
fn default_slab_mel() -> String {
    "Melanopic DER (circadian)".into()
}
fn default_slab_mesopic() -> String {
    "Mesopic road luminance".into()
}
fn default_slab_dark_sky() -> String {
    "Dark-Sky Compliance".into()
}
fn default_slab_passes() -> String {
    "PASSES 3000K limit".into()
}
fn default_slab_fails() -> String {
    "FAILS 3000K limit".into()
}
fn default_slab_ulor() -> String {
    "Upward light (ULOR)".into()
}
fn default_slab_upward_cct() -> String {
    "Upward CCT".into()
}
fn default_slab_blue_content() -> String {
    "Blue content of spill".into()
}
fn default_slab_sp_cool() -> String {
    "cool — bright at night".into()
}
fn default_slab_sp_neutral() -> String {
    "neutral".into()
}
fn default_slab_sp_warm() -> String {
    "warm — dim at night".into()
}
fn default_slab_mel_high() -> String {
    "high circadian stimulus".into()
}
fn default_slab_mel_moderate() -> String {
    "moderate".into()
}
fn default_slab_mel_low() -> String {
    "low — sleep-friendly".into()
}
fn default_slab_mesopic_vs() -> String {
    "{pct}% vs photopic {photopic}".into()
}
fn default_slab_stats() -> String {
    "{photons} photons traced · {pct}% escaped to detector".into()
}
fn default_slab_location() -> String {
    "Location".into()
}
fn default_slab_date() -> String {
    "Date".into()
}
fn default_slab_time_of_day() -> String {
    "Local time".into()
}
fn default_slab_mode() -> String {
    "Trace mode".into()
}
fn default_slab_mode_luminaire() -> String {
    "Luminaire".into()
}
fn default_slab_mode_sky() -> String {
    "Sky".into()
}
fn default_slab_sun_altitude() -> String {
    "Sun altitude".into()
}
fn default_slab_sun_azimuth() -> String {
    "Sun azimuth".into()
}
fn default_slab_regime_day() -> String {
    "Daylight".into()
}
fn default_slab_regime_twilight() -> String {
    "Twilight".into()
}
fn default_slab_regime_night() -> String {
    "Night".into()
}
fn default_slab_sky_illuminance() -> String {
    "Sky illuminance".into()
}
fn default_slab_viz_sky_dome() -> String {
    "Sky colour".into()
}
fn default_slab_viz_scene() -> String {
    "Scene under this sky".into()
}
fn default_slab_viz_sun_path() -> String {
    "Sun path (today)".into()
}
fn default_slab_viz_timeline() -> String {
    "Day → night (24 h)".into()
}
fn default_slab_location_custom() -> String {
    "Custom…".into()
}
fn default_slab_latitude() -> String {
    "Lat".into()
}
fn default_slab_longitude() -> String {
    "Lon".into()
}
fn default_slab_regime_moonlit() -> String {
    "Moonlit".into()
}
fn default_slab_moon_below() -> String {
    "below horizon".into()
}
fn default_slab_moon_new() -> String {
    "New moon".into()
}
fn default_slab_moon_waxing_crescent() -> String {
    "Waxing crescent".into()
}
fn default_slab_moon_first_quarter() -> String {
    "First quarter".into()
}
fn default_slab_moon_waxing_gibbous() -> String {
    "Waxing gibbous".into()
}
fn default_slab_moon_full() -> String {
    "Full moon".into()
}
fn default_slab_moon_waning_gibbous() -> String {
    "Waning gibbous".into()
}
fn default_slab_moon_last_quarter() -> String {
    "Last quarter".into()
}
fn default_slab_moon_waning_crescent() -> String {
    "Waning crescent".into()
}
fn default_slab_sky_tab_title() -> String {
    "Daylight & Sky".into()
}
fn default_slab_sky_tab_intro() -> String {
    "Pick a place and a moment: the sun and moon update live, and the sky's light — daylight, twilight, moonlight — is traced onto a scene. Illuminance, colour and mesopic luminance come from the same Monte Carlo engine.".into()
}
fn default_slab_sky_empty_hint() -> String {
    "Adjust the location and time, then press Trace to compute the sky's illuminance and colour."
        .into()
}
fn default_slab_moon_card_title() -> String {
    "🌙 Moonlight tonight".into()
}
fn default_slab_moonlight_now() -> String {
    "Moonlight {lx} lx".into()
}
fn default_slab_moonlight_day() -> String {
    "Moon up · daylight dominates".into()
}
fn default_slab_moon_summary() -> String {
    "{phase} {pct} % · {km} km ({dist})".into()
}
fn default_slab_moon_dist_close() -> String {
    "close: {pct} % brighter than at mean distance".into()
}
fn default_slab_moon_dist_far() -> String {
    "far: {pct} % dimmer than at mean distance".into()
}
fn default_slab_moon_times() -> String {
    "Moonrise {rise} · moonset {set} · up to {max} lx at {at}".into()
}
fn default_slab_moon_hours() -> String {
    "The moon alone gives 0.2 lx or more for {h2} h and 0.1 lx or more for {h1} h of the dark hours.".into()
}
fn default_slab_moon_dark() -> String {
    "The moon stays below the horizon while it is dark.".into()
}
fn default_slab_moon_ref_note() -> String {
    "Horizontal illuminance on open ground, clear sky. Reference lines: 0.2 lx = escape-route minimum of AS/NZS 2293 and NZBC F6 · 0.5 lx = EN 1838 open areas · 1 lx = EN 1838 escape routes · 2 lx = EN 13201 P6 average. Clouds, trees and buildings take much of it away.".into()
}
fn default_slab_moon_legend_total() -> String {
    "all natural light".into()
}
fn default_slab_moon_legend_moon() -> String {
    "moon alone".into()
}
fn default_slab_moon_month_title() -> String {
    "Moonlight over the next 30 nights (the most per night)".into()
}
fn default_slab_moon_month_hint() -> String {
    "Click a night to show it above.".into()
}
fn default_slab_globe_pick() -> String {
    "🌍 Pick on the globe".into()
}
fn default_slab_globe_title() -> String {
    "Pick a place".into()
}
fn default_slab_globe_hint() -> String {
    "Search a city or click the globe, then “Use this place”: its latitude, longitude and time zone are taken over.".into()
}
fn default_slab_globe_close() -> String {
    "Close".into()
}
fn default_slab_scene_road() -> String {
    "Road".into()
}
fn default_slab_scene_room() -> String {
    "Room".into()
}
fn default_slab_scene_plaza() -> String {
    "Plaza".into()
}

// Embedded locale JSON files
const EN_JSON: &str = include_str!("../locales/en.json");
const DE_JSON: &str = include_str!("../locales/de.json");
const ZH_JSON: &str = include_str!("../locales/zh.json");
const FR_JSON: &str = include_str!("../locales/fr.json");
const IT_JSON: &str = include_str!("../locales/it.json");
const RU_JSON: &str = include_str!("../locales/ru.json");
const ES_JSON: &str = include_str!("../locales/es.json");
const PT_BR_JSON: &str = include_str!("../locales/pt-BR.json");

// ─────────────────────────────────────────────────────────────────────────
// Street designer translations
// ─────────────────────────────────────────────────────────────────────────

/// Street lighting designer translations (layout form, compliance panel,
/// threshold controls, source badge). Everything is `Default`-derived so
/// missing keys fall back to empty strings — callers decide how to present
/// those.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetLocale {
    pub title: String,
    pub source: StreetSource,
    pub layout: StreetLayoutLocale,
    pub arrangement: StreetArrangement,
    pub threshold: StreetThreshold,
    pub stats: StreetStats,
    pub compliance: StreetCompliance,
    pub placeholder: String,
    /// Region picker at the top ("which standard is authoritative").
    pub standard_selector: StreetStandardSelector,
    /// RP-8 (US) decision tree.
    pub rp8_tree: StreetRp8Tree,
    /// EN 13201 (EU) decision tree.
    pub en13201_tree: StreetEn13201Tree,
    /// CJJ 45 (CN) decision tree.
    pub cjj45_tree: StreetCjj45Tree,
    /// Optimizer panel.
    pub optimizer: StreetOptimizer,
    /// Principal-planes (PV/PC) diagram toggle.
    #[serde(default)]
    pub principal_planes: StreetPrincipalPlanes,
    /// Export buttons (SVG / CSV / JSON / PDF).
    #[serde(default)]
    pub exports: StreetExports,
    /// Advisor recommendations on compliance failures.
    #[serde(default)]
    pub advisor: StreetAdvisor,
    /// Toggleable overlays on the plan view.
    #[serde(default)]
    pub plan_overlays: StreetPlanOverlays,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetAdvisor {
    /// Section heading, e.g., "Recommendations".
    #[serde(default)]
    pub heading: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetPlanOverlays {
    /// Toggle label for showing the calculation grid points
    /// (per EN 13201 / RP-8 prescribed grid locations).
    #[serde(default)]
    pub grid_points: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetExports {
    /// Section heading (e.g., "Export").
    #[serde(default)]
    pub heading: String,
    /// Plan-view SVG download button.
    #[serde(default)]
    pub plan_svg: String,
    /// Principal-planes (PV/PC) SVG download.
    #[serde(default)]
    pub principal_planes_svg: String,
    /// Layout trade-off chart SVG download.
    #[serde(default)]
    pub tradeoff_svg: String,
    /// Optimizer results CSV download.
    #[serde(default)]
    pub optimizer_csv: String,
    /// Optimizer results JSON download.
    #[serde(default)]
    pub optimizer_json: String,
    /// Full PDF report (Typst).
    #[serde(default)]
    pub report_pdf: String,
    /// Tooltip / hint shown on the report download button to clarify
    /// the workflow ("compile with `typst compile street-report.typ`").
    #[serde(default)]
    pub report_pdf_hint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetPrincipalPlanes {
    /// "Show PV/PC distribution" toggle label.
    #[serde(default)]
    pub show: String,
    /// "Hide PV/PC distribution" toggle label.
    #[serde(default)]
    pub hide: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetStandardSelector {
    pub legend: String,
    pub rp8: String,
    pub en13201: String,
    pub cjj45: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetRp8Tree {
    pub legend: String,
    pub road_class: String,
    pub major: String,
    pub collector: String,
    pub local: String,
    pub pedestrian_conflict: String,
    pub ped_high: String,
    pub ped_medium: String,
    pub ped_low: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetEn13201Tree {
    pub legend: String,
    pub family: String,
    pub family_c: String,
    pub family_p: String,
    pub design_speed: String,
    pub speed_very_high: String,
    pub speed_high: String,
    pub speed_moderate: String,
    pub speed_low: String,
    pub traffic_volume: String,
    pub vol_very_high: String,
    pub vol_high: String,
    pub vol_moderate: String,
    pub vol_low: String,
    pub vol_very_low: String,
    pub traffic_composition: String,
    pub comp_mixed: String,
    pub comp_mixed_motor: String,
    pub comp_motor_only: String,
    pub separation: String,
    pub sep_yes: String,
    pub sep_no: String,
    pub junction_density: String,
    pub jd_high: String,
    pub jd_moderate: String,
    pub parked_vehicles: String,
    pub parked_yes: String,
    pub parked_no: String,
    pub ambient_luminance: String,
    pub amb_high: String,
    pub amb_moderate: String,
    pub amb_low: String,
    pub navigational_task: String,
    pub nav_very_difficult: String,
    pub nav_difficult: String,
    pub nav_easy: String,
    pub pedestrian_speed: String,
    pub pspeed_walking: String,
    pub pspeed_slow_mixed: String,
    pub pspeed_low_motor: String,
    pub user_density: String,
    pub ud_high: String,
    pub ud_moderate: String,
    pub ud_low: String,
    pub facial_recognition: String,
    pub fr_necessary: String,
    pub fr_useful: String,
    pub fr_not_needed: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetCjj45Tree {
    pub legend: String,
    pub road_grade: String,
    pub expressway: String,
    pub major_arterial: String,
    pub minor_arterial: String,
    /// 支路 (branch / local road) → Class III.
    #[serde(default)]
    pub branch: String,
    /// 居住区道路 (residential street) → Class IV.
    #[serde(default)]
    pub residential: String,
    /// Legacy combined "Branch or residential" key, kept so existing
    /// translations don't break the deserialization. New keys are
    /// `branch` and `residential`.
    #[serde(default, alias = "branch_or_residential")]
    pub branch_or_residential: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetOptimizer {
    pub legend: String,
    pub objective_label: String,
    pub obj_pole_count: String,
    pub obj_flux: String,
    pub obj_safety: String,
    pub run: String,
    pub running: String,
    pub no_results: String,
    pub col_spacing: String,
    pub col_height: String,
    pub col_arrangement: String,
    pub col_poles: String,
    pub col_flux: String,
    pub col_uniformity: String,
    pub col_apply: String,
    pub apply: String,
    /// "Show layout trade-off" toggle label (Pareto scatter plot of
    /// optimizer candidates).
    #[serde(default)]
    pub tradeoff_show: String,
    /// "Hide layout trade-off" toggle label.
    #[serde(default)]
    pub tradeoff_hide: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetSource {
    /// e.g. "Luminaire: " (the luminaire's name follows)
    pub using: String,
    /// Hint when no luminaire is loaded anywhere.
    pub hint_none: String,
    /// Suffix "— live updates as you edit"
    pub live_updates: String,
    /// Placeholder for unnamed luminaires.
    pub unnamed: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetLayoutLocale {
    pub legend: String,
    pub length: String,
    pub lane_width: String,
    pub num_lanes: String,
    pub pole_spacing: String,
    pub mounting_height: String,
    pub overhang: String,
    pub tilt: String,
    pub pole_offset: String,
    pub sidewalk_width: String,
    pub arrangement_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetArrangement {
    pub single_side: String,
    pub opposite: String,
    pub staggered: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetThreshold {
    pub label: String,
    pub off: String,
    pub rp8: String,
    pub en13201: String,
    pub cjj45: String,
    pub custom: String,
    pub ratio: String,
    /// Template like "below {pct}% of avg" — caller does the substitution.
    pub below_ratio: String,
    /// Template like "below {lux} lux"
    pub below_lux: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetStats {
    pub avg: String,
    pub min: String,
    pub max: String,
    /// Unit suffix for illuminance — "lux" or "fc" depending on unit system.
    pub lux_suffix: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreetCompliance {
    pub heading: String,
    pub pass: String,
    pub fail: String,
    pub criterion: String,
    pub required: String,
    pub achieved: String,
}

/// Stack for parsing a locale (see [`Locale::from_json`]).
#[cfg(not(target_arch = "wasm32"))]
const PARSE_STACK_BYTES: usize = 16 << 20;

impl Locale {
    /// Parse locale from JSON string
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        // The derived deserializer of this many nested sections needs well over
        // 1 MB of stack in a debug build, and 1 MB is all a Windows main thread
        // has (Linux and macOS: 8 MB). Parse on a thread with room to spare; the
        // result comes back boxed, so only the finished value reaches the caller.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let parsed = std::thread::scope(|scope| {
                std::thread::Builder::new()
                    .stack_size(PARSE_STACK_BYTES)
                    .spawn_scoped(scope, || serde_json::from_str::<Box<Self>>(json))
                    .ok()
                    .and_then(|handle| handle.join().ok())
            });
            if let Some(result) = parsed {
                return result.map(|locale| *locale);
            }
        }
        serde_json::from_str(json)
    }

    /// Get English locale (default)
    pub fn english() -> Self {
        Self::from_json(EN_JSON).expect("embedded English locale is valid")
    }

    /// Get German locale
    pub fn german() -> Self {
        Self::from_json(DE_JSON).expect("embedded German locale is valid")
    }

    /// Get Chinese locale
    pub fn chinese() -> Self {
        Self::from_json(ZH_JSON).expect("embedded Chinese locale is valid")
    }

    /// Get French locale
    pub fn french() -> Self {
        Self::from_json(FR_JSON).expect("embedded French locale is valid")
    }

    /// Get Italian locale
    pub fn italian() -> Self {
        Self::from_json(IT_JSON).expect("embedded Italian locale is valid")
    }

    /// Get Russian locale
    pub fn russian() -> Self {
        Self::from_json(RU_JSON).expect("embedded Russian locale is valid")
    }

    /// Get Spanish locale
    pub fn spanish() -> Self {
        Self::from_json(ES_JSON).expect("embedded Spanish locale is valid")
    }

    /// Get Portuguese (Brazil) locale
    pub fn portuguese_brazil() -> Self {
        Self::from_json(PT_BR_JSON).expect("embedded Portuguese locale is valid")
    }

    /// Get locale for a specific language
    pub fn for_language(lang: Language) -> Self {
        match lang {
            Language::English => Self::english(),
            Language::German => Self::german(),
            Language::Chinese => Self::chinese(),
            Language::French => Self::french(),
            Language::Italian => Self::italian(),
            Language::Russian => Self::russian(),
            Language::Spanish => Self::spanish(),
            Language::PortugueseBrazil => Self::portuguese_brazil(),
        }
    }

    /// Get locale by ISO 639-1 code
    pub fn for_code(code: &str) -> Self {
        Self::for_language(Language::from_code(code))
    }

    /// Look up a flat translation key from the `extra` section.
    ///
    /// Returns `None` if the key is missing in this locale. Most callers
    /// should prefer the top-level [`crate::t`] / [`crate::t_or`] helpers,
    /// which add English fallback automatically.
    pub fn extra_value(&self, key: &str) -> Option<&str> {
        self.extra.get(key).map(|s| s.as_str())
    }

    /// Look up a validation message template by code (e.g. "W001", "E001").
    /// Returns the template string which may contain `{0}`, `{1}`, … placeholders.
    pub fn validation_message(&self, code: &str) -> Option<&str> {
        let m = &self.validation.messages;
        let s = match code {
            "W001" => &m.w001,
            "W002" => &m.w002,
            "W003" => &m.w003,
            "W004" => &m.w004,
            "W005" => &m.w005,
            "W006" => &m.w006,
            "W007" => &m.w007,
            "W008" => &m.w008,
            "W009" => &m.w009,
            "W010" => &m.w010,
            "W011" => &m.w011,
            "W012" => &m.w012,
            "W013" => &m.w013,
            "W014" => &m.w014,
            "W015" => &m.w015,
            "W016" => &m.w016,
            "W017" => &m.w017,
            "W018" => &m.w018,
            "W019" => &m.w019,
            "W020" => &m.w020,
            "W021" => &m.w021,
            "W022" => &m.w022,
            "W023" => &m.w023,
            "W024" => &m.w024,
            "W025" => &m.w025,
            "W026" => &m.w026,
            "W027" => &m.w027,
            "W028" => &m.w028,
            "W029" => &m.w029,
            "W030" => &m.w030,
            "W031" => &m.w031,
            "W032" => &m.w032,
            "W033" => &m.w033,
            "W034" => &m.w034,
            "W035" => &m.w035,
            "W036" => &m.w036,
            "W037" => &m.w037,
            "W038" => &m.w038,
            "W039" => &m.w039,
            "W040" => &m.w040,
            "W041" => &m.w041,
            "W042" => &m.w042,
            "W043" => &m.w043,
            "W044" => &m.w044,
            "W045" => &m.w045,
            "W046" => &m.w046,
            "W047" => &m.w047,
            "E001" => &m.e001,
            "E002" => &m.e002,
            "E003" => &m.e003,
            "E004" => &m.e004,
            "E005" => &m.e005,
            "E006" => &m.e006,
            _ => return None,
        };
        Some(s.as_str())
    }

    /// Look up a comparison metric name by key (e.g. "total_lamp_flux").
    pub fn comparison_metric_name(&self, key: &str) -> Option<&str> {
        let m = &self.comparison.metrics;
        let s = match key {
            "total_lamp_flux" => &m.total_lamp_flux,
            "calculated_flux" => &m.calculated_flux,
            "lor" => &m.lor,
            "dlor" => &m.dlor,
            "ulor" => &m.ulor,
            "lamp_efficacy" => &m.lamp_efficacy,
            "luminaire_efficacy" => &m.luminaire_efficacy,
            "total_wattage" => &m.total_wattage,
            "beam_angle" => &m.beam_angle,
            "field_angle" => &m.field_angle,
            "beam_angle_cie" => &m.beam_angle_cie,
            "field_angle_cie" => &m.field_angle_cie,
            "upward_beam_angle" => &m.upward_beam_angle,
            "upward_field_angle" => &m.upward_field_angle,
            "max_intensity" => &m.max_intensity,
            "min_intensity" => &m.min_intensity,
            "avg_intensity" => &m.avg_intensity,
            "spacing_c0" => &m.spacing_c0,
            "spacing_c90" => &m.spacing_c90,
            "zonal_0_30" => &m.zonal_0_30,
            "zonal_30_60" => &m.zonal_30_60,
            "zonal_60_90" => &m.zonal_60_90,
            "zonal_90_120" => &m.zonal_90_120,
            "zonal_120_150" => &m.zonal_120_150,
            "zonal_150_180" => &m.zonal_150_180,
            "cie_n1" => &m.cie_n1,
            "cie_n2" => &m.cie_n2,
            "cie_n3" => &m.cie_n3,
            "cie_n4" => &m.cie_n4,
            "cie_n5" => &m.cie_n5,
            "bug_b" => &m.bug_b,
            "bug_u" => &m.bug_u,
            "bug_g" => &m.bug_g,
            "length" => &m.length,
            "width" => &m.width,
            "height" => &m.height,
            _ => return None,
        };
        Some(s.as_str())
    }
}

/// Translate a flat key in the requested language, with English fallback.
///
/// Lookup order: target language's `extra` map → English `extra` map →
/// the key itself (so a missing translation produces a visible string
/// rather than empty space). Useful for sibling crates (gldf-rs etc.)
/// that want a single shared translation source for UI chrome without
/// adding new typed structs to the eulumdat-domain `Locale` model.
///
/// Keys should be namespaced (e.g. `gldf.nav.overview`) so different
/// consumers don't collide.
///
/// Note: this loads the locale from the embedded JSON on every call.
/// For perf-sensitive paths, cache a `Locale` instance and call
/// [`Locale::extra_value`] directly.
pub fn t(key: &str, lang: Language) -> String {
    if let Some(v) = Locale::for_language(lang).extra_value(key) {
        return v.to_string();
    }
    if !matches!(lang, Language::English) {
        if let Some(v) = Locale::english().extra_value(key) {
            return v.to_string();
        }
    }
    key.to_string()
}

/// Same as [`t`] but lets the caller supply the fallback string for a
/// missing key (instead of returning the key itself). Useful when the
/// English form is what we'd render anyway.
pub fn t_or(key: &str, lang: Language, fallback: &str) -> String {
    if let Some(v) = Locale::for_language(lang).extra_value(key) {
        return v.to_string();
    }
    if !matches!(lang, Language::English) {
        if let Some(v) = Locale::english().extra_value(key) {
            return v.to_string();
        }
    }
    fallback.to_string()
}

/// Replace `{0}`, `{1}`, … placeholders in a template string with provided args.
pub fn format_template(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut result = template.to_string();
    for (i, arg) in args.iter().enumerate() {
        result = result.replace(&format!("{{{}}}", i), &arg.to_string());
    }
    result
}

impl Default for Locale {
    fn default() -> Self {
        Self::english()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_english_locale() {
        let en = Locale::english();
        assert_eq!(en.meta.code, "en");
        assert_eq!(en.diagram.axis.gamma, "Gamma (γ)");
        assert_eq!(en.ui.tabs.polar, "Polar");
    }

    #[test]
    fn test_german_locale() {
        let de = Locale::german();
        assert_eq!(de.meta.code, "de");
        assert_eq!(de.diagram.axis.intensity, "Lichtstärke (cd/klm)");
        assert_eq!(de.ui.tabs.polar, "Polar");
    }

    #[test]
    fn test_chinese_locale() {
        let zh = Locale::chinese();
        assert_eq!(zh.meta.code, "zh");
        assert_eq!(zh.diagram.placeholder.no_data, "无数据");
        assert_eq!(zh.ui.tabs.polar, "极坐标");
    }

    #[test]
    fn test_russian_locale() {
        let ru = Locale::russian();
        assert_eq!(ru.meta.code, "ru");
        assert_eq!(ru.diagram.placeholder.no_data, "Нет данных");
        assert_eq!(ru.luminaire.photometric.cct, "Цветовая температура");
    }

    #[test]
    fn test_spanish_locale() {
        let es = Locale::spanish();
        assert_eq!(es.meta.code, "es");
        assert_eq!(es.diagram.placeholder.no_data, "Sin datos");
        assert_eq!(es.ui.actions.save, "Guardar");
    }

    #[test]
    fn test_portuguese_brazil_locale() {
        let pt = Locale::portuguese_brazil();
        assert_eq!(pt.meta.code, "pt-BR");
        assert_eq!(pt.diagram.placeholder.no_data, "Sem dados");
        assert_eq!(pt.ui.actions.save, "Salvar");
    }

    #[test]
    fn test_french_locale() {
        let fr = Locale::french();
        assert_eq!(fr.meta.code, "fr");
        assert_eq!(fr.diagram.placeholder.no_data, "Aucune donnée");
        assert_eq!(fr.ui.actions.save, "Enregistrer");
    }

    #[test]
    fn test_italian_locale() {
        let it = Locale::italian();
        assert_eq!(it.meta.code, "it");
        assert_eq!(it.diagram.placeholder.no_data, "Nessun dato");
        assert_eq!(it.ui.actions.save, "Salva");
    }

    /// Every locale must fully translate the Spectrum Lab tab: no field may be
    /// empty, and every non-English locale must actually differ from English
    /// on the translatable labels (guards against a JSON key going missing and
    /// silently falling back to the English `serde` default).
    #[test]
    fn spectrum_lab_fully_translated() {
        let en = Locale::english().spectrum_lab;
        assert!(!en.title.is_empty());

        for code in ["de", "fr", "es", "it", "ru", "zh", "pt-BR"] {
            let sl = Locale::for_code(code).spectrum_lab;
            // No empty strings anywhere.
            let fields = [
                ("title", &sl.title),
                ("intro", &sl.intro),
                ("source_spectrum", &sl.source_spectrum),
                ("photons", &sl.photons),
                ("road_luminance", &sl.road_luminance),
                ("trace", &sl.trace),
                ("tracing", &sl.tracing),
                ("empty_hint", &sl.empty_hint),
                ("cct", &sl.cct),
                ("sp_ratio", &sl.sp_ratio),
                ("melanopic_der", &sl.melanopic_der),
                ("mesopic_road", &sl.mesopic_road),
                ("dark_sky", &sl.dark_sky),
                ("passes", &sl.passes),
                ("fails", &sl.fails),
                ("ulor", &sl.ulor),
                ("upward_cct", &sl.upward_cct),
                ("blue_content", &sl.blue_content),
                ("sp_cool", &sl.sp_cool),
                ("sp_neutral", &sl.sp_neutral),
                ("sp_warm", &sl.sp_warm),
                ("mel_high", &sl.mel_high),
                ("mel_moderate", &sl.mel_moderate),
                ("mel_low", &sl.mel_low),
                ("mesopic_vs", &sl.mesopic_vs),
                ("stats", &sl.stats),
                ("location", &sl.location),
                ("date", &sl.date),
                ("time_of_day", &sl.time_of_day),
                ("mode", &sl.mode),
                ("mode_luminaire", &sl.mode_luminaire),
                ("mode_sky", &sl.mode_sky),
                ("sun_altitude", &sl.sun_altitude),
                ("sun_azimuth", &sl.sun_azimuth),
                ("regime_day", &sl.regime_day),
                ("regime_twilight", &sl.regime_twilight),
                ("regime_night", &sl.regime_night),
                ("sky_illuminance", &sl.sky_illuminance),
                ("viz_sky_dome", &sl.viz_sky_dome),
                ("viz_scene", &sl.viz_scene),
                ("viz_sun_path", &sl.viz_sun_path),
                ("viz_timeline", &sl.viz_timeline),
                ("location_custom", &sl.location_custom),
                ("latitude", &sl.latitude),
                ("longitude", &sl.longitude),
                ("regime_moonlit", &sl.regime_moonlit),
                ("moon_below", &sl.moon_below),
                ("moon_new", &sl.moon_new),
                ("moon_waxing_crescent", &sl.moon_waxing_crescent),
                ("moon_first_quarter", &sl.moon_first_quarter),
                ("moon_waxing_gibbous", &sl.moon_waxing_gibbous),
                ("moon_full", &sl.moon_full),
                ("moon_waning_gibbous", &sl.moon_waning_gibbous),
                ("moon_last_quarter", &sl.moon_last_quarter),
                ("moon_waning_crescent", &sl.moon_waning_crescent),
                ("sky_tab_title", &sl.sky_tab_title),
                ("sky_tab_intro", &sl.sky_tab_intro),
                ("sky_empty_hint", &sl.sky_empty_hint),
                ("globe_pick", &sl.globe_pick),
                ("globe_title", &sl.globe_title),
                ("globe_hint", &sl.globe_hint),
                ("globe_close", &sl.globe_close),
                ("moon_card_title", &sl.moon_card_title),
                ("moonlight_now", &sl.moonlight_now),
                ("moonlight_day", &sl.moonlight_day),
                ("moon_summary", &sl.moon_summary),
                ("moon_dist_close", &sl.moon_dist_close),
                ("moon_dist_far", &sl.moon_dist_far),
                ("moon_times", &sl.moon_times),
                ("moon_hours", &sl.moon_hours),
                ("moon_dark", &sl.moon_dark),
                ("moon_ref_note", &sl.moon_ref_note),
                ("moon_legend_total", &sl.moon_legend_total),
                ("moon_legend_moon", &sl.moon_legend_moon),
                ("moon_month_title", &sl.moon_month_title),
                ("moon_month_hint", &sl.moon_month_hint),
                ("scene_road", &sl.scene_road),
                ("scene_room", &sl.scene_room),
                ("scene_plaza", &sl.scene_plaza),
            ];
            for (name, val) in fields {
                assert!(!val.is_empty(), "{code}: spectrum_lab.{name} is empty");
            }
            // The title must be genuinely localized, not the English default.
            assert_ne!(
                sl.title, en.title,
                "{code}: spectrum_lab.title not translated (still English)"
            );
            // The stats template must keep the substitution placeholders.
            assert!(
                sl.stats.contains("{photons}") && sl.stats.contains("{pct}"),
                "{code}: spectrum_lab.stats lost its placeholders"
            );
            assert!(
                sl.mesopic_vs.contains("{pct}") && sl.mesopic_vs.contains("{photopic}"),
                "{code}: spectrum_lab.mesopic_vs lost its placeholders"
            );
        }
    }

    /// Raw locale JSON (not the deserialised struct: serde defaults would
    /// hide a key that is missing and silently show English).
    fn raw_locale(code: &str) -> serde_json::Value {
        let text = match code {
            "en" => include_str!("../locales/en.json"),
            "de" => include_str!("../locales/de.json"),
            "fr" => include_str!("../locales/fr.json"),
            "es" => include_str!("../locales/es.json"),
            "it" => include_str!("../locales/it.json"),
            "ru" => include_str!("../locales/ru.json"),
            "pt-BR" => include_str!("../locales/pt-BR.json"),
            "zh" => include_str!("../locales/zh.json"),
            other => panic!("unknown locale {other}"),
        };
        serde_json::from_str(text).expect("locale JSON")
    }

    fn key_paths(v: &serde_json::Value, prefix: &str, out: &mut Vec<String>) {
        if let serde_json::Value::Object(map) = v {
            for (k, child) in map {
                let path = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                key_paths(child, &path, out);
            }
        } else {
            out.push(prefix.to_string());
        }
    }

    fn at<'a>(v: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
        path.split('.').try_fold(v, |cur, k| cur.get(k))
    }

    const OTHER_LOCALES: [&str; 7] = ["de", "fr", "es", "it", "ru", "pt-BR", "zh"];

    /// Every key of en.json exists in every other locale file.
    #[test]
    fn every_locale_has_every_key() {
        let en = raw_locale("en");
        let mut paths = Vec::new();
        key_paths(&en, "", &mut paths);
        assert!(paths.len() > 1000, "{} keys", paths.len());
        for code in OTHER_LOCALES {
            let loc = raw_locale(code);
            let missing: Vec<&String> = paths.iter().filter(|p| at(&loc, p).is_none()).collect();
            assert!(missing.is_empty(), "{code}: missing {missing:?}");
        }
    }

    /// The colour-quality card, the sensor tab and their dashboard tiles:
    /// present, non-empty, placeholders kept, and the sentences translated.
    #[test]
    fn colour_quality_and_sensor_strings_translated() {
        let en = raw_locale("en");
        // (block path, keys that must differ from English, (key, placeholder))
        type Block<'a> = (&'a str, &'a [&'a str], &'a [(&'a str, &'a str)]);
        let blocks: [Block; 16] = [
            (
                "ui.app_bar",
                &[
                    "help",
                    "help_tip",
                    "language",
                    "menus_menubar",
                    "menus_window",
                    "ies_rotated",
                    "no_luminaire",
                    "opened",
                    "open_failed",
                    "report_failed",
                    "show_at_start",
                    "privacy",
                    "overview",
                    "overview_tip",
                    "info_tip",
                    "intensity_tip",
                    "ppfd_tip",
                    "projects_title",
                    "projects_note",
                    "edit_project",
                    "mac_hide",
                    "mac_quit",
                    "mac_edit",
                    "mac_select_all",
                    "mac_window",
                ],
                &[
                    ("opened", "{name}"),
                    ("open_failed", "{name}"),
                    ("open_failed", "{error}"),
                    ("report_failed", "{error}"),
                    ("version", "{version}"),
                ],
            ),
            (
                "dashboard.project_editor",
                &[
                    "edit",
                    "back",
                    "add_title",
                    "add_hint",
                    "add_button",
                    "spectra",
                    "sensors",
                    "scenes",
                    "empty",
                    "col_spectrum",
                    "remove_title",
                    "confirm_remove",
                    "no_spectrum",
                    "attach_file",
                    "from_document",
                    "from_new",
                    "remove_spectrum",
                    "download",
                    "digitize",
                    "digitize_again",
                    "attach_to",
                    "digitized_from",
                    "kind_picture",
                    "doc_note",
                    "added",
                    "digitize_ldc",
                ],
                &[
                    ("confirm_remove", "{name}"),
                    ("digitized_from", "{doc}"),
                    ("added", "{names}"),
                ],
            ),
            (
                "ui.digitize",
                &[
                    "title",
                    "open_button",
                    "open_hint",
                    "reading",
                    "failed",
                    "box_hint",
                    "axes_found",
                    "axes_y",
                    "axes_missing",
                    "left_nm",
                    "right_nm",
                    "curves",
                    "no_curves",
                    "pick_hint",
                    "kind_vector",
                    "kind_raster",
                    "image_hint",
                    "first_tick",
                    "last_tick",
                    "mode",
                    "mode_fill",
                    "mode_line",
                    "colour_any",
                    "colour_picked",
                    "box_clear",
                    "manufacturer",
                    "saved_note",
                    "attach",
                    "attach_title",
                    "load_alone",
                    "download_spdx",
                    "download_spd",
                    "peaks",
                    "no_peaks",
                    "summary",
                    "gaps",
                    "skipped",
                    "attach_project",
                    "attach_button",
                    "save_project",
                    "kind_spectrum",
                    "kind_ldc",
                    "polar_found",
                    "angles_found",
                    "ldc_missing",
                    "plane_none",
                    "unit",
                    "unit_auto",
                    "lamp_flux",
                    "power",
                    "ldc_summary",
                    "sym_rotational",
                    "sym_two",
                    "save_luminaire",
                    "open_editor",
                    "download_ldt",
                    "ldc_picture_note",
                    "ldc_note",
                    "first_angle",
                    "last_angle",
                    "title_ldc",
                    "kind_data",
                    "title_data",
                    "data_hint",
                    "data_none",
                    "data_picture",
                    "data_found",
                    "data_use_ldc",
                    "data_use_spectrum",
                    "data_note",
                    "field_name",
                    "field_manufacturer",
                    "field_article",
                    "field_flux",
                    "field_power",
                    "field_efficacy",
                    "field_cct",
                    "field_cri",
                    "field_beam",
                    "field_length",
                    "field_width",
                    "field_height",
                    "field_diameter",
                    "field_weight",
                    "field_ip",
                    "field_ik",
                    "field_class",
                    "field_voltage",
                    "field_lifetime",
                    "field_base",
                    "field_lamps",
                    "data_ocr_button",
                    "data_ocr_size",
                    "data_ocr_loading",
                    "data_ocr_reading",
                    "data_ocr_failed",
                    "data_ocr_done",
                    "data_ocr_note",
                    "ocr_auto",
                    "field_peak",
                    "field_dominant",
                    "field_fwhm",
                    "field_x",
                    "field_y",
                    "field_rf",
                    "field_rg",
                    "field_ri",
                    "field_pf",
                    "field_current",
                    "field_sp",
                    "field_radiant",
                    "ticks_button",
                    "ticks_reading",
                    "ticks_read",
                    "ticks_unread",
                ],
                &[
                    ("failed", "{error}"),
                    ("data_found", "{n}"),
                    ("data_ocr_failed", "{error}"),
                    ("field_ri", "{n}"),
                    ("ticks_read", "{first}"),
                    ("ticks_read", "{last}"),
                    ("ticks_read", "{exact}"),
                    ("ticks_read", "{n}"),
                    ("data_ocr_done", "{n}"),
                    ("data_ocr_done", "{s}"),
                    ("data_found", "{pages}"),
                    ("page", "{n}"),
                    ("page", "{total}"),
                    ("axes_found", "{from}"),
                    ("axes_found", "{to}"),
                    ("axes_found", "{n}"),
                    ("axes_y", "{lo}"),
                    ("axes_y", "{hi}"),
                    ("source_page", "{file}"),
                    ("source_page", "{n}"),
                    ("attach", "{name}"),
                    ("peaks", "{peaks}"),
                    ("summary", "{n}"),
                    ("summary", "{from}"),
                    ("summary", "{to}"),
                    ("summary", "{kind}"),
                    ("gaps", "{n}"),
                    ("skipped", "{notes}"),
                    ("polar_found", "{lo}"),
                    ("polar_found", "{hi}"),
                    ("polar_found", "{n}"),
                    ("angles_found", "{from}"),
                    ("angles_found", "{to}"),
                    ("angles_found", "{n}"),
                    ("ldc_summary", "{peak}"),
                    ("ldc_summary", "{lor}"),
                    ("ldc_summary", "{dff}"),
                ],
            ),
            (
                "ui.observer",
                &[
                    "setting",
                    "v2",
                    "v10",
                    "compliance_note",
                    "der_note",
                    "card_title",
                    "ler2",
                    "ler10",
                    "delta",
                    "explain",
                    "calc_note",
                    "panel_title",
                    "hours",
                    "reference",
                    "ref_a",
                    "ref_fl",
                    "ref_none",
                    "u0_req",
                    "baseline",
                    "gross",
                    "net",
                    "col_equiv",
                    "equiv_note",
                    "col_layout",
                    "layout_none",
                    "u0_held",
                    "col_dim",
                    "dim_note",
                    "col_aecld",
                    "aecld_value",
                    "bounds",
                    "no_spectrum",
                    "synthesized",
                    "em10",
                    "report_include",
                    "street_label",
                    "street_note",
                    "per_km",
                    "energy_base",
                    "col_energy",
                    "energy_value",
                    "class_values",
                    "no_luminaire",
                ],
                &[
                    ("explain", "{d}"),
                    ("baseline", "{a}"),
                    ("baseline", "{n}"),
                    ("baseline", "{p}"),
                    ("net", "{ref}"),
                    ("layout_value", "{cols}"),
                    ("layout_value", "{lux}"),
                    ("layout_value", "{n}"),
                    ("layout_value", "{rows}"),
                    ("layout_value", "{u0}"),
                    ("aecld_value", "{pct}"),
                    ("aecld_value", "{v}"),
                    ("synthesized", "{cct}"),
                    ("em10", "{e}"),
                    ("per_km", "{n}"),
                    ("per_km", "{p}"),
                    ("energy_base", "{v}"),
                    ("energy_value", "{pct}"),
                    ("energy_value", "{v}"),
                    ("class_values", "{class}"),
                    ("class_values", "{e10}"),
                    ("class_values", "{emin10}"),
                    ("class_values", "{emin}"),
                    ("class_values", "{e}"),
                ],
            ),
            (
                "ui.weighting_compare",
                &[
                    "filter_yellow",
                    "filter_orange",
                    "filter_red",
                    "filter_lp",
                    "filter_sp",
                    "filter_bp",
                    "filter_lp_custom",
                    "filter_sp_custom",
                    "filter_bp_custom",
                    "filter_measured",
                    "filter_ideal_note",
                    "filter_cut_label",
                    "filter_from_label",
                    "filter_to_label",
                    "paste_add_plain",
                    "missing_template",
                    "no_spectrum",
                    "mode_compare",
                    "title",
                    "intro",
                    "curve",
                    "add_source",
                    "group_builtin",
                    "group_luminaire",
                    "group_templates",
                    "load_file",
                    "paste",
                    "src_a",
                    "src_bb",
                    "src_bblp",
                    "bb_temp",
                    "bb_note",
                    "cut",
                    "cut_note",
                    "origin_luminaire",
                    "col_ratio_base",
                    "sort_hint",
                    "filter_remove",
                    "filter_title",
                    "filter_hint",
                    "filter_load",
                    "filter_outside",
                    "placeholder_item",
                    "paste_add",
                    "paste_hint",
                    "not_spectrum",
                    "chart_spectra",
                    "chart_weighted",
                    "link_copied",
                    "note_fixed",
                ],
                &[
                    ("filter_yellow", "{cut}"),
                    ("filter_orange", "{cut}"),
                    ("filter_red", "{cut}"),
                    ("filter_lp", "{cut}"),
                    ("filter_sp", "{cut}"),
                    ("filter_bp", "{from}"),
                    ("filter_bp", "{to}"),
                    ("src_bb", "{t}"),
                    ("src_bblp", "{cut}"),
                    ("src_bblp", "{t}"),
                    ("src_luminaire", "{name}"),
                    ("behind", "{filter}"),
                    ("behind", "{source}"),
                    ("origin_file", "{name}"),
                    ("col_ler", "{from}"),
                    ("col_ler", "{to}"),
                    ("filter_title", "{source}"),
                    ("filter_outside", "{from}"),
                    ("filter_outside", "{to}"),
                    ("placeholder_file", "{name}"),
                    ("placeholder_item", "{name}"),
                    ("placeholder_filter", "{name}"),
                    ("not_spectrum", "{name}"),
                    ("no_light", "{from}"),
                    ("no_light", "{to}"),
                ],
            ),
            (
                "dashboard.projects_overview",
                &[
                    "all_projects",
                    "title",
                    "note",
                    "col_contents",
                    "col_changed",
                    "contents",
                    "share_file",
                    "confirm_delete",
                    "link_copied",
                    "link_too_big",
                    "link_imported",
                    "link_broken",
                    "share_unsupported",
                    "none",
                    "import",
                ],
                &[
                    ("contents", "{c}"),
                    ("contents", "{l}"),
                    ("contents", "{s}"),
                    ("confirm_delete", "{name}"),
                    ("link_copied", "{name}"),
                    ("link_too_big", "{kb}"),
                    ("link_too_big", "{name}"),
                    ("link_imported", "{name}"),
                ],
            ),
            (
                "ui.spectrum_attach",
                &[
                    "title",
                    "question",
                    "alone",
                    "cancel",
                    "attached",
                    "failed",
                    "lab_attach",
                    "lab_hint",
                ],
                &[
                    ("question", "{file}"),
                    ("question", "{luminaire}"),
                    ("attach", "{luminaire}"),
                    ("attached", "{file}"),
                    ("attached", "{luminaire}"),
                    ("attached_local", "{file}"),
                    ("failed", "{error}"),
                    ("lab_luminaire", "{name}"),
                ],
            ),
            (
                "goniosim.view",
                &[
                    "engine",
                    "diagram",
                    "camera",
                    "cam_corner",
                    "cam_top",
                    "cam_floor",
                    "cam_close",
                    "render_hint",
                    "rays_title",
                    "rays_open",
                    "rays_note",
                    "rays_remove",
                    "gpu_failed",
                    "sample",
                    "returned",
                    "filter_unused",
                ],
                &[
                    ("rays_info", "{total}"),
                    ("rays_info", "{n}"),
                    ("rays_info", "{lm}"),
                    ("rays_info", "{kind}"),
                ],
            ),
            (
                "zonal_designer.weighting",
                &[
                    "open",
                    "title",
                    "weighted",
                    "weighted_photons",
                    "edi",
                    "direct",
                    "with_reflections",
                    "at",
                    "note",
                    "remove",
                ],
                &[
                    ("title", "{curve}"),
                    ("edi", "{der}"),
                    ("at", "{direct}"),
                    ("at", "{total}"),
                ],
            ),
            (
                "goniosim.spectral",
                &[
                    "title",
                    "use_spectrum",
                    "no_spectrum",
                    "rays_colour",
                    "filter_title",
                    "filter_hint",
                    "cpu_note",
                    "weighting_title",
                    "weighting_none",
                    "zones_note",
                    "open_editor",
                ],
                &[
                    ("rays_colour", "{what}"),
                    ("colour_single", "{nm}"),
                    ("colour_per_ray", "{from}"),
                    ("colour_per_ray", "{to}"),
                    ("colour_tables", "{n}"),
                    ("filter_points", "{n}"),
                    ("filter_invalid", "{why}"),
                    ("weighting_total", "{ratio}"),
                ],
            ),
            (
                "ui.weighting",
                &[
                    "name_ppix",
                    "name_melanopic",
                    "name_s_cone",
                    "name_m_cone",
                    "name_l_cone",
                    "name_rhodopic",
                    "name_scotopic",
                    "name_blue_light_hazard",
                    "name_aphakic_hazard",
                    "name_rayleigh",
                    "name_mccree",
                    "group_vision",
                    "group_health",
                    "group_dark_sky",
                    "group_plants",
                    "group_custom",
                    "kind_action",
                    "kind_sensitivity",
                    "kind_hazard",
                    "kind_physical",
                    "ref_a",
                    "ref_none",
                    "basis_energy",
                    "basis_photon",
                    "der_note",
                    "der_s_cone",
                    "der_m_cone",
                    "der_l_cone",
                    "der_rhodopic",
                    "der_melanopic",
                    "extra_title",
                    "none_note",
                    "m_hazard_mw_per_lm",
                    "m_ppf_per_lm",
                    "m_ppf_per_w",
                    "m_ypf_per_lm",
                    "m_pss",
                    "m_r_fr",
                    "hazard_note",
                    "rayleigh_note",
                    "name_nir",
                    "m_nir_mw_per_lm",
                    "m_red_nir_mw_per_lm",
                    "m_soret_mw_per_lm",
                    "nir_note",
                    "not_covered",
                    "general_note",
                    "pdf_busy",
                    "pdf_failed",
                    "report_curve",
                    "report_result",
                    "report_spectrum",
                    "report_sources",
                    "report_notes",
                    "report_references",
                    "report_generated",
                    "report_user_curve",
                    "permission_warning",
                    "name_uro3",
                    "permission_granted_note",
                    "subtab",
                    "title",
                    "intro",
                    "curve",
                    "ratio_label",
                    "ratio_note",
                    "bands_title",
                    "compared_range",
                    "zero_below",
                    "zero_above",
                    "zero_both",
                    "truncated",
                    "source_synth",
                    "source_sample",
                    "editor_hint",
                    "editor_example",
                    "invalid",
                    "err_order",
                    "err_narrow",
                    "save",
                    "copied",
                    "local_note",
                    "meta_changes",
                ],
                &[
                    ("der_value", "{ratio}"),
                    ("ratio_value", "{ratio}"),
                    ("compared_range", "{from}"),
                    ("compared_range", "{to}"),
                    ("zero_below", "{from}"),
                    ("zero_above", "{to}"),
                    ("not_covered", "{to}"),
                    ("not_covered", "{needs}"),
                    ("zero_both", "{from}"),
                    ("zero_both", "{to}"),
                    ("truncated", "{nm}"),
                    ("editor_hint", "{min}"),
                    ("editor_hint", "{from}"),
                    ("editor_hint", "{to}"),
                    ("points", "{n}"),
                    ("line_error", "{n}"),
                    ("line_error", "{why}"),
                    ("err_not_number", "{text}"),
                    ("err_fields", "{n}"),
                    ("err_order", "{wl}"),
                    ("err_order", "{prev}"),
                    ("err_negative", "{v}"),
                    ("err_few", "{n}"),
                    ("err_few", "{min}"),
                    ("err_narrow", "{min_from}"),
                    ("err_narrow", "{min_to}"),
                ],
            ),
            (
                "dashboard.projects",
                &[
                    "project",
                    "demo",
                    "untitled",
                    "my_files",
                    "new",
                    "save_as",
                    "export",
                    "delete",
                    "confirm_delete",
                    "demo_note",
                    "empty",
                    "import_error",
                    "counts",
                    "sensors_title",
                    "remove",
                    "clear_luminaires",
                    "name_hint",
                    "open_sensor",
                    "compare_hint",
                    "compare_selected",
                ],
                &[
                    ("confirm_delete", "{name}"),
                    ("import_error", "{name}"),
                    ("counts", "{l}"),
                    ("counts", "{s}"),
                    ("range", "{r}"),
                    ("range", "{h}"),
                    ("clear_luminaires", "{n}"),
                    ("compare_selected", "{a}"),
                    ("compare_selected", "{b}"),
                ],
            ),
            (
                "ui.sensor_compare",
                &[
                    "title",
                    "intro",
                    "need_two",
                    "mount",
                    "workplane",
                    "view_plan",
                    "view_height",
                    "view_room",
                    "motion",
                    "plan_note",
                    "angular_note",
                    "quality_note",
                    "height_x",
                    "height_y",
                    "measured",
                    "height_note",
                    "room_length",
                    "room_width",
                    "plan_for",
                    "price",
                    "row_covered",
                    "row_m2",
                    "row_cost",
                    "turned",
                    "not_reached",
                    "room_note",
                    "share",
                    "link_note",
                    "method",
                ],
                &[],
            ),
            (
                "ui.colour_quality",
                &[
                    "subtab",
                    "title",
                    "cvg_title",
                    "cvg_text",
                    "cvg_note",
                    "duv_title",
                    "black_body_line",
                    "measured",
                    "cct",
                    "cri_limit",
                    "method",
                    "ri_title",
                    "download",
                ],
                &[("cvg_note", "{rg}"), ("cri_limit", "{limit}")],
            ),
            (
                "ui.sensor",
                &[
                    "title",
                    "intro",
                    "demo",
                    "demo_note",
                    "derived",
                    "height_hint",
                    "nothing_detected",
                    "not_detected",
                    "planning",
                    "tangential",
                    "radial",
                    "presence",
                    "volume_ends",
                    "report",
                    "recognised",
                    "open_as_luminaire",
                ],
                &[
                    ("volume_ends", "{d}"),
                    ("derived", "{h}"),
                    ("recognised", "{name}"),
                ],
            ),
            (
                "zonal_designer.sensors",
                &[
                    "title",
                    "intro",
                    "no_files",
                    "placement",
                    "place_auto",
                    "along_length",
                    "along_width",
                    "plan_for",
                    "show_all",
                    "margin",
                    "mounting",
                    "auto_result",
                    "auto_failed",
                    "not_detected",
                    "summary",
                    "legend_area",
                    "energy_title",
                    "controls",
                    "spaces",
                    "hold_time",
                    "hours",
                    "hours_note",
                    "power",
                    "manual",
                    "with_sensors",
                    "saving",
                    "cond_hold",
                    "cond_group",
                    "cond_coverage",
                    "not_credited",
                    "method",
                    "move_title",
                    "move_poles",
                    "reset_moved",
                    "drag_hint",
                    "spacing_moved",
                    "outdoor_intro",
                    "on_poles",
                    "sensor_height",
                    "plane_ground",
                    "outdoor_method",
                    "outline_hint",
                    "outline_area",
                ],
                &[
                    ("outline_area", "{a}"),
                    ("outline_area", "{p}"),
                    ("moved", "{n}"),
                    ("mounting", "{h}"),
                    ("auto_result", "{n}"),
                    ("auto_result", "{nx}"),
                    ("auto_result", "{ny}"),
                    ("auto_result", "{pct}"),
                    ("auto_failed", "{n}"),
                    ("auto_failed", "{pct}"),
                    ("summary", "{n}"),
                    ("summary", "{a}"),
                    ("cond_group", "{a}"),
                    ("cond_coverage", "{min}"),
                    ("cond_coverage", "{pct}"),
                ],
            ),
        ];
        for code in OTHER_LOCALES {
            let loc = raw_locale(code);
            for (block, must_differ, placeholders) in blocks {
                let en_block = at(&en, block).and_then(|v| v.as_object()).unwrap();
                let loc_block = at(&loc, block)
                    .and_then(|v| v.as_object())
                    .unwrap_or_else(|| panic!("{code}: {block} missing"));
                for (key, en_val) in en_block {
                    let val = loc_block
                        .get(key)
                        .unwrap_or_else(|| panic!("{code}: {block}.{key} missing"));
                    match (en_val, val) {
                        (serde_json::Value::String(_), serde_json::Value::String(s)) => {
                            assert!(!s.trim().is_empty(), "{code}: {block}.{key} empty")
                        }
                        (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
                            assert_eq!(a.len(), b.len(), "{code}: {block}.{key} length");
                            assert!(
                                b.iter()
                                    .all(|x| x.as_str().is_some_and(|s| !s.trim().is_empty())),
                                "{code}: {block}.{key} has empty entries"
                            );
                        }
                        _ => panic!("{code}: {block}.{key} has the wrong type"),
                    }
                }
                for key in must_differ {
                    assert_ne!(
                        loc_block[*key], en_block[*key],
                        "{code}: {block}.{key} not translated (still English)"
                    );
                }
                for (key, ph) in placeholders {
                    let s = loc_block[*key].as_str().unwrap();
                    assert!(s.contains(ph), "{code}: {block}.{key} lost {ph}: {s}");
                }
            }
            // 16 hue names for the TM-30 bins, at least half of them translated.
            let hues = at(&loc, "ui.colour_quality.hues")
                .unwrap()
                .as_array()
                .unwrap();
            let en_hues = at(&en, "ui.colour_quality.hues")
                .unwrap()
                .as_array()
                .unwrap();
            assert_eq!(hues.len(), 16, "{code}: hues");
            let translated = hues.iter().zip(en_hues).filter(|(a, b)| a != b).count();
            assert!(
                translated >= 8,
                "{code}: only {translated}/16 hue names translated"
            );
            // Hue-shift legend now says radians, the dashboard tiles exist.
            for path in [
                "ui.spectral.hue_legend.rhs",
                "dashboard.features.colour_quality_title",
                "dashboard.features.colour_quality_desc",
                "dashboard.features.sensor_title",
                "dashboard.features.sensor_desc",
            ] {
                let v = at(&loc, path).and_then(|v| v.as_str()).unwrap_or("");
                assert!(!v.trim().is_empty(), "{code}: {path} empty");
                assert_ne!(
                    Some(v),
                    at(&en, path).and_then(|v| v.as_str()),
                    "{code}: {path} not translated"
                );
            }
        }
        // The deserialised struct sees the same values (no silent fallback).
        let de = Locale::for_code("de");
        assert_eq!(de.ui.colour_quality.title, "Farbqualität");
        assert_eq!(de.ui.colour_quality.hues.len(), 16);
        assert_eq!(de.dashboard.features.colour_quality_title, "Farbqualität");
        assert_eq!(de.zonal_designer.sensors.title, "Präsenzmelder");
        assert_eq!(de.zonal_designer.sensors.controls.len(), 6);
        assert_eq!(de.zonal_designer.sensors.spaces.len(), 9);
        // English struct defaults equal en.json (the fallback is the same text).
        let en_loc = Locale::for_code("en");
        assert_eq!(en_loc.zonal_designer.sensors, ZonalSensors::default());
        assert_eq!(en_loc.ui.sensor_compare, UiSensorCompare::default());
        assert_eq!(en_loc.dashboard.projects, DashboardProjects::default());
        assert_eq!(de.ui.sensor_compare.title, "Sensoren vergleichen");
    }

    #[test]
    fn test_language_from_code() {
        assert_eq!(Language::from_code("de"), Language::German);
        assert_eq!(Language::from_code("zh-CN"), Language::Chinese);
        assert_eq!(Language::from_code("fr"), Language::French);
        assert_eq!(Language::from_code("it"), Language::Italian);
        assert_eq!(Language::from_code("ru"), Language::Russian);
        assert_eq!(Language::from_code("es"), Language::Spanish);
        assert_eq!(Language::from_code("pt-BR"), Language::PortugueseBrazil);
        assert_eq!(Language::from_code("unknown"), Language::English);
    }

    #[test]
    fn test_for_code() {
        let locale = Locale::for_code("de");
        assert_eq!(locale.meta.code, "de");

        let locale_ru = Locale::for_code("ru");
        assert_eq!(locale_ru.meta.code, "ru");
    }

    #[test]
    fn test_all_languages() {
        let all = Language::all();
        assert_eq!(all.len(), 8);

        // Verify all languages can load their locale
        for lang in all {
            let locale = Locale::for_language(*lang);
            assert_eq!(locale.meta.code, lang.code());
        }
    }
}

/// Light scene (path-traced viewer) translations. Every field falls back to
/// English so an older locale file still renders the panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiLightScene {
    #[serde(default = "ls_intro_title")]
    pub intro_title: String,
    #[serde(default = "ls_intro_lead")]
    pub intro_lead: String,
    #[serde(default = "ls_intro_step1_title")]
    pub intro_step1_title: String,
    #[serde(default = "ls_intro_step1")]
    pub intro_step1: String,
    #[serde(default = "ls_intro_step2_title")]
    pub intro_step2_title: String,
    #[serde(default = "ls_intro_step2")]
    pub intro_step2: String,
    #[serde(default = "ls_intro_step3_title")]
    pub intro_step3_title: String,
    #[serde(default = "ls_intro_step3")]
    pub intro_step3: String,
    #[serde(default = "ls_intro_start")]
    pub intro_start: String,
    #[serde(default = "ls_intro_remember")]
    pub intro_remember: String,
    #[serde(default = "ls_help")]
    pub help: String,
    #[serde(default = "ls_hint_render")]
    pub hint_render: String,
    #[serde(default = "ls_hint_isolux")]
    pub hint_isolux: String,
    #[serde(default = "ls_hint_points")]
    pub hint_points: String,
    #[serde(default = "ls_refining")]
    pub refining: String,
    #[serde(default = "ls_complete")]
    pub complete: String,
    #[serde(default = "ls_measuring_points")]
    pub measuring_points: String,
    #[serde(default = "ls_step_scene")]
    pub step_scene: String,
    #[serde(default = "ls_step_view")]
    pub step_view: String,
    #[serde(default = "ls_step_placement")]
    pub step_placement: String,
    #[serde(default = "ls_light_camera")]
    pub light_camera: String,
    #[serde(default = "ls_advanced")]
    pub advanced: String,
    #[serde(default = "ls_scene_street")]
    pub scene_street: String,
    #[serde(default = "ls_scene_parking")]
    pub scene_parking: String,
    #[serde(default = "ls_scene_facade")]
    pub scene_facade: String,
    #[serde(default = "ls_scene_office")]
    pub scene_office: String,
    #[serde(default = "ls_desc_street")]
    pub desc_street: String,
    #[serde(default = "ls_desc_parking")]
    pub desc_parking: String,
    #[serde(default = "ls_desc_facade")]
    pub desc_facade: String,
    #[serde(default = "ls_desc_office")]
    pub desc_office: String,
    #[serde(default = "ls_mode_render")]
    pub mode_render: String,
    #[serde(default = "ls_mode_isolux")]
    pub mode_isolux: String,
    #[serde(default = "ls_mode_points")]
    pub mode_points: String,
    #[serde(default = "ls_mode_render_desc")]
    pub mode_render_desc: String,
    #[serde(default = "ls_mode_isolux_desc")]
    pub mode_isolux_desc: String,
    #[serde(default = "ls_mode_points_desc")]
    pub mode_points_desc: String,
    #[serde(default = "ls_isolines_on_photo")]
    pub isolines_on_photo: String,
    #[serde(default = "ls_legend_lines")]
    pub legend_lines: String,
    #[serde(default = "ls_col_grid")]
    pub col_grid: String,
    #[serde(default = "ls_col_em")]
    pub col_em: String,
    #[serde(default = "ls_col_emin")]
    pub col_emin: String,
    #[serde(default = "ls_col_uo")]
    pub col_uo: String,
    #[serde(default = "ls_measuring")]
    pub measuring: String,
    #[serde(default = "ls_stats_explain")]
    pub stats_explain: String,
    #[serde(default = "ls_mounting_height")]
    pub mounting_height: String,
    #[serde(default = "ls_height_above_floor")]
    pub height_above_floor: String,
    #[serde(default = "ls_ceiling_height")]
    pub ceiling_height: String,
    #[serde(default = "ls_distance_to_facade")]
    pub distance_to_facade: String,
    #[serde(default = "ls_tilt")]
    pub tilt: String,
    #[serde(default = "ls_aim_auto")]
    pub aim_auto: String,
    #[serde(default = "ls_rotation")]
    pub rotation: String,
    #[serde(default = "ls_luminaires")]
    pub luminaires: String,
    #[serde(default = "ls_spacing")]
    pub spacing: String,
    #[serde(default = "ls_layout_single")]
    pub layout_single: String,
    #[serde(default = "ls_layout_opposite")]
    pub layout_opposite: String,
    #[serde(default = "ls_layout_staggered")]
    pub layout_staggered: String,
    #[serde(default = "ls_facade_render")]
    pub facade_render: String,
    #[serde(default = "ls_facade_brick")]
    pub facade_brick: String,
    #[serde(default = "ls_person_for_scale")]
    pub person_for_scale: String,
    #[serde(default = "ls_cct_from_file")]
    pub cct_from_file: String,
    #[serde(default = "ls_cct")]
    pub cct: String,
    #[serde(default = "ls_haze")]
    pub haze: String,
    #[serde(default = "ls_exposure")]
    pub exposure: String,
    #[serde(default = "ls_glare")]
    pub glare: String,
    #[serde(default = "ls_bounces")]
    pub bounces: String,
    #[serde(default = "ls_reset_view")]
    pub reset_view: String,
    #[serde(default = "ls_restart")]
    pub restart: String,
    #[serde(default = "ls_restart_tip")]
    pub restart_tip: String,
    #[serde(default = "ls_nav_hint")]
    pub nav_hint: String,
    #[serde(default = "ls_compute")]
    pub compute: String,
    #[serde(default = "ls_per_pixel")]
    pub per_pixel: String,
    #[serde(default = "ls_per_point")]
    pub per_point: String,
    #[serde(default = "ls_per_frame")]
    pub per_frame: String,
    #[serde(default = "ls_samples_line")]
    pub samples_line: String,
    #[serde(default = "ls_cpu_note")]
    pub cpu_note: String,
    #[serde(default = "ls_no_webgpu")]
    pub no_webgpu: String,
    #[serde(default = "ls_starting")]
    pub starting: String,
    #[serde(default = "ls_waiting")]
    pub waiting: String,
    #[serde(default = "ls_summary")]
    pub summary: String,
    #[serde(default = "ls_scene_greenhouse")]
    pub scene_greenhouse: String,
    #[serde(default = "ls_desc_greenhouse")]
    pub desc_greenhouse: String,
    #[serde(default = "ls_canopy_height")]
    pub canopy_height: String,
    #[serde(default = "ls_photoperiod")]
    pub photoperiod: String,
    #[serde(default = "ls_ppfd_from_spd")]
    pub ppfd_from_spd: String,
    #[serde(default = "ls_ppfd_assumed")]
    pub ppfd_assumed: String,
    #[serde(default = "ls_mel_title")]
    pub mel_title: String,
    #[serde(default = "ls_mel_values")]
    pub mel_values: String,
    #[serde(default = "ls_mel_day_ok")]
    pub mel_day_ok: String,
    #[serde(default = "ls_mel_day_low")]
    pub mel_day_low: String,
    #[serde(default = "ls_mel_no_spd")]
    pub mel_no_spd: String,
    #[serde(default = "ls_mel_note")]
    pub mel_note: String,
    #[serde(default = "ls_mel_card_der")]
    pub mel_card_der: String,
    #[serde(default = "ls_mel_card_edi")]
    pub mel_card_edi: String,
    #[serde(default = "ls_mel_card_need")]
    pub mel_card_need: String,
    #[serde(default = "ls_mel_card_estimate")]
    pub mel_card_estimate: String,
    #[serde(default = "ls_dli")]
    pub dli: String,
    #[serde(default = "ls_dli_explain")]
    pub dli_explain: String,
    #[serde(default = "ls_hint_ppfd")]
    pub hint_ppfd: String,
    #[serde(default = "ls_unit_ppfd")]
    pub unit_ppfd: String,
    #[serde(default = "ls_step_sensors")]
    pub step_sensors: String,
    #[serde(default = "ls_sensors_desc")]
    pub sensors_desc: String,
    #[serde(default = "ls_sensor_file")]
    pub sensor_file: String,
    #[serde(default = "ls_sensor_none")]
    pub sensor_none: String,
    #[serde(default = "ls_sensor_load_demo")]
    pub sensor_load_demo: String,
    #[serde(default = "ls_sensor_count")]
    pub sensor_count: String,
    #[serde(default = "ls_sensor_height")]
    pub sensor_height: String,
    #[serde(default = "ls_sensor_motion")]
    pub sensor_motion: String,
    #[serde(default = "ls_control_together")]
    pub control_together: String,
    #[serde(default = "ls_control_nearest")]
    pub control_nearest: String,
    #[serde(default = "ls_idle_level")]
    pub idle_level: String,
    #[serde(default = "ls_idle_off")]
    pub idle_off: String,
    #[serde(default = "ls_move_objects")]
    pub move_objects: String,
    #[serde(default = "ls_move_hint")]
    pub move_hint: String,
    #[serde(default = "ls_reset_moves")]
    pub reset_moves: String,
    #[serde(default = "ls_status_detected")]
    pub status_detected: String,
    #[serde(default = "ls_status_idle")]
    pub status_idle: String,
    /// Checkbox: the sensors switch the luminaires.
    #[serde(default = "ls_sensor_dim")]
    pub sensor_dim: String,
    /// Under it, while off.
    #[serde(default = "ls_sensor_dim_off_note")]
    pub sensor_dim_off_note: String,
    /// Detection pill while the sensors only detect.
    #[serde(default = "ls_status_dim_off")]
    pub status_dim_off: String,
    #[serde(default = "ls_status_person")]
    pub status_person: String,
    #[serde(default = "ls_status_cars")]
    pub status_cars: String,
    #[serde(default = "ls_status_no_area")]
    pub status_no_area: String,
    #[serde(default = "ls_sensor_area")]
    pub sensor_area: String,
    #[serde(default = "ls_quality")]
    pub quality: String,
    #[serde(default = "ls_quality_quick")]
    pub quality_quick: String,
    #[serde(default = "ls_quality_balanced")]
    pub quality_balanced: String,
    #[serde(default = "ls_quality_high")]
    pub quality_high: String,
    #[serde(default = "ls_quality_desc_quick")]
    pub quality_desc_quick: String,
    #[serde(default = "ls_quality_desc_balanced")]
    pub quality_desc_balanced: String,
    #[serde(default = "ls_quality_desc_high")]
    pub quality_desc_high: String,
    #[serde(default = "ls_gpu_reset_note")]
    pub gpu_reset_note: String,
    #[serde(default = "ls_gpu_gone_note")]
    pub gpu_gone_note: String,
    #[serde(default = "ls_auto_quick")]
    pub auto_quick: String,
    #[serde(default = "ls_denoise")]
    pub denoise: String,
    #[serde(default = "ls_scene_planned")]
    pub scene_planned: String,
    #[serde(default = "ls_from_interior")]
    pub from_interior: String,
    #[serde(default = "ls_from_outdoor")]
    pub from_outdoor: String,
    #[serde(default = "ls_from_street")]
    pub from_street: String,
    #[serde(default = "ls_desc_planned")]
    pub desc_planned: String,
    #[serde(default = "ls_open_in_light_scene")]
    pub open_in_light_scene: String,
    #[serde(default = "ls_open_in_light_scene_tip")]
    pub open_in_light_scene_tip: String,
    #[serde(default = "ls_planned_mixed_note")]
    pub planned_mixed_note: String,
    #[serde(default = "ls_save_scene")]
    pub save_scene: String,
    #[serde(default = "ls_scene_name")]
    pub scene_name: String,
    #[serde(default = "ls_scene_saved")]
    pub scene_saved: String,
    #[serde(default = "ls_scene_unsaved")]
    pub scene_unsaved: String,
    #[serde(default = "ls_sensor_volume_3d")]
    pub sensor_volume_3d: String,
    #[serde(default = "ls_em_title")]
    pub em_title: String,
    #[serde(default = "ls_em_mode")]
    pub em_mode: String,
    #[serde(default = "ls_em_mode_desc")]
    pub em_mode_desc: String,
    #[serde(default = "ls_em_marks")]
    pub em_marks: String,
    #[serde(default = "ls_em_marks_off")]
    pub em_marks_off: String,
    #[serde(default = "ls_em_walk")]
    pub em_walk: String,
    #[serde(default = "ls_em_route")]
    pub em_route: String,
    #[serde(default = "ls_em_walk_at")]
    pub em_walk_at: String,
    #[serde(default = "ls_em_walk_play")]
    pub em_walk_play: String,
    #[serde(default = "ls_em_walk_pause")]
    pub em_walk_pause: String,
    #[serde(default = "ls_em_walk_exit")]
    pub em_walk_exit: String,
    #[serde(default = "ls_em_check_route")]
    pub em_check_route: String,
    #[serde(default = "ls_em_check_open")]
    pub em_check_open: String,
    #[serde(default = "ls_em_check_points")]
    pub em_check_points: String,
    #[serde(default = "ls_em_check_min")]
    pub em_check_min: String,
    #[serde(default = "ls_em_check_ratio")]
    pub em_check_ratio: String,
    #[serde(default = "ls_em_check_avg")]
    pub em_check_avg: String,
    #[serde(default = "ls_moon_title")]
    pub moon_title: String,
    #[serde(default = "ls_moon_on")]
    pub moon_on: String,
    #[serde(default = "ls_moon_desc")]
    pub moon_desc: String,
    #[serde(default = "ls_moon_date")]
    pub moon_date: String,
    #[serde(default = "ls_moon_time")]
    pub moon_time: String,
    #[serde(default = "ls_moon_full")]
    pub moon_full: String,
    #[serde(default = "ls_moon_place")]
    pub moon_place: String,
    #[serde(default = "ls_moon_pick")]
    pub moon_pick: String,
    #[serde(default = "ls_moon_north")]
    pub moon_north: String,
    #[serde(default = "ls_moon_lamps_off")]
    pub moon_lamps_off: String,
    #[serde(default = "ls_moon_readout")]
    pub moon_readout: String,
    #[serde(default = "ls_moon_below")]
    pub moon_below: String,
    #[serde(default = "ls_moon_indoor")]
    pub moon_indoor: String,
    #[serde(default = "ls_sun_readout")]
    pub sun_readout: String,
    #[serde(default = "ls_twilight_readout")]
    pub twilight_readout: String,
    #[serde(default = "ls_night_readout")]
    pub night_readout: String,
    #[serde(default = "ls_em_check_note")]
    pub em_check_note: String,
    #[serde(default = "ls_em_off_hint")]
    pub em_off_hint: String,
    #[serde(default = "ls_em_measure")]
    pub em_measure: String,
    #[serde(default = "ls_em_check_band")]
    pub em_check_band: String,
    #[serde(default = "ls_em_check_stairs")]
    pub em_check_stairs: String,
    #[serde(default = "ls_em_check_room")]
    pub em_check_room: String,
    #[serde(default = "ls_em_adapting")]
    pub em_adapting: String,
    #[serde(default = "ls_em_adapted")]
    pub em_adapted: String,
    #[serde(default = "ls_em_replay")]
    pub em_replay: String,
    #[serde(default = "ls_back_to_designer")]
    pub back_to_designer: String,
}

/// Attaching a separately downloaded spectrum file to the loaded
/// luminaire (`ui.spectrum_attach`): every missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSpectrumAttach {
    pub title: String,
    pub question: String,
    pub attach: String,
    pub alone: String,
    pub cancel: String,
    pub attached: String,
    pub attached_local: String,
    pub failed: String,
    pub lab_luminaire: String,
    pub lab_attach: String,
    pub lab_hint: String,
    pub spectral_attach: String,
}

impl Default for UiSpectrumAttach {
    fn default() -> Self {
        Self {
            title: "Spectrum file".into(),
            question: "Attach {file} to {luminaire}? The luminaire keeps its photometry and gets this spectrum for the spectral views, Spectrum Lab and the virtual goniometer.".into(),
            attach: "Attach to {luminaire}".into(),
            alone: "Open as spectrum only".into(),
            cancel: "Cancel".into(),
            attached: "Spectrum {file} attached to {luminaire}; it stays with the luminaire in the project.".into(),
            attached_local: "Spectrum {file} attached to {luminaire} for this session (the Demo project does not store it).".into(),
            failed: "Could not read the spectrum {file}: {error}".into(),
            lab_luminaire: "Spectrum of the luminaire ({name})".into(),
            lab_attach: "Attach a spectrum file…".into(),
            lab_hint: "Spectra (.spd, .csv, .spdx) are often a separate download next to the LDT or IES file. Attached, the spectrum stays with the luminaire in the project.".into(),
            spectral_attach: "Attach a spectrum file…".into(),
        }
    }
}

/// "Spectrum from a chart" (`ui.digitize`): an image, a pasted screenshot
/// or a datasheet PDF becomes a relative spectrum; every missing field falls
/// back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiDigitize {
    pub title: String,
    pub open_button: String,
    pub open_hint: String,
    /// The hint where screenshots cannot be pasted (the native apps).
    pub open_hint_files: String,
    pub reading: String,
    pub failed: String,
    pub page: String,
    pub box_hint: String,
    pub axes_found: String,
    pub axes_y: String,
    pub axes_missing: String,
    pub left_nm: String,
    pub right_nm: String,
    pub curves: String,
    pub no_curves: String,
    pub pick_hint: String,
    pub kind_vector: String,
    pub kind_raster: String,
    pub image_hint: String,
    pub first_tick: String,
    pub last_tick: String,
    pub mode: String,
    pub mode_auto: String,
    pub mode_fill: String,
    pub mode_line: String,
    pub colour_any: String,
    pub colour_picked: String,
    pub box_clear: String,
    pub trace: String,
    pub cancel: String,
    pub name: String,
    pub manufacturer: String,
    pub source: String,
    pub source_page: String,
    pub saved_note: String,
    pub attach: String,
    pub attach_title: String,
    pub load_alone: String,
    pub download_spdx: String,
    pub download_spd: String,
    pub peaks: String,
    pub no_peaks: String,
    pub summary: String,
    pub gaps: String,
    pub skipped: String,
    pub attach_project: String,
    pub attach_button: String,
    pub save_project: String,
    pub kind_spectrum: String,
    pub kind_ldc: String,
    pub polar_found: String,
    pub angles_found: String,
    pub ldc_missing: String,
    pub plane_c0: String,
    pub plane_c90: String,
    pub plane_none: String,
    pub unit: String,
    pub unit_auto: String,
    pub unit_relative: String,
    pub unit_cdklm: String,
    pub unit_cd: String,
    pub lamp_flux: String,
    pub power: String,
    pub ldc_summary: String,
    pub sym_rotational: String,
    pub sym_two: String,
    pub save_luminaire: String,
    pub open_editor: String,
    pub download_ldt: String,
    pub ldc_picture_note: String,
    pub ldc_note: String,
    pub first_angle: String,
    pub last_angle: String,
    pub title_ldc: String,
    pub kind_data: String,
    pub title_data: String,
    pub data_hint: String,
    pub data_none: String,
    pub data_picture: String,
    pub data_found: String,
    pub data_use_ldc: String,
    pub data_use_spectrum: String,
    pub data_note: String,
    pub field_name: String,
    pub field_manufacturer: String,
    pub field_article: String,
    pub field_flux: String,
    pub field_power: String,
    pub field_efficacy: String,
    pub field_cct: String,
    pub field_cri: String,
    pub field_beam: String,
    pub field_length: String,
    pub field_width: String,
    pub field_height: String,
    pub field_diameter: String,
    pub field_weight: String,
    pub field_ip: String,
    pub field_ik: String,
    pub field_class: String,
    pub field_voltage: String,
    pub field_lifetime: String,
    pub field_ugr: String,
    pub field_base: String,
    pub field_lamps: String,
    pub data_ocr_button: String,
    pub data_ocr_size: String,
    pub data_ocr_loading: String,
    pub data_ocr_reading: String,
    pub data_ocr_failed: String,
    pub data_ocr_done: String,
    pub data_ocr_note: String,
    pub ocr_auto: String,
    pub field_peak: String,
    pub field_dominant: String,
    pub field_fwhm: String,
    pub field_x: String,
    pub field_y: String,
    pub field_duv: String,
    pub field_rf: String,
    pub field_rg: String,
    pub field_ri: String,
    pub field_pf: String,
    pub field_current: String,
    pub field_sp: String,
    pub field_radiant: String,
    pub ticks_button: String,
    pub ticks_reading: String,
    pub ticks_read: String,
    pub ticks_unread: String,
    /// The open button and its hint for every kind (the native apps: a
    /// spectrum, a light distribution or a datasheet's values).
    pub open_any: String,
    pub open_hint_any: String,
    /// Before the choice of the plane pair a click on the chart fills.
    pub tap_picks: String,
}

impl Default for UiDigitize {
    fn default() -> Self {
        Self {
            title: "Spectrum from a chart".into(),
            open_button: "📈 Spectrum from a chart (image or PDF)…".into(),
            open_hint: "A datasheet PDF or an image of the spectrum chart; a screenshot can also be pasted with Ctrl+V / ⌘V.".into(),
            open_hint_files: "A datasheet PDF or a picture of the spectrum chart (PNG, JPEG, WebP); a file can also be dropped here.".into(),
            open_any: "📂 Open a datasheet PDF or a chart picture…".into(),
            open_hint_any: "A datasheet PDF, or a picture of a chart (PNG, JPEG, WebP); a file can also be dropped here.".into(),
            tap_picks: "A click on the chart picks".into(),
            reading: "Reading the file…".into(),
            failed: "The file could not be read: {error}".into(),
            page: "Page {n} of {total}".into(),
            box_hint: "Drag a box around the chart, axis numbers included.".into(),
            axes_found: "Axes from the numbers: {from}–{to} nm ({n} numbers)".into(),
            axes_y: "values {lo}–{hi}".into(),
            axes_missing: "No axis numbers in the box. Wavelength at the left and right edge of the box:".into(),
            left_nm: "Left edge (nm)".into(),
            right_nm: "Right edge (nm)".into(),
            curves: "Curves in the box".into(),
            no_curves: "No curve found in the box.".into(),
            pick_hint: "Choose a colour, or click on the curve in the picture.".into(),
            kind_vector: "drawn curve (exact)".into(),
            kind_raster: "picture of the curve".into(),
            image_hint: "The axes and ticks are detected in the picture. Enter the wavelength printed at the first and last x-axis tick; drag a box to use part of the picture, click on a curve to follow its colour.".into(),
            first_tick: "First tick (nm)".into(),
            last_tick: "Last tick (nm)".into(),
            mode: "Curve".into(),
            mode_auto: "Auto".into(),
            mode_fill: "Filled area".into(),
            mode_line: "Line".into(),
            colour_any: "Colour: detected".into(),
            colour_picked: "Colour: picked".into(),
            box_clear: "Whole picture".into(),
            trace: "Trace curve".into(),
            cancel: "Cancel".into(),
            name: "Name".into(),
            manufacturer: "Manufacturer".into(),
            source: "Source".into(),
            source_page: "{file}, page {n}".into(),
            saved_note: "Saved as a digitized relative spectrum (peak 1), not a measurement.".into(),
            attach: "Attach to {name}".into(),
            attach_title: "Store the spectrum on the loaded luminaire so the spectral views, Spectrum Lab and tracing use it".into(),
            load_alone: "Load as spectrum only".into(),
            download_spdx: "Download .spdx (IES TM-27)".into(),
            download_spd: "Download .spd".into(),
            peaks: "Peaks: {peaks}".into(),
            no_peaks: "No distinct peaks".into(),
            summary: "{n} values, {from}–{to} nm, from the {kind}".into(),
            gaps: "{n} nm without the curve were bridged by straight lines.".into(),
            skipped: "Not read on this page: {notes}".into(),
            attach_project: "Attach to".into(),
            attach_button: "Attach".into(),
            save_project: "Save in the project as a spectrum".into(),
            kind_spectrum: "Spectrum".into(),
            kind_ldc: "Light distribution".into(),
            polar_found: "Polar diagram: rings {lo}–{hi} ({n} numbers)".into(),
            angles_found: "Angles from the numbers: {from}–{to}° ({n} numbers)".into(),
            ldc_missing: "No polar rings or angle numbers in the box.".into(),
            plane_c0: "C0–C180".into(),
            plane_c90: "C90–C270 (optional)".into(),
            plane_none: "none".into(),
            unit: "Intensity".into(),
            unit_auto: "automatic".into(),
            unit_relative: "relative (%)".into(),
            unit_cdklm: "cd/klm".into(),
            unit_cd: "cd".into(),
            lamp_flux: "Luminous flux (lm)".into(),
            power: "Power (W)".into(),
            ldc_summary: "Peak {peak} cd/klm, LOR {lor} %, downward {dff} %".into(),
            sym_rotational: "One curve: rotationally symmetric, both sides averaged.".into(),
            sym_two: "Two curves: C0, C90, C180, C270 as drawn, the planes between interpolated.".into(),
            save_luminaire: "Save in the project as a luminaire".into(),
            open_editor: "Open in the editor".into(),
            download_ldt: "Download .ldt".into(),
            ldc_picture_note: "In a picture: an intensity chart over the angle (Cartesian); polar diagrams need the PDF.".into(),
            ldc_note: "Digitized light distribution: typical values from a datasheet graphic, not a measurement.".into(),
            first_angle: "First tick (°)".into(),
            last_angle: "Last tick (°)".into(),
            title_ldc: "Light distribution from a chart".into(),
            kind_data: "Data".into(),
            title_data: "Luminaire data from a datasheet".into(),
            data_hint: "Everything the datasheet states, read from its text: click a value to see where it stands. The chosen values fill the light distribution and the spectrum.".into(),
            data_none: "No luminaire data found in the text of this PDF.".into(),
            data_picture: "A picture has no text to read: open the datasheet PDF.".into(),
            data_found: "{n} values on {pages} pages".into(),
            data_use_ldc: "Use for the light distribution".into(),
            data_use_spectrum: "Use for the spectrum".into(),
            data_note: "Read from the datasheet's text, not checked: compare each value with the sheet.".into(),
            field_name: "Product name".into(),
            field_manufacturer: "Manufacturer".into(),
            field_article: "Article number".into(),
            field_flux: "Luminous flux".into(),
            field_power: "Power".into(),
            field_efficacy: "Efficacy".into(),
            field_cct: "Colour temperature".into(),
            field_cri: "Colour rendering (Ra)".into(),
            field_beam: "Beam angle".into(),
            field_length: "Length".into(),
            field_width: "Width".into(),
            field_height: "Height".into(),
            field_diameter: "Diameter".into(),
            field_weight: "Weight".into(),
            field_ip: "IP code".into(),
            field_ik: "IK code".into(),
            field_class: "Protection class".into(),
            field_voltage: "Voltage".into(),
            field_lifetime: "Lifetime".into(),
            field_ugr: "UGR".into(),
            field_base: "Lamp base".into(),
            field_lamps: "Number of lamps".into(),
            data_ocr_button: "📖 Read the text of the picture".into(),
            data_ocr_size: "The text recognition (PaddleOCR PP-OCRv6 tiny, 6 MB) is downloaded once; nothing leaves the browser.".into(),
            data_ocr_loading: "Loading the text recognition (6 MB)…".into(),
            data_ocr_reading: "Reading the text…".into(),
            data_ocr_failed: "The text recognition failed: {error}".into(),
            data_ocr_done: "{n} lines read in {s} s".into(),
            data_ocr_note: "Read from the picture by text recognition: check each value, small print may be misread.".into(),
            ocr_auto: "📖 Read the text of pictures with text recognition (PaddleOCR neural network, runs in your browser, downloads 6 MB once)".into(),
            field_peak: "Peak wavelength".into(),
            field_dominant: "Dominant wavelength".into(),
            field_fwhm: "Spectral width (FWHM)".into(),
            field_x: "Chromaticity x".into(),
            field_y: "Chromaticity y".into(),
            field_duv: "Duv".into(),
            field_rf: "Fidelity Rf (TM-30)".into(),
            field_rg: "Gamut Rg (TM-30)".into(),
            field_ri: "Colour rendering R{n}".into(),
            field_pf: "Power factor".into(),
            field_current: "Current".into(),
            field_sp: "S/P ratio".into(),
            field_radiant: "Radiant flux".into(),
            ticks_button: "🔢 Read the axis labels".into(),
            ticks_reading: "Reading the axis labels…".into(),
            ticks_read: "✓ From the axis labels: first tick {first}, last tick {last} ({exact} of {n} labels read as printed). Check them.".into(),
            ticks_unread: "The axis labels could not be read: enter the first and last tick.".into(),
        }
    }
}

/// The photometric observer setting and the observer comparison
/// (`ui.observer`, method of Fryc et al. 2026): every missing field falls
/// back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiObserver {
    pub setting: String,
    pub v2: String,
    pub v10: String,
    pub method: String,
    pub compliance_note: String,
    pub der_note: String,
    pub card_title: String,
    pub ler2: String,
    pub ler10: String,
    pub delta: String,
    pub ratio: String,
    pub explain: String,
    pub calc_note: String,
    pub panel_title: String,
    pub hours: String,
    pub reference: String,
    pub ref_a: String,
    pub ref_fl: String,
    pub ref_none: String,
    pub u0_req: String,
    pub baseline: String,
    pub gross: String,
    pub net: String,
    pub col_scenario: String,
    pub col_delta: String,
    pub col_equiv: String,
    pub equiv_note: String,
    pub col_layout: String,
    pub layout_value: String,
    pub layout_none: String,
    pub u0_held: String,
    pub col_dim: String,
    pub dim_note: String,
    pub col_aecld: String,
    pub aecld_value: String,
    pub bounds: String,
    pub no_spectrum: String,
    pub synthesized: String,
    pub em10: String,
    pub report_include: String,
    pub street_label: String,
    pub street_note: String,
    pub per_km: String,
    pub energy_base: String,
    pub col_energy: String,
    pub energy_value: String,
    pub class_values: String,
    pub no_luminaire: String,
}

impl Default for UiObserver {
    fn default() -> Self {
        Self {
            setting: "Photometric observer".into(),
            v2: "CIE 2° standard observer (normative)".into(),
            v10: "CIE 10° supplementary observer (not used for compliance)".into(),
            method: "Method: Fryc I et al. (2026), Scientific Reports, doi:10.1038/s41598-026-79196-5.".into(),
            compliance_note: "Compliance is checked with the CIE 2° observer as the standards require. The 10° values are for comparison.".into(),
            der_note: "The α-opic DER and the S/P ratio stay on the 2° observer, as their definitions require.".into(),
            card_title: "Photometric observer: 2° and 10°".into(),
            ler2: "LER, 2° observer".into(),
            ler10: "LER10, 10° observer".into(),
            delta: "δΦv (observer difference)".into(),
            ratio: "R = LER10 / LER".into(),
            explain: "Luminous flux of the same spectrum is {d} % lower under the 2° observer than under the 10° observer.".into(),
            calc_note: "A calculated difference between two observer weightings of the same light, not a change of the light and not a statement about perception.".into(),
            panel_title: "Observer comparison".into(),
            hours: "Annual operating time t (h/yr)".into(),
            reference: "Reference source (net scenario)".into(),
            ref_a: "CIE illuminant A".into(),
            ref_fl: "CCT-matched CIE fluorescent illuminant".into(),
            ref_none: "none".into(),
            u0_req: "Required U₀ for whole-luminaire layouts".into(),
            baseline: "Baseline (2° design): {n} luminaires × {p} W, AECLD {a} kWh·m⁻²·yr⁻¹".into(),
            gross: "Gross: numerical target kept, checked with the 10° observer".into(),
            net: "Net: target converted with {ref}".into(),
            col_scenario: "Scenario".into(),
            col_delta: "δΦv".into(),
            col_equiv: "Flux-equivalent count".into(),
            equiv_note: "flux-equivalent, not a buildable layout".into(),
            col_layout: "Whole-luminaire layout".into(),
            layout_value: "{n} ({rows} × {cols}), {lux} lx (2°), U₀ {u0}".into(),
            layout_none: "no regular layout within reach".into(),
            u0_held: "The design itself reaches U₀ {u}, below the required {req}; the whole-luminaire layouts are held to the design's value.".into(),
            col_dim: "Dimming alternative x".into(),
            dim_note: "drive fraction x = 1 − δΦv/100: a first-order approximation that assumes constant driver efficiency and constant LER10, as the paper states".into(),
            col_aecld: "ΔAECLD (calculated difference)".into(),
            aecld_value: "{v} kWh·m⁻²·yr⁻¹ ({pct} %)".into(),
            bounds: "Gross and net are bounds. Which reference applies depends on how the target was originally established.".into(),
            no_spectrum: "The comparison needs the luminaire's spectrum: attach a spectrum file, or give the lamp a colour temperature.".into(),
            synthesized: "Spectrum synthesized from the colour temperature ({cct} K): approximate.".into(),
            em10: "Under the 10° observer: {e} lx".into(),
            report_include: "In the PDF report".into(),
            street_label: "Method of Fryc et al. 2026 applied to road lighting by Candelabra.".into(),
            street_note: "Road lighting is designed for photopic values in EN 13201. Mesopic effects are not part of this comparison.".into(),
            per_km: "{n} luminaires per km × {p} W".into(),
            energy_base: "Energy (2° design): {v} kWh·km⁻¹·yr⁻¹".into(),
            col_energy: "ΔE per km (calculated difference)".into(),
            energy_value: "{v} kWh·km⁻¹·yr⁻¹ ({pct} %)".into(),
            class_values: "Class {class}: Ē {e} lx, Emin {emin} lx with the 2° observer · {e10} lx, {emin10} lx with the 10° observer".into(),
            no_luminaire: "Open a luminaire in the editor first; the comparison uses its spectrum.".into(),
        }
    }
}

/// Spectral weighting → "Compare sources" (`ui.weighting_compare`): every
/// missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiWeightingCompare {
    pub mode_one: String,
    pub mode_compare: String,
    pub title: String,
    pub intro: String,
    pub curve: String,
    pub curve_draft: String,
    pub add_source: String,
    pub group_builtin: String,
    pub group_luminaire: String,
    pub group_project: String,
    pub group_templates: String,
    pub load_file: String,
    pub paste: String,
    pub src_a: String,
    pub src_bb: String,
    pub src_bblp: String,
    pub src_luminaire: String,
    pub behind: String,
    pub bb_temp: String,
    pub bb_note: String,
    pub cut: String,
    pub cut_note: String,
    pub origin_builtin: String,
    pub origin_luminaire: String,
    pub origin_project: String,
    pub origin_custom: String,
    pub origin_template: String,
    pub origin_file: String,
    pub col_show: String,
    pub col_source: String,
    pub col_ratio_a: String,
    pub col_ratio_base: String,
    pub col_ler: String,
    pub col_below: String,
    pub col_mid: String,
    pub col_above: String,
    pub col_peak: String,
    pub col_dominant: String,
    pub col_baseline: String,
    pub sort_hint: String,
    pub filter_add: String,
    pub filter_remove: String,
    pub filter_title: String,
    pub filter_hint: String,
    pub filter_load: String,
    pub filter_percent: String,
    pub filter_fraction: String,
    pub filter_outside: String,
    pub apply: String,
    pub cancel: String,
    pub remove: String,
    pub max_sources: String,
    pub placeholder_file: String,
    pub placeholder_item: String,
    pub placeholder_filter: String,
    pub paste_name: String,
    pub paste_add: String,
    pub paste_hint: String,
    pub not_spectrum: String,
    pub no_light: String,
    pub chart_spectra: String,
    pub chart_weighted: String,
    pub axis_relative: String,
    pub axis_curve: String,
    pub export_csv: String,
    pub share: String,
    pub link_copied: String,
    pub note_fixed: String,
    pub col_ratio_d65: String,
    pub filter_template: String,
    pub filter_yellow: String,
    pub filter_orange: String,
    pub filter_red: String,
    pub filter_lp: String,
    pub filter_sp: String,
    pub filter_bp: String,
    pub filter_lp_custom: String,
    pub filter_sp_custom: String,
    pub filter_bp_custom: String,
    pub filter_measured: String,
    pub filter_ideal_note: String,
    pub filter_cut_label: String,
    pub filter_from_label: String,
    pub filter_to_label: String,
    /// "Add" of a typed spectrum where there is no project to keep it in.
    pub paste_add_plain: String,
    pub missing_template: String,
    pub no_spectrum: String,
}

impl Default for UiWeightingCompare {
    fn default() -> Self {
        Self {
            mode_one: "One source".into(),
            mode_compare: "Compare sources".into(),
            title: "Compare light sources".into(),
            intro: "Up to 6 sources with one weighting curve. Each source's weighted dose per lux is compared with CIE illuminant A and with the baseline row.".into(),
            curve: "Weighting curve for all sources".into(),
            curve_draft: "Curve in the editor".into(),
            add_source: "Add a source…".into(),
            group_builtin: "Built-in references".into(),
            group_luminaire: "Loaded luminaire".into(),
            group_project: "In this project".into(),
            group_templates: "Templates with a spectrum".into(),
            load_file: "Load a spectrum file…".into(),
            paste: "Type or paste a spectrum…".into(),
            src_a: "Incandescent, CIE illuminant A (2856 K)".into(),
            src_bb: "Incandescent, blackbody {t} K".into(),
            src_bblp: "Incandescent, blackbody {t} K behind ideal long-pass {cut} nm".into(),
            src_luminaire: "Luminaire: {name}".into(),
            behind: "{source} behind {filter}".into(),
            bb_temp: "Blackbody temperature (K)".into(),
            bb_note: "Heat lamps and dimmed bulbs run cooler than 2856 K.".into(),
            cut: "Long-pass cut-off (nm)".into(),
            cut_note: "Ideal filter: 0 % below, 100 % above the cut-off. Real filters transmit less and have sloped edges.".into(),
            origin_builtin: "built-in".into(),
            origin_luminaire: "loaded luminaire".into(),
            origin_project: "project".into(),
            origin_custom: "custom".into(),
            origin_template: "template".into(),
            origin_file: "file {name}".into(),
            col_show: "Show".into(),
            col_source: "Source".into(),
            col_ratio_a: "× illuminant A".into(),
            col_ratio_base: "× baseline".into(),
            col_ler: "LER lm/W ({from}–{to} nm)".into(),
            col_below: "< 450 nm".into(),
            col_mid: "450–550 nm".into(),
            col_above: "> 550 nm".into(),
            col_peak: "Peak nm".into(),
            col_dominant: "Dominant nm".into(),
            col_baseline: "Baseline".into(),
            sort_hint: "Click a column heading to sort.".into(),
            filter_add: "＋ Filter".into(),
            filter_remove: "Remove the filter".into(),
            filter_title: "Filter for: {source}".into(),
            filter_hint: "A TM-27 .spdx file with spectral quantity \"transmittance\", or one point per line: wavelength in nm, transmittance 0–1 or 0–100 %.".into(),
            filter_load: "Load a filter file…".into(),
            filter_percent: "Values read as percent (0–100 %).".into(),
            filter_fraction: "Values read as 0–1.".into(),
            filter_outside: "Outside {from}–{to} nm the filter counts as opaque.".into(),
            apply: "Apply".into(),
            cancel: "Cancel".into(),
            remove: "Remove".into(),
            max_sources: "At most 6 sources.".into(),
            placeholder_file: "Load file {name}".into(),
            placeholder_item: "{name} is not in the current project".into(),
            placeholder_filter: "Load filter {name}".into(),
            paste_name: "Name".into(),
            paste_add: "Add and keep in the project".into(),
            paste_hint: "One point per line: wavelength in nm, relative value.".into(),
            not_spectrum: "{name}: no spectrum found in this file.".into(),
            no_light: "no light in {from}–{to} nm".into(),
            chart_spectra: "Spectra, each normalised to its peak (left axis), and the weighting curve (right axis)".into(),
            chart_weighted: "Weighted spectra at equal illuminance: the areas compare directly".into(),
            axis_relative: "relative".into(),
            axis_curve: "curve".into(),
            export_csv: "⬇ Table (CSV)".into(),
            share: "🔗 Copy link".into(),
            link_copied: "Link copied. Files loaded from disk travel only as their names.".into(),
            note_fixed: "Relative spectral weighting. Not a validated action spectrum and not medical advice.".into(),
            col_ratio_d65: "× D65".into(),
            filter_template: "Filter".into(),
            filter_yellow: "Yellow filter, ideal (long-pass {cut} nm)".into(),
            filter_orange: "Orange filter, ideal (long-pass {cut} nm)".into(),
            filter_red: "Red filter, ideal (long-pass {cut} nm)".into(),
            filter_lp: "ideal long-pass {cut} nm".into(),
            filter_sp: "ideal short-pass {cut} nm".into(),
            filter_bp: "ideal band-pass {from}–{to} nm".into(),
            filter_lp_custom: "Ideal long-pass, own cut-off…".into(),
            filter_sp_custom: "Ideal short-pass, own cut-off…".into(),
            filter_bp_custom: "Ideal band-pass, own edges…".into(),
            filter_measured: "Measured filter (file or text)…".into(),
            filter_ideal_note: "Ideal filter: 100 % in the pass band, 0 % outside, sharp edges. Real filters transmit less and have sloped edges.".into(),
            filter_cut_label: "Cut-off (nm)".into(),
            filter_from_label: "From (nm)".into(),
            filter_to_label: "To (nm)".into(),
            paste_add_plain: "Add".into(),
            missing_template: "{name} is not available here".into(),
            no_spectrum: "no measured spectrum".into(),
        }
    }
}

/// The "All projects" overview and project sharing
/// (`dashboard.projects_overview`): every missing field falls back to English.
/// The project editor (`dashboard.project_editor`): a project's luminaires,
/// spectra, documents, sensors and scenes; every missing field falls back
/// to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DashboardProjectEditor {
    pub edit: String,
    pub back: String,
    pub add_title: String,
    pub add_hint: String,
    pub add_button: String,
    pub luminaires: String,
    pub spectra: String,
    pub documents: String,
    pub sensors: String,
    pub scenes: String,
    pub floors: String,
    pub empty: String,
    pub col_name: String,
    pub col_spectrum: String,
    pub col_details: String,
    pub open: String,
    pub remove: String,
    pub remove_title: String,
    pub confirm_remove: String,
    pub no_spectrum: String,
    pub attach_file: String,
    pub from_document: String,
    pub from_new: String,
    pub remove_spectrum: String,
    pub download_spdx: String,
    pub download: String,
    pub digitize: String,
    pub digitize_again: String,
    pub attach_to: String,
    pub digitized_from: String,
    pub kind_pdf: String,
    pub kind_picture: String,
    pub doc_note: String,
    pub added: String,
    pub digitize_ldc: String,
    pub copy_to: String,
    pub link_into: String,
    pub to_new_project: String,
    pub linked_with: String,
    pub copied: String,
    pub linked: String,
    pub export_all: String,
    pub export_all_hint: String,
    pub gldf: String,
}

impl Default for DashboardProjectEditor {
    fn default() -> Self {
        Self {
            edit: "✎ Edit".into(),
            back: "← All projects".into(),
            add_title: "Add to this project".into(),
            add_hint: "Drop files here or choose them: luminaires (LDT, IES, TM-33, GLDF), sensors, spectra (.spd, .spdx, .csv), datasheet PDFs and chart pictures.".into(),
            add_button: "Choose files…".into(),
            luminaires: "Luminaires".into(),
            spectra: "Spectra".into(),
            documents: "Documents".into(),
            sensors: "Sensors".into(),
            scenes: "Light scenes".into(),
            floors: "Floors".into(),
            empty: "Nothing here yet.".into(),
            col_name: "Name".into(),
            col_spectrum: "Spectrum".into(),
            col_details: "Details".into(),
            open: "Open".into(),
            remove: "🗑".into(),
            remove_title: "Remove from the project".into(),
            confirm_remove: "Remove {name}?".into(),
            no_spectrum: "none".into(),
            attach_file: "Attach a file…".into(),
            from_document: "Digitize from…".into(),
            from_new: "a new PDF or picture…".into(),
            remove_spectrum: "Remove the spectrum".into(),
            download_spdx: "⬇ .spdx".into(),
            download: "⬇ Download".into(),
            digitize: "📈 Digitize a spectrum…".into(),
            digitize_again: "📈 Digitize again".into(),
            attach_to: "Attach to…".into(),
            digitized_from: "digitized from {doc}".into(),
            kind_pdf: "PDF".into(),
            kind_picture: "picture".into(),
            doc_note: "Documents stay in this browser and travel in the project file, not in share links.".into(),
            added: "Added: {names}".into(),
            digitize_ldc: "📐 Digitize a light distribution…".into(),
            copy_to: "📋 Copy to…".into(),
            link_into: "🔗 Link into…".into(),
            to_new_project: "➕ A new project".into(),
            linked_with: "🔗 Linked with: {projects}".into(),
            copied: "Copied to “{project}”.".into(),
            linked: "Linked into “{project}”: its name and spectrum stay the same in both.".into(),
            export_all: "⬇ All files (.zip)".into(),
            export_all_hint: "Every file of the project in one zip: luminaires (also as GLDF), their spectra, sensors, documents, scenes, floors, and the project file.".into(),
            gldf: "⬇ GLDF".into(),
        }
    }
}

/// The headings the app's tools stand under in a shell's navigation
/// (`dashboard.groups`); a missing one falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DashboardGroups {
    pub start: String,
    pub luminaire: String,
    pub analysis: String,
    pub design: String,
    pub tools: String,
}

impl Default for DashboardGroups {
    fn default() -> Self {
        Self {
            start: "Start".into(),
            luminaire: "Luminaire".into(),
            analysis: "Analysis".into(),
            design: "Planning".into(),
            tools: "Tools".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DashboardProjectsOverview {
    pub all_projects: String,
    pub title: String,
    pub note: String,
    pub col_name: String,
    pub col_contents: String,
    pub col_changed: String,
    pub contents: String,
    pub current: String,
    pub open: String,
    pub duplicate: String,
    pub export: String,
    pub share_file: String,
    pub share_link: String,
    pub delete: String,
    pub confirm_delete: String,
    pub link_copied: String,
    pub link_too_big: String,
    pub link_imported: String,
    pub link_broken: String,
    pub share_unsupported: String,
    pub close: String,
    pub none: String,
    pub new: String,
    pub import: String,
}

impl Default for DashboardProjectsOverview {
    fn default() -> Self {
        Self {
            all_projects: "All projects".into(),
            title: "Projects in this browser".into(),
            note: "Projects are kept in this browser only. To pass one on, share it as a file or, when it is small, as a link.".into(),
            col_name: "Name".into(),
            col_contents: "Contents".into(),
            col_changed: "Last change".into(),
            contents: "{l} luminaires · {s} sensors · {c} scenes · {f} floors".into(),
            current: "open".into(),
            open: "Open".into(),
            duplicate: "Duplicate".into(),
            export: "⬇ File".into(),
            share_file: "Share file…".into(),
            share_link: "🔗 Copy link".into(),
            delete: "Delete".into(),
            confirm_delete: "Delete \"{name}\"? Click again".into(),
            link_copied: "Link copied. Opening it adds a copy of \"{name}\" to that browser.".into(),
            link_too_big: "\"{name}\" is too large for a link ({kb} kB). Share the file instead.".into(),
            link_imported: "\"{name}\" opened from a link and kept as a project in this browser.".into(),
            link_broken: "This project link could not be read.".into(),
            share_unsupported: "This browser cannot share files; the file was downloaded instead.".into(),
            close: "Close".into(),
            none: "No projects yet. Open a file and one starts.".into(),
            new: "＋ New project".into(),
            import: "⬆ Open a project file".into(),
        }
    }
}

/// Spectral weighting in the spectral view (`ui.weighting`): every
/// missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiWeighting {
    pub subtab: String,
    pub title: String,
    pub intro: String,
    pub curve: String,
    pub curve_editor: String,
    pub saved_group: String,
    pub builtin_group: String,
    pub ratio_label: String,
    pub ratio_value: String,
    pub ratio_note: String,
    pub bands_title: String,
    pub band_short: String,
    pub band_mid: String,
    pub band_long: String,
    pub compared_range: String,
    pub zero_below: String,
    pub zero_above: String,
    pub zero_both: String,
    pub truncated: String,
    pub no_result: String,
    pub source_synth: String,
    pub source_sample: String,
    pub legend_spectrum: String,
    pub legend_curve: String,
    pub legend_product: String,
    pub editor_title: String,
    pub editor_hint: String,
    pub editor_example: String,
    pub points: String,
    pub invalid: String,
    pub line_error: String,
    pub err_not_number: String,
    pub err_fields: String,
    pub err_order: String,
    pub err_negative: String,
    pub err_few: String,
    pub err_narrow: String,
    pub err_zero: String,
    pub err_above_full: String,
    pub name_placeholder: String,
    pub save: String,
    pub saved: String,
    pub delete: String,
    pub load_file: String,
    pub copy: String,
    pub copied: String,
    pub local_note: String,
    pub meta_purpose: String,
    pub meta_source: String,
    pub meta_medium: String,
    pub meta_range: String,
    pub meta_licence: String,
    pub meta_changes: String,
    pub name_ppix: String,
    pub name_melanopic: String,
    pub name_s_cone: String,
    pub name_m_cone: String,
    pub name_l_cone: String,
    pub name_rhodopic: String,
    pub name_scotopic: String,
    pub name_blue_light_hazard: String,
    pub name_aphakic_hazard: String,
    pub name_rayleigh: String,
    pub name_par: String,
    pub name_mccree: String,
    pub name_phytochrome: String,
    pub group_vision: String,
    pub group_health: String,
    pub group_dark_sky: String,
    pub group_plants: String,
    pub group_custom: String,
    pub kind_action: String,
    pub kind_absorption: String,
    pub kind_sensitivity: String,
    pub kind_hazard: String,
    pub kind_physical: String,
    pub ref_a: String,
    pub ref_d65: String,
    pub ref_none: String,
    pub basis_energy: String,
    pub basis_photon: String,
    pub der_value: String,
    pub der_note: String,
    pub der_s_cone: String,
    pub der_m_cone: String,
    pub der_l_cone: String,
    pub der_rhodopic: String,
    pub der_melanopic: String,
    pub extra_title: String,
    pub none_note: String,
    pub m_sp_ratio: String,
    pub m_hazard_mw_per_lm: String,
    pub m_ppf_per_lm: String,
    pub m_ppf_per_w: String,
    pub m_ypf_per_lm: String,
    pub m_pss: String,
    pub m_r_fr: String,
    pub hazard_note: String,
    pub rayleigh_note: String,
    pub name_nir: String,
    pub m_nir_mw_per_lm: String,
    pub m_red_nir_mw_per_lm: String,
    pub m_soret_mw_per_lm: String,
    pub nir_note: String,
    pub not_covered: String,
    pub general_note: String,
    pub pdf: String,
    pub pdf_busy: String,
    pub pdf_failed: String,
    pub report_curve: String,
    pub report_result: String,
    pub report_spectrum: String,
    pub report_sources: String,
    pub report_notes: String,
    pub report_references: String,
    pub report_generated: String,
    pub report_user_curve: String,
    pub permission_warning: String,
    pub name_uro1: String,
    pub name_uro3: String,
    pub permission_granted_note: String,
    pub meta_attribution: String,
}

impl Default for UiWeighting {
    fn default() -> Self {
        Self {
            subtab: "Spectral weighting".into(),
            title: "Weighted dose".into(),
            intro: "How strongly this spectrum acts through a weighting curve: an action, absorption or sensitivity spectrum, e.g. the absorption of protoporphyrin IX, the α-opic action spectra of CIE S 026 or the photosynthetically active range. The dose per lux is compared with the curve's reference (CIE illuminant A or D65) at the same illuminance. A comparison of light sources, not a safety rating.".into(),
            curve: "Curve".into(),
            curve_editor: "Curve in the editor".into(),
            saved_group: "Saved on this device".into(),
            builtin_group: "Built-in".into(),
            ratio_label: "Weighted dose per lux".into(),
            ratio_value: "{ratio} × incandescent".into(),
            ratio_note: "CIE illuminant A = 1. Below 1: less weighted dose than incandescent light at the same illuminance; above 1: more.".into(),
            bands_title: "Where the dose comes from".into(),
            band_short: "below 450 nm".into(),
            band_mid: "450–550 nm".into(),
            band_long: "above 550 nm".into(),
            compared_range: "Source and illuminant A compared over {from}–{to} nm.".into(),
            zero_below: "Spectrum has no data below {from} nm. Treated as zero emission there.".into(),
            zero_above: "Spectrum has no data above {to} nm. Treated as zero emission there.".into(),
            zero_both: "Spectrum has no data below {from} nm and above {to} nm. Treated as zero emission there.".into(),
            truncated: "Spectrum ends at {nm} nm while still emitting. Result may be too low.".into(),
            no_result: "No result: the spectrum has no light where the curve has weight.".into(),
            source_synth: "This luminaire has no measured spectrum; the result is for a spectrum synthesized from its colour temperature.".into(),
            source_sample: "No luminaire with a spectrum is loaded; the result is for a sample LED spectrum.".into(),
            legend_spectrum: "Spectrum".into(),
            legend_curve: "Weighting curve".into(),
            legend_product: "Weighted spectrum".into(),
            editor_title: "Weighting curve".into(),
            editor_hint: "One point per line: wavelength in nm, then relative value, separated by comma, semicolon, tab or spaces. Lines starting with # are comments. At least {min} points from {from} to {to} nm.".into(),
            editor_example: "# Example only, not a measured spectrum.\n# One point per line: wavelength in nm, relative value\n380, 0.2\n405, 1.0\n430, 0.15\n500, 0.06\n540, 0.04\n580, 0.03\n630, 0.02\n700, 0.0\n".into(),
            points: "{n} points, {from}–{to} nm".into(),
            invalid: "Not valid yet; the last valid curve is shown.".into(),
            line_error: "Line {n}: {why}".into(),
            err_not_number: "\"{text}\" is not a number".into(),
            err_fields: "expected a wavelength and a value, found {n}".into(),
            err_order: "{wl} nm is not above the previous {prev} nm".into(),
            err_negative: "negative value {v}".into(),
            err_few: "{n} points, at least {min} needed".into(),
            err_narrow: "covers {from}–{to} nm, at least {min_from}–{min_to} nm needed".into(),
            err_zero: "every value is zero".into(),
            err_above_full: "transmittance {v} % is above 100 %".into(),
            name_placeholder: "Name of the curve".into(),
            save: "Save".into(),
            saved: "Saved on this device.".into(),
            delete: "Delete".into(),
            load_file: "Load file…".into(),
            copy: "Copy".into(),
            copied: "Copied: the resampled curve in 1 nm steps.".into(),
            local_note: "Curves stay on this device. Nothing you type or load is sent anywhere.".into(),
            meta_purpose: "For".into(),
            meta_source: "Source".into(),
            meta_medium: "Medium".into(),
            meta_range: "Range".into(),
            meta_licence: "Licence".into(),
            meta_changes: "Changes".into(),
            name_ppix: "Protoporphyrin IX absorbance".into(),
            name_melanopic: "Melanopic (CIE S 026)".into(),
            name_s_cone: "S-cone-opic (CIE S 026)".into(),
            name_m_cone: "M-cone-opic (CIE S 026)".into(),
            name_l_cone: "L-cone-opic (CIE S 026)".into(),
            name_rhodopic: "Rhodopic (CIE S 026)".into(),
            name_scotopic: "Scotopic V′(λ) (CIE 1951)".into(),
            name_blue_light_hazard: "Blue-light hazard function B(λ) (ICNIRP)".into(),
            name_aphakic_hazard: "Aphakic hazard function A(λ) (ICNIRP)".into(),
            name_rayleigh: "Rayleigh scattering λ⁻⁴".into(),
            name_par: "PAR, 400–700 nm photons".into(),
            name_mccree: "Quantum efficiency of photosynthesis (McCree 1972)".into(),
            name_phytochrome: "Phytochrome Pr / Pfr (Lagarias 1987)".into(),
            group_vision: "Vision and circadian".into(),
            group_health: "Health and safety".into(),
            group_dark_sky: "Dark sky".into(),
            group_plants: "Plants".into(),
            group_custom: "Custom".into(),
            kind_action: "action spectrum".into(),
            kind_absorption: "absorption".into(),
            kind_sensitivity: "sensitivity".into(),
            kind_hazard: "hazard function".into(),
            kind_physical: "physical".into(),
            ref_a: "× CIE illuminant A".into(),
            ref_d65: "× D65 (CIE S 026)".into(),
            ref_none: "no reference, absolute values".into(),
            basis_energy: "energy basis".into(),
            basis_photon: "photon basis".into(),
            der_value: "{ratio} × D65".into(),
            der_note: "CIE D65 = 1: equivalent daylight (D65) efficacy ratio as defined in CIE S 026.".into(),
            der_s_cone: "S-cone-opic DER".into(),
            der_m_cone: "M-cone-opic DER".into(),
            der_l_cone: "L-cone-opic DER".into(),
            der_rhodopic: "rhodopic DER".into(),
            der_melanopic: "melanopic DER".into(),
            extra_title: "Further values".into(),
            none_note: "This curve has no reference illuminant; its values are per lumen or per watt.".into(),
            m_sp_ratio: "S/P ratio".into(),
            m_hazard_mw_per_lm: "Hazard-weighted radiant power per lumen".into(),
            m_ppf_per_lm: "Photosynthetic photon flux per lumen".into(),
            m_ppf_per_w: "Photosynthetic photon flux per watt".into(),
            m_ypf_per_lm: "Yield photon flux (YPF) per lumen".into(),
            m_pss: "Phytochrome photostationary state (PSS)".into(),
            m_r_fr: "R:FR ratio (655–665 / 725–735 nm photons)".into(),
            hazard_note: "Spectral weighting only. Risk groups per IEC 62471 also need radiance, source size and exposure time, which this view does not assess.".into(),
            rayleigh_note: "Relative strength of molecular scattering in clear air. Indicates how strongly a spectrum contributes to skyglow; ignores aerosols and the eye's sensitivity.".into(),
            name_nir: "Near infrared 750–950 nm (after a preprint)".into(),
            m_nir_mw_per_lm: "Near-infrared radiant power per lumen (750–950 nm)".into(),
            m_red_nir_mw_per_lm: "Deep red and near infrared per lumen (670–900 nm)".into(),
            m_soret_mw_per_lm: "Violet-blue per lumen (Soret band, 420–450 nm)".into(),
            nir_note: "The bands follow Meihami et al. 2026, a bioRxiv preprint that has not been peer reviewed (doi:10.64898/2026.09.06.747571). It reports lower blood glucose in 12 men working at desk lamps with added 850 nm light and gives no action spectrum. The values say how much near-infrared radiation a source gives per lux, compared with incandescent light; they are no statement about health. 1 mW/lm is 1 mW/m² per lux.".into(),
            not_covered: "Spectrum ends at {to} nm; this curve needs data up to {needs} nm. The near infrared was not measured, so there is no result (unknown, not zero).".into(),
            general_note: "Relative spectral weighting. Not a validated action spectrum and not medical advice.".into(),
            pdf: "📄 PDF report".into(),
            pdf_busy: "Making the PDF…".into(),
            pdf_failed: "The PDF could not be made in the browser; the Typst source was saved instead (typst compile <file>.typ).".into(),
            report_curve: "Weighting curve".into(),
            report_result: "Result".into(),
            report_spectrum: "Spectrum".into(),
            report_sources: "Sources compared".into(),
            report_notes: "Notes".into(),
            report_references: "References".into(),
            report_generated: "Generated with Candelabra (candelabra.eu) and eulumdat-rs {version}".into(),
            report_user_curve: "{name}: curve entered by the user; no source given.".into(),
            permission_warning: "Redistribution permission for this data has been requested but not yet granted; it is included in this build only.".into(),
            name_uro1: "Uroporphyrin I (DMSO)".into(),
            name_uro3: "Uroporphyrin III (phosphate buffer)".into(),
            permission_granted_note: "Used with the permission of the data's authors; the licence wording is still to be confirmed. Included in this build only.".into(),
            meta_attribution: "Attribution".into(),
        }
    }
}

/// Colour-quality card (TM-30 vector graphic, Duv, CRI) in the spectral
/// view. Every field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiColourQuality {
    #[serde(default = "cq_subtab")]
    pub subtab: String,
    #[serde(default = "cq_title")]
    pub title: String,
    #[serde(default = "cq_cvg_title")]
    pub cvg_title: String,
    #[serde(default = "cq_cvg_text")]
    pub cvg_text: String,
    #[serde(default = "cq_cvg_note")]
    pub cvg_note: String,
    #[serde(default = "cq_duv_title")]
    pub duv_title: String,
    #[serde(default = "cq_magenta")]
    pub magenta: String,
    #[serde(default = "cq_green")]
    pub green: String,
    #[serde(default = "cq_black_body_line")]
    pub black_body_line: String,
    #[serde(default = "cq_measured")]
    pub measured: String,
    #[serde(default = "cq_cct")]
    pub cct: String,
    #[serde(default = "cq_duv")]
    pub duv: String,
    #[serde(default = "cq_rf_rg")]
    pub rf_rg: String,
    #[serde(default = "cq_ra")]
    pub ra: String,
    #[serde(default = "cq_r9")]
    pub r9: String,
    #[serde(default = "cq_re")]
    pub re: String,
    #[serde(default = "cq_cri_limit")]
    pub cri_limit: String,
    #[serde(default = "cq_method")]
    pub method: String,
    #[serde(default = "cq_ri_title")]
    pub ri_title: String,
    #[serde(default = "cq_download")]
    pub download: String,
    /// Names of the 16 TM-30 hue bins.
    #[serde(default = "cq_hues")]
    pub hues: Vec<String>,
}

impl Default for UiColourQuality {
    fn default() -> Self {
        Self {
            subtab: cq_subtab(),
            title: cq_title(),
            cvg_title: cq_cvg_title(),
            cvg_text: cq_cvg_text(),
            cvg_note: cq_cvg_note(),
            duv_title: cq_duv_title(),
            magenta: cq_magenta(),
            green: cq_green(),
            black_body_line: cq_black_body_line(),
            measured: cq_measured(),
            cct: cq_cct(),
            duv: cq_duv(),
            rf_rg: cq_rf_rg(),
            ra: cq_ra(),
            r9: cq_r9(),
            re: cq_re(),
            cri_limit: cq_cri_limit(),
            method: cq_method(),
            ri_title: cq_ri_title(),
            download: cq_download(),
            hues: cq_hues(),
        }
    }
}

fn cq_subtab() -> String {
    "Colour quality".into()
}
fn cq_title() -> String {
    "Colour quality".into()
}
fn cq_cvg_title() -> String {
    "TM-30 colour vector graphic.".into()
}
fn cq_cvg_text() -> String {
    "Dashed circle = reference. Outside = more saturated, inside = duller.".into()
}
fn cq_cvg_note() -> String {
    "Rg {rg} is an average over all hues. The shape shows where colours are pushed and pulled."
        .into()
}
fn cq_duv_title() -> String {
    "Duv: distance to the black-body line".into()
}
fn cq_magenta() -> String {
    "magenta".into()
}
fn cq_green() -> String {
    "green".into()
}
fn cq_black_body_line() -> String {
    "black-body line".into()
}
fn cq_measured() -> String {
    "measured".into()
}
fn cq_cct() -> String {
    "CCT".into()
}
fn cq_duv() -> String {
    "Duv".into()
}
fn cq_rf_rg() -> String {
    "TM-30 Rf / Rg".into()
}
fn cq_ra() -> String {
    "CRI Ra".into()
}
fn cq_r9() -> String {
    "CRI R9".into()
}
fn cq_re() -> String {
    "CRI Re (R1–R15)".into()
}
fn cq_cri_limit() -> String {
    "* CRI is only defined for |Duv| < {limit}.".into()
}
fn cq_method() -> String {
    "Calculated from the spectrum: ANSI/IES TM-30-20 (CIE 224:2017) and CIE 13.3.".into()
}
fn cq_ri_title() -> String {
    "Special colour rendering indices R1–R15".into()
}
fn cq_download() -> String {
    "Download card (SVG)".into()
}
fn cq_hues() -> Vec<String> {
    [
        "red",
        "red-orange",
        "orange",
        "yellow-orange",
        "yellow",
        "yellow-green",
        "green",
        "green",
        "cyan",
        "cyan",
        "blue",
        "blue",
        "blue-violet",
        "violet",
        "purple",
        "pink",
    ]
    .map(String::from)
    .to_vec()
}

/// Sensor comparison (Compare tab, "Sensors" mode). Missing keys fall back
/// to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSensorCompare {
    pub mode_luminaires: String,
    pub mode_sensors: String,
    pub title: String,
    pub intro: String,
    pub sensor_a: String,
    pub sensor_b: String,
    pub swap: String,
    pub need_two: String,
    pub drop_hint: String,
    pub open_files: String,
    pub mount: String,
    pub workplane: String,
    pub view_plan: String,
    pub view_polar: String,
    pub view_cartesian: String,
    pub view_height: String,
    pub view_room: String,
    pub motion: String,
    pub plan_note: String,
    pub angular_note: String,
    pub col_motion: String,
    pub col_plane: String,
    pub col_range: String,
    pub col_area: String,
    pub delta: String,
    pub not_detected: String,
    pub no_data: String,
    pub quality_note: String,
    pub heights: String,
    pub height_x: String,
    pub height_y: String,
    pub measured: String,
    pub height_note: String,
    pub room_length: String,
    pub room_width: String,
    pub plan_for: String,
    pub price: String,
    pub row_sensors: String,
    pub row_covered: String,
    pub row_overlap: String,
    pub row_m2: String,
    pub row_fo: String,
    pub row_cost: String,
    pub turned: String,
    pub not_reached: String,
    pub room_note: String,
    pub report: String,
    pub share: String,
    pub copied: String,
    pub link_note: String,
    pub method: String,
}

/// The app's top panel beside the File menu's texts (`ui.app_bar`): Help,
/// the language, where the menus go, what opening a file says; every missing
/// field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiAppBar {
    pub api_docs: String,
    pub help: String,
    pub help_tip: String,
    pub language: String,
    pub menus_menubar: String,
    pub menus_window: String,
    pub ies_rotated: String,
    pub no_luminaire: String,
    pub opened: String,
    pub open_failed: String,
    pub report_failed: String,
    pub version: String,
    pub show_at_start: String,
    /// The privacy policy's menu item and button.
    pub privacy: String,
    pub overview: String,
    pub overview_tip: String,
    pub info_tip: String,
    pub intensity_tip: String,
    pub ppfd_tip: String,
    pub projects_title: String,
    pub projects_note: String,
    pub edit_project: String,
    // the Demo project's luminaires, by kind
    pub demo_luminaires: String,
    pub demo_documents: String,
    pub demo_bim: String,
    pub demo_tests: String,
    /// The Demo project's GLDF and L3D files: their heading and names.
    pub demo_models: String,
    pub demo_gldf: String,
    pub demo_l3d: String,
    // the Mac's menu bar (standard titles)
    pub mac_hide: String,
    pub mac_hide_others: String,
    pub mac_show_all: String,
    pub mac_quit: String,
    pub mac_edit: String,
    pub mac_undo: String,
    pub mac_redo: String,
    pub mac_cut: String,
    pub mac_copy: String,
    pub mac_paste: String,
    pub mac_select_all: String,
    pub mac_window: String,
    pub mac_minimize: String,
    pub mac_zoom: String,
    /// The File menu: the luminaire as a GLDF container.
    pub gldf: String,
    pub showcase: String,
    pub showcase_intro: String,
    pub showcase_sample: String,
}

/// The globe of the native apps (`ui.globe`): geodb-rs's globe with a panel
/// to search places, list the cities around the centre and pick one; every
/// missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiGlobe {
    pub title: String,
    pub about: String,
    pub search: String,
    pub search_hint: String,
    pub found: String,
    pub none_found: String,
    pub around: String,
    pub centre: String,
    pub preparing: String,
    pub zone: String,
    pub dst_eu: String,
    pub dst_us: String,
    pub dst_south: String,
    pub dst_none: String,
    pub daylight: String,
    pub use_place: String,
    pub asking: String,
    pub credits: String,
    pub layers: String,
    pub map: String,
    pub map_none: String,
    pub shading: String,
    pub isohypses: String,
    pub coastlines: String,
    pub tiles_loading: String,
    pub tiles_shown: String,
    pub tiles_far: String,
    pub tiles_failed: String,
    pub tiles_note: String,
}

impl Default for UiGlobe {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("Globe"),
            about: s("The world on the globe of geodb-rs: search a city, a region or a country, or drag and zoom the globe; the cities around the centre of view are listed with their time zones."),
            search: s("Search a place"),
            search_hint: s("City, region or country"),
            found: s("Found"),
            none_found: s("Nothing found."),
            around: s("Around the centre of view"),
            centre: s("Centre of view: {lat}, {lon} · {alt} above the ground"),
            preparing: s("Preparing the globe…"),
            zone: s("Time zone {zone}: UTC{offset}, {dst}"),
            dst_eu: s("summer time as in Europe"),
            dst_us: s("daylight saving time as in North America"),
            dst_south: s("summer time of the southern hemisphere"),
            dst_none: s("no daylight saving time"),
            daylight: s("☀️ Daylight sky here"),
            use_place: s("✓ Use this place"),
            asking: s("{tool} asks for a place"),
            credits: s("Globe: geodb-rs · cities: dr5hn countries-states-cities database (CC BY 4.0) · coastlines: Natural Earth"),
            layers: s("Layers"),
            map: s("Detail map when zoomed in"),
            map_none: s("None (the globe's own picture)"),
            shading: s("Relief shading"),
            isohypses: s("Contour lines"),
            coastlines: s("Coastlines"),
            tiles_loading: s("Loading detail tiles…"),
            tiles_shown: s("Detail: level {level}, {m} m per pixel, {n} tiles"),
            tiles_far: s("Zoom in for the detail map."),
            tiles_failed: s("The detail tiles could not be loaded: {error}"),
            tiles_note: s("The tiles come from the map's service while you look; it learns which place you look at, nothing else."),
        }
    }
}

/// Candelabra Pro (`ui.pro`): the paid tools' screen; every missing field
/// falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPro {
    pub title: String,
    pub about: String,
    pub intro: String,
    pub once: String,
    pub unlock: String,
    pub unlock_for: String,
    pub restore: String,
    pub busy: String,
    pub bought: String,
    pub includes: String,
    pub reports: String,
    pub free_stays: String,
    pub tool_locked: String,
    pub report_locked: String,
    pub elsewhere: String,
}

impl Default for UiPro {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("Candelabra Pro"),
            about: s("Save, export and PDF reports from the planning tools and editors: one purchase, no subscription."),
            intro: s("Every tool is free to use and try. Candelabra Pro lets you take the work out: save and export from the designers, the editors and the digitizer (GLDF, L3D, IFC, plans, 3D models, tables) and make the PDF reports."),
            once: s("One purchase for Candelabra {version}, no subscription. It is yours on every device signed in with your account."),
            unlock: s("Unlock Candelabra Pro"),
            unlock_for: s("Unlock for {price}"),
            restore: s("Restore purchase"),
            busy: s("Asking the shop…"),
            bought: s("Candelabra Pro is unlocked. Thank you!"),
            includes: s("Saving and exporting from"),
            reports: s("PDF reports of every tool (the report of the spectral weighting is free)."),
            free_stays: s("Free as before: every tool to work and try with, saving luminaire files (LDT, IES, TM-33) and diagrams, the spectral tools with the weighting and its report, the quiz."),
            tool_locked: s("Saving and exporting from “{tool}” needs Candelabra Pro. The tool itself stays free to use."),
            report_locked: s("PDF reports are part of Candelabra Pro."),
            elsewhere: s("Candelabra Pro is sold in the store version of the app (Google Play). This copy cannot buy or unlock it; everything else works as there."),
        }
    }
}

/// The Skyglow demo in the native apps (`ui.skyglow`): its panel beside the
/// scene; every missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSkyglow {
    /// (the desktop app: the demo has a window of its own)
    pub window_note: String,
    pub open_window: String,
    pub scene: String,
    pub urban: String,
    pub sponza: String,
    pub bistro: String,
    pub vischering: String,
    pub keys_title: String,
    pub keys: String,
    pub missing: String,
    pub credits: String,
    pub photo: String,
    pub author: String,
    pub licence: String,
}

impl Default for UiSkyglow {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            window_note: s("The demo runs in a window of its own."),
            open_window: s("Open the demo's window"),
            scene: s("Scene"),
            urban: s("Urban street"),
            sponza: s("Sponza atrium"),
            bistro: s("Bistro exterior"),
            vischering: s("Burg Vischering"),
            keys_title: s("Keys"),
            keys: s("Space: polluting ↔ shielded lighting · W A S D, arrows: move and look · Q / E: up / down · right drag: look · scroll: zoom · R: reset the view · P: photometric solids · 1–4: scenes · Z: drawbridge (Burg Vischering) · [ ]: uplight % · - =: intensity · 9 0: haze"),
            missing: s("Not on this device (scene files missing): {scenes}"),
            credits: s("Credits of the Burg Vischering scene"),
            photo: s("Photo"),
            author: s("Author"),
            licence: s("Licence"),
        }
    }
}

/// The TM-25 ray viewer in the native apps (`ui.tm25`): its panel; every
/// missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiTm25 {
    pub open: String,
    pub loading: String,
    pub error: String,
    pub none: String,
    pub rays: String,
    pub flux: String,
    pub spectrum: String,
    pub no_spectrum: String,
    pub display: String,
    pub count: String,
    pub length: String,
    pub point: String,
    pub show_rays: String,
    pub show_points: String,
    pub show_solid: String,
    pub colour: String,
    pub by_gamma: String,
    pub by_height: String,
    pub by_flux: String,
    pub by_spectrum: String,
    pub reset: String,
    pub camera: String,
    pub camera_on: String,
    pub cone: String,
    pub pixel: String,
    pub plane: String,
    pub plane_on: String,
    pub plane_z: String,
    pub plane_size: String,
    pub cells: String,
    pub files: String,
    pub save_ldt: String,
    pub save_ies: String,
    pub save_atla: String,
    pub save_spd: String,
    pub save_sre: String,
    pub save_quality: String,
    pub save_ray: String,
    pub save_ray_sampled: String,
    pub use_luminaire: String,
    pub lamp_lumens: String,
    pub window_note: String,
    pub open_window: String,
    pub sample: String,
    pub sample_hint: String,
    pub analysis: String,
    pub quality: String,
    pub quality_line: String,
    pub finding_code: String,
    pub finding_message: String,
    pub far_field: String,
    pub far_field_line: String,
    pub cuts: String,
    pub cut_x: String,
    pub cut_y: String,
    pub cuts_line: String,
    pub irradiance: String,
    pub irradiance_line: String,
    pub horticulture: String,
    pub ppf_line: String,
    pub ppfd_line: String,
    pub ppfd_hint: String,
    pub uv: String,
    pub uv_line: String,
    pub exposure: String,
    pub dose_line: String,
    pub limit_seconds: String,
    pub limit_minutes: String,
    pub uv_hint: String,
    pub spectrum_title: String,
    pub spectrum_line: String,
    pub uv_false_colour: String,
    pub luminance: String,
    pub luminance_range: String,
    pub luminance_line: String,
    pub camera_line: String,
    pub report: String,
    pub report_busy: String,
    pub report_hint: String,
    pub goniometer: String,
    pub goniometer_hint: String,
    pub radiometric_note: String,
    pub mixer: String,
    pub mixer_about: String,
    pub mix_add: String,
    pub mix_reading: String,
    pub mix_channel_line: String,
    pub mix_spectrum_file: String,
    pub mix_spectrum_header: String,
    pub mix_no_spectrum: String,
    pub mix_share: String,
    pub mix_bin: String,
    pub mix_remove: String,
    pub mix_target: String,
    pub mix_solve: String,
    pub mix_own: String,
    pub mix_preview: String,
    pub mix_preview_lmw: String,
    pub mix_no_common: String,
    pub mix_duv_far: String,
    pub mix_indexed: String,
    pub mix_open: String,
    pub mix_save: String,
    pub mix_two: String,
    pub mix_outside: String,
    pub mix_no_pairs: String,
    pub mix_no_rays: String,
    pub view_c: String,
    pub view_gamma: String,
    pub reads_here: String,
    pub map_section: String,
    pub map_on: String,
    pub seen_line: String,
}

impl Default for UiTm25 {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            open: s("📂 Open a ray file…"),
            loading: s("Reading the rays…"),
            error: s("The file could not be read: {error}"),
            none: s("Open a TM-25 or LightTools ray file (.TM25RAY, .ray); the rays are read on this device."),
            rays: s("{rays} rays, {kept} of them shown and analysed"),
            flux: s("Total flux: {flux} {unit}"),
            spectrum: s("Spectrum: {range}"),
            no_spectrum: s("No spectrum in the file"),
            display: s("Display"),
            count: s("Rays drawn"),
            length: s("Ray length (mm)"),
            point: s("Start point size (mm)"),
            show_rays: s("Rays"),
            show_points: s("Start points"),
            show_solid: s("Far-field solid"),
            colour: s("Colour by"),
            by_gamma: s("Angle γ"),
            by_height: s("Start height"),
            by_flux: s("Flux"),
            by_spectrum: s("Spectrum"),
            reset: s("Reset the camera"),
            camera: s("Camera view"),
            camera_on: s("Rays heading for the camera"),
            cone: s("Acceptance cone (°)"),
            pixel: s("Luminance pixel (mm)"),
            plane: s("Target plane"),
            plane_on: s("Irradiance on a plane"),
            plane_z: s("Distance (mm)"),
            plane_size: s("Half width (mm, 0 = automatic)"),
            cells: s("Cells per side"),
            files: s("Files"),
            save_ldt: s("EULUMDAT .ldt"),
            save_ies: s("IES .ies"),
            save_atla: s("ATLA .xml"),
            save_spd: s("Spectrum .spd"),
            save_sre: s("LightTools .sre"),
            save_quality: s("Quality report .txt"),
            save_ray: s("LightTools .ray (rays kept)"),
            save_ray_sampled: s("LightTools .ray, a wavelength per ray"),
            use_luminaire: s("💡 Use as the luminaire"),
            lamp_lumens: s("Lamp flux"),
            window_note: s("The viewer runs in a window of its own."),
            open_window: s("Open the viewer's window"),
            sample: s("🧪 Try a sample"),
            sample_hint: s("A small synthetic ray file of ours: 2000 rays of two LED colours."),
            analysis: s("What the file holds"),
            quality: s("Quality"),
            quality_line: s("{verdict} · far-field noise {noise} % per 10° × 5° bin at γ = 30°"),
            finding_code: s("Code"),
            finding_message: s("Finding"),
            far_field: s("Far field (averaged over C, relative)"),
            far_field_line: s("Peak {peak} {unit} · half the intensity at γ = {half}°"),
            cuts: s("Cross sections ({unit})"),
            cut_x: s("x (C 0 / 180)"),
            cut_y: s("y (C 90 / 270)"),
            cuts_line: s("On the axis {axis} {unit}, highest {max} {unit}"),
            irradiance: s("Irradiance on the plane at z = {z} mm"),
            irradiance_line: s("Radial profile · peak {peak} {unit} · {captured} % of the flux within ±{half} mm"),
            horticulture: s("Horticulture"),
            ppf_line: s("PPF {ppf} µmol/s from the file's flux · {per_w} µmol/J of this spectrum"),
            ppfd_line: s("PPFD at the plane's peak {ppfd} µmol m⁻² s⁻¹"),
            ppfd_hint: s("Switch on the irradiance plane for the PPFD."),
            uv: s("UV exposure"),
            uv_line: s("{action}: effective share {k} of the radiometric value"),
            exposure: s("Exposure time (s)"),
            dose_line: s("Effective peak {peak} W/m² · dose {dose} mJ/cm² ({pct} % of the {limit} J/m² 8 h limit)"),
            limit_seconds: s("The limit is reached after {s} s at the plane's peak."),
            limit_minutes: s("The limit is reached after {min} min at the plane's peak."),
            uv_hint: s("Switch on the irradiance plane for a dose estimate."),
            spectrum_title: s("Spectrum (relative)"),
            spectrum_line: s("Peak at {peak} nm"),
            uv_false_colour: s(" · ultraviolet (false colour)"),
            luminance: s("Luminance map ({unit})"),
            luminance_range: s("Black: no ray · dark to light blue: 0 to {peak} {unit}"),
            luminance_line: s("{w} × {h} px of {px} mm ({ww} × {hh} mm) · mean over lit pixels {mean} {unit} · {rays} rays per pixel, about {noise} % noise"),
            camera_line: s("{selected} of {total} rays head towards the camera ({pct} %), drawn in yellow; turn the view to scan"),
            report: s("📄 PDF report"),
            report_busy: s("Making the PDF…"),
            report_hint: s("The header, quality, far-field diagrams, the spectrum with its CCT, the irradiance plane and the luminance map (with the camera view on)"),
            goniometer: s("🔬 Virtual goniometer"),
            goniometer_hint: s("The goniometer replays the {kept} kept rays (weighted by their flux) as a near-field source, so covers and reflectors see the real emitting area."),
            radiometric_note: s("A radiometric file without lumens: intensities per kW."),
            mixer: s("Mix channels (blue + yellow)"),
            mixer_about: s("Vendors ship one ray file per colour channel of a white LED. Add them, set the flux split of the colour bin or solve it for a CCT, then open the mix."),
            mix_add: s("Add channel files…"),
            mix_reading: s("Reading {name}…"),
            mix_channel_line: s("{rays} rays kept · {flux}"),
            mix_spectrum_file: s("Bin spectrum {name} ({n} points)"),
            mix_spectrum_header: s("The file's spectrum, {from}–{to} nm"),
            mix_no_spectrum: s("No spectrum"),
            mix_share: s("Share of the luminous flux (%)"),
            mix_bin: s("Bin spectrum (.txt, optional)…"),
            mix_remove: s("Remove"),
            mix_target: s("Target CCT (K)"),
            mix_solve: s("Solve the split"),
            mix_own: s("The files' own split"),
            mix_preview: s("Mix: CCT {cct} K, Duv {duv}, x {x} y {y} · {lm} lm / {w} W"),
            mix_preview_lmw: s(" = {lmw} lm/W"),
            mix_no_common: s("Mix: no common spectrum · {lm} lm / {w} W"),
            mix_duv_far: s("ANSI C78.377 white bins lie within about ±0.006 Duv of the Planckian locus; beyond that the ratio alone cannot reach the colour, the bin's own channel spectra are needed."),
            mix_indexed: s("Keep the channel spectra as tables (TM-25 identifier 4, radiometric)"),
            mix_open: s("Mix and open"),
            mix_save: s("Save the mix…"),
            mix_two: s("The CCT solver works with exactly two channels."),
            mix_outside: s("{target} K is outside what these two channels can mix ({lo}–{hi} K)."),
            mix_no_pairs: s("{name}: no 'nm value' pairs found."),
            mix_no_rays: s("{name}: no rays."),
            view_c: s("Seen from the C-plane (°)"),
            view_gamma: s("At this angle from the axis, γ (°)"),
            reads_here: s("The ray file is read on this device: what it holds, the maps and the files made of it. This app draws no 3D view of the rays."),
            map_section: s("Luminance map from a direction"),
            map_on: s("Make the map"),
            seen_line: s("{selected} of {total} rays leave towards this direction ({pct} %)"),
        }
    }
}

/// The Lisp console (`ui.lisp`); every missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiLisp {
    pub title: String,
    pub about: String,
    pub intro: String,
    pub placeholder: String,
    pub run: String,
    pub clear: String,
    pub help: String,
    pub examples: String,
    pub nothing: String,
    pub functions: String,
    pub queued: String,
    pub saved: String,
    pub shown: String,
    pub value: String,
    pub example_info: String,
    pub example_scale: String,
    pub example_show: String,
    pub example_camera: String,
    pub gldf_edits: String,
}

impl Default for UiLisp {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("λ Lisp console"),
            about: s("AutoLISP on the luminaire: query, change, export, show tools; the language of gldf.icu and bimifc.de."),
            intro: s("AutoLISP (acadlisp, as on gldf.icu and bimifc.de) on the luminaire in work. Try (LDT-INFO), (LDT-SCALE 1.1) or (APP-SHOW \"diagrams\"); \"Functions\" lists the luminaire functions."),
            placeholder: s("(LDT-INFO)"),
            run: s("▶ Run"),
            clear: s("Clear"),
            help: s("Functions"),
            examples: s("Examples"),
            nothing: s("Nothing run yet."),
            functions: s("Functions for luminaires"),
            queued: s("Waits for the 3D view: {what}"),
            saved: s("Saved: {name}"),
            shown: s("Shown: {route}"),
            value: s("= {value}"),
            example_info: s("Everything about the luminaire"),
            example_scale: s("Every intensity 10 % up"),
            example_show: s("Show the polar diagram"),
            example_camera: s("A camera move for the Light scene"),
            gldf_edits: s("GLDF editor: {n} changes"),
        }
    }
}

/// The GLDF editor's own strings (`ui.gldf`; the editor's fields use
/// gldf.icu's wording from gldf-rs-i18n); every missing field falls back
/// to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiGldf {
    pub title: String,
    pub about: String,
    pub intro: String,
    pub new_from: String,
    pub open: String,
    pub new_empty: String,
    pub save: String,
    pub language: String,
    pub nothing: String,
    pub opened: String,
    pub failed: String,
    pub modified: String,
    pub add_files: String,
    pub files_hint: String,
    pub open_in_app: String,
    pub scope: String,
    pub new_variant: String,
    pub new_source: String,
    pub new_emitter: String,
    pub photometry: String,
    pub light_source: String,
    pub cct: String,
    pub cri: String,
    pub model: String,
    pub none_yet: String,
    pub size: String,
    pub saved: String,
    pub no_luminaire: String,
    pub in_light_scene: String,
    pub model_3d: String,
    pub view_below: String,
    pub view_front: String,
    pub view_side: String,
    pub view_top: String,
    pub drag_turn: String,
    pub not_embedded: String,
    pub linkage: String,
    pub linkage_about: String,
    pub uses: String,
    pub used_by: String,
    pub unused: String,
    pub missing_ref: String,
    pub all_linked: String,
    pub raw_cut: String,
    pub languages: String,
    pub cct_from: String,
    pub cct_to: String,
    pub tolerance_initial: String,
    pub tolerance_maintained: String,
    pub tlci: String,
    pub melanopic: String,
    pub property_source: String,
    pub rated_power: String,
    pub ballast_factor: String,
    pub emergency_flux: String,
    pub dialux: String,
    pub dialux_ok: String,
    pub dialux_comments: String,
    pub dialux_range: String,
    pub builder: String,
    pub b_title: String,
    pub b_about: String,
    pub b_replaces: String,
    pub b_need_photometry: String,
    pub b_pick: String,
    pub b_variant: String,
    pub b_geometry: String,
    pub b_mount_none: String,
    pub b_mount_recessed: String,
    pub b_mount_surface: String,
    pub b_mount_pendant: String,
    pub b_mount_wall: String,
    pub b_mount_pole: String,
    pub b_mount_free: String,
    pub b_mount_plane: String,
    pub b_depth: String,
    pub b_pendant: String,
    pub b_height: String,
    pub b_pole: String,
    pub b_driver: String,
    pub b_more: String,
    pub b_sensor: String,
    pub b_emergency: String,
    pub b_make: String,
    pub b_made: String,
    pub equipment_changeable: String,
    pub series: String,
}

impl Default for UiGldf {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("📦 GLDF editor"),
            about: s("Make and edit GLDF products with gldf.icu's editor (gldf-rs): variants, files, light sources, emitters, properties."),
            intro: s("The GLDF editor of gldf.icu (gldf-rs) in Candelabra. Start from the luminaire in work, open a .gldf or start an empty product; save it as a .gldf."),
            new_from: s("New from the luminaire in work"),
            open: s("Open a .gldf…"),
            new_empty: s("New, empty"),
            save: s("💾 Save .gldf"),
            language: s("Language of the texts"),
            nothing: s("No GLDF product open."),
            opened: s("{name} opened."),
            failed: s("{name} could not be read: {error}"),
            modified: s("changed, not saved"),
            add_files: s("Add files…"),
            files_hint: s("LDT / IES files become photometries, sensor files sensors, L3D models geometries, spectra spectra, pictures product pictures."),
            open_in_app: s("Open in Candelabra"),
            scope: s("Applies to"),
            new_variant: s("New variant"),
            new_source: s("New fixed light source"),
            new_emitter: s("New emitter"),
            photometry: s("Photometry"),
            light_source: s("Light source"),
            cct: s("CCT (K)"),
            cri: s("CRI (Ra)"),
            model: s("3D model {id}: its emitters are bound in the model."),
            none_yet: s("None yet."),
            size: s("Size"),
            saved: s("Saved {name}."),
            no_luminaire: s("Open a luminaire first."),
            in_light_scene: s("🧊 In the Light scene"),
            model_3d: s("3D model"),
            view_below: s("From below"),
            view_front: s("Front"),
            view_side: s("Side"),
            view_top: s("From above"),
            drag_turn: s("Drag the picture to turn the model."),
            not_embedded: s("The file is listed in the product but not in the container."),
            linkage: s("Linkage"),
            linkage_about: s("What refers to what: each variant's geometry and emitters, each emitter's photometry, light source and control gear, the files behind them. Marked: what nothing refers to, and a reference to something the product does not have."),
            uses: s("Uses"),
            used_by: s("Referred to"),
            unused: s("not used"),
            missing_ref: s("missing: {ids}"),
            all_linked: s("Everything is used and every reference finds its target."),
            raw_cut: s("The first {n} characters are shown; the saved file has all {total}."),
            languages: s("Languages"),
            cct_from: s("CCT from (K)"),
            cct_to: s("CCT to (K)"),
            tolerance_initial: s("Initial colour tolerance"),
            tolerance_maintained: s("Maintained colour tolerance"),
            tlci: s("TLCI"),
            melanopic: s("Melanopic factor"),
            property_source: s("Source (standard)"),
            rated_power: s("Rated input power (W)"),
            ballast_factor: s("Emergency ballast lumen factor"),
            emergency_flux: s("Emergency rated luminous flux (lm)"),
            dialux: s("DIALux compatibility"),
            dialux_ok: s("Nothing DIALux would refuse or flag."),
            dialux_comments: s("{file} has '#' comment lines: DIALux refuses the whole file (turn on the DIALux option above)."),
            dialux_range: s("Wavelengths outside 380–780 nm: {nm}"),
            builder: s("✨ Builder…"),
            b_title: s("Build a GLDF"),
            b_about: s("gldf.icu's builder: a photometry, a light source and a variant, and where wanted a 3D model, a mounting, a driver, a sensor and an emergency photometry, made into one product."),
            b_replaces: s("Making it replaces the product open now (save that first if it is wanted)."),
            b_need_photometry: s("A photometry (LDT or IES) is needed."),
            b_pick: s("Another LDT / IES…"),
            b_variant: s("Variant name (empty: Standard)"),
            b_geometry: s("3D model (.l3d, optional)…"),
            b_mount_none: s("No mounting"),
            b_mount_recessed: s("Ceiling, recessed"),
            b_mount_surface: s("Ceiling, surface"),
            b_mount_pendant: s("Ceiling, pendant"),
            b_mount_wall: s("Wall"),
            b_mount_pole: s("Pole top"),
            b_mount_free: s("Free standing"),
            b_mount_plane: s("Working plane"),
            b_depth: s("Recessed depth (mm)"),
            b_pendant: s("Pendant length (mm)"),
            b_height: s("Mounting height (mm)"),
            b_pole: s("Pole height (mm)"),
            b_driver: s("With a driver"),
            b_more: s("Sensor and emergency light"),
            b_sensor: s("Sensor file (sensor LDT or SensXML)…"),
            b_emergency: s("Emergency photometry (LDT / IES)…"),
            b_make: s("Make the GLDF"),
            b_made: s("{name} made: {variants} variant(s), {files} file(s)."),
            equipment_changeable: s("An equipment bundles a changeable light source (a lamp) with its driver, as the schema has it; add a changeable light source on the Light Sources page first. A fixed source's driver is chosen on the Emitters page."),
            series: s("Product series"),
        }
    }
}

impl Default for UiAppBar {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            api_docs: s("🧩 API documentation (Swagger UI)…"),
            help: s("Help"),
            help_tip: s("What Candelabra does, with examples to open"),
            language: s("Language"),
            menus_menubar: s("Menus in the menu bar"),
            menus_window: s("Menus in the window"),
            ies_rotated: s("IES LM-63 (.ies), C-planes turned by 90°"),
            no_luminaire: s("No luminaire is open yet"),
            opened: s("Opened: {name}"),
            open_failed: s("Could not open {name}: {error}"),
            report_failed: s("The report could not be made: {error}"),
            version: s("Version {version}"),
            show_at_start: s("Show this page when the app starts"),
            privacy: s("Privacy policy"),
            overview: s("Overview"),
            overview_tip: s("The tools and the luminaires at a glance"),
            info_tip: s("The luminaire's data: names, dimensions, lamp sets, direct ratios"),
            intensity_tip: s("Every intensity value of every C-plane, to read and to edit"),
            ppfd_tip: s("Photon flux, PPFD at distance and the beam of a grow light"),
            projects_title: s("Projects on this device"),
            projects_note: s(
                "Projects are kept on this device. To pass one on, save it as a project file.",
            ),
            edit_project: s("✎ Edit project…"),
            demo_luminaires: s("Luminaires (EULUMDAT, IES)"),
            demo_documents: s("TM-33 / ATLA documents"),
            demo_bim: s("With BIM data (TM-32-24)"),
            demo_tests: s("Test files"),
            demo_models: s("GLDF and 3D models"),
            demo_gldf: s("Demo pendant (GLDF with 3D model)"),
            demo_l3d: s("Demo pendant, 3D model only (L3D)"),
            mac_hide: s("Hide Candelabra"),
            mac_hide_others: s("Hide Others"),
            mac_show_all: s("Show All"),
            mac_quit: s("Quit Candelabra"),
            mac_edit: s("Edit"),
            mac_undo: s("Undo"),
            mac_redo: s("Redo"),
            mac_cut: s("Cut"),
            mac_copy: s("Copy"),
            mac_paste: s("Paste"),
            mac_select_all: s("Select All"),
            mac_window: s("Window"),
            mac_minimize: s("Minimize"),
            mac_zoom: s("Zoom"),
            gldf: "GLDF (.gldf)".into(),
            showcase: s("Everything in Candelabra"),
            showcase_intro: s("Every tool, drawing the luminaire in work wherever a picture can show it, and the highlights of the landing page. A card opens it."),
            showcase_sample: s("The pictures show a sample luminaire until you open your own."),
        }
    }
}

impl Default for UiSensorCompare {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            mode_luminaires: s("Luminaires"),
            mode_sensors: s("Sensors"),
            title: s("Compare sensors"),
            intro: s("Two detectors under the same conditions: the same mounting height, walking on the floor, seated presence on the workplane. Sensor LDT and SensXML can be mixed."),
            sensor_a: s("Sensor A"),
            sensor_b: s("Sensor B"),
            swap: s("Swap"),
            need_two: s("Load at least two sensors: drop sensor files (sensor LDT, SensXML, GLDF) here or anywhere, or load the demo sensors."),
            drop_hint: s("Drop sensor files here (sensor LDT, SensXML, GLDF) or"),
            open_files: s("Open files…"),
            mount: s("Mounting height"),
            workplane: s("Workplane"),
            view_plan: s("Detection areas"),
            view_polar: s("Polar"),
            view_cartesian: s("Cartesian"),
            view_height: s("Range over height"),
            view_room: s("Room check"),
            motion: s("Motion type"),
            plan_note: s("A filled, B dashed; dashed line: the C-plane cut with the reach of both sensors."),
            angular_note: s("Ranges in metres from the sensor to the edge of the detection volume (SensXML: rebuilt from the measured heights)."),
            col_motion: s("Motion"),
            col_plane: s("Plane"),
            col_range: s("Range"),
            col_area: s("Area"),
            delta: s("Δ"),
            not_detected: s("not detected"),
            no_data: s("no data"),
            quality_note: s("Δ = (B − A) / A. (i) interpolated, (e) extrapolated between / beyond the measured heights of a SensXML file."),
            heights: s("Heights"),
            height_x: s("Mounting height (m)"),
            height_y: s("Ø detection area (m)"),
            measured: s("measured height"),
            height_note: s("Diameter of the circle with the same area. A solid, B dashed; circles: measured heights of a SensXML file; a gap: not detected at that height."),
            room_length: s("Length"),
            room_width: s("Width"),
            plan_for: s("Plan for"),
            price: s("Price per sensor"),
            row_sensors: s("Sensors"),
            row_covered: s("Covered"),
            row_overlap: s("Overlap"),
            row_m2: s("Floor area per sensor"),
            row_fo: s("F_O (EN 15193-1)"),
            row_cost: s("Cost"),
            turned: s("turned 90°"),
            not_reached: s("target not reached"),
            room_note: s("Fewest sensors on a regular grid that detect ≥ 95 % of the room (wall margin 0.5 m, both orientations tried); EN 15193-1 with one control group per sensor."),
            report: s("PDF report"),
            share: s("Copy link"),
            copied: s("Copied"),
            link_note: s("Only demo sensors travel in a link; uploaded files stay in your browser."),
            method: s("Both sensors are read under the same conditions: a sensor LDT is cut at mounting height − plane, a SensXML file is read at the mounting height. Data quality and test conditions of the two sources may differ."),
        }
    }
}

/// Sensors tab (presence / motion detectors). Every field falls back to
/// English so an older locale file still renders the panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiSensor {
    #[serde(default = "se_tab")]
    pub tab: String,
    #[serde(default = "se_title")]
    pub title: String,
    #[serde(default = "se_intro")]
    pub intro: String,
    #[serde(default = "se_source")]
    pub source: String,
    #[serde(default = "se_none")]
    pub none: String,
    #[serde(default = "se_use_loaded")]
    pub use_loaded: String,
    #[serde(default = "se_loaded_ldt")]
    pub loaded_ldt: String,
    #[serde(default = "se_view")]
    pub view: String,
    #[serde(default = "se_view_plan")]
    pub view_plan: String,
    #[serde(default = "se_view_polar")]
    pub view_polar: String,
    #[serde(default = "se_view_cartesian")]
    pub view_cartesian: String,
    #[serde(default = "se_view_heatmap")]
    pub view_heatmap: String,
    #[serde(default = "se_view_3d")]
    pub view_3d: String,
    #[serde(default = "se_height_ldt")]
    pub height_ldt: String,
    #[serde(default = "se_height_xml")]
    pub height_xml: String,
    #[serde(default = "se_height_hint")]
    pub height_hint: String,
    #[serde(default = "se_planning")]
    pub planning: String,
    #[serde(default = "se_motion")]
    pub motion: String,
    #[serde(default = "se_tangential")]
    pub tangential: String,
    #[serde(default = "se_radial")]
    pub radial: String,
    #[serde(default = "se_presence")]
    pub presence: String,
    #[serde(default = "se_max_range")]
    pub max_range: String,
    #[serde(default = "se_area")]
    pub area: String,
    #[serde(default = "se_diameter")]
    pub diameter: String,
    #[serde(default = "se_quality")]
    pub quality: String,
    #[serde(default = "se_measured")]
    pub measured: String,
    #[serde(default = "se_interpolated")]
    pub interpolated: String,
    #[serde(default = "se_extrapolated")]
    pub extrapolated: String,
    #[serde(default = "se_no_data")]
    pub no_data: String,
    #[serde(default = "se_mounting")]
    pub mounting: String,
    #[serde(default = "se_wall")]
    pub wall: String,
    #[serde(default = "se_ceiling")]
    pub ceiling: String,
    #[serde(default = "se_wall_ceiling")]
    pub wall_ceiling: String,
    #[serde(default = "se_parameters")]
    pub parameters: String,
    #[serde(default = "se_not_applicable")]
    pub not_applicable: String,
    #[serde(default = "se_warnings")]
    pub warnings: String,
    #[serde(default = "se_demo")]
    pub demo: String,
    #[serde(default = "se_demo_note")]
    pub demo_note: String,
    #[serde(default = "se_not_detected")]
    pub not_detected: String,
    #[serde(default = "se_volume_ends")]
    pub volume_ends: String,
    #[serde(default = "se_nothing_detected")]
    pub nothing_detected: String,
    #[serde(default = "se_derived")]
    pub derived: String,
    #[serde(default = "se_report")]
    pub report: String,
    #[serde(default = "se_recognised")]
    pub recognised: String,
    #[serde(default = "se_open_as_luminaire")]
    pub open_as_luminaire: String,
}

impl Default for UiSensor {
    fn default() -> Self {
        Self {
            tab: se_tab(),
            title: se_title(),
            intro: se_intro(),
            source: se_source(),
            none: se_none(),
            use_loaded: se_use_loaded(),
            loaded_ldt: se_loaded_ldt(),
            view: se_view(),
            view_plan: se_view_plan(),
            view_polar: se_view_polar(),
            view_cartesian: se_view_cartesian(),
            view_heatmap: se_view_heatmap(),
            view_3d: se_view_3d(),
            height_ldt: se_height_ldt(),
            height_xml: se_height_xml(),
            height_hint: se_height_hint(),
            planning: se_planning(),
            motion: se_motion(),
            tangential: se_tangential(),
            radial: se_radial(),
            presence: se_presence(),
            max_range: se_max_range(),
            area: se_area(),
            diameter: se_diameter(),
            quality: se_quality(),
            measured: se_measured(),
            interpolated: se_interpolated(),
            extrapolated: se_extrapolated(),
            no_data: se_no_data(),
            mounting: se_mounting(),
            wall: se_wall(),
            ceiling: se_ceiling(),
            wall_ceiling: se_wall_ceiling(),
            parameters: se_parameters(),
            not_applicable: se_not_applicable(),
            warnings: se_warnings(),
            demo: se_demo(),
            demo_note: se_demo_note(),
            not_detected: se_not_detected(),
            volume_ends: se_volume_ends(),
            nothing_detected: se_nothing_detected(),
            derived: se_derived(),
            report: se_report(),
            recognised: se_recognised(),
            open_as_luminaire: se_open_as_luminaire(),
        }
    }
}

fn se_tab() -> String {
    "Sensors".into()
}
fn se_title() -> String {
    "Presence & motion sensors".into()
}
fn se_intro() -> String {
    "A sensor LDT stores the detection volume in metres; SensXML stores measured detection areas per mounting height. Sensor files are recognised when you open or drop them; your sensors are listed on the dashboard.".into()
}
fn se_source() -> String {
    "Sensor".into()
}
fn se_none() -> String {
    "No sensor loaded yet. Open or drop a sensor file (sensor LDT, SensXML or a GLDF with sensors), load the demo sensors, or view the loaded LDT as a sensor.".into()
}
fn se_use_loaded() -> String {
    "View the loaded LDT as a sensor".into()
}
fn se_loaded_ldt() -> String {
    "Loaded LDT (as sensor)".into()
}
fn se_view() -> String {
    "View".into()
}
fn se_view_plan() -> String {
    "Detection areas".into()
}
fn se_view_polar() -> String {
    "Polar (range)".into()
}
fn se_view_cartesian() -> String {
    "Cartesian (range)".into()
}
fn se_view_heatmap() -> String {
    "Range heatmap".into()
}
fn se_view_3d() -> String {
    "Detection volume (3D)".into()
}
fn se_height_ldt() -> String {
    "Height above the detection plane".into()
}
fn se_height_xml() -> String {
    "Mounting height".into()
}
fn se_height_hint() -> String {
    "Reference height: 2.0 m".into()
}
fn se_planning() -> String {
    "Idealised planning shapes".into()
}
fn se_motion() -> String {
    "Movement".into()
}
fn se_tangential() -> String {
    "Tangential walking".into()
}
fn se_radial() -> String {
    "Radial walking".into()
}
fn se_presence() -> String {
    "Presence (seated)".into()
}
fn se_max_range() -> String {
    "Max range".into()
}
fn se_area() -> String {
    "Area".into()
}
fn se_diameter() -> String {
    "Ø equivalent".into()
}
fn se_quality() -> String {
    "Data".into()
}
fn se_measured() -> String {
    "measured".into()
}
fn se_interpolated() -> String {
    "interpolated".into()
}
fn se_extrapolated() -> String {
    "extrapolated".into()
}
fn se_no_data() -> String {
    "no data".into()
}
fn se_mounting() -> String {
    "Mounting".into()
}
fn se_wall() -> String {
    "wall".into()
}
fn se_ceiling() -> String {
    "ceiling".into()
}
fn se_wall_ceiling() -> String {
    "wall or ceiling".into()
}
fn se_parameters() -> String {
    "Parameter block (lines 33–42)".into()
}
fn se_not_applicable() -> String {
    "Cone, beam angle, isolux and the other light-based views do not apply to sensors.".into()
}
fn se_demo() -> String {
    "Load demo sensors".into()
}
fn se_not_detected() -> String {
    "not detected at this height".into()
}
fn se_volume_ends() -> String {
    "volume ends {d} m below the sensor".into()
}
fn se_nothing_detected() -> String {
    "Nothing is detected at this height. Lower the height or pick another sensor.".into()
}
fn se_derived() -> String {
    "Volume rebuilt from the measured heights ({h}); below the deepest height nothing is known."
        .into()
}
fn se_report() -> String {
    "PDF report".into()
}
fn se_recognised() -> String {
    "{name} looks like a sensor LDT (ranges in metres, a mounting code in lines 33–42), so it opened here as a sensor.".into()
}
fn se_open_as_luminaire() -> String {
    "Open as luminaire instead".into()
}
fn se_demo_note() -> String {
    "Demo sensors are synthetic data, not products.".into()
}
fn se_warnings() -> String {
    "Notes from the file".into()
}

impl Default for UiLightScene {
    fn default() -> Self {
        Self {
            intro_title: ls_intro_title(),
            intro_lead: ls_intro_lead(),
            intro_step1_title: ls_intro_step1_title(),
            intro_step1: ls_intro_step1(),
            intro_step2_title: ls_intro_step2_title(),
            intro_step2: ls_intro_step2(),
            intro_step3_title: ls_intro_step3_title(),
            intro_step3: ls_intro_step3(),
            intro_start: ls_intro_start(),
            intro_remember: ls_intro_remember(),
            help: ls_help(),
            hint_render: ls_hint_render(),
            hint_isolux: ls_hint_isolux(),
            hint_points: ls_hint_points(),
            refining: ls_refining(),
            complete: ls_complete(),
            measuring_points: ls_measuring_points(),
            step_scene: ls_step_scene(),
            step_view: ls_step_view(),
            step_placement: ls_step_placement(),
            light_camera: ls_light_camera(),
            advanced: ls_advanced(),
            scene_street: ls_scene_street(),
            scene_parking: ls_scene_parking(),
            scene_facade: ls_scene_facade(),
            scene_office: ls_scene_office(),
            desc_street: ls_desc_street(),
            desc_parking: ls_desc_parking(),
            desc_facade: ls_desc_facade(),
            desc_office: ls_desc_office(),
            mode_render: ls_mode_render(),
            mode_isolux: ls_mode_isolux(),
            mode_points: ls_mode_points(),
            mode_render_desc: ls_mode_render_desc(),
            mode_isolux_desc: ls_mode_isolux_desc(),
            mode_points_desc: ls_mode_points_desc(),
            isolines_on_photo: ls_isolines_on_photo(),
            legend_lines: ls_legend_lines(),
            col_grid: ls_col_grid(),
            col_em: ls_col_em(),
            col_emin: ls_col_emin(),
            col_uo: ls_col_uo(),
            measuring: ls_measuring(),
            stats_explain: ls_stats_explain(),
            mounting_height: ls_mounting_height(),
            height_above_floor: ls_height_above_floor(),
            ceiling_height: ls_ceiling_height(),
            distance_to_facade: ls_distance_to_facade(),
            tilt: ls_tilt(),
            aim_auto: ls_aim_auto(),
            rotation: ls_rotation(),
            luminaires: ls_luminaires(),
            spacing: ls_spacing(),
            layout_single: ls_layout_single(),
            layout_opposite: ls_layout_opposite(),
            layout_staggered: ls_layout_staggered(),
            facade_render: ls_facade_render(),
            facade_brick: ls_facade_brick(),
            person_for_scale: ls_person_for_scale(),
            cct_from_file: ls_cct_from_file(),
            cct: ls_cct(),
            haze: ls_haze(),
            exposure: ls_exposure(),
            glare: ls_glare(),
            bounces: ls_bounces(),
            reset_view: ls_reset_view(),
            restart: ls_restart(),
            restart_tip: ls_restart_tip(),
            nav_hint: ls_nav_hint(),
            compute: ls_compute(),
            per_pixel: ls_per_pixel(),
            per_point: ls_per_point(),
            per_frame: ls_per_frame(),
            samples_line: ls_samples_line(),
            cpu_note: ls_cpu_note(),
            no_webgpu: ls_no_webgpu(),
            starting: ls_starting(),
            waiting: ls_waiting(),
            summary: ls_summary(),
            scene_greenhouse: ls_scene_greenhouse(),
            desc_greenhouse: ls_desc_greenhouse(),
            canopy_height: ls_canopy_height(),
            photoperiod: ls_photoperiod(),
            ppfd_from_spd: ls_ppfd_from_spd(),
            ppfd_assumed: ls_ppfd_assumed(),
            mel_title: ls_mel_title(),
            mel_values: ls_mel_values(),
            mel_day_ok: ls_mel_day_ok(),
            mel_day_low: ls_mel_day_low(),
            mel_no_spd: ls_mel_no_spd(),
            mel_note: ls_mel_note(),
            mel_card_der: ls_mel_card_der(),
            mel_card_edi: ls_mel_card_edi(),
            mel_card_need: ls_mel_card_need(),
            mel_card_estimate: ls_mel_card_estimate(),
            dli: ls_dli(),
            dli_explain: ls_dli_explain(),
            hint_ppfd: ls_hint_ppfd(),
            unit_ppfd: ls_unit_ppfd(),
            step_sensors: ls_step_sensors(),
            sensors_desc: ls_sensors_desc(),
            sensor_file: ls_sensor_file(),
            sensor_none: ls_sensor_none(),
            sensor_load_demo: ls_sensor_load_demo(),
            sensor_count: ls_sensor_count(),
            sensor_height: ls_sensor_height(),
            sensor_motion: ls_sensor_motion(),
            control_together: ls_control_together(),
            control_nearest: ls_control_nearest(),
            idle_level: ls_idle_level(),
            idle_off: ls_idle_off(),
            move_objects: ls_move_objects(),
            move_hint: ls_move_hint(),
            reset_moves: ls_reset_moves(),
            status_detected: ls_status_detected(),
            status_idle: ls_status_idle(),
            sensor_dim: ls_sensor_dim(),
            sensor_dim_off_note: ls_sensor_dim_off_note(),
            status_dim_off: ls_status_dim_off(),
            status_person: ls_status_person(),
            status_cars: ls_status_cars(),
            status_no_area: ls_status_no_area(),
            sensor_area: ls_sensor_area(),
            quality: ls_quality(),
            quality_quick: ls_quality_quick(),
            quality_balanced: ls_quality_balanced(),
            quality_high: ls_quality_high(),
            quality_desc_quick: ls_quality_desc_quick(),
            quality_desc_balanced: ls_quality_desc_balanced(),
            quality_desc_high: ls_quality_desc_high(),
            gpu_reset_note: ls_gpu_reset_note(),
            gpu_gone_note: ls_gpu_gone_note(),
            auto_quick: ls_auto_quick(),
            denoise: ls_denoise(),
            scene_planned: ls_scene_planned(),
            from_interior: ls_from_interior(),
            from_outdoor: ls_from_outdoor(),
            from_street: ls_from_street(),
            desc_planned: ls_desc_planned(),
            open_in_light_scene: ls_open_in_light_scene(),
            open_in_light_scene_tip: ls_open_in_light_scene_tip(),
            planned_mixed_note: ls_planned_mixed_note(),
            save_scene: ls_save_scene(),
            scene_name: ls_scene_name(),
            scene_saved: ls_scene_saved(),
            scene_unsaved: ls_scene_unsaved(),
            sensor_volume_3d: ls_sensor_volume_3d(),
            em_title: ls_em_title(),
            em_mode: ls_em_mode(),
            em_mode_desc: ls_em_mode_desc(),
            em_marks: ls_em_marks(),
            em_marks_off: ls_em_marks_off(),
            em_walk: ls_em_walk(),
            em_route: ls_em_route(),
            em_walk_at: ls_em_walk_at(),
            em_walk_play: ls_em_walk_play(),
            em_walk_pause: ls_em_walk_pause(),
            em_walk_exit: ls_em_walk_exit(),
            em_check_route: ls_em_check_route(),
            em_check_open: ls_em_check_open(),
            em_check_points: ls_em_check_points(),
            em_check_min: ls_em_check_min(),
            em_check_ratio: ls_em_check_ratio(),
            em_check_avg: ls_em_check_avg(),
            moon_title: ls_moon_title(),
            moon_on: ls_moon_on(),
            moon_desc: ls_moon_desc(),
            moon_date: ls_moon_date(),
            moon_time: ls_moon_time(),
            moon_full: ls_moon_full(),
            moon_place: ls_moon_place(),
            moon_pick: ls_moon_pick(),
            moon_north: ls_moon_north(),
            moon_lamps_off: ls_moon_lamps_off(),
            moon_readout: ls_moon_readout(),
            moon_below: ls_moon_below(),
            moon_indoor: ls_moon_indoor(),
            sun_readout: ls_sun_readout(),
            twilight_readout: ls_twilight_readout(),
            night_readout: ls_night_readout(),
            em_check_note: ls_em_check_note(),
            em_off_hint: ls_em_off_hint(),
            em_measure: ls_em_measure(),
            em_check_band: ls_em_check_band(),
            em_check_stairs: ls_em_check_stairs(),
            em_check_room: ls_em_check_room(),
            em_adapting: ls_em_adapting(),
            em_adapted: ls_em_adapted(),
            em_replay: ls_em_replay(),
            back_to_designer: ls_back_to_designer(),
        }
    }
}

fn ls_intro_title() -> String {
    "See your luminaire at work".into()
}
fn ls_intro_lead() -> String {
    "Everything you see here is lit by the photometric data of {name}: a path tracer sends rays from the real intensity table into the scene. The picture starts grainy and sharpens as more rays arrive.".into()
}
fn ls_intro_step1_title() -> String {
    "Choose a scene".into()
}
fn ls_intro_step1() -> String {
    "Street, parking lot, facade or office. The luminaire is mounted at a typical height and aimed automatically.".into()
}
fn ls_intro_step2_title() -> String {
    "Choose a view".into()
}
fn ls_intro_step2() -> String {
    "Photo shows what the eye sees. Illuminance paints lux values in colour. Grid places standard measurement points and reports averages and uniformity.".into()
}
fn ls_intro_step3_title() -> String {
    "Look around and adjust".into()
}
fn ls_intro_step3() -> String {
    "Drag to orbit, scroll to zoom. Change mounting height, tilt, spacing and the number of luminaires in the panel on the left.".into()
}
fn ls_intro_start() -> String {
    "Let's go".into()
}
fn ls_intro_remember() -> String {
    "Don't show this again".into()
}
fn ls_help() -> String {
    "Help".into()
}
fn ls_hint_render() -> String {
    "Drag to look around · scroll to zoom · switch to Illuminance to see lux values".into()
}
fn ls_hint_isolux() -> String {
    "Colour = illuminance in lux on every surface (scale in the panel) · lines every {step} lx"
        .into()
}
fn ls_hint_points() -> String {
    "Points = measurement grids per EN 12464-1 / EN 13201-3 · the table shows average Em, minimum Emin and uniformity Uo".into()
}
fn ls_refining() -> String {
    "Refining image… {pct} %".into()
}
fn ls_complete() -> String {
    "Image complete".into()
}
fn ls_measuring_points() -> String {
    "Measuring {n} points…".into()
}
fn ls_step_scene() -> String {
    "1 · Scene".into()
}
fn ls_step_view() -> String {
    "2 · View".into()
}
fn ls_step_placement() -> String {
    "3 · Placement".into()
}
fn ls_light_camera() -> String {
    "Light and camera".into()
}
fn ls_advanced() -> String {
    "Rays (advanced)".into()
}
fn ls_scene_street() -> String {
    "Street".into()
}
fn ls_scene_parking() -> String {
    "Parking".into()
}
fn ls_scene_facade() -> String {
    "Facade".into()
}
fn ls_scene_office() -> String {
    "Office".into()
}
fn ls_desc_street() -> String {
    "Two-lane road with cycle lane, sidewalks and a facade that catches spill light.".into()
}
fn ls_desc_parking() -> String {
    "Parking bays in the open, measured on the ground.".into()
}
fn ls_desc_facade() -> String {
    "Grazing or washing light on a building front.".into()
}
fn ls_desc_office() -> String {
    "Workplaces, measured on the 0.75 m desk plane.".into()
}
fn ls_mode_render() -> String {
    "Photo".into()
}
fn ls_mode_isolux() -> String {
    "Illuminance".into()
}
fn ls_mode_points() -> String {
    "Grid".into()
}
fn ls_mode_render_desc() -> String {
    "What the eye sees at night.".into()
}
fn ls_mode_isolux_desc() -> String {
    "Lux on every surface as colour, with isolux lines.".into()
}
fn ls_mode_points_desc() -> String {
    "Standard measurement points with Em, Emin and Uo per grid.".into()
}
fn ls_isolines_on_photo() -> String {
    "Isolux lines on the photo".into()
}
fn ls_legend_lines() -> String {
    "lines every {step} lx".into()
}
fn ls_col_grid() -> String {
    "Grid".into()
}
fn ls_col_em() -> String {
    "Em".into()
}
fn ls_col_emin() -> String {
    "Emin".into()
}
fn ls_col_uo() -> String {
    "Uo".into()
}
fn ls_measuring() -> String {
    "measuring…".into()
}
fn ls_stats_explain() -> String {
    "Em = average, Emin = lowest point, Uo = Emin / Em (uniformity). Typical targets: roads Uo ≥ 0.4, office task areas Uo ≥ 0.6.".into()
}
fn ls_mounting_height() -> String {
    "Mounting height".into()
}
fn ls_height_above_floor() -> String {
    "Height above floor".into()
}
fn ls_ceiling_height() -> String {
    "Ceiling height".into()
}
fn ls_distance_to_facade() -> String {
    "Distance to facade".into()
}
fn ls_tilt() -> String {
    "Tilt".into()
}
fn ls_aim_auto() -> String {
    "Aim automatically (throw towards the road / facade)".into()
}
fn ls_rotation() -> String {
    "Rotation".into()
}
fn ls_luminaires() -> String {
    "Luminaires".into()
}
fn ls_spacing() -> String {
    "Spacing".into()
}
fn ls_layout_single() -> String {
    "One side".into()
}
fn ls_layout_opposite() -> String {
    "Opposite".into()
}
fn ls_layout_staggered() -> String {
    "Staggered".into()
}
fn ls_facade_render() -> String {
    "Rendered facade".into()
}
fn ls_facade_brick() -> String {
    "Brick facade".into()
}
fn dp_scenes_title() -> String {
    "Scenes".into()
}
fn dp_floors_title() -> String {
    "Floors".into()
}
fn ls_person_for_scale() -> String {
    "Person for scale".into()
}
fn ls_sensor_volume_3d() -> String {
    "Show the detection volume in 3D".into()
}
fn ls_em_title() -> String {
    "🚨 Emergency lighting".into()
}
fn ls_em_mode() -> String {
    "Emergency mode (mains failure)".into()
}
fn ls_em_mode_desc() -> String {
    "Normal lighting off, emergency luminaires on at their emergency flux × maintenance factor. The picture starts dark, as at the moment the power fails, and adapts like an eye; points take direct light only, as the emergency lighting standards count it.".into()
}
fn ls_em_marks() -> String {
    "Show the plan markings (route, open area, equipment)".into()
}
fn ls_em_marks_off() -> String {
    "As a person escaping sees it: no markings.".into()
}
fn ls_em_walk() -> String {
    "Walk the route at eye height (1.6 m)".into()
}
fn ls_em_route() -> String {
    "Route {n}".into()
}
fn ls_em_walk_at() -> String {
    "{m} of {len} m".into()
}
fn ls_em_walk_play() -> String {
    "▶ Walk".into()
}
fn ls_em_walk_pause() -> String {
    "⏸ Pause".into()
}
fn ls_em_walk_exit() -> String {
    "Back to the overview".into()
}
fn ls_em_check_route() -> String {
    "Escape route (centre line)".into()
}
fn ls_em_check_open() -> String {
    "Open area (without the 0.5 m border)".into()
}
fn ls_em_check_points() -> String {
    "Equipment (vertical)".into()
}
fn ls_em_check_min() -> String {
    "Emin {v} lx (≥ {req})".into()
}
fn ls_em_check_ratio() -> String {
    "Emax / Emin {v} (≤ {req})".into()
}
fn ls_moon_title() -> String {
    "☀️🌙 Sun & moon".into()
}
fn ls_moon_on() -> String {
    "Daylight and moonlight".into()
}
fn ls_moon_desc() -> String {
    "Natural light for a date, time and place under a clear sky: by day the sun with its shadows and the daylit sky, at dusk the twilight sky, at night the moon and the stars; in the picture and in the lux values. Codes do not count it, emergency mode leaves it out.".into()
}
fn ls_moon_date() -> String {
    "Date".into()
}
fn ls_moon_time() -> String {
    "Local time".into()
}
fn ls_moon_full() -> String {
    "→ Next full moon".into()
}
fn ls_moon_place() -> String {
    "Place: {place}".into()
}
fn ls_moon_pick() -> String {
    "🌍 Pick on the globe".into()
}
fn ls_moon_north() -> String {
    "North in the scene".into()
}
fn ls_moon_lamps_off() -> String {
    "Luminaires off (natural light alone)".into()
}
fn ls_moon_readout() -> String {
    "{phase} {pct} % · {alt}° up · {lx} lx on open ground (beam {beam} lx, sky {sky} lx)".into()
}
fn ls_moon_below() -> String {
    "The moon is below the horizon at this time.".into()
}
fn ls_sun_readout() -> String {
    "☀️ Sun {alt}° up · {lx} lx on open ground (beam {beam} lx, sky {sky} lx)".into()
}
fn ls_twilight_readout() -> String {
    "🌆 Twilight (sun {alt}°) · {lx} lx on open ground".into()
}
fn ls_night_readout() -> String {
    "✨ Starlight · {lx} lx".into()
}
fn ls_moon_indoor() -> String {
    "The moon lights outdoor scenes.".into()
}
fn ls_em_check_avg() -> String {
    "Eavg {v} lx (≥ {req})".into()
}
fn ls_em_check_note() -> String {
    "Check in the Light scene: direct light, points every 0.5 m. The Interior designer’s results are the reference.".into()
}
fn ls_em_off_hint() -> String {
    "Switch emergency mode on to measure the route.".into()
}
fn ls_em_measure() -> String {
    "📍 Measure (Grid view)".into()
}
fn ls_em_check_band() -> String {
    "Escape route (central half)".into()
}
fn ls_em_check_stairs() -> String {
    "Stairs / refuge (central half)".into()
}
fn ls_em_check_room() -> String {
    "Room (whole floor)".into()
}
fn ls_em_adapting() -> String {
    "👁 Eyes adapting to the dark… {pct} %".into()
}
fn ls_em_adapted() -> String {
    "👁 Adapted: {stops} stops brighter than when the power failed. Kept below full adaptation, so emergency light still looks dimmer than normal light.".into()
}
fn ls_em_replay() -> String {
    "⚡ Power failure again".into()
}
fn ls_back_to_designer() -> String {
    "✏️ Back to the {from}".into()
}
fn ls_save_scene() -> String {
    "💾 Save in the project".into()
}
fn ls_scene_name() -> String {
    "Scene name".into()
}
fn ls_scene_saved() -> String {
    "Saved in “{project}”; changes are saved automatically.".into()
}
fn ls_scene_unsaved() -> String {
    "Not saved in the project yet; save it to put it into the project file.".into()
}
fn ls_scene_planned() -> String {
    "📐 Plan".into()
}
fn ls_from_interior() -> String {
    "Interior designer".into()
}
fn ls_from_street() -> String {
    "Street designer".into()
}
fn ls_from_outdoor() -> String {
    "Outdoor designer".into()
}
fn ls_desc_planned() -> String {
    "From the {from}: {name}. Move luminaires, sensors and the person here to try alternatives; the plan itself stays as it is.".into()
}
fn ls_open_in_light_scene() -> String {
    "🎬 Open in Light scene".into()
}
fn ls_open_in_light_scene_tip() -> String {
    "Check this plan path traced: the room or area with its luminaires and sensors.".into()
}
fn ls_planned_mixed_note() -> String {
    "Several luminaire types in the plan: all are shown with the main luminaire for now.".into()
}
fn ls_auto_quick() -> String {
    "Quick preview while the camera or an object moves".into()
}
fn ls_denoise() -> String {
    "Smooth the noise of the reflected light (picture only, not the lux values)".into()
}
fn ls_quality() -> String {
    "Quality".into()
}
fn ls_quality_quick() -> String {
    "⚡ Quick".into()
}
fn ls_quality_balanced() -> String {
    "Balanced".into()
}
fn ls_quality_high() -> String {
    "✨ High".into()
}
fn ls_quality_desc_quick() -> String {
    "Approximate preview: direct light plus an estimated even fill for the reflected light, lower resolution, no haze. Fast for moving things around; lux values are direct light only.".into()
}
fn ls_quality_desc_balanced() -> String {
    "One bounce of reflected light, every lamp at the first hit and one random lamp after it, medium resolution.".into()
}
fn ls_quality_desc_high() -> String {
    "Full path tracing at full resolution, every lamp at every bounce: the reference picture, slow on small GPUs.".into()
}
fn ls_gpu_reset_note() -> String {
    "The browser reset the GPU: quality lowered to Quick.".into()
}
fn ls_gpu_gone_note() -> String {
    "No GPU after the reset: tracing on the CPU. Reload the page to use the GPU again.".into()
}
fn ls_step_sensors() -> String {
    "4 · Sensors".into()
}
fn ls_sensors_desc() -> String {
    "Presence / motion detectors switch the luminaires: drag the person or a car into a detection area and the light comes on.".into()
}
fn ls_sensor_file() -> String {
    "Sensor".into()
}
fn ls_sensor_none() -> String {
    "No sensor files in the project".into()
}
fn ls_sensor_load_demo() -> String {
    "Load demo sensors".into()
}
fn ls_sensor_count() -> String {
    "Sensors".into()
}
fn ls_sensor_height() -> String {
    "Sensor height".into()
}
fn ls_sensor_motion() -> String {
    "Detect".into()
}
fn ls_control_together() -> String {
    "All luminaires together".into()
}
fn ls_control_nearest() -> String {
    "Each luminaire with its nearest sensor".into()
}
fn ls_idle_level() -> String {
    "Without detection".into()
}
fn ls_idle_off() -> String {
    "off".into()
}
fn ls_move_objects() -> String {
    "✋ Move objects".into()
}
fn ls_move_hint() -> String {
    "Drag a luminaire, the person, a car or a sensor on the picture.".into()
}
fn ls_reset_moves() -> String {
    "Put objects back".into()
}
fn ls_status_detected() -> String {
    "Detected: {what} · {on} of {n} luminaires on".into()
}
fn ls_status_idle() -> String {
    "Nothing detected · luminaires at {pct} %".into()
}
fn ls_sensor_dim() -> String {
    "Sensors switch the luminaires".into()
}
fn ls_sensor_dim_off_note() -> String {
    "Off: the sensors only detect, the luminaires stay at full output (as in the designer). Turn it on and move the person or a car to try the control.".into()
}
fn ls_status_dim_off() -> String {
    "Sensor control off · luminaires at full output".into()
}
fn ls_status_person() -> String {
    "person".into()
}
fn ls_status_cars() -> String {
    "{n} car(s)".into()
}
fn ls_status_no_area() -> String {
    "This sensor detects nothing at {h} m.".into()
}
fn ls_sensor_area() -> String {
    "Detection area Ø {d} m at {h} m".into()
}
fn ls_cct_from_file() -> String {
    "Colour temperature from the file".into()
}
fn ls_cct() -> String {
    "Colour temperature".into()
}
fn ls_haze() -> String {
    "Haze".into()
}
fn ls_exposure() -> String {
    "Exposure".into()
}
fn ls_glare() -> String {
    "Veiling glare".into()
}
fn ls_bounces() -> String {
    "Bounces".into()
}
fn ls_reset_view() -> String {
    "Reset view".into()
}
fn ls_restart() -> String {
    "Restart tracer".into()
}
fn ls_restart_tip() -> String {
    "Start the accumulation over; rebuilds the GPU if it was lost".into()
}
fn ls_nav_hint() -> String {
    "Drag to orbit, right-drag or shift-drag to pan, wheel to zoom.".into()
}
fn ls_compute() -> String {
    "Compute".into()
}
fn ls_per_pixel() -> String {
    "Per pixel".into()
}
fn ls_per_point() -> String {
    "Per point".into()
}
fn ls_per_frame() -> String {
    "Per frame".into()
}
fn ls_samples_line() -> String {
    "{s} / {smax} samples per pixel · {p} / {pmax} per point · key {key} lx".into()
}
fn ls_cpu_note() -> String {
    "The CPU runs the same transport in Rust at preview size: slow, but it works without WebGPU and cross-checks the grid values.".into()
}
fn ls_no_webgpu() -> String {
    "No WebGPU: tracing on the CPU at preview size".into()
}
fn ls_starting() -> String {
    "Starting WebGPU…".into()
}
fn ls_waiting() -> String {
    "Waiting for the viewer…".into()
}
fn ls_summary() -> String {
    "{name} · {lm} lm · peak {cd} cd · throw C{c} ({pct} %)".into()
}

/// Start-page guide ("what would you like to do?") on the dashboard.
/// Every field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardGuide {
    #[serde(default = "dg_title")]
    pub title: String,
    #[serde(default = "dg_step1")]
    pub step1: String,
    #[serde(default = "dg_step2")]
    pub step2: String,
    #[serde(default = "dg_selected")]
    pub selected: String,
    #[serde(default = "dg_nothing_selected")]
    pub nothing_selected: String,
    #[serde(default = "dg_open_editor")]
    pub open_editor: String,
    #[serde(default = "dg_open_editor_desc")]
    pub open_editor_desc: String,
    #[serde(default = "dg_light_scene")]
    pub light_scene: String,
    #[serde(default = "dg_light_scene_desc")]
    pub light_scene_desc: String,
    #[serde(default = "dg_area_designer")]
    pub area_designer: String,
    #[serde(default = "dg_area_designer_desc")]
    pub area_designer_desc: String,
    #[serde(default = "dg_pdf")]
    pub pdf: String,
    #[serde(default = "dg_compare")]
    pub compare: String,
    #[serde(default = "dg_compare_hint")]
    pub compare_hint: String,
    #[serde(default = "dg_zoom")]
    pub zoom: String,
    #[serde(default = "dg_mode_overview")]
    pub mode_overview: String,
    #[serde(default = "dg_mode_beam_angles")]
    pub mode_beam_angles: String,
    #[serde(default = "dg_mode_beam_intensities")]
    pub mode_beam_intensities: String,
    #[serde(default = "dg_mode_ugr")]
    pub mode_ugr: String,
    #[serde(default = "dg_about_site")]
    pub about_site: String,
}

impl Default for DashboardGuide {
    fn default() -> Self {
        Self {
            title: dg_title(),
            step1: dg_step1(),
            step2: dg_step2(),
            selected: dg_selected(),
            nothing_selected: dg_nothing_selected(),
            open_editor: dg_open_editor(),
            open_editor_desc: dg_open_editor_desc(),
            light_scene: dg_light_scene(),
            light_scene_desc: dg_light_scene_desc(),
            area_designer: dg_area_designer(),
            area_designer_desc: dg_area_designer_desc(),
            pdf: dg_pdf(),
            compare: dg_compare(),
            compare_hint: dg_compare_hint(),
            zoom: dg_zoom(),
            mode_overview: dg_mode_overview(),
            mode_beam_angles: dg_mode_beam_angles(),
            mode_beam_intensities: dg_mode_beam_intensities(),
            mode_ugr: dg_mode_ugr(),
            about_site: dg_about_site(),
        }
    }
}

fn dg_title() -> String {
    "What would you like to do?".into()
}
fn dg_step1() -> String {
    "Pick a luminaire from the list below, or drop your own LDT / IES file anywhere on this page."
        .into()
}
fn dg_step2() -> String {
    "Then open it:".into()
}
fn dg_selected() -> String {
    "Selected:".into()
}
fn dg_nothing_selected() -> String {
    "nothing selected yet".into()
}
fn dg_open_editor() -> String {
    "Editor & diagrams".into()
}
fn dg_open_editor_desc() -> String {
    "Polar, cartesian, isolux, BUG rating, validation, export".into()
}
fn dg_light_scene() -> String {
    "Light scene".into()
}
fn dg_light_scene_desc() -> String {
    "Path-traced street, parking lot, facade or office with lux values".into()
}
fn dg_area_designer() -> String {
    "Outdoor designer".into()
}
fn dg_area_designer_desc() -> String {
    "Place several luminaires and check the lux on the ground".into()
}
fn dg_pdf() -> String {
    "PDF report".into()
}
fn dg_compare() -> String {
    "Compare".into()
}
fn dg_compare_hint() -> String {
    "Ctrl / ⌘ + click a second row to compare two luminaires".into()
}
fn dg_zoom() -> String {
    "Zoom diagram".into()
}

/// Feature overview on the dashboard; every field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardFeatures {
    #[serde(default = "df_heading")]
    pub heading: String,
    #[serde(default = "df_show")]
    pub show: String,
    #[serde(default = "df_hide")]
    pub hide: String,
    #[serde(default = "df_drop_hint")]
    pub drop_hint: String,
    #[serde(default = "df_editor_title")]
    pub editor_title: String,
    #[serde(default = "df_validation_title")]
    pub validation_title: String,
    #[serde(default = "df_bug_title")]
    pub bug_title: String,
    #[serde(default = "df_compare_title")]
    pub compare_title: String,
    #[serde(default = "df_bim_title")]
    pub bim_title: String,
    #[serde(default = "df_report_title")]
    pub report_title: String,
    #[serde(default = "df_light_scene_title")]
    pub light_scene_title: String,
    #[serde(default = "df_scene_3d_title")]
    pub scene_3d_title: String,
    #[serde(default = "df_area_title")]
    pub area_title: String,
    #[serde(default = "df_interior_title")]
    pub interior_title: String,
    #[serde(default = "df_maps_title")]
    pub maps_title: String,
    #[serde(default = "df_street_title")]
    pub street_title: String,
    #[serde(default = "df_spectral_title")]
    pub spectral_title: String,
    #[serde(default = "df_greenhouse_title")]
    pub greenhouse_title: String,
    #[serde(default = "df_daylight_title")]
    pub daylight_title: String,
    #[serde(default = "df_skyglow_title")]
    pub skyglow_title: String,
    #[serde(default = "df_gonio_title")]
    pub gonio_title: String,
    #[serde(default = "df_tm25_title")]
    pub tm25_title: String,
    #[serde(default = "df_digitizer_title")]
    pub digitizer_title: String,
    #[serde(default = "df_gldf_title")]
    pub gldf_title: String,
    #[serde(default = "df_quiz_title")]
    pub quiz_title: String,
    #[serde(default = "df_editor_desc")]
    pub editor_desc: String,
    #[serde(default = "df_validation_desc")]
    pub validation_desc: String,
    #[serde(default = "df_bug_desc")]
    pub bug_desc: String,
    #[serde(default = "df_compare_desc")]
    pub compare_desc: String,
    #[serde(default = "df_bim_desc")]
    pub bim_desc: String,
    #[serde(default = "df_report_desc")]
    pub report_desc: String,
    #[serde(default = "df_light_scene_desc")]
    pub light_scene_desc: String,
    #[serde(default = "df_scene_3d_desc")]
    pub scene_3d_desc: String,
    #[serde(default = "df_area_desc")]
    pub area_desc: String,
    #[serde(default = "df_interior_desc")]
    pub interior_desc: String,
    #[serde(default = "df_maps_desc")]
    pub maps_desc: String,
    #[serde(default = "df_street_desc")]
    pub street_desc: String,
    #[serde(default = "df_spectral_desc")]
    pub spectral_desc: String,
    #[serde(default = "df_greenhouse_desc")]
    pub greenhouse_desc: String,
    #[serde(default = "df_daylight_desc")]
    pub daylight_desc: String,
    #[serde(default = "df_skyglow_desc")]
    pub skyglow_desc: String,
    #[serde(default = "df_gonio_desc")]
    pub gonio_desc: String,
    #[serde(default = "df_tm25_desc")]
    pub tm25_desc: String,
    #[serde(default = "df_digitizer_desc")]
    pub digitizer_desc: String,
    #[serde(default = "df_gldf_desc")]
    pub gldf_desc: String,
    #[serde(default = "df_quiz_desc")]
    pub quiz_desc: String,
    #[serde(default = "df_spectrum_lab_title")]
    pub spectrum_lab_title: String,
    #[serde(default = "df_spectrum_lab_desc")]
    pub spectrum_lab_desc: String,
    #[serde(default = "df_colour_quality_title")]
    pub colour_quality_title: String,
    #[serde(default = "df_colour_quality_desc")]
    pub colour_quality_desc: String,
    #[serde(default = "df_sensor_title")]
    pub sensor_title: String,
    #[serde(default = "df_sensor_desc")]
    pub sensor_desc: String,
}

impl Default for DashboardFeatures {
    fn default() -> Self {
        Self {
            heading: df_heading(),
            show: df_show(),
            hide: df_hide(),
            drop_hint: df_drop_hint(),
            editor_title: df_editor_title(),
            validation_title: df_validation_title(),
            bug_title: df_bug_title(),
            compare_title: df_compare_title(),
            bim_title: df_bim_title(),
            report_title: df_report_title(),
            light_scene_title: df_light_scene_title(),
            scene_3d_title: df_scene_3d_title(),
            area_title: df_area_title(),
            interior_title: df_interior_title(),
            maps_title: df_maps_title(),
            street_title: df_street_title(),
            spectral_title: df_spectral_title(),
            greenhouse_title: df_greenhouse_title(),
            daylight_title: df_daylight_title(),
            skyglow_title: df_skyglow_title(),
            gonio_title: df_gonio_title(),
            tm25_title: df_tm25_title(),
            digitizer_title: df_digitizer_title(),
            gldf_title: df_gldf_title(),
            quiz_title: df_quiz_title(),
            editor_desc: df_editor_desc(),
            validation_desc: df_validation_desc(),
            bug_desc: df_bug_desc(),
            compare_desc: df_compare_desc(),
            bim_desc: df_bim_desc(),
            report_desc: df_report_desc(),
            light_scene_desc: df_light_scene_desc(),
            scene_3d_desc: df_scene_3d_desc(),
            area_desc: df_area_desc(),
            interior_desc: df_interior_desc(),
            maps_desc: df_maps_desc(),
            street_desc: df_street_desc(),
            spectral_desc: df_spectral_desc(),
            greenhouse_desc: df_greenhouse_desc(),
            daylight_desc: df_daylight_desc(),
            skyglow_desc: df_skyglow_desc(),
            gonio_desc: df_gonio_desc(),
            tm25_desc: df_tm25_desc(),
            digitizer_desc: df_digitizer_desc(),
            gldf_desc: df_gldf_desc(),
            quiz_desc: df_quiz_desc(),
            spectrum_lab_title: df_spectrum_lab_title(),
            spectrum_lab_desc: df_spectrum_lab_desc(),
            colour_quality_title: df_colour_quality_title(),
            colour_quality_desc: df_colour_quality_desc(),
            sensor_title: df_sensor_title(),
            sensor_desc: df_sensor_desc(),
        }
    }
}

fn df_heading() -> String {
    "Everything on this site".into()
}
fn df_show() -> String {
    "Show all features".into()
}
fn df_hide() -> String {
    "Hide features".into()
}
fn df_drop_hint() -> String {
    "Most tools work on the luminaire you pick or drop; the rest open their own page.".into()
}
fn df_editor_title() -> String {
    "Editor & diagrams".into()
}
fn df_validation_title() -> String {
    "Validation".into()
}
fn df_bug_title() -> String {
    "BUG & LCS rating".into()
}
fn df_compare_title() -> String {
    "Compare".into()
}
fn df_bim_title() -> String {
    "Export & BIM".into()
}
fn df_report_title() -> String {
    "PDF report".into()
}
fn df_light_scene_title() -> String {
    "Light scene".into()
}
fn df_scene_3d_title() -> String {
    "3D scene".into()
}
fn df_area_title() -> String {
    "Outdoor designer".into()
}
fn df_interior_title() -> String {
    "Interior designer".into()
}
fn df_maps_title() -> String {
    "Site map".into()
}
fn df_street_title() -> String {
    "Street design".into()
}
fn df_spectral_title() -> String {
    "Spectral lab".into()
}
fn df_greenhouse_title() -> String {
    "Greenhouse".into()
}
fn df_daylight_title() -> String {
    "Daylight sky".into()
}
fn df_skyglow_title() -> String {
    "Skyglow".into()
}
fn df_gonio_title() -> String {
    "Virtual goniophotometer".into()
}
fn df_tm25_title() -> String {
    "TM-25 ray files".into()
}
fn df_digitizer_title() -> String {
    "Chart digitizer".into()
}
fn df_gldf_title() -> String {
    "GLDF containers".into()
}
fn df_quiz_title() -> String {
    "Lighting quiz".into()
}
fn df_editor_desc() -> String {
    "Edit LDT / IES / ATLA values; polar, cartesian, 3D, heatmap, cone, isolux and beam-angle diagrams".into()
}
fn df_validation_desc() -> String {
    "Checks the file against the EN 13032 / IES LM-63 rules and explains every warning".into()
}
fn df_bug_desc() -> String {
    "IES TM-15 backlight, uplight and glare rating with the luminaire classification system".into()
}
fn df_compare_desc() -> String {
    "Two luminaires side by side: diagrams, flux, efficacy and distribution differences".into()
}
fn df_bim_desc() -> String {
    "LDT, IES, ATLA XML / JSON, SVG, PNG and BIM geometry for your planning tools".into()
}
fn df_report_desc() -> String {
    "Datasheet-style report with diagrams and tables, typeset in the browser".into()
}
fn df_light_scene_desc() -> String {
    "Path-traced street, parking lot, facade or office lit by the real intensity table, with lux grids and isolux".into()
}
fn df_scene_3d_desc() -> String {
    "Walk through a room, road or parking lot with the luminaire as a game-engine light".into()
}
fn df_area_desc() -> String {
    "Place several luminaires on an area and read the illuminance on the ground".into()
}
fn df_interior_desc() -> String {
    "Rooms with zones, workplanes and uniformity per EN 12464-1".into()
}
fn df_maps_desc() -> String {
    "Plan on an OpenStreetMap map of the site: find it on the globe, draw the area, place the poles"
        .into()
}
fn df_street_desc() -> String {
    "Multi-luminaire road lighting against EN 13201, RP-8, CJJ 45 and MLO".into()
}
fn df_spectral_desc() -> String {
    "Spectra, CCT, CRI, TM-30, melanopic and horticultural PPFD from SPD data".into()
}
fn df_greenhouse_desc() -> String {
    "Grow lights and daylight through spectral glazing with a canopy PPFD map and Monte Carlo check"
        .into()
}
fn df_daylight_desc() -> String {
    "Sun position, clear and overcast sky and daylight factors for any place and date".into()
}
fn df_skyglow_desc() -> String {
    "Night-sky brightness and light-pollution demo with real star data".into()
}
fn df_gonio_desc() -> String {
    "Monte Carlo measurement of lamps with covers and reflectors; LDT from a design".into()
}
fn df_tm25_desc() -> String {
    "Near-field LED ray sets: far-field solid, spectrum, luminance map and LDT / ATLA export. Also at tm25.eu.".into()
}
fn df_digitizer_desc() -> String {
    "Drop a spectrum chart image and get an SPD file attached to the luminaire".into()
}
fn df_gldf_desc() -> String {
    "Drop a .gldf: photometry plus the manufacturer's L3D body in the Light scene".into()
}
fn df_quiz_desc() -> String {
    "175 questions on photometry and lighting design in eight languages".into()
}
fn dg_mode_overview() -> String {
    "Overview".into()
}
fn dg_mode_beam_angles() -> String {
    "Beam angles".into()
}
fn dg_mode_beam_intensities() -> String {
    "Intensities".into()
}
fn dg_mode_ugr() -> String {
    "UGR table".into()
}
fn ls_scene_greenhouse() -> String {
    "Greenhouse".into()
}
fn ls_desc_greenhouse() -> String {
    "Glasshouse with two crop benches; values on the canopy in PPFD (µmol/m²/s) with the daily light integral.".into()
}
fn ls_canopy_height() -> String {
    "Canopy height".into()
}
fn ls_photoperiod() -> String {
    "Photoperiod".into()
}
fn ls_ppfd_from_spd() -> String {
    "PPFD from the luminaire's spectrum: {f} µmol per lx·s".into()
}
fn ls_mel_title() -> String {
    "Melanopic EDI at the eye".into()
}
fn ls_mel_values() -> String {
    "{mean} lx mean · {min} lx at the darkest position (vertical illuminance at eye height, 1.2 m, × melanopic DER {der} of the luminaire's spectrum, CIE S 026)".into()
}
fn ls_mel_day_ok() -> String {
    "The daytime recommendation of at least 250 lx melanopic EDI is met at every eye position."
        .into()
}
fn ls_mel_day_low() -> String {
    "The daytime recommendation of at least 250 lx melanopic EDI is not met everywhere: {min} lx at the darkest position.".into()
}
fn ls_mel_no_spd() -> String {
    "No spectrum in the file, so no melanopic values. Vertical illuminance at eye height: {mean} lx mean, {min} lx minimum. Load a TM-33 / ATLA file or attach a spectrum.".into()
}
fn ls_mel_note() -> String {
    "Recommendations (Brown et al. 2022): by day at least 250 lx, in the evening at most 10 lx, at night at most 1 lx melanopic EDI at the eye. Electric light only; daylight adds to it.".into()
}
fn ls_mel_card_der() -> String {
    "Melanopic DER {der} (D65 daylight = 1)".into()
}
fn ls_mel_card_edi() -> String {
    "{lux} lx at the eye give {edi} lx melanopic EDI".into()
}
fn ls_mel_card_need() -> String {
    "250 lx melanopic EDI need {lux} lx at the eye".into()
}
fn ls_mel_card_estimate() -> String {
    "Estimated from the colour temperature: this file has no spectrum.".into()
}
fn ls_ppfd_assumed() -> String {
    "No spectrum in the file: PPFD assumes a white LED, {f} µmol per lx·s. Load an ATLA / TM-33 file or attach an SPD for the real factor.".into()
}
fn ls_dli() -> String {
    "DLI".into()
}
fn ls_dli_explain() -> String {
    "DLI = PPFD average × photoperiod, in mol/m²/day. Leafy greens want 12–17, fruiting crops 20–30.".into()
}
fn ls_hint_ppfd() -> String {
    "Colour = PPFD in µmol/m²/s on every surface (scale in the panel) · lines every {step}".into()
}
fn ls_unit_ppfd() -> String {
    "µmol/m²/s".into()
}
fn dg_about_site() -> String {
    "What is Candelabra?".into()
}
fn df_colour_quality_title() -> String {
    "Colour quality".into()
}
fn df_colour_quality_desc() -> String {
    "TM-30 colour vector graphic, Rf / Rg, CRI Ra, R9 and R1–R15 and Duv from the spectrum, as one card; demo LED included".into()
}
fn df_sensor_title() -> String {
    "Sensors".into()
}
fn df_sensor_desc() -> String {
    "Presence and motion detectors from GLDF, sensor LDT or SensXML: detection areas per motion type and mounting height, range diagrams".into()
}
fn df_spectrum_lab_title() -> String {
    "Spectrum Lab".into()
}
fn df_spectrum_lab_desc() -> String {
    "Photon-by-photon spectral Monte Carlo: night vision (S/P), circadian (melanopic DER), mesopic road luminance, colour over angle and a dark-sky report".into()
}

/// The product database's picker (`ui.products`); every missing field
/// falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiProducts {
    pub title: String,
    pub about: String,
    pub intro: String,
    pub search: String,
    pub placeholder: String,
    pub searching: String,
    pub found: String,
    pub understood: String,
    pub none: String,
    pub failed: String,
    pub not_set: String,
    pub col_manufacturer: String,
    pub col_product: String,
    pub col_variant: String,
    pub col_article: String,
    pub col_flux: String,
    pub col_power: String,
    pub col_cct: String,
    pub col_cri: String,
    pub more: String,
    pub loading: String,
    pub taken: String,
    pub unreadable: String,
    pub diagrams: String,
    pub interior: String,
    pub source: String,
    pub room_title: String,
    pub room_intro: String,
    pub mounting: String,
    pub mounting_any: String,
    pub mounting_recessed: String,
    pub mounting_surface: String,
    pub mounting_pendant: String,
    pub room_words: String,
    pub room_words_hint: String,
    pub room_even: String,
    pub room_partial: String,
    pub room_find: String,
    pub room_finding: String,
    pub room_failed: String,
    pub room_found: String,
    pub room_col_count: String,
    pub room_note: String,
    pub filters: String,
    pub filters_note: String,
    pub environment: String,
    pub env_interior: String,
    pub env_exterior: String,
    pub any: String,
    pub mounting_pole: String,
    pub mounting_freestanding: String,
    pub ip_min: String,
    pub cri_min: String,
    pub cct: String,
    pub cct_warm: String,
    pub cct_neutral: String,
    pub cct_cool: String,
    pub emergency: String,
    pub emergency_none: String,
    pub emergency_only: String,
    pub with_3d: String,
    pub body_reading: String,
    pub body_taken: String,
    pub body_failed: String,
}

impl Default for UiProducts {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("🗄 Product database"),
            about: s("Find a luminaire in the product database and work with its light distribution."),
            intro: s("Search the product database by product, manufacturer or article number. A click on a row makes that variant the luminaire in work."),
            search: s("Search"),
            placeholder: s("Product, manufacturer, article number …"),
            searching: s("Searching …"),
            found: s("{shown} of {total} variants with a light distribution"),
            understood: s("Read as: {list}"),
            room_title: s("🗄 Luminaires for this room"),
            room_intro: s("Products of the product database, each laid out in this room for its target and ordered by installed power. The room type and size narrow the search."),
            mounting: s("Mounting"),
            mounting_any: s("Any"),
            mounting_recessed: s("Recessed"),
            mounting_surface: s("Surface"),
            mounting_pendant: s("Pendant"),
            room_words: s("Narrow by"),
            room_words_hint: s("4000 K, a manufacturer, a product …"),
            room_even: s("Even light (U₀ ≥ 0.6)"),
            room_partial: s("The time limit was reached: not every product was calculated. Narrow the search, or leave “Even light” off, for a whole answer."),
            room_find: s("Find luminaires"),
            room_finding: s("Searching and calculating …"),
            room_failed: s("The calculation service did not answer."),
            room_found: s("{n} of {total} matching products calculated; ✓ = reaches the target"),
            room_col_count: s("Luminaires"),
            room_note: s("An estimate: lumen method and a grid of direct light, as this designer's. A click on a row makes that product the luminaire in work."),
            none: s("Nothing found."),
            failed: s("The product database did not answer."),
            not_set: s("No product database is set up for this app."),
            col_manufacturer: s("Manufacturer"),
            col_product: s("Product"),
            col_variant: s("Variant"),
            col_article: s("Article"),
            col_flux: s("lm"),
            col_power: s("W"),
            col_cct: s("K"),
            col_cri: s("Ra"),
            more: s("Show more"),
            loading: s("Reading {name} …"),
            taken: s("{name} is the luminaire in work now."),
            unreadable: s("{name}: its light distribution could not be read."),
            diagrams: s("Diagrams"),
            interior: s("Interior designer"),
            source: s("Source: {title}"),
            filters: s("Filters"),
            filters_note: s("Most products do not say where they are for: \"Interior\" leaves out what is clearly for outdoors (by name, catalogue folder, application or pole mounting) and keeps the rest."),
            environment: s("Used"),
            env_interior: s("Interior"),
            env_exterior: s("Exterior"),
            any: s("Any"),
            mounting_pole: s("Pole"),
            mounting_freestanding: s("Free-standing"),
            ip_min: s("Protection"),
            cri_min: s("Colour rendering"),
            cct: s("Light colour"),
            cct_warm: s("Warm (up to 3300 K)"),
            cct_neutral: s("Neutral (3300–5300 K)"),
            cct_cool: s("Cool (from 5300 K)"),
            emergency: s("Emergency luminaires"),
            emergency_none: s("Without"),
            emergency_only: s("Only"),
            with_3d: s("With a 3D model"),
            body_reading: s("Reading the 3D model of {name} …"),
            body_taken: s("The 3D model of {name} is shown in the Light scene."),
            body_failed: s("{name}: its 3D model could not be read; the light distribution is taken."),
        }
    }
}

/// The theme editor, a demonstration of `theme.css` (`ui.theme_editor`);
/// every missing field falls back to English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiThemeEditor {
    pub title: String,
    pub menu: String,
    pub intro: String,
    pub web_only: String,
    pub presets: String,
    pub preset_usual: String,
    pub preset_forest: String,
    pub preset_workshop: String,
    pub preset_rose: String,
    pub preset_ink: String,
    pub colours_light: String,
    pub colours_dark: String,
    pub appearance_hint: String,
    pub accent: String,
    pub own: String,
    pub not_colour: String,
    pub ground: String,
    pub usual: String,
    pub contrast_accent: String,
    pub contrast_text: String,
    pub contrast_note: String,
    pub shape: String,
    pub font: String,
    pub font_usual: String,
    pub font_serif: String,
    pub font_rounded: String,
    pub font_mono: String,
    pub size: String,
    pub corners: String,
    pub sample: String,
    pub sample_primary: String,
    pub sample_button: String,
    pub sample_ok: String,
    pub sample_error: String,
    pub file: String,
    pub file_hint: String,
    pub nothing: String,
    pub save: String,
    pub copy: String,
    pub copied: String,
    pub reset: String,
    pub open: String,
    pub open_hint: String,
    pub opened: String,
    pub opened_kept: String,
    pub opened_unknown: String,
    pub open_failed: String,
    pub names: String,
    pub names_set: String,
    pub names_hint: String,
    pub group: String,
    pub g_accent: String,
    pub g_page: String,
    pub g_text: String,
    pub g_status: String,
    pub g_diagram: String,
    pub g_data: String,
    pub g_view: String,
    pub g_shape: String,
    pub side: String,
    pub side_light: String,
    pub side_dark: String,
    pub side_hint: String,
    pub data_hint: String,
    pub bad_value: String,
    pub extra_kept: String,
    pub g_all: String,
    pub find: String,
    pub unknown_under_look: String,
    pub contrasts: String,
    pub contrasts_hint: String,
    pub col_text: String,
    pub col_ground: String,
    pub col_ratio: String,
    pub col_reads: String,
    pub reads_yes: String,
    pub reads_large: String,
    pub reads_no: String,
    pub reads_unknown: String,
    pub sample_field: String,
    pub sample_slider: String,
    pub sample_switch: String,
    pub sample_choice: String,
    pub sample_card: String,
    pub sample_diagram: String,
    pub sample_warning: String,
    pub report: String,
    pub report_hint: String,
    pub report_save: String,
    pub report_try: String,
    pub report_making: String,
}

impl Default for UiThemeEditor {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            title: s("🖌 Theme editor"),
            menu: s("🖌 Theme editor…"),
            intro: s("Makes the theme file: pick a look, set an accent, a ground, a font and the corners, or any name of the theme by itself, and the app wears it at once. What is set is written below as theme.css."),
            web_only: s("The desktop and mobile apps wear the usual look for now; the file made here is for the web build."),
            presets: s("Ready-made looks"),
            preset_usual: s("Candelabra"),
            preset_forest: s("Forest"),
            preset_workshop: s("Workshop"),
            preset_rose: s("Rose"),
            preset_ink: s("Ink"),
            colours_light: s("Colours of the light appearance"),
            colours_dark: s("Colours of the dark appearance"),
            appearance_hint: s("Each appearance has its own colours: switch with ☀️ / 🌙 at the top to set the other one."),
            accent: s("Accent"),
            own: s("Own accent (#rrggbb)"),
            not_colour: s("Not a colour yet: write it as #rrggbb."),
            ground: s("Ground"),
            usual: s("Usual"),
            contrast_accent: s("Text on the accent"),
            contrast_text: s("Text on the ground"),
            contrast_note: s("Contrast; WCAG AA asks for at least 4.5 : 1."),
            shape: s("Font and corners"),
            font: s("Font"),
            font_usual: s("System"),
            font_serif: s("Serif"),
            font_rounded: s("Rounded"),
            font_mono: s("Monospace"),
            size: s("Text size"),
            corners: s("Corners"),
            sample: s("Sample"),
            sample_primary: s("Primary button"),
            sample_button: s("Button"),
            sample_ok: s("A check that passed"),
            sample_error: s("A check that failed"),
            file: s("The file"),
            file_hint: s("The draft is kept on this device only. To give everyone this look, put the file beside the app as theme.css; nothing has to be built again."),
            nothing: s("Nothing is set: the usual look."),
            save: s("⬇ theme.css"),
            copy: s("Copy"),
            copied: s("✓ Copied"),
            reset: s("↺ Back to the usual look"),
            open: s("📂 Open a theme.css…"),
            open_hint: s("An existing theme file, to go on with it. It is read on this device."),
            opened: s("{n} values taken from {file}."),
            opened_kept: s("{n} other rules are kept as they are."),
            opened_unknown: s("Not names of the theme, left out: {names}"),
            open_failed: s("{file} holds no value of the theme."),
            names: s("Every name of the theme"),
            names_set: s("{n} set"),
            names_hint: s("Each field is one name of the theme file; the grey text is its usual value. A value typed here is worn at once; an empty field is the usual again. Colours as #rrggbb, #rrggbbaa, rgba(…) or color-mix(…)."),
            group: s("Group"),
            g_accent: s("Accent"),
            g_page: s("Page"),
            g_text: s("Text"),
            g_status: s("Status"),
            g_diagram: s("Diagrams"),
            g_data: s("Data colours"),
            g_view: s("3D views"),
            g_shape: s("Font and corners"),
            side: s("Appearance"),
            side_light: s("☀️ Light"),
            side_dark: s("🌙 Dark"),
            side_hint: s("The page shows the other appearance: switch it at the top to see these values."),
            data_hint: s("Optional: the colours of curves, areas and marks in pictures, by their hue. Unset, each picture keeps its own shade. Scales of false colours are not changed."),
            bad_value: s("{name}: not a value the file can hold."),
            extra_kept: s("Kept from the opened file as it is:"),
            g_all: s("All"),
            find: s("Find a name"),
            unknown_under_look: s("Under a look of the site's own, the values not set here come from its file: the editor does not know them."),
            contrasts: s("How well every text reads"),
            contrasts_hint: s("Contrast of each text colour on its ground (WCAG 2), for the appearance edited above: from 4.5 : 1 a text reads at any size, from 3 : 1 only as large text."),
            col_text: s("Text"),
            col_ground: s("On"),
            col_ratio: s("Contrast"),
            col_reads: s("Reads"),
            reads_yes: s("yes"),
            reads_large: s("large text only"),
            reads_no: s("hard to read"),
            reads_unknown: s("not known here"),
            sample_field: s("A field"),
            sample_slider: s("A slider"),
            sample_switch: s("A switch"),
            sample_choice: s("A choice"),
            sample_card: s("A value"),
            sample_diagram: s("A diagram"),
            sample_warning: s("A warning looks like this."),
            report: s("PDF reports"),
            report_hint: s("The look of every PDF report (report-style.typ). Save the file beside the app and name it in candelabra.config.json as report.style."),
            report_save: s("Save report-style.typ"),
            report_try: s("Sample report (PDF)"),
            report_making: s("Making the report…"),
        }
    }
}
