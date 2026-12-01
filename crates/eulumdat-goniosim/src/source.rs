//! Photon emission source models.

use crate::ray::Ray;
use crate::spectrum::SourceSpectrum;
use eulumdat::Eulumdat;
use nalgebra::{Point3, Rotation3, Unit, Vector3};
use rand::Rng;
use std::f64::consts::PI;

/// Light source types for photon emission.
#[derive(Debug, Clone)]
pub enum Source {
    /// Uniform emission in all directions (4pi steradians).
    Isotropic { position: Point3<f64>, flux_lm: f64 },

    /// Cosine-weighted hemisphere (ideal diffuse emitter).
    Lambertian {
        position: Point3<f64>,
        normal: Unit<Vector3<f64>>,
        flux_lm: f64,
    },

    /// Directional LED with beam angle.
    Led {
        position: Point3<f64>,
        direction: Unit<Vector3<f64>>,
        half_angle_deg: f64,
        flux_lm: f64,
    },

    /// Line source (LED strip) — samples random point along segment.
    LineSource {
        start: Point3<f64>,
        end: Point3<f64>,
        normal: Unit<Vector3<f64>>,
        half_angle_deg: f64,
        flux_lm: f64,
    },

    /// Rectangular diffuse area emitter (Lambertian).
    /// Emits cosine-weighted into the hemisphere defined by `normal`.
    /// Position is sampled uniformly over the rectangle.
    AreaSource {
        center: Point3<f64>,
        normal: Unit<Vector3<f64>>,
        u_axis: Unit<Vector3<f64>>,
        half_width: f64,
        half_height: f64,
        flux_lm: f64,
    },

    /// Emit according to an existing LDT/IES distribution (for validation).
    FromLvk {
        position: Point3<f64>,
        orientation: Rotation3<f64>,
        eulumdat: Box<Eulumdat>,
        flux_lm: f64,
        /// Pre-computed CDF for efficient sampling (built automatically).
        cdf: LvkCdf,
    },

    /// The sun as a near-parallel beam: a very narrow cone around `direction`
    /// (the *arrival* direction, i.e. down-going), subtending the solar disc.
    /// Photons are emitted from random points on a horizontal square of
    /// half-extent `half_extent` centred at `position`, so the beam is parallel
    /// and covers a finite collector area (not a diverging point source).
    /// Used by the daylight module; `direction` already points where photons
    /// travel, so no negation is applied here.
    SunDisc {
        position: Point3<f64>,
        direction: Unit<Vector3<f64>>,
        angular_radius_rad: f64,
        half_extent: f64,
        flux_lm: f64,
    },

    /// Luminance-weighted sky hemisphere. Photons arrive from sampled sky
    /// directions (down-going). Built via
    /// [`crate::daylight::SkyDomeSource`].
    SkyDome(crate::daylight::SkyDomeSource),

    /// A measured or simulated ray set (IES TM-25 ray file): every photon
    /// replays one stored ray, chosen with probability proportional to its
    /// flux, so the near field (start points on the die, the lens, the
    /// package) is reproduced exactly instead of being collapsed to a point.
    RaySet(RaySetSource),
}

impl Source {
    /// Create a FromLvk source from an Eulumdat, pre-computing the sampling CDF.
    pub fn from_lvk(
        position: Point3<f64>,
        orientation: Rotation3<f64>,
        eulumdat: Eulumdat,
        flux_lm: f64,
    ) -> Self {
        let cdf = LvkCdf::build(&eulumdat);
        Source::FromLvk {
            position,
            orientation,
            eulumdat: Box::new(eulumdat),
            flux_lm,
            cdf,
        }
    }

    /// Total luminous flux of the source in lumens.
    pub fn flux_lm(&self) -> f64 {
        match self {
            Source::Isotropic { flux_lm, .. } => *flux_lm,
            Source::Lambertian { flux_lm, .. } => *flux_lm,
            Source::Led { flux_lm, .. } => *flux_lm,
            Source::LineSource { flux_lm, .. } => *flux_lm,
            Source::AreaSource { flux_lm, .. } => *flux_lm,
            Source::FromLvk { flux_lm, .. } => *flux_lm,
            Source::SunDisc { flux_lm, .. } => *flux_lm,
            Source::SkyDome(d) => d.flux_lm,
            Source::RaySet(r) => r.flux_lm,
        }
    }

    /// Sample a photon ray and, when the source itself carries colour (a
    /// coloured [`RaySetSource`]), its wavelength.
    pub fn sample_spectral<R: Rng>(&self, rng: &mut R) -> (Ray, Option<f64>) {
        match self {
            Source::RaySet(set) => set.sample_with_wavelength(rng),
            other => (other.sample(rng), None),
        }
    }

    /// True when the source gives its photons their wavelengths itself.
    pub fn is_coloured(&self) -> bool {
        matches!(self, Source::RaySet(set) if set.is_coloured())
    }

    /// Sample a photon ray from this source.
    pub fn sample<R: Rng>(&self, rng: &mut R) -> Ray {
        match self {
            Source::Isotropic { position, .. } => {
                let dir = random_sphere(rng);
                Ray::new(*position, dir)
            }

            Source::Lambertian {
                position, normal, ..
            } => {
                let dir = random_cosine_hemisphere(normal, rng);
                Ray::new(*position, dir)
            }

            Source::Led {
                position,
                direction,
                half_angle_deg,
                ..
            } => {
                let dir = random_cone(direction, *half_angle_deg, rng);
                Ray::new(*position, dir)
            }

            Source::LineSource {
                start,
                end,
                normal,
                half_angle_deg,
                ..
            } => {
                // Random point along line segment
                let t: f64 = rng.random();
                let origin = start + t * (end - start);
                let dir = random_cone(normal, *half_angle_deg, rng);
                Ray::new(origin, dir)
            }

            Source::AreaSource {
                center,
                normal,
                u_axis,
                half_width,
                half_height,
                ..
            } => {
                // Random position on rectangle
                let u: f64 = (rng.random::<f64>() * 2.0 - 1.0) * half_width;
                let v_axis = Unit::new_normalize(normal.cross(u_axis.as_ref()));
                let v: f64 = (rng.random::<f64>() * 2.0 - 1.0) * half_height;
                let origin = center + u * u_axis.as_ref() + v * v_axis.as_ref();
                let dir = random_cosine_hemisphere(normal, rng);
                Ray::new(origin, dir)
            }

            Source::FromLvk {
                position,
                orientation,
                cdf,
                ..
            } => {
                // Sample direction from pre-computed CDF (no rejection, no bias)
                let (c_angle, g_angle) = cdf.sample(rng);

                let g_rad = g_angle.to_radians();
                let c_rad = c_angle.to_radians();

                // In photometric coords: gamma=0 is nadir (-Z), C0 is +X
                let dir_local = Vector3::new(
                    g_rad.sin() * c_rad.cos(),
                    g_rad.sin() * c_rad.sin(),
                    -g_rad.cos(),
                );

                let dir_world = orientation * dir_local;
                Ray::new(*position, Unit::new_normalize(dir_world))
            }

            Source::SunDisc {
                position,
                direction,
                angular_radius_rad,
                half_extent,
                ..
            } => {
                // Emit from a random point on a horizontal square at the source
                // height, so the parallel beam covers the collector footprint.
                let ox = (rng.random::<f64>() * 2.0 - 1.0) * half_extent;
                let oy = (rng.random::<f64>() * 2.0 - 1.0) * half_extent;
                let origin = Point3::new(position.x + ox, position.y + oy, position.z);
                let dir = random_cone(direction, angular_radius_rad.to_degrees(), rng);
                Ray::new(origin, dir)
            }

            Source::SkyDome(dome) => dome.sample(rng),

            Source::RaySet(set) => set.sample(rng),
        }
    }
}

// ---------------------------------------------------------------------------
// Ray-set source (TM-25 style)
// ---------------------------------------------------------------------------

/// Stored rays for [`Source::RaySet`]: start points in scene units (metres
/// for the web goniometer, whatever the scene uses), unit directions, and a
/// cumulative flux table for importance sampling. Photons carry equal energy,
/// so a ray is drawn with probability ∝ its flux and the set's total flux is
/// `flux_lm`.
#[derive(Debug, Clone)]
pub struct RaySetSource {
    origins: Vec<Point3<f64>>,
    directions: Vec<Unit<Vector3<f64>>>,
    /// Cumulative flux, normalised to 1.0 at the end.
    cdf: Vec<f64>,
    /// For each stored ray, its position in the input of [`Self::new`]
    /// (rays with no flux are skipped), so per-ray colour given in input
    /// order ([`Self::with_colour`]) finds its ray.
    input_index: Vec<u32>,
    colour: RayColour,
    /// Total flux of the set, lumens (or the photometric stand-in for
    /// radiometric files).
    pub flux_lm: f64,
}

/// The colour of the rays of a [`RaySetSource`] (the spectral information
/// of a TM-25 ray file). Per-ray entries are in the order the rays were
/// given to [`RaySetSource::new`].
///
/// With colour, a ray's weight must be **radiant** (watts or a
/// proportional value): photons carry radiant energy, and the photopic
/// result is weighted at the detector. Convert lumens with
/// [`crate::spectrum::luminous_efficacy_at`] or
/// [`SourceSpectrum::luminous_efficacy`].
#[derive(Debug, Clone, Default)]
pub enum RayColour {
    /// No spectral information: photons are monochromatic (555 nm) unless
    /// the scene gives the source a spectrum.
    #[default]
    None,
    /// Every ray at this wavelength (nm).
    Single(f64),
    /// One spectrum for every ray.
    Shared(SourceSpectrum),
    /// A wavelength per ray (nm).
    PerRay(Vec<f32>),
    /// Several spectra, and for each ray the index of its spectrum.
    Tables {
        spectra: Vec<SourceSpectrum>,
        index: Vec<u32>,
    },
}

impl RaySetSource {
    /// Build from `(origin, direction, weight)` triples. Rays with a
    /// non-positive or non-finite weight or a zero-length direction are
    /// skipped. Returns `None` when nothing usable remains.
    pub fn new<I>(rays: I, flux_lm: f64) -> Option<Self>
    where
        I: IntoIterator<Item = (Point3<f64>, Vector3<f64>, f64)>,
    {
        let mut origins = Vec::new();
        let mut directions = Vec::new();
        let mut cdf = Vec::new();
        let mut input_index = Vec::new();
        let mut acc = 0.0;
        for (position, (o, d, w)) in rays.into_iter().enumerate() {
            if !w.is_finite() || w <= 0.0 {
                continue;
            }
            let Some(dir) = Unit::try_new(d, 1e-12) else {
                continue;
            };
            acc += w;
            origins.push(o);
            directions.push(dir);
            cdf.push(acc);
            input_index.push(position as u32);
        }
        if origins.is_empty() || acc <= 0.0 {
            return None;
        }
        for c in &mut cdf {
            *c /= acc;
        }
        if let Some(last) = cdf.last_mut() {
            *last = 1.0;
        }
        Some(Self {
            origins,
            directions,
            cdf,
            input_index,
            colour: RayColour::None,
            flux_lm,
        })
    }

    /// The same set with colour. Per-ray entries are indexed by the input
    /// position of [`Self::new`]; a ray without an entry (a short list, an
    /// index past the spectra) stays without colour and takes 555 nm.
    pub fn with_colour(mut self, colour: RayColour) -> Self {
        self.colour = colour;
        self
    }

    /// The colour of the rays.
    pub fn colour(&self) -> &RayColour {
        &self.colour
    }

    /// True when the rays carry spectral information.
    pub fn is_coloured(&self) -> bool {
        !matches!(self.colour, RayColour::None)
    }

    /// Number of stored rays.
    pub fn len(&self) -> usize {
        self.origins.len()
    }

    /// True when no rays are stored (cannot happen for a value from [`Self::new`]).
    pub fn is_empty(&self) -> bool {
        self.origins.is_empty()
    }

    /// Axis-aligned bounds of the start points.
    pub fn bounds(&self) -> (Point3<f64>, Point3<f64>) {
        let mut lo = Point3::new(f64::MAX, f64::MAX, f64::MAX);
        let mut hi = Point3::new(f64::MIN, f64::MIN, f64::MIN);
        for o in &self.origins {
            for i in 0..3 {
                lo[i] = lo[i].min(o[i]);
                hi[i] = hi[i].max(o[i]);
            }
        }
        (lo, hi)
    }

    /// Draw one stored ray, flux weighted.
    pub fn sample<R: Rng>(&self, rng: &mut R) -> Ray {
        let i = self.sample_index(rng);
        Ray::new(self.origins[i], self.directions[i])
    }

    /// Draw one stored ray and its wavelength (`None` without colour).
    pub fn sample_with_wavelength<R: Rng>(&self, rng: &mut R) -> (Ray, Option<f64>) {
        let i = self.sample_index(rng);
        let input = self.input_index[i] as usize;
        let wavelength = match &self.colour {
            RayColour::None => None,
            RayColour::Single(wl) => Some(*wl),
            RayColour::Shared(spectrum) => Some(spectrum.sample_wavelength(rng.random())),
            RayColour::PerRay(wl) => wl.get(input).map(|w| *w as f64),
            RayColour::Tables { spectra, index } => index
                .get(input)
                .and_then(|k| spectra.get(*k as usize))
                .map(|spectrum| spectrum.sample_wavelength(rng.random())),
        };
        (Ray::new(self.origins[i], self.directions[i]), wavelength)
    }

    fn sample_index<R: Rng>(&self, rng: &mut R) -> usize {
        let u: f64 = rng.random();
        match self.cdf.binary_search_by(|c| c.partial_cmp(&u).unwrap()) {
            Ok(i) => i,
            Err(i) => i.min(self.cdf.len() - 1),
        }
    }
}

// ---------------------------------------------------------------------------
// Random direction helpers
// ---------------------------------------------------------------------------

/// Uniform random direction on the unit sphere.
fn random_sphere<R: Rng>(rng: &mut R) -> Unit<Vector3<f64>> {
    let z: f64 = 2.0 * rng.random::<f64>() - 1.0;
    let r = (1.0 - z * z).max(0.0).sqrt();
    let phi = 2.0 * PI * rng.random::<f64>();
    Unit::new_normalize(Vector3::new(r * phi.cos(), r * phi.sin(), z))
}

/// Cosine-weighted random direction in hemisphere around normal.
fn random_cosine_hemisphere<R: Rng>(
    normal: &Unit<Vector3<f64>>,
    rng: &mut R,
) -> Unit<Vector3<f64>> {
    let u1: f64 = rng.random();
    let u2: f64 = rng.random();
    let r = u1.sqrt();
    let theta = 2.0 * PI * u2;
    let x = r * theta.cos();
    let y = r * theta.sin();
    let z = (1.0 - u1).sqrt();

    let (tangent, bitangent) = build_onb(normal);
    let dir = x * tangent.as_ref() + y * bitangent.as_ref() + z * normal.as_ref();
    Unit::new_normalize(dir)
}

/// Random direction within a cone around a given axis.
fn random_cone<R: Rng>(
    axis: &Unit<Vector3<f64>>,
    half_angle_deg: f64,
    rng: &mut R,
) -> Unit<Vector3<f64>> {
    let cos_max = (half_angle_deg.to_radians()).cos();
    let u: f64 = rng.random();
    let cos_theta = 1.0 - u * (1.0 - cos_max);
    let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
    let phi = 2.0 * PI * rng.random::<f64>();

    let (tangent, bitangent) = build_onb(axis);
    let dir = sin_theta * phi.cos() * tangent.as_ref()
        + sin_theta * phi.sin() * bitangent.as_ref()
        + cos_theta * axis.as_ref();
    Unit::new_normalize(dir)
}

/// Build an orthonormal basis from a single vector.
fn build_onb(n: &Unit<Vector3<f64>>) -> (Unit<Vector3<f64>>, Unit<Vector3<f64>>) {
    let a = if n.x.abs() > 0.9 {
        Vector3::y_axis()
    } else {
        Vector3::x_axis()
    };
    let t = Unit::new_normalize(n.cross(a.as_ref()));
    let b = Unit::new_normalize(n.cross(t.as_ref()));
    (t, b)
}

// ---------------------------------------------------------------------------
// LVK importance sampling via pre-computed CDF
// ---------------------------------------------------------------------------

/// Pre-computed sampling table for a photometric distribution.
///
/// The sphere is cut into cells: `g_steps` rings in γ (about 1° each, from
/// 0 to `g_max`) times `c_steps` sectors in C (5° each, sector `i` centred
/// on `i × 5°`). A cell's weight is the flux the distribution sends into
/// it: its intensity at the cell centre times the cell's solid angle. A
/// sample picks a cell by these weights and then a direction inside the
/// cell, uniform in solid angle, so the photons cover every direction and
/// not only the table's lattice points.
#[derive(Debug, Clone)]
pub struct LvkCdf {
    /// Number of γ rings.
    pub g_steps: usize,
    /// Number of C sectors.
    pub c_steps: usize,
    /// Largest γ of the distribution (degrees).
    pub g_max: f64,
    /// Marginal CDF over the γ rings: P(ring <= i).
    pub marginal_g: Vec<f64>,
    /// Conditional CDF over the C sectors of each ring.
    pub conditional_c: Vec<Vec<f64>>,
}

impl LvkCdf {
    /// Build the table from an Eulumdat. Used by `Source::from_lvk` and the
    /// GPU tracer (which samples the same cells the same way).
    #[allow(clippy::needless_range_loop)]
    pub fn build(ldt: &Eulumdat) -> Self {
        let g_max = ldt
            .g_angles
            .last()
            .copied()
            .unwrap_or(180.0)
            .clamp(1.0, 180.0);
        let g_steps = (g_max.ceil() as usize).max(1); // rings of about 1°
        let c_steps = 72usize; // sectors of 5°
        let dg = g_max / g_steps as f64;
        let dc = 360.0 / c_steps as f64;

        // flux into each cell: I(centre) × Δ(cos γ); Δc is the same for all
        let mut weight = vec![vec![0.0f64; c_steps]; g_steps];
        for gi in 0..g_steps {
            let (lo, hi) = (gi as f64 * dg, (gi + 1) as f64 * dg);
            let d_cos = lo.to_radians().cos() - hi.to_radians().cos();
            let mid = 0.5 * (lo + hi);
            for ci in 0..c_steps {
                weight[gi][ci] = ldt.sample(ci as f64 * dc, mid).max(0.0) * d_cos;
            }
        }

        let mut marginal_g = vec![0.0; g_steps];
        let mut cum = 0.0;
        for gi in 0..g_steps {
            cum += weight[gi].iter().sum::<f64>();
            marginal_g[gi] = cum;
        }
        if cum > 0.0 {
            for v in &mut marginal_g {
                *v /= cum;
            }
        }

        let mut conditional_c = vec![vec![0.0; c_steps]; g_steps];
        for gi in 0..g_steps {
            let row_sum: f64 = weight[gi].iter().sum();
            let mut ccum = 0.0;
            for ci in 0..c_steps {
                ccum += weight[gi][ci];
                conditional_c[gi][ci] = if row_sum > 0.0 {
                    ccum / row_sum
                } else {
                    (ci + 1) as f64 / c_steps as f64
                };
            }
        }

        Self {
            g_steps,
            c_steps,
            g_max,
            marginal_g,
            conditional_c,
        }
    }

    /// A direction (C, γ in degrees) drawn from the distribution.
    fn sample<R: Rng>(&self, rng: &mut R) -> (f64, f64) {
        let first_at_least =
            |cdf: &[f64], u: f64| cdf.partition_point(|v| *v < u).min(cdf.len() - 1);
        let gi = first_at_least(&self.marginal_g, rng.random());
        let ci = first_at_least(&self.conditional_c[gi], rng.random());

        // inside the ring: uniform in solid angle = uniform in cos γ
        let dg = self.g_max / self.g_steps as f64;
        let (cos_lo, cos_hi) = (
            (gi as f64 * dg).to_radians().cos(),
            ((gi + 1) as f64 * dg).to_radians().cos(),
        );
        let cos_g: f64 = cos_lo + (cos_hi - cos_lo) * rng.random::<f64>();
        let g = cos_g.clamp(-1.0, 1.0).acos().to_degrees();

        // inside the sector, which is centred on its angle
        let dc = 360.0 / self.c_steps as f64;
        let c = ((ci as f64 - 0.5 + rng.random::<f64>()) * dc).rem_euclid(360.0);
        (c, g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_xoshiro::Xoshiro256PlusPlus;

    #[test]
    fn isotropic_samples_all_directions() {
        let source = Source::Isotropic {
            position: Point3::origin(),
            flux_lm: 1000.0,
        };
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(42);
        let mut sum = Vector3::zeros();
        let n = 10000;
        for _ in 0..n {
            let ray = source.sample(&mut rng);
            sum += ray.direction.as_ref();
        }
        // Mean direction should be near zero for isotropic
        let mean = sum / n as f64;
        assert!(mean.norm() < 0.05, "Mean direction should be near zero");
    }

    #[test]
    fn lambertian_samples_hemisphere() {
        let source = Source::Lambertian {
            position: Point3::origin(),
            normal: Vector3::z_axis(),
            flux_lm: 1000.0,
        };
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(42);
        for _ in 0..1000 {
            let ray = source.sample(&mut rng);
            assert!(
                ray.direction.z >= -1e-6,
                "Lambertian should only emit into positive hemisphere"
            );
        }
    }

    #[test]
    fn led_samples_within_cone() {
        let source = Source::Led {
            position: Point3::origin(),
            direction: Vector3::z_axis(),
            half_angle_deg: 30.0,
            flux_lm: 1000.0,
        };
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(42);
        let cos_limit = 30.0f64.to_radians().cos();
        for _ in 0..1000 {
            let ray = source.sample(&mut rng);
            let cos_angle = ray.direction.dot(Vector3::z_axis().as_ref());
            assert!(
                cos_angle >= cos_limit - 1e-6,
                "LED should sample within cone"
            );
        }
    }

    #[test]
    fn ray_set_samples_proportional_to_flux() {
        use rand::SeedableRng;
        let rays = vec![
            (Point3::origin(), Vector3::new(0.0, 0.0, -1.0), 3.0),
            (Point3::new(1.0, 0.0, 0.0), Vector3::new(1.0, 0.0, 0.0), 1.0),
            (Point3::new(2.0, 0.0, 0.0), Vector3::zeros(), 5.0), // skipped: no direction
            (Point3::new(3.0, 0.0, 0.0), Vector3::new(0.0, 1.0, 0.0), 0.0), // skipped: no flux
        ];
        let set = RaySetSource::new(rays, 42.0).unwrap();
        assert_eq!(set.len(), 2);
        assert_eq!(set.flux_lm, 42.0);
        let src = Source::RaySet(set);
        assert_eq!(src.flux_lm(), 42.0);
        let mut rng = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(1);
        let n = 20_000;
        let down = (0..n)
            .filter(|_| src.sample(&mut rng).direction.z < -0.5)
            .count();
        let frac = down as f64 / n as f64;
        assert!((frac - 0.75).abs() < 0.02, "down fraction {frac}");
        assert!(RaySetSource::new(Vec::new(), 1.0).is_none());
    }
}
