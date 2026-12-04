//! SVG floor plans: lines, polylines, polygons, rects, circles, ellipses
//! and paths (curves and arcs flattened) under nested transforms, with
//! their stroke / fill from attributes, `style`, and the classes of a
//! `<style>` sheet; texts. Layers are the element's class (room-scan apps
//! write "wall", "door", "window", "object"), else the group's id / label;
//! a drawing without either is grouped by line width like a PDF.

use super::{Drawing, Label, Source};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::HashMap;

/// Affine (a, b, c, d, e, f): (x, y) → (a x + c y + e, b x + d y + f).
type Matrix = [f64; 6];
const ID: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mul(m: &Matrix, n: &Matrix) -> Matrix {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

fn apply(m: &Matrix, (x, y): (f64, f64)) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn scale_of(m: &Matrix) -> f64 {
    (m[0] * m[3] - m[1] * m[2]).abs().sqrt()
}

/// Numbers in a string ("10,20 -3.5e1.5").
fn numbers(s: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if let Some((v, n)) = number_at(&c, i) {
            out.push(v);
            i = n;
        } else {
            i += 1;
        }
    }
    out
}

/// A number starting at `i` (signs, one point, an exponent): value, end.
fn number_at(c: &[char], mut i: usize) -> Option<(f64, usize)> {
    while i < c.len() && (c[i].is_whitespace() || c[i] == ',') {
        i += 1;
    }
    let start = i;
    if i < c.len() && (c[i] == '-' || c[i] == '+') {
        i += 1;
    }
    let (mut digits, mut point) = (false, false);
    while i < c.len() {
        if c[i].is_ascii_digit() {
            digits = true;
        } else if c[i] == '.' && !point {
            point = true;
        } else {
            break;
        }
        i += 1;
    }
    if !digits {
        return None;
    }
    if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
        let mut j = i + 1;
        if j < c.len() && (c[j] == '-' || c[j] == '+') {
            j += 1;
        }
        if j < c.len() && c[j].is_ascii_digit() {
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            i = j;
        }
    }
    let s: String = c[start..i].iter().collect();
    s.parse().ok().map(|v| (v, i))
}

fn transform(s: &str) -> Matrix {
    let mut m = ID;
    for part in s.split(')') {
        let Some((name, args)) = part.split_once('(') else {
            continue;
        };
        let a = numbers(args);
        let g = |k: usize, d: f64| a.get(k).copied().unwrap_or(d);
        let t: Matrix = match name.trim().trim_start_matches(',').trim() {
            "matrix" if a.len() >= 6 => [a[0], a[1], a[2], a[3], a[4], a[5]],
            "translate" => [1.0, 0.0, 0.0, 1.0, g(0, 0.0), g(1, 0.0)],
            "scale" => [g(0, 1.0), 0.0, 0.0, g(1, g(0, 1.0)), 0.0, 0.0],
            "rotate" => {
                let (s, c) = g(0, 0.0).to_radians().sin_cos();
                let (cx, cy) = (g(1, 0.0), g(2, 0.0));
                // translate(c) rotate translate(−c)
                [c, s, -s, c, cx - c * cx + s * cy, cy - s * cx - c * cy]
            }
            "skewX" => [1.0, 0.0, g(0, 0.0).to_radians().tan(), 1.0, 0.0, 0.0],
            "skewY" => [1.0, g(0, 0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0],
            _ => continue,
        };
        m = mul(&m, &t);
    }
    m
}

/// A length with its unit in millimetres ("420mm", "29.7cm", "11in",
/// "800" = px at 96 dpi).
fn length_mm(s: &str) -> Option<f64> {
    let s = s.trim();
    let num: String = s
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let v: f64 = num.parse().ok()?;
    let unit = s[num.len()..].trim();
    Some(match unit {
        "mm" => v,
        "cm" => v * 10.0,
        "in" => v * 25.4,
        "pt" => v * 25.4 / 72.0,
        "pc" => v * 25.4 / 6.0,
        "" | "px" => v * 25.4 / 96.0,
        _ => return None,
    })
}

/// Colour → luminance 0…1 (None = "none").
fn luma(c: &str) -> Option<f64> {
    let c = c.trim().to_lowercase();
    if c == "none" || c == "transparent" {
        return None;
    }
    let rgb = if let Some(h) = c.strip_prefix('#') {
        let h: Vec<u8> = h.bytes().collect();
        let hex = |s: &[u8]| u8::from_str_radix(std::str::from_utf8(s).ok()?, 16).ok();
        match h.len() {
            3 | 4 => [
                hex(&[h[0], h[0]])?,
                hex(&[h[1], h[1]])?,
                hex(&[h[2], h[2]])?,
            ],
            6 | 8 => [hex(&h[0..2])?, hex(&h[2..4])?, hex(&h[4..6])?],
            _ => return Some(0.0),
        }
    } else if c.starts_with("rgb") {
        let n = numbers(&c);
        let pct = c.contains('%');
        let k = if pct { 2.55 } else { 1.0 };
        [
            (n.first().copied().unwrap_or(0.0) * k) as u8,
            (n.get(1).copied().unwrap_or(0.0) * k) as u8,
            (n.get(2).copied().unwrap_or(0.0) * k) as u8,
        ]
    } else {
        match c.as_str() {
            "white" | "snow" | "ivory" | "whitesmoke" => [255, 255, 255],
            "silver" | "lightgray" | "lightgrey" | "gainsboro" => [200, 200, 200],
            "gray" | "grey" | "darkgray" | "darkgrey" => [128, 128, 128],
            _ => [0, 0, 0], // black, currentColor, colour names: dark enough
        }
    };
    Some((0.299 * rgb[0] as f64 + 0.587 * rgb[1] as f64 + 0.114 * rgb[2] as f64) / 255.0)
}

/// Presentation of an element (inherited from its groups).
#[derive(Debug, Clone)]
struct Style {
    m: Matrix,
    fill: String,
    stroke: String,
    width: f64,
    font: f64,
    hidden: bool,
    layer: Option<String>,
}

type Sheet = HashMap<String, Vec<(String, String)>>;
/// Points and whether they close.
type Subpath = (Vec<(f64, f64)>, bool);
/// A text being read: its characters, position, size, layer.
type OpenText = (String, (f64, f64), f64, Option<String>);

/// `.wall { stroke-width: 8; fill: none }` rules: selector → declarations.
fn css(text: &str) -> Sheet {
    let mut out: Sheet = HashMap::new();
    for rule in text.split('}') {
        let Some((sel, body)) = rule.split_once('{') else {
            continue;
        };
        let decls: Vec<(String, String)> = body
            .split(';')
            .filter_map(|d| d.split_once(':'))
            .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
            .collect();
        for s in sel.split(',') {
            out.entry(s.trim().to_string())
                .or_default()
                .extend(decls.clone());
        }
    }
    out
}

fn attrs(e: &BytesStart) -> HashMap<String, String> {
    e.attributes()
        .flatten()
        .filter_map(|a| {
            let k = String::from_utf8_lossy(a.key.as_ref()).to_string();
            a.unescape_value().ok().map(|v| (k, v.to_string()))
        })
        .collect()
}

fn set(st: &mut Style, k: &str, v: &str) {
    match k {
        "fill" => st.fill = v.to_string(),
        "stroke" => st.stroke = v.to_string(),
        "stroke-width" => {
            if let Some(w) = numbers(v).first() {
                st.width = *w;
            }
        }
        "font-size" => {
            if let Some(w) = numbers(v).first() {
                st.font = *w;
            }
        }
        "display" if v.trim() == "none" => st.hidden = true,
        "visibility" if v.trim() == "hidden" => st.hidden = true,
        _ => {}
    }
}

/// The style of an element: parent, then its attributes, its tag's and
/// classes' rules, its `style`.
fn style_of(parent: &Style, tag: &str, a: &HashMap<String, String>, sheet: &Sheet) -> Style {
    let mut st = parent.clone();
    for k in [
        "fill",
        "stroke",
        "stroke-width",
        "font-size",
        "display",
        "visibility",
    ] {
        if let Some(v) = a.get(k) {
            set(&mut st, k, v);
        }
    }
    if let Some(rules) = sheet.get(tag) {
        for (k, v) in rules {
            set(&mut st, k, v);
        }
    }
    let classes: Vec<&str> = a
        .get("class")
        .map(|c| c.split_whitespace().collect())
        .unwrap_or_default();
    for c in &classes {
        if let Some(rules) = sheet.get(&format!(".{c}")) {
            for (k, v) in rules {
                set(&mut st, k, v);
            }
        }
    }
    if let Some(s) = a.get("style") {
        for (k, v) in s.split(';').filter_map(|d| d.split_once(':')) {
            set(&mut st, k.trim(), v.trim());
        }
    }
    if let Some(t) = a.get("transform") {
        st.m = mul(&parent.m, &transform(t));
    }
    if let Some(c) = classes.first() {
        st.layer = Some(c.to_string());
    } else if let Some(l) = a
        .get("inkscape:label")
        .or_else(|| a.get("id"))
        .filter(|_| tag == "g")
    {
        st.layer = Some(l.clone());
    }
    st
}

/// Subpaths of a path's `d`, flattened: (points, closed).
fn path(d: &str) -> Vec<Subpath> {
    let c: Vec<char> = d.chars().collect();
    let mut out: Vec<Subpath> = Vec::new();
    let mut cur: Vec<(f64, f64)> = Vec::new();
    let (mut x, mut y, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
    let mut last_ctrl: Option<(f64, f64)> = None;
    let mut cmd = 'M';
    let mut i = 0;
    let finish =
        |cur: &mut Vec<(f64, f64)>, out: &mut Vec<(Vec<(f64, f64)>, bool)>, closed: bool| {
            if cur.len() >= 2 {
                out.push((std::mem::take(cur), closed));
            } else {
                cur.clear();
            }
        };
    loop {
        while i < c.len() && (c[i].is_whitespace() || c[i] == ',') {
            i += 1;
        }
        if i >= c.len() {
            break;
        }
        if c[i].is_ascii_alphabetic() && c[i] != 'e' && c[i] != 'E' {
            cmd = c[i];
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                if !cur.is_empty() {
                    cur.push((sx, sy));
                }
                finish(&mut cur, &mut out, true);
                x = sx;
                y = sy;
                cur.push((x, y));
                last_ctrl = None;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        let take = |n: usize, i: &mut usize| -> Option<Vec<f64>> {
            let mut v = Vec::with_capacity(n);
            for _ in 0..n {
                let (val, end) = number_at(&c, *i)?;
                v.push(val);
                *i = end;
            }
            Some(v)
        };
        match cmd.to_ascii_uppercase() {
            'M' => {
                let Some(v) = take(2, &mut i) else { break };
                finish(&mut cur, &mut out, false);
                x = ox + v[0];
                y = oy + v[1];
                sx = x;
                sy = y;
                cur.push((x, y));
                // following pairs are line-tos
                cmd = if rel { 'l' } else { 'L' };
                last_ctrl = None;
            }
            'L' => {
                let Some(v) = take(2, &mut i) else { break };
                x = ox + v[0];
                y = oy + v[1];
                cur.push((x, y));
                last_ctrl = None;
            }
            'H' => {
                let Some(v) = take(1, &mut i) else { break };
                x = ox + v[0];
                cur.push((x, y));
                last_ctrl = None;
            }
            'V' => {
                let Some(v) = take(1, &mut i) else { break };
                y = oy + v[0];
                cur.push((x, y));
                last_ctrl = None;
            }
            'C' | 'S' | 'Q' | 'T' => {
                let up = cmd.to_ascii_uppercase();
                let n = match up {
                    'C' => 6,
                    'S' | 'Q' => 4,
                    _ => 2,
                };
                let Some(v) = take(n, &mut i) else { break };
                let p0 = (x, y);
                let reflect = last_ctrl
                    .map(|q| (2.0 * x - q.0, 2.0 * y - q.1))
                    .unwrap_or(p0);
                let (c1, c2, p3) = match up {
                    'C' => (
                        (ox + v[0], oy + v[1]),
                        (ox + v[2], oy + v[3]),
                        (ox + v[4], oy + v[5]),
                    ),
                    'S' => (reflect, (ox + v[0], oy + v[1]), (ox + v[2], oy + v[3])),
                    'Q' => {
                        let q = (ox + v[0], oy + v[1]);
                        let e = (ox + v[2], oy + v[3]);
                        // quadratic as cubic
                        (
                            (
                                p0.0 + 2.0 / 3.0 * (q.0 - p0.0),
                                p0.1 + 2.0 / 3.0 * (q.1 - p0.1),
                            ),
                            (e.0 + 2.0 / 3.0 * (q.0 - e.0), e.1 + 2.0 / 3.0 * (q.1 - e.1)),
                            e,
                        )
                    }
                    _ => {
                        let q = reflect;
                        let e = (ox + v[0], oy + v[1]);
                        (
                            (
                                p0.0 + 2.0 / 3.0 * (q.0 - p0.0),
                                p0.1 + 2.0 / 3.0 * (q.1 - p0.1),
                            ),
                            (e.0 + 2.0 / 3.0 * (q.0 - e.0), e.1 + 2.0 / 3.0 * (q.1 - e.1)),
                            e,
                        )
                    }
                };
                for k in 1..=8 {
                    let t = k as f64 / 8.0;
                    let u = 1.0 - t;
                    cur.push((
                        u * u * u * p0.0
                            + 3.0 * u * u * t * c1.0
                            + 3.0 * u * t * t * c2.0
                            + t * t * t * p3.0,
                        u * u * u * p0.1
                            + 3.0 * u * u * t * c1.1
                            + 3.0 * u * t * t * c2.1
                            + t * t * t * p3.1,
                    ));
                }
                last_ctrl = Some(if up == 'Q' || up == 'T' {
                    // the quadratic's own control point
                    (
                        3.0 / 2.0 * (c1.0 - p0.0) + p0.0,
                        3.0 / 2.0 * (c1.1 - p0.1) + p0.1,
                    )
                } else {
                    c2
                });
                x = p3.0;
                y = p3.1;
            }
            'A' => {
                // rx ry rotation large-arc sweep x y (flags may stand
                // without separators: "0 01 10 10")
                let Some(r) = take(3, &mut i) else { break };
                let flag = |i: &mut usize| -> Option<bool> {
                    while *i < c.len() && (c[*i].is_whitespace() || c[*i] == ',') {
                        *i += 1;
                    }
                    let f = match c.get(*i)? {
                        '0' => false,
                        '1' => true,
                        _ => return None,
                    };
                    *i += 1;
                    Some(f)
                };
                let (Some(large), Some(sweep)) = (flag(&mut i), flag(&mut i)) else {
                    break;
                };
                let Some(e) = take(2, &mut i) else { break };
                let end = (ox + e[0], oy + e[1]);
                cur.extend(arc_points(
                    (x, y),
                    end,
                    r[0].abs(),
                    r[1].abs(),
                    r[2],
                    large,
                    sweep,
                ));
                x = end.0;
                y = end.1;
                last_ctrl = None;
            }
            _ => {
                i += 1;
            }
        }
    }
    finish(&mut cur, &mut out, false);
    out
}

/// An elliptic arc from `p` to `q` (SVG endpoint form), flattened (end
/// point included, start not).
#[allow(clippy::too_many_arguments)]
fn arc_points(
    p: (f64, f64),
    q: (f64, f64),
    mut rx: f64,
    mut ry: f64,
    phi_deg: f64,
    large: bool,
    sweep: bool,
) -> Vec<(f64, f64)> {
    if rx < 1e-12 || ry < 1e-12 || p == q {
        return vec![q];
    }
    let (s, c) = phi_deg.to_radians().sin_cos();
    let (dx, dy) = ((p.0 - q.0) / 2.0, (p.1 - q.1) / 2.0);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut k = (num / den).max(0.0).sqrt();
    if large == sweep {
        k = -k;
    }
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (
        c * cx1 - s * cy1 + (p.0 + q.0) / 2.0,
        s * cx1 + c * cy1 + (p.1 + q.1) / 2.0,
    );
    let ang = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let t1 = ang(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dt = ang(
        (x1 - cx1) / rx,
        (y1 - cy1) / ry,
        (-x1 - cx1) / rx,
        (-y1 - cy1) / ry,
    );
    if !sweep && dt > 0.0 {
        dt -= std::f64::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f64::consts::TAU;
    }
    let n = ((dt.abs().to_degrees() / 7.5).ceil() as usize).clamp(2, 96);
    (1..=n)
        .map(|j| {
            let t = t1 + dt * j as f64 / n as f64;
            let (st, ct) = t.sin_cos();
            (
                cx + c * rx * ct - s * ry * st,
                cy + s * rx * ct + c * ry * st,
            )
        })
        .collect()
}

impl Drawing {
    /// An SVG file.
    pub fn from_svg(source: &str) -> Result<Self, String> {
        let mut d = Self::empty(Source::Svg);
        // the style sheets first (they may come after their users)
        let mut sheet = Sheet::new();
        {
            let mut r = Reader::from_str(source);
            let mut in_style = false;
            loop {
                match r.read_event() {
                    Ok(Event::Start(e)) if e.local_name().as_ref() == b"style" => in_style = true,
                    Ok(Event::End(e)) if e.local_name().as_ref() == b"style" => in_style = false,
                    Ok(Event::Text(t)) if in_style => {
                        if let Ok(s) = t.unescape() {
                            sheet.extend(css(&s));
                        }
                    }
                    Ok(Event::CData(t)) if in_style => {
                        sheet.extend(css(&String::from_utf8_lossy(&t)));
                    }
                    Ok(Event::Eof) => break,
                    Err(e) => return Err(format!("not a readable SVG: {e}")),
                    _ => {}
                }
            }
        }
        let root = Style {
            m: ID,
            fill: "black".into(),
            stroke: "none".into(),
            width: 1.0,
            font: 16.0,
            hidden: false,
            layer: None,
        };
        let mut stack: Vec<Style> = vec![root];
        let mut skip = 0usize; // inside defs / clipPath / …
        let mut text: Option<OpenText> = None;
        let mut classes = false;
        let mut r = Reader::from_str(source);
        loop {
            let ev = r
                .read_event()
                .map_err(|e| format!("not a readable SVG: {e}"))?;
            let (e, empty) = match &ev {
                Event::Start(e) => (Some(e.clone()), false),
                Event::Empty(e) => (Some(e.clone()), true),
                Event::End(end) => {
                    let name = String::from_utf8_lossy(end.local_name().as_ref()).to_string();
                    // every element opened inside a skipped one counted up
                    if skip > 0 {
                        skip -= 1;
                        continue;
                    }
                    if name == "text" {
                        if let Some((t, at, size, layer)) = text.take() {
                            let t = t.trim().to_string();
                            if !t.is_empty() {
                                let li = d.layer(layer.as_deref().unwrap_or("text"));
                                d.layers[li].items += 1;
                                d.texts.push(Label::new(t, at.0, at.1, size, li));
                            }
                        }
                    }
                    stack.pop();
                    if stack.is_empty() {
                        break;
                    }
                    continue;
                }
                Event::Text(t) => {
                    if let (Some(tx), 0) = (text.as_mut(), skip) {
                        if let Ok(s) = t.unescape() {
                            tx.0.push_str(&s);
                        }
                    }
                    continue;
                }
                Event::Eof => break,
                _ => continue,
            };
            let Some(e) = e else { continue };
            let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
            if skip > 0
                || matches!(
                    tag.as_str(),
                    "defs"
                        | "clipPath"
                        | "mask"
                        | "pattern"
                        | "marker"
                        | "symbol"
                        | "style"
                        | "title"
                        | "desc"
                        | "metadata"
                )
            {
                if !empty {
                    skip += 1;
                }
                continue;
            }
            let a = attrs(&e);
            let parent = stack.last().cloned().unwrap_or_else(|| stack[0].clone());
            let st = style_of(&parent, &tag, &a, &sheet);
            if a.contains_key("class") {
                classes = true;
            }
            let num = |k: &str| {
                a.get(k)
                    .and_then(|v| numbers(v).first().copied())
                    .unwrap_or(0.0)
            };
            if tag == "svg" && stack.len() == 1 {
                // paper size: width in mm / viewBox width
                if let (Some(wmm), Some(vb)) = (
                    a.get("width").and_then(|w| length_mm(w)),
                    a.get("viewBox").map(|v| numbers(v)),
                ) {
                    if vb.len() == 4 && vb[2] > 0.0 {
                        d.paper_mm = Some(wmm / vb[2]);
                    }
                } else if let Some(wmm) = a.get("width").and_then(|w| length_mm(w)) {
                    let w = num("width");
                    if w > 0.0 {
                        d.paper_mm = Some(wmm / w);
                    }
                }
            }
            // subpaths, a closed shape
            let mut shape: Option<(Vec<Subpath>, bool)> = None;
            match tag.as_str() {
                "line" => {
                    shape = Some((
                        vec![(vec![(num("x1"), num("y1")), (num("x2"), num("y2"))], false)],
                        false,
                    ))
                }
                "polyline" | "polygon" => {
                    let v = numbers(a.get("points").map(String::as_str).unwrap_or(""));
                    let pts: Vec<(f64, f64)> =
                        v.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect();
                    let closed = tag == "polygon";
                    shape = Some((vec![(pts, closed)], closed));
                }
                "rect" => {
                    let (x, y, w, h) = (num("x"), num("y"), num("width"), num("height"));
                    shape = Some((
                        vec![(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)],
                        w > 0.0 && h > 0.0,
                    ));
                }
                "circle" | "ellipse" => {
                    let (cx, cy) = (num("cx"), num("cy"));
                    let (rx, ry) = if tag == "circle" {
                        (num("r"), num("r"))
                    } else {
                        (num("rx"), num("ry"))
                    };
                    let pts = (0..48)
                        .map(|k| {
                            let t = k as f64 / 48.0 * std::f64::consts::TAU;
                            (cx + rx * t.cos(), cy + ry * t.sin())
                        })
                        .collect();
                    shape = Some((vec![(pts, true)], true));
                }
                "path" => {
                    let sp = path(a.get("d").map(String::as_str).unwrap_or(""));
                    shape = Some((sp, true));
                }
                "text" => {
                    let at = apply(&st.m, (num("x"), num("y")));
                    text = Some((
                        String::new(),
                        at,
                        st.font * scale_of(&st.m),
                        st.layer.clone(),
                    ));
                }
                "use" | "image" => {
                    d.notes.push(format!("<{tag}> not read"));
                }
                _ => {}
            }
            if let Some((subpaths, fillable)) = shape.filter(|_| !st.hidden) {
                let layer = d.layer(st.layer.as_deref().unwrap_or("svg"));
                let scale = scale_of(&st.m);
                let stroked = luma(&st.stroke).is_some_and(|l| l < 0.9) && st.width > 0.0;
                let dark_fill = fillable && luma(&st.fill).is_some_and(|l| l < 0.6);
                for (pts, closed) in &subpaths {
                    let pts: Vec<(f64, f64)> = pts.iter().map(|p| apply(&st.m, *p)).collect();
                    if dark_fill && pts.len() >= 3 {
                        d.fills.push(super::Fill {
                            rings: vec![pts.clone()],
                            layer,
                            colour: None,
                        });
                    }
                    if stroked || dark_fill {
                        d.polyline(
                            &pts,
                            *closed,
                            layer,
                            if stroked { st.width * scale } else { 0.0 },
                        );
                    }
                }
            }
            if !empty {
                stack.push(st);
            }
        }
        // no classes or groups: lines grouped by width, like a PDF
        if !classes && d.layers.iter().all(|l| l.name == "svg" || l.name == "text") {
            let unit = d.paper_mm.unwrap_or(1.0);
            let mut segs = std::mem::take(&mut d.segments);
            for s in &mut segs {
                let name = if d.paper_mm.is_some() {
                    format!("{:.2} mm", s.width * unit)
                } else {
                    format!("width {:.2}", s.width)
                };
                s.layer = d.layer(&name);
            }
            d.segments = segs;
            d.auto_hide_thin();
        }
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_transforms_and_classes() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="420mm" height="297mm" viewBox="0 0 420 297">
<style>.wall { fill: none; stroke: #333; stroke-width: 8 } .door { stroke: #8B4513; stroke-width: 4 }</style>
<g transform="translate(50, 50)">
  <rect class="wall" x="0" y="0" width="100" height="0" transform="rotate(90, 0, 0)"/>
  <path class="door" d="M10 10 h20 v20 a20 20 0 0 1 -20 -20 Z"/>
  <text x="5" y="7" font-size="3">Büro</text>
</g></svg>"##;
        let d = Drawing::from_svg(svg).unwrap();
        assert!((d.paper_mm.unwrap() - 1.0).abs() < 1e-9);
        let wall = d.layers.iter().position(|l| l.name == "wall").unwrap();
        let w: Vec<_> = d.segments.iter().filter(|s| s.layer == wall).collect();
        // the rect of height 0 turned by 90°: a line down from (50, 50)
        assert!(w.iter().any(|s| (s.a.0 - 50.0).abs() < 1e-9
            && ((s.b.1 - 150.0).abs() < 1e-9 || (s.a.1 - 150.0).abs() < 1e-9)));
        assert!((w[0].width - 8.0).abs() < 1e-9);
        assert!(d.layers.iter().find(|l| l.name == "door").unwrap().hidden);
        assert!(d
            .texts
            .iter()
            .any(|t| t.text == "Büro" && (t.x - 55.0).abs() < 1e-9));
    }

    #[test]
    fn arcs_and_numbers() {
        assert_eq!(numbers("1-2.5.5e1,3"), vec![1.0, -2.5, 5.0, 3.0]);
        // a half circle of radius 10 from (0,0) to (20,0), sweep 1 (y down:
        // clockwise on screen → through (10, -10))
        let p = arc_points((0.0, 0.0), (20.0, 0.0), 10.0, 10.0, 0.0, false, true);
        let top = p.iter().map(|q| q.1).fold(f64::MAX, f64::min);
        assert!((top + 10.0).abs() < 0.1, "{top}");
        let sp = path("M0 0 A10 10 0 0120 0");
        assert!(sp[0].0.len() > 5);
    }
}
