//! CLI for eulumdat-goniosim: trace photons, compare LDTs.
//!
//! Usage:
//!   goniosim trace input.ldt -o output.ldt [--cover opal_pmma_3mm] [--photons 1000000]
//!                  [--svg PREFIX [--dark]]      # original and simulated polar diagrams, one scale
//!   goniosim roundtrip input.ldt                  # trace through free space, compare
//!   goniosim compare a.ldt b.ldt                  # compare two files

use eulumdat::{Eulumdat, PhotometricComparison};
use eulumdat_goniosim::*;
use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    match args[1].as_str() {
        "trace" => cmd_trace(&args[2..]),
        "roundtrip" => cmd_roundtrip(&args[2..]),
        "compare" => cmd_compare(&args[2..]),
        "catalog" => cmd_catalog(),
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            print_usage();
            process::exit(1);
        }
    }
}

fn print_usage() {
    eprintln!("eulumdat-goniosim CLI — CIE 171:2006 validated Monte Carlo tracer\n");
    eprintln!("Usage:");
    eprintln!("  goniosim trace <input.ldt> [-o output.ldt] [--cover <preset>] [--distance <mm>] [--photons <n>] [--svg <prefix> [--dark]]");
    eprintln!("  goniosim roundtrip <input.ldt> [--photons <n>]");
    eprintln!("  goniosim compare <a.ldt> <b.ldt>");
    eprintln!("  goniosim catalog");
    eprintln!();
    eprintln!("Cover presets: clear_pmma_3mm, satin_pmma_3mm, opal_pmma_3mm, clear_glass_4mm, ...");
    eprintln!("Use 'goniosim catalog' to list all materials.");
}

fn load_ldt(path: &str) -> Eulumdat {
    let content = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Cannot read {path}: {e}");
        process::exit(1);
    });
    // Try LDT first, then IES
    Eulumdat::parse(&content)
        .or_else(|_| eulumdat::IesParser::parse(&content))
        .unwrap_or_else(|e| {
            eprintln!("Cannot parse {path}: {e}");
            process::exit(1);
        })
}

/// Lumens per 1000 lamp lumens that a file's table sends out, and that
/// amount in lumens for its own lamp.
fn output_of(ldt: &Eulumdat) -> (f64, f64) {
    let per_klm = eulumdat::PhotometricCalculations::calculated_luminous_flux(ldt);
    (per_klm, per_klm * ldt.luminous_flux() / 1000.0)
}

fn print_input(path: &str, ldt: &Eulumdat) {
    let (per_klm, lm) = output_of(ldt);
    let (c_res, g_res) = detector_steps(ldt);
    println!("Input:  {path}");
    println!("  Name: {}", ldt.luminaire_name);
    println!(
        "  Lamp flux: {:.0} lm, LOR: {:.1}%, table output: {:.1} lm per klm = {:.0} lm",
        ldt.luminous_flux(),
        ldt.light_output_ratio,
        per_klm,
        lm
    );
    println!("  Max I: {:.1} cd/klm", ldt.max_intensity());
    println!(
        "  Detector: C {c_res}° x gamma {g_res}° (file: {} x {} planes)",
        ldt.num_c_planes, ldt.num_g_planes
    );
}

fn print_balance(sim: &CoverSimulation, num_photons: u64) {
    println!(
        "  {} photons in {:.2} s: {:.1}% out, {:.1}% back into the luminaire, {:.1}% absorbed",
        num_photons,
        sim.stats.elapsed.as_secs_f64(),
        sim.transmitted * 100.0,
        sim.returned * 100.0,
        sim.absorbed * 100.0
    );
}

fn print_curve(ldt: &Eulumdat, sim: &Eulumdat) {
    println!("Comparison (C0 plane), cd/klm:");
    println!("  gamma | original | simulated | ratio");
    println!("  ------+----------+-----------+------");
    for g in (0..=180).step_by(5) {
        let orig = ldt.sample(0.0, g as f64);
        let sim = sim.sample(0.0, g as f64);
        if orig < 0.05 && sim < 0.05 {
            continue;
        }
        let ratio = if orig > 0.1 { sim / orig } else { 0.0 };
        println!("  {:5} | {:8.1} | {:9.1} | {:.3}", g, orig, sim, ratio);
    }
}

fn cmd_roundtrip(args: &[String]) {
    if args.is_empty() {
        eprintln!("Usage: goniosim roundtrip <input.ldt> [--photons <n>]");
        process::exit(1);
    }
    let input_path = &args[0];
    let num_photons = parse_flag_u64(args, "--photons", 2_000_000);
    let ldt = load_ldt(input_path);
    print_input(input_path, &ldt);
    println!();
    println!("Tracing through free space (no cover)...");
    let sim = simulate_cover(&ldt, None, num_photons, 42);
    print_balance(&sim, num_photons);
    println!();
    print_curve(&ldt, &sim.ldt);
    println!();
    let cmp = PhotometricComparison::from_eulumdat(&ldt, &sim.ldt, "Original", "Simulated");
    println!("Similarity: {:.1}%", cmp.similarity_score * 100.0);
    println!("{}", cmp.to_text());
}

fn read_text(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Cannot read {path}: {e}");
        process::exit(1);
    })
}

/// The traced spectrum, normalised to its peak, trimmed to where it has light.
fn traced_spectrum(sim: &CoverSimulation) -> Option<eulumdat::atla::SpectralDistribution> {
    let spd = sim.spectral.as_ref()?.detected_spd();
    let (wl, v) = (spd.wavelengths(), spd.values());
    let peak = v.iter().copied().fold(0.0_f64, f64::max);
    let first = v.iter().position(|x| *x > 0.0)?;
    let last = v.iter().rposition(|x| *x > 0.0)?;
    Some(eulumdat::atla::SpectralDistribution {
        wavelengths: wl[first..=last].to_vec(),
        values: v[first..=last].iter().map(|x| x / peak).collect(),
        units: eulumdat::atla::SpectralUnits::Relative,
        start_wavelength: Some(wl[first]),
        wavelength_interval: Some(SPECTRAL_STEP_NM),
    })
}

/// The traced luminaire as ATLA XML, with its traced spectrum when there is one.
fn atla_with_traced_spectrum(sim: &CoverSimulation) -> String {
    let mut doc = eulumdat::atla::LuminaireOpticalData::from_eulumdat(&sim.ldt);
    if let Some(s) = traced_spectrum(sim) {
        eulumdat::atla::spd_loader::attach_spd(&mut doc, &s, None);
    }
    eulumdat::atla::xml::write(&doc).unwrap_or_else(|e| {
        eprintln!("Cannot write ATLA: {e}");
        process::exit(1);
    })
}

/// `--spd`: the traced spectrum as a two-column file; `--weighting`: the
/// weighted dose of the whole luminaire and per 10° zone of γ, relative to
/// CIE illuminant A.
fn spectral_outputs(sim: &CoverSimulation, weighting_path: &str, spd_out: &str) {
    let Some(sd) = sim.spectral.as_ref() else {
        if !weighting_path.is_empty() || !spd_out.is_empty() {
            eprintln!("--weighting and --spd need a spectral trace (--spectrum or --cover-curve)");
            process::exit(1);
        }
        return;
    };
    if !spd_out.is_empty() {
        let mut out =
            String::from("# traced spectrum, relative (eulumdat-goniosim)\n# nm, relative\n");
        if let Some(s) = traced_spectrum(sim) {
            for (w, v) in s.wavelengths.iter().zip(&s.values) {
                out.push_str(&format!("{w}, {v:.6}\n"));
            }
        }
        fs::write(spd_out, out).unwrap_or_else(|e| {
            eprintln!("Cannot write {spd_out}: {e}");
            process::exit(1);
        });
        println!("Written: {spd_out}");
    }
    if weighting_path.is_empty() {
        return;
    }
    // a built-in curve by its id, else a curve file
    let curve = match eulumdat_spectrum::weighting::builtin_curve(weighting_path) {
        Some(c) if !std::path::Path::new(weighting_path).exists() => c,
        _ => eulumdat_spectrum::weighting::WeightingCurve::from_text(
            weighting_path,
            &read_text(weighting_path),
        )
        .unwrap_or_else(|errors| {
            for e in errors {
                eprintln!("{weighting_path}: {e}");
            }
            process::exit(1);
        }),
    };
    for key in ["source", "licence", "changes"] {
        if let Some(v) = curve.meta(key) {
            println!("  {key}: {v}");
        }
    }
    let dose = |spd: &eulumdat_spectrum::Spd| {
        eulumdat_spectrum::weighting::weighted_dose(spd, &curve).map(|d| d.ratio_to_a)
    };
    println!();
    println!("Weighted dose ({weighting_path}), relative to CIE illuminant A = 1:");
    match dose(&sd.detected_spd()) {
        Some(r) => println!("  whole luminaire  {r:.3}"),
        None => println!("  whole luminaire  –"),
    }
    // shares of the lumens: the dose is per lux
    let light: f64 = SpectralDetector::photopic(&sd.detected_bands()).max(1e-30);
    let mut g0 = 0.0;
    while g0 < 180.0 - 1e-9 {
        let bands = sd.bands_between(g0, g0 + 10.0 - 1e-6);
        let share = SpectralDetector::photopic(&bands) / light;
        if share > 0.002 {
            let r = dose(&SpectralDetector::to_spd(&bands))
                .map(|r| format!("{r:.3}"))
                .unwrap_or_else(|| "–".into());
            println!(
                "  γ {g0:>3.0}–{:>3.0}°  {r:>7}   {:>5.1} % of the light",
                g0 + 10.0,
                share * 100.0
            );
        }
        g0 += 10.0;
    }
}

fn cover_preset(name: &str) -> Option<MaterialParams> {
    Some(match name {
        "clear_pmma_3mm" => catalog::clear_pmma_3mm(),
        "satin_pmma_3mm" => catalog::satin_pmma_3mm(),
        "opal_pmma_3mm" => catalog::opal_pmma_3mm(),
        "opal_light_pmma_3mm" => catalog::opal_light_pmma_3mm(),
        "clear_glass_4mm" => catalog::clear_glass_4mm(),
        "satin_glass_4mm" => catalog::satin_glass_4mm(),
        "clear_polycarbonate_3mm" => catalog::clear_polycarbonate_3mm(),
        "opal_polycarbonate_3mm" => catalog::opal_polycarbonate_3mm(),
        "white_paint" => catalog::white_paint(),
        "anodized_aluminum" => catalog::anodized_aluminum(),
        "mirror_aluminum" => catalog::mirror_aluminum(),
        "matte_black" => catalog::matte_black(),
        _ => return None,
    })
}

fn cmd_trace(args: &[String]) {
    if args.is_empty() {
        eprintln!("Usage: goniosim trace <input.ldt> [-o output.ldt|.xml] [--cover <preset>] [--distance <mm>] [--photons <n>] [--spectrum lamp.spd] [--cover-curve tau.txt] [--weighting curve.txt|<built-in id>] [--spd traced.spd]");
        process::exit(1);
    }
    let input_path = &args[0];
    let spectrum_path = parse_flag_str(args, "--spectrum", "");
    let cover_curve_path = parse_flag_str(args, "--cover-curve", "");
    let weighting_path = parse_flag_str(args, "--weighting", "");
    let spd_out = parse_flag_str(args, "--spd", "");
    let output_path = parse_flag_str(args, "-o", "");
    let cover_name = parse_flag_str(args, "--cover", "");
    let distance_mm = parse_flag_f64(args, "--distance", 40.0);
    let num_photons = parse_flag_u64(args, "--photons", 1_000_000);

    let ldt = load_ldt(input_path);
    print_input(input_path, &ldt);

    let cover = if cover_name.is_empty() {
        println!("Cover: none (free space)");
        None
    } else {
        let Some(material) = cover_preset(&cover_name) else {
            eprintln!("Unknown cover preset: {cover_name}. Use 'goniosim catalog' to list.");
            process::exit(1);
        };
        println!("Cover: {} at {distance_mm} mm", material.name);
        let mut cover = Cover::new(material, distance_mm / 1000.0);
        if !cover_curve_path.is_empty() {
            let text = read_text(&cover_curve_path);
            match transmittance_curve(&text) {
                Ok(Some(curve)) => {
                    let w = curve.wavelengths();
                    println!(
                        "  transmittance curve {cover_curve_path}: {} points, {}–{} nm",
                        w.len(),
                        w[0],
                        w[w.len() - 1]
                    );
                    cover.transmittance_curve = Some(curve);
                }
                Ok(None) => {}
                Err(errors) => {
                    for e in errors {
                        eprintln!("{cover_curve_path}: {e}");
                    }
                    process::exit(1);
                }
            }
        }
        Some(cover)
    };

    // `--spectrum`: the light's spectrum (.spd, .csv, .spdx …); without it
    // the trace is monochromatic, as the file alone is
    let spectrum = (!spectrum_path.is_empty()).then(|| {
        let loaded = eulumdat::parse_spd(&read_text(&spectrum_path)).unwrap_or_else(|e| {
            eprintln!("Cannot read spectrum {spectrum_path}: {e}");
            process::exit(1);
        });
        println!(
            "Spectrum: {spectrum_path} ({} points, {}–{} nm)",
            loaded.spd.wavelengths.len(),
            loaded.spd.wavelengths.first().unwrap_or(&0.0),
            loaded.spd.wavelengths.last().unwrap_or(&0.0)
        );
        SourceSpectrum::from_eulumdat(&loaded.spd)
    });
    if cover.is_none() && !cover_curve_path.is_empty() {
        eprintln!("--cover-curve needs a --cover");
        process::exit(1);
    }

    let mut setup = Simulation::new(&ldt);
    setup.spectrum = spectrum;
    setup.cover = cover;
    let sim = simulate(&setup, num_photons, 42);
    print_balance(&sim, num_photons);
    println!(
        "  Max I: {:.1} cd/klm (original {:.1}), LOR {:.1}% (original {:.1}%)",
        sim.ldt.max_intensity(),
        ldt.max_intensity(),
        sim.ldt.light_output_ratio,
        ldt.light_output_ratio
    );
    println!();
    print_curve(&ldt, &sim.ldt);
    println!();

    let cmp = PhotometricComparison::from_eulumdat(&ldt, &sim.ldt, "Original", "Simulated");
    println!("Similarity: {:.1}%", cmp.similarity_score * 100.0);
    println!("{}", cmp.to_text());

    spectral_outputs(&sim, &weighting_path, &spd_out);

    if !output_path.is_empty() {
        let text = if output_path.to_ascii_lowercase().ends_with(".xml") {
            atla_with_traced_spectrum(&sim)
        } else {
            sim.ldt.to_ldt()
        };
        fs::write(&output_path, text).unwrap_or_else(|e| {
            eprintln!("Cannot write {output_path}: {e}");
            process::exit(1);
        });
        println!("Written: {output_path}");
    }

    // `--svg PREFIX [--dark]`: the two polar diagrams drawn to one scale
    // (the larger peak of the two), as PREFIX_original.svg and
    // PREFIX_simulated.svg, for showing them side by side.
    let svg_prefix = parse_flag_str(args, "--svg", "");
    if !svg_prefix.is_empty() {
        use eulumdat::diagram::{PolarDiagram, SvgTheme};
        let theme = if args.iter().any(|a| a == "--dark") {
            SvgTheme::dark()
        } else {
            SvgTheme::light()
        };
        let scale = ldt.max_intensity().max(sim.ldt.max_intensity());
        for (ldt, tag) in [(&ldt, "original"), (&sim.ldt, "simulated")] {
            let svg =
                PolarDiagram::render_svg_with_max(ldt, None, 600.0, 600.0, &theme, Some(scale));
            let path = format!("{svg_prefix}_{tag}.svg");
            fs::write(&path, svg).unwrap_or_else(|e| {
                eprintln!("Cannot write {path}: {e}");
                process::exit(1);
            });
            println!("Written: {path} (scale to {scale:.0} cd/klm)");
        }
    }
}

fn cmd_compare(args: &[String]) {
    if args.len() < 2 {
        eprintln!("Usage: goniosim compare <a.ldt> <b.ldt>");
        process::exit(1);
    }

    let a = load_ldt(&args[0]);
    let b = load_ldt(&args[1]);

    let cmp = PhotometricComparison::from_eulumdat(&a, &b, &args[0], &args[1]);
    println!("Similarity: {:.1}%", cmp.similarity_score * 100.0);
    println!("{}", cmp.to_text());
}

fn cmd_catalog() {
    println!("Material Catalog:");
    println!(
        "{:<28} {:>6} {:>5} {:>6} {:>6} {:>8}",
        "Name", "Refl%", "IOR", "Trans%", "Thick", "Diff%"
    );
    println!("{}", "-".repeat(70));
    for m in material_catalog() {
        println!(
            "{:<28} {:>5.0}% {:>5.2} {:>5.0}% {:>5.1}mm {:>5.0}%",
            m.name, m.reflectance_pct, m.ior, m.transmittance_pct, m.thickness_mm, m.diffusion_pct
        );
    }
}

fn parse_flag_str(args: &[String], flag: &str, default: &str) -> String {
    for i in 0..args.len() {
        if args[i] == flag && i + 1 < args.len() {
            return args[i + 1].clone();
        }
    }
    default.to_string()
}

fn parse_flag_f64(args: &[String], flag: &str, default: f64) -> f64 {
    let s = parse_flag_str(args, flag, "");
    if s.is_empty() {
        default
    } else {
        s.parse().unwrap_or(default)
    }
}

fn parse_flag_u64(args: &[String], flag: &str, default: u64) -> u64 {
    let s = parse_flag_str(args, flag, "");
    if s.is_empty() {
        default
    } else {
        s.parse().unwrap_or(default)
    }
}
