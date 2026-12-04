//! The TM-25 ray viewer in the native apps (capability [`CAP_TM25`], what
//! tm25.eu shows on the web): the shell runs eulumdat-bevy's
//! `Tm25ViewerPlugin` in a view of its own and hosts this panel beside it:
//! the ray file, what it holds, how the rays are shown (the viewer's own
//! settings, [`Tm25View`]), and the files made of it (the far field as LDT /
//! IES / ATLA, the spectrum, LightTools ray subsets, the quality report);
//! the far field can become the app's luminaire.
//!
//! The host hands over what the viewer says ([`Tm25Panel::take_viewer`]:
//! the file, how far its reading is, its status (the analysis: quality,
//! far field, cross sections, irradiance, horticulture, UV, spectrum), its
//! files, the luminance map of the camera view), follows
//! [`Tm25Panel::settings`] after the panel's events (it writes them into the
//! viewer) and answers the intents ([`intent`]). The web page of the viewer
//! (`?wasm=tm25`) hosts this panel too; there the viewer runs as a lazily
//! loaded bundle and talks through the browser's storage.
//!
//! Also here: the channel mixer ([`mixer`]: blue and yellow ray files of a
//! white LED into one), the PDF report and the hand-over of the kept rays to
//! the goniometer.
//!
//! Where no viewer runs beside it (a shell without [`CAP_TM25`]: Android,
//! HarmonyOS) the panel reads ray files itself ([`Tm25Panel::reads_itself`],
//! eulumdat-tm25's [`viewer`] module, the same code the viewer runs): in
//! pieces, beside the UI, a native shell's file as a stream
//! ([`Screen::stream`]); the status, the files and the luminance map (seen
//! from a direction set in the panel) are made here.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use eulumdat_tm25::viewer::{self, LoadedRays};

use crate::ui::node::{Column, Row};
use crate::ui::{fill, Cx, Effect, Env, FileStream, LinkPairs, Opt, Resource, Screen, Tone, Ui};

pub mod analysis;
pub mod mixer;

use analysis::{colours, line_chart, short, Analysis, CameraView, LuminanceMap, Series, CHART};
use mixer::{MixChannel, Mixer, SolveError};

/// A shell that runs the TM-25 viewer.
pub const CAP_TM25: &str = "tm25";

/// The ray files the viewer reads.
pub const TM25_FILES: [&str; 4] = [".tm25ray", ".TM25RAY", ".ray", ".RAY"];

/// A ray file to try the viewer with: ours, synthetic (2000 rays of two
/// LED colours from a small square, made by `eulumdat-tm25`'s example
/// `make_coloured_rayfile`).
pub const SAMPLE: &[u8] = include_bytes!("../../demo/two_colours.TM25RAY");
/// Its file name.
pub const SAMPLE_NAME: &str = "two_colours.TM25RAY";

/// The sample written where the shell can open it by its path (the
/// viewer streams files from disk): the system's folder for passing files.
#[cfg(not(target_arch = "wasm32"))]
pub fn sample_file() -> std::io::Result<std::path::PathBuf> {
    let dir = std::env::temp_dir().join("candelabra");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(SAMPLE_NAME);
    std::fs::write(&path, SAMPLE)?;
    Ok(path)
}

/// The intents of the panel.
pub mod intent {
    /// The shell's file dialog for a ray file.
    pub const OPEN: &str = "tm25_open";
    /// Open the sample ray file ([`super::sample_file`]).
    pub const SAMPLE: &str = "tm25_sample";
    /// Save a file only the viewer has: `{kind}` = `lighttools`,
    /// `lighttools_sampled` (binary ray subsets).
    pub const SAVE: &str = "tm25_save";
    /// Open the mixer's file in the viewer: `{name, resource}` (the
    /// resource holds the TM-25 bytes).
    pub const OPEN_MIX: &str = "tm25_open_mix";
    /// The kept rays as the goniometer's near-field source: the shell takes
    /// them from the viewer (its file `gonio`), hands them over
    /// ([`crate::screens::goniometer::hand_over`]) and opens the goniometer.
    pub const GONIOMETER: &str = "tm25_goniometer";
}

/// How the rays are coloured (eulumdat-tm25's [`viewer::ColorMode`]).
pub use eulumdat_tm25::viewer::ColorMode as ColourBy;

/// How the viewer shows the rays: eulumdat-tm25's [`viewer::ViewSettings`],
/// the JSON every viewer reads.
pub use eulumdat_tm25::viewer::ViewSettings as Tm25View;

/// What the loaded file holds (the host's).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tm25Info {
    /// Rays in the file and the ones kept (shown and analysed).
    pub rays: u64,
    pub kept: u64,
    /// The file's total flux and its unit ("W" or "lm").
    pub flux: f64,
    pub unit: String,
    /// The spectrum's range ("400–780 nm"); empty without one.
    pub spectrum: String,
}

/// The files made of the loaded rays (the host's; texts).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tm25Exports {
    pub name: String,
    pub lamp_lumens: f64,
    pub ldt: String,
    pub ies: String,
    pub atla_xml: String,
    pub spd: Option<String>,
    pub sre: Option<String>,
    pub quality_txt: String,
    pub lighttools: bool,
    pub lighttools_sampled: bool,
}

impl Tm25Info {
    /// From the viewer's status JSON (eulumdat-bevy's, as the web page gets
    /// it): rays, kept, the flux in its kind, the spectrum's range.
    pub fn from_status(json: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let num = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
        let photometric = v
            .get("flux_kind")
            .and_then(|k| k.as_str())
            .is_some_and(|k| k.starts_with("Photo"));
        let range = v
            .get("spectrum")
            .and_then(|s| s.get("wavelengths"))
            .and_then(|w| w.as_array())
            .map(|w| {
                w.iter()
                    .filter_map(serde_json::Value::as_f64)
                    .collect::<Vec<_>>()
            })
            .filter(|w| w.len() > 1)
            .map(|w| {
                let lo = w.iter().cloned().fold(f64::MAX, f64::min);
                let hi = w.iter().cloned().fold(f64::MIN, f64::max);
                format!("{lo:.0}–{hi:.0} nm")
            })
            .unwrap_or_default();
        Some(Self {
            rays: num("rays") as u64,
            kept: num("kept") as u64,
            flux: if photometric {
                num("luminous_flux_lm")
            } else {
                num("radiant_flux_w")
            },
            unit: if photometric { "lm" } else { "W" }.into(),
            spectrum: range,
        })
    }
}

impl Tm25Exports {
    /// From the viewer's exports JSON.
    pub fn from_json(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok()
    }
}

/// What a file picked in the panel is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// A ray file the panel reads itself (its name).
    Rays(String),
    /// A channel of the mixer (its file name).
    Channel(String),
    /// A bin spectrum for the mixer's channel at this place.
    Spectrum(usize),
}

/// The rays the panel read itself (shared, compared by identity).
#[derive(Clone)]
pub struct Rays(pub Arc<LoadedRays>);

impl PartialEq for Rays {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Rays {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rays({}, {} kept)", self.0.name, self.0.rays.len())
    }
}

/// The job slot of the panel's own reading.
const READ: &str = "read";

/// The panel's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tm25Panel {
    pub file: Option<String>,
    pub settings: Tm25View,
    pub info: Option<Tm25Info>,
    /// Reading the file (the share read, when known).
    pub loading: Option<Option<f32>>,
    pub error: String,
    pub exports: Option<Tm25Exports>,
    /// The viewer's status (JSON) and what it says, typed.
    pub status: Option<Arc<String>>,
    pub analysis: Option<Arc<Analysis>>,
    /// The viewer's files as JSON (for the report).
    pub exports_raw: Option<Arc<String>>,
    /// The luminance map the camera sees (JSON, typed) and how many rays
    /// head towards it.
    pub luminance_raw: Option<Arc<String>>,
    pub luminance: Option<Arc<LuminanceMap>>,
    pub camera_view: Option<CameraView>,
    /// Seconds of exposure for the UV dose (0: one second).
    pub exposure_s: f64,
    /// The shell is making the PDF report.
    pub report_busy: bool,
    pub mixer: Mixer,
    /// Files picked in the panel, by token, being read.
    pub reading: Vec<(String, Reading)>,
    /// The name of the bin spectrum file being read.
    pub spectrum_name: String,
    /// The panel reads ray files itself: no viewer runs beside it (a shell
    /// without [`CAP_TM25`]). It keeps the rays it read and makes the
    /// status, the files and the luminance map.
    pub reads_itself: bool,
    pub rays: Option<Rays>,
    /// Where the luminance map is seen from when the panel reads itself:
    /// the C-plane and the angle from the axis (degrees).
    pub view_c: f32,
    pub view_gamma: f32,
    /// What its own status and map were last made for.
    made: (u64, u64),
}

/// The counts of rays drawn offered.
const COUNTS: [usize; 6] = [1_000, 5_000, 20_000, 50_000, 100_000, 200_000];
/// Cells per side of the target plane offered.
const CELLS: [usize; 4] = [48, 96, 160, 256];

fn count_text(n: usize) -> String {
    if n >= 1000 {
        format!("{} k", n / 1000)
    } else {
        n.to_string()
    }
}

/// What the viewer says (a host's copy of eulumdat-bevy's `HostState`):
/// the file read or shown, reading and how far (rays read, rays in the
/// file), why it failed, and the status and files of the loaded file as
/// the viewer writes them (JSON; only when they changed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewerState {
    pub file: Option<String>,
    pub busy: bool,
    pub progress: Option<(u64, u64)>,
    pub error: Option<String>,
    pub status: Option<String>,
    pub exports: Option<String>,
    /// The luminance map (JSON; empty: none) and the camera view (JSON;
    /// empty: off), when they changed.
    pub luminance: Option<String>,
    pub camera_view: Option<String>,
}

impl Tm25Panel {
    /// What the viewer says (the host's, a few times a second). Whether
    /// anything changed.
    pub fn take_viewer(&mut self, v: ViewerState) -> bool {
        let mut changed = false;
        if let Some(file) = v.file {
            if self.file.as_ref() != Some(&file) {
                self.file = Some(file);
                changed = true;
            }
        }
        let loading = v.busy.then(|| {
            v.progress
                .filter(|(_, total)| *total > 0)
                .map(|(done, total)| done as f32 / total as f32)
        });
        if loading != self.loading {
            self.loading = loading;
            changed = true;
        }
        let error = v.error.unwrap_or_default();
        if error != self.error {
            self.error = error;
            changed = true;
        }
        if let Some(status) = v.status {
            self.info = Tm25Info::from_status(&status);
            self.analysis = Analysis::from_status(&status).map(Arc::new);
            self.status = Some(Arc::new(status));
            changed = true;
        }
        if let Some(exports) = v.exports {
            self.exports = Tm25Exports::from_json(&exports);
            self.exports_raw = Some(Arc::new(exports));
            changed = true;
        }
        if let Some(json) = v.luminance {
            self.luminance = LuminanceMap::from_json(&json).map(Arc::new);
            self.luminance_raw = (!json.is_empty()).then(|| Arc::new(json));
            changed = true;
        }
        if let Some(json) = v.camera_view {
            self.camera_view = CameraView::from_json(&json);
            changed = true;
        }
        changed
    }

    /// Another file is opened (its name): what was read of the last one
    /// goes (the settings and the mixer stay).
    pub fn new_file(&mut self, name: String) {
        *self = Self {
            file: Some(name),
            loading: Some(None),
            settings: std::mem::take(&mut self.settings),
            mixer: std::mem::take(&mut self.mixer),
            exposure_s: self.exposure_s,
            reading: std::mem::take(&mut self.reading),
            reads_itself: self.reads_itself,
            view_c: self.view_c,
            view_gamma: self.view_gamma,
            ..Self::default()
        };
    }

    /// Read a ray file beside the UI (the panel reads itself): in pieces,
    /// the rays kept, the files made of them.
    fn read(&mut self, name: String, size: u64, reader: FileStream, cx: &mut Cx<'_, Self>) {
        self.new_file(name.clone());
        cx.spawn(
            READ,
            move |job| {
                viewer::read_rays(
                    reader,
                    &name,
                    Some(size),
                    viewer::DEFAULT_KEEP,
                    |done, all| {
                        if all > 0 {
                            job.progress(done as f32 / all as f32, "");
                        }
                        !job.cancelled()
                    },
                )
                .map(|l| {
                    let exports = viewer::exports_json(&l);
                    (Arc::new(l), exports)
                })
            },
            |m, result, _| {
                m.loading = None;
                match result {
                    Ok((rays, exports)) => {
                        m.exports = Tm25Exports::from_json(&exports);
                        m.exports_raw = Some(Arc::new(exports));
                        m.rays = Some(Rays(rays));
                        m.made = (0, 0);
                    }
                    Err(e) if e == viewer::STOPPED => {}
                    Err(e) => m.error = e,
                }
            },
        );
    }

    /// The panel's own status and luminance map (it reads itself), made
    /// anew when the rays or what they are made with changed.
    fn refresh_own(&mut self) {
        let Some(rays) = &self.rays else {
            return;
        };
        let l = rays.0.clone();
        let s = &self.settings;
        let id = Arc::as_ptr(&l) as usize;
        let status_key = crate::ui::key_of(&(
            id,
            s.show_plane,
            s.plane_z_mm.to_bits(),
            s.plane_size_mm.to_bits(),
            s.plane_cells,
        ));
        if status_key != self.made.0 {
            self.made.0 = status_key;
            let grid = s.irradiance(&l);
            let status = viewer::status_json(&l, grid.as_ref());
            self.info = Tm25Info::from_status(&status);
            self.analysis = Analysis::from_status(&status).map(Arc::new);
            self.status = Some(Arc::new(status));
        }
        let (cone, pixel) = s.camera_cone_and_pixel();
        let map_key = crate::ui::key_of(&(
            id,
            s.show_camera_view,
            self.view_c.to_bits(),
            self.view_gamma.to_bits(),
            cone.to_bits(),
            pixel.to_bits(),
        ));
        if map_key != self.made.1 {
            self.made.1 = map_key;
            if s.show_camera_view {
                let v = viewer::direction(self.view_c, self.view_gamma);
                let json = l
                    .luminance(v, s)
                    .map(|m| viewer::luminance_json(&m))
                    .unwrap_or_default();
                self.luminance = LuminanceMap::from_json(&json).map(Arc::new);
                self.luminance_raw = (!json.is_empty()).then(|| Arc::new(json));
                self.camera_view = CameraView::from_json(&viewer::camera_view_json(
                    l.towards(v, cone),
                    l.rays.len(),
                    cone,
                ));
            } else {
                self.luminance = None;
                self.luminance_raw = None;
                self.camera_view = None;
            }
        }
    }

    /// The PDF report's Typst source: the file's header, quality, far
    /// field, spectrum, irradiance plane and (with the camera view on) the
    /// luminance map.
    pub fn report_source(&self) -> String {
        let parse = |s: &Option<Arc<String>>| {
            s.as_ref()
                .and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok())
        };
        let Some(status) = parse(&self.status) else {
            return String::new();
        };
        let exports = parse(&self.exports_raw);
        let luminance = parse(&self.luminance_raw).filter(|_| self.settings.show_camera_view);
        let name = self.file.clone().unwrap_or_else(|| "rayfile".into());
        let data = eulumdat_typst::tm25_report::from_json(
            &status,
            exports.as_ref(),
            luminance.as_ref(),
            &name,
        );
        eulumdat_typst::generate_tm25_report(&data)
    }

    /// The file's name without its ending.
    fn stem(&self) -> String {
        let name = self.file.clone().unwrap_or_else(|| "rayfile".into());
        name.rsplit_once('.')
            .map(|(a, _)| a.to_string())
            .unwrap_or(name)
    }
}

impl Screen for Tm25Panel {
    const ROUTE: &'static str = "tm25-panel";

    fn open(env: &Env, _link: &LinkPairs) -> Self {
        Self {
            reads_itself: !env.has(CAP_TM25),
            ..Self::default()
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.tm25;
        let words = crate::screens::welcome::Words::of(&env.lang);
        ui.screen().title(format!("✨ {}", words.get("a4_3")));
        ui.hint(words.get("a4_3s")).id("about");
        ui.row(|ui| {
            if self.reads_itself {
                ui.file_pick("open", &t.open)
                    .accept(&TM25_FILES)
                    .hook("tm25-open")
                    .on_file(|m, file, cx| {
                        m.reading
                            .push((file.token.to_string(), Reading::Rays(file.name.to_string())));
                        cx.effect(Effect::ReadFile {
                            token: file.token.to_string(),
                        });
                    });
                ui.button("sample", &t.sample)
                    .help(&t.sample_hint)
                    .hook("tm25-sample")
                    .on_press(|m, cx| {
                        let reader: FileStream = Box::new(std::io::Cursor::new(SAMPLE));
                        m.read(SAMPLE_NAME.into(), SAMPLE.len() as u64, reader, cx);
                    });
            } else {
                ui.button("open", &t.open)
                    .primary()
                    .hook("tm25-open")
                    .on_press(|_, cx| cx.intent(intent::OPEN));
                ui.button("sample", &t.sample)
                    .help(&t.sample_hint)
                    .hook("tm25-sample")
                    .on_press(|_, cx| cx.intent(intent::SAMPLE));
            }
        })
        .wrap()
        .id("open_row");
        if self.reads_itself {
            ui.hint(&t.reads_here).id("reads_here");
        }
        if let Some(progress) = self.loading {
            let fraction = progress.or_else(|| ui.job(READ).and_then(|j| j.fraction));
            let mut p = ui.progress("loading", &t.loading);
            if let Some(f) = fraction {
                p = p.fraction(f);
            }
            if self.reads_itself {
                p.on_cancel(|m, cx| {
                    cx.cancel(READ);
                    m.loading = None;
                });
            }
        }
        if !self.error.is_empty() {
            ui.notice("error", fill(&t.error, &[("{error}", self.error.clone())]))
                .tone(Tone::Error);
        }
        self.mixer_view(ui);
        let Some(file) = &self.file else {
            ui.hint(&t.none).id("none");
            return;
        };
        ui.label(file).id("file").tone(Tone::Muted);
        if let Some(info) = &self.info {
            ui.group("info", |ui| {
                ui.label(fill(
                    &t.rays,
                    &[
                        ("{rays}", info.rays.to_string()),
                        ("{kept}", info.kept.to_string()),
                    ],
                ))
                .id("rays");
                ui.label(fill(
                    &t.flux,
                    &[
                        ("{flux}", format!("{:.3}", info.flux)),
                        ("{unit}", info.unit.clone()),
                    ],
                ))
                .id("flux");
                let spectrum = if info.spectrum.is_empty() {
                    t.no_spectrum.clone()
                } else {
                    fill(&t.spectrum, &[("{range}", info.spectrum.clone())])
                };
                ui.label(spectrum).id("spectrum");
            })
            .fact("rays", info.rays)
            .fact("kept", info.kept);
        }
        if let Some(a) = &self.analysis {
            self.analysis_view(ui, a);
        }
        let s = &self.settings;
        if !self.reads_itself {
            self.display_view(ui);
        }
        let (camera, camera_on) = if self.reads_itself {
            (&t.map_section, &t.map_on)
        } else {
            (&t.camera, &t.camera_on)
        };
        ui.section("camera", camera, |ui| {
            ui.toggle("on", camera_on, s.show_camera_view)
                .on_change(|m, on, _| m.settings.show_camera_view = on);
            if self.reads_itself {
                ui.slider("view_c", &t.view_c, f64::from(self.view_c), 0.0..=360.0)
                    .step(5.0)
                    .enabled(s.show_camera_view)
                    .on_change(|m, v, _| m.view_c = v as f32);
                ui.slider(
                    "view_gamma",
                    &t.view_gamma,
                    f64::from(self.view_gamma),
                    0.0..=180.0,
                )
                .step(5.0)
                .enabled(s.show_camera_view)
                .on_change(|m, v, _| m.view_gamma = v as f32);
            }
            ui.slider("cone", &t.cone, f64::from(s.camera_cone_deg), 1.0..=30.0)
                .step(1.0)
                .enabled(s.show_camera_view)
                .on_change(|m, v, _| m.settings.camera_cone_deg = v as f32);
            ui.number("pixel", &t.pixel, f64::from(s.luminance_pixel_mm))
                .range(0.005..=1.0)
                .decimals(3)
                .enabled(s.show_camera_view)
                .on_change(|m, v, _| m.settings.luminance_pixel_mm = v as f32);
            if s.show_camera_view {
                self.luminance_view(ui);
            }
        })
        .collapsible()
        .closed();
        ui.section("plane", &t.plane, |ui| {
            ui.toggle("on", &t.plane_on, s.show_plane)
                .on_change(|m, on, _| m.settings.show_plane = on);
            ui.number("z", &t.plane_z, f64::from(s.plane_z_mm))
                .range(0.05..=500.0)
                .decimals(2)
                .enabled(s.show_plane)
                .on_change(|m, v, _| m.settings.plane_z_mm = v as f32);
            ui.number("size", &t.plane_size, f64::from(s.plane_size_mm))
                .range(0.0..=400.0)
                .decimals(1)
                .enabled(s.show_plane)
                .on_change(|m, v, _| m.settings.plane_size_mm = v as f32);
            let cells: Vec<Opt> = CELLS
                .iter()
                .map(|n| Opt::new(n.to_string(), n.to_string()))
                .collect();
            ui.choice("cells", &t.cells, &s.plane_cells.to_string(), cells)
                .chips()
                .enabled(s.show_plane)
                .on_change(|m, key, _| {
                    if let Ok(n) = key.parse() {
                        m.settings.plane_cells = n;
                    }
                });
        })
        .collapsible()
        .closed();
        let Some(e) = &self.exports else {
            return;
        };
        ui.section("files", &t.files, |ui| {
            let stem = if e.name.is_empty() { "rays" } else { &e.name };
            let key = crate::ui::key_of(&(e.name.as_str(), e.ldt.len(), e.ies.len()));
            let mut texts: Vec<(&str, &str, String, &str, &str)> = vec![
                (
                    "ldt",
                    t.save_ldt.as_str(),
                    e.ldt.clone(),
                    "ldt",
                    "text/plain",
                ),
                (
                    "ies",
                    t.save_ies.as_str(),
                    e.ies.clone(),
                    "ies",
                    "text/plain",
                ),
                (
                    "atla",
                    t.save_atla.as_str(),
                    e.atla_xml.clone(),
                    "xml",
                    "application/xml",
                ),
            ];
            if let Some(spd) = &e.spd {
                texts.push(("spd", t.save_spd.as_str(), spd.clone(), "spd", "text/plain"));
            }
            if let Some(sre) = &e.sre {
                texts.push(("sre", t.save_sre.as_str(), sre.clone(), "sre", "text/plain"));
            }
            if !e.quality_txt.is_empty() {
                texts.push((
                    "quality",
                    t.save_quality.as_str(),
                    e.quality_txt.clone(),
                    "quality.txt",
                    "text/plain",
                ));
            }
            ui.row(|ui| {
                for (id, label, text, ending, mime) in texts {
                    let res = ui.resource(&format!("file_{id}"), key, move |_, _| Resource::Text {
                        mime: mime.to_string(),
                        text: text.clone(),
                    });
                    let (name, mime) = (format!("{stem}.{ending}"), mime.to_string());
                    ui.button(&format!("save_{id}"), label)
                        .on_press(move |_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: name.clone(),
                                mime: mime.clone(),
                                resource: res.id.clone(),
                            })
                        });
                }
                let kinds = [
                    ("lighttools", e.lighttools, "save_ray", &t.save_ray, ""),
                    (
                        "lighttools_sampled",
                        e.lighttools_sampled,
                        "save_ray_sampled",
                        &t.save_ray_sampled,
                        "_sampled",
                    ),
                ];
                for (kind, offered, id, label, suffix) in kinds {
                    if !offered {
                        continue;
                    }
                    if self.reads_itself {
                        let rays_key = self.rays.as_ref().map(|r| Arc::as_ptr(&r.0) as usize);
                        let res = ui.resource(
                            &format!("file_{kind}"),
                            crate::ui::key_of(&(rays_key, kind)),
                            move |m, _| {
                                let bytes = m.rays.as_ref().map(|r| match kind {
                                    "lighttools" => viewer::subset_lighttools_bytes(&r.0),
                                    _ => viewer::subset_lighttools_sampled_bytes(&r.0),
                                });
                                Resource::bytes(
                                    "application/octet-stream",
                                    bytes.unwrap_or_default(),
                                )
                            },
                        );
                        let name = format!("{stem}{suffix}.ray");
                        ui.button(id, label).on_press(move |_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: name.clone(),
                                mime: "application/octet-stream".into(),
                                resource: res.id.clone(),
                            })
                        });
                    } else {
                        ui.button(id, label).on_press(move |_, cx| {
                            cx.intent_with(intent::SAVE, serde_json::json!({ "kind": kind }))
                        });
                    }
                }
            })
            .wrap()
            .id("buttons");
            // the far field as the luminaire every tool works on
            let (xml, name) = (e.atla_xml.clone(), format!("{stem}.xml"));
            ui.button("use", &t.use_luminaire)
                .primary()
                .hook("tm25-use")
                .on_press(move |_, cx| {
                    if let Ok(l) = crate::app::Luminaire::from_file(&name, xml.as_bytes()) {
                        cx.env.app.set_luminaire(l);
                        cx.effect(Effect::Navigate {
                            route: "diagrams".into(),
                            link: Vec::new(),
                        });
                    }
                });
            if e.lamp_lumens > 0.0 {
                ui.table(
                    "summary",
                    vec![Column::new("what", ""), Column::new("value", "").numeric()],
                    vec![Row::new(
                        "lumens",
                        vec![t.lamp_lumens.clone(), format!("{:.1} lm", e.lamp_lumens)],
                    )],
                );
            } else {
                ui.hint(&t.radiometric_note).id("radiometric");
            }
            ui.row(|ui| {
                let busy = self.report_busy;
                ui.button("report", if busy { &t.report_busy } else { &t.report })
                    .help(&t.report_hint)
                    .hook("tm25-report")
                    .enabled(!busy && self.status.is_some())
                    .on_press(|m, cx| {
                        m.report_busy = true;
                        cx.effect(Effect::Report {
                            name: format!("{}_report.pdf", m.stem()),
                            typst: "report_typst".into(),
                        });
                    });
                ui.button("goniometer", &t.goniometer)
                    .hook("tm25-goniometer")
                    .on_press(|m, cx| {
                        if !m.reads_itself {
                            cx.intent(intent::GONIOMETER);
                            return;
                        }
                        if let Some(r) = &m.rays {
                            let name = m.file.clone().unwrap_or_else(|| "rays.TM25RAY".into());
                            crate::screens::goniometer::hand_over(
                                &cx.env.app,
                                &name,
                                viewer::subset_tm25_bytes(&r.0),
                            );
                            cx.effect(Effect::Navigate {
                                route: "goniometer".into(),
                                link: Vec::new(),
                            });
                        }
                    });
            })
            .wrap()
            .id("more");
            let kept = self.info.as_ref().map_or(0, |i| i.kept);
            ui.hint(fill(&t.goniometer_hint, &[("{kept}", kept.to_string())]))
                .id("goniometer_hint");
        })
        .hook("tm25-files");
        let key = crate::ui::key_of(&(
            self.status.as_ref().map(|s| s.len()),
            self.exports_raw.as_ref().map(|s| s.len()),
            self.luminance_raw.as_ref().map(|s| s.len()),
            s.show_camera_view,
        ));
        ui.resource("report_typst", key, |m, _| {
            Resource::text(m.report_source())
        });
    }

    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {
        self.mixer.refresh();
        if self.reads_itself {
            self.refresh_own();
        }
    }

    fn stream(&mut self, name: &str, size: u64, reader: FileStream, cx: &mut Cx<'_, Self>) {
        // a ray file the panel reads itself: in pieces, never whole
        let token = name.strip_prefix("file:").unwrap_or_default();
        let at = self
            .reading
            .iter()
            .position(|(t, r)| t == token && matches!(r, Reading::Rays(_)));
        if let Some(at) = at {
            if let (_, Reading::Rays(file)) = self.reading.remove(at) {
                self.read(file, size, reader, cx);
            }
            return;
        }
        let bytes = crate::ui::read_whole(reader, size);
        self.bytes(name, bytes, cx);
    }

    fn data(&mut self, name: &str, _data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        // the shell is done with the report (made or failed)
        if name == "report" {
            self.report_busy = false;
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        let Some(token) = name.strip_prefix("file:") else {
            return;
        };
        let Some(at) = self.reading.iter().position(|(t, _)| t == token) else {
            return;
        };
        let (_, reading) = self.reading.remove(at);
        let env = cx.env;
        let t = &env.locale.ui.tm25;
        match reading {
            Reading::Rays(file) => {
                if bytes.is_empty() {
                    self.error = file;
                    return;
                }
                let size = bytes.len() as u64;
                let reader: FileStream = Box::new(std::io::Cursor::new(bytes));
                self.read(file, size, reader, cx);
            }
            Reading::Channel(file) => {
                if bytes.is_empty() {
                    self.mixer.reading.retain(|n| *n != file);
                    return;
                }
                // a big file: read beside the UI
                let slot = format!("mix_{}", crate::ui::key_of(&(token, file.as_str())));
                let no_rays = fill(&t.mix_no_rays, &[("{name}", file.clone())]);
                cx.spawn(
                    &slot,
                    move |_| mixer::load_channel(&file, bytes).map_err(|e| (file, e)),
                    move |m, result, _| match result {
                        Ok(loaded) => {
                            m.mixer.reading.retain(|n| *n != loaded.name);
                            m.mixer.channels.push(MixChannel(Arc::new(loaded)));
                            m.mixer.own_split();
                            m.mixer.message.clear();
                        }
                        Err((file, error)) => {
                            m.mixer.reading.retain(|n| *n != file);
                            m.mixer.message = if error.is_empty() {
                                no_rays
                            } else {
                                format!("{file}: {error}")
                            };
                        }
                    },
                );
            }
            Reading::Spectrum(i) => {
                let text = String::from_utf8_lossy(&bytes);
                match mixer::parse_spectrum_txt(&text) {
                    Some(table) => {
                        if let Some(c) = self.mixer.channels.get_mut(i) {
                            let old = &c.0;
                            *c = MixChannel(Arc::new(mixer::Loaded {
                                name: old.name.clone(),
                                label: old.label.clone(),
                                header: old.header.clone(),
                                rays: old.rays.clone(),
                                spectrum: Some((self.spectrum_name.clone(), table)),
                            }));
                        }
                    }
                    None => {
                        self.mixer.message =
                            fill(&t.mix_no_pairs, &[("{name}", self.spectrum_name.clone())])
                    }
                }
            }
        }
    }
}

impl Tm25Panel {
    /// What the status says: the quality check, the far field and its
    /// cross sections, the irradiance on the plane, horticulture, UV, the
    /// spectrum.
    fn analysis_view(&self, ui: &mut Ui<'_, Self>, a: &Analysis) {
        let env = ui.env();
        let t = &env.locale.ui.tm25;
        let [first, second] = colours(env.dark);
        let key = crate::ui::key_of(&(self.status.as_ref().map(|s| s.len()), env.dark));
        if let Some(error) = &a.error {
            ui.notice(
                "status_error",
                fill(&t.error, &[("{error}", error.clone())]),
            )
            .tone(Tone::Error);
            return;
        }
        ui.section("analysis", &t.analysis, |ui| {
            if !a.title.is_empty() || !a.subtitle.is_empty() {
                ui.label(&a.title).id("title");
                if !a.subtitle.is_empty() {
                    ui.hint(&a.subtitle).id("subtitle");
                }
            }
            if let Some(q) = &a.quality {
                ui.heading(&t.quality).id("quality_title");
                let tone = if q.errors > 0 {
                    Tone::Error
                } else if q.warnings > 0 {
                    Tone::Warning
                } else {
                    Tone::Good
                };
                ui.label(fill(
                    &t.quality_line,
                    &[
                        ("{verdict}", q.verdict.clone()),
                        ("{noise}", format!("{:.0}", q.noise * 100.0)),
                    ],
                ))
                .id("verdict")
                .tone(tone)
                .fact("errors", q.errors)
                .fact("warnings", q.warnings);
                if !q.findings.is_empty() {
                    let rows = q
                        .findings
                        .iter()
                        .enumerate()
                        .map(|(i, f)| {
                            let tone = match f.severity.as_str() {
                                "error" => Tone::Error,
                                "warning" => Tone::Warning,
                                _ => Tone::Muted,
                            };
                            Row::new(format!("f{i}"), vec![f.code.clone(), f.message.clone()])
                                .tone(tone)
                        })
                        .collect();
                    ui.table(
                        "findings",
                        vec![
                            Column::new("code", &t.finding_code),
                            Column::new("message", &t.finding_message),
                        ],
                        rows,
                    );
                }
            }
            if let Some(ff) = &a.far_field {
                ui.heading(&t.far_field).id("far_field_title");
                ui.svg("far_field", CHART, key, move |m, _| {
                    let Some(ff) = m.analysis.as_ref().and_then(|a| a.far_field.as_ref()) else {
                        return Resource::svg("");
                    };
                    let points = ff
                        .gamma
                        .iter()
                        .copied()
                        .zip(ff.relative.iter().copied())
                        .collect();
                    Resource::svg(line_chart(
                        &[Series {
                            points,
                            colour: first,
                            name: None,
                        }],
                        (0.0, 180.0),
                        1.0,
                        &[
                            (0.0, "0°".into()),
                            (90.0, "90°".into()),
                            (180.0, "180°".into()),
                        ],
                        Some("100 %".into()),
                    ))
                })
                .alt(&t.far_field)
                .height(CHART.1 as f32);
                ui.hint(fill(
                    &t.far_field_line,
                    &[
                        ("{peak}", short(ff.peak)),
                        ("{unit}", ff.unit.clone()),
                        (
                            "{half}",
                            ff.half_deg
                                .map_or_else(|| "–".to_string(), |h| format!("{h:.0}")),
                        ),
                    ],
                ))
                .id("far_field_line");
                if !ff.cut_x.is_empty() {
                    ui.heading(fill(&t.cuts, &[("{unit}", ff.unit.clone())]))
                        .id("cuts_title");
                    let (name_x, name_y) = (t.cut_x.clone(), t.cut_y.clone());
                    ui.svg("cuts", CHART, key, move |m, _| {
                        let Some(ff) = m.analysis.as_ref().and_then(|a| a.far_field.as_ref())
                        else {
                            return Resource::svg("");
                        };
                        let max = ff
                            .cut_x
                            .iter()
                            .chain(&ff.cut_y)
                            .map(|p| p.1)
                            .fold(0.0, f64::max)
                            .max(1e-12);
                        Resource::svg(line_chart(
                            &[
                                Series {
                                    points: ff.cut_x.clone(),
                                    colour: first,
                                    name: Some(name_x.as_str()),
                                },
                                Series {
                                    points: ff.cut_y.clone(),
                                    colour: second,
                                    name: Some(name_y.as_str()),
                                },
                            ],
                            (-90.0, 90.0),
                            max,
                            &[
                                (-90.0, "−90°".into()),
                                (0.0, "0°".into()),
                                (90.0, "+90°".into()),
                            ],
                            Some(format!("{} {}", short(max), ff.unit)),
                        ))
                    })
                    .alt(fill(&t.cuts, &[("{unit}", ff.unit.clone())]))
                    .height(CHART.1 as f32);
                    let axis = ff.cut_x.iter().find(|p| p.0 == 0.0).map_or(0.0, |p| p.1);
                    let max = ff
                        .cut_x
                        .iter()
                        .chain(&ff.cut_y)
                        .map(|p| p.1)
                        .fold(0.0, f64::max);
                    ui.hint(fill(
                        &t.cuts_line,
                        &[
                            ("{axis}", short(axis)),
                            ("{max}", short(max)),
                            ("{unit}", ff.unit.clone()),
                        ],
                    ))
                    .id("cuts_line");
                }
            }
            if let Some(ir) = &a.irradiance {
                ui.heading(fill(&t.irradiance, &[("{z}", short(ir.z_mm))]))
                    .id("irradiance_title");
                if ir.radial.len() > 1 {
                    ui.svg("irradiance", CHART, key, move |m, _| {
                        let Some(ir) = m.analysis.as_ref().and_then(|a| a.irradiance.as_ref())
                        else {
                            return Resource::svg("");
                        };
                        let r_max = ir.radial.last().map_or(1.0, |p| p.0).max(1e-6);
                        let p_max = ir.radial.iter().map(|p| p.1).fold(0.0, f64::max).max(1e-12);
                        Resource::svg(line_chart(
                            &[Series {
                                points: ir.radial.clone(),
                                colour: first,
                                name: None,
                            }],
                            (0.0, r_max),
                            p_max,
                            &[
                                (0.0, "r = 0".into()),
                                (r_max, format!("{} mm", short(r_max))),
                            ],
                            Some(format!("{} {}", short(p_max), ir.unit)),
                        ))
                    })
                    .alt(fill(&t.irradiance, &[("{z}", short(ir.z_mm))]))
                    .height(CHART.1 as f32);
                }
                ui.hint(fill(
                    &t.irradiance_line,
                    &[
                        ("{peak}", short(ir.peak)),
                        ("{unit}", ir.unit.clone()),
                        ("{captured}", format!("{:.0}", ir.captured * 100.0)),
                        ("{half}", format!("{:.1}", ir.half_mm)),
                    ],
                ))
                .id("irradiance_line");
            }
            if let Some(h) = &a.horticulture {
                ui.heading(&t.horticulture).id("horticulture_title");
                ui.label(fill(
                    &t.ppf_line,
                    &[
                        ("{ppf}", format!("{:.2}", h.ppf)),
                        ("{per_w}", format!("{:.2}", h.per_watt)),
                    ],
                ))
                .id("ppf");
                match h.ppfd_peak {
                    Some(ppfd) => {
                        ui.label(fill(&t.ppfd_line, &[("{ppfd}", format!("{ppfd:.1}"))]))
                            .id("ppfd");
                    }
                    None => {
                        ui.hint(&t.ppfd_hint).id("ppfd_hint");
                    }
                }
            }
            if let Some(uv) = &a.uv {
                ui.heading(&t.uv).id("uv_title");
                ui.hint(fill(
                    &t.uv_line,
                    &[
                        ("{action}", uv.action.clone()),
                        ("{k}", format!("{:.3}", uv.fraction)),
                    ],
                ))
                .id("uv_line");
                match uv.peak_effective {
                    Some(peak) => {
                        let seconds = if self.exposure_s > 0.0 {
                            self.exposure_s
                        } else {
                            1.0
                        };
                        ui.number("exposure", &t.exposure, seconds)
                            .range(1.0..=28_800.0)
                            .decimals(0)
                            .on_change(|m, v, _| m.exposure_s = v);
                        let dose = peak * seconds;
                        let share = dose / uv.limit.max(1e-12);
                        ui.label(fill(
                            &t.dose_line,
                            &[
                                ("{peak}", format!("{peak:.3e}")),
                                ("{dose}", format!("{:.3}", dose / 10.0)),
                                ("{pct}", format!("{:.0}", share * 100.0)),
                                ("{limit}", format!("{:.0}", uv.limit)),
                            ],
                        ))
                        .id("dose")
                        .tone(if share >= 1.0 {
                            Tone::Error
                        } else {
                            Tone::Good
                        });
                        if let Some(limit_s) = uv.seconds_to_limit {
                            let text = if limit_s < 60.0 {
                                fill(&t.limit_seconds, &[("{s}", format!("{limit_s:.1}"))])
                            } else {
                                fill(
                                    &t.limit_minutes,
                                    &[("{min}", format!("{:.1}", limit_s / 60.0))],
                                )
                            };
                            ui.hint(text).id("limit");
                        }
                    }
                    None => {
                        ui.hint(&t.uv_hint).id("uv_hint");
                    }
                }
            }
            if let Some(sp) = &a.spectrum {
                ui.heading(&t.spectrum_title).id("spectrum_title");
                ui.svg("spectrum_chart", CHART, key, move |m, _| {
                    let Some(sp) = m.analysis.as_ref().and_then(|a| a.spectrum.as_ref()) else {
                        return Resource::svg("");
                    };
                    let (w0, w1) = (sp.wavelengths[0], sp.wavelengths[sp.wavelengths.len() - 1]);
                    let max = sp.values.iter().copied().fold(0.0, f64::max).max(1e-12);
                    let points = sp
                        .wavelengths
                        .iter()
                        .copied()
                        .zip(sp.values.iter().map(|v| v / max))
                        .collect();
                    Resource::svg(line_chart(
                        &[Series {
                            points,
                            colour: first,
                            name: None,
                        }],
                        (w0, w1),
                        1.0,
                        &[(w0, format!("{w0:.0} nm")), (w1, format!("{w1:.0} nm"))],
                        Some("100 %".into()),
                    ))
                })
                .alt(&t.spectrum_title)
                .height(CHART.1 as f32);
                let mut line = fill(
                    &t.spectrum_line,
                    &[(
                        "{peak}",
                        sp.peak_nm
                            .map_or_else(|| "–".to_string(), |p| format!("{p:.0}")),
                    )],
                );
                if sp.uv {
                    line.push_str(&t.uv_false_colour);
                }
                ui.hint(line).id("spectrum_line");
            }
        })
        .collapsible()
        .hook("tm25-analysis");
    }

    /// How the viewer beside the panel draws the rays.
    fn display_view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.tm25;
        let s = &self.settings;
        ui.section("display", &t.display, |ui| {
            let counts: Vec<Opt> = COUNTS
                .iter()
                .map(|n| Opt::new(n.to_string(), count_text(*n)))
                .collect();
            ui.choice("count", &t.count, &s.display_count.to_string(), counts)
                .chips()
                .on_change(|m, key, _| {
                    if let Ok(n) = key.parse() {
                        m.settings.display_count = n;
                    }
                });
            ui.slider("length", &t.length, f64::from(s.ray_length_mm), 1.0..=40.0)
                .step(1.0)
                .live()
                .on_change(|m, v, _| m.settings.ray_length_mm = v as f32);
            ui.slider("point", &t.point, f64::from(s.point_size_mm), 0.002..=0.05)
                .step(0.001)
                .live()
                .on_change(|m, v, _| m.settings.point_size_mm = v as f32);
            ui.toggle("rays", &t.show_rays, s.show_rays)
                .on_change(|m, on, _| m.settings.show_rays = on);
            ui.toggle("points", &t.show_points, s.show_points)
                .on_change(|m, on, _| m.settings.show_points = on);
            ui.toggle("solid", &t.show_solid, s.show_solid)
                .on_change(|m, on, _| m.settings.show_solid = on);
            let colours: Vec<Opt> = ColourBy::ALL
                .iter()
                .map(|c| {
                    let label = match c {
                        ColourBy::Gamma => &t.by_gamma,
                        ColourBy::Height => &t.by_height,
                        ColourBy::Flux => &t.by_flux,
                        ColourBy::Spectrum => &t.by_spectrum,
                    };
                    Opt::new(c.key(), label)
                })
                .collect();
            ui.choice("colour", &t.colour, s.color_mode.key(), colours)
                .segmented()
                .on_change(|m, key, _| {
                    if let Some(c) = ColourBy::ALL.into_iter().find(|c| c.key() == key) {
                        m.settings.color_mode = c;
                    }
                });
            ui.button("reset", &t.reset)
                .on_press(|m, _| m.settings.reset_camera = m.settings.reset_camera.wrapping_add(1));
        })
        .collapsible();
    }

    /// The luminance map the camera sees, and how many rays head its way.
    fn luminance_view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.tm25;
        if let Some(map) = &self.luminance {
            ui.heading(fill(&t.luminance, &[("{unit}", map.unit.clone())]))
                .id("luminance_title");
            let key = crate::ui::key_of(&self.luminance_raw.as_ref().map(|s| s.len()));
            let picture = ui.resource("luminance_png", key, |m, _| {
                Resource::bytes(
                    "image/png",
                    m.luminance.as_ref().map(|l| l.png()).unwrap_or_default(),
                )
            });
            ui.graphic("luminance", [0.0, 0.0, map.width as f64, map.height as f64])
                .image(picture)
                .alt(fill(&t.luminance, &[("{unit}", map.unit.clone())]))
                .height(240.0)
                .hook("tm25-luminance");
            ui.hint(fill(
                &t.luminance_range,
                &[("{peak}", short(map.peak)), ("{unit}", map.unit.clone())],
            ))
            .id("luminance_range");
            let rays = map.rays_per_lit_pixel;
            ui.hint(fill(
                &t.luminance_line,
                &[
                    ("{w}", map.width.to_string()),
                    ("{h}", map.height.to_string()),
                    ("{px}", format!("{:.3}", map.pixel_mm)),
                    ("{ww}", format!("{:.2}", map.width as f64 * map.pixel_mm)),
                    ("{hh}", format!("{:.2}", map.height as f64 * map.pixel_mm)),
                    ("{mean}", short(map.mean_lit)),
                    ("{unit}", map.unit.clone()),
                    ("{rays}", format!("{rays:.0}")),
                    ("{noise}", format!("{:.0}", 100.0 / rays.max(1e-9).sqrt())),
                ],
            ))
            .id("luminance_line");
        }
        if let Some(cv) = self.camera_view {
            let line = if self.reads_itself {
                &t.seen_line
            } else {
                &t.camera_line
            };
            ui.hint(fill(
                line,
                &[
                    ("{selected}", cv.selected.to_string()),
                    ("{total}", cv.total.to_string()),
                    (
                        "{pct}",
                        format!("{:.2}", cv.selected as f64 / cv.total.max(1) as f64 * 100.0),
                    ),
                ],
            ))
            .id("camera_line");
        }
    }

    /// The channel mixer: blue and yellow ray files of a white LED into one.
    fn mixer_view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.tm25;
        let mx = &self.mixer;
        ui.section("mixer", &t.mixer, |ui| {
            ui.hint(&t.mixer_about).id("about");
            ui.file_pick("add", &t.mix_add)
                .accept(&[".tm25ray", ".TM25RAY"])
                .multiple()
                .on_file(|m, file, cx| {
                    m.reading.push((
                        file.token.to_string(),
                        Reading::Channel(file.name.to_string()),
                    ));
                    m.mixer.reading.push(file.name.to_string());
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
            for name in &mx.reading {
                ui.progress(
                    &format!("reading_{}", crate::ui::key_of(name)),
                    fill(&t.mix_reading, &[("{name}", name.clone())]),
                );
            }
            for (i, c) in mx.channels.iter().enumerate() {
                let l = &c.0;
                ui.group(&format!("c{i}"), |ui| {
                    ui.row(|ui| {
                        ui.label(&l.label).id("label").tone(Tone::Accent);
                        ui.button("remove", &t.mix_remove).on_press(move |m, _| {
                            if i < m.mixer.channels.len() {
                                m.mixer.channels.remove(i);
                                m.mixer.own_split();
                            }
                        });
                    })
                    .id("head");
                    let flux = if l.header.flags.luminous_flux {
                        format!("{:.2} lm", l.lumens())
                    } else {
                        format!("{:.4} W", l.watts())
                    };
                    ui.hint(fill(
                        &t.mix_channel_line,
                        &[("{rays}", l.rays.len().to_string()), ("{flux}", flux)],
                    ))
                    .id("rays");
                    let spectrum = match (&l.spectrum, l.header.shared_spectrum()) {
                        (Some((name, table)), _) => fill(
                            &t.mix_spectrum_file,
                            &[("{name}", name.clone()), ("{n}", table.len().to_string())],
                        ),
                        (None, Some(table)) if table.len() > 1 => fill(
                            &t.mix_spectrum_header,
                            &[
                                ("{from}", format!("{:.0}", table.wavelengths_nm[0])),
                                (
                                    "{to}",
                                    format!("{:.0}", table.wavelengths_nm[table.len() - 1]),
                                ),
                            ],
                        ),
                        _ => t.mix_no_spectrum.clone(),
                    };
                    ui.hint(spectrum).id("spectrum");
                    let share = mx.fractions.get(i).copied().unwrap_or(0.0) * 100.0;
                    ui.number("share", &t.mix_share, share)
                        .range(0.0..=100.0)
                        .decimals(2)
                        .on_change(move |m, v, _| {
                            if let Some(f) = m.mixer.fractions.get_mut(i) {
                                *f = (v / 100.0).max(0.0);
                            }
                        });
                    ui.file_pick("bin", &t.mix_bin)
                        .accept(&[".txt", ".sre", ".csv"])
                        .on_file(move |m, file, cx| {
                            m.spectrum_name = file.name.to_string();
                            m.reading
                                .push((file.token.to_string(), Reading::Spectrum(i)));
                            cx.effect(Effect::ReadFile {
                                token: file.token.to_string(),
                            });
                        });
                })
                .hook("tm25-mix-channel");
            }
            if mx.channels.len() >= 2 {
                ui.row(|ui| {
                    ui.number("target", &t.mix_target, mx.target_cct)
                        .range(1500.0..=20_000.0)
                        .decimals(0)
                        .on_change(|m, v, _| m.mixer.target_cct = v);
                    ui.button("solve", &t.mix_solve).on_press(|m, cx| {
                        let t = &cx.env.locale.ui.tm25;
                        match mixer::solve_split(&m.mixer.channels, m.mixer.target_cct) {
                            Ok(f) => {
                                m.mixer.fractions = vec![f, 1.0 - f];
                                m.mixer.message.clear();
                            }
                            Err(SolveError::NotTwo) => m.mixer.message = t.mix_two.clone(),
                            Err(SolveError::Outside(lo, hi)) => {
                                m.mixer.message = fill(
                                    &t.mix_outside,
                                    &[
                                        ("{target}", format!("{:.0}", m.mixer.target_cct)),
                                        ("{lo}", format!("{lo:.0}")),
                                        ("{hi}", format!("{hi:.0}")),
                                    ],
                                )
                            }
                        }
                    });
                    ui.button("own", &t.mix_own)
                        .on_press(|m, _| m.mixer.own_split());
                })
                .wrap()
                .id("split");
                if let Some(p) = &mx.preview {
                    let lmw = if p.lumens > 0.0 && p.watts > 0.0 {
                        fill(
                            &t.mix_preview_lmw,
                            &[("{lmw}", format!("{:.1}", p.lumens / p.watts))],
                        )
                    } else {
                        String::new()
                    };
                    let (text, far) = match p.colour {
                        Some((cct, duv, x, y)) => (
                            fill(
                                &t.mix_preview,
                                &[
                                    ("{cct}", format!("{cct:.0}")),
                                    ("{duv}", format!("{duv:+.4}")),
                                    ("{x}", format!("{x:.4}")),
                                    ("{y}", format!("{y:.4}")),
                                    ("{lm}", format!("{:.2}", p.lumens)),
                                    ("{w}", format!("{:.4}", p.watts)),
                                ],
                            ),
                            duv.abs() > 0.006,
                        ),
                        None => (
                            fill(
                                &t.mix_no_common,
                                &[
                                    ("{lm}", format!("{:.2}", p.lumens)),
                                    ("{w}", format!("{:.4}", p.watts)),
                                ],
                            ),
                            false,
                        ),
                    };
                    ui.label(text + &lmw)
                        .id("preview")
                        .tone(if far { Tone::Warning } else { Tone::Normal })
                        .fact(
                            "cct",
                            p.colour.map_or_else(String::new, |c| format!("{:.0}", c.0)),
                        );
                    if far {
                        ui.hint(&t.mix_duv_far).id("duv_far");
                    }
                }
                ui.toggle("indexed", &t.mix_indexed, mx.indexed)
                    .on_change(|m, on, _| m.mixer.indexed = on);
                let name = mixer::mix_name(&mx.channels);
                let file = ui.resource("mix_file", mx.key(), |m, _| {
                    match mixer::build(&m.mixer.channels, &m.mixer.fractions, m.mixer.indexed) {
                        Ok((_, bytes)) => Resource::bytes("application/octet-stream", bytes),
                        Err(_) => Resource::bytes("application/octet-stream", Vec::new()),
                    }
                });
                ui.row(|ui| {
                    let (open_name, open_res) = (name.clone(), file.id.clone());
                    ui.button("open", &t.mix_open)
                        .primary()
                        .hook("tm25-mix-open")
                        .on_press(move |m, cx| {
                            if !m.reads_itself {
                                cx.intent_with(
                                    intent::OPEN_MIX,
                                    serde_json::json!({ "name": open_name, "resource": open_res }),
                                );
                                return;
                            }
                            let built = mixer::build(
                                &m.mixer.channels,
                                &m.mixer.fractions,
                                m.mixer.indexed,
                            );
                            if let Ok((_, bytes)) = built {
                                let size = bytes.len() as u64;
                                let reader: FileStream = Box::new(std::io::Cursor::new(bytes));
                                m.read(open_name.clone(), size, reader, cx);
                            }
                        });
                    let (save_name, save_res) = (name.clone(), file.id.clone());
                    ui.button("save", &t.mix_save).on_press(move |_, cx| {
                        cx.effect(Effect::SaveFile {
                            name: save_name.clone(),
                            mime: "application/octet-stream".into(),
                            resource: save_res.clone(),
                        })
                    });
                })
                .wrap()
                .id("actions");
            }
            if !mx.message.is_empty() {
                ui.notice("message", &mx.message).tone(Tone::Warning);
            }
        })
        .collapsible()
        .closed()
        .hook("tm25-mixer")
        .fact("channels", mx.channels.len());
    }
}

#[cfg(test)]
mod tests;
