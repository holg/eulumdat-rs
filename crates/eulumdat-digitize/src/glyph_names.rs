//! Glyph names → Unicode, for PDF fonts without a ToUnicode map: the names
//! of a CFF font's charset, a TrueType `post` table, or an `/Encoding`'s
//! `/Differences`. Covers the Adobe standard names a Western datasheet uses
//! (ASCII, Latin-1, the typographic punctuation, Latin Extended-A letters of
//! WinAnsi, Greek, a few maths signs) and the `uniXXXX` / `uXXXX[XX]` forms;
//! suffixes (`one.tf`) are dropped and ligature names (`f_i`) joined.

/// ASCII 0x20…0x7E in code order.
const ASCII: [&str; 95] = [
    "space",
    "exclam",
    "quotedbl",
    "numbersign",
    "dollar",
    "percent",
    "ampersand",
    "quotesingle",
    "parenleft",
    "parenright",
    "asterisk",
    "plus",
    "comma",
    "hyphen",
    "period",
    "slash",
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "colon",
    "semicolon",
    "less",
    "equal",
    "greater",
    "question",
    "at",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "bracketleft",
    "backslash",
    "bracketright",
    "asciicircum",
    "underscore",
    "grave",
    "a",
    "b",
    "c",
    "d",
    "e",
    "f",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "m",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "t",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "braceleft",
    "bar",
    "braceright",
    "asciitilde",
];

/// Latin-1 0xA0…0xFF in code order.
const LATIN1: [&str; 96] = [
    "nbspace",
    "exclamdown",
    "cent",
    "sterling",
    "currency",
    "yen",
    "brokenbar",
    "section",
    "dieresis",
    "copyright",
    "ordfeminine",
    "guillemotleft",
    "logicalnot",
    "softhyphen",
    "registered",
    "macron",
    "degree",
    "plusminus",
    "twosuperior",
    "threesuperior",
    "acute",
    "mu",
    "paragraph",
    "periodcentered",
    "cedilla",
    "onesuperior",
    "ordmasculine",
    "guillemotright",
    "onequarter",
    "onehalf",
    "threequarters",
    "questiondown",
    "Agrave",
    "Aacute",
    "Acircumflex",
    "Atilde",
    "Adieresis",
    "Aring",
    "AE",
    "Ccedilla",
    "Egrave",
    "Eacute",
    "Ecircumflex",
    "Edieresis",
    "Igrave",
    "Iacute",
    "Icircumflex",
    "Idieresis",
    "Eth",
    "Ntilde",
    "Ograve",
    "Oacute",
    "Ocircumflex",
    "Otilde",
    "Odieresis",
    "multiply",
    "Oslash",
    "Ugrave",
    "Uacute",
    "Ucircumflex",
    "Udieresis",
    "Yacute",
    "Thorn",
    "germandbls",
    "agrave",
    "aacute",
    "acircumflex",
    "atilde",
    "adieresis",
    "aring",
    "ae",
    "ccedilla",
    "egrave",
    "eacute",
    "ecircumflex",
    "edieresis",
    "igrave",
    "iacute",
    "icircumflex",
    "idieresis",
    "eth",
    "ntilde",
    "ograve",
    "oacute",
    "ocircumflex",
    "otilde",
    "odieresis",
    "divide",
    "oslash",
    "ugrave",
    "uacute",
    "ucircumflex",
    "udieresis",
    "yacute",
    "thorn",
    "ydieresis",
];

/// Other names: typographic punctuation, WinAnsi's Latin Extended-A
/// letters, Greek, maths.
const OTHER: &[(&str, char)] = &[
    ("quoteleft", '‘'),
    ("quoteright", '’'),
    ("quotedblleft", '“'),
    ("quotedblright", '”'),
    ("quotesinglbase", '‚'),
    ("quotedblbase", '„'),
    ("guilsinglleft", '‹'),
    ("guilsinglright", '›'),
    ("endash", '–'),
    ("emdash", '—'),
    ("bullet", '•'),
    ("ellipsis", '…'),
    ("dagger", '†'),
    ("daggerdbl", '‡'),
    ("perthousand", '‰'),
    ("trademark", '™'),
    ("florin", 'ƒ'),
    ("fraction", '⁄'),
    ("circumflex", 'ˆ'),
    ("tilde", '˜'),
    ("breve", '˘'),
    ("dotaccent", '˙'),
    ("ring", '˚'),
    ("hungarumlaut", '˝'),
    ("ogonek", '˛'),
    ("caron", 'ˇ'),
    ("Lslash", 'Ł'),
    ("lslash", 'ł'),
    ("OE", 'Œ'),
    ("oe", 'œ'),
    ("dotlessi", 'ı'),
    ("Scaron", 'Š'),
    ("scaron", 'š'),
    ("Zcaron", 'Ž'),
    ("zcaron", 'ž'),
    ("Ydieresis", 'Ÿ'),
    ("Euro", '€'),
    ("minus", '−'),
    ("space", ' '),
    ("nonbreakingspace", '\u{a0}'),
    ("micro", 'µ'),
    ("Ohm", 'Ω'),
    ("Omega", 'Ω'),
    ("Delta", 'Δ'),
    ("increment", 'Δ'),
    ("Gamma", 'Γ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Xi", 'Ξ'),
    ("Pi", 'Π'),
    ("Sigma", 'Σ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("zeta", 'ζ'),
    ("eta", 'η'),
    ("theta", 'θ'),
    ("iota", 'ι'),
    ("kappa", 'κ'),
    ("lambda", 'λ'),
    ("nu", 'ν'),
    ("xi", 'ξ'),
    ("omicron", 'ο'),
    ("pi", 'π'),
    ("rho", 'ρ'),
    ("sigma", 'σ'),
    ("tau", 'τ'),
    ("upsilon", 'υ'),
    ("phi", 'φ'),
    ("chi", 'χ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("lessequal", '≤'),
    ("greaterequal", '≥'),
    ("notequal", '≠'),
    ("approxequal", '≈'),
    ("infinity", '∞'),
    ("radical", '√'),
    ("summation", '∑'),
    ("partialdiff", '∂'),
    ("lozenge", '◊'),
    ("arrowright", '→'),
    ("arrowleft", '←'),
    ("arrowup", '↑'),
    ("arrowdown", '↓'),
];

fn hex_chars(h: &str) -> Option<String> {
    if h.is_empty() || !h.len().is_multiple_of(4) {
        return None;
    }
    (0..h.len())
        .step_by(4)
        .map(|i| {
            u32::from_str_radix(&h[i..i + 4], 16)
                .ok()
                .and_then(char::from_u32)
        })
        .collect()
}

fn one(name: &str) -> Option<String> {
    if let Some(h) = name.strip_prefix("uni") {
        return hex_chars(h);
    }
    if let Some(h) = name.strip_prefix('u') {
        if (4..=6).contains(&h.len()) && h.chars().all(|c| c.is_ascii_hexdigit()) {
            return u32::from_str_radix(h, 16)
                .ok()
                .and_then(char::from_u32)
                .map(String::from);
        }
    }
    if let Some(i) = ASCII.iter().position(|n| *n == name) {
        return char::from_u32(0x20 + i as u32).map(String::from);
    }
    if let Some(i) = LATIN1.iter().position(|n| *n == name) {
        return char::from_u32(0xA0 + i as u32).map(String::from);
    }
    match name {
        "fi" | "ff" | "fl" | "ffi" | "ffl" => return Some(name.to_string()),
        _ => {}
    }
    OTHER
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| c.to_string())
}

/// The text a glyph name stands for, `None` for names without a known
/// character (`g123`, `cid00042`, `.notdef`).
pub(crate) fn glyph_unicode(name: &str) -> Option<String> {
    // "one.tf", "a.sc": the part before the first period
    let base = name.split('.').next().unwrap_or("");
    if base.is_empty() {
        return None;
    }
    // "f_i", "uni0066_uni0069": a ligature of several names
    if base.contains('_') {
        return base.split('_').map(one).collect();
    }
    one(base)
}

/// WinAnsiEncoding (cp1252): the character of a code, `None` for unused.
pub(crate) fn win_ansi(code: u8) -> Option<char> {
    const HIGH: [u32; 32] = [
        0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
        0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC,
        0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
    ];
    match code {
        0x80..=0x9F => match HIGH[(code - 0x80) as usize] {
            0 => None,
            u => char::from_u32(u),
        },
        c => Some(c as char),
    }
}

/// MacRomanEncoding: the character of a code (ASCII below 0x80).
pub(crate) fn mac_roman(code: u8) -> Option<char> {
    const HIGH: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{f8ff}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";
    if code < 0x80 {
        return Some(code as char);
    }
    HIGH.chars().nth((code - 0x80) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_to_text() {
        assert_eq!(glyph_unicode("A").as_deref(), Some("A"));
        assert_eq!(glyph_unicode("zero").as_deref(), Some("0"));
        assert_eq!(glyph_unicode("adieresis").as_deref(), Some("ä"));
        assert_eq!(glyph_unicode("germandbls").as_deref(), Some("ß"));
        assert_eq!(glyph_unicode("degree").as_deref(), Some("°"));
        assert_eq!(glyph_unicode("multiply").as_deref(), Some("×"));
        assert_eq!(glyph_unicode("quoteright").as_deref(), Some("’"));
        assert_eq!(glyph_unicode("uni2103").as_deref(), Some("℃"));
        assert_eq!(glyph_unicode("u1F4A1").as_deref(), Some("💡"));
        assert_eq!(glyph_unicode("one.tf").as_deref(), Some("1"));
        assert_eq!(glyph_unicode("f_i").as_deref(), Some("fi"));
        assert_eq!(glyph_unicode("gamma").as_deref(), Some("γ"));
        assert_eq!(glyph_unicode("g123"), None);
        assert_eq!(glyph_unicode(".notdef"), None);
    }

    #[test]
    fn encodings() {
        assert_eq!(win_ansi(0x80), Some('€'));
        assert_eq!(win_ansi(0x96), Some('–'));
        assert_eq!(win_ansi(0xE4), Some('ä'));
        assert_eq!(win_ansi(0x81), None);
        assert_eq!(mac_roman(0x8A), Some('ä'));
        assert_eq!(mac_roman(0xA1), Some('°'));
        assert_eq!(mac_roman(0xDB), Some('€'));
        assert_eq!(mac_roman(0xFF), Some('ˇ'));
        assert_eq!(super::LATIN1.len(), 96);
    }
}
