//! `rt-scene --timeline file.json`: a video of the Light scene, frame by
//! frame at the timeline's rate (`eulumdat_scene::timeline`).
//!
//! ```text
//! rt-scene lamp.ldt --scene street --size 1080x1920 --samples 96 \
//!     --timeline dusk.json --frames-dir tmp/dusk --video tmp/dusk.mp4
//! ```
//!
//! - `--frames-dir DIR` writes `frame_00000.ppm` … (the pictures as traced,
//!   for labels to go on before encoding); `--video FILE` pipes them to
//!   `ffmpeg` (H.264). Either or both.
//! - `frames.json` goes next to them (in DIR, else `FILE.frames.json`): per
//!   frame the clock, sun / dusk / moon and their lux, the exposure key,
//!   the lamp level, the camera and the grid values (Em, Emin, Emax, Uo).
//! - `--frames A:B` renders only that range of frames (a test clip; the
//!   numbering stays the timeline's), `--probe-samples N` sets the samples
//!   per measurement point (default 128; 0 = no grid values).
//! - `--noise-per-frame` gives every frame its own noise (film grain that
//!   flickers) instead of the same random sequence.
//!
//! Every frame is traced to exactly `--samples` and starts the same random
//! sequence, so the noise that is left does not flicker. A frame in which
//! only the exposure changed is not traced again: the tracer keeps lux,
//! and the exposure is applied when the picture is drawn.

use super::{arg, ppm, Gpu};
use eulumdat_scene::sync::GridStat;
use eulumdat_scene::timeline::{FrameState, Timeline};
use eulumdat_scene::viewer::Viewer;
use serde_json::json;
use std::io::Write;
use std::process::{Child, Command, Stdio};

/// What the run keeps of the scene before the timeline touched it.
struct Base {
    dimming: f32,
    lamps_off: bool,
    key_lux: Option<f32>,
    ev: f32,
}

/// Put the timeline's state on the viewer.
fn apply(viewer: &mut Viewer, tl: &Timeline, st: &FrameState, base: &Base) {
    let sky = st.hour.map(|h| tl.sky_time(h).and_then(|t| t.sky()));
    viewer.edit(|s| {
        if let Some(level) = st.lamps {
            s.lamps_off = level <= 0.0;
            if level > 0.0 {
                s.dimming = base.dimming * level;
            }
        } else {
            s.lamps_off = base.lamps_off;
        }
        if let Some(sky) = sky {
            s.sky = sky;
        }
        // the exposure key is set once the scene's own key is known
        s.key_lux = None;
        s.exposure_ev = st.ev.unwrap_or(base.ev);
    });
}

/// The camera of the state: after the scene is up to date (a rebuild may
/// put the camera back on the scene's home view).
fn apply_camera(viewer: &mut Viewer, st: &FrameState) {
    if let Some((route, t)) = st.walk {
        viewer.set_walk(route as usize, Some(t));
    } else if let Some(view) = st.camera {
        viewer.set_camera_view(view, st.fov.map(f32::to_radians));
    } else if let Some(fov) = st.fov {
        viewer.set_camera_view(viewer.camera.view, Some(fov.to_radians()));
    }
}

fn clock_text(hour: f32) -> String {
    let minutes = (hour.rem_euclid(24.0) * 60.0).round() as u32 % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

fn round(v: f32, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v as f64 * k).round() / k
}

fn grids_json(grids: &[GridStat], factor: f32) -> serde_json::Value {
    let (k, unit) = if factor > 0.0 {
        (factor, "umol")
    } else {
        (1.0, "lx")
    };
    json!(grids
        .iter()
        .map(|g| json!({
            "name": g.name,
            "unit": unit,
            "em": round(g.em * k, 3),
            "emin": round(g.emin * k, 3),
            "emax": round(g.emax * k, 3),
            "uo": round(g.uo, 3),
        }))
        .collect::<Vec<_>>())
}

fn ffmpeg(path: &str, w: u32, h: u32, fps: f32) -> Result<Child, String> {
    if w % 2 == 1 || h % 2 == 1 {
        return Err(format!("--video needs an even picture size, not {w}x{h}"));
    }
    Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
        ])
        .args([
            "-s",
            &format!("{w}x{h}"),
            "-r",
            &format!("{fps}"),
            "-i",
            "-",
        ])
        .args([
            "-an", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "16",
        ])
        .args(["-movflags", "+faststart", path])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start ffmpeg: {e}"))
}

pub fn run(
    viewer: &mut Viewer,
    args: &[String],
    timeline_path: &str,
    w: u32,
    h: u32,
    samples: u32,
) -> Result<(), String> {
    let text =
        std::fs::read_to_string(timeline_path).map_err(|e| format!("read {timeline_path}: {e}"))?;
    let tl = Timeline::parse(&text).map_err(|e| format!("{timeline_path}: {e}"))?;
    let frames_dir = arg(args, "--frames-dir");
    let video = arg(args, "--video");
    if frames_dir.is_none() && video.is_none() {
        return Err("give --frames-dir DIR and / or --video FILE".into());
    }
    let total = tl.frames();
    let (first, last) = match arg(args, "--frames") {
        Some(r) => {
            let (a, b) = r.split_once(':').ok_or("--frames wants A:B")?;
            let a: u32 = a.parse().map_err(|_| "--frames wants A:B")?;
            let b: u32 = b.parse().map_err(|_| "--frames wants A:B")?;
            (a.min(total - 1), b.min(total - 1).max(a.min(total - 1)))
        }
        None => (0, total - 1),
    };
    let noise_per_frame = args.iter().any(|a| a == "--noise-per-frame");
    let probe_target: u32 = arg(args, "--probe-samples")
        .and_then(|v| v.parse().ok())
        .unwrap_or(128);

    // a video is traced as asked: no quick preview while things move, the
    // sample count exact, the camera free of the orbit limits
    let base = Base {
        dimming: viewer.settings.dimming,
        lamps_off: viewer.settings.lamps_off,
        key_lux: viewer.settings.key_lux,
        ev: viewer.settings.exposure_ev,
    };
    viewer.edit(|s| {
        s.auto_quick = false;
        s.max_samples = samples.max(1);
        s.probe_max_samples = probe_target.max(16);
        s.passes_per_frame = 1;
    });
    viewer.update(0.0);
    viewer.camera.limits.min_pitch = -89f32.to_radians();
    viewer.camera.limits.max_pitch = 89f32.to_radians();
    viewer.camera.limits.min_distance = 0.05;
    viewer.camera.limits.max_distance = 5000.0;
    if tl.keys.iter().any(|k| k.walk.is_some()) && viewer.route_lengths().is_empty() {
        return Err("the timeline walks a route, but the scene has none (planned scenes with escape routes do: --doc)".into());
    }

    if let Some(dir) = &frames_dir {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {dir}: {e}"))?;
    }
    let mut encoder = match &video {
        Some(path) => Some(ffmpeg(path, w, h, tl.fps)?),
        None => None,
    };
    let data_path = match (&frames_dir, &video) {
        (Some(dir), _) => format!("{dir}/frames.json"),
        (None, Some(v)) => format!("{v}.frames.json"),
        (None, None) => unreachable!(),
    };

    let mut gpu = Gpu::new(w, h);
    println!(
        "video: {} frames at {} fps ({:.2} s), frames {first}..={last}, {w}x{h}, {samples} samples, adapter {}",
        total,
        tl.fps,
        tl.duration(),
        gpu.adapter_name
    );

    let started = std::time::Instant::now();
    let dt = 1.0 / tl.fps;
    let mut traced_token = u64::MAX;
    let mut probed_token = u64::MAX;
    let mut grids: Vec<GridStat> = Vec::new();
    let mut records = Vec::new();
    let mut traced_frames = 0u32;

    for index in first..=last {
        let st = tl.frame_state(index);
        apply(viewer, &tl, &st, &base);
        viewer.update(if index == first { 0.0 } else { dt });
        apply_camera(viewer, &st);
        viewer.update(0.0);
        // hold the exposure: the timeline's key ("auto" = the key the scene
        // chooses here), else what the command line held
        let auto_key = viewer.status().key_lux;
        let held = match st.key_lux {
            Some(blend) => blend.resolve(auto_key),
            None => base.key_lux,
        };
        if held.is_some() {
            viewer.edit(|s| s.key_lux = held);
            viewer.update(0.0);
        }

        let retrace = viewer.reset_token != traced_token;
        if retrace {
            if !noise_per_frame {
                gpu.renderer.restart_noise();
            }
            traced_token = viewer.reset_token;
            traced_frames += 1;
        }
        let reprobe = probe_target > 0 && viewer.probe_reset_token != probed_token;
        probed_token = viewer.probe_reset_token;

        // trace (and measure) until both are complete; a frame that only
        // changed the exposure passes through once, to be drawn
        let mut fresh_values = false;
        for round in 0..(samples + probe_target + 64) {
            let table = viewer.ies_table();
            let mut input = viewer.frame_input();
            input.probe = probe_target > 0 && viewer.photometry.is_some();
            gpu.renderer
                .render(&gpu.device, &gpu.queue, &input, table, &gpu.target_view);
            if let Some(values) = gpu.renderer.take_probe_values(&gpu.device) {
                viewer.probe_values = values;
                fresh_values = true;
            }
            viewer.samples = gpu.renderer.samples();
            viewer.probe_samples = gpu.renderer.probe_samples();
            let picture_done = gpu.renderer.samples() >= input.max_samples;
            let points_done = !input.probe
                || input.probes.is_empty()
                || gpu.renderer.probe_samples() >= input.probe_max_samples;
            if picture_done && points_done && round > 0 {
                break;
            }
        }
        if reprobe {
            // the values come back asynchronously: wait for the last ones
            for _ in 0..8 {
                let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
                if let Some(values) = gpu.renderer.take_probe_values(&gpu.device) {
                    viewer.probe_values = values;
                    fresh_values = true;
                    break;
                }
                let table = viewer.ies_table();
                let mut input = viewer.frame_input();
                input.probe = true;
                gpu.renderer
                    .render(&gpu.device, &gpu.queue, &input, table, &gpu.target_view);
            }
        }
        if reprobe || fresh_values {
            grids = viewer.grid_statistics();
        }

        let rgb = gpu.read_rgb();
        if let Some(dir) = &frames_dir {
            let path = format!("{dir}/frame_{index:05}.ppm");
            std::fs::write(&path, ppm(w, h, &rgb)).map_err(|e| format!("write {path}: {e}"))?;
        }
        if let Some(child) = encoder.as_mut() {
            child
                .stdin
                .as_mut()
                .ok_or("ffmpeg has no input")?
                .write_all(&rgb)
                .map_err(|e| format!("ffmpeg stopped taking frames: {e}"))?;
        }

        let status = viewer.status();
        let view = viewer.camera.view;
        let eye = viewer.camera.eye();
        let mut rec = json!({
            "frame": index,
            "t": round(st.t, 4),
            "traced": retrace,
            "samples": gpu.renderer.samples(),
            "exposure_key_lx": round(status.key_lux, 4),
            "exposure_key_held": viewer.settings.key_lux.is_some(),
            "ev": round(viewer.settings.exposure_ev, 3),
            "lamp_level": round(if viewer.settings.lamps_off { 0.0 } else { viewer.settings.dimming / base.dimming.max(1e-6) }, 4),
            "lamps_on": status.lamps_on,
            "lamps": status.lamps,
            // false colours run from 0 to this, in the grids' unit
            "false_colour_max": round(status.lux_max * if viewer.display_factor() > 0.0 { viewer.display_factor() } else { 1.0 }, 4),
            "camera": {
                "eye": [round(eye.x, 3), round(eye.y, 3), round(eye.z, 3)],
                "target": [round(view.target.x, 3), round(view.target.y, 3), round(view.target.z, 3)],
                "fov": round(viewer.camera.fov_y.to_degrees(), 2),
            },
            "grids": grids_json(&grids, viewer.display_factor()),
        });
        if let Some(hour) = st.hour {
            if let Some((date, h)) = tl.clock(hour) {
                rec["date"] = json!(date);
                rec["clock"] = json!(clock_text(h));
                rec["hour"] = json!(round(h, 4));
            }
        }
        if let Some(sky) = viewer.sky_light() {
            rec["sky"] = json!({
                "kind": format!("{:?}", sky.kind).to_lowercase(),
                "natural_lx": round(sky.horizontal_lux, 4),
                "beam_lx": round(sky.beam_lux, 4),
                "sky_lx": round(sky.sky_lux, 4),
                "sun_altitude_deg": round(sky.sun_altitude_deg, 2),
                "moon_altitude_deg": round(sky.moon.altitude_deg, 2),
                "moon_lit": round(sky.moon.illuminated, 3),
            });
        }
        if let Some(walk) = status.walk {
            rec["walk"] = json!(round(walk, 4));
        }
        records.push(rec);

        let done = index - first + 1;
        if done % 10 == 0 || index == last {
            let secs = started.elapsed().as_secs_f32();
            println!(
                "  frame {index} ({done} of {}), {traced_frames} traced, {:.1} s, {:.2} s per frame",
                last - first + 1,
                secs,
                secs / done as f32
            );
        }
    }

    let doc = json!({
        "timeline": timeline_path,
        "fps": tl.fps,
        "size": [w, h],
        "samples": samples,
        "first_frame": first,
        "last_frame": last,
        "site": { "date": tl.site.date, "lat": tl.site.lat, "lon": tl.site.lon },
        "frames": records,
    });
    std::fs::write(&data_path, serde_json::to_string_pretty(&doc).unwrap())
        .map_err(|e| format!("write {data_path}: {e}"))?;
    println!("wrote {data_path}");
    if let Some(dir) = &frames_dir {
        println!("wrote {} frames to {dir}", last - first + 1);
    }
    if let Some(mut child) = encoder {
        drop(child.stdin.take());
        let status = child.wait().map_err(|e| format!("ffmpeg: {e}"))?;
        if !status.success() {
            return Err(format!("ffmpeg ended with {status}"));
        }
        println!("wrote {}", video.unwrap());
    }
    Ok(())
}
