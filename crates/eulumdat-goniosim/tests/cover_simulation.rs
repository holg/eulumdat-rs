//! The virtual goniophotometer end to end (`simulate_cover`): a luminaire
//! traced without a cover must come back as itself, and a cover must take
//! away what its datasheet says, no more and no less.
//!
//! Regression for the 2026-11 report: the bare trace lost 33 % to 97 % of
//! the flux (output per 1000 lamp lumens used as lumens), a clear cover
//! tripled the peak (light refracted into the pane and never out again),
//! an opal cover sent half the light upwards.

use eulumdat::{Eulumdat, PhotometricCalculations as Calc, Symmetry};
use eulumdat_goniosim::{catalog, material::clear_pane_rt, simulate_cover, Cover};

fn template(name: &str) -> Eulumdat {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../eulumdat-wasm/templates")
        .join(name);
    Eulumdat::from_file(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn flux(ldt: &Eulumdat) -> f64 {
    Calc::calculated_luminous_flux(ldt)
}

/// Largest relative difference of the two C0 curves where the original is
/// above a fifth of its peak (the flanks of a 5° bin average, not a point).
fn c0_deviation(a: &Eulumdat, b: &Eulumdat) -> f64 {
    let peak = a.max_intensity();
    let g_max = a.g_angles.last().copied().unwrap_or(180.0);
    (0..=36)
        .map(|i| i as f64 * 5.0)
        .filter(|g| *g <= g_max)
        .filter_map(|g| {
            let orig = a.sample(0.0, g);
            (orig > 0.2 * peak).then(|| (b.sample(0.0, g) / orig - 1.0).abs())
        })
        .fold(0.0, f64::max)
}

fn assert_round_trip(name: &str, symmetry: Symmetry) {
    let ldt = template(name);
    assert_eq!(
        ldt.symmetry, symmetry,
        "{name} is the template for this symmetry"
    );
    let sim = simulate_cover(&ldt, None, 4_000_000, 42);

    assert!(
        (sim.transmitted - 1.0).abs() < 1e-9,
        "{name}: nothing is in the way"
    );
    let f = flux(&sim.ldt) / flux(&ldt);
    assert!((f - 1.0).abs() < 0.02, "{name}: flux ratio {f:.4}");
    let p = sim.ldt.max_intensity() / ldt.max_intensity();
    assert!((p - 1.0).abs() < 0.04, "{name}: peak ratio {p:.4}");
    let (b0, b1) = (
        Calc::beam_angle(&ldt).expect("beam angle of the original"),
        Calc::beam_angle(&sim.ldt).expect("beam angle of the simulated"),
    );
    assert!(
        (b1 / b0 - 1.0).abs() < 0.04,
        "{name}: beam angle {b0:.1}° -> {b1:.1}°"
    );
    let d = c0_deviation(&ldt, &sim.ldt);
    assert!(d < 0.06, "{name}: C0 curve off by up to {:.1} %", d * 100.0);
    assert!(
        (sim.ldt.light_output_ratio - ldt.light_output_ratio).abs() < 1e-6,
        "{name}: LOR unchanged"
    );
}

#[test]
fn bare_round_trip_rotationally_symmetric() {
    assert_round_trip("wiki-spotlight.ldt", Symmetry::VerticalAxis);
    assert_round_trip("wiki-batwing.ldt", Symmetry::VerticalAxis);
}

#[test]
fn bare_round_trip_quarter_symmetric() {
    assert_round_trip("fluorescent_luminaire.ldt", Symmetry::BothPlanes);
}

#[test]
fn bare_round_trip_c0_c180_symmetric() {
    assert_round_trip("projector.ldt", Symmetry::PlaneC0C180);
}

#[test]
fn bare_round_trip_c90_c270_symmetric_with_unequal_steps() {
    // 52 C-planes and 25 γ angles at unequal steps, peak off the nadir
    assert_round_trip("road_luminaire.ldt", Symmetry::PlaneC90C270);
}

/// The road luminaire is symmetric about C90–C270, so C0 and C180 carry
/// the same light: the traced curve must not come out lopsided.
#[test]
fn a_symmetric_source_stays_symmetric() {
    let ldt = template("road_luminaire.ldt");
    let sim = simulate_cover(&ldt, None, 2_000_000, 7).ldt;
    for g in (0..=90).step_by(5) {
        let (a, b) = (sim.sample(0.0, g as f64), sim.sample(180.0, g as f64));
        assert!((a - b).abs() <= 1e-9 * a.max(1.0), "gamma {g}: {a} vs {b}");
    }
}

/// 3 mm clear PMMA, 92 % transmittance: a narrow beam meets it almost
/// square on and loses about 8 %, all of it reflected back; the curve
/// keeps its shape and nothing goes upwards.
#[test]
fn clear_cover_takes_its_transmittance() {
    let ldt = template("wiki-spotlight.ldt");
    let cover = Cover::new(catalog::clear_pmma_3mm(), 0.04);
    let sim = simulate_cover(&ldt, Some(&cover), 4_000_000, 42);

    assert!(
        (0.905..=0.925).contains(&sim.transmitted),
        "transmitted {:.4}",
        sim.transmitted
    );
    assert!(
        (0.07..=0.09).contains(&sim.returned),
        "returned {:.4}",
        sim.returned
    );
    assert!(sim.absorbed < 0.01, "absorbed {:.4}", sim.absorbed);

    let f = flux(&sim.ldt) / flux(&ldt);
    assert!((f - sim.transmitted).abs() < 0.015, "flux ratio {f:.4}");
    let p = sim.ldt.max_intensity() / ldt.max_intensity();
    assert!(
        (0.88..=0.95).contains(&p),
        "peak ratio {p:.4}: a flat pane cannot raise the peak"
    );
    let (b0, b1) = (
        Calc::beam_angle(&ldt).unwrap(),
        Calc::beam_angle(&sim.ldt).unwrap(),
    );
    assert!((b1 - b0).abs() < 1.5, "beam angle {b0:.1}° -> {b1:.1}°");
    assert!(sim.ldt.downward_flux_fraction > 99.9, "no upward light");
    assert!(
        (sim.ldt.light_output_ratio / ldt.light_output_ratio - sim.transmitted).abs() < 1e-6,
        "LOR falls by the transmittance"
    );
}

/// A wide distribution loses more in a clear cover than a narrow one: the
/// pane reflects more at steep angles.
#[test]
fn clear_cover_loses_more_at_steep_angles() {
    let cover = Cover::new(catalog::clear_pmma_3mm(), 0.04);
    let narrow = simulate_cover(&template("wiki-spotlight.ldt"), Some(&cover), 1_000_000, 1);
    let wide = simulate_cover(&template("wiki-batwing.ldt"), Some(&cover), 1_000_000, 1);
    assert!(wide.transmitted < narrow.transmitted - 0.03);
    assert!(wide.transmitted > 0.80, "{:.3}", wide.transmitted);
}

/// Opal PMMA, 50 % transmittance: half the light comes through, spread
/// wide; nearly all the rest goes back into the luminaire, none upwards.
#[test]
fn opal_cover_halves_and_widens() {
    let ldt = template("wiki-spotlight.ldt");
    let cover = Cover::new(catalog::opal_pmma_3mm(), 0.04);
    let sim = simulate_cover(&ldt, Some(&cover), 2_000_000, 42);
    assert!(
        (sim.transmitted - 0.50).abs() < 0.01,
        "{:.4}",
        sim.transmitted
    );
    assert!(sim.returned > 0.44 && sim.absorbed < 0.05);
    assert!(sim.ldt.downward_flux_fraction > 99.0);
    let (b0, b1) = (
        Calc::beam_angle(&ldt).unwrap(),
        Calc::beam_angle(&sim.ldt).unwrap(),
    );
    assert!(
        b1 > 1.8 * b0 && b1 < 125.0,
        "beam angle {b0:.1}° -> {b1:.1}°"
    );
    assert!(sim.ldt.max_intensity() < 0.2 * ldt.max_intensity());
}

#[test]
fn clear_pane_matches_the_datasheet_at_normal_incidence() {
    // PMMA: 4 % per face, 92 % in total
    let (r, t) = clear_pane_rt(1.0, 1.49, 0.92, 0.04);
    assert!((t - 0.92).abs() < 1e-6, "{t}");
    assert!((r - 0.077).abs() < 0.003, "{r}");
    // oblique light: more reflected, less through, energy conserved
    let (r60, t60) = clear_pane_rt(60f64.to_radians().cos(), 1.49, 0.92, 0.04);
    assert!(r60 > r && t60 < t && r60 + t60 <= 1.0 + 1e-12);
    let (r85, t85) = clear_pane_rt(85f64.to_radians().cos(), 1.49, 0.92, 0.04);
    assert!(r85 > 0.5 && t85 < 0.5);
    // an index of 1 with no reflectance is a plain filter at every angle
    for cos in [1.0, 0.5, 0.1] {
        let (r1, t1) = clear_pane_rt(cos, 1.0, 0.7, 0.0);
        assert!(r1 < 1e-12 && (t1 - 0.7).abs() < 1e-9, "{cos}: {r1} {t1}");
    }
}

/// A trace built up batch by batch on every core (what a host showing the
/// result grow does) is the same luminaire as the one-call trace.
#[test]
fn batches_on_every_core_build_the_same_luminaire() {
    use eulumdat_goniosim::{detector_steps, simulation_result, Simulation, TraceRun};
    let ldt = template("fluorescent_luminaire.ldt");
    let sim = Simulation::new(&ldt);
    let scene = sim.scene();
    let config = sim.config(2_000_000, 7);
    let mut run = TraceRun::new(&scene, &config);
    for _ in 0..8 {
        run.run_all_cores(&scene, &config, 250_000);
    }
    // (a batch too small to share out is traced as it is)
    run.run_all_cores(&scene, &config, 100);
    assert_eq!(run.stats.photons_traced, 2_000_100);
    let (c, g) = detector_steps(&ldt);
    let traced = simulation_result(&ldt, run.snapshot(), c, g);
    assert!((traced.transmitted - 1.0).abs() < 1e-9);
    let f = flux(&traced.ldt) / flux(&ldt);
    assert!((f - 1.0).abs() < 0.02, "flux ratio {f:.4}");
    let d = c0_deviation(&ldt, &traced.ldt);
    assert!(d < 0.06, "C0 curve off by up to {:.1} %", d * 100.0);
}
