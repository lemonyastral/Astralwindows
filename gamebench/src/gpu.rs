//! Everything that talks to the graphics card.

use crate::pack::{self, Pack};
use crate::scene::{Bit, Camera, Inst, Light, Scene, Thing, SIGNS};
use crate::text::Pen;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};
use wgpu::util::DeviceExt;

pub const MAX_THINGS: usize = 13000;
pub const MAX_LIGHTS: usize = 256;
pub const MAX_BITS: usize = 12000;
const RAIN: u32 = 16000;
const BLOOM: usize = 7;
const VERTEX: [wgpu::VertexAttribute; 4] = [
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 12, shader_location: 1 },
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 16, shader_location: 2 },
    wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 32, shader_location: 3 },
];
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: Mat4,
    inv_view_proj: Mat4,
    prev_view_proj: Mat4,
    cam: Vec3,
    time: f32,
    right: Vec3,
    frame: u32,
    up: Vec3,
    lights: u32,
    res: Vec2,
    jitter: Vec2,
    blast: Vec3,
    blast_age: f32,
    prev_cam: Vec3,
    particles: u32,
    rays: f32,
    spare: f32,
    rain: f32,
    reset: f32,
    sun: Vec3,
    day: f32,
    sun_color: Vec3,
    emit: f32,
}

enum Slot<'a> {
    Tex(&'a wgpu::TextureView),
    Depth(&'a wgpu::TextureView),
    Uniform(&'a wgpu::Buffer),
    Storage(&'a wgpu::Buffer),
    StoreTex(&'a wgpu::TextureView),
}

fn group(d: &wgpu::Device, slots: &[Slot]) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    let all = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let entries: Vec<_> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let tex = |sample_type| wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
            let buf = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
            let (visibility, ty) = match s {
                Slot::Tex(_) => (all | wgpu::ShaderStages::COMPUTE, tex(wgpu::TextureSampleType::Float { filterable: true })),
                Slot::Depth(_) => (all, tex(wgpu::TextureSampleType::Depth)),
                Slot::Uniform(_) => (all | wgpu::ShaderStages::COMPUTE, buf(wgpu::BufferBindingType::Uniform)),
                Slot::Storage(_) => (all, buf(wgpu::BufferBindingType::Storage { read_only: true })),
                Slot::StoreTex(_) => (
                    wgpu::ShaderStages::COMPUTE,
                    wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba8Unorm, view_dimension: wgpu::TextureViewDimension::D2 },
                ),
            };
            wgpu::BindGroupLayoutEntry { binding: i as u32, visibility, ty, count: None }
        })
        .collect();
    let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
    let entries: Vec<_> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: match s {
                Slot::Tex(t) | Slot::Depth(t) | Slot::StoreTex(t) => wgpu::BindingResource::TextureView(t),
                Slot::Uniform(b) | Slot::Storage(b) => b.as_entire_binding(),
            },
        })
        .collect();
    let g = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &entries });
    (layout, g)
}

fn target(d: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::TextureView {
    d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        texture_binding_view_dimension: None, view_formats: &[],
    })
    .create_view(&Default::default())
}

fn color(view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })
}

const CLEAR: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);

struct Pass {
    pipe: wgpu::RenderPipeline,
    groups: Vec<wgpu::BindGroup>,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    pub ray_tracing: bool,
    pub res: (u32, u32),
    rays: u32,
    globals: wgpu::Buffer,
    lights: wgpu::Buffer,
    insts: wgpu::Buffer,
    bits: wgpu::Buffer,
    verts: wgpu::Buffer,
    idx: wgpu::Buffer,
    ranges: Vec<(u32, u32, u32)>,
    blas: Vec<wgpu::Blas>,
    tlas: Option<wgpu::Tlas>,
    scene_group: wgpu::BindGroup,
    ray_group: Option<wgpu::BindGroup>,
    g: [wgpu::TextureView; 4],
    depth: wgpu::TextureView,
    lit: [wgpu::TextureView; 3],
    hist: [[wgpu::TextureView; 3]; 2],
    ping: [[wgpu::TextureView; 2]; 2],
    hdr: wgpu::TextureView,
    steady: [wgpu::TextureView; 2],
    bloom: Vec<wgpu::TextureView>,
    gbuffer: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    light: Pass,
    blend: Pass,
    smooth: Pass,
    compose: Pass,
    particles: Pass,
    taa: Pass,
    down: Pass,
    up: Pass,
    finish: Pass,
    hud: wgpu::RenderPipeline,
    overlay: Option<Overlay>,
    prev: Option<(Mat4, Vec3, Vec<Mat4>)>,
    pub frame: u32,
    sun_at: f32,
}

pub struct Setup {
    pub res: (u32, u32),
    pub material: u32,
    /// Light rays per pixel for bounced light and for reflections.
    pub rays: u32,
    pub ray_tracing: bool,
    pub format: wgpu::TextureFormat,
}

pub fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
    d.backends = backends;
    #[cfg(windows)]
    {
        d.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::StaticDxc;
    }
    wgpu::Instance::new(d)
}

struct Overlay {
    tex: wgpu::Texture,
    place: wgpu::Buffer,
    bind: wgpu::BindGroup,
    size: (u32, u32),
    at: (u32, u32),
}

/// What one frame shows.
pub struct Show<'a> {
    pub t: f32,
    pub cam: Camera,
    pub calm: bool,
    /// Late afternoon sun instead of rain at night.
    pub day: bool,
    /// Loose things from the physics.
    pub extra: &'a [Thing],
    /// Multiplies the number of light rays.
    pub rays: u32,
}

impl Gpu {
    pub async fn new(adapter: &wgpu::Adapter, scene: &Scene, pack: &Pack, set: &Setup) -> Result<Gpu, String> {
        let have = adapter.features();
        let ray_tracing = set.ray_tracing && have.contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
        let mut features = wgpu::Features::empty();
        let mut limits = wgpu::Limits { max_storage_buffer_binding_size: adapter.limits().max_storage_buffer_binding_size.min(1 << 30), max_buffer_size: adapter.limits().max_buffer_size.min(1 << 30), max_sampled_textures_per_shader_stage: 24, ..Default::default() }.using_resolution(adapter.limits());
        if ray_tracing {
            features |= wgpu::Features::EXPERIMENTAL_RAY_QUERY;
            limits = limits.using_minimum_supported_acceleration_structure_values();
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: features,
                required_limits: limits,
                default_queue: Default::default(),
                // SAFETY: ray tracing is still marked as experimental in the library.
                experimental_features: if ray_tracing { unsafe { wgpu::ExperimentalFeatures::enabled() } } else { wgpu::ExperimentalFeatures::disabled() },
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| format!("The graphics card could not be started: {e}"))?;
        let d = &device;
        let (w, h) = set.res;

        // Shapes.
        let (mut verts, mut idx, mut ranges) = (Vec::new(), Vec::<u32>::new(), Vec::new());
        for m in &scene.meshes {
            ranges.push((idx.len() as u32, m.i.len() as u32, verts.len() as u32));
            verts.extend_from_slice(&m.v);
            idx.extend_from_slice(&m.i);
        }
        use wgpu::BufferUsages as U;
        let rt = if ray_tracing { U::BLAS_INPUT } else { U::empty() };
        let verts = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("points"), contents: bytemuck::cast_slice(&verts), usage: U::VERTEX | U::STORAGE | rt });
        let idx = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("triangles"), contents: bytemuck::cast_slice(&idx), usage: U::INDEX | U::STORAGE | rt });
        let buf = |label, size: usize, usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | U::COPY_DST, mapped_at_creation: false });
        let globals = buf("frame", size_of::<Globals>(), U::UNIFORM);
        let lights = buf("lights", MAX_LIGHTS * size_of::<Light>(), U::STORAGE);
        let insts = buf("things", MAX_THINGS * size_of::<Inst>(), U::STORAGE);
        let bits = buf("particles", MAX_BITS * size_of::<Bit>(), U::STORAGE);

        let (mat_a, mat_b) = bake(d, &queue, set.material);
        let signs = signs(d, &queue);
        let (pack_a, pack_b) = pictures(d, &queue, pack, set.material.min(2048), false)?;
        let (small_a, small_b) = pictures(d, &queue, pack, set.material.min(1024), true)?;
        let sky = pack.sky();
        let sky_photo = d
            .create_texture_with_data(
                &queue,
                &wgpu::TextureDescriptor {
                    label: Some("sky"),
                    size: wgpu::Extent3d { width: sky.size[0], height: sky.size[1], depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: HDR,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    texture_binding_view_dimension: None,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                sky.data,
            )
            .create_view(&Default::default());
        let sun_at = sky.sun[0];
        let mats = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("materials"), contents: bytemuck::cast_slice(&pack.materials()), usage: U::STORAGE });
        let sampler = |address, aniso| {
            d.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: aniso,
                ..Default::default()
            })
        };
        let (samp, clampy) = (sampler(wgpu::AddressMode::Repeat, 8), sampler(wgpu::AddressMode::ClampToEdge, 1));

        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let e = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: vf, ty, count: None };
        let ro = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let arr = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false };
        let smp = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let scene_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[e(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }), e(1, ro), e(2, ro), e(3, ro), e(4, ro), e(5, arr), e(6, arr), e(7, arr), e(8, smp), e(9, smp), e(10, ro), e(11, arr), e(12, arr), e(13, arr), e(14, arr), e(15, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false })],
        });
        let r = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let scene_group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &scene_layout,
            entries: &[
                r(0, globals.as_entire_binding()),
                r(1, lights.as_entire_binding()),
                r(2, insts.as_entire_binding()),
                r(3, verts.as_entire_binding()),
                r(4, idx.as_entire_binding()),
                r(5, wgpu::BindingResource::TextureView(&mat_a)),
                r(6, wgpu::BindingResource::TextureView(&mat_b)),
                r(7, wgpu::BindingResource::TextureView(&signs)),
                r(8, wgpu::BindingResource::Sampler(&samp)),
                r(9, wgpu::BindingResource::Sampler(&clampy)),
                r(10, mats.as_entire_binding()),
                r(11, wgpu::BindingResource::TextureView(&pack_a)),
                r(12, wgpu::BindingResource::TextureView(&pack_b)),
                r(13, wgpu::BindingResource::TextureView(&small_a)),
                r(14, wgpu::BindingResource::TextureView(&small_b)),
                r(15, wgpu::BindingResource::TextureView(&sky_photo)),
            ],
        });

        // Ray tracing: one tree per shape, and one over all of them that is rebuilt every frame.
        let (mut blas, mut tlas, mut ray_layout, mut ray_group) = (Vec::new(), None, None, None);
        if ray_tracing {
            let sizes: Vec<_> = scene
                .meshes
                .iter()
                .map(|m| wgpu::BlasTriangleGeometrySizeDescriptor {
                    vertex_format: wgpu::VertexFormat::Float32x3,
                    vertex_count: m.v.len() as u32,
                    index_format: Some(wgpu::IndexFormat::Uint32),
                    index_count: Some(m.i.len() as u32),
                    flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
                })
                .collect();
            for s in &sizes {
                blas.push(d.create_blas(
                    &wgpu::CreateBlasDescriptor { label: None, flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build },
                    wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![s.clone()] },
                ));
            }
            let builds: Vec<_> = sizes
                .iter()
                .zip(&blas)
                .zip(&ranges)
                .map(|((size, blas), r)| wgpu::BlasBuildEntry {
                    blas,
                    geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                        size,
                        vertex_buffer: &verts,
                        first_vertex: r.2,
                        vertex_stride: 48,
                        index_buffer: Some(&idx),
                        first_index: Some(r.0),
                        transform_buffer: None,
                        transform_buffer_offset: None,
                    }]),
                })
                .collect();
            let mut enc = d.create_command_encoder(&Default::default());
            enc.build_acceleration_structures(builds.iter(), std::iter::empty());
            queue.submit([enc.finish()]);
            let t = d.create_tlas(&wgpu::CreateTlasDescriptor { label: None, flags: wgpu::AccelerationStructureFlags::PREFER_FAST_BUILD, update_mode: wgpu::AccelerationStructureUpdateMode::Build, max_instances: MAX_THINGS as u32 });
            let l = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[e(0, wgpu::BindingType::AccelerationStructure { vertex_return: false })] });
            ray_group = Some(d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &l, entries: &[r(0, t.as_binding())] }));
            ray_layout = Some(l);
            tlas = Some(t);
        }

        // Pictures in between.
        let t = |f| target(d, w, h, f);
        let g = [t(wgpu::TextureFormat::Rgba8Unorm), t(HDR), t(HDR), t(HDR)];
        let depth = t(wgpu::TextureFormat::Depth32Float);
        let lit = [t(HDR), t(HDR), t(HDR)];
        let hist = [0; 2].map(|_| [t(HDR), t(HDR), t(wgpu::TextureFormat::R16Float)]);
        let ping = [0; 2].map(|_| [t(HDR), t(HDR)]);
        let hdr = t(HDR);
        let steady = [t(HDR), t(HDR)];
        let bloom: Vec<_> = (1..=BLOOM as u32).map(|i| target(d, w >> i, h >> i, HDR)).collect();

        // Shaders.
        let common = include_str!("shaders/common.wgsl");
        let module = |label: &str, body: &str, head: &str| d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(format!("{head}{common}\n{body}").into()) });
        let trace = if ray_tracing { include_str!("shaders/trace_rt.wgsl") } else { include_str!("shaders/trace_screen.wgsl") };
        let light_src = format!("{}\n{trace}", include_str!("shaders/light.wgsl"));
        let m_g = module("shapes", include_str!("shaders/gbuffer.wgsl"), "");
        let m_light = module("light", &light_src, if ray_tracing { "enable wgpu_ray_query;\n" } else { "" });
        let m_den = module("denoise", include_str!("shaders/denoise.wgsl"), "");
        let m_comp = module("compose", include_str!("shaders/compose.wgsl"), "");
        let m_part = module("particles", include_str!("shaders/particles.wgsl"), "");
        let m_post = module("post", include_str!("shaders/post.wgsl"), "");
        let m_hud = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("numbers"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/hud.wgsl").into()) });

        let pipe = |label: &str, module: &wgpu::ShaderModule, frag: &str, layouts: &[Option<&wgpu::BindGroupLayout>], targets: &[wgpu::TextureFormat], blend: Option<wgpu::BlendState>| {
            let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: layouts, immediate_size: 0 });
            let targets: Vec<_> = targets.iter().map(|&format| Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })).collect();
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module, entry_point: Some(frag), compilation_options: Default::default(), targets: &targets }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let gbuffer = {
            let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&scene_layout)], immediate_size: 0 });
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("shapes"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &m_g,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: &VERTEX })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &m_g,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into()), Some(HDR.into()), Some(HDR.into()), Some(HDR.into())],
                }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Greater), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        use Slot::*;
        let s0 = Some(&scene_layout);
        let r16 = wgpu::TextureFormat::R16Float;

        let (l, gr) = group(d, &[Tex(&g[0]), Tex(&g[1]), Tex(&g[2]), Tex(&g[3]), Depth(&depth)]);
        let mut lit_layouts = vec![s0, Some(&l)];
        if ray_tracing {
            lit_layouts.push(ray_layout.as_ref());
        }
        let glass = {
            let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &lit_layouts, immediate_size: 0 });
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("glass"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &m_light, entry_point: Some("vs_glass"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: &VERTEX })] },
                fragment: Some(wgpu::FragmentState { module: &m_light, entry_point: Some("fs_glass"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: HDR, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(false), depth_compare: Some(wgpu::CompareFunction::Greater), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let light = Pass { pipe: pipe("light", &m_light, "fs", &lit_layouts, &[HDR; 3], None), groups: vec![gr] };

        let step = |v: f32| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&[v, 0.0, 0.0, 0.0]), usage: U::UNIFORM });
        let steps = [1.0, 2.0, 4.0, 8.0].map(step);
        // [i]: reads the history that frame i did not write.
        let den = |a: &wgpu::TextureView, b: &wgpu::TextureView, old: &[wgpu::TextureView; 3], s: &wgpu::Buffer| group(d, &[Tex(a), Tex(b), Tex(&g[1]), Tex(&g[3]), Tex(&old[0]), Tex(&old[1]), Tex(&old[2]), Uniform(s)]);
        let two: Vec<_> = (0..2).map(|i| den(&lit[1], &lit[2], &hist[1 - i], &steps[0])).collect();
        let blend = Pass { pipe: pipe("earlier frames", &m_den, "blend", &[s0, Some(&two[0].0)], &[HDR, HDR, r16], None), groups: two.iter().map(|x| x.1.clone()).collect() };
        let mut gs = Vec::new();
        for i in 0..2 {
            // hist[i] -> ping0 -> ping1 -> ping0 -> ping1. The unused old pictures must not be the ones being written.
            gs.push(den(&hist[i][0], &hist[i][1], &hist[1 - i], &steps[0]).1);
            gs.push(den(&ping[0][0], &ping[0][1], &hist[1 - i], &steps[1]).1);
            gs.push(den(&ping[1][0], &ping[1][1], &hist[1 - i], &steps[2]).1);
            gs.push(den(&ping[0][0], &ping[0][1], &hist[1 - i], &steps[3]).1);
        }
        let smooth = Pass { pipe: pipe("smooth", &m_den, "smooth_", &[s0, Some(&two[0].0)], &[HDR, HDR], None), groups: gs };

        let (l, gr) = group(d, &[Tex(&g[0]), Tex(&g[1]), Tex(&g[2]), Tex(&g[3]), Depth(&depth), Tex(&lit[0]), Tex(&ping[1][0]), Tex(&ping[1][1])]);
        let compose = Pass { pipe: pipe("compose", &m_comp, "fs", &[s0, Some(&l)], &[HDR], None), groups: vec![gr] };
        let (l, gr) = group(d, &[Storage(&bits), Tex(&g[3])]);
        let particles = Pass { pipe: pipe("particles", &m_part, "fs", &[s0, Some(&l)], &[HDR], Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)), groups: vec![gr] };

        let post = |a: &wgpu::TextureView, b: &wgpu::TextureView| group(d, &[Tex(a), Tex(b), Tex(&g[3])]);
        let two: Vec<_> = (0..2).map(|i| post(&hdr, &steady[1 - i])).collect();
        let pl = &two[0].0;
        let taa = Pass { pipe: pipe("steady", &m_post, "steady", &[s0, Some(pl)], &[HDR], None), groups: two.iter().map(|x| x.1.clone()).collect() };
        let mut gs: Vec<_> = (0..2).map(|i| post(&steady[i], &hdr).1).collect();
        gs.extend((0..BLOOM - 1).map(|i| post(&bloom[i], &hdr).1));
        let down = Pass { pipe: pipe("glow down", &m_post, "down", &[s0, Some(pl)], &[HDR], None), groups: gs };
        let mix = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Constant, dst_factor: wgpu::BlendFactor::OneMinusConstant, operation: wgpu::BlendOperation::Add };
        let up = Pass { pipe: pipe("glow up", &m_post, "up", &[s0, Some(pl)], &[HDR], Some(wgpu::BlendState { color: mix, alpha: mix })), groups: (1..BLOOM).map(|i| post(&bloom[i], &hdr).1).collect() };
        let finish = Pass { pipe: pipe("film", &m_post, "finish", &[s0, Some(pl)], &[set.format], None), groups: (0..2).map(|i| post(&steady[i], &bloom[0]).1).collect() };

        let empty = target(d, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        let (l, _) = group(d, &[Tex(&empty), Uniform(&steps[0])]);
        let hud = pipe("numbers", &m_hud, "fs", &[Some(&l)], &[set.format], Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));

        Ok(Gpu {
            info: adapter.get_info(),
            ray_tracing,
            res: set.res,
            rays: set.rays,
            globals, lights, insts, bits, verts, idx, ranges, blas, tlas, scene_group, ray_group, g, depth, lit, hist, ping, hdr, steady, bloom,
            gbuffer, glass, light, blend, smooth, compose, particles, taa, down, up, finish, hud,
            overlay: None,
            prev: None,
            frame: 0,
            sun_at,
            device,
            queue,
        })
    }

    /// Lays a picture over the 3D picture, with its upper left corner at `x`, `y`.
    pub fn overlay(&mut self, x: u32, y: u32, (w, h, px): (usize, usize, Vec<u8>)) {
        let (w, h) = (w as u32, h as u32);
        let d = &self.device;
        if self.overlay.as_ref().is_none_or(|o| o.size != (w, h)) {
            let tex = d.create_texture(&wgpu::TextureDescriptor {
                label: Some("numbers"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                texture_binding_view_dimension: None,
                view_formats: &[],
            });
            let place = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let (_, bind) = group(d, &[Slot::Tex(&tex.create_view(&Default::default())), Slot::Uniform(&place)]);
            self.overlay = Some(Overlay { tex, place, bind, size: (w, h), at: (x, y) });
        }
        let Some(o) = &mut self.overlay else { return };
        o.at = (x, y);
        self.queue.write_buffer(&o.place, 0, bytemuck::cast_slice(&[x as f32, y as f32, 0.0, 0.0]));
        self.queue.write_texture(
            o.tex.as_image_copy(),
            &px,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    pub fn no_overlay(&mut self) {
        self.overlay = None;
    }

    /// Forget earlier frames, for a jump to another moment.
    pub fn cut(&mut self) {
        self.prev = None;
    }

    pub fn render(&mut self, scene: &Scene, show: Show, out: &wgpu::TextureView, out_res: (u32, u32)) {
        let t = show.t;
        let mut m = scene.at(t, show.calm);
        // Loose things come first, so that each keeps its place in the list from one frame to the next.
        if !show.extra.is_empty() {
            m.things = show.extra.iter().chain(&m.things).copied().collect();
        }
        let cam = show.cam;
        let (w, h) = self.res;
        let view = Mat4::look_at_rh(cam.pos, cam.look, Vec3::Y);
        let proj = Mat4::perspective_infinite_reverse_rh(cam.fov.to_radians() * 0.78, w as f32 / h as f32, 0.08);
        let vp = proj * view;
        let halton = |mut i: u32, b: u32| {
            let (mut f, mut r) = (1.0, 0.0);
            while i > 0 {
                f /= b as f32;
                r += f * (i % b) as f32;
                i /= b;
            }
            r
        };
        let j = self.frame % 16 + 1;
        let jitter = Vec2::new((halton(j, 2) * 2.0 - 1.0) / w as f32, (halton(j, 3) * 2.0 - 1.0) / h as f32);

        // The same shape is drawn in one go, so sort by shape. Sorting is stable: things that stay keep their place.
        m.things.truncate(MAX_THINGS);
        m.lights.truncate(MAX_LIGHTS);
        m.bits.truncate(MAX_BITS);
        let right = view.row(0).truncate();
        let fwd = (cam.look - cam.pos).normalize();
        m.bits.sort_by(|a, b| (b.pos - cam.pos).dot(fwd).total_cmp(&(a.pos - cam.pos).dot(fwd)));
        let now: Vec<Mat4> = m.things.iter().map(|x| x.at).collect();
        let mut order: Vec<usize> = (0..m.things.len()).collect();
        order.sort_by_key(|&i| m.things[i].mesh);
        let reset = self.prev.is_none();
        let (pvp, pcam) = self.prev.as_ref().map(|p| (p.0, p.1)).unwrap_or((vp, cam.pos));
        let insts: Vec<Inst> = order
            .iter()
            .map(|&i| {
                let x = &m.things[i];
                let r = self.ranges[x.mesh];
                // Something that suddenly moved far is another thing in the same place in the list.
                let prev = self.prev.as_ref().and_then(|p| p.2.get(i)).filter(|p| p.w_axis.distance(x.at.w_axis) < 2.0).copied().unwrap_or(x.at);
                Inst { model: x.at, prev, color: x.color, glow: x.glow, layer: x.layer, first_index: r.0, base_vertex: r.2 }
            })
            .collect();
        let sun = Vec3::new(0.12, 0.5, 0.86).normalize();
        if show.day {
            // Street lamps are off, and signs cannot compete with the sun.
            let n = scene.fixed_lights();
            let mut i = 0;
            m.lights.retain_mut(|l| {
                i += 1;
                if i > n {
                    l.color *= if l.radius < 18.0 { 0.1 } else { 0.6 };
                    return true;
                }
                if l.kind == 0 {
                    return true;
                }
                l.color *= 0.3;
                l.kind != 1
            });
        }
        let gl = Globals {
            view_proj: vp,
            inv_view_proj: vp.inverse(),
            prev_view_proj: pvp,
            cam: cam.pos,
            time: t,
            right,
            frame: self.frame,
            up: view.row(1).truncate(),
            lights: m.lights.len() as u32,
            res: Vec2::new(w as f32, h as f32),
            jitter,
            blast: m.blast,
            blast_age: m.blast_age,
            prev_cam: pcam,
            particles: m.bits.len() as u32,
            rays: (self.rays * show.rays) as f32,
            // Turns the photo so that its sun is where the light comes from.
            spare: self.sun_at - (sun.x.atan2(-sun.z) / std::f32::consts::TAU + 0.5) + 0.2,
            rain: if show.day { 0.0 } else { 1.0 },
            reset: reset as u32 as f32,
            sun,
            day: show.day as u32 as f32,
            sun_color: Vec3::new(1.0, 0.82, 0.58) * 3.4,
            emit: if show.day { 0.17 } else { 1.0 },
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&gl));
        self.queue.write_buffer(&self.lights, 0, bytemuck::cast_slice(&m.lights));
        self.queue.write_buffer(&self.insts, 0, bytemuck::cast_slice(&insts));
        self.queue.write_buffer(&self.bits, 0, bytemuck::cast_slice(&m.bits));

        let mut enc = self.device.create_command_encoder(&Default::default());
        if let Some(tlas) = &mut self.tlas {
            for (slot, &i) in order.iter().enumerate() {
                let x = &m.things[i];
                let a = x.at.transpose().to_cols_array();
                let mut tr = [0.0; 12];
                tr.copy_from_slice(&a[..12]);
                tlas[slot] = Some(wgpu::TlasInstance::new(&self.blas[x.mesh], tr, slot as u32, if x.solid { 3 } else { 2 }, 0, wgpu::AccelerationStructureInstanceFlags::empty()));
            }
            for slot in order.len()..self.prev.as_ref().map_or(0, |p| p.2.len()) {
                tlas[slot] = None;
            }
            enc.build_acceleration_structures(std::iter::empty(), std::iter::once(&*tlas));
        }

        let f = (self.frame & 1) as usize;
        let mut panes: Vec<(usize, u32, u32)> = vec![];
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shapes"),
                color_attachments: &[color(&self.g[0], CLEAR), color(&self.g[1], CLEAR), color(&self.g[2], CLEAR), color(&self.g[3], CLEAR)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_pipeline(&self.gbuffer);
            p.set_bind_group(0, Some(&self.scene_group), &[]);
            p.set_vertex_buffer(0, self.verts.slice(..));
            p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
            let mut a = 0;
            while a < order.len() {
                let mesh = m.things[order[a]].mesh;
                let b = a + order[a..].iter().take_while(|&&i| m.things[i].mesh == mesh).count();
                let r = self.ranges[mesh];
                if scene.glass.contains(&mesh) {
                    panes.push((mesh, a as u32, b as u32));
                    a = b;
                    continue;
                }
                p.draw_indexed(r.0..r.0 + r.1, r.2 as i32, a as u32..b as u32);
                a = b;
            }
        }
        let mut full = full_pass(&self.scene_group, &mut enc);
        let one = (3, 1);
        full(&self.light, 0, &[&self.lit[0], &self.lit[1], &self.lit[2]], self.ray_group.as_ref(), None, CLEAR, one);
        let hi = &self.hist[f];
        full(&self.blend, f, &[&hi[0], &hi[1], &hi[2]], None, None, CLEAR, one);
        for i in 0..4 {
            let to = &self.ping[i & 1];
            full(&self.smooth, f * 4 + i, &[&to[0], &to[1]], None, None, CLEAR, one);
        }
        full(&self.compose, 0, &[&self.hdr], None, None, CLEAR, one);
        drop(full);
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glass"),
                color_attachments: &[color(&self.hdr, wgpu::LoadOp::Load)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.depth, depth_ops: None, stencil_ops: None }),
                ..Default::default()
            });
            p.set_pipeline(&self.glass);
            p.set_bind_group(0, Some(&self.scene_group), &[]);
            p.set_bind_group(1, Some(&self.light.groups[0]), &[]);
            if let Some(r) = &self.ray_group {
                p.set_bind_group(2, Some(r), &[]);
            }
            p.set_vertex_buffer(0, self.verts.slice(..));
            p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
            for (mesh, a, b) in panes {
                let r = self.ranges[mesh];
                p.draw_indexed(r.0..r.0 + r.1, r.2 as i32, a..b);
            }
        }
        let mut full = full_pass(&self.scene_group, &mut enc);
        full(&self.particles, 0, &[&self.hdr], None, None, wgpu::LoadOp::Load, (6, m.bits.len() as u32 + RAIN));
        full(&self.taa, f, &[&self.steady[f]], None, None, CLEAR, one);
        for i in 0..BLOOM {
            full(&self.down, if i == 0 { f } else { i + 1 }, &[&self.bloom[i]], None, None, CLEAR, one);
        }
        for i in (1..BLOOM).rev() {
            full(&self.up, i - 1, &[&self.bloom[i - 1]], None, Some(0.62), wgpu::LoadOp::Load, one);
        }
        full(&self.finish, f, &[out], None, None, CLEAR, one);
        drop(full);
        if let Some(o) = &self.overlay {
            let (x, y) = (o.at.0.min(out_res.0), o.at.1.min(out_res.1));
            let (w, h) = (o.size.0.min(out_res.0 - x), o.size.1.min(out_res.1 - y));
            if w > 0 && h > 0 {
                let at = [color(out, wgpu::LoadOp::Load)];
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("numbers"), color_attachments: &at, ..Default::default() });
                p.set_scissor_rect(x, y, w, h);
                p.set_pipeline(&self.hud);
                p.set_bind_group(0, Some(&o.bind), &[]);
                p.draw(0..3, 0..1);
            }
        }
        self.queue.submit([enc.finish()]);
        self.prev = Some((vp, cam.pos, now));
        self.frame = self.frame.wrapping_add(1);
    }
}

type Load = wgpu::LoadOp<wgpu::Color>;

/// Draws one screen-sized step.
fn full_pass<'a>(scene: &'a wgpu::BindGroup, enc: &'a mut wgpu::CommandEncoder) -> impl FnMut(&Pass, usize, &[&wgpu::TextureView], Option<&wgpu::BindGroup>, Option<f64>, Load, (u32, u32)) + 'a {
    move |pass, group, views, ray, blend, load, count| {
        let at: Vec<_> = views.iter().map(|v| color(v, load)).collect();
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &at, ..Default::default() });
        p.set_pipeline(&pass.pipe);
        p.set_bind_group(0, Some(scene), &[]);
        p.set_bind_group(1, Some(&pass.groups[group]), &[]);
        if let Some(r) = ray {
            p.set_bind_group(2, Some(r), &[]);
        }
        if let Some(b) = blend {
            p.set_blend_constant(wgpu::Color { r: b, g: b, b, a: b });
        }
        p.draw(0..count.0, 0..count.1);
    }
}

/// The pictures from the pack. They are unpacked on all cores and sent one by one, so little memory is needed.
fn pictures(d: &wgpu::Device, q: &wgpu::Queue, pack: &Pack, size: u32, small: bool) -> Result<(wgpu::TextureView, wgpu::TextureView), String> {
    let list = &pack.textures(small);
    let n = list.len();
    let mips = size.ilog2() + 1;
    let make = |format| {
        d.create_texture(&wgpu::TextureDescriptor {
            label: Some("pictures"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: n.max(2) as u32 },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            texture_binding_view_dimension: None,
            view_formats: &[],
        })
    };
    let to = [make(wgpu::TextureFormat::Rgba8UnormSrgb), make(wgpu::TextureFormat::Rgba8Unorm)];
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<(usize, [Vec<Vec<u8>>; 2]), String>>(2);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(8) {
            let (tx, next) = (tx.clone(), &next);
            s.spawn(move || loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let r = pack.texture(list[i], size as usize).map(|p| {
                    (i, p.map(|top| {
                        let mut all = vec![top];
                        for m in 1..mips {
                            let next = pack::half(&all[m as usize - 1], (size >> (m - 1)) as usize);
                            all.push(next);
                        }
                        all
                    }))
                });
                if tx.send(r).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        for r in rx {
            let (i, two) = r?;
            for (t, all) in to.iter().zip(&two) {
                for (m, px) in all.iter().enumerate() {
                    let w = size >> m;
                    q.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: t, mip_level: m as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: i as u32 }, aspect: wgpu::TextureAspect::All },
                        px,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
                        wgpu::Extent3d { width: w, height: w, depth_or_array_layers: 1 },
                    );
                }
            }
            q.submit([]);
            d.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        }
        Ok::<(), String>(())
    })?;
    let all = wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() };
    Ok((to[0].create_view(&all), to[1].create_view(&all)))
}

fn material_array(d: &wgpu::Device, size: u32, mips: u32) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some("materials"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 6 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        texture_binding_view_dimension: None, view_formats: &[],
    })
}

/// Paints all materials on the graphics card, in pieces so that no single job takes too long.
fn bake(d: &wgpu::Device, q: &wgpu::Queue, size: u32) -> (wgpu::TextureView, wgpu::TextureView) {
    let mips = size.ilog2() + 1;
    let (a, b) = (material_array(d, size, mips), material_array(d, size, mips));
    let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("materials"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bake.wgsl").into()) });
    let view = |t: &wgpu::Texture, layer, mip| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: layer, array_layer_count: Some(1), base_mip_level: mip, mip_level_count: Some(1), ..Default::default() });
    let mut paint: Option<(wgpu::ComputePipeline, wgpu::ComputePipeline)> = None;
    for layer in 0..6u32 {
        for mip in 0..mips {
            let (oa, ob) = (view(&a, layer, mip), view(&b, layer, mip));
            let px = size >> mip;
            let above = mip.max(1) - 1;
            let (ia, ib) = if mip > 0 { (view(&a, layer, above), view(&b, layer, above)) } else { (view(&a, (layer + 1) % 6, 0), view(&b, (layer + 1) % 6, 0)) };
            let tile = 1024;
            let n = px.div_ceil(tile);
            for ty in 0..if mip == 0 { n } else { 1 } {
                for tx in 0..if mip == 0 { n } else { 1 } {
                    let what = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&[layer, px, tx * tile, ty * tile]), usage: wgpu::BufferUsages::UNIFORM });
                    let (l0, g0) = group(d, &[Slot::StoreTex(&oa), Slot::StoreTex(&ob), Slot::Uniform(&what)]);
                    let (l1, g1) = group(d, &[Slot::Tex(&ia), Slot::Tex(&ib)]);
                    let (p_bake, p_half) = paint.get_or_insert_with(|| {
                        let make = |entry, layouts: &[Option<&wgpu::BindGroupLayout>]| {
                            let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: layouts, immediate_size: 0 });
                            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: Some(&layout), module: &m, entry_point: Some(entry), compilation_options: Default::default(), cache: None })
                        };
                        (make("bake", &[Some(&l0)]), make("half", &[Some(&l0), Some(&l1)]))
                    });
                    let mut enc = d.create_command_encoder(&Default::default());
                    {
                        let mut p = enc.begin_compute_pass(&Default::default());
                        p.set_pipeline(if mip == 0 { p_bake } else { p_half });
                        p.set_bind_group(0, Some(&g0), &[]);
                        if mip > 0 {
                            p.set_bind_group(1, Some(&g1), &[]);
                        }
                        let k = if mip == 0 { px.min(tile) } else { px }.div_ceil(8);
                        p.dispatch_workgroups(k, k, 1);
                    }
                    q.submit([enc.finish()]);
                }
            }
        }
    }
    let all = wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), usage: Some(wgpu::TextureUsages::TEXTURE_BINDING), ..Default::default() };
    (a.create_view(&all), b.create_view(&all))
}

fn signs(d: &wgpu::Device, q: &wgpu::Queue) -> wgpu::TextureView {
    let (w, h) = (1024u32, 256u32);
    let pen = Pen::new();
    let data: Vec<u8> = SIGNS.iter().flat_map(|s| pen.sign(s, w as usize, h as usize)).collect();
    d.create_texture_with_data(
        q,
        &wgpu::TextureDescriptor {
            label: Some("signs"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: SIGNS.len() as u32 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            texture_binding_view_dimension: None, view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    )
    .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}
