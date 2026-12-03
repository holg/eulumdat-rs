//! The TM-25 ray viewer in the native apps (capability [`CAP_TM25`], what
//! tm25.eu shows on the web): the shell runs eulumdat-bevy's
//! `Tm25ViewerPlugin` in a view of its own and hosts this panel beside it:
//! the ray file, what it holds, how the rays are shown (the viewer's own
//! settings, [`Tm25View`]), and the files made of it (the far field as LDT /
//! IES / ATLA, the spectrum, LightTools ray subsets, the quality report);
//! the far field can become the app's luminaire.
//!
//! The host fills what only it knows (`file`, `info`, `loading`, `error`,
//! `exports`), follows [`Tm25Panel::settings`] after the panel's events (it
//! writes them into the viewer) and answers the intents ([`intent`]).

use serde::{Deserialize, Serialize};

use crate::ui::node::{Column, Row};
use crate::ui::{fill, Cx, Effect, Env, LinkPairs, Opt, Resource, Screen, Tone, Ui};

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
}

/// How the rays are coloured (the viewer's `ColorMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourBy {
    #[default]
    Gamma,
    Height,
    Flux,
    Spectrum,
}

impl ColourBy {
    const ALL: [ColourBy; 4] = [Self::Gamma, Self::Height, Self::Flux, Self::Spectrum];

    fn key(self) -> &'static str {
        match self {
            Self::Gamma => "gamma",
            Self::Height => "height",
            Self::Flux => "flux",
            Self::Spectrum => "spectrum",
        }
    }
}

/// The viewer's settings, field for field as eulumdat-bevy's `Tm25Settings`
/// (the host passes them over as JSON).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tm25View {
    pub display_count: usize,
    pub ray_length_mm: f32,
    pub show_rays: bool,
    pub show_points: bool,
    pub show_solid: bool,
    pub solid_scale_mm: f32,
    pub point_size_mm: f32,
    pub color_mode: ColourBy,
    pub seed: u64,
    pub reset_camera: u32,
    pub show_plane: bool,
    pub plane_z_mm: f32,
    pub plane_size_mm: f32,
    pub plane_cells: usize,
    pub show_camera_view: bool,
    pub camera_cone_deg: f32,
    pub luminance_pixel_mm: f32,
}

impl Default for Tm25View {
    fn default() -> Self {
        Self {
            display_count: 50_000,
            ray_length_mm: 3.0,
            show_rays: true,
            show_points: true,
            show_solid: false,
            solid_scale_mm: 8.0,
            point_size_mm: 0.01,
            color_mode: ColourBy::Gamma,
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
            changed = true;
        }
        if let Some(exports) = v.exports {
            self.exports = Tm25Exports::from_json(&exports);
            changed = true;
        }
        changed
    }
}

impl Screen for Tm25Panel {
    const ROUTE: &'static str = "tm25-panel";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.tm25;
        let words = crate::screens::welcome::Words::of(&env.lang);
        ui.screen().title(format!("✨ {}", words.get("a4_3")));
        ui.hint(words.get("a4_3s")).id("about");
        ui.row(|ui| {
            ui.button("open", &t.open)
                .primary()
                .hook("tm25-open")
                .on_press(|_, cx| cx.intent(intent::OPEN));
            ui.button("sample", &t.sample)
                .help(&t.sample_hint)
                .hook("tm25-sample")
                .on_press(|_, cx| cx.intent(intent::SAMPLE));
        })
        .wrap()
        .id("open_row");
        if let Some(progress) = self.loading {
            let p = ui.progress("loading", &t.loading);
            if let Some(f) = progress {
                p.fraction(f);
            }
        }
        if !self.error.is_empty() {
            ui.notice("error", fill(&t.error, &[("{error}", self.error.clone())]))
                .tone(Tone::Error);
        }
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
        ui.section("camera", &t.camera, |ui| {
            ui.toggle("on", &t.camera_on, s.show_camera_view)
                .on_change(|m, on, _| m.settings.show_camera_view = on);
            ui.slider("cone", &t.cone, f64::from(s.camera_cone_deg), 1.0..=30.0)
                .step(1.0)
                .enabled(s.show_camera_view)
                .on_change(|m, v, _| m.settings.camera_cone_deg = v as f32);
            ui.number("pixel", &t.pixel, f64::from(s.luminance_pixel_mm))
                .range(0.005..=1.0)
                .decimals(3)
                .enabled(s.show_camera_view)
                .on_change(|m, v, _| m.settings.luminance_pixel_mm = v as f32);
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
                if e.lighttools {
                    ui.button("save_ray", &t.save_ray).on_press(|_, cx| {
                        cx.intent_with(intent::SAVE, serde_json::json!({ "kind": "lighttools" }))
                    });
                }
                if e.lighttools_sampled {
                    ui.button("save_ray_sampled", &t.save_ray_sampled)
                        .on_press(|_, cx| {
                            cx.intent_with(
                                intent::SAVE,
                                serde_json::json!({ "kind": "lighttools_sampled" }),
                            )
                        });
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
            }
        })
        .hook("tm25-files");
    }

    fn derive(&mut self, _cx: &mut Cx<'_, Self>) {}
}

#[cfg(test)]
mod tests;
