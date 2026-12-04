//! Floor plans (feature `plan`): what a DXF, a PDF page, an SVG or a
//! picture draws, in its own units, as one [`Drawing`]; its scale (DXF
//! units, a "1:100" note on paper, or two points of known distance); its
//! alignment (the walls' dominant angle); a [`Placement`] into floor metres
//! (x east, y south, the drawing's north-west corner at 0, 0); and the
//! rooms between the walls ([`rooms::RoomFinder`]).
//!
//! All drawings are kept with y pointing down (DXF's y is turned at
//! reading). Layers are what the file calls them (DXF layers, SVG classes);
//! a PDF has none, its lines are grouped by width instead ("0.35 mm"), so
//! the same switches hide thin lines (doors, furniture, hatching) there.

pub mod dims;
pub mod lines;
pub mod rooms;
pub mod stamps;
pub mod svg;

use crate::dxf;
use crate::pdf::PageItems;

/// Where a drawing came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Dxf,
    Pdf,
    Svg,
    Picture,
}

/// A straight piece of a drawn line, drawing units, y down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seg {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub layer: usize,
    /// Line width in drawing units (0 = thin).
    pub width: f64,
}

/// A filled area (wall poché, columns), drawing units: its rings, filled
/// together by the even-odd rule (a ring inside another is a hole).
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub rings: Vec<Vec<(f64, f64)>>,
    pub layer: usize,
    /// Its colour, when the file gives one (PDF).
    pub colour: Option<[u8; 3]>,
}

/// A text, anchored at its insertion point (the start of its baseline).
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    pub x: f64,
    pub y: f64,
    /// Height, drawing units.
    pub size: f64,
    pub layer: usize,
    /// Quarter turns: 0 = upright, 90 = read bottom to top, −90 = top to
    /// bottom.
    pub turn: i32,
    /// The box round its glyphs (x0, y0, x1, y1), when known (text
    /// recognition, PDF runs); else estimated by [`Label::bounds`].
    pub bbox: Option<(f64, f64, f64, f64)>,
    /// Read from the picture by text recognition (not the file's own).
    pub read: bool,
}

impl Label {
    /// An upright text without a known box.
    pub fn new(text: String, x: f64, y: f64, size: f64, layer: usize) -> Self {
        Self {
            text,
            x,
            y,
            size,
            layer,
            turn: 0,
            bbox: None,
            read: false,
        }
    }

    /// The box round the text: the known one, else from the insertion
    /// point, the size and 0.6 em per character.
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        if let Some(b) = self.bbox {
            return b;
        }
        let len = 0.6 * self.size * self.text.chars().count() as f64;
        match self.turn {
            90 => (self.x - self.size, self.y - len, self.x, self.y),
            -90 => (self.x, self.y, self.x + self.size, self.y + len),
            _ => (self.x, self.y - self.size, self.x + len, self.y),
        }
    }
}

/// A layer (or, for a PDF, a line width).
#[derive(Debug, Clone, PartialEq)]
pub struct LayerInfo {
    pub name: String,
    /// Lines, fills and texts on it.
    pub items: usize,
    /// Hidden at first (off / frozen in the file, or named like
    /// dimensions, texts, furniture, doors, stairs, hatching).
    pub hidden: bool,
    /// Dashed lines (PDF): axes, hidden or overhead edges; never walls.
    pub dashed: bool,
}

/// A picture under the drawing (a scanned plan): dark pixels are walls.
#[derive(Debug, Clone, PartialEq)]
pub struct Ink {
    pub width: usize,
    pub height: usize,
    pub dark: Vec<bool>,
    /// Luma of each pixel (0 black … 255 white): hatching is often grey,
    /// lighter than the walls.
    pub grey: Vec<u8>,
    /// The picture's box in drawing units (x0, y0, x1, y1).
    pub frame: (f64, f64, f64, f64),
}

/// What a floor plan file draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub source: Source,
    pub segments: Vec<Seg>,
    pub fills: Vec<Fill>,
    pub texts: Vec<Label>,
    pub layers: Vec<LayerInfo>,
    pub ink: Option<Ink>,
    /// Metres per drawing unit, when the file says (DXF `$INSUNITS`).
    pub units: Option<(f64, &'static str)>,
    /// Millimetres of paper per drawing unit (PDF points, an SVG with a
    /// size in mm): a "1:100" note then gives the scale.
    pub paper_mm: Option<f64>,
    pub notes: Vec<String>,
}

/// Where the scale came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScaleSource {
    /// The file's units ("mm").
    Units(&'static str),
    /// A scale note on the paper (1 : N).
    Note(u32),
    /// Guessed from the size of a DXF without units ("mm").
    Assumed(&'static str),
    /// Not known: two points of known distance are needed.
    Unknown,
}

/// Words in layer names (8 languages) of things that do not bound a room
/// or only clutter it: dimensions, texts, furniture, doors (their openings
/// are closed along the wall), stairs, hatching, axes, symbols.
const HIDDEN_WORDS: &[&str] = &[
    // dimensions
    "dim",
    "bemaß",
    "bemass",
    "vermaß",
    "cota",
    "quota",
    "cote",
    "размер",
    "尺寸",
    "标注",
    // texts, annotation
    "text",
    "txt",
    "anno",
    "beschrift",
    "schrift",
    "label",
    "texte",
    "testo",
    "texto",
    "текст",
    "文字",
    "iden",
    "stempel",
    "raumstempel",
    "stamp",
    // furniture, equipment, objects
    "furn",
    "möbel",
    "moebel",
    "mobil",
    "einricht",
    "mobili",
    "mobiliário",
    "mobiliario",
    "meuble",
    "мебел",
    "家具",
    "object",
    "equip",
    "ausstatt",
    "sanit",
    "plumb",
    "kitchen",
    "küche",
    "kueche",
    // doors
    "door",
    "tür",
    "tuer",
    "porte",
    "puerta",
    "porta",
    "двер",
    "门",
    // stairs
    "stair",
    "treppe",
    "escal",
    "scala",
    "лестн",
    "楼梯",
    // hatching and patterns
    "hatch",
    "schraff",
    "patt",
    "achur",
    "trama",
    "tratteg",
    "штрих",
    "填充",
    // axes and grids
    "axis",
    "achse",
    "achsen",
    "grid",
    "raster",
    "ejes",
    "assi",
    "ось",
    "轴",
    // lighting / electrical symbols, viewports, hidden helpers
    "elek",
    "elec",
    "light",
    "leucht",
    "lamp",
    "defpoints",
    "viewport",
    "vport",
];

/// Hidden at first by its name?
pub fn hidden_by_name(name: &str) -> bool {
    let n = name.to_lowercase();
    // poché layers of walls are walls ("A-WALL-PATT" is hatching of walls:
    // its loops are the walls' own outline, so hiding it loses nothing)
    HIDDEN_WORDS.iter().any(|w| n.contains(w))
}

fn ring_area(r: &[(f64, f64)]) -> f64 {
    let n = r.len();
    (0..n)
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        / 2.0
}

impl Drawing {
    fn empty(source: Source) -> Self {
        Self {
            source,
            segments: Vec::new(),
            fills: Vec::new(),
            texts: Vec::new(),
            layers: Vec::new(),
            ink: None,
            units: None,
            paper_mm: None,
            notes: Vec::new(),
        }
    }

    fn layer(&mut self, name: &str) -> usize {
        if let Some(i) = self.layers.iter().position(|l| l.name == name) {
            return i;
        }
        self.layers.push(LayerInfo {
            name: name.to_string(),
            items: 0,
            hidden: hidden_by_name(name),
            dashed: false,
        });
        self.layers.len() - 1
    }

    fn polyline(&mut self, pts: &[(f64, f64)], closed: bool, layer: usize, width: f64) {
        for w in pts.windows(2) {
            if w[0] != w[1] {
                self.segments.push(Seg {
                    a: w[0],
                    b: w[1],
                    layer,
                    width,
                });
            }
        }
        if closed && pts.len() > 2 && pts.first() != pts.last() {
            self.segments.push(Seg {
                a: *pts.last().unwrap(),
                b: pts[0],
                layer,
                width,
            });
        }
        self.layers[layer].items += 1;
    }

    /// A DXF file (ASCII).
    pub fn from_dxf(bytes: &[u8]) -> Result<Self, dxf::DxfError> {
        let f = dxf::parse(bytes)?;
        let mut d = Self::empty(Source::Dxf);
        for l in &f.layers {
            let i = d.layer(&l.name);
            if l.hidden {
                d.layers[i].hidden = true;
            }
        }
        // y down: DXF's y turned
        let flip = |p: &(f64, f64)| (p.0, -p.1);
        for e in &f.entities {
            let layer = d.layer(&e.layer);
            match &e.shape {
                dxf::Shape::Polyline { points, closed } => {
                    let pts: Vec<(f64, f64)> = points.iter().map(flip).collect();
                    d.polyline(&pts, *closed, layer, e.width);
                }
                dxf::Shape::Fill { ring } => {
                    d.fills.push(Fill {
                        rings: vec![ring.iter().map(flip).collect()],
                        layer,
                        colour: None,
                    });
                    d.layers[layer].items += 1;
                }
                dxf::Shape::Text {
                    text,
                    x,
                    y,
                    height,
                    rotation,
                } => {
                    let mut l = Label::new(text.clone(), *x, -*y, *height, layer);
                    let r = rotation.rem_euclid(360.0);
                    l.turn = if (r - 90.0).abs() < 1.0 {
                        90
                    } else if (r - 270.0).abs() < 1.0 {
                        -90
                    } else {
                        0
                    };
                    d.texts.push(l);
                    d.layers[layer].items += 1;
                }
            }
        }
        d.units = f.units.map(|u| (u.metres(), u.symbol()));
        let skipped: Vec<String> = f
            .skipped
            .iter()
            .map(|(k, n)| format!("{k} × {n}"))
            .collect();
        if !skipped.is_empty() {
            d.notes.push(format!("not read: {}", skipped.join(", ")));
        }
        d.notes.extend(f.warnings);
        Ok(d)
    }

    /// A PDF page: its stroked lines (grouped by width; dashed ones apart
    /// and hidden), its coloured filled areas (poché of any colour: white
    /// and near-white fills are masks and backgrounds) and its texts, in
    /// points. A page that is only a picture (a scan) has nothing here:
    /// [`Drawing::add_picture`] with the decoded picture then.
    pub fn from_pdf_page(items: &PageItems) -> Self {
        let mut d = Self::empty(Source::Pdf);
        d.paper_mm = Some(25.4 / 72.0);
        let page_area = items.width * items.height;
        let luma =
            |c: [u8; 3]| (0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64) / 255.0;
        // width classes (0.01 mm), the filled areas
        let fill_layer = d.layer("filled areas");
        for p in &items.paths {
            if let Some(c) = p.fill {
                let rings: Vec<Vec<(f64, f64)>> = p
                    .subpaths
                    .iter()
                    .filter(|r| r.len() >= 3)
                    .cloned()
                    .collect();
                let largest = rings.iter().map(|r| ring_area(r).abs()).fold(0.0, f64::max);
                if !rings.is_empty() && largest < 0.5 * page_area {
                    // white and near-white: masks and backgrounds, but also
                    // walls drawn white with thin outlines: a layer of their
                    // own, hidden
                    let layer = if c.iter().all(|&v| v >= 236) {
                        let l = d.layer("white fills");
                        d.layers[l].hidden = true;
                        l
                    } else {
                        fill_layer
                    };
                    for ring in &rings {
                        d.polyline(ring, true, layer, 0.0);
                    }
                    d.fills.push(Fill {
                        rings,
                        layer,
                        colour: Some(c),
                    });
                }
            }
            // white strokes mask, light ones are not walls
            if let Some(c) = p.stroke {
                if luma(c) > 0.9 {
                    continue;
                }
                let mm = (p.width * 25.4 / 72.0 * 100.0).round() / 100.0;
                let layer = if p.dashed {
                    let l = d.layer(&format!("{mm:.2} mm dashed"));
                    d.layers[l].dashed = true;
                    d.layers[l].hidden = true;
                    l
                } else {
                    d.layer(&format!("{mm:.2} mm"))
                };
                for sp in &p.subpaths {
                    d.polyline(sp, false, layer, p.width);
                }
            }
        }
        for t in &items.texts {
            let text = t.text.trim();
            if !text.is_empty() {
                let mut l = Label::new(text.to_string(), t.x, t.y, t.size, usize::MAX);
                l.turn = t.turn;
                let w = t.width.max(0.0);
                l.bbox = Some(match t.turn {
                    90 => (t.x - t.size, t.y - w, t.x, t.y),
                    -90 => (t.x, t.y, t.x + t.size, t.y + w),
                    _ => (t.x, t.y - t.size, t.x + w, t.y),
                });
                d.texts.push(l);
            }
        }
        d.auto_hide_thin();
        if d.segments.is_empty() && !items.images.is_empty() {
            d.notes
                .push("the page is a picture (a scan): its dark lines are read".into());
        }
        d
    }

    /// A PDF page as a floor plan: [`Drawing::from_pdf_page`], and when
    /// its lines are too few to be the plan (a scan), its pictures under
    /// them, composed when the scan is stored in parts (strips, tiles).
    /// `decode` turns a JPEG into RGBA pixels (width, height). Gives the
    /// composed picture too (for an underlay), and the index of the page's
    /// picture when it is a single JPEG (its bytes serve as they are).
    pub fn from_pdf_plan_page(
        items: &PageItems,
        decode: &dyn Fn(&[u8]) -> Option<Pixels>,
    ) -> (Self, Option<ScanPicture>) {
        let mut d = Self::from_pdf_page(items);
        // a scan: pictures over a quarter of the page or more and few drawn
        // lines (texts and a frame drawn over it are fine)
        let page = (items.width * items.height).max(1e-9);
        let covered: f64 = items
            .images
            .iter()
            .map(|im| ((im.x1 - im.x0) * (im.y1 - im.y0)).abs())
            .filter(|a| *a >= 0.01 * page)
            .sum();
        let fill_layers: Vec<bool> = (0..d.layers.len())
            .map(|l| d.fills.iter().any(|f| f.layer == l))
            .collect();
        let strokes = d.segments.iter().filter(|s| !fill_layers[s.layer]).count();
        if strokes >= 200 || (strokes >= 20 && covered < 0.25 * page) || covered == 0.0 {
            return (d, None);
        }
        let mut used: Vec<usize> = Vec::new();
        let mut parts: Vec<PicturePart> = Vec::new();
        for (i, im) in items.images.iter().enumerate() {
            let area = ((im.x1 - im.x0) * (im.y1 - im.y0)).abs();
            if area < 0.01 * page {
                continue;
            }
            let px = match &im.data {
                crate::pdf::ImageData::Jpeg(j) => decode(j),
                crate::pdf::ImageData::Rgb(rgb) => Some((
                    rgb.as_chunks::<3>()
                        .0
                        .iter()
                        .flat_map(|c| [c[0], c[1], c[2], 255])
                        .collect(),
                    im.width as usize,
                    im.height as usize,
                )),
                crate::pdf::ImageData::Unsupported(_) => None,
            };
            if let Some((rgba, w, h)) = px {
                used.push(i);
                parts.push((rgba, w, h, (im.x0, im.y0, im.x1, im.y1)));
            }
        }
        let Some((rgba, w, h, frame)) = compose_pictures(parts) else {
            return (d, None);
        };
        d.add_picture(&rgba, w, h, 4, frame);
        let single_jpeg = match used[..] {
            [i] => matches!(items.images[i].data, crate::pdf::ImageData::Jpeg(_)).then_some(i),
            _ => None,
        };
        if used.len() > 1 {
            d.notes.push(format!(
                "the scan is stored in {} parts: put together",
                used.len()
            ));
        }
        (
            d,
            Some(ScanPicture {
                rgba,
                width: w,
                height: h,
                single_jpeg,
            }),
        )
    }

    /// A picture (RGB or RGBA rows): its dark pixels are the walls; one
    /// drawing unit = one pixel.
    pub fn from_picture(data: &[u8], width: usize, height: usize, channels: usize) -> Self {
        let mut d = Self::empty(Source::Picture);
        d.add_picture(
            data,
            width,
            height,
            channels,
            (0.0, 0.0, width as f64, height as f64),
        );
        d
    }

    /// Put a picture under the drawing, in `frame` (drawing units).
    pub fn add_picture(
        &mut self,
        data: &[u8],
        width: usize,
        height: usize,
        channels: usize,
        frame: (f64, f64, f64, f64),
    ) {
        let n = width * height;
        let mut dark = vec![false; n];
        let mut grey = vec![255u8; n];
        if data.len() >= n * channels && channels >= 3 {
            for (i, px) in data.chunks_exact(channels).take(n).enumerate() {
                let a = if channels == 4 {
                    px[3] as f64 / 255.0
                } else {
                    1.0
                };
                let l = (0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64) * a
                    + 255.0 * (1.0 - a);
                dark[i] = l < 140.0;
                grey[i] = l.round().clamp(0.0, 255.0) as u8;
            }
            // a dithered scan (grey printed as dots): most dark pixels have
            // at most one dark neighbour; its walls are dark on average
            // over 3 × 3 pixels
            if dithered(&dark, width, height) {
                let mut mean = vec![255u8; n];
                for y in 1..height.saturating_sub(1) {
                    for x in 1..width - 1 {
                        let mut sum = 0u32;
                        for dy in 0..3 {
                            for dx in 0..3 {
                                sum += grey[(y + dy - 1) * width + x + dx - 1] as u32;
                            }
                        }
                        mean[y * width + x] = (sum / 9) as u8;
                    }
                }
                for (d, m) in dark.iter_mut().zip(&mean) {
                    *d |= *m < 160;
                }
            }
        }
        let layer = self.layer("picture");
        self.layers[layer].items += 1;
        self.ink = Some(Ink {
            width,
            height,
            dark,
            grey,
            frame,
        });
    }

    /// A text read from the picture by text recognition, its box in
    /// drawing units. A word glued to its number gets its space back
    /// ("Keller2" → "Keller 2").
    pub fn add_read_text(&mut self, text: &str, bbox: (f64, f64, f64, f64), turn: i32) {
        let t = unglue(text.trim());
        if t.is_empty() {
            return;
        }
        let across = if turn == 0 {
            bbox.3 - bbox.1
        } else {
            bbox.2 - bbox.0
        };
        let mut l = Label::new(t, bbox.0, bbox.3, 0.6 * across, usize::MAX);
        l.bbox = Some(bbox);
        l.turn = turn;
        l.read = true;
        self.texts.push(l);
    }

    /// The dimensions written on the drawing and the scale they give
    /// ([`dims`]); the boxes of their lines (no walls).
    pub fn dimensions(&self) -> PlanDimensions {
        let found = dims::find(self);
        let scale = dims::scale_from(&found);
        let ignore = found.iter().map(|d| d.line_box()).collect();
        PlanDimensions {
            found,
            scale,
            ignore,
        }
    }

    /// Thin lines hidden at first when the drawing has thin and thick ones
    /// (PDF, SVG without classes): the cut is the widest step between the
    /// widths in use (log scale), when the thick lines are a fifth of all
    /// line length or more and the step is at least × 1.4.
    pub(crate) fn auto_hide_thin(&mut self) {
        let mut by_layer: Vec<(f64, f64, usize)> = Vec::new(); // width, length, layer
        for s in &self.segments {
            if self.layers[s.layer].name == "filled areas"
                || self.layers[s.layer].hidden
                || self.layers[s.layer].dashed
            {
                continue;
            }
            let len = ((s.b.0 - s.a.0).powi(2) + (s.b.1 - s.a.1).powi(2)).sqrt();
            match by_layer.iter_mut().find(|x| x.2 == s.layer) {
                Some(x) => x.1 += len,
                None => by_layer.push((s.width, len, s.layer)),
            }
        }
        by_layer.sort_by(|a, b| a.0.total_cmp(&b.0));
        let fills = !self.fills.is_empty();
        if by_layer.len() < 2 {
            return;
        }
        let total: f64 = by_layer.iter().map(|x| x.1).sum();
        let mut best: Option<(usize, f64)> = None;
        for k in 1..by_layer.len() {
            let (lo, hi) = (by_layer[k - 1].0.max(1e-6), by_layer[k].0);
            let step = hi / lo;
            let thick: f64 = by_layer[k..].iter().map(|x| x.1).sum();
            if step >= 1.4 && (thick >= 0.2 * total || fills) && best.is_none_or(|b| step > b.1) {
                best = Some((k, step));
            }
        }
        if let Some((k, _)) = best {
            for x in &by_layer[..k] {
                self.layers[x.2].hidden = true;
            }
        }
    }

    /// Layer visibility at first.
    pub fn default_hidden(&self) -> Vec<bool> {
        self.layers.iter().map(|l| l.hidden).collect()
    }

    /// Extents of what is visible, drawing units: (x0, y0, x1, y1).
    pub fn extents(&self, hidden: &[bool]) -> Option<(f64, f64, f64, f64)> {
        let vis = |l: usize| !hidden.get(l).copied().unwrap_or(false);
        let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut add = |p: (f64, f64)| {
            b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
        };
        for s in self.segments.iter().filter(|s| vis(s.layer)) {
            add(s.a);
            add(s.b);
        }
        for f in self.fills.iter().filter(|f| vis(f.layer)) {
            f.rings.iter().flatten().for_each(|p| add(*p));
        }
        if let Some(i) = &self.ink {
            add((i.frame.0, i.frame.1));
            add((i.frame.2, i.frame.3));
        }
        (b.0 <= b.2).then_some(b)
    }

    /// The scale note on the paper ("M 1:100", "Maßstab 1:50", "Scale 1:200",
    /// "比例 1:100", or a text that is only "1:100"): N of the most frequent.
    pub fn scale_note(&self) -> Option<u32> {
        const WORDS: &[&str] = &[
            "m",
            "m.",
            "maßstab",
            "massstab",
            "scale",
            "échelle",
            "echelle",
            "escala",
            "scala",
            "масштаб",
            "比例",
            "mst",
            "mst.",
        ];
        let mut counts: Vec<(u32, usize)> = Vec::new();
        for t in &self.texts {
            let s = t.text.to_lowercase().replace(['：'], ":");
            let Some(pos) = s.find("1:").or_else(|| s.find("1 :")) else {
                continue;
            };
            let after: String = s[pos..]
                .chars()
                .skip_while(|c| *c != ':')
                .skip(1)
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            let Ok(n) = after.parse::<u32>() else {
                continue;
            };
            // a digit right before the "1" is another number ("11:30")
            if s[..pos].chars().last().is_some_and(|c| c.is_ascii_digit()) {
                continue;
            }
            let before = s[..pos].trim().trim_end_matches(':').trim();
            let word = before.split_whitespace().last().unwrap_or("");
            let named = before.is_empty()
                || WORDS.contains(&word)
                || WORDS.iter().any(|w| before.ends_with(w));
            if named && (1..=5000).contains(&n) {
                match counts.iter_mut().find(|c| c.0 == n) {
                    Some(c) => c.1 += 1,
                    None => counts.push((n, 1)),
                }
            }
        }
        counts.into_iter().max_by_key(|c| c.1).map(|c| c.0)
    }

    /// Metres per drawing unit and where it came from.
    pub fn scale_hint(&self, hidden: &[bool]) -> (Option<f64>, ScaleSource) {
        if let Some((m, sym)) = self.units {
            return (Some(m), ScaleSource::Units(sym));
        }
        if let (Some(mm), Some(n)) = (self.paper_mm, self.scale_note()) {
            return (Some(mm * n as f64 / 1000.0), ScaleSource::Note(n));
        }
        if self.source == Source::Dxf {
            // no units: a building is 5–500 m; mm when it measures
            // thousands, cm hundreds, else m
            if let Some((x0, y0, x1, y1)) = self.extents(hidden) {
                let size = (x1 - x0).max(y1 - y0);
                let (m, sym) = if size > 3000.0 {
                    (0.001, "mm")
                } else if size > 400.0 {
                    (0.01, "cm")
                } else {
                    (1.0, "m")
                };
                return (Some(m), ScaleSource::Assumed(sym));
            }
        }
        (None, ScaleSource::Unknown)
    }

    /// The walls' dominant direction, degrees in (−45, 45]: turning the
    /// drawing by minus this puts them on the axes. Length-weighted angles
    /// modulo 90° in ½° bins, refined around the fullest bin.
    pub fn dominant_angle(&self, hidden: &[bool]) -> Option<f64> {
        let vis = |l: usize| !hidden.get(l).copied().unwrap_or(false);
        let mut bins = [0.0f64; 180];
        let mut items: Vec<(f64, f64)> = Vec::new();
        for s in self.segments.iter().filter(|s| vis(s.layer)) {
            let (dx, dy) = (s.b.0 - s.a.0, s.b.1 - s.a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len <= 0.0 {
                continue;
            }
            let a = dy.atan2(dx).to_degrees().rem_euclid(90.0);
            bins[((a * 2.0) as usize).min(179)] += len;
            items.push((a, len));
        }
        let (k, best) = bins.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
        if *best <= 0.0 {
            return None;
        }
        let centre = (k as f64 + 0.5) / 2.0;
        // circular mean (period 90°) of the angles within 1° of it
        let (mut sx, mut sy) = (0.0, 0.0);
        for (a, len) in items {
            let d = ((a - centre + 45.0).rem_euclid(90.0)) - 45.0;
            if d.abs() <= 1.0 {
                let t = (a * 4.0).to_radians();
                sx += len * t.cos();
                sy += len * t.sin();
            }
        }
        let mean = sy.atan2(sx).to_degrees() / 4.0;
        let a = mean.rem_euclid(90.0);
        Some(if a > 45.0 { a - 90.0 } else { a })
    }
}

/// The picture of a scanned page ([`Drawing::from_pdf_plan_page`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ScanPicture {
    /// RGBA pixels, row by row.
    pub rgba: Vec<u8>,
    pub width: usize,
    pub height: usize,
    /// The page's picture when it is one JPEG (index into the page's
    /// images): its file can be shown as it is.
    pub single_jpeg: Option<usize>,
}

/// RGBA pixels, row by row, with width and height.
pub type Pixels = (Vec<u8>, usize, usize);

/// A picture on a page: RGBA pixels, width, height and its box (drawing
/// units: x0, y0, x1, y1).
pub type PicturePart = (Vec<u8>, usize, usize, (f64, f64, f64, f64));

/// The largest side of a composed scan (pixels).
const SCAN_MAX_SIDE: f64 = 6000.0;

/// Pictures of one scan stored in parts (RGBA pixels, width, height, box in
/// drawing units) as one picture over their boxes, at the finest
/// resolution among them (at most 6000 pixels a side), white where none
/// is. One part is given back as it is.
pub fn compose_pictures(mut parts: Vec<PicturePart>) -> Option<PicturePart> {
    parts.retain(|p| p.1 > 0 && p.2 > 0 && p.0.len() >= p.1 * p.2 * 4);
    if parts.len() <= 1 {
        return parts.pop();
    }
    let norm = |f: (f64, f64, f64, f64)| (f.0.min(f.2), f.1.min(f.3), f.0.max(f.2), f.1.max(f.3));
    let frame = parts
        .iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
            let f = norm(p.3);
            (b.0.min(f.0), b.1.min(f.1), b.2.max(f.2), b.3.max(f.3))
        });
    let (fw, fh) = (frame.2 - frame.0, frame.3 - frame.1);
    if fw <= 0.0 || fh <= 0.0 {
        return None;
    }
    // pixels per drawing unit: the finest part's
    let mut ppu = parts
        .iter()
        .map(|p| {
            let f = norm(p.3);
            (p.1 as f64 / (f.2 - f.0).max(1e-9)).max(p.2 as f64 / (f.3 - f.1).max(1e-9))
        })
        .fold(0.0, f64::max);
    ppu = ppu.min(SCAN_MAX_SIDE / fw.max(fh));
    let (w, h) = (
        (fw * ppu).round().max(1.0) as usize,
        (fh * ppu).round().max(1.0) as usize,
    );
    let mut out = vec![255u8; w * h * 4];
    for (rgba, pw, ph, f) in &parts {
        let f = norm(*f);
        let (x0, x1) = (
            ((f.0 - frame.0) * ppu) as usize,
            (((f.2 - frame.0) * ppu).ceil() as usize).min(w),
        );
        let (y0, y1) = (
            ((f.1 - frame.1) * ppu) as usize,
            (((f.3 - frame.1) * ppu).ceil() as usize).min(h),
        );
        for y in y0..y1 {
            let v = (((y as f64 + 0.5) / ppu + frame.1 - f.1) / (f.3 - f.1) * *ph as f64) as usize;
            if v >= *ph {
                continue;
            }
            for x in x0..x1 {
                let u =
                    (((x as f64 + 0.5) / ppu + frame.0 - f.0) / (f.2 - f.0) * *pw as f64) as usize;
                if u >= *pw {
                    continue;
                }
                let (s, o) = ((v * pw + u) * 4, (y * w + x) * 4);
                out[o..o + 4].copy_from_slice(&rgba[s..s + 4]);
            }
        }
    }
    Some((out, w, h, frame))
}

/// How a plan is shown at first ([`Drawing::first_look`]).
#[derive(Debug, Clone, PartialEq)]
pub struct FirstLook {
    /// Layers hidden at first.
    pub hidden: Vec<bool>,
    /// Where the scale came from ([`ScaleSource::Unknown`]: a guess the user
    /// corrects).
    pub source: ScaleSource,
    /// Scale, the walls turned onto the axes, what is visible from 0, 0.
    pub placement: Placement,
}

impl Drawing {
    /// The plan as it is shown at first: its scale (else a guess: a sheet at
    /// 1:100, a picture 30 m wide), turned to its walls, fitted to 0, 0.
    pub fn first_look(&self) -> FirstLook {
        let hidden = self.default_hidden();
        let (hint, source) = self.scale_hint(&hidden);
        let scale = hint.unwrap_or_else(|| match (self.paper_mm, self.extents(&hidden)) {
            (Some(mm), _) => mm * 0.1,
            (None, Some((x0, _, x1, _))) => 30.0 / (x1 - x0).max(1.0),
            _ => 1.0,
        });
        let angle = self.dominant_angle(&hidden).unwrap_or(0.0);
        let rotation = if angle.abs() > 0.3 { -angle } else { 0.0 };
        FirstLook {
            placement: Placement::fit(self, &hidden, scale, rotation),
            hidden,
            source,
        }
    }
}

/// What [`Drawing::dimensions`] finds.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanDimensions {
    pub found: Vec<dims::Dimension>,
    pub scale: Option<dims::DimensionScale>,
    /// The dimension lines' boxes (drawing units): no walls
    /// (`FindSettings::ignore`).
    pub ignore: Vec<(f64, f64, f64, f64)>,
}

/// Grey printed as dots: of the dark pixels (a sample of them), more than
/// a third have at most one dark neighbour.
fn dithered(dark: &[bool], w: usize, h: usize) -> bool {
    if w < 3 || h < 3 {
        return false;
    }
    let (mut n, mut lone) = (0usize, 0usize);
    let step = (w * h / 200_000).max(1);
    let mut i = w + 1;
    while i < w * (h - 1) - 1 {
        if dark[i] && !i.is_multiple_of(w) && i % w != w - 1 {
            n += 1;
            let around = [i - 1, i + 1, i - w, i + w]
                .iter()
                .filter(|&&j| dark[j])
                .count();
            if around <= 1 {
                lone += 1;
            }
        }
        i += step;
    }
    n >= 100 && 3 * lone > n
}

/// "Keller2" → "Keller 2": three or more letters glued to a number at the
/// end of a recognised word.
fn unglue(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let digits = c.iter().rev().take_while(|c| c.is_ascii_digit()).count();
    let k = c.len() - digits;
    if digits > 0
        && digits <= 3
        && k >= 3
        && c[k - 3..k]
            .iter()
            .all(|c| c.is_alphabetic() && !c.is_ascii_digit())
    {
        format!(
            "{} {}",
            c[..k].iter().collect::<String>(),
            c[k..].iter().collect::<String>()
        )
    } else {
        t.to_string()
    }
}

/// From drawing units to floor metres: scale, turn, shift. x east, y south.
/// A drawing that is not to scale (a sketch, a picture drawn with an office
/// program) can be stretched piece by piece along each axis to its written
/// dimensions ([`dims::Stretch`]): that replaces the scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// The scale; with a stretch, its mean (line widths, text sizes).
    pub metres_per_unit: f64,
    /// Degrees; positive turns clockwise on screen (y down).
    pub rotation_deg: f64,
    pub offset: (f64, f64),
    pub stretch: Option<dims::Stretch>,
}

impl Placement {
    /// A plain placement (one scale).
    pub fn new(metres_per_unit: f64, rotation_deg: f64, offset: (f64, f64)) -> Self {
        Self {
            metres_per_unit,
            rotation_deg,
            offset,
            stretch: None,
        }
    }

    pub fn apply(&self, p: (f64, f64)) -> (f64, f64) {
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        let (x, y) = match &self.stretch {
            Some(st) => (st.x.metres(p.0), st.y.metres(p.1)),
            None => (p.0 * self.metres_per_unit, p.1 * self.metres_per_unit),
        };
        (x * c - y * s + self.offset.0, x * s + y * c + self.offset.1)
    }

    pub fn invert(&self, q: (f64, f64)) -> (f64, f64) {
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        let (x, y) = (q.0 - self.offset.0, q.1 - self.offset.1);
        let (u, v) = (x * c + y * s, -x * s + y * c);
        match &self.stretch {
            Some(st) => (st.x.units(u), st.y.units(v)),
            None => (u / self.metres_per_unit, v / self.metres_per_unit),
        }
    }

    /// Scale and turn, shifted so what is visible starts at 0, 0.
    pub fn fit(d: &Drawing, hidden: &[bool], metres_per_unit: f64, rotation_deg: f64) -> Self {
        Self::fit_with(d, hidden, metres_per_unit, rotation_deg, None)
    }

    /// [`Placement::fit`] with a stretch (which then gives the scale).
    pub fn fit_with(
        d: &Drawing,
        hidden: &[bool],
        metres_per_unit: f64,
        rotation_deg: f64,
        stretch: Option<dims::Stretch>,
    ) -> Self {
        let mut p = Placement {
            metres_per_unit: stretch.as_ref().map_or(metres_per_unit, |s| s.mean()),
            rotation_deg,
            offset: (0.0, 0.0),
            stretch,
        };
        if let Some((x0, y0, x1, y1)) = d.extents(hidden) {
            let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|c| p.apply(c));
            let mx = corners.iter().map(|c| c.0).fold(f64::MAX, f64::min);
            let my = corners.iter().map(|c| c.1).fold(f64::MAX, f64::min);
            p.offset = (-mx, -my);
        }
        p
    }
}

/// Metres per unit from two points of a known distance (drawing units).
pub fn scale_from_points(a: (f64, f64), b: (f64, f64), metres: f64) -> Option<f64> {
    let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    (d > 0.0 && metres > 0.0).then(|| metres / d)
}

/// The drawing as SVG elements in floor metres (one path per layer; fills
/// filled; texts), for an underlay. `stroke` is the line colour.
pub fn underlay_svg(d: &Drawing, pl: &Placement, hidden: &[bool], stroke: &str) -> String {
    let mut out = String::new();
    let vis = |l: usize| !hidden.get(l).copied().unwrap_or(false);
    let f = |v: f64| format!("{:.3}", v);
    for (li, _) in d.layers.iter().enumerate().filter(|(i, _)| vis(*i)) {
        let mut path = String::new();
        let mut width = 0.0f64;
        for s in d.segments.iter().filter(|s| s.layer == li) {
            let (a, b) = (pl.apply(s.a), pl.apply(s.b));
            path.push_str(&format!("M{} {}L{} {}", f(a.0), f(a.1), f(b.0), f(b.1)));
            width = width.max(s.width * pl.metres_per_unit);
        }
        if !path.is_empty() {
            out.push_str(&format!(
                "<path d=\"{path}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\" stroke-linecap=\"round\" vector-effect=\"non-scaling-stroke\"/>",
                if width > 0.0 { 1.2 } else { 0.8 }
            ));
        }
        let mut fills = String::new();
        for fl in d.fills.iter().filter(|x| x.layer == li) {
            for ring in &fl.rings {
                for (k, p) in ring.iter().enumerate() {
                    let q = pl.apply(*p);
                    fills.push_str(&format!(
                        "{}{} {}",
                        if k == 0 { "M" } else { "L" },
                        f(q.0),
                        f(q.1)
                    ));
                }
                fills.push('Z');
            }
        }
        if !fills.is_empty() {
            out.push_str(&format!(
                "<path d=\"{fills}\" fill=\"{stroke}\" fill-opacity=\"0.35\" fill-rule=\"evenodd\" stroke=\"none\"/>"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_notes() {
        let mut d = Drawing::empty(Source::Pdf);
        let note = |d: &mut Drawing, t: &str| d.texts.push(Label::new(t.into(), 0.0, 0.0, 1.0, 0));
        note(&mut d, "Treffen 11:30");
        note(&mut d, "Plan-Nr. 1:2 B");
        assert_eq!(d.scale_note(), None);
        note(&mut d, "M 1:100");
        note(&mut d, "Maßstab 1 : 100");
        note(&mut d, "Detail M 1:20");
        assert_eq!(d.scale_note(), Some(100));
        let mut e = Drawing::empty(Source::Pdf);
        note(&mut e, "比例 1:50");
        assert_eq!(e.scale_note(), Some(50));
    }

    #[test]
    fn placement_round_trip_and_alignment() {
        let p = Placement::new(0.001, -17.0, (3.0, 4.0));
        let q = p.apply((1500.0, -250.0));
        let back = p.invert(q);
        assert!((back.0 - 1500.0).abs() < 1e-9 && (back.1 + 250.0).abs() < 1e-9);
        let mut d = Drawing::empty(Source::Dxf);
        let l = d.layer("A-WALL");
        let a = 17f64.to_radians();
        for k in 0..10 {
            let len = 1000.0 + 100.0 * k as f64;
            let dir = if k % 2 == 0 {
                (a.cos(), a.sin())
            } else {
                (-a.sin(), a.cos())
            };
            d.polyline(&[(0.0, 0.0), (dir.0 * len, dir.1 * len)], false, l, 0.0);
        }
        let ang = d.dominant_angle(&d.default_hidden()).unwrap();
        assert!((ang - 17.0).abs() < 0.05, "{ang}");
    }

    #[test]
    fn read_texts_unglued() {
        assert_eq!(unglue("Keller2"), "Keller 2");
        assert_eq!(unglue("Raum12"), "Raum 12");
        assert_eq!(unglue("Keller 1"), "Keller 1");
        assert_eq!(unglue("2,97"), "2,97");
        assert_eq!(unglue("R9"), "R9");
        assert_eq!(unglue("EG"), "EG");
    }

    #[test]
    fn layer_names() {
        for n in [
            "A-DIMS",
            "Bemaßung",
            "MÖBEL",
            "A-DOOR",
            "Türen",
            "TREPPE",
            "Schraffur",
            "A-ANNO",
            "Achsen",
            "0-Text",
            "楼梯",
        ] {
            assert!(hidden_by_name(n), "{n}");
        }
        for n in [
            "A-WALL",
            "Wände",
            "Fenster",
            "A-GLAZ",
            "WALLS",
            "Stützen",
            "0",
            "Fassade",
            "Dachschräge",
        ] {
            assert!(!hidden_by_name(n), "{n}");
        }
    }
}
