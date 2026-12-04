//! Luminaire data from a datasheet's text: flux, power, CCT, CRI, beam
//! angle, dimensions, IP / IK, protection class, voltage, lifetime, UGR,
//! lamp base, article number, product name and manufacturer.
//!
//! Deterministic: the units decide what a number is ("1200 lm", "10 W",
//! "3000 K", "IP65", "Ra > 80"), the words next to it decide what units
//! alone cannot (length or width, beam or tilt angle, net or gross weight).
//! Labels are known in the app's languages. Every value keeps the text it
//! was read from, its page and its box, so the user confirms it where it
//! stands; several candidates for one field are all kept (a flux at 350 mA
//! and at 1 A), with the row and column they belong to.

use crate::chart::Rect;
use crate::pdf::{PdfFile, TextRun};

/// What a value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    ProductName,
    Manufacturer,
    ArticleNumber,
    /// lm
    LuminousFlux,
    /// W
    Power,
    /// lm/W
    Efficacy,
    /// K
    Cct,
    /// Ra
    Cri,
    /// CIE 13.3 special colour rendering index R1 … R15
    SpecialCri(u8),
    /// TM-30 fidelity
    Rf,
    /// TM-30 gamut
    Rg,
    /// CIE 1931 x
    ChromaticityX,
    /// CIE 1931 y
    ChromaticityY,
    Duv,
    /// nm
    PeakWavelength,
    /// nm
    DominantWavelength,
    /// nm, the spectrum's full width at half maximum
    Fwhm,
    /// scotopic / photopic ratio
    SpRatio,
    /// W, optical (radiant) power
    RadiantFlux,
    /// degrees
    BeamAngle,
    /// mm
    Length,
    /// mm
    Width,
    /// mm
    Height,
    /// mm
    Diameter,
    /// kg
    Weight,
    IpCode,
    IkCode,
    ProtectionClass,
    /// text, e.g. "220-240 V"
    Voltage,
    /// A
    Current,
    PowerFactor,
    /// h
    Lifetime,
    Ugr,
    LampBase,
    LampCount,
}

impl Field {
    /// Unit of a number of this field ("" for text).
    pub fn unit(self) -> &'static str {
        match self {
            Self::LuminousFlux => "lm",
            Self::Power => "W",
            Self::Efficacy => "lm/W",
            Self::Cct => "K",
            Self::BeamAngle => "°",
            Self::Length | Self::Width | Self::Height | Self::Diameter => "mm",
            Self::Weight => "kg",
            Self::Lifetime => "h",
            Self::PeakWavelength | Self::DominantWavelength | Self::Fwhm => "nm",
            Self::Current => "A",
            Self::RadiantFlux => "W",
            _ => "",
        }
    }

    /// Stable id (UI keys, tests).
    pub fn key(self) -> &'static str {
        match self {
            Self::ProductName => "name",
            Self::Manufacturer => "manufacturer",
            Self::ArticleNumber => "article",
            Self::LuminousFlux => "flux",
            Self::Power => "power",
            Self::Efficacy => "efficacy",
            Self::Cct => "cct",
            Self::Cri => "cri",
            Self::SpecialCri(k) => R_KEYS
                .get((k as usize).wrapping_sub(1))
                .copied()
                .unwrap_or("ri"),
            Self::Rf => "rf",
            Self::Rg => "rg",
            Self::ChromaticityX => "x",
            Self::ChromaticityY => "y",
            Self::Duv => "duv",
            Self::PeakWavelength => "peak",
            Self::DominantWavelength => "dominant",
            Self::Fwhm => "fwhm",
            Self::SpRatio => "sp",
            Self::RadiantFlux => "radiant",
            Self::Current => "current",
            Self::PowerFactor => "pf",
            Self::BeamAngle => "beam",
            Self::Length => "length",
            Self::Width => "width",
            Self::Height => "height",
            Self::Diameter => "diameter",
            Self::Weight => "weight",
            Self::IpCode => "ip",
            Self::IkCode => "ik",
            Self::ProtectionClass => "class",
            Self::Voltage => "voltage",
            Self::Lifetime => "lifetime",
            Self::Ugr => "ugr",
            Self::LampBase => "base",
            Self::LampCount => "lamps",
        }
    }
}

const R_KEYS: [&str; 15] = [
    "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];

/// A value as read.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Range(f64, f64),
    Text(String),
}

impl Value {
    /// One number for a field that needs one (a range gives its upper end:
    /// "2700–6500 K" is tunable, "220–240 V" a supply range).
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(v) => Some(*v),
            Self::Range(_, hi) => Some(*hi),
            Self::Text(_) => None,
        }
    }

    /// For display: "1200", "2700–6500", "IP65".
    pub fn text(&self) -> String {
        let n = |v: f64| {
            if (v - v.round()).abs() < 1e-9 {
                format!("{}", v.round() as i64)
            } else {
                format!("{v}")
            }
        };
        match self {
            Self::Number(v) => n(*v),
            Self::Range(a, b) => format!("{}–{}", n(*a), n(*b)),
            Self::Text(t) => t.clone(),
        }
    }
}

/// One value found on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub field: Field,
    pub value: Value,
    /// The text of the cell it stands in.
    pub source: String,
    /// What it belongs to: the label left of it, the row's first cell and
    /// the column header above ("White · Max Flux @ 1A").
    pub context: String,
    /// 0-based page.
    pub page: usize,
    /// Its cell on the page (points, y down).
    pub rect: Rect,
    /// A label named the field (not only the unit).
    pub labelled: bool,
}

/// Text read together: runs on one baseline with word-sized gaps.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub rect: Rect,
    pub size: f64,
    /// The runs it was made of (x from, x to, text): neighbouring column
    /// headers set close together end up in one cell.
    pub spans: Vec<(f64, f64, String)>,
}

/// The page's text as lines of cells, top to bottom, left to right: runs
/// on one baseline (within a third of their size) form a line; a gap wider
/// than about one size starts a new cell (a table column).
pub fn cells(texts: &[TextRun]) -> Vec<Vec<Cell>> {
    let mut runs: Vec<&TextRun> = texts.iter().filter(|t| !t.text.trim().is_empty()).collect();
    runs.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut lines: Vec<Vec<&TextRun>> = Vec::new();
    for r in runs {
        match lines.last_mut() {
            Some(l) if (l[0].y - r.y).abs() < 0.35 * l[0].size.max(r.size) => l.push(r),
            _ => lines.push(vec![r]),
        }
    }
    lines
        .into_iter()
        .map(|mut l| {
            l.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut out: Vec<Cell> = Vec::new();
            let mut end = f64::MIN;
            for r in l {
                let gap = r.x - end;
                let size = r.size.max(1.0);
                let rect = Rect::new(
                    (r.x, r.y - 0.8 * size),
                    (r.x + r.width.max(0.3 * size), r.y + 0.25 * size),
                );
                match out.last_mut() {
                    Some(c) if gap < 0.9 * size => {
                        if gap > 0.1 * size && !c.text.ends_with(' ') {
                            c.text.push(' ');
                        }
                        c.text.push_str(r.text.trim());
                        c.rect = Rect::new(
                            (c.rect.x0.min(rect.x0), c.rect.y0.min(rect.y0)),
                            (c.rect.x1.max(rect.x1), c.rect.y1.max(rect.y1)),
                        );
                        c.size = c.size.max(size);
                        c.spans.push((rect.x0, rect.x1, r.text.trim().to_string()));
                    }
                    _ => out.push(Cell {
                        text: r.text.trim().to_string(),
                        rect,
                        size,
                        spans: vec![(rect.x0, rect.x1, r.text.trim().to_string())],
                    }),
                }
                end = rect.x1;
            }
            out
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tokens
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    /// value, digits as written (for the thousands rule)
    Num(f64, String),
    Word(String),
    Sym(char),
}

/// Numbers ("1.200", "3,75", "220"), words (letters; "3000K" splits into
/// 3000 and K) and single symbols.
fn tokens(s: &str) -> Vec<Tok> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || ((chars[i] == '.' || chars[i] == ',')
                        && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())))
            {
                i += 1;
            }
            let raw: String = chars[start..i].iter().collect();
            if let Some(v) = parse_number(&raw, false) {
                out.push(Tok::Num(v, raw));
            }
            continue;
        }
        if c.is_alphabetic() {
            // a word ends where Latin meets another script ("500 lm光效":
            // units stand next to Chinese labels without a space)
            let start = i;
            let latin = c.is_ascii_alphabetic();
            while i < chars.len()
                && chars[i].is_alphabetic()
                && chars[i].is_ascii_alphabetic() == latin
            {
                i += 1;
            }
            out.push(Tok::Word(chars[start..i].iter().collect()));
            continue;
        }
        if !c.is_whitespace() {
            out.push(Tok::Sym(c));
        }
        i += 1;
    }
    out
}

/// "1200", "3,75" (decimal comma), "1.234,5", "1,234.5"; with
/// `thousands`, a single separator followed by exactly three digits groups
/// thousands ("1.200 lm" in German).
fn parse_number(raw: &str, thousands: bool) -> Option<f64> {
    let (dots, commas) = (raw.matches('.').count(), raw.matches(',').count());
    let s = match (dots, commas) {
        (0, 0) => raw.to_string(),
        (_, 0) | (0, _) => {
            let sep = if dots > 0 { '.' } else { ',' };
            let parts: Vec<&str> = raw.split(sep).collect();
            let grouped = parts.len() > 2
                || (thousands
                    && parts.len() == 2
                    && parts[1].len() == 3
                    && parts[0] != "0"
                    && !parts[0].is_empty());
            if grouped {
                parts.concat()
            } else {
                raw.replace(',', ".")
            }
        }
        _ => {
            // both: the later one is the decimal separator
            let last_dot = raw.rfind('.').unwrap_or(0);
            let last_comma = raw.rfind(',').unwrap_or(0);
            if last_dot > last_comma {
                raw.replace(',', "")
            } else {
                raw.replace('.', "").replace(',', ".")
            }
        }
    };
    s.parse().ok()
}

// ---------------------------------------------------------------------------
// Labels (lower case, substring match)
// ---------------------------------------------------------------------------

const LENGTH: &[&str] = &[
    "länge",
    "length",
    "longueur",
    "lunghezza",
    "longitud",
    "comprimento",
    "длина",
    "长度",
];
const WIDTH: &[&str] = &[
    "breite",
    "width",
    "largeur",
    "larghezza",
    "anchura",
    "ancho",
    "largura",
    "ширина",
    "宽度",
];
const HEIGHT: &[&str] = &[
    "höhe",
    "height",
    "hauteur",
    "altezza",
    "altura",
    "высота",
    "高度",
];
const DIAMETER: &[&str] = &[
    "durchmesser",
    "diameter",
    "diamètre",
    "diametro",
    "diámetro",
    "diâmetro",
    "диаметр",
    "直径",
    "ø",
    "⌀",
];
/// Sizes that are not the luminaire's own (cut-out, installation, cable,
/// packaging).
const NOT_BODY: &[&str] = &[
    "einbau",
    "ausschnitt",
    "deckenausschnitt",
    "cut-out",
    "cutout",
    "cut out",
    "recess",
    "installation",
    "mounting",
    "montage",
    "kabel",
    "cable",
    "verpackung",
    "packaging",
    "karton",
    "découpe",
    "encastrement",
    "foro",
    "incasso",
    "corte",
    "empotr",
    "вырез",
    "开孔",
];
const BEAM: &[&str] = &[
    "abstrahlwinkel",
    "ausstrahlwinkel",
    "beam",
    "angle",
    "winkel",
    "faisceau",
    "angolo",
    "ángulo",
    "ângulo",
    "угол",
    "光束角",
    "发光角",
];
const NOT_BEAM: &[&str] = &[
    "dreh",
    "schwenk",
    "neig",
    "kipp",
    "rotation",
    "rotat",
    "tilt",
    "swivel",
    "inclin",
    "orient",
    "rotaz",
    "giro",
    "поворот",
    "наклон",
    "旋转",
    "倾斜",
];
const WEIGHT_NET: &[&str] = &["netto", "net", "netto", "neto", "нетто", "净重"];
const WEIGHT_LABELS: &[&str] = &[
    "gewicht",
    "weight",
    "poids",
    "peso",
    "вес",
    "масса",
    "重量",
    "净重",
    "毛重",
];
const WEIGHT_GROSS: &[&str] = &[
    "brutto",
    "gross",
    "brut",
    "lordo",
    "bruto",
    "брутто",
    "毛重",
];
const LIFETIME: &[&str] = &[
    "lebensdauer",
    "lifetime",
    "life time",
    "life",
    "durée de vie",
    "durata",
    "vida útil",
    "vida",
    "срок службы",
    "寿命",
    "l70",
    "l80",
    "l90",
];
const CLASS: &[&str] = &[
    "schutzklasse",
    "protection class",
    "safety class",
    "class",
    "classe",
    "clase",
    "classe de protection",
    "класс защиты",
    "防触电",
    "绝缘等级",
];
const ARTICLE: &[&str] = &[
    "art.nr",
    "art.-nr",
    "art. nr",
    "artikelnummer",
    "artikel-nr",
    "article no",
    "article number",
    "art. no",
    "item no",
    "item number",
    "order code",
    "order no",
    "ordering code",
    "bestellnummer",
    "best.-nr",
    "référence",
    "ref.",
    "codice",
    "código",
    "артикул",
    "型号",
    "订货号",
    "product code",
    "produktnummer",
];
const COMPANY: &[&str] = &[
    "gmbh", "ag", "ltd", "inc", "s.p.a", "spa", "s.a.", "s.r.l", "srl", "b.v.", "llc", "corp",
    "co.", "kg", "s.l.", "limited", "a/s", "oy", "ab",
];
const LAMP_BASES: &[&str] = &[
    "GU10", "GU5.3", "GU4", "GX53", "GX5.3", "GU24", "E27", "E14", "E40", "E26", "E12", "B22",
    "B15", "G9", "G4", "G13", "G5", "2G11", "2G7", "R7s", "GZ10", "GY6.35", "G53", "GX10",
];

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

/// Like `has`, but a short Latin label (three letters or fewer: "ra",
/// "cri", "pf") must stand as a word of its own: "ambient temperature"
/// holds "ra", it names no colour rendering.
fn has_label(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        if w.chars().count() > 3 || !w.chars().all(|c| c.is_ascii_alphabetic()) {
            return text.contains(w);
        }
        text.split(|c: char| !c.is_alphanumeric()).any(|t| t == *w)
    })
}

/// Single-letter labels of a dimension list: "L 170", "B 90", "H 37".
fn letter_dimension(label: &str) -> Option<Field> {
    let last = label.split_whitespace().last()?;
    match last.trim_end_matches([':', '.']) {
        "l" => Some(Field::Length),
        "b" | "w" => Some(Field::Width),
        "h" => Some(Field::Height),
        "d" | "ø" | "⌀" => Some(Field::Diameter),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Reading a cell
// ---------------------------------------------------------------------------

/// Values of one cell. `label` = what stands left of it (and the column
/// header), lower case.
fn read_cell(text: &str, label: &str) -> Vec<(Field, Value, bool)> {
    let mut out = Vec::new();
    let toks = tokens(text);
    let lower_text = text.to_lowercase();
    let context = format!("{label} {lower_text}");
    let word = |i: usize| -> Option<String> {
        match toks.get(i) {
            Some(Tok::Word(w)) => Some(w.to_lowercase()),
            _ => None,
        }
    };
    let sym = |i: usize| -> Option<char> {
        match toks.get(i) {
            Some(Tok::Sym(c)) => Some(*c),
            _ => None,
        }
    };

    // lamp bases first (their digits are not quantities), with the count
    // in front ("2 x GU10")
    let mut base_taken = vec![false; toks.len()];
    for (i, t) in toks.iter().enumerate() {
        let Tok::Word(w) = t else { continue };
        let Some(Tok::Num(_, raw)) = toks.get(i + 1) else {
            continue;
        };
        let mut name = format!("{w}{raw}");
        // GY6.35 / GX5.3 / R7s
        if let Some(Tok::Word(s)) = toks.get(i + 2) {
            if s == "s" {
                name.push('s');
            }
        }
        if let Some(b) = LAMP_BASES.iter().find(|b| b.eq_ignore_ascii_case(&name)) {
            out.push((Field::LampBase, Value::Text(b.to_string()), false));
            base_taken[i] = true;
            base_taken[i + 1] = true;
            if i >= 2 {
                if let (Some(Tok::Num(n, _)), Some(x)) = (toks.get(i - 2), word(i - 1)) {
                    if x == "x" && *n >= 1.0 && *n <= 50.0 {
                        out.push((Field::LampCount, Value::Number(*n), false));
                        base_taken[i - 2] = true;
                    }
                }
            }
        }
    }

    let mut i = 0;
    while i < toks.len() {
        if base_taken[i] {
            i += 1;
            continue;
        }
        match &toks[i] {
            Tok::Word(w) => {
                let lw = w.to_lowercase();
                // IP65, IK08, Ra 80, CRI > 90, UGR < 19
                let next_num = |from: usize| -> Option<(f64, String, usize)> {
                    let mut j = from;
                    while matches!(
                        toks.get(j),
                        Some(Tok::Sym('>' | '≥' | '<' | '≤' | '=' | ':' | '~'))
                    ) {
                        j += 1;
                    }
                    match toks.get(j) {
                        Some(Tok::Num(v, raw)) => Some((*v, raw.clone(), j)),
                        _ => None,
                    }
                };
                // R1 … R15 = value ("R1 98.2" without the sign in a row
                // of them)
                if w == "R" {
                    if let (Some(Tok::Num(k, kraw)), Some((v, _, j))) =
                        (toks.get(i + 1), next_num(i + 2))
                    {
                        let in_a_row = special_cri_row(&toks);
                        if !kraw.contains(['.', ','])
                            && (1.0..=15.0).contains(k)
                            && (0.0..=100.0).contains(&v)
                            && (j > i + 2 || in_a_row)
                        {
                            out.push((Field::SpecialCri(*k as u8), Value::Number(v), true));
                            i = j + 1;
                            continue;
                        }
                    }
                }
                // "R=97 Rg=100": an R right before Rg is Rf with its
                // subscript lost or misread ("RE=97 Rg=100"; never Ra)
                let r_and_one = {
                    let mut c = w.chars();
                    c.next() == Some('R')
                        && c.next()
                            .is_none_or(|s| s.is_ascii_alphabetic() && !"aAgG".contains(s))
                        && c.next().is_none()
                };
                if r_and_one && matches!(sym(i + 1), Some('=' | ':')) {
                    if let Some((v, _, j)) = next_num(i + 1) {
                        if matches!(word(j + 1).as_deref(), Some("rg"))
                            && (0.0..=100.0).contains(&v)
                        {
                            out.push((Field::Rf, Value::Number(v), true));
                            i = j + 1;
                            continue;
                        }
                    }
                }
                // "…/P: 1.82": S/P with the S read as a digit
                if lw == "p"
                    && i > 0
                    && sym(i - 1) == Some('/')
                    && matches!(sym(i + 1), Some(':' | '=' | '：'))
                {
                    if let Some((v, _, j)) = next_num(i + 1) {
                        if (0.3..=5.0).contains(&v)
                            && !out.iter().any(|(f, ..)| *f == Field::SpRatio)
                        {
                            out.push((Field::SpRatio, Value::Number(v), true));
                            i = j + 1;
                            continue;
                        }
                    }
                }
                match lw.as_str() {
                    "rf" | "rg" => {
                        if let Some((v, _, j)) = next_num(i + 1) {
                            if (0.0..=150.0).contains(&v) {
                                let f = if lw == "rf" { Field::Rf } else { Field::Rg };
                                out.push((f, Value::Number(v), true));
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    "duv" => {
                        let mut j = i + 1;
                        while matches!(toks.get(j), Some(Tok::Sym('=' | ':' | '：'))) {
                            j += 1;
                        }
                        let neg = matches!(toks.get(j), Some(Tok::Sym('-' | '−')));
                        if neg {
                            j += 1;
                        }
                        if let Some(Tok::Num(v, _)) = toks.get(j) {
                            if *v < 0.1 {
                                out.push((
                                    Field::Duv,
                                    Value::Number(if neg { -v } else { *v }),
                                    true,
                                ));
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    "pf" => {
                        if let Some((v, _, j)) = next_num(i + 1) {
                            if (0.0..=1.0).contains(&v) {
                                out.push((Field::PowerFactor, Value::Number(v), true));
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    // S/P: 1.82
                    "s" if sym(i + 1) == Some('/')
                        && matches!(word(i + 2).as_deref(), Some("p")) =>
                    {
                        if let Some((v, _, j)) = next_num(i + 3) {
                            if (0.3..=5.0).contains(&v) {
                                out.push((Field::SpRatio, Value::Number(v), true));
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    // chromaticity x = 0.3842, y = 0.3806
                    "x" | "y"
                        if matches!(sym(i + 1), Some('=' | ':'))
                            && (has(&context, CHROMATICITY)
                                || lower_text.contains("x=") && lower_text.contains("y=")) =>
                    {
                        if let Some((v, _, j)) = next_num(i + 1) {
                            if v > 0.0 && v < 1.0 {
                                let f = if lw == "x" {
                                    Field::ChromaticityX
                                } else {
                                    Field::ChromaticityY
                                };
                                out.push((f, Value::Number(v), true));
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    "ip" | "ik" => {
                        if let Some(Tok::Num(_, raw)) = toks.get(i + 1) {
                            if raw.len() == 2 && raw.chars().all(|c| c.is_ascii_digit()) {
                                let f = if lw == "ip" {
                                    Field::IpCode
                                } else {
                                    Field::IkCode
                                };
                                out.push((
                                    f,
                                    Value::Text(format!("{}{raw}", w.to_uppercase())),
                                    true,
                                ));
                                i += 2;
                                continue;
                            }
                        }
                    }
                    "ra" | "cri" | "rₐ" => {
                        if let Some((v, _, j)) = next_num(i + 1) {
                            if (1.0..=100.0).contains(&v) {
                                out.push((Field::Cri, Value::Number(v), true));
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    "ugr" => {
                        if let Some((v, _, j)) = next_num(i + 1) {
                            if (5.0..=40.0).contains(&v) {
                                out.push((Field::Ugr, Value::Number(v), true));
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    "l" | "lb" => {
                        // L80B10 50000 h: the next number with "h" is read below
                    }
                    _ => {}
                }
                // protection class: "Schutzklasse II", "Class I"
                if has(&context, CLASS)
                    && !has(
                        &context,
                        &[
                            "schutzart",
                            "ip-",
                            "ip code",
                            "ip rating",
                            "energ",
                            "effizienz",
                        ],
                    )
                {
                    let roman = match w.as_str() {
                        "I" => Some("I"),
                        "II" => Some("II"),
                        "III" => Some("III"),
                        _ => None,
                    };
                    if let Some(r) = roman {
                        out.push((Field::ProtectionClass, Value::Text(r.into()), true));
                    }
                }
                i += 1;
            }
            Tok::Num(v, raw) => {
                let v = *v;
                // the words just before this number (back to the previous
                // number), lower case: "功率 p", "峰值波长 λ p"
                let before: String = {
                    let mut words = Vec::new();
                    let mut k = i;
                    while k > 0 && words.len() < 4 {
                        k -= 1;
                        match &toks[k] {
                            // a number glued between letters is part of a
                            // word ("FWHM" read as "EW8M")
                            Tok::Num(_, r) => {
                                let glued = match (
                                    k.checked_sub(1).and_then(|b| toks.get(b)),
                                    toks.get(k + 1),
                                ) {
                                    (Some(Tok::Word(a)), Some(Tok::Word(b))) => {
                                        text.contains(&format!("{a}{r}{b}"))
                                    }
                                    _ => false,
                                };
                                if !glued {
                                    break;
                                }
                            }
                            Tok::Word(w) => words.push(w.to_lowercase()),
                            Tok::Sym(_) => {}
                        }
                    }
                    words.reverse();
                    words.join(" ")
                };
                // a range: 220-240, 2700–6500
                let (lo, hi, mut j) = match (sym(i + 1), toks.get(i + 2)) {
                    (Some('-' | '–' | '—' | '~' | '…'), Some(Tok::Num(v2, _))) if *v2 > v => {
                        (v, Some(*v2), i + 3)
                    }
                    _ => (v, None, i + 1),
                };
                // a dimension list: 170 x 90 x 37.5 mm
                let mut dims = vec![lo];
                if hi.is_none() {
                    while matches!(word(j).as_deref(), Some("x"))
                        || matches!(sym(j), Some('×' | '*'))
                    {
                        match toks.get(j + 1) {
                            Some(Tok::Num(d, _)) => {
                                dims.push(*d);
                                j += 2;
                            }
                            _ => break,
                        }
                    }
                }
                let unit = word(j).unwrap_or_default();
                let unit_sym = sym(j);
                let value = |a: f64| match hi {
                    Some(b) => Value::Range(a, b),
                    None => Value::Number(a),
                };
                let thousands = |a: f64| {
                    parse_number(raw, true)
                        .filter(|_| hi.is_none())
                        .unwrap_or(a)
                };
                let unit_word = match toks.get(j) {
                    Some(Tok::Word(w)) => w.as_str(),
                    _ => "",
                };
                // a wavelength: nm, or "mm" after a wavelength label (a
                // slip of text recognition)
                if unit == "nm" || (unit == "mm" && wavelength_field(&before).is_some()) {
                    if let Some(f) = wavelength_field(&before).or(wavelength_field(label)) {
                        if (1.0..=3000.0).contains(&lo) {
                            out.push((f, value(lo), true));
                        }
                    }
                    i = j + 1;
                    continue;
                }
                match (unit.as_str(), unit_sym) {
                    // current: a capital A, or mA
                    ("a" | "ma", _) if unit_word == "A" || unit_word == "mA" => {
                        let a = if unit_word == "mA" { lo / 1000.0 } else { lo };
                        if (0.0001..=1000.0).contains(&a) {
                            out.push((Field::Current, Value::Number(a), false));
                        }
                        i = j + 1;
                        continue;
                    }
                    ("lm" | "lumen", _) => {
                        // lm/W ("lm/" with the W lost in a picture, a
                        // Chinese label after it); lm/m is a linear flux
                        let per = sym(j + 1) == Some('/');
                        let next = word(j + 2);
                        let per_watt = per
                            && match next.as_deref() {
                                Some("w") | Some("watt") => true,
                                Some(n) => !n.starts_with(|c: char| c.is_ascii_alphabetic()),
                                None => true,
                            };
                        if per && !per_watt {
                            i = j + 2;
                            continue;
                        }
                        if per_watt {
                            out.push((Field::Efficacy, value(lo), false));
                            i = j + if matches!(next.as_deref(), Some("w") | Some("watt")) {
                                3
                            } else {
                                2
                            };
                        } else {
                            out.push((Field::LuminousFlux, value(thousands(lo)), false));
                            i = j + 1;
                        }
                        continue;
                    }
                    ("klm", _) => {
                        out.push((Field::LuminousFlux, Value::Number(lo * 1000.0), false));
                        i = j + 1;
                        continue;
                    }
                    ("w" | "watt" | "watts", _) => {
                        // radiant flux (辐射通量 Φe = 2.618 W) is no power draw
                        let f = if has(&before, RADIANT) {
                            Field::RadiantFlux
                        } else {
                            Field::Power
                        };
                        out.push((f, value(lo), f == Field::RadiantFlux));
                        i = j + 1;
                        continue;
                    }
                    ("kw", _) => {
                        out.push((Field::Power, Value::Number(lo * 1000.0), false));
                        i = j + 1;
                        continue;
                    }
                    ("k" | "kelvin", _) => {
                        let a = thousands(lo);
                        if (1000.0..=12000.0).contains(&a) {
                            out.push((Field::Cct, value(a), false));
                            i = j + 1;
                            continue;
                        }
                    }
                    ("mm" | "cm" | "m", _) => {
                        let scale = match unit.as_str() {
                            "mm" => 1.0,
                            "cm" => 10.0,
                            _ => 1000.0,
                        };
                        if !has(&context, NOT_BODY) {
                            if dims.len() >= 2 {
                                let diameter = has(&context, DIAMETER);
                                let fields: &[Field] = if diameter {
                                    &[Field::Diameter, Field::Height]
                                } else if dims.len() == 2 {
                                    &[Field::Length, Field::Width]
                                } else {
                                    &[Field::Length, Field::Width, Field::Height]
                                };
                                for (f, d) in fields.iter().zip(&dims) {
                                    out.push((*f, Value::Number(d * scale), true));
                                }
                            } else {
                                let a = if scale == 1.0 { thousands(lo) } else { lo };
                                let f = if has(&context, DIAMETER) {
                                    Some(Field::Diameter)
                                } else if has(&context, LENGTH) {
                                    Some(Field::Length)
                                } else if has(&context, WIDTH) {
                                    Some(Field::Width)
                                } else if has(&context, HEIGHT) {
                                    Some(Field::Height)
                                } else {
                                    letter_dimension(label)
                                };
                                if let Some(f) = f {
                                    out.push((f, Value::Number(a * scale), true));
                                }
                            }
                        }
                        i = j + 1;
                        continue;
                    }
                    ("kg" | "g", _) => {
                        // grams only under a weight label ("R=20.3G" is a
                        // colour ratio)
                        let weight_label = has(&context, WEIGHT_LABELS);
                        if (unit == "kg" || weight_label)
                            && (!has(&context, WEIGHT_GROSS) || has(&context, WEIGHT_NET))
                        {
                            let kg = if unit == "g" { lo / 1000.0 } else { lo };
                            out.push((Field::Weight, Value::Number(kg), has(&context, WEIGHT_NET)));
                        }
                        i = j + 1;
                        continue;
                    }
                    // volts: a capital V ("v'=0.226" is a chromaticity)
                    ("v" | "vac" | "vdc" | "volt", _) if matches!(toks.get(j), Some(Tok::Word(w)) if w.starts_with('V')) =>
                    {
                        let mut t = Value::Text(format!("{} V", value(lo).text()));
                        if sym(j + 1) == Some('~') || unit == "vac" {
                            t = Value::Text(format!("{} V AC", value(lo).text()));
                        } else if unit == "vdc" {
                            t = Value::Text(format!("{} V DC", value(lo).text()));
                        }
                        out.push((Field::Voltage, t, false));
                        i = j + 1;
                        continue;
                    }
                    ("h" | "std" | "hours" | "stunden", _) if has(&context, LIFETIME) => {
                        out.push((Field::Lifetime, Value::Number(thousands(lo)), true));
                        i = j + 1;
                        continue;
                    }
                    (_, Some('°')) => {
                        if has(&context, BEAM)
                            && !has(&context, NOT_BEAM)
                            && hi.is_none()
                            && lo <= 180.0
                        {
                            // "°C" is a temperature
                            if !matches!(word(j + 1).as_deref(), Some("c") | Some("f")) {
                                out.push((Field::BeamAngle, Value::Number(lo), true));
                            }
                        }
                        i = j + 1;
                        continue;
                    }
                    _ => {
                        // a bare number named by the label just before it
                        // (功率 P 13.83, 功率因数 PF 0.57, 电流 0.11): text
                        // recognition loses "=" signs and units, and Chinese
                        // reports name values by their labels
                        if hi.is_none() {
                            if let Some((f, value)) = named_number(&before, lo) {
                                out.push((f, value, true));
                            }
                        }
                    }
                }
                i += 1;
            }
            Tok::Sym(_) => i += 1,
        }
    }
    // a bare number whose label names it ("CRI | 80", "UGR | 19",
    // "Lichtfarbtemperatur | 4000")
    if out.is_empty() {
        let nums: Vec<f64> = toks
            .iter()
            .filter_map(|t| match t {
                Tok::Num(v, _) => Some(*v),
                _ => None,
            })
            .collect();
        let only_number = nums.len() == 1
            && toks.iter().all(|t| {
                matches!(
                    t,
                    Tok::Num(..) | Tok::Sym('>' | '≥' | '<' | '≤' | '=' | '~')
                )
            });
        if only_number {
            let v = nums[0];
            let named = |words: &[&str]| has(label, words);
            if named(CRI_LABELS) && (1.0..=100.0).contains(&v) {
                out.push((Field::Cri, Value::Number(v), true));
            } else if named(&["ugr"]) && (5.0..=40.0).contains(&v) {
                out.push((Field::Ugr, Value::Number(v), true));
            } else if named(CCT_LABELS) && (1000.0..=12000.0).contains(&v) {
                out.push((Field::Cct, Value::Number(v), true));
            }
        }
    }
    out
}

const CHROMATICITY: &[&str] = &[
    "色品",
    "色坐标",
    "chromatic",
    "cie",
    "farbort",
    "coordonnées",
    "coordenadas",
    "coordinate",
    "координаты",
];
const RADIANT: &[&str] = &[
    "辐射通量",
    "radiant",
    "strahlungsfluss",
    "strahlungsleistung",
    "flux énergétique",
    "flujo radiante",
    "flusso radiante",
    "fluxo radiante",
    "поток излучения",
    "φ e",
    "φe",
];

/// The wavelength a label names: peak, dominant, or the spectrum's width.
fn wavelength_field(label: &str) -> Option<Field> {
    // the width first: "half peak width" holds "peak"; "半峰" alone (半峰
    // 带宽, 半峰全宽, 半峰宽: text recognition garbles the rest)
    if has(
        label,
        &[
            "半峰",
            "半宽",
            "fwhm",
            "halbwertsbreite",
            "half width",
            "half peak",
            "largeur à mi",
            "anchura a media",
            "larghezza a metà",
        ],
    ) {
        Some(Field::Fwhm)
    } else if has(
        label,
        &["峰值波长", "peak", "spitzen", "pic", "pico", "λ p", "λp"],
    ) {
        Some(Field::PeakWavelength)
    } else if has(label, &["主波长", "dominant", "λ d", "λd"]) {
        Some(Field::DominantWavelength)
    } else {
        None
    }
}

/// A cell holding several of R1 … R15 (a report's row of special colour
/// rendering indices): there "R1 98.2" without "=" is one too.
fn special_cri_row(toks: &[Tok]) -> bool {
    toks.windows(2)
        .filter(|p| matches!((&p[0], &p[1]), (Tok::Word(w), Tok::Num(k, raw)) if w == "R" && !raw.contains(['.', ',']) && (1.0..=15.0).contains(k)))
        .count()
        >= 3
}

/// A bare number named by the label before it, when plausible for it.
fn named_number(label: &str, v: f64) -> Option<(Field, Value)> {
    let n = |f: Field, lo: f64, hi: f64| (lo..=hi).contains(&v).then_some((f, Value::Number(v)));
    if has_label(
        label,
        &[
            "功率因数",
            "power factor",
            "leistungsfaktor",
            "facteur de puissance",
            "factor de potencia",
            "fattore di potenza",
            "fator de potência",
            "коэффициент мощности",
        ],
    ) || label.split_whitespace().any(|w| w == "pf")
    {
        return n(Field::PowerFactor, 0.0, 1.0);
    }
    if has_label(label, RADIANT) {
        return n(Field::RadiantFlux, 0.0001, 100_000.0);
    }
    if let Some(f) = wavelength_field(label) {
        return n(f, 1.0, 3000.0);
    }
    if has_label(
        label,
        &[
            "功率",
            "leistung",
            "power",
            "wattage",
            "puissance",
            "potencia",
            "potenza",
            "potência",
            "мощность",
        ],
    ) {
        return n(Field::Power, 0.01, 100_000.0);
    }
    if has_label(
        label,
        &[
            "光效",
            "lichtausbeute",
            "efficacy",
            "efficacité",
            "eficacia",
            "efficienza",
            "eficácia",
            "световая отдача",
        ],
    ) {
        return n(Field::Efficacy, 1.0, 400.0);
    }
    if has_label(
        label,
        &[
            "光通量",
            "lichtstrom",
            "luminous flux",
            "flux lumineux",
            "flujo luminoso",
            "flusso luminoso",
            "fluxo luminoso",
            "световой поток",
        ],
    ) {
        return n(Field::LuminousFlux, 1.0, 1_000_000.0);
    }
    if has_label(
        label,
        &[
            "电压",
            "spannung",
            "voltage",
            "tension",
            "tensión",
            "tensione",
            "tensão",
            "напряжение",
        ],
    ) {
        return (1.0..=1000.0).contains(&v).then(|| {
            (
                Field::Voltage,
                Value::Text(format!("{} V", Value::Number(v).text())),
            )
        });
    }
    if has_label(
        label,
        &[
            "电流",
            "strom",
            "current",
            "courant",
            "corriente",
            "corrente",
            "ток",
        ],
    ) {
        return n(Field::Current, 0.0001, 1000.0);
    }
    if has_label(label, CCT_LABELS) || has_label(label, &["相关色温"]) {
        return n(Field::Cct, 1000.0, 12_000.0);
    }
    if has_label(label, CRI_LABELS) {
        return n(Field::Cri, 1.0, 100.0);
    }
    None
}

const CRI_LABELS: &[&str] = &[
    "cri",
    "ra",
    "farbwiedergabe",
    "colour rendering",
    "color rendering",
    "rendu des couleurs",
    "irc",
    "resa cromatica",
    "reproducción cromática",
    "reprodução de cor",
    "индекс цветопередачи",
    "显色",
];
const CCT_LABELS: &[&str] = &[
    "farbtemperatur",
    "colour temperature",
    "color temperature",
    "cct",
    "lichtfarbe",
    "température de couleur",
    "temperatura di colore",
    "temperatura de color",
    "temperatura de cor",
    "цветовая температура",
    "色温",
];

/// Text that names something rather than giving a value: letters, not
/// starting with a digit.
fn label_like(text: &str) -> bool {
    let t = text.trim_start();
    t.chars().any(char::is_alphabetic) && !t.starts_with(|c: char| c.is_ascii_digit())
}

/// An article number after its label: the first token with a digit, four
/// characters or more, letters, digits, dots and dashes.
fn article_after(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || c == ':' || c == '：')
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .find(|w| {
            w.len() >= 4
                && w.chars().any(|c| c.is_ascii_digit())
                && w.chars()
                    .all(|c| c.is_alphanumeric() || c == '.' || c == '-' || c == '/')
        })
        .map(str::to_string)
}

/// A company name in a cell ("SLV GmbH · Daimlerstraße …" → "SLV GmbH").
fn company_in(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split(['·', '|', ',', '•']).collect();
    for p in parts {
        let words: Vec<&str> = p.split_whitespace().collect();
        if let Some(k) = words.iter().position(|w| {
            let lw = w.to_lowercase();
            COMPANY
                .iter()
                .any(|c| lw == *c || lw.trim_end_matches('.') == c.trim_end_matches('.'))
        }) {
            if k == 0 {
                continue;
            }
            let from = k.saturating_sub(3);
            let name = words[from..=k].join(" ");
            if name.chars().filter(|c| c.is_alphabetic()).count() >= 4 {
                return Some(name);
            }
        }
    }
    None
}

/// Context of values from the document information dictionary.
pub const INFO: &str = "document information";

/// Every value on the pages of a datasheet.
pub fn facts(pages: &[(usize, Vec<TextRun>)], info: &[(String, String)]) -> Vec<Fact> {
    let mut out: Vec<Fact> = Vec::new();
    for (page, texts) in pages {
        let lines = cells(texts);
        // product name: the largest text in the top half of the first page
        if *page == 0 {
            let sizes: Vec<f64> = lines.iter().flatten().map(|c| c.size).collect();
            let median = {
                let mut s = sizes.clone();
                s.sort_by(f64::total_cmp);
                s.get(s.len() / 2).copied().unwrap_or(0.0)
            };
            let page_bottom = lines
                .iter()
                .flatten()
                .map(|c| c.rect.y1)
                .fold(0.0, f64::max);
            if let Some(c) = lines
                .iter()
                .flatten()
                .filter(|c| {
                    c.rect.y0 < page_bottom / 2.0 && c.text.chars().any(char::is_alphabetic)
                })
                .max_by(|a, b| a.size.total_cmp(&b.size))
                .filter(|c| c.size >= 1.3 * median)
            {
                out.push(Fact {
                    field: Field::ProductName,
                    value: Value::Text(c.text.clone()),
                    source: c.text.clone(),
                    context: String::new(),
                    page: *page,
                    rect: c.rect,
                    labelled: false,
                });
            }
        }
        for (li, line) in lines.iter().enumerate() {
            for (ci, cell) in line.iter().enumerate() {
                // what it belongs to: the row's label (first cell), the
                // label just left of it, and, in a table (three cells or
                // more under a header line of labels), its column header
                let mut context_parts: Vec<String> = Vec::new();
                // (a label is short: a stray line of a paragraph beside a
                // table is none)
                let short_label = |t: &str| label_like(t) && t.split_whitespace().count() <= 5;
                if ci > 0 && short_label(&line[0].text) {
                    context_parts.push(line[0].text.clone());
                }
                if ci > 1 && short_label(&line[ci - 1].text) {
                    context_parts.push(line[ci - 1].text.clone());
                }
                if line.len() >= 3 {
                    // up through the table's rows (three cells or more) to
                    // its header line; the header run over this cell
                    // (a test current in a header is no value: "Max Flux @ 1A")
                    let header_like = |t: &str| {
                        label_like(t) && read_cell(t, "").iter().all(|(f, ..)| *f == Field::Current)
                    };
                    // (two header rows at most: "XE-G" over "Max Flux @ 1A")
                    let mut headers: Vec<String> = Vec::new();
                    for l in lines[..li].iter().rev().take(60) {
                        if l.len() < 3 || headers.len() == 2 {
                            break;
                        }
                        if !l.iter().all(|h| header_like(&h.text)) {
                            if headers.is_empty() {
                                continue;
                            }
                            break;
                        }
                        // each header run covers up to halfway to its
                        // neighbours (a header centred over two columns covers
                        // both): the one over this cell's centre
                        let mut spans: Vec<&(f64, f64, String)> =
                            l.iter().flat_map(|h| h.spans.iter()).collect();
                        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                        let centre = (cell.rect.x0 + cell.rect.x1) / 2.0;
                        let found = spans.iter().enumerate().find(|(k, sp)| {
                            let from = if *k == 0 {
                                f64::MIN
                            } else {
                                (spans[k - 1].1 + sp.0) / 2.0
                            };
                            let to = spans
                                .get(k + 1)
                                .map(|n| (sp.1 + n.0) / 2.0)
                                .unwrap_or(f64::MAX);
                            (from..to).contains(&centre)
                        });
                        if let Some((_, sp)) = found {
                            headers.push(sp.2.clone());
                        }
                    }
                    for h in headers.into_iter().rev() {
                        if !context_parts.contains(&h) && h != cell.text {
                            context_parts.push(h);
                        }
                    }
                }
                let context = context_parts.join(" · ");
                let label = context.to_lowercase();
                let label_named = |f: Field| -> bool {
                    let words: &[&str] = match f {
                        Field::LuminousFlux => &[
                            "lichtstrom",
                            "luminous flux",
                            "flux lumineux",
                            "flujo luminoso",
                            "flusso luminoso",
                            "fluxo luminoso",
                            "световой поток",
                            "光通量",
                            "flux",
                            "lumen",
                        ],
                        Field::Power => &[
                            "leistung",
                            "power",
                            "wattage",
                            "puissance",
                            "potencia",
                            "potenza",
                            "potência",
                            "мощность",
                            "功率",
                        ],
                        Field::Cct => CCT_LABELS,
                        Field::Cri => CRI_LABELS,
                        _ => &[],
                    };
                    has(&label, words) || has(&cell.text.to_lowercase(), words)
                };
                for (field, value, labelled) in read_cell(&cell.text, &label) {
                    out.push(Fact {
                        field,
                        value,
                        source: cell.text.clone(),
                        context: context.clone(),
                        page: *page,
                        rect: cell.rect,
                        labelled: labelled || label_named(field),
                    });
                }
                // the value of a label cell may stand in the next cell
                // (read there) or under it (read here)
                let lower = cell.text.to_lowercase();
                if has(&lower, ARTICLE) {
                    let after = lower
                        .find(|c: char| c.is_ascii_digit())
                        .and_then(|_| article_after(&cell.text))
                        .or_else(|| line.get(ci + 1).and_then(|n| article_after(&n.text)));
                    if let Some(a) = after {
                        out.push(Fact {
                            field: Field::ArticleNumber,
                            value: Value::Text(a),
                            source: cell.text.clone(),
                            context: context.clone(),
                            page: *page,
                            rect: cell.rect,
                            labelled: true,
                        });
                    }
                }
                if let Some(c) = company_in(&cell.text) {
                    out.push(Fact {
                        field: Field::Manufacturer,
                        value: Value::Text(c),
                        source: cell.text.clone(),
                        context: String::new(),
                        page: *page,
                        rect: cell.rect,
                        labelled: false,
                    });
                }
            }
        }
    }
    // the document's own title and author
    for (k, v) in info {
        let software = [
            "adobe",
            "microsoft",
            "quartz",
            "indesign",
            "word",
            "writer",
            "acrobat",
            "pdf",
            "manager",
            "generator",
            "server",
            "system",
            "export",
            "inbetween",
            "report",
        ];
        let field = match k.as_str() {
            "Title" => Field::ProductName,
            "Author" if !has(&v.to_lowercase(), &software) => Field::Manufacturer,
            _ => continue,
        };
        out.push(Fact {
            field,
            value: Value::Text(v.clone()),
            source: format!("{k}: {v}"),
            context: INFO.into(),
            page: 0,
            rect: Rect::new((0.0, 0.0), (0.0, 0.0)),
            labelled: false,
        });
    }
    // per field: labelled first, page text before the document
    // information, then page and position; one entry per field, value and
    // page (the best ranked)
    let from_info = |f: &Fact| f.context == INFO;
    out.sort_by(|a, b| {
        a.field
            .cmp(&b.field)
            .then(b.labelled.cmp(&a.labelled))
            .then(from_info(a).cmp(&from_info(b)))
            .then(a.page.cmp(&b.page))
            .then(a.rect.y0.total_cmp(&b.rect.y0))
    });
    let mut seen: Vec<(Field, String, usize)> = Vec::new();
    out.retain(|f| {
        let key = (f.field, f.value.text(), f.page);
        if seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
    out
}

/// Every value of a PDF (at most `max_pages` pages).
pub fn facts_of_file(file: &PdfFile, max_pages: usize) -> Vec<Fact> {
    let pages: Vec<(usize, Vec<TextRun>)> = (0..file.page_count().min(max_pages))
        .filter_map(|i| file.page(i).ok().map(|p| (i, p.texts)))
        .collect();
    facts(&pages, &file.info())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(t: &str, x: f64, y: f64) -> TextRun {
        TextRun {
            text: t.into(),
            x,
            y,
            size: 8.0,
            width: 4.4 * t.chars().count() as f64,
            turn: 0,
        }
    }

    fn find(facts: &[Fact], f: Field) -> Vec<String> {
        facts
            .iter()
            .filter(|x| x.field == f)
            .map(|x| x.value.text())
            .collect()
    }

    /// A spectroradiometer report in Chinese: labels name the values, units
    /// are often missing ("功率P13.83"), symbols carry the rest (λp, Duv,
    /// R1 … R15, Rf / Rg, PF, S/P). Once as printed, once as text
    /// recognition reads a small picture of it.
    #[test]
    fn chinese_report_fields() {
        let clean = [
            "色品坐标：x=0.3842 y=0.3806 u'=0.2260 v'=0.5038",
            "相关色温：CCT=3928K（色差Duv=0.0007） 主波长：λd=579.0nm 色纯度：Purity=29.5%",
            "色比：R=20.3% G=75.0% B=4.7% 峰值波长：λp=636.3nm 半峰带宽：FWHM=365.7nm",
            "显色指数：Ra=98.2 TM30:Rf=97 Rg=100",
            "R1=98.2 R2=98.9 R3=99.0 R4=97.9 R5=97.8 R6=97.7 R7=98.9",
            "R8=97.1 R9=92.9 R10=96.9 R11=97.7 R12=91.4 R13=98.4 R14=99.4 R15=97.7",
            "光通量 Φ=500.5 lm 光效：36.18 lm/W 辐射通量 Φe=2.618 W",
            "暗视觉：911.58 S/P:1.8215",
            "电压 V=220.11 V 电流 I=0.1095 A 功率 P=13.83 W 功率因数 PF=0.5737",
            "环境温度：25.3℃ 环境湿度：65.0%",
            "产品型号：RZDL13-TY",
        ];
        // the same as the picture of it gave
        let ocr = [
            "色品坐标：x=0.3842y=0.3806/u=0.2260v'=0.5038",
            "相关色温：CCr=3928x（色差Duv=0.0007）主波长：λd=579.0mm色纯度：Purity=29.5",
            "色比：R=20.38G=75.0号B=4.78峰值波长：λp=636.3mm半峰书宽：EW8M=365.7nm",
            "显色指数:Ra=98.2AVgR=97.3M30:R=97Rg=100",
            "R1 98.2 R2=98.9 R3=99.0 R4 =97.9 R5=97.8 R6 =97.7 R7=98.9",
            "R8 =97.1 R9=92.9 R10=96.9 R11=97.7 R12=91.4 R13=98.4 R14=99.4 R15=97.7",
            "光通量500.5 lm光效：36.18 lm/辐射通量e2.618",
            "暗视觉：911.588/P:1.8215",
            "电压220.11V电流I0.1095A功率P13.83功率因数PE0.5737",
            "环境温度：25.3℃",
            "产品型号：RZDL13-TY",
        ];
        // and as the text recognition shipped now (PP-OCRv6 tiny) reads it
        let ocr_now = [
            "色品坐标:x=0.3842 y=0.3806/u'=0.2260 v'=0.5038",
            "相关色温：ccr=3928x(色差Duv=0.0007) 主波长：λd=579.0nm 色纯度：Purity=29.58",
            "色比:R=20.38G=75.08 B=4.78 峰值波长:λp=636.3nm 半峰带宽：Ewm=365.7nm",
            "显色指数:Ra=98.2 AvgR=97.3 30:RE=97 Rg=100",
            "R1 =98.2 R2 =98.9 R3 =99.0 R4 =97.9 R5 =97.8 R6 =97.7 R7 =98.9",
            "R8 =97.1 R9 =92.9 R10=96.9 R11=97.7 R12=91.4 R13=98.4 R14=99.4 R15=97.7",
            "光通量 500.5 lm 光效：36.18 lm/w 辐射通量Φe =2.618 w",
            "暗视觉：911.58 s/P:1.8215",
            "电压V= 220.11 v电流I=0.1095a 功率 P= 13.83 w功率因数 PF= 0.5737",
            "环境温度：25.3℃",
            "产品型号：RZDL13-TY",
        ];
        for (form, rows) in [
            ("printed", &clean),
            ("recognised", &ocr),
            ("recognised now", &ocr_now),
        ] {
            let texts: Vec<TextRun> = rows
                .iter()
                .enumerate()
                .map(|(k, t)| run(t, 50.0, 100.0 + 16.0 * k as f64))
                .collect();
            let f = facts(&[(0, texts)], &[]);
            let one = |field: Field| {
                let v = find(&f, field);
                assert_eq!(v.len(), 1, "{form}: {field:?} {v:?}");
                v[0].clone()
            };
            assert_eq!(one(Field::ChromaticityX), "0.3842", "{form}");
            assert_eq!(one(Field::ChromaticityY), "0.3806", "{form}");
            assert_eq!(one(Field::Duv), "0.0007", "{form}");
            assert_eq!(one(Field::DominantWavelength), "579", "{form}");
            assert_eq!(one(Field::PeakWavelength), "636.3", "{form}");
            assert_eq!(one(Field::Fwhm), "365.7", "{form}");
            assert_eq!(one(Field::Cri), "98.2", "{form}");
            assert_eq!(one(Field::Rf), "97", "{form}");
            assert_eq!(one(Field::Rg), "100", "{form}");
            for (k, v) in [(1, "98.2"), (9, "92.9"), (12, "91.4"), (15, "97.7")] {
                assert_eq!(one(Field::SpecialCri(k)), v, "{form}: R{k}");
            }
            assert_eq!(
                f.iter()
                    .filter(|x| matches!(x.field, Field::SpecialCri(_)))
                    .count(),
                15,
                "{form}"
            );
            assert_eq!(one(Field::LuminousFlux), "500.5", "{form}");
            assert_eq!(one(Field::Efficacy), "36.18", "{form}");
            assert_eq!(one(Field::RadiantFlux), "2.618", "{form}");
            assert_eq!(one(Field::SpRatio), "1.8215", "{form}");
            assert_eq!(one(Field::Voltage), "220.11 V", "{form}");
            assert_eq!(one(Field::Current), "0.1095", "{form}");
            assert_eq!(one(Field::Power), "13.83", "{form}");
            assert_eq!(one(Field::PowerFactor), "0.5737", "{form}");
            assert_eq!(find(&f, Field::ArticleNumber), ["RZDL13-TY"], "{form}");
            // the colour ratio's "G" is no weight, 25.3 °C no angle
            assert!(find(&f, Field::Weight).is_empty(), "{form}");
            assert!(find(&f, Field::BeamAngle).is_empty(), "{form}");
        }
        // a temperature holds "ra", it names no colour rendering
        let f = facts(
            &[(
                0,
                vec![run("Ambient temperature -20 to 40 °C", 50.0, 100.0)],
            )],
            &[],
        );
        assert!(
            find(&f, Field::Cri).is_empty(),
            "{:?}",
            find(&f, Field::Cri)
        );
    }

    #[test]
    fn numbers() {
        assert_eq!(parse_number("1.200", true), Some(1200.0));
        assert_eq!(parse_number("1.200", false), Some(1.2));
        assert_eq!(parse_number("3,75", true), Some(3.75));
        assert_eq!(parse_number("0,340", true), Some(0.34));
        assert_eq!(parse_number("1.234,5", false), Some(1234.5));
        assert_eq!(parse_number("1,234.5", false), Some(1234.5));
        assert_eq!(parse_number("12.500.000", false), Some(12_500_000.0));
    }

    /// A German table of label / value cells.
    #[test]
    fn german_label_value_table() {
        let rows = [
            ("Lichtstrom", "1.200 lm"),
            ("Leistung", "10 W"),
            ("Farbtemperatur", "3000K"),
            ("Farbwiedergabe", "Ra > 80"),
            ("Abstrahlwinkel", "36°"),
            ("Horizontaler Drehbereich", "30 °"),
            ("Länge", "17 cm"),
            ("Breite", "9 cm"),
            ("Höhe", "3,75 cm"),
            ("Einbautiefe", "5 cm"),
            ("Nettogewicht", "0,34 kg"),
            ("Bruttogewicht", "0,43 kg"),
            ("IP-Code", "IP20"),
            ("Schutzklasse", "II"),
            ("Nennspannung", "220-240V ~50/60 Hz"),
            ("Lebensdauer", "L80B10 50.000 h"),
            ("Fassung", "2 x GU10"),
            ("Art.Nr.", "1008510"),
        ];
        let mut texts = Vec::new();
        for (k, (l, v)) in rows.iter().enumerate() {
            let y = 100.0 + 14.0 * k as f64;
            texts.push(run(l, 50.0, y));
            texts.push(run(v, 200.0, y));
        }
        texts.push(run(
            "SLV GmbH · Daimlerstraße 21-23 · D-52531 Übach-Palenberg",
            50.0,
            800.0,
        ));
        let f = facts(&[(0, texts)], &[]);
        assert_eq!(find(&f, Field::LuminousFlux), ["1200"]);
        assert_eq!(find(&f, Field::Power), ["10"]);
        assert_eq!(find(&f, Field::Cct), ["3000"]);
        assert_eq!(find(&f, Field::Cri), ["80"]);
        assert_eq!(find(&f, Field::BeamAngle), ["36"]);
        assert_eq!(find(&f, Field::Length), ["170"]);
        assert_eq!(find(&f, Field::Width), ["90"]);
        assert_eq!(find(&f, Field::Height), ["37.5"]);
        assert_eq!(find(&f, Field::Weight), ["0.34"]);
        assert_eq!(find(&f, Field::IpCode), ["IP20"]);
        assert_eq!(find(&f, Field::ProtectionClass), ["II"]);
        assert_eq!(find(&f, Field::Voltage), ["220–240 V AC"]);
        assert_eq!(find(&f, Field::Lifetime), ["50000"]);
        assert_eq!(find(&f, Field::LampBase), ["GU10"]);
        assert_eq!(find(&f, Field::LampCount), ["2"]);
        assert_eq!(find(&f, Field::ArticleNumber), ["1008510"]);
        assert_eq!(find(&f, Field::Manufacturer), ["SLV GmbH"]);
        let flux = f.iter().find(|x| x.field == Field::LuminousFlux).unwrap();
        assert!(flux.labelled && flux.context == "Lichtstrom", "{flux:?}");
    }

    /// English inline values and a dimension list.
    #[test]
    fn english_inline_values() {
        let texts = vec![
            run("Luminous flux: 3,450 lm @ 700 mA", 50.0, 100.0),
            run("System power 28.5 W, efficacy 121 lm/W", 50.0, 114.0),
            run("CCT 2700-6500 K tunable, CRI ≥ 90, UGR < 19", 50.0, 128.0),
            run("Dimensions (L x W x H): 1200 x 60 x 75 mm", 50.0, 142.0),
            run("Diameter Ø 120 mm", 50.0, 156.0),
            run("Ambient temperature -20 to 40 °C, IK08", 50.0, 170.0),
        ];
        let f = facts(&[(0, texts)], &[]);
        assert_eq!(find(&f, Field::LuminousFlux), ["3450"]);
        assert_eq!(find(&f, Field::Power), ["28.5"]);
        assert_eq!(find(&f, Field::Efficacy), ["121"]);
        assert_eq!(find(&f, Field::Cct), ["2700–6500"]);
        assert_eq!(find(&f, Field::Cri), ["90"]);
        assert_eq!(find(&f, Field::Ugr), ["19"]);
        assert_eq!(find(&f, Field::Length), ["1200"]);
        assert_eq!(find(&f, Field::Width), ["60"]);
        assert_eq!(find(&f, Field::Height), ["75"]);
        assert_eq!(find(&f, Field::Diameter), ["120"]);
        assert_eq!(find(&f, Field::IkCode), ["IK08"]);
        assert!(find(&f, Field::BeamAngle).is_empty(), "°C is no beam angle");
    }

    /// A product table: values under column headers, rows named by their
    /// first cell; both kept as context.
    #[test]
    fn table_columns_give_context() {
        let texts = vec![
            run("LED", 50.0, 86.0),
            run("XE-B", 230.0, 86.0),
            run("Spare", 400.0, 86.0),
            run("Color", 50.0, 100.0),
            run("Max Flux @ 0.35A", 150.0, 100.0),
            run("Max Flux @ 1A", 260.0, 100.0),
            run("White", 50.0, 114.0),
            run("130 lm", 150.0, 114.0),
            run("306 lm", 260.0, 114.0),
            run("Amber", 50.0, 128.0),
            run("107 lm", 150.0, 128.0),
            run("230 lm", 260.0, 128.0),
        ];
        let f = facts(&[(0, texts)], &[]);
        let amber_1a = f
            .iter()
            .find(|x| x.field == Field::LuminousFlux && x.value == Value::Number(230.0))
            .unwrap();
        // the header centred over both columns covers both
        assert_eq!(amber_1a.context, "Amber · XE-B · Max Flux @ 1A");
        assert_eq!(find(&f, Field::LuminousFlux).len(), 4);
    }
}
