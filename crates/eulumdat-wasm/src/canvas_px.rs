//! Canvas pixel calls for both web-sys builds: with `web_sys_unstable_apis`
//! (wasm32, set in `.cargo/config.toml` because wgpu 30 needs
//! `web_sys::VideoFrame`) `getImageData` / `putImageData` take the spec's
//! integer coordinates; without it (host-target checks of the workspace)
//! they take floats.

use wasm_bindgen::JsValue;
use web_sys::{CanvasRenderingContext2d, ImageData};

/// The pixels of the canvas area from the origin, `w` × `h`.
pub fn get_image_data(
    ctx: &CanvasRenderingContext2d,
    w: u32,
    h: u32,
) -> Result<ImageData, JsValue> {
    #[cfg(web_sys_unstable_apis)]
    return ctx.get_image_data(0, 0, w as i32, h as i32);
    #[cfg(not(web_sys_unstable_apis))]
    return ctx.get_image_data(0.0, 0.0, w as f64, h as f64);
}

/// Put `image` at the canvas origin.
pub fn put_image_data(ctx: &CanvasRenderingContext2d, image: &ImageData) -> Result<(), JsValue> {
    #[cfg(web_sys_unstable_apis)]
    return ctx.put_image_data(image, 0, 0);
    #[cfg(not(web_sys_unstable_apis))]
    return ctx.put_image_data(image, 0.0, 0.0);
}
