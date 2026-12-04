//! What a datasheet PDF page draws, as far as a spectrum chart needs it:
//! text runs with their position (the axis numbers), vector paths with
//! their colour (curves, axes, grid) and embedded images (charts exported as
//! pictures). Coordinates are page points with the origin at the top-left
//! corner and y pointing down (like an image), after the page's rotation.
//!
//! Untrusted input: every stream is decoded with a size limit, Form XObjects
//! are followed to a fixed depth, and the number of items is capped.

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::HashMap;

/// Largest decoded size of one stream (content, image, CMap).
const MAX_STREAM: usize = 64 * 1024 * 1024;
/// Form XObjects inside Form XObjects, at most.
const MAX_FORM_DEPTH: usize = 12;
/// Items per page, at most (a page drawn from millions of tiny paths is not
/// a chart we can help with).
const MAX_ITEMS: usize = 200_000;
/// Segments per cubic Bézier when flattening.
const BEZIER_STEPS: usize = 8;

/// A failure to read the file or a page.
#[derive(Debug, Clone, PartialEq)]
pub enum PdfError {
    /// Not a PDF, or damaged beyond repair.
    Unreadable(String),
    /// Encrypted with a password we do not have.
    Encrypted,
    /// Page number out of range.
    NoSuchPage(usize),
}

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(e) => write!(f, "the PDF could not be read: {e}"),
            Self::Encrypted => write!(f, "the PDF is protected by a password"),
            Self::NoSuchPage(n) => write!(f, "the PDF has no page {n}"),
        }
    }
}

impl std::error::Error for PdfError {}

/// One piece of text as drawn: `x`, `y` = start of its baseline, `size` =
/// font size on the page, `width` = its advance on the page (from the font's
/// glyph widths; an estimate for fonts without any).
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub width: f64,
    /// Quarter turns of its baseline on the page (y down): 0 = upright,
    /// 90 = read bottom to top, -90 = top to bottom. A turned run's `x`, `y`
    /// are where its baseline starts and `width` its length along it.
    pub turn: i32,
}

impl TextRun {
    /// Centre of the run's box (half a size above the baseline is close
    /// enough for digits).
    pub fn centre(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y - 0.35 * self.size)
    }
}

/// A painted path: its subpaths as polylines (curves flattened).
#[derive(Debug, Clone, PartialEq)]
pub struct PathItem {
    pub subpaths: Vec<Vec<(f64, f64)>>,
    /// Stroke colour when stroked.
    pub stroke: Option<[u8; 3]>,
    /// Fill colour when filled.
    pub fill: Option<[u8; 3]>,
    /// Line width on the page.
    pub width: f64,
    /// Stroked with a dash pattern (axes, hidden or overhead edges).
    pub dashed: bool,
    /// Filled by the even-odd rule (`f*`, `B*`, `b*`); else non-zero.
    pub even_odd: bool,
}

/// Pixels of an embedded image as stored in the PDF.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageData {
    /// JPEG file bytes (the browser decodes them).
    Jpeg(Vec<u8>),
    /// 8-bit RGB, `width × height × 3` bytes.
    Rgb(Vec<u8>),
    /// A format we do not decode (JPEG 2000, CCITT, 16 bit, …).
    Unsupported(String),
}

/// Alpha of an image (its soft mask), when it has one.
#[derive(Debug, Clone, PartialEq)]
pub enum MaskData {
    Jpeg(Vec<u8>),
    /// 8-bit alpha, `width × height` bytes of the mask's own size.
    Gray {
        width: u32,
        height: u32,
        data: Vec<u8>,
    },
}

/// An image placed on the page: `x0 < x1`, `y0 < y1` its box on the page.
/// `flip_x` / `flip_y` when the placement mirrors it; `skewed` when it is
/// rotated or sheared (sampling then assumes the box).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageItem {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub width: u32,
    pub height: u32,
    pub data: ImageData,
    pub mask: Option<MaskData>,
    pub flip_x: bool,
    pub flip_y: bool,
    pub skewed: bool,
}

/// A path or a picture, in the order the page paints them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Painted {
    Path(usize),
    Image(usize),
}

/// What a page draws.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageItems {
    pub width: f64,
    pub height: f64,
    pub texts: Vec<TextRun>,
    pub paths: Vec<PathItem>,
    pub images: Vec<ImageItem>,
    /// Paths and pictures in painting order (a table cell's background
    /// painted after a picture hides it; text is painted last).
    pub order: Vec<Painted>,
    /// Things skipped on the way (unsupported colour spaces, images, …).
    pub notes: Vec<String>,
}

/// An opened PDF.
pub struct PdfFile {
    doc: Document,
    pages: Vec<ObjectId>,
}

impl PdfFile {
    /// Read a PDF from its bytes; an encryption with an empty user password
    /// (common for datasheets: printing allowed, editing not) is opened.
    pub fn open(bytes: &[u8]) -> Result<Self, PdfError> {
        let opts = lopdf::LoadOptions {
            max_decompressed_size: Some(MAX_STREAM),
            ..Default::default()
        };
        let mut doc = Document::load_mem_with_options(bytes, opts)
            .map_err(|e| PdfError::Unreadable(e.to_string()))?;
        if doc.is_encrypted() && doc.decrypt("").is_err() {
            return Err(PdfError::Encrypted);
        }
        let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
        if pages.is_empty() {
            return Err(PdfError::Unreadable("no pages".into()));
        }
        Ok(Self { doc, pages })
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The document's information dictionary (`/Title`, `/Author`,
    /// `/Subject`, …) as text, empty values left out.
    pub fn info(&self) -> Vec<(String, String)> {
        let Some(info) = self
            .doc
            .trailer
            .get(b"Info")
            .ok()
            .and_then(|o| dict(&self.doc, o))
        else {
            return Vec::new();
        };
        info.iter()
            .filter_map(|(k, v)| {
                let Object::String(b, _) = deref(&self.doc, v) else {
                    return None;
                };
                // PDF text strings: UTF-16BE with a byte order mark, else
                // PDFDocEncoding (Latin-1 for what matters here)
                let text = if b.starts_with(&[0xFE, 0xFF]) {
                    utf16be(&b[2..])
                } else {
                    b.iter().map(|c| *c as char).collect()
                };
                let text = text.trim().to_string();
                (!text.is_empty()).then(|| (String::from_utf8_lossy(k).to_string(), text))
            })
            .collect()
    }

    /// The items of page `index` (0-based).
    pub fn page(&self, index: usize) -> Result<PageItems, PdfError> {
        let id = *self
            .pages
            .get(index)
            .ok_or(PdfError::NoSuchPage(index + 1))?;
        let page = self
            .doc
            .get_dictionary(id)
            .map_err(|e| PdfError::Unreadable(e.to_string()))?;
        let mb = inherited(&self.doc, page, b"MediaBox")
            .and_then(|o| rect_of(&self.doc, o))
            .unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let crop = inherited(&self.doc, page, b"CropBox")
            .and_then(|o| rect_of(&self.doc, o))
            .unwrap_or(mb);
        let rotate = inherited(&self.doc, page, b"Rotate")
            .and_then(|o| num(&self.doc, o))
            .map(|r| ((r.round() as i64 % 360) + 360) % 360)
            .unwrap_or(0);
        // page space (y up, crop box) → output space (y down, rotated)
        let (w, h) = (crop[2] - crop[0], crop[3] - crop[1]);
        let to_top = Matrix([1.0, 0.0, 0.0, -1.0, -crop[0], crop[3]]);
        let (rot, out_w, out_h) = match rotate {
            90 => (Matrix([0.0, 1.0, -1.0, 0.0, h, 0.0]), h, w),
            180 => (Matrix([-1.0, 0.0, 0.0, -1.0, w, h]), w, h),
            270 => (Matrix([0.0, -1.0, 1.0, 0.0, 0.0, w]), h, w),
            _ => (Matrix::IDENTITY, w, h),
        };
        let device = to_top.then(&rot);

        let resources = self
            .doc
            .get_page_resources(id)
            .ok()
            .and_then(|(own, ids)| {
                own.cloned().or_else(|| {
                    ids.first()
                        .and_then(|i| self.doc.get_dictionary(*i).ok().cloned())
                })
            })
            .unwrap_or_default();
        let content = self
            .doc
            .get_page_contents(id)
            .into_iter()
            .filter_map(|cid| self.doc.get_object(cid).ok()?.as_stream().ok().cloned())
            .filter_map(|s| s.decompressed_content_with_limit(MAX_STREAM).ok())
            .fold(Vec::new(), |mut all, part| {
                all.extend_from_slice(&part);
                all.push(b'\n');
                all
            });

        let mut out = PageItems {
            width: out_w,
            height: out_h,
            ..Default::default()
        };
        let mut run = Interpreter {
            doc: &self.doc,
            out: &mut out,
            fonts: HashMap::new(),
            items: 0,
        };
        run.content(&content, &resources, device, 0);
        out.texts = merge_runs(std::mem::take(&mut out.texts));
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Matrices
// ---------------------------------------------------------------------------

/// PDF matrix [a b c d e f]: (x, y) → (a x + c y + e, b x + d y + f).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix([f64; 6]);

impl Matrix {
    const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let m = self.0;
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    /// `self` first, then `next` (PDF: self × next).
    fn then(&self, next: &Matrix) -> Matrix {
        let (a, b) = (self.0, next.0);
        Matrix([
            a[0] * b[0] + a[1] * b[2],
            a[0] * b[1] + a[1] * b[3],
            a[2] * b[0] + a[3] * b[2],
            a[2] * b[1] + a[3] * b[3],
            a[4] * b[0] + a[5] * b[2] + b[4],
            a[4] * b[1] + a[5] * b[3] + b[5],
        ])
    }

    /// Length of a unit vector along y (font size, line widths).
    fn scale(&self) -> f64 {
        let m = self.0;
        ((m[0] * m[3] - m[1] * m[2]).abs()).sqrt()
    }
}

// ---------------------------------------------------------------------------
// Objects
// ---------------------------------------------------------------------------

fn deref<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
}

fn num(doc: &Document, o: &Object) -> Option<f64> {
    match deref(doc, o) {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r as f64),
        _ => None,
    }
}

fn nums(doc: &Document, ops: &[Object]) -> Vec<f64> {
    ops.iter().filter_map(|o| num(doc, o)).collect()
}

/// A dash array that dashes (`[]` and all zeros draw a solid line).
fn dash_array(doc: &Document, o: &Object) -> bool {
    match deref(doc, o) {
        Object::Array(a) => a.iter().any(|v| num(doc, v).is_some_and(|v| v > 0.0)),
        _ => false,
    }
}

fn name<'a>(doc: &'a Document, o: &'a Object) -> Option<&'a [u8]> {
    match deref(doc, o) {
        Object::Name(n) => Some(n),
        _ => None,
    }
}

fn dict<'a>(doc: &'a Document, o: &'a Object) -> Option<&'a Dictionary> {
    match deref(doc, o) {
        Object::Dictionary(d) => Some(d),
        Object::Stream(s) => Some(&s.dict),
        _ => None,
    }
}

fn rect_of(doc: &Document, o: &Object) -> Option<[f64; 4]> {
    let a = deref(doc, o).as_array().ok()?;
    let v = nums(doc, a);
    (v.len() == 4).then(|| {
        [
            v[0].min(v[2]),
            v[1].min(v[3]),
            v[0].max(v[2]),
            v[1].max(v[3]),
        ]
    })
}

/// A page attribute, looked up the page tree (MediaBox, CropBox, Rotate).
fn inherited<'a>(doc: &'a Document, page: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    let mut d = page;
    for _ in 0..64 {
        if let Ok(v) = d.get(key) {
            return Some(v);
        }
        d = dict(doc, d.get(b"Parent").ok()?)?;
    }
    None
}

// ---------------------------------------------------------------------------
// Colours
// ---------------------------------------------------------------------------

/// What a colour operand list means in the current colour space.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Space {
    Gray,
    Rgb,
    Cmyk,
    /// Pattern, Separation, DeviceN, Lab, …: not resolved.
    Other,
}

fn space_of(doc: &Document, resources: &Dictionary, o: &Object) -> Space {
    let resolve_named = |n: &[u8]| -> Option<Space> {
        match n {
            b"DeviceGray" | b"CalGray" | b"G" => Some(Space::Gray),
            b"DeviceRGB" | b"CalRGB" | b"RGB" => Some(Space::Rgb),
            b"DeviceCMYK" | b"CMYK" => Some(Space::Cmyk),
            b"Pattern" => Some(Space::Other),
            _ => None,
        }
    };
    match deref(doc, o) {
        Object::Name(n) => resolve_named(n).unwrap_or_else(|| {
            resources
                .get(b"ColorSpace")
                .ok()
                .and_then(|cs| dict(doc, cs))
                .and_then(|cs| cs.get(n).ok())
                .map(|v| space_of(doc, &Dictionary::new(), v))
                .unwrap_or(Space::Other)
        }),
        Object::Array(a) => match a.first().and_then(|f| name(doc, f)) {
            Some(b"ICCBased") => a
                .get(1)
                .and_then(|s| dict(doc, s))
                .and_then(|d| d.get(b"N").ok())
                .and_then(|n| num(doc, n))
                .map(|n| match n as i64 {
                    1 => Space::Gray,
                    4 => Space::Cmyk,
                    _ => Space::Rgb,
                })
                .unwrap_or(Space::Rgb),
            Some(b"CalRGB") => Space::Rgb,
            Some(b"CalGray") => Space::Gray,
            _ => Space::Other,
        },
        _ => Space::Other,
    }
}

fn to_rgb(space: Space, v: &[f64]) -> Option<[u8; 3]> {
    let c = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    match (space, v.len()) {
        (Space::Gray, n) if n >= 1 => Some([c(v[0]), c(v[0]), c(v[0])]),
        (Space::Rgb, n) if n >= 3 => Some([c(v[0]), c(v[1]), c(v[2])]),
        (Space::Cmyk, n) if n >= 4 => {
            let k = 1.0 - v[3];
            Some([
                c((1.0 - v[0]) * k),
                c((1.0 - v[1]) * k),
                c((1.0 - v[2]) * k),
            ])
        }
        // unknown spaces: guess from the operand count
        (Space::Other, 1) => Some([c(v[0]), c(v[0]), c(v[0])]),
        (Space::Other, 3) => Some([c(v[0]), c(v[1]), c(v[2])]),
        (Space::Other, 4) => to_rgb(Space::Cmyk, v),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Fonts: just enough to read the numbers of an axis
// ---------------------------------------------------------------------------

/// How a font's string bytes become text.
#[derive(Clone)]
enum TextDecoder {
    /// Code → Unicode from the font's ToUnicode CMap; `two_byte` for
    /// composite (Type0) fonts.
    Map {
        map: HashMap<u32, String>,
        two_byte: bool,
    },
    /// A simple font without a usable map: bytes as Latin-1 (digits, %, .
    /// and letters come out right for the standard encodings).
    Latin1,
    /// A composite font without a map: nothing readable.
    Unreadable,
}

impl TextDecoder {
    fn decode(&self, bytes: &[u8]) -> String {
        match self {
            Self::Map { map, two_byte } => {
                let step = if *two_byte { 2 } else { 1 };
                bytes
                    .chunks(step)
                    .map(|c| {
                        let code = c.iter().fold(0u32, |a, b| (a << 8) | *b as u32);
                        map.get(&code).cloned().unwrap_or_else(|| {
                            if *two_byte {
                                "\u{fffd}".into()
                            } else {
                                (c[0] as char).to_string()
                            }
                        })
                    })
                    .collect()
            }
            Self::Latin1 => bytes.iter().map(|b| *b as char).collect(),
            Self::Unreadable => "\u{fffd}".repeat(bytes.len() / 2),
        }
    }

    fn code_bytes(&self) -> usize {
        match self {
            Self::Map { two_byte: true, .. } | Self::Unreadable => 2,
            _ => 1,
        }
    }
}

/// Hex string `<0041>` of a CMap → bytes.
fn cmap_hex(tok: &str) -> Option<Vec<u8>> {
    let h = tok.trim_start_matches('<').trim_end_matches('>');
    if !h.len().is_multiple_of(2) {
        return None;
    }
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok())
        .collect()
}

fn utf16be(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .chunks(2)
        .map(|c| ((c[0] as u16) << 8) | *c.get(1).unwrap_or(&0) as u16)
        .collect();
    String::from_utf16_lossy(&units)
}

/// The `bfchar` / `bfrange` entries of a ToUnicode CMap.
pub(crate) fn parse_to_unicode(text: &str) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    // tokens: <hex>, [ ], keywords
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_hex = false;
    for ch in text.chars() {
        match ch {
            '<' if !in_hex => {
                if !cur.trim().is_empty() {
                    toks.push(cur.trim().to_string());
                }
                cur = String::from("<");
                in_hex = true;
            }
            '>' if in_hex => {
                cur.push('>');
                toks.push(cur.clone());
                cur.clear();
                in_hex = false;
            }
            '[' | ']' if !in_hex => {
                if !cur.trim().is_empty() {
                    toks.push(cur.trim().to_string());
                }
                cur.clear();
                toks.push(ch.to_string());
            }
            c if c.is_whitespace() && !in_hex => {
                if !cur.trim().is_empty() {
                    toks.push(cur.trim().to_string());
                }
                cur.clear();
            }
            c if in_hex && c.is_whitespace() => {}
            c => cur.push(c),
        }
    }
    let code = |t: &str| cmap_hex(t).map(|b| b.iter().fold(0u32, |a, x| (a << 8) | *x as u32));
    let mut i = 0;
    while i < toks.len() {
        match toks[i].as_str() {
            "beginbfchar" => {
                i += 1;
                while i + 1 < toks.len() && toks[i] != "endbfchar" {
                    if let (Some(c), Some(dst)) = (code(&toks[i]), cmap_hex(&toks[i + 1])) {
                        map.insert(c, utf16be(&dst));
                    }
                    i += 2;
                }
            }
            "beginbfrange" => {
                i += 1;
                while i + 2 < toks.len() && toks[i] != "endbfrange" {
                    let (lo, hi) = (code(&toks[i]), code(&toks[i + 1]));
                    if toks[i + 2] == "[" {
                        let mut j = i + 3;
                        let mut k = 0u32;
                        while j < toks.len() && toks[j] != "]" {
                            if let (Some(lo), Some(dst)) = (lo, cmap_hex(&toks[j])) {
                                map.insert(lo + k, utf16be(&dst));
                            }
                            k += 1;
                            j += 1;
                        }
                        i = j + 1;
                    } else {
                        if let (Some(lo), Some(hi), Some(dst)) = (lo, hi, cmap_hex(&toks[i + 2])) {
                            if hi >= lo && hi - lo < 65_536 && !dst.is_empty() {
                                for k in 0..=(hi - lo) {
                                    let mut d = dst.clone();
                                    // the last byte counts up
                                    let last = d.len() - 1;
                                    let v = d[last] as u32 + k;
                                    d[last] = (v & 0xff) as u8;
                                    if v > 0xff && last > 0 {
                                        d[last - 1] = d[last - 1].wrapping_add((v >> 8) as u8);
                                    }
                                    map.insert(lo + k, utf16be(&d));
                                }
                            }
                        }
                        i += 3;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    map
}

/// Glyph advances of a font, in thousandths of the font size.
#[derive(Clone, Debug)]
enum Metrics {
    /// A simple font's `/Widths` from `/FirstChar` (Type 3: already scaled
    /// by its FontMatrix), `missing` outside them.
    Simple {
        first: u32,
        widths: Vec<f64>,
        missing: f64,
    },
    /// A composite font's `/W` by CID (codes taken as CIDs, Identity-H),
    /// `default` = `/DW`.
    Composite {
        widths: HashMap<u32, f64>,
        default: f64,
    },
    /// No widths in the file: one of the standard 14 fonts by name, else an
    /// estimate.
    Helvetica,
    Courier,
    Estimate,
}

impl Metrics {
    fn width(&self, code: u32) -> f64 {
        match self {
            Self::Simple {
                first,
                widths,
                missing,
            } => code
                .checked_sub(*first)
                .and_then(|i| widths.get(i as usize))
                .copied()
                .unwrap_or(*missing),
            Self::Composite { widths, default } => widths.get(&code).copied().unwrap_or(*default),
            Self::Helvetica => helvetica_width(code),
            Self::Courier => 600.0,
            // digits of most sans fonts
            Self::Estimate => 550.0,
        }
    }
}

/// Helvetica (Arial has the same advances) in WinAnsiEncoding, from its AFM.
fn helvetica_width(code: u32) -> f64 {
    const ASCII: [u16; 95] = [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
        278, // ␠ … /
        556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0 … 9
        278, 278, 584, 584, 584, 556, 1015, // : … @
        667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, // A … M
        722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, // N … Z
        278, 278, 278, 469, 556, 333, // [ … `
        556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, // a … m
        556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, // n … z
        334, 260, 334, 584, // { … ~
    ];
    match code {
        32..=126 => ASCII[(code - 32) as usize] as f64,
        0xA0 | 0xB7 => 278.0,
        0xB0 => 400.0,
        0xB1 | 0xD7 => 584.0,
        0xB2 | 0xB3 | 0xB9 => 333.0,
        _ => 556.0,
    }
}

/// `/W` of a CIDFont: `c [w1 w2 …]` and `c_first c_last w` entries.
fn cid_widths(doc: &Document, w: &[Object]) -> HashMap<u32, f64> {
    let mut out = HashMap::new();
    let mut i = 0;
    while i < w.len() && out.len() < 200_000 {
        let Some(c0) = num(doc, &w[i]).filter(|c| *c >= 0.0) else {
            i += 1;
            continue;
        };
        let c0 = c0 as u32;
        match w.get(i + 1).map(|o| deref(doc, o)) {
            Some(Object::Array(ws)) => {
                for (k, v) in ws.iter().enumerate() {
                    if let Some(v) = num(doc, v) {
                        out.insert(c0 + k as u32, v);
                    }
                }
                i += 2;
            }
            Some(_) => {
                let c1 = w.get(i + 1).and_then(|o| num(doc, o)).map(|c| c as u32);
                let v = w.get(i + 2).and_then(|o| num(doc, o));
                if let (Some(c1), Some(v)) = (c1, v) {
                    if c1 >= c0 && c1 - c0 < 65_536 {
                        for c in c0..=c1 {
                            out.insert(c, v);
                        }
                    }
                }
                i += 3;
            }
            None => break,
        }
    }
    out
}

/// The CIDFont of a composite font: `/DescendantFonts[0]`, or, when that
/// does not lead to a CIDFont (seen in PDFs saved through macOS's PDF
/// writer: the reference names a colour profile), the CIDFont with the
/// same `/BaseFont` elsewhere in the file.
fn descendant_font<'a>(doc: &'a Document, font: &'a Dictionary) -> Option<&'a Dictionary> {
    let is_cid_font = |d: &Dictionary| {
        matches!(
            d.get(b"Subtype").ok().and_then(|s| name(doc, s)),
            Some(b"CIDFontType0") | Some(b"CIDFontType2")
        )
    };
    if let Some(d) = font
        .get(b"DescendantFonts")
        .ok()
        .and_then(|o| deref(doc, o).as_array().ok())
        .and_then(|a| a.first())
        .and_then(|o| dict(doc, o))
        .filter(|d| is_cid_font(d))
    {
        return Some(d);
    }
    let base = font.get(b"BaseFont").ok().and_then(|o| name(doc, o))?;
    doc.objects.values().find_map(|o| {
        let d = o.as_dict().ok()?;
        (is_cid_font(d) && d.get(b"BaseFont").ok().and_then(|b| name(doc, b)) == Some(base))
            .then_some(d)
    })
}

/// The font's name without a subset prefix ("ECLMGV+Wingdings2" →
/// "wingdings2"), lower case, spaces and hyphens dropped.
fn base_name(doc: &Document, font: &Dictionary) -> String {
    let n = font
        .get(b"BaseFont")
        .ok()
        .and_then(|o| name(doc, o))
        .map(|n| String::from_utf8_lossy(n).to_string())
        .unwrap_or_default();
    let n = match n.split_once('+') {
        Some((prefix, rest)) if prefix.len() == 6 => rest.to_string(),
        _ => n,
    };
    n.to_lowercase().replace([' ', '-'], "")
}

fn font_metrics(doc: &Document, font: &Dictionary) -> Metrics {
    let subtype = font.get(b"Subtype").ok().and_then(|s| name(doc, s));
    if subtype == Some(b"Type0") {
        let Some(cf) = descendant_font(doc, font) else {
            return Metrics::Estimate;
        };
        let default = cf
            .get(b"DW")
            .ok()
            .and_then(|o| num(doc, o))
            .unwrap_or(1000.0);
        let widths = cf
            .get(b"W")
            .ok()
            .and_then(|o| deref(doc, o).as_array().ok())
            .map(|a| cid_widths(doc, a))
            .unwrap_or_default();
        return Metrics::Composite { widths, default };
    }
    let widths: Option<Vec<f64>> = font
        .get(b"Widths")
        .ok()
        .and_then(|o| deref(doc, o).as_array().ok())
        .map(|a| a.iter().map(|w| num(doc, w).unwrap_or(0.0)).collect());
    match widths {
        Some(mut widths) if !widths.is_empty() => {
            // Type 3: widths are in glyph space, the FontMatrix scales them
            if subtype == Some(b"Type3") {
                let s = font
                    .get(b"FontMatrix")
                    .ok()
                    .and_then(|o| deref(doc, o).as_array().ok())
                    .and_then(|a| a.first())
                    .and_then(|o| num(doc, o))
                    .unwrap_or(0.001)
                    * 1000.0;
                widths.iter_mut().for_each(|w| *w *= s);
            }
            let first = font
                .get(b"FirstChar")
                .ok()
                .and_then(|o| num(doc, o))
                .unwrap_or(0.0)
                .max(0.0) as u32;
            let missing = font
                .get(b"FontDescriptor")
                .ok()
                .and_then(|o| dict(doc, o))
                .and_then(|d| d.get(b"MissingWidth").ok())
                .and_then(|o| num(doc, o))
                .unwrap_or(550.0);
            Metrics::Simple {
                first,
                widths,
                missing,
            }
        }
        _ => {
            let n = base_name(doc, font);
            if n.starts_with("helvetica") || n.starts_with("arial") {
                Metrics::Helvetica
            } else if n.starts_with("courier") {
                Metrics::Courier
            } else {
                Metrics::Estimate
            }
        }
    }
}

/// Fonts of pictograms: their codes are not letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SymbolSet {
    Wingdings,
    Wingdings2,
    /// Wingdings 3, Webdings: no table, every glyph a bullet.
    OtherDingbats,
    ZapfDingbats,
    Symbol,
}

fn symbol_set(doc: &Document, font: &Dictionary) -> Option<SymbolSet> {
    let n = base_name(doc, font);
    if n.starts_with("wingdings2") {
        Some(SymbolSet::Wingdings2)
    } else if n.starts_with("wingdings3") || n.starts_with("webdings") {
        Some(SymbolSet::OtherDingbats)
    } else if n.starts_with("wingdings") {
        Some(SymbolSet::Wingdings)
    } else if n.contains("zapfdingbats") || n == "dingbats" {
        Some(SymbolSet::ZapfDingbats)
    } else if n == "symbol" || n == "symbolmt" {
        Some(SymbolSet::Symbol)
    } else {
        None
    }
}

/// What a code of a symbol font draws. Only codes we know; the dingbat
/// fonts draw a bullet for the others. Wingdings 2 ◆ / ✖ as seen in a Cree
/// feature sheet, ✓ ✗ ☑ ☒ = P O R T; Wingdings = Word's bullets and ticks;
/// ZapfDingbats = the check styles of PDF form fields; Symbol = its Greek
/// letters and maths signs.
fn symbol_char(set: SymbolSet, code: u32) -> Option<char> {
    let c = match (set, code) {
        (_, 0x20) => ' ',
        (SymbolSet::Wingdings2, 0xBF) => '◆',
        (SymbolSet::Wingdings2, 0xD2) => '✖',
        (SymbolSet::Wingdings2, 0x50) => '✓',
        (SymbolSet::Wingdings2, 0x4F) => '✗',
        (SymbolSet::Wingdings2, 0x52) => '☑',
        (SymbolSet::Wingdings2, 0x54) => '☒',
        (SymbolSet::Wingdings, 0x6C) => '●',
        (SymbolSet::Wingdings, 0x6E) => '■',
        (SymbolSet::Wingdings, 0x75) => '◆',
        (SymbolSet::Wingdings, 0x76) => '❖',
        (SymbolSet::Wingdings, 0xA7) => '▪',
        (SymbolSet::Wingdings, 0xD8) => '➢',
        (SymbolSet::Wingdings, 0xFB) => '✗',
        (SymbolSet::Wingdings, 0xFC) => '✓',
        (SymbolSet::Wingdings, 0xFD) => '☒',
        (SymbolSet::Wingdings, 0xFE) => '☑',
        (SymbolSet::ZapfDingbats, 0x34) => '✔',
        (SymbolSet::ZapfDingbats, 0x38) => '✘',
        (SymbolSet::ZapfDingbats, 0x48) => '★',
        (SymbolSet::ZapfDingbats, 0x6C) => '●',
        (SymbolSet::ZapfDingbats, 0x6E) => '■',
        (SymbolSet::ZapfDingbats, 0x75) => '◆',
        (SymbolSet::Symbol, c) => {
            const UPPER: &str = "ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ";
            const LOWER: &str = "αβχδεφγηιϕκλμνοπθρστυϖωξψζ";
            return match c {
                0x41..=0x5A => UPPER.chars().nth((c - 0x41) as usize),
                0x61..=0x7A => LOWER.chars().nth((c - 0x61) as usize),
                0xA3 => Some('≤'),
                0xA5 => Some('∞'),
                0xB0 => Some('°'),
                0xB1 => Some('±'),
                0xB3 => Some('≥'),
                0xB4 => Some('×'),
                0xB7 => Some('•'),
                0xB8 => Some('÷'),
                0xB9 => Some('≠'),
                0xBB => Some('≈'),
                // digits and punctuation are where ASCII has them
                _ => char::from_u32(c),
            };
        }
        _ => return None,
    };
    Some(c)
}

/// Text of a symbol font as drawn: each character's code (a Latin-1 byte,
/// or U+F0xx, the private-use form symbol fonts are mapped to) looked up.
/// A Symbol font with a real Unicode mapping is left as it is.
fn symbolise(set: SymbolSet, text: &str, raw_bytes: bool) -> String {
    text.chars()
        .map(|ch| {
            let u = ch as u32;
            let code = match u {
                0xF000..=0xF0FF => u - 0xF000,
                0..=0xFF => u,
                _ => return ch,
            };
            if set == SymbolSet::Symbol && !raw_bytes && u <= 0xFF {
                return ch;
            }
            symbol_char(set, code).unwrap_or(if set == SymbolSet::Symbol { ch } else { '•' })
        })
        .collect()
}

/// What the interpreter needs of a font.
#[derive(Clone)]
struct FontInfo {
    decoder: TextDecoder,
    metrics: Metrics,
    symbols: Option<SymbolSet>,
}

impl FontInfo {
    /// The text of a string as it reads on the page.
    fn text(&self, bytes: &[u8]) -> String {
        let s = self.decoder.decode(bytes);
        match self.symbols {
            Some(set) => symbolise(set, &s, matches!(self.decoder, TextDecoder::Latin1)),
            None => s,
        }
    }
}

/// Kind of an embedded font program.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Program {
    TrueType,
    /// Bare CFF (`FontFile3` `/Type1C` or `/CIDFontType0C`).
    Cff,
}

/// The embedded font program of a font descriptor, decompressed.
fn font_program(doc: &Document, descriptor: &Dictionary) -> Option<(Vec<u8>, Program)> {
    let stream = |key: &[u8]| -> Option<&Stream> {
        descriptor
            .get(key)
            .ok()
            .and_then(|o| deref(doc, o).as_stream().ok())
    };
    if let Some(s) = stream(b"FontFile2") {
        return Some((
            s.decompressed_content_with_limit(MAX_STREAM).ok()?,
            Program::TrueType,
        ));
    }
    let s = stream(b"FontFile3")?;
    let program = match s.dict.get(b"Subtype").ok().and_then(|o| name(doc, o)) {
        Some(b"OpenType") => Program::TrueType,
        _ => Program::Cff,
    };
    Some((s.decompressed_content_with_limit(MAX_STREAM).ok()?, program))
}

/// Text of each glyph of a font program: a CFF font's glyph names, a
/// TrueType / OpenType font's Unicode `cmap` (then its glyph names).
/// CID-keyed CFF fonts have no names: empty.
fn glyph_texts(data: &[u8], program: Program) -> HashMap<u16, String> {
    let mut out = HashMap::new();
    match program {
        Program::Cff => {
            let Some(t) = ttf_parser::cff::Table::parse(data) else {
                return out;
            };
            for g in 0..t.number_of_glyphs() {
                if let Some(s) = t
                    .glyph_name(ttf_parser::GlyphId(g))
                    .and_then(crate::glyph_names::glyph_unicode)
                {
                    out.insert(g, s);
                }
            }
        }
        Program::TrueType => {
            let Ok(face) = ttf_parser::Face::parse(data, 0) else {
                return out;
            };
            if let Some(cmap) = face.tables().cmap {
                for st in cmap.subtables {
                    if !st.is_unicode() {
                        continue;
                    }
                    st.codepoints(|cp| {
                        if let (Some(g), Some(c)) = (st.glyph_index(cp), char::from_u32(cp)) {
                            out.entry(g.0).or_insert_with(|| c.to_string());
                        }
                    });
                }
            }
            for g in 0..face.number_of_glyphs() {
                if out.contains_key(&g) {
                    continue;
                }
                if let Some(s) = face
                    .glyph_name(ttf_parser::GlyphId(g))
                    .and_then(crate::glyph_names::glyph_unicode)
                {
                    out.insert(g, s);
                }
            }
        }
    }
    out
}

/// Code → text of a composite font from its embedded program (for fonts
/// saved without a ToUnicode map, e.g. through macOS's PDF writer). Only
/// for the Identity encodings, where the code is the CID; the CID is the
/// glyph (or goes through `/CIDToGIDMap`).
fn cid_font_map(doc: &Document, font: &Dictionary) -> Option<HashMap<u32, String>> {
    let encoding = font.get(b"Encoding").ok().and_then(|o| name(doc, o));
    if !matches!(encoding, Some(b"Identity-H") | Some(b"Identity-V")) {
        return None;
    }
    let cid_font = descendant_font(doc, font)?;
    let descriptor = cid_font
        .get(b"FontDescriptor")
        .ok()
        .and_then(|o| dict(doc, o))?;
    let (data, program) = font_program(doc, descriptor)?;
    let texts = glyph_texts(&data, program);
    if texts.is_empty() {
        return None;
    }
    let cid_to_gid: Option<Vec<u16>> = cid_font
        .get(b"CIDToGIDMap")
        .ok()
        .and_then(|o| deref(doc, o).as_stream().ok())
        .and_then(|s| s.decompressed_content_with_limit(MAX_STREAM).ok())
        .map(|b| {
            b.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect()
        });
    let map = match cid_to_gid {
        Some(table) => table
            .iter()
            .enumerate()
            .filter_map(|(cid, gid)| texts.get(gid).map(|t| (cid as u32, t.clone())))
            .collect(),
        None => texts.into_iter().map(|(g, t)| (g as u32, t)).collect(),
    };
    Some(map)
}

/// Code → text of a simple font without a ToUnicode map: its base
/// encoding (WinAnsi unless MacRoman is named) with the `/Differences`
/// glyph names on top.
fn simple_font_map(doc: &Document, font: &Dictionary) -> HashMap<u32, String> {
    let encoding = font.get(b"Encoding").ok().map(|o| deref(doc, o));
    let (base, differences): (Option<&[u8]>, Option<&Vec<Object>>) = match encoding {
        Some(Object::Name(n)) => (Some(n.as_slice()), None),
        Some(Object::Dictionary(d)) => (
            d.get(b"BaseEncoding").ok().and_then(|o| name(doc, o)),
            d.get(b"Differences")
                .ok()
                .and_then(|o| deref(doc, o).as_array().ok()),
        ),
        _ => (None, None),
    };
    let base_char = |c: u8| -> Option<char> {
        if base == Some(b"MacRomanEncoding") {
            crate::glyph_names::mac_roman(c)
        } else {
            crate::glyph_names::win_ansi(c)
        }
    };
    let mut map: HashMap<u32, String> = (0x20u8..=0xFF)
        .filter_map(|c| base_char(c).map(|ch| (c as u32, ch.to_string())))
        .collect();
    if let Some(diffs) = differences {
        let mut code = 0u32;
        for o in diffs {
            match deref(doc, o) {
                Object::Integer(i) => code = (*i).clamp(0, 255) as u32,
                Object::Name(n) => {
                    if let Some(t) = std::str::from_utf8(n)
                        .ok()
                        .and_then(crate::glyph_names::glyph_unicode)
                    {
                        map.insert(code, t);
                    }
                    code += 1;
                }
                _ => {}
            }
        }
    }
    map
}

fn font_decoder(doc: &Document, font: &Dictionary) -> TextDecoder {
    let composite = font.get(b"Subtype").ok().and_then(|s| name(doc, s)) == Some(b"Type0");
    let to_unicode = font
        .get(b"ToUnicode")
        .ok()
        .and_then(|o| match deref(doc, o) {
            Object::Stream(s) => s.decompressed_content_with_limit(MAX_STREAM).ok(),
            _ => None,
        })
        .map(|b| parse_to_unicode(&String::from_utf8_lossy(&b)))
        .filter(|m| !m.is_empty());
    // the font's own characters: all codes without a ToUnicode map, the
    // codes it leaves out with one (symbol fonts keep their raw bytes:
    // `symbolise` reads them)
    let own = if composite {
        cid_font_map(doc, font)
    } else if symbol_set(doc, font).is_none() {
        Some(simple_font_map(doc, font))
    } else {
        None
    };
    let map = match (to_unicode, own) {
        (Some(mut m), Some(own)) => {
            for (k, v) in own {
                m.entry(k).or_insert(v);
            }
            Some(m)
        }
        (m, None) => m,
        (None, own) => own,
    };
    match (map, composite) {
        (Some(map), two_byte) => TextDecoder::Map { map, two_byte },
        (None, false) => TextDecoder::Latin1,
        (None, true) => TextDecoder::Unreadable,
    }
}

// ---------------------------------------------------------------------------
// Images
// ---------------------------------------------------------------------------

fn image_item(doc: &Document, s: &Stream, ctm: &Matrix, resources: &Dictionary) -> ImageItem {
    let (a, b, c, d, e, f) = (ctm.0[0], ctm.0[1], ctm.0[2], ctm.0[3], ctm.0[4], ctm.0[5]);
    let corners = [
        (e, f),
        (a + e, b + f),
        (c + e, d + f),
        (a + c + e, b + d + f),
    ];
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in corners {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let get_n = |k: &[u8]| s.dict.get(k).ok().and_then(|o| num(doc, o));
    let width = get_n(b"Width").unwrap_or(0.0).max(0.0) as u32;
    let height = get_n(b"Height").unwrap_or(0.0).max(0.0) as u32;
    // image space: unit square, row 0 at the top (v = 1). In output space
    // (y down) the image's top edge is where (0, 1) lands.
    let top = ctm.apply(0.0, 1.0);
    let bottom = ctm.apply(0.0, 0.0);
    let left = ctm.apply(0.0, 0.0);
    let right = ctm.apply(1.0, 0.0);
    ImageItem {
        x0,
        y0,
        x1,
        y1,
        width,
        height,
        data: image_data(doc, s, width, height, resources),
        mask: s
            .dict
            .get(b"SMask")
            .ok()
            .and_then(|o| deref(doc, o).as_stream().ok())
            .and_then(|m| mask_data(doc, m)),
        flip_x: right.0 < left.0,
        flip_y: top.1 > bottom.1,
        skewed: b.abs() > 1e-6 || c.abs() > 1e-6,
    }
}

fn filter_names(doc: &Document, s: &Stream) -> Vec<Vec<u8>> {
    match s.dict.get(b"Filter").ok().map(|o| deref(doc, o)) {
        Some(Object::Name(n)) => vec![n.clone()],
        Some(Object::Array(a)) => a
            .iter()
            .filter_map(|o| name(doc, o).map(|n| n.to_vec()))
            .collect(),
        _ => Vec::new(),
    }
}

fn image_data(doc: &Document, s: &Stream, w: u32, h: u32, resources: &Dictionary) -> ImageData {
    let filters = filter_names(doc, s);
    let last = filters.last().map(|f| f.as_slice());
    match last {
        Some(b"DCTDecode") | Some(b"DCT") => {
            // other filters before DCT (rare): undo them
            if filters.len() > 1 {
                return ImageData::Unsupported("JPEG behind another filter".into());
            }
            return ImageData::Jpeg(s.content.clone());
        }
        Some(b"JPXDecode") => return ImageData::Unsupported("JPEG 2000".into()),
        Some(b"CCITTFaxDecode") | Some(b"JBIG2Decode") => {
            return ImageData::Unsupported("black-and-white fax image".into())
        }
        _ => {}
    }
    let bpc = s
        .dict
        .get(b"BitsPerComponent")
        .ok()
        .and_then(|o| num(doc, o))
        .unwrap_or(8.0) as u32;
    if bpc != 8 {
        return ImageData::Unsupported(format!("{bpc} bits per component"));
    }
    let Ok(raw) = s.decompressed_content_with_limit(MAX_STREAM) else {
        return ImageData::Unsupported("undecodable image stream".into());
    };
    let n = (w as usize) * (h as usize);
    let cs = s.dict.get(b"ColorSpace").ok();
    // Indexed: [/Indexed base hival lookup]
    if let Some(Object::Array(a)) = cs.map(|o| deref(doc, o)) {
        if a.first().and_then(|o| name(doc, o)) == Some(b"Indexed") {
            let base = a
                .get(1)
                .map(|o| space_of(doc, resources, o))
                .unwrap_or(Space::Rgb);
            let comps = match base {
                Space::Gray => 1,
                Space::Cmyk => 4,
                _ => 3,
            };
            let lookup: Vec<u8> = match a.get(3).map(|o| deref(doc, o)) {
                Some(Object::String(b, _)) => b.clone(),
                Some(Object::Stream(ls)) => ls
                    .decompressed_content_with_limit(MAX_STREAM)
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            if raw.len() < n {
                return ImageData::Unsupported("short indexed image".into());
            }
            let mut rgb = Vec::with_capacity(n * 3);
            for &i in &raw[..n] {
                let o = i as usize * comps;
                let v: Vec<f64> = (0..comps)
                    .map(|k| *lookup.get(o + k).unwrap_or(&0) as f64 / 255.0)
                    .collect();
                rgb.extend_from_slice(&to_rgb(base, &v).unwrap_or([0, 0, 0]));
            }
            return ImageData::Rgb(rgb);
        }
    }
    let space = cs
        .map(|o| space_of(doc, resources, o))
        .unwrap_or(Space::Rgb);
    let comps = match space {
        Space::Gray => 1,
        Space::Cmyk => 4,
        Space::Rgb => 3,
        Space::Other => return ImageData::Unsupported("colour space".into()),
    };
    if raw.len() < n * comps {
        return ImageData::Unsupported("short image data".into());
    }
    let mut rgb = Vec::with_capacity(n * 3);
    for px in raw[..n * comps].chunks(comps) {
        match comps {
            1 => rgb.extend_from_slice(&[px[0], px[0], px[0]]),
            3 => rgb.extend_from_slice(px),
            _ => {
                let v: Vec<f64> = px.iter().map(|x| *x as f64 / 255.0).collect();
                rgb.extend_from_slice(&to_rgb(Space::Cmyk, &v).unwrap_or([0, 0, 0]));
            }
        }
    }
    ImageData::Rgb(rgb)
}

fn mask_data(doc: &Document, m: &Stream) -> Option<MaskData> {
    let filters = filter_names(doc, m);
    if filters.last().map(|f| f.as_slice()) == Some(b"DCTDecode") {
        return Some(MaskData::Jpeg(m.content.clone()));
    }
    let w = m.dict.get(b"Width").ok().and_then(|o| num(doc, o))? as u32;
    let h = m.dict.get(b"Height").ok().and_then(|o| num(doc, o))? as u32;
    let bpc = m
        .dict
        .get(b"BitsPerComponent")
        .ok()
        .and_then(|o| num(doc, o))
        .unwrap_or(8.0) as u32;
    if bpc != 8 {
        return None;
    }
    let data = m.decompressed_content_with_limit(MAX_STREAM).ok()?;
    (data.len() >= (w * h) as usize).then(|| MaskData::Gray {
        width: w,
        height: h,
        data: data[..(w * h) as usize].to_vec(),
    })
}

// ---------------------------------------------------------------------------
// Content streams
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct GState {
    ctm: Matrix,
    stroke: Option<[u8; 3]>,
    fill: Option<[u8; 3]>,
    stroke_space: Space,
    fill_space: Space,
    line_width: f64,
    /// A dash pattern is set (`d`, or `/D` of an ExtGState).
    dashed: bool,
    // text state
    font: Option<Vec<u8>>,
    font_size: f64,
    char_spacing: f64,
    word_spacing: f64,
    h_scale: f64,
    leading: f64,
    rise: f64,
}

impl GState {
    fn new(ctm: Matrix) -> Self {
        Self {
            ctm,
            stroke: Some([0, 0, 0]),
            fill: Some([0, 0, 0]),
            stroke_space: Space::Gray,
            fill_space: Space::Gray,
            line_width: 1.0,
            dashed: false,
            font: None,
            font_size: 12.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            h_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
        }
    }
}

struct Interpreter<'a> {
    doc: &'a Document,
    out: &'a mut PageItems,
    /// The fonts met, by font dictionary pointer.
    fonts: HashMap<usize, FontInfo>,
    items: usize,
}

impl Interpreter<'_> {
    fn font(&mut self, resources: &Dictionary, font: &[u8]) -> FontInfo {
        let Some(fd) = resources
            .get(b"Font")
            .ok()
            .and_then(|f| dict(self.doc, f))
            .and_then(|f| f.get(font).ok())
            .and_then(|f| dict(self.doc, f))
        else {
            return FontInfo {
                decoder: TextDecoder::Latin1,
                metrics: Metrics::Estimate,
                symbols: None,
            };
        };
        let key = fd as *const Dictionary as usize;
        if let Some(f) = self.fonts.get(&key) {
            return f.clone();
        }
        let f = FontInfo {
            decoder: font_decoder(self.doc, fd),
            metrics: font_metrics(self.doc, fd),
            symbols: symbol_set(self.doc, fd),
        };
        self.fonts.insert(key, f.clone());
        f
    }

    fn content(&mut self, bytes: &[u8], resources: &Dictionary, base: Matrix, depth: usize) {
        let Ok(content) = lopdf::content::Content::decode(bytes) else {
            self.out
                .notes
                .push("a content stream could not be read".into());
            return;
        };
        let doc = self.doc;
        let mut gs = GState::new(base);
        let mut stack: Vec<GState> = Vec::new();
        // current path in device space
        let mut subpaths: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut cur: Vec<(f64, f64)> = Vec::new();
        let mut last = (0.0, 0.0); // user space, for v / y operators
        let mut start = (0.0, 0.0);
        // text matrices
        let mut tm = Matrix::IDENTITY;
        let mut tlm = Matrix::IDENTITY;

        for op in &content.operations {
            if self.items > MAX_ITEMS {
                self.out
                    .notes
                    .push("page too complex: stopped reading".into());
                return;
            }
            let v = nums(doc, &op.operands);
            match op.operator.as_str() {
                "q" => stack.push(gs.clone()),
                "Q" => {
                    if let Some(g) = stack.pop() {
                        gs = g;
                    }
                }
                "cm" if v.len() == 6 => {
                    gs.ctm = Matrix([v[0], v[1], v[2], v[3], v[4], v[5]]).then(&gs.ctm)
                }
                "w" if !v.is_empty() => gs.line_width = v[0],
                "d" => gs.dashed = op.operands.first().is_some_and(|a| dash_array(doc, a)),
                "gs" => {
                    // an ExtGState: line width and dash pattern
                    if let Some(g) = op
                        .operands
                        .first()
                        .and_then(|n| name(doc, n))
                        .and_then(|n| {
                            resources
                                .get(b"ExtGState")
                                .ok()
                                .and_then(|e| dict(doc, e))
                                .and_then(|e| e.get(n).ok())
                                .and_then(|e| dict(doc, e))
                        })
                    {
                        if let Some(w) = g.get(b"LW").ok().and_then(|w| num(doc, w)) {
                            gs.line_width = w;
                        }
                        if let Ok(d) = g.get(b"D") {
                            gs.dashed = match deref(doc, d) {
                                Object::Array(a) => a.first().is_some_and(|a| dash_array(doc, a)),
                                _ => false,
                            };
                        }
                    }
                }
                // colours
                "G" if !v.is_empty() => {
                    gs.stroke_space = Space::Gray;
                    gs.stroke = to_rgb(Space::Gray, &v);
                }
                "g" if !v.is_empty() => {
                    gs.fill_space = Space::Gray;
                    gs.fill = to_rgb(Space::Gray, &v);
                }
                "RG" if v.len() >= 3 => {
                    gs.stroke_space = Space::Rgb;
                    gs.stroke = to_rgb(Space::Rgb, &v);
                }
                "rg" if v.len() >= 3 => {
                    gs.fill_space = Space::Rgb;
                    gs.fill = to_rgb(Space::Rgb, &v);
                }
                "K" if v.len() >= 4 => {
                    gs.stroke_space = Space::Cmyk;
                    gs.stroke = to_rgb(Space::Cmyk, &v);
                }
                "k" if v.len() >= 4 => {
                    gs.fill_space = Space::Cmyk;
                    gs.fill = to_rgb(Space::Cmyk, &v);
                }
                "CS" => {
                    if let Some(o) = op.operands.first() {
                        gs.stroke_space = space_of(doc, resources, o);
                    }
                }
                "cs" => {
                    if let Some(o) = op.operands.first() {
                        gs.fill_space = space_of(doc, resources, o);
                    }
                }
                "SC" | "SCN" => gs.stroke = to_rgb(gs.stroke_space, &v),
                "sc" | "scn" => gs.fill = to_rgb(gs.fill_space, &v),
                // paths
                "m" if v.len() >= 2 => {
                    if cur.len() > 1 {
                        subpaths.push(std::mem::take(&mut cur));
                    }
                    cur.clear();
                    last = (v[0], v[1]);
                    start = last;
                    cur.push(gs.ctm.apply(v[0], v[1]));
                }
                "l" if v.len() >= 2 => {
                    last = (v[0], v[1]);
                    cur.push(gs.ctm.apply(v[0], v[1]));
                }
                "c" | "v" | "y" => {
                    let (p0, p1, p2, p3) = match (op.operator.as_str(), v.len()) {
                        ("c", 6) => (last, (v[0], v[1]), (v[2], v[3]), (v[4], v[5])),
                        ("v", 4) => (last, last, (v[0], v[1]), (v[2], v[3])),
                        ("y", 4) => (last, (v[0], v[1]), (v[2], v[3]), (v[2], v[3])),
                        _ => continue,
                    };
                    for k in 1..=BEZIER_STEPS {
                        let t = k as f64 / BEZIER_STEPS as f64;
                        let u = 1.0 - t;
                        let x = u * u * u * p0.0
                            + 3.0 * u * u * t * p1.0
                            + 3.0 * u * t * t * p2.0
                            + t * t * t * p3.0;
                        let y = u * u * u * p0.1
                            + 3.0 * u * u * t * p1.1
                            + 3.0 * u * t * t * p2.1
                            + t * t * t * p3.1;
                        cur.push(gs.ctm.apply(x, y));
                    }
                    last = p3;
                }
                "h" => {
                    if let Some(first) = cur.first().copied() {
                        cur.push(first);
                    }
                    last = start;
                }
                "re" if v.len() >= 4 => {
                    if cur.len() > 1 {
                        subpaths.push(std::mem::take(&mut cur));
                    }
                    let (x, y, w, h) = (v[0], v[1], v[2], v[3]);
                    subpaths.push(vec![
                        gs.ctm.apply(x, y),
                        gs.ctm.apply(x + w, y),
                        gs.ctm.apply(x + w, y + h),
                        gs.ctm.apply(x, y + h),
                        gs.ctm.apply(x, y),
                    ]);
                    cur.clear();
                    last = (x, y);
                    start = last;
                }
                "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => {
                    if cur.len() > 1 {
                        subpaths.push(std::mem::take(&mut cur));
                    }
                    cur.clear();
                    let op_s = op.operator.as_str();
                    let stroke = matches!(op_s, "S" | "s" | "B" | "B*" | "b" | "b*");
                    let fill = matches!(op_s, "f" | "F" | "f*" | "B" | "B*" | "b" | "b*");
                    if (stroke || fill) && !subpaths.is_empty() {
                        self.items += subpaths.iter().map(Vec::len).sum::<usize>();
                        self.out.order.push(Painted::Path(self.out.paths.len()));
                        self.out.paths.push(PathItem {
                            subpaths: std::mem::take(&mut subpaths),
                            stroke: if stroke { gs.stroke } else { None },
                            fill: if fill { gs.fill } else { None },
                            width: gs.line_width * gs.ctm.scale(),
                            dashed: stroke && gs.dashed,
                            even_odd: matches!(op_s, "f*" | "B*" | "b*"),
                        });
                    }
                    subpaths.clear();
                }
                // text
                "BT" => {
                    tm = Matrix::IDENTITY;
                    tlm = Matrix::IDENTITY;
                }
                "Tf" if op.operands.len() >= 2 => {
                    gs.font = name(doc, &op.operands[0]).map(|n| n.to_vec());
                    gs.font_size = num(doc, &op.operands[1]).unwrap_or(12.0);
                }
                "Tc" if !v.is_empty() => gs.char_spacing = v[0],
                "Tw" if !v.is_empty() => gs.word_spacing = v[0],
                "Tz" if !v.is_empty() => gs.h_scale = v[0] / 100.0,
                "TL" if !v.is_empty() => gs.leading = v[0],
                "Ts" if !v.is_empty() => gs.rise = v[0],
                "Td" if v.len() >= 2 => {
                    tlm = Matrix([1.0, 0.0, 0.0, 1.0, v[0], v[1]]).then(&tlm);
                    tm = tlm;
                }
                "TD" if v.len() >= 2 => {
                    gs.leading = -v[1];
                    tlm = Matrix([1.0, 0.0, 0.0, 1.0, v[0], v[1]]).then(&tlm);
                    tm = tlm;
                }
                "Tm" if v.len() == 6 => {
                    tlm = Matrix([v[0], v[1], v[2], v[3], v[4], v[5]]);
                    tm = tlm;
                }
                "T*" => {
                    tlm = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, -gs.leading]).then(&tlm);
                    tm = tlm;
                }
                "Tj" | "'" | "\"" | "TJ" => {
                    if op.operator == "'" || op.operator == "\"" {
                        if op.operator == "\"" && v.len() >= 2 {
                            gs.word_spacing = v[0];
                            gs.char_spacing = v[1];
                        }
                        tlm = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, -gs.leading]).then(&tlm);
                        tm = tlm;
                    }
                    let font = gs.font.clone().unwrap_or_default();
                    let font = self.font(resources, &font);
                    let step = font.decoder.code_bytes();
                    // pieces: strings and kerning numbers (TJ)
                    let pieces: Vec<&Object> = match op.operator.as_str() {
                        "TJ" => op
                            .operands
                            .first()
                            .and_then(|o| deref(doc, o).as_array().ok())
                            .map(|a| a.iter().collect())
                            .unwrap_or_default(),
                        _ => op.operands.last().into_iter().collect(),
                    };
                    let trm = tm.then(&gs.ctm);
                    let origin = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, gs.rise])
                        .then(&trm)
                        .apply(0.0, 0.0);
                    let mut text = String::new();
                    let mut advance = 0.0; // text space units
                    for p in pieces {
                        match deref(doc, p) {
                            Object::String(b, _) => {
                                // each glyph: its width, the character spacing,
                                // and the word spacing for a one-byte space
                                for c in b.chunks(step) {
                                    let code = c.iter().fold(0u32, |a, x| (a << 8) | *x as u32);
                                    let w = font.metrics.width(code) / 1000.0 * gs.font_size;
                                    let word = if step == 1 && code == 32 {
                                        gs.word_spacing
                                    } else {
                                        0.0
                                    };
                                    advance += (w + gs.char_spacing + word) * gs.h_scale;
                                }
                                text.push_str(&font.text(b));
                            }
                            other => {
                                if let Some(k) = num(doc, other) {
                                    advance -= k / 1000.0 * gs.font_size * gs.h_scale;
                                    // a wide gap inside TJ is a space
                                    if k < -250.0 && !text.ends_with(' ') {
                                        text.push(' ');
                                    }
                                }
                            }
                        }
                    }
                    let end = Matrix([1.0, 0.0, 0.0, 1.0, advance, gs.rise])
                        .then(&trm)
                        .apply(0.0, 0.0);
                    let size = gs.font_size * trm.scale();
                    if !text.trim().is_empty() && size > 0.0 {
                        self.items += 1;
                        // the baseline's direction on the page (y down)
                        let (dx, dy) = (end.0 - origin.0, end.1 - origin.1);
                        let turn = if dy.abs() > 2.0 * dx.abs() && dy.abs() > 0.0 {
                            if dy < 0.0 {
                                90
                            } else {
                                -90
                            }
                        } else {
                            0
                        };
                        let (x, width) = if turn == 0 {
                            (origin.0.min(end.0), dx.abs())
                        } else {
                            (origin.0, dx.hypot(dy))
                        };
                        self.out.texts.push(TextRun {
                            text: text.trim().to_string(),
                            x,
                            y: origin.1,
                            size,
                            width,
                            turn,
                        });
                    }
                    tm = Matrix([1.0, 0.0, 0.0, 1.0, advance, 0.0]).then(&tm);
                }
                // XObjects
                "Do" => {
                    let Some(n) = op.operands.first().and_then(|o| name(doc, o)) else {
                        continue;
                    };
                    let Some(xo) = resources
                        .get(b"XObject")
                        .ok()
                        .and_then(|x| dict(doc, x))
                        .and_then(|x| x.get(n).ok())
                        .and_then(|o| deref(doc, o).as_stream().ok())
                    else {
                        continue;
                    };
                    match xo.dict.get(b"Subtype").ok().and_then(|s| name(doc, s)) {
                        Some(b"Image") => {
                            self.items += 1;
                            self.out.order.push(Painted::Image(self.out.images.len()));
                            let item = image_item(doc, xo, &gs.ctm, resources);
                            if let ImageData::Unsupported(why) = &item.data {
                                self.out.notes.push(format!("image skipped: {why}"));
                            }
                            self.out.images.push(item);
                        }
                        Some(b"Form") if depth < MAX_FORM_DEPTH => {
                            let m = xo
                                .dict
                                .get(b"Matrix")
                                .ok()
                                .and_then(|o| deref(doc, o).as_array().ok())
                                .map(|a| nums(doc, a))
                                .filter(|a| a.len() == 6)
                                .map(|a| Matrix([a[0], a[1], a[2], a[3], a[4], a[5]]))
                                .unwrap_or(Matrix::IDENTITY);
                            let res = xo
                                .dict
                                .get(b"Resources")
                                .ok()
                                .and_then(|r| dict(doc, r))
                                .cloned()
                                .unwrap_or_else(|| resources.clone());
                            if let Ok(bytes) = xo.decompressed_content_with_limit(MAX_STREAM) {
                                self.content(&bytes, &res, m.then(&gs.ctm), depth + 1);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

/// Runs on one baseline with a small gap are one word ("3" "8" "0" drawn
/// one by one become "380"); a gap of a space's width (from a tenth of the
/// size) between words drawn separately becomes a space.
fn merge_runs(mut runs: Vec<TextRun>) -> Vec<TextRun> {
    runs.sort_by(|a, b| {
        (a.y / (a.size.max(1.0) * 0.5))
            .round()
            .total_cmp(&(b.y / (b.size.max(1.0) * 0.5)).round())
            .then(a.x.total_cmp(&b.x))
    });
    let mut out: Vec<TextRun> = Vec::with_capacity(runs.len());
    for r in runs {
        if let Some(prev) = out.last_mut().filter(|p| p.turn == 0 && r.turn == 0) {
            let same_line = (prev.y - r.y).abs() < 0.2 * prev.size.max(r.size)
                && (prev.size - r.size).abs() < 0.3 * prev.size.max(r.size);
            let gap = r.x - (prev.x + prev.width);
            if same_line && gap > -0.5 * r.size && gap < 0.25 * r.size {
                if gap > 0.1 * r.size && !prev.text.ends_with(' ') {
                    prev.text.push(' ');
                }
                prev.text.push_str(&r.text);
                prev.width = (r.x + r.width) - prev.x;
                continue;
            }
        }
        out.push(r);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_unicode_bfchar_and_bfrange() {
        let cmap = "1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
            3 beginbfchar <0013> <0030> <0014> <0031> <0003> <0020> endbfchar\n\
            2 beginbfrange <0015> <001C> <0032> <0050> <0051> [<0025> <006E>] endbfrange";
        let m = parse_to_unicode(cmap);
        assert_eq!(m.get(&0x13).map(String::as_str), Some("0"));
        assert_eq!(m.get(&0x14).map(String::as_str), Some("1"));
        assert_eq!(m.get(&0x1c).map(String::as_str), Some("9"));
        assert_eq!(m.get(&0x50).map(String::as_str), Some("%"));
        assert_eq!(m.get(&0x51).map(String::as_str), Some("n"));
        let d = TextDecoder::Map {
            map: m,
            two_byte: true,
        };
        // 0x15 → "2", so "3" = 0x16 and "8" = 0x1B
        assert_eq!(d.decode(&[0, 0x16, 0, 0x1b, 0, 0x13]), "380");
    }

    #[test]
    fn matrices_compose_like_pdf() {
        let scale = Matrix([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
        let shift = Matrix([1.0, 0.0, 0.0, 1.0, 10.0, 5.0]);
        // scale first, then shift
        assert_eq!(scale.then(&shift).apply(1.0, 1.0), (12.0, 7.0));
        assert_eq!(shift.then(&scale).apply(1.0, 1.0), (22.0, 12.0));
    }

    #[test]
    fn runs_on_one_baseline_merge() {
        let r = |t: &str, x: f64| TextRun {
            text: t.into(),
            x,
            y: 100.0,
            size: 10.0,
            width: 5.5,
            turn: 0,
        };
        let m = merge_runs(vec![
            r("0", 111.0),
            r("3", 100.0),
            r("8", 105.5),
            r("450", 160.0),
        ]);
        assert_eq!(
            m.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
            ["380", "450"]
        );
    }

    /// Codes of symbol fonts read as what they draw: Wingdings 2 marks of a
    /// Cree feature sheet (ToUnicode gives U+00BF and U+F0D2), Symbol's
    /// Greek when its bytes are raw, a bullet for unknown dingbats.
    #[test]
    fn symbol_fonts_read_as_their_glyphs() {
        assert_eq!(
            symbolise(SymbolSet::Wingdings2, "\u{bf}\u{f0d2}", false),
            "◆✖"
        );
        assert_eq!(symbolise(SymbolSet::Wingdings, "\u{fc} l", true), "✓ ●");
        assert_eq!(symbolise(SymbolSet::ZapfDingbats, "4", true), "✔");
        assert_eq!(symbolise(SymbolSet::OtherDingbats, "A", true), "•");
        // Symbol: raw bytes are Greek, digits stay; a real mapping is kept
        assert_eq!(symbolise(SymbolSet::Symbol, "g (\u{b0})", true), "γ (°)");
        assert_eq!(symbolise(SymbolSet::Symbol, "I = 12", true), "Ι = 12");
        assert_eq!(symbolise(SymbolSet::Symbol, "γ a", false), "γ a");
    }

    /// Advances from the font: Helvetica's AFM widths for the standard font,
    /// `/Widths` from `/FirstChar`, a CIDFont's `/W` in both forms.
    #[test]
    fn glyph_widths() {
        assert_eq!(Metrics::Helvetica.width(b'0' as u32), 556.0);
        assert_eq!(Metrics::Helvetica.width(b'i' as u32), 222.0);
        assert_eq!(Metrics::Helvetica.width(b'W' as u32), 944.0);
        assert_eq!(Metrics::Helvetica.width(b'~' as u32), 584.0);
        let simple = Metrics::Simple {
            first: 48,
            widths: vec![500.0, 400.0],
            missing: 250.0,
        };
        assert_eq!(simple.width(49), 400.0);
        assert_eq!(simple.width(47), 250.0);
        assert_eq!(simple.width(60), 250.0);
        let doc = Document::with_version("1.5");
        let w = vec![
            Object::Integer(3),
            Object::Array(vec![Object::Integer(600), Object::Real(700.5)]),
            Object::Integer(10),
            Object::Integer(12),
            Object::Integer(250),
        ];
        let m = cid_widths(&doc, &w);
        assert_eq!(m.get(&3), Some(&600.0));
        assert_eq!(m.get(&4), Some(&700.5));
        assert_eq!(m.get(&11), Some(&250.0));
        assert_eq!(m.len(), 5);
    }
}
