//! The chart digitizer's light distribution: a polar diagram or an
//! intensity chart over the angle (in a datasheet PDF; in a picture only
//! over the angle) becomes an LDT ([`crate::ldc_chart`]), marked as
//! digitized, not a measurement.
//!
//! PDF: the box finds the frame (polar rings and their numbers, or angle
//! numbers), its curves are offered by colour in two rows, C0–C180 and the
//! optional C90–C270 (a tap on the page fills the row asked for). Picture:
//! the first and last tick as angles, "Trace curve" (one curve, relative).
//! The unit (automatic from the chart's words), the lamp's flux and power,
//! name, manufacturer and source make the LDT.

use crate::app::CandelabraExt;
use std::sync::Arc;

use eulumdat_digitize::chart::{sample_raster_absolute, Candidate, CurveSource};
use eulumdat_digitize::ldc::{self, HalfPlanes, LdcFrame, Unit};

use super::{ChartDigitizer, Source};
use crate::chart::{image_candidates, nearest_candidate, placed, COLOUR_TOLERANCE};
use crate::ldc_chart::{self as lc, LdcBuilt, LdcCurves, LdtExtras, LdtMeta, UnitHint};
use crate::ui::{fill, key_of, Effect, Env, Opt, Resource, Tone, Ui};

/// The frame in the box and its curves (kept by page and box).
#[derive(Clone)]
pub(super) struct LdcBox {
    key: u64,
    pub(super) frame: Option<LdcFrame>,
    pub(super) candidates: Vec<Candidate>,
    hint: UnitHint,
}

/// The light distribution's state.
#[derive(Clone)]
pub struct Light {
    pub(super) found: Option<LdcBox>,
    /// The curve of C0–C180 and of C90–C270 (indices among the box's).
    pub first: Option<usize>,
    pub second: Option<usize>,
    /// What a tap on the page picks: C0–C180 (0) or C90–C270 (1).
    pub active: u8,
    /// `auto`, `relative`, `cdklm` or `cd`.
    pub unit: String,
    /// The lamp's flux (0: not given; the LDT then says 1000 lm) and power.
    pub lamp_lm: f64,
    pub watts: f64,
    /// What the datasheet's values give besides (CCT, CRI, sizes, article).
    pub extras: LdtExtras,
    /// A picture's first and last tick (degrees).
    pub first_deg: f64,
    pub last_deg: f64,
    /// A picture traced for its light distribution, counted.
    pub(super) picture: Option<Result<LdcCurves, String>>,
    pub(super) picture_rev: u64,
    /// The LDT built, and what it was built of.
    pub(super) built: Option<(u64, Result<LdcBuilt, String>)>,
    pub(super) note: Option<(String, Tone)>,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            found: None,
            first: None,
            second: None,
            active: 0,
            unit: "auto".into(),
            lamp_lm: 0.0,
            watts: 0.0,
            extras: LdtExtras::default(),
            first_deg: -90.0,
            last_deg: 90.0,
            picture: None,
            picture_rev: 0,
            built: None,
            note: None,
        }
    }
}

impl Light {
    /// Start over with the curves (a new box, page or file).
    pub(super) fn reset(&mut self) {
        self.found = None;
        self.first = None;
        self.second = None;
        self.active = 0;
        self.picture = None;
        self.built = None;
        self.note = None;
    }

    /// The LDT built of the curves, when there is one.
    pub fn built(&self) -> Option<&Result<LdcBuilt, String>> {
        self.built.as_ref().map(|b| &b.1)
    }

    /// A picture traced: its one curve over the angle.
    pub(super) fn traced(&mut self, result: Result<crate::chart::Traced, String>) {
        self.picture = Some(result.map(|tr| LdcCurves {
            first: ldc::cartesian_half_planes(&tr.wavelengths, &tr.values),
            second: None,
        }));
        self.picture_rev += 1;
    }
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

impl ChartDigitizer {
    /// The frame in the box: polar rings or angle numbers, and its curves.
    pub(super) fn follow_light_box(&mut self) {
        let (Some(page), Some(r)) = (&self.page, self.area) else {
            self.light.found = None;
            return;
        };
        let key = key_of(&(
            page.index,
            Arc::as_ptr(&page.items) as usize,
            [r.x0, r.y0, r.x1, r.y1].map(f64::to_bits),
        ));
        if self.light.found.as_ref().is_some_and(|b| b.key == key) {
            return;
        }
        let frame = ldc::frame(&page.items.paths, &page.items.texts, r);
        let mut candidates = Vec::new();
        if let Some(f) = &frame {
            candidates = ldc::candidates(&page.items.paths, r, f);
            candidates.extend(image_candidates(&page.items, &page.decoded, r));
        }
        // polar rings always have a scale, a Cartesian chart when its y
        // numbers were read; the words in the box tell which unit
        let hint = UnitHint {
            polar: matches!(frame, Some(LdcFrame::Polar(_))),
            has_scale: match &frame {
                Some(LdcFrame::Polar(_)) => true,
                Some(LdcFrame::Cartesian(c)) => c.y.is_some(),
                None => false,
            },
            texts: page
                .items
                .texts
                .iter()
                .filter(|t| {
                    let (x, y) = t.centre();
                    r.contains(x, y)
                })
                .map(|t| t.text.clone())
                .collect(),
        };
        let n = candidates.len();
        self.light.found = Some(LdcBox {
            key,
            frame,
            candidates,
            hint,
        });
        if self.light.first.is_some_and(|i| i >= n) {
            self.light.first = None;
        }
        if self.light.second.is_some_and(|i| i >= n) {
            self.light.second = None;
        }
    }

    /// A curve of the box sampled on its frame.
    fn sample_light(&self, i: usize) -> Option<HalfPlanes> {
        let (page, r) = (self.page.as_ref()?, self.area?);
        let b = self.light.found.as_ref()?;
        let (f, cand) = (b.frame.as_ref()?, b.candidates.get(i)?);
        let h = match &cand.source {
            CurveSource::Vector(_) => ldc::sample(cand, f, r),
            CurveSource::Raster { image } => {
                let im = page.items.images.get(*image)?;
                let d = page.decoded.get(*image)?.as_ref()?;
                let pl = placed(im, d);
                match f {
                    LdcFrame::Polar(p) => Some(ldc::sample_polar_raster(
                        &pl,
                        cand.colour,
                        COLOUR_TOLERANCE,
                        p,
                    )),
                    LdcFrame::Cartesian(cal) => {
                        let (a, v) =
                            sample_raster_absolute(&pl, cand.colour, COLOUR_TOLERANCE, cal, r)?;
                        Some(ldc::cartesian_half_planes(&a, &v))
                    }
                }
            }
        }?;
        (!lc::is_empty(&h)).then_some(h)
    }

    /// The curves read: a PDF's chosen ones, a picture's traced one.
    fn light_curves(&self, env: &Env) -> Option<Result<LdcCurves, String>> {
        match &self.source {
            Some(Source::Picture { .. }) => self.light.picture.clone(),
            Some(Source::Pdf { .. }) => {
                let first = self.light.first?;
                let Some(a) = self.sample_light(first) else {
                    return Some(Err(env.locale.ui.digitize.no_curves.clone()));
                };
                let b = self
                    .light
                    .second
                    .filter(|j| *j != first)
                    .and_then(|j| self.sample_light(j));
                Some(Ok(LdcCurves {
                    first: a,
                    second: b,
                }))
            }
            None => None,
        }
    }

    /// What the chart says of its unit (a picture: nothing).
    fn light_hint(&self) -> UnitHint {
        match &self.source {
            Some(Source::Pdf { .. }) => self
                .light
                .found
                .as_ref()
                .map(|b| b.hint.clone())
                .unwrap_or_default(),
            _ => UnitHint::default(),
        }
    }

    /// The unit used: the one chosen (when the chart has a scale), else
    /// what "automatic" stands for.
    pub fn light_unit(&self) -> Unit {
        let hint = self.light_hint();
        lc::unit_of(&self.light.unit)
            .filter(|_| hint.has_scale)
            .unwrap_or_else(|| lc::auto_unit(&hint, self.light.lamp_lm))
    }

    /// The LDT of the curves (built again when they or the luminaire's
    /// data changed).
    pub(super) fn follow_light(&mut self, env: &Env) {
        let key = key_of(&(
            self.light.found.as_ref().map_or(0, |b| b.key),
            self.light.first,
            self.light.second,
            self.light.picture_rev,
            matches!(self.source, Some(Source::Picture { .. })),
            self.light.unit.as_str(),
            [self.light.lamp_lm, self.light.watts].map(f64::to_bits),
            (
                self.name.as_str(),
                self.manufacturer.as_str(),
                self.source_text.as_str(),
            ),
            format!("{:?}", self.light.extras),
            env.today.as_str(),
        ));
        if self.light.built.as_ref().is_some_and(|b| b.0 == key) {
            return;
        }
        let built = match self.light_curves(env) {
            None => {
                self.light.built = None;
                return;
            }
            Some(Err(why)) => Err(why),
            Some(Ok(c)) => {
                let lm = self.light.lamp_lm;
                let name = if self.name.trim().is_empty() {
                    "luminaire"
                } else {
                    &self.name
                };
                Ok(lc::build(
                    &c,
                    self.light_unit(),
                    &LdtMeta {
                        name,
                        manufacturer: &self.manufacturer,
                        source: &self.source_text,
                        // the table is per 1000 lm; without a flux the LDT
                        // says 1000 lm
                        lamp_lm: if lm > 0.0 { lm } else { 1000.0 },
                        watts: self.light.watts,
                        today: &env.today,
                        extras: self.light.extras.clone(),
                    },
                ))
            }
        };
        self.light.built = Some((key, built));
    }

    /// A tap on the page: the curve there goes to the row asked for.
    pub(super) fn light_tap(&mut self, x: f64, y: f64) {
        let (Some(page), Some(b)) = (&self.page, &self.light.found) else {
            return;
        };
        if let Some((k, _)) =
            nearest_candidate(&b.candidates, x, y, Some(&page.items), &page.decoded)
        {
            if self.light.active == 0 {
                self.light.first = Some(k);
                self.light.active = 1;
            } else {
                self.light.second = Some(k);
            }
        }
    }

    /// The PDF's frame and its curves: what was found in the box, the two
    /// rows of curves.
    pub(super) fn light_pdf_controls(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.digitize;
        let Some(b) = &self.light.found else {
            ui.hint(&t.box_hint).id("box_hint");
            return;
        };
        match &b.frame {
            Some(LdcFrame::Polar(p)) => {
                let (lo, hi) = (
                    p.labels.first().map_or(0.0, |l| l.1),
                    p.labels.last().map_or(0.0, |l| l.1),
                );
                let line = fill(
                    &t.polar_found,
                    &[
                        ("{lo}", format!("{lo}")),
                        ("{hi}", format!("{hi}")),
                        ("{n}", p.labels.len().to_string()),
                    ],
                );
                ui.label(format!("✓ {line}"))
                    .id("frame")
                    .tone(Tone::Good)
                    .fact("frame", "polar");
            }
            Some(LdcFrame::Cartesian(c)) => {
                let (lo, hi) = (
                    c.x_labels.first().map_or(0.0, |l| l.1),
                    c.x_labels.last().map_or(0.0, |l| l.1),
                );
                let mut line = fill(
                    &t.angles_found,
                    &[
                        ("{from}", format!("{lo:.0}")),
                        ("{to}", format!("{hi:.0}")),
                        ("{n}", c.x_labels.len().to_string()),
                    ],
                );
                if let (Some(a), Some(z)) = (c.y_labels.first(), c.y_labels.last()) {
                    line.push_str(", ");
                    line.push_str(&fill(
                        &t.axes_y,
                        &[("{lo}", format!("{}", a.1)), ("{hi}", format!("{}", z.1))],
                    ));
                }
                ui.label(format!("✓ {line}"))
                    .id("frame")
                    .tone(Tone::Good)
                    .fact("frame", "cartesian");
            }
            None => {
                ui.notice("frame", &t.ldc_missing)
                    .tone(Tone::Warning)
                    .fact("frame", "none");
                return;
            }
        }
        if b.candidates.is_empty() {
            ui.notice("no_curves", &t.no_curves).tone(Tone::Warning);
            return;
        }
        let swatches = || -> Vec<Opt> {
            b.candidates
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let col = hex(c.colour);
                    Opt::new(format!("c{i}"), &col).color(&col)
                })
                .collect()
        };
        let key = |i: Option<usize>| i.map(|i| format!("c{i}")).unwrap_or_default();
        ui.choice("plane_c0", &t.plane_c0, &key(self.light.first), swatches())
            .chips()
            .hook("chart-ldc-first")
            .fact("curves", b.candidates.len())
            .on_change(|m, key, _| {
                m.light.first = key.strip_prefix('c').and_then(|i| i.parse().ok());
                // after the first plane pair, a tap picks the second
                m.light.active = 1;
            });
        let mut second = vec![Opt::new("none", &t.plane_none)];
        second.extend(swatches());
        let chosen = match self.light.second {
            Some(i) => format!("c{i}"),
            None => "none".into(),
        };
        ui.choice("plane_c90", &t.plane_c90, &chosen, second)
            .chips()
            .hook("chart-ldc-second")
            .on_change(|m, key, _| {
                m.light.second = key.strip_prefix('c').and_then(|i| i.parse().ok());
            });
        // which row a tap on the page fills
        ui.choice(
            "active",
            &t.tap_picks,
            if self.light.active == 0 { "c0" } else { "c90" },
            vec![Opt::new("c0", &t.plane_c0), Opt::new("c90", &t.plane_c90)],
        )
        .segmented()
        .on_change(|m, key, _| m.light.active = u8::from(key == "c90"));
        ui.hint(&t.pick_hint).id("pick_hint");
    }

    /// The light distribution built: the numbers asked for, its preview and
    /// numbers, its names, where it goes.
    pub(super) fn light_result(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = &env.locale.ui.digitize;
        let Some(built) = self.light.built() else {
            return;
        };
        ui.group("light", |ui| {
            let hint = self.light_hint();
            let auto = lc::auto_unit(&hint, self.light.lamp_lm);
            let name_of = |u: Unit| match u {
                Unit::Relative => t.unit_relative.clone(),
                Unit::CdPerKlm => t.unit_cdklm.clone(),
                Unit::Candela => t.unit_cd.clone(),
            };
            ui.row(|ui| {
                ui.choice(
                    "unit",
                    &t.unit,
                    &self.light.unit,
                    vec![
                        Opt::new("auto", format!("{} ({})", t.unit_auto, name_of(auto))),
                        Opt::new("relative", &t.unit_relative),
                        Opt::new("cdklm", &t.unit_cdklm),
                        Opt::new("cd", &t.unit_cd),
                    ],
                )
                .enabled(hint.has_scale)
                .on_change(|m, key, _| m.light.unit = key.to_string());
                ui.number("lamp_lm", &t.lamp_flux, self.light.lamp_lm)
                    .range(0.0..=10_000_000.0)
                    .decimals(0)
                    .on_change(|m, v, _| m.light.lamp_lm = v);
                ui.number("watts", &t.power, self.light.watts)
                    .range(0.0..=100_000.0)
                    .decimals(1)
                    .on_change(|m, v, _| m.light.watts = v);
            })
            .wrap()
            .id("numbers");
            let b = match built {
                Ok(b) => b,
                Err(why) => {
                    ui.notice("error", why).tone(Tone::Error);
                    return;
                }
            };
            let two = b.ldt.symmetry == eulumdat::Symmetry::None;
            let key = key_of(&b.text);
            let svg = b.svg.clone();
            ui.svg("preview", (260.0, 260.0), key, move |_, _| {
                Resource::svg(svg.clone())
            })
            .height(260.0);
            ui.label(fill(
                &t.ldc_summary,
                &[
                    ("{peak}", format!("{:.0}", b.peak)),
                    ("{lor}", format!("{:.1}", b.ldt.light_output_ratio)),
                    ("{dff}", format!("{:.1}", b.ldt.downward_flux_fraction)),
                ],
            ))
            .id("summary")
            .fact("peak", format!("{:.1}", b.peak))
            .fact("unit", lc::unit_key(b.unit))
            .fact("symmetry", if two { "0" } else { "1" });
            ui.hint(if two { &t.sym_two } else { &t.sym_rotational })
                .id("symmetry");
            ui.grid(220.0, |ui| {
                ui.text("name", &t.name, &self.name)
                    .on_change(|m, v, _| m.name = v.to_string());
                ui.text("manufacturer", &t.manufacturer, &self.manufacturer)
                    .on_change(|m, v, _| m.manufacturer = v.to_string());
                ui.text("source", &t.source, &self.source_text)
                    .on_change(|m, v, _| m.source_text = v.to_string());
            })
            .id("fields");
            ui.hint(&t.ldc_note).id("ldc_note");
            let file = format!("{}.ldt", lc::file_stem(&self.name));
            let text = b.text.clone();
            let ldt = ui.resource("ldt", key, move |_, _| Resource::text(text.clone()));
            ui.row(|ui| {
                // the LDT becomes the app's luminaire (in the project, where
                // the shell keeps projects), its diagrams shown
                let (name, text) = (file.clone(), b.text.clone());
                ui.button("use", &env.locale.ui.tm25.use_luminaire)
                    .primary()
                    .hook("chart-ldc-use")
                    .on_press(
                        move |m, cx| match cx.env.app.open_file(&name, text.as_bytes()) {
                            Ok(_) => cx.effect(Effect::Navigate {
                                route: "diagrams".into(),
                                link: Vec::new(),
                            }),
                            Err(why) => m.light.note = Some((why, Tone::Error)),
                        },
                    );
                // from the project editor: a luminaire of that project
                if let Some(target) = &self.target {
                    let (project, name, text) =
                        (target.project.clone(), file.clone(), b.text.clone());
                    ui.button("keep", &t.save_luminaire)
                        .hook("chart-ldc-keep")
                        .on_press(move |m, cx| {
                            let item = crate::projects::item_of(
                                &name,
                                text.as_bytes(),
                                crate::project::ItemKind::Luminaire,
                            );
                            cx.env.app.update(|s| s.projects.add_to(&project, item));
                            m.light.note =
                                Some((cx.env.locale.ui.digitize.ldc_note.clone(), Tone::Good));
                        });
                }
                let id = ldt.id.clone();
                ui.button("save_ldt", &t.download_ldt)
                    .hook("chart-ldc-save")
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
            if let Some((text, tone)) = &self.light.note {
                ui.notice("note", text).tone(*tone);
            }
        })
        .hook("chart-ldc-result");
    }
}
