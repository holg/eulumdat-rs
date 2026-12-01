//! "Spectrum from a chart": a picture of a spectrum chart (file or pasted
//! screenshot) or a datasheet PDF becomes a relative spectrum.
//!
//! - Pictures are decoded by the browser (`createImageBitmap` + `<canvas>`);
//!   the user may drag a box (only that part is traced) and click on a curve
//!   to follow its colour; the axes are found by `eulumdat_digitize::digitize`
//!   from the first and last tick wavelength.
//! - PDFs are read by `eulumdat_digitize::pdf` (lopdf): the page is drawn
//!   from its own items, the user drags a box around the chart, its axis
//!   numbers calibrate the axes (`chart::calibrate`), the curves are offered
//!   by colour (vector paths: exact; embedded pictures: by pixel colour) and
//!   the chosen one is sampled at 1 nm.
//!
//! The result is attached to the loaded luminaire, loaded as a spectrum, or
//! downloaded as IES TM-27 `.spdx` / `.spd`, with name, manufacturer and
//! source, marked "digitized, not a measurement". Nothing leaves the browser.
//!
//! "Light distribution" (the dialog's second kind): the same box on a page
//! finds a polar diagram (rings + their numbers) or an intensity chart over
//! the angle (`eulumdat_digitize::ldc`); one or two curves become an LDT
//! (`ldc_digitize.rs`). Pictures: intensity over the angle, from the first
//! and last tick angle.

use super::datasheet_view::{default_choice, extras, DatasheetPanel, LdtExtras};
use super::ldc_digitize::{LdcCurves, LdcFrameLine, LdcPanel, LdcSlots, UnitHint};
use crate::i18n::use_locale;
use eulumdat_digitize::chart::{
    calibrate, follow_raster, raster_candidates, sample_raster, sample_raster_absolute,
    sample_vector, vector_candidates, Axis, Calibration, Candidate, CurveSource, PlacedImage, Rect,
    Sampled,
};
use eulumdat_digitize::datasheet::{Fact, Field};
use eulumdat_digitize::ldc::{self, HalfPlanes, LdcFrame};
use eulumdat_digitize::pdf::{ImageData, MaskData, PageItems, Painted, PdfFile};
use eulumdat_digitize::{digitize, CurveMode, ImageRef, Options};
use leptos::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// Longer image side is downscaled to this many pixels before tracing:
/// plenty for 1 nm resolution and keeps the pass under ~100 ms.
const MAX_SIDE: u32 = 2400;
/// RGB distance that still counts as the chosen curve colour (pictures).
const COLOUR_TOLERANCE: f64 = 60.0;

/// True for file names the browser can decode as raster images.
pub fn is_chart_image(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// True for PDF files (datasheets).
pub fn is_chart_pdf(name: &str) -> bool {
    name.to_lowercase().ends_with(".pdf")
}

/// What the dialog works on.
#[derive(Clone)]
pub enum PendingChart {
    Loading {
        name: String,
    },
    Failed {
        name: String,
        error: String,
    },
    Image {
        name: String,
        width: usize,
        height: usize,
        rgba: Arc<Vec<u8>>,
        /// Data URL of the picture for display.
        url: String,
    },
    Pdf {
        name: String,
        file: Arc<PdfFile>,
    },
}

impl PendingChart {
    fn name(&self) -> &str {
        match self {
            Self::Loading { name }
            | Self::Failed { name, .. }
            | Self::Image { name, .. }
            | Self::Pdf { name, .. } => name,
        }
    }
}

/// Where the result goes when the dialog was opened from the project
/// editor: that project, and the luminaire the spectrum is meant for.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartTarget {
    pub project: String,
    pub luminaire: Option<String>,
}

/// A digitization to redo: what a spectrum's `# digitize:` line recorded.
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

/// What is read from the chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    /// A spectrum (relative SPD).
    Spectrum,
    /// A light distribution (LDT).
    Light,
    /// The luminaire data a datasheet's text states.
    Data,
}

/// Opening a chart from anywhere in the app (context).
#[derive(Clone, Copy)]
pub struct ChartImport {
    pub pending: RwSignal<Option<PendingChart>>,
    /// Spectrum or light distribution (the dialog has a switch; the project
    /// editor's "Digitize a light distribution…" sets it).
    pub kind: RwSignal<ChartKind>,
    /// Set by the project editor; `None`: the editor's luminaire and the
    /// current project.
    pub target: RwSignal<Option<ChartTarget>>,
    /// The document item the chart comes from (kept in a project), written
    /// into the spectrum so it can be digitized again.
    pub document: RwSignal<Option<String>>,
    /// A recorded digitization to apply once the chart is open.
    pub preset: RwSignal<Option<Preset>>,
}

impl ChartImport {
    pub fn new(pending: RwSignal<Option<PendingChart>>) -> Self {
        Self {
            pending,
            kind: RwSignal::new(ChartKind::Spectrum),
            target: RwSignal::new(None),
            document: RwSignal::new(None),
            preset: RwSignal::new(None),
        }
    }
}

/// The `# digitize:` line of a spectrum digitized here: source document,
/// page, box, colour, click, ticks.
fn provenance_line(doc: Option<&str>, p: &Preset) -> String {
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

/// The recorded digitization of a spectrum text: its document item id and
/// the preset (`None` when the spectrum was not digitized here).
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

fn js_err(e: wasm_bindgen::JsValue) -> String {
    e.as_string()
        .or_else(|| js_sys::Error::from(e.clone()).message().as_string())
        .unwrap_or_else(|| format!("{e:?}"))
}

fn canvas(
    w: u32,
    h: u32,
) -> Result<
    (
        web_sys::HtmlCanvasElement,
        web_sys::CanvasRenderingContext2d,
    ),
    String,
> {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .ok_or("no document")?;
    let canvas: web_sys::HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(js_err)?
        .dyn_into()
        .map_err(|_| "canvas element".to_string())?;
    canvas.set_width(w);
    canvas.set_height(h);
    let ctx: web_sys::CanvasRenderingContext2d = canvas
        .get_context("2d")
        .map_err(js_err)?
        .ok_or("no 2d context")?
        .dyn_into()
        .map_err(|_| "2d context".to_string())?;
    Ok((canvas, ctx))
}

/// Decode a blob (file or bytes) through the browser: RGBA pixels, scaled so
/// the longer side is at most `max_side`.
pub(crate) async fn decode_blob(
    blob: &web_sys::Blob,
    max_side: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    let window = web_sys::window().ok_or("no window")?;
    let promise = window.create_image_bitmap_with_blob(blob).map_err(js_err)?;
    let bitmap: web_sys::ImageBitmap = JsFuture::from(promise)
        .await
        .map_err(js_err)?
        .dyn_into()
        .map_err(|_| "createImageBitmap did not return an ImageBitmap".to_string())?;
    let (w, h) = (bitmap.width(), bitmap.height());
    if w == 0 || h == 0 {
        return Err("image has no pixels".into());
    }
    let scale = (max_side as f64 / w.max(h) as f64).min(1.0);
    let cw = ((w as f64 * scale).round() as u32).max(1);
    let ch = ((h as f64 * scale).round() as u32).max(1);
    let (_, ctx) = canvas(cw, ch)?;
    ctx.draw_image_with_image_bitmap_and_dw_and_dh(&bitmap, 0.0, 0.0, cw as f64, ch as f64)
        .map_err(js_err)?;
    bitmap.close();
    let data = crate::canvas_px::get_image_data(&ctx, cw, ch)
        .map_err(js_err)?
        .data();
    Ok((cw, ch, data.0))
}

pub(crate) fn bytes_blob(bytes: &[u8], mime: &str) -> Result<web_sys::Blob, String> {
    let arr = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    web_sys::Blob::new_with_u8_array_sequence_and_options(&arr, &opts).map_err(js_err)
}

/// RGBA → PNG data URL (display).
fn png_url(w: u32, h: u32, rgba: &[u8]) -> Result<String, String> {
    let (canvas, ctx) = canvas(w, h)?;
    let img =
        web_sys::ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(rgba), w, h)
            .map_err(js_err)?;
    crate::canvas_px::put_image_data(&ctx, &img).map_err(js_err)?;
    canvas.to_data_url().map_err(js_err)
}

fn mime_of(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if n.ends_with(".png") {
        "image/png"
    } else if n.ends_with(".jpg") || n.ends_with(".jpeg") {
        "image/jpeg"
    } else if n.ends_with(".webp") {
        "image/webp"
    } else if n.ends_with(".gif") {
        "image/gif"
    } else if n.ends_with(".bmp") {
        "image/bmp"
    } else {
        "application/octet-stream"
    }
}

/// Open a file from outside the project editor: it is kept as a document
/// in the current project (not in the Demo) and opened in the dialog.
pub fn start(file: web_sys::File, ci: ChartImport) {
    let name = file.name();
    ci.target.set(None);
    ci.preset.set(None);
    ci.document.set(None);
    ci.kind.set(ChartKind::Spectrum);
    ci.pending
        .set(Some(PendingChart::Loading { name: name.clone() }));
    wasm_bindgen_futures::spawn_local(async move {
        match gloo_file::futures::read_as_bytes(&file.into()).await {
            Ok(bytes) => {
                if let Some(ctx) = super::projects_ui::ctx() {
                    ci.document.set(ctx.keep_document(&name, &bytes));
                }
                open_bytes(name, bytes, ci).await;
            }
            Err(e) => ci.pending.set(Some(PendingChart::Failed {
                name,
                error: e.to_string(),
            })),
        }
    });
}

/// Open a document item of a project (the project editor sets the target,
/// the document id and a preset first).
pub fn start_bytes(name: String, bytes: Vec<u8>, ci: ChartImport) {
    ci.pending
        .set(Some(PendingChart::Loading { name: name.clone() }));
    wasm_bindgen_futures::spawn_local(open_bytes(name, bytes, ci));
}

/// A picture is decoded by the browser, a PDF is read; the dialog shows
/// "reading…" meanwhile and the error when it fails.
async fn open_bytes(name: String, bytes: Vec<u8>, ci: ChartImport) {
    let pending = ci.pending;
    let result = if is_chart_pdf(&name) {
        PdfFile::open(&bytes)
            .map(|f| PendingChart::Pdf {
                name: name.clone(),
                file: Arc::new(f),
            })
            .map_err(|e| e.to_string())
    } else {
        match bytes_blob(&bytes, mime_of(&name)) {
            Ok(blob) => match decode_blob(&blob, MAX_SIDE).await {
                Ok((w, h, rgba)) => png_url(w, h, &rgba).map(|url| PendingChart::Image {
                    name: name.clone(),
                    width: w as usize,
                    height: h as usize,
                    rgba: Arc::new(rgba),
                    url,
                }),
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        }
    };
    // the user may have closed the dialog meanwhile
    if pending.get_untracked().is_none() {
        return;
    }
    pending.set(Some(result.unwrap_or_else(|error| PendingChart::Failed {
        name: name.clone(),
        error,
    })));
}

/// A pasted screenshot (Ctrl+V / ⌘V anywhere outside text fields) opens
/// the dialog. Registered once by the app.
pub fn register_paste(ci: ChartImport) {
    use wasm_bindgen::closure::Closure;
    let handler =
        Closure::<dyn Fn(web_sys::ClipboardEvent)>::new(move |ev: web_sys::ClipboardEvent| {
            // pasting into a text field stays a text paste
            if let Some(el) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.active_element())
            {
                let tag = el.tag_name().to_ascii_uppercase();
                if tag == "INPUT"
                    || tag == "TEXTAREA"
                    || el.get_attribute("contenteditable").is_some()
                {
                    return;
                }
            }
            let Some(items) = ev.clipboard_data().map(|d| d.items()) else {
                return;
            };
            for i in 0..items.length() {
                let Some(item) = items.get(i) else { continue };
                if item.kind() == "file" && item.type_().starts_with("image/") {
                    if let Ok(Some(file)) = item.get_as_file() {
                        ev.prevent_default();
                        // a pasted file is called image.png: give it a date
                        let name = format!("pasted-chart-{}.png", js_sys::Date::now() as u64);
                        let named = web_sys::File::new_with_blob_sequence(
                            &js_sys::Array::of1(&file),
                            &name,
                        )
                        .unwrap_or(file);
                        start(named, ci);
                        return;
                    }
                }
            }
        });
    if let Some(w) = web_sys::window() {
        let _ = w.add_event_listener_with_callback("paste", handler.as_ref().unchecked_ref());
    }
    handler.forget();
}

/// "📈 Spectrum from a chart (image or PDF)…" with its hint (Spectral tab,
/// Spectrum Lab).
#[component]
pub fn ChartImportButton() -> impl IntoView {
    let locale = use_locale();
    let Some(ctx) = use_context::<ChartImport>() else {
        return ().into_any();
    };
    let input: NodeRef<leptos::html::Input> = NodeRef::new();
    view! {
        <div class="chart-import">
            <button class="btn btn-secondary chart-import-open" style="padding: 4px 10px; font-size: 0.8rem;"
                on:click=move |_| { if let Some(i) = input.get_untracked() { i.click(); } }>
                {move || locale.get().ui.digitize.open_button.clone()}
            </button>
            <input node_ref=input type="file" style="display: none;" class="chart-import-file"
                accept=".pdf,.PDF,.png,.PNG,.jpg,.JPG,.jpeg,.JPEG,.webp,.WEBP,.gif,.bmp,application/pdf,image/*"
                on:change=move |ev| {
                    let el: web_sys::HtmlInputElement = event_target(&ev);
                    if let Some(f) = el.files().and_then(|f| f.get(0)) {
                        start(f, ctx);
                    }
                    el.set_value("");
                } />
            <p class="text-muted hint-text" style="margin: 4px 0 0; font-size: 0.78rem;">
                {move || locale.get().ui.digitize.open_hint.clone()}
            </p>
        </div>
    }
    .into_any()
}

// ---------------------------------------------------------------------------
// PDF page: display and decoded pictures
// ---------------------------------------------------------------------------

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The page drawn from its items (pictures, paths, text), as SVG markup.
fn page_svg(items: &PageItems, urls: &[Option<String>]) -> String {
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.2} {h:.2}" style="display:block;width:100%;height:auto;background:#fff"><rect width="{w:.2}" height="{h:.2}" fill="#fff"/>"##,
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
        // the browser's sans-serif is not the PDF's font: squeeze or stretch
        // the text to the width it has on the page (horizontal runs only)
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

/// A page picture decoded for sampling (RGBA, flips applied).
#[derive(Clone, PartialEq)]
pub(crate) struct Decoded {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) rgba: Vec<u8>,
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

/// Decode picture `im` of a page: pixels (flips and soft mask applied) and a
/// display URL.
pub(crate) async fn decode_page_image(
    im: &eulumdat_digitize::pdf::ImageItem,
) -> Option<(Decoded, String)> {
    let (w, h, mut rgba) = match &im.data {
        ImageData::Jpeg(bytes) => decode_blob(&bytes_blob(bytes, "image/jpeg").ok()?, 4096)
            .await
            .ok()?,
        ImageData::Rgb(rgb) => {
            let rgba: Vec<u8> = rgb
                .chunks(3)
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect();
            (im.width, im.height, rgba)
        }
        ImageData::Unsupported(_) => return None,
    };
    // soft mask → alpha (nearest neighbour when the sizes differ)
    let mask: Option<(u32, u32, Vec<u8>)> = match &im.mask {
        Some(MaskData::Gray {
            width,
            height,
            data,
        }) => Some((*width, *height, data.clone())),
        Some(MaskData::Jpeg(bytes)) => match bytes_blob(bytes, "image/jpeg") {
            Ok(b) => decode_blob(&b, 4096)
                .await
                .ok()
                .map(|(mw, mh, px)| (mw, mh, px.chunks(4).map(|p| p[0]).collect())),
            Err(_) => None,
        },
        None => None,
    };
    if let Some((mw, mh, m)) = mask {
        for y in 0..h {
            for x in 0..w {
                let mx = (x as u64 * mw as u64 / w as u64) as usize;
                let my = (y as u64 * mh as u64 / h as u64) as usize;
                if let Some(a) = m.get(my * mw as usize + mx) {
                    rgba[(y * w + x) as usize * 4 + 3] = *a;
                }
            }
        }
    }
    flip(&mut rgba, w as usize, h as usize, im.flip_x, im.flip_y);
    let url = match (&im.data, im.mask.is_none() && !im.flip_x && !im.flip_y) {
        (ImageData::Jpeg(bytes), true) => {
            use base64::Engine;
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        }
        _ => png_url(w, h, &rgba).ok()?,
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
fn placed<'a>(im: &eulumdat_digitize::pdf::ImageItem, d: &'a Decoded) -> PlacedImage<'a> {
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
fn image_candidates(it: &PageItems, dec: &[Option<Arc<Decoded>>], r: Rect) -> Vec<Candidate> {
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
fn nearest_candidate(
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
                    .map(|j| (cand.colour[j] as f64 - c[j] as f64).powi(2))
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

/// No value on either side.
fn is_empty(h: &HalfPlanes) -> bool {
    h.right.iter().chain(&h.left).all(Option::is_none)
}

// ---------------------------------------------------------------------------
// Text recognition for pictures (Data)
// ---------------------------------------------------------------------------

/// Where a picture's text recognition stands.
#[derive(Clone, PartialEq)]
enum OcrState {
    Idle,
    Loading,
    Reading,
    Done {
        runs: Vec<eulumdat_digitize::pdf::TextRun>,
        lines: usize,
        secs: f64,
    },
    Failed(String),
}

/// localStorage: read pictures' text as soon as they open ("1").
pub(crate) const OCR_AUTO_KEY: &str = "eulumdat_ocr_auto";

thread_local! {
    /// The models, loaded once per session (21 MB).
    static OCR: std::cell::RefCell<Option<std::rc::Rc<eulumdat_digitize::ocr::Ocr>>> =
        const { std::cell::RefCell::new(None) };
    /// A download in progress (the page's text and its axis labels may ask
    /// for the models at the same time).
    static OCR_LOADING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

async fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let window = web_sys::window().ok_or("no window")?;
    let resp: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(js_err)?
        .dyn_into()
        .map_err(|_| "no response".to_string())?;
    if !resp.ok() {
        return Err(format!("{url}: HTTP {}", resp.status()));
    }
    let buf = JsFuture::from(resp.array_buffer().map_err(js_err)?)
        .await
        .map_err(js_err)?;
    Ok(js_sys::Uint8Array::new(&buf).to_vec())
}

/// The text recognition: from the session cache, else fetched from the
/// app's own `ocr/` folder (served by our server, also where Hugging Face
/// is out of reach).
pub(crate) async fn ocr_models() -> Result<std::rc::Rc<eulumdat_digitize::ocr::Ocr>, String> {
    loop {
        if let Some(o) = OCR.with(|c| c.borrow().clone()) {
            return Ok(o);
        }
        if !OCR_LOADING.with(|l| l.get()) {
            break;
        }
        pause(100).await;
    }
    OCR_LOADING.with(|l| l.set(true));
    let loaded = async {
        let det = fetch_bytes("ocr/det.onnx").await?;
        let rec = fetch_bytes("ocr/rec.onnx").await?;
        let dict =
            String::from_utf8(fetch_bytes("ocr/dict.txt").await?).map_err(|e| e.to_string())?;
        eulumdat_digitize::ocr::Ocr::new(det, rec, &dict).map(std::rc::Rc::new)
    }
    .await;
    OCR_LOADING.with(|l| l.set(false));
    let o = loaded?;
    OCR.with(|c| *c.borrow_mut() = Some(o.clone()));
    Ok(o)
}

/// What became of reading a picture's x-axis labels.
#[derive(Clone, Debug, PartialEq)]
enum TicksState {
    Idle,
    Loading,
    Reading,
    Read {
        first: f64,
        last: f64,
        exact: usize,
        read: usize,
    },
    Unread,
    Failed(String),
}

/// Let the browser paint (a progress line) before a long computation.
pub(crate) async fn pause(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = JsFuture::from(p).await;
}

// ---------------------------------------------------------------------------
// Result
// ---------------------------------------------------------------------------

/// A traced spectrum, ready for the actions.
#[derive(Clone, Debug, PartialEq)]
struct Traced {
    wavelengths: Vec<f64>,
    values: Vec<f64>,
    /// "picture of the curve" / "drawn curve (exact)" / "chart image".
    origin: String,
    summary: String,
    peaks: String,
    notes: Vec<String>,
}

fn file_stem(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(s, _)| s.to_string())
        .unwrap_or_else(|| name.to_string())
}

fn safe_file_name(s: &str) -> String {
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

/// IES TM-27 `.spdx` of the traced spectrum.
fn spdx_text(t: &Traced, name: &str, manufacturer: &str, source: &str) -> Option<String> {
    use eulumdat::atla::{Emitter, LuminaireOpticalData, SpectralDistribution, SpectralUnits};
    let mut doc = LuminaireOpticalData::default();
    doc.header.description = Some(name.to_string());
    doc.header.manufacturer =
        (!manufacturer.trim().is_empty()).then(|| manufacturer.trim().to_string());
    doc.header.laboratory = Some(format!(
        "Digitized from {} with Candelabra (candelabra.eu); relative spectrum (peak 1), not a measurement",
        if source.trim().is_empty() { "a chart" } else { source.trim() }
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
    let today = js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .and_then(|s| s.get(..10).map(str::to_string));
    eulumdat::atla::spdx::write(&doc, 0, &eulumdat::atla::spdx::WriteOptions { today })
}

fn preview_points(t: &Traced) -> String {
    let n = t.values.len();
    if n < 2 {
        return String::new();
    }
    t.values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "{:.1},{:.1}",
                300.0 * i as f64 / (n - 1) as f64,
                100.0 - 96.0 * v
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Only the wavelengths the axis covers (a picture may reach past its last
/// tick, a box past the outermost number); peak 1 again.
fn clip(s: Sampled, lo: f64, hi: f64) -> Sampled {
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

fn traced_from(s: &Sampled, origin: String, t: &eulumdat_i18n::UiDigitize) -> Traced {
    let peaks = eulumdat_digitize::peaks_of(&s.wavelengths, &s.values);
    let mut notes = Vec::new();
    if s.gaps_nm > 0 {
        notes.push(t.gaps.replace("{n}", &s.gaps_nm.to_string()));
    }
    Traced {
        summary: t
            .summary
            .replace("{n}", &s.wavelengths.len().to_string())
            .replace(
                "{from}",
                &format!("{:.0}", s.wavelengths.first().copied().unwrap_or(0.0)),
            )
            .replace(
                "{to}",
                &format!("{:.0}", s.wavelengths.last().copied().unwrap_or(0.0)),
            )
            .replace("{kind}", &origin),
        peaks: eulumdat_digitize::peak_list(&peaks),
        wavelengths: s.wavelengths.clone(),
        values: s.values.clone(),
        origin,
        notes,
    }
}

/// Trace a picture (optionally only `crop`, pixel box) with the detector of
/// `eulumdat_digitize`.
#[allow(clippy::too_many_arguments)]
fn trace_image(
    w: usize,
    h: usize,
    rgba: &[u8],
    crop: Option<Rect>,
    first: f64,
    last: f64,
    mode: CurveMode,
    colour: Option<[u8; 3]>,
) -> Result<(eulumdat_digitize::Digitized, Rect), String> {
    let (x0, y0, cw, ch, buf) = crop_rgba(w, h, rgba, crop);
    let img = ImageRef::new(cw, ch, 4, &buf).map_err(|e| e.to_string())?;
    let opts = Options {
        x_range: Some((first, last)),
        mode,
        fill_color: colour,
        ..Options::default()
    };
    let crop = Rect::new((x0 as f64, y0 as f64), ((x0 + cw) as f64, (y0 + ch) as f64));
    digitize(img, &opts)
        .map(|d| (d, crop))
        .map_err(|e| e.to_string())
}

/// The part of an RGBA picture inside `crop` (a box of 20 px or more),
/// else all of it: `(x0, y0, width, height, pixels)`.
fn crop_rgba(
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

/// The tick values of a picture's x axis (in `crop`) from its labels: the
/// label blocks the tracer finds, each read as a number, fitted to an evenly
/// stepped scale (`ticks_from_labels`). `Ok(None)`: no axis, or labels that
/// do not agree.
fn read_axis_ticks(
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
        let (t, _) = ocr.read_number(pic, (l.x0 as f32, l.y0 as f32, l.x1 as f32, l.y1 as f32))?;
        texts.push(Some(t));
    }
    Ok(eulumdat_digitize::ticks_from_labels(&scale, &texts))
}

// ---------------------------------------------------------------------------
// Dialog
// ---------------------------------------------------------------------------

/// Pointer position in the overlay's viewBox units.
fn view_pos(ev: &web_sys::PointerEvent, vw: f64, vh: f64) -> Option<(f64, f64)> {
    let el: web_sys::Element = ev.current_target()?.dyn_into().ok()?;
    let r = el.get_bounding_client_rect();
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return None;
    }
    Some((
        (ev.client_x() as f64 - r.left()) / r.width() * vw,
        (ev.client_y() as f64 - r.top()) / r.height() * vh,
    ))
}

/// The dialog: shown while a chart is pending.
#[component]
pub fn DigitizeDialog(
    pending: RwSignal<Option<PendingChart>>,
    /// Replace the editor content with a spectral-only document `(name, spd text)`.
    on_spd: Callback<(String, String)>,
    /// Attach the spectrum to the luminaire currently loaded `(spd text)`.
    on_attach: Callback<String>,
    /// Name of the loaded luminaire that has an intensity distribution, if any.
    luminaire: Signal<Option<String>>,
) -> impl IntoView {
    let locale = use_locale();
    let t = move || locale.get().ui.digitize.clone();
    let ci = use_context::<ChartImport>();
    let target = move || ci.and_then(|c| c.target.get());

    // shared state
    let sel = RwSignal::new(None::<Rect>); // box in view units
    let drag = RwSignal::new(None::<(f64, f64)>);
    let drag_now = RwSignal::new(None::<(f64, f64)>);
    let result = RwSignal::new(None::<Result<Traced, String>>);
    let name = RwSignal::new(String::new());
    let manufacturer = RwSignal::new(String::new());
    let source = RwSignal::new(String::new());
    // picture
    let first_nm = RwSignal::new(String::from("380"));
    let last_nm = RwSignal::new(String::from("780"));
    let mode = RwSignal::new(String::from("auto"));
    let picked = RwSignal::new(None::<[u8; 3]>);
    // where the user clicked on the curve (view units): the curve is followed
    // from there, which keeps neighbouring curves of similar colour apart
    let seed = RwSignal::new(None::<(f64, f64)>);
    // PDF
    let page = RwSignal::new(0usize);
    let items = RwSignal::new(None::<Arc<PageItems>>);
    let page_markup = RwSignal::new(String::new());
    let decoded = RwSignal::new(Vec::<Option<Arc<Decoded>>>::new());
    let choice = RwSignal::new(None::<usize>);
    let left_nm = RwSignal::new(String::from("380"));
    let right_nm = RwSignal::new(String::from("780"));
    let generation = StoredValue::new(0u64);
    // the page's pictures are decoded (a preset waits for them)
    let decoded_ready = RwSignal::new(false);
    // a recorded picture digitization: trace once the dialog is set up
    let auto_run = RwSignal::new(false);
    // project mode: the luminaire to attach to
    let attach_to = RwSignal::new(String::new());
    // light distribution: the curves of C0–C180 / C90–C270, which one a
    // click on the page fills, a picture's traced curve
    let kind = ci
        .map(|c| c.kind)
        .unwrap_or_else(|| RwSignal::new(ChartKind::Spectrum));
    let light = move || kind.get() == ChartKind::Light;
    let ldc_first = RwSignal::new(None::<usize>);
    let ldc_second = RwSignal::new(None::<usize>);
    let ldc_active = RwSignal::new(0u8);
    let picture_curves = RwSignal::new(None::<Result<LdcCurves, String>>);
    let data_mode = move || kind.get() == ChartKind::Data;
    // light distribution: flux and power as typed, the datasheet's extras
    let lamp_lm = RwSignal::new(String::new());
    let watts = RwSignal::new(String::new());
    let ldt_extras = RwSignal::new(LdtExtras::default());
    // datasheet data: the values found, the one chosen per field, the box
    // of the value shown on its page
    let data_choice = RwSignal::new(BTreeMap::<Field, usize>::new());
    let data_mark = RwSignal::new(None::<(usize, Rect)>);
    // a picture's text, read by text recognition on request, or at once
    // when the tick box is set (remembered in this browser; clean PDFs
    // have their own text and do not need it)
    let ocr_state = RwSignal::new(OcrState::Idle);
    let ocr_auto = RwSignal::new(
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item(OCR_AUTO_KEY).ok().flatten())
            .is_some_and(|v| v == "1"),
    );

    // the x-axis labels of a picture, read by text recognition: at once with
    // the tick box, else on request; never over ticks the user typed
    let ticks_state = RwSignal::new(TicksState::Idle);
    let ticks_touched = RwSignal::new(false);
    let ticks_gen = StoredValue::new(0u64);

    let reset = move || {
        sel.set(None);
        drag.set(None);
        drag_now.set(None);
        result.set(None);
        picked.set(None);
        seed.set(None);
        choice.set(None);
        ldc_first.set(None);
        ldc_second.set(None);
        ldc_active.set(0);
        picture_curves.set(None);
    };
    let close = move || {
        pending.set(None);
        if let Some(c) = ci {
            // opened from the project editor: back to it
            if c.target.get_untracked().is_some() {
                if let Some(pc) = super::projects_ui::ctx() {
                    pc.overview.set(true);
                }
            }
            c.target.set(None);
            c.document.set(None);
            c.preset.set(None);
        }
        reset();
        items.set(None);
        page_markup.set(String::new());
        decoded.set(Vec::new());
        page.set(0);
    };

    // a new chart: names from the file, first page
    Effect::new(move |prev: Option<String>| {
        let current = pending.with(|p| {
            p.as_ref()
                .filter(|p| !matches!(p, PendingChart::Loading { .. }))
                .map(|p| p.name().to_string())
        });
        if let Some(n) = &current {
            if prev.as_deref() != Some(n.as_str()) {
                reset();
                page.set(0);
                name.set(file_stem(n));
                manufacturer.set(String::new());
                source.set(n.clone());
                lamp_lm.set(String::new());
                watts.set(String::new());
                ldt_extras.set(LdtExtras::default());
                data_mark.set(None);
                ocr_state.set(OcrState::Idle);
                ticks_state.set(TicksState::Idle);
                ticks_touched.set(false);
                attach_to.set(
                    ci.and_then(|c| c.target.get_untracked())
                        .and_then(|t| t.luminaire)
                        .unwrap_or_default(),
                );
                // a recorded digitization: its page (PDF), or everything at
                // once (picture)
                if let Some(p) = ci.and_then(|c| c.preset.get_untracked()) {
                    page.set(p.page);
                    if matches!(pending.get_untracked(), Some(PendingChart::Image { .. })) {
                        sel.set(p.rect);
                        picked.set(p.colour);
                        seed.set(p.seed);
                        if let Some((a, b)) = p.ticks {
                            first_nm.set(a.to_string());
                            last_nm.set(b.to_string());
                            ticks_touched.set(true);
                        }
                        if let Some(c) = ci {
                            c.preset.set(None);
                        }
                        auto_run.set(true);
                    }
                }
            }
        }
        current.unwrap_or_default()
    });

    // PDF: read the page, draw it, decode its pictures
    Effect::new(move |_| {
        let Some(PendingChart::Pdf {
            name: file_name,
            file,
        }) = pending.get()
        else {
            return;
        };
        let p = page.get();
        reset();
        source.set(
            t().source_page
                .replace("{file}", &file_name)
                .replace("{n}", &(p + 1).to_string()),
        );
        let g = generation.get_value() + 1;
        generation.set_value(g);
        match file.page(p) {
            Ok(it) => {
                let it = Arc::new(it);
                items.set(Some(it.clone()));
                decoded.set(vec![None; it.images.len()]);
                decoded_ready.set(false);
                page_markup.set(page_svg(&it, &vec![None; it.images.len()]));
                // pictures: decode, then redraw with them
                wasm_bindgen_futures::spawn_local(async move {
                    let mut urls = vec![None; it.images.len()];
                    let mut dec = vec![None; it.images.len()];
                    for (i, im) in it.images.iter().enumerate() {
                        if let Some((d, url)) = decode_page_image(im).await {
                            urls[i] = Some(url);
                            dec[i] = Some(Arc::new(d));
                        }
                    }
                    if generation.get_value() == g {
                        page_markup.set(page_svg(&it, &urls));
                        decoded.set(dec);
                        decoded_ready.set(true);
                    }
                });
            }
            Err(e) => {
                items.set(None);
                page_markup.set(String::new());
                result.set(Some(Err(e.to_string())));
            }
        }
    });

    // PDF: calibration and curves in the box
    let calibration = Memo::new(move |_| {
        let it = items.get()?;
        let r = sel.get()?;
        calibrate(&it.texts, r)
    });
    let candidates = Memo::new(move |_| -> Vec<Candidate> {
        let (Some(it), Some(r)) = (items.get(), sel.get()) else {
            return Vec::new();
        };
        let mut c = vector_candidates(&it.paths, r);
        c.extend(decoded.with(|dec| image_candidates(&it, dec, r)));
        c
    });
    // a recorded PDF digitization: the box, then the curve of that colour
    Effect::new(move |_| {
        let Some(c) = ci else { return };
        let Some(p) = c.preset.get() else { return };
        if !matches!(pending.get(), Some(PendingChart::Pdf { .. }))
            || items.get().is_none()
            || page.get() != p.page
            || !decoded_ready.get()
        {
            return;
        }
        if sel.get() != p.rect {
            sel.set(p.rect);
            return;
        }
        let cands = candidates.get();
        let best = p.colour.and_then(|col| {
            cands
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let d: f64 = (0..3)
                        .map(|j| (k.colour[j] as f64 - col[j] as f64).powi(2))
                        .sum::<f64>()
                        .sqrt();
                    (i, d)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        seed.set(p.seed);
        choice.set(best);
        c.preset.set(None);
    });

    // the calibration used: from the numbers, else the box edges
    let effective_cal = move || -> Option<Calibration> {
        if let Some(c) = calibration.get() {
            return Some(c);
        }
        let r = sel.get()?;
        let (l, rr) = (
            left_nm.get().trim().parse::<f64>().ok()?,
            right_nm.get().trim().parse::<f64>().ok()?,
        );
        if rr <= l {
            return None;
        }
        let (axis, _) = Axis::fit(&[(r.x0, l), (r.x1, rr)])?;
        Some(Calibration {
            x: axis,
            y: None,
            x_labels: Vec::new(),
            y_labels: Vec::new(),
            x_residual: 0.0,
        })
    };
    // PDF: sample the chosen curve whenever something changes
    Effect::new(move |_| {
        if !matches!(pending.get(), Some(PendingChart::Pdf { .. })) {
            return;
        }
        let (Some(i), Some(r)) = (choice.get(), sel.get()) else {
            result.set(None);
            return;
        };
        let tx = t();
        let Some(cand) = candidates.with(|c| c.get(i).cloned()) else {
            result.set(None);
            return;
        };
        let Some(cal) = effective_cal() else {
            result.set(None);
            return;
        };
        let sampled = match &cand.source {
            CurveSource::Vector(lines) => {
                sample_vector(lines, &cal, r).map(|s| (s, tx.kind_vector.clone()))
            }
            CurveSource::Raster { image } => items.with(|it| {
                let it = it.as_ref()?;
                let im = it.images.get(*image)?;
                let d = decoded.with(|d| d.get(*image).cloned().flatten())?;
                let placed = PlacedImage {
                    x0: im.x0,
                    y0: im.y0,
                    x1: im.x1,
                    y1: im.y1,
                    width: d.width,
                    height: d.height,
                    rgba: &d.rgba,
                };
                let clicked = seed
                    .get()
                    .filter(|(x, y)| *x >= im.x0 && *x <= im.x1 && *y >= im.y0 && *y <= im.y1);
                match clicked {
                    Some(sd) => follow_raster(&placed, cand.colour, COLOUR_TOLERANCE, sd, &cal, r),
                    None => sample_raster(&placed, cand.colour, COLOUR_TOLERANCE, &cal, r),
                }
                .map(|s| (s, tx.kind_raster.clone()))
            }),
        };
        // the outermost numbers (or the box edges) bound the axis
        let (lo, hi) = match (cal.x_labels.first(), cal.x_labels.last()) {
            (Some(a), Some(b)) => (a.1, b.1),
            _ => (cal.x.value(r.x0), cal.x.value(r.x1)),
        };
        let sampled = sampled.map(|(s, o)| (clip(s, lo, hi), o));
        result.set(Some(match sampled {
            Some((s, origin)) => Ok(traced_from(&s, origin, &tx)),
            None => Err(tx.no_curves.clone()),
        }));
    });

    // light distribution: the frame in the box (rings or angle numbers), its
    // curves, the chosen ones sampled
    let ldc_frame = Memo::new(move |_| -> Option<LdcFrame> {
        if !light() {
            return None;
        }
        let it = items.get()?;
        let r = sel.get()?;
        ldc::frame(&it.paths, &it.texts, r)
    });
    let ldc_cands = Memo::new(move |_| -> Vec<Candidate> {
        let (Some(it), Some(r), Some(f)) = (items.get(), sel.get(), ldc_frame.get()) else {
            return Vec::new();
        };
        let mut c = ldc::candidates(&it.paths, r, &f);
        c.extend(decoded.with(|dec| image_candidates(&it, dec, r)));
        c
    });
    let sample_ldc = move |i: usize, f: &LdcFrame, r: Rect| -> Option<HalfPlanes> {
        let cand = ldc_cands.with(|c| c.get(i).cloned())?;
        let h = match &cand.source {
            CurveSource::Vector(_) => ldc::sample(&cand, f, r),
            CurveSource::Raster { image } => items.with(|it| {
                let im = it.as_ref()?.images.get(*image)?;
                let d = decoded.with(|d| d.get(*image).cloned().flatten())?;
                let pl = placed(im, &d);
                match f {
                    LdcFrame::Polar(p) => Some(ldc::sample_polar_raster(
                        &pl,
                        cand.colour,
                        COLOUR_TOLERANCE,
                        p,
                    )),
                    LdcFrame::Cartesian(cal) => {
                        let (a, v) =
                            sample_raster_absolute(&pl, cand.colour, COLOUR_TOLERANCE, cal, r)?;
                        Some(ldc::cartesian_half_planes(&a, &v))
                    }
                }
            }),
        }?;
        (!is_empty(&h)).then_some(h)
    };
    let ldc_curves = Memo::new(move |_| -> Option<Result<LdcCurves, String>> {
        if !light() {
            return None;
        }
        if matches!(pending.get(), Some(PendingChart::Image { .. })) {
            return picture_curves.get();
        }
        let (Some(r), Some(f)) = (sel.get(), ldc_frame.get()) else {
            return None;
        };
        let first = ldc_first.get()?;
        let Some(a) = sample_ldc(first, &f, r) else {
            return Some(Err(t().no_curves.clone()));
        };
        let b = ldc_second
            .get()
            .filter(|j| *j != first)
            .and_then(|j| sample_ldc(j, &f, r));
        Some(Ok(LdcCurves {
            first: a,
            second: b,
        }))
    });
    // the unit: polar rings always have a scale, a Cartesian chart when its
    // y numbers were read; the words in the box tell which
    let ldc_hint = Memo::new(move |_| -> UnitHint {
        let Some(f) = ldc_frame.get() else {
            return UnitHint::default();
        };
        let texts = match (items.get(), sel.get()) {
            (Some(it), Some(r)) => it
                .texts
                .iter()
                .filter(|t| {
                    let (x, y) = t.centre();
                    r.contains(x, y)
                })
                .map(|t| t.text.clone())
                .collect(),
            _ => Vec::new(),
        };
        UnitHint {
            polar: matches!(f, LdcFrame::Polar(_)),
            has_scale: match &f {
                LdcFrame::Polar(_) => true,
                LdcFrame::Cartesian(c) => c.y.is_some(),
            },
            texts,
        }
    });
    // pictures: the ticks are angles in light-distribution mode
    Effect::new(move |prev: Option<ChartKind>| {
        let k = kind.get();
        if prev != Some(k) {
            let (a, b) = (first_nm.get_untracked(), last_nm.get_untracked());
            match k {
                ChartKind::Light if a.trim() == "380" && b.trim() == "780" => {
                    first_nm.set("-90".into());
                    last_nm.set("90".into());
                }
                ChartKind::Spectrum if a.trim() == "-90" && b.trim() == "90" => {
                    first_nm.set("380".into());
                    last_nm.set("780".into());
                }
                _ => {}
            }
            if prev.is_some() {
                result.set(None);
                picture_curves.set(None);
            }
        }
        k
    });

    // datasheet data: read once per PDF when the "Data" kind is first shown
    let data_facts = Memo::new(
        move |prev: Option<&(String, Vec<Fact>)>| -> (String, Vec<Fact>) {
            let pdf = match pending.get() {
                Some(PendingChart::Pdf { name: n, file }) => Some((n, file)),
                // a picture: its recognised text
                Some(PendingChart::Image { name: n, .. }) => {
                    return match ocr_state.get() {
                        OcrState::Done { runs, .. } => {
                            (n, eulumdat_digitize::datasheet::facts(&[(0, runs)], &[]))
                        }
                        _ => (String::new(), Vec::new()),
                    };
                }
                _ => None,
            };
            let Some((n, file)) = pdf else {
                return (String::new(), Vec::new());
            };
            if let Some(p) = prev.filter(|p| p.0 == n) {
                return p.clone();
            }
            if !data_mode() {
                return (String::new(), Vec::new());
            }
            (n, eulumdat_digitize::datasheet::facts_of_file(&file, 40))
        },
    );
    let data_pages = move || match pending.get() {
        Some(PendingChart::Pdf { file, .. }) => file.page_count().min(40),
        Some(PendingChart::Image { .. }) => 1,
        _ => 0,
    };
    // read a picture's text: the models once, then the picture
    let run_ocr = move || {
        let Some(PendingChart::Image {
            width,
            height,
            rgba,
            ..
        }) = pending.get_untracked()
        else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            let loaded = OCR.with(|c| c.borrow().is_some());
            if !loaded {
                ocr_state.set(OcrState::Loading);
                pause(30).await;
            }
            let ocr = match ocr_models().await {
                Ok(o) => o,
                Err(e) => {
                    ocr_state.set(OcrState::Failed(e));
                    return;
                }
            };
            ocr_state.set(OcrState::Reading);
            pause(30).await;
            let t0 = js_sys::Date::now();
            let read = ocr.read(eulumdat_digitize::ocr::Picture {
                data: &rgba,
                width,
                height,
                channels: 4,
            });
            let secs = (js_sys::Date::now() - t0) / 1000.0;
            ocr_state.set(match read {
                Ok(lines) => OcrState::Done {
                    runs: eulumdat_digitize::ocr::text_runs(&lines),
                    lines: lines.len(),
                    secs,
                },
                Err(e) => OcrState::Failed(e),
            });
        });
    };
    // the tick box: a picture opened (or the box ticked while one is open)
    // is read at once; a failure is not retried by itself
    Effect::new(move |_| {
        let picture = matches!(pending.get(), Some(PendingChart::Image { .. }));
        if picture && ocr_auto.get() && ocr_state.get() == OcrState::Idle {
            run_ocr();
        }
    });
    // the x-axis labels of the picture (in the box when one is drawn) →
    // first and last tick; `asked`: the button, which also overrides typed
    // ticks
    let read_ticks = move |asked: bool| {
        let Some(PendingChart::Image {
            width,
            height,
            rgba,
            ..
        }) = pending.get_untracked()
        else {
            return;
        };
        if asked {
            ticks_touched.set(false);
        }
        let crop = sel.get_untracked();
        let generation = ticks_gen.get_value() + 1;
        ticks_gen.set_value(generation);
        wasm_bindgen_futures::spawn_local(async move {
            if !OCR.with(|c| c.borrow().is_some()) {
                ticks_state.set(TicksState::Loading);
                pause(30).await;
            }
            let ocr = match ocr_models().await {
                Ok(o) => o,
                Err(e) => {
                    ticks_state.set(TicksState::Failed(e));
                    return;
                }
            };
            ticks_state.set(TicksState::Reading);
            pause(30).await;
            if ticks_gen.get_value() != generation {
                return;
            }
            let read = read_axis_ticks(&ocr, width, height, &rgba, crop);
            if ticks_gen.get_value() != generation {
                return;
            }
            ticks_state.set(match read {
                Ok(Some(r)) => {
                    if !ticks_touched.get_untracked() {
                        first_nm.set(format!("{}", r.first));
                        last_nm.set(format!("{}", r.last));
                    }
                    TicksState::Read {
                        first: r.first,
                        last: r.last,
                        exact: r.exact,
                        read: r.read,
                    }
                }
                Ok(None) => TicksState::Unread,
                Err(e) => TicksState::Failed(e),
            });
        });
    };
    Effect::new(move |_| {
        let picture = matches!(pending.get(), Some(PendingChart::Image { .. }));
        let _box = sel.get();
        if picture && ocr_auto.get() && !ticks_touched.get_untracked() {
            read_ticks(false);
        }
    });
    let ticks_line = move || {
        view! {
            <div class="chart-import-ticks" style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; font-size: 0.82rem;">
                <button class="btn btn-secondary chart-import-ticks-run" style="padding: 2px 8px;"
                    prop:disabled=move || { matches!(ticks_state.get(), TicksState::Loading | TicksState::Reading) }
                    on:click=move |_| read_ticks(true)>{move || t().ticks_button.clone()}</button>
                {move || {
                    let tx = t();
                    match ticks_state.get() {
                        TicksState::Idle => ().into_any(),
                        TicksState::Loading => view! { <span class="chart-import-ticks-busy" style="opacity: 0.75;">{tx.data_ocr_loading.clone()}</span> }.into_any(),
                        TicksState::Reading => view! { <span class="chart-import-ticks-busy" style="opacity: 0.75;">{tx.ticks_reading.clone()}</span> }.into_any(),
                        TicksState::Read { first, last, exact, read } => {
                            let line = tx.ticks_read
                                .replace("{first}", &format!("{first}"))
                                .replace("{last}", &format!("{last}"))
                                .replace("{exact}", &exact.to_string())
                                .replace("{n}", &read.to_string());
                            view! { <span class="chart-import-ticks-note" data-first=format!("{first}") data-last=format!("{last}") style="color: #16a34a;">{line}</span> }.into_any()
                        }
                        TicksState::Unread => view! { <span class="chart-import-ticks-unread" style="color: var(--warning, #d29922);">{tx.ticks_unread.clone()}</span> }.into_any(),
                        TicksState::Failed(e) => view! { <span class="chart-import-ticks-failed" style="color: var(--error, #f85149);">{tx.data_ocr_failed.replace("{error}", &e)}</span> }.into_any(),
                    }
                }}
            </div>
        }
    };
    Effect::new(move |_| {
        let facts = data_facts.with(|f| f.1.clone());
        data_choice.set(default_choice(&facts));
    });
    let chosen_text = move |f: Field| -> Option<String> {
        data_facts.with(|d| {
            data_choice.with_untracked(|c| {
                super::datasheet_view::chosen(&d.1, c, f).map(|x| x.value.text())
            })
        })
    };
    let use_names = move || {
        if let Some(n) = chosen_text(Field::ProductName) {
            name.set(n);
        }
        if let Some(m) = chosen_text(Field::Manufacturer) {
            manufacturer.set(m);
        }
    };
    let use_for_ldc = move |_: ()| {
        use_names();
        let num = |f: Field| -> Option<f64> {
            data_facts.with_untracked(|d| {
                data_choice.with_untracked(|c| {
                    super::datasheet_view::chosen(&d.1, c, f).and_then(|x| x.value.number())
                })
            })
        };
        if let Some(v) = num(Field::LuminousFlux) {
            lamp_lm.set(format!("{v}"));
        }
        if let Some(v) = num(Field::Power) {
            watts.set(format!("{v}"));
        }
        ldt_extras
            .set(data_facts.with_untracked(|d| data_choice.with_untracked(|c| extras(&d.1, c))));
        data_mark.set(None);
        kind.set(ChartKind::Light);
    };
    let use_for_spectrum = move |_: ()| {
        use_names();
        data_mark.set(None);
        kind.set(ChartKind::Spectrum);
    };

    // picture: trace on request
    let run_image = move || {
        let Some(PendingChart::Image {
            width,
            height,
            rgba,
            ..
        }) = pending.get_untracked()
        else {
            return;
        };
        let tx = t();
        let outcome = (|| {
            let first: f64 = first_nm
                .get_untracked()
                .trim()
                .parse()
                .map_err(|_| tx.first_tick.clone())?;
            let last: f64 = last_nm
                .get_untracked()
                .trim()
                .parse()
                .map_err(|_| tx.last_tick.clone())?;
            if !matches!(last.partial_cmp(&first), Some(std::cmp::Ordering::Greater)) {
                return Err(format!("{} > {}", tx.last_tick, tx.first_tick));
            }
            let m = match mode.get_untracked().as_str() {
                "fill" => CurveMode::Fill,
                "line" => CurveMode::Line,
                _ => CurveMode::Auto,
            };
            let colour = picked.get_untracked();
            let (d, crop) = trace_image(
                width,
                height,
                &rgba,
                sel.get_untracked(),
                first,
                last,
                m,
                colour,
            )?;
            // a curve clicked in a chart of several: the detector gives the
            // axes, the curve is followed from the click
            let followed = (|| {
                // a spectrum-coloured fill: one colour names none of it
                if d.calibration.spectrum_fill {
                    return None;
                }
                let (c, sd) = (colour?, seed.get_untracked()?);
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
                let placed = PlacedImage {
                    x0: 0.0,
                    y0: 0.0,
                    x1: width as f64,
                    y1: height as f64,
                    width,
                    height,
                    rgba: &rgba,
                };
                follow_raster(&placed, c, COLOUR_TOLERANCE, sd, &cal2, plot)
            })();
            let s = clip(
                followed.unwrap_or_else(|| Sampled {
                    wavelengths: d.wavelengths.clone(),
                    values: d.values.clone(),
                    gaps_nm: 0,
                }),
                first,
                last,
            );
            let mut tr = traced_from(&s, tx.kind_raster.clone(), &tx);
            tr.notes.extend(d.warnings.clone());
            Ok(tr)
        })();
        if kind.get_untracked() == ChartKind::Light {
            // the x values are angles: one curve, relative
            picture_curves.set(Some(outcome.map(|tr| LdcCurves {
                first: ldc::cartesian_half_planes(&tr.wavelengths, &tr.values),
                second: None,
            })));
            return;
        }
        result.set(Some(outcome));
    };

    Effect::new(move |_| {
        if auto_run.get() {
            auto_run.set(false);
            run_image();
        }
    });

    // view size of the shown thing (page points or picture pixels)
    let view_size = move || -> (f64, f64) {
        match pending.get() {
            Some(PendingChart::Image { width, height, .. }) => (width as f64, height as f64),
            Some(PendingChart::Pdf { .. }) => items
                .get()
                .map(|it| (it.width, it.height))
                .unwrap_or((612.0, 792.0)),
            _ => (1.0, 1.0),
        }
    };

    // a click (not a drag): pick the curve under the pointer
    let pick_at = move |x: f64, y: f64| match pending.get_untracked() {
        Some(PendingChart::Image {
            width,
            height,
            rgba,
            ..
        }) => {
            // the coloured pixel nearest to the click (a more saturated
            // neighbour may belong to another curve)
            let mut best: Option<([u8; 3], i64)> = None;
            for dy in -3i64..=3 {
                for dx in -3i64..=3 {
                    let (px, py) = (x as i64 + dx, y as i64 + dy);
                    if px < 0 || py < 0 || px >= width as i64 || py >= height as i64 {
                        continue;
                    }
                    let o = (py as usize * width + px as usize) * 4;
                    let c = [rgba[o], rgba[o + 1], rgba[o + 2]];
                    let sat = *c.iter().max().unwrap() as i32 - *c.iter().min().unwrap() as i32;
                    let d2 = dx * dx + dy * dy;
                    if sat >= 40 && best.map(|b| d2 < b.1).unwrap_or(true) {
                        best = Some((c, d2));
                    }
                }
            }
            if let Some((c, _)) = best {
                picked.set(Some(c));
                seed.set(Some((x, y)));
            }
        }
        Some(PendingChart::Pdf { .. }) => {
            let it = items.get_untracked();
            let dec = decoded.get_untracked();
            if kind.get_untracked() == ChartKind::Light {
                let cands = ldc_cands.get_untracked();
                if let Some((k, _)) = nearest_candidate(&cands, x, y, it.as_deref(), &dec) {
                    if ldc_active.get_untracked() == 0 {
                        ldc_first.set(Some(k));
                        ldc_active.set(1);
                    } else {
                        ldc_second.set(Some(k));
                    }
                }
                return;
            }
            let cands = candidates.get_untracked();
            match nearest_candidate(&cands, x, y, it.as_deref(), &dec) {
                Some((k, false)) => {
                    seed.set(None);
                    choice.set(Some(k));
                }
                Some((k, true)) => {
                    seed.set(Some((x, y)));
                    choice.set(Some(k));
                }
                None => {}
            }
        }
        _ => {}
    };

    let on_down = move |ev: web_sys::PointerEvent| {
        let (vw, vh) = view_size();
        if let Some(p) = view_pos(&ev, vw, vh) {
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            {
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
            drag.set(Some(p));
            drag_now.set(Some(p));
        }
    };
    let on_move = move |ev: web_sys::PointerEvent| {
        if drag.get_untracked().is_some() {
            let (vw, vh) = view_size();
            if let Some(p) = view_pos(&ev, vw, vh) {
                drag_now.set(Some(p));
            }
        }
    };
    let on_up = move |ev: web_sys::PointerEvent| {
        let Some(a) = drag.get_untracked() else {
            return;
        };
        drag.set(None);
        let (vw, vh) = view_size();
        let b = view_pos(&ev, vw, vh).unwrap_or(a);
        // a click: less than ~1 % of the view
        if (b.0 - a.0).abs() < vw * 0.008 && (b.1 - a.1).abs() < vh * 0.008 {
            drag_now.set(None);
            pick_at(b.0, b.1);
            return;
        }
        sel.set(Some(Rect::new(a, b)));
        choice.set(None);
        seed.set(None);
        drag_now.set(None);
        ldc_first.set(None);
        ldc_second.set(None);
        ldc_active.set(0);
        // one curve: take it at once
        if kind.get_untracked() == ChartKind::Light {
            if ldc_cands.with_untracked(|c| c.len() == 1) {
                ldc_first.set(Some(0));
                ldc_active.set(1);
            }
        } else if candidates.with_untracked(|c| c.len() == 1) {
            choice.set(Some(0));
        }
    };

    // actions
    let spd = move |tr: &Traced| {
        let label = name.get_untracked();
        let src = source.get_untracked();
        let text = eulumdat_digitize::spd_text(
            if label.trim().is_empty() {
                "spectrum"
            } else {
                label.trim()
            },
            &tr.origin,
            (!src.trim().is_empty()).then_some(src.trim()),
            &tr.wavelengths,
            &tr.values,
        );
        // how it was digitized, so it can be redone from the document
        let is_pdf = matches!(pending.get_untracked(), Some(PendingChart::Pdf { .. }));
        let colour = if is_pdf {
            choice
                .get_untracked()
                .and_then(|i| candidates.with_untracked(|c| c.get(i).map(|k| k.colour)))
        } else {
            picked.get_untracked()
        };
        let preset = Preset {
            page: if is_pdf { page.get_untracked() } else { 0 },
            rect: sel.get_untracked(),
            colour,
            seed: seed.get_untracked(),
            ticks: (!is_pdf)
                .then(|| {
                    Some((
                        first_nm.get_untracked().trim().parse().ok()?,
                        last_nm.get_untracked().trim().parse().ok()?,
                    ))
                })
                .flatten(),
        };
        let doc = ci.and_then(|c| c.document.get_untracked());
        let line = provenance_line(doc.as_deref(), &preset);
        // after the "# Source:" line (or the first comment lines)
        let mut out = String::with_capacity(text.len() + line.len() + 1);
        let mut placed = false;
        for l in text.lines() {
            if !placed && !l.starts_with('#') {
                out.push_str(&line);
                out.push('\n');
                placed = true;
            }
            out.push_str(l);
            out.push('\n');
        }
        out
    };
    // project mode: attach to a project luminaire / keep as a spectrum
    let do_attach_project = move |_| {
        let (Some(Ok(tr)), Some(tg), Some(ctx)) =
            (result.get_untracked(), target(), super::projects_ui::ctx())
        else {
            return;
        };
        let lum = attach_to.get_untracked();
        if lum.is_empty() {
            return;
        }
        ctx.attach_spectrum_to(
            &tg.project,
            &lum,
            &format!("{}.spd", safe_file_name(&name.get_untracked())),
            &spd(&tr),
        );
        close();
    };
    let do_save_project = move |_| {
        let (Some(Ok(tr)), Some(tg), Some(ctx)) =
            (result.get_untracked(), target(), super::projects_ui::ctx())
        else {
            return;
        };
        let item = crate::projects::ProjectItem::new(
            &format!("{}.spd", safe_file_name(&name.get_untracked())),
            spd(&tr),
            crate::projects::ItemKind::Luminaire,
            crate::library::LibrarySource::LocalFile,
            js_sys::Date::now(),
        );
        ctx.add_to(&tg.project, item);
        close();
    };
    let base_name = move || safe_file_name(&name.get_untracked());
    let do_attach = move |_| {
        if let Some(Ok(tr)) = result.get_untracked() {
            on_attach.run(spd(&tr));
            close();
        }
    };
    let do_load = move |_| {
        if let Some(Ok(tr)) = result.get_untracked() {
            on_spd.run((format!("{}.spd", base_name()), spd(&tr)));
            close();
        }
    };
    let do_spd = move |_| {
        if let Some(Ok(tr)) = result.get_untracked() {
            super::file_handler::download_file(
                &format!("{}.spd", base_name()),
                &spd(&tr),
                "text/plain",
            );
        }
    };
    let do_spdx = move |_| {
        if let Some(Ok(tr)) = result.get_untracked() {
            if let Some(x) = spdx_text(
                &tr,
                &name.get_untracked(),
                &manufacturer.get_untracked(),
                &source.get_untracked(),
            ) {
                super::file_handler::download_file(
                    &format!("{}.spdx", base_name()),
                    &x,
                    "application/xml",
                );
            }
        }
    };

    let muted = "color: var(--text-muted, #8b949e); font-size: 0.82rem;";
    view! {
        {move || pending.get().map(|chart| {
            let tx = t();
            let is_pdf = matches!(chart, PendingChart::Pdf { .. });
            view! {
            <div class="modal-overlay" on:click=move |_| close()>
                <div class="modal-content digitize-modal chart-import-modal" on:click=|e| e.stop_propagation()
                    style="max-width: min(1200px, 96vw); width: 96vw; max-height: 94vh; overflow-y: auto;">
                    <h2 style="margin-top: 0;">{move || match kind.get() { ChartKind::Light => t().title_ldc.clone(), ChartKind::Data => t().title_data.clone(), ChartKind::Spectrum => t().title.clone() }}</h2>
                    <p class="about-subtitle">{chart.name().to_string()}</p>
                    // pictures: text recognition (optional, remembered)
                    {matches!(chart, PendingChart::Image { .. }).then(|| view! {
                        <div class="chart-import-ocr-auto-line" style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin: -4px 0 8px; font-size: 0.85rem;">
                            <label style="display: inline-flex; gap: 6px; align-items: center; cursor: pointer;">
                                <input type="checkbox" class="chart-import-ocr-auto" prop:checked=move || ocr_auto.get()
                                    on:change=move |ev| {
                                        let on = event_target_checked(&ev);
                                        ocr_auto.set(on);
                                        if let Some(st) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
                                            let _ = st.set_item(OCR_AUTO_KEY, if on { "1" } else { "0" });
                                        }
                                    } />
                                {move || t().ocr_auto.clone()}
                            </label>
                            <span class="chart-import-ocr-status" style=muted>
                                {move || {
                                    let tx = t();
                                    match ocr_state.get() {
                                        OcrState::Idle => String::new(),
                                        OcrState::Loading => tx.data_ocr_loading.clone(),
                                        OcrState::Reading => tx.data_ocr_reading.clone(),
                                        OcrState::Done { lines, secs, .. } => format!("✓ {} → {}",
                                            tx.data_ocr_done.replace("{n}", &lines.to_string()).replace("{s}", &format!("{secs:.1}")),
                                            tx.kind_data),
                                        OcrState::Failed(e) => tx.data_ocr_failed.replace("{error}", &e),
                                    }
                                }}
                            </span>
                        </div>
                    })}
                    {match &chart {
                        PendingChart::Loading { .. } => view! { <p class="chart-import-loading">{tx.reading.clone()}</p> }.into_any(),
                        PendingChart::Failed { error, .. } => view! {
                            <p class="digitize-error">{tx.failed.replace("{error}", error)}</p>
                            <div class="modal-actions"><button class="btn btn-secondary" on:click=move |_| close()>{tx.cancel.clone()}</button></div>
                        }.into_any(),
                        _ => view! {
                            <div class="chart-import-body" style="display: flex; gap: 16px; flex-wrap: wrap; align-items: flex-start;">
                                // the picture / the page, with the box overlay
                                <div style="flex: 3 1 520px; min-width: 0;">
                                    {is_pdf.then(|| {
                                        let total = match pending.get_untracked() { Some(PendingChart::Pdf { file, .. }) => file.page_count(), _ => 1 };
                                        (total > 1).then(|| view! {
                                            <div class="chart-import-pages" style="display: flex; gap: 8px; align-items: center; margin-bottom: 6px;">
                                                <button class="btn btn-secondary" style="padding: 1px 10px;" prop:disabled=move || page.get() == 0
                                                    on:click=move |_| page.update(|p| *p = p.saturating_sub(1))>"◀"</button>
                                                <span class="chart-import-page">{move || t().page.replace("{n}", &(page.get() + 1).to_string()).replace("{total}", &total.to_string())}</span>
                                                <button class="btn btn-secondary" style="padding: 1px 10px;" prop:disabled=move || { page.get() + 1 >= total }
                                                    on:click=move |_| page.update(|p| *p = (*p + 1).min(total - 1))>"▶"</button>
                                            </div>
                                        })
                                    })}
                                    <p style=format!("{muted} margin: 0 0 6px;")>{move || if is_pdf { t().box_hint.clone() } else if light() { t().ldc_picture_note.clone() } else { t().image_hint.clone() }}</p>
                                    <div class="chart-import-view" style="position: relative; border: 1px solid var(--border, #30363d); border-radius: 6px; overflow: hidden; background: #fff;">
                                        {move || match pending.get() {
                                            Some(PendingChart::Image { url, width, height, .. }) => view! {
                                                <img src=url width=width height=height style="display: block; width: 100%; height: auto;" alt="" />
                                            }.into_any(),
                                            _ => view! { <div class="chart-import-page-svg" inner_html=move || page_markup.get()></div> }.into_any(),
                                        }}
                                        <svg class="chart-import-overlay"
                                            viewBox=move || { let (w, h) = view_size(); format!("0 0 {w:.2} {h:.2}") }
                                            preserveAspectRatio="none"
                                            style="position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; cursor: crosshair;"
                                            on:pointerdown=on_down on:pointermove=on_move on:pointerup=on_up>
                                            // the box being drawn / the box
                                            {move || {
                                                let r = match (drag.get(), drag_now.get()) {
                                                    (Some(a), Some(b)) => Some(Rect::new(a, b)),
                                                    _ => sel.get(),
                                                };
                                                let sw = view_size().0 / 400.0;
                                                r.map(|r| view! {
                                                    <rect x=r.x0 y=r.y0 width=r.width() height=r.height() fill="rgba(37,99,235,0.06)"
                                                        stroke="#2563eb" stroke-width=sw stroke-dasharray=format!("{} {}", sw * 4.0, sw * 3.0) />
                                                })
                                            }}
                                            // the numbers used for the axes
                                            {move || calibration.get().filter(|_| !light()).map(|c| {
                                                let r = view_size().0 / 250.0;
                                                let ybox = sel.get().map(|s| s.y1).unwrap_or(0.0);
                                                let xbox = sel.get().map(|s| s.x0).unwrap_or(0.0);
                                                view! {
                                                    {c.x_labels.iter().map(|(x, _)| view! { <circle cx=*x cy=ybox r=r fill="#16a34a" /> }).collect_view()}
                                                    {c.y_labels.iter().map(|(y, _)| view! { <circle cx=xbox cy=*y r=r fill="#16a34a" /> }).collect_view()}
                                                }
                                            })}
                                            // datasheet data: the value shown, framed
                                            {move || data_mark.get().filter(|(p, _)| *p == page.get() && data_mode()).map(|(_, r)| {
                                                let sw = view_size().0 / 250.0;
                                                let pad = sw * 2.0;
                                                view! {
                                                    <rect class="chart-import-data-mark" x=r.x0 - pad y=r.y0 - pad width=r.width() + 2.0 * pad height=r.height() + 2.0 * pad
                                                        fill="rgba(234,179,8,0.18)" stroke="#d97706" stroke-width=sw rx=sw * 2.0 />
                                                }
                                            })}
                                            // light distribution: the rings found, the chosen curves
                                            {move || {
                                                let sw = view_size().0 / 300.0;
                                                match ldc_frame.get()? {
                                                    LdcFrame::Polar(p) => Some(view! {
                                                        <g class="chart-import-ldc-rings">
                                                            {p.labels.iter().map(|(r, _)| view! {
                                                                <circle cx=p.centre.0 cy=p.centre.1 r=*r fill="none" stroke="#16a34a" stroke-width=sw stroke-dasharray=format!("{} {}", sw * 3.0, sw * 3.0) />
                                                            }).collect_view()}
                                                            <circle cx=p.centre.0 cy=p.centre.1 r=sw * 2.5 fill="#16a34a" />
                                                        </g>
                                                    }.into_any()),
                                                    LdcFrame::Cartesian(c) => {
                                                        let ybox = sel.get().map(|s| s.y1).unwrap_or(0.0);
                                                        let xbox = sel.get().map(|s| s.x0).unwrap_or(0.0);
                                                        let r = view_size().0 / 250.0;
                                                        Some(view! {
                                                            {c.x_labels.iter().map(|(x, _)| view! { <circle cx=*x cy=ybox r=r fill="#16a34a" /> }).collect_view()}
                                                            {c.y_labels.iter().map(|(y, _)| view! { <circle cx=xbox cy=*y r=r fill="#16a34a" /> }).collect_view()}
                                                        }.into_any())
                                                    }
                                                }
                                            }}
                                            {move || {
                                                let sw = view_size().0 / 220.0;
                                                let cands = ldc_cands.get();
                                                [(ldc_first.get(), "rgba(37,99,235,0.6)"), (ldc_second.get(), "rgba(234,88,12,0.6)")]
                                                    .into_iter()
                                                    .filter_map(|(i, colour)| match cands.get(i?).map(|k| &k.source) {
                                                        Some(CurveSource::Vector(lines)) => Some(lines.iter().map(|l| {
                                                            let pts = l.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect::<Vec<_>>().join(" ");
                                                            view! { <polyline points=pts fill="none" stroke=colour stroke-width=sw /> }
                                                        }).collect_view()),
                                                        _ => None,
                                                    })
                                                    .collect_view()
                                            }}
                                            // the chosen vector curve
                                            {move || {
                                                let i = choice.get()?;
                                                let sw = view_size().0 / 220.0;
                                                candidates.with(|c| match c.get(i).map(|k| &k.source) {
                                                    Some(CurveSource::Vector(lines)) => Some(lines.iter().map(|l| {
                                                        let pts = l.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect::<Vec<_>>().join(" ");
                                                        view! { <polyline points=pts fill="none" stroke="rgba(37,99,235,0.55)" stroke-width=sw /> }
                                                    }).collect_view()),
                                                    _ => None,
                                                })
                                            }}
                                        </svg>
                                    </div>
                                </div>
                                // controls and result
                                <div style="flex: 2 1 320px; min-width: 280px; display: flex; flex-direction: column; gap: 10px;">
                                    <div class="chart-import-kinds" style="display: flex; gap: 4px;">
                                        {[(ChartKind::Spectrum, "spectrum"), (ChartKind::Light, "light"), (ChartKind::Data, "data")].into_iter().map(|(k, key)| view! {
                                            <button data-kind=key
                                                class=move || format!("btn chart-import-kind {}", if kind.get() == k { "btn-primary" } else { "btn-secondary" })
                                                style="padding: 2px 12px; font-size: 0.85rem;"
                                                on:click=move |_| kind.set(k)>
                                                {move || match k { ChartKind::Spectrum => t().kind_spectrum.clone(), ChartKind::Light => t().kind_ldc.clone(), ChartKind::Data => t().kind_data.clone() }}
                                            </button>
                                        }).collect_view()}
                                    </div>
                                    // datasheet data
                                    <div class="chart-import-data-section" style=move || format!("display: {}; flex-direction: column; gap: 10px;", if data_mode() { "flex" } else { "none" })>
                                        {if is_pdf {
                                            view! {
                                                <DatasheetPanel facts=Signal::derive(move || data_facts.with(|d| d.1.clone())) choice=data_choice
                                                    pages=Signal::derive(data_pages)
                                                    on_show=Callback::new(move |(p, r): (usize, Rect)| { page.set(p); data_mark.set(Some((p, r))); })
                                                    on_use_ldc=Callback::new(use_for_ldc) on_use_spectrum=Callback::new(use_for_spectrum) />
                                            }.into_any()
                                        } else {
                                            view! {
                                                // a picture: text recognition on request, then the same panel
                                                <div class="chart-import-ocr" style="display: flex; flex-direction: column; gap: 6px;">
                                                    {move || {
                                                        let tx = t();
                                                        match ocr_state.get() {
                                                            OcrState::Idle => view! {
                                                                <button class="btn btn-primary chart-import-ocr-run" on:click=move |_| run_ocr()>{tx.data_ocr_button.clone()}</button>
                                                                <p style=format!("{muted} margin: 0;")>{tx.data_ocr_size.clone()}</p>
                                                            }.into_any(),
                                                            OcrState::Loading => view! { <p class="chart-import-ocr-busy" style=format!("{muted} margin: 0;")>{tx.data_ocr_loading.clone()}</p> }.into_any(),
                                                            OcrState::Reading => view! { <p class="chart-import-ocr-busy" style=format!("{muted} margin: 0;")>{tx.data_ocr_reading.clone()}</p> }.into_any(),
                                                            OcrState::Done { lines, secs, .. } => view! {
                                                                <p class="chart-import-ocr-done" data-lines=lines.to_string() style=format!("{muted} margin: 0;")>
                                                                    {tx.data_ocr_done.replace("{n}", &lines.to_string()).replace("{s}", &format!("{secs:.1}"))}
                                                                </p>
                                                                <p style="margin: 0; font-size: 0.82rem; color: var(--warning, #d29922);">{tx.data_ocr_note.clone()}</p>
                                                            }.into_any(),
                                                            OcrState::Failed(e) => view! {
                                                                <p class="digitize-error chart-import-ocr-failed">{tx.data_ocr_failed.replace("{error}", &e)}</p>
                                                                <button class="btn btn-secondary chart-import-ocr-run" on:click=move |_| run_ocr()>{tx.data_ocr_button.clone()}</button>
                                                            }.into_any(),
                                                        }
                                                    }}
                                                </div>
                                                <div style=move || format!("display: {};", if matches!(ocr_state.get(), OcrState::Done { .. }) { "block" } else { "none" })>
                                                    <DatasheetPanel facts=Signal::derive(move || data_facts.with(|d| d.1.clone())) choice=data_choice
                                                        pages=Signal::derive(data_pages)
                                                        on_show=Callback::new(move |(p, r): (usize, Rect)| { data_mark.set(Some((p, r))); })
                                                        on_use_ldc=Callback::new(use_for_ldc) on_use_spectrum=Callback::new(use_for_spectrum) />
                                                </div>
                                            }.into_any()
                                        }}
                                    </div>
                                    // light distribution
                                    <div class="chart-import-ldc" style=move || format!("display: {}; flex-direction: column; gap: 10px;", if light() { "flex" } else { "none" })>
                                        {if is_pdf {
                                            view! {
                                                // built once per chart (not inside a closure on the box: closing
                                                // the dialog changes the box and the curves in one tick, and a
                                                // component made in such a closure ran once more after disposal)
                                                <LdcFrameLine frame=ldc_frame.into() show=Signal::derive(move || sel.get().is_some()) />
                                                <LdcSlots candidates=ldc_cands.into() first=ldc_first second=ldc_second active=ldc_active
                                                    show=Signal::derive(move || ldc_frame.get().is_some()) />
                                            }.into_any()
                                        } else {
                                            view! {
                                                <div class="digitize-form" style="display: flex; gap: 8px; flex-wrap: wrap;">
                                                    <label class="form-group" style="font-size: 0.82rem;">{tx.first_angle.clone()}
                                                        <input class="chart-import-ldc-first" type="number" step="1" style="width: 6em;" prop:value=move || first_nm.get() on:input=move |ev| { ticks_touched.set(true); first_nm.set(event_target_value(&ev)); } /></label>
                                                    <label class="form-group" style="font-size: 0.82rem;">{tx.last_angle.clone()}
                                                        <input class="chart-import-ldc-last" type="number" step="1" style="width: 6em;" prop:value=move || last_nm.get() on:input=move |ev| { ticks_touched.set(true); last_nm.set(event_target_value(&ev)); } /></label>
                                                </div>
                                                {ticks_line()}
                                                <div class="modal-actions" style="justify-content: flex-start;">
                                                    <button class="btn btn-primary chart-import-ldc-trace" on:click=move |_| run_image()>{tx.trace.clone()}</button>
                                                </div>
                                            }.into_any()
                                        }}
                                        <LdcPanel curves=ldc_curves.into() hint=ldc_hint.into() name=name manufacturer=manufacturer source=source
                                            target=Signal::derive(target) on_done=Callback::new(move |_| close())
                                            lamp_lm=lamp_lm watts=watts extras=ldt_extras.into() />
                                    </div>
                                    // spectrum
                                    <div class="chart-import-spectrum" style=move || format!("display: {}; flex-direction: column; gap: 10px;", if kind.get() == ChartKind::Spectrum { "flex" } else { "none" })>
                                    {if is_pdf {
                                        view! {
                                            // axes
                                            {move || sel.get().map(|_| match calibration.get() {
                                                Some(c) => {
                                                    let tx = t();
                                                    let (lo, hi) = (c.x_labels.first().map(|l| l.1).unwrap_or(0.0), c.x_labels.last().map(|l| l.1).unwrap_or(0.0));
                                                    let mut line = tx.axes_found.replace("{from}", &format!("{lo:.0}")).replace("{to}", &format!("{hi:.0}")).replace("{n}", &c.x_labels.len().to_string());
                                                    if let (Some(a), Some(b)) = (c.y_labels.first(), c.y_labels.last()) {
                                                        line.push_str(&format!(", {}", tx.axes_y.replace("{lo}", &format!("{}", a.1)).replace("{hi}", &format!("{}", b.1))));
                                                    }
                                                    view! { <p class="chart-import-axes" style="margin: 0; color: #16a34a; font-size: 0.85rem;">{format!("✓ {line}")}</p> }.into_any()
                                                }
                                                None => view! {
                                                    <div class="chart-import-axes-missing">
                                                        <p style="margin: 0 0 4px; color: var(--warning, #d29922); font-size: 0.85rem;">{t().axes_missing.clone()}</p>
                                                        <div style="display: flex; gap: 8px;">
                                                            <label style="font-size: 0.82rem;">{t().left_nm.clone()}
                                                                <input type="number" style="width: 6em;" prop:value=move || left_nm.get() on:input=move |ev| left_nm.set(event_target_value(&ev)) /></label>
                                                            <label style="font-size: 0.82rem;">{t().right_nm.clone()}
                                                                <input type="number" style="width: 6em;" prop:value=move || right_nm.get() on:input=move |ev| right_nm.set(event_target_value(&ev)) /></label>
                                                        </div>
                                                    </div>
                                                }.into_any(),
                                            })}
                                            // curves
                                            {move || sel.get().map(|_| {
                                                let c = candidates.get();
                                                let tx = t();
                                                if c.is_empty() {
                                                    return view! { <p class="chart-import-none" style=muted>{tx.no_curves.clone()}</p> }.into_any();
                                                }
                                                view! {
                                                    <div>
                                                        <div style="font-weight: 600; margin-bottom: 4px;">{tx.curves.clone()}</div>
                                                        <div class="chart-import-swatches" style="display: flex; gap: 6px; flex-wrap: wrap;">
                                                            {c.iter().enumerate().map(|(i, k)| {
                                                                let col = hex(k.colour);
                                                                let kind = match k.source { CurveSource::Vector(_) => "vector", _ => "raster" };
                                                                let title = format!("{col} · {kind}");
                                                                let data_colour = col.clone();
                                                                view! {
                                                                    <button class="chart-import-swatch" data-kind=kind data-colour=data_colour
                                                                        title=title
                                                                        style=move || format!("width: 30px; height: 22px; border-radius: 4px; cursor: pointer; background: {col}; border: {};",
                                                                            if choice.get() == Some(i) { "3px solid var(--text, #e6edf3)" } else { "1px solid var(--border, #30363d)" })
                                                                        on:click=move |_| { seed.set(None); choice.set(Some(i)); }></button>
                                                                }
                                                            }).collect_view()}
                                                        </div>
                                                        <p style=format!("{muted} margin: 4px 0 0;")>{tx.pick_hint.clone()}</p>
                                                    </div>
                                                }.into_any()
                                            })}
                                            {move || items.with(|it| it.as_ref().filter(|i| !i.notes.is_empty()).map(|i| {
                                                let mut n = i.notes.clone();
                                                n.dedup();
                                                view! { <p style=format!("{muted} margin: 0;")>{t().skipped.replace("{notes}", &n.join("; "))}</p> }
                                            }))}
                                        }.into_any()
                                    } else {
                                        view! {
                                            <div class="digitize-form" style="display: flex; gap: 8px; flex-wrap: wrap;">
                                                <label class="form-group" style="font-size: 0.82rem;">{tx.first_tick.clone()}
                                                    <input id="digitize-first" type="number" step="1" style="width: 6em;" prop:value=move || first_nm.get() on:input=move |ev| { ticks_touched.set(true); first_nm.set(event_target_value(&ev)); } /></label>
                                                <label class="form-group" style="font-size: 0.82rem;">{tx.last_tick.clone()}
                                                    <input id="digitize-last" type="number" step="1" style="width: 6em;" prop:value=move || last_nm.get() on:input=move |ev| { ticks_touched.set(true); last_nm.set(event_target_value(&ev)); } /></label>
                                                <label class="form-group" style="font-size: 0.82rem;">{tx.mode.clone()}
                                                    <select id="digitize-mode" prop:value=move || mode.get() on:change=move |ev| mode.set(event_target_value(&ev))>
                                                        <option value="auto">{tx.mode_auto.clone()}</option>
                                                        <option value="fill">{tx.mode_fill.clone()}</option>
                                                        <option value="line">{tx.mode_line.clone()}</option>
                                                    </select></label>
                                            </div>
                                            {ticks_line()}
                                            <div style="display: flex; gap: 8px; align-items: center; font-size: 0.82rem;">
                                                {move || match picked.get() {
                                                    Some(c) => view! {
                                                        <span class="chart-import-picked" style=format!("display: inline-block; width: 18px; height: 14px; border-radius: 3px; background: {};", hex(c))></span>
                                                        <span>{t().colour_picked.clone()}</span>
                                                        <button class="btn btn-secondary" style="padding: 0 6px;" on:click=move |_| { picked.set(None); seed.set(None); }>"✕"</button>
                                                    }.into_any(),
                                                    None => view! { <span style=muted>{t().colour_any.clone()}</span> }.into_any(),
                                                }}
                                                {move || sel.get().map(|_| view! {
                                                    <button class="btn btn-secondary" style="padding: 0 8px;" on:click=move |_| sel.set(None)>{t().box_clear.clone()}</button>
                                                })}
                                            </div>
                                            <div class="modal-actions" style="justify-content: flex-start;">
                                                <button class="btn btn-primary digitize-trace" on:click=move |_| run_image()>{tx.trace.clone()}</button>
                                            </div>
                                        }.into_any()
                                    }}
                                    // the result
                                    {move || result.get().map(|r| match r {
                                        Ok(tr) => {
                                            let tx = t();
                                            let lo = tr.wavelengths.first().copied().unwrap_or(0.0);
                                            let hi = tr.wavelengths.last().copied().unwrap_or(0.0);
                                            view! {
                                                <div class="digitize-result chart-import-result" data-peak=format!("{}", tr.wavelengths.get(tr.values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|m| m.0).unwrap_or(0)).copied().unwrap_or(0.0))
                                                    style="border-top: 1px solid var(--border, #30363d); padding-top: 8px;">
                                                    <svg viewBox="0 0 300 112" class="digitize-preview" role="img" style="width: 100%; height: auto;">
                                                        <polyline points=preview_points(&tr) fill="none" stroke="currentColor" stroke-width="1.5" />
                                                        <text x="0" y="111" font-size="9" fill="currentColor">{format!("{lo:.0} nm")}</text>
                                                        <text x="300" y="111" font-size="9" fill="currentColor" text-anchor="end">{format!("{hi:.0} nm")}</text>
                                                    </svg>
                                                    <p class="digitize-peaks" style="margin: 4px 0; font-size: 0.85rem;">{if tr.peaks.is_empty() { tx.no_peaks.clone() } else { tx.peaks.replace("{peaks}", &tr.peaks) }}</p>
                                                    <p class="digitize-summary" style=format!("{muted} margin: 0;")>{tr.summary.clone()}</p>
                                                    {tr.notes.iter().map(|n| view! { <p style=format!("{muted} margin: 2px 0 0;")>{n.clone()}</p> }).collect_view()}
                                                    <div style="display: grid; grid-template-columns: auto 1fr; gap: 4px 8px; margin-top: 8px; font-size: 0.85rem; align-items: center;">
                                                        <span>{tx.name.clone()}</span>
                                                        <input type="text" class="chart-import-name" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                                                        <span>{tx.manufacturer.clone()}</span>
                                                        <input type="text" class="chart-import-manufacturer" prop:value=move || manufacturer.get() on:input=move |ev| manufacturer.set(event_target_value(&ev)) />
                                                        <span>{tx.source.clone()}</span>
                                                        <input type="text" class="chart-import-source" prop:value=move || source.get() on:input=move |ev| source.set(event_target_value(&ev)) />
                                                    </div>
                                                    <p style=format!("{muted} margin: 4px 0 0;")>{tx.saved_note.clone()}</p>
                                                    <div class="modal-actions" style="flex-wrap: wrap; justify-content: flex-start; gap: 6px; margin-top: 8px;">
                                                        {move || match target() {
                                                            // from the project editor: that project's luminaires
                                                            Some(tg) => {
                                                                let lums: Vec<(String, String)> = super::projects_ui::ctx()
                                                                    .and_then(|c| c.with_project(&tg.project, |p| {
                                                                        p.luminaires().filter(|i| !i.is_spectrum()).map(|i| (i.id.clone(), i.name.clone())).collect()
                                                                    }))
                                                                    .unwrap_or_default();
                                                                let tx = t();
                                                                view! {
                                                                    {(!lums.is_empty()).then(|| view! {
                                                                        <span style="display: inline-flex; gap: 6px; align-items: center;">
                                                                            <span style="font-size: 0.85rem;">{tx.attach_project.clone()}</span>
                                                                            <select class="chart-import-attach-to" on:change=move |ev| attach_to.set(event_target_value(&ev))>
                                                                                <option value="" selected=move || attach_to.get().is_empty()>"—"</option>
                                                                                {lums.into_iter().map(|(id, n)| {
                                                                                    let i2 = id.clone();
                                                                                    view! { <option value=id selected=move || attach_to.get() == i2>{n}</option> }
                                                                                }).collect_view()}
                                                                            </select>
                                                                            <button class="btn btn-primary chart-import-attach-project" on:click=do_attach_project
                                                                                prop:disabled=move || attach_to.get().is_empty()>{tx.attach_button.clone()}</button>
                                                                        </span>
                                                                    })}
                                                                    <button class="btn btn-secondary chart-import-save-project" on:click=do_save_project>{tx.save_project.clone()}</button>
                                                                }.into_any()
                                                            }
                                                            None => view! {
                                                                {move || luminaire.get().map(|lum| view! {
                                                                    <button class="btn btn-primary chart-import-attach" on:click=do_attach title=t().attach_title.clone()>
                                                                        {t().attach.replace("{name}", &lum)}
                                                                    </button>
                                                                })}
                                                                <button class="btn btn-secondary chart-import-load" on:click=do_load>{t().load_alone.clone()}</button>
                                                            }.into_any(),
                                                        }}
                                                        <button class="btn btn-secondary chart-import-spdx" on:click=do_spdx>{tx.download_spdx.clone()}</button>
                                                        <button class="btn btn-secondary chart-import-spd" on:click=do_spd>{tx.download_spd.clone()}</button>
                                                    </div>
                                                </div>
                                            }.into_any()
                                        }
                                        Err(e) => view! { <p class="digitize-error">{e}</p> }.into_any(),
                                    })}
                                    </div>
                                    <div class="modal-actions" style="justify-content: flex-start;">
                                        <button class="btn btn-secondary" on:click=move |_| close()>{t().cancel.clone()}</button>
                                    </div>
                                </div>
                            </div>
                        }.into_any(),
                    }}
                </div>
            </div>
            }
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `# digitize:` line reads back as written, inside a .spd text.
    #[test]
    fn provenance_round_trip() {
        let preset = Preset {
            page: 1,
            rect: Some(Rect::new((331.0, 546.0), (581.25, 726.5))),
            colour: Some([255, 219, 27]),
            seed: Some((450.5, 560.25)),
            ticks: Some((380.0, 780.0)),
        };
        let line = provenance_line(Some("abc123"), &preset);
        assert_eq!(
            line,
            "# digitize: doc=abc123; page=2; box=331.00,546.00,581.25,726.50; colour=#ffdb1b; seed=450.50,560.25; ticks=380,780"
        );
        let text = format!("# Amber\n# Source: x.pdf, page 2\n{line}\n590\t1.000000\n");
        let (doc, back) = provenance(&text).unwrap();
        assert_eq!(doc.as_deref(), Some("abc123"));
        assert_eq!(back, preset);
        // a spectrum not digitized here has none
        assert!(provenance("# a lamp\n590\t1\n").is_none());
        // a picture without a document or box
        let p2 = Preset {
            page: 0,
            ..Default::default()
        };
        let (d2, b2) = provenance(&provenance_line(None, &p2)).unwrap();
        assert!(d2.is_none());
        assert_eq!(b2, p2);
    }
}
