//! The virtual goniophotometer with colour: per-ray wavelengths and spectra
//! of a ray file, a source spectrum, a cover with a transmittance curve, and
//! the spectrum per direction that comes out (`SpectralDetector`).

use eulumdat::{Eulumdat, PhotometricCalculations as Calc};
use eulumdat_goniosim::*;
use eulumdat_spectrum::weighting::{weighted_dose, WeightingCurve};
use eulumdat_spectrum::Spd;
use nalgebra::{Point3, Vector3};

fn template(name: &str) -> Eulumdat {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../eulumdat-wasm/templates")
        .join(name);
    Eulumdat::from_file(&path).unwrap()
}

/// Rays straight down within 20° of the nadir and rays at 50–70°, from
/// one point, with equal radiant weight.
fn two_zone_rays(n: usize) -> Vec<(Point3<f64>, Vector3<f64>, f64)> {
    (0..n)
        .map(|i| {
            let t = (i as f64 + 0.5) / n as f64;
            let narrow = i % 2 == 0;
            let g = if narrow { 20.0 * t } else { 50.0 + 20.0 * t };
            let c = (i as f64 * 137.508) % 360.0;
            let (g, c) = (g.to_radians(), c.to_radians());
            (
                Point3::origin(),
                Vector3::new(g.sin() * c.cos(), g.sin() * c.sin(), -g.cos()),
                1.0,
            )
        })
        .collect()
}

fn band_peak_nm(spd: &Spd) -> f64 {
    let (i, _) =
        spd.values().iter().enumerate().fold(
            (0, f64::MIN),
            |b, (i, v)| if *v > b.1 { (i, *v) } else { b },
        );
    spd.wavelengths()[i]
}

fn trace(scene: &Scene, photons: u64) -> TracerResult {
    Tracer::trace(
        scene,
        &TracerConfig {
            num_photons: photons,
            detector_c_resolution: 15.0,
            detector_g_resolution: 5.0,
            ..TracerConfig::default()
        },
    )
}

/// A ray file with a wavelength per ray: blue along the axis, amber at
/// wide angles. The spectrum per direction keeps them apart.
#[test]
fn per_ray_wavelengths_come_out_per_direction() {
    let rays = two_zone_rays(4000);
    let wavelengths: Vec<f32> = (0..rays.len())
        .map(|i| if i % 2 == 0 { 450.0 } else { 590.0 })
        .collect();
    let set = RaySetSource::new(rays, 1.0)
        .unwrap()
        .with_colour(RayColour::PerRay(wavelengths));
    let mut scene = Scene::new();
    scene.add_source(Source::RaySet(set));
    assert!(scene.has_spectra(), "coloured rays make the trace spectral");

    let result = trace(&scene, 200_000);
    let sd = result.spectral.expect("spectral detector");
    assert_eq!(band_peak_nm(&sd.spd_between(0.0, 20.0)), 450.0);
    assert_eq!(band_peak_nm(&sd.spd_between(50.0, 70.0)), 590.0);
    let narrow = sd.bands_between(0.0, 20.0);
    let amber_in_narrow: f64 = narrow[(590 - 250) / 5];
    assert_eq!(amber_in_narrow, 0.0, "no amber light along the axis");
    // a zone's share of the lumens: the amber zone carries most of them
    let lm = |a: f64, b: f64| SpectralDetector::photopic(&sd.bands_between(a, b));
    let amber_share = lm(50.0, 70.0) / SpectralDetector::photopic(&sd.detected_bands());
    assert!(amber_share > 0.9, "{amber_share}");

    // the photometric channel sees the amber light brighter than the blue
    let ch = result.channels.unwrap();
    let y = ch.channel_bins(|w| w.y);
    let ring = |g_lo: usize, g_hi: usize| -> f64 {
        y.iter().map(|p| p[g_lo..=g_hi].iter().sum::<f64>()).sum()
    };
    assert!(
        ring(10, 14) > 5.0 * ring(0, 4),
        "V(590) ≈ 0.76, V(450) ≈ 0.04"
    );
}

/// A ray file with several spectra and an index per ray.
#[test]
fn per_ray_tables_are_sampled() {
    let rays = two_zone_rays(4000);
    let line = |nm: f64| {
        let wl: Vec<f64> = (380..=780).map(f64::from).collect();
        let v: Vec<f64> = wl
            .iter()
            .map(|w| (-((w - nm) / 6.0_f64).powi(2)).exp())
            .collect();
        SourceSpectrum::from_samples(&wl, &v)
    };
    let index: Vec<u32> = (0..rays.len()).map(|i| (i % 2) as u32).collect();
    let set = RaySetSource::new(rays, 1.0)
        .unwrap()
        .with_colour(RayColour::Tables {
            spectra: vec![line(470.0), line(630.0)],
            index,
        });
    let mut scene = Scene::new();
    scene.add_source(Source::RaySet(set));
    let sd = trace(&scene, 200_000).spectral.unwrap();
    assert_eq!(band_peak_nm(&sd.spd_between(0.0, 20.0)), 470.0);
    assert_eq!(band_peak_nm(&sd.spd_between(50.0, 70.0)), 630.0);
}

/// Every photon is counted once, in its band, emitted and detected.
#[test]
fn energy_balances_band_by_band() {
    let spot = template("wiki-spotlight.ldt");
    let mut sim = Simulation::new(&spot);
    sim.spectrum = Some(SourceSpectrum::from_cct(3000.0));
    sim.cover = Some(Cover::new(catalog::opal_pmma_3mm(), 0.04));
    let scene = sim.scene();
    let result = Tracer::trace(&scene, &sim.config(300_000, 3));
    let sd = result.spectral.as_ref().unwrap();
    let detected: f64 = sd.detected_bands().iter().sum();
    let emitted: f64 = sd.emitted_bands().iter().sum();
    assert_eq!(sd.outside(), (0.0, 0.0));
    assert!((detected / result.stats.total_energy_detected - 1.0).abs() < 1e-9);
    assert!((emitted / result.stats.total_energy_emitted - 1.0).abs() < 1e-9);
}

/// A plain filter (no index step, no reflection) with a transmittance
/// curve passes each wavelength by its τ(λ); the photometric file loses the
/// luminous share, which is not the radiant one.
#[test]
fn a_filter_curve_multiplies_the_spectrum() {
    let spot = template("wiki-spotlight.ldt");
    let wl: Vec<f64> = (380..=780).step_by(5).map(f64::from).collect();
    let flat = SourceSpectrum::from_samples(&wl, &vec![1.0; wl.len()]);
    // 0.9 below 490 nm, 0.1 above 510 nm, linear between
    let tau_points = [(380.0, 0.9), (490.0, 0.9), (510.0, 0.1), (780.0, 0.1)];
    let tau = Spd::new(&tau_points.map(|p| p.0), &tau_points.map(|p| p.1));
    let mut filter = catalog::clear_pmma_3mm();
    filter.ior = 1.0;
    filter.reflectance_pct = 0.0;
    filter.transmittance_pct = 100.0;
    let mut cover = Cover::new(filter, 0.04);
    cover.transmittance_curve = Some(tau.clone());

    let mut sim = Simulation::new(&spot);
    sim.spectrum = Some(flat.clone());
    sim.cover = Some(cover);
    let out = simulate(&sim, 1_000_000, 5);
    let sd = out.spectral.as_ref().unwrap();
    let (det, emi) = (sd.detected_bands(), sd.emitted_bands().to_vec());
    for (k, nm) in spectral_band_centres().iter().enumerate() {
        if !(400.0..=470.0).contains(nm) && !(530.0..=760.0).contains(nm) {
            continue;
        }
        let ratio = det[k] / emi[k];
        assert!(
            (ratio - tau.value_at(*nm)).abs() < 1e-9,
            "{nm} nm: {ratio} vs τ {}",
            tau.value_at(*nm)
        );
    }

    // luminous transmittance: ∫S·τ·V / ∫S·V of the emitted spectrum
    let s = flat.spd();
    let expect = s.integral_weighted(|w| tau.value_at(w) * eulumdat_spectrum::lut::photopic(w))
        / s.integral_weighted(eulumdat_spectrum::lut::photopic);
    assert!(
        (out.transmitted - expect).abs() < 0.01,
        "{} vs {expect}",
        out.transmitted
    );
    let radiant = out.stats.total_energy_detected / out.stats.total_energy_emitted;
    assert!(
        radiant > out.transmitted + 0.1,
        "blue passes, the eye sees little of it"
    );
    let f = Calc::calculated_luminous_flux(&out.ldt) / Calc::calculated_luminous_flux(&spot);
    assert!(
        (f - out.transmitted).abs() < 0.02,
        "file flux {f} vs {}",
        out.transmitted
    );
    assert!(out.returned < 1e-9, "a plain filter reflects nothing");
}

/// Incandescent light traced through free space keeps its weighted dose
/// ratio of 1, from the traced spectrum.
#[test]
fn illuminant_a_traced_still_compares_as_one() {
    let spot = template("wiki-spotlight.ldt");
    let a = eulumdat_spectrum::synth::illuminant_a(300.0, 1.0, 780.0);
    let mut sim = Simulation::new(&spot);
    sim.spectrum = Some(SourceSpectrum::new(a));
    let out = simulate(&sim, 2_000_000, 9);
    let traced = out.spectral.unwrap().detected_spd();

    // a test curve (not real data): a band at 405 nm plus a small tail
    let mut text = String::new();
    for nm in (300..=780).step_by(2) {
        let x = nm as f64;
        let v =
            (-((x - 405.0) / 10.0).powi(2)).exp() + 0.02 * (-((x - 550.0) / 60.0).powi(2)).exp();
        text.push_str(&format!("{nm} {v}\n"));
    }
    let curve = WeightingCurve::from_text("test", &text).unwrap();
    let d = weighted_dose(&traced, &curve).unwrap();
    assert!((d.ratio_to_a - 1.0).abs() < 0.01, "{}", d.ratio_to_a);
}

#[test]
fn luminous_efficacy_helpers() {
    assert!((luminous_efficacy_at(555.0) - 683.0).abs() < 1.0);
    assert_eq!(luminous_efficacy_at(300.0), 0.0);
    let wl: Vec<f64> = (380..=780).step_by(5).map(f64::from).collect();
    let flat = SourceSpectrum::from_samples(&wl, &vec![1.0; wl.len()]);
    // equal-energy light over 380–780 nm: about 180 lm/W
    let k = flat.luminous_efficacy();
    assert!((170.0..190.0).contains(&k), "{k}");
}
