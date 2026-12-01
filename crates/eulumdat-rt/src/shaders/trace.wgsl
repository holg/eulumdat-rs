// eulumdat-rt: Monte Carlo photon tracing compute shader
//
// Phase 2: Full tracing with geometry intersection + materials.
// Each invocation traces one photon through the scene.

struct TraceConfig {
    detector_c_bins: u32,
    detector_g_bins: u32,
    detector_c_res: f32,
    detector_g_res: f32,
    seed_offset: u32,
    num_photons: u32,
    source_type: u32,       // 0=isotropic, 1=lambertian, 2=from_lvk, 3=area_source
    source_flux: f32,
    num_primitives: u32,
    max_bounces: u32,
    rr_threshold: f32,
    // CDF parameters for FromLvk source
    cdf_g_steps: u32,       // number of gamma steps in CDF
    cdf_c_steps: u32,       // number of C steps in CDF
    cdf_g_max: f32,         // max gamma angle (degrees)
    // Spectral mode: 0 = monochromatic (555 nm), 1 = sample from wavelength CDF
    // and accumulate weighted channel bins.
    spectral_mode: u32,
    wl_cdf_len: u32,        // number of entries in the wavelength CDF
    // Area source parameters (source_type=3)
    area_center: vec3<f32>,
    _pad0: f32,
    area_normal: vec3<f32>,
    _pad1: f32,
    area_u_axis: vec3<f32>,
    area_half_width: f32,
    area_half_height: f32,
    // 1: light the scene turns back upwards (+Z) returns into the luminaire
    // and is not detected (TracerConfig::absorb_returned of the CPU tracer)
    absorb_returned: u32,
    _pad3: u32,
    _pad4: u32,
}

// Material types
const MAT_ABSORBER: u32 = 0u;
const MAT_DIFFUSE_REFL: u32 = 1u;
const MAT_SPECULAR_REFL: u32 = 2u;
const MAT_MIXED_REFL: u32 = 3u;
const MAT_CLEAR_TRANS: u32 = 4u;
const MAT_DIFFUSE_TRANS: u32 = 5u;

// Primitive types
const PRIM_SHEET: u32 = 0u;

struct GpuPrimitive {
    ptype: u32,
    material_id: u32,
    _pad0: u32,
    _pad1: u32,
    // Sheet: center(3), normal(3), u_axis(3), half_width, half_height, thickness
    params: array<f32, 12>,
}

struct GpuMaterial {
    mtype: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    reflectance: f32,
    ior: f32,
    transmittance: f32,
    min_reflectance: f32,
    absorption_coeff: f32,
    scattering_coeff: f32,
    asymmetry: f32,
    thickness: f32,
}

@group(0) @binding(0) var<storage, read_write> detector_bins: array<atomic<u32>>;
@group(0) @binding(1) var<uniform> config: TraceConfig;
@group(0) @binding(2) var<storage, read> primitives: array<GpuPrimitive>;
@group(0) @binding(3) var<storage, read> materials: array<GpuMaterial>;
// CDF for FromLvk source: marginal_g (g_steps) + conditional_c (g_steps * c_steps)
@group(0) @binding(4) var<storage, read> cdf_data: array<f32>;
// Wavelength CDF for the source spectrum: pairs of (wavelength_nm, cumulative)
// flattened as [w0, c0, w1, c1, ...], length = wl_cdf_len entries (2*len floats).
@group(0) @binding(5) var<storage, read> wl_cdf: array<f32>;
// Weighted channel bins (spectral mode): 4 atomics per direction bin —
// [X, Y, Z, scotopic], fixed-point ×1000.
@group(0) @binding(6) var<storage, read_write> channel_bins: array<atomic<u32>>;
// Spectral LUT: 81 nodes × vec4 [X, Y, Z, scotopic] at 5 nm (flattened).
@group(0) @binding(7) var<storage, read> spectral_lut: array<f32>;

// ============================================================================
// Spectral weighting LUTs — uploaded at full 5 nm resolution.
//
// The `spectral_lut` buffer holds 81 nodes (380..780 nm @ 5 nm), each a vec4
// [X, Y, Z, scotopic]. Uploaded from eulumdat-spectrum's exact tables, so the
// GPU colorimetry matches the CPU to within Monte Carlo noise (no coarse-LUT
// chromaticity error).
// ============================================================================

const LUT_NODES: u32 = 81u;

fn lut_sample(wl: f32) -> vec4<f32> {
    if (wl <= 380.0 || wl >= 780.0) { return vec4<f32>(0.0); }
    let pos = (wl - 380.0) / 5.0;
    let i0 = u32(floor(pos));
    let i1 = min(i0 + 1u, LUT_NODES - 1u);
    let t = pos - f32(i0);
    let a = vec4<f32>(
        spectral_lut[i0 * 4u + 0u], spectral_lut[i0 * 4u + 1u],
        spectral_lut[i0 * 4u + 2u], spectral_lut[i0 * 4u + 3u]
    );
    let b = vec4<f32>(
        spectral_lut[i1 * 4u + 0u], spectral_lut[i1 * 4u + 1u],
        spectral_lut[i1 * 4u + 2u], spectral_lut[i1 * 4u + 3u]
    );
    return a * (1.0 - t) + b * t;
}

/// Sample a wavelength from the source-spectrum CDF (piecewise-linear invert).
fn sample_wavelength() -> f32 {
    let n = config.wl_cdf_len;
    if (n < 2u) { return 555.0; }
    let xi = random_f32();
    // Linear scan (CDFs are short — 81 entries max). wl_cdf layout: [w,c,w,c,...]
    var i = 1u;
    for (; i < n; i++) {
        if (wl_cdf[i * 2u + 1u] >= xi) { break; }
    }
    i = min(i, n - 1u);
    let c0 = wl_cdf[(i - 1u) * 2u + 1u];
    let c1 = wl_cdf[i * 2u + 1u];
    let w0 = wl_cdf[(i - 1u) * 2u];
    let w1 = wl_cdf[i * 2u];
    if (c1 <= c0) { return w0; }
    let t = (xi - c0) / (c1 - c0);
    return w0 + t * (w1 - w0);
}

// ============================================================================
// RNG: PCG
// ============================================================================

var<private> rng_state: u32;

fn pcg_init(id: u32, seed: u32) {
    rng_state = id * 747796405u + seed * 2891336453u + 1u;
    rng_state = rng_state * 747796405u + 2891336453u;
}

fn pcg_next() -> u32 {
    let state = rng_state;
    rng_state = state * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn random_f32() -> f32 {
    return f32(pcg_next()) / 4294967295.0;
}

// ============================================================================
// Vector math
// ============================================================================

const PI: f32 = 3.14159265358979323846;
const EPSILON: f32 = 1e-6;

fn reflect_dir(incoming: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    return incoming - 2.0 * dot(incoming, normal) * normal;
}

fn refract_dir(incoming: vec3<f32>, normal: vec3<f32>, eta: f32) -> vec3<f32> {
    let cos_i = clamp(-dot(incoming, normal), -1.0, 1.0);
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
    if (sin2_t > 1.0) { return vec3<f32>(0.0); } // TIR sentinel
    let cos_t = sqrt(1.0 - sin2_t);
    return eta * incoming + (eta * cos_i - cos_t) * normal;
}

fn fresnel_schlick(cos_theta: f32, eta_ratio: f32) -> f32 {
    let r0 = pow((1.0 - eta_ratio) / (1.0 + eta_ratio), 2.0);
    return r0 + (1.0 - r0) * pow(1.0 - cos_theta, 5.0);
}

// ============================================================================
// Direction sampling
// ============================================================================

fn random_sphere() -> vec3<f32> {
    let z = 2.0 * random_f32() - 1.0;
    let r = sqrt(max(1.0 - z * z, 0.0));
    let phi = 2.0 * PI * random_f32();
    return vec3<f32>(r * cos(phi), r * sin(phi), z);
}

/// Sample a direction from the table source (LvkCdf of eulumdat-goniosim):
/// `g_steps` rings in gamma times `c_steps` sectors in C (sector i centred on
/// i x 360 / c_steps), a cell picked by its flux, then a direction inside the
/// cell, uniform in solid angle. The same cells and rule as the CPU tracer.
fn sample_from_lvk_cdf() -> vec3<f32> {
    let g_steps = config.cdf_g_steps;
    let c_steps = config.cdf_c_steps;

    // first ring whose cumulative weight reaches u (marginal: first g_steps entries)
    let u_g = random_f32();
    var gi = 0u;
    for (var i = 0u; i < g_steps; i++) {
        if (cdf_data[i] < u_g) { gi = i + 1u; }
    }
    gi = min(gi, g_steps - 1u);
    let dg = config.cdf_g_max / f32(g_steps);
    let cos_lo = cos(radians(f32(gi) * dg));
    let cos_hi = cos(radians(f32(gi + 1u) * dg));
    let cos_g = clamp(cos_lo + (cos_hi - cos_lo) * random_f32(), -1.0, 1.0);
    let sin_g = sqrt(max(1.0 - cos_g * cos_g, 0.0));

    // sector within the ring (conditional: offset g_steps + gi * c_steps)
    let u_c = random_f32();
    let cond_offset = g_steps + gi * c_steps;
    var ci = 0u;
    for (var i = 0u; i < c_steps; i++) {
        if (cdf_data[cond_offset + i] < u_c) { ci = i + 1u; }
    }
    ci = min(ci, c_steps - 1u);
    let c_rad = radians((f32(ci) - 0.5 + random_f32()) * (360.0 / f32(c_steps)));

    return vec3<f32>(sin_g * cos(c_rad), sin_g * sin(c_rad), -cos_g);
}

fn random_cosine_hemisphere_down() -> vec3<f32> {
    let u1 = random_f32();
    let u2 = random_f32();
    let r = sqrt(u1);
    let theta = 2.0 * PI * u2;
    return vec3<f32>(r * cos(theta), r * sin(theta), -sqrt(max(1.0 - u1, 0.0)));
}

fn build_onb(n: vec3<f32>) -> mat3x3<f32> {
    var a: vec3<f32>;
    if (abs(n.x) > 0.9) { a = vec3<f32>(0.0, 1.0, 0.0); }
    else { a = vec3<f32>(1.0, 0.0, 0.0); }
    let t = normalize(cross(n, a));
    let b = normalize(cross(n, t));
    return mat3x3<f32>(t, b, n);
}

fn random_cosine_hemisphere(normal: vec3<f32>) -> vec3<f32> {
    let u1 = random_f32();
    let u2 = random_f32();
    let r = sqrt(u1);
    let theta = 2.0 * PI * u2;
    let local = vec3<f32>(r * cos(theta), r * sin(theta), sqrt(max(1.0 - u1, 0.0)));
    let onb = build_onb(normal);
    return normalize(onb * local);
}

fn sample_henyey_greenstein(incoming: vec3<f32>, g: f32) -> vec3<f32> {
    let xi = random_f32();
    var cos_theta: f32;
    if (abs(g) < 1e-6) {
        cos_theta = 1.0 - 2.0 * xi;
    } else {
        let term = (1.0 - g * g) / (1.0 - g + 2.0 * g * xi);
        cos_theta = (1.0 + g * g - term * term) / (2.0 * g);
    }
    let sin_theta = sqrt(max(1.0 - cos_theta * cos_theta, 0.0));
    let phi = 2.0 * PI * random_f32();
    let onb = build_onb(incoming);
    let local = vec3<f32>(sin_theta * cos(phi), sin_theta * sin(phi), cos_theta);
    return normalize(onb * local);
}

// ============================================================================
// Ray-Sheet intersection
// ============================================================================

struct HitRecord {
    t: f32,
    point: vec3<f32>,
    normal: vec3<f32>,
    front_face: bool,
    material_id: u32,
    valid: bool,
}

fn intersect_sheet(
    ray_origin: vec3<f32>,
    ray_dir: vec3<f32>,
    prim: GpuPrimitive,
    t_min: f32,
    t_max: f32,
) -> HitRecord {
    var hit: HitRecord;
    hit.valid = false;

    let center = vec3<f32>(prim.params[0], prim.params[1], prim.params[2]);
    let normal = vec3<f32>(prim.params[3], prim.params[4], prim.params[5]);
    let u_axis = vec3<f32>(prim.params[6], prim.params[7], prim.params[8]);
    let half_w = prim.params[9];
    let half_h = prim.params[10];

    let denom = dot(ray_dir, normal);
    if (abs(denom) < EPSILON) { return hit; }

    let t = dot(center - ray_origin, normal) / denom;
    if (t < t_min || t > t_max) { return hit; }

    let p = ray_origin + t * ray_dir;
    let local = p - center;
    let v_axis = cross(normal, u_axis);
    let u = dot(local, u_axis);
    let v = dot(local, v_axis);

    if (abs(u) > half_w || abs(v) > half_h) { return hit; }

    hit.valid = true;
    hit.t = t;
    hit.point = p;
    hit.material_id = prim.material_id;
    hit.front_face = denom < 0.0;
    if (hit.front_face) { hit.normal = normal; }
    else { hit.normal = -normal; }

    return hit;
}

fn intersect_scene(ray_origin: vec3<f32>, ray_dir: vec3<f32>) -> HitRecord {
    var closest: HitRecord;
    closest.valid = false;
    closest.t = 1e10;

    for (var i = 0u; i < config.num_primitives; i++) {
        let prim = primitives[i];
        var hit: HitRecord;

        switch (prim.ptype) {
            case 0u: { // PRIM_SHEET
                hit = intersect_sheet(ray_origin, ray_dir, prim, EPSILON, closest.t);
            }
            default: {
                continue;
            }
        }

        if (hit.valid && hit.t < closest.t) {
            closest = hit;
        }
    }

    return closest;
}

// ============================================================================
// Material interaction
// ============================================================================

const INTERACTION_ABSORBED: u32 = 0u;
const INTERACTION_REFLECTED: u32 = 1u;
const INTERACTION_TRANSMITTED: u32 = 2u;

struct Interaction {
    itype: u32,
    new_origin: vec3<f32>,
    new_dir: vec3<f32>,
    attenuation: f32,
}

/// Reflectance (x) and transmittance (y) of a plane-parallel clear pane, all
/// inner reflections summed; `transmittance` is the pane's total at normal
/// incidence. `clear_pane_rt` of eulumdat-goniosim, same formulas.
fn clear_pane_rt(cos_in: f32, ior_in: f32, transmittance: f32, min_reflectance: f32) -> vec2<f32> {
    let cos_i = clamp(abs(cos_in), 0.0, 1.0);
    let ior = max(ior_in, 1.0);
    let stepped = ior > 1.0 + 1.0e-6;
    var r0 = min_reflectance;
    var r = min_reflectance;
    var cos_t = 1.0;
    if (stepped) {
        r0 = max(fresnel_schlick(1.0, 1.0 / ior), min_reflectance);
        r = max(fresnel_schlick(cos_i, 1.0 / ior), min_reflectance);
        cos_t = sqrt(max(1.0 - (1.0 - cos_i * cos_i) / (ior * ior), 1.0e-6));
    }
    r0 = min(r0, 1.0);
    r = min(r, 1.0);
    let t0 = clamp(transmittance, 0.0, 1.0);
    var inner0 = t0;
    if (r0 > 1.0e-6 && t0 > 0.0) {
        let a = r0 * r0 * t0;
        let b = (1.0 - r0) * (1.0 - r0);
        inner0 = clamp((-b + sqrt(b * b + 4.0 * a * t0)) / (2.0 * a), 0.0, 1.0);
    }
    var inner = 0.0;
    if (inner0 > 0.0) { inner = pow(inner0, 1.0 / cos_t); }
    let denom = max(1.0 - r * r * inner * inner, 1.0e-6);
    let t = (1.0 - r) * (1.0 - r) * inner / denom;
    let rho = r + r * (1.0 - r) * (1.0 - r) * inner * inner / denom;
    return vec2<f32>(clamp(rho, 0.0, 1.0), clamp(t, 0.0, 1.0));
}

fn interact_material(
    ray_dir: vec3<f32>,
    hit: HitRecord,
    mat: GpuMaterial,
) -> Interaction {
    var result: Interaction;
    result.attenuation = 1.0;

    switch (mat.mtype) {
        case 0u: { // MAT_ABSORBER
            result.itype = INTERACTION_ABSORBED;
            return result;
        }
        case 1u: { // MAT_DIFFUSE_REFL
            if (random_f32() > mat.reflectance) {
                result.itype = INTERACTION_ABSORBED;
                return result;
            }
            let new_dir = random_cosine_hemisphere(hit.normal);
            result.itype = INTERACTION_REFLECTED;
            result.new_origin = hit.point + new_dir * EPSILON;
            result.new_dir = new_dir;
            return result;
        }
        case 2u: { // MAT_SPECULAR_REFL
            if (random_f32() > mat.reflectance) {
                result.itype = INTERACTION_ABSORBED;
                return result;
            }
            let new_dir = reflect_dir(ray_dir, hit.normal);
            result.itype = INTERACTION_REFLECTED;
            result.new_origin = hit.point + new_dir * EPSILON;
            result.new_dir = normalize(new_dir);
            return result;
        }
        case 4u: { // MAT_CLEAR_TRANS: a thin plane-parallel pane (every primitive is a sheet)
            let cos_i = clamp(-dot(ray_dir, hit.normal), 0.0, 1.0);
            let rt = clear_pane_rt(cos_i, mat.ior, mat.transmittance, mat.min_reflectance);
            if (random_f32() < rt.x) {
                let refl = reflect_dir(ray_dir, hit.normal);
                result.itype = INTERACTION_REFLECTED;
                result.new_origin = hit.point + refl * EPSILON;
                result.new_dir = normalize(refl);
                return result;
            }
            if (rt.y <= 0.0) {
                result.itype = INTERACTION_ABSORBED;
                return result;
            }
            // straight on: a pane shifts light sideways, it does not turn it
            result.itype = INTERACTION_TRANSMITTED;
            result.new_origin = hit.point + ray_dir * EPSILON;
            result.new_dir = ray_dir;
            result.attenuation = min(rt.y / max(1.0 - rt.x, 1.0e-6), 1.0);
            return result;
        }
        case 5u: { // MAT_DIFFUSE_TRANS: thin diffusing sheet from datasheet values
            // (interact_diffuse_transmitter of eulumdat-goniosim)
            let cos_i = clamp(-dot(ray_dir, hit.normal), 0.0, 1.0);
            let gloss = min(max(fresnel_schlick(cos_i, 1.0 / max(mat.ior, 1.0)), mat.min_reflectance), 1.0);
            let tau = min(clamp(exp(-mat.absorption_coeff * mat.thickness), 0.0, 1.0), 1.0 - gloss);
            let diffusion = clamp(mat.scattering_coeff / 2000.0, 0.0, 1.0);
            let back = diffusion * max(1.0 - gloss - tau, 0.0);
            let u = random_f32();
            if (u < gloss) {
                let refl = reflect_dir(ray_dir, hit.normal);
                result.itype = INTERACTION_REFLECTED;
                result.new_origin = hit.point + refl * EPSILON;
                result.new_dir = normalize(refl);
                return result;
            }
            if (u < gloss + tau) {
                let forward = -hit.normal; // the far side's outward normal
                var out_dir = ray_dir;
                if (random_f32() < diffusion) {
                    out_dir = random_cosine_hemisphere(forward);
                } else {
                    for (var k = 0u; k < 8u; k++) {
                        let candidate = sample_henyey_greenstein(ray_dir, mat.asymmetry);
                        if (dot(candidate, forward) > 1.0e-3) {
                            out_dir = candidate;
                            break;
                        }
                    }
                }
                result.itype = INTERACTION_TRANSMITTED;
                result.new_origin = hit.point + forward * mat.thickness + out_dir * EPSILON;
                result.new_dir = normalize(out_dir);
                return result;
            }
            if (u < gloss + tau + back) {
                let back_dir = random_cosine_hemisphere(hit.normal);
                result.itype = INTERACTION_REFLECTED;
                result.new_origin = hit.point + back_dir * EPSILON;
                result.new_dir = back_dir;
                return result;
            }
            result.itype = INTERACTION_ABSORBED;
            return result;
        }
        default: {
            result.itype = INTERACTION_ABSORBED;
            return result;
        }
    }
}

// ============================================================================
// Detector
// ============================================================================

fn direction_to_bin(dir: vec3<f32>) -> vec2<u32> {
    let gamma = acos(clamp(-dir.z, -1.0, 1.0));
    let gamma_deg = degrees(gamma);
    var c = degrees(atan2(dir.y, dir.x));
    if (c < 0.0) { c += 360.0; }
    // bins centred on their angle in C as in gamma
    let ci = u32(c / config.detector_c_res + 0.5) % config.detector_c_bins;
    let gi = min(u32(gamma_deg / config.detector_g_res + 0.5), config.detector_g_bins - 1u);
    return vec2<u32>(ci, gi);
}

fn record_detector(dir: vec3<f32>, energy: f32, wavelength: f32) {
    let bin = direction_to_bin(dir);
    let idx = bin.x * config.detector_g_bins + bin.y;
    // Fixed-point: use 1000 (not 1M) to avoid u32 overflow at high photon counts.
    // Max per bin: 4,294,967 photons with energy=1.0 before overflow.
    let energy_fixed = u32(energy * 1000.0);
    atomicAdd(&detector_bins[idx], energy_fixed);

    if (config.spectral_mode == 1u) {
        // Four weighted channels per bin: X, Y, Z (for colour/CCT) and scotopic
        // (for S/P). Fixed-point ×1000, matching detector_bins.
        let w = lut_sample(wavelength);
        let base = idx * 4u;
        atomicAdd(&channel_bins[base + 0u], u32(energy * w.x * 1000.0));
        atomicAdd(&channel_bins[base + 1u], u32(energy * w.y * 1000.0));
        atomicAdd(&channel_bins[base + 2u], u32(energy * w.z * 1000.0));
        atomicAdd(&channel_bins[base + 3u], u32(energy * w.w * 1000.0));
    }
}

// ============================================================================
// Main kernel
// ============================================================================

@compute @workgroup_size(256)
fn trace_photons(@builtin(global_invocation_id) id: vec3<u32>) {
    let photon_idx = id.x;
    if (photon_idx >= config.num_photons) { return; }

    pcg_init(photon_idx, config.seed_offset);

    // Sample source direction and origin
    var dir: vec3<f32>;
    var origin = vec3<f32>(0.0, 0.0, 0.0);
    switch (config.source_type) {
        case 0u: { dir = random_sphere(); }
        case 1u: { dir = random_cosine_hemisphere_down(); }
        case 2u: { dir = sample_from_lvk_cdf(); }
        case 3u: {
            // Area source: random position on rectangle, cosine-weighted hemisphere emission
            let u = (random_f32() * 2.0 - 1.0) * config.area_half_width;
            let v_axis = cross(config.area_normal, config.area_u_axis);
            let v = (random_f32() * 2.0 - 1.0) * config.area_half_height;
            origin = config.area_center + u * config.area_u_axis + v * v_axis;
            // Cosine-weighted hemisphere around area_normal
            let onb = build_onb(config.area_normal);
            let u1 = random_f32();
            let u2 = random_f32();
            let r = sqrt(u1);
            let theta = 2.0 * PI * u2;
            let local = vec3<f32>(r * cos(theta), r * sin(theta), sqrt(max(1.0 - u1, 0.0)));
            dir = normalize(onb * local);
        }
        default: { dir = random_sphere(); }
    }
    var energy: f32 = 1.0;

    // Sample the photon wavelength once, at emission (monochromatic → 555 nm).
    var wavelength: f32 = 555.0;
    if (config.spectral_mode == 1u) {
        wavelength = sample_wavelength();
    }

    // Trace loop
    for (var bounce = 0u; bounce < config.max_bounces; bounce++) {
        let hit = intersect_scene(origin, dir);

        if (!hit.valid) {
            // Escaped the scene: back into the luminaire, or onto the detector
            if (config.absorb_returned == 1u && bounce > 0u && dir.z > 0.0) { return; }
            record_detector(dir, energy, wavelength);
            return;
        }

        let mat = materials[hit.material_id];
        let interaction = interact_material(dir, hit, mat);

        switch (interaction.itype) {
            case 0u: { // ABSORBED
                return;
            }
            case 1u: { // REFLECTED
                origin = interaction.new_origin;
                dir = interaction.new_dir;
                energy *= interaction.attenuation;
            }
            case 2u: { // TRANSMITTED
                origin = interaction.new_origin;
                dir = interaction.new_dir;
                energy *= interaction.attenuation;
            }
            default: { return; }
        }

        // Russian roulette
        if (energy < config.rr_threshold) {
            let survive = energy / config.rr_threshold;
            if (random_f32() > survive) { return; }
            energy = config.rr_threshold;
        }
    }
}
