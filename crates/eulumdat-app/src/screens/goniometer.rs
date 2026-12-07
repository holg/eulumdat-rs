//! The virtual goniophotometer: the luminaire in work (or a ray file's near
//! field in its place) is traced photon by photon, bare or through a cover
//! (PMMA, glass, the user's own values, optionally a transmittance curve),
//! and the light distribution that comes out builds up beside the original.
//! With a spectrum (the luminaire's, the rays', a cover's curve) the trace
//! is spectral: the spectrum that leaves the luminaire, per zone, weighted
//! with a curve.
//!
//! The physics is `eulumdat_goniosim`, the pieces [`crate::goniometer`].
//! The trace runs as work beside the UI, batch by batch, so the result
//! grows while one watches (every core where there are some). A shell with
//! a GPU tracer of its own offers that too ([`CAP_GPU_TRACER`]): it is asked
//! with an intent and answers with the traced bins.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::atla::SpectralDistribution;
use eulumdat::diagram::PolarDiagram;
use eulumdat::Eulumdat;
use eulumdat_goniosim::{
    detector_steps, simulation_result, traced_luminaire, transmittance_curve, Cover,
    MaterialParams, Scene, Simulation, SourceSpectrum, SpectralDetector, TraceRun, TracerConfig,
};
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{builtin_curves, CurveError, WeightingCurve};

use super::diagrams::View;
use super::luminaire::sample;
use super::svg_theme;
use crate::app::Luminaire;
use crate::goniometer::{
    colour_text, diagram_svg, grouped, is_ray_file, load_rays, spectra_svg, with_spectrum, zones,
    ColourInfo, CoverPreset, DiagramKind, RayInput, PHOTON_PRESETS,
};
use crate::ui::{
    fill, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui,
};
use crate::weighting::{error_text, num, preset_name, ratio_text, SavedCurve};

/// The shell traces on a GPU when asked ([`intent::GPU_TRACE`]).
pub const CAP_GPU_TRACER: &str = "gpu_tracer";

/// What the screen asks its host to do.
pub mod intent {
    /// Trace on the GPU: `{"run", "photons", "c_step", "g_step", "cover":
    /// null | {"reflectance_pct", "ior", "transmittance_pct",
    /// "thickness_mm", "diffusion_pct", "distance_mm"}, "camera": {"eye",
    /// "target"}}`. The host answers with [`super::Goniometer::gpu_done`]
    /// or [`super::Goniometer::gpu_failed`], naming the `run`.
    pub const GPU_TRACE: &str = "gpu_trace";
    /// Open the traced luminaire as a file of the host's:
    /// `{"name", "text"}` (ATLA XML with the traced spectrum).
    pub const OPEN_LUMINAIRE: &str = "open_luminaire";
}

/// The values the weighting screen keeps (its saved curves, its editor).
const SAVED_KEY: &str = "weighting_curves";
const DRAFT_KEY: &str = "weighting_draft";

/// The files a source is read from.
const SOURCE_FILES: [&str; 8] = [
    ".ldt", ".ies", ".xml", ".json", ".oxl", ".oxc", ".tm25ray", ".ray",
];

/// Where a rendered picture is taken from (a shell's GPU camera).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Camera {
    Corner,
    Top,
    Floor,
    Close,
}

impl Camera {
    pub const ALL: [Camera; 4] = [Self::Corner, Self::Top, Self::Floor, Self::Close];

    pub fn id(self) -> &'static str {
        match self {
            Self::Corner => "corner",
            Self::Top => "top",
            Self::Floor => "floor",
            Self::Close => "close",
        }
    }

    /// Eye and target in the room of the picture (4 × 4 × 1.5 m, the
    /// source under the ceiling).
    pub fn view(self) -> ([f32; 3], [f32; 3]) {
        match self {
            Self::Corner => ([1.8, 0.8, 2.2], [0.0, 0.5, 0.0]),
            Self::Top => ([0.0, 1.45, 1.8], [0.0, 0.0, 0.0]),
            Self::Floor => ([1.5, 0.15, 1.5], [0.0, 1.46, 0.0]),
            Self::Close => ([0.3, 1.2, 0.3], [0.0, 1.46, 0.0]),
        }
    }
}

/// A trace between two batches: the scene, its settings and what was traced
/// so far.
struct Run {
    source: Arc<Eulumdat>,
    scene: Scene,
    config: TracerConfig,
    run: TraceRun,
    steps: (f64, f64),
}

/// The trace in work, kept between batches (a copy of the model does not
/// carry it).
#[derive(Default)]
struct RunSlot(Option<Box<Run>>);

impl Clone for RunSlot {
    fn clone(&self) -> Self {
        RunSlot(None)
    }
}

/// What a trace gave so far.
#[derive(Clone)]
pub struct Traced {
    /// The light distribution that comes out, on the source's scale.
    pub ldt: Arc<Eulumdat>,
    pub photons: u64,
    /// Shares of the emitted light: out of the luminaire, back into it
    /// (the cover turned it round).
    pub transmitted: f64,
    pub returned: f64,
    /// The spectrum per direction (spectral traces).
    pub spectral: Option<Arc<SpectralDetector>>,
}

/// The screen's state.
#[derive(Clone)]
pub struct Goniometer {
    /// A page of a host with a title of its own.
    pub page: bool,
    /// Samples are offered as sources (a page without the rest of the app).
    pub samples: bool,
    /// The host opens a traced luminaire as a file of its own
    /// ([`intent::OPEN_LUMINAIRE`]).
    pub host_opens: bool,
    // ---- the source: the app's luminaire, or a ray file in its place
    luminaire: Option<Luminaire>,
    spectrum: Option<Arc<SpectralDistribution>>,
    pub rays: Option<Arc<RayInput>>,
    /// A source file the shell is reading: name, token.
    reading: Option<(String, String)>,
    pub source_error: Option<String>,
    /// Counts the sources (a key of pictures).
    source_rev: u64,
    // ---- the cover
    pub cover: CoverPreset,
    pub reflectance: f64,
    pub diffusion: f64,
    pub transmittance: f64,
    pub ior: f64,
    pub thickness: f64,
    pub distance: f64,
    /// A transmittance curve for the cover, as typed.
    pub filter_text: String,
    filter: Result<Option<Spd>, Vec<CurveError>>,
    /// Photons take their wavelengths from the luminaire's spectrum.
    pub use_spectrum: bool,
    // ---- the trace
    pub target: u64,
    /// Photons per batch (`None`: what suits the platform).
    pub batch: Option<u64>,
    pub running: bool,
    /// A batch (or the shell's GPU) is at work.
    in_flight: bool,
    /// Counts the resets: what an older trace still brings is dropped.
    generation: u32,
    /// The trace is to start with the next refresh (a host's GPU gave up).
    restart: bool,
    slot: RunSlot,
    traced: Option<Traced>,
    traced_rev: u64,
    // ---- a shell's GPU tracer
    pub gpu: bool,
    pub gpu_failed: bool,
    pub camera: Camera,
    picture: Option<Arc<Vec<u8>>>,
    picture_rev: u64,
    // ---- the views
    pub diagram: DiagramKind,
    /// One C-plane of the source (its number among the planes), or all.
    pub plane: Option<usize>,
    /// The curve the traced spectrum is weighted with (`builtin:ppix`,
    /// `saved:<name>`, `draft`).
    pub curve: String,
    saved: Vec<SavedCurve>,
    draft: Option<String>,
}

impl Default for Goniometer {
    fn default() -> Self {
        Self {
            page: false,
            samples: false,
            host_opens: false,
            luminaire: None,
            spectrum: None,
            rays: None,
            reading: None,
            source_error: None,
            source_rev: 0,
            cover: CoverPreset::None,
            reflectance: 4.0,
            diffusion: 95.0,
            transmittance: 50.0,
            ior: 1.49,
            thickness: 3.0,
            distance: 40.0,
            filter_text: String::new(),
            filter: Ok(None),
            use_spectrum: true,
            target: 1_000_000,
            batch: None,
            running: false,
            in_flight: false,
            generation: 0,
            restart: false,
            slot: RunSlot(None),
            traced: None,
            traced_rev: 0,
            gpu: false,
            gpu_failed: false,
            camera: Camera::Corner,
            picture: None,
            picture_rev: 0,
            diagram: DiagramKind::Polar,
            plane: None,
            curve: "builtin:ppix".to_string(),
            saved: Vec::new(),
            draft: None,
        }
    }
}

/// How many photons a batch traces: small enough that the result is seen
/// growing, large enough that the batches' own cost does not count.
fn batch_size(target: u64) -> u64 {
    if cfg!(target_arch = "wasm32") {
        // (one thread, and the page is to stay alive between batches)
        (target / 40).clamp(10_000, 50_000)
    } else {
        (target / 20).clamp(50_000, 500_000)
    }
}

impl Goniometer {
    /// A page of a host (its own title above).
    pub fn page(env: &Env, link: &LinkPairs) -> Self {
        Self {
            page: true,
            ..Self::from_link(env, link)
        }
    }

    /// The state a link asks for (`cover`, `photons`, `gdiagram`), with the
    /// curves the weighting screen keeps.
    pub fn from_link(env: &Env, link: &LinkPairs) -> Self {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let mut g = Self {
            saved: env
                .stored(SAVED_KEY)
                .and_then(|json| serde_json::from_str(json).ok())
                .unwrap_or_default(),
            draft: env
                .stored(DRAFT_KEY)
                .filter(|text| !text.trim().is_empty())
                .map(str::to_string),
            ..Self::default()
        };
        if let Some(cover) = get("cover").and_then(CoverPreset::from_id) {
            g.set_cover(cover);
        }
        if let Some(photons) = get("photons").and_then(|v| v.parse::<u64>().ok()) {
            if PHOTON_PRESETS.iter().any(|(n, _)| *n == photons) {
                g.target = photons;
            }
        }
        if let Some(kind) = get("gdiagram").and_then(DiagramKind::from_id) {
            g.diagram = kind;
        }
        g
    }

    /// The distribution that is traced: the ray file's far field, else the
    /// luminaire's.
    pub fn source(&self) -> Option<Arc<Eulumdat>> {
        match &self.rays {
            Some(rays) => Some(rays.ldt.clone()),
            None => self.luminaire.as_ref().map(|l| l.ldt.clone()),
        }
    }

    pub fn source_name(&self) -> String {
        match (&self.rays, &self.luminaire) {
            (Some(rays), _) => rays.name.clone(),
            (None, Some(l)) => l.name.clone(),
            _ => String::new(),
        }
    }

    /// What the trace gave so far.
    pub fn traced(&self) -> Option<&Traced> {
        self.traced.as_ref()
    }

    /// Photons traced so far.
    pub fn done(&self) -> u64 {
        self.traced.as_ref().map_or(0, |t| t.photons)
    }

    /// A ray file takes the luminaire's place (a host that has one at hand;
    /// a picked file comes by itself; another tool hands one over with
    /// [`hand_over`]).
    pub fn take_rays(&mut self, name: &str, bytes: &[u8]) {
        match load_rays(name, bytes) {
            Ok(rays) => {
                self.rays = Some(Arc::new(rays));
                self.source_error = None;
                self.source_rev += 1;
                self.plane = None;
                // (stored rays are replayed by the CPU tracer)
                self.gpu = false;
            }
            Err(error) => self.source_error = Some(error),
        }
        self.reset();
    }

    fn set_cover(&mut self, cover: CoverPreset) {
        self.cover = cover;
        if let Some(m) = cover.params() {
            self.reflectance = m.reflectance_pct;
            self.diffusion = m.diffusion_pct;
            self.transmittance = m.transmittance_pct;
            self.ior = m.ior;
            self.thickness = m.thickness_mm;
        }
    }

    /// The cover as the panel describes it.
    pub fn current_cover(&self) -> Option<Cover> {
        if !self.cover.has_cover() {
            return None;
        }
        let material = match self.cover.params() {
            Some(material) => material,
            None => MaterialParams {
                name: "Custom cover".into(),
                reflectance_pct: self.reflectance,
                ior: self.ior,
                transmittance_pct: self.transmittance,
                thickness_mm: self.thickness,
                diffusion_pct: self.diffusion,
            },
        };
        let mut cover = Cover::new(material, self.distance / 1000.0);
        cover.transmittance_curve = self.filter.clone().ok().flatten();
        Some(cover)
    }

    /// The photons have wavelengths: coloured rays, or the luminaire's
    /// spectrum (the trace then records the spectrum per direction).
    pub fn carries_wavelengths(&self) -> bool {
        match &self.rays {
            Some(rays) => rays.set.is_coloured(),
            None => self.use_spectrum && self.spectrum.is_some(),
        }
    }

    /// The trace is the CPU's: it carries wavelengths, or the cover has a
    /// transmittance curve (a shell's GPU knows neither).
    pub fn spectral_trace(&self) -> bool {
        let filter = self.cover.has_cover() && matches!(self.filter, Ok(Some(_)));
        self.carries_wavelengths() || filter
    }

    /// The shell's GPU is to trace.
    fn on_gpu(&self, env: &Env) -> bool {
        env.has(CAP_GPU_TRACER) && self.gpu && self.rays.is_none() && !self.spectral_trace()
    }

    /// The view the distributions are drawn in (a picture of a room only
    /// where a shell makes one).
    fn shown_kind(&self, env: &Env) -> DiagramKind {
        if self.diagram == DiagramKind::Render && !env.has(CAP_GPU_TRACER) {
            DiagramKind::Polar
        } else {
            self.diagram
        }
    }

    /// Everything traced so far is dropped (a batch still at work brings
    /// its result to an older run: dropped when it comes).
    pub fn reset(&mut self) {
        self.generation += 1;
        self.running = false;
        self.in_flight = false;
        self.restart = false;
        self.slot.0 = None;
        self.traced = None;
        self.traced_rev += 1;
        self.picture = None;
        self.picture_rev += 1;
        self.gpu_failed = false;
    }

    /// Trace, or go on tracing.
    fn start(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(source) = self.source() else {
            return;
        };
        if self.on_gpu(cx.env) {
            self.ask_gpu(&source, cx);
            return;
        }
        if self.slot.0.is_none() && !self.in_flight {
            // a new trace
            let (scene, config) = {
                let mut sim = Simulation::new(&source);
                sim.rays = self.rays.as_ref().map(|r| (*r.set).clone());
                sim.spectrum = match (&self.rays, self.use_spectrum, &self.spectrum) {
                    (None, true, Some(spectrum)) => Some(SourceSpectrum::from_eulumdat(spectrum)),
                    _ => None,
                };
                sim.cover = self.current_cover();
                (sim.scene(), sim.config(self.target, 42))
            };
            let run = TraceRun::new(&scene, &config);
            let steps = detector_steps(&source);
            self.slot.0 = Some(Box::new(Run {
                source,
                scene,
                config,
                run,
                steps,
            }));
        }
        self.running = true;
        self.batch(cx);
    }

    /// The next batch, beside the UI.
    fn batch(&mut self, cx: &mut Cx<'_, Self>) {
        if self.in_flight {
            return;
        }
        let Some(mut run) = self.slot.0.take() else {
            self.running = false;
            return;
        };
        let left = self.target.saturating_sub(run.run.stats.photons_traced);
        if left == 0 {
            self.slot.0 = Some(run);
            self.running = false;
            return;
        }
        let n = left.min(self.batch.unwrap_or_else(|| batch_size(self.target)).max(1));
        let generation = self.generation;
        self.in_flight = true;
        cx.spawn(
            "trace",
            move |_job| {
                run.run.run_all_cores(&run.scene, &run.config, n);
                let result =
                    simulation_result(&run.source, run.run.snapshot(), run.steps.0, run.steps.1);
                (run, result)
            },
            move |m, (run, result), cx| {
                // (a reset meanwhile: what this batch brings is dropped)
                if m.generation != generation {
                    return;
                }
                m.in_flight = false;
                m.traced = Some(Traced {
                    ldt: Arc::new(result.ldt),
                    photons: result.stats.photons_traced,
                    transmitted: result.transmitted,
                    returned: result.returned,
                    spectral: result.spectral.map(Arc::new),
                });
                m.traced_rev += 1;
                m.slot.0 = Some(run);
                if m.running {
                    m.batch(cx);
                }
            },
        );
    }

    /// The shell's GPU is asked for the whole trace.
    fn ask_gpu(&mut self, source: &Eulumdat, cx: &mut Cx<'_, Self>) {
        let (c_step, g_step) = detector_steps(source);
        let cover = self.current_cover().map(|c| {
            serde_json::json!({
                "reflectance_pct": c.material.reflectance_pct,
                "ior": c.material.ior,
                "transmittance_pct": c.material.transmittance_pct,
                "thickness_mm": c.material.thickness_mm,
                "diffusion_pct": c.material.diffusion_pct,
                "distance_mm": self.distance,
            })
        });
        let (eye, target) = self.camera.view();
        self.running = true;
        self.in_flight = true;
        self.gpu_failed = false;
        cx.intent_with(
            intent::GPU_TRACE,
            serde_json::json!({
                "run": self.generation,
                "photons": self.target,
                "c_step": c_step,
                "g_step": g_step,
                "cover": cover,
                "camera": {"eye": eye, "target": target},
            }),
        );
    }

    /// The run a shell's GPU is asked for (its answers name it).
    pub fn run(&self) -> u32 {
        self.generation
    }

    /// The shell's GPU has traced `photons` for `run`: the detector's bins
    /// (energy per C-plane and γ step, on the grid it was asked for), and a
    /// picture of a room lit by the luminaire (`width`, `height`, RGBA).
    pub fn gpu_done(
        &mut self,
        run: u32,
        photons: u64,
        bins: &[Vec<f64>],
        picture: Option<(u32, u32, Vec<u8>)>,
    ) {
        let Some(source) = self.source() else {
            return;
        };
        if run != self.generation || !self.in_flight {
            // (reset meanwhile)
            return;
        }
        let (c_step, g_step) = detector_steps(&source);
        let mut ldt = traced_luminaire(&source, bins, c_step, g_step, photons as f64, true);
        ldt.luminaire_name = format!("{} (GPU sim)", source.luminaire_name);
        let detected: f64 = bins.iter().flatten().sum();
        self.traced = Some(Traced {
            ldt: Arc::new(ldt),
            photons,
            transmitted: (detected / (photons.max(1) as f64)).clamp(0.0, 1.0),
            returned: 0.0,
            spectral: None,
        });
        self.traced_rev += 1;
        self.picture = picture.and_then(|(width, height, rgba)| {
            let image = image::RgbaImage::from_raw(width, height, rgba)?;
            let mut png = Vec::new();
            image::DynamicImage::ImageRgba8(image)
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .ok()?;
            Some(Arc::new(png))
        });
        self.picture_rev += 1;
        self.running = false;
        self.in_flight = false;
    }

    /// The shell's GPU could not trace `run`: the CPU does.
    pub fn gpu_failed(&mut self, run: u32) {
        if run != self.generation || !self.in_flight {
            return;
        }
        self.in_flight = false;
        self.running = false;
        self.gpu = false;
        self.gpu_failed = true;
        self.restart = true;
    }

    /// The curves the traced spectrum can be weighted with: the built-in
    /// ones, the saved ones, the one in the weighting screen's editor.
    fn curves(&self, env: &Env) -> Vec<(String, String, WeightingCurve)> {
        let l = &env.locale.ui.weighting;
        let mut out: Vec<(String, String, WeightingCurve)> = builtin_curves()
            .into_iter()
            .map(|c| {
                (
                    format!("builtin:{}", c.id().unwrap_or_default()),
                    preset_name(l, &c),
                    c,
                )
            })
            .collect();
        out.extend(self.saved.iter().filter_map(|c| {
            WeightingCurve::from_text(&c.name, &c.text)
                .ok()
                .map(|w| (format!("saved:{}", c.name), c.name.clone(), w))
        }));
        if let Some(curve) = self
            .draft
            .as_ref()
            .and_then(|text| WeightingCurve::from_text("draft", text).ok())
        {
            out.push((
                "draft".into(),
                env.locale.goniosim.spectral.weighting_draft.clone(),
                curve,
            ));
        }
        out
    }

    /// The traced luminaire with its traced spectrum, as ATLA XML, and the
    /// file's name.
    fn with_traced_spectrum(&self) -> Option<(String, eulumdat::atla::LuminaireOpticalData)> {
        let traced = self.traced.as_ref()?;
        let doc = with_spectrum(&traced.ldt, &traced.spectral.as_ref()?.detected_spd())?;
        let name = self.source_name();
        let stem = name
            .rsplit_once('.')
            .map_or(name.as_str(), |(stem, _)| stem);
        let stem = if stem.trim().is_empty() {
            "goniosim"
        } else {
            stem
        };
        Some((format!("{stem}_simulated.xml"), doc))
    }

    /// The source's C-planes one can look at alone.
    fn planes(&self) -> Vec<f64> {
        self.source()
            .map_or_else(Vec::new, |ldt| PolarDiagram::available_c_planes(&ldt))
    }

    /// A picture of a distribution (the original's or the traced one's),
    /// both on one scale.
    fn diagram_of(&self, env: &Env, traced: bool) -> String {
        let (Some(source), kind) = (self.source(), self.shown_kind(env)) else {
            return String::new();
        };
        let plane = self
            .plane
            .and_then(|i| self.planes().get(i).copied())
            .filter(|_| {
                matches!(
                    kind,
                    DiagramKind::Polar | DiagramKind::Cartesian | DiagramKind::Render
                )
            });
        let sim = self.traced.as_ref().map(|t| t.ldt.clone());
        let top = sim
            .as_ref()
            .map(|sim| source.max_intensity().max(sim.max_intensity()));
        let ldt = if traced {
            match sim {
                Some(sim) => sim,
                None => return String::new(),
            }
        } else {
            source
        };
        diagram_svg(&ldt, kind, plane, &svg_theme(env), (450.0, 450.0), top)
    }
}

/// Rays one tool hands to the goniometer (a file's name and bytes), taken
/// when the goniometer is shown next.
#[derive(Default)]
pub struct HandOver(pub std::sync::Mutex<Option<(String, Vec<u8>)>>);

const HAND_OVER: &str = "goniometer_rays";

/// Hand a ray file to the goniometer of `app` as its source (the TM-25
/// viewer's kept rays: the shell takes them from the viewer and opens the
/// goniometer).
pub fn hand_over(app: &crate::app::AppCtx, name: &str, bytes: Vec<u8>) {
    let handed = app.kept::<HandOver>(HAND_OVER);
    if let Ok(mut h) = handed.0.lock() {
        *h = Some((name.to_string(), bytes));
    }
    // (a goniometer already open looks again)
    app.update(|_| {});
}

impl Screen for Goniometer {
    const ROUTE: &'static str = "goniometer";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(env, link)
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        // rays another tool handed over (the TM-25 viewer's kept rays)
        let handed = cx.env.app.kept::<HandOver>(HAND_OVER);
        let taken = handed.0.lock().ok().and_then(|mut h| h.take());
        if let Some((name, bytes)) = taken {
            self.take_rays(&name, &bytes);
        }
        let luminaire = cx.env.app.luminaire();
        let same = match (&self.luminaire, &luminaire) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.doc, &b.doc) && Arc::ptr_eq(&a.ldt, &b.ldt),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.spectrum = luminaire.as_ref().and_then(|l| {
                l.doc
                    .emitters
                    .iter()
                    .find_map(|e| e.spectral_distribution.clone())
                    .filter(|s| s.wavelengths.len() >= 2 && s.wavelengths.len() == s.values.len())
                    .map(Arc::new)
            });
            self.luminaire = luminaire;
            // (a ray file stays the source until it is taken away)
            if self.rays.is_none() {
                self.source_rev += 1;
                self.plane = None;
                self.reset();
            }
        }
        if std::mem::take(&mut self.restart) {
            self.start(cx);
        }
    }

    fn link(&self) -> LinkPairs {
        let mut pairs = Vec::new();
        if self.cover != CoverPreset::None {
            pairs.push(("cover".to_string(), self.cover.id().to_string()));
        }
        if self.target != 1_000_000 {
            pairs.push(("photons".to_string(), self.target.to_string()));
        }
        if self.diagram != DiagramKind::Polar {
            pairs.push(("gdiagram".to_string(), self.diagram.id().to_string()));
        }
        pairs
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some((file, token)) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        if bytes.is_empty() {
            return;
        }
        if is_ray_file(&file) {
            self.take_rays(&file, &bytes);
            return;
        }
        // a luminaire: the app's from now on (every tool works on it)
        match Luminaire::from_file(&file, &bytes) {
            Ok(luminaire) => {
                self.rays = None;
                self.source_error = None;
                cx.env.app.set_luminaire(luminaire);
            }
            Err(error) => self.source_error = Some(error),
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let (g, v, s) = (&t.goniosim, &t.goniosim.view, &t.goniosim.spectral);
        if !self.page {
            ui.screen().title(&g.title);
        }
        let source = self.source();
        let done = self.done();
        let gpu_shell = env.has(CAP_GPU_TRACER);

        // ---- trace, pause, start again
        ui.row(|ui| {
            ui.button(
                "trace",
                if self.running {
                    &g.pause
                } else if done > 0 && done < self.target {
                    &g.resume
                } else {
                    &g.trace
                },
            )
            .primary()
            .enabled(source.is_some())
            .on_press(|m, cx| {
                if m.running {
                    // (a batch at work is finished, no further one started)
                    m.running = false;
                } else {
                    if m.done() >= m.target {
                        m.reset();
                    }
                    m.start(cx);
                }
            });
            ui.button("reset", &g.reset)
                .enabled(done > 0 || self.running)
                .on_press(|m, _| m.reset());
            let progress = ui
                .progress(
                    "progress",
                    format!("{} / {}", grouped(done), grouped(self.target)),
                )
                .fraction((done as f64 / self.target.max(1) as f64).clamp(0.0, 1.0) as f32);
            progress
                .fact("done", done)
                .fact("running", self.running)
                .hook("gonio-progress");
        })
        .wrap()
        .id("bar");

        ui.split(
            |ui| {
                // ---- the source
                ui.section("source", &g.input_luminaire, |ui| {
                    if self.samples || self.luminaire.is_none() {
                        let chosen = self
                            .luminaire
                            .as_ref()
                            .and_then(|l| crate::demo::of_file(&l.name))
                            .map_or("", |s| s.id);
                        ui.choice(
                            "sample",
                            &v.sample,
                            chosen,
                            crate::demo::options(&ui.locale().ui.app_bar, str::to_string),
                        )
                        .on_change(|m, id, cx| {
                            if let Some(luminaire) = sample(id) {
                                m.rays = None;
                                m.source_error = None;
                                cx.env.app.set_luminaire(luminaire);
                            }
                        });
                    }
                    ui.file_pick("open", &g.upload)
                        .accept(&SOURCE_FILES)
                        .on_file(|m, file, cx| {
                            m.reading = Some((file.name.to_string(), file.token.to_string()));
                            cx.effect(Effect::ReadFile {
                                token: file.token.to_string(),
                            });
                        });
                    match (&self.rays, &self.luminaire) {
                        (Some(rays), _) => {
                            ui.label(&rays.name).id("name").tone(Tone::Accent);
                            ui.hint(format!(
                                "{}: {}",
                                v.rays_title,
                                fill(
                                    &v.rays_info,
                                    &[
                                        ("{total}", grouped(rays.total as u64)),
                                        ("{n}", grouped(rays.set.len() as u64)),
                                        ("{lm}", format!("{:.2}", rays.flux_lm)),
                                        (
                                            "{kind}",
                                            if rays.radiometric {
                                                v.rays_radiometric.clone()
                                            } else {
                                                v.rays_photometric.clone()
                                            }
                                        ),
                                    ]
                                )
                            ))
                            .id("rays")
                            .fact("total", rays.total)
                            .fact("kept", rays.set.len());
                            ui.hint(&v.rays_note).id("rays_note");
                            ui.hint(colour_text(s, &rays.colour))
                                .id("rays_colour")
                                .hook("gonio-ray-colour")
                                .fact("coloured", rays.colour != ColourInfo::None);
                            if self.luminaire.is_some() {
                                ui.button("no_rays", &v.rays_remove).on_press(|m, _| {
                                    m.rays = None;
                                    m.source_rev += 1;
                                    m.plane = None;
                                    m.reset();
                                });
                            }
                        }
                        (None, Some(luminaire)) => {
                            ui.label(&luminaire.name).id("name").tone(Tone::Accent);
                            // the luminaire's spectrum, when it has one
                            if self.spectrum.is_some() {
                                ui.toggle("use_spectrum", &s.use_spectrum, self.use_spectrum)
                                    .hook("gonio-use-spectrum")
                                    .on_change(|m, on, _| {
                                        m.use_spectrum = on;
                                        m.reset();
                                    });
                            } else {
                                ui.hint(&s.no_spectrum).id("no_spectrum");
                            }
                        }
                        (None, None) => {
                            ui.hint(&g.select_luminaire).id("none");
                        }
                    }
                    if let Some(error) = &self.source_error {
                        ui.notice("source_error", error).tone(Tone::Error);
                    }
                });

                // ---- the cover
                ui.section("cover", &g.cover_material, |ui| {
                    ui.choice(
                        "material",
                        "",
                        self.cover.id(),
                        CoverPreset::ALL
                            .into_iter()
                            .map(|p| Opt::new(p.id(), p.label(g)))
                            .collect(),
                    )
                    .on_change(|m, id, _| {
                        if let Some(cover) = CoverPreset::from_id(id) {
                            m.set_cover(cover);
                            m.reset();
                        }
                    });
                    if !self.cover.has_cover() {
                        return;
                    }
                    // (a value changed by hand makes the cover the user's own)
                    let own = |m: &mut Self| {
                        m.cover = CoverPreset::Custom;
                        m.reset();
                    };
                    ui.slider("reflectance", &g.reflectance, self.reflectance, 0.0..=50.0)
                        .step(1.0)
                        .unit("%")
                        .on_change(move |m, x, _| {
                            m.reflectance = x;
                            own(m);
                        });
                    ui.slider("diffusion", &g.diffusion, self.diffusion, 0.0..=100.0)
                        .step(1.0)
                        .unit("%")
                        .on_change(move |m, x, _| {
                            m.diffusion = x;
                            own(m);
                        });
                    ui.slider(
                        "transmittance",
                        &g.transmittance,
                        self.transmittance,
                        5.0..=98.0,
                    )
                    .step(1.0)
                    .unit("%")
                    .on_change(move |m, x, _| {
                        m.transmittance = x;
                        own(m);
                    });
                    ui.slider("ior", &g.ior, self.ior, 1.0..=2.0)
                        .step(0.01)
                        .on_change(move |m, x, _| {
                            m.ior = x;
                            own(m);
                        });
                    ui.slider("thickness", &g.thickness, self.thickness, 1.0..=10.0)
                        .step(0.5)
                        .unit("mm")
                        .on_change(move |m, x, _| {
                            m.thickness = x;
                            own(m);
                        });
                    ui.slider("distance", &g.distance, self.distance, 5.0..=200.0)
                        .step(5.0)
                        .unit("mm")
                        .on_change(|m, x, _| {
                            m.distance = x;
                            m.reset();
                        });
                    // its transmittance per wavelength, when it is known
                    let l = &t.ui.weighting;
                    let errors: &[CurveError] = match &self.filter {
                        Err(errors) => errors,
                        Ok(_) => &[],
                    };
                    ui.text_area("filter", &s.filter_title, &self.filter_text)
                        .mono()
                        .rows(5)
                        .debounce(400)
                        .hook("gonio-filter")
                        .on_change(|m, text, _| {
                            m.filter_text = text.to_string();
                            m.filter = transmittance_curve(text);
                            m.reset();
                        });
                    ui.hint(&s.filter_hint).id("filter_hint");
                    match &self.filter {
                        Ok(Some(curve)) => {
                            let w = curve.wavelengths();
                            ui.label(fill(
                                &s.filter_points,
                                &[
                                    ("{n}", w.len().to_string()),
                                    ("{from}", num(w[0])),
                                    ("{to}", num(w[w.len() - 1])),
                                ],
                            ))
                            .id("filter_ok")
                            .tone(Tone::Good)
                            .hook("gonio-filter-ok");
                            // (a curve acts on wavelengths)
                            if !self.carries_wavelengths() {
                                ui.label(&v.filter_unused)
                                    .id("filter_unused")
                                    .tone(Tone::Warning);
                            }
                        }
                        Err(_) => {
                            let why = errors.first().map(|e| error_text(l, e)).unwrap_or_default();
                            ui.label(fill(&s.filter_invalid, &[("{why}", why)]))
                                .id("filter_error")
                                .tone(Tone::Error)
                                .hook("gonio-filter-error");
                        }
                        Ok(None) => {}
                    }
                });

                // ---- how many photons, and what traces them
                ui.choice(
                    "photons",
                    &g.photons,
                    &self.target.to_string(),
                    PHOTON_PRESETS
                        .iter()
                        .map(|(n, label)| Opt::new(n.to_string(), *label))
                        .collect(),
                )
                .chips()
                .on_change(|m, n, _| {
                    if let Ok(n) = n.parse::<u64>() {
                        m.target = n;
                    }
                });
                if gpu_shell {
                    ui.choice(
                        "engine",
                        &v.engine,
                        if self.gpu { "gpu" } else { "cpu" },
                        vec![Opt::new("cpu", "CPU"), Opt::new("gpu", "GPU")],
                    )
                    .segmented()
                    .on_change(|m, engine, _| {
                        let gpu = engine == "gpu";
                        if m.gpu != gpu {
                            m.gpu = gpu;
                            m.reset();
                        }
                    });
                    if self.gpu && (self.rays.is_some() || self.spectral_trace()) {
                        ui.hint(&s.cpu_note).id("cpu_note");
                    }
                    if self.gpu_failed {
                        ui.notice("gpu_failed", &v.gpu_failed).tone(Tone::Warning);
                    }
                }

                // ---- what came out
                ui.section("stats", &g.statistics, |ui| {
                    let share = |x: f64| {
                        if done > 0 {
                            format!("{:.1} %", x * 100.0)
                        } else {
                            "–".to_string()
                        }
                    };
                    let (through, back) = self
                        .traced
                        .as_ref()
                        .map_or((0.0, 0.0), |t| (t.transmitted, t.returned));
                    ui.value(
                        "photons_done",
                        &g.photons,
                        format!("{} / {}", grouped(done), grouped(self.target)),
                    );
                    ui.value("detected", &g.detected, share(through))
                        .fact("share", format!("{through:.4}"));
                    if back > 0.0005 {
                        ui.value("returned", &v.returned, share(back));
                    }
                    ui.value(
                        "absorbed",
                        &g.absorbed,
                        share((1.0 - through - back).max(0.0)),
                    );
                });
                ui.button("export", &g.export_ldt)
                    .enabled(self.traced.is_some())
                    .on_press(|m, cx| {
                        if m.traced.is_some() {
                            cx.effect(Effect::SaveFile {
                                name: "goniosim-export.ldt".into(),
                                mime: "application/octet-stream".into(),
                                resource: "ldt".into(),
                            });
                        }
                    });
                ui.resource("ldt", key_of(&self.traced_rev), |m, _| {
                    Resource::text(
                        m.traced
                            .as_ref()
                            .map_or_else(String::new, |t| t.ldt.to_ldt()),
                    )
                });
            },
            |ui| {
                // ---- how the distributions are drawn
                let mut kinds: Vec<Opt> = [
                    (DiagramKind::Polar, View::Polar),
                    (DiagramKind::Cartesian, View::Cartesian),
                    (DiagramKind::Heatmap, View::Heatmap),
                    (DiagramKind::Butterfly, View::Butterfly),
                ]
                .into_iter()
                .map(|(kind, view)| Opt::new(kind.id(), view.title(t)))
                .collect();
                if gpu_shell {
                    kinds.push(Opt::new(DiagramKind::Render.id(), &v.render));
                }
                let kind = self.shown_kind(env);
                ui.row(|ui| {
                    ui.choice("diagram", &v.diagram, kind.id(), kinds)
                        .chips()
                        .on_change(|m, id, _| {
                            if let Some(kind) = DiagramKind::from_id(id) {
                                m.diagram = kind;
                            }
                        });
                    if kind == DiagramKind::Render {
                        ui.choice(
                            "camera",
                            &v.camera,
                            self.camera.id(),
                            Camera::ALL
                                .into_iter()
                                .map(|c| {
                                    Opt::new(
                                        c.id(),
                                        match c {
                                            Camera::Corner => &v.cam_corner,
                                            Camera::Top => &v.cam_top,
                                            Camera::Floor => &v.cam_floor,
                                            Camera::Close => &v.cam_close,
                                        },
                                    )
                                })
                                .collect(),
                        )
                        .chips()
                        .on_change(|m, id, _| {
                            if let Some(camera) = Camera::ALL.into_iter().find(|c| c.id() == id) {
                                // (the picture is the next trace's)
                                m.camera = camera;
                                m.picture = None;
                                m.picture_rev += 1;
                            }
                        });
                    }
                })
                .wrap()
                .id("views");
                // one C-plane, for a luminaire that is not the same all round
                let planes = self.planes();
                if !planes.is_empty()
                    && matches!(
                        kind,
                        DiagramKind::Polar | DiagramKind::Cartesian | DiagramKind::Render
                    )
                {
                    ui.row(|ui| {
                        ui.toggle("one_plane", &g.c_plane, self.plane.is_some())
                            .on_change(|m, on, _| m.plane = on.then_some(0));
                        if let Some(index) = self.plane {
                            let index = index.min(planes.len() - 1);
                            ui.slider("plane", "", index as f64, 0.0..=(planes.len() - 1) as f64)
                                .step(1.0)
                                .shown_as(format!("C {:.0}°", planes[index]))
                                .live()
                                .on_change(|m, x, _| m.plane = Some(x.round() as usize));
                        }
                    })
                    .wrap()
                    .id("planes");
                }

                // ---- the original, and what the trace makes of it
                let picture_key = key_of(&(
                    self.source_rev,
                    self.traced_rev,
                    kind.id(),
                    self.plane,
                    env.dark,
                    &env.lang,
                ));
                ui.grid(340.0, |ui| {
                    ui.group("original", |ui| {
                        ui.hint(&g.original_lvk).id("title");
                        if source.is_some() {
                            ui.svg("picture", (450.0, 450.0), picture_key, |m, env| {
                                Resource::svg(m.diagram_of(env, false))
                            })
                            .zoom();
                        } else {
                            ui.hint(&g.select_luminaire).id("none");
                        }
                    });
                    ui.group("simulated", |ui| {
                        ui.hint(&g.simulated).id("title");
                        if kind == DiagramKind::Render {
                            match &self.picture {
                                Some(_) => {
                                    let picture =
                                        ui.resource("room", key_of(&self.picture_rev), |m, _| {
                                            Resource::bytes(
                                                "image/png",
                                                m.picture
                                                    .as_ref()
                                                    .map_or_else(Vec::new, |p| p.to_vec()),
                                            )
                                        });
                                    ui.graphic("render", [0.0, 0.0, 512.0, 384.0])
                                        .image(picture)
                                        .zoom();
                                }
                                None => {
                                    ui.hint(&v.render_hint).id("render_hint");
                                }
                            }
                        } else if self.traced.is_some() {
                            ui.svg("picture", (450.0, 450.0), picture_key, |m, env| {
                                Resource::svg(m.diagram_of(env, true))
                            })
                            .zoom();
                        } else {
                            ui.hint(&g.click_trace).id("none");
                        }
                    })
                    .fact("photons", done);
                })
                .id("pictures");

                // ---- the spectrum that comes out
                let Some(sd) = self.traced.as_ref().and_then(|t| t.spectral.clone()) else {
                    return;
                };
                ui.section("spectral", &s.title, |ui| {
                    let key = key_of(&(self.traced_rev, env.dark, &env.lang));
                    ui.grid(320.0, |ui| {
                        ui.svg("spectra", (460.0, 170.0), key, |m, env| {
                            let s = &env.locale.goniosim.spectral;
                            match m.traced.as_ref().and_then(|t| t.spectral.as_ref()) {
                                Some(sd) => Resource::svg(spectra_svg(
                                    sd.emitted_bands(),
                                    &sd.detected_bands(),
                                    (&s.chart_emitted, &s.chart_detected),
                                    env.dark,
                                )),
                                None => Resource::svg(String::new()),
                            }
                        })
                        .height(190.0);
                        ui.group("dose", |ui| {
                            ui.hint(&s.weighting_title).id("title");
                            let curves = self.curves(env);
                            let chosen = curves
                                .iter()
                                .find(|(key, _, _)| *key == self.curve)
                                .or(curves.first());
                            let Some((key, _, curve)) = chosen else {
                                ui.hint(&s.weighting_none).id("none");
                                return;
                            };
                            ui.choice(
                                "curve",
                                &s.weighting_curve,
                                key,
                                curves
                                    .iter()
                                    .map(|(key, name, _)| Opt::new(key, name))
                                    .collect(),
                            )
                            .hook("gonio-weighting")
                            .on_change(|m, key, _| m.curve = key.to_string());
                            let (total, parts) = zones(&sd, curve);
                            ui.label(match total {
                                Some(r) => fill(&s.weighting_total, &[("{ratio}", ratio_text(r))]),
                                None => "–".to_string(),
                            })
                            .id("total")
                            .hook("gonio-dose")
                            .fact("ratio", total.map_or(String::new(), |r| format!("{r:.4}")));
                            ui.table(
                                "zones",
                                vec![
                                    Column::new("zone", &s.zone_col),
                                    Column::new("ratio", &s.ratio_col).end(),
                                    Column::new("share", &s.flux_col).end(),
                                ],
                                parts
                                    .iter()
                                    .map(|z| {
                                        Row::new(
                                            format!("g{:.0}", z.from_deg),
                                            vec![
                                                format!("{:.0}–{:.0}°", z.from_deg, z.to_deg),
                                                z.ratio.map_or("–".to_string(), ratio_text),
                                                format!("{:.0} %", z.share * 100.0),
                                            ],
                                        )
                                    })
                                    .collect(),
                            );
                            ui.hint(&s.zones_note).id("zones_note");
                        });
                    });
                    ui.row(|ui| {
                        ui.button("open_traced", &s.open_editor)
                            .hook("gonio-open-editor")
                            .on_press(|m, cx| {
                                let Some((name, doc)) = m.with_traced_spectrum() else {
                                    return;
                                };
                                if m.host_opens {
                                    if let Ok(text) = eulumdat::atla::xml::write(&doc) {
                                        cx.intent_with(
                                            intent::OPEN_LUMINAIRE,
                                            serde_json::json!({"name": name, "text": text}),
                                        );
                                    }
                                } else {
                                    m.rays = None;
                                    cx.env.app.set_luminaire(Luminaire::from_doc(name, doc));
                                }
                            });
                        ui.button("save_traced", &s.download_atla)
                            .on_press(|m, cx| {
                                if m.with_traced_spectrum().is_some() {
                                    cx.effect(Effect::SaveFile {
                                        name: "goniosim_simulated.xml".into(),
                                        mime: "application/xml".into(),
                                        resource: "spectral/atla".into(),
                                    });
                                }
                            });
                    })
                    .wrap()
                    .id("take");
                    ui.resource("atla", key_of(&self.traced_rev), |m, _| Resource::Text {
                        mime: "application/xml".into(),
                        text: m
                            .with_traced_spectrum()
                            .and_then(|(_, doc)| eulumdat::atla::xml::write(&doc).ok())
                            .unwrap_or_default(),
                    });
                })
                .hook("gonio-spectral");
            },
        );
    }
}

#[cfg(test)]
mod tests;
