//! Write a synthetic TM-25 ray file with a wavelength per ray, for checking
//! the spectral virtual goniometer: blue rays (450 nm) within 25° of the
//! axis, amber rays (595 nm) between 40° and 70°, from a 2 × 2 mm emitter,
//! radiometric (TM-25 needs radiant flux with per-ray wavelengths), equal
//! power per ray. Our own numbers, not a product.
//!
//! ```text
//! cargo run -p eulumdat-tm25 --example make_coloured_rayfile -- out.TM25RAY [rays]
//! ```
//!
//! 40 000 rays unless a number is given (a small file for a test: 2000).

use eulumdat_tm25::{to_bytes, Header, KnownDataFlags, Ray, SpectralId};

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "coloured.TM25RAY".into());
    let mut flags = KnownDataFlags::radiometric();
    flags.wavelength = true;
    let mut h = Header::new(flags);
    h.spectral_id = SpectralId::PerRayWavelength;
    h.min_wavelength_nm = Some(450.0);
    h.max_wavelength_nm = Some(595.0);
    h.text.raw[0] = "two-colour test emitter (synthetic)".into();
    h.text.raw[1] = "eulumdat-rs".into();

    let n = std::env::args()
        .nth(2)
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(40_000);
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut rays = Vec::with_capacity(n);
    let mut total_w = 0.0f64;
    for i in 0..n {
        let blue = i % 2 == 0;
        // uniform in solid angle inside the zone
        let (g_lo, g_hi): (f64, f64) = if blue { (0.0, 25.0) } else { (40.0, 70.0) };
        let (c_lo, c_hi) = (g_lo.to_radians().cos(), g_hi.to_radians().cos());
        let cos_g = c_lo + (c_hi - c_lo) * next();
        let sin_g = (1.0 - cos_g * cos_g).max(0.0).sqrt();
        let phi = 2.0 * std::f64::consts::PI * next();
        let (x, y) = (next() * 2.0 - 1.0, next() * 2.0 - 1.0);
        let w = 1e-4f64;
        total_w += w;
        let mut r = Ray::new(
            [x as f32, y as f32, 0.0],
            [
                (sin_g * phi.cos()) as f32,
                (sin_g * phi.sin()) as f32,
                cos_g as f32,
            ],
        )
        .with_wavelength(if blue { 450.0 } else { 595.0 });
        r.radiant_flux_w = Some(w as f32);
        rays.push(r);
    }
    h.radiant_flux_w = total_w as f32;
    std::fs::write(&out, to_bytes(&h, &rays).expect("encode")).expect("write");
    println!("wrote {out}: {n} rays, {total_w:.3} W");
}
