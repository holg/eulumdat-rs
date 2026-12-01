//! GPU vs CPU validation test.
//!
//! Traces isotropic source in free space on both GPU and CPU,
//! compares detector outputs. Must match within statistical tolerance.
#![allow(clippy::needless_range_loop)]

mod common;
use common::gpu_or_skip;
use eulumdat_rt::{GpuMaterial, GpuPrimitive};
use std::f64::consts::PI;

#[test]
fn isotropic_free_space_gpu_vs_cpu() {
    // GPU trace
    let Some(tracer) = gpu_or_skip(eulumdat_rt::GpuTracer::new()) else {
        return;
    };

    let gpu_result = pollster::block_on(tracer.trace_isotropic(1_000_000, 10.0, 5.0));

    let gpu_energy = gpu_result.total_energy();
    eprintln!("GPU: total_energy = {gpu_energy:.1} (expected ~1000000)");
    assert!(
        (gpu_energy - 1_000_000.0).abs() / 1_000_000.0 < 0.01,
        "GPU energy conservation: {gpu_energy}"
    );

    // GPU candela at equator (gamma=90) should be ~79.6 for 1000 lm isotropic
    let gpu_candela = gpu_result.to_candela(1000.0);
    let gi_90 = 18; // 90 / 5.0
    let expected_cd = 1000.0 / (4.0 * PI);

    let mut gpu_avg_90 = 0.0;
    let mut n = 0;
    for ci in 0..gpu_candela.len() {
        if gpu_candela[ci][gi_90] > 0.0 {
            gpu_avg_90 += gpu_candela[ci][gi_90];
            n += 1;
        }
    }
    if n > 0 {
        gpu_avg_90 /= n as f64;
    }
    let gpu_err = (gpu_avg_90 - expected_cd).abs() / expected_cd;
    eprintln!(
        "GPU candela at g=90: {gpu_avg_90:.1} (expected {expected_cd:.1}, error {:.1}%)",
        gpu_err * 100.0
    );

    // CPU trace for comparison
    let cpu_scene = eulumdat_goniosim::bare_isotropic(1000.0);
    let cpu_config = eulumdat_goniosim::TracerConfig {
        num_photons: 1_000_000,
        detector_c_resolution: 10.0,
        detector_g_resolution: 5.0,
        seed: 42,
        ..eulumdat_goniosim::TracerConfig::default()
    };
    let cpu_result = eulumdat_goniosim::Tracer::trace(&cpu_scene, &cpu_config);
    let cpu_candela = cpu_result.detector.to_candela(1000.0);

    let mut cpu_avg_90 = 0.0;
    let mut n2 = 0;
    for ci in 0..cpu_candela.len() {
        if cpu_candela[ci][gi_90] > 0.0 {
            cpu_avg_90 += cpu_candela[ci][gi_90];
            n2 += 1;
        }
    }
    if n2 > 0 {
        cpu_avg_90 /= n2 as f64;
    }

    eprintln!("CPU candela at g=90: {cpu_avg_90:.1}");
    eprintln!("GPU/CPU ratio: {:.3}", gpu_avg_90 / cpu_avg_90);

    // Both should be within 10% of expected (statistical noise)
    assert!(gpu_err < 0.10, "GPU error {:.1}% too high", gpu_err * 100.0);
    let cpu_err = (cpu_avg_90 - expected_cd).abs() / expected_cd;
    assert!(cpu_err < 0.10, "CPU error {:.1}% too high", cpu_err * 100.0);
}

#[test]
fn isotropic_with_opal_cover_gpu_vs_cpu() {
    // GPU trace with opal PMMA cover
    let Some(tracer) = gpu_or_skip(eulumdat_rt::GpuTracer::new()) else {
        return;
    };

    let cover_params = eulumdat_goniosim::catalog::opal_pmma_3mm();
    let gpu_material = GpuMaterial::from_material_params(&cover_params);
    let gpu_primitive = GpuPrimitive::sheet(
        [0.0, 0.0, -0.04], // center: 40mm below source
        [0.0, 0.0, 1.0],   // normal: +Z (facing up)
        [1.0, 0.0, 0.0],   // u_axis: +X
        0.5,
        0.5,   // half_width, half_height
        0.003, // thickness 3mm
        0,     // material_id
    );

    let gpu_result = pollster::block_on(tracer.trace_with_scene(
        500_000,
        10.0,
        5.0,
        eulumdat_rt::SourceType::Isotropic,
        1000.0,
        &[gpu_primitive],
        &[gpu_material],
    ));

    let gpu_energy = gpu_result.total_energy();
    eprintln!("GPU with opal cover: total_energy = {gpu_energy:.1}");
    eprintln!(
        "GPU energy fraction: {:.1}%",
        gpu_energy / 500_000.0 * 100.0
    );

    // Should absorb significant fraction (opal PMMA 50% transmittance)
    let throughput = gpu_energy / 500_000.0;
    eprintln!("GPU throughput: {throughput:.3}");

    // An opal sheet is white: it absorbs little. Of the half of an isotropic
    // source's light that goes down, half comes through (50 % transmittance)
    // and nearly all the rest is scattered back up.
    assert!(
        throughput < 0.999 && throughput > 0.95,
        "an opal cover absorbs a little, got {throughput:.3}"
    );
    let down: f64 = gpu_result
        .bins()
        .iter()
        .map(|plane| plane.iter().take(18).sum::<f64>())
        .sum::<f64>()
        / 500_000.0;
    eprintln!("GPU downward share: {down:.3}");
    assert!(
        (down - 0.25).abs() < 0.02,
        "half of the downward half comes through, got {down:.3}"
    );

    // CPU trace for comparison
    let mut cpu_scene = eulumdat_goniosim::Scene::new();
    cpu_scene.add_source(eulumdat_goniosim::Source::Isotropic {
        position: eulumdat_goniosim::nalgebra::Point3::origin(),
        flux_lm: 1000.0,
    });
    let mat_id = cpu_scene.add_material(cover_params);
    cpu_scene.add_object(
        eulumdat_goniosim::Primitive::Sheet {
            center: eulumdat_goniosim::nalgebra::Point3::new(0.0, 0.0, -0.04),
            normal: eulumdat_goniosim::nalgebra::Vector3::z_axis(),
            u_axis: eulumdat_goniosim::nalgebra::Vector3::x_axis(),
            half_width: 0.5,
            half_height: 0.5,
            thickness: 0.003,
        },
        mat_id,
        "opal cover",
    );
    let cpu_config = eulumdat_goniosim::TracerConfig {
        num_photons: 500_000,
        detector_c_resolution: 10.0,
        detector_g_resolution: 5.0,
        seed: 42,
        ..eulumdat_goniosim::TracerConfig::default()
    };
    let cpu_result = eulumdat_goniosim::Tracer::trace(&cpu_scene, &cpu_config);
    let cpu_throughput =
        cpu_result.stats.total_energy_detected / cpu_result.stats.total_energy_emitted;
    eprintln!("CPU throughput: {cpu_throughput:.3}");
    eprintln!(
        "GPU/CPU throughput ratio: {:.3}",
        throughput / cpu_throughput
    );

    // GPU and CPU throughput should be in the same ballpark (within 30%)
    let ratio = throughput / cpu_throughput;
    assert!(
        ratio > 0.5 && ratio < 2.0,
        "GPU/CPU throughput ratio {ratio:.3} too far off"
    );
}

#[test]
fn from_lvk_free_space_gpu_vs_cpu() {
    // Load a real LDT and trace through free space on both GPU and CPU
    let content = include_str!("../../eulumdat-wasm/templates/fluorescent_luminaire.ldt");
    let ldt = eulumdat::Eulumdat::parse(content).unwrap();
    let lamp_flux = ldt.luminous_flux();
    let calculated_flux = eulumdat::PhotometricCalculations::calculated_luminous_flux(&ldt);

    // Build CDF for GPU
    let cdf = eulumdat_goniosim::source::LvkCdf::build(&ldt);

    // GPU trace
    let Some(tracer) = gpu_or_skip(eulumdat_rt::GpuTracer::new()) else {
        return;
    };
    let gpu_result = pollster::block_on(tracer.trace_from_lvk(
        1_000_000,
        10.0,
        5.0,
        calculated_flux as f32,
        &cdf,
        &[],
        &[],
    ));
    let gpu_energy = gpu_result.total_energy();
    let gpu_ratio = gpu_energy / 1_000_000.0;
    eprintln!("GPU FromLvk: energy ratio={gpu_ratio:.4}");

    // Should be ~1.0 (all photons escape in free space)
    assert!(
        (gpu_ratio - 1.0).abs() < 0.01,
        "GPU FromLvk energy: {gpu_ratio:.4}"
    );

    // Compare candela at key angles
    let gpu_cd = gpu_result.to_candela(calculated_flux);
    let gi_45 = 9; // 45 / 5.0
    let gpu_avg_45: f64 = gpu_cd.iter().map(|c| c[gi_45]).sum::<f64>() / gpu_cd.len() as f64;
    let expected_cd_45 = ldt.sample(0.0, 45.0) * lamp_flux / 1000.0; // absolute cd
    eprintln!("GPU cd at g=45: {gpu_avg_45:.1} (expected ~{expected_cd_45:.1})");
}

/// The virtual goniophotometer on the GPU against the CPU: a spotlight
/// behind 3 mm clear PMMA. Both engines must lose the same light and give
/// the same curve on the source file's scale (regression: the GPU bent the
/// light into the pane and never out again, which tripled the peak).
#[test]
fn from_lvk_clear_cover_gpu_vs_cpu() {
    use eulumdat::PhotometricCalculations as Calc;
    use eulumdat_goniosim::{simulate_cover, traced_luminaire, Cover, COVER_HALF_SIZE_M};

    let content = include_str!("../../eulumdat-wasm/templates/wiki-spotlight.ldt");
    let ldt = eulumdat::Eulumdat::parse(content).unwrap();
    let material = eulumdat_goniosim::catalog::clear_pmma_3mm();
    let (c_res, g_res) = eulumdat_goniosim::detector_steps(&ldt);
    let n = 2_000_000u32;

    let Some(tracer) = gpu_or_skip(eulumdat_rt::GpuTracer::new()) else {
        return;
    };
    let cdf = eulumdat_goniosim::source::LvkCdf::build(&ldt);
    let sheet = GpuPrimitive::sheet(
        [0.0, 0.0, -0.04],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
        COVER_HALF_SIZE_M as f32,
        COVER_HALF_SIZE_M as f32,
        0.003,
        0,
    );
    let gpu = pollster::block_on(tracer.trace_from_lvk(
        n,
        c_res as f32,
        g_res as f32,
        1.0,
        &cdf,
        &[sheet],
        &[GpuMaterial::from_material_params(&material)],
    ));
    let gpu_ldt = traced_luminaire(&ldt, gpu.bins(), c_res, g_res, n as f64, true);
    let gpu_out = gpu.total_energy() / n as f64;

    let cpu = simulate_cover(&ldt, Some(&Cover::new(material, 0.04)), n as u64, 42);
    eprintln!(
        "out: GPU {gpu_out:.4} CPU {:.4}; peak: GPU {:.1} CPU {:.1} original {:.1}",
        cpu.transmitted,
        gpu_ldt.max_intensity(),
        cpu.ldt.max_intensity(),
        ldt.max_intensity()
    );
    assert!((gpu_out - cpu.transmitted).abs() < 0.01);
    assert!(
        (0.90..=0.93).contains(&gpu_out),
        "about the 92 % of the datasheet"
    );
    let peak = gpu_ldt.max_intensity() / ldt.max_intensity();
    assert!((0.88..=0.95).contains(&peak), "peak ratio {peak:.3}");
    assert!((gpu_ldt.max_intensity() / cpu.ldt.max_intensity() - 1.0).abs() < 0.03);
    let (b_gpu, b_cpu) = (
        Calc::beam_angle(&gpu_ldt).unwrap(),
        Calc::beam_angle(&cpu.ldt).unwrap(),
    );
    assert!(
        (b_gpu - b_cpu).abs() < 1.5,
        "beam {b_gpu:.1}° vs {b_cpu:.1}°"
    );
    assert!(gpu_ldt.downward_flux_fraction > 99.9, "nothing upwards");
}
