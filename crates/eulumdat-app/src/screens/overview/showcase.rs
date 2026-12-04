//! The overview's showcase, like the landing page: every tool as a card
//! with a picture (the luminaire in work as the tool draws it where it can
//! be drawn, else the landing page's picture) and what it does, and the
//! landing page's highlights that live inside a tool (emergency lighting,
//! sensor planning, colour quality, the Light scene's views), each opening
//! where it shows.

use eulumdat::diagram::{ButterflyDiagram, CartesianDiagram, HeatmapDiagram, PolarDiagram};

use super::Overview;
use crate::app::Luminaire;
use crate::links::Target;
use crate::screens::catalog::{Group, Tool};
use crate::screens::luminaire::sample;
use crate::screens::welcome::{self, Words};
use crate::ui::{key_of, Env, Resource, Ui};

/// The sample drawn while no luminaire is open.
const SAMPLE: &str = "fluorescent-luminaire";

/// A picture drawn from the luminaire in work.
#[derive(Clone, Copy, Debug)]
enum Live {
    Polar,
    Cartesian,
    Butterfly,
    Heatmap,
    /// Its 3D body (a GLDF's L3D model).
    Model,
    /// The sky dome of the Daylight & Sky page in the afternoon.
    Sky,
    /// The illuminance of the Outdoor designer's first design with it.
    Outdoor,
    /// Its spectrum weighted with the porphyrin curve.
    Weighting,
    /// A Lisp console asking it its values.
    Console,
    /// What the check of the file found.
    Validation,
    /// Its data sheet values.
    Bim,
    /// Its spectrum (measured, or made from its colour).
    Spectrum,
    /// Pictures of the tools themselves (no luminaire in them).
    Globe,
    Rays,
    Digitizer,
    Quiz,
    /// A GLDF container's parts.
    Package,
}

/// What a tool's card shows over its text.
enum Picture {
    Live(Live),
    /// One of the landing page's pictures (the native apps carry them).
    Landing(&'static str),
    None,
}

fn picture_of(route: &str) -> Picture {
    match route {
        "luminaire" => Picture::Live(Live::Polar),
        "luminaire-data" => Picture::Live(Live::Cartesian),
        "diagrams" => Picture::Live(Live::Butterfly),
        "intensity-table" => Picture::Live(Live::Heatmap),
        "gldf" | "gldf-3d" => Picture::Live(Live::Model),
        "daylight-sky" => Picture::Live(Live::Sky),
        "outdoor" => Picture::Live(Live::Outdoor),
        "weighting" => Picture::Live(Live::Weighting),
        "lisp-console" => Picture::Live(Live::Console),
        "validation" => Picture::Live(Live::Validation),
        "bim" => Picture::Live(Live::Bim),
        "spectrum-lab" => Picture::Live(Live::Spectrum),
        "goniometer" => Picture::Landing("cone.svg"),
        "globe" => Picture::Live(Live::Globe),
        "tm25" => Picture::Live(Live::Rays),
        "chart-digitizer" => Picture::Live(Live::Digitizer),
        "quiz" => Picture::Live(Live::Quiz),
        "ppfd" => Picture::Landing("greenhouse.svg"),
        "spectral" => Picture::Landing("spectral.svg"),
        "compare" => Picture::Landing("maxwell_cie.jpg"),
        "interior" => Picture::Landing("office_render.jpg"),
        "street" => Picture::Landing("street_isolux.jpg"),
        "light-scene" => Picture::Landing("street_render.jpg"),
        "sensors" => Picture::Landing("sensor_ceiling.svg"),
        "sensor-compare" => Picture::Landing("sensor_corridor.svg"),
        "skyglow" => Picture::Landing("skyglow_vischering.jpg"),
        _ => Picture::None,
    }
}

/// A highlight of the landing page: its group, picture, title and text
/// keys (the landing page's, in its languages), and where it opens.
struct Highlight {
    key: &'static str,
    group: Group,
    picture: &'static str,
    title: &'static [&'static str],
    about: &'static str,
    href: &'static str,
}

const HIGHLIGHTS: [Highlight; 6] = [
    Highlight {
        key: "colour",
        group: Group::Analysis,
        picture: "colour_quality.svg",
        title: &["nav_colour"],
        about: "cq_1s",
        href: welcome::COLOUR,
    },
    Highlight {
        key: "emergency",
        group: Group::Design,
        picture: "emergency_plan.svg",
        title: &["nav_emergency"],
        about: "em_sub",
        href: welcome::EMERGENCY,
    },
    Highlight {
        key: "sensor_planning",
        group: Group::Design,
        picture: "sensor_planning.svg",
        title: &["nav_sensors", "sens_ph"],
        about: "sens_psub",
        href: welcome::SENSOR_PLANNING,
    },
    Highlight {
        key: "greenhouse",
        group: Group::Design,
        picture: "greenhouse_render.jpg",
        title: &["v_gh"],
        about: "v_gh_s",
        href: welcome::VIEWS[3].2,
    },
    Highlight {
        key: "office",
        group: Group::Design,
        picture: "office_points.jpg",
        title: &["v_grid"],
        about: "v_grid_s",
        href: welcome::VIEWS[2].2,
    },
    Highlight {
        key: "facade",
        group: Group::Design,
        picture: "facade_render.jpg",
        title: &["v_facade"],
        about: "v_facade_s",
        href: welcome::VIEWS[5].2,
    },
];

/// The luminaire the pictures draw: the one in work, else the sample.
fn drawn(m: &Overview) -> Option<Luminaire> {
    m.luminaire.clone().or_else(|| sample(SAMPLE))
}

/// A picture of `luminaire` as the tool draws it (an SVG, or a PNG for the
/// 3D body).
fn live(kind: Live, luminaire: &Luminaire, env: &Env) -> Option<Resource> {
    let theme = crate::screens::svg_theme(env);
    let ldt = &luminaire.ldt;
    Some(match kind {
        Live::Polar => Resource::svg(PolarDiagram::from_eulumdat(ldt).to_svg(500.0, 500.0, &theme)),
        Live::Cartesian => Resource::svg(
            CartesianDiagram::from_eulumdat(ldt, 500.0, 380.0, 8).to_svg(500.0, 380.0, &theme),
        ),
        Live::Butterfly => Resource::svg(
            ButterflyDiagram::from_eulumdat(ldt, 500.0, 400.0, 60.0).to_svg(500.0, 400.0, &theme),
        ),
        Live::Heatmap => Resource::svg(
            HeatmapDiagram::from_eulumdat(ldt, 500.0, 380.0).to_svg(500.0, 380.0, &theme),
        ),
        Live::Model => {
            #[cfg(feature = "gldf")]
            {
                let body = luminaire.body.as_ref()?;
                let model = crate::l3d_render::model(body)?;
                Resource::bytes(
                    "image/png",
                    crate::l3d_render::png(
                        &model,
                        Default::default(),
                        (640, 360),
                        Default::default(),
                    ),
                )
            }
            #[cfg(not(feature = "gldf"))]
            return None;
        }
        Live::Outdoor => {
            let p = crate::outdoor::Params::new(Some(ldt));
            let result = p.compute(ldt, &[]);
            Resource::svg(eulumdat::area::AreaSvg::iso_view(
                &result,
                600.0,
                450.0,
                &theme,
                env.app.read(|app| app.units),
            ))
        }
        Live::Sky => {
            use crate::ui::Screen;
            let mut sky = crate::screens::daylight::DaylightSky::open(env, &Vec::new());
            sky.hour = 15.0;
            let svg = crate::sky_viz::sky_dome_svg(&sky.moment(), &sky.place(), 2.5, 400.0, 225.0);
            Resource::svg(if env.has(crate::screens::CAP_CSS_VARIABLES) {
                svg
            } else {
                crate::sky_viz::plain(&svg, env.dark)
            })
        }
        Live::Weighting => {
            let (s, _) = crate::screens::spectral::spectrum_of(&luminaire.doc);
            if s.wavelengths.len() < 2 || s.wavelengths.len() != s.values.len() {
                return None;
            }
            let spd = eulumdat_spectrum::spd::Spd::new(&s.wavelengths, &s.values);
            let curve = eulumdat_spectrum::weighting::builtin_curve("ppix")?;
            let l = &env.locale.ui.weighting;
            Resource::svg(crate::weighting::chart_svg(
                &spd,
                &curve,
                env.dark,
                (&l.legend_spectrum, &l.legend_curve, &l.legend_product),
            ))
        }
        Live::Console => Resource::svg(console_svg(luminaire)),
        Live::Validation => {
            let found = eulumdat::validate(ldt);
            let mut rows: Vec<(String, String)> = found
                .iter()
                .take(5)
                .map(|w| (format!("⚠ {}", w.code), cut(&w.message, 38)))
                .collect();
            if rows.is_empty() {
                rows.push((
                    format!("✓ {}", env.locale.ui.validation_panel.all_passed),
                    String::new(),
                ));
                rows.push(("EN 13032 / IES LM-63".into(), String::new()));
            }
            Resource::svg(rows_svg(&cut(&ldt.luminaire_name, 40), &rows))
        }
        Live::Bim => {
            let lamp = ldt.lamp_sets.first();
            let mm = |v: f64| format!("{v:.0}");
            let rows = vec![
                (
                    env.locale.luminaire.info.manufacturer.clone(),
                    cut(&ldt.identification, 30),
                ),
                (
                    env.locale.luminaire.info.luminaire_number.clone(),
                    cut(&ldt.luminaire_number, 30),
                ),
                (
                    env.locale.luminaire.photometric.total_flux.clone(),
                    format!("{:.0} lm", ldt.luminous_flux()),
                ),
                (
                    env.locale.luminaire.electrical.power.clone(),
                    lamp.map_or("–".into(), |l| format!("{:.1} W", l.wattage_with_ballast)),
                ),
                (
                    format!(
                        "{} / {}",
                        env.locale.dashboard.columns.cct, env.locale.dashboard.columns.cri
                    ),
                    lamp.map_or("–".into(), |l| {
                        format!(
                            "{} / {}",
                            l.color_appearance.trim(),
                            l.color_rendering_group.trim()
                        )
                    }),
                ),
                (
                    env.locale.luminaire.physical.dimensions.clone(),
                    format!(
                        "{} × {} × {} mm",
                        mm(ldt.length),
                        mm(ldt.width),
                        mm(ldt.height)
                    ),
                ),
            ];
            Resource::svg(rows_svg(&cut(&ldt.luminaire_name, 40), &rows))
        }
        Live::Spectrum => {
            use eulumdat::atla::spectral::{SpectralDiagram, SpectralTheme};
            let (spd, _) = crate::screens::spectral::spectrum_of(&luminaire.doc);
            let theme = if env.dark {
                SpectralTheme::dark()
            } else {
                SpectralTheme::light()
            };
            Resource::svg(SpectralDiagram::from_spectral(&spd).to_svg(700.0, 400.0, &theme))
        }
        Live::Globe => Resource::svg(globe_svg()),
        Live::Rays => Resource::svg(rays_svg()),
        Live::Digitizer => Resource::svg(digitizer_svg()),
        Live::Quiz => Resource::svg(quiz_svg()),
        Live::Package => Resource::svg(package_svg()),
    })
}

/// `text` held to `n` characters.
fn cut(text: &str, n: usize) -> String {
    let text = text.trim();
    if text.chars().count() > n {
        text.chars().take(n - 1).collect::<String>() + "…"
    } else {
        text.to_string()
    }
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

const OPEN: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 225" width="400" height="225">"#;

/// A title and rows of name and value, in the theme's ink.
fn rows_svg(title: &str, rows: &[(String, String)]) -> String {
    let mut svg = String::from(OPEN);
    svg.push_str(&format!(
        r#"<text x="20" y="34" font-size="17" font-weight="600" fill="currentColor">{}</text>"#,
        esc(title)
    ));
    for (i, (name, value)) in rows.iter().enumerate() {
        let y = 70 + i * 28;
        svg.push_str(&format!(
            r##"<line x1="20" y1="{l}" x2="380" y2="{l}" stroke="currentColor" stroke-opacity="0.15"/><text x="20" y="{y}" font-size="14" fill="currentColor" fill-opacity="0.65">{}</text><text x="380" y="{y}" font-size="14" text-anchor="end" fill="currentColor">{}</text>"##,
            esc(name),
            esc(value),
            l = y + 9,
        ));
    }
    svg.push_str("</svg>");
    svg
}

/// A globe with its grid and a place marked.
fn globe_svg() -> String {
    let (cx, cy, r) = (200.0_f64, 112.0_f64, 96.0_f64);
    let mut svg = String::from(OPEN);
    svg.push_str(&format!(
        r##"<defs><radialGradient id="sea" cx="38%" cy="34%" r="75%"><stop offset="0" stop-color="#8fd0f5"/><stop offset="1" stop-color="#1d4f8a"/></radialGradient></defs><circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#sea)"/>"##
    ));
    for k in 1..6 {
        let rx = r * (f64::from(k) * 30.0_f64).to_radians().cos().abs();
        svg.push_str(&format!(
            r##"<ellipse cx="{cx}" cy="{cy}" rx="{rx:.1}" ry="{r}" fill="none" stroke="#ffffff" stroke-opacity="0.35"/>"##
        ));
    }
    for lat in [-60.0_f64, -30.0, 0.0, 30.0, 60.0] {
        let y = cy - r * lat.to_radians().sin();
        let half = r * lat.to_radians().cos();
        svg.push_str(&format!(
            r##"<line x1="{:.1}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="#ffffff" stroke-opacity="0.35"/>"##,
            cx - half,
            cx + half
        ));
    }
    svg.push_str(
        r##"<circle cx="214" cy="64" r="6" fill="#f97316" stroke="#ffffff" stroke-width="2"/><circle cx="214" cy="64" r="14" fill="none" stroke="#f97316" stroke-opacity="0.6"/></svg>"##,
    );
    svg
}

/// Rays leaving an LED, coloured by their wavelength.
fn rays_svg() -> String {
    let mut svg = String::from(OPEN);
    let colours = [
        "#6d28d9", "#2563eb", "#0891b2", "#16a34a", "#ca8a04", "#ea580c", "#dc2626",
    ];
    for i in 0..42 {
        let a = (-80.0 + f64::from(i) * 160.0 / 41.0).to_radians();
        let len = 150.0 + 40.0 * ((f64::from(i) * 1.7).sin() * 0.5 + 0.5);
        let (x, y) = (200.0 + len * a.sin(), 200.0 - len * a.cos());
        svg.push_str(&format!(
            r##"<line x1="200" y1="200" x2="{x:.1}" y2="{y:.1}" stroke="{}" stroke-opacity="0.7" stroke-width="1.5"/>"##,
            colours[i as usize % colours.len()]
        ));
    }
    svg.push_str(
        r##"<rect x="186" y="198" width="28" height="12" rx="2" fill="#e5e7eb" stroke="#6b7280"/></svg>"##,
    );
    svg
}

/// A chart picture with its curve traced and the box drawn round it.
fn digitizer_svg() -> String {
    let mut svg = String::from(OPEN);
    // the curve: a white LED's spectrum
    let mut d = String::from("M 50 190");
    let mut points = Vec::new();
    for i in 0..=60 {
        let x = 50.0 + f64::from(i) * 5.0;
        let nm = 380.0 + f64::from(i) * 6.67;
        let v = 0.9 * (-((nm - 452.0) / 12.0).powi(2)).exp()
            + 0.7 * (-((nm - 590.0) / 60.0).powi(2)).exp();
        let y = 190.0 - v * 150.0;
        d.push_str(&format!(" L {x:.1} {y:.1}"));
        if i % 10 == 0 {
            points.push((x, y));
        }
    }
    d.push_str(" L 350 190 Z");
    svg.push_str(&format!(
        r##"<line x1="50" y1="190" x2="360" y2="190" stroke="currentColor"/><line x1="50" y1="190" x2="50" y2="30" stroke="currentColor"/><path d="{d}" fill="#f59e0b" fill-opacity="0.35" stroke="#f59e0b" stroke-width="2"/>"##
    ));
    for (x, y) in points {
        svg.push_str(&format!(
            r##"<circle cx="{x:.1}" cy="{y:.1}" r="4" fill="#2563eb"/>"##
        ));
    }
    svg.push_str(
        r##"<rect x="40" y="22" width="330" height="178" fill="none" stroke="#2563eb" stroke-dasharray="7 5" stroke-width="1.5"/><text x="200" y="218" font-size="13" text-anchor="middle" fill="currentColor">380 … 780 nm → .spd</text></svg>"##,
    );
    svg
}

/// A question with its answers, the right one marked.
fn quiz_svg() -> String {
    let mut svg = String::from(OPEN);
    svg.push_str(
        r##"<circle cx="70" cy="112" r="44" fill="#2563eb" fill-opacity="0.15"/><text x="70" y="130" font-size="52" font-weight="700" text-anchor="middle" fill="#2563eb">?</text>"##,
    );
    for (i, right) in [false, true, false, false].iter().enumerate() {
        let y = 28 + i as i32 * 46;
        let (fill, mark) = if *right {
            ("#16a34a", "✓")
        } else {
            ("currentColor", "")
        };
        let opacity = if *right { "0.25" } else { "0.08" };
        svg.push_str(&format!(
            r##"<rect x="140" y="{y}" width="240" height="34" rx="17" fill="{fill}" fill-opacity="{opacity}"/><text x="160" y="{}" font-size="15" fill="currentColor">{}</text><text x="362" y="{}" font-size="16" text-anchor="end" fill="#16a34a">{mark}</text>"##,
            y + 23,
            ["A", "B", "C", "D"][i],
            y + 23
        ));
    }
    svg.push_str("</svg>");
    svg
}

/// A GLDF container and its parts.
fn package_svg() -> String {
    let mut svg = String::from(OPEN);
    svg.push_str(
        r##"<rect x="40" y="40" width="130" height="150" rx="10" fill="#f59e0b" fill-opacity="0.2" stroke="#b45309"/><text x="105" y="122" font-size="22" font-weight="700" text-anchor="middle" fill="#b45309">.gldf</text>"##,
    );
    for (i, name) in ["product.xml", "ldc / .ldt", "geo / .l3d", "image / .jpg"]
        .iter()
        .enumerate()
    {
        let y = 34 + i as i32 * 42;
        svg.push_str(&format!(
            r##"<path d="M 170 115 L 205 {}" stroke="currentColor" stroke-opacity="0.35"/><rect x="205" y="{y}" width="160" height="30" rx="5" fill="currentColor" fill-opacity="0.07" stroke="currentColor" stroke-opacity="0.3"/><text x="218" y="{}" font-size="14" fill="currentColor">{name}</text>"##,
            y + 15,
            y + 20
        ));
    }
    svg.push_str("</svg>");
    svg
}

/// A console asking the luminaire its values, in the console's own words.
fn console_svg(luminaire: &Luminaire) -> String {
    let esc = |t: &str| {
        t.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut name = luminaire.ldt.luminaire_name.trim().to_string();
    if name.chars().count() > 30 {
        name = name.chars().take(29).collect::<String>() + "…";
    }
    let lines: [(&str, String); 6] = [
        ("λ", "(LDT-NAME)".into()),
        ("", format!("\"{}\"", esc(&name))),
        ("λ", "(LDT-FLUX)".into()),
        ("", format!("{:.0}", luminaire.ldt.luminous_flux())),
        ("λ", "(LDT-SCALE 1.2)".into()),
        ("λ", "(APP-SHOW \"diagrams\")".into()),
    ];
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 225" width="400" height="225"><rect width="400" height="225" rx="10" fill="#1f2430"/>"##,
    );
    for (i, (prompt, text)) in lines.iter().enumerate() {
        let y = 38 + i * 32;
        let colour = if prompt.is_empty() {
            "#d0d4dc"
        } else {
            "#a6e3a1"
        };
        if !prompt.is_empty() {
            svg.push_str(&format!(
                r##"<text x="20" y="{y}" font-family="Menlo, Consolas, monospace" font-size="16" fill="#c792ea">{prompt}</text>"##
            ));
        }
        svg.push_str(&format!(
            r##"<text x="42" y="{y}" font-family="Menlo, Consolas, monospace" font-size="16" fill="{colour}">{text}</text>"##
        ));
    }
    svg.push_str("</svg>");
    svg
}

impl Overview {
    /// Every tool and the highlights, group by group.
    pub(super) fn showcase(&self, ui: &mut Ui<'_, Self>, tools: &[Tool], env: &Env) {
        let t = ui.locale();
        let words = Words::of(&env.lang);
        let title = format!("✨ {}", t.ui.app_bar.showcase);
        ui.section("showcase", title, |ui| {
            ui.hint(&t.ui.app_bar.showcase_intro).id("intro");
            if self.luminaire.is_none() {
                ui.hint(&t.ui.app_bar.showcase_sample).id("sample");
            }
            let drawn_key = self
                .luminaire
                .as_ref()
                .map_or(0, |l| std::sync::Arc::as_ptr(&l.doc) as usize as u64);
            let has_body = self.luminaire.as_ref().is_some_and(|l| l.body.is_some());
            for group in Group::ALL {
                if matches!(group, Group::Start | Group::Developer) {
                    continue;
                }
                let of_group: Vec<&Tool> =
                    tools.iter().filter(|tool| tool.group == group).collect();
                let highlights: Vec<(&Highlight, Target)> = HIGHLIGHTS
                    .iter()
                    .filter(|h| h.group == group)
                    // (without its picture where the shell has the landing
                    // page beside it: the web)
                    .filter(|h| welcome::has_picture(h.picture) || env.has(super::CAP_WEB_PAGES))
                    .filter_map(|h| {
                        crate::links::in_app(h.href, env)
                            .filter(|target| matches!(target, Target::Screen { .. }))
                            .map(|target| (h, target))
                    })
                    .collect();
                if of_group.is_empty() && highlights.is_empty() {
                    continue;
                }
                let id = serde_json::to_value(group)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default();
                ui.group(&format!("tools_{id}"), |ui| {
                    ui.heading(group.title(env)).id("title");
                    ui.grid(260.0, |ui| {
                        for tool in of_group {
                            let route = tool.route;
                            let picture = match picture_of(route) {
                                Picture::Live(Live::Model) if !has_body => {
                                    Picture::Live(Live::Package)
                                }
                                other => other,
                            };
                            let res = match picture {
                                Picture::Live(kind) => {
                                    let key =
                                        key_of(&(route, drawn_key, env.dark, format!("{kind:?}")));
                                    let made = ui.resource(
                                        &format!("{route}_picture"),
                                        key,
                                        move |m, env| {
                                            drawn(m)
                                                .and_then(|l| live(kind, &l, env))
                                                .unwrap_or_else(|| Resource::svg(""))
                                        },
                                    );
                                    Some((made, matches!(kind, Live::Model)))
                                }
                                Picture::Landing(name) => {
                                    welcome::landing_resource(ui, &format!("{route}_picture"), name)
                                }
                                Picture::None => None,
                            };
                            let card = ui
                                .card(route, &tool.title)
                                .icon(tool.icon)
                                .subtitle(&tool.about);
                            let card = match res {
                                Some((res, true)) => card.photo(res),
                                Some((res, false)) => card.picture(res),
                                None => card,
                            };
                            card.on_press(move |_, cx| Self::go(route, cx));
                        }
                        for (h, target) in highlights {
                            let title = h
                                .title
                                .iter()
                                .map(|k| words.get(k))
                                .collect::<Vec<_>>()
                                .join(": ");
                            let about = welcome::first_sentence(&words.get(h.about)).to_string();
                            let res = welcome::landing_resource(
                                ui,
                                &format!("hl_{}_picture", h.key),
                                h.picture,
                            );
                            let card = ui.card(&format!("hl_{}", h.key), title).subtitle(about);
                            let card = match res {
                                Some((res, true)) => card.photo(res),
                                Some((res, false)) => card.picture(res),
                                None => card,
                            };
                            card.fact("highlight", true)
                                .on_press(move |_, cx| welcome::go(&target, cx));
                        }
                        // the web's own demo pages (only where the shell serves them)
                        if env.has(super::CAP_WEB_PAGES) {
                            let f = &t.dashboard.features;
                            for (key, icon, title, about, href, of) in WEB_PAGES {
                                if of != group {
                                    continue;
                                }
                                let (title, about) = (title(f), about(f));
                                ui.card(&format!("page_{key}"), title)
                                    .icon(icon)
                                    .subtitle(about)
                                    .fact("page", href)
                                    .on_press(move |_, cx| {
                                        cx.effect(crate::ui::Effect::OpenUrl {
                                            url: href.to_string(),
                                        })
                                    });
                            }
                        }
                    })
                    .id("cards");
                });
            }
        })
        .collapsible()
        .open(self.showcase_open)
        .on_open(|m, open, cx| {
            m.showcase_open = open;
            cx.store(SHOWCASE_KEY, (!open).then_some("0"));
        });
    }
}

/// The web's own demo pages: key, icon, title, what it is, the page, its
/// group.
type Words2 = fn(&eulumdat_i18n::DashboardFeatures) -> &String;
const WEB_PAGES: [(&str, &str, Words2, Words2, &str, Group); 1] = [(
    "greenhouse_demo",
    "🌱",
    |f| &f.greenhouse_title,
    |f| &f.greenhouse_desc,
    "?wasm=greenhouse_demo",
    Group::Design,
)];

/// The kept value: "0" = the showcase folded.
pub(super) const SHOWCASE_KEY: &str = "overview_showcase";
