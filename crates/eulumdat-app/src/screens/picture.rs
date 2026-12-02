//! A chart picture's curves by their colours: the first slice of the chart
//! digitizer as a shared screen.
//!
//! The user opens a picture (the shell reads the file, its bytes come back
//! by token), it is decoded beside the UI, shown, and a box dragged on it
//! is searched for curve colours; the chosen colour's curve is traced and
//! drawn over the picture. Each step that takes time is a job in its own
//! slot: a newer box or colour replaces what was still running.
//!
//! "Read the text" reads the picture's text with the text recognition of
//! `eulumdat_digitize::ocr`: its files ([`OCR_FILES`], 21 MB) are assets of
//! the app, fetched by the shell when they are first needed; the reading
//! is a job that says how far it is and can be stopped.

use std::sync::Arc;

use eulumdat_digitize::chart::{raster_candidates, PlacedImage, Rect};
use eulumdat_digitize::ocr::{self, Ocr};

use crate::ui::node::{Claims, DrawOp, Space};
use crate::ui::{
    fill, key_of, Cx, Effect, Env, LinkPairs, Opt, PointerPhase, Resource, Screen, Tone, Ui,
};

/// How near a pixel's colour must be to the chosen one (RGB distance).
const TOLERANCE: f64 = 60.0;

/// A run of this many pixels down a column is a fill, not a line: the
/// curve is its upper edge.
const FILL_FROM: usize = 12;

/// The text recognition's files: the detection and the recognition network
/// and the dictionary. Assets of the app: a screen asks its shell for them
/// by these paths ([`Effect::Fetch`]).
pub const OCR_FILES: [&str; 3] = ["ocr/det.onnx", "ocr/rec.onnx", "ocr/dict.txt"];

/// A line of text read from the picture.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadLine {
    pub text: String,
    /// How sure the recognition is (0–1).
    pub confidence: f32,
    /// Its box on the picture (pixels: x0, y0, x1, y1).
    pub rect: [f64; 4],
}

/// The text recognition: its files as the shell brings them, then the
/// reader made of them (kept for the next picture).
#[derive(Clone, Default)]
struct Reader {
    files: [Option<Arc<Vec<u8>>>; 3],
    made: Option<Arc<Ocr>>,
    /// The files were asked for.
    asked: bool,
}

/// A picture as it was opened and as pixels.
pub struct Picture {
    pub name: String,
    /// The file as it is (what a renderer draws).
    pub mime: String,
    pub file: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// RGBA, row 0 at the top.
    pub pixels: Vec<u8>,
}

/// A curve colour found in the box.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub rgb: [u8; 3],
    /// Share of the box's width the colour covers (0–1).
    pub coverage: f64,
}

impl Found {
    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.rgb[0], self.rgb[1], self.rgb[2])
    }
}

/// The screen's state.
#[derive(Clone, Default)]
pub struct PictureColours {
    /// The file that was picked: its name and token.
    pub file: Option<(String, String)>,
    pub picture: Option<Arc<Picture>>,
    /// Why the file could not be shown.
    pub error: String,
    /// The box on the picture (pixels: x0, y0, x1, y1).
    pub area: Option<[f64; 4]>,
    /// Where the drag of a box began.
    from: Option<[f64; 2]>,
    pub colours: Vec<Found>,
    pub chosen: Option<usize>,
    /// The chosen colour's curve (picture pixels, left to right).
    pub curve: Vec<[f64; 2]>,
    reader: Reader,
    /// The text is wanted: it is read when the recognition's files are there.
    wants_text: bool,
    /// The lines read from the picture (`None`: not read).
    pub lines: Option<Vec<ReadLine>>,
    /// How long the reading took (s).
    pub read_secs: f64,
    /// Why the text could not be read.
    pub text_error: String,
}

/// A file's bytes as a picture.
pub fn decode(name: &str, file: Vec<u8>) -> Result<Picture, String> {
    let format = image::guess_format(&file).map_err(|e| e.to_string())?;
    let decoded = image::load_from_memory_with_format(&file, format).map_err(|e| e.to_string())?;
    let rgba = decoded.to_rgba8();
    Ok(Picture {
        name: name.to_string(),
        mime: format.to_mime_type().to_string(),
        width: rgba.width(),
        height: rgba.height(),
        pixels: rgba.into_raw(),
        file,
    })
}

/// The curve colours inside `area`.
pub fn colours_in(picture: &Picture, area: [f64; 4]) -> Vec<Found> {
    let placed = PlacedImage {
        x0: 0.0,
        y0: 0.0,
        x1: f64::from(picture.width),
        y1: f64::from(picture.height),
        width: picture.width as usize,
        height: picture.height as usize,
        rgba: &picture.pixels,
    };
    let rect = Rect::new((area[0], area[1]), (area[2], area[3]));
    raster_candidates(&placed, 0, rect)
        .into_iter()
        .map(|c| Found {
            rgb: c.colour,
            coverage: c.coverage,
        })
        .collect()
}

/// The curve of `rgb` inside `area`: per pixel column the topmost run of
/// pixels of that colour, its middle for a line, its upper edge for a fill
/// (a run of 12 pixels or more).
pub fn trace(picture: &Picture, area: [f64; 4], rgb: [u8; 3]) -> Vec<[f64; 2]> {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let (x0, x1) = (area[0].max(0.0) as usize, (area[2].ceil() as usize).min(w));
    let (y0, y1) = (area[1].max(0.0) as usize, (area[3].ceil() as usize).min(h));
    let near = |x: usize, y: usize| {
        let p = &picture.pixels[(y * w + x) * 4..(y * w + x) * 4 + 4];
        let d: f64 = (0..3)
            .map(|i| (f64::from(p[i]) - f64::from(rgb[i])).powi(2))
            .sum();
        p[3] >= 96 && d.sqrt() <= TOLERANCE
    };
    let mut curve = Vec::new();
    for x in x0..x1 {
        let Some(top) = (y0..y1).find(|y| near(x, *y)) else {
            continue;
        };
        let end = (top..y1).take_while(|y| near(x, *y)).last().unwrap_or(top);
        let y = if end - top >= FILL_FROM {
            top as f64
        } else {
            (top + end) as f64 / 2.0 + 0.5
        };
        curve.push([x as f64 + 0.5, y]);
    }
    curve
}

impl PictureColours {
    /// Bytes of a file as the picture to work on (decoded beside the UI).
    fn open_bytes(name: String, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        cx.spawn(
            "decode",
            move |job| {
                job.progress(0.1, "decode");
                decode(&name, bytes)
            },
            |m, result, _| match result {
                Ok(picture) => {
                    m.picture = Some(Arc::new(picture));
                    m.error.clear();
                }
                Err(why) => {
                    m.picture = None;
                    m.error = why;
                }
            },
        );
    }

    /// Look for curve colours in the box (it has just been drawn).
    fn search(&mut self, cx: &mut Cx<'_, Self>) {
        self.colours.clear();
        self.chosen = None;
        self.curve.clear();
        let (Some(picture), Some(area)) = (self.picture.clone(), self.area) else {
            return;
        };
        cx.spawn(
            "colours",
            move |job| {
                job.progress(0.2, "colours");
                colours_in(&picture, area)
            },
            |m, found, cx| {
                m.colours = found;
                // the strongest one is chosen and traced at once
                if !m.colours.is_empty() {
                    m.choose(0, cx);
                }
            },
        );
    }

    /// Read the picture's text: with the reader when it is made, else its
    /// files are asked for first and the reading starts when they are there.
    fn read_text(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(picture) = self.picture.clone() else {
            return;
        };
        self.text_error.clear();
        self.lines = None;
        let made = self.reader.made.clone();
        if made.is_none() && self.reader.files.iter().any(Option::is_none) {
            self.wants_text = true;
            if !self.reader.asked {
                self.reader.asked = true;
                for file in OCR_FILES {
                    cx.effect(Effect::Fetch {
                        id: file.into(),
                        url: file.into(),
                    });
                }
            }
            return;
        }
        self.wants_text = false;
        let files = self.reader.files.clone();
        cx.spawn(
            "text",
            move |job| -> Result<(Arc<Ocr>, Vec<ReadLine>, f64), String> {
                let reader = match made {
                    Some(reader) => reader,
                    None => {
                        job.progress(0.02, "load");
                        let [Some(det), Some(rec), Some(dict)] = files else {
                            return Err("files missing".into());
                        };
                        let dict = String::from_utf8_lossy(&dict).into_owned();
                        Arc::new(Ocr::new(det.to_vec(), rec.to_vec(), &dict)?)
                    }
                };
                job.progress(0.1, "read");
                let lines = reader.read_with(
                    ocr::Picture {
                        data: &picture.pixels,
                        width: picture.width as usize,
                        height: picture.height as usize,
                        channels: 4,
                    },
                    |done, of| {
                        job.progress(0.2 + 0.8 * done as f32 / of.max(1) as f32, "read");
                        !job.cancelled()
                    },
                )?;
                let lines = lines
                    .into_iter()
                    .map(|l| ReadLine {
                        text: l.text,
                        confidence: l.confidence,
                        rect: [
                            f64::from(l.x0),
                            f64::from(l.y0),
                            f64::from(l.x1),
                            f64::from(l.y1),
                        ],
                    })
                    .collect();
                Ok((reader, lines, job.seconds()))
            },
            |m, result, _| match result {
                Ok((reader, lines, secs)) => {
                    // the reader stays for the next picture; its files go
                    m.reader.made = Some(reader);
                    m.reader.files = Default::default();
                    m.lines = Some(lines);
                    m.read_secs = secs;
                }
                Err(why) => m.text_error = why,
            },
        );
    }

    /// The lines that were read, one per line.
    pub fn text(&self) -> String {
        self.lines
            .iter()
            .flatten()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn choose(&mut self, index: usize, cx: &mut Cx<'_, Self>) {
        let (Some(picture), Some(area), Some(found)) =
            (self.picture.clone(), self.area, self.colours.get(index))
        else {
            return;
        };
        self.chosen = Some(index);
        let rgb = found.rgb;
        cx.spawn(
            "trace",
            move |job| {
                job.progress(0.5, "trace");
                trace(&picture, area, rgb)
            },
            |m, curve, _| m.curve = curve,
        );
    }
}

impl Screen for PictureColours {
    const ROUTE: &'static str = "picture-colours";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self::default()
    }

    fn bytes(&mut self, name: &str, bytes: Vec<u8>, cx: &mut Cx<'_, Self>) {
        // a file of the text recognition
        if let Some(i) = OCR_FILES.iter().position(|f| *f == name) {
            if bytes.is_empty() {
                // the shell has none: nothing to read with
                self.reader.asked = false;
                self.reader.files = Default::default();
                if self.wants_text {
                    self.wants_text = false;
                    self.text_error = format!("{name} is missing");
                }
                return;
            }
            self.reader.files[i] = Some(Arc::new(bytes));
            if self.wants_text && self.reader.files.iter().all(Option::is_some) {
                self.read_text(cx);
            }
            return;
        }
        // the file that was picked last, and nothing else
        let Some((file, token)) = &self.file else {
            return;
        };
        if name != format!("file:{token}") {
            return;
        }
        if bytes.is_empty() {
            self.error = "the file could not be read".into();
            return;
        }
        Self::open_bytes(file.clone(), bytes, cx);
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let d = &ui.locale().ui.digitize;
        ui.screen().title(&d.title);
        ui.row(|ui| {
            ui.file_pick("open", &d.open_button)
                .accept(&[".png", ".jpg", ".jpeg"])
                .on_file(|m, file, cx| {
                    m.file = Some((file.name.to_string(), file.token.to_string()));
                    m.picture = None;
                    m.area = None;
                    m.colours.clear();
                    m.chosen = None;
                    m.curve.clear();
                    m.error.clear();
                    m.lines = None;
                    m.text_error.clear();
                    m.wants_text = false;
                    cx.cancel("text");
                    cx.effect(Effect::ReadFile {
                        token: file.token.to_string(),
                    });
                });
            if let Some(picture) = &self.picture {
                ui.hint(format!(
                    "{} · {} × {}",
                    picture.name, picture.width, picture.height
                ))
                .id("name");
                let reading = self.wants_text || ui.job("text").is_some();
                ui.button("read", &d.data_ocr_button)
                    .enabled(!reading)
                    .on_press(|m, cx| m.read_text(cx));
            }
        })
        .wrap()
        .id("bar");
        // the text being read: its files first, then line by line
        let text_job = ui.job("text");
        if self.wants_text || text_job.is_some() {
            let loading = text_job.as_ref().is_none_or(|j| j.phase == "load");
            let line = ui
                .progress(
                    "reading",
                    if loading {
                        &d.data_ocr_loading
                    } else {
                        &d.data_ocr_reading
                    },
                )
                .on_cancel(|m, cx| {
                    m.wants_text = false;
                    cx.cancel("text");
                });
            if let Some(fraction) = text_job.and_then(|j| j.fraction) {
                line.fraction(fraction);
            }
        }
        if !self.text_error.is_empty() {
            ui.notice(
                "text_error",
                fill(&d.data_ocr_failed, &[("{error}", self.text_error.clone())]),
            )
            .tone(Tone::Error);
        }
        // what is being worked on, if anything
        for (slot, text) in [
            ("decode", &d.reading),
            ("colours", &d.trace),
            ("trace", &d.trace),
        ] {
            if let Some(job) = ui.job(slot) {
                ui.progress("working", text)
                    .fraction(job.fraction.unwrap_or(0.0));
                break;
            }
        }
        if !self.error.is_empty() {
            ui.notice("error", fill(&d.failed, &[("{error}", self.error.clone())]))
                .tone(Tone::Error);
        }
        let Some(picture) = self.picture.clone() else {
            ui.hint(&d.box_hint).id("hint");
            return;
        };
        let (w, h) = (f64::from(picture.width), f64::from(picture.height));
        let base = ui.resource(
            "file",
            key_of(&(picture.file.len(), &picture.name)),
            |m, _| match &m.picture {
                Some(p) => Resource::bytes(p.mime.clone(), p.file.clone()),
                None => Resource::text(""),
            },
        );
        let mut ops = Vec::new();
        if let Some([x0, y0, x1, y1]) = self.area {
            ops.push(DrawOp::Path {
                points: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                closed: true,
                stroke: "#2563eb".into(),
                fill: "#2563eb1f".into(),
                width: 1.5,
                width_in: Space::Px,
                dash: vec![5.0, 3.0],
            });
        }
        if let (Some(found), false) = (
            self.chosen.and_then(|i| self.colours.get(i)),
            self.curve.is_empty(),
        ) {
            // the curve that was read, in the colour's opposite so it shows
            // on its own line
            let [r, g, b] = found.rgb;
            ops.push(DrawOp::Path {
                points: self.curve.clone(),
                closed: false,
                stroke: format!("#{:02x}{:02x}{:02x}", 255 - r, 255 - g, 255 - b),
                fill: String::new(),
                width: 1.5,
                width_in: Space::Px,
                dash: Vec::new(),
            });
        }
        // the lines that were read, where they stand
        for line in self.lines.iter().flatten() {
            let [x0, y0, x1, y1] = line.rect;
            ops.push(DrawOp::Path {
                points: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                closed: true,
                stroke: "#16a34a".into(),
                fill: "#16a34a14".into(),
                width: 1.0,
                width_in: Space::Px,
                dash: Vec::new(),
            });
        }
        ui.graphic("picture", [0.0, 0.0, w, h])
            .image(base)
            .overlay(ops)
            .zoom()
            .claims(Claims::Drag)
            .cursor("crosshair")
            .alt(&picture.name)
            .height(460.0)
            .fact("curve", self.curve.len())
            .fact("lines", self.lines.as_ref().map_or(0, Vec::len))
            .on_pointer(move |m, p, cx| {
                let at = [p.x.clamp(0.0, w), p.y.clamp(0.0, h)];
                match p.phase {
                    PointerPhase::Down => {
                        m.from = Some(at);
                        m.area = None;
                    }
                    PointerPhase::Move | PointerPhase::Up => {
                        let Some(from) = m.from else {
                            return;
                        };
                        m.area = Some([
                            from[0].min(at[0]),
                            from[1].min(at[1]),
                            from[0].max(at[0]),
                            from[1].max(at[1]),
                        ]);
                        if p.phase == PointerPhase::Up {
                            m.from = None;
                            m.search(cx);
                        }
                    }
                    PointerPhase::Cancel => {
                        m.from = None;
                        m.area = None;
                    }
                    _ => {}
                }
            });
        if self.area.is_none() {
            ui.hint(&d.box_hint).id("hint");
        } else if !self.colours.is_empty() {
            let options = self
                .colours
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    Opt::new(i.to_string(), format!("{:.0} %", c.coverage * 100.0)).color(c.hex())
                })
                .collect();
            let chosen = self.chosen.map(|i| i.to_string()).unwrap_or_default();
            ui.choice("colour", &d.curves, &chosen, options)
                .chips()
                .on_change(|m, key, cx| {
                    if let Ok(i) = key.parse::<usize>() {
                        m.choose(i, cx);
                    }
                });
        } else if ui.job("colours").is_none() && self.from.is_none() {
            ui.notice("none", &d.no_curves).tone(Tone::Warning);
        }
        if let Some(lines) = &self.lines {
            ui.column(|ui| {
                ui.row(|ui| {
                    ui.label(fill(
                        &d.data_ocr_done,
                        &[
                            ("{n}", lines.len().to_string()),
                            (
                                "{s}",
                                crate::ui::fmt::number(self.read_secs, 1, ui.env().decimal_comma),
                            ),
                        ],
                    ))
                    .id("read_done");
                    if !lines.is_empty() {
                        let copy = &ui.locale().ui.data_table.copy_to_clipboard;
                        ui.button("copy_text", copy)
                            .on_press(|m, cx| cx.effect(Effect::CopyText { text: m.text() }));
                    }
                })
                .wrap()
                .id("read_bar");
                if !lines.is_empty() {
                    ui.mono(self.text()).id("lines");
                    ui.hint(&d.data_ocr_note).id("read_note");
                }
            })
            .id("text");
        }
    }
}

#[cfg(test)]
mod tests;
