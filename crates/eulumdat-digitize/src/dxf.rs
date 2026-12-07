//! ASCII DXF (AutoCAD R12 … 2018) for 2D floor plans: what is drawn, in
//! drawing units, with its layer. Our own reader (no dependency): the group
//! code / value pairs, the `$INSUNITS` header value, the layer table (off /
//! frozen), block definitions expanded at their inserts (nested, scaled,
//! rotated, MINSERT arrays; entities on layer "0" take the insert's layer),
//! and the entities a plan is drawn with:
//!
//! - LINE, LWPOLYLINE (bulges = arcs), POLYLINE / VERTEX, ARC, CIRCLE,
//!   ELLIPSE, SPLINE (through its fit or control points) → polylines;
//! - SOLID / TRACE and solid HATCH → filled rings; every HATCH boundary
//!   → closed polylines;
//! - TEXT, MTEXT (formatting codes stripped), ATTRIB (block attributes:
//!   room stamps) → texts.
//!
//! DIMENSION, 3D entities, viewports and images are skipped, and so is what
//! is drawn in paper space when there is a model. Entities with
//! a mirrored extrusion (0, 0, −1) have their x mirrored. Binary DXF and
//! DWG files are refused with a message saying what to export instead.

use std::collections::HashMap;

/// Drawing units of `$INSUNITS`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Units {
    Inches,
    Feet,
    Millimetres,
    Centimetres,
    Decimetres,
    Metres,
    Kilometres,
    Yards,
}

impl Units {
    /// `$INSUNITS` code → units (0 = unitless: `None`).
    pub fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            1 => Self::Inches,
            2 => Self::Feet,
            4 => Self::Millimetres,
            5 => Self::Centimetres,
            6 => Self::Metres,
            7 => Self::Kilometres,
            10 => Self::Yards,
            14 => Self::Decimetres,
            _ => return None,
        })
    }

    /// Metres per drawing unit.
    pub fn metres(self) -> f64 {
        match self {
            Self::Inches => 0.0254,
            Self::Feet => 0.3048,
            Self::Millimetres => 0.001,
            Self::Centimetres => 0.01,
            Self::Decimetres => 0.1,
            Self::Metres => 1.0,
            Self::Kilometres => 1000.0,
            Self::Yards => 0.9144,
        }
    }

    /// Short name: "mm", "m", "in" …
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Inches => "in",
            Self::Feet => "ft",
            Self::Millimetres => "mm",
            Self::Centimetres => "cm",
            Self::Decimetres => "dm",
            Self::Metres => "m",
            Self::Kilometres => "km",
            Self::Yards => "yd",
        }
    }
}

/// A layer of the layer table.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    /// Switched off (negative colour) or frozen.
    pub hidden: bool,
}

/// What an entity draws, in world (drawing) coordinates, y up.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Polyline {
        points: Vec<(f64, f64)>,
        closed: bool,
    },
    /// A filled ring (SOLID, a solid HATCH).
    Fill { ring: Vec<(f64, f64)> },
    Text {
        text: String,
        x: f64,
        y: f64,
        height: f64,
        /// Degrees, counter-clockwise.
        rotation: f64,
    },
}

/// One drawn thing with its layer.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    pub layer: String,
    pub shape: Shape,
    /// Constant line width (LWPOLYLINE / POLYLINE), drawing units; 0 = thin.
    pub width: f64,
}

/// A read DXF file.
#[derive(Debug, Clone, Default)]
pub struct Dxf {
    pub units: Option<Units>,
    /// `$ACADVER`, e.g. "AC1015".
    pub version: String,
    pub layers: Vec<Layer>,
    pub entities: Vec<Entity>,
    /// Entity kinds skipped, with counts ("DIMENSION × 12").
    pub skipped: Vec<(String, usize)>,
    pub warnings: Vec<String>,
}

/// Why a file is not read.
#[derive(Debug, Clone, PartialEq)]
pub enum DxfError {
    /// A binary DXF.
    Binary,
    /// A DWG file (AutoCAD's own format).
    Dwg,
    /// Not a DXF at all.
    NotDxf,
}

impl std::fmt::Display for DxfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Binary => "a binary DXF: save it as an ASCII DXF",
            Self::Dwg => "a DWG file: export it as DXF (ASCII) from the CAD program",
            Self::NotDxf => "not a DXF file",
        })
    }
}

impl std::error::Error for DxfError {}

/// Points of all entities together at most (a guard for huge files).
const MAX_POINTS: usize = 3_000_000;
/// Nesting of block inserts.
const MAX_DEPTH: usize = 8;
/// Arcs are flattened to segments of at most this angle (degrees).
const ARC_STEP_DEG: f64 = 7.5;

type Pair = (i32, String);

/// A raw entity: its kind and group pairs; a POLYLINE / INSERT carries the
/// VERTEX / ATTRIB entities that follow it.
#[derive(Debug, Clone)]
struct Raw {
    kind: String,
    pairs: Vec<Pair>,
    children: Vec<Raw>,
}

impl Raw {
    fn get(&self, code: i32) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(c, _)| *c == code)
            .map(|(_, v)| v.as_str())
    }
    fn f(&self, code: i32) -> Option<f64> {
        self.get(code).and_then(|v| v.trim().parse().ok())
    }
    fn fd(&self, code: i32, default: f64) -> f64 {
        self.f(code).unwrap_or(default)
    }
    fn i(&self, code: i32) -> i32 {
        self.get(code)
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0)
    }
    fn layer(&self) -> String {
        self.get(8).unwrap_or("0").trim().to_string()
    }
    /// Mirrored object coordinate system (extrusion 0, 0, −1).
    fn mirrored(&self) -> bool {
        self.f(230).is_some_and(|z| z < 0.0)
    }
}

/// A 2D affine transform: (x, y) → (a x + b y + c, d x + e y + f).
#[derive(Debug, Clone, Copy)]
struct Affine([f64; 6]);

impl Affine {
    const ID: Self = Self([1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    fn apply(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let m = &self.0;
        (m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5])
    }
    /// `self ∘ o` (o first).
    fn then(&self, o: &Affine) -> Affine {
        let (a, b) = (&self.0, &o.0);
        Affine([
            a[0] * b[0] + a[1] * b[3],
            a[0] * b[1] + a[1] * b[4],
            a[0] * b[2] + a[1] * b[5] + a[2],
            a[3] * b[0] + a[4] * b[3],
            a[3] * b[1] + a[4] * b[4],
            a[3] * b[2] + a[4] * b[5] + a[5],
        ])
    }
    /// Lengths scale by about this (texts, widths).
    fn scale(&self) -> f64 {
        let m = &self.0;
        (m[0] * m[4] - m[1] * m[3]).abs().sqrt()
    }
    /// Degrees a direction turns by.
    fn rotation(&self) -> f64 {
        self.0[3].atan2(self.0[0]).to_degrees()
    }
}

/// Text of the file: UTF-8, else Windows-1252.
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| cp1252(b)).collect(),
    }
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => HIGH[(b - 0x80) as usize],
        _ => b as char,
    }
}

/// `\U+00E4` escapes and the %%c / %%d / %%p codes of texts.
fn unescape(t: &str) -> String {
    let mut out = String::new();
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\'
            && i + 6 < c.len() + 1
            && matches!(c.get(i + 1), Some('U' | 'u'))
            && c.get(i + 2) == Some(&'+')
        {
            let hex: String = c[i + 3..(i + 7).min(c.len())].iter().collect();
            if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                out.push(ch);
                i += 7;
                continue;
            }
        }
        if c[i] == '%' && c.get(i + 1) == Some(&'%') {
            match c.get(i + 2).map(|x| x.to_ascii_lowercase()) {
                Some('c') => out.push('⌀'),
                Some('d') => out.push('°'),
                Some('p') => out.push('±'),
                Some('u') | Some('o') => {}
                _ => {
                    out.push('%');
                    i += 2;
                    continue;
                }
            }
            i += 3;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// MTEXT without its formatting: `\P` = new line, `{\fArial|b1;Raum}` =
/// "Raum", `\A1;`, `\H2.5x;`, `\S1/2;` = "1/2", `\~` = space.
fn mtext_plain(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '{' | '}' => i += 1,
            '\\' => {
                let Some(&k) = c.get(i + 1) else { break };
                match k {
                    'P' | 'X' => {
                        out.push('\n');
                        i += 2;
                    }
                    '~' => {
                        out.push(' ');
                        i += 2;
                    }
                    '\\' | '{' | '}' => {
                        out.push(k);
                        i += 2;
                    }
                    'S' => {
                        // stacked: \S1^2; → "1/2"
                        let end = c[i + 2..]
                            .iter()
                            .position(|&x| x == ';')
                            .map_or(c.len(), |p| i + 2 + p);
                        let s: String = c[i + 2..end].iter().collect();
                        out.push_str(&s.replace(['^', '#'], "/"));
                        i = end + 1;
                    }
                    'U' | 'u' if c.get(i + 2) == Some(&'+') => {
                        let hex: String = c[(i + 3).min(c.len())..(i + 7).min(c.len())]
                            .iter()
                            .collect();
                        if let Some(ch) =
                            u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                        {
                            out.push(ch);
                        }
                        i += 7;
                    }
                    'L' | 'l' | 'O' | 'o' | 'K' | 'k' => i += 2,
                    // \f…; \H…; \A…; \C…; \T…; \Q…; \W…; \p…;
                    _ => {
                        let end = c[i + 1..]
                            .iter()
                            .position(|&x| x == ';')
                            .map_or(c.len(), |p| i + 1 + p);
                        i = end + 1;
                    }
                }
            }
            ch => {
                out.push(ch);
                i += 1;
            }
        }
    }
    unescape(&out)
}

/// Read a DXF file.
pub fn parse(bytes: &[u8]) -> Result<Dxf, DxfError> {
    parse_with(bytes, false)
}

/// As [`parse`], and with `annotations` also what a viewer shows but a plan
/// reader has no use for: DIMENSION entities, drawn through the block the
/// CAD program rendered them into, and LEADER lines.
pub fn parse_with(bytes: &[u8], annotations: bool) -> Result<Dxf, DxfError> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err(DxfError::Binary);
    }
    if bytes.len() >= 6 && bytes.starts_with(b"AC10") && bytes[4..6].iter().all(u8::is_ascii_digit)
    {
        return Err(DxfError::Dwg);
    }
    let text = decode(bytes);
    let lines: Vec<&str> = text.lines().collect();
    let mut pairs: Vec<Pair> = Vec::with_capacity(lines.len() / 2);
    let mut k = 0;
    while k + 1 < lines.len() {
        let Ok(code) = lines[k].trim().parse::<i32>() else {
            if pairs.is_empty() {
                return Err(DxfError::NotDxf);
            }
            k += 1;
            continue;
        };
        pairs.push((code, lines[k + 1].trim_end_matches('\r').to_string()));
        k += 2;
    }
    if !pairs.iter().any(|(c, v)| *c == 0 && v.trim() == "SECTION") {
        return Err(DxfError::NotDxf);
    }

    let mut dxf = Dxf::default();
    let mut blocks: HashMap<String, (Vec<Raw>, (f64, f64))> = HashMap::new();
    let mut entities: Vec<Raw> = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        if !(pairs[i].0 == 0 && pairs[i].1.trim() == "SECTION") {
            i += 1;
            continue;
        }
        let name = pairs
            .get(i + 1)
            .map(|p| p.1.trim().to_string())
            .unwrap_or_default();
        let end = (i..pairs.len())
            .find(|&j| pairs[j].0 == 0 && pairs[j].1.trim() == "ENDSEC")
            .unwrap_or(pairs.len());
        let body = &pairs[(i + 2).min(end)..end];
        match name.as_str() {
            "HEADER" => header(body, &mut dxf),
            "TABLES" => dxf.layers = layer_table(body),
            "BLOCKS" => {
                for b in split(body) {
                    if b.kind == "BLOCK" {
                        let raw_name = b.get(2).unwrap_or("").trim().to_string();
                        let base = (b.fd(10, 0.0), b.fd(20, 0.0));
                        blocks.insert(raw_name, (group(b.children), base));
                    }
                }
            }
            "ENTITIES" => {
                entities = group(split(body).into_iter().flat_map(flatten_block).collect())
            }
            _ => {}
        }
        i = end + 1;
    }

    if annotations {
        annotate(&mut entities);
        blocks.values_mut().for_each(|(list, _)| annotate(list));
    }

    // Paper space (group 67 = 1: layouts with their title blocks) lies in
    // its own coordinates over the model: left out, unless it is all there is.
    if entities.iter().any(|e| e.i(67) != 1) {
        entities.retain(|e| e.i(67) != 1);
    }

    let mut skipped: HashMap<String, usize> = HashMap::new();
    let mut points = 0usize;
    let mut out = Vec::new();
    emit(
        &entities,
        &Affine::ID,
        None,
        &blocks,
        0,
        &mut out,
        &mut skipped,
        &mut points,
    );
    if points >= MAX_POINTS {
        dxf.warnings.push(format!(
            "the drawing is very large: reading stopped after {MAX_POINTS} points"
        ));
    }
    dxf.entities = out;
    let mut s: Vec<(String, usize)> = skipped.into_iter().collect();
    s.sort();
    dxf.skipped = s;
    Ok(dxf)
}

fn header(body: &[Pair], dxf: &mut Dxf) {
    let mut var = String::new();
    for (c, v) in body {
        match c {
            9 => var = v.trim().to_string(),
            70 if var == "$INSUNITS" => {
                dxf.units = v.trim().parse().ok().and_then(Units::from_code);
            }
            1 if var == "$ACADVER" => dxf.version = v.trim().to_string(),
            _ => {}
        }
    }
}

fn layer_table(body: &[Pair]) -> Vec<Layer> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < body.len() {
        if body[k].0 == 0 && body[k].1.trim() == "LAYER" {
            let end = (k + 1..body.len())
                .find(|&j| body[j].0 == 0)
                .unwrap_or(body.len());
            let mut name = String::new();
            let (mut flags, mut colour) = (0, 7);
            for (c, v) in &body[k + 1..end] {
                match c {
                    2 => name = v.trim().to_string(),
                    70 => flags = v.trim().parse().unwrap_or(0),
                    62 => colour = v.trim().parse().unwrap_or(7),
                    _ => {}
                }
            }
            if !name.is_empty() {
                out.push(Layer {
                    name,
                    hidden: colour < 0 || flags & 1 != 0,
                });
            }
            k = end;
        } else {
            k += 1;
        }
    }
    out
}

/// The entities of a section, each with its pairs; a BLOCK keeps the
/// entities up to its ENDBLK as children.
fn split(body: &[Pair]) -> Vec<Raw> {
    let mut flat: Vec<Raw> = Vec::new();
    for (c, v) in body {
        if *c == 0 {
            flat.push(Raw {
                kind: v.trim().to_string(),
                pairs: Vec::new(),
                children: Vec::new(),
            });
        } else if let Some(last) = flat.last_mut() {
            last.pairs.push((*c, v.clone()));
        }
    }
    let mut out: Vec<Raw> = Vec::new();
    let mut open: Option<Raw> = None;
    for r in flat {
        match r.kind.as_str() {
            "BLOCK" => open = Some(r),
            "ENDBLK" => {
                if let Some(b) = open.take() {
                    out.push(b);
                }
            }
            _ => match open.as_mut() {
                Some(b) => b.children.push(r),
                None => out.push(r),
            },
        }
    }
    out
}

/// (a BLOCK's own pairs are not entities)
fn flatten_block(r: Raw) -> Vec<Raw> {
    if r.kind == "BLOCK" {
        r.children
    } else {
        vec![r]
    }
}

/// VERTEX … SEQEND after a POLYLINE, ATTRIB … SEQEND after an INSERT:
/// children of it.
fn group(list: Vec<Raw>) -> Vec<Raw> {
    let mut out: Vec<Raw> = Vec::new();
    let mut collecting = false;
    for r in list {
        match r.kind.as_str() {
            "VERTEX" | "ATTRIB" if collecting => {
                if let Some(p) = out.last_mut() {
                    p.children.push(r);
                }
            }
            "SEQEND" => collecting = false,
            "POLYLINE" => {
                collecting = true;
                out.push(r);
            }
            "INSERT" => {
                collecting = r.i(66) == 1;
                out.push(r);
            }
            _ => {
                collecting = false;
                out.push(r);
            }
        }
    }
    out
}

/// Annotations as entities the reader draws: a DIMENSION becomes an insert
/// of its rendered block (group 2, in world coordinates), a LEADER a
/// polyline through its vertices. A DIMENSION without a block stays as it
/// is, and is counted as skipped.
fn annotate(list: &mut [Raw]) {
    for r in list.iter_mut() {
        let keep = |codes: &[i32]| -> Vec<Pair> {
            r.pairs
                .iter()
                .filter(|(c, _)| codes.contains(c))
                .cloned()
                .collect()
        };
        match r.kind.as_str() {
            "DIMENSION" if r.get(2).is_some_and(|name| !name.trim().is_empty()) => {
                // layer, paper space, block name: placed as drawn, unscaled
                r.pairs = keep(&[8, 67, 2]);
                r.kind = "INSERT".to_string();
            }
            "LEADER" => {
                r.pairs = keep(&[8, 67, 10, 20]);
                r.kind = "LWPOLYLINE".to_string();
            }
            _ => {}
        }
    }
}

/// Points of an arc (centre, radius, start / end angle in degrees,
/// counter-clockwise).
fn arc(c: (f64, f64), r: f64, a0: f64, a1: f64) -> Vec<(f64, f64)> {
    let mut sweep = a1 - a0;
    while sweep <= 0.0 {
        sweep += 360.0;
    }
    let n = ((sweep / ARC_STEP_DEG).ceil() as usize).clamp(2, 96);
    (0..=n)
        .map(|k| {
            let a = (a0 + sweep * k as f64 / n as f64).to_radians();
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect()
}

/// Vertices with bulges (`(x, y, bulge)`, bulge = tan(θ/4) of the arc to
/// the next vertex) → points.
fn bulged(v: &[(f64, f64, f64)], closed: bool) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let n = v.len();
    for k in 0..n {
        let (x, y, b) = v[k];
        out.push((x, y));
        let next = if k + 1 < n {
            v[k + 1]
        } else if closed {
            v[0]
        } else {
            break;
        };
        if b.abs() > 1e-9 {
            let (qx, qy) = (next.0, next.1);
            let theta = 4.0 * b.atan();
            let chord = ((qx - x).powi(2) + (qy - y).powi(2)).sqrt();
            if chord < 1e-12 {
                continue;
            }
            let r = chord / (2.0 * (theta / 2.0).sin()).abs();
            // centre: from the chord's middle, along its normal
            let (mx, my) = ((x + qx) / 2.0, (y + qy) / 2.0);
            let h = r * (theta / 2.0).cos();
            let (nx, ny) = (-(qy - y) / chord, (qx - x) / chord);
            let s = if b > 0.0 { 1.0 } else { -1.0 };
            let (cx, cy) = (mx + s * nx * h, my + s * ny * h);
            let a0 = (y - cy).atan2(x - cx);
            let steps = ((theta.abs().to_degrees() / ARC_STEP_DEG).ceil() as usize).clamp(2, 96);
            for j in 1..steps {
                let a = a0 + theta * j as f64 / steps as f64;
                out.push((cx + r * a.cos(), cy + r * a.sin()));
            }
        }
    }
    if closed && out.len() > 2 {
        out.push(out[0]);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn emit(
    list: &[Raw],
    m: &Affine,
    insert_layer: Option<&str>,
    blocks: &HashMap<String, (Vec<Raw>, (f64, f64))>,
    depth: usize,
    out: &mut Vec<Entity>,
    skipped: &mut HashMap<String, usize>,
    points: &mut usize,
) {
    for r in list {
        if *points >= MAX_POINTS {
            return;
        }
        let own = r.layer();
        // entities on layer 0 inside a block take the insert's layer
        let layer = match insert_layer {
            Some(l) if own == "0" => l.to_string(),
            _ => own,
        };
        // the object coordinate system of a mirrored entity
        let ocs = if r.mirrored() {
            m.then(&Affine([-1.0, 0.0, 0.0, 0.0, 1.0, 0.0]))
        } else {
            *m
        };
        let mut push = |shape: Shape, width: f64| {
            *points += match &shape {
                Shape::Polyline { points, .. } => points.len(),
                Shape::Fill { ring } => ring.len(),
                Shape::Text { .. } => 1,
            };
            out.push(Entity {
                layer: layer.clone(),
                shape,
                width,
            });
        };
        let line = |pts: Vec<(f64, f64)>, closed: bool, tf: &Affine| Shape::Polyline {
            points: pts.into_iter().map(|p| tf.apply(p)).collect(),
            closed,
        };
        match r.kind.as_str() {
            "LINE" => push(
                line(
                    vec![
                        (r.fd(10, 0.0), r.fd(20, 0.0)),
                        (r.fd(11, 0.0), r.fd(21, 0.0)),
                    ],
                    false,
                    m,
                ),
                0.0,
            ),
            "LWPOLYLINE" => {
                let closed = r.i(70) & 1 != 0;
                let mut v: Vec<(f64, f64, f64)> = Vec::new();
                for (c, val) in &r.pairs {
                    let x: f64 = val.trim().parse().unwrap_or(0.0);
                    match c {
                        10 => v.push((x, 0.0, 0.0)),
                        20 => {
                            if let Some(l) = v.last_mut() {
                                l.1 = x;
                            }
                        }
                        42 => {
                            if let Some(l) = v.last_mut() {
                                l.2 = x;
                            }
                        }
                        _ => {}
                    }
                }
                if v.len() >= 2 {
                    let width = r.fd(43, 0.0) * m.scale();
                    push(line(bulged(&v, closed), closed, &ocs), width);
                }
            }
            "POLYLINE" => {
                let flags = r.i(70);
                // 3D meshes / polyface meshes are not plan lines
                if flags & (16 | 64) != 0 {
                    *skipped.entry("POLYLINE (mesh)".into()).or_default() += 1;
                    continue;
                }
                let closed = flags & 1 != 0;
                let v: Vec<(f64, f64, f64)> = r
                    .children
                    .iter()
                    .filter(|c| c.kind == "VERTEX")
                    .map(|c| (c.fd(10, 0.0), c.fd(20, 0.0), c.fd(42, 0.0)))
                    .collect();
                if v.len() >= 2 {
                    let width = r.fd(40, 0.0).max(r.fd(41, 0.0)) * m.scale();
                    push(line(bulged(&v, closed), closed, &ocs), width);
                }
            }
            "ARC" => push(
                line(
                    arc(
                        (r.fd(10, 0.0), r.fd(20, 0.0)),
                        r.fd(40, 0.0),
                        r.fd(50, 0.0),
                        r.fd(51, 360.0),
                    ),
                    false,
                    &ocs,
                ),
                0.0,
            ),
            "CIRCLE" => push(
                line(
                    arc((r.fd(10, 0.0), r.fd(20, 0.0)), r.fd(40, 0.0), 0.0, 360.0),
                    true,
                    &ocs,
                ),
                0.0,
            ),
            "ELLIPSE" => {
                let (cx, cy) = (r.fd(10, 0.0), r.fd(20, 0.0));
                let (mx, my) = (r.fd(11, 1.0), r.fd(21, 0.0));
                let ratio = r.fd(40, 1.0);
                let (t0, mut t1) = (r.fd(41, 0.0), r.fd(42, std::f64::consts::TAU));
                while t1 <= t0 {
                    t1 += std::f64::consts::TAU;
                }
                let n = (((t1 - t0).to_degrees() / ARC_STEP_DEG).ceil() as usize).clamp(4, 96);
                let pts: Vec<(f64, f64)> = (0..=n)
                    .map(|k| {
                        let t = t0 + (t1 - t0) * k as f64 / n as f64;
                        let (c, s) = (t.cos(), t.sin());
                        // minor axis = major turned 90° × ratio
                        (cx + mx * c - my * ratio * s, cy + my * c + mx * ratio * s)
                    })
                    .collect();
                let closed = (t1 - t0 - std::f64::consts::TAU).abs() < 1e-6;
                push(line(pts, closed, &ocs), 0.0);
            }
            "SPLINE" => {
                // the fit points when there are, else the control polygon
                let pick = |cx: i32, cy: i32| -> Vec<(f64, f64)> {
                    let xs: Vec<f64> = r
                        .pairs
                        .iter()
                        .filter(|p| p.0 == cx)
                        .filter_map(|p| p.1.trim().parse().ok())
                        .collect();
                    let ys: Vec<f64> = r
                        .pairs
                        .iter()
                        .filter(|p| p.0 == cy)
                        .filter_map(|p| p.1.trim().parse().ok())
                        .collect();
                    xs.into_iter().zip(ys).collect()
                };
                let fit = pick(11, 21);
                let pts = if fit.len() >= 2 { fit } else { pick(10, 20) };
                if pts.len() >= 2 {
                    push(line(pts, r.i(70) & 1 != 0, &ocs), 0.0);
                }
            }
            "SOLID" | "TRACE" => {
                // corners 1, 2, 4, 3 in drawing order
                let p = |cx: i32, cy: i32| (r.fd(cx, 0.0), r.fd(cy, 0.0));
                let ring: Vec<(f64, f64)> = [p(10, 20), p(11, 21), p(13, 23), p(12, 22)]
                    .into_iter()
                    .map(|q| ocs.apply(q))
                    .collect();
                push(Shape::Fill { ring }, 0.0);
            }
            "HATCH" => {
                let solid = r.i(70) == 1;
                for ring in hatch_loops(r) {
                    let ring: Vec<(f64, f64)> = ring.into_iter().map(|q| ocs.apply(q)).collect();
                    if ring.len() < 3 {
                        continue;
                    }
                    if solid {
                        push(Shape::Fill { ring: ring.clone() }, 0.0);
                    }
                    push(
                        Shape::Polyline {
                            points: ring,
                            closed: true,
                        },
                        0.0,
                    );
                }
            }
            "TEXT" | "ATTRIB" | "MTEXT" => {
                if r.kind == "ATTRIB" && r.i(70) & 1 != 0 {
                    continue; // invisible attribute
                }
                let raw = if r.kind == "MTEXT" {
                    let mut s: String = r
                        .pairs
                        .iter()
                        .filter(|p| p.0 == 3)
                        .map(|p| p.1.as_str())
                        .collect();
                    s.push_str(r.get(1).unwrap_or(""));
                    mtext_plain(&s)
                } else {
                    unescape(r.get(1).unwrap_or(""))
                };
                let text = raw.trim().to_string();
                if text.is_empty() {
                    continue;
                }
                // TEXT with an alignment: the alignment point
                let aligned = r.kind != "MTEXT"
                    && (r.i(72) != 0 || r.i(73) != 0 || r.i(74) != 0)
                    && r.get(11).is_some();
                let at = if aligned {
                    (r.fd(11, 0.0), r.fd(21, 0.0))
                } else {
                    (r.fd(10, 0.0), r.fd(20, 0.0))
                };
                let (x, y) = ocs.apply(at);
                let own_rot = if r.kind == "MTEXT" && r.get(11).is_some() {
                    r.fd(21, 0.0).atan2(r.fd(11, 1.0)).to_degrees()
                } else {
                    r.fd(50, 0.0)
                };
                push(
                    Shape::Text {
                        text,
                        x,
                        y,
                        height: r.fd(40, 0.0) * m.scale(),
                        rotation: own_rot + m.rotation(),
                    },
                    0.0,
                );
            }
            "INSERT" => {
                // attributes first (they are placed in world coordinates)
                if !r.children.is_empty() {
                    emit(
                        &r.children,
                        m,
                        Some(&layer),
                        blocks,
                        depth,
                        out,
                        skipped,
                        points,
                    );
                }
                let name = r.get(2).unwrap_or("").trim().to_string();
                let Some((ents, base)) = blocks.get(&name) else {
                    *skipped.entry("INSERT (unknown block)".into()).or_default() += 1;
                    continue;
                };
                if depth >= MAX_DEPTH {
                    *skipped
                        .entry("INSERT (nested too deep)".into())
                        .or_default() += 1;
                    continue;
                }
                let (sx, sy) = (r.fd(41, 1.0), r.fd(42, 1.0));
                let rot = r.fd(50, 0.0).to_radians();
                let (cols, rows) = (r.i(70).max(1), r.i(71).max(1));
                let (dc, dr) = (r.fd(44, 0.0), r.fd(45, 0.0));
                for row in 0..rows {
                    for col in 0..cols {
                        let (ox, oy) = (col as f64 * dc, row as f64 * dr);
                        // insertion point + rotation (array offsets turn
                        // with the insert) · scale · −base
                        let (c, s) = (rot.cos(), rot.sin());
                        let ins = (
                            r.fd(10, 0.0) + c * ox - s * oy,
                            r.fd(20, 0.0) + s * ox + c * oy,
                        );
                        let local = Affine([
                            c * sx,
                            -s * sy,
                            ins.0 - (c * sx * base.0 - s * sy * base.1),
                            s * sx,
                            c * sy,
                            ins.1 - (s * sx * base.0 + c * sy * base.1),
                        ]);
                        let tf = ocs.then(&local);
                        emit(
                            ents,
                            &tf,
                            Some(&layer),
                            blocks,
                            depth + 1,
                            out,
                            skipped,
                            points,
                        );
                    }
                }
            }
            "DIMENSION" | "VIEWPORT" | "IMAGE" | "3DFACE" | "3DSOLID" | "REGION" | "BODY"
            | "MESH" | "LEADER" | "MLEADER" | "MULTILEADER" | "POINT" | "WIPEOUT" | "OLE2FRAME"
            | "XLINE" | "RAY" | "TOLERANCE" | "SEQEND" | "VERTEX" | "ACAD_PROXY_ENTITY" => {
                *skipped.entry(r.kind.clone()).or_default() += 1;
            }
            other => *skipped.entry(other.to_string()).or_default() += 1,
        }
    }
}

/// The boundary loops of a HATCH (polyline paths with bulges, or edges:
/// lines, arcs, elliptic arcs, splines by their points).
fn hatch_loops(r: &Raw) -> Vec<Vec<(f64, f64)>> {
    let p = &r.pairs;
    let num = |k: usize| -> f64 {
        p.get(k)
            .and_then(|x| x.1.trim().parse().ok())
            .unwrap_or(0.0)
    };
    let int = |k: usize| -> i64 { p.get(k).and_then(|x| x.1.trim().parse().ok()).unwrap_or(0) };
    let mut loops = Vec::new();
    let Some(start) = p.iter().position(|x| x.0 == 91) else {
        return loops;
    };
    let count = int(start);
    let mut k = start + 1;
    for _ in 0..count {
        // 92 = path type flags
        while k < p.len() && p[k].0 != 92 {
            k += 1;
        }
        if k >= p.len() {
            break;
        }
        let flags = int(k);
        k += 1;
        let mut ring: Vec<(f64, f64)> = Vec::new();
        if flags & 2 != 0 {
            // polyline: 72 has bulge, 73 closed, 93 count, then 10 20 [42]
            let (mut has_bulge, mut closed, mut n) = (false, true, 0i64);
            while k < p.len() && p[k].0 != 10 {
                match p[k].0 {
                    72 => has_bulge = int(k) != 0,
                    73 => closed = int(k) != 0,
                    93 => n = int(k),
                    _ => {}
                }
                k += 1;
            }
            let mut v: Vec<(f64, f64, f64)> = Vec::new();
            while (v.len() as i64) < n && k < p.len() && p[k].0 == 10 {
                let x = num(k);
                let y = if p.get(k + 1).is_some_and(|q| q.0 == 20) {
                    num(k + 1)
                } else {
                    0.0
                };
                k += 2;
                let mut b = 0.0;
                if has_bulge && p.get(k).is_some_and(|q| q.0 == 42) {
                    b = num(k);
                    k += 1;
                }
                v.push((x, y, b));
            }
            ring = bulged(&v, closed);
        } else {
            // edges: 93 = count, each 72 = type
            while k < p.len() && p[k].0 != 93 {
                k += 1;
            }
            let edges = int(k);
            k += 1;
            for _ in 0..edges {
                while k < p.len() && p[k].0 != 72 {
                    k += 1;
                }
                if k >= p.len() {
                    break;
                }
                let kind = int(k);
                k += 1;
                // the values of this edge up to the next edge / path
                let end = (k..p.len())
                    .find(|&j| matches!(p[j].0, 72 | 92 | 97 | 75))
                    .unwrap_or(p.len());
                let get = |code: i32| {
                    p[k..end]
                        .iter()
                        .find(|x| x.0 == code)
                        .and_then(|x| x.1.trim().parse::<f64>().ok())
                };
                match kind {
                    1 => {
                        ring.push((get(10).unwrap_or(0.0), get(20).unwrap_or(0.0)));
                        ring.push((get(11).unwrap_or(0.0), get(21).unwrap_or(0.0)));
                    }
                    2 => {
                        let (c, rad) = (
                            (get(10).unwrap_or(0.0), get(20).unwrap_or(0.0)),
                            get(40).unwrap_or(0.0),
                        );
                        let (a0, a1) = (get(50).unwrap_or(0.0), get(51).unwrap_or(360.0));
                        let ccw = get(73).unwrap_or(1.0) != 0.0;
                        let mut pts = if ccw {
                            arc(c, rad, a0, a1)
                        } else {
                            arc(c, rad, 360.0 - a1, 360.0 - a0)
                                .into_iter()
                                .map(|(x, y)| (x, 2.0 * c.1 - y))
                                .collect()
                        };
                        if !ccw {
                            pts.reverse();
                        }
                        ring.extend(pts);
                    }
                    3 => {
                        let (cx, cy) = (get(10).unwrap_or(0.0), get(20).unwrap_or(0.0));
                        let (mx, my) = (get(11).unwrap_or(1.0), get(21).unwrap_or(0.0));
                        let ratio = get(40).unwrap_or(1.0);
                        let (t0, mut t1) = (
                            get(50).unwrap_or(0.0).to_radians(),
                            get(51).unwrap_or(360.0).to_radians(),
                        );
                        while t1 <= t0 {
                            t1 += std::f64::consts::TAU;
                        }
                        for j in 0..=16 {
                            let t = t0 + (t1 - t0) * j as f64 / 16.0;
                            ring.push((
                                cx + mx * t.cos() - my * ratio * t.sin(),
                                cy + my * t.cos() + mx * ratio * t.sin(),
                            ));
                        }
                    }
                    _ => {
                        // spline: its control points
                        let xs: Vec<f64> = p[k..end]
                            .iter()
                            .filter(|x| x.0 == 10)
                            .filter_map(|x| x.1.trim().parse().ok())
                            .collect();
                        let ys: Vec<f64> = p[k..end]
                            .iter()
                            .filter(|x| x.0 == 20)
                            .filter_map(|x| x.1.trim().parse().ok())
                            .collect();
                        ring.extend(xs.into_iter().zip(ys));
                    }
                }
                k = end;
            }
            ring.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
            if ring.len() > 2 && ring.first() != ring.last() {
                ring.push(ring[0]);
            }
        }
        if ring.len() >= 3 {
            loops.push(ring);
        }
    }
    loops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dxf(entities: &str, blocks: &str) -> String {
        format!(
            "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
             0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nWALLS\n70\n0\n62\n7\n0\nLAYER\n2\nOFF\n70\n0\n62\n-3\n0\nENDTAB\n0\nENDSEC\n\
             0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n\
             0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n"
        )
    }

    type Lines = Vec<(String, Vec<(f64, f64)>, bool)>;

    fn lines(d: &Dxf) -> Lines {
        d.entities
            .iter()
            .filter_map(|e| match &e.shape {
                Shape::Polyline { points, closed } => {
                    Some((e.layer.clone(), points.clone(), *closed))
                }
                _ => None,
            })
            .collect()
    }

    fn near(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    #[test]
    fn annotations_are_drawn_only_when_asked_for() {
        let block = "0\nBLOCK\n8\n0\n2\n*D1\n10\n0\n20\n0\n0\nLINE\n8\n0\n10\n0\n20\n9\n11\n5\n21\n9\n0\nENDBLK\n";
        let ents = "0\nDIMENSION\n8\nWALLS\n2\n*D1\n10\n0\n20\n9\n70\n0\n\
                    0\nLEADER\n8\nWALLS\n76\n2\n10\n1\n20\n1\n10\n3\n20\n4\n";
        let plain = parse(dxf(ents, block).as_bytes()).unwrap();
        assert!(lines(&plain).is_empty() && plain.skipped.len() == 2);
        let drawn = parse_with(dxf(ents, block).as_bytes(), true).unwrap();
        let l = lines(&drawn);
        assert_eq!(l.len(), 2, "{l:?}");
        assert!(
            l[0].0 == "WALLS" && near(l[0].1[1], (5.0, 9.0)),
            "the dimension line, on its layer"
        );
        assert!(
            near(l[1].1[0], (1.0, 1.0)) && near(l[1].1[1], (3.0, 4.0)),
            "the leader"
        );
        assert!(drawn.skipped.is_empty());
    }

    #[test]
    fn paper_space_is_left_out_unless_it_is_all_there_is() {
        let model = "0\nLINE\n8\nWALLS\n10\n0\n20\n0\n11\n5\n21\n0\n";
        let paper = "0\nLINE\n8\nWALLS\n67\n1\n10\n0\n20\n0\n11\n420\n21\n297\n";
        let both = parse(dxf(&format!("{model}{paper}"), "").as_bytes()).unwrap();
        assert_eq!(lines(&both).len(), 1);
        assert!(near(lines(&both)[0].1[1], (5.0, 0.0)), "the model's line");
        let sheet = parse(dxf(paper, "").as_bytes()).unwrap();
        assert!(
            near(lines(&sheet)[0].1[1], (420.0, 297.0)),
            "only a sheet: shown"
        );
    }

    #[test]
    fn header_layers_and_simple_entities() {
        let d = parse(
            dxf(
                "0\nLINE\n8\nWALLS\n10\n0\n20\n0\n11\n5000\n21\n0\n\
                 0\nLWPOLYLINE\n8\nWALLS\n90\n4\n70\n1\n10\n0\n20\n0\n10\n100\n20\n0\n10\n100\n20\n100\n10\n0\n20\n100\n\
                 0\nTEXT\n8\nROOMS\n10\n10\n20\n20\n40\n250\n1\nB\\U+00FCro %%c\n\
                 0\nDIMENSION\n8\nDIM\n",
                "",
            )
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(d.units, Some(Units::Millimetres));
        assert_eq!(d.version, "AC1015");
        assert_eq!(d.layers.len(), 2);
        assert!(!d.layers[0].hidden && d.layers[1].hidden);
        let l = lines(&d);
        assert_eq!(l.len(), 2);
        assert!(near(l[0].1[1], (5000.0, 0.0)));
        assert!(l[1].2 && l[1].1.len() == 5 && near(l[1].1[4], (0.0, 0.0)));
        let t: Vec<&str> = d
            .entities
            .iter()
            .filter_map(|e| match &e.shape {
                Shape::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(t, ["Büro ⌀"]);
        assert_eq!(d.skipped, [("DIMENSION".to_string(), 1)]);
    }

    #[test]
    fn bulges_arcs_and_inserted_blocks() {
        // a half circle as a bulge (b = 1) from (0,0) to (2,0): through (1,−1)
        let d = parse(
            dxf(
                "0\nLWPOLYLINE\n8\nA\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1\n10\n2\n20\n0\n\
                 0\nINSERT\n8\nDOORS\n2\nDOOR\n10\n100\n20\n50\n41\n2\n42\n2\n50\n90\n\
                 0\nINSERT\n8\nGRID\n2\nCOL\n10\n0\n20\n0\n70\n3\n71\n2\n44\n10\n45\n20\n",
                "0\nBLOCK\n8\n0\n2\nDOOR\n10\n1\n20\n0\n0\nLINE\n8\n0\n10\n1\n20\n0\n11\n2\n21\n0\n0\nENDBLK\n\
                 0\nBLOCK\n8\n0\n2\nCOL\n10\n0\n20\n0\n0\nCIRCLE\n8\nCOLS\n10\n0\n20\n0\n40\n1\n0\nENDBLK\n",
            )
            .as_bytes(),
        )
        .unwrap();
        let l = lines(&d);
        let half = &l[0].1;
        assert!(near(half[0], (0.0, 0.0)) && near(*half.last().unwrap(), (2.0, 0.0)));
        let lowest = half.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        assert!((lowest + 1.0).abs() < 1e-3, "{lowest}");
        // the door: base (1,0) → insert (100,50), scale 2, turned 90°: the
        // line (1,0)-(2,0) becomes (100,50)-(100,52), on the insert's layer
        let door = l.iter().find(|x| x.0 == "DOORS").unwrap();
        assert!(
            near(door.1[0], (100.0, 50.0)) && near(door.1[1], (100.0, 52.0)),
            "{:?}",
            door.1
        );
        // 3 × 2 columns, on their own layer
        let cols: Vec<_> = l.iter().filter(|x| x.0 == "COLS").collect();
        assert_eq!(cols.len(), 6);
        let centre = |pts: &[(f64, f64)]| {
            let n = (pts.len() - 1) as f64;
            (
                pts[..pts.len() - 1].iter().map(|p| p.0).sum::<f64>() / n,
                pts[..pts.len() - 1].iter().map(|p| p.1).sum::<f64>() / n,
            )
        };
        let mut cs: Vec<(f64, f64)> = cols.iter().map(|c| centre(&c.1)).collect();
        cs.sort_by(|a, b| (a.1, a.0).partial_cmp(&(b.1, b.0)).unwrap());
        assert!(
            near((cs[5].0.round(), cs[5].1.round()), (20.0, 20.0)),
            "{cs:?}"
        );
    }

    #[test]
    fn polyline_vertices_hatch_and_attributes() {
        let d = parse(
            dxf(
                "0\nPOLYLINE\n8\nWALLS\n66\n1\n70\n1\n0\nVERTEX\n8\nWALLS\n10\n0\n20\n0\n0\nVERTEX\n8\nWALLS\n10\n4\n20\n0\n0\nVERTEX\n8\nWALLS\n10\n4\n20\n3\n0\nSEQEND\n\
                 0\nHATCH\n8\nPOCHE\n70\n1\n91\n1\n92\n2\n72\n0\n73\n1\n93\n4\n10\n0\n20\n0\n10\n1\n20\n0\n10\n1\n20\n1\n10\n0\n20\n1\n97\n0\n75\n0\n\
                 0\nINSERT\n8\nSTAMPS\n66\n1\n2\nSTAMP\n10\n5\n20\n5\n0\nATTRIB\n8\n0\n10\n5\n20\n5\n40\n0.3\n1\nBüro 1.01\n2\nNAME\n70\n0\n0\nSEQEND\n",
                "0\nBLOCK\n8\n0\n2\nSTAMP\n10\n0\n20\n0\n0\nENDBLK\n",
            )
            .as_bytes(),
        )
        .unwrap();
        let l = lines(&d);
        let wall = l.iter().find(|x| x.0 == "WALLS").unwrap();
        assert!(wall.2 && wall.1.len() == 4, "{:?}", wall.1);
        assert!(d.entities.iter().any(
            |e| matches!(&e.shape, Shape::Fill { ring } if ring.len() >= 4) && e.layer == "POCHE"
        ));
        assert!(d.entities.iter().any(
            |e| matches!(&e.shape, Shape::Text { text, .. } if text == "Büro 1.01")
                && e.layer == "STAMPS"
        ));
    }

    #[test]
    fn mtext_formatting_and_refused_files() {
        assert_eq!(
            mtext_plain("{\\fArial|b1;Raum}\\P1.01\\~\\S1^2;"),
            "Raum\n1.01 1/2"
        );
        assert_eq!(
            parse(b"AutoCAD Binary DXF\r\n\x1a\0").unwrap_err(),
            DxfError::Binary
        );
        assert_eq!(parse(b"AC1032\0\0\0\0").unwrap_err(), DxfError::Dwg);
        assert_eq!(parse(b"hello\nworld\n").unwrap_err(), DxfError::NotDxf);
        // Windows-1252 text
        let text = dxf("0\nTEXT\n8\nA\n10\n0\n20\n0\n40\n1\n1\nK#che\n", "");
        let bytes: Vec<u8> = text
            .bytes()
            .map(|b| if b == b'#' { 0xfc } else { b })
            .collect();
        let d = parse(&bytes).unwrap();
        assert!(d
            .entities
            .iter()
            .any(|e| matches!(&e.shape, Shape::Text { text, .. } if text == "Küche")));
    }
}
