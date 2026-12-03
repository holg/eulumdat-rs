//! The luminaire in work: where it comes from and what it is.
//!
//! A file is opened here (picked or dropped: EULUMDAT, IES LM-63, ATLA /
//! TM-33; a sensor file joins the sensors), or one of the built-in samples
//! is taken; the luminaire then is the app's ([`crate::app::AppCtx`]) and
//! every other tool shows it. Below: its name and the numbers that say what
//! kind of luminaire it is.

use eulumdat::{PhotometricSummary, Symmetry};

use crate::app::{Luminaire, Opened};
use crate::ui::{fill, fmt, Cx, Effect, Env, LinkPairs, Opt, Screen, Tone, Ui};

/// The built-in luminaires: (link id, name, file name, the file's text:
/// EULUMDAT, IES for `.ies`, or a TM-33 / ATLA document for `.xml`). Copies
/// of the editor's templates (kept equal by tests), a small choice to start
/// with: light distributions of several kinds, one with a spectrum, one with
/// BIM data, a grow light, and the two IES files the Help page compares.
pub const SAMPLES: [(&str, &str, &str, &str); 11] = [
    (
        "road-luminaire",
        "Road luminaire",
        "road_luminaire.ldt",
        include_str!("../../../eulumdat-scene/samples/road_luminaire.ldt"),
    ),
    (
        "fluorescent-luminaire",
        "Fluorescent luminaire",
        "fluorescent_luminaire.ldt",
        include_str!("../../../eulumdat-scene/samples/fluorescent_luminaire.ldt"),
    ),
    (
        "projector",
        "Projector",
        "projector.ldt",
        include_str!("../../../eulumdat-scene/samples/projector.ldt"),
    ),
    (
        "wiki-batwing",
        "Batwing",
        "wiki-batwing.ldt",
        include_str!("../../../eulumdat-scene/samples/wiki-batwing.ldt"),
    ),
    (
        "wiki-spotlight",
        "Spotlight",
        "wiki-spotlight.ldt",
        include_str!("../../../eulumdat-scene/samples/wiki-spotlight.ldt"),
    ),
    (
        "wiki-flood",
        "Floodlight",
        "wiki-flood.ldt",
        include_str!("../../../eulumdat-scene/samples/wiki-flood.ldt"),
    ),
    (
        "demo-led-3000k",
        "LED 3000 K (with spectrum)",
        "demo_led_3000k.xml",
        include_str!("../../demo/demo_led_3000k.xml"),
    ),
    (
        "tm-32-24-office-downlight-bim",
        "Office downlight (with BIM data)",
        "tm-32-24_office_downlight_bim.xml",
        include_str!("../../demo/tm-32-24_office_downlight_bim.xml"),
    ),
    (
        "tm-33-23-horticultural-led",
        "Horticultural LED (with spectrum)",
        "tm-33-23_horticultural_led.xml",
        include_str!("../../demo/tm-33-23_horticultural_led.xml"),
    ),
    // one luminaire, measured once and written twice: the Help page's
    // comparison of the two IES files
    (
        "aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-cie",
        "Maxwell 8 T4 (IES, CIE)",
        "S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_CIE.IES",
        include_str!(
            "../../demo/S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_CIE.IES"
        ),
    ),
    (
        "aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-iesna",
        "Maxwell 8 T4 (IES, IESNA)",
        "S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_IESNA.ies",
        include_str!(
            "../../demo/S01.01.02.354_MAXWELL-8-T4 LUXEON 5050 Square with glass-MEASURED_IESNA.ies"
        ),
    ),
];

/// A built-in luminaire by its link id.
pub fn sample(id: &str) -> Option<Luminaire> {
    let (_, _, file, text) = SAMPLES.iter().find(|s| s.0 == id)?;
    if file.ends_with(".xml") {
        let doc = eulumdat::atla::parse(text).ok()?;
        return Some(Luminaire::from_doc(*file, doc));
    }
    let ldt = if file.to_lowercase().ends_with(".ies") {
        eulumdat::IesParser::parse(text).ok()?
    } else {
        eulumdat::Eulumdat::parse(text).ok()?
    };
    Some(Luminaire::from_ldt(*file, ldt))
}

/// The screen's state (the luminaire itself is the app's).
#[derive(Clone, Default)]
pub struct LuminaireHub {
    /// The file that is being read: its name and token.
    reading: Option<(String, String)>,
    /// Why the last file could not be opened.
    pub error: String,
    /// The sample that was taken last (shown as chosen while it is the
    /// luminaire in work).
    pub sample: String,
    /// What the app has, as of the last refresh.
    luminaire: Option<Luminaire>,
    sensors: usize,
}

impl LuminaireHub {
    /// Read a picked or dropped file: the shell is asked for its bytes.
    fn read(&mut self, name: &str, token: &str, cx: &mut Cx<'_, Self>) {
        self.reading = Some((name.to_string(), token.to_string()));
        self.error.clear();
        cx.effect(Effect::ReadFile {
            token: token.to_string(),
        });
    }
}

/// A number with its unit, or a dash when there is none.
fn amount(value: f64, digits: usize, unit: &str, env: &Env) -> String {
    if value.is_finite() && value > 0.0 {
        format!("{} {unit}", fmt::number(value, digits, env.decimal_comma))
    } else {
        "–".into()
    }
}

impl Screen for LuminaireHub {
    const ROUTE: &'static str = "luminaire";

    fn open(env: &Env, link: &LinkPairs) -> Self {
        let mut hub = Self::default();
        // a link names a built-in luminaire: it is the one in work
        if let Some((_, id)) = link.iter().find(|(k, _)| k == "sample") {
            if let Some(luminaire) = sample(id) {
                env.app.set_luminaire(luminaire);
                hub.sample = id.clone();
            }
        }
        hub
    }

    fn derive(&mut self, cx: &mut Cx<'_, Self>) {
        let (luminaire, sensors) = cx.env.app.read(|s| (s.luminaire.clone(), s.sensors.len()));
        // (another file took the sample's place)
        if let Some(l) = &luminaire {
            if !SAMPLES.iter().any(|s| s.0 == self.sample && s.2 == l.name) {
                self.sample.clear();
            }
        }
        self.luminaire = luminaire;
        self.sensors = sensors;
    }

    fn link(&self) -> LinkPairs {
        if self.sample.is_empty() {
            Vec::new()
        } else {
            vec![("sample".to_string(), self.sample.clone())]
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
        let t = &cx.env.locale;
        if bytes.is_empty() {
            self.error = fill(&t.ui.digitize.failed, &[("{error}", file)]);
            return;
        }
        match cx.env.app.open_file(&file, &bytes) {
            Ok(Opened::Luminaire | Opened::Project) => self.sample.clear(),
            Ok(Opened::Sensor) => cx.toast(format!("{}: {file}", t.ui.sensor.tab)),
            Ok(Opened::Spectrum) => cx.toast(file),
            Err(why) => self.error = fill(&t.ui.digitize.failed, &[("{error}", why)]),
        }
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        ui.screen()
            .title(&t.ui.header.file_menu.section_luminaire)
            .accept(&[".ldt", ".ies", ".xml", ".json"])
            .on_file(|m, file, cx| m.read(file.name, file.token, cx));
        ui.row(|ui| {
            ui.file_pick("open", &t.ui.file.open)
                .accept(&[".ldt", ".ies", ".xml", ".json"])
                .on_file(|m, file, cx| m.read(file.name, file.token, cx));
            let options = SAMPLES
                .iter()
                .map(|(id, name, _, _)| Opt::new(*id, *name))
                .collect();
            ui.choice("sample", &t.ui.header.templates, &self.sample, options)
                .on_change(|m, id, cx| {
                    if let Some(luminaire) = sample(id) {
                        m.sample = id.to_string();
                        m.error.clear();
                        cx.env.app.set_luminaire(luminaire);
                    }
                });
        })
        .wrap()
        .id("bar");
        if self.reading.is_some() {
            ui.progress("reading", &t.ui.messages.loading);
        }
        if !self.error.is_empty() {
            ui.notice("error", &self.error).tone(Tone::Error);
        }
        let Some(luminaire) = &self.luminaire else {
            ui.hint(&t.ui.dropzone.text).id("hint");
            return;
        };
        let ldt = &luminaire.ldt;
        let summary = PhotometricSummary::from_eulumdat(ldt);
        let (info, photo) = (&t.luminaire.info, &t.luminaire.photometric);
        // ("Current file:" is written with its colon for a line of text)
        let heading =
            t.ui.dropzone
                .current_file
                .trim_end_matches([':', '：', ' ']);
        ui.section("file", heading, |ui| {
            ui.value("name", &info.file_name, &luminaire.name);
            ui.value("luminaire", &info.luminaire_name, &ldt.luminaire_name);
            ui.value("maker", &info.identification, &ldt.identification);
            if !ldt.luminaire_number.is_empty() {
                ui.value("number", &info.luminaire_number, &ldt.luminaire_number);
            }
        });
        ui.section("numbers", &t.luminaire.summary.title, |ui| {
            ui.grid(180.0, |ui| {
                ui.value(
                    "flux",
                    &photo.total_lamp_flux,
                    amount(ldt.luminous_flux(), 0, "lm", env),
                )
                .card();
                ui.value(
                    "power",
                    &photo.total_wattage,
                    amount(ldt.wattage(), 1, "W", env),
                )
                .card();
                ui.value(
                    "efficacy",
                    &photo.luminaire_efficacy,
                    amount(summary.luminaire_efficacy, 1, "lm/W", env),
                )
                .card();
                ui.value(
                    "lor",
                    &photo.lor,
                    amount(ldt.light_output_ratio, 1, "%", env),
                )
                .card();
                ui.value(
                    "peak",
                    &photo.max_intensity,
                    amount(ldt.max_intensity(), 1, "cd/klm", env),
                )
                .card();
                ui.value(
                    "beam",
                    &photo.beam_angle,
                    amount(summary.beam_angle.unwrap_or(0.0), 1, "°", env),
                )
                .card();
            })
            .id("cards");
            ui.value(
                "symmetry",
                &photo.symmetry,
                match ldt.symmetry {
                    Symmetry::None => &info.symmetry_0,
                    Symmetry::VerticalAxis => &info.symmetry_1,
                    Symmetry::PlaneC0C180 => &info.symmetry_2,
                    Symmetry::PlaneC90C270 => &info.symmetry_3,
                    Symmetry::BothPlanes => &info.symmetry_4,
                },
            );
            ui.value(
                "c_planes",
                &info.num_c_planes,
                ldt.c_angles.len().to_string(),
            );
            ui.value(
                "g_planes",
                &info.num_g_planes,
                ldt.g_angles.len().to_string(),
            );
        });
        if self.sensors > 0 {
            ui.value("sensors", &t.ui.sensor.tab, self.sensors.to_string());
        }
    }
}

#[cfg(test)]
mod tests;
