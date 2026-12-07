//! "Compare sources": the weighting screen's second view. Up to six light
//! sources with one weighting curve, side by side: the references
//! (illuminant A, a blackbody), the loaded luminaire's spectrum, spectra a
//! host knows (the files of a project, bundled templates), files from disk
//! and spectra typed in; any of them behind an ideal or a measured filter.
//!
//! What a comparison is made of, its link form, its charts and its report
//! are [`crate::weighting_compare`]; here are its state and its view.

use std::sync::{Arc, OnceLock};

use eulumdat_spectrum::observer::Observer;
use eulumdat_spectrum::spd::Spd;
use eulumdat_spectrum::weighting::{
    builtin_curve, builtin_curves, parse_points, CurveError, CurveProblem, PresetGroup,
    WeightingCurve,
};
use eulumdat_spectrum::weighting_compare::{
    IdealFilter, Transmittance, BLACKBODY_DEFAULT_K, BLACKBODY_RANGE_K, FILTER_TEMPLATES,
    LONG_PASS_DEFAULT_NM, LONG_PASS_RANGE_NM, MAX_SOURCES,
};

use super::{Choice, Weighting};
use crate::ui::node::{DiagLevel, Diagnostic};
use crate::ui::{
    fill, key_of, Action, ButtonStyle, Column, Cx, Effect, Env, LinkPairs, Opt, PickedFile,
    Resource, Row, Tone, Ui,
};
use crate::weighting::{
    error_text, file_part, group_label, num, preset_name, report_locale, SpectrumOrigin,
};
use crate::weighting_compare::{
    base_ratio, cells, chart_size, compare_report, csv, custom_text, enc, filter_from_text,
    headings, ideal_label, main_heading, main_value, measured_note, series_colour, slot_from_token,
    slot_token, sorted, sources, spd_from_points, spd_of_distribution, spectra_series, spectra_svg,
    spectrum_from_text, value as row_value, weighted_count, weighted_svg, Col, FilterSlot, Kind,
    LibraryOrigin, LibrarySource, Look, Lookup, ReportInput, Slot, Source,
};

/// A typed spectrum is to be kept (a host with a project): `{key, name,
/// text}`; the host answers with [`Compare::kept`].
pub const KEEP_SPECTRUM: &str = "keep_spectrum";
/// The link to this comparison is to be copied (a host with an address of
/// its own).
pub const COPY_LINK: &str = "copy_link";

/// The files a source's spectrum is read from, and a filter's.
pub const SOURCE_FILES: [&str; 6] = [".spd", ".spdx", ".csv", ".txt", ".xml", ".json"];
pub const FILTER_FILES: [&str; 4] = [".spdx", ".txt", ".csv", ".spd"];

/// Where the app itself is found (a link made without a host).
const SITE: &str = "https://candelabra.eu/app/";

/// A spectrum being typed in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typed {
    pub name: String,
    pub text: String,
    pub errors: Vec<CurveError>,
}

/// The filter dialog's fields (kept from one opening to the next).
#[derive(Clone, Debug, PartialEq)]
pub struct FilterDraft {
    /// A template's id (`yellow`, `orange`, `red`), `lp`, `sp`, `bp` (own
    /// edges) or `measured`.
    pub kind: String,
    /// The cut-off, or a band's first edge; a band's second edge.
    pub a: f64,
    pub b: f64,
    /// A measured filter's name and text.
    pub name: String,
    pub text: String,
    pub parsed: Option<Result<Transmittance, Vec<CurveError>>>,
}

impl Default for FilterDraft {
    fn default() -> Self {
        Self {
            kind: FILTER_TEMPLATES[0].0.to_string(),
            a: 500.0,
            b: 600.0,
            name: String::new(),
            text: String::new(),
            parsed: None,
        }
    }
}

/// What the view last had to say.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// A file held no spectrum (its name).
    NotSpectrum(String),
    LinkCopied,
}

/// What a file the shell is reading is for.
#[derive(Clone, Debug, PartialEq)]
enum ReadFor {
    /// A source: a new one, or the row that waits for it.
    Source(Option<u32>),
    /// The filter dialog.
    Filter,
}

#[derive(Clone, Default)]
struct Computed {
    key: u64,
    curve: Option<Arc<WeightingCurve>>,
    sources: Vec<Source>,
    /// How many sources the second chart draws.
    weighted: usize,
}

/// The comparison's state.
#[derive(Clone)]
pub struct Compare {
    pub curve: Choice,
    pub slots: Vec<Slot>,
    pub baseline: Option<u32>,
    /// The blackbody's temperature.
    pub kelvin: f64,
    pub sort: Option<(Col, bool)>,
    pub typed: Option<Typed>,
    /// The row the filter dialog is open for.
    pub filter_for: Option<u32>,
    pub filter: FilterDraft,
    pub notice: Option<Notice>,
    pub report_busy: bool,
    pub report_failed: bool,
    /// The host keeps typed spectra (in its project): [`KEEP_SPECTRUM`].
    pub host_keeps: bool,
    /// The host copies the link (its own address): [`COPY_LINK`].
    pub host_links: bool,
    /// A host's spectra; `None`: the app's own samples.
    library: Option<Vec<LibrarySource>>,
    library_rev: u64,
    /// `Some`: the sources are still the ones a comparison starts with,
    /// made for a luminaire with (`true`) or without a measured spectrum
    /// (`None` inside: not made yet).
    defaults: Option<Option<bool>>,
    next_key: u32,
    /// Counts the changes to the sources.
    rev: u64,
    /// Files the shell is reading: token, name, what for.
    reading: Vec<(String, String, ReadFor)>,
    computed: Computed,
}

impl Default for Compare {
    fn default() -> Self {
        Self {
            curve: Choice::Builtin("ppix".into()),
            slots: Vec::new(),
            baseline: None,
            kelvin: BLACKBODY_DEFAULT_K,
            sort: None,
            typed: None,
            filter_for: None,
            filter: FilterDraft::default(),
            notice: None,
            report_busy: false,
            report_failed: false,
            host_keeps: false,
            host_links: false,
            library: None,
            library_rev: 0,
            defaults: Some(None),
            next_key: 0,
            rev: 0,
            reading: Vec::new(),
            computed: Computed::default(),
        }
    }
}

/// The app's own spectra to compare: its samples that carry one.
fn own_library() -> &'static [LibrarySource] {
    static OWN: OnceLock<Vec<LibrarySource>> = OnceLock::new();
    OWN.get_or_init(|| {
        crate::demo::samples()
            .iter()
            .filter_map(|s| {
                let spd = spectrum_from_text(s.file, s.text)?;
                Some(LibrarySource {
                    token: format!("tpl:{}", s.id),
                    name: s.title.to_string(),
                    origin: LibraryOrigin::Template,
                    spd: Some(spd),
                    offered: true,
                })
            })
            .collect()
    })
}

/// What is wrong with a spectrum typed in (at least two points, some light).
fn typed_errors(text: &str) -> Vec<CurveError> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let whole = |problem| {
        vec![CurveError {
            line: None,
            problem,
        }]
    };
    match parse_points(text) {
        Ok(input) if input.points.len() < 2 => whole(CurveProblem::TooFewPoints {
            found: input.points.len(),
            needed: 2,
        }),
        Ok(input) if !input.points.iter().any(|(_, v)| *v > 0.0) => whole(CurveProblem::AllZero),
        Ok(_) => Vec::new(),
        Err(errors) => errors,
    }
}

/// The curve a link names (`ppix`, `saved:mine`, `draft`).
fn curve_of_link(value: &str) -> Choice {
    if value == "draft" || value == "editor" {
        return Choice::Editor;
    }
    if let Some(name) = value.strip_prefix("saved:") {
        return Choice::Saved(name.to_string());
    }
    let id = value.strip_prefix("builtin:").unwrap_or(value);
    Choice::Builtin(
        builtin_curve(id)
            .and_then(|c| c.id().map(str::to_string))
            .unwrap_or_else(|| "ppix".to_string()),
    )
}

impl Compare {
    /// What only lasts while a screen is open is forgotten (a model kept
    /// by its host and shown again: no file is being read, no dialog open).
    pub(super) fn resume(&mut self) {
        self.reading.clear();
        self.typed = None;
        self.filter_for = None;
        self.notice = None;
        self.report_busy = false;
        self.report_failed = false;
    }

    /// The comparison a link asks for (`wcurve`, `wsrc`, `wbase`, `wbb`;
    /// `wcut` of older links), else illuminant A and the luminaire.
    pub fn from_link(link: &LinkPairs) -> Self {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let mut cmp = Self::default();
        if let Some(kelvin) = get("wbb").and_then(|v| v.parse::<f64>().ok()) {
            cmp.kelvin = kelvin.clamp(BLACKBODY_RANGE_K.0, BLACKBODY_RANGE_K.1);
        }
        // only for old links (`bblp` + `wcut`): the cut-off is the filter's now
        let legacy_cut = get("wcut")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(LONG_PASS_DEFAULT_NM)
            .clamp(LONG_PASS_RANGE_NM.0, LONG_PASS_RANGE_NM.1);
        if let Some(curve) = get("wcurve") {
            cmp.curve = curve_of_link(curve);
        }
        if let Some(list) = get("wsrc") {
            cmp.slots = list
                .split(',')
                .filter(|token| !token.is_empty())
                .take(MAX_SOURCES)
                .enumerate()
                .filter_map(|(i, token)| slot_from_token(token, i as u32, i, legacy_cut))
                .collect();
            cmp.next_key = MAX_SOURCES as u32;
            cmp.defaults = None;
            let base = get("wbase").and_then(|v| v.parse::<usize>().ok());
            cmp.baseline = base
                .and_then(|i| cmp.slots.get(i))
                .or(cmp.slots.first())
                .map(|s| s.key);
        }
        cmp
    }

    /// The link keys of the comparison.
    pub(super) fn link_pairs(&self) -> LinkPairs {
        let list: Vec<String> = self.slots.iter().map(slot_token).collect();
        let base = self
            .baseline
            .and_then(|b| self.slots.iter().position(|s| s.key == b))
            .unwrap_or(0);
        vec![
            ("wcmp".to_string(), "1".to_string()),
            ("wcurve".to_string(), self.curve_id()),
            ("wsrc".to_string(), list.join(",")),
            ("wbase".to_string(), base.to_string()),
            ("wbb".to_string(), format!("{:.0}", self.kelvin)),
        ]
    }

    /// The curve as links and file names call it (`ppix`, `saved:mine`,
    /// `draft`).
    pub fn curve_id(&self) -> String {
        match &self.curve {
            Choice::Builtin(id) => id.clone(),
            Choice::Saved(name) => format!("saved:{name}"),
            Choice::Editor => "draft".to_string(),
        }
    }

    /// The spectra a host has to compare (the files of its project, its
    /// templates); without a host the app's own samples are offered.
    pub fn set_library(&mut self, library: Vec<LibrarySource>) {
        if self.library.as_ref() != Some(&library) {
            self.library = Some(library);
            self.library_rev += 1;
        }
    }

    pub fn library(&self) -> &[LibrarySource] {
        match &self.library {
            Some(library) => library,
            None => own_library(),
        }
    }

    /// The rows, as computed for what is chosen.
    pub fn sources(&self) -> &[Source] {
        &self.computed.sources
    }

    /// The curve all sources are weighted with.
    pub fn curve(&self) -> Option<&WeightingCurve> {
        self.computed.curve.as_deref()
    }

    fn new_key(&mut self) -> u32 {
        self.next_key += 1;
        self.next_key - 1
    }

    /// The sources are the user's own from now on.
    fn changed(&mut self) {
        self.rev += 1;
        self.defaults = None;
    }

    fn slot_mut(&mut self, key: u32) -> Option<&mut Slot> {
        self.slots.iter_mut().find(|s| s.key == key)
    }

    /// One more source (its key), while there is room.
    pub fn add(&mut self, kind: Kind) -> Option<u32> {
        if self.slots.len() >= MAX_SOURCES {
            return None;
        }
        // a colour no other source has: it stays the source's own
        let used: Vec<usize> = self.slots.iter().map(|s| s.colour).collect();
        let colour = (0..6)
            .find(|c| !used.contains(c))
            .unwrap_or(self.slots.len() % 6);
        let key = self.new_key();
        self.slots.push(Slot {
            key,
            colour,
            kind,
            filter: None,
            shown: true,
        });
        if self.baseline.is_none() {
            self.baseline = self.slots.first().map(|s| s.key);
        }
        self.changed();
        Some(key)
    }

    /// A source by its entry in the "add" menu (`a`, `bb`, `lum`, a
    /// library token).
    fn add_named(&mut self, entry: &str) {
        let kind = match entry {
            "a" => Kind::A,
            "bb" => Kind::Bb,
            "lum" => Kind::Luminaire,
            token => {
                let Some(found) = self.library().iter().find(|s| s.token == token) else {
                    return;
                };
                let name = found.name.clone();
                match token.split_once(':') {
                    Some(("tpl", id)) => Kind::Template {
                        id: id.to_string(),
                        name,
                    },
                    Some(("item", id)) => Kind::Item {
                        id: id.to_string(),
                        name,
                    },
                    _ => return,
                }
            }
        };
        self.add(kind);
    }

    pub fn remove(&mut self, key: u32) {
        self.slots.retain(|s| s.key != key);
        if self.baseline == Some(key) {
            self.baseline = self.slots.first().map(|s| s.key);
        }
        if self.filter_for == Some(key) {
            self.filter_for = None;
        }
        self.changed();
    }

    /// A typed spectrum is a file of the host's project now (the answer to
    /// [`KEEP_SPECTRUM`]): the row names it, a link finds it again.
    pub fn kept(&mut self, key: u32, id: &str, name: &str) {
        let Some(index) = self.slots.iter().position(|s| s.key == key) else {
            return;
        };
        let Kind::File { spd, .. } = &self.slots[index].kind else {
            return;
        };
        // (listed at once: the host's own list follows a moment later)
        let entry = LibrarySource {
            token: format!("item:{id}"),
            name: name.to_string(),
            origin: LibraryOrigin::Custom,
            spd: spd.clone(),
            offered: true,
        };
        let library = self.library.get_or_insert_with(|| own_library().to_vec());
        if !library.iter().any(|s| s.token == entry.token) {
            library.push(entry);
            self.library_rev += 1;
        }
        self.slots[index].kind = Kind::Item {
            id: id.to_string(),
            name: name.to_string(),
        };
        self.rev += 1;
    }

    /// The sources a comparison starts with: illuminant A and the
    /// luminaire, or, without a measured spectrum, the incandescent lamp
    /// behind a yellow filter.
    fn start_with(&mut self, measured: bool) {
        self.slots.clear();
        self.next_key = 0;
        let a = self.new_key();
        self.slots.push(Slot {
            key: a,
            colour: 0,
            kind: Kind::A,
            filter: None,
            shown: true,
        });
        let b = self.new_key();
        self.slots.push(Slot {
            key: b,
            colour: 1,
            kind: if measured { Kind::Luminaire } else { Kind::Bb },
            filter: (!measured).then(|| FilterSlot::Ideal(FILTER_TEMPLATES[0].1)),
            shown: true,
        });
        self.baseline = Some(a);
        self.rev += 1;
        self.defaults = Some(Some(measured));
    }

    /// A picked file is to be read.
    fn read(&mut self, file: &PickedFile<'_>, what: ReadFor, cx: &mut Cx<'_, Weighting>) {
        self.reading
            .push((file.token.to_string(), file.name.to_string(), what));
        cx.effect(Effect::ReadFile {
            token: file.token.to_string(),
        });
    }

    /// The bytes of a file this view asked for (`true`: it was one).
    pub(super) fn take_bytes(&mut self, name: &str, bytes: &[u8]) -> bool {
        let Some(index) = self
            .reading
            .iter()
            .position(|(token, _, _)| name == format!("file:{token}"))
        else {
            return false;
        };
        let (_, file, what) = self.reading.remove(index);
        if bytes.is_empty() {
            return true;
        }
        let text = crate::app::text_of(bytes);
        match what {
            ReadFor::Source(target) => match spectrum_from_text(&file, &text) {
                Some(spd) => {
                    let kind = Kind::File {
                        name: file,
                        spd: Some(spd),
                    };
                    match target.and_then(|key| self.slots.iter().position(|s| s.key == key)) {
                        Some(i) => {
                            self.slots[i].kind = kind;
                            self.changed();
                        }
                        None => {
                            self.add(kind);
                        }
                    }
                    self.notice = None;
                }
                None => self.notice = Some(Notice::NotSpectrum(file)),
            },
            ReadFor::Filter => {
                self.filter.name = file;
                self.filter.text = text;
                self.read_filter();
            }
        }
        true
    }

    fn type_text(&mut self, text: &str) {
        if let Some(typed) = &mut self.typed {
            typed.text = text.to_string();
            typed.errors = typed_errors(text);
        }
    }

    // ---- the filter dialog

    /// Open the filter dialog for a row; `measured`: on the filter a link
    /// named (its file is to be loaded).
    fn open_filter(&mut self, key: u32, measured: bool) {
        self.filter_for = Some(key);
        if measured {
            self.filter.kind = "measured".to_string();
            let named = self
                .slots
                .iter()
                .find(|s| s.key == key)
                .and_then(|s| match &s.filter {
                    Some(FilterSlot::Measured { name, .. }) => Some(name.clone()),
                    _ => None,
                });
            if let (Some(name), true) = (named, self.filter.text.trim().is_empty()) {
                self.filter.name = name;
            }
        }
    }

    fn filter_kind(&mut self, kind: &str) {
        if let Some((_, IdealFilter::LongPass { cut_nm })) =
            FILTER_TEMPLATES.iter().find(|(id, _)| *id == kind)
        {
            self.filter.a = *cut_nm;
        }
        self.filter.kind = kind.to_string();
    }

    fn read_filter(&mut self) {
        let f = &mut self.filter;
        f.parsed = (!f.text.trim().is_empty()).then(|| filter_from_text(&f.name, &f.text));
    }

    /// The ideal filter the dialog describes (`None`: a measured one).
    fn ideal_choice(&self) -> Option<IdealFilter> {
        let (a, b) = (self.filter.a, self.filter.b);
        match self.filter.kind.as_str() {
            "measured" => None,
            "lp" => Some(IdealFilter::LongPass { cut_nm: a }),
            "sp" => Some(IdealFilter::ShortPass { cut_nm: a }),
            "bp" => Some(IdealFilter::BandPass {
                from_nm: a.min(b),
                to_nm: a.max(b),
            }),
            id => FILTER_TEMPLATES
                .iter()
                .find(|(x, _)| *x == id)
                .map(|(_, f)| *f),
        }
    }

    fn apply_filter(&mut self) {
        let Some(key) = self.filter_for else {
            return;
        };
        let filter = match self.ideal_choice() {
            Some(ideal) => FilterSlot::Ideal(ideal),
            None => {
                let Some(Ok(trans)) = self.filter.parsed.clone() else {
                    return;
                };
                let name = match self.filter.name.trim() {
                    "" => "filter".to_string(),
                    name => name.to_string(),
                };
                self.filter.text.clear();
                self.filter.name.clear();
                self.filter.parsed = None;
                FilterSlot::Measured {
                    name,
                    trans: Some(trans),
                }
            }
        };
        if let Some(slot) = self.slot_mut(key) {
            slot.filter = Some(filter);
        }
        self.filter_for = None;
        self.changed();
    }
}

/// The line-bound problems of a text as the text area's remarks.
fn remarks(l: &eulumdat_i18n::UiWeighting, errors: &[CurveError]) -> Vec<Diagnostic> {
    errors
        .iter()
        .filter_map(|e| {
            e.line.map(|line| Diagnostic {
                line: line as u32,
                level: DiagLevel::Error,
                message: error_text(l, e),
            })
        })
        .collect()
}

/// The problems of a text as a whole.
fn whole_problems(l: &eulumdat_i18n::UiWeighting, errors: &[CurveError]) -> Vec<String> {
    errors
        .iter()
        .filter(|e| e.line.is_none())
        .map(|e| error_text(l, e))
        .collect()
}

/// The two charts.
#[derive(Clone, Copy)]
enum Chart {
    Spectra,
    Weighted,
}

impl Weighting {
    /// The luminaire's spectrum when it is a measured one.
    fn measured_spd(&self) -> Option<Spd> {
        match &self.spectrum {
            Some((spectrum, SpectrumOrigin::Measured)) => spd_of_distribution(spectrum),
            _ => None,
        }
    }

    fn has_measured(&self) -> bool {
        matches!(&self.spectrum, Some((_, SpectrumOrigin::Measured)))
    }

    /// The comparison's rows for what is chosen (only while it is shown).
    pub(super) fn compute_compare(&mut self, env: &Env) {
        if !self.compare {
            return;
        }
        let measured = self.has_measured();
        if let Some(made_for) = self.cmp.defaults {
            if made_for != Some(measured) {
                self.cmp.start_with(measured);
            }
        }
        let curve_key = match &self.cmp.curve {
            Choice::Builtin(id) => key_of(&(0, id)),
            Choice::Saved(name) => key_of(&(
                1,
                name,
                self.saved.iter().find(|s| s.name == *name).map(|s| &s.text),
            )),
            Choice::Editor => key_of(&(2, &self.text)),
        };
        let key = key_of(&(
            self.cmp.rev,
            self.cmp.kelvin.to_bits(),
            self.shown,
            measured,
            curve_key,
            self.observer == Observer::V10,
            self.cmp.library_rev,
            &env.lang,
        )) | 1;
        if key == self.cmp.computed.key {
            return;
        }
        let c = &env.locale.ui.weighting_compare;
        let curve = match &self.cmp.curve {
            Choice::Builtin(id) => builtin_curve(id),
            Choice::Saved(name) => self
                .saved
                .iter()
                .find(|s| s.name == *name)
                .and_then(|s| WeightingCurve::from_text(&s.name, &s.text).ok()),
            Choice::Editor => WeightingCurve::from_text(&c.curve_draft, &self.text).ok(),
        };
        let luminaire = self.measured_spd();
        let rows = sources(
            &self.cmp.slots,
            c,
            &Lookup {
                kelvin: self.cmp.kelvin,
                luminaire: luminaire.as_ref(),
                luminaire_name: &self.spectrum_name,
                library: self.cmp.library(),
            },
            curve.as_ref(),
            self.observer,
        );
        let weighted = curve.as_ref().map_or(0, |cv| weighted_count(&rows, cv));
        self.cmp.computed = Computed {
            key,
            curve: curve.map(Arc::new),
            sources: rows,
            weighted,
        };
    }

    /// A chart of the comparison.
    fn cmp_chart(&self, env: &Env, chart: Chart, look: Look) -> String {
        let Some(curve) = self.cmp.curve() else {
            return String::new();
        };
        let t = &env.locale.ui;
        match chart {
            Chart::Spectra => spectra_svg(
                self.cmp.sources(),
                curve,
                &preset_name(&t.weighting, curve),
                look,
                &t.weighting_compare,
            ),
            Chart::Weighted => weighted_svg(self.cmp.sources(), curve, look, &t.weighting_compare),
        }
    }

    /// The table as CSV, in the order shown.
    fn cmp_csv(&self, env: &Env) -> String {
        let Some(curve) = self.cmp.curve() else {
            return String::new();
        };
        let rows = self.cmp.sources();
        let base = base_ratio(rows, self.cmp.baseline);
        let base_name = self
            .cmp
            .baseline
            .and_then(|b| rows.iter().find(|r| r.key == b))
            .map(|r| r.name.clone())
            .unwrap_or_default();
        let t = &env.locale.ui;
        let quantity = main_heading(&t.weighting_compare, &t.weighting, Some(curve)).1;
        csv(
            &sorted(rows, base, self.cmp.sort),
            base,
            &base_name,
            &quantity,
            self.observer,
            curve,
        )
    }

    /// The comparison's report: its Typst source and its file's name.
    fn cmp_report(&self, env: &Env) -> Option<(String, String)> {
        let curve = self.cmp.curve()?;
        let rows = self.cmp.sources();
        let base = base_ratio(rows, self.cmp.baseline);
        let order: Vec<u32> = sorted(rows, base, self.cmp.sort)
            .iter()
            .map(|r| r.key)
            .collect();
        let luminaire = self.measured_spd();
        Some(compare_report(
            &report_locale(&env.locale),
            &ReportInput {
                slots: &self.cmp.slots,
                order: &order,
                baseline: self.cmp.baseline,
                with: Lookup {
                    kelvin: self.cmp.kelvin,
                    luminaire: luminaire.as_ref(),
                    luminaire_name: &self.spectrum_name,
                    library: self.cmp.library(),
                },
                curve,
                curve_id: &self.cmp.curve_id(),
                observer: self.observer,
                date: &env.today,
            },
        ))
    }

    /// The link to this comparison, where the app is found.
    pub fn share_url(&self) -> String {
        let pairs: Vec<String> = self
            .cmp
            .link_pairs()
            .iter()
            .map(|(key, value)| format!("{key}={}", enc(value)))
            .collect();
        format!(
            "{SITE}#tab=spectral&spectralview=weighting&{}",
            pairs.join("&")
        )
    }

    /// The typed spectrum becomes a source (and, with a host that keeps
    /// such, a file of its project).
    fn add_typed(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(typed) = self.cmp.typed.clone() else {
            return;
        };
        if typed.text.trim().is_empty() || !typed.errors.is_empty() {
            return;
        }
        let Some(spd) = spd_from_points(&typed.text) else {
            return;
        };
        let name = match typed.name.trim() {
            "" => cx.env.locale.ui.weighting_compare.origin_custom.clone(),
            name => name.to_string(),
        };
        let file = format!("{name}.spd");
        let Some(key) = self.cmp.add(Kind::File {
            name: file.clone(),
            spd: Some(spd),
        }) else {
            return;
        };
        if self.cmp.host_keeps {
            cx.intent_with(
                KEEP_SPECTRUM,
                serde_json::json!({
                    "key": key,
                    "name": file,
                    "text": custom_text(&name, &typed.text),
                }),
            );
        }
        self.cmp.typed = None;
    }

    /// "Compare sources".
    pub(super) fn compare_view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let (l, c) = (&t.ui.weighting, &t.ui.weighting_compare);
        let cmp = &self.cmp;
        let dark = env.dark;
        let rows = cmp.sources();
        let curve = cmp.curve();
        let base = base_ratio(rows, cmp.baseline);
        let full = cmp.slots.len() >= MAX_SOURCES;
        ui.group("cmp", |ui| {
            if self.page {
                ui.heading(&c.title).id("heading");
            }
            ui.hint(&c.intro).id("intro");

            // ---- the curve, and what to add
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
            curves.push(Opt::new("editor", &c.curve_draft).group(&l.group_custom));
            for saved in &self.saved {
                curves.push(
                    Opt::new(format!("saved:{}", saved.name), &saved.name).group(&l.group_custom),
                );
            }
            let mut add = vec![
                Opt::new("a", &c.src_a).group(&c.group_builtin),
                Opt::new(
                    "bb",
                    fill(&c.src_bb, &[("{t}", format!("{:.0}", cmp.kelvin))]),
                )
                .group(&c.group_builtin),
            ];
            if self.has_measured() {
                add.push(
                    Opt::new(
                        "lum",
                        fill(&c.src_luminaire, &[("{name}", self.spectrum_name.clone())]),
                    )
                    .group(&c.group_luminaire),
                );
            }
            for entry in cmp
                .library()
                .iter()
                .filter(|s| s.offered && s.spd.is_some())
            {
                add.push(
                    Opt::new(&entry.token, &entry.name).group(match entry.origin {
                        LibraryOrigin::Template => &c.group_templates,
                        _ => &c.group_project,
                    }),
                );
            }
            // (in a grid's cell a menu has its name above it)
            ui.grid(340.0, |ui| {
                ui.choice("curve", &c.curve, &cmp.curve.key(), curves)
                    .on_change(|m, key, _| m.cmp.curve = Choice::from_key(key));
            })
            .id("curve_part");
            ui.row(|ui| {
                ui.button("add", &c.add_source)
                    .menu(add)
                    .enabled(!full)
                    .on_item(|m, entry, _| m.cmp.add_named(entry));
                ui.file_pick("file", &c.load_file)
                    .accept(&SOURCE_FILES)
                    .enabled(!full)
                    .on_file(|m, file, cx| m.cmp.read(file, ReadFor::Source(None), cx));
                ui.button("type", &c.paste)
                    .enabled(!full)
                    .on_press(|m, _| m.cmp.typed = Some(Typed::default()));
            })
            .wrap()
            .id("bar");
            if full {
                ui.hint(&c.max_sources).id("max");
            }
            if let Some(Notice::NotSpectrum(name)) = &cmp.notice {
                ui.notice(
                    "not_spectrum",
                    fill(&c.not_spectrum, &[("{name}", name.clone())]),
                )
                .tone(Tone::Warning);
            }
            if cmp.slots.iter().any(|s| matches!(s.kind, Kind::Bb)) {
                ui.slider(
                    "kelvin",
                    &c.bb_temp,
                    cmp.kelvin,
                    BLACKBODY_RANGE_K.0..=BLACKBODY_RANGE_K.1,
                )
                .step(10.0)
                .live()
                .on_change(|m, kelvin, _| {
                    m.cmp.kelvin = kelvin;
                    m.cmp.changed();
                });
                ui.hint(&c.bb_note).id("kelvin_note");
            }

            // ---- the sources
            ui.list("sources", |ui| {
                for r in rows {
                    let key = r.key;
                    let ratio = r.result.as_ref().and_then(main_value);
                    let to_base = row_value(r, Col::RatioBase, base);
                    ui.item(&format!("s{key}"), |ui| {
                        // shown in the charts (in the colour it has there)
                        ui.choice_multi(
                            "show",
                            "",
                            if r.shown {
                                vec!["on".to_string()]
                            } else {
                                Vec::new()
                            },
                            vec![Opt::new("on", &c.col_show).color(series_colour(r.colour, dark))],
                        )
                        .on_change_multi(move |m, keys, _| {
                            if let Some(slot) = m.cmp.slot_mut(key) {
                                slot.shown = !keys.is_empty();
                            }
                            m.cmp.changed();
                        });
                        ui.column(|ui| {
                            ui.label(&r.name).id("name");
                            ui.hint(&r.origin).id("origin");
                            if let Some(note) = &r.filter_note {
                                ui.hint(note).id("filter_note");
                            }
                            if let Some(missing) = &r.missing {
                                ui.label(missing).id("missing").tone(Tone::Warning);
                            }
                            let cut = r.result.as_ref().and_then(|x| {
                                x.dose.truncated_below().or(x.dose.truncated_above())
                            });
                            if let Some(nm) = cut {
                                ui.label(fill(&l.truncated, &[("{nm}", num(nm))]))
                                    .id("cut")
                                    .tone(Tone::Warning);
                            }
                            let unknown = r
                                .result
                                .as_ref()
                                .and_then(|x| crate::weighting::not_covered_note(l, &x.dose));
                            if let Some(note) = unknown {
                                ui.label(note).id("not_covered").tone(Tone::Warning);
                            }
                        })
                        .tight()
                        .id("what");
                        if r.placeholder_file {
                            ui.file_pick("load", &c.load_file)
                                .accept(&SOURCE_FILES)
                                .on_file(move |m, file, cx| {
                                    m.cmp.read(file, ReadFor::Source(Some(key)), cx)
                                });
                        }
                        if r.placeholder_filter {
                            ui.button("filter", &c.filter_load)
                                .on_press(move |m, _| m.cmp.open_filter(key, true));
                        } else if !r.filtered {
                            ui.button("filter", &c.filter_add)
                                .on_press(move |m, _| m.cmp.open_filter(key, false));
                        }
                        if r.filtered {
                            ui.button("unfilter", &c.filter_remove)
                                .on_press(move |m, _| {
                                    if let Some(slot) = m.cmp.slot_mut(key) {
                                        slot.filter = None;
                                    }
                                    m.cmp.changed();
                                });
                        }
                        ui.button("remove", "✕")
                            .help(&c.remove)
                            .on_press(move |m, _| m.cmp.remove(key));
                    })
                    .wrap()
                    .hook("wcmp-row")
                    .fact("ratio", ratio.map_or(String::new(), |v| format!("{v:.4}")))
                    .fact(
                        "baseline-ratio",
                        to_base.map_or(String::new(), |v| format!("{v:.4}")),
                    )
                    .fact("shown", r.shown);
                }
            });

            // ---- the numbers
            if !rows.is_empty() {
                ui.grid(340.0, |ui| {
                    ui.choice(
                        "baseline",
                        &c.col_baseline,
                        &cmp.baseline.map(|k| format!("s{k}")).unwrap_or_default(),
                        rows.iter()
                            .map(|r| {
                                Opt::new(format!("s{}", r.key), &r.name)
                                    .color(series_colour(r.colour, dark))
                            })
                            .collect(),
                    )
                    .on_change(|m, key, _| {
                        m.cmp.baseline = key.strip_prefix('s').and_then(|k| k.parse().ok());
                        m.cmp.defaults = None;
                    });
                })
                .id("baseline_part");
            }
            let columns: Vec<Column> = Col::ALL
                .into_iter()
                .zip(headings(t, curve))
                .map(|(col, title)| {
                    let column = Column::new(col.key(), title).sortable();
                    if col == Col::Source {
                        column
                    } else {
                        column.end()
                    }
                })
                .collect();
            let lines: Vec<Row> = sorted(rows, base, cmp.sort)
                .into_iter()
                .map(|r| {
                    let mut texts = vec![r.name.clone()];
                    texts.extend(cells(r, base));
                    let mut row = Row::new(format!("s{}", r.key), texts);
                    if cmp.baseline == Some(r.key) {
                        row.tone = Tone::Accent;
                    }
                    row
                })
                .collect();
            let mut table = ui.table("numbers", columns, lines);
            if let Some((col, descending)) = cmp.sort {
                table = table.sorted(col.key(), descending);
            }
            table
                .on_sort(|m, column, descending, _| {
                    let Some(col) = Col::from_key(column) else {
                        return;
                    };
                    m.cmp.sort = Some(match m.cmp.sort {
                        Some((now, _)) if now == col => (col, descending),
                        // names A–Z first, numbers largest first
                        _ => (col, col != Col::Source),
                    });
                })
                .fact("rows", rows.len());
            ui.hint(&c.sort_hint).id("sort_hint");
            ui.label(&c.note_fixed).id("note");

            // ---- what to take away
            ui.row(|ui| {
                ui.button("csv", &c.export_csv)
                    .enabled(curve.is_some())
                    .on_press(|m, cx| {
                        cx.effect(Effect::SaveFile {
                            name: format!(
                                "weighting_comparison_{}.csv",
                                file_part(&m.cmp.curve_id())
                            ),
                            mime: "text/csv".into(),
                            resource: "cmp/csv".into(),
                        });
                    });
                ui.button("report", if cmp.report_busy { &l.pdf_busy } else { &l.pdf })
                    .enabled(!cmp.report_busy && curve.is_some())
                    .on_press(|m, cx| {
                        if m.cmp.curve().is_none() {
                            return;
                        }
                        m.cmp.report_busy = true;
                        m.cmp.report_failed = false;
                        m.reports.push(true);
                        cx.effect(Effect::Report {
                            name: format!(
                                "weighting_comparison_{}.pdf",
                                file_part(&m.cmp.curve_id())
                            ),
                            typst: "cmp/typst".into(),
                        });
                    });
                ui.button("share", &c.share).on_press(|m, cx| {
                    if m.cmp.host_links {
                        cx.intent(COPY_LINK);
                    } else {
                        cx.effect(Effect::CopyText {
                            text: m.share_url(),
                        });
                    }
                    m.cmp.notice = Some(Notice::LinkCopied);
                });
                if cmp.notice == Some(Notice::LinkCopied) {
                    ui.hint(&c.link_copied).id("status");
                }
                if cmp.report_failed {
                    ui.hint(&l.pdf_failed).id("report_failed");
                }
            })
            .wrap()
            .id("out");
            let table_key = key_of(&(
                cmp.computed.key,
                cmp.sort.map(|(col, descending)| (col.key(), descending)),
                cmp.baseline,
            ));
            ui.resource("csv", table_key, |m, env| Resource::Text {
                mime: "text/csv".into(),
                text: m.cmp_csv(env),
            });
            ui.resource(
                "typst",
                key_of(&(table_key, &env.lang, &env.today)),
                |m, env| {
                    Resource::text(
                        m.cmp_report(env)
                            .map(|(source, _)| source)
                            .unwrap_or_default(),
                    )
                },
            );

            // ---- the charts
            if curve.is_some() {
                let key = key_of(&(cmp.computed.key, dark, &env.lang));
                let paper = key_of(&(cmp.computed.key, &env.lang));
                let spectra = chart_size(spectra_series(rows).len() + 1);
                let weighted = chart_size(cmp.computed.weighted);
                ui.grid(440.0, |ui| {
                    for (id, chart, size) in [
                        ("spectra", Chart::Spectra, spectra),
                        ("weighted", Chart::Weighted, weighted),
                    ] {
                        ui.group(id, |ui| {
                            ui.svg("chart", size, key, move |m, env| {
                                Resource::svg(m.cmp_chart(
                                    env,
                                    chart,
                                    Look::Screen { dark: env.dark },
                                ))
                            })
                            .zoom();
                            // (a file is the chart on white)
                            ui.resource("file", paper, move |m, env| {
                                Resource::svg(m.cmp_chart(env, chart, Look::Paper))
                            });
                            ui.row(|ui| {
                                for (format, mime) in
                                    [("svg", "image/svg+xml"), ("png", "image/png")]
                                {
                                    ui.button(format, format.to_uppercase()).on_press(
                                        move |m, cx| {
                                            cx.effect(Effect::SaveFile {
                                                name: format!(
                                                    "weighting_{id}_{}.{format}",
                                                    file_part(&m.cmp.curve_id())
                                                ),
                                                mime: mime.into(),
                                                resource: format!("cmp/{id}/file"),
                                            });
                                        },
                                    );
                                }
                            })
                            .wrap()
                            .id("save");
                        })
                        .hook("wcmp-chart");
                    }
                })
                .id("charts")
                .hook("wcmp-charts");
            }

            // ---- a spectrum typed in
            if let Some(typed) = &cmp.typed {
                let ready = !typed.text.trim().is_empty() && typed.errors.is_empty();
                ui.dialog("typed", &c.paste, |ui| {
                    ui.text("name", &c.paste_name, &typed.name)
                        .live()
                        .on_change(|m, text, _| {
                            if let Some(typed) = &mut m.cmp.typed {
                                typed.name = text.to_string();
                            }
                        });
                    ui.hint(&c.paste_hint).id("hint");
                    ui.text_area("text", "", &typed.text)
                        .mono()
                        .rows(8)
                        .debounce(250)
                        .diagnostics(remarks(l, &typed.errors))
                        .on_change(|m, text, _| m.cmp.type_text(text));
                    let problems = whole_problems(l, &typed.errors);
                    if !problems.is_empty() {
                        ui.notice("errors", problems.join("\n")).tone(Tone::Error);
                    }
                })
                .modal()
                // (what was typed is not lost to a click beside the dialog)
                .pinned()
                .action(Action {
                    enabled: ready,
                    style: ButtonStyle::Primary,
                    ..Action::new(
                        "add",
                        if cmp.host_keeps {
                            &c.paste_add
                        } else {
                            &c.paste_add_plain
                        },
                    )
                })
                .action(Action::new("cancel", &c.cancel))
                .on_action(|m, action, cx| match action {
                    "add" => m.add_typed(cx),
                    _ => m.cmp.typed = None,
                })
                .on_dismiss(|m, _| m.cmp.typed = None);
            }

            // ---- the filter in front of a source
            if let Some(key) = cmp.filter_for {
                let source = rows
                    .iter()
                    .find(|r| r.key == key)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                let f = &cmp.filter;
                let measured = f.kind == "measured";
                let ready = !measured || matches!(f.parsed, Some(Ok(_)));
                ui.dialog(
                    "filter",
                    fill(&c.filter_title, &[("{source}", source)]),
                    |ui| {
                        let mut kinds: Vec<Opt> = FILTER_TEMPLATES
                            .iter()
                            .map(|(id, filter)| Opt::new(*id, ideal_label(c, filter)))
                            .collect();
                        kinds.push(Opt::new("lp", &c.filter_lp_custom));
                        kinds.push(Opt::new("sp", &c.filter_sp_custom));
                        kinds.push(Opt::new("bp", &c.filter_bp_custom));
                        kinds.push(Opt::new("measured", &c.filter_measured));
                        ui.choice("kind", &c.filter_template, &f.kind, kinds)
                            .on_change(|m, kind, _| m.cmp.filter_kind(kind));
                        let edge = |ui: &mut Ui<'_, Self>, id: &str, label: &str, value: f64| {
                            let second = id == "to";
                            ui.number(id, label, value)
                                .range(300.0..=800.0)
                                .step(1.0)
                                .unit("nm")
                                .on_change(move |m, v, _| {
                                    if second {
                                        m.cmp.filter.b = v;
                                    } else {
                                        m.cmp.filter.a = v;
                                    }
                                });
                        };
                        match f.kind.as_str() {
                            "measured" => {
                                ui.hint(&c.filter_hint).id("hint");
                                ui.row(|ui| {
                                    ui.text("name", "", &f.name)
                                        .placeholder(&c.paste_name)
                                        .live()
                                        .on_change(|m, text, _| {
                                            m.cmp.filter.name = text.to_string();
                                            m.cmp.read_filter();
                                        });
                                    ui.file_pick("file", &c.filter_load)
                                        .accept(&FILTER_FILES)
                                        .on_file(|m, file, cx| {
                                            m.cmp.read(file, ReadFor::Filter, cx)
                                        });
                                })
                                .wrap()
                                .id("from");
                                let errors: &[CurveError] = match &f.parsed {
                                    Some(Err(errors)) => errors,
                                    _ => &[],
                                };
                                ui.text_area("text", "", &f.text)
                                    .mono()
                                    .rows(8)
                                    .debounce(250)
                                    .diagnostics(remarks(l, errors))
                                    .on_change(|m, text, _| {
                                        m.cmp.filter.text = text.to_string();
                                        m.cmp.read_filter();
                                    });
                                match &f.parsed {
                                    Some(Ok(trans)) => {
                                        ui.hint(measured_note(c, trans)).id("read");
                                    }
                                    Some(Err(errors)) => {
                                        let problems = whole_problems(l, errors);
                                        if !problems.is_empty() {
                                            ui.notice("errors", problems.join("\n"))
                                                .tone(Tone::Error);
                                        }
                                    }
                                    None => {}
                                }
                            }
                            "lp" | "sp" => {
                                edge(ui, "cut", &c.filter_cut_label, f.a);
                                ui.hint(&c.filter_ideal_note).id("ideal_note");
                            }
                            "bp" => {
                                ui.row(|ui| {
                                    edge(ui, "from", &c.filter_from_label, f.a);
                                    edge(ui, "to", &c.filter_to_label, f.b);
                                })
                                .wrap()
                                .id("edges");
                                ui.hint(&c.filter_ideal_note).id("ideal_note");
                            }
                            _ => {
                                ui.hint(&c.filter_ideal_note).id("ideal_note");
                            }
                        }
                    },
                )
                .modal()
                .action(Action {
                    enabled: ready,
                    style: ButtonStyle::Primary,
                    ..Action::new("apply", &c.apply)
                })
                .action(Action::new("cancel", &c.cancel))
                .on_action(|m, action, _| match action {
                    "apply" => m.cmp.apply_filter(),
                    _ => m.cmp.filter_for = None,
                })
                .on_dismiss(|m, _| m.cmp.filter_for = None);
            }
        });
    }
}
