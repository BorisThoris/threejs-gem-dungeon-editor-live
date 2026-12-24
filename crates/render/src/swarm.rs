//! Grains that decide nothing in play: flame, smoke, sparks, crumbs, chips. They live on the card and nowhere else; the
//! processor only says where they are born. Each is a texel in two float pictures, where it is and how it moves, moved on
//! once a frame by a pass that draws the next pair from the last; a third picture says what it is, written once.
//!
//! WebGL2 can draw into full floats only with EXT_color_buffer_float, so half floats near a moving origin stand in, and
//! where neither can be drawn into there is no swarm and the motes' formulas take what they can.

use crate::camera::V3;
use crate::gpu::{Gpu, Targets};
use bytemuck::{Pod, Zeroable};
use gem_matter::slow::breath;
use std::collections::VecDeque;
use wgpu::*;

/// What a grain is. The numbers are the shader's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Flame, Spark, Crumb, Smoke }
/// One grain coming into being.
#[derive(Clone, Copy, Debug)]
pub struct Birth { pub at: V3, pub v: V3, pub rgb: [u8; 3], pub kind: Kind, /// 0..1; flame is smoke below 0.3, and of smoke it is how much it still hangs together.
    pub heat: f32, pub life: f32 }

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Seed { a: [f32; 4], b: [f32; 4], c: [u8; 4], slot: u32 }
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Data { step: [f32; 4], origin: [f32; 4], shift: [f32; 4], shot: [f32; 4], way: [f32; 4] }

/// One of the two halves the grains go back and forth between, and how to read it.
struct Half { a: TextureView, b: TextureView, read: BindGroup }

pub struct Swarm {
    step_pipe: RenderPipeline, draw_pipe: RenderPipeline, seed_pipe: RenderPipeline, name_pipe: RenderPipeline,
    data: Buffer, seeds: Buffer, seeds_group: BindGroup, halves: [Half; 2], what: TextureView, wide: u32, high: u32,
    /// Which half holds the present.
    now: usize, next: u32, sown: u32, new: Vec<Seed>, origin: V3, shift: V3, dt: f32,
    /// Each frame's births, oldest first: where they start, how many, and when the last of them is gone. The slots from the
    /// first of these to `next` are the only ones alive, so only they are moved and drawn.
    batches: VecDeque<(u32, u32, f32)>, longest: f32, time: f32, moved: (u32, u32), drawn: (u32, u32),
}

/// A swarm on its way.
pub type Growing = std::pin::Pin<Box<dyn Future<Output = Option<Swarm>>>>;
/// What the card did not refuse.
fn taken<T>(d: &Device, make: impl FnOnce() -> T) -> Option<T> {
    let scope = d.push_error_scope(ErrorFilter::Validation);
    let made = make();
    // Native answers at once; a browser's WebGPU answers later, and there it has been checked against the same rules.
    let mut wait = std::pin::pin!(scope.pop());
    if let Some(Some(e)) = gem_matter::slow::poll(wait.as_mut()) {
        #[cfg(feature = "look")]
        assert!(!crate::fresh::strict(), "the card refuses the swarm: {e}");
        eprintln!("no swarm, motes instead: {e}");
        return None;
    }
    Some(made)
}

const SEEDS: usize = 4096;
/// What each pass draws into: moving on, sowing, naming. WebGPU and WebGL2 allow 32 bytes a pixel across a pass (see the test).
fn passes(sim: TextureFormat) -> [&'static [TextureFormat]; 3] {
    match sim {
        TextureFormat::Rgba32Float => [&[TextureFormat::Rgba32Float; 2], &[TextureFormat::Rgba32Float; 2], &[TextureFormat::Rgba8Unorm]],
        _ => [&[TextureFormat::Rgba16Float; 2], &[TextureFormat::Rgba16Float; 2], &[TextureFormat::Rgba8Unorm]],
    }
}
/// Texels across and down.
const SIZE: (u32, u32) = if cfg!(target_arch = "wasm32") { (256, 128) } else { (512, 256) };

impl Swarm {
    /// A pipeline at a time. Nothing comes of it where the card cannot keep grains, or will not take them: then the motes
    /// stand in, and the game goes on.
    pub fn grow(gpu: &Gpu, module: fn(&Device, usize) -> ShaderModule) -> Growing {
        // GEM_SWARM=off or half tries the paths a weaker card takes, here; broken, a swarm the card refuses.
        let format = match std::env::var("GEM_SWARM").as_deref() { Ok("off") => None, Ok("half") => gpu.sim.map(|_| TextureFormat::Rgba16Float), Ok("broken") => gpu.sim.map(|_| TextureFormat::Rgba32Uint), _ => gpu.sim };
        let (d, hdr, layouts) = (gpu.device.clone(), gpu.hdr, [0, 1].map(|k| gpu.pipes.window.get_bind_group_layout(k)));
        Box::pin(async move { Swarm::make(d, hdr, layouts, module, format?).await })
    }
    async fn make(d: Device, hdr: TextureFormat, [shared, scene]: [BindGroupLayout; 2], module: fn(&Device, usize) -> ShaderModule, format: TextureFormat) -> Option<Swarm> {
        let d = &d;
        let (wide, high) = SIZE;
        let tex = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: false }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let uniform = BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let group = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("swarm"), entries: &[uniform, tex(1), tex(2), tex(3)] });
        let only = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("swarm seeds"), entries: &[uniform] });
        let layout = |groups: &[Option<&BindGroupLayout>]| d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        let (full, seeding) = (layout(&[Some(&shared), Some(&scene), Some(&group)]), layout(&[None, None, Some(&only)]));
        let targets = passes(format).map(|p| p.iter().map(|f| Some(ColorTargetState { format: *f, blend: None, write_mask: ColorWrites::ALL })).collect::<Vec<_>>());
        let pipe = |label: &str, layout: &PipelineLayout, m: &ShaderModule, (vs, fs): (&str, &str), buffers: &[Option<VertexBufferLayout>], targets: &[Option<ColorTargetState>], topology, depth: bool| d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(label), layout: Some(layout),
            vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
            fragment: Some(FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets }),
            primitive: PrimitiveState { topology, ..Default::default() },
            depth_stencil: depth.then(|| DepthStencilState { format: crate::gpu::DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::LessEqual), stencil: StencilState::default(), bias: DepthBiasState::default() }),
            multisample: MultisampleState::default(), multiview_mask: None, cache: None,
        });
        let attributes = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Uint32];
        let seed = VertexBufferLayout { array_stride: size_of::<Seed>() as u64, step_mode: VertexStepMode::Vertex, attributes: &attributes };
        let make = |label, format| d.create_texture(&TextureDescriptor { label: Some(label), size: Extent3d { width: wide, height: high, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None }).create_view(&TextureViewDescriptor::default());
        let data = d.create_buffer(&BufferDescriptor { label: Some("swarm"), size: size_of::<Data>() as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let half = |k: u32, what: &TextureView| {
            let (a, b) = (make(if k == 0 { "swarm a0" } else { "swarm a1" }, format), make(if k == 0 { "swarm b0" } else { "swarm b1" }, format));
            fn v(binding: u32, v: &TextureView) -> BindGroupEntry<'_> { BindGroupEntry { binding, resource: BindingResource::TextureView(v) } }
            let read = d.create_bind_group(&BindGroupDescriptor { label: Some("swarm"), layout: &group, entries: &[BindGroupEntry { binding: 0, resource: data.as_entire_binding() }, v(1, &a), v(2, &b), v(3, what)] });
            Half { a, b, read }
        };
        let (what, halves) = taken(d, || { let what = make("swarm: what", TextureFormat::Rgba8Unorm); let halves = [half(0, &what), half(1, &what)]; (what, halves) })?;
        let seeds_group = d.create_bind_group(&BindGroupDescriptor { label: Some("swarm seeds"), layout: &only, entries: &[BindGroupEntry { binding: 0, resource: data.as_entire_binding() }] });
        let (step, draw) = (module(d, 3), module(d, 4));
        breath().await;
        let step_pipe = taken(d, || pipe("swarm step", &full, &step, ("whole", "advance"), &[], &targets[0], PrimitiveTopology::TriangleList, false))?;
        breath().await;
        let draw_pipe = taken(d, || pipe("swarm", &full, &draw, ("draw", "lit"), &[], &[Some(ColorTargetState { format: hdr, blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::ALL })], PrimitiveTopology::TriangleStrip, true))?;
        breath().await;
        let seed_pipe = taken(d, || pipe("swarm seeds", &seeding, &draw, ("seed", "sown"), &[Some(seed.clone())], &targets[1], PrimitiveTopology::PointList, false))?;
        breath().await;
        let name_pipe = taken(d, || pipe("swarm names", &seeding, &draw, ("seed", "named"), &[Some(seed.clone())], &targets[2], PrimitiveTopology::PointList, false))?;
        Some(Swarm {
            step_pipe, draw_pipe, seed_pipe, name_pipe,
            seeds: d.create_buffer(&BufferDescriptor { label: Some("swarm seeds"), size: (SEEDS * size_of::<Seed>()) as u64, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false }),
            data, seeds_group, halves, what, wide, high, now: 0, next: 0, sown: 0, new: Vec::with_capacity(SEEDS), origin: [0.; 3], shift: [0.; 3], dt: 0.,
            batches: VecDeque::with_capacity(512), longest: 0., time: 0., moved: (0, 0), drawn: (0, 0),
        })
    }

    pub fn birth(&mut self, b: &Birth) {
        if self.new.len() >= SEEDS { return; }
        let n = self.wide * self.high;
        let slot = self.next;
        self.next = (self.next + 1) % n;
        let rel = [b.at[0] - self.origin[0], b.at[1] - self.origin[1], b.at[2] - self.origin[2]];
        // A spark that has burnt out is ash; a flake that never burnt is its own colour.
        let rgb = if b.kind == Kind::Spark && b.heat > 0.1 { [77, 69, 69] } else { b.rgb };
        let life = (b.life / 0.15).round().clamp(1., 63.) as u8;
        self.longest = self.longest.max(life as f32 * 0.15);
        self.new.push(Seed { a: [rel[0], rel[1], rel[2], 0.], b: [b.v[0], b.v[1], b.v[2], b.heat], c: [rgb[0], rgb[1], rgb[2], life << 2 | b.kind as u8], slot });
    }
    /// Once a frame, before drawing: where the origin is, and the time.
    pub fn frame(&mut self, gpu: &Gpu, eye: V3, dt: f32, clock: f32, shot: ([f32; 4], [f32; 4])) {
        // Near the eye, in whole steps, so half floats keep a grain's width of detail.
        let to = [(eye[0] / 4.).round() * 4., (eye[1] / 4.).round() * 4., 0.];
        // Every grain there is moves back by the shift as it is stepped; the new ones are put in after that, so they move now.
        self.shift = std::array::from_fn(|i| to[i] - self.origin[i]);
        for s in &mut self.new { for i in 0..3 { s.a[i] -= self.shift[i]; } }
        self.origin = to;
        self.dt = dt.min(0.05);
        // The card ages a grain by the same steps; a little slack covers a frame drawn without being moved.
        self.time += self.dt;
        let n = self.wide * self.high;
        while self.batches.front().is_some_and(|b| b.2 < self.time) { self.batches.pop_front(); }
        self.moved = self.span();
        self.sown = self.new.len() as u32;
        if self.sown > 0 {
            self.batches.push_back(((self.next + n - self.sown) % n, self.sown, self.time + self.longest + 0.2));
            // A ring that has gone all the way round has written over its oldest.
            let mut total: u32 = self.batches.iter().map(|b| b.1).sum();
            while total > n { total -= self.batches.pop_front().map_or(0, |b| b.1); }
            gpu.queue.write_buffer(&self.seeds, 0, bytemuck::cast_slice(&self.new));
        }
        (self.drawn, self.longest) = (self.span(), 0.);
        self.new.clear();
        let o = self.origin;
        gpu.queue.write_buffer(&self.data, 0, bytemuck::bytes_of(&Data { step: [self.dt, clock, self.wide as f32, self.high as f32], origin: [o[0], o[1], o[2], 0.], shift: [self.shift[0], self.shift[1], self.shift[2], self.drawn.0 as f32], shot: shot.0, way: shot.1 }));
    }
    /// The first live slot, and how many follow it to the newest.
    fn span(&self) -> (u32, u32) {
        let n = self.wide * self.high;
        let Some(first) = self.batches.front() else { return (0, 0) };
        let count = (self.next + n - first.0) % n;
        (first.0, if count == 0 { n } else { count })
    }
    /// Before the scene: moves every grain on, then puts the new ones in.
    pub fn step(&mut self, e: &mut CommandEncoder, gpu: &Gpu, t: &Targets) {
        let ((from, count), n) = (self.moved, self.wide * self.high);
        // Nothing to move: the new ones go straight into the present.
        let next = if count == 0 { self.now } else { 1 - self.now };
        fn attach(v: &TextureView, load: LoadOp<Color>) -> Option<RenderPassColorAttachment<'_>> { Some(RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } }) }
        if count > 0 {
            let h = &self.halves[next];
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("swarm step"), color_attachments: &[attach(&h.a, LoadOp::Clear(Color::TRANSPARENT)), attach(&h.b, LoadOp::Clear(Color::TRANSPARENT))], ..Default::default() });
            p.set_pipeline(&self.step_pipe);
            p.set_bind_group(0, &gpu.common, &[]);
            p.set_bind_group(1, &t.to_compose, &[]);
            p.set_bind_group(2, &self.halves[self.now].read, &[]);
            // Only the rows the live slots are in, in one piece or two where the ring has wrapped.
            let last = from + count - 1;
            let rows = if last < n { [(from / self.wide, last / self.wide), (1, 0)] } else { [(from / self.wide, self.high - 1), (0, (last - n) / self.wide)] };
            for (a, b) in rows.into_iter().filter(|r| r.0 <= r.1) { p.set_scissor_rect(0, a, self.wide, b - a + 1); p.draw(0..6, 0..1); }
            // The new ones in the same pass: beginning one is what costs the processor most here.
            if self.sown > 0 { p.set_scissor_rect(0, 0, self.wide, self.high); self.sow(&mut p, &self.seed_pipe); }
        }
        if self.sown > 0 {
            let h = &self.halves[next];
            let (seeds, names) = ([attach(&h.a, LoadOp::Load), attach(&h.b, LoadOp::Load)], [attach(&self.what, LoadOp::Load)]);
            for (pipe, to) in [(&self.seed_pipe, &seeds[..]), (&self.name_pipe, &names[..])].into_iter().skip((count > 0) as usize) {
                let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("swarm seeds"), color_attachments: to, ..Default::default() });
                self.sow(&mut p, pipe);
            }
        }
        self.now = next;
    }
    fn sow(&self, p: &mut RenderPass, pipe: &RenderPipeline) {
        p.set_pipeline(pipe);
        p.set_bind_group(2, &self.seeds_group, &[]);
        p.set_vertex_buffer(0, self.seeds.slice(..));
        p.draw(0..self.sown, 0..1);
    }
    /// In the scene, among the other grains.
    pub fn draw(&self, p: &mut RenderPass) -> u32 {
        if self.drawn.1 == 0 { return 0; }
        p.set_pipeline(&self.draw_pipe);
        p.set_bind_group(2, &self.halves[self.now].read, &[]);
        p.draw(0..4, 0..self.drawn.1);
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// wgpu's own sum (`validate_color_attachment_bytes_per_sample`), against the 32 bytes WebGPU and WebGL2 promise.
    #[test]
    fn every_pass_fits_in_32_bytes_a_pixel() {
        for sim in [TextureFormat::Rgba32Float, TextureFormat::Rgba16Float] {
            for (k, pass) in passes(sim).iter().enumerate() {
                let total = pass.iter().fold(0, |t: u32, f| t.next_multiple_of(f.target_component_alignment().unwrap()) + f.target_pixel_byte_cost().unwrap());
                assert!(total <= 32, "{sim:?}, pass {k}: {total} bytes a pixel");
            }
        }
    }
}
