//! Monte Carlo photon tracer.

use crate::detector::Detector;
use crate::material::Interaction;
use crate::ray::Photon;
use crate::scene::Scene;
use crate::spectrum::{ChannelWeights, DetectorMode, SpectralDetector, WeightedChannels};
use nalgebra::Point3;
use rand::SeedableRng;
use rand_xoshiro::Xoshiro256PlusPlus;
use std::time::Duration;

/// A monotonic wall-clock start marker, safe on every target.
///
/// `std::time::Instant::now()` panics on `wasm32-unknown-unknown` ("time not
/// implemented on this platform"), which would crash the browser the moment a
/// trace runs. On native we use a real `Instant`; on wasm we use a zero-sized
/// stub whose `elapsed()` returns `Duration::ZERO`. Timing is diagnostic only
/// (it fills `TracerStats::elapsed`), so a zero on wasm is harmless.
#[derive(Clone, Copy)]
struct MonoClock {
    #[cfg(not(target_arch = "wasm32"))]
    start: std::time::Instant,
}

impl MonoClock {
    fn start() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            start: std::time::Instant::now(),
        }
    }

    fn elapsed(&self) -> Duration {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.start.elapsed()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Duration::ZERO
        }
    }
}

/// Configuration for a trace run.
#[derive(Debug, Clone)]
pub struct TracerConfig {
    /// Total photons to trace.
    pub num_photons: u64,
    /// Maximum interactions per photon before termination.
    pub max_bounces: u32,
    /// Energy threshold below which Russian roulette kicks in.
    pub russian_roulette_threshold: f64,
    /// RNG seed for reproducibility.
    pub seed: u64,
    /// Detector C-angle resolution in degrees.
    pub detector_c_resolution: f64,
    /// Detector gamma resolution in degrees.
    pub detector_g_resolution: f64,
    /// Number of photon trails to record for visualization (0 to disable).
    pub max_trails: usize,
    /// How the detector accumulates escaping photons. `WeightedChannels`
    /// enables colour/scotopic/melanopic/PPFD over angle (also auto-enabled
    /// whenever the scene has spectra). Default `Photopic` keeps the classic
    /// scalar LDT path.
    pub detector_mode: DetectorMode,
    /// Light the scene turns back past the source (reflected or scattered
    /// by an object, then leaving upwards, +Z) returns into the luminaire:
    /// it is counted in [`TracerStats::total_energy_returned`] and not
    /// detected. For a cover in front of a luminaire given by its
    /// photometric file: the file is the luminaire, its housing is not in
    /// the scene, and without this the cover's back-reflection would show
    /// up as upward light. Off by default (a scene that models its housing
    /// needs every escaping photon).
    pub absorb_returned: bool,
    /// Angular resolution (C, γ degrees) of the [`SpectralDetector`] that
    /// records the spectrum per direction whenever the trace is spectral.
    pub spectral_resolution: (f64, f64),
}

impl Default for TracerConfig {
    fn default() -> Self {
        Self {
            num_photons: 1_000_000,
            max_bounces: 50,
            russian_roulette_threshold: 0.01,
            seed: 42,
            detector_c_resolution: 1.0,
            detector_g_resolution: 1.0,
            max_trails: 0,
            detector_mode: DetectorMode::Photopic,
            absorb_returned: false,
            spectral_resolution: (15.0, 5.0),
        }
    }
}

/// Result of a completed trace.
#[derive(Debug, Clone)]
pub struct TracerResult {
    /// Filled detector with accumulated photon data.
    pub detector: Detector,
    /// Statistics about the trace run.
    pub stats: TracerStats,
    /// Recorded photon trails for visualization.
    pub trails: Vec<PhotonTrail>,
    /// Per-direction spectral channel accumulator, present when the detector
    /// ran in `WeightedChannels` mode (spectral scenes or explicit request).
    /// `Y` matches `detector`'s scalar bins; the other channels give
    /// scotopic/melanopic/PPFD and colour over angle.
    pub channels: Option<WeightedChannels>,
    /// Spectrum per direction (and of the emitted light), present in
    /// spectral traces.
    pub spectral: Option<SpectralDetector>,
}

/// Statistics about a completed trace.
#[derive(Debug, Clone, Default)]
pub struct TracerStats {
    pub photons_traced: u64,
    pub photons_detected: u64,
    pub photons_absorbed: u64,
    pub photons_max_bounces: u64,
    pub photons_russian_roulette: u64,
    pub total_energy_emitted: f64,
    pub total_energy_detected: f64,
    /// Photons and energy that went back into the luminaire
    /// ([`TracerConfig::absorb_returned`]).
    pub photons_returned: u64,
    pub total_energy_returned: f64,
    /// Σ energy × V(λ) of the emitted photons: what the photopic channel
    /// counts against (= `total_energy_emitted` in monochromatic traces).
    pub photopic_emitted: f64,
    /// Σ energy × V(λ) of the photons returned into the luminaire.
    pub photopic_returned: f64,
    pub elapsed: Duration,
}

/// Progress information for the progress callback.
#[derive(Debug, Clone)]
pub struct ProgressInfo {
    pub photons_done: u64,
    pub photons_total: u64,
    pub photons_per_second: f64,
    pub current_stats: TracerStats,
}

/// A recorded photon path for visualization.
#[derive(Debug, Clone)]
pub struct PhotonTrail {
    pub points: Vec<TrailPoint>,
}

/// A point along a photon's path.
#[derive(Debug, Clone)]
pub struct TrailPoint {
    pub position: Point3<f64>,
    pub event: TrailEvent,
}

/// Type of event at a trail point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrailEvent {
    Emitted,
    Reflected,
    Transmitted,
    Scattered,
    Absorbed,
    Detected,
}

/// The Monte Carlo photon tracer.
pub struct Tracer;

impl Tracer {
    /// Trace all photons through the scene.
    pub fn trace(scene: &Scene, config: &TracerConfig) -> TracerResult {
        Self::trace_with_progress(scene, config, |_| {})
    }

    /// Trace with a progress callback (called periodically).
    pub fn trace_with_progress(
        scene: &Scene,
        config: &TracerConfig,
        callback: impl Fn(ProgressInfo) + Send + Sync,
    ) -> TracerResult {
        let start = MonoClock::start();

        #[cfg(feature = "parallel")]
        let result = trace_parallel(scene, config, &callback, start);

        #[cfg(not(feature = "parallel"))]
        let result = trace_sequential(scene, config, &callback, start);

        result
    }
}

/// A trace in progress: its detectors, statistics and random state. Runs
/// photons in batches ([`TraceRun::run`]), so a host that shows progress
/// (the browser goniometer) uses the same loop as [`Tracer::trace`].
pub struct TraceRun {
    rng: Xoshiro256PlusPlus,
    /// Photons sent so far (picks the source round-robin).
    sent: u64,
    record_trails: bool,
    pub detector: Detector,
    pub channels: Option<WeightedChannels>,
    pub spectral: Option<SpectralDetector>,
    pub stats: TracerStats,
    pub trails: Vec<PhotonTrail>,
}

impl TraceRun {
    /// An empty run for this scene and configuration (seeded from it).
    pub fn new(scene: &Scene, config: &TracerConfig) -> Self {
        Self::with_seed(scene, config, config.seed, true)
    }

    fn with_seed(scene: &Scene, config: &TracerConfig, seed: u64, record_trails: bool) -> Self {
        let detector = Detector::new(config.detector_c_resolution, config.detector_g_resolution);
        let spectral = spectral_mode(scene, config);
        let (sc, sg) = config.spectral_resolution;
        Self {
            rng: Xoshiro256PlusPlus::seed_from_u64(seed),
            sent: 0,
            record_trails,
            channels: spectral.then(|| WeightedChannels::new(detector.num_c(), detector.num_g())),
            spectral: spectral.then(|| SpectralDetector::new(sc, sg)),
            detector,
            stats: TracerStats::default(),
            trails: Vec::new(),
        }
    }

    /// Trace `n` more photons.
    pub fn run(&mut self, scene: &Scene, config: &TracerConfig, n: u64) {
        assert!(
            !scene.sources.is_empty(),
            "Scene must have at least one source"
        );
        for _ in 0..n {
            self.photon(scene, config);
        }
    }

    fn photon(&mut self, scene: &Scene, config: &TracerConfig) {
        use rand::Rng;
        let src_idx = (self.sent % scene.sources.len() as u64) as usize;
        self.sent += 1;
        let (ray, ray_wavelength) = scene.sources[src_idx].sample_spectral(&mut self.rng);
        let wavelength = match ray_wavelength {
            Some(wl) => wl,
            None => scene
                .spectrum(src_idx)
                .map(|s| s.sample_wavelength(self.rng.random::<f64>()))
                .unwrap_or(555.0),
        };
        let record_trail = self.record_trails && self.trails.len() < config.max_trails;
        let result = trace_one_photon(scene, config, ray, wavelength, &mut self.rng, record_trail);

        self.stats.total_energy_emitted += 1.0;
        self.stats.photons_traced += 1;
        if let Some(sd) = self.spectral.as_mut() {
            sd.record_emitted(result.wavelength, 1.0);
            self.stats.photopic_emitted += eulumdat_spectrum::lut::photopic(result.wavelength);
        } else {
            self.stats.photopic_emitted += 1.0;
        }

        match result.outcome {
            PhotonOutcome::Detected { energy } => {
                let dir = result.final_direction.as_ref().unwrap();
                self.detector.record(dir, energy);
                if let Some(ch) = self.channels.as_mut() {
                    let (ci, gi) = self.detector.bin_index(dir);
                    ch.record(
                        ci,
                        gi,
                        &ChannelWeights::for_photon(result.wavelength, energy),
                    );
                }
                if let Some(sd) = self.spectral.as_mut() {
                    sd.record(dir, result.wavelength, energy);
                }
                self.stats.photons_detected += 1;
                self.stats.total_energy_detected += energy;
            }
            PhotonOutcome::Absorbed => self.stats.photons_absorbed += 1,
            PhotonOutcome::Returned { energy } => {
                self.stats.photons_returned += 1;
                self.stats.total_energy_returned += energy;
                self.stats.photopic_returned += if self.spectral.is_some() {
                    energy * eulumdat_spectrum::lut::photopic(result.wavelength)
                } else {
                    energy
                };
            }
            PhotonOutcome::MaxBounces => self.stats.photons_max_bounces += 1,
            PhotonOutcome::RussianRoulette => self.stats.photons_russian_roulette += 1,
        }
        if let Some(trail) = result.trail {
            self.trails.push(trail);
        }
    }

    /// Trace `n` more photons on every core (the `parallel` feature; else,
    /// and for small `n`, as [`Self::run`]): a part per thread, each with
    /// its own random sequence drawn from this run's, merged into this one.
    /// A host that shows a trace building up calls this batch by batch.
    pub fn run_all_cores(&mut self, scene: &Scene, config: &TracerConfig, n: u64) {
        #[cfg(feature = "parallel")]
        {
            use rand::Rng;
            use rayon::prelude::*;
            let threads = rayon::current_num_threads().max(1) as u64;
            if threads > 1 && n >= 2_000 * threads {
                assert!(
                    !scene.sources.is_empty(),
                    "Scene must have at least one source"
                );
                let seeds: Vec<u64> = (0..threads).map(|_| self.rng.random()).collect();
                let (each, rest) = (n / threads, n % threads);
                let parts: Vec<TraceRun> = seeds
                    .into_par_iter()
                    .enumerate()
                    .map(|(i, seed)| {
                        let mut part = TraceRun::with_seed(scene, config, seed, false);
                        // (several sources: each part starts with another)
                        part.sent = i as u64;
                        part.run(scene, config, each + u64::from((i as u64) < rest));
                        part.sent -= i as u64;
                        part
                    })
                    .collect();
                for part in parts {
                    self.merge(part);
                }
                return;
            }
        }
        self.run(scene, config, n);
    }

    /// Add another run of the same scene (parallel reduction).
    pub fn merge(&mut self, other: TraceRun) {
        self.detector.merge(&other.detector);
        if let (Some(dst), Some(src)) = (self.channels.as_mut(), other.channels.as_ref()) {
            dst.merge(src);
        }
        if let (Some(dst), Some(src)) = (self.spectral.as_mut(), other.spectral.as_ref()) {
            dst.merge(src);
        }
        let (a, b) = (&mut self.stats, &other.stats);
        a.photons_traced += b.photons_traced;
        a.photons_detected += b.photons_detected;
        a.photons_absorbed += b.photons_absorbed;
        a.photons_max_bounces += b.photons_max_bounces;
        a.photons_russian_roulette += b.photons_russian_roulette;
        a.total_energy_emitted += b.total_energy_emitted;
        a.total_energy_detected += b.total_energy_detected;
        a.photons_returned += b.photons_returned;
        a.total_energy_returned += b.total_energy_returned;
        a.photopic_emitted += b.photopic_emitted;
        a.photopic_returned += b.photopic_returned;
        self.sent += other.sent;
        self.trails.extend(other.trails);
    }

    /// A copy of the result so far, the run going on (a host showing
    /// progress reads it after each batch).
    pub fn snapshot(&self) -> TracerResult {
        TracerResult {
            detector: self.detector.clone(),
            stats: self.stats.clone(),
            trails: Vec::new(),
            channels: self.channels.clone(),
            spectral: self.spectral.clone(),
        }
    }

    /// The result so far.
    pub fn into_result(self) -> TracerResult {
        TracerResult {
            detector: self.detector,
            stats: self.stats,
            trails: self.trails,
            channels: self.channels,
            spectral: self.spectral,
        }
    }
}

/// Trace photons sequentially (single-threaded).
#[cfg(not(feature = "parallel"))]
fn trace_sequential(
    scene: &Scene,
    config: &TracerConfig,
    callback: &(impl Fn(ProgressInfo) + Send + Sync),
    start: MonoClock,
) -> TracerResult {
    let mut run = TraceRun::new(scene, config);
    let batch_size = 10_000u64;
    let mut done = 0u64;
    while done < config.num_photons {
        let n = batch_size.min(config.num_photons - done);
        run.run(scene, config, n);
        done += n;
        let elapsed = start.elapsed();
        run.stats.elapsed = elapsed;
        callback(ProgressInfo {
            photons_done: done,
            photons_total: config.num_photons,
            photons_per_second: done as f64 / elapsed.as_secs_f64(),
            current_stats: run.stats.clone(),
        });
    }
    run.stats.elapsed = start.elapsed();
    run.into_result()
}

/// Trace photons in parallel using Rayon: one [`TraceRun`] per thread,
/// seeded `seed + thread`, merged at the end.
#[cfg(feature = "parallel")]
fn trace_parallel(
    scene: &Scene,
    config: &TracerConfig,
    callback: &(impl Fn(ProgressInfo) + Send + Sync),
    start: MonoClock,
) -> TracerResult {
    use rayon::prelude::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    assert!(
        !scene.sources.is_empty(),
        "Scene must have at least one source"
    );
    let num_threads = rayon::current_num_threads();
    let photons_per_thread = config.num_photons / num_threads as u64;
    let progress_counter = AtomicU64::new(0);

    let runs: Vec<TraceRun> = (0..num_threads)
        .into_par_iter()
        .map(|thread_idx| {
            let mut run = TraceRun::with_seed(
                scene,
                config,
                config.seed.wrapping_add(thread_idx as u64),
                thread_idx == 0,
            );
            // First thread gets any remainder photons
            let n = if thread_idx == 0 {
                photons_per_thread + (config.num_photons % num_threads as u64)
            } else {
                photons_per_thread
            };
            let mut done = 0u64;
            while done < n {
                let batch = 10_000u64.min(n - done);
                run.run(scene, config, batch);
                done += batch;
                // Progress (only thread 0 reports)
                if thread_idx == 0 {
                    let total_done = progress_counter.load(Ordering::Relaxed) + done;
                    let elapsed = start.elapsed();
                    callback(ProgressInfo {
                        photons_done: total_done,
                        photons_total: config.num_photons,
                        photons_per_second: total_done as f64 / elapsed.as_secs_f64(),
                        current_stats: run.stats.clone(),
                    });
                }
            }
            progress_counter.fetch_add(n, Ordering::Relaxed);
            run
        })
        .collect();

    let mut runs = runs.into_iter();
    let mut merged = runs.next().expect("at least one thread");
    for r in runs {
        merged.merge(r);
    }
    merged.stats.elapsed = start.elapsed();
    merged.into_result()
}

/// Whether spectral (weighted-channel) detection is active: either explicitly
/// requested via the config, or implied because the scene carries spectra.
fn spectral_mode(scene: &Scene, config: &TracerConfig) -> bool {
    config.detector_mode == DetectorMode::WeightedChannels || scene.has_spectra()
}

// ---------------------------------------------------------------------------
// Single photon tracing
// ---------------------------------------------------------------------------

enum PhotonOutcome {
    Detected { energy: f64 },
    Returned { energy: f64 },
    Absorbed,
    MaxBounces,
    RussianRoulette,
}

struct SinglePhotonResult {
    outcome: PhotonOutcome,
    final_direction: Option<nalgebra::Vector3<f64>>,
    trail: Option<PhotonTrail>,
    wavelength: f64,
}

fn trace_one_photon(
    scene: &Scene,
    config: &TracerConfig,
    initial_ray: crate::ray::Ray,
    wavelength: f64,
    rng: &mut Xoshiro256PlusPlus,
    record_trail: bool,
) -> SinglePhotonResult {
    use rand::Rng;

    let mut photon = Photon::new(initial_ray);
    photon.wavelength = wavelength;
    let mut trail_points = if record_trail {
        vec![TrailPoint {
            position: photon.ray.origin,
            event: TrailEvent::Emitted,
        }]
    } else {
        Vec::new()
    };

    loop {
        // Find nearest intersection
        let hit = scene.intersect(&photon.ray, 1e-6, 1e10);

        match hit {
            None => {
                // Photon escaped — record on detector
                if record_trail {
                    let far_point = photon.ray.at(1.0);
                    trail_points.push(TrailPoint {
                        position: far_point,
                        event: TrailEvent::Detected,
                    });
                }
                let returned =
                    config.absorb_returned && photon.bounces > 0 && photon.ray.direction.z > 0.0;
                return SinglePhotonResult {
                    outcome: if returned {
                        PhotonOutcome::Returned {
                            energy: photon.energy,
                        }
                    } else {
                        PhotonOutcome::Detected {
                            energy: photon.energy,
                        }
                    },
                    final_direction: Some(*photon.ray.direction.as_ref()),
                    wavelength: photon.wavelength,
                    trail: if record_trail {
                        Some(PhotonTrail {
                            points: trail_points,
                        })
                    } else {
                        None
                    },
                };
            }

            Some(hit) => {
                let material = scene.material(hit.material);
                let interaction = material.interact(&photon, &hit, rng);

                match interaction {
                    Interaction::Absorbed => {
                        if record_trail {
                            trail_points.push(TrailPoint {
                                position: hit.point,
                                event: TrailEvent::Absorbed,
                            });
                        }
                        return SinglePhotonResult {
                            outcome: PhotonOutcome::Absorbed,
                            final_direction: None,
                            wavelength: photon.wavelength,
                            trail: if record_trail {
                                Some(PhotonTrail {
                                    points: trail_points,
                                })
                            } else {
                                None
                            },
                        };
                    }

                    Interaction::Reflected {
                        new_ray,
                        attenuation,
                    } => {
                        if record_trail {
                            trail_points.push(TrailPoint {
                                position: hit.point,
                                event: TrailEvent::Reflected,
                            });
                        }
                        photon.ray = new_ray;
                        photon.energy *= attenuation;
                    }

                    Interaction::Transmitted {
                        new_ray,
                        attenuation,
                    } => {
                        if record_trail {
                            trail_points.push(TrailPoint {
                                position: hit.point,
                                event: TrailEvent::Transmitted,
                            });
                        }
                        photon.ray = new_ray;
                        photon.energy *= attenuation;
                    }
                }

                photon.bounces += 1;

                // Max bounces check
                if photon.bounces >= config.max_bounces {
                    return SinglePhotonResult {
                        outcome: PhotonOutcome::MaxBounces,
                        final_direction: None,
                        wavelength: photon.wavelength,
                        trail: if record_trail {
                            Some(PhotonTrail {
                                points: trail_points,
                            })
                        } else {
                            None
                        },
                    };
                }

                // Russian roulette
                if photon.energy < config.russian_roulette_threshold {
                    let survive_prob = photon.energy / config.russian_roulette_threshold;
                    if rng.random::<f64>() > survive_prob {
                        return SinglePhotonResult {
                            outcome: PhotonOutcome::RussianRoulette,
                            final_direction: None,
                            wavelength: photon.wavelength,
                            trail: if record_trail {
                                Some(PhotonTrail {
                                    points: trail_points,
                                })
                            } else {
                                None
                            },
                        };
                    }
                    // Survived — boost energy to compensate
                    photon.energy = config.russian_roulette_threshold;
                }
            }
        }
    }
}
