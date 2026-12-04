//! The web app's deep links as screens of this app: the landing page's
//! examples (`app/#tab=spectral&sample=demo-led-3000k&spectralview=colour-quality`,
//! `app/#interior?preset=2&sample=demo-led-3000k&sensor=demo0`) and older
//! links open the same view on every shell. A link to a tool or a sample this
//! app does not have yet, or to another site, opens on the web.

use crate::ui::LinkPairs;

/// The website the web app and the landing page live on.
pub const SITE: &str = "https://candelabra.eu/";

/// The TM-25 viewer's site (the same build's viewer, under its own name).
const TM25_SITE: &str = "https://tm25.eu";

/// Where a link goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A screen of the app, in the state of `link`, after `sample` became
    /// the luminaire in work.
    Screen {
        route: String,
        link: LinkPairs,
        sample: Option<String>,
    },
    /// A page on the web (another site, or a tool not yet here).
    Web(String),
}

/// A web tab: its id, the route it is here, the link it adds.
type Tab = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The web app's tab ids and the routes and links they are here.
const TABS: &[Tab] = &[
    ("dashboard", "overview", &[]),
    ("info", "luminaire-data", &[]),
    ("intensity", "intensity-table", &[]),
    ("diagrams", "diagrams", &[]),
    ("polar", "diagrams", &[("diagram", "polar")]),
    ("cartesian", "diagrams", &[("diagram", "cartesian")]),
    ("3d", "diagrams", &[("diagram", "3d")]),
    ("heatmap", "diagrams", &[("diagram", "heatmap")]),
    ("cone", "diagrams", &[("diagram", "cone")]),
    ("isolux", "diagrams", &[("diagram", "isolux")]),
    ("isocandela", "diagrams", &[("diagram", "isocandela")]),
    ("iso-view", "diagrams", &[("diagram", "iso-view")]),
    ("vh", "diagrams", &[("diagram", "vh")]),
    ("lcs", "diagrams", &[("diagram", "lcs")]),
    ("bug", "diagrams", &[("diagram", "bug")]),
    ("validation", "validation", &[]),
    ("bim", "bim", &[]),
    ("compare", "compare", &[]),
    ("spectral", "spectral", &[]),
    ("spectrum-lab", "spectrum-lab", &[]),
    ("daylight", "daylight-sky", &[]),
    ("greenhouse-tab", "ppfd", &[]),
    ("goniosim", "goniometer", &[]),
    ("street", "street", &[]),
    ("sensor", "sensors", &[]),
    ("interior", "interior", &[]),
    // drawn by the shell (the native apps' path tracer)
    ("light-scene", "light-scene", &[]),
];

/// A sample this app has.
fn known(sample: &str) -> bool {
    crate::demo::find(sample).is_some()
}

/// A link's value with its `%xx` read.
fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((high * 16 + low) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The pairs of a query (`a=1&b=2`).
pub fn pairs(query: &str) -> LinkPairs {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), decode(v)))
        .collect()
}

/// Where a link of the app's own pages goes in a shell (`env`): a screen of
/// the app, or another site. Never the website of the web app itself: what
/// the app does not have is mentioned, not linked (`None`).
pub fn in_app(href: &str, env: &crate::ui::Env) -> Option<Target> {
    match target_for(href, env) {
        Target::Web(url) if url.starts_with(SITE) => None,
        other => Some(other),
    }
}

/// Where `href` goes in a shell (`env`): as [`target`], and a tool the
/// shell draws itself (the Light scene, the globe, the Skyglow demo, the
/// TM-25 viewer) on the web where it cannot.
pub fn target_for(href: &str, env: &crate::ui::Env) -> Target {
    let target = target(href);
    match &target {
        // the TM-25 panel by itself where the shell runs no viewer
        Target::Screen { route, .. }
            if route == crate::screens::catalog::TM25
                && !env.has(crate::screens::tm25::CAP_TM25) =>
        {
            Target::Screen {
                route: <crate::screens::tm25::Tm25Panel as crate::ui::Screen>::ROUTE.into(),
                link: Vec::new(),
                sample: None,
            }
        }
        Target::Screen { route, .. }
            if crate::screens::catalog::shell_capability(route)
                .is_some_and(|cap| !env.has(cap)) =>
        {
            let href = href.trim().replace("&amp;", "&");
            if href.starts_with("http://") || href.starts_with("https://") {
                Target::Web(href)
            } else {
                Target::Web(format!("{SITE}{}", href.trim_start_matches('/')))
            }
        }
        _ => target,
    }
}

/// Where `href` goes (a link of the landing page: `app/…`, `https://…`, or
/// a page beside the landing page).
pub fn target(href: &str) -> Target {
    let href = href.trim().replace("&amp;", "&");
    let web = || Target::Web(format!("{SITE}{}", href.trim_start_matches('/')));
    // tm25.eu is the TM-25 viewer of this build: in the app where it runs
    if href == TM25_SITE || href.starts_with(&format!("{TM25_SITE}/")) || href == "app/?wasm=tm25" {
        return Target::Screen {
            route: crate::screens::catalog::TM25.into(),
            link: Vec::new(),
            sample: None,
        };
    }
    if href.starts_with("http://") || href.starts_with("https://") {
        return Target::Web(href);
    }
    // the credits of the Skyglow demo's castle: in its panel
    if href == "vischering-credits.html" {
        return Target::Screen {
            route: "skyglow".into(),
            link: vec![
                ("scene".into(), "vischering".into()),
                ("credits".into(), "1".into()),
            ],
            sample: None,
        };
    }
    let Some(rest) = href.strip_prefix("app/") else {
        return web();
    };
    let (route, mut link) = if rest.is_empty() || rest == "#" {
        // the workbench itself
        ("overview", Vec::new())
    } else if rest == "quiz.html" {
        ("quiz", Vec::new())
    } else if let Some(query) = rest.strip_prefix("?wasm=skyglow_demo") {
        // the Skyglow demo, its scene from the link
        let link = pairs(query.trim_start_matches('&'))
            .into_iter()
            .filter(|(k, _)| k == "scene")
            .collect();
        ("skyglow", link)
    } else if rest == "?wasm=greenhouse_demo" || rest == "?wasm=greenhouse" {
        // the greenhouse demo
        ("greenhouse", Vec::new())
    } else if let Some(query) = rest.strip_prefix("#interior?") {
        ("interior", pairs(query))
    } else if let Some(query) = rest.strip_prefix('#') {
        let mut link = pairs(query);
        let Some(i) = link.iter().position(|(k, _)| k == "tab") else {
            return web();
        };
        let tab = link.remove(i).1;
        let Some((_, route, extra)) = TABS.iter().find(|t| t.0 == tab) else {
            return web();
        };
        for (k, v) in extra.iter() {
            if !link.iter().any(|(key, _)| key == k) {
                link.push((k.to_string(), v.to_string()));
            }
        }
        (*route, link)
    } else {
        // `?wasm=…` (the demos), `quiz.html` …: the web's
        return web();
    };
    // the workbench is the luminaire hub until the overview is here
    let route = if route == "overview" && !crate::screens::ROUTES.contains(&"overview") {
        "luminaire"
    } else {
        route
    };
    let shell = crate::screens::catalog::SHELL_ROUTES.contains(&route);
    if !crate::screens::ROUTES.contains(&route) && !shell {
        return web();
    }
    let sample = link
        .iter()
        .position(|(k, _)| k == "sample")
        .map(|i| link.remove(i).1);
    // a luminaire this app does not have (a vendor template): on the web
    let unknown = sample.as_deref().is_some_and(|s| !known(s))
        || link.iter().any(|(k, v)| k == "compare" && !known(v));
    if unknown {
        return web();
    }
    Target::Screen {
        route: route.to_string(),
        link,
        sample,
    }
}

/// Text of the landing page's strings: tags gone, entities read, and the
/// links it held (label, address) in their order.
pub fn plain(text: &str) -> (String, Vec<(String, String)>) {
    let mut out = String::new();
    let mut links = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let Some(end) = tail.find('>') else {
            out.push_str(tail);
            rest = "";
            break;
        };
        let tag = &tail[1..end];
        if let Some(attrs) = tag.strip_prefix("a ") {
            // <a href="…">label</a>
            let href = attrs
                .split("href=\"")
                .nth(1)
                .and_then(|h| h.split('"').next())
                .unwrap_or_default()
                .to_string();
            let after = &tail[end + 1..];
            let (label, next) = match after.find("</a>") {
                Some(close) => (&after[..close], &after[close + 4..]),
                None => (after, ""),
            };
            let label = entities(label);
            out.push_str(&label);
            links.push((label, entities(&href)));
            rest = next;
        } else {
            rest = &tail[end + 1..];
        }
    }
    out.push_str(rest);
    (entities(&out), links)
}

fn entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", "\u{a0}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(route: &str, link: &[(&str, &str)], sample: Option<&str>) -> Target {
        Target::Screen {
            route: route.into(),
            link: link
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            sample: sample.map(str::to_string),
        }
    }

    #[test]
    fn the_landing_page_s_examples() {
        assert_eq!(
            target("app/#tab=spectral&amp;sample=demo-led-3000k&amp;spectralview=colour-quality"),
            screen(
                "spectral",
                &[("spectralview", "colour-quality")],
                Some("demo-led-3000k")
            )
        );
        assert_eq!(
            target("app/#interior?preset=2&amp;sample=demo-led-3000k&amp;sensor=demo0"),
            screen(
                "interior",
                &[("preset", "2"), ("sensor", "demo0")],
                Some("demo-led-3000k")
            )
        );
        assert_eq!(
            target("app/#tab=sensor&amp;sensor=demo&amp;sensorview=3d"),
            screen("sensors", &[("sensor", "demo"), ("sensorview", "3d")], None)
        );
        assert_eq!(target("app/#tab=street"), screen("street", &[], None));
        assert_eq!(
            target("app/#tab=cartesian&sample=road-luminaire"),
            screen(
                "diagrams",
                &[("diagram", "cartesian")],
                Some("road-luminaire")
            )
        );
        // the shape of an L-shaped office travels as it is
        match target("app/#interior?preset=0&shape=0,0;1,0;1,0.5&em=1") {
            Target::Screen { link, .. } => {
                assert!(link.contains(&("shape".into(), "0,0;1,0;1,0.5".into())))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_light_scene_where_the_shell_draws_it() {
        let href =
            "app/#tab=light-scene&sample=tm-33-23-horticultural-led&scene=greenhouse&mode=isolux";
        let here = screen(
            "light-scene",
            &[("scene", "greenhouse"), ("mode", "isolux")],
            Some("tm-33-23-horticultural-led"),
        );
        assert_eq!(target(href), here);
        let with = crate::ui::Env::new("en").with_caps(&["light_scene"]);
        assert_eq!(target_for(href, &with), here);
        // a shell without one: the web's
        assert_eq!(
            target_for(href, &crate::ui::Env::new("en")),
            Target::Web(format!("https://candelabra.eu/{href}"))
        );
        // the two IES files of one luminaire, compared
        assert_eq!(
            target(
                "app/#tab=compare&amp;sample=aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-cie&amp;compare=aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-iesna&amp;diagram=heatmap"
            ),
            screen(
                "compare",
                &[
                    (
                        "compare",
                        "aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-iesna"
                    ),
                    ("diagram", "heatmap")
                ],
                Some("aec-maxwell-8-t4-luxeon-5050-square-with-glass-measured-cie")
            )
        );
    }

    #[test]
    fn what_is_not_here_opens_on_the_web() {
        // a vendor template the app does not have
        assert!(matches!(
            target("app/#tab=compare&sample=aec-maxwell-8-t4&compare=aec-maxwell-8-t4-iesna"),
            Target::Web(_)
        ));
        assert_eq!(
            target("https://gldf.icu"),
            Target::Web("https://gldf.icu".into())
        );
    }

    /// The TM-25 viewer (tm25.eu and the web app's `?wasm=tm25`) is a tool
    /// of the shells that run it; elsewhere the TM-25 panel by itself (it
    /// reads ray files itself, no 3D view of the rays).
    #[test]
    fn the_tm25_viewer() {
        assert_eq!(target("app/?wasm=tm25"), screen("tm25", &[], None));
        assert_eq!(target("https://tm25.eu"), screen("tm25", &[], None));
        let plain = crate::ui::Env::new("en");
        assert_eq!(
            in_app("https://tm25.eu", &plain),
            Some(screen("tm25-panel", &[], None))
        );
        assert_eq!(
            in_app("app/?wasm=tm25", &plain),
            Some(screen("tm25-panel", &[], None))
        );
        let with = crate::ui::Env::new("en").with_caps(&[crate::screens::tm25::CAP_TM25]);
        assert_eq!(
            in_app("https://tm25.eu", &with),
            Some(screen("tm25", &[], None))
        );
    }

    /// The Skyglow demo and its castle's credits are a tool of the shells
    /// that run it; elsewhere they are not offered.
    #[test]
    fn the_greenhouse_demo() {
        assert_eq!(
            target("app/?wasm=greenhouse_demo"),
            screen("greenhouse", &[], None)
        );
        let plain = crate::ui::Env::new("en");
        assert!(in_app("app/?wasm=greenhouse_demo", &plain).is_none());
        let with = crate::ui::Env::new("en").with_caps(&[crate::screens::catalog::CAP_GREENHOUSE]);
        assert!(in_app("app/?wasm=greenhouse_demo", &with).is_some());
    }

    #[test]
    fn the_skyglow_demo() {
        assert_eq!(
            target("app/?wasm=skyglow_demo&amp;scene=vischering"),
            screen("skyglow", &[("scene", "vischering")], None)
        );
        assert_eq!(
            target("app/?wasm=skyglow_demo"),
            screen("skyglow", &[], None)
        );
        assert_eq!(
            target("vischering-credits.html"),
            screen(
                "skyglow",
                &[("scene", "vischering"), ("credits", "1")],
                None
            )
        );
        let plain = crate::ui::Env::new("en");
        assert!(in_app("app/?wasm=skyglow_demo", &plain).is_none());
        let with = crate::ui::Env::new("en").with_caps(&[crate::screens::skyglow::CAP_SKYGLOW]);
        assert!(matches!(
            in_app("vischering-credits.html", &with),
            Some(Target::Screen { .. })
        ));
    }

    #[test]
    fn the_workbench_itself() {
        let expected = if crate::screens::ROUTES.contains(&"overview") {
            "overview"
        } else {
            "luminaire"
        };
        assert_eq!(target("app/"), screen(expected, &[], None));
    }

    #[test]
    fn text_with_links() {
        let (text, links) = plain(
            "Open a sample: <a href=\"app/#tab=street&amp;sample=road-luminaire\">street</a> · \
             <a href=\"https://gldf.icu\">gldf.icu</a> &amp; more.",
        );
        assert_eq!(text, "Open a sample: street · gldf.icu & more.");
        assert_eq!(
            links,
            vec![
                (
                    "street".to_string(),
                    "app/#tab=street&sample=road-luminaire".to_string()
                ),
                ("gldf.icu".to_string(), "https://gldf.icu".to_string()),
            ]
        );
        assert_eq!(decode("a%20b%2Cc"), "a b,c");
    }
}
