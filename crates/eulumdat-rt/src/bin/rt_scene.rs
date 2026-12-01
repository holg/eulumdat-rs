//! Headless light-scene render: the same renderer the editor tab uses, on an
//! offscreen texture, written as a PPM. A smoke test for the tracer and a
//! way to make documentation images without a window.
//!
//! ```text
//! cargo run -p eulumdat-rt --bin rt-scene --release -- file.ldt \
//!     --scene street --mode isolux --samples 200 --size 1280x800 --tilt 15 --out out.ppm
//! ```
//!
//! `--moon 2026-01-03T00:30 [--lat --lon --utc --dst --north]` puts the
//! natural light of that moment over an outdoor scene (sun by day,
//! twilight, moon by night), `--lamps-off` switches the luminaires off.
//! `--key-lux 30` holds the exposure at that key illuminance (a run without
//! it prints the key it chose), `--ev -1` shifts it by stops: render the lit
//! street, then `--lamps-off --key-lux <that key>` for the street gone
//! black, then lower keys for the eye adapting.
//! In `points` mode the per-grid Em / Emin / Uo table is printed. `--cpu`
//! runs the Rust tracer instead of the GPU (use a small `--size`), which is
//! the cross-check between the two paths.

use eulumdat_rt::lightscene::SceneRenderer;
use eulumdat_scene::cpu::CpuTracer;
use eulumdat_scene::sync::scene_from_id;
use eulumdat_scene::viewer::{parse_any, Settings, ViewMode, Viewer};

#[path = "rt_scene/video.rs"]
mod video;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

/// The exposure key the picture was made with (what `--key-lux` would hold).
fn key_line(viewer: &Viewer) -> String {
    let key = viewer.status().key_lux;
    let digits = if key < 1.0 { 3 } else { 1 };
    let held = if viewer.settings.key_lux.is_some() {
        " (held)"
    } else {
        ""
    };
    let ev = viewer.settings.exposure_ev;
    let shift = if ev != 0.0 {
        format!(", {ev:+.1} EV")
    } else {
        String::new()
    };
    format!("{key:.digits$} lx{held}{shift}")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = args.get(1).filter(|a| !a.starts_with("--")).cloned();
    let samples: u32 = arg(&args, "--samples")
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let out = arg(&args, "--out").unwrap_or_else(|| "rt_scene.ppm".into());
    let (w, h) = arg(&args, "--size")
        .and_then(|s| {
            let (a, b) = s.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((1280u32, 800u32));

    let mut settings = Settings {
        overlay: false,
        ..Default::default()
    };
    let kind = scene_from_id(&arg(&args, "--scene").unwrap_or_default());
    settings.params = eulumdat_scene::scene::SceneParams::defaults(kind);
    settings.mode = ViewMode::from_id(&arg(&args, "--mode").unwrap_or_default());
    settings.isolines = settings.mode == ViewMode::Isolux;
    if let Some(hz) = arg(&args, "--haze").and_then(|v| v.parse().ok()) {
        settings.haze = hz;
    }
    if let Some(t) = arg(&args, "--tilt").and_then(|v| v.parse().ok()) {
        settings.params.tilt = t;
    }
    // `--quality quick|balanced|high` (default high), `--bounces N`,
    // `--no-denoise` (the picture as traced).
    if let Some(q) = arg(&args, "--quality") {
        settings.quality = eulumdat_scene::viewer::Quality::from_id(&q);
        if settings.quality == eulumdat_scene::viewer::Quality::Quick {
            settings.bounces = 1;
        } else if settings.quality == eulumdat_scene::viewer::Quality::Balanced {
            settings.bounces = 2;
        }
    }
    if let Some(b) = arg(&args, "--bounces").and_then(|v| v.parse().ok()) {
        settings.bounces = b;
    }
    if args.iter().any(|a| a == "--no-denoise") {
        settings.denoise = false;
    }
    // The picture follows the eye: colour fades in the dark. `--camera-colour`
    // keeps full colour at any brightness, as a camera would.
    if args.iter().any(|a| a == "--camera-colour") {
        settings.night_vision = false;
    }
    let mut viewer = Viewer::new(settings);
    // `--l3d body.l3d` draws the real luminaire body; a `.gldf` as the
    // luminaire file brings its own photometry and (first) L3D geometry.
    let mut l3d_bytes = arg(&args, "--l3d").map(|p| std::fs::read(p).expect("read l3d"));
    match file {
        Some(path) if path.to_ascii_lowercase().ends_with(".gldf") => {
            let bytes = std::fs::read(&path).expect("read gldf");
            let x = eulumdat_scene::l3d::gldf_extract(&bytes).expect("no photometry in gldf");
            let phot = x.best_photometry().expect("no photometry in gldf");
            let ldt = parse_any(&phot.name, &phot.text).expect("parse photometry");
            println!(
                "gldf photometry: {} (of {}), sensor files: {}",
                phot.name,
                x.photometries.len(),
                x.sensors
                    .iter()
                    .map(|s| format!("{} ({})", s.name, s.content_type))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            viewer.load(&path, ldt, None);
            if l3d_bytes.is_none() {
                l3d_bytes = x.l3d;
            }
        }
        Some(path)
            if path.to_ascii_lowercase().ends_with(".xml")
                || path.to_ascii_lowercase().ends_with(".json") =>
        {
            // ATLA / TM-33: photometry plus, when present, the spectrum that
            // turns lux into PPFD for the greenhouse scene.
            let text = std::fs::read_to_string(&path).expect("read luminaire file");
            let doc = eulumdat::atla::parse(&text).expect("parse ATLA file");
            if let Some(spd) = doc
                .emitters
                .iter()
                .filter_map(|e| e.spectral_distribution.as_ref())
                .next()
            {
                if let Some(f) =
                    eulumdat_scene::photometry::ppfd_per_lux(&spd.wavelengths, &spd.values)
                {
                    println!("spectrum: {f:.4} umol per lx*s");
                    viewer.settings.ppfd_factor = Some(f);
                }
                if let Some(der) =
                    eulumdat_scene::photometry::melanopic_der(&spd.wavelengths, &spd.values)
                {
                    println!("spectrum: melanopic DER {der:.3}");
                    viewer.settings.mel_der = Some(der);
                }
            }
            viewer.load(&path, doc.to_eulumdat(), None);
        }
        Some(path) => {
            let text = std::fs::read_to_string(&path).expect("read luminaire file");
            let ldt = parse_any(&path, &text).expect("parse luminaire file");
            viewer.load(&path, ldt, None);
        }
        None => viewer.load_sample(0),
    }
    if let Some(bytes) = l3d_bytes {
        match eulumdat_scene::l3d::mesh_source_from_l3d(&bytes)
            .and_then(|src| eulumdat_scene::mesh::LuminaireMesh::from_source(&src))
        {
            Some(mesh) => {
                println!(
                    "l3d body: {} triangles, {} nodes, bounds {:.3} .. {:.3} m, face {:?}",
                    mesh.tris.len(),
                    mesh.nodes.len(),
                    mesh.bmin,
                    mesh.bmax,
                    mesh.face_half
                );
                viewer.set_mesh(Some(std::sync::Arc::new(mesh)));
            }
            None => println!("l3d body: no usable geometry"),
        }
    }
    // `--moon 2026-01-03T00:30` (local time; `--lat 52.52 --lon 13.40
    // --utc 1 --dst eu --north 0`, Berlin by default) puts the moon over an
    // outdoor scene; `--lamps-off` shows it alone.
    if let Some(m) = arg(&args, "--moon") {
        let (date, time) = m.split_once('T').unwrap_or((m.as_str(), "23:00"));
        let hour = time
            .split_once(':')
            .and_then(|(h, mi)| Some(h.parse::<f32>().ok()? + mi.parse::<f32>().ok()? / 60.0))
            .unwrap_or(23.0);
        let num = |k: &str, d: f64| arg(&args, k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let t = eulumdat_scene::moon::MoonTime {
            date: date.to_string(),
            hour,
            latitude: num("--lat", 52.52),
            longitude: num("--lon", 13.40),
            utc_offset: num("--utc", 1.0) as f32,
            dst: arg(&args, "--dst").unwrap_or_else(|| "eu".into()),
            north_deg: num("--north", 0.0) as f32,
        };
        viewer.settings.sky = t.sky();
        match viewer.settings.sky {
            Some(sk) => println!(
                "sky: {:?}, sun {:.0}° up, {:.3} lx horizontal ({:.3} lx beam normal, {:.3} lx sky); moon {:.0} % lit, {:.0}° up",
                sk.kind,
                sk.sun_altitude_deg,
                sk.horizontal_lux,
                sk.beam_lux,
                sk.sky_lux,
                sk.moon.illuminated * 100.0,
                sk.moon.altitude_deg
            ),
            None => println!("sky: unreadable date {date:?}"),
        }
    }
    viewer.settings.lamps_off = args.iter().any(|a| a == "--lamps-off");
    viewer.settings.key_lux = arg(&args, "--key-lux")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|k| *k > 0.0);
    if let Some(ev) = arg(&args, "--ev").and_then(|v| v.parse::<f32>().ok()) {
        viewer.settings.exposure_ev = ev.clamp(-12.0, 12.0);
    }
    // `--doc scene.json`: a saved Light scene (plan, moved objects, sensors,
    // camera) as the app stores it in a project.
    if let Some(path) = arg(&args, "--doc") {
        let text = std::fs::read_to_string(&path).expect("read scene doc");
        let doc: eulumdat_scene::doc::SceneDoc =
            serde_json::from_str(&text).expect("parse scene doc");
        viewer.apply_doc(&doc);
        println!("scene doc: {}", doc.name);
    }
    viewer.max_pixels = f32::MAX;
    viewer.resize(w as f32, h as f32, 1.0);
    if args.iter().any(|a| a == "--print-camera") {
        viewer.update(0.0);
        let v = viewer.camera.view;
        let e = viewer.camera.eye();
        println!(
            "camera: {{ \"target\": [{:.2}, {:.2}, {:.2}], \"yaw\": {:.1}, \"pitch\": {:.1}, \"distance\": {:.2} }}  (eye {:.2}, {:.2}, {:.2}; fov {:.0})",
            v.target.x,
            v.target.y,
            v.target.z,
            v.yaw.to_degrees(),
            v.pitch.to_degrees(),
            v.distance,
            e.x,
            e.y,
            e.z,
            viewer.camera.fov_y.to_degrees()
        );
    }
    if let Some(path) = arg(&args, "--timeline") {
        if args.iter().any(|a| a == "--cpu") {
            eprintln!("--timeline renders on the GPU; --cpu is for single pictures");
            std::process::exit(2);
        }
        if let Err(e) = video::run(&mut viewer, &args, &path, w, h, samples) {
            eprintln!("video: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.iter().any(|a| a == "--cpu") {
        let mut tracer = CpuTracer::new();
        let per_pass = (w * h) as usize;
        let mut rounds = 0u32;
        loop {
            viewer.update(1.0 / 60.0);
            let input = viewer.frame_input();
            let table = viewer.ies_table().expect("luminaire");
            tracer.trace_pass(&input, table, per_pass);
            if viewer.settings.mode == ViewMode::Points {
                tracer.probe_pass(&input, table, 16);
                viewer.probe_values = tracer.probe_values().to_vec();
            }
            viewer.samples = tracer.samples();
            viewer.probe_samples = tracer.probe_samples();
            rounds += 1;
            let points_done = viewer.settings.mode != ViewMode::Points
                || tracer.probe_samples() >= samples.min(input.probe_max_samples);
            if tracer.samples() >= samples && points_done || rounds > samples * 4 {
                break;
            }
        }
        println!(
            "cpu: {} samples, {} probe samples, scale {:.0} lx, exposure key {}",
            tracer.samples(),
            tracer.probe_samples(),
            viewer.lux_max,
            key_line(&viewer)
        );
        for g in viewer.grid_statistics() {
            let f = viewer.display_factor();
            let (k, unit) = if f > 0.0 { (f, "umol") } else { (1.0, "lx") };
            println!(
                "{:<18} Em {:>7.1}  Emin {:>7.1}  Uo {:.2}  [{unit}]",
                g.name,
                g.em * k,
                g.emin * k,
                g.uo
            );
        }
        let rgba = tracer.present(&viewer.frame_input().params);
        let rgb: Vec<u8> = rgba
            .chunks(4)
            .flat_map(|px| [px[0], px[1], px[2]])
            .collect();
        std::fs::write(&out, ppm(w, h, &rgb)).expect("write ppm");
        println!("wrote {out}");
        return;
    }

    let mut gpu = Gpu::new(w, h);
    println!("adapter: {}", gpu.adapter_name);

    let mut frames = 0u32;
    while frames < samples + 40 {
        viewer.update(1.0 / 60.0);
        let table = viewer.ies_table();
        let input = viewer.frame_input();
        gpu.renderer
            .render(&gpu.device, &gpu.queue, &input, table, &gpu.target_view);
        if let Some(values) = gpu.renderer.take_probe_values(&gpu.device) {
            viewer.probe_values = values;
        }
        viewer.samples = gpu.renderer.samples();
        viewer.probe_samples = gpu.renderer.probe_samples();
        frames += 1;
        if gpu.renderer.samples() >= samples && viewer.settings.mode != ViewMode::Points {
            break;
        }
    }
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    println!(
        "{} samples, {} probe samples, scale {:.0} lx, exposure key {}",
        gpu.renderer.samples(),
        gpu.renderer.probe_samples(),
        viewer.lux_max,
        key_line(&viewer)
    );
    let f = viewer.display_factor();
    let (k, unit) = if f > 0.0 { (f, "umol") } else { (1.0, "lx") };
    for g in viewer.grid_statistics() {
        println!(
            "{:<18} Em {:>7.1}  Emin {:>7.1}  Uo {:.2}  [{unit}]",
            g.name,
            g.em * k,
            g.emin * k,
            g.uo
        );
        // melanopic EDI = vertical illuminance at eye height x melanopic DER (CIE S 026)
        if let Some(der) = viewer
            .settings
            .mel_der
            .filter(|_| g.name == eulumdat_scene::scene::GRID_EYE && f <= 0.0)
        {
            println!(
                "{:<18} mean {:>5.1}  min  {:>7.1}  [lx melanopic EDI, DER {der:.2}]",
                "melanopic EDI",
                g.em * der,
                g.emin * der
            );
        }
    }

    std::fs::write(&out, ppm(w, h, &gpu.read_rgb())).expect("write ppm");
    println!("wrote {out}");
}

/// A picture as a binary PPM file.
fn ppm(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend_from_slice(rgb);
    out
}

/// The GPU side of a headless run: device, the scene renderer and the
/// offscreen picture it draws into.
struct Gpu {
    adapter_name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: SceneRenderer,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    readback: wgpu::Buffer,
    w: u32,
    h: u32,
}

impl Gpu {
    fn new(w: u32, h: u32) -> Self {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("GPU adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("rt-scene"),
            ..Default::default()
        }))
        .expect("GPU device");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let renderer = SceneRenderer::new(&device, format);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rt-scene target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target_view = target.create_view(&Default::default());
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-scene readback"),
            size: (Self::row_bytes(w) * h) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            adapter_name: adapter.get_info().name,
            device,
            queue,
            renderer,
            target,
            target_view,
            readback,
            w,
            h,
        }
    }

    fn row_bytes(w: u32) -> u32 {
        (w * 4).div_ceil(256) * 256
    }

    /// The picture as it stands, as tightly packed RGB rows.
    fn read_rgb(&self) -> Vec<u8> {
        let (w, h) = (self.w, self.h);
        let bytes_per_row = Self::row_bytes(w);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = self.readback.slice(..);
        let (tx, rx) = flume::bounded(1);
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("map").expect("map ok");
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        {
            let data = slice.get_mapped_range().expect("mapped above");
            for y in 0..h {
                let row = &data[(y * bytes_per_row) as usize..];
                for x in 0..w {
                    let i = (x * 4) as usize;
                    rgb.extend_from_slice(&row[i..i + 3]);
                }
            }
        }
        self.readback.unmap();
        rgb
    }
}
