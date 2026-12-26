//! Renderer for Vulkan and, on a Mac, Metal (through wgpu): shadows, HDR scene with 4x MSAA, bloom, tone mapping.
pub mod mesh;
pub mod scene;

use crate::sim::Sim;
use crate::world::{N, OCC_FIELD};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4, vec3};
use mesh::{M, Vert};
use wgpu::util::DeviceExt;

pub const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW: u32 = 3072;
const SHADOW_LIGHT: u32 = 2048;
const CHUNK: u32 = 64;
const MIPS: usize = 6;
/// Grass grows in five rings (four when drawing lightly) round the viewer, each twice as wide and half as dense as the last.
const RINGS: u32 = 5;
const TUFTS: u32 = 512 * 512;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub vp: Mat4,
    pub ivp: Mat4,
    pub sh: [Mat4; 3],
    pub cam: Vec4,
    pub focus: Vec4,
    pub sun: Vec4,
    pub sunc: Vec4,
    pub skyc: Vec4,
    pub horc: Vec4,
    pub ambg: Vec4,
    pub fog: Vec4,
    pub grass1: Vec4,
    pub grass2: Vec4,
    pub leaf1: Vec4,
    pub leaf2: Vec4,
    pub crop: Vec4,
    pub misc: Vec4,
    pub screen: Vec4,
    pub realms: [Vec4; 5],
    pub lights: [[Vec4; 2]; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Inst {
    pub p: Vec3,
    pub yaw: f32,
    pub s: Vec3,
    pub ph: f32,
    pub c1: [u8; 4],
    pub c2: [u8; 4],
    pub c3: [u8; 4],
    pub an: u32,
}

pub struct Scene {
    pub g: Globals,
    pub batches: Vec<Vec<Inst>>,
    pub puffs: Vec<[f32; 8]>,
    pub grass: bool,
}

/// Side planes of the view, for culling.
pub struct Frustum([Vec4; 5]);
impl Frustum {
    pub fn new(vp: &Mat4) -> Self {
        let (r0, r1, r3) = (vp.row(0), vp.row(1), vp.row(3));
        let n = |p: Vec4| p / p.truncate().length();
        Frustum([n(r3 + r0), n(r3 - r0), n(r3 + r1), n(r3 - r1), n(r3)])
    }
    pub fn sees(&self, c: Vec3, r: f32) -> bool {
        self.0.iter().all(|p| p.truncate().dot(c) + p.w > -r)
    }
}

struct Targets {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    hdr: wgpu::TextureView,
    mips: Vec<wgpu::TextureView>,
    bright: wgpu::BindGroup,
    down: Vec<wgpu::BindGroup>,
    up: Vec<wgpu::BindGroup>,
    last: wgpu::BindGroup,
}

struct Pipes {
    terrain: wgpu::RenderPipeline,
    terrain_sh: wgpu::RenderPipeline,
    obj: wgpu::RenderPipeline,
    obj_pre: wgpu::RenderPipeline,
    obj_sh: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
    sow: wgpu::ComputePipeline,
    water: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    puff: wgpu::RenderPipeline,
    weather: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    last: wgpu::RenderPipeline,
}

struct Growing {
    buf: wgpu::Buffer,
    cap: u64,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub egui: egui_wgpu::Renderer,
    pipes: Pipes,
    ubo: wgpu::Buffer,
    g0: wgpu::BindGroup,
    l_shadow: wgpu::BindGroupLayout,
    scmp: wgpu::Sampler,
    shadow_size: u32,
    g_shadow: wgpu::BindGroup,
    g_cascade: wgpu::BindGroup,
    g_sow: wgpu::BindGroup,
    g_tufts: wgpu::BindGroup,
    tuft_n: wgpu::Buffer,
    shadow_views: Vec<wgpu::TextureView>,
    height: wgpu::Texture,
    splat: wgpu::Texture,
    mesh_v: wgpu::Buffer,
    mesh_i: wgpu::Buffer,
    ranges: Vec<(u32, u32, i32)>,
    grid_v: wgpu::Buffer,
    grid_i: wgpu::Buffer,
    grid_lod: Vec<(u32, u32)>,
    chunk_buf: wgpu::Buffer,
    bounds: Vec<(f32, f32)>,
    water_v: wgpu::Buffer,
    water_i: wgpu::Buffer,
    water_n: u32,
    inst: Growing,
    puff: Growing,
    post_layout: wgpu::BindGroupLayout,
    samp: wgpu::Sampler,
    targets: Option<Targets>,
    /// How much of the screen's width and height the scenery is drawn at. The interface is always drawn in full.
    pub sharp: f32,
    /// Thinner grass and coarser shadows, for small graphics chips.
    pub light: bool,
}

/// The three shadow maps, and what the shaders need to read them.
fn shadow_maps(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, scmp: &wgpu::Sampler, size: u32) -> (Vec<wgpu::TextureView>, wgpu::BindGroup) {
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadows"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 3 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let views = (0..3).map(|k| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: k, array_layer_count: Some(1), ..Default::default() })).collect();
    let all = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&all) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(scmp) },
        ],
    });
    (views, group)
}

pub fn wgpu_instance() -> wgpu::Instance {
    let of = |backends| wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
    if cfg!(target_os = "macos") {
        return of(wgpu::Backends::METAL);
    }
    let inst = of(wgpu::Backends::VULKAN);
    // Some PCs have no Vulkan driver, but every one has DirectX 12.
    if cfg!(windows) && (std::env::args().any(|a| a == "--dx12") || inst.enumerate_adapters(wgpu::Backends::VULKAN).is_empty()) {
        return of(wgpu::Backends::DX12);
    }
    inst
}

impl Gpu {
    pub fn new(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> (Gpu, wgpu::Adapter) {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
        }))
        .expect("no graphics card with Vulkan, Metal or DirectX 12 found");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::INDIRECT_FIRST_INSTANCE,
            required_limits: wgpu::Limits { max_texture_dimension_2d: 8192, ..Default::default() },
            ..Default::default()
        }))
        .expect("graphics device");
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let post = device.create_shader_module(wgpu::include_wgsl!("post.wgsl"));

        // Models
        let (mut vs, mut is, mut ranges) = (vec![], vec![], vec![]);
        for &m in M::ALL {
            let b = mesh::build(m);
            ranges.push((is.len() as u32, b.i.len() as u32, vs.len() as i32));
            vs.extend(b.v);
            is.extend(b.i);
        }
        let buf = |d: &[u8], u| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: d, usage: u });
        let mesh_v = buf(bytemuck::cast_slice(&vs), wgpu::BufferUsages::VERTEX);
        let mesh_i = buf(bytemuck::cast_slice(&is), wgpu::BufferUsages::INDEX);

        // One terrain patch at four levels of detail, with skirts that hide the seams.
        let (mut gv, mut gi, mut grid_lod): (Vec<[u8; 4]>, Vec<u32>, Vec<(u32, u32)>) = (vec![], vec![], vec![]);
        for lod in 0..4 {
            let st = 1u32 << lod;
            let n = CHUNK / st;
            let base = gv.len() as u32;
            for z in 0..=n {
                for x in 0..=n {
                    gv.push([(x * st) as u8, (z * st) as u8, 0, 0]);
                }
            }
            let start = gi.len() as u32;
            let at = |x: u32, z: u32| base + z * (n + 1) + x;
            for z in 0..n {
                for x in 0..n {
                    let (a, b, c, d) = (at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1));
                    gi.extend([a, c, b, b, c, d]);
                }
            }
            for k in 0..n {
                for (p, q) in [((k + 1, 0), (k, 0)), ((k, n), (k + 1, n)), ((0, k), (0, k + 1)), ((n, k + 1), (n, k))] {
                    let s = gv.len() as u32;
                    gv.push([(p.0 * st) as u8, (p.1 * st) as u8, 1, 0]);
                    gv.push([(q.0 * st) as u8, (q.1 * st) as u8, 1, 0]);
                    gi.extend([at(p.0, p.1), s, at(q.0, q.1), at(q.0, q.1), s, s + 1]);
                }
            }
            grid_lod.push((start, gi.len() as u32 - start));
        }
        let grid_v = buf(bytemuck::cast_slice(&gv), wgpu::BufferUsages::VERTEX);
        let grid_i = buf(bytemuck::cast_slice(&gi), wgpu::BufferUsages::INDEX);
        let nc = N as u32 / CHUNK;
        let chunks: Vec<[f32; 4]> = (0..nc * nc).map(|i| [((i % nc) * CHUNK) as f32, ((i / nc) * CHUNK) as f32, 0.0, 0.0]).collect();
        let chunk_buf = buf(bytemuck::cast_slice(&chunks), wgpu::BufferUsages::VERTEX);

        let tex = |format, usage: wgpu::TextureUsages, w: u32, layers: u32| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: w, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let up = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let height = tex(wgpu::TextureFormat::R32Float, up, N as u32, 1);
        let splat = tex(wgpu::TextureFormat::Rgba8Unorm, up, N as u32, 1);
        let samp = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let scmp = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let ubo = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut casc = vec![0u8; 256 * 3];
        for k in 0..3 {
            casc[k * 256] = k as u8;
        }
        let casc = buf(&casc, wgpu::BufferUsages::UNIFORM);

        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE;
        let ent = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: vf, ty, count: None };
        let ub = |dynamic| wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: None };
        let tx = |sample_type, view_dimension| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false };
        let fl = wgpu::TextureSampleType::Float { filterable: true };
        let (d2, d2a) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D2Array);
        let sm = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let lay = |e: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: e });
        let l0 = lay(&[ent(0, ub(false)), ent(1, tx(fl, d2)), ent(2, tx(fl, d2)), ent(3, sm)]);
        let l_shadow = lay(&[ent(0, tx(wgpu::TextureSampleType::Depth, d2a)), ent(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison))]);
        let l_casc = lay(&[ent(2, ub(true))]);
        let post_layout = lay(&[ent(0, tx(fl, d2)), ent(1, tx(fl, d2)), ent(2, sm)]);
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let res = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let (hv, spv) = (view(&height), view(&splat));
        let g0 = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &l0,
            entries: &[res(0, ubo.as_entire_binding()), res(1, wgpu::BindingResource::TextureView(&hv)), res(2, wgpu::BindingResource::TextureView(&spv)), res(3, wgpu::BindingResource::Sampler(&samp))],
        });
        let (shadow_views, g_shadow) = shadow_maps(&device, &l_shadow, &scmp, SHADOW);
        let g_cascade = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &l_casc,
            entries: &[res(2, wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &casc, offset: 0, size: std::num::NonZeroU64::new(16) }))],
        });

        let tufts = device.create_buffer(&wgpu::BufferDescriptor { label: Some("tufts"), size: (TUFTS * RINGS * 32) as u64, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let tuft_n = device.create_buffer(&wgpu::BufferDescriptor { label: Some("tuft counts"), size: (RINGS * 16) as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let store = |binding, visibility, read_only| wgpu::BindGroupLayoutEntry { binding, visibility, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let l_sow = lay(&[store(3, wgpu::ShaderStages::COMPUTE, false), store(4, wgpu::ShaderStages::COMPUTE, false)]);
        let l_tufts = lay(&[store(0, wgpu::ShaderStages::VERTEX, true)]);
        let g_sow = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &l_sow, entries: &[res(3, tufts.as_entire_binding()), res(4, tuft_n.as_entire_binding())] });
        let g_tufts = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &l_tufts, entries: &[res(0, tufts.as_entire_binding())] });

        let pl = |l: &[&wgpu::BindGroupLayout]| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: l, push_constant_ranges: &[] });
        let (p_main, p_sh, p_post) = (pl(&[&l0, &l_shadow]), pl(&[&l0, &l_casc]), pl(&[&post_layout]));
        let (p_sow, p_grass) = (pl(&[&l0, &l_sow]), pl(&[&l0, &l_shadow, &l_tufts]));
        let va_grid = wgpu::vertex_attr_array![0 => Uint8x4];
        let va_chunk = wgpu::vertex_attr_array![1 => Float32x4];
        let va_vert = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Uint8x4];
        let va_inst = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Unorm8x4, 7 => Unorm8x4, 8 => Unorm8x4, 9 => Uint32];
        let va_water = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let va_puff = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        use wgpu::VertexStepMode::{Instance as I, Vertex as V};
        let vb = |stride: u64, step_mode, attributes| wgpu::VertexBufferLayout { array_stride: stride, step_mode, attributes };
        let grid_l = [vb(4, V, &va_grid), vb(16, I, &va_chunk)];
        let obj_l = [vb(size_of::<Vert>() as u64, V, &va_vert), vb(size_of::<Inst>() as u64, I, &va_inst)];
        let water_l = [vb(24, V, &va_water)];
        let puff_l = [vb(32, I, &va_puff)];

        struct P<'a> {
            layout: &'a wgpu::PipelineLayout,
            module: &'a wgpu::ShaderModule,
            vs: &'a str,
            fs: Option<&'a str>,
            vb: &'a [wgpu::VertexBufferLayout<'a>],
            format: wgpu::TextureFormat,
            depth: u8, // 0 none, 1 write, 2 read, 3 shadow, 4 only what is already there
            blend: Option<wgpu::BlendState>,
            cull: bool,
        }
        let make = |p: P| {
            let targets = [Some(wgpu::ColorTargetState { format: p.format, blend: p.blend, write_mask: if p.vs == "vs_obj_pre" { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL } })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(p.vs),
                layout: Some(p.layout),
                vertex: wgpu::VertexState { module: p.module, entry_point: Some(p.vs), compilation_options: Default::default(), buffers: p.vb },
                primitive: wgpu::PrimitiveState { cull_mode: p.cull.then_some(wgpu::Face::Back), unclipped_depth: false, ..Default::default() },
                depth_stencil: (p.depth > 0).then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: p.depth != 2 && p.depth != 4,
                    depth_compare: if p.depth == 3 { wgpu::CompareFunction::LessEqual } else if p.depth == 4 { wgpu::CompareFunction::Equal } else { wgpu::CompareFunction::GreaterEqual },
                    stencil: Default::default(),
                    bias: if p.depth == 3 { wgpu::DepthBiasState { constant: 2, slope_scale: 1.6, clamp: 0.0 } } else { Default::default() },
                }),
                multisample: wgpu::MultisampleState { count: if matches!(p.depth, 1 | 2 | 4) { 4 } else { 1 }, alpha_to_coverage_enabled: p.vs == "vs_obj_pre", ..Default::default() },
                fragment: p.fs.map(|fs| wgpu::FragmentState { module: p.module, entry_point: Some(fs), compilation_options: Default::default(), targets: if p.depth == 3 { &[] } else { &targets } }),
                multiview: None,
                cache: None,
            })
        };
        let alpha = Some(wgpu::BlendState::ALPHA_BLENDING);
        let add = Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE });
        let main = |vs, fs, vb, depth, blend, cull| make(P { layout: &p_main, module: &shader, vs, fs: Some(fs), vb, format: HDR, depth, blend, cull });
        let ps = |fs, format, blend| make(P { layout: &p_post, module: &post, vs: "vs", fs: Some(fs), vb: &[], format, depth: 0, blend, cull: false });
        let pipes = Pipes {
            terrain: main("vs_terrain", "fs_terrain", &grid_l, 1, None, true),
            terrain_sh: make(P { layout: &p_sh, module: &shader, vs: "vs_terrain_sh", fs: None, vb: &grid_l, format: HDR, depth: 3, blend: None, cull: false }),
            obj_pre: main("vs_obj_pre", "fs_obj_pre", &obj_l, 1, None, false),
            obj: main("vs_obj", "fs_obj", &obj_l, 4, None, false),
            obj_sh: make(P { layout: &p_sh, module: &shader, vs: "vs_obj_sh", fs: Some("fs_obj_sh"), vb: &obj_l, format: HDR, depth: 3, blend: None, cull: false }),
            grass: make(P { layout: &p_grass, module: &shader, vs: "vs_grass", fs: Some("fs_grass"), vb: &[], format: HDR, depth: 1, blend: None, cull: false }),
            sow: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("sow"), layout: Some(&p_sow), module: &shader, entry_point: Some("cs_sow"), compilation_options: Default::default(), cache: None }),
            water: main("vs_water", "fs_water", &water_l, 1, alpha, false),
            sky: main("vs_full", "fs_sky", &[], 2, None, false),
            puff: main("vs_puff", "fs_puff", &puff_l, 2, alpha, false),
            weather: main("vs_weather", "fs_puff", &[], 2, alpha, false),
            bright: ps("fs_bright", HDR, None),
            down: ps("fs_down", HDR, None),
            up: ps("fs_up", HDR, add),
            last: ps("fs_final", OUT, None),
        };
        let grow = |cap: u64| Growing { buf: device.create_buffer(&wgpu::BufferDescriptor { label: None, size: cap, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), cap };
        let (inst, puff) = (grow(8 << 20), grow(1 << 16));
        let egui = egui_wgpu::Renderer::new(&device, OUT, egui_wgpu::RendererOptions::default());
        let water_v = buf(&[0; 24], wgpu::BufferUsages::VERTEX);
        let water_i = buf(&[0; 4], wgpu::BufferUsages::INDEX);
        let g = Gpu {
            sharp: 1.0,
            light: false,
            shadow_size: SHADOW,
            l_shadow,
            scmp,
            device, queue, egui, pipes, ubo, g0, g_shadow, g_cascade, g_sow, g_tufts, tuft_n, shadow_views, height, splat, mesh_v, mesh_i, ranges, grid_v, grid_i, grid_lod,
            chunk_buf, bounds: vec![], water_v, water_i, water_n: 0, inst, puff, post_layout, samp, targets: None,
        };
        (g, adapter)
    }

    fn upload(&self, t: &wgpu::Texture, data: &[u8]) {
        self.queue.write_texture(
            t.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(N as u32 * 4), rows_per_image: None },
            wgpu::Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        );
    }

    /// Called when a land is loaded or the ground has been reshaped.
    pub fn load_land(&mut self, s: &Sim) {
        self.load_height(s);
        self.load_splat(s);
        let mut v: Vec<[f32; 6]> = vec![];
        let mut idx: Vec<u32> = vec![];
        // Sea in rings of quads so that depth stays precise near the map.
        for (x, z) in [(-7000.0, -7000.0), (8000.0, -7000.0), (-7000.0, 8000.0), (8000.0, 8000.0)] {
            v.push([x, 0.0, z, 0.0, 0.0, 0.0]);
        }
        idx.extend([0, 2, 1, 1, 2, 3]);
        for r in &s.world.rivers {
            // The sea takes over where the river reaches its level.
            let end = r.iter().position(|p| p.y < 0.03).map_or(r.len(), |i| i + 1);
            let r = &r[..end];
            if r.len() < 2 {
                continue;
            }
            let base = v.len() as u32;
            for (i, p) in r.iter().enumerate() {
                let a = r[i.saturating_sub(1)];
                let b = r[(i + 1).min(r.len() - 1)];
                let d = (b.p - a.p).normalize_or(glam::Vec2::X);
                let fall = ((a.y - b.y) / (b.p - a.p).length().max(0.1)).max(0.0);
                let f = d * (0.9 + fall.min(0.5));
                for sd in [-1.0f32, 1.0] {
                    let q = p.p + d.perp() * (p.w + 1.3) * sd;
                    v.push([q.x, p.y + 0.02, q.y, f.x, f.y, 1.0]);
                }
            }
            for i in 0..r.len() as u32 - 1 {
                let b = base + i * 2;
                idx.extend([b, b + 1, b + 2, b + 1, b + 3, b + 2]);
            }
        }
        let buf = |d: &[u8], u| self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: d, usage: u });
        self.water_v = buf(bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX);
        self.water_i = buf(bytemuck::cast_slice(&idx), wgpu::BufferUsages::INDEX);
        self.water_n = idx.len() as u32;
    }
    pub fn load_height(&mut self, s: &Sim) {
        self.upload(&self.height, bytemuck::cast_slice(&s.world.height));
        let nc = N / CHUNK as usize;
        self.bounds = (0..nc * nc)
            .map(|i| {
                let (x0, z0) = (i % nc * CHUNK as usize, i / nc * CHUNK as usize);
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for z in z0..(z0 + CHUNK as usize + 1).min(N) {
                    for x in x0..(x0 + CHUNK as usize + 1).min(N) {
                        let h = s.world.height[z * N + x];
                        lo = lo.min(h);
                        hi = hi.max(h);
                    }
                }
                (lo, hi)
            })
            .collect();
    }
    pub fn load_splat(&mut self, s: &Sim) {
        use rayon::prelude::*;
        let vs: Vec<(glam::Vec2, u8)> = s.villages.iter().map(|v| (v.c, v.realm)).collect();
        let mut d = vec![0u8; N * N * 4];
        d.par_chunks_mut(N * 4).enumerate().for_each(|(z, row)| {
            for x in 0..N {
                let i = z * N + x;
                let p = glam::vec2(x as f32, z as f32);
                let near = vs.iter().map(|v| ((v.0 - p).length_squared(), v.1)).min_by(|a, b| a.0.total_cmp(&b.0));
                let land = s.world.height[i] > 0.0;
                row[x * 4] = (s.world.wear[i] * 255.0) as u8;
                row[x * 4 + 1] = if s.world.occ[i] == OCC_FIELD { 255 } else if s.world.is_water(p) { 90 } else { 0 }; // no grass under water
                row[x * 4 + 2] = (s.world.moist[i] * 255.0) as u8;
                row[x * 4 + 3] = near.filter(|n| land && n.0 < 150.0 * 150.0).map_or(0, |n| n.1);
            }
        });
        self.upload(&self.splat, &d);
    }

    fn resize(&mut self, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.size == (w, h)) {
            return;
        }
        let tex = |format, samples, w: u32, h: u32, extra| {
            self.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | extra,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let (none, bind) = (wgpu::TextureUsages::empty(), wgpu::TextureUsages::TEXTURE_BINDING);
        let hdr = tex(HDR, 1, w, h, bind);
        let mips: Vec<_> = (1..=MIPS).map(|k| tex(HDR, 1, w >> k, h >> k, bind)).collect();
        let bg = |a: &wgpu::TextureView, b: &wgpu::TextureView| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.post_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(b) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.samp) },
                ],
            })
        };
        self.targets = Some(Targets {
            size: (w, h),
            msaa: tex(HDR, 4, w, h, none),
            depth: tex(DEPTH, 4, w, h, none),
            bright: bg(&hdr, &hdr),
            down: (0..MIPS - 1).map(|k| bg(&mips[k], &mips[k])).collect(),
            up: (1..MIPS).map(|k| bg(&mips[k], &mips[k])).collect(),
            last: bg(&hdr, &mips[0]),
            hdr,
            mips,
        });
    }

    fn fill(&self, g: &mut Growing, data: &[u8]) {
        if data.len() as u64 > g.cap {
            g.cap = (data.len() as u64 * 3 / 2).next_multiple_of(4);
            g.buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: g.cap, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        self.queue.write_buffer(&g.buf, 0, data);
    }

    /// The size the scenery is drawn at on a screen of this size.
    pub fn inner(&self, size: (u32, u32)) -> (u32, u32) {
        let f = |v: u32| ((v as f32 * self.sharp.clamp(0.3, 1.0)).round() as u32).max(1);
        (f(size.0), f(size.1))
    }

    /// Draw a frame. `ui` is the finished interface: triangles, texture changes and scale.
    pub fn draw(&mut self, sc: &Scene, out: &wgpu::TextureView, size: (u32, u32), ui: Option<(Vec<egui::ClippedPrimitive>, egui::TexturesDelta, f32)>) {
        let inner = self.inner(size);
        self.resize(inner.0, inner.1);
        let want = if self.light { SHADOW_LIGHT } else { SHADOW };
        if self.shadow_size != want {
            self.shadow_size = want;
            (self.shadow_views, self.g_shadow) = shadow_maps(&self.device, &self.l_shadow, &self.scmp, want);
        }
        let mut globals = sc.g;
        globals.screen.z = self.light as u8 as f32;
        self.queue.write_buffer(&self.ubo, 0, bytemuck::bytes_of(&globals));
        // The picture first, then what can cast a shadow in each cascade, as (model, first, count).
        let mut all: Vec<Inst> = Vec::with_capacity(40000);
        let mut lists: [Vec<(usize, u32, u32)>; 4] = Default::default();
        for (m, b) in sc.batches.iter().enumerate().filter(|b| !b.1.is_empty()) {
            lists[0].push((m, all.len() as u32, b.len() as u32));
            all.extend(b);
        }
        for k in 0..3usize {
            let edge = 1.0 + 11.0 / sc.g.misc[k];
            for (m, b) in sc.batches.iter().enumerate() {
                if b.is_empty() || (k > 0 && m == M::Crop as usize) {
                    continue;
                }
                // No more detail than the pixels of this shadow map can show.
                let r = sc.g.misc[k];
                let as_ = match (if self.light { if r < 45.0 { 0 } else { 2 } } else if r < 70.0 { 0 } else if r < 250.0 { 1 } else { 2 }, M::ALL[m]) {
                    (1, M::Oak) => M::OakFar,
                    (1, M::Birch) => M::BirchFar,
                    (2, M::Oak | M::OakFar) => M::OakTiny,
                    (2, M::Birch | M::BirchFar) => M::BirchTiny,
                    (1 | 2, M::Pine) => M::PineFar,
                    (_, m) => m,
                };
                let at = all.len() as u32;
                all.extend(b.iter().filter(|i| {
                    let q = sc.g.sh[k].transform_point3(i.p);
                    q.x.abs() < edge && q.y.abs() < edge
                }));
                lists[k + 1].push((as_ as usize, at, all.len() as u32 - at));
            }
        }
        let mut inst = std::mem::replace(&mut self.inst, Growing { buf: self.puff.buf.clone(), cap: 0 });
        self.fill(&mut inst, bytemuck::cast_slice(&all));
        self.inst = inst;
        let mut puff = std::mem::replace(&mut self.puff, Growing { buf: self.inst.buf.clone(), cap: 0 });
        self.fill(&mut puff, bytemuck::cast_slice(&sc.puffs));
        self.puff = puff;

        let fr = Frustum::new(&sc.g.vp);
        let cam = sc.g.cam.truncate();
        let nc = N as u32 / CHUNK;
        let mut chunks = vec![];
        for i in 0..nc * nc {
            let (lo, hi) = self.bounds[i as usize];
            if hi < -8.0 {
                continue;
            }
            let c = vec3((i % nc * CHUNK) as f32 + 32.0, (lo + hi) * 0.5, (i / nc * CHUNK) as f32 + 32.0);
            let r = 46.0 + (hi - lo) * 0.5;
            let d = ((c - cam).length() - 46.0).max(0.0);
            let d = if self.light { d } else { d * 0.4 };
            let lod = if d < 170.0 { 0 } else if d < 380.0 { 1 } else if d < 800.0 { 2 } else { 3 };
            chunks.push((i, lod, fr.sees(c, r), (c - sc.g.focus.truncate()).length() - r));
        }
        let mut enc = self.device.create_command_encoder(&Default::default());
        let (rings, fine) = if self.light { (RINGS - 1, 2) } else { (RINGS, 3) };
        if sc.grass {
            let n: Vec<[u32; 4]> = (0..RINGS).map(|k| [if k < fine { 27 } else { 9 }, 0, 0, k * TUFTS]).collect();
            self.queue.write_buffer(&self.tuft_n, 0, bytemuck::cast_slice(&n));
            let mut p = enc.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.pipes.sow);
            p.set_bind_group(0, &self.g0, &[]);
            p.set_bind_group(1, &self.g_sow, &[]);
            p.dispatch_workgroups(64, 64, rings);
        }
        let objs = |p: &mut wgpu::RenderPass, list: usize| {
            p.set_vertex_buffer(0, self.mesh_v.slice(..));
            p.set_vertex_buffer(1, self.inst.buf.slice(..));
            p.set_index_buffer(self.mesh_i.slice(..), wgpu::IndexFormat::Uint32);
            for &(m, at, n) in lists[list].iter().filter(|l| l.2 > 0) {
                let (s, c, v) = self.ranges[m];
                p.draw_indexed(s..s + c, v, at..at + n);
            }
        };
        let ground = |p: &mut wgpu::RenderPass, f: &dyn Fn(&(u32, usize, bool, f32)) -> Option<usize>| {
            p.set_vertex_buffer(0, self.grid_v.slice(..));
            p.set_vertex_buffer(1, self.chunk_buf.slice(..));
            p.set_index_buffer(self.grid_i.slice(..), wgpu::IndexFormat::Uint32);
            for c in &chunks {
                if let Some(l) = f(c) {
                    let (s, n) = self.grid_lod[l];
                    p.draw_indexed(s..s + n, 0, c.0..c.0 + 1);
                }
            }
        };
        for k in 0..3usize {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shadow_views[k], depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.g0, &[]);
            p.set_bind_group(1, &self.g_cascade, &[k as u32 * 256]);
            p.set_pipeline(&self.pipes.terrain_sh);
            let r = sc.g.misc[k];
            ground(&mut p, &|c| (c.3 < r * 1.6).then_some(k.max(c.1)));
            p.set_pipeline(&self.pipes.obj_sh);
            objs(&mut p, k + 1);
        }
        let t = self.targets.as_ref().unwrap();
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.msaa, depth_slice: None, resolve_target: Some(&t.hdr), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.g0, &[]);
            p.set_bind_group(1, &self.g_shadow, &[]);
            p.set_pipeline(&self.pipes.obj_pre);
            objs(&mut p, 0);
            p.set_pipeline(&self.pipes.terrain);
            ground(&mut p, &|c| c.2.then_some(c.1));
            p.set_pipeline(&self.pipes.obj);
            objs(&mut p, 0);
            if sc.grass {
                p.set_pipeline(&self.pipes.grass);
                p.set_bind_group(2, &self.g_tufts, &[]);
                for k in 0..rings {
                    p.draw_indirect(&self.tuft_n, k as u64 * 16);
                }
            }
            p.set_pipeline(&self.pipes.sky);
            p.draw(0..3, 0..1);
            p.set_pipeline(&self.pipes.water);
            p.set_vertex_buffer(0, self.water_v.slice(..));
            p.set_index_buffer(self.water_i.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..self.water_n, 0, 0..1);
            if !sc.puffs.is_empty() {
                p.set_pipeline(&self.pipes.puff);
                p.set_vertex_buffer(0, self.puff.buf.slice(..));
                p.draw(0..14 * 6, 0..sc.puffs.len() as u32);
            }
            if sc.g.horc.w > 0.05 && sc.g.misc.w > 0.5 {
                p.set_pipeline(&self.pipes.weather);
                p.draw(0..6, 0..(16000.0 * sc.g.horc.w) as u32);
            }
        }
        let mut post = |view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, load| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        post(&t.mips[0], &self.pipes.bright, &t.bright, clear);
        for k in 0..MIPS - 1 {
            post(&t.mips[k + 1], &self.pipes.down, &t.down[k], clear);
        }
        for k in (0..MIPS - 1).rev() {
            post(&t.mips[k], &self.pipes.up, &t.up[k], wgpu::LoadOp::Load);
        }
        post(out, &self.pipes.last, &t.last, clear);
        let mut extra = vec![];
        if let Some((jobs, delta, ppp)) = ui {
            let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point: ppp };
            for (id, d) in &delta.set {
                self.egui.update_texture(&self.device, &self.queue, *id, d);
            }
            extra = self.egui.update_buffers(&self.device, &self.queue, &mut enc, &jobs, &sd);
            {
                let p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                    ..Default::default()
                });
                self.egui.render(&mut p.forget_lifetime(), &jobs, &sd);
            }
            for id in &delta.free {
                self.egui.free_texture(id);
            }
        }
        extra.push(enc.finish());
        self.queue.submit(extra);
    }

    /// Average time to draw a picture, in milliseconds, waiting for the graphics card each time.
    pub fn bench(&mut self, sc: &Scene, size: (u32, u32), n: u32) -> f32 {
        let t = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let v = t.create_view(&Default::default());
        let at = std::time::Instant::now();
        for _ in 0..n {
            self.draw(sc, &v, size, None);
            self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        }
        at.elapsed().as_secs_f32() * 1000.0 / n as f32
    }

    /// Render to memory and save as PNG.
    pub fn save_png(&mut self, sc: &Scene, size: (u32, u32), ui: Option<(Vec<egui::ClippedPrimitive>, egui::TexturesDelta, f32)>, path: &str) {
        let t = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.draw(sc, &t.create_view(&Default::default()), size, ui);
        let row = (size.0 * 4).next_multiple_of(256);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * size.1) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, t.size());
        self.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let d = buf.slice(..).get_mapped_range();
        let mut px = Vec::with_capacity((size.0 * size.1 * 3) as usize);
        for y in 0..size.1 {
            for p in d[(y * row) as usize..][..size.0 as usize * 4].chunks(4) {
                px.extend([p[2], p[1], p[0]]);
            }
        }
        if path.is_empty() {
            return;
        }
        image::save_buffer(path, &px, size.0, size.1, image::ColorType::Rgb8).expect("write png");
    }
}
