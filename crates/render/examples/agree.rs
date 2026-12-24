//! Whether the card finds the same grain at a place as `gem_matter::lay` does: the functions that look it up are cut out of
//! `level.wgsl` as they stand and asked for some thousands of points on walls, behind them, on paving and on ceilings.
//!
//!   cargo run --release -p gem_render --example agree
//!
//! Ends with 1 if one of them differs. Refuses to run on anything but a graphics card.

use gem_matter::lay::{self, LOOKS, ROUND, Side};
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use wgpu::*;

fn wait<T>(f: impl Future<Output = T>) -> T {
    let mut f = pin!(f);
    loop { if let Poll::Ready(v) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return v; } std::thread::yield_now(); }
}
const SOURCE: &str = include_str!("../src/shaders/level.wgsl");
/// From `head` to the brace that closes it: on the same line, or the first at the start of one.
fn cut(head: &str) -> &'static str {
    let from = SOURCE.find(head).unwrap_or_else(|| panic!("level.wgsl has no `{head}`"));
    let rest = &SOURCE[from..];
    let line = rest.find('\n').unwrap();
    if rest[..line].ends_with('}') || rest[..line].contains(';') && !rest[..line].ends_with('{') { &rest[..line] } else { &rest[..rest.find("\n}").unwrap() + 2] }
}
const WIDE: u32 = 128;
const TALL: u32 = 96;

struct Point { side: Side, look: usize, at: [f32; 3], out: (i32, i32), grains: i32 }
fn points() -> Vec<Point> {
    let mut seed = 9u32;
    let mut unit = move || { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 8) as f32 / (1 << 24) as f32 };
    // The middle of a grain, so that no rounding decides which one it is.
    let middle = |v: f32| ((v / gem_matter::GRAIN).floor() + 0.5) * gem_matter::GRAIN;
    (0..WIDE * TALL).map(|i| {
        let side = [Side::Wall, Side::Wall, Side::Floor, Side::Ceiling][i as usize % 4];
        let looks: Vec<usize> = (0..LOOKS).filter(|l| lay::laid(*l)).collect();
        let grains = if side == Side::Wall { [0, 0, 1, 5, 6, 17, 18, 30][(unit() * 8.) as usize] } else { 0 };
        let look = looks[(unit() * looks.len() as f32) as usize];
        let out = [(1, 0), (0, 1), (-1, 0), (0, -1)][(unit() * 4.) as usize];
        Point { side, look, at: [middle(unit() * 64.), middle(unit() * 64.), middle(unit() * 9. - 1.)], out, grains }
    }).collect()
}

fn main() {
    let mut how = InstanceDescriptor { backends: Backends::VULKAN, ..InstanceDescriptor::new_without_display_handle() };
    // The driver that reaches the card from Linux under Windows has not passed the conformance test.
    if cfg!(target_os = "linux") { how.flags |= InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER; }
    let instance = Instance::new(how);
    let adapter = wait(instance.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() })).expect("no graphics adapter");
    let info = adapter.get_info();
    println!("{}", info.name);
    assert!(info.device_type != DeviceType::Cpu, "that draws on the processor");
    let (d, q) = wait(adapter.request_device(&DeviceDescriptor { required_limits: Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()), ..Default::default() })).expect("no device");

    let texture = |size: (u32, u32), layers: u32, format: TextureFormat, extra: TextureUsages| d.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: size.0, height: size.1, depth_or_array_layers: layers }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | extra, view_formats: &[], texture_binding_view_dimension: None });
    let fill = |t: &Texture, layer: u32, bytes: &[u8], row: u32| q.write_texture(TexelCopyTextureInfo { texture: t, mip_level: 0, origin: Origin3d { x: 0, y: 0, z: layer }, aspect: TextureAspect::All }, bytes, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None }, Extent3d { width: t.width(), height: t.height(), depth_or_array_layers: 1 });
    let n = ROUND as u32;
    let blank = |_: usize| vec![[0u8; 4]; (ROUND * ROUND) as usize];
    let array = |layers: Vec<Vec<[u8; 4]>>| {
        let t = texture((n, n), layers.len() as u32, TextureFormat::Rgba8Unorm, TextureUsages::empty());
        for (k, l) in layers.iter().enumerate() { fill(&t, k as u32, l.as_flattened(), n * 4); }
        t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() })
    };
    let (walls, flats) = (array(gem_render::laid::layers(true, blank)), array(gem_render::laid::flats(true, blank)));

    let points = points();
    let (at, how) = (texture((WIDE, TALL), 1, TextureFormat::Rgba32Float, TextureUsages::empty()), texture((WIDE, TALL), 1, TextureFormat::Rgba32Float, TextureUsages::empty()));
    let bytes = |f: &dyn Fn(&Point) -> [f32; 4]| points.iter().flat_map(|p| f(p).into_iter().flat_map(f32::to_le_bytes)).collect::<Vec<u8>>();
    fill(&at, 0, &bytes(&|p| [p.at[0], p.at[1], p.at[2], p.grains as f32]), WIDE * 16);
    fill(&how, 0, &bytes(&|p| [p.out.0 as f32, p.out.1 as f32, p.look as f32, p.side as u8 as f32]), WIDE * 16);

    let source = ["fn laid(", "const LOWEST", "fn band_of(", "fn on_wall(", "fn on_flat(", "fn inner("].map(cut).join("\n") + "
@group(0) @binding(0) var chunky: sampler;
@group(0) @binding(1) var wall_color: texture_2d_array<f32>;
@group(0) @binding(2) var flat_color: texture_2d_array<f32>;
@group(0) @binding(3) var points: texture_2d<f32>;
@group(0) @binding(4) var ways: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0); }
@fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let a = textureLoad(points, vec2i(p.xy), 0); let w = textureLoad(ways, vec2i(p.xy), 0);
    let layer = i32(w.z); let zero = vec2f(0.0);
    let uv = on_wall(a.xyz, vec3f(w.xy, 0.0), LOWEST);
    if (w.w > 0.5) { return vec4f(textureSampleGrad(flat_color, chunky, on_flat(a.xyz), layer + select(0, 6, w.w > 1.5), zero, zero).rgb, 1.0); }
    if (a.w < 0.5) { return vec4f(textureSampleGrad(wall_color, chunky, uv, layer, zero, zero).rgb, 1.0); }
    return vec4f(inner(layer, uv, zero, zero, a.w), 1.0);
}";
    let shader = d.create_shader_module(ShaderModuleDescriptor { label: Some("agree"), source: ShaderSource::Wgsl(source.into()) });
    let target = d.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: WIDE, height: TALL, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Rgba8Unorm, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
    let entry = |binding, ty| BindGroupLayoutEntry { binding, visibility: ShaderStages::FRAGMENT, ty, count: None };
    let seen = |filterable, view_dimension| BindingType::Texture { sample_type: TextureSampleType::Float { filterable }, view_dimension, multisampled: false };
    let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[entry(0, BindingType::Sampler(SamplerBindingType::Filtering)), entry(1, seen(true, TextureViewDimension::D2Array)), entry(2, seen(true, TextureViewDimension::D2Array)), entry(3, seen(false, TextureViewDimension::D2)), entry(4, seen(false, TextureViewDimension::D2))] });
    let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("agree"), layout: Some(&d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 })),
        vertex: VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(FragmentState { module: &shader, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(TextureFormat::Rgba8Unorm.into())] }),
        primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
    });
    let sampler = d.create_sampler(&SamplerDescriptor { address_mode_u: AddressMode::Repeat, address_mode_v: AddressMode::Repeat, ..Default::default() });
    let views = [at, how].map(|t| t.create_view(&TextureViewDescriptor::default()));
    let group = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &layout, entries: &[
        BindGroupEntry { binding: 0, resource: BindingResource::Sampler(&sampler) }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&walls) }, BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&flats) },
        BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&views[0]) }, BindGroupEntry { binding: 4, resource: BindingResource::TextureView(&views[1]) }] });
    let view = target.create_view(&TextureViewDescriptor::default());
    let mut e = d.create_command_encoder(&CommandEncoderDescriptor::default());
    {
        let mut p = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[Some(RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })], ..Default::default() });
        p.set_pipeline(&pipeline);
        p.set_bind_group(0, &group, &[]);
        p.draw(0..3, 0..1);
    }
    let row = (WIDE * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let buf = d.create_buffer(&BufferDescriptor { label: None, size: (row * TALL) as u64, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
    e.copy_texture_to_buffer(target.as_image_copy(), TexelCopyBufferInfo { buffer: &buf, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, target.size());
    q.submit([e.finish()]);
    buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    let got = buf.slice(..).get_mapped_range().unwrap();
    let mut wrong = 0;
    for (i, p) in points.iter().enumerate() {
        let k = i / WIDE as usize * row as usize + i % WIDE as usize * 4;
        let want = match p.side { Side::Wall => lay::wall(p.look, lay::along(p.out, p.at[0], p.at[1]), p.at[2], p.grains), s => lay::flat(s, p.look, p.at[0], p.at[1], 0) }.rgb;
        if got[k..k + 3] != want { wrong += 1; if wrong <= 8 { println!("{:?} {} at {:?} facing {:?}, {} in: the card {:?}, Rust {want:?}", p.side, p.look, p.at, p.out, p.grains, &got[k..k + 3]); } }
    }
    println!("{} of {} points differ", wrong, points.len());
    std::process::exit((wrong > 0) as i32);
}
