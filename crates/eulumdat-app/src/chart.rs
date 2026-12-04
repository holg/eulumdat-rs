//! A spectrum from a chart (moved from the web's chart dialog): a datasheet
//! PDF's page drawn from its own items, the curves in a box offered by
//! colour (vector paths exact, embedded pictures by pixel colour) and
//! sampled at 1 nm on the axis its numbers give; or a picture of a chart
//! traced by the detector of `eulumdat_digitize` from its first and last
//! tick, a clicked curve followed from the click. The result is a relative
//! spectrum (peak 1) with its peaks, written as IES TM-27 `.spdx` or `.spd`.
//! Pictures are decoded with the image crate, so every shell reads them the
//! same way.

use std::sync::Arc;

use eulumdat_digitize::chart::{
    follow_raster, raster_candidates, sample_raster, sample_vector, Axis, Calibration, Candidate,
    CurveSource, PlacedImage, Rect, Sampled,
};
use eulumdat_digitize::pdf::{ImageData, ImageItem, MaskData, PageItems, Painted};
use eulumdat_digitize::{digitize, CurveMode, ImageRef, Options};

use crate::ui::fill;

/// How near a pixel's colour must be to a curve's (RGB distance).
pub const COLOUR_TOLERANCE: f64 = 60.0;

/// A traced spectrum, ready for its files.
#[derive(Clone, Debug, PartialEq)]
pub struct Traced {
    pub wavelengths: Vec<f64>,
    pub values: Vec<f64>,
    /// "picture of the curve" / "drawn curve (exact)".
    pub origin: String,
    pub summary: String,
    pub peaks: String,
    pub notes: Vec<String>,
}

/// A page picture decoded for sampling (RGBA, flips and soft mask applied).
#[derive(Clone, Debug, PartialEq)]
pub struct Decoded {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// A file's name without its ending.
pub fn file_stem(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(s, _)| s.to_string())
        .unwrap_or_else(|| name.to_string())
}

/// A name usable as a file name.
pub fn safe_file_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let t = t.trim_matches('_').to_string();
    if t.is_empty() {
        "spectrum".into()
    } else {
        t
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The page drawn from its items (pictures, paths, text) as SVG, in page
/// points (`urls`: each picture as a data URL, when decoded).
pub fn page_svg(items: &PageItems, urls: &[Option<String>]) -> String {
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.2} {h:.2}" width="{w:.2}" height="{h:.2}"><rect width="{w:.2}" height="{h:.2}" fill="#fff"/>"##,
        w = items.width,
        h = items.height
    );
    // paths and pictures in the page's painting order (a cell background
    // painted after a picture would otherwise hide it, or the other way round)
    let order: Vec<Painted> = if items.order.is_empty() {
        (0..items.images.len())
            .map(Painted::Image)
            .chain((0..items.paths.len()).map(Painted::Path))
            .collect()
    } else {
        items.order.clone()
    };
    for item in order {
        match item {
            Painted::Image(i) => {
                if let (Some(im), Some(Some(u))) = (items.images.get(i), urls.get(i)) {
                    s.push_str(&format!(
                        r##"<image x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" preserveAspectRatio="none" href="{}"/>"##,
                        im.x0,
                        im.y0,
                        im.x1 - im.x0,
                        im.y1 - im.y0,
                        u
                    ));
                }
            }
            Painted::Path(i) => {
                let Some(p) = items.paths.get(i) else {
                    continue;
                };
                let mut d = String::new();
                for sp in &p.subpaths {
                    for (i, (x, y)) in sp.iter().enumerate() {
                        d.push_str(&format!("{}{x:.2} {y:.2}", if i == 0 { "M" } else { "L" }));
                    }
                }
                if d.is_empty() {
                    continue;
                }
                let fill = p.fill.map(hex).unwrap_or_else(|| "none".into());
                let stroke = p.stroke.map(hex).unwrap_or_else(|| "none".into());
                s.push_str(&format!(
                    r##"<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{:.2}"/>"##,
                    p.width.max(0.3)
                ));
            }
        }
    }
    for t in &items.texts {
        // not the PDF's font: the text squeezed or stretched to its width
        let fit = if t.width > 0.3 * t.size {
            format!(
                r#" textLength="{:.2}" lengthAdjust="spacingAndGlyphs""#,
                t.width
            )
        } else {
            String::new()
        };
        s.push_str(&format!(
            r##"<text x="{:.2}" y="{:.2}" font-size="{:.2}" fill="#222" font-family="sans-serif"{fit}>{}</text>"##,
            t.x,
            t.y,
            t.size,
            esc(&t.text)
        ));
    }
    s.push_str("</svg>");
    s
}

/// Flip RGBA rows / columns in place.
fn flip(rgba: &mut [u8], w: usize, h: usize, flip_x: bool, flip_y: bool) {
    if flip_y {
        for y in 0..h / 2 {
            for x in 0..w * 4 {
                rgba.swap(y * w * 4 + x, (h - 1 - y) * w * 4 + x);
            }
        }
    }
    if flip_x {
        for y in 0..h {
            for x in 0..w / 2 {
                for c in 0..4 {
                    rgba.swap((y * w + x) * 4 + c, (y * w + (w - 1 - x)) * 4 + c);
                }
            }
        }
    }
}

/// A picture file's pixels (straight RGBA), at most `max` pixels a side.
pub fn decode_picture(bytes: &[u8], max: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let picture = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let picture = if picture.width().max(picture.height()) > max {
        picture.resize(max, max, image::imageops::FilterType::Triangle)
    } else {
        picture
    };
    let rgba = picture.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((w, h, rgba.into_raw()))
}

/// RGBA pixels as a PNG data URL.
pub fn png_url(w: u32, h: u32, rgba: &[u8]) -> Option<String> {
    use base64::Engine as _;
    use image::ImageEncoder as _;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(rgba, w, h, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

/// A page's picture decoded: its pixels (flips and soft mask applied) and a
/// data URL to draw it with.
pub fn decode_page_image(im: &ImageItem) -> Option<(Decoded, String)> {
    let (w, h, mut rgba) = match &im.data {
        ImageData::Jpeg(bytes) => decode_picture(bytes, 4096).ok()?,
        ImageData::Rgb(rgb) => {
            let rgba: Vec<u8> = rgb
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect();
            (im.width, im.height, rgba)
        }
        ImageData::Unsupported(_) => return None,
    };
    if (w as usize) * (h as usize) * 4 != rgba.len() {
        return None;
    }
    // soft mask → alpha (nearest neighbour when the sizes differ)
    let mask: Option<(u32, u32, Vec<u8>)> = match &im.mask {
        Some(MaskData::Gray {
            width,
            height,
            data,
        }) => Some((*width, *height, data.clone())),
        Some(MaskData::Jpeg(bytes)) => decode_picture(bytes, 4096)
            .ok()
            .map(|(mw, mh, px)| (mw, mh, px.as_chunks::<4>().0.iter().map(|p| p[0]).collect())),
        None => None,
    };
    if let Some((mw, mh, m)) = mask.filter(|m| m.0 > 0 && m.1 > 0) {
        for y in 0..h {
            for x in 0..w {
                let mx = (u64::from(x) * u64::from(mw) / u64::from(w)) as usize;
                let my = (u64::from(y) * u64::from(mh) / u64::from(h)) as usize;
                if let Some(a) = m.get(my * mw as usize + mx) {
                    rgba[(y * w + x) as usize * 4 + 3] = *a;
                }
            }
        }
    }
    flip(&mut rgba, w as usize, h as usize, im.flip_x, im.flip_y);
    let url = match (&im.data, im.mask.is_none() && !im.flip_x && !im.flip_y) {
        (ImageData::Jpeg(bytes), true) => {
            use base64::Engine as _;
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        }
        _ => png_url(w, h, &rgba)?,
    };
    Some((
        Decoded {
            width: w as usize,
            height: h as usize,
            rgba,
        },
        url,
    ))
}

/// A decoded page picture placed on the page.
pub fn placed<'a>(im: &ImageItem, d: &'a Decoded) -> PlacedImage<'a> {
    PlacedImage {
        x0: im.x0,
        y0: im.y0,
        x1: im.x1,
        y1: im.y1,
        width: d.width,
        height: d.height,
        rgba: &d.rgba,
    }
}

/// Curve colours of the page's pictures overlapping the box.
pub fn image_candidates(it: &PageItems, dec: &[Option<Arc<Decoded>>], r: Rect) -> Vec<Candidate> {
    let mut c = Vec::new();
    for (i, im) in it.images.iter().enumerate() {
        let overlaps = im.x1 > r.x0 && im.x0 < r.x1 && im.y1 > r.y0 && im.y0 < r.y1;
        if let (true, Some(Some(d))) = (overlaps, dec.get(i)) {
            c.extend(raster_candidates(&placed(im, d), i, r));
        }
    }
    c
}

/// The candidate a click at `(x, y)` (page points) means: a vector curve
/// passing within 4 pt, else the colour of the picture pixel under it (the
/// nearest raster candidate colour). `true` when it was found by the pixel
/// (the click then also says where to follow the curve from).
pub fn nearest_candidate(
    cands: &[Candidate],
    x: f64,
    y: f64,
    it: Option<&PageItems>,
    dec: &[Option<Arc<Decoded>>],
) -> Option<(usize, bool)> {
    let near = cands.iter().position(|c| match &c.source {
        CurveSource::Vector(lines) => lines
            .iter()
            .flatten()
            .any(|p| (p.0 - x).hypot(p.1 - y) < 4.0),
        _ => false,
    });
    if let Some(k) = near {
        return Some((k, false));
    }
    let it = it?;
    for (i, im) in it.images.iter().enumerate() {
        if x < im.x0 || x > im.x1 || y < im.y0 || y > im.y1 {
            continue;
        }
        let d = dec.get(i).cloned().flatten()?;
        let px = ((x - im.x0) / (im.x1 - im.x0) * d.width as f64) as usize;
        let py = ((y - im.y0) / (im.y1 - im.y0) * d.height as f64) as usize;
        let o = (py.min(d.height - 1) * d.width + px.min(d.width - 1)) * 4;
        let c = [d.rgba[o], d.rgba[o + 1], d.rgba[o + 2]];
        return cands
            .iter()
            .enumerate()
            .filter(|(_, k)| matches!(k.source, CurveSource::Raster { .. }))
            .map(|(k, cand)| {
                let dd = (0..3)
                    .map(|j| (f64::from(cand.colour[j]) - f64::from(c[j])).powi(2))
                    .sum::<f64>()
                    .sqrt();
                (k, dd)
            })
            .filter(|(_, dd)| *dd < 70.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| (k, true));
    }
    None
}

/// Only the wavelengths the axis covers (a picture may reach past its last
/// tick, a box past the outermost number); peak 1 again.
pub fn clip(s: Sampled, lo: f64, hi: f64) -> Sampled {
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    let keep: Vec<(f64, f64)> = s
        .wavelengths
        .iter()
        .zip(&s.values)
        .filter(|(w, _)| **w >= lo - 1e-9 && **w <= hi + 1e-9)
        .map(|(w, v)| (*w, *v))
        .collect();
    let peak = keep.iter().map(|k| k.1).fold(0.0, f64::max);
    if keep.len() < 2 || peak <= 0.0 {
        return s;
    }
    Sampled {
        wavelengths: keep.iter().map(|k| k.0).collect(),
        values: keep.iter().map(|k| k.1 / peak).collect(),
        gaps_nm: s.gaps_nm,
    }
}

/// A sampled curve as the result shown.
pub fn traced_from(s: &Sampled, origin: String, t: &eulumdat_i18n::UiDigitize) -> Traced {
    let peaks = eulumdat_digitize::peaks_of(&s.wavelengths, &s.values);
    let mut notes = Vec::new();
    if s.gaps_nm > 0 {
        notes.push(fill(&t.gaps, &[("{n}", s.gaps_nm.to_string())]));
    }
    Traced {
        summary: fill(
            &t.summary,
            &[
                ("{n}", s.wavelengths.len().to_string()),
                (
                    "{from}",
                    format!("{:.0}", s.wavelengths.first().copied().unwrap_or(0.0)),
                ),
                (
                    "{to}",
                    format!("{:.0}", s.wavelengths.last().copied().unwrap_or(0.0)),
                ),
                ("{kind}", origin.clone()),
            ],
        ),
        peaks: eulumdat_digitize::peak_list(&peaks),
        wavelengths: s.wavelengths.clone(),
        values: s.values.clone(),
        origin,
        notes,
    }
}

/// The calibration from the box edges' wavelengths (no axis numbers).
pub fn edges_calibration(r: Rect, left: f64, right: f64) -> Option<Calibration> {
    if right <= left {
        return None;
    }
    let (axis, _) = Axis::fit(&[(r.x0, left), (r.x1, right)])?;
    Some(Calibration {
        x: axis,
        y: None,
        x_labels: Vec::new(),
        y_labels: Vec::new(),
        x_residual: 0.0,
    })
}

/// The chosen curve of a PDF page sampled at 1 nm (`seed`: where the user
/// clicked on a picture's curve: it is followed from there), cut to the
/// axis. `None`: nothing to sample.
pub fn sample_page(
    items: &PageItems,
    decoded: &[Option<Arc<Decoded>>],
    cand: &Candidate,
    cal: &Calibration,
    r: Rect,
    seed: Option<(f64, f64)>,
    t: &eulumdat_i18n::UiDigitize,
) -> Option<Traced> {
    let (s, origin) = match &cand.source {
        CurveSource::Vector(lines) => (sample_vector(lines, cal, r)?, t.kind_vector.clone()),
        CurveSource::Raster { image } => {
            let im = items.images.get(*image)?;
            let d = decoded.get(*image).cloned().flatten()?;
            let p = placed(im, &d);
            let clicked =
                seed.filter(|(x, y)| *x >= im.x0 && *x <= im.x1 && *y >= im.y0 && *y <= im.y1);
            let s = match clicked {
                Some(sd) => follow_raster(&p, cand.colour, COLOUR_TOLERANCE, sd, cal, r),
                None => sample_raster(&p, cand.colour, COLOUR_TOLERANCE, cal, r),
            }?;
            (s, t.kind_raster.clone())
        }
    };
    // the outermost numbers (or the box edges) bound the axis
    let (lo, hi) = match (cal.x_labels.first(), cal.x_labels.last()) {
        (Some(a), Some(b)) => (a.1, b.1),
        _ => (cal.x.value(r.x0), cal.x.value(r.x1)),
    };
    Some(traced_from(&clip(s, lo, hi), origin, t))
}

/// The part of an RGBA picture inside `crop` (a box of 20 px or more),
/// else all of it: `(x0, y0, width, height, pixels)`.
pub fn crop_rgba(
    w: usize,
    h: usize,
    rgba: &[u8],
    crop: Option<Rect>,
) -> (usize, usize, usize, usize, Vec<u8>) {
    if let Some(r) = crop.filter(|r| r.width() >= 20.0 && r.height() >= 20.0) {
        let x0 = r.x0.max(0.0) as usize;
        let y0 = r.y0.max(0.0) as usize;
        let cw = (r.x1.min(w as f64) as usize).saturating_sub(x0);
        let ch = (r.y1.min(h as f64) as usize).saturating_sub(y0);
        let mut b = Vec::with_capacity(cw * ch * 4);
        for y in y0..y0 + ch {
            b.extend_from_slice(&rgba[(y * w + x0) * 4..(y * w + x0 + cw) * 4]);
        }
        (x0, y0, cw, ch, b)
    } else {
        (0, 0, w, h, rgba.to_vec())
    }
}

/// What a picture is traced with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureTrace {
    pub first: f64,
    pub last: f64,
    pub mode: CurveMode,
    pub colour: Option<[u8; 3]>,
    /// Where the curve was clicked (picture pixels).
    pub seed: Option<(f64, f64)>,
    pub crop: Option<Rect>,
}

/// Trace a picture (only `crop` when given) with the detector of
/// `eulumdat_digitize`; a curve clicked in a chart of several is followed
/// from the click on the detector's axes.
pub fn trace_picture(
    w: usize,
    h: usize,
    rgba: &[u8],
    p: &PictureTrace,
    t: &eulumdat_i18n::UiDigitize,
) -> Result<Traced, String> {
    if p.last <= p.first {
        return Err(format!("{} > {}", t.last_tick, t.first_tick));
    }
    let (x0, y0, cw, ch, buf) = crop_rgba(w, h, rgba, p.crop);
    let img = ImageRef::new(cw, ch, 4, &buf).map_err(|e| e.to_string())?;
    let opts = Options {
        x_range: Some((p.first, p.last)),
        mode: p.mode,
        fill_color: p.colour,
        ..Options::default()
    };
    let d = digitize(img, &opts).map_err(|e| e.to_string())?;
    let crop = Rect::new((x0 as f64, y0 as f64), ((x0 + cw) as f64, (y0 + ch) as f64));
    let followed = (|| {
        // a spectrum-coloured fill: one colour names none of it
        if d.calibration.spectrum_fill {
            return None;
        }
        let (c, sd) = (p.colour?, p.seed?);
        let cal = &d.calibration;
        let pts: Vec<(f64, f64)> = cal
            .x_points
            .iter()
            .map(|(px, nm)| (px + crop.x0, *nm))
            .collect();
        let (axis, _) = Axis::fit(&pts)?;
        let cal2 = Calibration {
            x: axis,
            y: None,
            x_labels: Vec::new(),
            y_labels: Vec::new(),
            x_residual: cal.x_residual,
        };
        let plot = Rect {
            x0: crop.x0 + cal.y_axis_cols.1 as f64 + 1.0,
            y0: crop.y0,
            x1: crop.x1,
            y1: crop.y0 + cal.x_axis_rows.0 as f64,
        };
        let picture = PlacedImage {
            x0: 0.0,
            y0: 0.0,
            x1: w as f64,
            y1: h as f64,
            width: w,
            height: h,
            rgba,
        };
        follow_raster(&picture, c, COLOUR_TOLERANCE, sd, &cal2, plot)
    })();
    let s = clip(
        followed.unwrap_or_else(|| Sampled {
            wavelengths: d.wavelengths.clone(),
            values: d.values.clone(),
            gaps_nm: 0,
        }),
        p.first,
        p.last,
    );
    let mut tr = traced_from(&s, t.kind_raster.clone(), t);
    tr.notes.extend(d.warnings.clone());
    Ok(tr)
}

/// The coloured pixel nearest to a click on a picture (a more saturated
/// neighbour may belong to another curve).
pub fn colour_at(w: usize, h: usize, rgba: &[u8], x: f64, y: f64) -> Option<[u8; 3]> {
    let mut best: Option<([u8; 3], i64)> = None;
    for dy in -3i64..=3 {
        for dx in -3i64..=3 {
            let (px, py) = (x as i64 + dx, y as i64 + dy);
            if px < 0 || py < 0 || px >= w as i64 || py >= h as i64 {
                continue;
            }
            let o = (py as usize * w + px as usize) * 4;
            let c = [rgba[o], rgba[o + 1], rgba[o + 2]];
            let (max, min) = (
                c.iter().copied().max().unwrap_or(0),
                c.iter().copied().min().unwrap_or(0),
            );
            // grey and white are no curve
            if i64::from(max) - i64::from(min) < 40 {
                continue;
            }
            let d = dx * dx + dy * dy;
            if best.is_none_or(|b| d < b.1) {
                best = Some((c, d));
            }
        }
    }
    best.map(|b| b.0)
}

/// The tick values of a picture's x axis (in `crop`) from its labels, read
/// by text recognition and fitted to an evenly stepped scale.
pub fn read_axis_ticks(
    ocr: &eulumdat_digitize::ocr::Ocr,
    w: usize,
    h: usize,
    rgba: &[u8],
    crop: Option<Rect>,
) -> Result<Option<eulumdat_digitize::TickReading>, String> {
    let (_, _, cw, ch, buf) = crop_rgba(w, h, rgba, crop);
    let img = ImageRef::new(cw, ch, 4, &buf).map_err(|e| e.to_string())?;
    let Ok(scale) = eulumdat_digitize::x_scale(img, &Options::default()) else {
        return Ok(None);
    };
    let pic = eulumdat_digitize::ocr::Picture {
        data: &buf,
        width: cw,
        height: ch,
        channels: 4,
    };
    let mut texts = Vec::new();
    for l in &scale.labels {
        let read =
            ocr.read_number_all(pic, (l.x0 as f32, l.y0 as f32, l.x1 as f32, l.y1 as f32))?;
        texts.push(read.into_iter().map(|(t, _)| t).collect::<Vec<_>>());
    }
    Ok(eulumdat_digitize::ticks_from_readings(&scale, &texts))
}

/// IES TM-27 `.spdx` of the traced spectrum (`today`: `YYYY-MM-DD`).
pub fn spdx_text(
    t: &Traced,
    name: &str,
    manufacturer: &str,
    source: &str,
    today: Option<String>,
) -> Option<String> {
    use eulumdat::atla::{Emitter, LuminaireOpticalData, SpectralDistribution, SpectralUnits};
    let mut doc = LuminaireOpticalData::default();
    doc.header.description = Some(name.to_string());
    doc.header.manufacturer =
        (!manufacturer.trim().is_empty()).then(|| manufacturer.trim().to_string());
    doc.header.laboratory = Some(format!(
        "Digitized from {} with Candelabra (candelabra.eu); relative spectrum (peak 1), not a measurement",
        if source.trim().is_empty() {
            "a chart"
        } else {
            source.trim()
        }
    ));
    doc.header.report_number = (!source.trim().is_empty()).then(|| source.trim().to_string());
    doc.header.document_creator = Some("Candelabra (candelabra.eu)".into());
    doc.emitters.push(Emitter {
        description: Some(name.to_string()),
        spectral_distribution: Some(SpectralDistribution {
            wavelengths: t.wavelengths.clone(),
            values: t.values.clone(),
            units: SpectralUnits::Relative,
            ..Default::default()
        }),
        ..Default::default()
    });
    eulumdat::atla::spdx::write(&doc, 0, &eulumdat::atla::spdx::WriteOptions { today })
}

/// The `.spd` text of the traced spectrum.
pub fn spd_text(t: &Traced, name: &str, source: &str) -> String {
    eulumdat_digitize::spd_text(
        name,
        &t.origin,
        (!source.trim().is_empty()).then_some(source.trim()),
        &t.wavelengths,
        &t.values,
    )
}

/// The traced spectrum as a small chart (relative power over the
/// wavelength, 380–780 nm marked), drawn in `currentColor`.
pub fn preview_svg(t: &Traced) -> String {
    let (w, h) = (600.0, 220.0);
    let (x0, x1) = (
        t.wavelengths.first().copied().unwrap_or(380.0).min(380.0),
        t.wavelengths.last().copied().unwrap_or(780.0).max(780.0),
    );
    let sx = |nm: f64| 40.0 + (nm - x0) / (x1 - x0).max(1.0) * (w - 60.0);
    let sy = |v: f64| 10.0 + (1.0 - v.clamp(0.0, 1.0)) * (h - 40.0);
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" font-family="sans-serif" font-size="11">"##
    );
    s.push_str(&format!(
        r##"<path d="M{a:.1} {b:.1}L{c:.1} {b:.1}M{a:.1} {d:.1}L{a:.1} {b:.1}" stroke="currentColor" stroke-opacity="0.5" fill="none"/>"##,
        a = sx(x0),
        b = sy(0.0),
        c = sx(x1),
        d = sy(1.0)
    ));
    let mut nm = (x0 / 100.0).ceil() * 100.0;
    while nm <= x1 {
        s.push_str(&format!(
            r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" fill="currentColor" fill-opacity="0.7">{nm:.0}</text>"##,
            sx(nm),
            h - 12.0
        ));
        nm += 100.0;
    }
    let pts: Vec<String> = t
        .wavelengths
        .iter()
        .zip(&t.values)
        .map(|(nm, v)| format!("{:.1},{:.1}", sx(*nm), sy(*v)))
        .collect();
    if pts.len() > 1 {
        s.push_str(&format!(
            r##"<polyline points="{}" fill="none" stroke="#2563eb" stroke-width="2"/>"##,
            pts.join(" ")
        ));
    }
    s.push_str(&format!(
        r##"<text x="{:.1}" y="{:.1}" text-anchor="end" fill="currentColor" fill-opacity="0.7">nm</text>"##,
        w - 8.0,
        h - 12.0
    ));
    s.push_str("</svg>");
    s
}

/// A digitization to redo: what a spectrum's `# digitize:` line recorded
/// (the project editor's "Digitize again").
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Preset {
    /// 0-based page (PDF).
    pub page: usize,
    pub rect: Option<Rect>,
    pub colour: Option<[u8; 3]>,
    pub seed: Option<(f64, f64)>,
    /// First / last tick wavelength (pictures).
    pub ticks: Option<(f64, f64)>,
}

/// The `# digitize:` line of a spectrum digitized from a project's
/// document: the document item, page, box, colour, click, ticks.
pub fn provenance_line(doc: Option<&str>, p: &Preset) -> String {
    let mut parts = Vec::new();
    if let Some(d) = doc {
        parts.push(format!("doc={d}"));
    }
    parts.push(format!("page={}", p.page + 1));
    if let Some(r) = p.rect {
        parts.push(format!(
            "box={:.2},{:.2},{:.2},{:.2}",
            r.x0, r.y0, r.x1, r.y1
        ));
    }
    if let Some(c) = p.colour {
        parts.push(format!("colour={}", hex(c)));
    }
    if let Some((x, y)) = p.seed {
        parts.push(format!("seed={x:.2},{y:.2}"));
    }
    if let Some((a, b)) = p.ticks {
        parts.push(format!("ticks={a},{b}"));
    }
    format!("# digitize: {}", parts.join("; "))
}

/// The recorded digitization of a spectrum text: its document item and
/// the preset (`None` when the spectrum was not digitized from one).
pub fn provenance(text: &str) -> Option<(Option<String>, Preset)> {
    let line = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("# digitize:"))?;
    let mut doc = None;
    let mut p = Preset::default();
    let nums =
        |v: &str| -> Vec<f64> { v.split(',').filter_map(|x| x.trim().parse().ok()).collect() };
    for part in line.split(';') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        match k.trim() {
            "doc" => doc = Some(v.trim().to_string()),
            "page" => p.page = v.trim().parse::<usize>().unwrap_or(1).saturating_sub(1),
            "box" => {
                let n = nums(v);
                if n.len() == 4 {
                    p.rect = Some(Rect::new((n[0], n[1]), (n[2], n[3])));
                }
            }
            "colour" => {
                let h = v.trim().trim_start_matches('#');
                if h.len() == 6 {
                    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
                    if let (Some(r), Some(g), Some(b)) = (c(0), c(2), c(4)) {
                        p.colour = Some([r, g, b]);
                    }
                }
            }
            "seed" => {
                let n = nums(v);
                if n.len() == 2 {
                    p.seed = Some((n[0], n[1]));
                }
            }
            "ticks" => {
                let n = nums(v);
                if n.len() == 2 {
                    p.ticks = Some((n[0], n[1]));
                }
            }
            _ => {}
        }
    }
    Some((doc, p))
}

/// A spectrum text with its `# digitize:` line put after the comment lines
/// it starts with (an older line replaced).
pub fn with_provenance(text: &str, line: &str) -> String {
    let mut out = String::with_capacity(text.len() + line.len() + 1);
    let mut put = false;
    for l in text.lines() {
        if l.trim().starts_with("# digitize:") {
            continue;
        }
        if !put && !l.trim_start().starts_with('#') {
            out.push_str(line);
            out.push('\n');
            put = true;
        }
        out.push_str(l);
        out.push('\n');
    }
    if !put {
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
