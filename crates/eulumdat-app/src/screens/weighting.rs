//! Spectral weighting of one source: the luminaire's spectrum weighted with
//! a curve (a built-in one such as the absorption of protoporphyrin IX or
//! the melanopic action spectrum, a saved one, or any curve the user
//! enters), as dose per lux relative to the curve's reference (CIE
//! illuminant A or D65), with the shares below 450, 450–550 and above
//! 550 nm.
//!
//! The arithmetic is `eulumdat_spectrum::weighting`, the wording and the
//! chart [`crate::weighting`]. Curves are read by the one parser of the
//! core; a loaded file only fills the editor. Saved curves and the
//! editor's text are values the app keeps on this device (`weighting_curves`,
//! `weighting_draft`) and are sent nowhere.
//!
//! Its second view, "Compare sources" ([`compare`]), puts up to six
//! sources side by side with one curve.

pub mod compare;

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat::atla::SpectralDistribution;
use eulumdat_spectrum::observer::Observer;
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{
    builtin_curve, builtin_curves, extra_metrics_with, weighted_dose_with, CurveError, ExtraMetric,
    PresetGroup, WeightedDose, WeightingCurve, MIN_POINTS, MIN_RANGE_NM,
};

use super::spectral::{spectrum_of, Origin};
use crate::ui::node::{DiagLevel, Diagnostic};
use crate::ui::{
    fill, key_of, Column, Cx, Effect, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui,
};
pub use compare::Compare;

use crate::weighting::{
    chart_svg, error_text, group_label, headline, info_line, metric_label, metric_value, num,
    one_source_report, preset_name, preset_note, report_locale, zero_note, SavedCurve,
    SpectrumOrigin, COLOUR_LONG, COLOUR_MID, COLOUR_SHORT,
};

/// The values the app keeps for this tool.
pub const SAVED_KEY: &str = "weighting_curves";
pub const DRAFT_KEY: &str = "weighting_draft";

/// Where the curve in work comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// A built-in curve, by its id.
    Builtin(String),
    /// A curve the user saved, by its name.
    Saved(String),
    /// What stands in the editor.
    Editor,
}

impl Choice {
    /// Its key in the selector (`builtin:ppix`, `saved:mine`, `editor`).
    pub fn key(&self) -> String {
        match self {
            Choice::Builtin(id) => format!("builtin:{id}"),
            Choice::Saved(name) => format!("saved:{name}"),
            Choice::Editor => "editor".to_string(),
        }
    }

    pub fn from_key(key: &str) -> Choice {
        if let Some(id) = key.strip_prefix("builtin:") {
            Choice::Builtin(id.to_string())
        } else if let Some(name) = key.strip_prefix("saved:") {
            Choice::Saved(name.to_string())
        } else {
            Choice::Editor
        }
    }
}

/// What the editor's buttons last did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    None,
    Saved,
    Copied,
}

/// What follows from the curve and the spectrum.
#[derive(Clone, Default)]
struct Computed {
    /// The curve's text, name and choice it was read for.
    curve_key: u64,
    errors: Vec<CurveError>,
    /// The last curve that could be read: results stay while one is typed.
    curve: Option<Arc<WeightingCurve>>,
    /// The spectrum, the observer and the curve the result is for.
    result_key: u64,
    spd: Option<Arc<Spd>>,
    dose: Option<WeightedDose>,
    extras: Vec<ExtraMetric>,
}

/// The screen's state.
#[derive(Clone)]
pub struct Weighting {
    /// A page of a host with a title of its own.
    pub page: bool,
    pub choice: Choice,
    /// The editor's text and the name a curve is saved under.
    pub text: String,
    pub name: String,
    pub saved: Vec<SavedCurve>,
    pub status: Status,
    pub report_busy: bool,
    pub report_failed: bool,
    /// "Compare sources" is the view shown ([`Self::cmp`]).
    pub compare: bool,
    pub cmp: Compare,
    /// The reports the shell is making, in the order asked for (`true`: the
    /// comparison's).
    reports: Vec<bool>,
    /// A host brings the spectrum ([`Self::show`]); else it is the app's
    /// luminaire's.
    pub hosted: bool,
    spectrum: Option<(Arc<SpectralDistribution>, SpectrumOrigin)>,
    spectrum_name: String,
    /// Counts the spectra shown (a key of results and pictures).
    shown: u64,
    observer: Observer,
    /// A curve file the shell is reading: name, token.
    reading: Option<(String, String)>,
    computed: Computed,
}

impl Default for Weighting {
    fn default() -> Self {
        Self {
            page: false,
            choice: Choice::Builtin("ppix".into()),
            text: String::new(),
            name: String::new(),
            saved: Vec::new(),
            status: Status::None,
            report_busy: false,
            report_failed: false,
            compare: false,
            cmp: Compare::default(),
            reports: Vec::new(),
            hosted: false,
            spectrum: None,
            spectrum_name: String::new(),
            shown: 0,
            observer: Observer::V2,
            reading: None,
            computed: Computed::default(),
        }
    }
}

impl Weighting {
    /// A page of a host (its own title above), in the state of a link and
    /// of what the app kept.
    pub fn page(env: &Env, link: &LinkPairs) -> Self {
        Self {
            page: true,
            ..Self::from_link(env, link)
        }
    }

    /// The state a link asks for (`weighting=<preset>`; `wcmp=1` with the
    /// comparison's own keys), else the editor's text kept from the last
    /// time, else protoporphyrin IX.
    pub fn from_link(env: &Env, link: &LinkPairs) -> Self {
        let mut w = Self {
            saved: env
                .stored(SAVED_KEY)
                .and_then(|json| serde_json::from_str(json).ok())
                .unwrap_or_default(),
            cmp: Compare::from_link(link),
            ..Self::default()
        };
        let linked = link
            .iter()
            .find(|(key, _)| key == "weighting")
            .and_then(|(_, id)| builtin_curve(id));
        w.compare = link
            .iter()
            .any(|(key, value)| key == "wcmp" && value == "1");
        match (linked, env.stored(DRAFT_KEY)) {
            (Some(curve), _) => w.fill_from(&curve),
            (None, Some(draft)) => {
                w.choice = Choice::Editor;
                w.text = draft.to_string();
            }
            (None, None) => match builtin_curve("ppix") {
                Some(curve) => w.fill_from(&curve),
                None => {
                    w.choice = Choice::Editor;
                    w.text = env.locale.ui.weighting.editor_example.clone();
                }
            },
        }
        w
    }

    /// A model a host kept (the view was left and is shown again): what it
    /// showed stays, what only lasts while a screen is open (a report being
    /// made, a file being read, an open dialog) is forgotten; the curves
    /// saved meanwhile are the app's.
    pub fn resumed(mut self, env: &Env) -> Self {
        self.reading = None;
        self.reports.clear();
        self.report_busy = false;
        self.report_failed = false;
        self.status = Status::None;
        if let Some(saved) = env
            .stored(SAVED_KEY)
            .and_then(|json| serde_json::from_str(json).ok())
        {
            self.saved = saved;
        }
        self.cmp.resume();
        self
    }

    /// A built-in curve fills the editor and is the one in work.
    fn fill_from(&mut self, curve: &WeightingCurve) {
        self.choice = Choice::Builtin(curve.id().unwrap_or_default().to_string());
        self.name = curve.name.clone();
        self.text = curve.to_text();
    }

    /// The spectrum to weight (a host's; the app's luminaire's comes by
    /// itself).
    pub fn show(
        &mut self,
        spectrum: Option<(Arc<SpectralDistribution>, SpectrumOrigin)>,
        name: impl Into<String>,
    ) {
        let same = match (&self.spectrum, &spectrum) {
            (Some((a, x)), Some((b, y))) => Arc::ptr_eq(a, b) && x == y,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.spectrum = spectrum;
            self.shown += 1;
        }
        self.spectrum_name = name.into();
    }

    /// The curve in work (the last one that could be read).
    pub fn curve(&self) -> Option<&WeightingCurve> {
        self.computed.curve.as_deref()
    }

    pub fn dose(&self) -> Option<&WeightedDose> {
        self.computed.dose.as_ref()
    }

    /// What is wrong with the editor's text.
    pub fn errors(&self) -> &[CurveError] {
        &self.computed.errors
    }

    /// "Compare sources" is the view shown.
    pub fn shows_compare(&self) -> bool {
        self.compare
    }

    fn compute(&mut self) {
        // ---- the curve
        let curve_key = key_of(&(self.choice.key(), &self.text, &self.name));
        if self.computed.curve_key != curve_key || self.computed.curve.is_none() {
            self.computed.curve_key = curve_key;
            // a built-in curve is used as it is (its own range, its own
            // scale); the editor's whole-curve checks are for curves typed in
            let builtin = match &self.choice {
                Choice::Builtin(id) => builtin_curve(id),
                _ => None,
            };
            let read = match builtin {
                Some(curve) => Ok(curve),
                None => {
                    let label = if self.name.trim().is_empty() {
                        "custom"
                    } else {
                        self.name.trim()
                    };
                    WeightingCurve::from_text(label, &self.text)
                }
            };
            match read {
                Ok(curve) => {
                    self.computed.curve = Some(Arc::new(curve));
                    self.computed.errors.clear();
                }
                Err(errors) => self.computed.errors = errors,
            }
            self.computed.result_key = 0;
        }
        // ---- its result for the spectrum
        let result_key = key_of(&(curve_key, self.shown, self.observer == Observer::V10)) | 1;
        if self.computed.result_key != result_key {
            self.computed.result_key = result_key;
            self.computed.spd = self
                .spectrum
                .as_ref()
                .filter(|(s, _)| s.wavelengths.len() >= 2 && s.wavelengths.len() == s.values.len())
                .map(|(s, _)| Arc::new(Spd::new(&s.wavelengths, &s.values)));
            let (dose, extras) = match (&self.computed.spd, &self.computed.curve) {
                (Some(spd), Some(curve)) => (
                    weighted_dose_with(spd, curve, self.observer),
                    extra_metrics_with(spd, curve, self.observer),
                ),
                _ => (None, Vec::new()),
            };
            self.computed.dose = dose;
            self.computed.extras = extras;
        }
    }

    /// The report's Typst source and its file's name.
    fn report(&self, env: &Env) -> Option<(String, String)> {
        let (spd, curve, dose) = (
            self.computed.spd.as_ref()?,
            self.computed.curve.as_ref()?,
            self.computed.dose.as_ref()?,
        );
        let origin = self.spectrum.as_ref()?.1;
        Some(one_source_report(
            &report_locale(&env.locale),
            spd,
            origin,
            &self.spectrum_name,
            curve,
            dose,
            &self.computed.extras,
            self.observer,
            &env.today,
        ))
    }

    fn keep_saved(&self, cx: &mut Cx<'_, Self>) {
        let json = serde_json::to_string(&self.saved).unwrap_or_else(|_| "[]".into());
        cx.store(SAVED_KEY, Some(&json));
    }

    /// A text is the editor's now (a saved curve, a file).
    fn set_text(&mut self, text: String, cx: &mut Cx<'_, Self>) {
        cx.store(DRAFT_KEY, Some(&text));
        self.text = text;
    }
}

/// The shares below 450, 450–550 and above 550 nm as one bar.
fn bands_svg(shares: [f64; 3]) -> String {
    let (w, h) = (600.0, 14.0);
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" preserveAspectRatio="none">"#
    );
    let mut x = 0.0;
    for (share, colour) in shares.iter().zip([COLOUR_SHORT, COLOUR_MID, COLOUR_LONG]) {
        let width = share.clamp(0.0, 1.0) * w;
        out.push_str(&format!(
            r#"<rect x="{x:.1}" y="0" width="{width:.1}" height="{h}" fill="{colour}"/>"#
        ));
        x += width;
    }
    out.push_str("</svg>");
    out
}

impl Screen for Weighting {
    const ROUTE: &'static str = "weighting";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        Self::from_link(env, link)
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        let (luminaire, observer) = cx.env.app.read(|app| (app.luminaire.clone(), app.observer));
        self.observer = observer;
        if !self.hosted {
            match luminaire {
                Some(l) => {
                    // (the same document: the same spectrum)
                    let of = Arc::as_ptr(&l.doc) as usize;
                    if self.shown != of as u64 || self.spectrum.is_none() {
                        let (spectrum, origin) = spectrum_of(&l.doc);
                        self.spectrum = Some((
                            Arc::new(spectrum),
                            match origin {
                                Origin::Measured => SpectrumOrigin::Measured,
                                Origin::Synthesized { .. } => SpectrumOrigin::Synthesized,
                                Origin::Sample => SpectrumOrigin::Sample,
                            },
                        ));
                        self.shown = of as u64;
                    }
                    self.spectrum_name = l
                        .doc
                        .header
                        .description
                        .clone()
                        .or_else(|| l.doc.header.catalog_number.clone())
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| l.name.clone());
                }
                None => {
                    self.spectrum = None;
                    self.shown = 0;
                }
            }
        }
        self.compute();
        self.compute_compare(cx.env);
    }

    fn link(&self) -> LinkPairs {
        if self.compare {
            return self.cmp.link_pairs();
        }
        match &self.choice {
            Choice::Builtin(id) => vec![("weighting".to_string(), id.clone())],
            _ => Vec::new(),
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        // a source's or a filter's file of the comparison
        if self.cmp.take_bytes(name, &bytes) {
            return;
        }
        // a curve file: it only fills the editor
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
        if self.name.trim().is_empty() {
            self.name = file
                .rsplit_once('.')
                .map_or(file.clone(), |(stem, _)| stem.to_string());
        }
        self.choice = Choice::Editor;
        self.status = Status::None;
        self.set_text(crate::app::text_of(&bytes), cx);
    }

    fn data(&mut self, name: &str, data: &serde_json::Value, _cx: &mut Cx<'_, Self>) {
        // the shell is done with a report (made or not): the one asked for
        // first
        if name == "report" {
            let failed = data.get("ok").and_then(|ok| ok.as_bool()) == Some(false);
            let compare = if self.reports.is_empty() {
                self.cmp.report_busy
            } else {
                self.reports.remove(0)
            };
            if compare {
                self.cmp.report_busy = false;
                self.cmp.report_failed = failed;
            } else {
                self.report_busy = false;
                self.report_failed = failed;
            }
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let l = &t.ui.weighting;
        if !self.page {
            ui.screen().title(&l.title);
        }
        // ---- one source, or several side by side
        ui.choice(
            "mode",
            "",
            if self.compare { "compare" } else { "one" },
            vec![
                Opt::new("one", &t.ui.weighting_compare.mode_one),
                Opt::new("compare", &t.ui.weighting_compare.mode_compare),
            ],
        )
        .segmented()
        .on_change(|m, key, _| m.compare = key == "compare");
        if self.compare {
            self.compare_view(ui);
            return;
        }
        if self.page {
            ui.heading(&l.title).id("heading");
        }
        ui.hint(&l.intro).id("intro");

        // ---- the curve
        let mut curves = Vec::new();
        for group in PresetGroup::ALL {
            let title = group_label(l, group);
            for curve in builtin_curves().iter().filter(|c| c.group() == Some(group)) {
                curves.push(
                    Opt::new(
                        format!("builtin:{}", curve.id().unwrap_or_default()),
                        preset_name(l, curve),
                    )
                    .group(&title),
                );
            }
        }
        curves.push(Opt::new("editor", &l.curve_editor).group(&l.group_custom));
        for saved in &self.saved {
            curves.push(
                Opt::new(format!("saved:{}", saved.name), &saved.name).group(&l.group_custom),
            );
        }
        ui.choice("curve", &l.curve, &self.choice.key(), curves)
            .on_change(|m, key, cx| {
                let choice = Choice::from_key(key);
                match &choice {
                    Choice::Saved(name) => {
                        let Some(saved) = m.saved.iter().find(|c| c.name == *name).cloned() else {
                            return;
                        };
                        m.name = saved.name;
                        m.set_text(saved.text, cx);
                    }
                    Choice::Builtin(id) => {
                        let Some(curve) = builtin_curve(id) else {
                            return;
                        };
                        m.name = curve.name.clone();
                        m.set_text(curve.to_text(), cx);
                    }
                    Choice::Editor => {}
                }
                m.choice = choice;
                m.status = Status::None;
            });
        if let Some(curve) = self.curve() {
            // what the curve is and what it compares with
            ui.label(info_line(l, curve)).id("info").tone(Tone::Accent);
            match curve.meta("permission_status") {
                Some("requested") => {
                    ui.notice("permission", format!("⚠ {}", l.permission_warning))
                        .tone(Tone::Warning);
                }
                Some("granted") => {
                    ui.notice("permission", &l.permission_granted_note)
                        .tone(Tone::Muted);
                }
                _ => {}
            }
            // where it comes from (built-in curves carry it; any curve may,
            // as `# source: …` lines)
            let rows: Vec<Row> = [
                ("purpose", &l.meta_purpose),
                ("source", &l.meta_source),
                ("medium", &l.meta_medium),
                ("range", &l.meta_range),
                ("licence", &l.meta_licence),
                ("attribution", &l.meta_attribution),
                ("changes", &l.meta_changes),
            ]
            .into_iter()
            .filter_map(|(key, label)| {
                curve
                    .meta(key)
                    .map(|value| Row::new(key, vec![label.clone(), value.to_string()]))
            })
            .collect();
            if !rows.is_empty() {
                ui.table(
                    "meta",
                    vec![Column::new("what", ""), Column::new("value", "")],
                    rows,
                );
            }
        }

        // ---- the result
        let origin = self.spectrum.as_ref().map(|(_, origin)| *origin);
        match (self.dose(), self.curve()) {
            (Some(d), Some(curve)) => {
                let extras = &self.computed.extras;
                // × A, × D65 (an α-opic DER), or the first own value of a
                // curve without a reference
                let (label, value, note, more) = headline(l, d, curve, extras);
                ui.value("dose", label, value)
                    .detail(note)
                    .big()
                    .hook("weighting-card")
                    .fact("ratio", format!("{:.4}", d.ratio_to_a))
                    .fact(
                        "reference-ratio",
                        d.ratio_to_reference
                            .map_or(String::new(), |r| format!("{r:.6}")),
                    );
                if !more.is_empty() {
                    ui.section("extras", &l.extra_title, |ui| {
                        ui.table(
                            "values",
                            vec![Column::new("what", ""), Column::new("value", "").end()],
                            more.iter()
                                .map(|m| {
                                    Row::new(m.id, vec![metric_label(l, m.id), metric_value(m)])
                                })
                                .collect(),
                        );
                    });
                }
                ui.section("bands", &l.bands_title, |ui| {
                    let shares = d.shares;
                    ui.svg(
                        "bar",
                        (600.0, 14.0),
                        key_of(&shares.map(f64::to_bits)),
                        move |_, _| Resource::svg(bands_svg(shares)),
                    )
                    .height(14.0);
                    let pct = |x: f64| format!("{:.0} %", x * 100.0);
                    ui.row(|ui| {
                        // (squares in the bar's colours)
                        ui.label(format!("🟪 {} {}", l.band_short, pct(shares[0])))
                            .id("short");
                        ui.label(format!("🟩 {} {}", l.band_mid, pct(shares[1])))
                            .id("mid");
                        ui.label(format!("🟧 {} {}", l.band_long, pct(shares[2])))
                            .id("long");
                    })
                    .wrap()
                    .id("legend");
                })
                .fact("short", format!("{:.4}", d.shares[0]))
                .fact("mid", format!("{:.4}", d.shares[1]))
                .fact("long", format!("{:.4}", d.shares[2]));
                ui.hint(fill(
                    &l.compared_range,
                    &[("{from}", num(d.range_nm.0)), ("{to}", num(d.range_nm.1))],
                ))
                .id("range");
                if let Some(note) = zero_note(l, d) {
                    ui.hint(note).id("zero");
                }
                for (id, nm) in [
                    ("cut_below", d.truncated_below()),
                    ("cut_above", d.truncated_above()),
                ] {
                    if let Some(nm) = nm {
                        ui.notice(id, fill(&l.truncated, &[("{nm}", num(nm))]))
                            .tone(Tone::Warning);
                    }
                }
                if let Some(note) = preset_note(l, curve) {
                    ui.hint(note).id("preset_note");
                }
                match origin {
                    Some(SpectrumOrigin::Synthesized) => {
                        ui.hint(&l.source_synth).id("origin");
                    }
                    Some(SpectrumOrigin::Sample) => {
                        ui.hint(&l.source_sample).id("origin");
                    }
                    _ => {}
                }
                ui.hint(&l.general_note).id("general_note");
                // per-lux values under the 10° observer: said, with what
                // stays on V(λ) by definition
                if self.observer != Observer::V2 {
                    let o = &t.ui.observer;
                    ui.hint(format!("{} · {}", o.v10, o.der_note))
                        .id("observer_note")
                        .hook("weighting-observer-note");
                }
            }
            _ => {
                ui.notice("none", &l.no_result).tone(Tone::Muted);
            }
        }

        // ---- spectrum, curve and their product
        if self.computed.spd.is_some() && self.curve().is_some() {
            let key = key_of(&(self.computed.result_key, env.dark, &env.lang));
            ui.svg("chart", (700.0, 260.0), key, |m, env| {
                let l = &env.locale.ui.weighting;
                match (&m.computed.spd, &m.computed.curve) {
                    (Some(spd), Some(curve)) => Resource::svg(chart_svg(
                        spd,
                        curve,
                        env.dark,
                        (&l.legend_spectrum, &l.legend_curve, &l.legend_product),
                    )),
                    _ => Resource::svg(String::new()),
                }
            })
            .wheel_zoom()
            .height(320.0);
        }
        ui.row(|ui| {
            // the same weighting for the light of a room: the Interior
            // designer takes the curve
            ui.button("room", &env.locale.zonal_designer.weighting.open)
                .enabled(self.curve().is_some())
                .on_press(|m, cx| {
                    let Some(curve) = m.computed.curve.clone() else {
                        return;
                    };
                    let token = match &m.choice {
                        Choice::Builtin(id) => id.clone(),
                        Choice::Saved(name) => format!("saved:{name}"),
                        Choice::Editor => "draft".to_string(),
                    };
                    cx.env.app.update(|app| {
                        app.weigh_at_workplane = Some(crate::workplane_weighting::Weigh {
                            token: token.clone(),
                            curve,
                        })
                    });
                    cx.effect(Effect::Navigate {
                        route: "interior".into(),
                        link: vec![(crate::workplane_weighting::LINK_KEY.into(), token)],
                    });
                });
            ui.button(
                "report",
                if self.report_busy {
                    &l.pdf_busy
                } else {
                    &l.pdf
                },
            )
            .enabled(!self.report_busy && self.dose().is_some())
            .on_press(|m, cx| {
                let Some((_, file)) = m.report(cx.env) else {
                    return;
                };
                m.report_busy = true;
                m.report_failed = false;
                m.reports.push(false);
                cx.effect(Effect::Report {
                    name: file,
                    typst: "typst".into(),
                });
            });
            if self.report_failed {
                ui.hint(&l.pdf_failed).id("report_failed");
            }
        })
        .wrap()
        .id("out");
        ui.resource(
            "typst",
            key_of(&(self.computed.result_key, &env.lang, &env.today)),
            |m, env| Resource::text(m.report(env).map(|(source, _)| source).unwrap_or_default()),
        );

        // ---- the editor
        ui.section("edit", &l.editor_title, |ui| {
            ui.hint(fill(
                &l.editor_hint,
                &[
                    ("{min}", MIN_POINTS.to_string()),
                    ("{from}", num(MIN_RANGE_NM.0)),
                    ("{to}", num(MIN_RANGE_NM.1)),
                ],
            ))
            .id("hint");
            let remarks = self
                .errors()
                .iter()
                .filter_map(|e| {
                    e.line.map(|line| Diagnostic {
                        line: line as u32,
                        level: DiagLevel::Error,
                        message: error_text(l, e),
                    })
                })
                .collect();
            ui.text_area("editor", "", &self.text)
                .mono()
                .rows(14)
                .debounce(250)
                .diagnostics(remarks)
                .on_change(|m, text, cx| {
                    m.choice = Choice::Editor;
                    m.status = Status::None;
                    m.set_text(text.to_string(), cx);
                });
            // the state of the curve
            if self.errors().is_empty() {
                if let Some(curve) = self.curve() {
                    ui.hint(fill(
                        &l.points,
                        &[
                            ("{n}", curve.points.to_string()),
                            ("{from}", num(curve.range_nm.0)),
                            ("{to}", num(curve.range_nm.1)),
                        ],
                    ))
                    .id("points");
                }
            } else {
                // (what is wrong with a line stands at the editor; here
                // what is wrong with the curve as a whole)
                let whole: Vec<String> = self
                    .errors()
                    .iter()
                    .filter(|e| e.line.is_none())
                    .map(|e| error_text(l, e))
                    .collect();
                ui.notice("errors", whole.join("\n"))
                    .title(&l.invalid)
                    .tone(Tone::Error)
                    .fact("count", self.errors().len());
            }
            ui.row(|ui| {
                ui.text("name", "", &self.name)
                    .placeholder(&l.name_placeholder)
                    .live()
                    .on_change(|m, text, _| m.name = text.to_string());
                let name = self.name.trim().to_string();
                ui.button("save", &l.save)
                    .primary()
                    .enabled(!name.is_empty() && self.errors().is_empty())
                    .on_press(|m, cx| {
                        let name = m.name.trim().to_string();
                        if name.is_empty() || !m.errors().is_empty() {
                            return;
                        }
                        let entry = SavedCurve {
                            name: name.clone(),
                            text: m.text.clone(),
                        };
                        match m.saved.iter_mut().find(|c| c.name == name) {
                            Some(saved) => *saved = entry,
                            None => m.saved.push(entry),
                        }
                        m.keep_saved(cx);
                        m.choice = Choice::Saved(name);
                        m.status = Status::Saved;
                    });
                if self.saved.iter().any(|c| c.name == name) {
                    ui.button("delete", &l.delete).on_press(|m, cx| {
                        let name = m.name.trim().to_string();
                        m.saved.retain(|c| c.name != name);
                        m.keep_saved(cx);
                        m.choice = Choice::Editor;
                        m.status = Status::None;
                    });
                }
                ui.file_pick("load", &l.load_file)
                    .accept(&[".csv", ".txt", ".tsv", "text/csv", "text/plain"])
                    .on_file(|m, file, cx| {
                        m.reading = Some((file.name.to_string(), file.token.to_string()));
                        cx.effect(Effect::ReadFile {
                            token: file.token.to_string(),
                        });
                    });
                ui.button("copy", &l.copy)
                    .enabled(self.curve().is_some())
                    .on_press(|m, cx| {
                        if let Some(curve) = m.curve() {
                            cx.effect(Effect::CopyText {
                                text: curve.to_text(),
                            });
                            m.status = Status::Copied;
                        }
                    });
            })
            .wrap()
            .id("actions");
            match self.status {
                Status::Saved => {
                    ui.hint(&l.saved).id("status");
                }
                Status::Copied => {
                    ui.hint(&l.copied).id("status");
                }
                Status::None => {}
            }
            ui.hint(&l.local_note).id("local_note");
        });
    }
}

#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod tests;
