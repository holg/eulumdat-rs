//! The spectral Monte Carlo traces behind **Spectrum Lab** (a luminaire with
//! a spectrum) and **Daylight & Sky** (the sky at a place and a moment), the
//! bundle of metrics they give, and how those are worded.

use eulumdat::Eulumdat;
use eulumdat_goniosim::nalgebra::{Point3, Rotation3};
use eulumdat_goniosim::*;
use eulumdat_spectrum::mesopic::mesopic_luminance;

// ── The metric bundle a trace produces ───────────────────────────────────

/// The metrics computed from one spectral trace.
#[derive(Clone, Default)]
pub struct SpectralResult {
    pub cct_k: f64,
    pub duv: f64,
    pub sp_ratio: f64,
    pub melanopic_der: f64,
    pub mesopic_road: f64,
    pub ulor: f64,
    pub blue_pct: f64,
    pub upward_cct: f64,
    pub meets_darksky: bool,
    pub photons: u64,
    pub detected_pct: f64,
    /// True if this result came from a daylight/nightlight sky trace.
    pub sky_mode: bool,
    /// Open-plane illuminance from the sky (lux), sky mode only.
    pub sky_lux: f64,
    /// Sun altitude that drove the sky (degrees), sky mode only.
    pub sun_altitude: f64,
    /// Whether it was daytime, sky mode only.
    pub is_day: bool,
    /// Ground-illuminance regime key (day / twilight / moonlit / night).
    pub regime: &'static str,
}

impl SpectralResult {
    /// Record the sky's target illuminance if the trace produced no reading.
    fn with_target(mut self, target_lux: f64) -> Self {
        if self.sky_lux <= 0.0 {
            self.sky_lux = target_lux;
        }
        self
    }
}

// ── Trace functions ──────────────────────────────────────────────────────

/// Trace a luminaire (editor LDT or a bare isotropic emitter) carrying the
/// chosen spectrum (its own, or a preset), and derive the full spectral
/// metric set.
pub fn run_luminaire_trace(
    spectrum: &SourceSpectrum,
    src: &Option<Eulumdat>,
    n: u64,
    road_l: f64,
) -> SpectralResult {
    let mut scene = Scene::new();
    match src {
        Some(ldt) if !ldt.intensities.is_empty() => {
            let flux = ldt.luminous_flux().max(1000.0);
            scene.add_source_with_spectrum(
                Source::from_lvk(Point3::origin(), Rotation3::identity(), ldt.clone(), flux),
                spectrum.clone(),
            );
        }
        _ => {
            scene.add_source_with_spectrum(
                Source::Isotropic {
                    position: Point3::origin(),
                    flux_lm: 10_000.0,
                },
                spectrum.clone(),
            );
        }
    }
    let cfg = TracerConfig {
        num_photons: n,
        max_bounces: 4,
        detector_c_resolution: 15.0,
        detector_g_resolution: 5.0,
        seed: 42,
        ..TracerConfig::default()
    };
    let res = Tracer::trace(&scene, &cfg);
    let channels = res.channels.expect("spectral scene → channels");
    let col = channels.integrated_colorimetry();
    let sp = channels.integrated_sp_ratio();
    let dark = DarkSkyReport::from_channels(&channels);
    let mel_der = eulumdat_spectrum::melanopic_der(spectrum.spd());

    SpectralResult {
        cct_k: col.map(|c| c.cct_k).unwrap_or(0.0),
        duv: col.map(|c| c.duv).unwrap_or(0.0),
        sp_ratio: sp,
        melanopic_der: mel_der,
        mesopic_road: mesopic_luminance(road_l, sp),
        ulor: dark.ulor * 100.0,
        blue_pct: dark.blue_fraction_up * 100.0,
        upward_cct: dark.upward_cct_k.unwrap_or(0.0),
        meets_darksky: dark.meets_cct_limit(3000.0),
        photons: res.stats.photons_traced,
        detected_pct: if res.stats.photons_traced > 0 {
            res.stats.photons_detected as f64 / res.stats.photons_traced as f64 * 100.0
        } else {
            0.0
        },
        sky_mode: false,
        ..Default::default()
    }
}

/// Trace the sky at the current sun + moon: a daylight Perez dome when the sun
/// is up, a night sky (starlight + moon) when it is down. Reads the open-plane
/// illuminance and derives colour metrics from the matching sky spectrum.
pub fn run_sky_trace(
    sun: &eulumdat_daylight::SolarPosition,
    moon: &eulumdat_daylight::MoonPosition,
    n: u64,
    road_l: f64,
) -> SpectralResult {
    use eulumdat_daylight::availability::DaylightAvailability;
    use eulumdat_daylight::sky::{PerezSky, SkyParams, SkyRadiance};

    let is_day = sun.is_daytime();
    let emit_half = 2.0;

    let (dome, target_lux, sky_spd, regime) = if is_day {
        let avail = DaylightAvailability::clear_sky(sun, 2.5);
        let cct = eulumdat_daylight::daylight_cct(sun.altitude_deg(), 2.5);
        let spd = eulumdat_spectrum::synth::synthesize(cct);
        let perez = PerezSky::new(*sun, SkyParams::from_turbidity(2.5));
        let target = avail.ghi_lux.max(1.0);
        let radiance = SkyRadiance::perez_from_dhi(perez, target);
        let dome = SkyDomeSource::with_extent(
            &radiance,
            Point3::new(0.0, 0.0, 0.02),
            1.0,
            emit_half,
            20,
            40,
        );
        let flux = dome.collector_flux(target);
        let dome = dome.with_flux(flux);
        let regime = if sun.altitude_deg() > 6.0 {
            "day"
        } else {
            "twilight"
        };
        (dome, target, spd, regime)
    } else {
        // Night: twilight, starlight + airglow PLUS the moon (which
        // dominates when up): phase, distance and atmosphere
        // (`eulumdat_daylight::night`).
        let twilight = sun.altitude_deg() > -6.0;
        let nat = eulumdat_daylight::NaturalLight::at(sun, moon, 2.5);
        let star_floor = nat.twilight_lux + nat.starlight_lux;
        let moon_lux = nat.moon.global_horizontal_lux;
        let night_lux = nat.total_lux();

        let cct = if moon_lux > star_floor {
            let base = eulumdat_goniosim::MOON_CCT_K;
            (base - 900.0 * (1.0 - moon.altitude_rad.sin().max(0.0))).clamp(3000.0, 4300.0)
        } else {
            6000.0
        };
        let spd = eulumdat_spectrum::synth::synthesize(cct);

        let src = night_sky_source(
            Point3::new(0.0, 0.0, 0.02),
            emit_half,
            night_lux.max(1e-4),
            12,
            24,
        );
        let dome = match src {
            Source::SkyDome(d) => d,
            _ => unreachable!("night_sky_source returns a SkyDome"),
        };
        let regime = if twilight {
            "twilight"
        } else if moon_lux > 10.0 * star_floor {
            "moonlit"
        } else {
            "night"
        };
        (dome, night_lux, spd, regime)
    };

    let mut scene = Scene::new();
    scene.add_source_with_spectrum(Source::SkyDome(dome), SourceSpectrum::new(sky_spd.clone()));

    let plane = PlaneDetector::horizontal(Point3::origin(), 0.5, 0.5, 1, 1, false);
    let cfg = TracerConfig {
        num_photons: n,
        max_bounces: 4,
        seed: 42,
        ..TracerConfig::default()
    };
    let result = trace_illuminance(&scene, &cfg, vec![plane]);
    let sky_lux = result.average_lux(0);

    let col = eulumdat_spectrum::analyze(&sky_spd);
    let sp = eulumdat_spectrum::sp_ratio(&sky_spd);
    let mel_der = eulumdat_spectrum::melanopic_der(&sky_spd);

    SpectralResult {
        cct_k: col.cct_k,
        duv: col.duv,
        sp_ratio: sp,
        melanopic_der: mel_der,
        mesopic_road: mesopic_luminance(road_l, sp),
        photons: result.total_emitted_energy as u64,
        detected_pct: 100.0,
        sky_mode: true,
        sky_lux,
        sun_altitude: sun.altitude_deg(),
        is_day,
        regime,
        meets_darksky: true,
        upward_cct: col.cct_k,
        ..Default::default()
    }
    .with_target(target_lux)
}

pub fn sp_hint(sl: &eulumdat_i18n::SpectrumLabLocale, sp: f64) -> String {
    if sp > 1.8 {
        sl.sp_cool.clone()
    } else if sp > 1.3 {
        sl.sp_neutral.clone()
    } else {
        sl.sp_warm.clone()
    }
}

pub fn mel_hint(sl: &eulumdat_i18n::SpectrumLabLocale, der: f64) -> String {
    if der > 0.9 {
        sl.mel_high.clone()
    } else if der > 0.5 {
        sl.mel_moderate.clone()
    } else {
        sl.mel_low.clone()
    }
}

pub fn mesopic_hint(sl: &eulumdat_i18n::SpectrumLabLocale, mesopic: f64, photopic: f64) -> String {
    let pct = if photopic > 0.0 {
        (mesopic / photopic - 1.0) * 100.0
    } else {
        0.0
    };
    sl.mesopic_vs
        .replace("{pct}", &format!("{pct:+.0}"))
        .replace("{photopic}", &format!("{photopic:.1}"))
}

/// Localised name for a moon phase.
pub fn moon_phase_label(
    sl: &eulumdat_i18n::SpectrumLabLocale,
    phase: eulumdat_daylight::MoonPhase,
) -> String {
    use eulumdat_daylight::MoonPhase::*;
    match phase {
        New => sl.moon_new.clone(),
        WaxingCrescent => sl.moon_waxing_crescent.clone(),
        FirstQuarter => sl.moon_first_quarter.clone(),
        WaxingGibbous => sl.moon_waxing_gibbous.clone(),
        Full => sl.moon_full.clone(),
        WaningGibbous => sl.moon_waning_gibbous.clone(),
        LastQuarter => sl.moon_last_quarter.clone(),
        WaningCrescent => sl.moon_waning_crescent.clone(),
    }
}

/// Format decimal local hours as "HH:MM".
pub fn fmt_hour(h: f64) -> String {
    let total_min = (h * 60.0).round() as i32;
    let hh = (total_min / 60).rem_euclid(24);
    let mm = (total_min % 60).rem_euclid(60);
    format!("{hh:02}:{mm:02}")
}

pub fn format_photons(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{}K", n / 1_000)
    } else {
        n.to_string()
    }
}

/// Format an illuminance value across the ~7-decade starlight→noon span.
pub fn format_lux(lux: f64) -> String {
    if lux >= 10_000.0 {
        format!("{:.0}", (lux / 100.0).round() * 100.0)
    } else if lux >= 100.0 {
        format!("{lux:.0}")
    } else if lux >= 1.0 {
        format!("{lux:.1}")
    } else {
        format!("{lux:.4}")
    }
}
