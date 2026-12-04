//! The chart digitizer's "Data": the luminaire data a datasheet states,
//! read from a PDF's text, or from a picture by text recognition
//! (`eulumdat_digitize::datasheet`: the units and labels decide, nothing
//! guesses). One value is chosen per field (the best ranked first); a value
//! chosen shows where it stands. The chosen values fill the light
//! distribution (name, manufacturer, flux, power, CCT, CRI, sizes,
//! article) or the spectrum's names.

use std::collections::BTreeMap;
use std::sync::Arc;

use eulumdat_digitize::chart::Rect;
use eulumdat_digitize::datasheet::{self, Fact, Field, INFO};
use eulumdat_digitize::ocr::{self, Picture};

use super::{ChartDigitizer, ChartKind, Source};
use crate::ldc_chart as lc;
use crate::ui::{fill, Cx, Opt, Tone, Ui};

/// PDF pages read for values.
const MAX_PAGES: usize = 40;

/// The datasheet's values and the one chosen of each field.
#[derive(Clone, Default)]
pub struct Data {
    /// What the values were read of (the file or picture), and them.
    read_of: u64,
    pub facts: Arc<Vec<Fact>>,
    pub choice: BTreeMap<Field, usize>,
    /// Pages read.
    pub pages: usize,
    /// A value shown where it stands: (page, box).
    pub mark: Option<(usize, Rect)>,
    /// How the reading of a picture's text went.
    pub(super) note: Option<(String, Tone)>,
    /// The text recognition waits for its files.
    pub(super) wants_text: bool,
}

impl Data {
    fn set(&mut self, read_of: u64, pages: usize, facts: Vec<Fact>) {
        self.read_of = read_of;
        self.choice = lc::default_choice(&facts);
        self.facts = Arc::new(facts);
        self.pages = pages;
        self.mark = None;
    }

    /// The value chosen of a field.
    pub fn chosen(&self, f: Field) -> Option<&Fact> {
        lc::chosen(&self.facts, &self.choice, f)
    }
}

impl ChartDigitizer {
    /// What the source is, as a number (its data's address).
    fn source_key(&self) -> u64 {
        match &self.source {
            Some(Source::Pdf { file, .. }) => Arc::as_ptr(file) as usize as u64,
            Some(Source::Picture { rgba, .. }) => Arc::as_ptr(rgba) as usize as u64,
            None => 0,
        }
    }

    /// A PDF's values, read from its text once (beside the UI).
    pub(super) fn follow_data(&mut self, cx: &mut Cx<'_, Self>) {
        let key = self.source_key();
        let Some(Source::Pdf { file, .. }) = &self.source else {
            return;
        };
        if self.data.read_of == key {
            return;
        }
        // (asked once: the job's answer sets the values)
        self.data.read_of = key;
        let file = file.clone();
        cx.spawn(
            "chart_data",
            move |job| {
                job.progress(0.1, "read");
                let pages = file.page_count().min(MAX_PAGES);
                (pages, datasheet::facts_of_file(&file, MAX_PAGES))
            },
            move |m, (pages, facts), _| {
                if m.source_key() == key {
                    m.data.set(key, pages, facts);
                }
            },
        );
    }

    /// A picture's text read by text recognition (its files first), and
    /// the values in it.
    pub(super) fn read_text(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(Source::Picture {
            width,
            height,
            rgba,
            ..
        }) = &self.source
        else {
            return;
        };
        let (w, h, rgba, key) = (*width, *height, rgba.clone(), self.source_key());
        let t = &cx.env.locale.ui.digitize;
        self.data.note = Some((t.data_ocr_reading.clone(), Tone::Normal));
        let Some(source) = self.ocr.source(cx) else {
            self.data.wants_text = true;
            return;
        };
        self.data.wants_text = false;
        cx.spawn(
            "chart_text",
            move |job| {
                job.progress(0.05, "read");
                let reader = source.make()?;
                let t0 = job.seconds();
                let lines = reader.read_large(
                    Picture {
                        data: &rgba,
                        width: w,
                        height: h,
                        channels: 4,
                    },
                    |done, of| {
                        job.progress(0.1 + 0.85 * done as f32 / of.max(1) as f32, "read");
                        !job.cancelled()
                    },
                )?;
                let secs = job.seconds() - t0;
                let facts = datasheet::facts(&[(0, ocr::text_runs(&lines))], &[]);
                Ok::<_, String>((reader, lines.len(), secs, facts))
            },
            move |m, result, cx| {
                let t = &cx.env.locale.ui.digitize;
                match result {
                    Ok((reader, lines, secs, facts)) => {
                        m.ocr.keep(reader);
                        if m.source_key() == key {
                            m.data.set(key, 1, facts);
                            m.data.note = Some((
                                fill(
                                    &t.data_ocr_done,
                                    &[("{n}", lines.to_string()), ("{s}", format!("{secs:.1}"))],
                                ),
                                Tone::Good,
                            ));
                        }
                    }
                    Err(why) => {
                        m.data.note =
                            Some((fill(&t.data_ocr_failed, &[("{error}", why)]), Tone::Error))
                    }
                }
            },
        );
    }

    /// The chosen values for the light distribution (`light`) or the
    /// spectrum: names, and for the light distribution flux, power and the
    /// rest; that part is shown then.
    pub fn use_data(&mut self, light: bool) {
        let text = |f: Field| self.data.chosen(f).map(|x| x.value.text());
        if let Some(n) = text(Field::ProductName) {
            self.name = n;
        }
        if let Some(m) = text(Field::Manufacturer) {
            self.manufacturer = m;
        }
        if light {
            let num = |f: Field| self.data.chosen(f).and_then(|x| x.value.number());
            if let Some(v) = num(Field::LuminousFlux) {
                self.light.lamp_lm = v;
            }
            if let Some(v) = num(Field::Power) {
                self.light.watts = v;
            }
            self.light.extras = lc::extras(&self.data.facts, &self.data.choice);
            self.kind = ChartKind::Light;
        } else {
            self.kind = ChartKind::Spectrum;
        }
        self.data.mark = None;
    }

    /// The values found, one row of choices per field, and what they fill.
    pub(super) fn data_view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.digitize;
        ui.hint(&t.data_hint).id("data_hint");
        let picture = matches!(self.source, Some(Source::Picture { .. }));
        let reading = ui.job("chart_text").is_some() || ui.job("chart_data").is_some();
        if picture {
            ui.button("read_text", &t.data_ocr_button)
                .enabled(!reading)
                .hook("chart-data-read")
                .on_press(|m, cx| m.read_text(cx));
        }
        if let Some((text, tone)) = &self.data.note {
            ui.label(text).id("data_read").tone(*tone);
        }
        let facts = &self.data.facts;
        if facts.is_empty() {
            // (read, and nothing in it)
            if self.data.read_of != 0 && !reading {
                ui.hint(&t.data_none).id("data_none");
            }
            return;
        }
        ui.label(fill(
            &t.data_found,
            &[
                ("{n}", facts.len().to_string()),
                ("{pages}", self.data.pages.to_string()),
            ],
        ))
        .id("data_count")
        .fact("values", facts.len());
        ui.group("values", |ui| {
            for (field, idx) in lc::groups(facts) {
                let options: Vec<Opt> = idx
                    .iter()
                    .map(|&i| {
                        let f = &facts[i];
                        let unit = field.unit();
                        let label = if unit.is_empty() {
                            f.value.text()
                        } else {
                            format!("{} {unit}", f.value.text())
                        };
                        Opt::new(format!("v{i}"), label)
                    })
                    .collect();
                let chosen = self
                    .data
                    .choice
                    .get(&field)
                    .map(|i| format!("v{i}"))
                    .unwrap_or_default();
                let value = self
                    .data
                    .chosen(field)
                    .map(|f| f.value.text())
                    .unwrap_or_default();
                ui.choice(field.key(), lc::field_name(t, field), &chosen, options)
                    .chips()
                    .fact("value", value)
                    .on_change(move |m, key, _| {
                        let Some(i) = key.strip_prefix('v').and_then(|i| i.parse().ok()) else {
                            return;
                        };
                        m.data.choice.insert(field, i);
                        // where it stands (the document information has no place)
                        let at = m
                            .data
                            .facts
                            .get(i)
                            .filter(|f| f.context != INFO)
                            .map(|f| (f.page, f.rect));
                        if let Some((page, rect)) = at {
                            m.data.mark = Some((page, rect));
                            if matches!(m.source, Some(Source::Pdf { .. })) {
                                m.page_index = page;
                            }
                        }
                    });
            }
        })
        .hook("chart-data");
        ui.hint(if picture {
            &t.data_ocr_note
        } else {
            &t.data_note
        })
        .id("data_note");
        ui.row(|ui| {
            ui.button("use_ldc", &t.data_use_ldc)
                .primary()
                .hook("chart-data-use-ldc")
                .on_press(|m, _| m.use_data(true));
            ui.button("use_spectrum", &t.data_use_spectrum)
                .hook("chart-data-use-spectrum")
                .on_press(|m, _| m.use_data(false));
        })
        .wrap()
        .id("data_actions");
    }
}
