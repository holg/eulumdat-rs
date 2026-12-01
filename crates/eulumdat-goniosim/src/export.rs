//! Convert detector output to Eulumdat struct for .ldt/.ies export.

use crate::detector::Detector;
use eulumdat::{Eulumdat, LampSet, Symmetry};

/// Configuration for Eulumdat export.
#[derive(Debug, Clone)]
pub struct ExportConfig {
    /// C-plane interval in degrees (default 15.0).
    pub c_step_deg: f64,
    /// Gamma angle interval in degrees (default 5.0).
    pub g_step_deg: f64,
    /// Force a symmetry type, or `None` for auto-detect.
    pub symmetry: Option<Symmetry>,
    /// Luminaire name.
    pub luminaire_name: String,
    /// Manufacturer / identification.
    pub manufacturer: String,
    /// Luminaire dimensions in mm: (length, width, height).
    pub luminaire_dimensions_mm: (f64, f64, f64),
    /// Luminous area in mm: (length, width).
    pub luminous_area_mm: (f64, f64),
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            c_step_deg: 15.0,
            g_step_deg: 5.0,
            symmetry: None,
            luminaire_name: "Simulated Luminaire".to_string(),
            manufacturer: "eulumdat-goniosim".to_string(),
            luminaire_dimensions_mm: (100.0, 100.0, 50.0),
            luminous_area_mm: (80.0, 80.0),
        }
    }
}

/// Build an Eulumdat struct from detector data.
///
/// `source_flux_lm` is the flux that was actually emitted into the scene
/// (luminaire output flux = lamp flux * LOR). This is used for candela
/// normalization in the detector.
///
/// `lamp_flux_lm` is the total lamp flux (before LOR). This is used for
/// the cd/klm conversion, since EULUMDAT intensities are per 1000 lm of
/// lamp flux, not luminaire output flux.
///
/// If `lamp_flux_lm` is None, `source_flux_lm` is used for both.
pub fn detector_to_eulumdat(
    detector: &Detector,
    source_flux_lm: f64,
    config: &ExportConfig,
) -> Eulumdat {
    detector_to_eulumdat_with_lamp_flux(detector, source_flux_lm, source_flux_lm, config)
}

/// Build an Eulumdat struct from detector data, with explicit lamp flux.
pub fn detector_to_eulumdat_with_lamp_flux(
    detector: &Detector,
    source_flux_lm: f64,
    lamp_flux_lm: f64,
    config: &ExportConfig,
) -> Eulumdat {
    detector_to_eulumdat_at_angles(
        detector,
        source_flux_lm,
        lamp_flux_lm,
        None, // use uniform grid from config
        None,
        config,
    )
}

/// Build an Eulumdat struct from detector data, sampling at explicit C/G angles.
///
/// If `c_angles` or `g_angles` is None, uses uniform grid from config.
/// This enables exact reproduction of non-uniform C-plane spacing from the source LDT.
#[allow(clippy::needless_range_loop)]
pub fn detector_to_eulumdat_at_angles(
    detector: &Detector,
    source_flux_lm: f64,
    lamp_flux_lm: f64,
    c_angles_opt: Option<&[f64]>,
    g_angles_opt: Option<&[f64]>,
    config: &ExportConfig,
) -> Eulumdat {
    // Determine the angle grid to use
    let c_angles: Vec<f64> = match c_angles_opt {
        Some(angles) => angles.to_vec(),
        None => {
            let num_c = (360.0 / config.c_step_deg).round() as usize;
            (0..num_c).map(|i| i as f64 * config.c_step_deg).collect()
        }
    };

    let g_angles: Vec<f64> = match g_angles_opt {
        Some(angles) => angles.to_vec(),
        None => {
            let num_g = (180.0 / config.g_step_deg).round() as usize + 1;
            (0..num_g).map(|i| i as f64 * config.g_step_deg).collect()
        }
    };

    let num_c = c_angles.len();
    let num_g = g_angles.len();

    // Build intensity grid.
    // If explicit angles were provided, use the fine-resolution detector's candela grid
    // and extract values at the closest bin (nearest-neighbor), which avoids the
    // solid-angle interpolation bias of candela_at().
    let scale = 1000.0 / lamp_flux_lm.max(1.0);

    let intensities: Vec<Vec<f64>> = if c_angles_opt.is_some() || g_angles_opt.is_some() {
        // Get full candela grid at detector resolution
        let full_cd = detector.to_candela(source_flux_lm);
        let det_c_res = detector.c_resolution_deg();
        let det_g_res = detector.g_resolution_deg();
        let det_num_c = detector.num_c();
        let det_num_g = detector.num_g();

        c_angles
            .iter()
            .map(|&c| {
                // Find nearest C-bin
                let c_norm = c.rem_euclid(360.0);
                let ci = ((c_norm / det_c_res).round() as usize).min(det_num_c - 1);
                g_angles
                    .iter()
                    .map(|&g| {
                        let gi = ((g / det_g_res).round() as usize).min(det_num_g - 1);
                        full_cd[ci][gi] * scale
                    })
                    .collect()
            })
            .collect()
    } else {
        // Uniform grid — use resample for best accuracy
        let resampled = detector.resample(config.c_step_deg, config.g_step_deg);
        let candela = resampled.to_candela(source_flux_lm);
        candela
            .iter()
            .map(|c_plane| c_plane.iter().map(|cd| cd * scale).collect())
            .collect()
    };

    // Compute downward flux fraction from detector data
    let downward_energy: f64 = {
        let det_bins = detector.bins();
        let mut down = 0.0;
        let mut total = 0.0;
        for ci in 0..detector.num_c() {
            for gi in 0..detector.num_g() {
                let g_deg = gi as f64 * detector.g_resolution_deg();
                let e = det_bins[ci][gi];
                total += e;
                if g_deg <= 90.0 {
                    down += e;
                }
            }
        }
        if total > 0.0 {
            100.0 * down / total
        } else {
            50.0
        }
    };

    // Handle symmetry: reduce C-planes for symmetric sources so that
    // downstream flux integration produces correct results.
    let symmetry = config.symmetry.unwrap_or(Symmetry::None);

    let (c_angles, intensities) = match symmetry {
        Symmetry::VerticalAxis => {
            // Rotationally symmetric: average ALL C-planes into one.
            // The integration for VerticalAxis multiplies by 2*pi.
            let mut avg = vec![0.0; num_g];
            for gi in 0..num_g {
                let sum: f64 = intensities.iter().map(|cp| cp[gi]).sum();
                avg[gi] = sum / num_c as f64;
            }
            (vec![0.0], vec![avg])
        }
        _ => (c_angles, intensities),
    };
    let num_c = c_angles.len();

    let mut ldt = Eulumdat::new();
    ldt.identification = config.manufacturer.clone();
    ldt.luminaire_name = config.luminaire_name.clone();
    ldt.luminaire_number = String::new();
    ldt.file_name = String::new();
    ldt.date_user = String::new();
    ldt.measurement_report_number = "GonioSim".to_string();

    ldt.symmetry = symmetry;
    ldt.num_c_planes = num_c;
    // If explicit angles were provided, compute spacing from them (0 = non-uniform)
    ldt.c_plane_distance = if c_angles_opt.is_some() && num_c > 1 {
        let d = c_angles[1] - c_angles[0];
        if c_angles.windows(2).all(|w| (w[1] - w[0] - d).abs() < 0.01) {
            d
        } else {
            0.0
        }
    } else {
        config.c_step_deg
    };
    ldt.num_g_planes = num_g;
    ldt.g_plane_distance = if g_angles_opt.is_some() && num_g > 1 {
        let d = g_angles[1] - g_angles[0];
        if g_angles.windows(2).all(|w| (w[1] - w[0] - d).abs() < 0.01) {
            d
        } else {
            0.0
        }
    } else {
        config.g_step_deg
    };

    ldt.length = config.luminaire_dimensions_mm.0;
    ldt.width = config.luminaire_dimensions_mm.1;
    ldt.height = config.luminaire_dimensions_mm.2;
    ldt.luminous_area_length = config.luminous_area_mm.0;
    ldt.luminous_area_width = config.luminous_area_mm.1;

    ldt.downward_flux_fraction = downward_energy;
    ldt.light_output_ratio = 100.0; // simulated = 100% (losses are in the simulation)
    ldt.conversion_factor = 1.0;
    ldt.tilt_angle = 0.0;

    ldt.lamp_sets = vec![LampSet {
        num_lamps: 1,
        lamp_type: "LED".to_string(),
        total_luminous_flux: source_flux_lm,
        color_appearance: "4000K".to_string(),
        color_rendering_group: "1A".to_string(),
        wattage_with_ballast: source_flux_lm / 150.0, // assume ~150 lm/W
    }];

    ldt.direct_ratios = [0.0; 10];
    ldt.c_angles = c_angles;
    ldt.g_angles = g_angles;
    ldt.intensities = intensities;

    ldt
}

/// The photometric file of a luminaire traced from its own file
/// (`Source::from_lvk`) through a scene: what the detector collected, in the
/// units and on the scale of the file the light came from, so the two can
/// be compared curve against curve.
///
/// `bins[c][g]` is the energy collected around C = `c × c_step_deg`,
/// γ = `g × g_step_deg` (bins centred on their angles, as [`Detector`] and
/// the GPU tracer keep them) and `emitted_energy` the energy of all photons
/// sent, whether or not they arrived. The intensity of a bin is its share
/// of the emitted energy times the source's own output per 1000 lamp
/// lumens (the integral of its table), divided by the bin's solid angle:
///
/// `I [cd/klm] = bins / emitted × ∫ I_source dΩ / Ω_bin`
///
/// No lamp flux enters, and light that was lost stays lost (nothing is
/// rescaled to the light that arrived).
///
/// With `symmetric_scene` the result is averaged over the source's own
/// symmetry (a flat cover keeps it), which takes most of the noise out; the
/// two polar bins are averaged over C in any case, since they are one
/// direction. A rotationally symmetric source comes back as one C-plane,
/// every other as the full set of planes without symmetry.
#[allow(clippy::needless_range_loop)]
pub fn traced_luminaire(
    source: &Eulumdat,
    bins: &[Vec<f64>],
    c_step_deg: f64,
    g_step_deg: f64,
    emitted_energy: f64,
    symmetric_scene: bool,
) -> Eulumdat {
    let num_c = bins.len().max(1);
    let num_g = bins.first().map_or(1, |b| b.len()).max(1);
    let per_klm = eulumdat::PhotometricCalculations::calculated_luminous_flux(source);
    let emitted = emitted_energy.max(1e-12);
    let dc = c_step_deg.to_radians();
    let dg = g_step_deg.to_radians();

    let mut cd: Vec<Vec<f64>> = (0..num_c)
        .map(|ci| {
            (0..num_g)
                .map(|gi| {
                    let g = gi as f64 * dg;
                    let lo = (g - dg / 2.0).max(0.0);
                    let hi = (g + dg / 2.0).min(std::f64::consts::PI);
                    let omega = dc * (lo.cos() - hi.cos());
                    let e = bins.get(ci).and_then(|b| b.get(gi)).copied().unwrap_or(0.0);
                    if omega > 0.0 {
                        e / emitted * per_klm / omega
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();

    // the poles are one direction each
    for gi in [0, num_g - 1] {
        let mean = cd.iter().map(|p| p[gi]).sum::<f64>() / num_c as f64;
        for p in cd.iter_mut() {
            p[gi] = mean;
        }
    }

    let mut symmetry = Symmetry::None;
    if symmetric_scene {
        // the planes that carry the same light as plane `i`
        let partners = |i: usize| -> Vec<usize> {
            let n = num_c as i64;
            let at = |deg_steps: f64| (deg_steps.round() as i64).rem_euclid(n) as usize;
            let c = i as f64;
            let half = 180.0 / c_step_deg;
            let mut v = match source.symmetry {
                Symmetry::None => vec![i],
                Symmetry::VerticalAxis => (0..num_c).collect(),
                Symmetry::PlaneC0C180 => vec![i, at(-c)],
                Symmetry::PlaneC90C270 => vec![i, at(half - c)],
                Symmetry::BothPlanes => vec![i, at(-c), at(half - c), at(half + c)],
            };
            v.sort_unstable();
            v.dedup();
            v
        };
        let folded: Vec<Vec<f64>> = (0..num_c)
            .map(|i| {
                let ps = partners(i);
                (0..num_g)
                    .map(|gi| ps.iter().map(|&p| cd[p][gi]).sum::<f64>() / ps.len() as f64)
                    .collect()
            })
            .collect();
        cd = folded;
        if source.symmetry == Symmetry::VerticalAxis {
            cd.truncate(1);
            symmetry = Symmetry::VerticalAxis;
        }
    }

    let (mut down, mut total) = (0.0, 0.0);
    for plane in bins {
        for (gi, e) in plane.iter().enumerate() {
            total += e;
            let g = gi as f64 * g_step_deg;
            if g < 90.0 - 1e-9 {
                down += e;
            } else if (g - 90.0).abs() <= 1e-9 {
                down += 0.5 * e; // the horizontal bin straddles the two halves
            }
        }
    }

    let mut ldt = source.clone();
    ldt.luminaire_name = format!("{} (simulated)", source.luminaire_name);
    ldt.measurement_report_number = "GonioSim".to_string();
    ldt.file_name = String::new();
    ldt.symmetry = symmetry;
    ldt.num_c_planes = num_c;
    ldt.c_plane_distance = c_step_deg;
    ldt.num_g_planes = num_g;
    ldt.g_plane_distance = g_step_deg;
    ldt.c_angles = (0..cd.len()).map(|i| i as f64 * c_step_deg).collect();
    ldt.g_angles = (0..num_g).map(|i| i as f64 * g_step_deg).collect();
    ldt.intensities = cd;
    ldt.conversion_factor = 1.0;
    ldt.tilt_angle = 0.0;
    ldt.light_output_ratio = source.light_output_ratio * (total / emitted).clamp(0.0, 1.0);
    ldt.downward_flux_fraction = if total > 0.0 {
        100.0 * down / total
    } else {
        source.downward_flux_fraction
    };
    ldt
}

/// A cover in front of a luminaire: its material, its distance (m) below
/// the luminaire's light centre, and optionally its transmittance per
/// wavelength (τ(λ), 0–1 at normal incidence, e.g. an amber filter), which
/// then replaces the material's single transmittance for each photon.
#[derive(Debug, Clone)]
pub struct Cover {
    pub material: crate::MaterialParams,
    pub distance_m: f64,
    pub transmittance_curve: Option<eulumdat_spectrum::Spd>,
}

impl Cover {
    /// A cover without a transmittance curve.
    pub fn new(material: crate::MaterialParams, distance_m: f64) -> Self {
        Self {
            material,
            distance_m,
            transmittance_curve: None,
        }
    }
}

/// A cover's transmittance curve from text, in the format of
/// [`eulumdat_spectrum::weighting::parse_curve`] (one point per line,
/// wavelength in nm, then transmittance): `Ok(None)` when the text holds no
/// points; values read as percent when any is above 1; clamped to 0–1.
pub fn transmittance_curve(
    text: &str,
) -> Result<Option<eulumdat_spectrum::Spd>, Vec<eulumdat_spectrum::weighting::CurveError>> {
    let has_points = text
        .lines()
        .any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    if !has_points {
        return Ok(None);
    }
    let input = eulumdat_spectrum::weighting::parse_curve(text)?;
    let max = input.points.iter().map(|p| p.1).fold(0.0_f64, f64::max);
    let scale = if max > 1.0 { 0.01 } else { 1.0 };
    let wl: Vec<f64> = input.points.iter().map(|p| p.0).collect();
    let v: Vec<f64> = input
        .points
        .iter()
        .map(|p| (p.1 * scale).clamp(0.0, 1.0))
        .collect();
    Ok(Some(eulumdat_spectrum::Spd::new(&wl, &v)))
}

/// What the virtual goniophotometer traces: the luminaire's photometric
/// file (its far field, and the scale of the result), optionally the
/// spectrum of its light, optionally its near field as stored rays (which
/// then replace sampling the file from a point, and may carry their own
/// colour), and optionally a cover.
#[derive(Debug, Clone)]
pub struct Simulation<'a> {
    pub source: &'a Eulumdat,
    pub spectrum: Option<crate::SourceSpectrum>,
    pub rays: Option<crate::RaySetSource>,
    pub cover: Option<Cover>,
}

impl<'a> Simulation<'a> {
    /// The luminaire's file alone, monochromatic, no cover.
    pub fn new(source: &'a Eulumdat) -> Self {
        Self {
            source,
            spectrum: None,
            rays: None,
            cover: None,
        }
    }

    /// The scene this simulation traces.
    pub fn scene(&self) -> crate::Scene {
        use crate::{Primitive, Scene, Source};
        let mut scene = Scene::new();
        let source = match &self.rays {
            Some(rays) => Source::RaySet(rays.clone()),
            None => Source::from_lvk(
                nalgebra::Point3::origin(),
                nalgebra::Rotation3::identity(),
                self.source.clone(),
                1.0, // the scale comes from the file itself, see `traced_luminaire`
            ),
        };
        match &self.spectrum {
            Some(spectrum) => scene.add_source_with_spectrum(source, spectrum.clone()),
            None => scene.add_source(source),
        }
        if let Some(cover) = &self.cover {
            let mat = match &cover.transmittance_curve {
                Some(curve) => scene.add_material_spectral(
                    cover.material.clone(),
                    crate::SpectralOverride {
                        dispersion: None,
                        transmittance_curve: Some(curve.clone()),
                    },
                ),
                None => scene.add_material(cover.material.clone()),
            };
            scene.add_object(
                Primitive::Sheet {
                    center: nalgebra::Point3::new(0.0, 0.0, -cover.distance_m.max(1e-4)),
                    normal: nalgebra::Vector3::z_axis(),
                    u_axis: nalgebra::Vector3::x_axis(),
                    half_width: COVER_HALF_SIZE_M,
                    half_height: COVER_HALF_SIZE_M,
                    thickness: cover.material.thickness_mm / 1000.0,
                },
                mat,
                "cover",
            );
        }
        scene
    }

    /// The tracer settings for it: detector on the file's grid, light the
    /// cover sends back returns into the luminaire.
    pub fn config(&self, num_photons: u64, seed: u64) -> crate::TracerConfig {
        let (c_res, g_res) = detector_steps(self.source);
        crate::TracerConfig {
            num_photons,
            detector_c_resolution: c_res,
            detector_g_resolution: g_res,
            seed,
            absorb_returned: self.cover.is_some(),
            ..crate::TracerConfig::default()
        }
    }
}

/// What [`simulate`] returns.
#[derive(Debug, Clone)]
pub struct CoverSimulation {
    /// The luminaire with the cover, on the source file's scale.
    pub ldt: Eulumdat,
    pub stats: crate::tracer::TracerStats,
    /// Shares of the emitted light: through to the outside, back into the
    /// luminaire (reflected or scattered back by the cover), absorbed.
    /// Luminous shares (V(λ)-weighted) in a spectral trace, radiant otherwise.
    pub transmitted: f64,
    pub returned: f64,
    pub absorbed: f64,
    /// The spectrum per direction and of the emitted light (spectral
    /// traces: a source spectrum, coloured rays or a cover curve).
    pub spectral: Option<crate::SpectralDetector>,
}

/// The photometric file and shares of a finished trace (see [`simulate`]).
/// In a spectral trace the file is made of the photopic channel (V(λ) per
/// photon): a filter that takes out blue light lowers the lumens less than
/// the watts.
pub fn simulation_result(
    source: &Eulumdat,
    result: crate::TracerResult,
    c_res: f64,
    g_res: f64,
) -> CoverSimulation {
    let stats = result.stats;
    let (bins, emitted) = match &result.channels {
        Some(ch) => (ch.channel_bins(|w| w.y), stats.photopic_emitted),
        None => (result.detector.bins().clone(), stats.total_energy_emitted),
    };
    let emitted = emitted.max(1e-12);
    let ldt = traced_luminaire(source, &bins, c_res, g_res, emitted, true);
    let detected: f64 = bins.iter().flatten().sum();
    let transmitted = detected / emitted;
    let returned = if result.channels.is_some() {
        stats.photopic_returned / emitted
    } else {
        stats.total_energy_returned / emitted
    };
    CoverSimulation {
        ldt,
        transmitted,
        returned: returned.clamp(0.0, 1.0),
        absorbed: (1.0 - transmitted - returned).max(0.0),
        spectral: result.spectral,
        stats,
    }
}

/// Trace a luminaire bare or behind a flat cover and return its
/// photometric file (and, when the trace is spectral, its spectrum per
/// direction): the virtual goniophotometer in one call. The cover is a
/// large square sheet (20 m, so that light at every angle short of the
/// horizontal meets it); what it sends back goes into the luminaire
/// ([`crate::TracerConfig::absorb_returned`]).
pub fn simulate(sim: &Simulation<'_>, num_photons: u64, seed: u64) -> CoverSimulation {
    let scene = sim.scene();
    let config = sim.config(num_photons, seed);
    let result = crate::Tracer::trace(&scene, &config);
    simulation_result(
        sim.source,
        result,
        config.detector_c_resolution,
        config.detector_g_resolution,
    )
}

/// [`simulate`] for a photometric file alone, bare or behind a cover.
pub fn simulate_cover(
    source: &Eulumdat,
    cover: Option<&Cover>,
    num_photons: u64,
    seed: u64,
) -> CoverSimulation {
    let mut sim = Simulation::new(source);
    sim.cover = cover.cloned();
    simulate(&sim, num_photons, seed)
}

/// The detector grid that suits a source file: its own C and γ steps; for
/// a file with unequal steps the finest of them (within 2.5° to 15° in C,
/// 1° to 5° in γ; C as a whole fraction of the circle), so a narrow beam
/// is not smeared over wider bins than the file resolves.
pub fn detector_steps(source: &Eulumdat) -> (f64, f64) {
    let finest = |angles: &[f64]| {
        angles
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|d| *d > 1e-6)
            .fold(f64::INFINITY, f64::min)
    };
    let c = if source.c_plane_distance > 0.0 {
        source.c_plane_distance
    } else {
        let d = finest(&source.c_angles);
        if d.is_finite() {
            d.clamp(2.5, 15.0)
        } else {
            15.0
        }
    };
    let g = if source.g_plane_distance > 0.0 {
        source.g_plane_distance
    } else {
        let d = finest(&source.g_angles);
        if d.is_finite() {
            d.clamp(1.0, 5.0)
        } else {
            5.0
        }
    };
    // whole numbers of bins around the circle and from pole to pole
    let c = 360.0 / (360.0 / c).round().max(1.0);
    let g = 180.0 / (180.0 / g).round().max(1.0);
    (c, g)
}

/// Half the side of the cover sheet of [`simulate_cover`] (m).
pub const COVER_HALF_SIZE_M: f64 = 10.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_produces_valid_ldt() {
        let mut detector = Detector::new(15.0, 5.0);
        // Simulate some isotropic data
        for ci in 0..detector.num_c() {
            for gi in 0..detector.num_g() {
                let dir = cg_to_direction(ci as f64 * 15.0, gi as f64 * 5.0);
                detector.record(&dir, 1.0);
            }
        }

        let config = ExportConfig::default();
        let ldt = detector_to_eulumdat(&detector, 1000.0, &config);

        assert_eq!(ldt.luminaire_name, "Simulated Luminaire");
        assert!(!ldt.intensities.is_empty());
        assert!(!ldt.c_angles.is_empty());
        assert!(!ldt.g_angles.is_empty());

        // Should produce valid LDT string
        let ldt_string = ldt.to_ldt();
        assert!(!ldt_string.is_empty());
    }

    /// Helper: convert C/gamma angles back to a direction vector.
    fn cg_to_direction(c_deg: f64, g_deg: f64) -> nalgebra::Vector3<f64> {
        let g_rad = g_deg.to_radians();
        let c_rad = c_deg.to_radians();
        nalgebra::Vector3::new(
            g_rad.sin() * c_rad.cos(),
            g_rad.sin() * c_rad.sin(),
            -g_rad.cos(),
        )
    }
}
