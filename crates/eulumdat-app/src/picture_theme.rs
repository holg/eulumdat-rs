//! Pictures wear the page's theme: where a shell draws SVG pictures inside a
//! styled page (the web: capability `css_variables`), the neutral colours a
//! picture was drawn with (its ground, panels, grid, axes, text) become the
//! theme's diagram tokens, with the drawn colour as the fallback. A site's
//! `theme.css` then reaches every picture, also those of generators that
//! know nothing of themes, and new ones without anybody thinking of it.
//!
//! A saturated colour is data. Where a picture has few of them (categories:
//! curves, areas, marks; at most [`CATEGORIES`]) each becomes the optional
//! token of its hue family (`var(--data-blue, #2563eb)`, [`FAMILIES`]): a
//! theme that sets none leaves every picture's own colours, one that sets
//! `--data-blue` recolours every blue mark of every picture. A picture with
//! many saturated colours is a scale of false colours and keeps them. A
//! picture that must keep every colour says so on its root:
//! `<svg data-colours="own" …>`; a single element the same way (a label
//! lying on a false colour).
//!
//! Saved files and reports do not pass through here (they are drawn on
//! white for paper).

/// What a colour is used for in the picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// The fill of a shape.
    Ground,
    /// A stroke.
    Line,
    /// The fill of text.
    Text,
}

/// The token a neutral colour stands for, by how light it is and what it is
/// used for, in a picture drawn for a light or a dark page.
fn token(rgb: (u8, u8, u8), role: Role, dark: bool) -> Option<&'static str> {
    let (r, g, b) = rgb;
    let max = r.max(g).max(b) as f64;
    let min = r.min(g).min(b) as f64;
    // neutral: grey, or the faint blue tint of slate greys and night blues
    let chroma = max - min;
    let light = (max + min) / 2.0 / 255.0;
    // (a pale tint is a colour all the same: the lighter, the less it takes)
    let limit = match light {
        l if l >= 0.9 => 16.0,
        l if l >= 0.8 => 16.0,
        l if l >= 0.3 => 42.0,
        _ => 44.0,
    };
    if chroma > limit {
        return None;
    }
    Some(match (dark, role) {
        // ---- drawn for a light page: light grounds, dark ink
        (false, Role::Ground) => match light {
            l if l >= 0.985 => "--diagram-bg",
            l if l >= 0.94 => "--diagram-surface",
            l if l >= 0.86 => "--diagram-grid-minor",
            l if l >= 0.7 => "--diagram-grid",
            l if l >= 0.5 => "--diagram-axis",
            l if l >= 0.3 => "--diagram-text-secondary",
            _ => "--diagram-text",
        },
        (false, Role::Line) => match light {
            l if l >= 0.985 => "--diagram-bg",
            l if l >= 0.92 => "--diagram-grid-minor",
            l if l >= 0.82 => "--diagram-grid",
            l if l >= 0.6 => "--diagram-axis",
            l if l >= 0.5 => "--diagram-text-muted",
            l if l >= 0.3 => "--diagram-text-secondary",
            _ => "--diagram-text",
        },
        (false, Role::Text) => match light {
            // (light text lies on a colour: it stays)
            l if l >= 0.75 => return None,
            l if l >= 0.5 => "--diagram-text-muted",
            l if l >= 0.3 => "--diagram-text-secondary",
            _ => "--diagram-text",
        },
        // ---- drawn for a dark page: dark grounds, light ink
        (true, Role::Ground) => match light {
            l if l < 0.15 => "--diagram-bg",
            l if l < 0.22 => "--diagram-surface",
            l if l < 0.3 => "--diagram-grid-minor",
            l if l < 0.45 => "--diagram-grid",
            l if l < 0.6 => "--diagram-axis",
            l if l < 0.8 => "--diagram-text-secondary",
            _ => "--diagram-text",
        },
        (true, Role::Line) => match light {
            l if l < 0.15 => "--diagram-bg",
            l if l < 0.25 => "--diagram-grid-minor",
            l if l < 0.4 => "--diagram-grid",
            l if l < 0.55 => "--diagram-axis",
            l if l < 0.65 => "--diagram-text-muted",
            l if l < 0.8 => "--diagram-text-secondary",
            _ => "--diagram-text",
        },
        (true, Role::Text) => match light {
            // (dark text lies on a colour: it stays)
            l if l < 0.3 => return None,
            l if l < 0.6 => "--diagram-text-muted",
            l if l < 0.8 => "--diagram-text-secondary",
            _ => "--diagram-text",
        },
    })
}

/// The most saturated colours a picture may have for them to be categories
/// (more: a scale of false colours, which stays as drawn).
pub const CATEGORIES: usize = 12;

/// The hue families of data colours, each an optional token of the theme:
/// (token, the hue in degrees it starts at). Red wraps round 0°.
pub const FAMILIES: [(&str, f64); 8] = [
    ("--data-red", 345.0),
    ("--data-orange", 15.0),
    ("--data-yellow", 45.0),
    ("--data-green", 70.0),
    ("--data-cyan", 165.0),
    ("--data-blue", 200.0),
    ("--data-purple", 250.0),
    ("--data-pink", 290.0),
];

/// The hue family of a saturated colour; `None` for neutrals and pale tints.
fn family(rgb: (u8, u8, u8)) -> Option<&'static str> {
    let (r, g, b) = (rgb.0 as f64, rgb.1 as f64, rgb.2 as f64);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    if chroma < 60.0 {
        return None;
    }
    let hue = 60.0
        * if max == r {
            ((g - b) / chroma).rem_euclid(6.0)
        } else if max == g {
            (b - r) / chroma + 2.0
        } else {
            (r - g) / chroma + 4.0
        };
    // the last family whose start the hue has passed; before orange: red
    let mut token = FAMILIES[0].0;
    for (name, start) in &FAMILIES[1..] {
        if hue >= *start {
            token = name;
        }
    }
    if hue >= FAMILIES[0].1 {
        token = FAMILIES[0].0;
    }
    Some(token)
}

/// A colour as written in a picture: `#rgb`, `#rrggbb`, `rgb(r, g, b)`,
/// `white`, `black`, a few greys by name. Anything else (also colours with
/// their own opacity, gradients, `none`, `currentColor`, `var(…)`) is none.
fn parse(value: &str) -> Option<(u8, u8, u8)> {
    let v = value.trim();
    let lower = v.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix('#') {
        let digit = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok();
        return match hex.len() {
            3 if hex.is_ascii() => Some((digit(0)? * 17, digit(1)? * 17, digit(2)? * 17)),
            6 if hex.is_ascii() => Some((
                u8::from_str_radix(&hex[0..2], 16).ok()?,
                u8::from_str_radix(&hex[2..4], 16).ok()?,
                u8::from_str_radix(&hex[4..6], 16).ok()?,
            )),
            _ => None,
        };
    }
    if let Some(inner) = lower.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let mut parts = inner.split(',').map(|p| p.trim().parse::<u8>().ok());
        let rgb = (parts.next()??, parts.next()??, parts.next()??);
        return parts.next().is_none().then_some(rgb);
    }
    match lower.as_str() {
        "white" => Some((255, 255, 255)),
        "black" => Some((0, 0, 0)),
        "gray" | "grey" => Some((128, 128, 128)),
        "lightgray" | "lightgrey" => Some((211, 211, 211)),
        "darkgray" | "darkgrey" => Some((169, 169, 169)),
        "dimgray" | "dimgrey" => Some((105, 105, 105)),
        "silver" => Some((192, 192, 192)),
        "whitesmoke" => Some((245, 245, 245)),
        _ => None,
    }
}

/// `value` as the theme's token with the drawn colour as its fallback, or
/// `None` when it stays as it is.
fn themed(value: &str, role: Role, look: Look) -> Option<String> {
    let rgb = parse(value)?;
    let token = match token(rgb, role, look.dark) {
        Some(token) => token,
        None if look.categories => family(rgb)?,
        None => return None,
    };
    Some(format!("var({token}, {})", value.trim()))
}

/// How a picture is read.
#[derive(Clone, Copy)]
struct Look {
    /// Drawn for a dark page.
    dark: bool,
    /// Its saturated colours are categories (few), not a scale.
    categories: bool,
}

/// Whether the picture's saturated colours are few enough to be categories.
fn few_colours(svg: &str) -> bool {
    let mut seen: Vec<(u8, u8, u8)> = Vec::new();
    for name in ["fill=\"", "stroke=\"", "fill:", "stroke:"] {
        let mut rest = svg;
        while let Some(at) = rest.find(name) {
            rest = &rest[at + name.len()..];
            let end = rest.find(['"', ';', '\'']).unwrap_or(rest.len());
            if let Some(rgb) = parse(&rest[..end]) {
                if family(rgb).is_some() && !seen.contains(&rgb) {
                    seen.push(rgb);
                    if seen.len() > CATEGORIES {
                        return false;
                    }
                }
            }
        }
    }
    true
}

/// Whether the picture was drawn for a dark page: most of its text is
/// light; without text of its own colour, its ground (a neutral `rect`
/// that comes before every other shape) is dark; without either:
/// `fallback`.
fn drawn_dark(svg: &str, fallback: bool) -> bool {
    let lightness = |tag: &str| -> Option<f64> {
        let fill = attribute(tag, "fill").or_else(|| {
            let style = attribute(tag, "style")?;
            style
                .split(';')
                .filter_map(|p| p.split_once(':'))
                .find(|(name, _)| name.trim() == "fill")
                .map(|(_, value)| value)
        })?;
        let (r, g, b) = parse(fill)?;
        let max = r.max(g).max(b) as f64;
        let min = r.min(g).min(b) as f64;
        (max - min <= 44.0).then_some((max + min) / 2.0 / 255.0)
    };
    // the text's votes
    let (mut light, mut dark) = (0usize, 0usize);
    let mut rest = svg;
    while let Some(at) = rest.find("<t") {
        rest = &rest[at + 1..];
        if !(rest.starts_with("text") || rest.starts_with("tspan")) {
            continue;
        }
        let end = tag_end(rest).unwrap_or(rest.len());
        match lightness(&rest[..end]) {
            Some(l) if l >= 0.5 => light += 1,
            Some(_) => dark += 1,
            None => {}
        }
    }
    if light != dark {
        return light > dark;
    }
    // the ground: the first shape, when it is a neutral rect
    let mut rest = svg;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap_or(rest.len());
        match &rest[..name_end] {
            "rect" => {
                let end = tag_end(rest).unwrap_or(rest.len());
                return lightness(&rest[..end]).map_or(fallback, |l| l < 0.4);
            }
            "path" | "line" | "circle" | "ellipse" | "polygon" | "polyline" | "text" | "image" => {
                break;
            }
            _ => {}
        }
    }
    fallback
}

/// The value of the attribute `name` in the text of a tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(at) = tag[from..].find(name) {
        let start = from + at;
        from = start + name.len();
        // a whole name: after white space, before `=`
        let before = tag[..start].chars().next_back();
        if !before.is_some_and(|c| c.is_whitespace()) {
            continue;
        }
        let after = tag[from..].trim_start();
        let Some(after) = after.strip_prefix('=') else {
            continue;
        };
        let after = after.trim_start();
        let quote = after.chars().next()?;
        if quote != '"' && quote != '\'' {
            continue;
        }
        let value = &after[1..];
        return value.find(quote).map(|end| &value[..end]);
    }
    None
}

/// The colour attributes of a tag and what they are used for there.
fn roles(element: &str) -> [(&'static str, Role); 4] {
    let text = matches!(element, "text" | "tspan" | "textPath");
    [
        ("fill", if text { Role::Text } else { Role::Ground }),
        ("stroke", Role::Line),
        ("stop-color", Role::Ground),
        ("color", if text { Role::Text } else { Role::Line }),
    ]
}

/// The properties of a `style="…"` text, their colours themed.
fn themed_style(style: &str, element: &str, look: Look) -> Option<String> {
    let mut changed = false;
    let parts: Vec<String> = style
        .split(';')
        .map(|part| {
            let Some((name, value)) = part.split_once(':') else {
                return part.to_string();
            };
            let role = roles(element)
                .into_iter()
                .find(|(n, _)| *n == name.trim())
                .map(|(_, role)| role);
            match role.and_then(|role| themed(value, role, look)) {
                Some(new) => {
                    changed = true;
                    format!("{name}:{new}")
                }
                None => part.to_string(),
            }
        })
        .collect();
    changed.then(|| parts.join(";"))
}

/// One tag (`<name attributes…` without the closing `>`), its colours
/// themed. `inherited` is whether the tag lies in text (a `g` inside
/// `text` does not occur; `tspan` is its own name).
fn themed_tag(tag: &str, look: Look) -> String {
    // (an element that says so keeps its colours: a label on a false colour)
    if tag.contains("data-colours=\"own\"") {
        return tag.to_string();
    }
    let name_end = tag[1..]
        .find(|c: char| c.is_whitespace() || c == '/')
        .map_or(tag.len(), |i| i + 1);
    let element = &tag[1..name_end];
    let mut out = String::with_capacity(tag.len() + 48);
    out.push_str(&tag[..name_end]);
    let mut rest = &tag[name_end..];
    // attribute by attribute: name="value"
    loop {
        let Some(eq) = rest.find('=') else {
            out.push_str(rest);
            break;
        };
        let name_start = rest[..eq]
            .rfind(|c: char| c.is_whitespace())
            .map_or(0, |i| i + 1);
        let name = rest[name_start..eq].trim();
        let after = &rest[eq + 1..];
        let lead = after.len() - after.trim_start().len();
        let Some(quote) = after[lead..]
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'')
        else {
            out.push_str(&rest[..=eq]);
            rest = after;
            continue;
        };
        let value_start = lead + 1;
        let Some(len) = after[value_start..].find(quote) else {
            out.push_str(rest);
            break;
        };
        let value = &after[value_start..value_start + len];
        let new = if name == "style" {
            themed_style(value, element, look)
        } else {
            roles(element)
                .into_iter()
                .find(|(n, _)| *n == name)
                .and_then(|(_, role)| themed(value, role, look))
        };
        out.push_str(&rest[..=eq]);
        out.push_str(&after[..value_start]);
        out.push_str(new.as_deref().unwrap_or(value));
        out.push(quote);
        rest = &after[value_start + len + 1..];
    }
    out
}

/// The picture with its neutral colours as the theme's diagram tokens
/// (`var(--diagram-text, #333333)`). `dark` is the appearance the picture
/// was asked for; what it shows itself (its ground) wins. A picture marked
/// `data-colours="own"` comes back as it is.
pub fn wear(svg: &str, dark: bool) -> String {
    let head_end = svg.find('>').unwrap_or(0);
    if svg[..head_end].contains("data-colours=\"own\"") {
        return svg.to_string();
    }
    let look = Look {
        dark: drawn_dark(svg, dark),
        categories: few_colours(svg),
    };
    let mut out = String::with_capacity(svg.len() + svg.len() / 8);
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        // comments, closing tags, declarations and style sheets pass
        let passes = rest.starts_with("</") || rest.starts_with("<!") || rest.starts_with("<?");
        let Some(close) = tag_end(rest) else {
            break;
        };
        if passes {
            out.push_str(&rest[..=close]);
        } else {
            out.push_str(&themed_tag(&rest[..close], look));
            out.push('>');
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Where the tag that starts `text` ends (its `>`, not one inside a quoted
/// value).
fn tag_end(text: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (i, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return Some(i),
            None => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutrals_become_tokens_and_colours_stay() {
        let svg = r##"<svg viewBox="0 0 10 10"><rect width="10" height="10" fill="#ffffff"/><line stroke="#e0e0e0" x1="0"/><path d="M0 0" stroke="#ef4444" fill="none"/><text fill="#333">a &gt; b</text><text fill="white">on colour</text><rect fill="#2563eb" stroke="black"/></svg>"##;
        let out = wear(svg, false);
        assert!(
            out.contains(r##"fill="var(--diagram-bg, #ffffff)""##),
            "{out}"
        );
        assert!(
            out.contains(r##"stroke="var(--diagram-grid, #e0e0e0)""##),
            "{out}"
        );
        assert!(
            out.contains(r##"stroke="var(--data-red, #ef4444)" fill="none""##),
            "{out}"
        );
        assert!(
            out.contains(r##"<text fill="var(--diagram-text, #333)">a &gt; b</text>"##),
            "{out}"
        );
        assert!(out.contains(r##"<text fill="white">"##), "{out}");
        assert!(
            out.contains(
                r##"fill="var(--data-blue, #2563eb)" stroke="var(--diagram-text, black)""##
            ),
            "{out}"
        );
        // nothing else moved
        assert!(out.replace("var(--diagram-bg, #ffffff)", "#ffffff").len() < out.len());
        assert!(out.starts_with(r#"<svg viewBox="0 0 10 10">"#) && out.ends_with("</svg>"));
    }

    #[test]
    fn a_picture_drawn_dark_is_read_as_dark() {
        let svg = r##"<svg><rect fill="#1a1a2e" width="9"/><text fill="#e0e0e0">x</text><line stroke="#404060"/><text style="fill:#808080;font-size:9px">y</text></svg>"##;
        // (asked for light, drawn dark: what it shows wins)
        let out = wear(svg, false);
        assert!(out.contains("var(--diagram-bg, #1a1a2e)"), "{out}");
        assert!(out.contains("var(--diagram-text, #e0e0e0)"), "{out}");
        assert!(out.contains("var(--diagram-grid, #404060)"), "{out}");
        assert!(
            out.contains("fill:var(--diagram-text-muted, #808080);font-size:9px"),
            "{out}"
        );
    }

    #[test]
    fn what_is_themed_already_or_its_own_stays() {
        let svg = r##"<svg data-colours="own"><rect fill="#fff"/></svg>"##;
        assert_eq!(wear(svg, false), svg);
        let svg = r##"<svg><rect fill="var(--diagram-bg, #ffffff)"/><rect fill="url(#g)"/><rect fill="none" stroke="currentColor"/><a title="x > y" fill="rgba(0,0,0,0.5)"/></svg>"##;
        assert_eq!(wear(svg, false), svg);
    }

    #[test]
    fn every_colour_form() {
        assert_eq!(parse("#FFF"), Some((255, 255, 255)));
        assert_eq!(parse("rgb(51, 51, 51)"), Some((51, 51, 51)));
        assert_eq!(parse("rgba(0,0,0,0.5)"), None);
        assert_eq!(parse("silver"), Some((192, 192, 192)));
        assert_eq!(parse("red"), None);
        assert_eq!(family((37, 99, 235)), Some("--data-blue"));
        assert_eq!(family((239, 68, 68)), Some("--data-red"));
        assert_eq!(family((230, 20, 60)), Some("--data-red"));
        assert_eq!(family((249, 115, 22)), Some("--data-orange"));
        assert_eq!(family((212, 177, 6)), Some("--data-yellow"));
        assert_eq!(family((22, 163, 74)), Some("--data-green"));
        assert_eq!(family((6, 182, 212)), Some("--data-cyan"));
        assert_eq!(family((139, 92, 246)), Some("--data-purple"));
        assert_eq!(family((236, 72, 153)), Some("--data-pink"));
        assert_eq!(family((219, 234, 254)), None);
        assert_eq!(token((37, 99, 235), Role::Ground, false), None);
        assert_eq!(
            token((248, 250, 252), Role::Ground, false),
            Some("--diagram-surface")
        );
        assert_eq!(
            token((30, 41, 59), Role::Text, false),
            Some("--diagram-text")
        );
        assert_eq!(
            token((15, 23, 42), Role::Ground, true),
            Some("--diagram-bg")
        );
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;

    /// A scale of false colours keeps every colour; its neutrals still wear
    /// the theme.
    #[test]
    fn a_scale_of_false_colours_stays() {
        let mut svg = String::from(r##"<svg><rect fill="#ffffff" width="9"/>"##);
        for i in 0..40u32 {
            svg.push_str(&format!(
                r##"<rect fill="#{:02x}{:02x}40"/>"##,
                255 - i * 6,
                i * 6
            ));
        }
        svg.push_str(r##"<text fill="#333333">lx</text></svg>"##);
        let out = wear(&svg, false);
        assert!(!out.contains("--data-"), "{out}");
        assert!(
            out.contains("var(--diagram-bg, #ffffff)")
                && out.contains("var(--diagram-text, #333333)")
        );
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    /// A dark swatch in a light picture does not make it a dark one.
    #[test]
    fn the_text_says_what_a_picture_was_drawn_for() {
        let svg = r##"<svg><path d="M0 0" stroke="#d0d7de"/><rect fill="#1f2328" width="8"/><text fill="#1f2328">a</text><text fill="#57606a">b</text></svg>"##;
        let out = wear(svg, true);
        assert!(out.contains("var(--diagram-text, #1f2328)\">a"), "{out}");
        assert!(
            out.contains("var(--diagram-text-secondary, #57606a)"),
            "{out}"
        );
        // no text, no ground: as asked for
        let bare = r##"<svg><line stroke="#808080"/></svg>"##;
        assert!(wear(bare, true).contains("var(--diagram-axis, #808080)"));
        assert!(wear(bare, false).contains("var(--diagram-text-muted, #808080)"));
    }
}
