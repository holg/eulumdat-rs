//! Room stamps: the block of texts written into a room on a plan (its
//! number, name, area, perimeter, height, finishes), found by its stated
//! area ("19.80 m²", "A= 31,20m²", "NRF: 58,40 m²" with the 2 raised as a
//! text of its own). The name is the stamp's line with letters above the
//! area (the largest such line; room numbers, field lines such as "U:",
//! "RH:", "DE:" and values are no names).

use super::{Drawing, Label};

/// A room stamp (drawing units).
#[derive(Debug, Clone, PartialEq)]
pub struct Stamp {
    pub name: Option<String>,
    /// A room number written with it ("B.1.07", "U1 104", "03").
    pub number: Option<String>,
    /// The stated area (m²).
    pub area: f64,
    /// A stated height (m): "RH: 3,20 m", "LH 2,75", "2,84m i.L.".
    pub height: Option<f64>,
    /// The middle of the area's line.
    pub at: (f64, f64),
    /// The box round the stamp's lines, grown by their size: lines wholly
    /// inside are its frame and rules, no walls.
    pub bbox: (f64, f64, f64, f64),
    /// A stamp written beside its room points into it: the end of its
    /// leader line (at a dot or an arrowhead).
    pub pointer: Option<(f64, f64)>,
    /// The box round its text lines (not grown).
    pub text_box: (f64, f64, f64, f64),
    /// Read from a picture by text recognition.
    pub read: bool,
}

impl Stamp {
    /// Where its room is: the leader's end, else the area's line.
    pub fn place(&self) -> (f64, f64) {
        self.pointer.unwrap_or(self.at)
    }
}

/// A line of text: labels on one baseline, next to each other.
#[derive(Debug, Clone)]
struct Line {
    text: String,
    x0: f64,
    x1: f64,
    /// Baseline.
    y: f64,
    size: f64,
    /// Read from a picture by text recognition (a raised "2" is lost there).
    read: bool,
}

/// Field labels that may stand before a room's area.
const AREA_FIELDS: &[&str] = &[
    "a",
    "f",
    "nrf",
    "ngf",
    "nf",
    "nuf",
    "nfl",
    "fläche",
    "flaeche",
    "area",
    "s",
    "sup",
    "surface",
    "superficie",
    "площадь",
    "面积",
];

/// The upright texts grouped into lines.
fn lines(texts: &[Label]) -> Vec<Line> {
    let mut idx: Vec<usize> = (0..texts.len())
        .filter(|&i| texts[i].turn == 0 && !texts[i].text.trim().is_empty())
        .collect();
    idx.sort_by(|&a, &b| {
        texts[a]
            .y
            .total_cmp(&texts[b].y)
            .then(texts[a].x.total_cmp(&texts[b].x))
    });
    let mut out: Vec<Line> = Vec::new();
    // lines still open, by baseline
    let mut open: Vec<usize> = Vec::new();
    for i in idx {
        let t = &texts[i];
        let b = t.bounds();
        let (x0, x1) = (b.0.min(b.2), b.0.max(b.2));
        let size = t.size.max(1e-9);
        open.retain(|&k| (t.y - out[k].y).abs() <= 2.0 * size);
        let fit = open.iter().copied().find(|&k| {
            let l = &out[k];
            (t.y - l.y).abs() <= 0.25 * size
                && (0.7..=1.4).contains(&(size / l.size))
                && x0 - l.x1 >= -0.5 * size
                && x0 - l.x1 <= 1.2 * size
        });
        match fit {
            Some(k) => {
                let l = &mut out[k];
                if x0 - l.x1 > 0.15 * size {
                    l.text.push(' ');
                }
                l.text.push_str(t.text.trim());
                l.x1 = l.x1.max(x1);
                l.read |= t.read;
            }
            None => {
                out.push(Line {
                    text: t.text.trim().to_string(),
                    x0,
                    x1,
                    y: t.y,
                    size,
                    read: t.read,
                });
                open.push(out.len() - 1);
            }
        }
    }
    out
}

/// A number written with a decimal comma or point ("31,20", "19.80",
/// "1.234,5").
fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty()
        || !s
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
    {
        return None;
    }
    if !s.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let t = match (s.rfind(','), s.rfind('.')) {
        (Some(c), Some(p)) if c > p => s.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => s.replace(',', ""),
        (Some(_), None) => s.replace(',', "."),
        _ => s.to_string(),
    };
    t.parse().ok()
}

/// A "2" raised after `right` on a line's baseline: the square of "m".
fn raised_two(texts: &[Label], right: f64, y: f64, size: f64) -> bool {
    texts.iter().any(|t| {
        t.text.trim() == "2"
            && t.size <= 0.9 * size
            && (-0.5 * size..0.8 * size).contains(&(t.x - right))
            && (0.15 * size..0.9 * size).contains(&(y - t.y))
    })
}

/// The stated area of a line (m²), if it is a room's area, and whether it
/// says so itself (a unit of square metres). A line read by text recognition
/// often loses the raised "2" ("5,18m", "31,35", "13,84.m²"): such a line
/// gives its number too, with two decimals when no unit is left (`false`:
/// only taken under a name, see [`find`]).
fn area_of(l: &Line, texts: &[Label]) -> Option<(f64, bool)> {
    let t = l.text.trim();
    let lower = t.to_lowercase();
    let strict = lower
        .strip_suffix("m²")
        .or_else(|| lower.strip_suffix("m2"))
        .or_else(|| lower.strip_suffix("qm"))
        .or_else(|| {
            lower
                .strip_suffix('m')
                .filter(|_| raised_two(texts, l.x1, l.y, l.size))
        });
    if let Some(body) = strict {
        return area_number(body.trim_end().trim_end_matches('.'), 0).map(|v| (v, true));
    }
    if !l.read {
        return None;
    }
    let loose = ["m?", "mz", "m'", "m*", "m"]
        .iter()
        .find_map(|u| lower.strip_suffix(u));
    match loose {
        Some(body) => area_number(body.trim_end().trim_end_matches('.'), 1).map(|v| (v, false)),
        None => area_number(lower.trim(), 2).map(|v| (v, false)),
    }
}

/// The number at the end of a line's body, a field label (or nothing)
/// before it; at least `decimals` digits after its decimal sign.
fn area_number(body: &str, decimals: usize) -> Option<f64> {
    // the number at the end, a field label before it
    let k = body
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit() || *c == ',' || *c == '.')
        .last()
        .map(|(i, _)| i)?;
    let digits = &body[k..];
    let after = digits.rsplit([',', '.']).next().unwrap_or("");
    let shown = if after.len() == digits.len() {
        0
    } else {
        after.len()
    };
    if shown < decimals || shown > 2 && decimals > 0 {
        return None;
    }
    let value = number(digits)?;
    let field = body[..k]
        .trim()
        .trim_end_matches([':', '='])
        .trim()
        .trim_end_matches('.');
    if !(field.is_empty() || AREA_FIELDS.contains(&field)) {
        return None;
    }
    (0.3..=20_000.0).contains(&value).then_some(value)
}

/// A field line of a stamp ("U: 34,25 m", "RH:", "DE: …", "A=").
fn field_line(s: &str) -> bool {
    let head: String = s.chars().take_while(|c| !matches!(c, ':' | '=')).collect();
    head.len() < s.len() && head.trim().chars().count() <= 5
}

/// A room number: "B.1.07", "U1 104", "03", "X12", "1.01", "E-12".
fn room_number(s: &str) -> bool {
    let t = s.trim();
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    digits >= 1
        && letters <= 3
        && t.chars().count() <= 12
        && t.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '/' | ' ' | '_'))
}

/// Letters enough for a name ("WC-H", "Pumi", "Heimat-,"), not a value.
fn name_like(s: &str) -> bool {
    let letters = s.chars().filter(|c| c.is_alphabetic()).count();
    let digits = s.chars().filter(|c| c.is_ascii_digit()).count();
    letters >= 2 && letters >= digits && !field_line(s) && !room_number(s)
}

/// "RH: 3,20 m", "LH 2,75", "lichte Höhe 2,80", "…; 2,84m i.L." → metres.
fn height_of(s: &str) -> Option<f64> {
    let l = s.to_lowercase();
    let named = ["rh", "lh", "lichte höhe", "raumhöhe", "h=", "h =", "h:"]
        .iter()
        .any(|w| l.trim_start().starts_with(w));
    let clear = l.contains("i.l.") || l.contains("i. l.");
    if !named && !clear {
        return None;
    }
    // the number before "m i.L.", or the first one
    let src = if clear && !named {
        let p = l.find("i.l").or_else(|| l.find("i. l"))?;
        let before = l[..p].trim_end().trim_end_matches('m').trim_end();
        let k = before
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_ascii_digit() || *c == ',' || *c == '.')
            .last()
            .map(|(i, _)| i)?;
        before[k..].to_string()
    } else {
        l.chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
            .collect()
    };
    let mut v = number(&src)?;
    if v > 100.0 {
        v /= 1000.0;
    }
    (1.8..=30.0).contains(&v).then_some(v)
}

/// The room stamps of a drawing.
pub fn find(d: &Drawing) -> Vec<Stamp> {
    let ls = lines(&d.texts);
    let mut out = Vec::new();
    for (i, l) in ls.iter().enumerate() {
        let Some((area, strict)) = area_of(l, &d.texts) else {
            continue;
        };
        // the stamp's column: lines starting near the area's, or across it
        let in_column = |o: &Line| {
            (o.x0 - l.x0).abs() <= 1.5 * l.size.max(o.size)
                || (o.x0 <= l.x0 + 0.5 * l.size && o.x1 >= l.x0 + 0.5 * l.size)
        };
        // walk up and down through the block (gaps up to 2.2 sizes)
        let mut above: Vec<&Line> = Vec::new();
        let mut y = l.y;
        let mut size = l.size;
        loop {
            let next = ls
                .iter()
                .enumerate()
                .filter(|(k, o)| *k != i && in_column(o) && o.y < y - 0.3 * o.size)
                .filter(|(_, o)| y - o.y <= 2.2 * size.max(o.size))
                .max_by(|a, b| a.1.y.total_cmp(&b.1.y));
            match next {
                Some((_, o)) if above.len() < 6 => {
                    above.push(o);
                    y = o.y;
                    size = o.size;
                }
                _ => break,
            }
        }
        let mut below: Vec<&Line> = Vec::new();
        let (mut y, mut size) = (l.y, l.size);
        loop {
            let next = ls
                .iter()
                .enumerate()
                .filter(|(k, o)| *k != i && in_column(o) && o.y > y + 0.3 * o.size)
                .filter(|(_, o)| o.y - y <= 2.2 * size.max(o.size))
                .min_by(|a, b| a.1.y.total_cmp(&b.1.y));
            match next {
                Some((_, o)) if below.len() < 6 => {
                    below.push(o);
                    y = o.y;
                    size = o.size;
                }
                _ => break,
            }
        }
        // the name: the largest name-like line above (nearest when equal);
        // a line ending in "-" or "," goes on with the next one
        let name = above
            .iter()
            .enumerate()
            .filter(|(_, o)| name_like(&o.text) && area_of(o, &d.texts).is_none())
            .max_by(|a, b| a.1.size.total_cmp(&b.1.size).then(b.0.cmp(&a.0)))
            .map(|(k, o)| {
                let mut n = o.text.trim().to_string();
                if (n.ends_with('-') || n.ends_with(',')) && k > 0 {
                    let next = above[k - 1].text.trim();
                    if name_like(next) {
                        if n.ends_with('-') && next.starts_with(|c: char| c.is_lowercase()) {
                            n.pop();
                        } else {
                            n.push(' ');
                        }
                        n.push_str(next);
                    }
                }
                n
            });
        let number = above
            .iter()
            .chain(below.iter())
            .map(|o| o.text.trim())
            .find(|t| room_number(t) && number(t).is_none_or(|v| v.fract() != 0.0 || v < 1000.0))
            .map(str::to_string);
        // no line reads like a name ("GS2" over "E0 105"): the largest line
        // with letters above that is not the number
        let name = name.or_else(|| {
            above
                .iter()
                .enumerate()
                .filter(|(_, o)| {
                    let t = o.text.trim();
                    t.chars().any(char::is_alphabetic)
                        && !field_line(t)
                        && number.as_deref() != Some(t)
                        && area_of(o, &d.texts).is_none()
                })
                .max_by(|a, b| a.1.size.total_cmp(&b.1.size).then(b.0.cmp(&a.0)))
                .map(|(_, o)| o.text.trim().to_string())
        });
        let height = above
            .iter()
            .chain(below.iter())
            .find_map(|o| height_of(&o.text));
        let block = above.iter().chain(below.iter()).chain(std::iter::once(&l));
        let (mut b, mut grow) = ((f64::MAX, f64::MAX, f64::MIN, f64::MIN), 0.0f64);
        for o in block {
            b = (
                b.0.min(o.x0),
                b.1.min(o.y - o.size),
                b.2.max(o.x1),
                b.3.max(o.y + 0.3 * o.size),
            );
            grow = grow.max(0.8 * o.size);
        }
        // an area recognised without its unit: only under a room's name
        if !strict && name.is_none() {
            continue;
        }
        let bbox = (b.0 - grow, b.1 - grow, b.2 + grow, b.3 + grow);
        out.push(Stamp {
            name,
            number,
            area,
            height,
            at: ((l.x0 + l.x1) / 2.0, l.y - 0.35 * l.size),
            bbox,
            pointer: leader(d, bbox, b, l.size),
            text_box: b,
            read: l.read,
        });
    }
    out
}

/// The end of a leader line from a stamp: a thin line starting at its
/// frame (in the box round the stamp, not in its text), followed through up
/// to four joined pieces, ending at a round dot — only then: lines that
/// merely end near a stamp are not taken for leaders.
fn leader(
    d: &Drawing,
    bbox: (f64, f64, f64, f64),
    text: (f64, f64, f64, f64),
    size: f64,
) -> Option<(f64, f64)> {
    let inb = |p: (f64, f64)| p.0 >= bbox.0 && p.0 <= bbox.2 && p.1 >= bbox.1 && p.1 <= bbox.3;
    let in_text = |p: (f64, f64)| p.0 > text.0 && p.0 < text.2 && p.1 > text.1 && p.1 < text.3;
    let eps = 0.05 * size;
    let near = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() <= eps && (p.1 - q.1).abs() <= eps;
    let thin = |w: f64| d.paper_mm.is_none_or(|mm| w * mm <= 0.3);
    // round dots (a flattened circle: many points, as wide as high, small)
    let dots: Vec<(f64, f64, f64, f64)> = d
        .fills
        .iter()
        .filter_map(|f| {
            let r = f.rings.first()?;
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for q in r {
                x0 = x0.min(q.0);
                y0 = y0.min(q.1);
                x1 = x1.max(q.0);
                y1 = y1.max(q.1);
            }
            let (w, h) = (x1 - x0, y1 - y0);
            (f.rings.len() == 1
                && r.len() >= 8
                && w.max(h) <= 1.0 * size
                && w.max(h) >= 0.05 * size
                && w.max(h) <= 1.3 * w.min(h))
            .then_some((x0, y0, x1, y1))
        })
        .collect();
    let dot_at = |p: (f64, f64)| {
        dots.iter().any(|b| {
            let m = 0.25 * (b.2 - b.0).max(b.3 - b.1);
            p.0 >= b.0 - m && p.0 <= b.2 + m && p.1 >= b.1 - m && p.1 <= b.3 + m
        })
    };
    if dots.is_empty() {
        return None;
    }
    for s in &d.segments {
        if !thin(s.width) {
            continue;
        }
        let (start, mut end) = match (inb(s.a), inb(s.b)) {
            (true, false) => (s.a, s.b),
            (false, true) => (s.b, s.a),
            _ => continue,
        };
        if in_text(start) || ((end.0 - start.0).powi(2) + (end.1 - start.1).powi(2)).sqrt() < size {
            continue;
        }
        // a bent leader: the piece joined at the far end, away from the box
        for _ in 0..4 {
            if dot_at(end) {
                return Some(end);
            }
            let next = d.segments.iter().find_map(|o| {
                if !thin(o.width) {
                    None
                } else if near(o.a, end) && !inb(o.b) && !near(o.b, end) {
                    Some(o.b)
                } else if near(o.b, end) && !inb(o.a) && !near(o.a, end) {
                    Some(o.a)
                } else {
                    None
                }
            });
            match next {
                Some(n) => end = n,
                None => break,
            }
        }
        if dot_at(end) {
            return Some(end);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(t: &str, x: f64, y: f64, size: f64) -> Label {
        let mut l = Label::new(t.into(), x, y, size, 0);
        l.bbox = Some((x, y - size, x + 0.55 * size * t.chars().count() as f64, y));
        l
    }

    fn drawing(texts: Vec<Label>) -> Drawing {
        let mut d = Drawing::empty(super::super::Source::Pdf);
        d.texts = texts;
        d
    }

    #[test]
    fn stamps_of_several_kinds() {
        // name, number, area with its "2" raised (three texts)
        let d = drawing(vec![
            label("WC-H", 221.9, 195.4, 7.0),
            label("U1 104", 221.9, 203.2, 5.83),
            label("12,34", 221.9, 210.6, 5.83),
            label("m", 237.0, 210.6, 5.83),
            label("2", 240.0, 208.6, 3.85),
        ]);
        let s = find(&d);
        assert_eq!(s.len(), 1, "{s:?}");
        assert_eq!(s[0].name.as_deref(), Some("WC-H"));
        assert_eq!(s[0].number.as_deref(), Some("U1 104"));
        assert!((s[0].area - 12.34).abs() < 1e-9);
        // number, name, "A=" area, perimeter, finishes with a clear height
        let d = drawing(vec![
            label("B.1.07", 719.6, 351.5, 5.04),
            label("Sekretariat", 719.6, 356.8, 5.04),
            label("A=", 719.6, 362.1, 3.84),
            label("31,20m²", 725.5, 362.1, 3.84),
            label("U= 22,40m", 719.6, 366.1, 3.84),
            label("DE: GK-Decke, Typ I; 2,75m i.L.", 719.6, 371.2, 3.84),
        ]);
        let s = find(&d);
        assert_eq!(s.len(), 1, "{s:?}");
        assert_eq!(s[0].name.as_deref(), Some("Sekretariat"));
        assert_eq!(s[0].number.as_deref(), Some("B.1.07"));
        assert!((s[0].area - 31.2).abs() < 1e-9);
        assert_eq!(s[0].height, Some(2.75));
        // DIN 277: name, number, "NRF:" field, perimeter and height below
        let d = drawing(vec![
            label("Klassenraum", 479.0, 3662.0, 9.72),
            label("03", 479.0, 3671.4, 7.78),
            label("NRF:", 479.0, 3680.3, 7.78),
            label("58,40", 497.3, 3680.3, 7.78),
            label("m", 516.7, 3680.3, 7.78),
            label("2", 522.5, 3677.8, 5.13),
            label("U:", 479.0, 3689.2, 7.78),
            label("31,10", 487.9, 3689.2, 7.78),
            label("m", 507.4, 3689.2, 7.78),
            label("RH:", 479.0, 3698.1, 7.78),
            label("3,05", 493.0, 3698.1, 7.78),
            label("m", 508.5, 3698.1, 7.78),
        ]);
        let s = find(&d);
        assert_eq!(s.len(), 1, "{s:?}");
        assert_eq!(s[0].name.as_deref(), Some("Klassenraum"));
        assert_eq!(s[0].number.as_deref(), Some("03"));
        assert!((s[0].area - 58.4).abs() < 1e-9);
        assert_eq!(s[0].height, Some(3.05));
        // a name that reads like a number ("GS2") over the room number
        let d = drawing(vec![
            label("GS2", 255.0, 266.0, 7.0),
            label("E0 105", 255.0, 274.0, 5.83),
            label("48,60 m²", 255.0, 281.0, 5.83),
        ]);
        let s = find(&d);
        assert_eq!(s[0].name.as_deref(), Some("GS2"), "{s:?}");
        assert_eq!(s[0].number.as_deref(), Some("E0 105"));
        // one text: "19.80 m²" under its name
        let d = drawing(vec![
            label("AG-RAUM", 1929.5, 785.0, 7.42),
            label("19.80 m²", 1929.5, 793.8, 7.42),
        ]);
        let s = find(&d);
        assert_eq!(s[0].name.as_deref(), Some("AG-RAUM"));
        assert!((s[0].area - 19.8).abs() < 1e-9);
    }

    #[test]
    fn a_stamp_beside_its_room_points_into_it() {
        let mut d = drawing(vec![
            label("WC", 0.0, 10.0, 4.0),
            label("8,80 m²", 0.0, 15.0, 4.0),
        ]);
        // a leader from the stamp's frame to a dot in the room
        let l = d.layer("0.10 mm");
        d.polyline(&[(17.0, 8.0), (30.0, 8.0), (40.0, 12.0)], false, l, 0.2);
        let dot: Vec<(f64, f64)> = (0..12)
            .map(|k| {
                let a = k as f64 * std::f64::consts::TAU / 12.0;
                (40.0 + 0.8 * a.cos(), 12.0 + 0.8 * a.sin())
            })
            .collect();
        d.fills.push(super::super::Fill {
            rings: vec![dot],
            layer: l,
            colour: Some([0, 0, 0]),
        });
        let s = find(&d);
        assert_eq!(s[0].pointer, Some((40.0, 12.0)), "{s:?}");
        assert_eq!(s[0].place(), (40.0, 12.0));
        // without the dot: no leader
        d.fills.clear();
        assert_eq!(find(&d)[0].pointer, None);
    }

    #[test]
    fn no_areas_in_other_texts() {
        let d = drawing(vec![
            label("U= 22,40m", 0.0, 10.0, 4.0),
            label("2,84", 0.0, 20.0, 4.0),
            label("BGF 1.234 m", 0.0, 30.0, 4.0),
            label("Maßstab 1:100", 0.0, 40.0, 4.0),
        ]);
        assert!(find(&d).is_empty());
    }
}
