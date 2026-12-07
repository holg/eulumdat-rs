//! The luminaire's spectrum: its power distribution, what it is made of
//! (ultraviolet, visible, infrared; blue, green and red of the PAR range;
//! melanopic; far red), its colour quality (IES TM-30, CIE 13.3) and the
//! TM-30 values hue by hue.
//!
//! The spectrum is the luminaire's own (its document's, or a spectrum file
//! attached to it), else one made up from its colour temperature, else a
//! sample; colour quality needs a measured one. The numbers and pictures
//! are the core's (`eulumdat::atla`). A host may add views of its own to
//! the chooser ([`Spectral::host_views`]).

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::atla::spectral::{
    synthesize_spectrum, SpectralDiagram, SpectralMetrics, SpectralTheme,
};
use eulumdat::atla::tm30::Tm30Theme;
use eulumdat::atla::{
    ColourQuality, ColourQualityLabels, LuminaireOpticalData, SpectralDistribution, SpectralUnits,
};
use eulumdat_i18n::UiColourQuality;

use super::attach::{SpectrumAttach, CAP_CHART_IMPORT, CHART_FILES, SPECTRUM_FILES};
use crate::app::Luminaire;
use crate::ui::{
    fill, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui,
};

/// What the screen asks of a host (see [`super::attach`]).
pub mod intent {
    pub use super::super::attach::{ATTACH_SPECTRUM, IMPORT_CHART};
}

/// A view of the spectrum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Spd,
    Metrics,
    ColourQuality,
    Hue,
}

impl View {
    pub const ALL: [View; 4] = [View::Spd, View::Metrics, View::ColourQuality, View::Hue];

    /// Its name in links (`spectralview=`).
    pub fn id(self) -> &'static str {
        match self {
            View::Spd => "spd",
            View::Metrics => "metrics",
            View::ColourQuality => "colour-quality",
            View::Hue => "tm30-hue",
        }
    }

    pub fn from_id(id: &str) -> Option<View> {
        match id {
            "spd" => Some(View::Spd),
            "metrics" => Some(View::Metrics),
            "colour-quality" | "color-quality" | "tm30" | "cvg" => Some(View::ColourQuality),
            "tm30-hue" | "hue" => Some(View::Hue),
            _ => None,
        }
    }

    /// It needs a measured spectrum.
    fn measured_only(self) -> bool {
        matches!(self, View::ColourQuality | View::Hue)
    }
}

/// What is shown: one of the screen's views, or one a host added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    View(View),
    Host(String),
}

/// Where the spectrum comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origin {
    /// The luminaire's own.
    Measured,
    /// Made up from its colour temperature (and Ra).
    Synthesized { cct: f64, cri: Option<f64> },
    /// A sample: the luminaire says nothing about its colour.
    Sample,
}

/// A warm white LED as a sample: a blue peak and a broad phosphor hump.
pub fn sample_led_spectrum() -> SpectralDistribution {
    let wavelengths: Vec<f64> = (380..=780).step_by(5).map(f64::from).collect();
    let values = wavelengths
        .iter()
        .map(|&wl| {
            let blue = (-((wl - 450.0) / 20.0).powi(2)).exp() * 0.7;
            let phosphor = if wl > 480.0 {
                (-((wl - 580.0) / 80.0).powi(2)).exp()
            } else {
                0.0
            };
            blue + phosphor
        })
        .collect();
    SpectralDistribution {
        wavelengths,
        values,
        units: SpectralUnits::Relative,
        start_wavelength: None,
        wavelength_interval: None,
    }
}

/// The spectrum the tools look at for a document, and where it is from.
pub fn spectrum_of(doc: &LuminaireOpticalData) -> (SpectralDistribution, Origin) {
    if let Some(own) = doc
        .emitters
        .iter()
        .find_map(|e| e.spectral_distribution.as_ref())
    {
        return (own.clone(), Origin::Measured);
    }
    let colour = doc.emitters.iter().find_map(|e| {
        e.cct
            .map(|cct| (cct, e.color_rendering.as_ref().and_then(|c| c.ra)))
    });
    match colour {
        Some((cct, cri)) => (
            synthesize_spectrum(cct, cri),
            Origin::Synthesized { cct, cri },
        ),
        None => (sample_led_spectrum(), Origin::Sample),
    }
}

/// A grow light, by what its header says.
fn horticultural(doc: &LuminaireOpticalData) -> bool {
    let text = [
        &doc.header.description,
        &doc.header.luminaire_type,
        &doc.header.comments,
    ]
    .iter()
    .filter_map(|t| t.as_deref())
    .collect::<Vec<_>>()
    .join(" ")
    .to_lowercase();
    [
        "grow",
        "horticultural",
        "par",
        "plant",
        "greenhouse",
        "cultivation",
    ]
    .iter()
    .any(|word| text.contains(word))
}

/// The card's texts in the user's language.
fn card_labels(l: &UiColourQuality, subtitle: String) -> ColourQualityLabels {
    let mut labels = ColourQualityLabels {
        title: l.title.clone(),
        subtitle,
        cvg_title: l.cvg_title.clone(),
        cvg_text: l.cvg_text.clone(),
        cvg_note: l.cvg_note.clone(),
        duv_title: l.duv_title.clone(),
        magenta: l.magenta.clone(),
        green: l.green.clone(),
        black_body_line: l.black_body_line.clone(),
        measured: l.measured.clone(),
        cct: l.cct.clone(),
        duv: l.duv.clone(),
        rf_rg: l.rf_rg.clone(),
        ra: l.ra.clone(),
        r9: l.r9.clone(),
        re: l.re.clone(),
        cri_limit: l.cri_limit.clone(),
        method: l.method.clone(),
        ..Default::default()
    };
    if l.hues.len() == labels.hues.len() {
        for (to, from) in labels.hues.iter_mut().zip(&l.hues) {
            to.clone_from(from);
        }
    }
    labels
}

/// How a fidelity value (0–100) is meant.
fn fidelity_tone(rf: f64) -> Tone {
    if rf >= 80.0 {
        Tone::Good
    } else if rf >= 60.0 {
        Tone::Warning
    } else {
        Tone::Error
    }
}

/// Shares as bars (label, percent, colour): a picture `W` wide.
fn bars_svg(rows: &[(String, f64, &str)]) -> (String, f64) {
    const W: f64 = 420.0;
    const ROW: f64 = 24.0;
    let height = rows.len() as f64 * ROW + 6.0;
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {height}" width="{W}" height="{height}" font-family="sans-serif" font-size="12">"#
    );
    for (i, (label, percent, colour)) in rows.iter().enumerate() {
        let y = 4.0 + i as f64 * ROW;
        let width = (percent.clamp(0.0, 100.0) / 100.0) * 220.0;
        let label = label
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        out.push_str(&format!(
            r##"<text x="0" y="{:.1}" fill="currentColor">{label}</text><rect x="120" y="{:.1}" width="220" height="12" rx="3" fill="currentColor" fill-opacity="0.12"/><rect x="120" y="{:.1}" width="{width:.1}" height="12" rx="3" fill="{colour}"/><text x="{W}" y="{:.1}" text-anchor="end" fill="currentColor">{percent:.1}%</text>"##,
            y + 12.0,
            y + 2.0,
            y + 2.0,
            y + 12.0,
        ));
    }
    out.push_str("</svg>");
    (out, height)
}

/// What follows from the luminaire's document.
#[derive(Clone)]
struct Computed {
    /// The document (by its place) and the look it was made for.
    of: usize,
    look: u64,
    origin: Origin,
    spectrum: Arc<SpectralDistribution>,
    horticultural: bool,
    metrics: SpectralMetrics,
    /// Melanopic daylight efficacy ratio (CIE S 026).
    der: Option<f64>,
    /// TM-30 and CRI (a measured spectrum only).
    quality: Option<ColourQuality>,
    /// The colour-quality card and its height (1000 wide).
    card: Option<(Arc<String>, f64)>,
}

/// The screen's state.
#[derive(Clone)]
pub struct Spectral {
    pub shown: Shown,
    /// Views of a host, offered after the metrics: id, title. Choosing one
    /// shows nothing here: the host shows its own beside the screen.
    pub host_views: Vec<(String, String)>,
    /// A page of a host with a title of its own.
    pub page: bool,
    /// A spectrum file for the luminaire, on its way.
    pub attach: SpectrumAttach,
    luminaire: Option<Luminaire>,
    computed: Option<Computed>,
}

impl Default for Spectral {
    fn default() -> Self {
        Self {
            shown: Shown::View(View::Spd),
            host_views: Vec::new(),
            page: false,
            attach: SpectrumAttach::default(),
            luminaire: None,
            computed: None,
        }
    }
}

impl Spectral {
    /// A page of a host (its own title above).
    pub fn page() -> Self {
        Self {
            page: true,
            ..Self::default()
        }
    }

    /// The state a link asks for (`spectralview=colour-quality`).
    pub fn from_link(link: &LinkPairs) -> Self {
        let mut s = Self::default();
        for (key, value) in link {
            if key == "spectralview" {
                s.show(value);
            }
        }
        s
    }

    /// Show a view by its id (one of the screen's, or a host's: it is
    /// taken when the host offers it).
    pub fn show(&mut self, id: &str) {
        self.shown = match View::from_id(id) {
            Some(view) => Shown::View(view),
            None => Shown::Host(id.to_string()),
        };
    }

    /// The host's view shown, if one is.
    pub fn host_view(&self) -> Option<&str> {
        match &self.shown {
            Shown::Host(id) if self.host_views.iter().any(|(v, _)| v == id) => Some(id),
            _ => None,
        }
    }

    /// The spectrum looked at and where it is from.
    pub fn spectrum(&self) -> Option<(&Arc<SpectralDistribution>, Origin)> {
        self.computed.as_ref().map(|c| (&c.spectrum, c.origin))
    }

    pub fn metrics(&self) -> Option<&SpectralMetrics> {
        self.computed.as_ref().map(|c| &c.metrics)
    }

    pub fn quality(&self) -> Option<&ColourQuality> {
        self.computed.as_ref()?.quality.as_ref()
    }

    /// The luminaire's name as its document gives it.
    pub fn luminaire_name(&self) -> String {
        self.luminaire
            .as_ref()
            .and_then(|l| {
                l.doc
                    .header
                    .description
                    .clone()
                    .or_else(|| l.doc.header.catalog_number.clone())
            })
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "–".to_string())
    }

    /// The view shown, held to what the spectrum allows.
    fn view_shown(&self) -> Option<View> {
        match &self.shown {
            Shown::View(view) => {
                let measured = self
                    .computed
                    .as_ref()
                    .is_some_and(|c| c.origin == Origin::Measured);
                Some(if view.measured_only() && !measured {
                    View::Spd
                } else {
                    *view
                })
            }
            Shown::Host(_) if self.host_view().is_none() => Some(View::Spd),
            Shown::Host(_) => None,
        }
    }

    fn compute(&mut self, env: &Env) {
        let Some(luminaire) = &self.luminaire else {
            self.computed = None;
            return;
        };
        let of = Arc::as_ptr(&luminaire.doc) as usize;
        let look = key_of(&(env.dark, &env.lang));
        let fresh = self.computed.as_ref().is_none_or(|c| c.of != of);
        if fresh {
            let doc = &luminaire.doc;
            let (spectrum, origin) = spectrum_of(doc);
            let usable = spectrum.wavelengths.len() >= 2
                && spectrum.wavelengths.len() == spectrum.values.len();
            let der = usable
                .then(|| {
                    eulumdat_spectrum::melanopic_der(&eulumdat_spectrum::spd::Spd::new(
                        &spectrum.wavelengths,
                        &spectrum.values,
                    ))
                })
                .filter(|der| der.is_finite() && *der > 0.0);
            self.computed = Some(Computed {
                of,
                look: 0,
                origin,
                horticultural: horticultural(doc),
                metrics: SpectralMetrics::from_spd(&spectrum),
                der,
                quality: (origin == Origin::Measured)
                    .then(|| ColourQuality::from_spd(&spectrum))
                    .flatten(),
                card: None,
                spectrum: Arc::new(spectrum),
            });
        }
        // the card wears the language and the appearance
        let subtitle = {
            let name = self.luminaire_name();
            if name == "–" {
                String::new()
            } else {
                name
            }
        };
        if let Some(c) = &mut self.computed {
            if c.look != look {
                c.look = look;
                let theme = if env.dark {
                    Tm30Theme::dark()
                } else {
                    Tm30Theme::light()
                };
                let labels = card_labels(&env.locale.ui.colour_quality, subtitle);
                c.card = c.quality.as_ref().map(|q| {
                    let svg = q.card_svg(&labels, &theme);
                    // (its height is written into it: `viewBox="0 0 1000 H"`)
                    let height = svg
                        .split_once("viewBox=\"0 0 1000 ")
                        .and_then(|(_, rest)| rest.split_once('"'))
                        .and_then(|(h, _)| h.parse::<f64>().ok())
                        .unwrap_or(700.0);
                    (Arc::new(svg), height)
                });
            }
        }
    }

    /// The spectrum's picture.
    fn spd_svg(&self, dark: bool) -> String {
        let Some(c) = &self.computed else {
            return String::new();
        };
        let theme = match (dark, c.horticultural) {
            (true, true) => SpectralTheme::dark_par(),
            (true, false) => SpectralTheme::dark(),
            (false, true) => SpectralTheme::light_par(),
            (false, false) => SpectralTheme::light(),
        };
        SpectralDiagram::from_spectral(&c.spectrum).to_svg(700.0, 400.0, &theme)
    }

    /// What a host's menu saves for the view shown: the picture on white
    /// and its file name.
    pub fn shown_file(&self) -> Option<&'static str> {
        match self.view_shown()? {
            View::Spd | View::Metrics => Some("spectral_diagram.svg"),
            View::ColourQuality => Some("colour_quality.svg"),
            View::Hue => Some("tm30_hue.svg"),
        }
    }
}

impl Screen for Spectral {
    const ROUTE: &'static str = "spectral";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(link)
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        self.luminaire = cx.env.app.luminaire();
        self.compute(cx.env);
    }

    fn link(&self) -> LinkPairs {
        let id = match (&self.shown, self.view_shown()) {
            (_, Some(view)) => view.id().to_string(),
            (Shown::Host(id), None) => id.clone(),
            _ => View::Spd.id().to_string(),
        };
        vec![("spectralview".to_string(), id)]
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        self.attach.bytes(name, &bytes, cx);
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let sp = &t.ui.spectral;
        if self.page {
            ui.heading(&t.ui.diagram.title_spectral).id("heading");
        } else {
            ui.screen().title(&t.ui.diagram.title_spectral);
        }
        let Some(c) = &self.computed else {
            ui.notice("empty", &t.goniosim.select_luminaire);
            return;
        };
        let measured = c.origin == Origin::Measured;
        let m = &c.metrics;

        // ---- the views, and what the spectrum is at a glance
        ui.row(|ui| {
            let mut views = vec![
                Opt::new(View::Spd.id(), &t.ui.subtabs.spd),
                Opt::new(View::Metrics.id(), &t.ui.subtabs.metrics),
            ];
            views.extend(
                self.host_views
                    .iter()
                    .map(|(id, title)| Opt::new(id, title)),
            );
            if measured {
                views.push(Opt::new(
                    View::ColourQuality.id(),
                    &t.ui.colour_quality.subtab,
                ));
                views.push(Opt::new(View::Hue.id(), &t.ui.subtabs.tm30_hue));
            }
            let chosen = match (self.view_shown(), &self.shown) {
                (Some(view), _) => view.id().to_string(),
                (None, Shown::Host(id)) => id.clone(),
                _ => View::Spd.id().to_string(),
            };
            ui.choice("view", "", &chosen, views)
                .chips()
                .on_change(|m, key, _| m.show(key));
            let b = &t.ui.spectral_badges;
            if m.thermal_warning {
                ui.label(&b.ir)
                    .id("badge_ir")
                    .tone(Tone::Error)
                    .help(&b.ir_high_title);
            } else if m.has_ir {
                ui.label(&b.ir).id("badge_ir").help(&b.ir_title);
            }
            if m.uv_warning {
                ui.label(&b.uv)
                    .id("badge_uv")
                    .tone(Tone::Error)
                    .help(&b.uv_high_title);
            } else if m.has_uv {
                ui.label(&b.uv).id("badge_uv").help(&b.uv_title);
            }
            if c.horticultural {
                ui.label("PAR").id("badge_par").tone(Tone::Good);
            }
            match c.origin {
                Origin::Measured => ui.label(&sp.direct_spd).id("origin").tone(Tone::Accent),
                Origin::Synthesized { cct, cri } => ui
                    .label(format!(
                        "{cct:.0}K{}",
                        cri.map_or(String::new(), |c| format!(" CRI{c:.0}"))
                    ))
                    .id("origin")
                    .tone(Tone::Warning),
                Origin::Sample => ui.label(&sp.sample).id("origin").tone(Tone::Muted),
            }
            .fact(
                "origin",
                match c.origin {
                    Origin::Measured => "measured",
                    Origin::Synthesized { .. } => "synthesized",
                    Origin::Sample => "sample",
                },
            );
        })
        .wrap()
        .id("bar");

        let look = key_of(&(c.of, env.dark));
        match self.view_shown() {
            // a host's view: it is shown beside the screen
            None => {}
            Some(View::Spd) => {
                ui.svg("spd", (700.0, 400.0), look, |m, env| {
                    Resource::svg(m.spd_svg(env.dark))
                })
                .wheel_zoom()
                .height(480.0)
                .alt(&t.ui.diagram.title_spectral);
                ui.resource("file", key_of(&c.of), |m, _| {
                    Resource::svg(m.spd_svg(false))
                });
                // colour quality in a line (a measured spectrum)
                if let Some(q) = &c.quality {
                    ui.grid(110.0, |ui| {
                        ui.value("rf", &sp.hue_table.rf, format!("{:.0}", q.tm30.rf))
                            .card()
                            .tone(fidelity_tone(q.tm30.rf));
                        ui.value("rg", &t.ui.spectral_badges.rg, format!("{:.0}", q.tm30.rg))
                            .card()
                            .tone(if (q.tm30.rg - 100.0).abs() <= 10.0 {
                                Tone::Good
                            } else {
                                Tone::Warning
                            });
                        ui.value(
                            "cct",
                            &t.luminaire.photometric.cct,
                            format!("{:.0} K", q.tm30.cct),
                        )
                        .card();
                        ui.value(
                            "duv",
                            &t.ui.spectral_badges.duv,
                            format!("{:+.4}", q.tm30.duv),
                        )
                        .card();
                        if let Some(cri) = &q.cri {
                            ui.value("ra", &t.ui.colour_quality.ra, format!("{:.0}", cri.ra))
                                .card();
                            ui.value("r9", &t.ui.colour_quality.r9, format!("{:.0}", cri.r9()))
                                .card();
                        }
                    })
                    .id("summary")
                    .fact("rf", format!("{:.1}", q.tm30.rf))
                    .fact("cct", format!("{:.0}", q.tm30.cct));
                }
                // an LDT or IES carries no spectrum: the maker's separate file
                if !measured {
                    let attach = &t.ui.spectrum_attach;
                    ui.row(|ui| {
                        ui.file_pick("attach", &attach.spectral_attach)
                            .accept(&SPECTRUM_FILES)
                            .on_file(|m, file, cx| {
                                m.attach.take(file.name, file.token, cx);
                            });
                        if env.has(CAP_CHART_IMPORT) {
                            ui.file_pick("chart", &t.ui.digitize.open_button)
                                .accept(&CHART_FILES)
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
                }
                self.attach.notices(ui, &self.luminaire_name());
                if c.origin == Origin::Sample {
                    ui.hint(&sp.load_hint).id("sample_hint");
                }
            }
            Some(View::Metrics) => {
                ui.resource("file", key_of(&c.of), |m, _| {
                    Resource::svg(m.spd_svg(false))
                });
                ui.grid(300.0, |ui| {
                    ui.value(
                        "range",
                        &sp.wavelength_range,
                        format!("{:.0} - {:.0} nm", m.wavelength_min, m.wavelength_max),
                    )
                    .detail(format!("{}: {:.0} nm", sp.peak, m.peak_wavelength))
                    .card();
                    // melanopic: what the spectrum does at the eye
                    if let Some(der) = c.der {
                        let l = &t.ui.light_scene;
                        let mut lines = vec![
                            fill(&l.mel_card_der, &[("{der}", format!("{der:.2}"))]),
                            fill(
                                &l.mel_card_edi,
                                &[
                                    ("{lux}", "500".into()),
                                    ("{edi}", format!("{:.0}", 500.0 * der)),
                                ],
                            ),
                            fill(
                                &l.mel_card_need,
                                &[("{lux}", format!("{:.0}", 250.0 / der))],
                            ),
                        ];
                        if !measured {
                            lines.push(l.mel_card_estimate.clone());
                        }
                        ui.value("melanopic", &l.mel_title, format!("DER {der:.2}"))
                            .detail(lines.join("\n"))
                            .card()
                            .fact("der", format!("{der:.3}"));
                    }
                })
                .id("cards");
                let region = &t.spectral.region;
                ui.section("energy", &sp.energy_distribution, |ui| {
                    let mut rows = Vec::new();
                    if m.has_uv {
                        rows.push(("UV-A".to_string(), m.uv_a_percent, "#a855f7"));
                    }
                    rows.push((region.visible.clone(), m.visible_percent, "#22c55e"));
                    if m.has_ir {
                        rows.push((region.near_ir.clone(), m.nir_percent, "#ef4444"));
                    }
                    let (svg, height) = bars_svg(&rows);
                    ui.svg("bars", (420.0, height), key_of(&c.of), move |_, _| {
                        Resource::svg(svg.clone())
                    })
                    .height(height as f32 * 1.4);
                });
                ui.section("par", &sp.par_distribution, |ui| {
                    let rows = [
                        (region.blue.clone(), m.blue_par_percent, "#3b82f6"),
                        (region.green.clone(), m.green_par_percent, "#22c55e"),
                        (region.red.clone(), m.red_par_percent, "#ef4444"),
                    ];
                    let (svg, height) = bars_svg(&rows);
                    ui.svg("bars", (420.0, height), key_of(&c.of), move |_, _| {
                        Resource::svg(svg.clone())
                    })
                    .height(height as f32 * 1.4);
                    ui.hint(format!("{}: {:.1}%", sp.par_total, m.par_percent))
                        .id("total");
                })
                .fact("par", format!("{:.1}", m.par_percent));
                ui.section("plants", &sp.hort_metrics, |ui| {
                    ui.grid(160.0, |ui| {
                        ui.value("far_red", &sp.far_red, format!("{:.1}%", m.far_red_percent))
                            .card();
                        if let Some(ratio) = m.r_fr_ratio {
                            // (sunlight is about 1.1 to 1.2)
                            ui.value("r_fr", "R:FR", format!("{ratio:.2}")).card().tone(
                                if (0.8..=1.5).contains(&ratio) {
                                    Tone::Good
                                } else {
                                    Tone::Warning
                                },
                            );
                        }
                    })
                    .id("values");
                    ui.hint(&sp.r_fr_hint).id("hint");
                });
                if m.thermal_warning {
                    ui.notice("thermal", format!("🔥 {}", sp.thermal_warning))
                        .title(&sp.warnings)
                        .tone(Tone::Warning);
                }
                if m.uv_warning {
                    ui.notice("uv", format!("⚠️ {}", sp.uv_warning))
                        .title(&sp.warnings)
                        .tone(Tone::Warning);
                }
            }
            Some(View::ColourQuality) => {
                let (Some(q), Some((_, height))) = (&c.quality, &c.card) else {
                    return;
                };
                ui.svg(
                    "card",
                    (1000.0, *height),
                    key_of(&(c.of, c.look)),
                    |m, _| {
                        let card = m.computed.as_ref().and_then(|c| c.card.as_ref());
                        Resource::svg(card.map(|(svg, _)| (**svg).clone()).unwrap_or_default())
                    },
                )
                .wheel_zoom()
                .height(720.0)
                .alt(&t.ui.colour_quality.title)
                .fact("rf", format!("{:.1}", q.tm30.rf))
                .fact("rg", format!("{:.1}", q.tm30.rg));
                // (the card as a file: the light one, whatever the screen wears)
                ui.resource("file", key_of(&(c.of, &env.lang)), |m, env| {
                    let Some(q) = m.quality() else {
                        return Resource::svg(String::new());
                    };
                    let name = m.luminaire_name();
                    let labels = card_labels(
                        &env.locale.ui.colour_quality,
                        if name == "–" { String::new() } else { name },
                    );
                    Resource::svg(q.card_svg(&labels, &Tm30Theme::light()))
                });
                if let Some(cri) = &q.cri {
                    ui.section("ri", &t.ui.colour_quality.ri_title, |ui| {
                        ui.table(
                            "values",
                            (1..=15)
                                .map(|i| Column::new(format!("r{i}"), format!("R{i}")).end())
                                .collect(),
                            vec![Row::new(
                                "ri",
                                cri.ri.iter().map(|r| format!("{r:.0}")).collect(),
                            )],
                        );
                    })
                    .fact("ra", format!("{:.1}", cri.ra));
                }
                ui.button("save", &t.ui.colour_quality.download)
                    .on_press(|_, cx| {
                        cx.effect(Effect::SaveFile {
                            name: "colour_quality.svg".into(),
                            mime: "image/svg+xml".into(),
                            resource: "file".into(),
                        })
                    });
            }
            Some(View::Hue) => {
                let Some(q) = &c.quality else {
                    return;
                };
                let tm30 = &q.tm30;
                ui.svg("hue", (700.0, 300.0), look, |m, env| {
                    let theme = if env.dark {
                        Tm30Theme::dark()
                    } else {
                        Tm30Theme::light()
                    };
                    Resource::svg(
                        m.quality()
                            .map(|q| q.tm30.rf_hue_svg(700.0, 300.0, &theme))
                            .unwrap_or_default(),
                    )
                })
                .wheel_zoom()
                .height(380.0);
                ui.resource("file", key_of(&c.of), |m, _| {
                    Resource::svg(
                        m.quality()
                            .map(|q| q.tm30.rf_hue_svg(700.0, 300.0, &Tm30Theme::light()))
                            .unwrap_or_default(),
                    )
                });
                let h = &sp.hue_table;
                ui.table(
                    "bins",
                    vec![
                        Column::new("hue", &h.hue),
                        Column::new("rf", &h.rf).end(),
                        Column::new("rcs", &h.rcs).end(),
                        Column::new("rhs", &h.rhs).end(),
                    ],
                    (0..16)
                        .map(|i| {
                            Row::new(
                                format!("h{}", i + 1),
                                vec![
                                    format!("h{}", i + 1),
                                    format!("{:.0}", tm30.rf_hue[i]),
                                    format!("{:+.1}%", tm30.rcs_hue[i]),
                                    format!("{:+.3}", tm30.rhs_hue[i]),
                                ],
                            )
                            .tone(
                                match fidelity_tone(tm30.rf_hue[i]) {
                                    Tone::Good => Tone::Normal,
                                    tone => tone,
                                },
                            )
                        })
                        .collect(),
                );
                let legend = &sp.hue_legend;
                ui.hint(format!("{}: {}", h.rf, legend.rf)).id("legend_rf");
                ui.hint(format!("{}: {}", h.rcs, legend.rcs))
                    .id("legend_rcs");
                ui.hint(format!("{}: {}", h.rhs, legend.rhs))
                    .id("legend_rhs");
            }
        }
    }
}

#[cfg(test)]
mod tests;
