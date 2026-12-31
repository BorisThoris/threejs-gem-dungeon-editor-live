//! The device and everything that lives on it: pipelines, textures, one vertex buffer refilled each frame.
//!
//! Seven kinds of thing are drawn, each one instanced draw of quads whose corners come from the vertex index:
//! slabs (the floor), dots (grains: whatever has a body), glows (lights), marks (effects), grips (hands) and the interface's quads.

use crate::fx::Mark;
use crate::level::{MAP, Program, Slab};
use crate::grains::Dot;
use crate::grass::Blade;
use crate::hands::Grip;
use crate::pages::{self, Pages};
use crate::pane::MOST;
use crate::quality::Sizes;
use crate::scene::Glow;
use crate::streams::Skin;
use bytemuck::{Pod, Zeroable};
use std::{cell::RefCell, rc::Rc};
use gem_art::Atlas;
use wgpu::*;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Globals {
    pub eye: [f32; 4], pub right: [f32; 4], pub up: [f32; 4], pub fwd: [f32; 4], pub size: [f32; 4], pub scr: [f32; 4], pub out: [f32; 4], pub fine: [f32; 4],
    pub amb: [f32; 4], pub low: [f32; 4], pub high: [f32; 4], pub post: [f32; 4], pub hand_dir: [[f32; 4]; 2], pub hand_color: [[f32; 4]; 2], pub movers: [[f32; 4]; 8], pub wet: [f32; 4],
    /// See `common.wgsl`.
    pub air: [f32; 4],
    pub sun: [f32; 4], pub sunlight: [f32; 4], pub fill: [f32; 4], pub zenith: [f32; 4], pub horizon: [f32; 4], pub disc: [f32; 4], pub moon: [f32; 4],
    pub under: [[f32; 4]; 4],
    pub wind: [f32; 4], pub fall: [f32; 4], pub soak: [f32; 4], pub warmth: [f32; 4], pub gas: [f32; 4],
    pub clouds: [f32; 4],
    pub fair: crate::palette::Tints, pub ill: crate::palette::Tints, pub omens: [f32; 4], pub falls: [[f32; 4]; 8], pub gate: [f32; 4],
    pub gaze: [[f32; 4]; crate::gaze::ROWS],
}
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct UiQuad { pub at: [f32; 4], pub src: [f32; 4], pub color: [u8; 4], pub tex: [u8; 4] }

pub const DEPTH: TextureFormat = TextureFormat::Depth24Plus;
/// The finished picture, interface and all, encoded for the eye.
pub const PICTURE: TextureFormat = TextureFormat::Rgba8Unorm;

macro_rules! wgsl { ($($f:literal),+) => { concat!($(include_str!(concat!("shaders/", $f, ".wgsl")), "\n"),+) } }
/// Name, source, and the entry points a pipeline uses; the tests translate the same list to GLSL.
pub const SHADERS: [(&str, &str); 21] = [
    ("level", wgsl!("common", "weather", "level", "land", "rock", "dug")), ("light", wgsl!("common", "high_floor", "reach", "light")), ("compose", wgsl!("common", "roof", "compose")),
    ("fx", wgsl!("common", "high_floor", "reach", "fx")), ("bloom", wgsl!("common", "bloom")), ("final", wgsl!("common", "gaze", "final")), ("ui", wgsl!("common", "ui")), ("hand", wgsl!("common", "hand")), ("window", wgsl!("common", "window")), ("grain", wgsl!("common", "grain")),
    ("grass", wgsl!("common", "grass")), ("air", wgsl!("common", "high_floor", "reach", "air")), ("hole", wgsl!("common", "hole")),
    ("weapon_mesh", wgsl!("common", "weapon_mesh")),
    ("compose above", wgsl!("common", "clouds", "stars", "sky", "weather", "above", "compose")),
    ("light low", wgsl!("common", "level_floor", "reach", "light")), ("fx low", wgsl!("common", "level_floor", "reach", "fx")),
    ("air low", wgsl!("common", "level_floor", "reach", "air")),
    ("stream", wgsl!("common", "stream")),
    ("ether plane", wgsl!("common", "stars", "ether_plane")),
    ("loads", wgsl!("common", "loads")),
];
/// From here on they are made late (`Gpu::late`): what puts the picture together where there is a sky, which is long, and then all
/// that walks to a lamp (`reach.wgsl`), for floors without great heights: `Gpu::low`; and water that runs.
const ABOVE: usize = SHADERS.len() - 7;
/// The programs that not every floor is drawn with, and that of the hands, which are not there at the title (`Renderer::prepare`).
/// What draws open country is one of them, and what draws caves, though their text is that of "level".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Late { ComposeAbove, LightLow, FxLow, AirLow, Land, Hand, Cave, /// Running water, what of it falls, and what it has wetted.
    Stream, Fall, Soak, Pour, Heave, /// Puts the picture together where there is no sky.
    Compose, /// The ground over a room, and what falls out of it.
    Dug, /// Ribs and bosses of stone.
    Box, /// What is between two shores.
    Plane, /// The load lens.
    Loads, /// A weapon in a blow.
    Struck }
impl Late {
    pub const ALL: [Late; 18] = [Late::ComposeAbove, Late::LightLow, Late::FxLow, Late::AirLow, Late::Land, Late::Hand, Late::Cave, Late::Stream, Late::Fall, Late::Soak, Late::Pour, Late::Heave, Late::Compose, Late::Dug, Late::Box, Late::Plane, Late::Loads, Late::Struck];
    /// `Dug` is asked for by whoever knows that there is ground over a room, and `Plane` by a crossing, and `Loads` by its lens. Whether a floor with a sky over it, with great heights, with a cave, with a stream, or with ribs of stone, is drawn with this one once it is there.
    pub fn wanted(self, sky: bool, high: bool, dug: bool, runs: bool, ribs: bool) -> bool { match self { Late::Box => ribs, Late::Hand | Late::Struck => true, Late::Stream | Late::Fall | Late::Soak | Late::Pour | Late::Heave => runs, Late::ComposeAbove | Late::Land => sky, Late::Cave => dug, Late::Dug | Late::Plane | Late::Loads => false, Late::Compose => !sky, _ => !high } }
    /// Whether it is made while the title stands, if the yard comes next: what is long enough to be worth standing still for there.
    pub fn on_title(self) -> bool { matches!(self, Late::ComposeAbove | Late::Land) }
    /// What walks to a lamp on floors without great heights only. Nobody waits for it: see `Gpu::low`.
    pub fn low(self) -> bool { matches!(self, Late::LightLow | Late::FxLow | Late::AirLow) }
    /// The place of its text in `SHADERS`.
    pub fn place(self) -> usize { match self { Late::Land | Late::Cave | Late::Dug | Late::Box => 0, Late::Hand => HAND, Late::Struck => WEAPON_MESH, Late::Compose => 2, Late::Stream | Late::Fall | Late::Soak | Late::Pour | Late::Heave => SHADERS.len() - 3, Late::Plane => SHADERS.len() - 2, Late::Loads => SHADERS.len() - 1, _ => ABOVE + self as usize } }
}

/// Likewise one of those that pour ether, which look after themselves.
pub type Waits = std::cell::LazyCell<RenderPipeline, Box<dyn FnOnce() -> RenderPipeline>>;

type Texts = [std::cell::OnceCell<ShaderModule>; SHADERS.len()];
fn read<'a>(texts: &'a Texts, d: &Device, k: usize) -> &'a ShaderModule {
    let (name, text) = SHADERS[k];
    texts[k].get_or_init(|| d.create_shader_module(ShaderModuleDescriptor { label: Some(name), source: ShaderSource::Wgsl(crate::source(name, text).into()) }))
}

/// Its place in `SHADERS`.
const HAND: usize = 7;
const AIR: usize = 11;
const HOLE: usize = 12;
const WEAPON_MESH: usize = 13;

#[derive(Clone)]
pub struct Pipes {
    pub level: RenderPipeline, pub grain: RenderPipeline, pub body: RenderPipeline, pub weapon_mesh: RenderPipeline, pub light: RenderPipeline, pub fx: RenderPipeline,
    pub pick: RenderPipeline, pub down: RenderPipeline, pub finish: RenderPipeline, pub ui: RenderPipeline, pub window: RenderPipeline,
    pub grass: RenderPipeline,
}

/// Everything sized by the window.
pub struct Targets {
    pub sizes: Sizes,
    /// The picture's size in its own pixels; how many of them, each way, one of the scene's covers, and how many of those one of the light's; the scene's size.
    pub size: (u32, u32), pub div: (u32, u32), pub grid: (u32, u32),
    pub color: TextureView, pub shape: TextureView, pub depth: TextureView, pub light: TextureView, pub scene: TextureView, pub bloom: [TextureView; 2],
    /// Scene and interface together, before it is blown up to the window. `shape` holds the distance to
    /// whatever each of the scene's pixels shows (`far_of` in common.wgsl).
    pub picture: TextureView,
    /// What is seen of light in the air, half as large each way.
    pub air: TextureView, pub to_lay: BindGroup,
    /// Textures read by: the light pass, the composition, both steps of the bloom, the grade, and the window.
    pub to_light: BindGroup, pub to_compose: BindGroup, pub to_bloom: [BindGroup; 2], pub to_final: BindGroup, pub to_window: BindGroup,
}

pub struct Gpu {
    late: Rc<[std::cell::OnceCell<RenderPipeline>; Late::ALL.len()]>, /// What lays another place over a hole in this one: only whoever looks through one waits for it.
    hole: Rc<std::cell::OnceCell<RenderPipeline>>, opening: Rc<std::cell::OnceCell<RenderPipeline>>, /// Each text is read once: what draws the land comes later than what draws walls, and out of the same.
    texts: Rc<Texts>, layout: PipelineLayout, cornered: PipelineLayout, /// Light in the air: see `air`.
    air: Rc<crate::air::Pipes>,
    pub device: Device, pub queue: Queue, pub info: AdapterInfo,
    pub pipes: Pipes, group: BindGroupLayout, /// What bodies are posed from: see `grains`.
    pub bodies: BindGroupLayout, /// And the corners of what is held: see `weapon_mesh::cut`.
    pub corners: BindGroupLayout, shared: BindGroupLayout, samplers: [Sampler; 2], blank: TextureView, /// Floors and ceilings, then walls: colour and shape of each.
    surfaces: [TextureView; 4], /// The stones that were laid one by one (`pages`), how many rows of cells there is room for, and what the scene is drawn with.
    pages: ([Texture; 2], usize), pub to_draw: BindGroup,
    pub globals: Buffer, pub common: BindGroup, atlas: [TextureView; 2], sheet: TextureView, map: (TextureView, (u32, u32)), map_tex: Texture, ground: Texture,
    pub blades: (Buffer, u32), /// What is heaped on the floor, drawn as the floor is.
    /// How many of them are drawn as what is built, and then how many as ground.
    pub heaps: (Buffer, [u32; 2]),
    /// Which of them each `Program` draws.
    pub slabs: (Buffer, [std::ops::Range<u32>; Program::ALL.len()]), pub instances: Buffer, pub hdr: TextureFormat, pub range: f32, pub clock: Option<Clock>,
    /// What the swarm can keep its grains in: full floats, half floats, or nothing it can draw into (see swarm.rs).
    pub sim: Option<TextureFormat>, /// What lies on the player's eyes: see `pane`.
    pane: Texture, /// How wide that was when it was last sent, and what is in both of its pictures.
    seen: Rc<RefCell<(usize, [Vec<[u8; 4]>; 2])>>, pub to_eyes: BindGroup,
}

/// Timestamps around the frame, read back now and then rather than every frame.
pub struct Clock { pub set: QuerySet, resolve: Buffer, read: Buffer, state: std::sync::Arc<std::sync::atomic::AtomicU8>, wait: u32, pub ms: f32, /// The last measured, until it is taken.
    pub new: Option<f32>, period: f32 }
impl Clock {
    /// Whether this frame is one to measure.
    pub fn due(&mut self) -> bool {
        use std::sync::atomic::Ordering::*;
        if self.state.load(Acquire) == 2 {
            if let Ok(v) = self.read.slice(..).get_mapped_range() { let t: [u64; 2] = bytemuck::pod_read_unaligned(&v[..16]); self.ms = t[1].saturating_sub(t[0]) as f32 * self.period / 1e6; self.new = Some(self.ms); }
            self.read.unmap();
            self.state.store(0, Release);
        }
        self.wait += 1;
        if self.wait < 10 || self.state.load(Acquire) != 0 { return false; }
        self.wait = 0;
        true
    }
    pub fn resolve(&self, e: &mut CommandEncoder) {
        e.resolve_query_set(&self.set, 0..2, &self.resolve, 0);
        e.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, 16);
    }
    pub fn fetch(&self) {
        use std::sync::atomic::Ordering::*;
        self.state.store(1, Release);
        let state = self.state.clone();
        self.read.slice(..).map_async(MapMode::Read, move |r| state.store(if r.is_ok() { 2 } else { 0 }, Release));
    }
}

pub fn texture(d: &Device, label: &str, w: u32, h: u32, format: TextureFormat, usage: TextureUsages) -> Texture {
    d.create_texture(&TextureDescriptor { label: Some(label), size: Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None })
}
fn view(t: &Texture) -> TextureView { t.create_view(&TextureViewDescriptor::default()) }
/// The row of the ground's picture where the tiles begin, under the pools and the names of their stuffs.
const TILES: usize = crate::pools::WIDE + 1;
/// And the one where the heights do: see `highs` in common.wgsl.
const HIGHS: usize = TILES + MAP;
/// And where the clouds do.
pub(crate) const CLOUDS: usize = HIGHS + MAP;
/// And, under those, where whatever else than smoke hangs in the air does.
pub(crate) const GAS: usize = CLOUDS + gem_core::clouds::ACROSS;
/// And, under that, the pages of what lies on walls and ceilings; the list of them is beside the gas: see `faces`.
pub(crate) const FACES: usize = GAS + MAP;
/// And, last of all, the shade of leaves: crowns.rs.
pub(crate) const SHADES: usize = FACES + crate::faces::ROWS;
/// Sparse wet-grain masks appear after all the other ground data.
pub(crate) const POCKETS: usize = SHADES + crate::crowns::ROWS;
/// Every card there is takes a picture so high, and some no higher.
const _: () = assert!(POCKETS + crate::pools::POCKET_ROWS <= 2048 && crate::pools::WIDE <= 2048);
fn send(q: &Queue, t: &Texture, w: u32, h: u32, rgba: &[u8]) {
    if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize { return; }
    q.write_texture(t.as_image_copy(), &rgba[..(w * h * 4) as usize], TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
}
fn image(d: &Device, q: &Queue, label: &str, w: u32, h: u32, format: TextureFormat, rgba: &[u8]) -> Texture {
    let t = texture(d, label, w, h, format, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
    send(q, &t, w, h, rgba);
    t
}

/// Colours as amounts of light and back, looked up: a power for every texel of the atlas took a second on a tablet.
struct Light { of: [f32; 256], /// The least light that is written as each code, and the code to begin looking from.
    least: [f32; 257], near: [u8; Light::STEPS + 1] }
impl Light {
    const STEPS: usize = 4096;
    fn code(v: f32) -> u8 { (v.powf(1. / 2.2) * 255.).round() as u8 }
    fn new() -> Light {
        let least: [f32; 257] = std::array::from_fn(|c| match c { 0 => 0., 256 => f32::INFINITY, _ => {
            // Between two neighbouring floats.
            let (mut a, mut b) = (0f32.to_bits(), 1f32.to_bits());
            while b - a > 1 { let m = a + (b - a) / 2; if Light::code(f32::from_bits(m)) as usize >= c { b = m } else { a = m } }
            f32::from_bits(b)
        } });
        Light { of: std::array::from_fn(|c| (c as f32 / 255.).powf(2.2)), least, near: std::array::from_fn(|i| Light::code(i as f32 / Light::STEPS as f32)) }
    }
    fn write(&self, v: f32) -> u8 {
        let mut c = self.near[((v * Light::STEPS as f32) as usize).min(Light::STEPS)] as usize;
        while v >= self.least[c + 1] { c += 1; }
        c as u8
    }
}
/// A picture and its smaller copies, each half as big as the last. Averages are taken of light, not of its encoding.
fn shrunk(texels: Vec<[u8; 4]>, (mut w, mut h): (u32, u32), levels: u32, light: Option<&Light>, mut out: impl FnMut(u32, (u32, u32), &[[u8; 4]])) {
    out(0, (w, h), &texels);
    let mut px: Vec<[f32; 4]> = texels.iter().map(|t| t.map(|v| light.map_or(v as f32 / 255., |l| l.of[v as usize]))).collect();
    for level in 1..levels {
        let at = |x: u32, y: u32| px[(y * w + x) as usize];
        px = (0..(w / 2) * (h / 2)).map(|i| { let (x, y) = ((i % (w / 2)) * 2, (i / (w / 2)) * 2); let q = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)]; std::array::from_fn(|c| (q[0][c] + q[1][c] + q[2][c] + q[3][c]) * 0.25) }).collect();
        (w, h) = (w / 2, h / 2);
        let bytes: Vec<[u8; 4]> = px.iter().map(|p| p.map(|v| light.map_or_else(|| (v * 255.).round() as u8, |l| l.write(v)))).collect();
        out(level, (w, h), &bytes);
    }
}

fn paper(d: &Device, rows: usize) -> [Texture; 2] {
    [TextureFormat::Rgba8UnormSrgb, TextureFormat::Rgba8Unorm].map(|format| d.create_texture(&TextureDescriptor {
        label: Some("stones"), size: Extent3d { width: pages::WIDE as u32, height: (rows * pages::N + pages::SPARE) as u32, depth_or_array_layers: 1 }, mip_level_count: pages::LEVELS, sample_count: 1, dimension: TextureDimension::D2, format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None,
    }))
}
fn reads(d: &Device, group: &BindGroupLayout, [a, b]: &[Texture; 2], blank: &TextureView) -> BindGroup {
    let (a, b) = (view(a), view(b));
    d.create_bind_group(&BindGroupDescriptor { label: Some("stones"), layout: group, entries: &[&a, &b, blank].iter().enumerate().map(|(i, v)| BindGroupEntry { binding: i as u32, resource: BindingResource::TextureView(v) }).collect::<Vec<_>>() })
}

/// An array of surfaces that repeat, with ever smaller copies for the distance.
fn surface(d: &Device, q: &Queue, layers: Vec<Vec<[u8; 4]>>, size: (u32, u32), color: bool) -> TextureView {
    let levels = size.0.min(size.1).ilog2() - 2;
    let format = if color { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let t = d.create_texture(&TextureDescriptor {
        label: Some("surfaces"), size: Extent3d { width: size.0, height: size.1, depth_or_array_layers: layers.len() as u32 }, mip_level_count: levels, sample_count: 1, dimension: TextureDimension::D2, format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: Some(TextureViewDimension::D2Array),
    });
    let light = if color { Some(Light::new()) } else { None };
    for (layer, texels) in layers.into_iter().enumerate() {
        shrunk(texels, size, levels, light.as_ref(), |level, (w, h), texels| q.write_texture(TexelCopyTextureInfo { texture: &t, mip_level: level, origin: Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: TextureAspect::All }, bytemuck::cast_slice(texels),
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, Extent3d { width: w, height: h, depth_or_array_layers: 1 }));
    }
    t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() })
}

fn composing(d: &Device, layout: &PipelineLayout, name: &str, m: &ShaderModule, hdr: TextureFormat) -> RenderPipeline {
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(name), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(FragmentState { module: m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: hdr, blend: None, write_mask: ColorWrites::ALL })] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::Always), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}
/// What adds its light up in the scene: `stride` and `attributes` of one of it, if it is many, and what counts of it and of what is behind it.
pub fn adding(d: &Device, layout: &PipelineLayout, name: &str, [vs, fs]: [&str; 2], m: &ShaderModule, hdr: TextureFormat, (stride, attributes): (usize, &[VertexAttribute]), (src_factor, dst_factor): (BlendFactor, BlendFactor), depth_stencil: Option<DepthStencilState>) -> RenderPipeline {
    let over = BlendComponent { src_factor, dst_factor, operation: BlendOperation::Add };
    let many = [Some(VertexBufferLayout { array_stride: stride as u64, step_mode: VertexStepMode::Instance, attributes })];
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(name), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: if attributes.is_empty() { &[] } else { &many } },
        fragment: Some(FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: hdr, blend: Some(BlendState { color: over, alpha: over }), write_mask: ColorWrites::ALL })] }),
        primitive: PrimitiveState::default(), depth_stencil, multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}
/// Every lamp, on what it shines on ("light") or in the air on its way ("air lamp"), which is there by a share: `air::gather`.
pub fn lamps(d: &Device, layout: &PipelineLayout, name: &str, m: &ShaderModule, hdr: TextureFormat) -> RenderPipeline {
    adding(d, layout, name, if name == "light" { ["vs", "fs"] } else { ["vs_lamp", "lamp"] }, m, hdr, (size_of::<Glow>(), &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32]), (if name == "light" { BlendFactor::One } else { BlendFactor::Constant }, BlendFactor::One), None)
}
fn effects(d: &Device, layout: &PipelineLayout, m: &ShaderModule, hdr: TextureFormat) -> RenderPipeline {
    let behind = DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::LessEqual), stencil: StencilState::default(), bias: DepthBiasState::default() };
    adding(d, layout, "fx", ["vs", "fs"], m, hdr, (size_of::<Mark>(), &vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4, 3 => Unorm8x4, 4 => Uint8x4]), (BlendFactor::One, BlendFactor::OneMinusSrcAlpha), Some(behind))
}

fn holding(d: &Device, layout: &PipelineLayout, m: &ShaderModule, hdr: TextureFormat) -> RenderPipeline {
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("hand"), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout { array_stride: size_of::<Grip>() as u64, step_mode: VertexStepMode::Instance, attributes: &vertex_attr_array![0 => Float32x4, 1 => Uint16x4, 2 => Float32x4] })] },
        fragment: Some(FragmentState { module: m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: hdr, blend: None, write_mask: ColorWrites::ALL })] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::Always), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}
/// What draws arms and what they hold.
fn close_by(d: &Device, layout: &PipelineLayout, m: &ShaderModule, [vs, fs]: [&str; 2]) -> RenderPipeline {
    let plain = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL });
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("close weapon mesh"), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout {
            array_stride: size_of::<crate::weapon_mesh::Vertex>() as u64, step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4, 4 => Float32],
        }), Some(VertexBufferLayout { array_stride: 4, step_mode: VertexStepMode::Instance, attributes: &vertex_attr_array![5 => Uint32] })] },
        fragment: Some(FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[plain(TextureFormat::Rgba8UnormSrgb), plain(TextureFormat::Rgba8Unorm)] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(CompareFunction::Less), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}
/// What draws the slabs: `fs` what is built, `fs_land` open country, `fs_cave` rock nobody cut, `fs_box` ribs and bosses.
fn laying(d: &Device, layout: &PipelineLayout, m: &ShaderModule, entry: &str) -> RenderPipeline {
    let plain = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL });
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(entry), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout { array_stride: size_of::<Slab>() as u64, step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Uint8x4, 3 => Sint16x4, 4 => Snorm8x4, 5 => Snorm8x4, 6 => Snorm8x4, 7 => Snorm8x4, 8 => Unorm8x4] })] },
        fragment: Some(FragmentState { module: m, entry_point: Some(entry), compilation_options: Default::default(), targets: &[plain(TextureFormat::Rgba8UnormSrgb), plain(TextureFormat::Rgba8Unorm)] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(CompareFunction::LessEqual), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}

/// Running water. What it has wetted is only made darker: both pictures take the same sum, which WebGL2 insists on, and the shape
/// is multiplied by 1.
fn running(d: &Device, layout: &PipelineLayout, m: &ShaderModule, entry: &str) -> RenderPipeline {
    let (solid, heaves) = (entry != "soak", entry == "heaves");
    let own = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Snorm8x4, 4 => Snorm8x4, 5 => Unorm8x4, 6 => Uint8x4, 7 => Unorm8x4, 8 => Uint32];
    let more = vertex_attr_array![9 => Uint32x4, 10 => Uint32x4, 11 => Uint32x4, 12 => Uint32x4, 13 => Uint32x4, 14 => Uint32x4, 15 => Uint32];
    let both = [Some(VertexBufferLayout { array_stride: size_of::<Skin>() as u64, step_mode: VertexStepMode::Instance, attributes: &own }), Some(VertexBufferLayout { array_stride: size_of::<crate::streams::Heave>() as u64, step_mode: VertexStepMode::Instance, attributes: &more })];
    let darken = BlendComponent { src_factor: BlendFactor::Dst, dst_factor: BlendFactor::Zero, operation: BlendOperation::Add };
    let onto = |format| Some(ColorTargetState { format, blend: (!solid).then_some(BlendState { color: darken, alpha: darken }), write_mask: ColorWrites::ALL });
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(entry), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some(match entry { "heaves" => "vs_heaves", "falling" => "vs_ices", _ => "vs" }), compilation_options: Default::default(), buffers: if heaves { &both } else { &both[..1] } },
        fragment: Some(FragmentState { module: m, entry_point: Some(if heaves { "fs" } else { entry }), compilation_options: Default::default(), targets: &[onto(TextureFormat::Rgba8UnormSrgb), onto(TextureFormat::Rgba8Unorm)] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(solid), depth_compare: Some(CompareFunction::LessEqual), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}

/// Water in the air: `streams::Drops`, so many grains to each.
fn pouring(d: &Device, layout: &PipelineLayout, m: &ShaderModule) -> RenderPipeline {
    let onto = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL });
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("pours"), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some("vs_pours"), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout { array_stride: size_of::<crate::streams::Drops>() as u64, step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Uint32x2, 4 => Float32] })] },
        fragment: Some(FragmentState { module: m, entry_point: Some("pours"), compilation_options: Default::default(), targets: &[onto(TextureFormat::Rgba8UnormSrgb), onto(TextureFormat::Rgba8Unorm)] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(CompareFunction::LessEqual), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}

impl Gpu {
    /// Whoever calls it first waits for it: on Windows up to most of a second in the browser. So `Renderer::ahead` calls it first.
    pub fn late(&self, which: Late) -> &RenderPipeline {
        self.late[which as usize].get_or_init(|| {
            #[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
            let _pipe = gem_matter::startup::span("lazy-pipeline");
            let (d, layout, m) = (&self.device, &self.layout, read(&self.texts, &self.device, which.place()));
            match which {
                Late::Land => laying(d, layout, m, "fs_land"),
                Late::Cave => laying(d, layout, m, "fs_cave"),
                Late::Dug => laying(d, layout, m, "fs_dug"),
                Late::Box => laying(d, layout, m, "fs_box"),
                Late::ComposeAbove | Late::Compose | Late::Plane | Late::Loads => composing(d, layout, SHADERS[which.place()].0, m, self.hdr),
                Late::LightLow => lamps(d, layout, "light", m, self.hdr),
                Late::FxLow => effects(d, layout, m, self.hdr),
                Late::AirLow => lamps(d, layout, "air lamp", m, self.hdr),
                Late::Hand => holding(d, layout, m, self.hdr),
                Late::Stream => running(d, layout, m, "fs"),
                Late::Fall => running(d, layout, m, "falling"),
                Late::Pour => pouring(d, layout, m),
                Late::Heave => running(d, layout, m, "heaves"),
                Late::Soak => running(d, layout, m, "soak"),
                Late::Struck => close_by(d, &self.cornered, m, ["vs_struck", "fs_struck"]),
            }
        })
    }
    /// Whether there is yet what walks to a lamp on floors without great heights only. Until then what every floor can be drawn with,
    /// and the land and the title are, draws those too, and `Level::tall` writes their heights for it.
    pub fn low(&self) -> bool { self.to_make(Late::low).is_none() }
    /// What draws the light in the air, or nothing until all of it is there.
    pub fn air(&self) -> Option<[&RenderPipeline; 4]> { self.air.all() }
    pub fn hole(&self) -> &RenderPipeline { self.hole.get_or_init(|| crate::beyond::laying(&self.device, &self.layout, read(&self.texts, &self.device, HOLE), self.hdr)) }
    pub fn opening(&self) -> &RenderPipeline { self.opening.get_or_init(|| crate::beyond::opening(&self.device, &self.layout, read(&self.texts, &self.device, HOLE))) }
    /// The same card with the same programs and pictures, for drawing another place: whatever tells of a place is its own.
    pub fn twin(&self) -> Gpu {
        let (d, q) = (&self.device, &self.queue);
        let globals = d.create_buffer(&BufferDescriptor { label: Some("globals"), size: size_of::<Globals>() as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let ground = image(d, q, "ground", self.ground.width(), self.ground.height(), TextureFormat::Rgba8Unorm, &[]);
        let map_tex = image(d, q, "ui map", 1, 1, TextureFormat::Rgba8Unorm, &[0; 4]);
        let map = (view(&map_tex), (1, 1));
        let common = common(d, &self.shared, &globals, &self.atlas, &ground, &self.sheet, &map.0, &self.samplers, &self.surfaces);
        let stones = (paper(d, 1), 1);
        let to_draw = reads(d, &self.group, &stones.0, &self.blank);
        Gpu { texts: self.texts.clone(), late: self.late.clone(), hole: self.hole.clone(), opening: self.opening.clone(), air: self.air.clone(), layout: self.layout.clone(), cornered: self.cornered.clone(), info: self.info.clone(), pipes: self.pipes.clone(), group: self.group.clone(), bodies: self.bodies.clone(), corners: self.corners.clone(),
            shared: self.shared.clone(), samplers: self.samplers.clone(), blank: self.blank.clone(), surfaces: self.surfaces.clone(), pages: stones, to_draw, globals, common, atlas: self.atlas.clone(), sheet: self.sheet.clone(), map, map_tex, ground,
            blades: (vertices(d, 64), 0), heaps: (vertices(d, 64), [0; 2]), slabs: (vertices(d, 64), Default::default()), instances: vertices(d, 1 << 19), hdr: self.hdr, range: self.range, clock: None, sim: self.sim, pane: self.pane.clone(), seen: self.seen.clone(), to_eyes: self.to_eyes.clone(), device: d.clone(), queue: q.clone() }
    }
    /// Both pictures of what lies on the player's eyes.
    pub fn see(&self, p: &crate::pane::Pane) {
        let mut seen = self.seen.borrow_mut();
        if seen.0 != p.w { *seen = (p.w, Default::default()); }
        for ((texels, y), had) in [(&p.look, 0), (&p.bend, MOST.1 as u32)].into_iter().zip(&mut seen.1) {
            let rows = crate::pane::news(had, texels, p.w);
            if rows.is_empty() { continue; }
            self.queue.write_texture(TexelCopyTextureInfo { texture: &self.pane, mip_level: 0, origin: Origin3d { x: 0, y: y + rows.start as u32, z: 0 }, aspect: TextureAspect::All }, bytemuck::cast_slice(&texels[rows.start * p.w..rows.end * p.w]), TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(p.w as u32 * 4), rows_per_image: None }, Extent3d { width: p.w as u32, height: rows.len() as u32, depth_or_array_layers: 1 });
        }
    }
    /// Makes one more of those, and says whether there was one.
    pub fn prepare_air(&self) -> bool { self.air.one_more(&self.device, &self.layout, self.hdr, read(&self.texts, &self.device, AIR)) }
    pub fn slabs_by(&self, which: Program) -> &RenderPipeline { match which { Program::Built => &self.pipes.level, Program::Land => self.late(Late::Land), Program::Cave => self.late(Late::Cave), Program::Dug => self.late(Late::Dug), Program::Box => self.late(Late::Box) } }
    /// Makes one program that draws some of these slabs and is not there yet. Says whether there was one.
    pub fn one_for(&self, slabs: &[Slab]) -> bool {
        let late = |k: Program| match k { Program::Built => None, Program::Land => Some(Late::Land), Program::Cave => Some(Late::Cave), Program::Dug => Some(Late::Dug), Program::Box => Some(Late::Box) };
        let next = Program::ALL.into_iter().filter(|k| slabs.iter().any(|s| s.program() == *k)).filter_map(late).find(|l| self.late[*l as usize].get().is_none());
        if let Some(l) = next { self.late(l); }
        next.is_some()
    }
    /// The first of `these` that is still to be made.
    pub fn to_make(&self, these: impl Fn(Late) -> bool) -> Option<Late> { Late::ALL.into_iter().find(|k| these(*k) && self.late[*k as usize].get().is_none()) }
    pub fn new(adapter: &Adapter, device: Device, queue: Queue, out: TextureFormat, sheet: (u32, u32, &[u8]), atlas: &Atlas) -> Gpu {
        let d = &device;
        // Light adds up past white. Where half floats cannot be blended into, eight bits hold a quarter of the range each.
        let can = |f| { let t = adapter.get_texture_format_features(f); t.allowed_usages.contains(TextureUsages::RENDER_ATTACHMENT) && t.flags.contains(TextureFormatFeatureFlags::BLENDABLE | TextureFormatFeatureFlags::FILTERABLE) };
        let (hdr, range) = if can(TextureFormat::Rgba16Float) { (TextureFormat::Rgba16Float, 1.) } else { (TextureFormat::Rgba8Unorm, 4.) };
        let sim = [TextureFormat::Rgba32Float, TextureFormat::Rgba16Float].into_iter().find(|f| adapter.get_texture_format_features(*f).allowed_usages.contains(TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING));

        let tex = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let array = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2Array, multisampled: false }, count: None };
        let filter = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None };
        let shared = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("shared"), entries: &[
            BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            tex(1), tex(2), tex(3), tex(4), tex(5),
            filter(6), filter(7), array(8), array(9), array(10), array(11),
        ] });
        let group = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("pass"), entries: &[tex(0), tex(1), tex(2)] });
        let eyes = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("eyes"), entries: &[tex(0)] });
        let layout = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&shared), Some(&group)], immediate_size: 0 });

        let texts = Rc::new(Texts::default());
        let m = |k| read(&texts, d, k);
        let depth = |write, compare| Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(compare), stencil: StencilState::default(), bias: DepthBiasState::default() });
        // The names of both ends of it, "vs/fs", or only the second where the first is `vs`.
        let pipe = |label: &str, m: &ShaderModule, entry: &str, buffers: &[Option<VertexBufferLayout>], targets: &[Option<ColorTargetState>], depth_stencil| { let (vs, entry) = entry.split_once('/').unwrap_or(("vs", entry)); d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(label), layout: Some(&layout),
            vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
            fragment: Some(FragmentState { module: m, entry_point: Some(entry), compilation_options: Default::default(), targets }),
            primitive: PrimitiveState::default(), depth_stencil, multisample: MultisampleState::default(), multiview_mask: None, cache: None,
        }) };
        let plain = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL });
        let blend = |format, src, dst| { let c = BlendComponent { src_factor: src, dst_factor: dst, operation: BlendOperation::Add }; Some(ColorTargetState { format, blend: Some(BlendState { color: c, alpha: BlendComponent { src_factor: BlendFactor::One, dst_factor: dst, operation: BlendOperation::Add } }), write_mask: ColorWrites::ALL }) };
        let inst = |stride: usize, attributes| Some(VertexBufferLayout { array_stride: stride as u64, step_mode: VertexStepMode::Instance, attributes });
        let gbuffer = [plain(TextureFormat::Rgba8UnormSrgb), plain(TextureFormat::Rgba8Unorm)];
        // Bodies: four textures read texel by texel in the vertex shader, which WebGL2 can do with nothing filtered.
        let fetch = |binding, sample_type| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX, ty: BindingType::Texture { sample_type, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let bodies = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("bodies"), entries: &[fetch(0, TextureSampleType::Uint), fetch(1, TextureSampleType::Float { filterable: false }), fetch(2, TextureSampleType::Uint), fetch(3, TextureSampleType::Uint)] });
        let corners = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("posed corners"), entries: &[fetch(0, TextureSampleType::Float { filterable: false })] });
        let cornered = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some("posed corners"), bind_group_layouts: &[Some(&shared), Some(&group), Some(&corners)], immediate_size: 0 });
        let posed = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some("bodies"), bind_group_layouts: &[Some(&shared), Some(&group), Some(&bodies)], immediate_size: 0 });
        let body = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("body"), layout: Some(&posed),
            vertex: VertexState { module: m(9), entry_point: Some("vs_body"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(FragmentState { module: m(9), entry_point: Some("fs"), compilation_options: Default::default(), targets: &gbuffer }),
            primitive: PrimitiveState::default(), depth_stencil: depth(true, CompareFunction::Less), multisample: MultisampleState::default(), multiview_mask: None, cache: None,
        });
        let pipes = Pipes { body,
            grass: pipe("grass", m(10), "fs", &[inst(size_of::<Blade>(), &vertex_attr_array![0 => Float32x4, 1 => Unorm8x4, 2 => Unorm8x4])], &gbuffer, depth(true, CompareFunction::Less)),
            level: laying(d, &layout, m(0), "fs"),
            grain: pipe("grain", m(9), "fs", &[inst(size_of::<Dot>(), &vertex_attr_array![0 => Uint16x4, 1 => Unorm8x4, 2 => Uint8x4])], &gbuffer, depth(true, CompareFunction::Less)),
            light: lamps(d, &layout, "light", m(1), hdr),
            fx: effects(d, &layout, m(3), hdr),
            pick: pipe("bloom pick", m(4), "pick", &[], &[plain(hdr)], None),
            down: pipe("bloom down", m(4), "down", &[], &[plain(hdr)], None),
            finish: d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("final"), layout: Some(&d.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some("final"), bind_group_layouts: &[Some(&shared), Some(&group), Some(&eyes)], immediate_size: 0 })),
                vertex: VertexState { module: m(5), entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(FragmentState { module: m(5), entry_point: Some("fs"), compilation_options: Default::default(), targets: &[plain(PICTURE)] }),
                primitive: PrimitiveState::default(), depth_stencil: None, multisample: MultisampleState::default(), multiview_mask: None, cache: None,
            }),
            window: pipe("window", m(8), "fs", &[], &[plain(out)], None),
            ui: pipe("ui", m(6), "fs", &[inst(size_of::<UiQuad>(), &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Uint8x4])], &[blend(PICTURE, BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha)], None),
            weapon_mesh: close_by(d, &cornered, m(WEAPON_MESH), ["vs", "fs"]),
        };

        // Up close every texel is a hard square; far off, smaller pictures stand in and nothing sparkles.
        let samplers = [
            d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() }),
            d.create_sampler(&SamplerDescriptor { address_mode_u: AddressMode::Repeat, address_mode_v: AddressMode::Repeat, mag_filter: FilterMode::Nearest, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, ..Default::default() }),
        ];
        const N: u32 = gem_matter::lay::ROUND as u32;
        let flat = |color| surface(d, &queue, crate::laid::flats(color), (N, N), color);
        let wall = |color| surface(d, &queue, crate::laid::layers(color), (N, N), color);
        let surfaces = [flat(true), flat(false), wall(true), wall(false)];
        let globals = d.create_buffer(&BufferDescriptor { label: Some("globals"), size: size_of::<Globals>() as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let blank = view(&image(d, &queue, "blank", 1, 1, TextureFormat::Rgba8Unorm, &[0; 4]));
        // Nothing on it has a shape for the light to fall on.
        let pages = [view(&image(d, &queue, "atlas colour", atlas.w, atlas.h, TextureFormat::Rgba8UnormSrgb, &atlas.color)), blank.clone()];
        let sheet = view(&image(d, &queue, "ui sheet", sheet.0, sheet.1, TextureFormat::Rgba8Unorm, sheet.2));
        let map_tex = image(d, &queue, "ui map", 1, 1, TextureFormat::Rgba8Unorm, &[0; 4]);
        let map = (view(&map_tex), (1, 1));
        // The pools, a row that names their stuffs, and the tiles: one picture, for WebGL 2 lets a pipeline have no more than sixteen.
        let ground = image(d, &queue, "ground", crate::pools::WIDE as u32, (POCKETS + crate::pools::POCKET_ROWS) as u32, TextureFormat::Rgba8Unorm, &[]);
        let common = common(d, &shared, &globals, &pages, &ground, &sheet, &map.0, &samplers, &surfaces);
        let stones = (paper(d, 1), 1);
        let to_draw = reads(d, &group, &stones.0, &blank);
        let slabs = (vertices(d, 64), Default::default());
        let pane = image(d, &queue, "eyes", MOST.0 as u32, MOST.1 as u32 * 2, TextureFormat::Rgba8Unorm, &[]);
        let to_eyes = d.create_bind_group(&BindGroupDescriptor { label: Some("eyes"), layout: &eyes, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&view(&pane)) }] });
        let (blades, heaps) = ((vertices(d, 64), 0), (vertices(d, 64), [0; 2]));
        let instances = vertices(d, 1 << 19);
        let clock = d.features().contains(Features::TIMESTAMP_QUERY).then(|| Clock {
            set: d.create_query_set(&QuerySetDescriptor { label: None, ty: QueryType::Timestamp, count: 2 }),
            resolve: d.create_buffer(&BufferDescriptor { label: None, size: 256, usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC, mapped_at_creation: false }),
            read: d.create_buffer(&BufferDescriptor { label: None, size: 16, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false }),
            state: Default::default(), wait: 0, ms: 0., new: None, period: queue.get_timestamp_period(),
        });
        Gpu { texts, late: Default::default(), hole: Default::default(), opening: Default::default(), air: Default::default(), layout, cornered, info: adapter.get_info(), pipes, group, bodies, corners, shared, samplers, blank, surfaces, pages: stones, to_draw, globals, common, atlas: pages, sheet, map, map_tex, ground, blades, heaps, slabs, instances, hdr, range, clock, sim, pane, seen: Default::default(), to_eyes, device, queue }
    }

    /// `picture`: one of that size to go on drawing into, for a pour may be about to begin from what is in it.
    pub fn targets(&self, sizes: Sizes, picture: Option<TextureView>) -> Targets {
        let d = &self.device;
        let Sizes { picture: (w, h), grid, div, game, air, .. } = sizes;
        let target = |label, w, h, f| view(&texture(d, label, w, h, f, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING));
        let (color, shape) = (target("colour", grid.0, grid.1, TextureFormat::Rgba8UnormSrgb), target("shape", grid.0, grid.1, TextureFormat::Rgba8Unorm));
        let depth = view(&texture(d, "depth", grid.0, grid.1, DEPTH, TextureUsages::RENDER_ATTACHMENT));
        let (light, scene) = (target("light", grid.0.div_ceil(div.1), grid.1.div_ceil(div.1), self.hdr), target("scene", grid.0, grid.1, self.hdr));
        let bloom = [4, 16].map(|k| target("bloom", game.0.div_ceil(k), game.1.div_ceil(k), self.hdr));
        let picture = picture.unwrap_or_else(|| target("picture", w, h, PICTURE));
        let air = target("air", grid.0.div_ceil(air), grid.1.div_ceil(air), self.hdr);
        let bind = |a: &TextureView, b: &TextureView, c: &TextureView| d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.group, entries: &[a, b, c].map(BindingResource::TextureView).iter().enumerate().map(|(i, r)| BindGroupEntry { binding: i as u32, resource: r.clone() }).collect::<Vec<_>>() });
        let one = |a: &TextureView| bind(a, &self.blank, &self.blank);
        Targets {
            to_lay: bind(&air, &shape, &self.blank), air,
            to_light: bind(&color, &shape, &self.blank), to_compose: bind(&color, &shape, &light),
            to_bloom: [one(&scene), one(&bloom[0])], to_final: bind(&scene, &bloom[0], &bloom[1]), to_window: bind(&picture, &shape, &self.blank),
            sizes, size: (w, h), div, grid, color, shape, depth, light, scene, bloom, picture,
        }
    }

    /// What the load lens is drawn from: the colours and the shapes, and what is asked of what is there.
    pub fn to_loads(&self, t: &Targets, asked: &TextureView) -> BindGroup {
        self.device.create_bind_group(&BindGroupDescriptor { label: Some("loads"), layout: &self.group, entries: &[&t.color, &t.shape, asked].iter().enumerate().map(|(i, v)| BindGroupEntry { binding: i as u32, resource: BindingResource::TextureView(v) }).collect::<Vec<_>>() })
    }

    pub fn send_tiles(&self, texels: &[[u8; 4]]) { if texels.len() >= MAP * MAP { self.send_ground(0, TILES, bytemuck::cast_slice(texels), MAP, (MAP, MAP)); } }

    /// What else than smoke hangs over the first `rows` rows of tiles: under the clouds, tile for tile.
    pub fn send_gas(&self, texels: &[[u8; 4]], rows: usize) { self.send_ground(0, GAS, bytemuck::cast_slice(texels), MAP, (MAP, rows)); }

    /// Heights in sixteen bits: two pictures of `MAP` by `MAP` side by side, with room for two more.
    pub fn send_highs(&self, texels: &[[u8; 4]]) { if !texels.is_empty() { self.send_ground(0, HIGHS, bytemuck::cast_slice(texels), 2 * MAP, (2 * MAP, MAP)); } }

    /// Snow on roofs: the two pictures beside those.
    pub fn send_roofs(&self, texels: &[[u8; 4]]) { self.send_ground(2 * MAP, HIGHS, bytemuck::cast_slice(texels), 2 * MAP, (2 * MAP, MAP)); }

    /// What is out of the walls: beside the tiles.
    pub fn send_marks(&self, texels: &[[u8; 4]]) { use crate::marks::{TALL, WIDE}; self.send_ground(MAP, TILES, bytemuck::cast_slice(texels), WIDE, (WIDE, TALL)); }

    /// What stands over the land by night: beside what hangs in the air. See `heavens.rs`.
    pub fn send_heavens(&self, (x, y): (usize, usize), texels: &[[u8; 4]], row: usize) { self.send_ground(MAP + x, GAS + y, bytemuck::cast_slice(texels), row, (row, texels.len() / row)); }

    /// Whole rows of the clouds, from this one on.
    pub fn send_clouds(&self, row: usize, texels: &[[u8; 4]]) { use crate::clouds::WIDE; self.send_ground(0, CLOUDS + row, bytemuck::cast_slice(texels), WIDE, (WIDE, texels.len() / WIDE)); }

    pub fn send_shade(&self, ((x, y), texels, row, size): ((usize, usize), &[[u8; 4]], usize, (usize, usize))) { self.send_ground(x, SHADES + y, bytemuck::cast_slice(texels), row, size); }

    /// Part of the picture of what lies on the floor: `texels` starts at its first and goes on for whole rows of `row`.
    pub fn send_ground(&self, x: usize, y: usize, texels: &[u8], row: usize, (w, h): (usize, usize)) {
        let into = TexelCopyTextureInfo { texture: &self.ground, mip_level: 0, origin: Origin3d { x: x as u32, y: y as u32, z: 0 }, aspect: TextureAspect::All };
        let end = ((h - 1) * row + w) * 4;
        self.queue.write_texture(into, &texels[..end], TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row as u32 * 4), rows_per_image: None }, Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 });
    }

    pub fn send_map(&mut self, w: u32, h: u32, rgba: &[u8]) {
        if w == 0 || h == 0 { return; }
        if self.map.1 != (w, h) {
            self.map_tex = image(&self.device, &self.queue, "ui map", w, h, TextureFormat::Rgba8Unorm, &[]);
            self.map = (view(&self.map_tex), (w, h));
            self.common = common(&self.device, &self.shared, &self.globals, &self.atlas, &self.ground, &self.sheet, &self.map.0, &self.samplers, &self.surfaces);
        }
        send(&self.queue, &self.map_tex, w, h, rgba);
    }

    /// Puts a picture that was taken later in its place on the page of them.
    pub fn picture(&self, x: u32, y: u32, p: &gem_art::Picture) {
        let to = TexelCopyTextureInfo { origin: Origin3d { x, y, z: 0 }, ..self.atlas[0].texture().as_image_copy() };
        self.queue.write_texture(to, &p.rgba, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(p.w * 4), rows_per_image: None }, Extent3d { width: p.w, height: p.h, depth_or_array_layers: 1 });
    }

    /// Forgets the last scene: whatever is sent only when it changes would else stay for the next one. All fields are named here,
    /// so that a new one has to be thought of.
    pub fn wipe(&mut self) {
        let Gpu { ground, blades, heaps, slabs, info: _, pipes: _, late: _, hole: _, opening: _, texts: _, air: _, layout: _, cornered: _, group: _, bodies: _, corners: _, shared: _, samplers: _, blank: _, surfaces: _, pages: _, to_draw: _, globals: _, common: _, atlas: _, sheet: _, map: _, map_tex: _, instances: _, hdr: _, range: _, clock: _, sim: _, pane: _, seen: _, to_eyes: _, device: _, queue: _ } = self;
        (blades.1, heaps.1, slabs.1) = (0, [0; 2], Default::default());
        let (w, h) = (ground.width() as usize, ground.height() as usize);
        self.send_ground(0, 0, &vec![0; w * h * 4], w, (w, h));
    }

    pub fn send_slabs(&mut self, slabs: &[Slab]) {
        let bytes: &[u8] = bytemuck::cast_slice(slabs);
        if self.slabs.0.size() < bytes.len() as u64 { self.slabs.0 = vertices(&self.device, bytes.len()); }
        self.queue.write_buffer(&self.slabs.0, 0, bytes);
        // `Level::build` has put them in this order.
        self.slabs.1 = Program::ALL.map(|k| slabs.partition_point(|s| s.program() < k) as u32..slabs.partition_point(|s| s.program() <= k) as u32);
    }

    /// What of the page is not as the card has it.
    pub fn send_pages(&mut self, from: &mut Pages) {
        static LIGHT: std::sync::OnceLock<Light> = std::sync::OnceLock::new();
        if from.fresh.is_empty() { return; }
        let grows = from.rows() > self.pages.1;
        #[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
        let _upload = gem_matter::startup::span(if grows { "terrain-page-reupload" } else { "terrain-page-delta" });
        if grows {
            #[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
            let _textures = gem_matter::startup::span("terrain-page-textures");
            // With room for what comes, but never more than any card has.
            let rows = from.rows().next_multiple_of(8).min(from.most.max(pages::MOST));
            self.pages = (paper(&self.device, rows), rows);
            self.to_draw = reads(&self.device, &self.group, &self.pages.0, &self.blank);
            from.fresh.clone_from(&from.all);
        }
        for p in std::mem::take(&mut from.fresh) { for (k, to) in self.pages.0.iter().enumerate() {
            let texels = (p.at.1..p.at.1 + p.size.1).flat_map(|v| from.sides[k][v * pages::WIDE + p.at.0..][..p.size.0].iter().copied()).collect();
            let light = (k == 0).then(|| LIGHT.get_or_init(Light::new));
            shrunk(texels, (p.size.0 as u32, p.size.1 as u32), pages::LEVELS, light, |level, (w, h), texels| self.queue.write_texture(TexelCopyTextureInfo { texture: to, mip_level: level, origin: Origin3d { x: p.at.0 as u32 >> level, y: p.at.1 as u32 >> level, z: 0 }, aspect: TextureAspect::All }, bytemuck::cast_slice(texels),
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, Extent3d { width: w, height: h, depth_or_array_layers: 1 }));
        } }
    }

    pub fn send_heaps(&mut self, slabs: &mut [Slab]) {
        slabs.sort_by_key(|s| s.program());
        let built = slabs.partition_point(|s| s.program() < Program::Dug);
        let slabs = &*slabs;
        let bytes: &[u8] = bytemuck::cast_slice(slabs);
        if self.heaps.0.size() < bytes.len() as u64 { self.heaps.0 = vertices(&self.device, bytes.len()); }
        if !bytes.is_empty() { self.queue.write_buffer(&self.heaps.0, 0, bytes); }
        self.heaps.1 = [built as u32, (slabs.len() - built) as u32];
    }

    /// `anew`: which of them the card does not have yet.
    pub fn send_blades(&mut self, blades: &[Blade], anew: &[std::ops::Range<usize>]) {
        let all: &[u8] = bytemuck::cast_slice(blades);
        if self.blades.0.size() < all.len() as u64 { self.blades.0 = vertices(&self.device, all.len()); }
        for a in anew.iter().filter(|a| !a.is_empty()) { self.queue.write_buffer(&self.blades.0, (a.start * size_of::<Blade>()) as u64, bytemuck::cast_slice(&blades[a.clone()])); }
        self.blades.1 = blades.len() as u32;
    }

    /// All of a frame's instances in one write.
    pub fn send_instances(&mut self, bytes: &[u8]) {
        if self.instances.size() < bytes.len() as u64 { self.instances = vertices(&self.device, bytes.len()); }
        if !bytes.is_empty() { self.queue.write_buffer(&self.instances, 0, bytes); }
    }
}

pub fn vertices(d: &Device, bytes: usize) -> Buffer {
    d.create_buffer(&BufferDescriptor { label: Some("instances"), size: bytes.next_power_of_two() as u64, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false })
}

fn common(d: &Device, layout: &BindGroupLayout, globals: &Buffer, atlas: &[TextureView; 2], ground: &Texture, sheet: &TextureView, map: &TextureView, samplers: &[Sampler; 2], surfaces: &[TextureView; 4]) -> BindGroup {
    let t = |binding, v| BindGroupEntry { binding, resource: BindingResource::TextureView(v) };
    let ground = view(ground);
    d.create_bind_group(&BindGroupDescriptor { label: Some("shared"), layout, entries: &[
        BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }, t(1, &atlas[0]), t(2, &atlas[1]), t(3, &ground), t(4, sheet), t(5, map),
        BindGroupEntry { binding: 6, resource: BindingResource::Sampler(&samplers[0]) }, BindGroupEntry { binding: 7, resource: BindingResource::Sampler(&samplers[1]) },
        t(8, &surfaces[0]), t(9, &surfaces[1]), t(10, &surfaces[2]), t(11, &surfaces[3]),
    ] })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What it was before it was looked up: every texel through the power and back, over the surfaces there are.
    #[test]
    fn looked_up_light_is_the_same_light() {
        use gem_matter::lay::{Deep, ROUND, Side, leaf};
        let (w, h) = (ROUND as u32, ROUND as u32);
        for color in [true, false] { for (side, look) in [(Side::Floor, 0), (Side::Ceiling, 5), (Side::Wall, 4)] {
            let texels = crate::laid::texels(leaf(side, look, Deep::Face), color);
            let (into, out) = if color { (2.2, 1. / 2.2) } else { (1., 1.) };
            let mut want: Vec<Vec<u8>> = vec![];
            let (mut px, mut a, mut b): (Vec<[f32; 4]>, _, _) = (texels.iter().map(|t| t.map(|v| (v as f32 / 255.).powf(into))).collect(), w, h);
            for _ in 0..5 {
                want.push(px.iter().flatten().map(|v| (v.powf(out) * 255.).round() as u8).collect());
                let at = |x: u32, y: u32| px[(y * a + x) as usize];
                px = (0..(a / 2) * (b / 2)).map(|i| { let (x, y) = ((i % (a / 2)) * 2, (i / (a / 2)) * 2); std::array::from_fn(|c| (at(x, y)[c] + at(x + 1, y)[c] + at(x, y + 1)[c] + at(x + 1, y + 1)[c]) * 0.25) }).collect();
                (a, b) = (a / 2, b / 2);
            }
            let (light, mut n) = (Light::new(), 0);
            shrunk(texels, (w, h), 5, color.then_some(&light), |level, _, t| { n += 1; assert!(bytemuck::cast_slice::<_, u8>(t) == want[level as usize], "{side:?} {look} colour {color} level {level}"); });
            assert_eq!(n, 5);
        } }
    }
    /// WebGL 2 has sixteen places for pictures, and this counts the most any one pipeline is laid out for.
    #[test]
    fn no_pipeline_has_more_pictures_than_webgl_has_places() {
        let pictures = |s: &str, group: u32| s.lines().filter(|l| l.starts_with(&format!("@group({group})")) && l.contains(": texture_")).count();
        let common = include_str!("shaders/common.wgsl");
        let shared = pictures(common, 0) + pictures(common, 1);
        for (name, s) in [("grain", include_str!("shaders/grain.wgsl")), ("swarm_draw", include_str!("shaders/swarm_draw.wgsl")), ("swarm_step", include_str!("shaders/swarm_step.wgsl")), ("ether_pour", include_str!("shaders/ether_pour.wgsl"))] {
            assert!(shared + pictures(s, 2) <= 16, "{name} is laid out for {} pictures", shared + pictures(s, 2));
        }
    }

    #[test]
    fn shader_slots_match_the_pipeline_modules() {
        assert_eq!(SHADERS[..ABOVE].iter().map(|m| m.0).collect::<Vec<_>>(),
            ["level", "light", "compose", "fx", "bloom", "final", "ui", "hand", "window", "grain", "grass", "air", "hole", "weapon_mesh"]);
        assert_eq!([HAND, AIR, HOLE].map(|i| SHADERS[i].0), ["hand", "air", "hole"]);
    }
}
