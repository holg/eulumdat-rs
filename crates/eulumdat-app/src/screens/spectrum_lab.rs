//! Spectrum Lab: a luminaire with a spectrum traced photon by photon. The
//! spectrum is the luminaire's own (its document's, or a spectrum file
//! attached to it) or one of the presets; the trace gives the colour, night
//! vision (S/P), circadian (melanopic DER), mesopic road luminance and a
//! dark-sky report; both photometric observers are shown for the spectrum.
//!
//! The trace is [`crate::spectral::run_luminaire_trace`]; the luminaire is
//! the app's ([`crate::app::AppCtx`]).

use eulumdat::atla::SpectralDistribution;
use eulumdat_goniosim::SourceSpectrum;
use eulumdat_spectrum::observer::{self, NetReference, ObserverComparison};

use crate::app::Luminaire;
use crate::spectral::{
    format_photons, mel_hint, mesopic_hint, run_luminaire_trace, sp_hint, SpdPreset,
    SpectralResult, OBSERVER_DOI_URL, PRESETS,
};
use crate::ui::{fill, key_of, Cx, Effect, Env, LinkPairs, Opt, Screen, Tone, Ui};

/// What the screen asks of a host.
pub mod intent {
    /// A spectrum file was picked for the luminaire: the host attaches it
    /// its own way (it keeps it with the luminaire in a project).
    /// Argument: `{"token": "…", "name": "…"}`.
    pub const ATTACH_SPECTRUM: &str = "attach_spectrum";
    /// A chart (picture or PDF) to take a spectrum from: the host opens its
    /// digitizer (capability [`super::CAP_CHART_IMPORT`]). Argument as above.
    pub const IMPORT_CHART: &str = "import_chart";
}

/// The shell can turn a chart picture into a spectrum.
pub const CAP_CHART_IMPORT: &str = "chart_import";

/// Photons a trace can be asked for.
const PHOTONS: [(u64, &str); 4] = [
    (50_000, "50K"),
    (200_000, "200K"),
    (500_000, "500K"),
    (1_000_000, "1M"),
];
/// The preset shown first (a warm white LED where the vendor spectra are
/// built in; the one there is otherwise).
const FIRST_PRESET: usize = 2;
/// Spectrum files that can be attached.
const SPECTRUM_FILES: [&str; 4] = [".spd", ".csv", ".spdx", ".txt"];

/// What follows from the spectrum chosen.
#[derive(Clone)]
struct Computed {
    key: u64,
    observer: Option<ObserverComparison>,
}

/// The screen's state.
#[derive(Clone)]
pub struct SpectrumLab {
    /// The luminaire's own spectrum is the one traced, when it has one.
    pub own: bool,
    pub preset: SpdPreset,
    pub photons: u64,
    /// Photopic road luminance for the mesopic value (cd/m²).
    pub road: f64,
    pub result: Option<SpectralResult>,
    /// A page of a host with a title of its own.
    pub page: bool,
    /// The host attaches spectrum files itself ([`intent::ATTACH_SPECTRUM`]).
    pub host_attaches: bool,
    /// What could not be read, and the file attached last.
    pub error: String,
    pub attached: String,
    luminaire: Option<Luminaire>,
    /// The file the shell is reading: name, token.
    reading: Option<(String, String)>,
    computed: Option<Computed>,
}

impl Default for SpectrumLab {
    fn default() -> Self {
        Self {
            own: true,
            preset: SpdPreset::from_index(FIRST_PRESET),
            photons: 200_000,
            road: 1.0,
            result: None,
            page: false,
            host_attaches: false,
            error: String::new(),
            attached: String::new(),
            luminaire: None,
            reading: None,
            computed: None,
        }
    }
}

impl SpectrumLab {
    /// A page of a host (its own title above).
    pub fn page() -> Self {
        Self {
            page: true,
            ..Self::default()
        }
    }

    /// The state a link asks for: `spd=<preset>` shows that preset, also
    /// when the luminaire has a spectrum of its own.
    pub fn from_link(link: &LinkPairs) -> Self {
        let mut lab = Self::default();
        for (key, value) in link {
            if key == "spd" {
                if let Some(preset) = SpdPreset::from_slug(value) {
                    lab.preset = preset;
                    lab.own = false;
                }
            }
        }
        lab
    }

    /// The luminaire's own spectrum, when it has a usable one.
    pub fn own_spectrum(&self) -> Option<&SpectralDistribution> {
        self.luminaire
            .as_ref()?
            .doc
            .emitters
            .iter()
            .find_map(|e| e.spectral_distribution.as_ref())
            .filter(|s| s.wavelengths.len() >= 2 && s.wavelengths.len() == s.values.len())
    }

    /// The own spectrum is the one shown and traced.
    pub fn shows_own(&self) -> bool {
        self.own && self.own_spectrum().is_some()
    }

    /// The spectrum shown and traced.
    pub fn spectrum(&self) -> SourceSpectrum {
        match self.own_spectrum().filter(|_| self.own) {
            Some(own) => SourceSpectrum::from_eulumdat(own),
            None => self.preset.spectrum(),
        }
    }

    /// Both observers for the spectrum shown.
    pub fn observer(&self) -> Option<&ObserverComparison> {
        self.computed.as_ref()?.observer.as_ref()
    }

    /// The luminaire's name, as its spectrum is offered under.
    fn luminaire_name(&self) -> String {
        self.luminaire
            .as_ref()
            .map(|l| l.ldt.luminaire_name.trim().to_string())
            .filter(|name| !name.is_empty())
            .or_else(|| self.luminaire.as_ref().map(|l| l.name.clone()))
            .unwrap_or_else(|| "–".into())
    }

    /// A spectrum file for the luminaire was picked.
    fn take_spectrum(&mut self, name: &str, token: &str, cx: &mut Cx<'_, Self>) {
        self.error.clear();
        self.attached.clear();
        if self.host_attaches {
            cx.intent_with(
                intent::ATTACH_SPECTRUM,
                serde_json::json!({ "token": token, "name": name }),
            );
            // (the host's luminaire comes back with it: shown then)
            self.own = true;
        } else {
            self.reading = Some((name.to_string(), token.to_string()));
            cx.effect(Effect::ReadFile {
                token: token.to_string(),
            });
        }
    }
}

impl Screen for SpectrumLab {
    const ROUTE: &'static str = "spectrum-lab";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(link)
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        self.luminaire = cx.env.app.luminaire();
        // both observers, once per spectrum
        let key = match (self.shows_own(), &self.luminaire) {
            (true, Some(l)) => key_of(&("own", std::sync::Arc::as_ptr(&l.doc) as usize)),
            _ => key_of(&("preset", self.preset.index())),
        };
        if self.computed.as_ref().is_none_or(|c| c.key != key) {
            let spectrum = self.spectrum();
            self.computed = Some(Computed {
                key,
                observer: observer::compare(spectrum.spd(), NetReference::None, None),
            });
        }
    }

    fn link(&self) -> LinkPairs {
        if self.shows_own() {
            Vec::new()
        } else {
            vec![("spd".to_string(), self.preset.slug())]
        }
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
            self.error = format!("{file}: could not be read");
            return;
        }
        let text = crate::app::text_of(&bytes);
        match cx.env.app.attach_spectrum(&file, &text) {
            Ok(()) => {
                self.own = true;
                self.attached = file;
            }
            Err(why) => {
                let failed = &cx.env.locale.ui.spectrum_attach.failed;
                self.error = fill(failed, &[("{file}", file), ("{error}", why)]);
            }
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let sl = &t.spectrum_lab;
        let attach = &t.ui.spectrum_attach;
        if self.page {
            ui.heading(format!("🌈 {}", sl.title)).id("heading");
        } else {
            ui.screen().title(&sl.title);
        }
        ui.hint(&sl.intro).id("intro");

        // ---- the spectrum, and what the trace is asked for
        let tracing = ui.job("trace").is_some();
        ui.row(|ui| {
            let mut sources = Vec::new();
            if self.own_spectrum().is_some() {
                sources.push(Opt::new(
                    "own",
                    fill(&attach.lab_luminaire, &[("{name}", self.luminaire_name())]),
                ));
            }
            sources.extend(
                (0..PRESETS.len()).map(|i| Opt::new(SpdPreset(i).slug(), SpdPreset(i).label())),
            );
            let chosen = if self.shows_own() {
                "own".to_string()
            } else {
                self.preset.slug()
            };
            ui.choice("source", &sl.source_spectrum, &chosen, sources)
                .on_change(|m, key, _| {
                    if key == "own" {
                        m.own = true;
                    } else if let Some(preset) = SpdPreset::from_slug(key) {
                        m.preset = preset;
                        m.own = false;
                    }
                });
            let counts = PHOTONS
                .iter()
                .map(|(n, label)| Opt::new(n.to_string(), *label))
                .collect();
            ui.choice("photons", &sl.photons, &self.photons.to_string(), counts)
                .chips()
                .on_change(|m, key, _| {
                    if let Some((n, _)) = PHOTONS.iter().find(|(n, _)| n.to_string() == key) {
                        m.photons = *n;
                    }
                });
            ui.slider("road", &sl.road_luminance, self.road, 0.1..=3.0)
                .step(0.1)
                .on_change(|m, v, _| m.road = v);
            ui.button("trace", if tracing { &sl.tracing } else { &sl.trace })
                .primary()
                .enabled(!tracing)
                .on_press(|m, cx| {
                    let spectrum = m.spectrum();
                    let source = m
                        .luminaire
                        .as_ref()
                        .map(|l| (*l.ldt).clone())
                        .filter(|ldt| !ldt.intensities.is_empty());
                    let (photons, road) = (m.photons, m.road);
                    cx.spawn(
                        "trace",
                        move |job| {
                            job.progress(0.1, "trace");
                            run_luminaire_trace(&spectrum, &source, photons, road)
                        },
                        |m, result, _| m.result = Some(result),
                    );
                });
        })
        .wrap()
        .id("set");
        if tracing {
            ui.progress("tracing", &sl.tracing);
        }

        // ---- a spectrum of the luminaire's own: a file, a chart
        ui.row(|ui| {
            ui.file_pick("attach", &attach.lab_attach)
                .accept(&SPECTRUM_FILES)
                .enabled(self.luminaire.is_some())
                .on_file(|m, file, cx| m.take_spectrum(file.name, file.token, cx));
            if env.has(CAP_CHART_IMPORT) {
                ui.file_pick("chart", &t.ui.digitize.open_button)
                    .accept(&[".pdf", ".png", ".jpg", ".jpeg", ".webp", "image/*"])
                    .help(&t.ui.digitize.open_hint)
                    .on_file(|_, file, cx| {
                        cx.intent_with(
                            intent::IMPORT_CHART,
                            serde_json::json!({ "token": file.token, "name": file.name }),
                        );
                    });
            }
        })
        .wrap()
        .id("own");
        ui.hint(&attach.lab_hint).id("attach_hint");
        if !self.error.is_empty() {
            ui.notice("error", &self.error).tone(Tone::Error);
        }
        if !self.attached.is_empty() {
            ui.notice(
                "attached",
                fill(
                    &attach.attached_local,
                    &[
                        ("{file}", self.attached.clone()),
                        ("{luminaire}", self.luminaire_name()),
                    ],
                ),
            )
            .tone(Tone::Good);
        }

        // ---- both photometric observers for this spectrum
        if let Some(c) = self.observer() {
            let ob = &t.ui.observer;
            ui.section("observer", &ob.card_title, |ui| {
                ui.button("method", &ob.method).link().on_press(|_, cx| {
                    cx.effect(Effect::OpenUrl {
                        url: OBSERVER_DOI_URL.into(),
                    })
                });
                ui.grid(150.0, |ui| {
                    ui.value("ler", &ob.ler2, format!("{:.1} lm/W", c.ler))
                        .card();
                    ui.value("ler10", &ob.ler10, format!("{:.1} lm/W", c.ler10))
                        .card();
                    ui.value("delta", &ob.delta, format!("{:.2} %", c.gross))
                        .card();
                    ui.value("ratio", &ob.ratio, format!("{:.4}", c.ratio))
                        .card();
                })
                .id("numbers");
                ui.hint(fill(&ob.explain, &[("{d}", format!("{:.2}", c.gross))]))
                    .id("explain");
                ui.hint(&ob.calc_note).id("calc_note");
            })
            .hook("observer-card")
            .fact("delta", format!("{:.4}", c.gross))
            .fact("ler", format!("{:.3}", c.ler))
            .fact("ler10", format!("{:.3}", c.ler10));
        }

        // ---- what the trace gave
        match &self.result {
            None => {
                ui.notice("empty", &sl.empty_hint).tone(Tone::Muted);
            }
            Some(r) => {
                ui.grid(180.0, |ui| {
                    ui.value("cct", &sl.cct, format!("{:.0} K", r.cct_k))
                        .detail(format!("Duv {:+.4}", r.duv))
                        .card();
                    ui.value("sp", &sl.sp_ratio, format!("{:.2}", r.sp_ratio))
                        .detail(sp_hint(sl, r.sp_ratio))
                        .card();
                    ui.value(
                        "melanopic",
                        &sl.melanopic_der,
                        format!("{:.2}", r.melanopic_der),
                    )
                    .detail(mel_hint(sl, r.melanopic_der))
                    .card();
                    ui.value(
                        "mesopic",
                        &sl.mesopic_road,
                        format!("{:.2} cd/m²", r.mesopic_road),
                    )
                    .detail(mesopic_hint(sl, r.mesopic_road, self.road))
                    .card();
                })
                .id("result")
                .fact("cct", format!("{:.0}", r.cct_k))
                .fact("sp", format!("{:.3}", r.sp_ratio));
                // the light that goes up: how much, how blue
                let meets = r.meets_darksky;
                ui.section("dark_sky", &sl.dark_sky, |ui| {
                    ui.label(format!(
                        "{} {}",
                        if meets { "✅" } else { "⚠️" },
                        if meets { &sl.passes } else { &sl.fails }
                    ))
                    .id("verdict")
                    .tone(if meets { Tone::Good } else { Tone::Error });
                    ui.grid(150.0, |ui| {
                        ui.value("ulor", &sl.ulor, format!("{:.1}%", r.ulor)).card();
                        // (no light goes up: there is no colour to name)
                        ui.value(
                            "upward_cct",
                            &sl.upward_cct,
                            if r.upward_cct > 0.0 {
                                format!("{:.0} K", r.upward_cct)
                            } else {
                                "–".to_string()
                            },
                        )
                        .card();
                        ui.value("blue", &sl.blue_content, format!("{:.1}%", r.blue_pct))
                            .card();
                    })
                    .id("up");
                })
                .fact("meets", meets);
                ui.hint(fill(
                    &sl.stats,
                    &[
                        ("{photons}", format_photons(r.photons)),
                        ("{pct}", format!("{:.0}", r.detected_pct)),
                    ],
                ))
                .id("stats");
            }
        }
    }
}

#[cfg(test)]
mod tests;
