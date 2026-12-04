//! Pictures and text recognition through the browser, for the parts of the
//! web that still read files themselves (the floor view): a blob decoded by
//! `createImageBitmap`, a PDF page's picture with its mask and flips, the
//! OCR models fetched once from the app's own `ocr/` folder, a pause that
//! lets a progress line paint. (Shared screens decode in Rust.)

use eulumdat_app::chart::Decoded;
use eulumdat_digitize::pdf::{ImageData, MaskData};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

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
pub async fn decode_blob(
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

pub fn bytes_blob(bytes: &[u8], mime: &str) -> Result<web_sys::Blob, String> {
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
pub async fn decode_page_image(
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

/// localStorage: read pictures' text as soon as they open ("1").
pub const OCR_AUTO_KEY: &str = "eulumdat_ocr_auto";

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
pub async fn ocr_models() -> Result<std::rc::Rc<eulumdat_digitize::ocr::Ocr>, String> {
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

/// Let the browser paint (a progress line) before a long computation.
pub async fn pause(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = JsFuture::from(p).await;
}
