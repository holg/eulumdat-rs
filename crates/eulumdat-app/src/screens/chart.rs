//! The chart digitizer (the web's "Spectrum from a chart" as a shared
//! screen): a datasheet PDF or a picture of a spectrum chart becomes a
//! relative spectrum.
//!
//! - PDF: the page drawn from its own items, ◀ ▶ through the pages; a box
//!   dragged round the chart (axis numbers included) calibrates the axis
//!   from its numbers (else the box edges' wavelengths are typed); the
//!   curves in the box are offered by colour; a colour chosen, or a tap on
//!   the curve, samples it at 1 nm.
//! - Picture: an optional box (only that part is traced), a tap on the
//!   curve (its colour, and where to follow it from), the first and last
//!   tick's wavelength (or read from the axis labels by text recognition),
//!   "Trace curve".
//!
//! The result (peaks, a small chart) is attached to the app's luminaire,
//! made the luminaire alone, or saved as IES TM-27 `.spdx` / `.spd`, marked
//! "digitized, not a measurement". Opening, a page, tracing and reading
//! labels run beside the UI.
//!
//! The same chart can give a light distribution instead ([`Light`]: a polar
//! diagram or intensity over the angle becomes an LDT), and a datasheet its
//! values ([`Data`]: flux, power, CCT, CRI, sizes … read from the text, a
//! picture's by text recognition), which fill the other two.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat_digitize::chart::{calibrate, vector_candidates, Calibration, Candidate, Rect};
use eulumdat_digitize::pdf::{PageItems, PdfFile};
use eulumdat_digitize::CurveMode;

use crate::chart::{
    self as ch, colour_at, decode_page_image, edges_calibration, image_candidates,
    nearest_candidate, sample_page, Decoded, PictureTrace, Traced,
};
use crate::ocr_reader::{OcrReader, OCR_FILES};
use crate::ui::node::{Claims, DrawOp, Space};
use crate::ui::{
    fill, key_of, Cx, Effect, Env, LinkPairs, Opt, PointerPhase, Resource, Screen, Tone, Ui,
};

/// The files the digitizer opens.
pub const CHART_FILES: [&str; 5] = [".pdf", ".png", ".jpg", ".jpeg", ".webp"];

/// A picture's longer side is traced at most this long (plenty for 1 nm).
const MAX_SIDE: u32 = 2400;

mod data;
mod light;

pub use data::Data;
pub use light::Light;

/// What the digitizer reads from the chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartKind {
    #[default]
    Spectrum,
    /// A light distribution (polar or over the angle) → an LDT.
    Light,
    /// The values the datasheet states.
    Data,
}

impl ChartKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Spectrum => "spectrum",
            Self::Light => "light",
            Self::Data => "data",
        }
    }

    pub fn of(key: &str) -> Self {
        match key {
            "light" => Self::Light,
            "data" => Self::Data,
            _ => Self::Spectrum,
        }
    }
}

/// What the digitizer works on.
#[derive(Clone)]
pub enum Source {
    Picture {
        name: String,
        width: usize,
        height: usize,
        rgba: Arc<Vec<u8>>,
        /// The file as shown (PNG or JPEG).
        shown: Arc<Vec<u8>>,
        mime: String,
    },
    Pdf {
        name: String,
        file: Arc<PdfFile>,
        pages: usize,
    },
}

impl Source {
    fn name(&self) -> &str {
        match self {
            Self::Picture { name, .. } | Self::Pdf { name, .. } => name,
        }
    }
}

/// A PDF page read: its items, its pictures decoded, the page drawn.
#[derive(Clone)]
struct Page {
    index: usize,
    items: Arc<PageItems>,
    decoded: Vec<Option<Arc<Decoded>>>,
    svg: Arc<String>,
}

/// The curves in the box and the axis they are read on.
#[derive(Clone)]
struct InBox {
    key: u64,
    calibration: Option<Calibration>,
    candidates: Vec<Candidate>,
}

/// Where a digitization goes (the project editor's "Digitize from…"): a
/// project, its luminaire a spectrum is meant for, the document read.
/// Link `project=<id>&luminaire=<item>&doc=<item>`, or `again=<item>` (a
/// spectrum of the project whose `# digitize:` line is done again).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    pub project: String,
    pub luminaire: Option<String>,
    pub document: Option<String>,
}

/// The digitizer's state.
#[derive(Clone)]
pub struct ChartDigitizer {
    /// Where the result goes (`None`: the app's luminaire, the project in
    /// use).
    pub target: Option<Target>,
    /// A document of the target's project to open (in `derive`).
    opening: Option<(String, String)>,
    /// A recorded digitization to apply once its page or picture is there.
    preset: Option<ch::Preset>,
    /// The PDF curve to choose once the box's curves are known.
    wants_colour: Option<[u8; 3]>,
    /// A chart file opened here, kept as a document of the project in use
    /// (its id: spectra from it can be digitized again).
    pub recorded: Option<String>,
    /// What is read from the chart (link `kind=spectrum|light|data`).
    pub kind: ChartKind,
    pub light: Light,
    pub data: Data,
    reading: Option<(String, String)>,
    pub source: Option<Source>,
    pub error: String,
    page: Option<Page>,
    pub page_index: usize,
    /// The page asked to be read (once).
    asked_page: Option<usize>,
    /// The box (page points or picture pixels), and where a drag began.
    pub area: Option<Rect>,
    from: Option<(f64, f64)>,
    /// Where a curve was tapped.
    pub seed: Option<(f64, f64)>,
    in_box: Option<InBox>,
    /// The PDF curve chosen (its index among the box's).
    pub choice: Option<usize>,
    /// The box edges' wavelengths when the box has no axis numbers.
    pub left_nm: f64,
    pub right_nm: f64,
    /// A picture's curve colour (tapped), first and last tick, curve kind.
    pub picked: Option<[u8; 3]>,
    pub first_nm: f64,
    pub last_nm: f64,
    pub mode: CurveMode,
    ocr: OcrReader,
    wants_ticks: bool,
    ticks_note: Option<(String, Tone)>,
    pub result: Option<Result<Traced, String>>,
    /// What `result` was sampled from (a PDF: choice, box, seed).
    sampled_key: u64,
    pub name: String,
    pub manufacturer: String,
    pub source_text: String,
    note: Option<(String, Tone)>,
}

impl Default for ChartDigitizer {
    fn default() -> Self {
        Self {
            target: None,
            opening: None,
            preset: None,
            wants_colour: None,
            recorded: None,
            kind: ChartKind::Spectrum,
            light: Light::default(),
            data: Data::default(),
            reading: None,
            source: None,
            error: String::new(),
            page: None,
            page_index: 0,
            asked_page: None,
            area: None,
            from: None,
            seed: None,
            in_box: None,
            choice: None,
            left_nm: 380.0,
            right_nm: 780.0,
            picked: None,
            first_nm: 380.0,
            last_nm: 780.0,
            mode: CurveMode::Auto,
            ocr: OcrReader::default(),
            wants_ticks: false,
            ticks_note: None,
            result: None,
            sampled_key: 0,
            name: String::new(),
            manufacturer: String::new(),
            source_text: String::new(),
            note: None,
        }
    }
}

impl ChartDigitizer {
    /// Start over with what the user did on the chart (a new page, a new
    /// file).
    fn reset_marks(&mut self) {
        self.area = None;
        self.from = None;
        self.seed = None;
        self.in_box = None;
        self.choice = None;
        self.picked = None;
        self.result = None;
        self.sampled_key = 0;
        self.light.reset();
    }

    /// A file's bytes: a PDF opened, a picture decoded (beside the UI).
    fn open_bytes(&mut self, name: String, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        self.error.clear();
        cx.spawn(
            "chart_open",
            move |job| -> Result<Source, String> {
                job.progress(0.2, "open");
                if name.to_lowercase().ends_with(".pdf") {
                    let file = PdfFile::open(&bytes).map_err(|e| e.to_string())?;
                    let pages = file.page_count();
                    return Ok(Source::Pdf {
                        name,
                        file: Arc::new(file),
                        pages,
                    });
                }
                let (w, h, rgba) = ch::decode_picture(&bytes, MAX_SIDE)?;
                // shown as it is when the shells can draw it, else as PNG
                let (shown, mime) = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                    (bytes, "image/png".to_string())
                } else if bytes.starts_with(&[0xff, 0xd8]) {
                    (bytes, "image/jpeg".to_string())
                } else {
                    use image::ImageEncoder as _;
                    let mut png = Vec::new();
                    image::codecs::png::PngEncoder::new(&mut png)
                        .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)
                        .map_err(|e| e.to_string())?;
                    (png, "image/png".to_string())
                };
                Ok(Source::Picture {
                    name,
                    width: w as usize,
                    height: h as usize,
                    rgba: Arc::new(rgba),
                    shown: Arc::new(shown),
                    mime,
                })
            },
            |m, result, cx| match result {
                Ok(source) => {
                    m.reset_marks();
                    m.data = Data::default();
                    m.page = None;
                    m.page_index = 0;
                    m.asked_page = None;
                    m.name = ch::file_stem(source.name());
                    m.manufacturer.clear();
                    m.source_text = source.name().to_string();
                    m.ticks_note = None;
                    m.source = Some(source);
                    m.note = None;
                    if let Some(p) = m.preset.clone() {
                        if matches!(m.source, Some(Source::Pdf { .. })) {
                            m.page_index = p.page;
                        } else {
                            m.apply_preset(cx);
                        }
                    }
                }
                Err(why) => {
                    let t = &cx.env.locale.ui.digitize;
                    m.error = fill(&t.failed, &[("{error}", why)]);
                }
            },
        );
    }

    /// The PDF page to show, read (and its pictures decoded) beside the UI.
    fn follow_page(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(Source::Pdf { file, name, .. }) = &self.source else {
            self.page = None;
            return;
        };
        if self.page.as_ref().map(|p| p.index) == Some(self.page_index)
            || self.asked_page == Some(self.page_index)
        {
            return;
        }
        // (asked once per page)
        self.asked_page = Some(self.page_index);
        let (file, index) = (file.clone(), self.page_index);
        let t = &cx.env.locale.ui.digitize;
        self.source_text = fill(
            &t.source_page,
            &[("{file}", name.clone()), ("{n}", (index + 1).to_string())],
        );
        cx.spawn(
            "chart_page",
            move |job| -> Result<Page, String> {
                job.progress(0.1, "page");
                let items = Arc::new(file.page(index).map_err(|e| e.to_string())?);
                let mut decoded = vec![None; items.images.len()];
                let mut urls = vec![None; items.images.len()];
                for (i, im) in items.images.iter().enumerate() {
                    job.progress(
                        0.2 + 0.7 * i as f32 / items.images.len().max(1) as f32,
                        "page",
                    );
                    if let Some((d, url)) = decode_page_image(im) {
                        decoded[i] = Some(Arc::new(d));
                        urls[i] = Some(url);
                    }
                }
                let svg = Arc::new(ch::page_svg(&items, &urls));
                Ok(Page {
                    index,
                    items,
                    decoded,
                    svg,
                })
            },
            |m, result, cx| match result {
                Ok(page) if page.index == m.page_index => {
                    m.reset_marks();
                    m.page = Some(page);
                    if m.preset.is_some() {
                        m.apply_preset(cx);
                    }
                }
                Ok(_) => {}
                Err(why) => {
                    let t = &cx.env.locale.ui.digitize;
                    m.error = fill(&t.failed, &[("{error}", why)]);
                }
            },
        );
    }

    /// The curves in the box and its axis (kept by page and box).
    fn follow_box(&mut self) {
        let (Some(page), Some(r)) = (&self.page, self.area) else {
            self.in_box = None;
            return;
        };
        let key = key_of(&(
            page.index,
            Arc::as_ptr(&page.items) as usize,
            [r.x0, r.y0, r.x1, r.y1].map(f64::to_bits),
        ));
        if self.in_box.as_ref().is_some_and(|b| b.key == key) {
            return;
        }
        let mut candidates = vector_candidates(&page.items.paths, r);
        candidates.extend(image_candidates(&page.items, &page.decoded, r));
        if let Some(c) = self.wants_colour.take() {
            if let Some(k) = candidates.iter().position(|x| x.colour == c) {
                self.choice = Some(k);
            }
        }
        self.in_box = Some(InBox {
            key,
            calibration: calibrate(&page.items.texts, r),
            candidates,
        });
        if self
            .choice
            .is_some_and(|c| c >= self.in_box.as_ref().map_or(0, |b| b.candidates.len()))
        {
            self.choice = None;
        }
    }

    /// The axis the PDF curve is read on: from the numbers, else the edges.
    fn calibration(&self) -> Option<Calibration> {
        let b = self.in_box.as_ref()?;
        b.calibration
            .clone()
            .or_else(|| edges_calibration(self.area?, self.left_nm, self.right_nm))
    }

    /// The chosen PDF curve sampled (again when choice, box, axis or click
    /// changed).
    fn follow_sample(&mut self, env: &Env) {
        let (Some(page), Some(r), Some(i)) = (&self.page, self.area, self.choice) else {
            if self.page.is_some() {
                self.result = None;
                self.sampled_key = 0;
            }
            return;
        };
        let key = key_of(&(
            self.in_box.as_ref().map_or(0, |b| b.key),
            i,
            self.seed.map(|s| [s.0, s.1].map(f64::to_bits)),
            [self.left_nm, self.right_nm].map(f64::to_bits),
        ));
        if key == self.sampled_key {
            return;
        }
        self.sampled_key = key;
        let t = &env.locale.ui.digitize;
        let (Some(cand), Some(cal)) = (
            self.in_box.as_ref().and_then(|b| b.candidates.get(i)),
            self.calibration(),
        ) else {
            self.result = None;
            return;
        };
        self.result = Some(
            sample_page(&page.items, &page.decoded, cand, &cal, r, self.seed, t)
                .ok_or_else(|| t.no_curves.clone()),
        );
    }

    /// The spectrum into the target's project: attached to its luminaire,
    /// or kept as a spectrum of its own.
    fn send_to_project(&self, ui: &mut Ui<'_, Self>, target: &Target, file: &str, text: &str) {
        let env = ui.env();
        let t = &env.locale.ui.digitize;
        let project = target.project.clone();
        let named = target.luminaire.as_ref().and_then(|id| {
            env.app.read(|s| {
                s.projects
                    .get(&project)?
                    .items
                    .iter()
                    .find(|i| &i.id == id)
                    .map(|i| (id.clone(), i.name.clone()))
            })
        });
        if let Some((item, name)) = named {
            let (project, file, text) = (project.clone(), file.to_string(), text.to_string());
            ui.button("attach", fill(&t.attach, &[("{name}", name)]))
                .primary()
                .help(&t.attach_title)
                .hook("chart-attach")
                .on_press(move |m, cx| {
                    // the luminaire in work too, when it is that one
                    let in_work = cx.env.app.read(|s| {
                        s.projects.current_id() == project
                            && s.projects.current().and_then(|p| p.active.as_deref())
                                == Some(item.as_str())
                    });
                    let done = if in_work {
                        cx.env.app.attach_spectrum(&file, &text).is_ok()
                    } else {
                        cx.env
                            .app
                            .update(|s| s.projects.attach_spectrum(&project, &item, &file, &text))
                    };
                    let t = &cx.env.locale.ui.digitize;
                    m.note = Some(if done {
                        (t.saved_note.clone(), Tone::Good)
                    } else {
                        (t.attach_title.clone(), Tone::Error)
                    });
                });
        }
        let (project, file, text) = (project.clone(), file.to_string(), text.to_string());
        ui.button("keep", &t.save_project)
            .hook("chart-keep")
            .on_press(move |m, cx| {
                let item = crate::projects::item_of(
                    &file,
                    text.as_bytes(),
                    crate::project::ItemKind::Luminaire,
                );
                cx.env.app.update(|s| s.projects.add_to(&project, item));
                m.note = Some((cx.env.locale.ui.digitize.saved_note.clone(), Tone::Good));
            });
    }

    /// A chart file opened here (not a project's own document) is kept as a
    /// document of the project in use, not the Demo, where the shell keeps
    /// projects: what is digitized from it records it, to be done again.
    fn keep_document(&mut self, name: &str, bytes: &[u8], cx: &mut Cx<'_, Self>) {
        self.recorded = None;
        if self.target.is_some() || bytes.len() > crate::project::DOCUMENT_MAX_BYTES {
            return;
        }
        let item = crate::projects::item_of(name, bytes, crate::project::ItemKind::Document);
        let id = item.id.clone();
        let kept = cx.env.app.update(|s| {
            if !s.keeps_projects || s.projects.is_demo() {
                return false;
            }
            let current = s.projects.current_id().to_string();
            s.projects.add_to(&current, item)
        });
        if kept {
            self.recorded = Some(id);
        }
    }

    /// A recorded digitization back: the box, the click, the curve's colour,
    /// a picture's ticks (and a picture is traced again).
    fn apply_preset(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(p) = self.preset.take() else {
            return;
        };
        self.area = p.rect;
        self.seed = p.seed;
        match &self.source {
            Some(Source::Pdf { .. }) => self.wants_colour = p.colour,
            Some(Source::Picture { .. }) => {
                self.picked = p.colour;
                if let Some((first, last)) = p.ticks {
                    (self.first_nm, self.last_nm) = (first, last);
                }
                // (it was traced once: a detected colour is found again)
                self.trace(cx);
            }
            None => {}
        }
    }

    /// What this digitization is, to do it again: page, box, curve, click,
    /// ticks.
    fn preset_now(&self) -> ch::Preset {
        let picture = matches!(self.source, Some(Source::Picture { .. }));
        let colour = if picture {
            self.picked
        } else {
            self.in_box
                .as_ref()
                .zip(self.choice)
                .and_then(|(b, k)| b.candidates.get(k))
                .map(|c| c.colour)
        };
        ch::Preset {
            page: self.page_index,
            rect: self.area,
            colour,
            seed: self.seed,
            ticks: picture.then_some((self.first_nm, self.last_nm)),
        }
    }

    /// Trace the picture (beside the UI).
    fn trace(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(Source::Picture {
            width,
            height,
            rgba,
            ..
        }) = &self.source
        else {
            return;
        };
        let (w, h, rgba) = (*width, *height, rgba.clone());
        let light = self.kind == ChartKind::Light;
        let (first, last) = if light {
            (self.light.first_deg, self.light.last_deg)
        } else {
            (self.first_nm, self.last_nm)
        };
        let p = PictureTrace {
            first,
            last,
            mode: self.mode,
            colour: self.picked,
            seed: self.seed,
            crop: self.area,
        };
        let t = cx.env.locale.ui.digitize.clone();
        cx.spawn(
            "chart_trace",
            move |job| {
                job.progress(0.3, "trace");
                ch::trace_picture(w, h, &rgba, &p, &t)
            },
            move |m, result, _| {
                if light {
                    m.light.traced(result);
                } else {
                    m.result = Some(result);
                }
            },
        );
    }

    /// Read the picture's x-axis labels (text recognition) for its ticks.
    fn read_ticks(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(Source::Picture {
            width,
            height,
            rgba,
            ..
        }) = &self.source
        else {
            return;
        };
        let Some(source) = self.ocr.source(cx) else {
            self.wants_ticks = true;
            let t = &cx.env.locale.ui.digitize;
            self.ticks_note = Some((t.ticks_reading.clone(), Tone::Normal));
            return;
        };
        self.wants_ticks = false;
        let (w, h, rgba, crop) = (*width, *height, rgba.clone(), self.area);
        let t = &cx.env.locale.ui.digitize;
        self.ticks_note = Some((t.ticks_reading.clone(), Tone::Normal));
        cx.spawn(
            "chart_ticks",
            move |job| {
                job.progress(0.1, "read");
                let reader = source.make()?;
                let read = ch::read_axis_ticks(&reader, w, h, &rgba, crop)?;
                Ok::<_, String>((reader, read))
            },
            |m, result, cx| {
                let t = &cx.env.locale.ui.digitize;
                match result {
                    Ok((reader, Some(r))) => {
                        m.ocr.keep(reader);
                        if m.kind == ChartKind::Light {
                            m.light.first_deg = r.first;
                            m.light.last_deg = r.last;
                        } else {
                            m.first_nm = r.first;
                            m.last_nm = r.last;
                        }
                        m.ticks_note = Some((
                            fill(
                                &t.ticks_read,
                                &[
                                    ("{first}", format!("{}", r.first)),
                                    ("{last}", format!("{}", r.last)),
                                    ("{exact}", r.exact.to_string()),
                                    ("{n}", r.read.to_string()),
                                ],
                            ),
                            Tone::Good,
                        ));
                    }
                    Ok((reader, None)) => {
                        m.ocr.keep(reader);
                        m.ticks_note = Some((t.ticks_unread.clone(), Tone::Warning));
                    }
                    Err(why) => m.ticks_note = Some((why, Tone::Error)),
                }
            },
        );
    }

    /// A tap on the chart: the curve there (PDF), or its colour and the
    /// point to follow it from (picture).
    fn tap(&mut self, x: f64, y: f64) {
        match self.kind {
            ChartKind::Data => return,
            ChartKind::Light if matches!(self.source, Some(Source::Pdf { .. })) => {
                return self.light_tap(x, y);
            }
            _ => {}
        }
        match &self.source {
            Some(Source::Picture {
                width,
                height,
                rgba,
                ..
            }) => {
                if let Some(c) = colour_at(*width, *height, rgba, x, y) {
                    self.picked = Some(c);
                    self.seed = Some((x, y));
                }
            }
            Some(Source::Pdf { .. }) => {
                let (Some(page), Some(b)) = (&self.page, &self.in_box) else {
                    return;
                };
                if let Some((k, by_pixel)) =
                    nearest_candidate(&b.candidates, x, y, Some(&page.items), &page.decoded)
                {
                    self.choice = Some(k);
                    self.seed = by_pixel.then_some((x, y));
                }
            }
            None => {}
        }
    }

    /// The chart's size: page points or picture pixels.
    fn world(&self) -> Option<[f64; 4]> {
        match &self.source {
            Some(Source::Picture { width, height, .. }) => {
                Some([0.0, 0.0, *width as f64, *height as f64])
            }
            Some(Source::Pdf { .. }) => {
                let p = self.page.as_ref()?;
                Some([0.0, 0.0, p.items.width, p.items.height])
            }
            None => None,
        }
    }
}

impl Screen for ChartDigitizer {
    const ROUTE: &'static str = "chart-digitizer";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let get = |key: &str| link.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let kind = get("kind").map_or(ChartKind::Spectrum, |v| ChartKind::of(&v));
        let mut m = Self {
            kind,
            ..Self::default()
        };
        if let Some(project) = get("project") {
            let mut document = get("doc");
            // done again: what the spectrum's `# digitize:` line recorded
            if let Some(item) = get("again") {
                let text = env.app.read(|s| {
                    let p = s.projects.get(&project)?;
                    let i = p.items.iter().find(|i| i.id == item)?;
                    Some(
                        i.spectrum
                            .as_ref()
                            .map_or_else(|| i.content.clone(), |sp| sp.text.clone()),
                    )
                });
                if let Some((doc, preset)) = text.as_deref().and_then(ch::provenance) {
                    document = document.or(doc);
                    m.preset = Some(preset);
                }
            }
            if let Some(doc) = &document {
                m.opening = Some((project.clone(), doc.clone()));
            }
            m.target = Some(Target {
                project,
                luminaire: get("luminaire"),
                document,
            });
        }
        m
    }

    fn link(&self) -> LinkPairs {
        let mut out = match self.kind {
            ChartKind::Spectrum => Vec::new(),
            kind => vec![("kind".into(), kind.key().into())],
        };
        if let Some(t) = &self.target {
            out.push(("project".into(), t.project.clone()));
            if let Some(l) = &t.luminaire {
                out.push(("luminaire".into(), l.clone()));
            }
            if let Some(d) = &t.document {
                out.push(("doc".into(), d.clone()));
            }
        }
        out
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        // a document of the project: read from the project itself
        if let Some((project, doc)) = self.opening.take() {
            let file = cx.env.app.read(|s| {
                let p = s.projects.get(&project)?;
                let i = p.items.iter().find(|i| i.id == doc)?;
                Some((i.name.clone(), i.document_bytes()))
            });
            match file {
                Some((name, Some(bytes))) => self.open_bytes(name, bytes, cx),
                _ => {
                    let t = &cx.env.locale;
                    self.error = fill(
                        &t.ui.digitize.failed,
                        &[("{error}", t.ui.messages.no_file.clone())],
                    );
                }
            }
        }
        self.follow_page(cx);
        match self.kind {
            ChartKind::Spectrum => {
                self.follow_box();
                self.follow_sample(cx.env);
            }
            ChartKind::Light => {
                self.follow_light_box();
                self.follow_light(cx.env);
            }
            ChartKind::Data => self.follow_data(cx),
        }
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        if OCR_FILES.contains(&name) {
            match self.ocr.take(name, bytes) {
                Some(Err(why)) => {
                    if self.wants_ticks {
                        self.wants_ticks = false;
                        self.ticks_note = Some((why.clone(), Tone::Error));
                    }
                    if self.data.wants_text {
                        self.data.wants_text = false;
                        let t = &cx.env.locale.ui.digitize;
                        self.data.note =
                            Some((fill(&t.data_ocr_failed, &[("{error}", why)]), Tone::Error));
                    }
                }
                Some(Ok(true)) => {
                    if self.wants_ticks {
                        self.read_ticks(cx);
                    }
                    if self.data.wants_text {
                        self.read_text(cx);
                    }
                }
                _ => {}
            }
            return;
        }
        let Some((file, token)) = self.reading.clone() else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        self.reading = None;
        if bytes.is_empty() {
            let t = &cx.env.locale;
            self.error = fill(
                &t.ui.digitize.failed,
                &[("{error}", t.ui.messages.no_file.clone())],
            );
            return;
        }
        self.keep_document(&file, &bytes, cx);
        self.open_bytes(file, bytes, cx);
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.digitize;
        let title = match self.kind {
            ChartKind::Spectrum => &t.title,
            ChartKind::Light => &t.title_ldc,
            ChartKind::Data => &t.title_data,
        };
        ui.screen()
            .title(title)
            .accept(&CHART_FILES)
            .on_file(|m, file, cx| {
                m.reading = Some((file.name.to_string(), file.token.to_string()));
                cx.effect(Effect::ReadFile {
                    token: file.token.to_string(),
                });
            });
        // from the project editor: back to it
        if let Some(target) = &self.target {
            let project = target.project.clone();
            ui.button("back", &env.locale.dashboard.project_editor.back)
                .on_press(move |_, cx| {
                    cx.effect(Effect::Navigate {
                        route: "project-editor".into(),
                        link: vec![("project".into(), project.clone())],
                    })
                });
        }
        ui.hint(&t.open_hint_any).id("hint");
        ui.file_pick("open", &t.open_any)
            .accept(&CHART_FILES)
            .hook("chart-open")
            .on_file(|m, file, cx| {
                m.reading = Some((file.name.to_string(), file.token.to_string()));
                cx.effect(Effect::ReadFile {
                    token: file.token.to_string(),
                });
            });
        if !self.error.is_empty() {
            ui.notice("error", &self.error).tone(Tone::Error);
        }
        for (slot, text) in [
            ("chart_open", &t.reading),
            ("chart_page", &t.reading),
            ("chart_trace", &t.trace),
            ("chart_data", &t.reading),
            ("chart_text", &t.data_ocr_reading),
        ] {
            if let Some(job) = ui.job(slot) {
                ui.progress(&format!("{slot}_job"), text.as_str())
                    .fraction(job.fraction.unwrap_or(0.0));
            }
        }
        let Some(source) = &self.source else {
            return;
        };
        ui.label(source.name()).id("file").tone(Tone::Muted);
        ui.choice(
            "kind",
            "",
            self.kind.key(),
            vec![
                Opt::new("spectrum", &t.kind_spectrum),
                Opt::new("light", &t.kind_ldc),
                Opt::new("data", &t.kind_data),
            ],
        )
        .segmented()
        .hook("chart-kind")
        .on_change(|m, key, _| m.kind = ChartKind::of(key));
        match (self.kind, source) {
            (ChartKind::Spectrum, Source::Pdf { pages, .. }) => {
                self.page_row(ui, *pages);
                self.pdf_controls(ui);
            }
            (ChartKind::Spectrum, Source::Picture { .. }) => self.picture_controls(ui, false),
            (ChartKind::Light, Source::Pdf { pages, .. }) => {
                self.page_row(ui, *pages);
                self.light_pdf_controls(ui);
            }
            (ChartKind::Light, Source::Picture { .. }) => {
                ui.hint(&t.ldc_picture_note).id("picture_note");
                self.picture_controls(ui, true);
            }
            (ChartKind::Data, _) => {
                self.data_view(ui);
                if let Source::Pdf { pages, .. } = source {
                    self.page_row(ui, *pages);
                }
            }
        }
        self.chart(ui);
        match self.kind {
            ChartKind::Spectrum => self.result_view(ui),
            ChartKind::Light => self.light_result(ui),
            ChartKind::Data => {}
        }
    }
}

impl ChartDigitizer {
    /// ◀ page n of m ▶
    fn page_row(&self, ui: &mut Ui<'_, Self>, pages: usize) {
        let t = &ui.locale().ui.digitize;
        ui.row(|ui| {
            ui.button("prev", "◀")
                .enabled(self.page_index > 0)
                .on_press(|m, _| m.page_index = m.page_index.saturating_sub(1));
            ui.label(fill(
                &t.page,
                &[
                    ("{n}", (self.page_index + 1).to_string()),
                    ("{total}", pages.to_string()),
                ],
            ))
            .id("page");
            ui.button("next", "▶")
                .enabled(self.page_index + 1 < pages)
                .on_press(|m, _| m.page_index += 1);
        })
        .id("pages");
    }

    fn pdf_controls(&self, ui: &mut Ui<'_, Self>) {
        let t = &ui.locale().ui.digitize;
        let Some(b) = &self.in_box else {
            ui.hint(&t.box_hint).id("box_hint");
            return;
        };
        match &b.calibration {
            Some(cal) => {
                let (lo, hi) = match (cal.x_labels.first(), cal.x_labels.last()) {
                    (Some(a), Some(z)) => (a.1, z.1),
                    _ => (0.0, 0.0),
                };
                ui.label(fill(
                    &t.axes_found,
                    &[
                        ("{from}", format!("{lo:.0}")),
                        ("{to}", format!("{hi:.0}")),
                        ("{n}", cal.x_labels.len().to_string()),
                    ],
                ))
                .id("axes")
                .tone(Tone::Good)
                .fact("from", format!("{lo:.0}"))
                .fact("to", format!("{hi:.0}"));
            }
            None => {
                ui.hint(&t.axes_missing).id("axes_missing");
                ui.row(|ui| {
                    ui.number("left_nm", &t.left_nm, self.left_nm)
                        .range(100.0..=3000.0)
                        .decimals(0)
                        .on_change(|m, v, _| m.left_nm = v);
                    ui.number("right_nm", &t.right_nm, self.right_nm)
                        .range(100.0..=3000.0)
                        .decimals(0)
                        .on_change(|m, v, _| m.right_nm = v);
                })
                .id("edges");
            }
        }
        if b.candidates.is_empty() {
            ui.notice("no_curves", &t.no_curves).tone(Tone::Warning);
            return;
        }
        let options: Vec<Opt> = b
            .candidates
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let hex = format!("#{:02x}{:02x}{:02x}", c.colour[0], c.colour[1], c.colour[2]);
                Opt::new(format!("c{i}"), &hex).color(&hex)
            })
            .collect();
        let chosen = self.choice.map(|i| format!("c{i}")).unwrap_or_default();
        ui.choice("colours", &t.curves, &chosen, options)
            .chips()
            .hook("chart-colours")
            .fact("curves", b.candidates.len())
            .on_change(|m, key, _| {
                m.choice = key.strip_prefix('c').and_then(|i| i.parse().ok());
                m.seed = None;
            });
        ui.hint(&t.pick_hint).id("pick_hint");
    }

    /// A picture's ticks (wavelengths, or angles for a light distribution),
    /// the curve's kind and colour, "Trace curve".
    fn picture_controls(&self, ui: &mut Ui<'_, Self>, angles: bool) {
        let env = ui.env();
        let t = &env.locale.ui.digitize;
        if !angles {
            ui.hint(&t.image_hint).id("image_hint");
        }
        let reading = ui.job("chart_ticks").is_some();
        ui.row(|ui| {
            if angles {
                ui.number("first_deg", &t.first_angle, self.light.first_deg)
                    .range(-180.0..=360.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.light.first_deg = v);
                ui.number("last_deg", &t.last_angle, self.light.last_deg)
                    .range(-180.0..=360.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.light.last_deg = v);
            } else {
                ui.number("first_nm", &t.first_tick, self.first_nm)
                    .range(100.0..=3000.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.first_nm = v);
                ui.number("last_nm", &t.last_tick, self.last_nm)
                    .range(100.0..=3000.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.last_nm = v);
            }
            ui.button("ticks", &t.ticks_button)
                .enabled(!reading)
                .hook("chart-ticks")
                .on_press(|m, cx| m.read_ticks(cx));
        })
        .wrap()
        .id("ticks_row");
        if let Some((text, tone)) = &self.ticks_note {
            ui.label(text).id("ticks_note").tone(*tone);
        }
        let mode = match self.mode {
            CurveMode::Auto => "auto",
            CurveMode::Fill => "fill",
            CurveMode::Line => "line",
        };
        ui.row(|ui| {
            ui.choice(
                "mode",
                &t.mode,
                mode,
                vec![
                    Opt::new("auto", &t.mode_auto),
                    Opt::new("fill", &t.mode_fill),
                    Opt::new("line", &t.mode_line),
                ],
            )
            .segmented()
            .on_change(|m, key, _| {
                m.mode = match key {
                    "fill" => CurveMode::Fill,
                    "line" => CurveMode::Line,
                    _ => CurveMode::Auto,
                }
            });
            let colour = match self.picked {
                Some(_) => &t.colour_picked,
                None => &t.colour_any,
            };
            ui.label(colour).id("colour").fact(
                "picked",
                self.picked
                    .map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
                    .unwrap_or_default(),
            );
            if self.area.is_some() {
                ui.button("whole", &t.box_clear)
                    .on_press(|m, _| m.area = None);
            }
        })
        .wrap()
        .id("mode_row");
        let tracing = ui.job("chart_trace").is_some();
        ui.button("trace", &t.trace)
            .primary()
            .enabled(!tracing)
            .hook("chart-trace")
            .on_press(|m, cx| m.trace(cx));
    }

    /// The chart: the page or the picture, the box and the tapped point.
    fn chart(&self, ui: &mut Ui<'_, Self>) {
        let Some(world) = self.world() else {
            return;
        };
        let base = match &self.source {
            Some(Source::Pdf { .. }) => {
                let Some(page) = &self.page else {
                    return;
                };
                let svg = page.svg.clone();
                let key = key_of(&(page.index, Arc::as_ptr(&page.svg) as usize));
                ui.resource("page", key, move |_, _| Resource::svg(svg.as_str()))
            }
            Some(Source::Picture { shown, mime, .. }) => {
                let (shown, mime) = (shown.clone(), mime.clone());
                let key = key_of(&(Arc::as_ptr(&shown) as usize, shown.len()));
                ui.resource("picture", key, move |_, _| {
                    Resource::bytes(mime.clone(), shown.to_vec())
                })
            }
            None => return,
        };
        let mut ops = Vec::new();
        if let Some(r) = self.area {
            ops.push(DrawOp::Path {
                points: vec![[r.x0, r.y0], [r.x1, r.y0], [r.x1, r.y1], [r.x0, r.y1]],
                closed: true,
                stroke: "#2563eb".into(),
                fill: "#2563eb14".into(),
                width: 1.5,
                width_in: Space::Px,
                dash: vec![6.0, 4.0],
            });
        }
        // the chosen vector curves, drawn over the page
        let chosen: Vec<(&Candidate, &str)> = match self.kind {
            ChartKind::Spectrum => self
                .in_box
                .as_ref()
                .zip(self.choice)
                .and_then(|(b, i)| b.candidates.get(i))
                .map(|c| vec![(c, "#f97316")])
                .unwrap_or_default(),
            ChartKind::Light => self
                .light
                .found
                .as_ref()
                .map(|b| {
                    [
                        (self.light.first, "#f97316"),
                        (self.light.second, "#16a34a"),
                    ]
                    .into_iter()
                    .filter_map(|(i, colour)| Some((b.candidates.get(i?)?, colour)))
                    .collect()
                })
                .unwrap_or_default(),
            ChartKind::Data => Vec::new(),
        };
        for (c, colour) in chosen {
            if let eulumdat_digitize::chart::CurveSource::Vector(lines) = &c.source {
                for line in lines {
                    ops.push(DrawOp::Path {
                        points: line.iter().map(|p| [p.0, p.1]).collect(),
                        closed: false,
                        stroke: colour.into(),
                        fill: String::new(),
                        width: 3.0,
                        width_in: Space::Px,
                        dash: Vec::new(),
                    });
                }
            }
        }
        // a value of the datasheet where it stands
        if let Some((page, r)) = self.data.mark.filter(|_| self.kind == ChartKind::Data) {
            let here = match &self.source {
                Some(Source::Pdf { .. }) => page == self.page_index,
                _ => true,
            };
            if here {
                ops.push(DrawOp::Path {
                    points: vec![[r.x0, r.y0], [r.x1, r.y0], [r.x1, r.y1], [r.x0, r.y1]],
                    closed: true,
                    stroke: "#dc2626".into(),
                    fill: "#dc262622".into(),
                    width: 2.0,
                    width_in: Space::Px,
                    dash: Vec::new(),
                });
            }
        }
        if let Some((x, y)) = self.seed {
            ops.push(DrawOp::Circle {
                at: [x, y],
                r: 5.0,
                r_in: Space::Px,
                stroke: "#111827".into(),
                fill: "#f97316".into(),
            });
        }
        let graphic = ui.graphic("chart", world);
        let graphic = match &self.source {
            Some(Source::Picture { .. }) => graphic.image(base),
            _ => graphic.base(base),
        };
        graphic
            .overlay(ops)
            .zoom()
            .claims(Claims::All)
            .cursor("crosshair")
            .height(560.0)
            .hook("chart-picture")
            .fact("box", self.area.is_some())
            .on_pointer(|m, p, _| match p.phase {
                // (the values are chosen in their list, the chart only shows them)
                _ if m.kind == ChartKind::Data => {}
                PointerPhase::Down => {
                    m.from = Some((p.x, p.y));
                }
                PointerPhase::Move => {
                    if let Some((x, y)) = m.from {
                        m.area = Some(Rect::new(
                            (x.min(p.x), y.min(p.y)),
                            (x.max(p.x), y.max(p.y)),
                        ));
                    }
                }
                PointerPhase::Up => {
                    if let Some((x, y)) = m.from.take() {
                        let r = Rect::new((x.min(p.x), y.min(p.y)), (x.max(p.x), y.max(p.y)));
                        // a press without a drag is a tap
                        if r.width() * p.px_per_unit.max(1e-6) < 4.0
                            && r.height() * p.px_per_unit.max(1e-6) < 4.0
                        {
                            m.tap(p.x, p.y);
                        } else {
                            m.area = Some(r);
                            m.choice = None;
                            m.seed = None;
                            m.light.first = None;
                            m.light.second = None;
                            m.light.active = 0;
                        }
                    }
                }
                PointerPhase::Tap => m.tap(p.x, p.y),
                PointerPhase::Cancel => m.from = None,
                PointerPhase::DoubleTap => {}
            });
    }

    /// The traced spectrum: its chart, summary and peaks, its names, where
    /// it goes.
    fn result_view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.digitize;
        let Some(result) = &self.result else {
            return;
        };
        let traced = match result {
            Ok(tr) => tr,
            Err(why) => {
                ui.notice("result_error", why).tone(Tone::Error);
                return;
            }
        };
        let key = key_of(&(
            traced
                .wavelengths
                .iter()
                .map(|w| w.to_bits())
                .collect::<Vec<_>>(),
            traced
                .values
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
        ));
        ui.group("result", |ui| {
            let svg = ch::preview_svg(traced);
            ui.svg("preview", (600.0, 220.0), key, move |_, _| {
                Resource::svg(svg.clone())
            })
            .height(220.0);
            ui.label(&traced.summary)
                .id("summary")
                .fact("values", traced.wavelengths.len());
            let peaks = if traced.peaks.is_empty() {
                t.no_peaks.clone()
            } else {
                fill(&t.peaks, &[("{peaks}", traced.peaks.clone())])
            };
            ui.label(peaks).id("peaks");
            for (i, note) in traced.notes.iter().enumerate() {
                ui.hint(note).id(&format!("note{i}"));
            }
            ui.grid(220.0, |ui| {
                ui.text("name", &t.name, &self.name)
                    .on_change(|m, v, _| m.name = v.to_string());
                ui.text("manufacturer", &t.manufacturer, &self.manufacturer)
                    .on_change(|m, v, _| m.manufacturer = v.to_string());
                ui.text("source", &t.source, &self.source_text)
                    .on_change(|m, v, _| m.source_text = v.to_string());
            })
            .id("fields");
            ui.hint(&t.saved_note).id("saved_note");
            let base = ch::safe_file_name(&self.name);
            let today = (!env.today.is_empty()).then(|| env.today.clone());
            let spdx = ch::spdx_text(
                traced,
                &self.name,
                &self.manufacturer,
                &self.source_text,
                today,
            );
            // (from a project's document: the record to do it again)
            let recorded = self
                .target
                .as_ref()
                .and_then(|t| t.document.as_deref())
                .or(self.recorded.as_deref());
            let spd = match recorded {
                Some(doc) => ch::with_provenance(
                    &ch::spd_text(traced, &self.name, &self.source_text),
                    &ch::provenance_line(Some(doc), &self.preset_now()),
                ),
                None => ch::spd_text(traced, &self.name, &self.source_text),
            };
            let files_key = key_of(&(key, &self.name, &self.manufacturer, &self.source_text));
            let spdx_res = spdx.clone().map(|text| {
                ui.resource("spdx", files_key, move |_, _| Resource::Text {
                    mime: "application/xml".into(),
                    text: text.clone(),
                })
            });
            let spd_text = spd.clone();
            let spd_res = ui.resource("spd", files_key, move |_, _| {
                Resource::text(spd_text.clone())
            });
            let luminaire = env.app.luminaire().map(|l| l.name);
            ui.row(|ui| {
                if let Some(target) = &self.target {
                    self.send_to_project(ui, target, &format!("{base}.spd"), &spd);
                } else if let Some(name) = &luminaire {
                    let (file, text) = (format!("{base}.spd"), spd.clone());
                    ui.button("attach", fill(&t.attach, &[("{name}", name.clone())]))
                        .primary()
                        .help(&t.attach_title)
                        .hook("chart-attach")
                        .on_press(
                            move |m, cx| match cx.env.app.attach_spectrum(&file, &text) {
                                Ok(()) => {
                                    let said = cx.env.locale.ui.digitize.saved_note.clone();
                                    m.note = Some((said, Tone::Good));
                                }
                                Err(why) => m.note = Some((why, Tone::Error)),
                            },
                        );
                }
                if let Some(text) = spdx.clone() {
                    let file = format!("{base}.spdx");
                    ui.button("alone", &t.load_alone)
                        .hook("chart-alone")
                        .on_press(move |m, cx| {
                            // the spectrum alone (no light distribution)
                            match eulumdat::atla::spdx::parse(&text) {
                                Ok(data) => {
                                    let doc = eulumdat::atla::spdx::to_atla(&data);
                                    cx.env
                                        .app
                                        .set_luminaire(crate::app::Luminaire::from_doc(&file, doc));
                                    m.note = None;
                                }
                                Err(why) => m.note = Some((why.to_string(), Tone::Error)),
                            }
                        });
                }
                if let Some(res) = &spdx_res {
                    let (file, id) = (format!("{base}.spdx"), res.id.clone());
                    ui.button("save_spdx", &t.download_spdx)
                        .on_press(move |_, cx| {
                            cx.effect(Effect::SaveFile {
                                name: file.clone(),
                                mime: "application/xml".into(),
                                resource: id.clone(),
                            })
                        });
                }
                let (file, id) = (format!("{base}.spd"), spd_res.id.clone());
                ui.button("save_spd", &t.download_spd)
                    .on_press(move |_, cx| {
                        cx.effect(Effect::SaveFile {
                            name: file.clone(),
                            mime: "text/plain".into(),
                            resource: id.clone(),
                        })
                    });
            })
            .wrap()
            .id("actions");
            if let Some((text, tone)) = &self.note {
                ui.notice("note", text).tone(*tone);
            }
        })
        .hook("chart-result");
    }
}

#[cfg(test)]
mod tests;
