//! The virtual goniophotometer's pieces that are no screen: the cover
//! presets, a TM-25 ray file as a near-field source (with the colour of its
//! rays), the views of the result, and what the traced spectrum says per
//! zone. The physics is `eulumdat_goniosim`; the screen is
//! [`crate::screens::goniometer`].

use std::sync::Arc;

use eulumdat::atla::LuminaireOpticalData;
use eulumdat::diagram::{
    ButterflyDiagram, CartesianDiagram, HeatmapDiagram, PolarDiagram, SvgTheme,
};
use eulumdat::Eulumdat;
use eulumdat_goniosim::nalgebra::{Point3, Vector3};
use eulumdat_goniosim::{
    catalog, luminous_efficacy_at, MaterialParams, RayColour, RaySetSource, SourceSpectrum,
    SpectralDetector, SPECTRAL_BANDS, SPECTRAL_START_NM, SPECTRAL_STEP_NM,
};
use eulumdat_i18n::{GoniosimLocale, GoniosimSpectral};
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{weighted_dose, WeightingCurve};

use crate::ui::fill;
use crate::weighting::num;

/// Rays kept from a ray file for the near-field replay.
pub const RAY_SET_KEEP: usize = 200_000;

/// The photon counts on offer.
pub const PHOTON_PRESETS: [(u64, &str); 7] = [
    (10_000, "10K"),
    (50_000, "50K"),
    (100_000, "100K"),
    (500_000, "500K"),
    (1_000_000, "1M"),
    (5_000_000, "5M"),
    (10_000_000, "10M"),
];

// ---------------------------------------------------------------------------
// The cover
// ---------------------------------------------------------------------------

/// A cover in front of the luminaire: none, a material of the catalogue, or
/// the user's own values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverPreset {
    None,
    ClearPmma,
    SatinPmma,
    OpalLightPmma,
    OpalPmma,
    ClearGlass,
    SatinGlass,
    Custom,
}

impl CoverPreset {
    pub const ALL: [CoverPreset; 8] = [
        Self::None,
        Self::ClearPmma,
        Self::SatinPmma,
        Self::OpalLightPmma,
        Self::OpalPmma,
        Self::ClearGlass,
        Self::SatinGlass,
        Self::Custom,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::ClearPmma => "clear-pmma",
            Self::SatinPmma => "satin-pmma",
            Self::OpalLightPmma => "opal-light-pmma",
            Self::OpalPmma => "opal-pmma",
            Self::ClearGlass => "clear-glass",
            Self::SatinGlass => "satin-glass",
            Self::Custom => "custom",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn label(self, g: &GoniosimLocale) -> String {
        match self {
            Self::None => g.no_cover.clone(),
            Self::Custom => g.custom.clone(),
            Self::ClearPmma => g.mat_clear_pmma.clone(),
            Self::SatinPmma => g.mat_satin_pmma.clone(),
            Self::OpalLightPmma => g.mat_opal_light_pmma.clone(),
            Self::OpalPmma => g.mat_opal_pmma.clone(),
            Self::ClearGlass => g.mat_clear_glass.clone(),
            Self::SatinGlass => g.mat_satin_glass.clone(),
        }
    }

    /// The material of the catalogue (none for no cover and the user's own).
    pub fn params(self) -> Option<MaterialParams> {
        match self {
            Self::None | Self::Custom => None,
            Self::ClearPmma => Some(catalog::clear_pmma_3mm()),
            Self::SatinPmma => Some(catalog::satin_pmma_3mm()),
            Self::OpalLightPmma => Some(catalog::opal_light_pmma_3mm()),
            Self::OpalPmma => Some(catalog::opal_pmma_3mm()),
            Self::ClearGlass => Some(catalog::clear_glass_4mm()),
            Self::SatinGlass => Some(catalog::satin_glass_4mm()),
        }
    }

    pub fn has_cover(self) -> bool {
        self != Self::None
    }
}

// ---------------------------------------------------------------------------
// The views of a light distribution
// ---------------------------------------------------------------------------

/// How the original and the traced distribution are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagramKind {
    Polar,
    Cartesian,
    Heatmap,
    Butterfly,
    /// A picture of a room lit by the luminaire (a shell with a GPU tracer
    /// makes it; see the screen).
    Render,
}

impl DiagramKind {
    /// The views every shell has.
    pub const DRAWN: [DiagramKind; 4] =
        [Self::Polar, Self::Cartesian, Self::Heatmap, Self::Butterfly];

    pub fn id(self) -> &'static str {
        match self {
            Self::Polar => "polar",
            Self::Cartesian => "cartesian",
            Self::Heatmap => "heatmap",
            Self::Butterfly => "3d",
            Self::Render => "render",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::DRAWN
            .into_iter()
            .chain([Self::Render])
            .find(|k| k.id() == id)
    }
}

/// A distribution as a picture; `forced_max`: the scale's top (so that the
/// original and the traced one share it).
pub fn diagram_svg(
    ldt: &Eulumdat,
    kind: DiagramKind,
    c_plane: Option<f64>,
    theme: &SvgTheme,
    size: (f64, f64),
    forced_max: Option<f64>,
) -> String {
    let (w, h) = size;
    match kind {
        DiagramKind::Polar | DiagramKind::Render => {
            PolarDiagram::render_svg_with_max(ldt, c_plane, w, h, theme, forced_max)
        }
        DiagramKind::Cartesian => {
            CartesianDiagram::render_svg_with_max(ldt, c_plane, w, h, theme, forced_max)
        }
        DiagramKind::Heatmap => HeatmapDiagram::render_svg(ldt, w, h, theme),
        DiagramKind::Butterfly => ButterflyDiagram::render_svg(ldt, w, h, 60.0, theme),
    }
}

// ---------------------------------------------------------------------------
// Ray files
// ---------------------------------------------------------------------------

/// What a ray file says about colour.
#[derive(Clone, Debug, PartialEq)]
pub enum ColourInfo {
    None,
    Single(f64),
    PerRay(f64, f64),
    Shared,
    Tables(usize),
}

fn spectrum_of(t: &eulumdat_tm25::SpectralTable) -> Option<SourceSpectrum> {
    let wl: Vec<f64> = t.wavelengths_nm.iter().map(|w| *w as f64).collect();
    let v: Vec<f64> = t.values.iter().map(|x| *x as f64).collect();
    (wl.len() >= 2 && wl.len() == v.len() && v.iter().any(|x| *x > 0.0))
        .then(|| SourceSpectrum::from_samples(&wl, &v))
}

/// The colour of a ray file's rays and each ray's **radiant** weight
/// (photons carry radiant energy; lumens are converted with the luminous
/// efficacy of the ray's wavelength or spectrum). Without colour the weight
/// is the file's own flux.
pub fn ray_colour(
    header: &eulumdat_tm25::Header,
    rays: &[eulumdat_tm25::Ray],
) -> (RayColour, Vec<f64>, ColourInfo) {
    use eulumdat_tm25::{FluxKind, SpectralId};
    let kind = header.flux_kind();
    let own = |r: &eulumdat_tm25::Ray| r.flux(kind) as f64;
    // a ray's weight in watts, given the luminous efficacy of its light
    let radiant = |r: &eulumdat_tm25::Ray, efficacy: f64| -> f64 {
        match (r.radiant_flux_w, r.luminous_flux_lm) {
            (Some(w), _) if kind != FluxKind::Photometric => w as f64,
            (_, Some(lm)) if efficacy > 0.0 => lm as f64 / efficacy,
            (Some(w), _) => w as f64,
            _ => 0.0,
        }
    };
    let plain = || {
        (
            RayColour::None,
            rays.iter().map(own).collect(),
            ColourInfo::None,
        )
    };
    let spectra: Vec<Option<SourceSpectrum>> = header.spectra.iter().map(spectrum_of).collect();
    match header.spectral_id {
        SpectralId::SingleWavelength => match header.single_wavelength_nm {
            Some(nm) if nm.is_finite() && nm > 0.0 => {
                let k = luminous_efficacy_at(nm as f64);
                (
                    RayColour::Single(nm as f64),
                    rays.iter().map(|r| radiant(r, k)).collect(),
                    ColourInfo::Single(nm as f64),
                )
            }
            _ => plain(),
        },
        SpectralId::PerRayWavelength => {
            let wl: Vec<f32> = rays
                .iter()
                .map(|r| r.wavelength_nm.unwrap_or(f32::NAN))
                .collect();
            let finite = wl.iter().filter(|w| w.is_finite()).map(|w| *w as f64);
            let (lo, hi) = finite.fold((f64::MAX, f64::MIN), |(a, b), w| (a.min(w), b.max(w)));
            if lo > hi {
                return plain();
            }
            let weights = rays
                .iter()
                .zip(&wl)
                .map(|(r, w)| radiant(r, luminous_efficacy_at(*w as f64)))
                .collect();
            (RayColour::PerRay(wl), weights, ColourInfo::PerRay(lo, hi))
        }
        SpectralId::SharedTable => match spectra.first().cloned().flatten() {
            Some(s) => {
                let k = s.luminous_efficacy();
                (
                    RayColour::Shared(s),
                    rays.iter().map(|r| radiant(r, k)).collect(),
                    ColourInfo::Shared,
                )
            }
            None => plain(),
        },
        SpectralId::PerRayTableIndex
            if !spectra.is_empty() && spectra.iter().all(Option::is_some) =>
        {
            let spectra: Vec<SourceSpectrum> = spectra.into_iter().flatten().collect();
            let efficacy: Vec<f64> = spectra
                .iter()
                .map(SourceSpectrum::luminous_efficacy)
                .collect();
            // the file counts from 1
            let index: Vec<u32> = rays
                .iter()
                .map(|r| r.spectrum_index.unwrap_or(1).saturating_sub(1))
                .collect();
            let weights = rays
                .iter()
                .zip(&index)
                .map(|(r, i)| radiant(r, efficacy.get(*i as usize).copied().unwrap_or(0.0)))
                .collect();
            let n = spectra.len();
            (
                RayColour::Tables { spectra, index },
                weights,
                ColourInfo::Tables(n),
            )
        }
        _ => plain(),
    }
}

/// What a ray file says about colour, in words.
pub fn colour_text(l: &GoniosimSpectral, c: &ColourInfo) -> String {
    let what = match c {
        ColourInfo::None => l.colour_none.clone(),
        ColourInfo::Single(nm) => fill(&l.colour_single, &[("{nm}", num(*nm))]),
        ColourInfo::PerRay(a, b) => {
            fill(&l.colour_per_ray, &[("{from}", num(*a)), ("{to}", num(*b))])
        }
        ColourInfo::Shared => l.colour_shared.clone(),
        ColourInfo::Tables(n) => fill(&l.colour_tables, &[("{n}", n.to_string())]),
    };
    fill(&l.rays_colour, &[("{what}", what)])
}

/// A ray file ready to be traced: its rays as a near-field source, and the
/// far field of all of them as the reference distribution.
#[derive(Clone, Debug)]
pub struct RayInput {
    pub name: String,
    /// The far field of every ray of the file.
    pub ldt: Arc<Eulumdat>,
    /// The rays that are replayed (a flux-weighted subset of a large file).
    pub set: Arc<RaySetSource>,
    /// Rays in the file, lumens of the source.
    pub total: usize,
    pub flux_lm: f64,
    pub radiometric: bool,
    pub colour: ColourInfo,
}

/// True for the names of ray files (`.tm25ray`, LightTools `.ray`).
pub fn is_ray_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".tm25ray") || lower.ends_with(".ray")
}

/// Read a TM-25 ray file (or a LightTools `.ray`, converted in memory):
/// the far field of every ray as the reference distribution, and a
/// flux-rescaled subset as the near-field source. TM-25 has γ = 0 on +z and
/// C from +x towards +y; the goniometer has γ = 0 on −z and the same C, so
/// the map is (x, y, z) → (x, y, −z), mm → m.
pub fn load_rays(name: &str, bytes: &[u8]) -> Result<RayInput, String> {
    let converted;
    let bytes = if eulumdat_tm25::is_lighttools(bytes) {
        let lt = eulumdat_tm25::LightToolsFile::parse(bytes).map_err(|e| format!("{name}: {e}"))?;
        let (h, rays) = lt.to_tm25(name);
        converted = eulumdat_tm25::to_bytes(&h, &rays).map_err(|e| format!("{name}: {e}"))?;
        &converted[..]
    } else {
        bytes
    };
    let file = eulumdat_tm25::Tm25File::parse(bytes).map_err(|e| format!("{name}: {e}"))?;
    let h = file.header.clone();
    let kind = h.flux_kind();
    let mut far = eulumdat_tm25::FarFieldBuilder::new(10.0, 5.0, kind);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for r in file.rays.iter() {
        far.add(&r);
        let p = r.position();
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let far = far.finish().smoothed(1, 1, 12.0);
    let ldt = eulumdat_tm25::luminaire_from_far_field(&far, &h, Some((lo, hi)));
    let flux_lm = ldt
        .lamp_sets
        .first()
        .map(|l| l.total_luminous_flux)
        .unwrap_or(0.0)
        .max(1e-9);
    let total = file.rays.len();
    let rays: Vec<eulumdat_tm25::Ray> = if total > RAY_SET_KEEP {
        eulumdat_tm25::subsample(&file.rays, RAY_SET_KEEP, 1)
    } else {
        file.rays.iter().collect()
    };
    // the rays' colour, and their weights in watts when they have one
    let (colour, weights, info) = ray_colour(&h, &rays);
    let set = RaySetSource::new(
        rays.iter().zip(&weights).map(|(r, w)| {
            let (p, d) = (r.position(), r.direction());
            (
                Point3::new(
                    p[0] as f64 * 1e-3,
                    p[1] as f64 * 1e-3,
                    -(p[2] as f64) * 1e-3,
                ),
                Vector3::new(d[0] as f64, d[1] as f64, -(d[2] as f64)),
                *w,
            )
        }),
        flux_lm,
    )
    .map(|set| set.with_colour(colour))
    .ok_or_else(|| format!("{name}: no usable rays"))?;
    Ok(RayInput {
        name: name.to_string(),
        ldt: Arc::new(ldt),
        set: Arc::new(set),
        total,
        flux_lm,
        radiometric: kind == eulumdat_tm25::FluxKind::Radiometric,
        colour: info,
    })
}

// ---------------------------------------------------------------------------
// The traced spectrum
// ---------------------------------------------------------------------------

/// Emitted and traced spectrum, each scaled to the emitted peak, 250–850 nm.
pub fn spectra_svg(emitted: &[f64], detected: &[f64], labels: (&str, &str), dark: bool) -> String {
    let (w, h) = (460.0_f64, 170.0_f64);
    let (left, right, top, bottom) = (10.0, 10.0, 10.0, 24.0);
    let (pw, ph) = (w - left - right, h - top - bottom);
    let (fg, grid, muted) = if dark {
        ("#c9d1d9", "#30363d", "#8b949e")
    } else {
        ("#1f2328", "#d0d7de", "#57606a")
    };
    let line = if dark { "#f0b429" } else { "#b7791f" };
    let peak = emitted
        .iter()
        .chain(detected)
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1e-30);
    let x = |k: usize| left + k as f64 / (SPECTRAL_BANDS - 1) as f64 * pw;
    let y = |v: f64| top + ph * (1.0 - (v / peak).clamp(0.0, 1.0));
    let path = |v: &[f64]| {
        v.iter()
            .enumerate()
            .map(|(k, e)| {
                format!(
                    "{}{:.1},{:.1}",
                    if k == 0 { "M" } else { " L" },
                    x(k),
                    y(*e)
                )
            })
            .collect::<String>()
    };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="100%" style="font-family:system-ui,sans-serif;font-size:10px">"##
    );
    for nm in (300..=800).step_by(100) {
        let k = ((nm as f64 - SPECTRAL_START_NM) / SPECTRAL_STEP_NM) as usize;
        svg.push_str(&format!(
            r##"<line x1="{0:.1}" y1="{1}" x2="{0:.1}" y2="{2:.1}" stroke="{grid}" stroke-width="0.6"/><text x="{0:.1}" y="{3:.1}" fill="{muted}" text-anchor="middle">{nm}</text>"##,
            x(k),
            top,
            top + ph,
            h - 8.0
        ));
    }
    svg.push_str(&format!(
        r##"<path d="{}" fill="none" stroke="{muted}" stroke-width="1.4" stroke-dasharray="4 3"/><path d="{}" fill="none" stroke="{line}" stroke-width="1.8"/>"##,
        path(emitted),
        path(detected)
    ));
    svg.push_str(&format!(
        r##"<line x1="{0}" y1="16" x2="{1}" y2="16" stroke="{muted}" stroke-dasharray="4 3"/><text x="{2}" y="19" fill="{fg}">{3}</text><line x1="{0}" y1="30" x2="{1}" y2="30" stroke="{line}" stroke-width="1.8"/><text x="{2}" y="33" fill="{fg}">{4}</text>"##,
        w - 150.0,
        w - 132.0,
        w - 126.0,
        labels.0,
        labels.1
    ));
    svg.push_str("</svg>");
    svg
}

/// The traced luminaire as a document carrying the traced spectrum.
pub fn with_spectrum(ldt: &Eulumdat, spd: &Spd) -> Option<LuminaireOpticalData> {
    let mut doc = LuminaireOpticalData::from_eulumdat(ldt);
    let peak = spd.values().iter().copied().fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return None;
    }
    // trim the empty bands at both ends
    let (wl, v) = (spd.wavelengths(), spd.values());
    let first = v.iter().position(|x| *x > 0.0)?;
    let last = v.iter().rposition(|x| *x > 0.0)?;
    let s = eulumdat::atla::SpectralDistribution {
        wavelengths: wl[first..=last].to_vec(),
        values: v[first..=last].iter().map(|x| x / peak).collect(),
        units: eulumdat::atla::SpectralUnits::Relative,
        start_wavelength: Some(wl[first]),
        wavelength_interval: Some(SPECTRAL_STEP_NM),
    };
    eulumdat::atla::spd_loader::attach_spd(&mut doc, &s, None);
    Some(doc)
}

/// One zone of γ over all C-planes: its bounds, its dose relative to
/// illuminant A, its share of the light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub from_deg: f64,
    pub to_deg: f64,
    pub ratio: Option<f64>,
    pub share: f64,
}

/// The weighted dose of the traced spectrum: of the whole luminaire, and
/// per 10° zone of γ that carries light (the dose is per lux: the shares
/// are of the lumens).
pub fn zones(sd: &SpectralDetector, curve: &WeightingCurve) -> (Option<f64>, Vec<Zone>) {
    let total = weighted_dose(&sd.detected_spd(), curve).map(|d| d.ratio_to_a);
    let light = SpectralDetector::photopic(&sd.detected_bands()).max(1e-30);
    let (_, num_g, _, g_res) = sd.layout();
    let mut out = Vec::new();
    let mut g0 = 0.0;
    while g0 < 180.0 - 1e-9 && g0 <= (num_g - 1) as f64 * g_res {
        let g1 = g0 + 10.0;
        // bins whose centre lies in [g0, g1)
        let bands = sd.bands_between(g0, g1 - 1e-6);
        let share = SpectralDetector::photopic(&bands) / light;
        if share > 0.002 {
            out.push(Zone {
                from_deg: g0,
                to_deg: g1,
                ratio: weighted_dose(&SpectralDetector::to_spd(&bands), curve)
                    .map(|d| d.ratio_to_a),
                share,
            });
        }
        g0 = g1;
    }
    (total, out)
}

/// A number with thousands separated (photon counts).
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_views_by_their_ids() {
        for preset in CoverPreset::ALL {
            assert_eq!(CoverPreset::from_id(preset.id()), Some(preset));
            assert_eq!(
                preset.params().is_some(),
                preset.has_cover() && preset != CoverPreset::Custom
            );
        }
        for kind in DiagramKind::DRAWN.into_iter().chain([DiagramKind::Render]) {
            assert_eq!(DiagramKind::from_id(kind.id()), Some(kind));
        }
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(10_000_000), "10,000,000");
        assert!(is_ray_file("LED.TM25RAY") && is_ray_file("a.ray") && !is_ray_file("a.ldt"));
    }

    #[test]
    fn no_ray_file_is_refused() {
        assert!(load_rays("x.tm25ray", b"not a ray file at all").is_err());
    }
}
