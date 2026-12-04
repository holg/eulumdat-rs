//! What a viewer of a ray file works with, without any renderer: the file
//! read as a stream (a reservoir of rays kept for showing and analysing,
//! the far field of every ray, the start points' bounds, the quality check),
//! the display settings, the irradiance on a target plane, the status and
//! the files as JSON (what the panels show), the kept rays as TM-25 /
//! LightTools files, how many rays head towards a viewer, the colour of a
//! ray.
//!
//! The 3D viewers draw from it (eulumdat-bevy's `tm25` module), and the
//! app's TM-25 panel reads files with it where no viewer runs.
//!
//! Frames: everything here is in the TM-25 frame (millimetres, z = the
//! emission axis); a renderer maps it to its own ([`crate::to_bevy`]: y up,
//! emission towards −y).

use std::io::Read;

use serde::{Deserialize, Serialize};

use crate::{
    check_file_size, exports, FarField, FarFieldBuilder, FluxKind, Header, LightToolsHeader,
    LuminanceMap, ParseOptions, QualityAccumulator, QualityReport, Ray, RayLayout, Reservoir,
    SpectralTable, Tm25Error,
};

/// Rays kept for showing and analysing.
pub const DEFAULT_KEEP: usize = 200_000;

/// The error of a reading that was told to stop ([`read_rays`]).
pub const STOPPED: &str = "stopped";

// ---------------------------------------------------------------------------
// Display settings
// ---------------------------------------------------------------------------

/// How the rays are coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    /// Blue on the axis, red at 90°.
    #[default]
    Gamma,
    /// Start height z: separates chip from reflector walls.
    Height,
    /// Per-ray flux.
    Flux,
    /// Colour of the header spectrum (false colour for UV / IR).
    Spectrum,
}

impl ColorMode {
    /// Every mode, in the order the panels offer them.
    pub const ALL: [ColorMode; 4] = [Self::Gamma, Self::Height, Self::Flux, Self::Spectrum];

    /// Its key (the JSON name).
    pub fn key(self) -> &'static str {
        match self {
            Self::Gamma => "gamma",
            Self::Height => "height",
            Self::Flux => "flux",
            Self::Spectrum => "spectrum",
        }
    }

    /// The next one (a viewer's key cycles through them).
    pub fn next(self) -> Self {
        match self {
            Self::Gamma => Self::Height,
            Self::Height => Self::Flux,
            Self::Flux => Self::Spectrum,
            Self::Spectrum => Self::Gamma,
        }
    }
}

/// How a viewer shows a ray file (the panels write it, the viewers read it;
/// the same JSON everywhere).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    /// Rays drawn as segments.
    pub display_count: usize,
    pub ray_length_mm: f32,
    pub show_rays: bool,
    pub show_points: bool,
    pub show_solid: bool,
    /// Radius of the far-field solid at peak intensity, mm.
    pub solid_scale_mm: f32,
    /// Half size of a point cross, mm.
    pub point_size_mm: f32,
    pub color_mode: ColorMode,
    pub seed: u64,
    /// Bumped by the shell to request a camera reset.
    pub reset_camera: u32,
    /// Target-plane irradiance map (near field).
    pub show_plane: bool,
    /// Plane distance above the coordinate origin along the emission axis, mm.
    pub plane_z_mm: f32,
    /// Half width of the plane, mm; 0 = automatic from distance and source size.
    pub plane_size_mm: f32,
    /// Cells per side of the irradiance grid.
    pub plane_cells: usize,
    /// Highlight the start points of rays heading towards the camera.
    pub show_camera_view: bool,
    /// Half angle of the acceptance cone, degrees.
    pub camera_cone_deg: f32,
    /// Pixel side of the luminance map drawn for the camera view, mm.
    pub luminance_pixel_mm: f32,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            display_count: 50_000,
            ray_length_mm: 3.0,
            show_rays: true,
            show_points: true,
            show_solid: false,
            solid_scale_mm: 8.0,
            point_size_mm: 0.01,
            color_mode: ColorMode::Gamma,
            seed: 1,
            reset_camera: 0,
            show_plane: false,
            plane_z_mm: 0.1,
            plane_size_mm: 0.0,
            plane_cells: 96,
            show_camera_view: false,
            camera_cone_deg: 8.0,
            luminance_pixel_mm: 0.05,
        }
    }
}

impl ViewSettings {
    /// The irradiance grid these settings ask for (`None`: the plane is off).
    pub fn irradiance(&self, l: &LoadedRays) -> Option<IrradianceGrid> {
        self.show_plane.then(|| {
            let half = if self.plane_size_mm > 0.0 {
                self.plane_size_mm
            } else {
                IrradianceGrid::auto_half_mm(l, self.plane_z_mm)
            };
            IrradianceGrid::compute(l, self.plane_z_mm, half, self.plane_cells)
        })
    }

    /// The acceptance cone and the luminance pixel, held to what a map can
    /// use.
    pub fn camera_cone_and_pixel(&self) -> (f32, f32) {
        (
            self.camera_cone_deg.clamp(0.5, 60.0),
            self.luminance_pixel_mm.clamp(0.005, 5.0),
        )
    }
}

// ---------------------------------------------------------------------------
// Target-plane irradiance
// ---------------------------------------------------------------------------

/// Flux of the kept (flux-rescaled) rays splatted onto the plane z = `z_mm`.
#[derive(Clone, Debug, PartialEq)]
pub struct IrradianceGrid {
    pub n: usize,
    pub half_mm: f32,
    pub z_mm: f32,
    /// Row-major `n × n`, W/m² (radiometric) or lm/m² = lx (photometric).
    pub cells: Vec<f64>,
    pub peak: f64,
    /// Mean over cells that received any flux.
    pub mean_lit: f64,
    /// Fraction of the file flux that reached the plane inside the grid.
    pub captured: f64,
    /// Radial profile `(r mm, E)` averaged over rings from the centre.
    pub radial: Vec<(f64, f64)>,
    pub rays_hit: u64,
}

impl IrradianceGrid {
    pub fn compute(l: &LoadedRays, z_mm: f32, half_mm: f32, n: usize) -> Self {
        let n = n.clamp(8, 512);
        let kind = l.flux_kind();
        let cell = 2.0 * half_mm / n as f32;
        let cell_area_m2 = (cell as f64 * 1e-3).powi(2);
        let mut cells = vec![0.0f64; n * n];
        let mut hit = 0u64;
        let mut total = 0.0f64;
        let mut captured = 0.0f64;
        for r in &l.rays {
            let f = r.flux(kind) as f64;
            total += f;
            if r.kz <= 1e-6 {
                continue;
            }
            let t = (z_mm - r.z) / r.kz;
            if t < 0.0 {
                continue;
            }
            let x = r.x + r.kx * t;
            let y = r.y + r.ky * t;
            if x.abs() >= half_mm || y.abs() >= half_mm {
                continue;
            }
            let ix = ((x + half_mm) / cell) as usize;
            let iy = ((y + half_mm) / cell) as usize;
            cells[iy.min(n - 1) * n + ix.min(n - 1)] += f;
            captured += f;
            hit += 1;
        }
        for c in cells.iter_mut() {
            *c /= cell_area_m2;
        }
        let peak = cells.iter().cloned().fold(0.0, f64::max);
        let lit: Vec<f64> = cells.iter().cloned().filter(|v| *v > 0.0).collect();
        let mean_lit = if lit.is_empty() {
            0.0
        } else {
            lit.iter().sum::<f64>() / lit.len() as f64
        };
        // Radial profile: 24 rings out to the half width.
        let rings = 24usize;
        let mut sum = vec![0.0f64; rings];
        let mut cnt = vec![0u32; rings];
        for iy in 0..n {
            for ix in 0..n {
                let x = (ix as f32 + 0.5) * cell - half_mm;
                let y = (iy as f32 + 0.5) * cell - half_mm;
                let r = (x * x + y * y).sqrt();
                let ri = ((r / half_mm) * rings as f32) as usize;
                if ri < rings {
                    sum[ri] += cells[iy * n + ix];
                    cnt[ri] += 1;
                }
            }
        }
        let radial = (0..rings)
            .map(|i| {
                let r = (i as f64 + 0.5) / rings as f64 * half_mm as f64;
                (
                    r,
                    if cnt[i] > 0 {
                        sum[i] / cnt[i] as f64
                    } else {
                        0.0
                    },
                )
            })
            .collect();
        Self {
            n,
            half_mm,
            z_mm,
            cells,
            peak,
            mean_lit,
            captured: if total > 0.0 { captured / total } else { 0.0 },
            radial,
            rays_hit: hit,
        }
    }

    /// Automatic half width: the source footprint plus the spread of a
    /// ±72° cone from the lowest start point to the plane.
    pub fn auto_half_mm(l: &LoadedRays, z_mm: f32) -> f32 {
        let footprint = l.extent_mm() * 0.6;
        let rise = (z_mm - l.min[2]).max(0.0);
        (footprint + rise * 3.0).clamp(1.0, 400.0)
    }

    /// RGBA8 texture, jet-like map, transparent where nothing arrived.
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.n * self.n * 4);
        for v in &self.cells {
            let t = if self.peak > 0.0 {
                (v / self.peak) as f32
            } else {
                0.0
            };
            let [r, g, b] = jet(t);
            let a = if *v > 0.0 { 225 } else { 90 };
            out.extend_from_slice(&[(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, a]);
        }
        out
    }
}

/// Blue → cyan → green → yellow → red, like the vendor plots.
pub fn jet(t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    let r = (1.5 - (4.0 * t - 3.0).abs()).clamp(0.0, 1.0);
    let g = (1.5 - (4.0 * t - 2.0).abs()).clamp(0.0, 1.0);
    let b = (1.5 - (4.0 * t - 1.0).abs()).clamp(0.0, 1.0);
    [r, g, b]
}

// ---------------------------------------------------------------------------
// Loaded data
// ---------------------------------------------------------------------------

/// Everything a viewer keeps from a file.
#[derive(Clone, Debug)]
pub struct LoadedRays {
    pub name: String,
    pub header: Header,
    /// Flux-rescaled analysis subset (≤ the count kept, [`DEFAULT_KEEP`]).
    pub rays: Vec<Ray>,
    /// Far field over every ray of the file.
    pub far_field: FarField,
    /// Start-point bounds in TM-25 coordinates (mm).
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub ray_count: u64,
    pub max_ray_flux: f32,
    /// Consistency checks over every ray (`tm25ray::quality`).
    pub quality: QualityReport,
}

impl LoadedRays {
    pub fn flux_kind(&self) -> FluxKind {
        self.header.flux_kind()
    }

    /// The middle of the start points (TM-25 frame, mm).
    pub fn centre(&self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }

    /// The largest side of the start points' box (at least 0.5 mm).
    pub fn extent_mm(&self) -> f32 {
        (self.max[0] - self.min[0])
            .max(self.max[1] - self.min[1])
            .max(self.max[2] - self.min[2])
            .max(0.5)
    }

    /// The file's name without its ending.
    pub fn stem(&self) -> String {
        self.name
            .rsplit_once('.')
            .map(|(a, _)| a.to_string())
            .unwrap_or_else(|| self.name.clone())
    }

    /// How many of the kept rays leave within `cone_deg` of the direction
    /// `v` (TM-25 frame, unit): the rays a viewer there sees.
    pub fn towards(&self, v: [f32; 3], cone_deg: f32) -> usize {
        let cos_cone = cone_deg.to_radians().cos();
        self.rays
            .iter()
            .filter(|r| r.kx * v[0] + r.ky * v[1] + r.kz * v[2] >= cos_cone)
            .count()
    }

    /// The luminance map seen from the direction `v` with these settings'
    /// cone and pixel.
    pub fn luminance(&self, v: [f32; 3], settings: &ViewSettings) -> Option<LuminanceMap> {
        let (cone, pixel) = settings.camera_cone_and_pixel();
        crate::luminance_map(&self.rays, self.flux_kind(), v, cone, pixel, 96)
    }
}

/// The unit direction of the C-plane `c_deg` at the angle `gamma_deg` from
/// the emission axis (TM-25 frame: γ = 0 is +z, C = 0 is +x, C = 90 is +y).
pub fn direction(c_deg: f32, gamma_deg: f32) -> [f32; 3] {
    let (sc, cc) = c_deg.to_radians().sin_cos();
    let (sg, cg) = gamma_deg.to_radians().sin_cos();
    [sg * cc, sg * sc, cg]
}

/// Streaming ingest: raw ray-block bytes in any chunking.
pub struct Ingest {
    pub header: Header,
    layout: RayLayout,
    ff: FarFieldBuilder,
    res: Reservoir,
    count: u64,
    min: [f32; 3],
    max: [f32; 3],
    max_flux: f32,
    carry: Vec<u8>,
    quality: QualityAccumulator,
}

impl Ingest {
    pub fn new(header: Header, keep: usize, seed: u64) -> Self {
        let kind = header.flux_kind();
        Self {
            layout: RayLayout::from_header(&header),
            ff: FarFieldBuilder::new(10.0, 5.0, kind),
            res: Reservoir::new(keep, seed),
            count: 0,
            min: [f32::MAX; 3],
            max: [f32::MIN; 3],
            max_flux: 0.0,
            carry: Vec::new(),
            quality: QualityAccumulator::new(&header),
            header,
        }
    }

    /// Feed raw ray-block bytes (any chunking; partial records are carried over).
    pub fn feed(&mut self, bytes: &[u8]) {
        let rs = self.layout.record_size;
        let kind = self.header.flux_kind();
        let data: std::borrow::Cow<[u8]> = if self.carry.is_empty() {
            std::borrow::Cow::Borrowed(bytes)
        } else {
            let mut v = std::mem::take(&mut self.carry);
            v.extend_from_slice(bytes);
            std::borrow::Cow::Owned(v)
        };
        let whole = data.len() / rs * rs;
        for rec in data[..whole].chunks_exact(rs) {
            let r = self.layout.decode(rec);
            self.ff.add(&r);
            let p = r.position();
            for ((lo, hi), v) in self.min.iter_mut().zip(self.max.iter_mut()).zip(p) {
                *lo = lo.min(v);
                *hi = hi.max(v);
            }
            self.max_flux = self.max_flux.max(r.flux(kind));
            self.quality.add(&r);
            self.res.push(r);
            self.count += 1;
        }
        self.carry = data[whole..].to_vec();
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn finish(self, name: String) -> LoadedRays {
        LoadedRays {
            name,
            header: self.header,
            rays: self.res.finish(),
            far_field: self.ff.finish(),
            min: self.min,
            max: self.max,
            ray_count: self.count,
            max_ray_flux: self.max_flux,
            quality: self.quality.finish(),
        }
    }
}

/// Parse the header at the start of a ray file: TM-25, or a LightTools
/// binary ray file (`LTRF`), which comes back as a synthesised TM-25 header
/// whose column layout, `ray_start` and `n_rays` (from `file_size`) let the
/// same record decoder stream it. `name` fills the synthesised name field.
pub fn parse_header_prefix(
    prefix: &[u8],
    name: &str,
    file_size: Option<u64>,
) -> Result<Header, Tm25Error> {
    if crate::is_lighttools(prefix) {
        let lt = crate::LightToolsHeader::parse(prefix)?;
        return Ok(lt.to_tm25_header(name, file_size));
    }
    Header::parse(prefix, &ParseOptions::default())
}

/// Read a ray file (TM-25 or LightTools `.ray`) from a stream: the header
/// from a prefix grown until it parses, then the ray block in pieces of
/// 4 MiB, never more of the file in memory. `size` = the file's size (a
/// LightTools file needs it; a TM-25 file is checked against it).
/// `progress(rays read, rays in the file)` is told after every piece; when
/// it answers `false` the reading stops with [`STOPPED`].
pub fn read_rays<R: Read>(
    mut reader: R,
    name: &str,
    size: Option<u64>,
    keep: usize,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> Result<LoadedRays, String> {
    // Header: read a growing prefix until it parses.
    let mut prefix = Vec::with_capacity(64 * 1024);
    let mut need = 64 * 1024usize;
    let header = loop {
        let old = prefix.len();
        prefix.resize(need, 0);
        let mut filled = old;
        while filled < need {
            let n = reader
                .read(&mut prefix[filled..need])
                .map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        prefix.truncate(filled);
        match parse_header_prefix(&prefix, name, size) {
            Ok(h) => break h,
            Err(Tm25Error::Truncated { needed, .. }) if needed > prefix.len() && filled == need => {
                need = needed
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    if let Some(total) = size.filter(|t| *t > 0) {
        check_file_size(&header, total)?;
    }
    let mut ingest = Ingest::new(header.clone(), keep, 1);
    // The ray block ends before the end of a LightTools file (its trailer).
    let block_end = header.ray_start as u64 + header.ray_block_size();
    if prefix.len() > header.ray_start {
        let end = (prefix.len() as u64).min(block_end) as usize;
        ingest.feed(&prefix[header.ray_start..end]);
    }
    let mut buf = vec![0u8; 4 << 20];
    let mut left = header
        .ray_block_size()
        .saturating_sub(ingest.count() * header.record_size() as u64);
    if !progress(ingest.count(), header.n_rays) {
        return Err(STOPPED.into());
    }
    while left > 0 {
        let want = (left.min(buf.len() as u64)) as usize;
        let n = reader.read(&mut buf[..want]).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        left -= n as u64;
        ingest.feed(&buf[..n]);
        if !progress(ingest.count(), header.n_rays) {
            return Err(STOPPED.into());
        }
    }
    if ingest.count() != header.n_rays {
        return Err(format!(
            "ray count mismatch: header {} vs file {}{}",
            header.n_rays,
            ingest.count(),
            size.map(|s| format!(" ({s} bytes)")).unwrap_or_default()
        ));
    }
    Ok(ingest.finish(name.to_string()))
}

// ---------------------------------------------------------------------------
// What the panels show (JSON)
// ---------------------------------------------------------------------------

/// The file's status for the panels: header, far field and its cross
/// sections, spectrum, quality check, the irradiance on the plane, UV dose,
/// horticulture.
pub fn status_json(l: &LoadedRays, irr: Option<&IrradianceGrid>) -> String {
    let h = &l.header;
    let spd_of = |t: &SpectralTable| {
        eulumdat_spectrum::Spd::new(
            &t.wavelengths_nm
                .iter()
                .map(|w| *w as f64)
                .collect::<Vec<_>>(),
            &t.values.iter().map(|v| *v as f64).collect::<Vec<_>>(),
        )
    };
    // Actinic UV weighting of the header spectrum (safety check for UV sources).
    let uv = h.shared_spectrum().filter(|t| t.is_ultraviolet()).map(|t| {
        let spd = spd_of(t);
        let action = eulumdat_spectrum::ActionSpectrum::actinic_uv_hazard();
        let k = action.effective_fraction(&spd);
        let peak_eff = irr.map(|g| g.peak * k);
        serde_json::json!({
            "action_spectrum": action.name,
            "effective_fraction": k,
            "limit_j_per_m2": eulumdat_spectrum::ACTINIC_LIMIT_J_PER_M2,
            "plane_peak_effective_w_per_m2": peak_eff,
            "seconds_to_limit_at_peak": peak_eff.and_then(|e| eulumdat_spectrum::uv::seconds_to_limit(e, eulumdat_spectrum::ACTINIC_LIMIT_J_PER_M2)),
        })
    });
    // Horticulture: photon quantities whenever the spectrum overlaps PAR.
    let horticulture = h.shared_spectrum().and_then(|t| {
        let m = eulumdat_spectrum::SpectralMetrics::from_spd(&spd_of(t));
        if m.ppfd_per_watt <= 0.0 {
            return None;
        }
        // Radiant watts of the file: direct, or lumens / efficacy of radiation.
        let radiant_w = match l.flux_kind() {
            FluxKind::Photometric => {
                if m.ler_lm_per_w > 0.0 {
                    h.luminous_flux_lm as f64 / m.ler_lm_per_w
                } else {
                    0.0
                }
            }
            _ => h.radiant_flux_w as f64,
        };
        let to_w = |v: f64| match l.flux_kind() {
            FluxKind::Photometric => {
                if m.ler_lm_per_w > 0.0 {
                    v / m.ler_lm_per_w
                } else {
                    0.0
                }
            }
            _ => v,
        };
        Some(serde_json::json!({
            "ppfd_per_watt": m.ppfd_per_watt,
            "ler_lm_per_w": m.ler_lm_per_w,
            "radiant_w": radiant_w,
            "ppf_umol_s": radiant_w * m.ppfd_per_watt,
            "ppfd_peak_umol_m2_s": irr.map(|g| to_w(g.peak) * m.ppfd_per_watt),
            "blue_fraction": m.blue_fraction,
        }))
    });
    let irradiance = irr.map(|g| {
        serde_json::json!({
            "z_mm": g.z_mm,
            "half_mm": g.half_mm,
            "cells": g.n,
            "peak": g.peak,
            "mean_lit": g.mean_lit,
            "captured": g.captured,
            "rays_hit": g.rays_hit,
            "unit": match l.flux_kind() { FluxKind::Photometric => "lx", _ => "W/m²" },
            "radial": g.radial,
        })
    });
    let prof = l.far_field.azimuthal_average();
    let max = prof.iter().cloned().fold(0.0, f64::max);
    let rel: Vec<f64> = prof
        .iter()
        .map(|v| if max > 0.0 { v / max } else { 0.0 })
        .collect();
    // PDF-style cross sections through the emission axis: x cut is C = 0
    // (positive angles) / C = 180 (negative), y cut is C = 90 / 270, from a
    // lightly smoothed grid so single-bin noise does not dominate.
    let sm = l.far_field.smoothed(1, 0, 6.0);
    let cut = |c_pos: f64, c_neg: f64| -> Vec<(f64, f64)> {
        let mut v = Vec::new();
        let mut a = -90.0;
        while a <= 90.0 + 1e-9 {
            let val = if a < 0.0 {
                sm.sample(c_neg, -a)
            } else {
                sm.sample(c_pos, a)
            };
            v.push((a, val));
            a += 2.5;
        }
        v
    };
    let cut_x = cut(0.0, 180.0);
    let cut_y = cut(90.0, 270.0);
    let spectrum = spectrum_of(l).map(|t| {
        serde_json::json!({
            "wavelengths": t.wavelengths_nm,
            "values": t.values,
            "peak": t.peak(),
            "centroid": t.centroid_nm(),
            "uv": t.is_ultraviolet(),
        })
    });
    serde_json::json!({
        "name": l.name,
        "rays": l.ray_count,
        "kept": l.rays.len(),
        "flux_kind": format!("{:?}", l.flux_kind()),
        "radiant_flux_w": h.radiant_flux_w,
        "luminous_flux_lm": h.luminous_flux_lm,
        "date": h.date_time,
        "text": h.text.raw,
        "columns": h.columns.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>(),
        "bounds_mm": {"min": l.min, "max": l.max},
        "far_field": {
            "unit": format!("{:?}", l.far_field.unit),
            "peak": max,
            "gamma": l.far_field.g_angles(),
            "relative": rel,
            "half_intensity_deg": l.far_field.half_intensity_gamma(),
            "cut_x": cut_x,
            "cut_y": cut_y,
        },
        "spectrum": spectrum,
        "quality": {
            "verdict": l.quality.verdict(),
            "errors": l.quality.errors(),
            "warnings": l.quality.warnings(),
            "noise": l.quality.far_field_noise,
            "duplicates": l.quality.stats.duplicates,
            "findings": l.quality.findings.iter().map(|f| serde_json::json!({
                "severity": f.severity.as_str(),
                "code": f.code,
                "message": f.message,
            })).collect::<Vec<_>>(),
        },
        "irradiance": irradiance,
        "uv": uv,
        "horticulture": horticulture,
    })
    .to_string()
}

/// The spectrum to show and to export: the header's shared table, or a
/// flux-weighted 5 nm histogram of the kept rays' wavelengths for a file
/// with a wavelength per ray (spectral identifier 2).
pub fn spectrum_of(l: &LoadedRays) -> Option<SpectralTable> {
    l.header
        .shared_spectrum()
        .cloned()
        .or_else(|| crate::spectrum_from_rays(&l.rays, l.flux_kind(), 5.0))
}

/// The files of the loaded rays as the panels offer them (JSON): LDT / IES
/// / ATLA of the far field (the smoothed grid the solid shows), the header
/// spectrum as `.spd`, the spectrum for LightTools (`.sre`), the quality
/// report, and which LightTools subsets can be written.
pub fn exports_json(l: &LoadedRays) -> String {
    let ff = l.far_field.smoothed(1, 1, 12.0);
    let e = exports(&ff, &l.header, Some((l.min, l.max)));
    let stem = l.stem();
    serde_json::json!({
        "name": stem,
        "lamp_lumens": e.lamp_lumens,
        "ldt": e.ldt,
        "ies": e.ies,
        "atla_xml": e.atla_xml,
        "spd": e.spd,
        "rays_kept": l.rays.len(),
        "lighttools": LightToolsHeader::from_tm25(&l.header).is_ok(),
        // LightTools .sre beside the .ray: the spectrum stays reassignable there.
        "sre": spectrum_of(l).map(|t| crate::write_sre(&t, &stem)),
        // The sampled-wavelength .ray exists only for a shared table + radiant flux.
        "lighttools_sampled": l.header.shared_spectrum().is_some() && l.header.flags.radiant_flux,
        "quality_txt": l.quality.to_text(&l.name),
    })
    .to_string()
}

/// The kept rays as a LightTools file with a wavelength per ray drawn from
/// the shared spectral table (LightTools cannot reassign a spectrum that is
/// hard-wired into rays, so this is the explicit second option). Empty when
/// the file has no table or no radiant flux.
pub fn subset_lighttools_sampled_bytes(l: &LoadedRays) -> Vec<u8> {
    crate::to_lighttools_bytes_sampled(&l.header, &l.rays, 1).unwrap_or_default()
}

/// The kept rays as a LightTools binary ray file (`.ray`): radiometric or
/// photometric as the file is, with the wavelength per ray when it has one.
/// Empty when the header cannot be mapped (no flux column).
pub fn subset_lighttools_bytes(l: &LoadedRays) -> Vec<u8> {
    crate::to_lighttools_bytes(&l.header, &l.rays).unwrap_or_default()
}

/// The kept rays as a TM-25 file (header copied, flux already rescaled to the
/// file total by the reservoir): the goniometer's near-field source.
pub fn subset_tm25_bytes(l: &LoadedRays) -> Vec<u8> {
    let mut buf = Vec::with_capacity(40_000 + l.rays.len() * 32);
    if crate::write_tm25(&mut buf, &l.header, &l.rays).is_err() {
        buf.clear();
    }
    buf
}

/// The luminance map as JSON (parameters, statistics and the row-major
/// pixel values): what the panels show beside the viewer.
pub fn luminance_json(m: &LuminanceMap) -> String {
    // 4 significant digits keep a 96 × 96 map under 100 KB.
    let values: Vec<f64> = m
        .values
        .iter()
        .map(|v| {
            if *v == 0.0 {
                0.0
            } else {
                let e = 10f64.powi(3 - v.abs().log10().floor() as i32);
                (v * e).round() / e
            }
        })
        .collect();
    serde_json::json!({
        "unit": m.unit(),
        "pixel_mm": m.pixel_mm,
        "cone_deg": m.cone_deg,
        "width": m.width,
        "height": m.height,
        "origin_mm": m.origin_mm,
        "direction": m.direction,
        "peak": m.peak,
        "mean_lit": m.mean_lit,
        "lit_pixels": m.lit_pixels,
        "rays": m.rays,
        "rays_per_lit_pixel": m.rays_per_lit_pixel,
        "values": values,
    })
    .to_string()
}

/// How many of the kept rays head towards the viewer (JSON).
pub fn camera_view_json(selected: usize, total: usize, cone_deg: f32) -> String {
    format!("{{\"selected\":{selected},\"total\":{total},\"cone_deg\":{cone_deg}}}")
}

// ---------------------------------------------------------------------------
// Colours
// ---------------------------------------------------------------------------

/// The colour of a spectrum for drawing (linear RGB, brightest channel 1):
/// grey without one, violet for UV, dark red for infrared.
pub fn spectrum_color(t: Option<&SpectralTable>) -> [f32; 3] {
    let Some(t) = t else {
        return [0.9, 0.9, 0.9];
    };
    if t.is_ultraviolet() {
        return [0.65, 0.25, 1.0];
    }
    let centroid = t.centroid_nm().unwrap_or(555.0);
    if centroid > 720.0 {
        return [0.75, 0.12, 0.12];
    }
    let spd = eulumdat_spectrum::Spd::new(
        &t.wavelengths_nm
            .iter()
            .map(|w| *w as f64)
            .collect::<Vec<_>>(),
        &t.values.iter().map(|v| *v as f64).collect::<Vec<_>>(),
    );
    let c = eulumdat_spectrum::colorimetry::analyze(&spd);
    // XYZ (Y = 1) → linear sRGB, then a soft normalisation.
    let (x, y, z) = if c.y_tri > 0.0 {
        (c.x_tri / c.y_tri, 1.0, c.z_tri / c.y_tri)
    } else {
        (0.95, 1.0, 1.09)
    };
    let r = 3.2406 * x - 1.5372 * y - 0.4986 * z;
    let g = -0.9689 * x + 1.8758 * y + 0.0415 * z;
    let b = 0.0557 * x - 0.2040 * y + 1.0570 * z;
    let m = r.max(g).max(b).max(1e-6);
    [
        (r / m).clamp(0.0, 1.0) as f32,
        (g / m).clamp(0.0, 1.0) as f32,
        (b / m).clamp(0.0, 1.0) as f32,
    ]
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The colour of a ray (linear RGB) in a colour mode; `spectrum` = the
/// file's [`spectrum_color`].
pub fn ray_color(r: &Ray, l: &LoadedRays, mode: ColorMode, spectrum: [f32; 3]) -> [f32; 3] {
    match mode {
        ColorMode::Gamma => {
            let (_, g) = r.c_gamma();
            lerp3([0.25, 0.45, 1.0], [1.0, 0.3, 0.1], (g / 90.0) as f32)
        }
        ColorMode::Height => {
            let span = (l.max[2] - l.min[2]).max(1e-6);
            lerp3([0.1, 0.8, 0.8], [1.0, 0.9, 0.2], (r.z - l.min[2]) / span)
        }
        ColorMode::Flux => {
            let t = if l.max_ray_flux > 0.0 {
                r.flux(l.flux_kind()) / l.max_ray_flux
            } else {
                1.0
            };
            lerp3([0.3, 0.3, 0.35], [1.0, 1.0, 1.0], t)
        }
        ColorMode::Spectrum => spectrum,
    }
}

/// The kept rays a viewer draws: `count` of them, evenly strided over the
/// (already random) analysis set.
pub fn shown(l: &LoadedRays, count: usize) -> impl Iterator<Item = &Ray> {
    let n = count.min(l.rays.len());
    let stride = if n > 0 {
        l.rays.len() as f64 / n as f64
    } else {
        1.0
    };
    (0..n).map(move |i| &l.rays[(i as f64 * stride) as usize])
}

/// How bright one drawn segment and one point cross are when `n` of them
/// are summed additively: dense bundles would saturate to white otherwise
/// (~0.17 at 5 k, ~0.05 at 50 k, floor at 0.03).
pub fn additive_alphas(n: usize) -> (f32, f32) {
    let n = n.max(1) as f32;
    (
        (12.0 / n.sqrt()).clamp(0.03, 0.8),
        (25.0 / n.sqrt()).clamp(0.05, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The synthetic two-colour file of the app's demo folder (2000 rays).
    fn sample() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../eulumdat-app/demo/two_colours.TM25RAY");
        std::fs::read(path).expect("the app's sample ray file")
    }

    #[test]
    fn a_stream_in_small_pieces_reads_as_the_whole_file() {
        let bytes = sample();
        let whole = read_rays(
            bytes.as_slice(),
            "two_colours.TM25RAY",
            Some(bytes.len() as u64),
            DEFAULT_KEEP,
            |_, _| true,
        )
        .unwrap();
        assert_eq!(whole.ray_count, 2000);
        assert_eq!(whole.rays.len(), 2000);
        // a reader that hands out 7 bytes at a time
        struct Trickle<'a>(&'a [u8]);
        impl Read for Trickle<'_> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = buf.len().min(7).min(self.0.len());
                buf[..n].copy_from_slice(&self.0[..n]);
                self.0 = &self.0[n..];
                Ok(n)
            }
        }
        let mut calls = 0;
        let trickled = read_rays(
            Trickle(&bytes),
            "two_colours.TM25RAY",
            Some(bytes.len() as u64),
            DEFAULT_KEEP,
            |done, total| {
                calls += 1;
                assert!(done <= total);
                true
            },
        )
        .unwrap();
        assert!(calls >= 1);
        assert_eq!(trickled.rays, whole.rays);
        assert_eq!(trickled.min, whole.min);
        assert_eq!(trickled.max, whole.max);
        assert_eq!(
            trickled.far_field.max_intensity(),
            whole.far_field.max_intensity()
        );
    }

    #[test]
    fn a_reading_told_to_stop_stops() {
        let bytes = sample();
        let r = read_rays(
            bytes.as_slice(),
            "x.TM25RAY",
            Some(bytes.len() as u64),
            DEFAULT_KEEP,
            |_, _| false,
        );
        assert_eq!(r.err().as_deref(), Some(STOPPED));
    }

    #[test]
    fn a_file_of_the_wrong_size_is_refused() {
        let bytes = sample();
        let cut = &bytes[..bytes.len() - 5];
        let r = read_rays(cut, "x.TM25RAY", Some(cut.len() as u64), 100, |_, _| true);
        assert!(r.is_err());
    }

    /// The kept rays written as TM-25 and as LightTools `.ray` read back as
    /// the same rays (the LightTools trailer is not taken for rays, also
    /// when the whole file fits into the header's prefix).
    #[test]
    fn the_subsets_read_back_as_the_same_rays() {
        let bytes = sample();
        let l = read_rays(
            bytes.as_slice(),
            "two_colours.TM25RAY",
            Some(bytes.len() as u64),
            DEFAULT_KEEP,
            |_, _| true,
        )
        .unwrap();
        let read = |b: &[u8], name: &str| {
            read_rays(b, name, Some(b.len() as u64), DEFAULT_KEEP, |_, _| true).unwrap()
        };
        let tm25 = subset_tm25_bytes(&l);
        let a = read(&tm25, "subset.TM25RAY");
        assert_eq!(a.rays.len(), l.rays.len());
        let ray = subset_lighttools_bytes(&l);
        if !ray.is_empty() {
            let b = read(&ray, "subset.ray");
            assert!(b.header.is_lighttools());
            assert_eq!(a.ray_count, b.ray_count);
            assert_eq!(a.rays, b.rays);
        }
    }

    #[test]
    fn status_exports_and_what_a_viewer_sees() {
        let bytes = sample();
        let l = read_rays(
            bytes.as_slice(),
            "two_colours.TM25RAY",
            Some(bytes.len() as u64),
            DEFAULT_KEEP,
            |_, _| true,
        )
        .unwrap();
        let settings = ViewSettings {
            show_plane: true,
            plane_z_mm: 2.0,
            ..ViewSettings::default()
        };
        let grid = settings.irradiance(&l).expect("the plane is on");
        assert!(grid.rays_hit > 0);
        let status: serde_json::Value =
            serde_json::from_str(&status_json(&l, Some(&grid))).unwrap();
        assert_eq!(status["rays"], 2000);
        assert!(status["irradiance"]["peak"].as_f64().unwrap() > 0.0);
        let exports: serde_json::Value = serde_json::from_str(&exports_json(&l)).unwrap();
        assert_eq!(exports["name"], "two_colours");
        assert!(exports["ldt"].as_str().unwrap().len() > 100);
        // straight down the axis most rays leave within 60°
        let v = direction(0.0, 0.0);
        assert!((v[2] - 1.0).abs() < 1e-6);
        assert!(l.towards(v, 60.0) > 0);
        assert!(l.towards(direction(0.0, 180.0), 5.0) < l.towards(v, 5.0));
        let map = l.luminance(v, &settings).expect("a luminance map");
        let json: serde_json::Value = serde_json::from_str(&luminance_json(&map)).unwrap();
        assert!(json["peak"].as_f64().unwrap() > 0.0);
        // the colours
        let spectrum = spectrum_color(l.header.shared_spectrum());
        for r in shown(&l, 100) {
            for mode in ColorMode::ALL {
                let c = ray_color(r, &l, mode, spectrum);
                assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "{mode:?} {c:?}");
            }
        }
        assert_eq!(shown(&l, 100).count(), 100);
        assert_eq!(shown(&l, 1_000_000).count(), 2000);
    }

    fn vendor_file() -> Option<Vec<u8>> {
        let home = std::env::var_os("HOME")?;
        let path = std::path::PathBuf::from(home).join(
            "Downloads/rayfile_SU_CULCP1_VC_20260512_IES_TM25/rayfile_SU_CULCP1_VC_100k_20260512_IES_TM25.TM25RAY",
        );
        std::fs::read(&path).ok()
    }

    /// A LightTools .ray written from a file loads through the same
    /// header + ingest path as the TM-25 subset it came from, and gives the
    /// same far field, flux and bounds: the round trip the viewer shows
    /// (a vendor file, not in git: skipped when missing).
    #[test]
    fn lighttools_round_trip_loads_the_same() {
        let Some(bytes) = vendor_file() else {
            return;
        };
        let f = crate::Tm25File::parse(&bytes).unwrap();
        let mut ingest = Ingest::new(f.header.clone(), 5_000, 1);
        ingest.feed(&bytes[f.header.ray_start..]);
        let l = ingest.finish("rayfile_100k.TM25RAY".into());

        let load = |bytes: &[u8], name: &str| {
            let h = parse_header_prefix(
                &bytes[..bytes.len().min(65_536)],
                name,
                Some(bytes.len() as u64),
            )
            .unwrap();
            crate::check_file_size(&h, bytes.len() as u64).unwrap();
            let mut ing = Ingest::new(h.clone(), 5_000, 1);
            let end = h.ray_start + h.ray_block_size() as usize;
            for chunk in bytes[h.ray_start..end].chunks(10_007) {
                ing.feed(chunk);
            }
            ing.finish(name.into())
        };
        let a = load(&subset_tm25_bytes(&l), "subset.TM25RAY");
        let b = load(&subset_lighttools_bytes(&l), "subset.ray");
        assert!(b.header.is_lighttools());
        assert!(!a.header.is_lighttools());
        assert_eq!(a.ray_count, b.ray_count);
        assert_eq!(a.rays.len(), b.rays.len());
        assert_eq!(a.rays, b.rays);
        assert_eq!(a.min, b.min);
        assert_eq!(a.max, b.max);
        assert_eq!(a.header.flux_kind(), b.header.flux_kind());
        assert_eq!(a.header.radiant_flux_w, b.header.radiant_flux_w);
        let fa = a.far_field.smoothed(1, 1, 12.0);
        let fb = b.far_field.smoothed(1, 1, 12.0);
        assert_eq!(fa.half_intensity_gamma(), fb.half_intensity_gamma());
        assert_eq!(fa.max_intensity(), fb.max_intensity());
        assert_eq!(fa.azimuthal_average(), fb.azimuthal_average());
        assert_eq!(b.header.text.name(), "subset.ray");
    }

    /// The export bundle carries every format and the stashed subset is a
    /// valid TM-25 file whose flux still sums to the header total.
    #[test]
    fn exports_and_subset_round_trip() {
        let Some(bytes) = vendor_file() else {
            return;
        };
        let f = crate::Tm25File::parse(&bytes).unwrap();
        let mut ingest = Ingest::new(f.header.clone(), 5_000, 1);
        for chunk in bytes[f.header.ray_start..].chunks(65_536) {
            ingest.feed(chunk);
        }
        let l = ingest.finish("rayfile_100k.TM25RAY".into());
        assert_eq!(l.rays.len(), 5_000);

        let json = exports_json(&l);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["name"], "rayfile_100k");
        assert_eq!(v["rays_kept"], 5_000);
        let ldt = eulumdat::Eulumdat::parse(v["ldt"].as_str().unwrap()).unwrap();
        assert_eq!(ldt.c_angles.len(), 36);
        assert!(v["ies"].as_str().unwrap().contains("LM-63"));
        assert!(v["atla_xml"]
            .as_str()
            .unwrap()
            .contains("SpectralDistribution"));
        assert!(v["spd"].as_str().unwrap().contains("266"));

        let sub = subset_tm25_bytes(&l);
        let back = crate::Tm25File::parse(&sub).unwrap();
        assert_eq!(back.header.n_rays, 5_000);
        assert_eq!(back.header.text.name(), f.header.text.name());
        let kind = back.header.flux_kind();
        let flux: f64 = back.rays.iter().map(|r| r.flux(kind) as f64).sum();
        let total = f.header.radiant_flux_w as f64;
        assert!((flux - total).abs() / total < 0.01, "{flux} vs {total}");
    }

    /// The settings read the JSON the panels and viewers have always
    /// written (names and the colour mode's keys).
    #[test]
    fn the_settings_keep_their_json() {
        let s: ViewSettings =
            serde_json::from_str(r#"{"color_mode":"spectrum","display_count":5000}"#).unwrap();
        assert_eq!(s.color_mode, ColorMode::Spectrum);
        assert_eq!(s.display_count, 5000);
        assert!(s.show_rays);
        for mode in ColorMode::ALL {
            let json = serde_json::to_string(&mode).unwrap();
            assert_eq!(json, format!("\"{}\"", mode.key()));
            assert_eq!(mode.next().next().next().next(), mode);
        }
    }
}
