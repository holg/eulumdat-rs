//! The TM-25 ray view on plain wgpu: what eulumdat-bevy's ray viewer drew,
//! without Bevy (no app, no render world, no PBR pipelines: it is there at
//! once, and draws only when something changed).
//!
//! What is drawn, from eulumdat-tm25's [`viewer`] (the same rays, colours
//! and settings the TM-25 panel uses): the far-field solid (shaded, by
//! intensity), the irradiance plane (its picture), the axes, the start
//! points' box and a 1 mm bar, the rays (additive segments fading out),
//! their start points (additive crosses) and, with the camera view on, the
//! start points of the rays heading for the camera (yellow).
//!
//! Frame: millimetres, Y up, the emission axis towards −Y (TM-25 (x, y, z)
//! → (x, −z, y), [`eulumdat_tm25::to_bevy`]); C 0 along +X, C 90 along +Z.
//!
//! A host owns a [`RayView`] (made with its device and the format of what it
//! draws into) and a [`RayCamera`], hands over what to show
//! ([`RayView::show`]) and draws ([`RayView::render`]) only when that or the
//! camera changed.

use std::sync::Arc;

use eulumdat_tm25::to_bevy;
use eulumdat_tm25::viewer::{self, IrradianceGrid, LoadedRays, ViewSettings};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

/// Background of the view (as the Bevy viewer's).
pub const BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.004,
    g: 0.005,
    b: 0.007,
    a: 1.0,
};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

const SHADER: &str = r#"
struct Frame {
    view_proj: mat4x4<f32>,
    light: vec4<f32>,
};
@group(0) @binding(0) var<uniform> frame: Frame;

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(@location(0) pos: vec3<f32>, @location(1) color: vec4<f32>) -> LineOut {
    var o: LineOut;
    o.clip = frame.view_proj * vec4<f32>(pos, 1.0);
    o.color = color;
    return o;
}

@fragment
fn fs_line(i: LineOut) -> @location(0) vec4<f32> {
    return i.color;
}

struct SolidOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_solid(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
) -> SolidOut {
    var o: SolidOut;
    o.clip = frame.view_proj * vec4<f32>(pos, 1.0);
    o.normal = normal;
    o.color = color;
    return o;
}

@fragment
fn fs_solid(i: SolidOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    // both sides lit (the solid is seen from inside too)
    let shade = 0.35 + 0.65 * abs(dot(n, frame.light.xyz));
    return vec4<f32>(i.color.rgb * shade, i.color.a);
}

@group(1) @binding(0) var plane_tex: texture_2d<f32>;
@group(1) @binding(1) var plane_smp: sampler;

struct PlaneOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_plane(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>) -> PlaneOut {
    var o: PlaneOut;
    o.clip = frame.view_proj * vec4<f32>(pos, 1.0);
    o.uv = uv;
    return o;
}

@fragment
fn fs_plane(i: PlaneOut) -> @location(0) vec4<f32> {
    return textureSample(plane_tex, plane_smp, i.uv);
}
"#;

/// A coloured point of a line.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 3],
    color: [f32; 4],
}

/// A point of the far-field solid, with its normal for the shading.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct SolidVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    color: [f32; 4],
}

/// A corner of the plane's picture.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PlaneVertex {
    pos: [f32; 3],
    uv: [f32; 2],
}

/// What the shaders get each frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    view_proj: [[f32; 4]; 4],
    light: [f32; 4],
}

// ---------------------------------------------------------------------------
// Camera
// ---------------------------------------------------------------------------

/// An orbit camera at millimetre scale: around a target, yaw and pitch, a
/// distance (as the Bevy viewer's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// Vertical field of view, radians.
    pub fov_y: f32,
}

impl Default for RayCamera {
    fn default() -> Self {
        // Emission goes to −Y, so start below the horizontal plane looking
        // up at the emitter: the ray fan spreads down and across the view
        // like a downlight, instead of pointing at the camera.
        Self {
            target: Vec3::ZERO,
            yaw: 0.7,
            pitch: -0.45,
            distance: 12.0,
            fov_y: std::f32::consts::FRAC_PI_4,
        }
    }
}

impl RayCamera {
    /// The view a file starts with: around the middle of its start points,
    /// four times their size away.
    pub fn home(l: &LoadedRays) -> Self {
        Self {
            target: centre(l),
            distance: l.extent_mm() * 4.0,
            ..Self::default()
        }
    }

    /// Where the eye is.
    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + Vec3::new(cp * sy, sp, cp * cy) * self.distance
    }

    /// Turn by a drag of (dx, dy) pixels.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.005;
        self.pitch = (self.pitch + dy * 0.005).clamp(-1.5, 1.5);
    }

    /// Move the target by a drag of (dx, dy) pixels.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let k = self.distance * 0.0015;
        self.target += (-right * dx + Vec3::Y * dy) * k;
    }

    /// Multiply the distance (< 1: closer).
    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor.clamp(0.2, 5.0)).clamp(0.2, 5000.0);
    }

    /// Clip from world (wgpu depth 0..1); near and far follow the distance.
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let near = (self.distance * 0.002).max(0.001);
        let far = self.distance * 100.0 + 100.0;
        let view = Mat4::look_at_rh(self.eye(), self.target, Vec3::Y);
        Mat4::perspective_rh(self.fov_y, aspect.max(0.01), near, far) * view
    }

    /// The direction from the source towards the camera in the TM-25 frame
    /// (unit): the rays the camera sees leave along it.
    pub fn towards_tm25(&self) -> [f32; 3] {
        let v = (self.eye() - self.target).normalize_or(Vec3::Y);
        eulumdat_tm25::from_bevy(v.to_array())
    }
}

/// The middle of the start points in the view's frame.
pub fn centre(l: &LoadedRays) -> Vec3 {
    Vec3::from(to_bevy(l.centre()))
}

// ---------------------------------------------------------------------------
// Geometry (CPU)
// ---------------------------------------------------------------------------

/// The rays as segments fading out, their start points as crosses.
fn ray_lines(l: &LoadedRays, s: &ViewSettings) -> (Vec<Vertex>, Vec<Vertex>) {
    let spectrum = viewer::spectrum_color(l.header.shared_spectrum());
    let shown: Vec<_> = viewer::shown(l, s.display_count).collect();
    let (ray_alpha, point_alpha) = viewer::additive_alphas(shown.len());
    let mut rays = Vec::new();
    if s.show_rays {
        rays.reserve(shown.len() * 2);
        for r in &shown {
            let p0 = to_bevy(r.position());
            let d = to_bevy(r.direction());
            let len = s.ray_length_mm;
            let p1 = [p0[0] + d[0] * len, p0[1] + d[1] * len, p0[2] + d[2] * len];
            let c = viewer::ray_color(r, l, s.color_mode, spectrum);
            rays.push(Vertex {
                pos: p0,
                color: [c[0], c[1], c[2], ray_alpha],
            });
            rays.push(Vertex {
                pos: p1,
                color: [c[0], c[1], c[2], 0.0],
            });
        }
    }
    let mut points = Vec::new();
    if s.show_points {
        let size = s.point_size_mm.max(0.001);
        points.reserve(shown.len() * 6);
        for r in &shown {
            let c = viewer::ray_color(r, l, s.color_mode, spectrum);
            crosses(
                &mut points,
                to_bevy(r.position()),
                size,
                [c[0], c[1], c[2], point_alpha],
            );
        }
    }
    (rays, points)
}

/// A small cross of three lines at `p`.
fn crosses(out: &mut Vec<Vertex>, p: [f32; 3], size: f32, color: [f32; 4]) {
    for axis in 0..3 {
        let (mut a, mut b) = (p, p);
        a[axis] -= size;
        b[axis] += size;
        out.push(Vertex { pos: a, color });
        out.push(Vertex { pos: b, color });
    }
}

/// The start points of the rays heading for the camera (`v`: towards it,
/// TM-25 frame), as yellow crosses.
fn seen_lines(l: &LoadedRays, s: &ViewSettings, v: [f32; 3]) -> Vec<Vertex> {
    let (cone, _) = s.camera_cone_and_pixel();
    let cos_cone = cone.to_radians().cos();
    let size = s.point_size_mm.max(0.001) * 2.0;
    let mut out = Vec::new();
    for r in &l.rays {
        if r.kx * v[0] + r.ky * v[1] + r.kz * v[2] >= cos_cone {
            crosses(&mut out, to_bevy(r.position()), size, [1.0, 0.95, 0.6, 0.9]);
        }
    }
    out
}

/// The axes, the start points' box and a 1 mm bar.
fn gizmo_lines(l: Option<&LoadedRays>) -> Vec<Vertex> {
    let mut out = Vec::new();
    let mut line = |a: Vec3, b: Vec3, color: [f32; 4]| {
        out.push(Vertex {
            pos: a.to_array(),
            color,
        });
        out.push(Vertex {
            pos: b.to_array(),
            color,
        });
    };
    // TM-25 axes: x → +X (red), y → +Z (green), z (emission) → −Y (blue)
    line(Vec3::ZERO, Vec3::X, [0.9, 0.2, 0.2, 1.0]);
    line(Vec3::ZERO, Vec3::Z, [0.2, 0.9, 0.2, 1.0]);
    line(Vec3::ZERO, -Vec3::Y, [0.3, 0.5, 1.0, 1.0]);
    if let Some(l) = l {
        let mn = Vec3::from(to_bevy(l.min));
        let mx = Vec3::from(to_bevy(l.max));
        let (lo, hi) = (mn.min(mx), mn.max(mx));
        let corner = |i: usize| {
            Vec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            )
        };
        for i in 0..8usize {
            for bit in [1usize, 2, 4] {
                if i & bit == 0 {
                    line(corner(i), corner(i | bit), [1.0, 1.0, 1.0, 0.25]);
                }
            }
        }
        let bar = Vec3::new(lo.x, lo.y - 0.3, hi.z + 0.3);
        let white = [1.0, 1.0, 1.0, 1.0];
        line(bar, bar + Vec3::X, white);
        line(bar, bar + Vec3::Y * 0.1, white);
        line(bar + Vec3::X, bar + Vec3::X + Vec3::Y * 0.1, white);
    }
    out
}

/// Blue → cyan → green → yellow → red by the share of the peak (the
/// photometric solid's colours elsewhere in the app).
fn heat(v: f32) -> [f32; 3] {
    let v = v.clamp(0.0, 1.0);
    if v < 0.25 {
        [0.0, v / 0.25, 1.0]
    } else if v < 0.5 {
        [0.0, 1.0, 1.0 - (v - 0.25) / 0.25]
    } else if v < 0.75 {
        [(v - 0.5) / 0.25, 1.0, 0.0]
    } else {
        [1.0, 1.0 - (v - 0.75) / 0.25, 0.0]
    }
}

/// The far-field solid: 5° in C, 2.5° in γ, the radius the intensity's
/// share of the peak × `scale_mm`, around the start points' middle; from a
/// lightly smoothed far field (single-bin noise would fold a raw grid over
/// itself).
fn solid_mesh(l: &LoadedRays, scale_mm: f32) -> (Vec<SolidVertex>, Vec<u32>) {
    let ff = l.far_field.smoothed(1, 1, 12.0);
    let peak = ff.max_intensity();
    if peak <= 0.0 {
        return (Vec::new(), Vec::new());
    }
    let (num_c, num_g) = (72usize, 73usize);
    let at = centre(l);
    let mut pos = Vec::with_capacity(num_c * num_g);
    let mut share = Vec::with_capacity(num_c * num_g);
    for ci in 0..num_c {
        let c = ci as f64 * 5.0;
        let (sc, cc) = (c.to_radians() as f32).sin_cos();
        for gi in 0..num_g {
            let g = gi as f64 * 2.5;
            let rel = (ff.sample(c, g) / peak).max(0.0) as f32;
            let r = rel * scale_mm;
            let (sg, cg) = (g.to_radians() as f32).sin_cos();
            pos.push(at + Vec3::new(r * sg * cc, -r * cg, r * sg * sc));
            share.push(rel);
        }
    }
    let mut indices = Vec::with_capacity(num_c * (num_g - 1) * 6);
    for c in 0..num_c {
        let next = (c + 1) % num_c;
        for g in 0..num_g - 1 {
            let v0 = (c * num_g + g) as u32;
            let v1 = (next * num_g + g) as u32;
            let v2 = (next * num_g + g + 1) as u32;
            let v3 = (c * num_g + g + 1) as u32;
            indices.extend_from_slice(&[v0, v1, v2, v0, v2, v3]);
        }
    }
    // normals: the faces around each point
    let mut normals = vec![Vec3::ZERO; pos.len()];
    for t in indices.as_chunks::<3>().0 {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let n = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
        for i in [a, b, c] {
            normals[i] += n;
        }
    }
    let vertices = pos
        .iter()
        .zip(&normals)
        .zip(&share)
        .map(|((p, n), s)| {
            let n = if n.length_squared() > 0.0 {
                n.normalize()
            } else {
                (*p - at).normalize_or(Vec3::Y)
            };
            let [r, g, b] = heat(*s);
            SolidVertex {
                pos: p.to_array(),
                normal: n.to_array(),
                color: [r, g, b, 0.7],
            }
        })
        .collect();
    (vertices, indices)
}

/// The plane's two triangles at its height (TM-25 z = d is −d here; its
/// x along X, its y along Z; the picture's columns run with x, rows with y).
fn plane_quad(g: &IrradianceGrid) -> [PlaneVertex; 6] {
    let (h, y) = (g.half_mm, -g.z_mm);
    let corner = |x: f32, z: f32, u: f32, v: f32| PlaneVertex {
        pos: [x, y, z],
        uv: [u, v],
    };
    let a = corner(-h, -h, 0.0, 0.0);
    let b = corner(h, -h, 1.0, 0.0);
    let c = corner(h, h, 1.0, 1.0);
    let d = corner(-h, h, 0.0, 1.0);
    [a, b, c, a, c, d]
}

// ---------------------------------------------------------------------------
// GPU
// ---------------------------------------------------------------------------

/// Vertices of one layer on the GPU.
#[derive(Default)]
struct Layer {
    buffer: Option<wgpu::Buffer>,
    count: u32,
}

impl Layer {
    fn set(&mut self, device: &wgpu::Device, label: &str, vertices: &[Vertex]) {
        self.count = vertices.len() as u32;
        self.buffer = (!vertices.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(vertices),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
    }

    fn clear(&mut self) {
        self.buffer = None;
        self.count = 0;
    }
}

struct Solid {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct Plane {
    vertices: wgpu::Buffer,
    group: wgpu::BindGroup,
    _texture: wgpu::Texture,
}

struct Targets {
    size: [u32; 2],
    depth: wgpu::TextureView,
    /// The multisampled picture resolved into the host's target.
    msaa: Option<wgpu::TextureView>,
}

/// What a [`RayView`] shows now (to see what changed).
#[derive(Clone, PartialEq)]
struct Shown {
    rays: Option<usize>,
    settings: ViewSettings,
    plane: Option<usize>,
}

/// The rays drawn: the pipelines, the layers' vertices, what they were made
/// of.
pub struct RayView {
    format: wgpu::TextureFormat,
    msaa: u32,
    lines_add: wgpu::RenderPipeline,
    lines_blend: wgpu::RenderPipeline,
    solid_pipe: wgpu::RenderPipeline,
    plane_pipe: wgpu::RenderPipeline,
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    plane_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    rays_layer: Layer,
    points: Layer,
    seen: Layer,
    gizmos: Layer,
    solid: Option<Solid>,
    plane: Option<Plane>,
    targets: Option<Targets>,
    shown: Option<Shown>,
    rays: Option<Arc<LoadedRays>>,
    settings: ViewSettings,
    /// The camera direction, cone, count and rays the yellow crosses were
    /// made for.
    seen_for: Option<([f32; 3], f32, usize, Option<usize>)>,
}

impl RayView {
    /// `format`: of the texture views handed to [`Self::render`] (an sRGB
    /// format: the colours are linear); `msaa`: samples per pixel (1 or 4).
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, msaa: u32) -> Self {
        let msaa = if msaa >= 4 { 4 } else { 1 };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tm25 rays"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tm25 frame bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let plane_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tm25 plane bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tm25 pl"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let plane_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tm25 plane pl"),
            bind_group_layouts: &[Some(&frame_layout), Some(&plane_layout)],
            immediate_size: 0,
        });

        let line_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
        })];
        let solid_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SolidVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
        })];
        let plane_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PlaneVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
        })];
        // added on what is there: dense bundles brighten, nothing hides them
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipeline = |label: &str,
                        layout: &wgpu::PipelineLayout,
                        vs: &str,
                        fs: &str,
                        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                        topology: wgpu::PrimitiveTopology,
                        blend: Option<wgpu::BlendState>,
                        depth_write: bool,
                        coverage: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: msaa,
                    mask: !0,
                    alpha_to_coverage_enabled: coverage,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let lines_add = pipeline(
            "tm25 rays",
            &layout,
            "vs_line",
            "fs_line",
            &line_buffers,
            wgpu::PrimitiveTopology::LineList,
            Some(additive),
            false,
            false,
        );
        let lines_blend = pipeline(
            "tm25 gizmos",
            &layout,
            "vs_line",
            "fs_line",
            &line_buffers,
            wgpu::PrimitiveTopology::LineList,
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            false,
        );
        // the solid: with several samples its 70 % opacity becomes coverage
        // (order independent, writes depth); with one it is drawn opaque
        let solid_pipe = pipeline(
            "tm25 solid",
            &layout,
            "vs_solid",
            "fs_solid",
            &solid_buffers,
            wgpu::PrimitiveTopology::TriangleList,
            None,
            true,
            msaa > 1,
        );
        let plane_pipe = pipeline(
            "tm25 plane",
            &plane_pl,
            "vs_plane",
            "fs_plane",
            &plane_buffers,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            false,
        );
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tm25 frame"),
            size: std::mem::size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tm25 frame bg"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tm25 plane sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut view = Self {
            format,
            msaa,
            lines_add,
            lines_blend,
            solid_pipe,
            plane_pipe,
            frame,
            frame_group,
            plane_layout,
            sampler,
            rays_layer: Layer::default(),
            points: Layer::default(),
            seen: Layer::default(),
            gizmos: Layer::default(),
            solid: None,
            plane: None,
            targets: None,
            shown: None,
            rays: None,
            settings: ViewSettings::default(),
            seen_for: None,
        };
        view.gizmos.set(device, "tm25 gizmos", &gizmo_lines(None));
        view
    }

    /// The samples per pixel it draws with.
    pub fn msaa(&self) -> u32 {
        self.msaa
    }

    /// Show these rays (`None`: none read) with these settings and this
    /// irradiance plane (the TM-25 panel's). True when the picture changes.
    pub fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rays: Option<&Arc<LoadedRays>>,
        settings: &ViewSettings,
        plane: Option<&Arc<IrradianceGrid>>,
    ) -> bool {
        let shown = Shown {
            rays: rays.map(|r| Arc::as_ptr(r) as usize),
            // (the camera reset and the camera view's own settings do not
            // change these layers)
            settings: ViewSettings {
                reset_camera: 0,
                show_camera_view: false,
                camera_cone_deg: 0.0,
                luminance_pixel_mm: 0.0,
                ..settings.clone()
            },
            plane: plane
                .filter(|_| settings.show_plane)
                .map(|p| Arc::as_ptr(p) as usize),
        };
        let camera_changed = settings.show_camera_view != self.settings.show_camera_view
            || settings.camera_cone_deg != self.settings.camera_cone_deg;
        self.settings = settings.clone();
        if self.shown.as_ref() == Some(&shown) {
            return camera_changed;
        }
        let before = self.shown.replace(shown.clone());
        let same_rays = before.as_ref().map(|b| b.rays) == Some(shown.rays);
        let same_lines = same_rays
            && before.as_ref().is_some_and(|b| {
                let (a, b) = (&b.settings, &shown.settings);
                a.display_count == b.display_count
                    && a.ray_length_mm == b.ray_length_mm
                    && a.show_rays == b.show_rays
                    && a.show_points == b.show_points
                    && a.point_size_mm == b.point_size_mm
                    && a.color_mode == b.color_mode
            });
        let same_solid = same_rays
            && before.as_ref().is_some_and(|b| {
                b.settings.show_solid == shown.settings.show_solid
                    && b.settings.solid_scale_mm == shown.settings.solid_scale_mm
            });
        self.rays = rays.cloned();
        let l = self.rays.clone();
        if !same_lines {
            match &l {
                Some(l) => {
                    let (rays, points) = ray_lines(l, settings);
                    self.rays_layer.set(device, "tm25 rays", &rays);
                    self.points.set(device, "tm25 points", &points);
                }
                None => {
                    self.rays_layer.clear();
                    self.points.clear();
                }
            }
            self.seen_for = None;
        }
        if !same_rays {
            self.gizmos
                .set(device, "tm25 gizmos", &gizmo_lines(l.as_deref()));
        }
        if !same_solid {
            self.solid = l.as_ref().filter(|_| settings.show_solid).and_then(|l| {
                let (vertices, indices) = solid_mesh(l, settings.solid_scale_mm);
                (!indices.is_empty()).then(|| Solid {
                    vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("tm25 solid"),
                        contents: bytemuck::cast_slice(&vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("tm25 solid indices"),
                        contents: bytemuck::cast_slice(&indices),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                    count: indices.len() as u32,
                })
            });
        }
        if before.as_ref().map(|b| b.plane) != Some(shown.plane) {
            self.plane = plane
                .filter(|_| settings.show_plane && l.is_some())
                .map(|g| self.plane_of(device, queue, g));
        }
        true
    }

    /// The plane's picture on the GPU.
    fn plane_of(&self, device: &wgpu::Device, queue: &wgpu::Queue, g: &IrradianceGrid) -> Plane {
        let n = g.n as u32;
        let size = wgpu::Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tm25 plane"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &g.to_rgba(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * n),
                rows_per_image: Some(n),
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tm25 plane bg"),
            layout: &self.plane_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Plane {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tm25 plane quad"),
                contents: bytemuck::cast_slice(&plane_quad(g)),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            group,
            _texture: texture,
        }
    }

    /// The yellow crosses for this camera (camera view on), made anew when
    /// it turned by more than half a degree.
    fn follow_camera(&mut self, device: &wgpu::Device, camera: &RayCamera) {
        let Some(l) = self.rays.clone().filter(|_| self.settings.show_camera_view) else {
            if self.seen_for.take().is_some() {
                self.seen.clear();
            }
            return;
        };
        let v = camera.towards_tm25();
        let (cone, _) = self.settings.camera_cone_and_pixel();
        let id = Some(Arc::as_ptr(&l) as usize);
        let moved = match self.seen_for {
            Some((d, c, count, rays)) => {
                d[0] * v[0] + d[1] * v[1] + d[2] * v[2] < 0.5f32.to_radians().cos()
                    || (c - cone).abs() > 1e-3
                    || count != self.settings.display_count
                    || rays != id
            }
            None => true,
        };
        if moved {
            self.seen_for = Some((v, cone, self.settings.display_count, id));
            self.seen
                .set(device, "tm25 seen", &seen_lines(&l, &self.settings, v));
        }
    }

    /// The depth (and multisampled) textures for this size.
    fn targets(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = |label: &str, format: wgpu::TextureFormat| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: self.msaa,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        self.targets = Some(Targets {
            size,
            depth: texture("tm25 depth", DEPTH),
            msaa: (self.msaa > 1).then(|| texture("tm25 msaa", self.format)),
        });
    }

    /// Draw into `target` (`size` pixels) as `camera` sees it.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        size: [u32; 2],
        camera: &RayCamera,
    ) {
        let size = [size[0].max(1), size[1].max(1)];
        self.follow_camera(device, camera);
        self.targets(device, size);
        let vp = camera.view_proj(size[0] as f32 / size[1] as f32);
        // light from over the camera's shoulder
        let light =
            (camera.eye() - camera.target + Vec3::Y * camera.distance * 0.6).normalize_or(Vec3::Y);
        queue.write_buffer(
            &self.frame,
            0,
            bytemuck::bytes_of(&Frame {
                view_proj: vp.to_cols_array_2d(),
                light: [light.x, light.y, light.z, 0.0],
            }),
        );
        let targets = self.targets.as_ref().expect("made above");
        let (view, resolve) = match &targets.msaa {
            Some(msaa) => (msaa, Some(target)),
            None => (target, None),
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("tm25 rays"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tm25 rays"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(BACKGROUND),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            // the solid first: it writes the depth the rest is tested against
            if let Some(s) = &self.solid {
                pass.set_pipeline(&self.solid_pipe);
                pass.set_vertex_buffer(0, s.vertices.slice(..));
                pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..s.count, 0, 0..1);
            }
            if let Some(p) = &self.plane {
                pass.set_pipeline(&self.plane_pipe);
                pass.set_bind_group(1, &p.group, &[]);
                pass.set_vertex_buffer(0, p.vertices.slice(..));
                pass.draw(0..6, 0..1);
            }
            for (layer, pipe) in [
                (&self.gizmos, &self.lines_blend),
                (&self.rays_layer, &self.lines_add),
                (&self.points, &self.lines_add),
                (&self.seen, &self.lines_add),
            ] {
                if let Some(buffer) = &layer.buffer {
                    pass.set_pipeline(pipe);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..layer.count, 0..1);
                }
            }
        }
        queue.submit(Some(encoder.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> LoadedRays {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../eulumdat-app/demo/two_colours.TM25RAY");
        let bytes = std::fs::read(path).expect("the app's sample ray file");
        viewer::read_rays(
            bytes.as_slice(),
            "two_colours.TM25RAY",
            Some(bytes.len() as u64),
            viewer::DEFAULT_KEEP,
            |_, _| true,
        )
        .expect("read")
    }

    #[test]
    fn the_camera_turns_and_sees_along_the_axis_from_below() {
        let l = sample();
        let mut c = RayCamera::home(&l);
        assert!((c.target - centre(&l)).length() < 1e-6);
        // straight below the source: the camera sees along the emission axis
        c.pitch = -1.5;
        let v = c.towards_tm25();
        assert!(v[2] > 0.99, "{v:?}");
        c.orbit(100.0, 0.0);
        assert!((c.yaw - (0.7 - 0.5)).abs() < 1e-6);
        c.zoom(0.5);
        assert!((c.distance - l.extent_mm() * 2.0).abs() < 1e-4);
        let vp = c.view_proj(1.5);
        // the target is in the middle of the picture
        let p = vp * c.target.extend(1.0);
        assert!((p.x / p.w).abs() < 1e-4 && (p.y / p.w).abs() < 1e-4);
    }

    #[test]
    fn the_layers_as_the_settings_ask() {
        let l = sample();
        let s = ViewSettings::default();
        let (rays, points) = ray_lines(&l, &s);
        assert_eq!(rays.len(), 2000 * 2);
        assert_eq!(points.len(), 2000 * 6);
        // a ray fades out along its length
        assert!(rays[0].color[3] > 0.0 && rays[1].color[3] == 0.0);
        let off = ViewSettings {
            show_rays: false,
            show_points: false,
            ..s.clone()
        };
        let (rays, points) = ray_lines(&l, &off);
        assert!(rays.is_empty() && points.is_empty());
        // the solid: 72 × 73 points, finite, around the source
        let (vertices, indices) = solid_mesh(&l, 8.0);
        assert_eq!(vertices.len(), 72 * 73);
        assert_eq!(indices.len(), 72 * 72 * 6);
        assert!(vertices
            .iter()
            .all(|v| v.pos.iter().chain(&v.normal).all(|x| x.is_finite())));
        // the camera view: from straight below, rays head its way
        let below = viewer::direction(0.0, 0.0);
        assert!(!seen_lines(&l, &s, below).is_empty());
        // the box and the bar with a file, the axes without
        assert_eq!(gizmo_lines(None).len(), 6);
        assert!(gizmo_lines(Some(&l)).len() > 6 + 24);
    }

    /// Drawn on a real GPU (skipped without one): the rays brighten the
    /// picture, the background stays dark around them; the solid and the
    /// plane add to it; with one sample and with four.
    #[test]
    #[cfg(feature = "native")]
    fn drawn_on_the_gpu() {
        let Some((device, queue)) = gpu() else {
            return;
        };
        let l = Arc::new(sample());
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let (w, h) = (320u32, 200u32);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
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
        let all = (w * h) as usize;
        // (the background: about 13 / 15 / 20 once sRGB-encoded)
        let dark = |pixels: &[u8]| {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] < 30 && p[1] < 30 && p[2] < 30)
                .count()
        };
        for msaa in [1, 4] {
            let mut view = RayView::new(&device, format, msaa);
            let plain = ViewSettings::default();
            assert!(view.show(&device, &queue, Some(&l), &plain, None));
            // the same again changes nothing
            assert!(!view.show(&device, &queue, Some(&l), &plain, None));
            let camera = RayCamera::home(&l);
            view.render(&device, &queue, &target, [w, h], &camera);
            let pixels = read_back(&device, &queue, &texture, w, h);
            let lit = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 120)
                .count();
            let rays_only = dark(&pixels);
            assert!(lit > all / 200, "msaa {msaa}: {lit} lit of {all}");
            assert!(
                rays_only > all / 2,
                "msaa {msaa}: {rays_only} dark of {all}"
            );
            // the solid and the plane cover more of it
            let more = ViewSettings {
                show_solid: true,
                show_plane: true,
                plane_z_mm: 2.0,
                ..plain
            };
            let plane = more.irradiance(&l).map(Arc::new);
            assert!(view.show(&device, &queue, Some(&l), &more, plane.as_ref()));
            view.render(&device, &queue, &target, [w, h], &camera);
            let pixels = read_back(&device, &queue, &texture, w, h);
            assert!(dark(&pixels) < rays_only / 2, "msaa {msaa}");
            // nothing read: the background only
            assert!(view.show(&device, &queue, None, &plain, None));
            view.render(&device, &queue, &target, [w, h], &RayCamera::default());
            let pixels = read_back(&device, &queue, &texture, w, h);
            assert!(dark(&pixels) > all * 99 / 100, "msaa {msaa}");
        }
    }

    #[cfg(feature = "native")]
    fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        if crate::is_software_adapter(&adapter.get_info()) {
            return None;
        }
        pollster::block_on(adapter.request_device(&Default::default())).ok()
    }

    #[cfg(feature = "native")]
    fn read_back(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        w: u32,
        h: u32,
    ) -> Vec<u8> {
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
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let start = (y * row) as usize;
            out.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
        out
    }
}
