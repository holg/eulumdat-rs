//! The welcome page, the app's Help: what Candelabra does, told with the
//! landing page's own texts (`data/landing.json`, written by the landing
//! page's generator in every language) and pictures, with its examples to
//! open. A tool of the catalogue (group Start), what the top panel's Help
//! opens, and the page the native apps start with unless the user turned
//! that off (the switch at its top; stored `welcome_at_start`).
//!
//! Its links go where [`crate::links`] says: a screen of the app (after the
//! example's sample became the luminaire in work), or the website for what
//! is not here yet (the Light scene, the demos) and for other sites. The
//! landing page's pictures come with the feature `welcome-pictures` (the
//! native apps); without it (the web, which has the landing page itself)
//! the page has the texts and links only.

use crate::app::CandelabraExt;
use std::collections::HashMap;
use std::sync::OnceLock;

use crate::links::{self, Target};
use crate::screens::luminaire::sample;
use crate::settings::{key, Settings};
use crate::ui::{key_of, Cx, Effect, Env, LinkPairs, Resource, Screen, Ui};

/// The landing page's texts, every language.
const TEXTS: &str = include_str!("../../data/landing.json");

type Texts = HashMap<String, HashMap<String, String>>;

fn texts() -> &'static Texts {
    static TEXTS_READ: OnceLock<Texts> = OnceLock::new();
    TEXTS_READ.get_or_init(|| serde_json::from_str(TEXTS).unwrap_or_default())
}

/// The landing page's words in one language (English where one is missing).
pub struct Words {
    lang: Option<&'static HashMap<String, String>>,
    en: Option<&'static HashMap<String, String>>,
}

impl Words {
    pub fn of(lang: &str) -> Self {
        let all = texts();
        Self {
            lang: all.get(lang),
            en: all.get("en"),
        }
    }

    /// A text as it is written (with the landing page's markup).
    pub fn raw(&self, key: &str) -> &'static str {
        self.lang
            .and_then(|l| l.get(key))
            .or_else(|| self.en.and_then(|l| l.get(key)))
            .map_or("", String::as_str)
    }

    /// A text without markup, and the links it held. Under the build's own
    /// name when its config gives one.
    pub fn get(&self, key: &str) -> String {
        let text = links::plain(self.raw(key)).0;
        let config = crate::config::get();
        if config.renamed() {
            text.replace(&crate::config::Config::default().name, &config.name)
        } else {
            text
        }
    }

    pub fn links(&self, key: &str) -> Vec<(String, String)> {
        links::plain(self.raw(key)).1
    }
}

/// The first sentence (the landing page's title adds "In your browser").
pub(crate) fn first_sentence(text: &str) -> &str {
    for (i, c) in text.char_indices() {
        if matches!(c, '.' | '。' | '!' | '！') {
            let end = i + c.len_utf8();
            // a point in a number ("Uo 0.34") ends no sentence
            let then = text[end..].chars().next();
            if matches!(c, '.' | '!') && then.is_some_and(|n| !n.is_whitespace()) {
                continue;
            }
            if end < text.trim_end().len() {
                return text[..end].trim();
            }
        }
    }
    text.trim()
}

/// The landing page's pictures: name, width, height (pixels or the SVG's
/// view box).
const SIZES: [(&str, f64, f64); 25] = [
    ("office_render.jpg", 1600.0, 1000.0),
    ("street_render.jpg", 1600.0, 1000.0),
    ("street_isolux.jpg", 1600.0, 1000.0),
    ("office_points.jpg", 1600.0, 1000.0),
    ("greenhouse_render.jpg", 1600.0, 1000.0),
    ("greenhouse_ppfd.jpg", 1600.0, 1000.0),
    ("facade_render.jpg", 1600.0, 1000.0),
    ("parking_render.jpg", 1600.0, 1000.0),
    ("maxwell_cie.jpg", 900.0, 900.0),
    ("maxwell_iesna.jpg", 900.0, 900.0),
    ("skyglow_vischering.jpg", 1600.0, 900.0),
    ("polar.svg", 500.0, 500.0),
    ("cartesian.svg", 500.0, 500.0),
    ("heatmap.svg", 500.0, 500.0),
    ("butterfly.svg", 500.0, 500.0),
    ("lcs.svg", 500.0, 500.0),
    ("cone.svg", 500.0, 500.0),
    ("spectral.svg", 500.0, 500.0),
    ("greenhouse.svg", 500.0, 500.0),
    ("colour_quality.svg", 1000.0, 1113.0),
    ("sensor_ceiling.svg", 520.0, 584.0),
    ("sensor_corridor.svg", 520.0, 566.0),
    ("sensor_wall.svg", 520.0, 566.0),
    ("sensor_planning.svg", 500.0, 400.0),
    ("emergency_plan.svg", 500.0, 400.0),
];

#[cfg(feature = "welcome-pictures")]
macro_rules! pictures {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../eulumdat-wasm/landing/img/", $name)) as &[u8])),*]
    };
}

/// The pictures' files (the native apps only).
#[cfg(feature = "welcome-pictures")]
const PICTURES: &[(&str, &[u8])] = pictures!(
    "office_render.jpg",
    "street_render.jpg",
    "street_isolux.jpg",
    "office_points.jpg",
    "greenhouse_render.jpg",
    "greenhouse_ppfd.jpg",
    "facade_render.jpg",
    "parking_render.jpg",
    "maxwell_cie.jpg",
    "maxwell_iesna.jpg",
    "skyglow_vischering.jpg",
    "polar.svg",
    "cartesian.svg",
    "heatmap.svg",
    "butterfly.svg",
    "lcs.svg",
    "cone.svg",
    "spectral.svg",
    "greenhouse.svg",
    "colour_quality.svg",
    "sensor_ceiling.svg",
    "sensor_corridor.svg",
    "sensor_wall.svg",
    "sensor_planning.svg",
    "emergency_plan.svg",
);

#[cfg(not(feature = "welcome-pictures"))]
const PICTURES: &[(&str, &[u8])] = &[];

/// The views of the light scene: picture, title key, link.
pub(crate) const VIEWS: [(&str, &str, &str); 6] = [
    (
        "street_render.jpg",
        "v_photo",
        "app/#tab=light-scene&sample=road-luminaire&scene=street",
    ),
    (
        "street_isolux.jpg",
        "v_iso",
        "app/#tab=light-scene&sample=road-luminaire&scene=street&mode=isolux",
    ),
    (
        "office_points.jpg",
        "v_grid",
        "app/#tab=light-scene&sample=fluorescent-luminaire&scene=office&mode=points",
    ),
    (
        "greenhouse_render.jpg",
        "v_gh",
        "app/#tab=light-scene&sample=tm-33-23-horticultural-led&scene=greenhouse",
    ),
    (
        "greenhouse_ppfd.jpg",
        "v_ppfd",
        "app/#tab=light-scene&sample=tm-33-23-horticultural-led&scene=greenhouse&mode=isolux",
    ),
    (
        "facade_render.jpg",
        "v_facade",
        "app/#tab=light-scene&sample=projector&scene=facade",
    ),
];

/// The two compared plots of the same luminaire.
const MAXWELL: &str = "app/#tab=compare&sample=aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-cie&compare=aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-iesna&diagram=isocandela";

pub(crate) const COLOUR: &str =
    "app/#tab=spectral&sample=demo-led-3000k&spectralview=colour-quality";
const COLOUR_BINS: &str = "app/#tab=spectral&sample=demo-led-3000k&spectralview=tm30-hue";
const SENSORS: &str = "app/#tab=sensor&sensor=demo";
const SENSORS_3D: &str = "app/#tab=sensor&sensor=demo&sensorview=3d";
pub(crate) const SENSOR_PLANNING: &str =
    "app/#interior?preset=2&sample=demo-led-3000k&sensor=demo0";
pub(crate) const EMERGENCY: &str = "app/#interior?preset=0&sample=demo-led-3000k&sensor=none&shape=0,0;1,0;1,0.5;0.5,0.5;0.5,1;0,1&em=1&eml=route&emstd=en1838&emr=19.5,3.75;5,3.75;5,14.5~2&emp=fe:15,7.4,270_fa:0.1,10,0_ex:20,3.75,180_ex:5,15,270";
const EMERGENCY_EMPTY: &str = "app/#interior?preset=2&sample=demo-led-3000k&sensor=none&em=1";
const SKYGLOW: &str = "app/?wasm=skyglow_demo&scene=vischering";

/// The videos: language, playlist.
const VIDEOS: [(&str, &str); 8] = [
    (
        "English",
        "https://www.youtube.com/playlist?list=PLCWMYBXop0oM",
    ),
    (
        "Deutsch",
        "https://www.youtube.com/playlist?list=PLE4gm3tIDhqs",
    ),
    (
        "Français",
        "https://www.youtube.com/playlist?list=PLDcGruabIy4g",
    ),
    (
        "Español",
        "https://www.youtube.com/playlist?list=PLJthHvQEvw-w",
    ),
    (
        "Italiano",
        "https://www.youtube.com/playlist?list=PLTPorKXv2WRE",
    ),
    (
        "Português",
        "https://www.youtube.com/playlist?list=PLYinHZLzDe_k",
    ),
    (
        "Русский",
        "https://www.youtube.com/playlist?list=PLOR-Kh-zZfQM",
    ),
    ("中文", "zh/"),
];
const CHANNEL: &str = "https://www.youtube.com/@Candelabra-light";

/// Who it is for: per audience its pictures and items (icon, key, link).
type Audience = (
    &'static str,
    &'static [&'static str],
    [(&'static str, &'static str, &'static str); 4],
);
const AUDIENCES: [Audience; 4] = [
    (
        "a1",
        &["polar.svg", "cartesian.svg", "heatmap.svg", "butterfly.svg"],
        [
            ("📈", "a1_1", "app/#tab=polar"),
            ("💡", "a1_2", "app/#tab=light-scene"),
            ("📐", "a1_3", "app/#tab=street"),
            ("🖨️", "a1_4", "app/#tab=compare"),
        ],
    ),
    (
        "a2",
        &[
            "lcs.svg",
            "cone.svg",
            "parking_render.jpg",
            "facade_render.jpg",
        ],
        [
            ("✅", "a2_1", "app/#tab=validation"),
            ("🔁", "a2_2", "app/#tab=bim"),
            ("🗃️", "a2_3", "app/#tab=light-scene"),
            ("🐞", "a2_4", "app/#tab=bug"),
        ],
    ),
    (
        "a3",
        &[
            "spectral.svg",
            "greenhouse.svg",
            "greenhouse_render.jpg",
            "greenhouse_ppfd.jpg",
        ],
        [
            ("🌈", "a3_1", "app/#tab=spectral"),
            (
                "🌱",
                "a3_2",
                "app/#tab=light-scene&sample=tm-33-23-horticultural-led&scene=greenhouse&mode=isolux",
            ),
            ("☀️", "a3_3", "app/#tab=daylight"),
            ("🌌", "a3_4", "app/?wasm=skyglow_demo"),
        ],
    ),
    (
        "a4",
        &[],
        [
            ("🎓", "a4_1", "app/quiz.html"),
            ("🔬", "a4_2", "app/#tab=goniosim"),
            ("✨", "a4_3", "app/?wasm=tm25"),
            ("🦀", "a4_4", "https://github.com/holg/eulumdat-rs"),
        ],
    ),
];

/// The sister sites: name, address (none: this one), key prefix.
const FAMILY: [(&str, &str, &str); 4] = [
    ("tm25.eu", "https://tm25.eu", "eco_tm25"),
    ("Candelabra", "", "eco_cand"),
    ("gldf.icu", "https://gldf.icu", "eco_gldf"),
    ("bimifc.de", "https://bimifc.de", "eco_bim"),
];
const FLOWS: [(&str, &str); 4] = [
    ("tm25.eu → Candelabra", "eco_f1s"),
    ("Candelabra → gldf.icu", "eco_f2s"),
    ("gldf.icu → Candelabra", "eco_f3s"),
    ("gldf.icu → bimifc.de", "eco_f4s"),
];

/// The app has the landing page's picture `name` (the native apps do).
pub(crate) fn has_picture(name: &str) -> bool {
    PICTURES.iter().any(|p| p.0 == name)
}

/// A landing page picture as a resource of `ui`: its reference and
/// whether it is a file (JPEG); none without the pictures.
pub(crate) fn landing_resource<M: 'static>(
    ui: &mut Ui<'_, M>,
    id: &str,
    name: &'static str,
) -> Option<(crate::ui::ResRef, bool)> {
    let bytes = PICTURES.iter().find(|p| p.0 == name).map(|p| p.1)?;
    let key = key_of(&name);
    Some(if name.ends_with(".svg") {
        (
            ui.resource(id, key, move |_, _| {
                Resource::svg(String::from_utf8_lossy(bytes).into_owned())
            }),
            false,
        )
    } else {
        (
            ui.resource(id, key, move |_, _| {
                Resource::bytes("image/jpeg", bytes.to_vec())
            }),
            true,
        )
    })
}

/// The page has no state of its own: what it shows is the language's, and
/// the switch is a kept value.
#[derive(Clone, Default)]
pub struct Welcome;

/// Go where a link of the page points.
pub fn go<M>(target: &Target, cx: &mut Cx<'_, M>) {
    match target {
        Target::Screen {
            route,
            link,
            sample: example,
        } => {
            if let Some(luminaire) = example.as_deref().and_then(sample) {
                cx.env.app.set_luminaire(luminaire);
            }
            cx.effect(Effect::Navigate {
                route: route.clone(),
                link: link.clone(),
            });
        }
        Target::Web(url) => cx.effect(Effect::OpenUrl { url: url.clone() }),
    }
}

impl Welcome {
    /// A picture of the landing page (nothing without the pictures).
    fn picture(ui: &mut Ui<'_, Self>, id: &str, name: &'static str, height: f32) {
        let Some(bytes) = PICTURES.iter().find(|p| p.0 == name).map(|p| p.1) else {
            return;
        };
        let (_, w, h) = SIZES
            .iter()
            .copied()
            .find(|s| s.0 == name)
            .unwrap_or((name, 4.0, 3.0));
        let key = key_of(&name);
        if name.ends_with(".svg") {
            ui.svg(id, (w, h), key, move |_, _| {
                Resource::svg(String::from_utf8_lossy(bytes).into_owned())
            })
            .height(height)
            .alt(name);
        } else {
            let picture = ui.resource(id, key, move |_, _| {
                Resource::bytes("image/jpeg", bytes.to_vec())
            });
            ui.graphic(id, [0.0, 0.0, w, h])
                .image(picture)
                .height(height)
                .alt(name);
        }
    }

    /// A link of the page as a button (↗ when it goes to another site);
    /// nothing when it would leave for the web app (the text mentions it).
    fn link(ui: &mut Ui<'_, Self>, id: &str, label: &str, href: &str, primary: bool) {
        let Some(target) = links::in_app(href, ui.env()) else {
            return;
        };
        let label = match target {
            Target::Web(_) => format!("{label} ↗"),
            Target::Screen { .. } => label.to_string(),
        };
        let button = ui.button(id, label);
        let button = if primary { button.primary() } else { button };
        button.on_press(move |_, cx| go(&target, cx));
    }

    /// A title that is a link where the app has its target, else a heading.
    fn title_link(ui: &mut Ui<'_, Self>, id: &str, label: &str, href: &str) {
        if links::in_app(href, ui.env()).is_some() {
            Self::link(ui, id, label, href, false);
        } else {
            ui.heading(label).id(id);
        }
    }

    /// A text with the links it holds as buttons under it.
    fn text_with_links(ui: &mut Ui<'_, Self>, w: &Words, id: &str, key: &str, hint: bool) {
        let text = w.get(key);
        if hint {
            ui.hint(text).id(id);
        } else {
            ui.label(text).id(id);
        }
        let env = ui.env();
        let found: Vec<(usize, (String, String))> = w
            .links(key)
            .into_iter()
            .enumerate()
            .filter(|(_, (_, href))| links::in_app(href, env).is_some())
            .collect();
        if !found.is_empty() {
            ui.row(|ui| {
                for (i, (label, href)) in &found {
                    Self::link(ui, &format!("{id}_link{i}"), label, href, false);
                }
            })
            .wrap()
            .id(&format!("{id}_links"));
        }
    }

    /// A grid of short points (title and text).
    fn points(ui: &mut Ui<'_, Self>, w: &Words, id: &str, keys: &[&str]) {
        ui.grid(220.0, |ui| {
            for key in keys {
                ui.group(key, |ui| {
                    ui.heading(w.get(key));
                    ui.hint(w.get(&format!("{key}s")));
                });
            }
        })
        .id(id);
    }
}

impl Screen for Welcome {
    const ROUTE: &'static str = "welcome";

    fn open(_env: &Env, _link: &LinkPairs) -> Self {
        Self
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let t = ui.locale();
        let w = Words::of(&env.lang);
        ui.screen().title(&t.ui.header.title);
        let at_start = Settings::from_stored(&env.stored).welcome_at_start;
        ui.toggle("at_start", &t.ui.app_bar.show_at_start, at_start)
            .on_change(|_, on, cx| cx.store(key::WELCOME, (!on).then_some("0")));

        // ---- what it is
        ui.group("hero", |ui| {
            ui.title(first_sentence(&w.get("h1"))).id("title");
            ui.label(w.get("lead")).id("lead");
            ui.row(|ui| {
                Self::link(ui, "open", &w.get("cta_open"), "app/", true);
                Self::link(
                    ui,
                    "street",
                    &w.get("cta_street"),
                    "app/#tab=light-scene&sample=road-luminaire&scene=street",
                    false,
                );
            })
            .wrap()
            .id("cta");
            Self::picture(ui, "picture", "office_render.jpg", 320.0);
            if !PICTURES.is_empty() {
                ui.hint(w.get("cap_office")).id("caption");
            }
        });

        // ---- the light scene's views
        ui.section("views", w.get("views_h"), |ui| {
            ui.label(w.get("views_sub")).id("sub");
            Self::text_with_links(ui, &w, "samples", "samples", true);
            ui.grid(260.0, |ui| {
                for (i, (picture, key, href)) in VIEWS.iter().enumerate() {
                    ui.group(&format!("v{i}"), |ui| {
                        Self::picture(ui, "picture", picture, 150.0);
                        Self::link(ui, "open", &w.get(key), href, false);
                        ui.hint(w.get(&format!("{key}_s")));
                    });
                }
            })
            .id("cards");
        });

        // ---- formats, comparison, street design
        ui.section("formats", w.get("fmt_h"), |ui| {
            ui.group("convert", |ui| {
                ui.heading(w.get("fmt_t"));
                Self::text_with_links(ui, &w, "text", "fmt_p", false);
                let opens = [
                    "EULUMDAT .ldt".to_string(),
                    "IES LM-63".into(),
                    "ATLA / TM-33 XML, JSON".into(),
                    "GLDF".into(),
                    "OxyTech OXL / OXC".into(),
                    "SPDX TM-27".into(),
                    w.get("fmt_spd"),
                    w.get("fmt_ray"),
                    w.get("fmt_sensor"),
                    w.get("fmt_images"),
                ];
                let saves = [
                    "EULUMDAT .ldt".to_string(),
                    "IES LM-63".into(),
                    "ATLA XML, JSON".into(),
                    "SVG, PNG, JPEG".into(),
                    "PDF, Typst".into(),
                    w.get("fmt_bim"),
                    w.get("fmt_gldf_out"),
                ];
                // (lists of words: text that wraps, not values in a row)
                ui.heading(w.get("fmt_in")).id("opens_title");
                ui.label(opens.join(" · ")).id("opens");
                ui.heading(w.get("fmt_out")).id("saves_title");
                ui.label(saves.join(" · ")).id("saves");
            });
            ui.group("compare", |ui| {
                ui.heading(w.get("cmp_t"));
                ui.label(w.get("cmp_p"));
                ui.row(|ui| {
                    Self::picture(ui, "polar", "polar.svg", 200.0);
                    Self::picture(ui, "cartesian", "cartesian.svg", 200.0);
                })
                .wrap()
                .id("pictures");
                Self::link(ui, "open", &w.get("cmp_link"), "app/#tab=compare", false);
            });
            ui.group("street", |ui| {
                ui.heading(w.get("street_t"));
                ui.label(w.get("street_p"));
                Self::link(ui, "open", &w.get("street_link"), "app/#tab=street", false);
            });
            ui.group("know", |ui| {
                ui.heading(w.get("know_t"));
                Self::text_with_links(ui, &w, "text", "know_p", true);
                ui.row(|ui| {
                    ui.group("cie", |ui| {
                        Self::picture(ui, "picture", "maxwell_cie.jpg", 220.0);
                        ui.hint(w.get("know_cie"));
                    });
                    ui.group("iesna", |ui| {
                        Self::picture(ui, "picture", "maxwell_iesna.jpg", 220.0);
                        ui.hint(w.get("know_iesna"));
                    });
                })
                .wrap()
                .id("pictures");
                Self::link(ui, "open", &w.get("cmp_link"), MAXWELL, false);
            });
        });

        // ---- the Spectrum Lab
        ui.section("lab", w.get("lab_h"), |ui| {
            ui.label(w.get("lab_sub")).id("sub");
            Self::points(ui, &w, "points", &["lab_1", "lab_2", "lab_3", "lab_4"]);
            ui.hint(w.get("lab_note")).id("note");
            ui.row(|ui| {
                Self::link(
                    ui,
                    "open",
                    &w.get("lab_link"),
                    "app/#tab=spectrum-lab",
                    true,
                );
                Self::link(
                    ui,
                    "daylight",
                    &t.spectrum_lab.sky_tab_title,
                    "app/#tab=daylight",
                    false,
                );
            })
            .wrap()
            .id("links");
        });

        // ---- colour quality
        ui.section("colour", w.get("cq_h"), |ui| {
            ui.label(w.get("cq_sub")).id("sub");
            Self::picture(ui, "picture", "colour_quality.svg", 420.0);
            if !PICTURES.is_empty() {
                ui.hint(w.get("cq_cap")).id("caption");
            }
            Self::points(ui, &w, "points", &["cq_1", "cq_2", "cq_3", "cq_4"]);
            ui.row(|ui| {
                Self::link(ui, "open", &w.get("cq_link"), COLOUR, true);
                Self::link(ui, "bins", &w.get("cq_link2"), COLOUR_BINS, false);
            })
            .wrap()
            .id("links");
        });

        // ---- sensors
        ui.section("sensors", w.get("sens_h"), |ui| {
            ui.label(w.get("sens_sub")).id("sub");
            ui.grid(200.0, |ui| {
                for (i, (picture, key)) in [
                    ("sensor_ceiling.svg", "sens_c1"),
                    ("sensor_corridor.svg", "sens_c2"),
                    ("sensor_wall.svg", "sens_c3"),
                ]
                .into_iter()
                .enumerate()
                {
                    ui.group(&format!("s{i}"), |ui| {
                        Self::picture(ui, "picture", picture, 200.0);
                        ui.heading(w.get(key));
                        ui.hint(w.get(&format!("{key}s")));
                    });
                }
            })
            .id("demos");
            Self::points(ui, &w, "points", &["sens_1", "sens_2", "sens_3", "sens_4"]);
            ui.hint(w.get("sens_note")).id("note");
            ui.row(|ui| {
                Self::link(ui, "open", &w.get("sens_link"), SENSORS, true);
                Self::link(ui, "volume", &w.get("sens_link3d"), SENSORS_3D, false);
            })
            .wrap()
            .id("links");
            ui.group("planning", |ui| {
                ui.heading(w.get("sens_ph"));
                ui.label(w.get("sens_psub"));
                Self::picture(ui, "picture", "sensor_planning.svg", 320.0);
                ui.hint(w.get("sens_pcap"));
                Self::points(
                    ui,
                    &w,
                    "points",
                    &["sens_p1", "sens_p2", "sens_p3", "sens_p4"],
                );
                Self::link(ui, "open", &w.get("sens_plink"), SENSOR_PLANNING, true);
            });
        });

        // ---- emergency lighting
        ui.section("emergency", w.get("em_h"), |ui| {
            ui.label(w.get("em_sub")).id("sub");
            Self::picture(ui, "picture", "emergency_plan.svg", 320.0);
            ui.hint(w.get("em_cap")).id("caption");
            ui.grid(220.0, |ui| {
                for key in ["em_1", "em_2", "em_3", "em_4"] {
                    ui.group(key, |ui| {
                        ui.heading(w.get(key));
                        ui.hint(w.get(&format!("{key}s")));
                    });
                }
            })
            .id("points");
            ui.row(|ui| {
                Self::link(ui, "open", &w.get("em_link"), EMERGENCY, true);
                Self::link(ui, "empty", &w.get("em_link2"), EMERGENCY_EMPTY, false);
            })
            .wrap()
            .id("links");
            ui.hint(w.get("em_note")).id("note");
        });

        // ---- the skyglow demo (on the web)
        ui.section("skyglow", w.get("sky_h"), |ui| {
            ui.label(w.get("sky_sub")).id("sub");
            Self::picture(ui, "picture", "skyglow_vischering.jpg", 280.0);
            Self::text_with_links(ui, &w, "caption", "sky_cap", true);
            Self::link(ui, "open", &w.get("sky_link"), SKYGLOW, false);
        })
        .closed();

        // ---- videos
        ui.section("videos", w.get("vid_h"), |ui| {
            ui.label(w.get("vid_sub")).id("sub");
            ui.hint(w.get("vid_pick")).id("pick");
            ui.row(|ui| {
                for (i, (language, href)) in VIDEOS.iter().enumerate() {
                    Self::link(ui, &format!("l{i}"), language, href, false);
                }
            })
            .wrap()
            .id("languages");
            Self::link(ui, "channel", &w.get("vid_channel"), CHANNEL, true);
            ui.hint(w.get("vid_note")).id("note");
        })
        .closed();

        // ---- the sister sites
        ui.section("family", w.get("eco_h"), |ui| {
            ui.label(w.get("eco_sub")).id("sub");
            ui.grid(220.0, |ui| {
                for (name, href, k) in FAMILY {
                    ui.group(k, |ui| {
                        if href.is_empty() {
                            ui.heading(name);
                        } else {
                            Self::link(ui, "site", name, href, false);
                        }
                        ui.hint(w.get(&format!("{k}_r")));
                        ui.label(w.get(&format!("{k}_p")));
                        ui.hint(w.get(&format!("{k}_o"))).id("gives");
                    });
                }
            })
            .id("sites");
            ui.heading(w.get("eco_flow_h")).id("flow_title");
            ui.grid(220.0, |ui| {
                for (i, (way, key)) in FLOWS.iter().enumerate() {
                    ui.group(&format!("f{i}"), |ui| {
                        ui.heading(*way);
                        ui.hint(w.get(key));
                    });
                }
            })
            .id("flow");
            ui.group("crates", |ui| {
                ui.heading(w.get("eco_k"));
                ui.hint(w.get("eco_kp"));
            });
        })
        .closed();

        // ---- who it is for
        ui.section("for", w.get("for_h"), |ui| {
            ui.label(w.get("for_sub")).id("sub");
            for (id, pictures, items) in AUDIENCES {
                ui.group(id, |ui| {
                    ui.heading(w.get(&format!("{id}_h")));
                    ui.hint(w.get(&format!("{id}_w")));
                    if !PICTURES.is_empty() && !pictures.is_empty() {
                        ui.row(|ui| {
                            for (i, picture) in pictures.iter().enumerate() {
                                Self::picture(ui, &format!("p{i}"), picture, 90.0);
                            }
                        })
                        .wrap()
                        .id("pictures");
                    }
                    for (icon, key, href) in items {
                        ui.group(key, |ui| {
                            Self::title_link(ui, "open", &format!("{icon} {}", w.get(key)), href);
                            Self::text_with_links(ui, &w, "text", &format!("{key}s"), true);
                        });
                    }
                });
            }
        })
        .closed();

        // ---- how it works
        ui.section("how", w.get("how_h"), |ui| {
            Self::points(ui, &w, "points", &["how_1", "how_2", "how_3", "how_4"]);
        })
        .closed();

        // ---- the source, the quiz, feedback
        ui.group("footer", |ui| {
            Self::text_with_links(ui, &w, "made", "foot_l", true);
            ui.row(|ui| {
                Self::link(ui, "quiz", &w.get("foot_quiz"), "app/quiz.html", false);
                Self::link(
                    ui,
                    "feedback",
                    &w.get("foot_feedback"),
                    "https://github.com/holg/eulumdat-rs/issues",
                    false,
                );
            })
            .wrap()
            .id("links");
        });
    }
}

#[cfg(test)]
mod tests;
