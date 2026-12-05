//! A ray file drawn without a window: the TM-25 ray view (`eulumdat_rt::rays`)
//! into a picture, for checks and documentation.
//!
//! ```text
//! cargo run -p eulumdat-rt --bin rt-rays --release -- rays.TM25RAY --out tmp/rt/rays.ppm \
//!     [--size 1280x800] [--count 50000] [--solid] [--plane 2.0] [--camera] \
//!     [--yaw 0.7] [--pitch -0.45] [--zoom 1.0] [--colour gamma|height|flux|spectrum] [--msaa 4]
//! ```
//!
//! Prints how long reading and drawing took. PPM out (`sips -s format png` to view).

use std::sync::Arc;
use std::time::Instant;

use eulumdat_rt::rays::{RayCamera, RayView};
use eulumdat_tm25::viewer::{self, ColorMode, ViewSettings};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let has = |name: &str| args.iter().any(|a| a == name);
    let Some(path) = args.get(1).filter(|a| !a.starts_with("--")).cloned() else {
        eprintln!("usage: rt-rays <file.TM25RAY|file.ray> --out x.ppm [options]");
        std::process::exit(2);
    };
    let out = value("--out").unwrap_or_else(|| "rays.ppm".into());
    let (w, h) = value("--size")
        .and_then(|s| {
            let (a, b) = s.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((1280u32, 800u32));

    let started = Instant::now();
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let size = file.metadata().map(|m| m.len()).ok();
    let name = std::path::Path::new(&path)
        .file_name()
        .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
    let l = viewer::read_rays(
        std::io::BufReader::with_capacity(1 << 20, file),
        &name,
        size,
        viewer::DEFAULT_KEEP,
        |_, _| true,
    )
    .unwrap_or_else(|e| panic!("{path}: {e}"));
    println!(
        "{name}: {} rays, {} kept, read in {:.2} s",
        l.ray_count,
        l.rays.len(),
        started.elapsed().as_secs_f64()
    );
    let l = Arc::new(l);

    let mut settings = ViewSettings::default();
    if let Some(n) = value("--count").and_then(|v| v.parse().ok()) {
        settings.display_count = n;
    }
    settings.show_solid = has("--solid");
    if let Some(z) = value("--plane").and_then(|v| v.parse().ok()) {
        settings.show_plane = true;
        settings.plane_z_mm = z;
    }
    settings.show_camera_view = has("--camera");
    if let Some(c) = value("--colour") {
        if let Some(mode) = ColorMode::ALL.into_iter().find(|m| m.key() == c) {
            settings.color_mode = mode;
        }
    }
    let plane = settings.irradiance(&l).map(Arc::new);

    let mut camera = RayCamera::home(&l);
    if let Some(v) = value("--yaw").and_then(|v| v.parse().ok()) {
        camera.yaw = v;
    }
    if let Some(v) = value("--pitch").and_then(|v| v.parse().ok()) {
        camera.pitch = v;
    }
    if let Some(v) = value("--zoom").and_then(|v| v.parse().ok()) {
        camera.zoom(v);
    }

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("a GPU");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
    println!("GPU: {}", adapter.get_info().name);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let msaa = value("--msaa").and_then(|v| v.parse().ok()).unwrap_or(4);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rt-rays"),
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
    let target = texture.create_view(&Default::default());

    let t = Instant::now();
    let mut view = RayView::new(&device, format, msaa);
    view.show(&device, &queue, Some(&l), &settings, plane.as_ref());
    view.render(&device, &queue, &target, [w, h], &camera);
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    println!(
        "first picture in {:.1} ms (pipelines, buffers)",
        t.elapsed().as_secs_f64() * 1000.0
    );
    // a turn: only the camera changes
    let t = Instant::now();
    let frames = 30;
    for _ in 0..frames {
        camera.orbit(4.0, 0.0);
        view.render(&device, &queue, &target, [w, h], &camera);
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    println!(
        "a turn: {:.2} ms per picture ({} rays drawn, MSAA {})",
        t.elapsed().as_secs_f64() * 1000.0 / frames as f64,
        settings.display_count.min(l.rays.len()),
        view.msaa()
    );
    // back to the asked view for the picture
    for _ in 0..frames {
        camera.orbit(-4.0, 0.0);
    }
    view.render(&device, &queue, &target, [w, h], &camera);

    let row = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let data = buffer.slice(..).get_mapped_range().expect("mapped");
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    for y in 0..h {
        let start = (y * row) as usize;
        for px in data[start..start + (w * 4) as usize].as_chunks::<4>().0 {
            ppm.extend_from_slice(&px[..3]);
        }
    }
    std::fs::write(&out, ppm).unwrap_or_else(|e| panic!("{out}: {e}"));
    println!("{out}");
}
