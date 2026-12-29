//! The ether: the pixels everything is made of, on their way from one thing to another. No state lives on the card; each
//! pixel's place is a formula of the time, worked out where it is drawn.
//!
//! Pours take a whole picture, interface and all, and bend it into the next. Motes are single pixels between the world and
//! the interface: a grain of a monster is a thing with rules of its own until it reaches the glass, and one of these from
//! there to the purse. Dust in the beam is a formula too. Flame, smoke, sparks and crumbs, which decide nothing, are the
//! swarm: simulated on the card alone (swarm.rs), and born here.

use crate::camera::{Camera, V3};
use crate::gpu::{DEPTH, Gpu, PICTURE, Targets, Waits};
use crate::level::Level;
use bytemuck::{Pod, Zeroable};
use gem_core::map::MobKind;
use gem_core::places::PlaceId;
use gem_core::powers::Verb;
use gem_core::{Ev, Event, World};
use gem_core::props::stance;
use gem_core::tuning::crown::GAP_DEEP;
use gem_matter::Stuff as Stuffs;
use gem_matter::{Act, Part, bank::sears, pose, yaw};
#[path = "swarm.rs"]
mod swarm;
#[path = "flung.rs"]
pub mod flung;
use swarm::{Birth, Kind, Swarm};
use gem_ui::{Screen, UiFrame};
use std::f32::consts::PI;
use wgpu::*;

macro_rules! wgsl { ($f:literal) => { concat!(include_str!("shaders/common.wgsl"), "\n", include_str!(concat!("shaders/", $f, ".wgsl"))) } }
/// Translated to GLSL by the same test as the rest.
pub const SHADERS: [(&str, &str); 5] = [("ether pour", wgsl!("ether_pour")), ("ether mote", wgsl!("ether_mote")), ("ether copy", wgsl!("ether_copy")), ("swarm step", wgsl!("swarm_step")), ("swarm", wgsl!("swarm_draw"))];

// ------------------------------------------------------------------ pictures
/// How one picture becomes the next. The numbers are the shader's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Manner { Fade, Condense, Sag, Unsag, Descend, Drain, Bleed, Rise, Boot }
impl Manner {
    /// Seconds. The short ones answer a button and must be over before the eye has finished moving.
    fn long(self) -> f32 { match self { Manner::Fade => 0.25, Manner::Condense | Manner::Unsag => 0.17, Manner::Sag => 0.18, Manner::Descend => 1.15, Manner::Drain => 0.95, Manner::Bleed | Manner::Rise | Manner::Boot => 1.2 } }
    /// Up to which share of its way nothing is to be seen of the next picture.
    fn hides(self) -> f32 { match self { Manner::Descend | Manner::Drain => 0.45, Manner::Boot => 0.36, _ => 0. } }
    fn full(self) -> bool { self as u8 >= Manner::Descend as u8 }
    /// What it is to the ear, as `Renderer::pour` numbers them.
    fn kind(self) -> u8 { match self { Manner::Boot => 0, Manner::Condense | Manner::Fade => 1, Manner::Descend => 2, Manner::Drain => 3, Manner::Sag | Manner::Unsag => 4, Manner::Bleed => 5, Manner::Rise => 6 } }
}
/// What a picture was of, as far as pouring goes.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Shown { screen: Screen, floor: Option<(u32, PlaceId)> }

fn manner(a: Shown, b: Shown, calm: bool) -> Option<Manner> {
    use Screen::*;
    let moved = a.floor.is_some() && b.floor.is_some() && a.floor != b.floor;
    if a.screen == b.screen && !moved { return None; }
    Some(match (a.screen, b.screen) {
        _ if calm => Manner::Fade,
        (Boot, _) => Manner::Boot,
        (_, Lost) => Manner::Bleed,
        (_, Won) => Manner::Rise,
        // A run begins, from the title or from the end of the last one.
        _ if moved && matches!(a.screen, Lost | Won) || a.floor.is_none() && b.floor.is_some() => Manner::Descend,
        (Channel, _) | (_, Channel) => Manner::Rise,
        (Floor, _) | (_, Floor) => Manner::Drain,
        _ if moved => Manner::Drain,
        (Play, _) => Manner::Sag,
        (_, Play) => Manner::Unsag,
        _ => Manner::Condense,
    })
}

/// The frame as the ether sees it.
pub struct Now<'a> {
    pub world: Option<&'a World>, pub cam: &'a Camera, pub level: &'a Level, /// The lantern's flame, in picture pixels.
    pub flame: Option<(f32, f32)>, /// Where the held firearm's report begins this frame.
    pub muzzle: Option<V3>, pub ui: &'a UiFrame, /// Picture pixels to an interface pixel.
    pub ui_scale: f32, /// Pixels of the picture to one of the game's.
    pub fine: u32, pub calm: bool, /// A machine that would rather move blocks of four.
    pub weak: bool, /// Where a charge is running through the wet.
    pub struck: &'a [(f32, f32)], /// What came out of the walls just now.
    pub broke: &'a [crate::broke::Bit], pub dt: f32, pub alpha: f32,
}

// ------------------------------------------------------------------ motes
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Mote { a: [f32; 4], b: [f32; 4], p: [f32; 4], color: [u8; 4], meta: [u8; 4] }

/// One end of a mote's way.
#[derive(Clone, Copy, Debug)]
pub enum End { World(V3), /// Picture pixels.
    Glass(f32, f32) }
/// What a mote is, apart from where it goes.
#[derive(Clone, Copy)]
pub struct Stuff { pub rgb: [u8; 3], /// How much of it is light of its own.
    pub glow: f32, /// In half texels of the art.
    pub size: u8, pub life: f32, /// Seconds from now until it is born.
    pub wait: f32 }
/// How a sent mote goes: thrown off by `pop` first, on a way that bows by `bend` of its length.
#[derive(Clone, Copy, Default)]
pub struct Bend { pub pop: V3, pub bend: f32, pub turns: Turn }
/// Whether it becomes ether as it goes, or starts as ether and turns into itself.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Turn { #[default] Never, Into, From, /// Already at speed, and becomes ether; or stays what it is.
    SwiftInto = 5, Swift = 4 }
/// How a thrown mote moves.
#[derive(Clone, Copy)]
pub struct Throw { pub fall: f32, pub drag: f32, pub floor: f32, pub wander: f32 }

pub const ETHER: [u8; 3] = [120, 240, 220];
const FIRE: [[u8; 3]; 3] = [[255, 132, 40], [255, 196, 92], [214, 74, 26]];
const GEM: [[u8; 3]; 3] = [[124, 226, 214], [226, 255, 248], [44, 132, 146]];
const BRASS: [[u8; 3]; 3] = [[255, 210, 110], [255, 236, 170], [196, 140, 60]];
/// About as big as a grain.
const BIT: Stuff = Stuff { rgb: ETHER, glow: 0., size: 3, life: 0.9, wait: 0. };

// ------------------------------------------------------------------ what a power looks like
/// What it costs comes out of the vessel in so many pixels, and so many more show what it does.
const COST: usize = 16;
const SIGN: usize = 54;
/// How soon the air stops them, a second. Thrown at the length of their way times this, they come to rest at the end of it.
const STOPS: f32 = 6.;
/// Where a power works: the place on the floor, which way is right and which is on from there, both level, and where the hand is.
#[derive(Clone, Copy)]
struct Mark { at: V3, side: (f32, f32), on: (f32, f32), hand: V3 }
impl Mark {
    /// So far to the right, on and up, as a way through the world.
    fn way(&self, p: V3) -> V3 { [self.side.0 * p[0] + self.on.0 * p[1], self.side.1 * p[0] + self.on.1 * p[1], p[2]] }
    fn put(&self, p: V3) -> V3 { let w = self.way(p); std::array::from_fn(|i| self.at[i] + w[i]) }
}
/// One pixel of it: thrown at a speed, or sent to a place.
struct Fleck { at: V3, s: Stuff, goes: Goes }
enum Goes { Thrown(V3, Throw), Sent(V3) }

/// Each power has a shape and a movement of its own, so that nobody needs its colour to know it. Where nothing may fly, the shape
/// stands there for a moment, and that is all. `roll` gives 0 to 1.
fn signs(v: Verb, m: &Mark, calm: bool, roll: &mut impl FnMut() -> f32, out: &mut Vec<Fleck>) {
    let hue = gem_core::make::inlaid(v);
    let hues = [hue, hue.map(|c| c + (255 - c) / 3), hue.map(|c| c - c / 4)];
    for i in 0..SIGN {
        let (k, turn) = ((i as f32 + 0.5) / SIGN as f32, if i % 2 == 0 { 1. } else { -1. });
        let mut span = |a: f32, b: f32| a + (b - a) * roll();
        // Where it is first and where it comes to rest: to the right, on, and up from the floor.
        let (from, to): (V3, V3) = match v {
            // A ring that closes, and then stands still.
            Verb::Set => { let ((s, c), up) = ((k * 2. * PI).sin_cos(), span(0.08, 0.2)); ([c * 0.95, s * 0.95, up], [c * 0.42, s * 0.42, up]) }
            // A wedge with its point to whoever draws. It flies to the hand.
            Verb::Draw => { let d = span(0., 1.); let p = [span(-0.4, 0.4) * d, 1.1 * d - 0.9, span(0.1, 0.2)]; (p, p) }
            // Stitches across a seam, from above and from below in turn.
            Verb::Mend => { let x = (k - 0.5) * 1.2; ([x, -0.25, 0.55 - turn * 0.5], [x, -0.25, 0.55 + turn * 0.1]) }
            // A tongue that rises to a point.
            Verb::Stoke => { let ((s, c), r) = (span(-PI, PI).sin_cos(), 0.35 * (1. - k)); ([c * 0.35, s * 0.35, 0.05], [c * r, s * r, 0.2 + 1.1 * k]) }
            // A fan, thrown open away from the hand.
            Verb::Thrust => { let (a, up) = (span(-0.6, 0.6), span(0.1, 0.45)); ([a * 0.35, -0.35, up], [a.sin() * 1.1, a.cos() * 1.1 - 0.1, up]) }
            // A lump that comes in two and falls.
            Verb::Loose => ([span(-0.16, 0.16), span(-0.16, 0.16), span(0.35, 0.7)], [turn * span(0.3, 0.75), span(-0.4, 0.4), 0.03]),
        };
        let s = Stuff { rgb: hues[(span(0., 3.) as usize).min(2)], glow: if calm { 0.7 } else { 1. }, size: 3, life: 0.7, wait: 0. };
        out.push(if calm { Fleck { at: m.put(to), s, goes: Goes::Thrown([0.; 3], Throw { fall: 0., drag: 0., floor: m.at[2], wander: 0. }) } }
            else if v == Verb::Draw { Fleck { at: m.put(from), s: Stuff { life: span(0.36, 0.48), wait: 0.15 * k, ..s }, goes: Goes::Sent(m.hand) } }
            else {
                let falls = v == Verb::Loose;
                let mut speed = m.way(std::array::from_fn(|i| (to[i] - from[i]) * STOPS));
                if falls { speed[2] = 0.9; }
                Fleck { at: m.put(from), s: Stuff { life: span(0.7, 0.95), ..s }, goes: Goes::Thrown(speed, Throw { fall: if falls { 9. } else { 0. }, drag: STOPS, floor: m.at[2], wander: 0. }) }
            });
    }
}
/// What happened is told in pixels that fly. Where nothing may, only what a power did is still shown, since nothing else shows it.
fn told(kind: Ev, calm: bool) -> bool { !calm || kind == Ev::Worked }

/// Instances written once, where the oldest were. What is alive is one stretch of it, or two when it wraps.
struct Ring { buf: Buffer, new: Vec<Mote>, death: Vec<f32>, head: usize, tail: usize }
impl Ring {
    fn new(d: &Device, cap: usize) -> Ring {
        let size = (cap * size_of::<Mote>()) as u64;
        Ring { buf: d.create_buffer(&BufferDescriptor { label: Some("motes"), size, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false }), new: Vec::with_capacity(2048), death: vec![0.; cap], head: 0, tail: 0 }
    }
    fn put(&mut self, m: Mote) { if self.new.len() < self.new.capacity() { self.new.push(m); } }
    fn clear(&mut self) { self.new.clear(); self.tail = self.head; }
    fn alive(&self) -> usize { (self.head + self.death.len() - self.tail) % self.death.len() }
    fn send(&mut self, q: &Queue, clock: f32) {
        let cap = self.death.len();
        while self.tail != self.head && self.death[self.tail] <= clock { self.tail = (self.tail + 1) % cap; }
        if self.new.is_empty() { return; }
        // Full: the oldest give way.
        let free = cap - 1 - self.alive();
        if self.new.len() > free { self.tail = (self.tail + self.new.len() - free) % cap; }
        let first = self.new.len().min(cap - self.head);
        q.write_buffer(&self.buf, (self.head * size_of::<Mote>()) as u64, bytemuck::cast_slice(&self.new[..first]));
        if first < self.new.len() { q.write_buffer(&self.buf, 0, bytemuck::cast_slice(&self.new[first..])); }
        for m in &self.new { self.death[self.head] = m.a[3] + m.b[3]; self.head = (self.head + 1) % cap; }
        self.new.clear();
    }
    /// A draw may not start past instance 0 on WebGL2, so the buffer is cut instead.
    fn draw(&self, p: &mut RenderPass) -> u32 {
        let mut part = |from: usize, to: usize| if to > from { p.set_vertex_buffer(0, self.buf.slice((from * size_of::<Mote>()) as u64..)); p.draw(0..4, 0..(to - from) as u32); 1 } else { 0 };
        if self.head >= self.tail { part(self.tail, self.head) } else { part(self.tail, self.death.len()) + part(0, self.head) }
    }
}

// ------------------------------------------------------------------ the whole of it
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct PourData { size: [f32; 4], when: [f32; 4], sink: [f32; 4], much: [f32; 4] }
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct AirData { now: [f32; 4], shot: [f32; 4], way: [f32; 4] }

struct Pour { how: Manner, t: f32, seed: f32, sink: [f32; 4], block: u32, /// Whether what was on the screen has been put by yet.
    kept: bool }
impl Pour {
    fn new(how: Manner, kept: bool) -> Pour { Pour { how, t: 0., seed: 0., sink: [0.; 4], block: 1, kept } }
    /// Whether anything of the next picture is to be seen.
    fn shows(&self) -> bool { self.t > self.how.hides() * self.how.long() }
}
/// No floor is held back for longer than this, whatever is still missing of it.
const PATIENCE: f32 = 2.;
/// What stands between the eye and the next picture. Whichever way a floor gets onto the screen, nothing of it is shown before all of it that
/// one can look at has been laid: that goes by the level that was built, and never by who asked for it.
struct Curtain { was: Shown, pour: Option<Pour>, /// For how many seconds more a floor may be held back, and which of the levels built that was last asked of.
    left: f32, saw: u32 }
/// The size of the picture: as it was; made of other pixels, so that a pour has lost what it came from; or another one altogether.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Size { Same, Anew, Other }
impl Curtain {
    /// A picture further. `built`: how many levels have been, and whether anything in sight is missing in the last of them. Says how it turns
    /// into the next, if that begins now, and whether a pour does.
    fn on(&mut self, shown: Shown, (built, bare): (u32, bool), size: Size, calm: bool, dt: f32) -> (Option<Manner>, bool) {
        if size != Size::Same { self.pour = None; }
        let how = manner(self.was, shown, calm);
        let mut begun = false;
        if let Some(how) = how.filter(|_| size != Size::Other) { (self.pour, begun) = (Some(Pour::new(how, how == Manner::Boot)), true); }
        if std::mem::replace(&mut self.saw, built) != built || comes(self.was, shown) { self.left = PATIENCE; }
        self.was = shown;
        if shown.floor.is_none() || !bare { self.left = 0.; }
        // The card that names a floor hides it by itself.
        let held = self.left > 0. && shown.screen != Screen::Floor;
        if held {
            // A picture that took long says nothing of how much was laid meanwhile.
            self.left -= dt.min(0.1);
            // What is on the screen stays there. Of another size there is nothing but the dark.
            if self.pour.as_ref().is_none_or(Pour::shows) { (self.pour, begun) = (Some(Pour::new(Manner::Fade, size != Size::Same)), true); }
        }
        if let Some(p) = &mut self.pour {
            let long = p.how.long();
            p.t += dt;
            if held { p.t = p.t.min(p.how.hides() * long); }
            if p.t >= long { self.pour = None; }
        }
        (how, begun)
    }
    /// Whether nobody sees the dungeon just now.
    fn hides(&self) -> bool { self.left > 0. || self.was.screen == Screen::Floor }
}
/// Whether a floor comes into sight with a picture that nobody saw before.
fn comes(a: Shown, b: Shown) -> bool { b.floor.is_some() && b.screen != Screen::Floor && (a.floor != b.floor || a.screen == Screen::Floor) }
/// The picture before, and the one being poured.
struct Vats { size: (u32, u32), div: (u32, u32), old: TextureView, poured: TextureView, mixing: BindGroup, back: BindGroup }
/// The last ball fired: when, from where, which way, how far.
struct Ball { at: f32, from: V3, way: V3, far: f32 }

pub struct Ether {
    pour_pipe: RenderPipeline, deep_pipe: RenderPipeline, copy_pipe: RenderPipeline, world_pipe: RenderPipeline, dust_pipe: Waits, glass_pipe: Waits,
    pour_group: BindGroupLayout, pour_data: Buffer, air_data: Buffer, air: BindGroup, vats: Option<Vats>,
    world: Ring, glass: Ring, swarm: Option<Swarm>, /// The swarm, while it is being made.
    growing: Option<swarm::Growing>, prepared: usize, clock: f32, seed: u32, ball: Ball, lamp: f32, parts: Vec<Part>, flung: Vec<Birth>,
    curtain: Curtain,
    /// Stops a pour at this share of its way, for pictures and for timing.
    pub hold: Option<f32>, /// The pour that has just begun, until somebody asks: its kind and its seconds.
    pub begun: Option<(u8, f32)>,
}

const DUST: u32 = if cfg!(target_arch = "wasm32") { 500 } else { 1400 };

fn module(d: &Device, k: usize) -> ShaderModule { d.create_shader_module(ShaderModuleDescriptor { label: Some(SHADERS[k].0), source: ShaderSource::Wgsl(crate::source(SHADERS[k].0, SHADERS[k].1).into()) }) }

impl Ether {
    /// Makes one of the things that could wait. Says whether there was one. Until the swarm is there, motes stand in.
    pub fn prepare(&mut self) -> bool {
        if let Some(g) = &mut self.growing { if let Some(s) = gem_matter::slow::poll(g.as_mut()) { (self.swarm, self.growing) = (s, None); } return true; }
        let next = [&self.dust_pipe, &self.glass_pipe].into_iter().nth(self.prepared).map(std::cell::LazyCell::force);
        self.prepared += next.is_some() as usize;
        next.is_some()
    }
    pub fn new(gpu: &Gpu) -> Ether {
        let d = &gpu.device;
        let uniform = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let tex = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let pour_group = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("pour"), entries: &[uniform(0), tex(1), tex(2)] });
        let air_group = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("air"), entries: &[uniform(0)] });
        let (shared, group) = (gpu.pipes.window.get_bind_group_layout(0), gpu.pipes.window.get_bind_group_layout(1));
        let layout = |groups: &[Option<&BindGroupLayout>]| d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        let (pours, airs, copies) = (layout(&[Some(&shared), Some(&group), Some(&pour_group)]), layout(&[Some(&shared), Some(&group), Some(&air_group)]), layout(&[Some(&shared), Some(&group)]));
        let m: [ShaderModule; 3] = std::array::from_fn(|k| module(d, k));
        const ATTRIBUTES: [VertexAttribute; 5] = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Unorm8x4, 4 => Uint8x4];
        const MOTE: [Option<VertexBufferLayout>; 1] = [Some(VertexBufferLayout { array_stride: size_of::<Mote>() as u64, step_mode: VertexStepMode::Instance, attributes: &ATTRIBUTES })];
        // Quads as strips of four; a whole picture as two triangles, like everywhere else. Only what is in the scene has depth.
        fn make(d: &Device, hdr: TextureFormat, label: &str, layout: &PipelineLayout, m: &ShaderModule, (vs, fs): (&str, &str), buffers: &[Option<VertexBufferLayout>], topology: PrimitiveTopology, scene: bool) -> RenderPipeline { d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(label), layout: Some(layout),
            vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
            fragment: Some(FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: if scene { hdr } else { PICTURE }, blend: scene.then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::ALL })] }),
            primitive: PrimitiveState { topology, ..Default::default() },
            depth_stencil: scene.then(|| DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::LessEqual), stencil: StencilState::default(), bias: DepthBiasState::default() }),
            multisample: MultisampleState::default(), multiview_mask: None, cache: None,
        }) }
        let pipe = |label: &str, layout: &PipelineLayout, m: &ShaderModule, entries: (&str, &str), buffers: &[Option<VertexBufferLayout>], topology, scene: bool| make(d, gpu.hdr, label, layout, m, entries, buffers, topology, scene);
        // Dust hangs in a lantern's light, and nothing crosses the glass, until somebody is down there.
        let late = |label: &'static str, entries: (&'static str, &'static str), motes: bool, scene: bool| { let (d, hdr, layout, m) = (d.clone(), gpu.hdr, airs.clone(), m[1].clone()); Waits::new(Box::new(move || make(&d, hdr, label, &layout, &m, entries, if motes { &MOTE } else { &[] }, PrimitiveTopology::TriangleStrip, scene))) };
        let (strip, list) = (PrimitiveTopology::TriangleStrip, PrimitiveTopology::TriangleList);
        let buffer = |label, size: usize| d.create_buffer(&BufferDescriptor { label: Some(label), size: size as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let (pour_data, air_data) = (buffer("pour", size_of::<PourData>()), buffer("air", size_of::<AirData>()));
        let (many, few) = if cfg!(target_arch = "wasm32") { (8192, 4096) } else { (24576, 8192) };
        Ether {
            pour_pipe: pipe("pour", &pours, &m[0], ("vs", "fs"), &[], strip, false), deep_pipe: pipe("deep", &pours, &m[0], ("deep", "dark"), &[], list, false),
            copy_pipe: pipe("copy", &copies, &m[2], ("vs", "fs"), &[], list, false),
            world_pipe: pipe("motes", &airs, &m[1], ("vs", "world"), &MOTE, strip, true), dust_pipe: late("dust", ("dust", "world"), false, true),
            glass_pipe: late("motes in the glass", ("vs", "glass"), true, false),
            air: d.create_bind_group(&BindGroupDescriptor { label: Some("air"), layout: &air_group, entries: &[BindGroupEntry { binding: 0, resource: air_data.as_entire_binding() }] }),
            pour_group, pour_data, air_data, vats: None, world: Ring::new(d, many), glass: Ring::new(d, few), swarm: None, growing: Some(Swarm::grow(gpu, module)), prepared: 0, clock: 0., seed: 0x2545_f491, ball: Ball { at: -9., from: [0.; 3], way: [1., 0., 0.], far: 0. }, lamp: 0., parts: vec![], flung: vec![],
            curtain: Curtain { was: Shown { screen: Screen::Boot, floor: None }, pour: None, left: 0., saw: 0 }, hold: None, begun: None,
        }
    }

    fn unit(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed >> 8) as f32 / 16_777_216. }
    fn span(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
    /// Anywhere in a ball.
    fn ball(&mut self, r: f32) -> V3 { let (a, z, q) = (self.span(-PI, PI), self.span(-1., 1.), self.unit().cbrt() * r); let s = (1. - z * z).sqrt(); [a.cos() * s * q, a.sin() * s * q, z * q] }
    fn one(&mut self, of: &[[u8; 3]; 3]) -> [u8; 3] { of[(self.unit() * 3.) as usize % 3] }

    // -------------------------------------------------------------- making motes
    /// Throws one pixel into the world.
    pub fn throw(&mut self, at: V3, speed: V3, s: Stuff, t: Throw) {
        let [r, g, b] = s.rgb;
        self.world.put(Mote { a: [at[0], at[1], at[2], self.clock + s.wait], b: [speed[0], speed[1], speed[2], s.life], p: [t.fall, t.drag, t.floor + 0.02, t.wander], color: [r, g, b, (s.glow * 255.) as u8], meta: [0, 0, s.size, 0] });
    }
    /// Sends one pixel from one end to another, in whichever space each lies.
    pub fn send(&mut self, from: End, to: End, s: Stuff, b: Bend) {
        let put = |e: End, t: f32| match e { End::World(p) => ([p[0], p[1], p[2], t], 0), End::Glass(x, y) => ([x, y, 0., t], 1) };
        let ((a, u), (z, v)) = (put(from, self.clock + s.wait), put(to, s.life));
        let [r, g, l] = s.rgb;
        let m = Mote { a, b: z, p: [b.pop[0], b.pop[1], b.pop[2], b.bend], color: [r, g, l, (s.glow * 255.) as u8], meta: [1, u | v << 1, s.size, b.turns as u8] };
        if u + v == 0 { self.world.put(m); } else { self.glass.put(m); }
    }
    /// A grain of the swarm; where there is no swarm, one in four as a mote.
    pub fn sow(&mut self, b: Birth) {
        if let Some(s) = &mut self.swarm { return s.birth(&b); }
        if self.unit() > 0.25 { return; }
        let flake = b.kind == Kind::Spark && b.heat < 0.1;
        let t = match b.kind { _ if flake => Throw { fall: 1.4, drag: 2.6, floor: 0., wander: 0.2 }, Kind::Flame => Throw { fall: -2.5, drag: 3., floor: -9., wander: 0.2 }, Kind::Smoke => Throw { fall: -0.6, drag: 2., floor: -9., wander: 0.3 }, _ => Throw { fall: 9., drag: 0.5, floor: 0., wander: 0. } };
        let rgb = if b.kind == Kind::Flame { self.one(&FIRE) } else { b.rgb };
        self.throw(b.at, b.v, Stuff { rgb, glow: (b.kind != Kind::Crumb && b.kind != Kind::Smoke && !flake) as u8 as f32, size: 3, life: b.life.min(1.5), wait: 0. }, t);
    }
    /// `n` of a kind from round a point, thrown about by `speed` and up by `up`.
    fn spray(&mut self, n: usize, at: V3, spread: f32, speed: f32, up: f32, kind: Kind, colors: &[[u8; 3]; 3], heat: f32, life: (f32, f32)) {
        for _ in 0..n {
            let (p, v, rgb, life, h) = (self.ball(spread), self.ball(speed), self.one(colors), self.span(life.0, life.1), heat * self.span(0.8, 1.));
            self.sow(Birth { at: [at[0] + p[0], at[1] + p[1], at[2] + p[2].abs()], v: [v[0], v[1], v[2].abs() * 0.5 + up], rgb, kind, heat: h, life });
        }
    }
    /// How many of something that comes `rate` times a second come this frame.
    fn due(&mut self, rate: f32, dt: f32) -> usize { (rate * dt + self.unit()) as usize }
    /// Whatever is burning, near enough to see.
    fn sources(&mut self, w: &World, now: &Now) {
        let (eye, dt) = (now.cam.eye, now.dt);
        let near = |x: f32, y: f32| (x - eye[0]).hypot(y - eye[1]) < 16.;
        for f in w.fires.iter().filter(|f| near(f.x as f32 + 0.5, f.y as f32 + 0.5)) {
            let (x, y) = (f.x as f32 + 0.5, f.y as f32 + 0.5);
            let g = now.level.ground_at(x, y);
            // What burns there has the body of a flame: see `Scene::floor_fires`. These are only what flies from it.
            let n = self.due(f.heat * 5., dt);
            if !now.calm { self.spray(n, [x, y, g + 0.3], 0.3, 1.2, 2.4, Kind::Spark, &FIRE, 1., (2.8, 4.6)); }
        }
        // What comes up out of the gap is nothing yet, and so of no colour.
        for (x, y) in w.gap().filter(|p| near(p.0, p.1)) {
            for _ in 0..self.due(14., dt) {
                let (a, b, v, life, pale) = (self.span(-0.5, 0.5), self.span(-0.5, 0.5), self.span(0.7, 1.5), self.span(1.6, 3.2), self.span(130., 215.) as u8);
                self.throw([x + a, y + b, now.level.ground_at(x, y) + GAP_DEEP - 1.6], [0., 0., v], Stuff { rgb: [pale; 3], glow: 0.7, size: 3, life, wait: 0. }, Throw { fall: -0.4, drag: 0.6, floor: -9., wander: 0.25 });
            }
        }
        // What stands out of the Crown's open breast.
        if let Some(a) = w.arena.as_ref().filter(|a| w.boss.is_some() && w.time >= a.from) {
            for k in 0..a.arms {
                let (s, c) = (a.angle + k as f32 * std::f32::consts::TAU / a.arms as f32).sin_cos();
                for _ in 0..self.due((a.outer - a.inner) * 420., dt) {
                    let r = self.span(a.inner, a.outer);
                    let (x, y, up) = (a.x + c * r, a.y + s * r, self.unit() * self.span(0.1, 1.1));
                    if !w.floor.tile(x, y).open() { continue; }
                    let ember = self.unit() < 0.05 && !now.calm;
                    self.spray(1, [x, y, now.level.ground_at(x, y) + up], 0.1, 0.25, if ember { 2. } else { 0.4 }, if ember { Kind::Spark } else { Kind::Flame }, &FIRE, 1., (0.5, 1.1));
                }
            }
        }
        for m in w.mobs.iter().filter(|m| !m.gone && m.body.hot > 0) {
            let at = w.drawn_mob_at(m, now.alpha).at;
            if !near(at.0, at.1) { continue; }
            let size = gem_matter::plan(m.figure()).size;
            let n = self.due((m.body.hot as f32).min(150.) * 0.9, dt);
            let up = size.1 * self.unit();
            self.spray(n, [at.0, at.1, at.2 + m.h - w.mire.mob(m) + up], size.0 * 0.4, 0.3, 0.3, Kind::Flame, &FIRE, 1., (0.9, 1.8));
        }
        // Furniture burns where the fire has got to in it.
        for p in w.props.iter().filter(|p| p.body.hot > 0) {
            let t = &w.floor.things[p.thing];
            let Some((f, face)) = stance(t).filter(|_| !t.gone && near(t.x, t.y)) else { continue };
            let n = self.due((p.body.hot as f32).min(220.) * 0.8, dt);
            if n == 0 { continue; }
            let (slots, turn, g) = (&gem_matter::plan(f).slots, yaw(face), now.level.ground_at(t.x, t.y));
            let mut parts = std::mem::take(&mut self.parts);
            pose(f, Act::Idle, 0., &mut parts);
            for _ in 0..n {
                // A few tries at finding a grain that is alight.
                let Some(i) = (0..12).map(|_| (self.unit() * slots.len() as f32) as usize % slots.len()).find(|i| p.body.skin.get(*i).is_some_and(|s| s.held && s.heat > 200)) else { continue };
                let at = turn.go(parts[slots[i].part as usize].put(slots[i].at));
                let ember = self.unit() < 0.08;
                self.spray(1, [t.x + at.0, t.y + at.1, g + at.2 - p.sunk], 0.03, if ember { 0.8 } else { 0.25 }, if ember { 1.6 } else { 0.35 }, if ember { Kind::Spark } else { Kind::Flame }, &FIRE, 1., (0.7, 1.5));
            }
            self.parts = parts;
        }
    }

    /// `n` pixels in a thread from one end to another, leaving over `spread` seconds.
    pub fn stream(&mut self, n: usize, from: End, to: End, colors: &[[u8; 3]; 3], spread: f32, s: Stuff, b: Bend) {
        for i in 0..n {
            let (rgb, k, pop, bow) = (self.one(colors), self.span(0.8, 1.25), self.ball(1.), self.span(0.4, 1.3));
            self.send(from, to, Stuff { rgb, life: s.life * k, wait: s.wait + spread * i as f32 / n as f32, ..s }, Bend { pop: std::array::from_fn(|i| b.pop[i] * pop[i]), bend: b.bend * bow, ..b });
        }
    }

    /// Turns something that happened into pixels on the move.
    pub fn event(&mut self, e: &Event, now: &Now) {
        let (cam, a) = (now.cam, &now.ui.anchors);
        let g = now.level.ground_at(e.x, e.y);
        let glass = |p: (f32, f32)| End::Glass(p.0 * now.ui_scale, p.1 * now.ui_scale);
        // Level with the floor and across the picture.
        let side = { let n = cam.right[0].hypot(cam.right[1]).max(0.01); (cam.right[0] / n, cam.right[1] / n) };
        let ahead = |far: f32, right: f32, up: f32| -> V3 { std::array::from_fn(|i| cam.eye[i] + cam.fwd[i] * far + cam.right[i] * right + cam.up[i] * up) };
        let here = End::World([e.x, e.y, g + e.h]);
        match e.kind {
            Ev::Crossed => {
                let (x, y) = gem_core::courtyard_ward::COURTYARD_SOCKET;
                let from = End::World([x, y, now.level.ground_at(x, y) + 0.38]);
                self.stream(28, from, here, &[[239, 188, 108], ETHER, ETHER], 0.28,
                    Stuff { glow: 0.72, life: 0.42, size: 2, ..BIT }, Bend { pop: [0.07, 0.07, 0.4], bend: 0.12, turns: Turn::Never });
            }
            // One grain through the glass: 0 into the vessel, 1 into the purse, 2 out of the vessel to whoever pulls, 3 to the blade it may be bound to. It comes at
            // speed and goes on at speed.
            Ev::Grain => {
                let [_, r, gr, b] = (e.cells as u32).to_be_bytes();
                let (life, bend) = (self.span(0.36, 0.45), self.span(-0.22, 0.22));
                let s = Stuff { rgb: [r, gr, b], glow: 0.4, life, ..BIT };
                match e.n as u8 {
                    0 => self.send(here, glass(a.ether), s, Bend { bend, turns: Turn::SwiftInto, ..Bend::default() }),
                    1 => self.send(here, glass(a.gems), s, Bend { bend, turns: Turn::Swift, ..Bend::default() }),
                    3 => self.send(here, glass(a.weapon), Stuff { glow: 0., ..s }, Bend { bend, turns: Turn::Swift, ..Bend::default() }),
                    _ => self.stream(3, glass(a.ether), here, &[[255, 120, 50], [255, 170, 90], ETHER], 0.05, Stuff { life: 0.6, glow: 1., ..BIT }, Bend { pop: [18., 14., 0.], bend: bend.abs() + 0.08, turns: Turn::From }),
                }
            }
            // What the Warden had taken comes home, when it is made to let go. Anything else came as grains.
            Ev::Unravel if e.mob == Some(MobKind::Warden) => self.stream((e.n * 5.).clamp(30., 300.) as usize, here, glass(a.ether), &[ETHER, [255, 170, 90], ETHER], 0.12, Stuff { glow: 0.8, life: 0.4, ..BIT }, Bend { pop: [0.6; 3], bend: 0.22, turns: Turn::Into }),
            Ev::EtherShot => self.stream(40, glass(a.ether), End::World(ahead(0.9, 0.14, -0.16)), &[ETHER; 3], 0.07, Stuff { life: 0.15, glow: 1., size: 2, ..BIT }, Bend { pop: [8., 6., 0.], bend: 0.15, turns: Turn::Never }),
            // What a power costs goes to where it works, and is seen to go. What it does there has a shape of its own.
            Ev::Worked => if let Some(v) = Verb::ALL.get(e.n as usize) {
                if !now.calm { self.stream(COST, glass(a.ether), here, &[ETHER; 3], 0.1, Stuff { life: 0.35, glow: 1., size: 2, ..BIT }, Bend { pop: [14., 10., 0.], bend: 0.2, turns: Turn::Never }); }
                // A staff in the ground works the way it was set, whichever way its owner looks by now.
                let set = now.world.and_then(|w| w.planted_staff()).filter(|f| (f.0 - e.x).hypot(f.1 - e.y) < 0.01);
                let on = set.map_or((side.1, -side.0), |f| (f.2.cos(), f.2.sin()));
                let mark = Mark { at: [e.x, e.y, g], side: (-on.1, on.0), on, hand: ahead(0.9, 0.14, -0.16) };
                let mut flecks = Vec::with_capacity(SIGN);
                signs(*v, &mark, now.calm, &mut || self.unit(), &mut flecks);
                for f in flecks { match f.goes {
                    Goes::Thrown(speed, t) => self.throw(f.at, speed, f.s, t),
                    Goes::Sent(to) => { let bend = self.span(-0.12, 0.12); self.send(End::World(f.at), End::World(to), f.s, Bend { bend, ..Bend::default() }); }
                } }
            },
            Ev::BladeLit => self.stream(36, End::World([e.x + cam.fwd[0], e.y + cam.fwd[1], g + 1.1]), End::World(ahead(0.8, 0.32, -0.05)), &FIRE, 0.14, Stuff { life: 0.3, glow: 1., size: 2, ..BIT }, Bend { pop: [0.3; 3], bend: 0.3, turns: Turn::Never }),
            Ev::ThiefTakes => self.stream(40, glass(a.gems), End::World([e.x, e.y, g + 0.9]), &GEM, 0.14, Stuff { glow: 0.6, life: 0.45, ..BIT }, Bend { pop: [12., 12., 0.], bend: 0.25, turns: Turn::Never }),
            Ev::Buy => self.stream((24. * e.n.clamp(1., 5.)) as usize, glass(a.gems), End::World(ahead(1.1, 0., -0.35)), &GEM, 0.2, Stuff { glow: 0.6, life: 0.45, size: 2, ..BIT }, Bend { pop: [12., 12., 0.], bend: 0.25, turns: Turn::Never }),
            Ev::Charges => self.stream(30, End::World([e.x, e.y, g + 0.3]), glass(a.charges), &BRASS, 0.12, Stuff { glow: 0.5, life: 0.5, ..BIT }, Bend { pop: [0.3; 3], bend: 0.2, turns: Turn::Never }),
            // The blow is felt in the glass: bits of a heart are knocked out of it onto the floor.
            Ev::Hurt => for _ in 0..56 {
                let (r, far, pop, life, bend) = (self.span(-0.8, 0.8), self.span(1.1, 2.4), self.ball(1.), self.span(0.45, 0.8), self.span(-0.25, 0.25));
                let (x, y) = (cam.eye[0] + cam.fwd[0] * far + side.0 * r, cam.eye[1] + cam.fwd[1] * far + side.1 * r);
                let rgb = self.one(&[[226, 48, 60], [168, 24, 40], [255, 112, 104]]);
                self.send(glass(a.lives), End::World([x, y, now.level.ground_at(x, y) + 0.03]), Stuff { rgb, glow: 0.4, life, ..BIT }, Bend { pop: [pop[0] * 30., -pop[1].abs() * 44. - 8., 0.], bend, turns: Turn::Never });
            },
            Ev::Heal => for _ in 0..50 {
                let (q, r, life, wait, bend) = (self.span(-PI, PI), self.span(0.5, 1.2), self.span(0.5, 0.8), self.unit() * 0.25, self.span(-0.3, 0.3));
                let (at, rgb) = (ahead(1.4, q.cos() * r, q.sin() * r * 0.5 - 0.5), self.one(&[[130, 255, 170], [196, 255, 206], [255, 128, 128]]));
                self.send(End::World(at), glass(a.lives), Stuff { rgb, glow: 0.8, life, wait, size: 2 }, Bend { pop: [0., 0., 0.3], bend, turns: Turn::Never });
            },
            Ev::ItemGet | Ev::Key => {
                let slot = now.world.map_or(0, |w| { let p = &w.player; p.items.iter().rposition(|i| *i as usize == e.n as usize).map_or(0, |k| p.place(k).min(3)) });
                let to = if e.kind == Ev::Key { a.gems } else { a.belt[slot] };
                self.stream(26, End::World([e.x, e.y, g + 0.6]), glass(to), &BRASS, 0.12, Stuff { life: 0.5, glow: 0.8, ..BIT }, Bend { pop: [0.35; 3], bend: 0.2, turns: Turn::Never });
            }
            // The powder itself, as it burns. Its smoke, its ash and the iron it was in come off by themselves.
            Ev::Boom => self.spray(220, [e.x, e.y, g + 0.3], 0.3, 3.2 * e.n.max(1.), 1.5, Kind::Flame, &FIRE, 1., (0.9, 2.2)),
            Ev::Ignite => { self.spray(36, [e.x, e.y, g + 0.05], 0.35, 0.8, 1., Kind::Flame, &FIRE, 1., (0.8, 1.6)); self.spray(10, [e.x, e.y, g + 0.2], 0.2, 2., 2., Kind::Spark, &FIRE, 1., (0.8, 1.6)); }
            // Something that runs gets out. Drops of it: they are pool by the time they have landed.
            Ev::Pour => if let Some((s, f)) = Stuffs::ALL.get(e.n as usize).and_then(|s| Some((*s, s.row().flow?))) {
                let n = (e.cells as usize * 5).clamp(26, 150);
                let k = f.rgb.map(|c| (c as u16 * 3 / 2 + 24).min(255) as u8);
                let kinds = [k, f.rgb, k.map(|c| (c as u16 + 40).min(255) as u8)];
                self.spray(n, [e.x, e.y, g + e.h], 0.16, 1.9, 1.3, if sears(s) { Kind::Spark } else { Kind::Crumb }, &kinds, 1., (0.45, 0.8));
            },
            // What comes off anything.
            // Of a wall its own grains fly, each from where it lay, and none twice.
            Ev::Off if e.n < gem_core::flakes::EVERY_WAY - 0.5 && now.broke.iter().any(|b| (b.at[0] - e.x).hypot(b.at[1] - e.y) < 0.3) && !gem_core::flakes::Flakes::of(e.cells).is_some_and(|f| f.how == gem_core::flakes::How::Glowing) => {}
            Ev::Off => if let Some(f) = gem_core::flakes::Flakes::of(e.cells) {
                let mut out = std::mem::take(&mut self.flung);
                flung::fly(&f, e.n, [e.x, e.y, g + e.h], now.calm, &mut || self.unit(), &mut out);
                for b in out.drain(..) { self.sow(b); }
                self.flung = out;
            },
            Ev::Arc => if !now.struck.is_empty() { for _ in 0..(now.struck.len() * 2).clamp(12, 160) {
                let (x, y) = now.struck[(self.unit() * now.struck.len() as f32) as usize % now.struck.len()];
                let (a, b, v, life, wait) = (self.span(-0.12, 0.12), self.span(-0.12, 0.12), self.ball(0.9), self.span(0.15, 0.4), self.unit() * 0.2);
                self.throw([x + a, y + b, now.level.ground_at(x, y) + 0.03], [v[0], v[1], v[2].abs() + 0.8], Stuff { rgb: ETHER, glow: 1., size: 2, life, wait }, Throw { fall: 5., drag: 1., floor: 0., wander: 0. });
            } },
            // The bulb and the stone are bodies in the world. Only a ball needs a tracer.
            Ev::Shoot if e.shooter().is_some_and(|seat| now.world.is_some_and(|w| w.seated() == seat))
                && !matches!(gem_core::Weapon::from_index(e.n as usize), Some(gem_core::Weapon::Caster | gem_core::Weapon::Ram)) =>
            {
                let mut far = 0.5;
                if let Some(w) = now.world { while far < 14. && w.floor.tile(cam.eye[0] + cam.fwd[0] * far, cam.eye[1] + cam.fwd[1] * far).open() { far += 0.25; } }
                let from = now.muzzle.unwrap_or_else(|| ahead(0.8, if e.left_shot() { -0.14 } else { 0.14 }, -0.16));
                self.ball = Ball { at: self.clock, from, way: cam.fwd, far: (far - cam.local(from)[2]).max(0.) };
            }
            _ => {}
        }
    }

    /// Grains out of a wall, away from it: every one, or evenly fewer when they are more than an eye can count. What hangs together
    /// flies as one.
    fn fly(&mut self, bits: &[crate::broke::Bit]) {
        const MOST: u32 = 1500;
        let share = bits.len() as u32 / MOST + 1;
        for b in bits.iter().filter(|b| b.with % share == 0) {
            let dice = |k: u32| ((b.with ^ k.wrapping_mul(0x9e37_79b1)).wrapping_mul(0x85eb_ca6b) >> 16) as f32 / 65536.;
            let (q, k) = (dice(1) * std::f32::consts::TAU, 0.5 + 1.5 * dice(2));
            let (v, up, life) = ([q.cos() * dice(3), q.sin() * dice(3)], 0.9 * dice(4), 2.5 + 2.5 * dice(5));
            let at = [b.at[0] + b.out[0] * gem_matter::GRAIN, b.at[1] + b.out[1] * gem_matter::GRAIN, b.at[2]];
            self.sow(Birth { at, v: [v[0] + b.out[0] * k, v[1] + b.out[1] * k, up], rgb: b.rgb, kind: Kind::Crumb, heat: 0., life });
            if self.unit() < b.of.ring().grit * 0.08 { self.sow(Birth { at, v: [b.out[0] * 0.4, b.out[1] * 0.4, 0.2], rgb: b.rgb, kind: Kind::Smoke, heat: 0., life: 1.1 }); }
        }
    }
    /// Whether one picture is on its way into another.
    pub fn pouring(&self) -> bool { self.curtain.pour.is_some() }
    pub fn hides(&self) -> bool { self.curtain.hides() }

    // -------------------------------------------------------------- once a frame
    /// Everything that is not drawing. Call after the scene has been put together.
    pub fn frame(&mut self, gpu: &Gpu, targets: &Targets, now: &Now, events: &[Event]) {
        self.clock += now.dt;
        self.fly(now.broke);
        // Long before a clock in 32 bits grows coarse.
        if self.clock > 9000. { self.clock = 0.; self.ball.at = -9.; self.world.clear(); self.glass.clear(); }
        // What was shown cannot be poured into a picture of another size.
        let size = match &self.vats { Some(v) if v.size != targets.size => Size::Other, Some(v) if v.div == targets.div => Size::Same, _ => Size::Anew };
        if size != Size::Same { self.vats = Some(self.vats(gpu, targets)); }

        let departing = now.ui.plane.as_ref().is_some_and(|p| p.departure.is_some());
        let in_plane = now.ui.plane.is_some() && !departing;
        let shown = Shown { screen: now.ui.screen, floor: now.world.map(|w| (w.seed, w.floor.place)) };
        if shown.floor != self.curtain.was.floor { self.world.clear(); self.glass.clear(); }
        // Through a hole one goes with open eyes.
        if let (Some(w), Some((seed, from))) = (now.world, self.curtain.was.floor) {
            if seed == w.seed && w.links().joins(from, w.floor.place) { self.curtain.was.floor = shown.floor; }
        }
        let was = self.curtain.was;
        // The delver's own crossing is already drawn in the courtyard. The plane builds none of the floor's usual stones.
        if departing && !now.calm {
            self.curtain.was = shown;
            self.curtain.pour = None;
            self.curtain.left = 0.;
        }
        let (how, begun) = self.curtain.on(shown, (now.level.pages.built, now.level.pages.bare && !in_plane && !departing), size, now.calm || in_plane, now.dt);
        // A fade is heard as what it stands in for.
        if let Some(how) = how { self.begun = Some((manner(was, shown, false).unwrap_or(how).kind(), how.long())); }
        if begun { self.begin(targets.size, now); }
        self.advance(gpu, targets.size, now);

        for e in events.iter().filter(|e| told(e.kind, now.calm)) { self.event(e, now); }
        if let Some(w) = now.world { self.sources(w, now); }
        self.world.send(&gpu.queue, self.clock);
        self.glass.send(&gpu.queue, self.clock);
        self.lamp = now.world.map_or(0., |w| if w.player.lamp_up { w.player.raise } else { 0. });
        let ([x, y, z], [u, v, t]) = (self.ball.from, self.ball.way);
        let shot = ([x, y, z, self.clock - self.ball.at], [u, v, t, self.ball.far]);
        if let Some(s) = &mut self.swarm { s.frame(gpu, now.cam.eye, now.dt, self.clock, shot); }
        let (w, h) = (targets.size.0 as f32, targets.size.1 as f32);
        let rim = h - gem_ui::strip(w / now.ui_scale) * now.ui_scale;
        gpu.queue.write_buffer(&self.air_data, 0, bytemuck::bytes_of(&AirData { now: [self.clock, now.ui_scale, self.lamp, self.clock - self.ball.at], shot: [x, y, z, rim], way: [u, v, t, self.ball.far] }));
    }

    fn begin(&mut self, (w, h): (u32, u32), now: &Now) {
        let Some(how) = self.curtain.pour.as_ref().map(|p| p.how) else { return };
        let (x, y) = (w as f32, h as f32);
        let [focus, lamp] = [now.ui.focus, now.ui.anchors.lamp].map(|p| [p.0 * now.ui_scale, p.1 * now.ui_scale]);
        let lamp = wick(now.flame.unwrap_or((lamp[0], lamp[1])), x, y);
        let mid = [x * 0.5, y * 0.42];
        let ([a, b], [c, d]) = match how { Manner::Descend => (lamp, lamp), Manner::Drain => ([x * 0.5, y * 0.58], [x * 0.5, y * 0.58]), Manner::Condense => (focus, focus), _ => ([x * 0.5, y * 0.52], mid) };
        let seed = (self.unit() * 97.).floor();
        // A pixel at a time where that is no trouble, four where it would be.
        let block = now.fine * if now.weak || w * h > 320_000 * now.fine * now.fine { 2 } else { 1 };
        if let Some(p) = &mut self.curtain.pour { (p.seed, p.sink, p.block) = (seed, [a, b, c, d], block); }
    }
    fn advance(&mut self, gpu: &Gpu, (w, h): (u32, u32), now: &Now) {
        let Some(p) = &mut self.curtain.pour else { return };
        let long = p.how.long();
        if let Some(u) = self.hold { p.t = u * long; }
        // The flame swings with the hand that holds it.
        if let (Manner::Descend, Some(f)) = (p.how, now.flame) { let k = 1. - (-now.dt * 12.).exp(); let f = wick(f, w as f32, h as f32); for (at, to) in p.sink.iter_mut().zip([f[0], f[1], f[0], f[1]]) { *at += (to - *at) * k; } }
        let shuffle = match p.how { Manner::Descend | Manner::Drain => 0.05, Manner::Bleed | Manner::Rise => 0.03, _ => 0. };
        let data = PourData { size: [w as f32, h as f32, p.block as f32, w.div_ceil(p.block) as f32], when: [p.t.min(long), long, p.how as u8 as f32, p.seed], sink: p.sink, much: [p.how.full() as u8 as f32, shuffle, now.fine as f32, 0.] };
        gpu.queue.write_buffer(&self.pour_data, 0, bytemuck::bytes_of(&data));
    }

    fn vats(&self, gpu: &Gpu, t: &Targets) -> Vats {
        let d = &gpu.device;
        let make = |label| d.create_texture(&TextureDescriptor { label: Some(label), size: Extent3d { width: t.size.0, height: t.size.1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: PICTURE, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None }).create_view(&TextureViewDescriptor::default());
        let (old, poured) = (make("old picture"), make("poured"));
        let v = |binding, v| BindGroupEntry { binding, resource: BindingResource::TextureView(v) };
        let mixing = d.create_bind_group(&BindGroupDescriptor { label: Some("pour"), layout: &self.pour_group, entries: &[BindGroupEntry { binding: 0, resource: self.pour_data.as_entire_binding() }, v(1, &old), v(2, &t.picture)] });
        let back = d.create_bind_group(&BindGroupDescriptor { label: Some("poured"), layout: &gpu.pipes.window.get_bind_group_layout(1), entries: &[v(0, &poured), v(1, &t.shape), v(2, &t.shape)] });
        Vats { size: t.size, div: t.div, old, poured, mixing, back }
    }

    // -------------------------------------------------------------- drawing
    fn copy(&self, e: &mut CommandEncoder, gpu: &Gpu, from: &BindGroup, to: &TextureView) {
        let mut p = pass(e, "copy", to);
        p.set_pipeline(&self.copy_pipe);
        p.set_bind_group(0, &gpu.common, &[]);
        p.set_bind_group(1, from, &[]);
        p.draw(0..6, 0..1);
    }
    /// Before anything is drawn: `picture` still holds what is on the screen, half poured or not.
    pub fn keep(&mut self, e: &mut CommandEncoder, gpu: &Gpu, t: &Targets) {
        // The swarm moves on before the scene that shows it.
        if let Some(s) = &mut self.swarm { s.step(e, gpu, t); }
        if self.curtain.pour.as_ref().is_none_or(|p| p.kept) { return; }
        if let Some(v) = &self.vats { self.copy(e, gpu, &t.to_window, &v.old); }
        if let Some(p) = &mut self.curtain.pour { p.kept = true; }
    }
    /// In the scene, after its effects and under the hands.
    pub fn in_world(&self, p: &mut RenderPass) -> u32 {
        p.set_bind_group(2, &self.air, &[]);
        let dust = self.lamp > 0.2;
        if dust { p.set_pipeline(&self.dust_pipe); p.draw(0..4, 0..DUST); }
        let swarm = self.swarm.as_ref().map_or(0, |s| s.draw(p));
        p.set_bind_group(2, &self.air, &[]);
        p.set_pipeline(&self.world_pipe);
        self.world.draw(p) + dust as u32 + swarm
    }
    /// Over the interface.
    pub fn in_glass(&self, p: &mut RenderPass, t: &Targets) -> u32 {
        if self.glass.alive() == 0 { return 0; }
        p.set_bind_group(1, &t.to_compose, &[]);
        p.set_bind_group(2, &self.air, &[]);
        p.set_pipeline(&self.glass_pipe);
        self.glass.draw(p)
    }
    /// Between the picture and the window: bends one into the other and leaves the result where the picture was.
    pub fn bend(&self, e: &mut CommandEncoder, gpu: &Gpu, t: &Targets) -> u32 {
        let (Some(pour), Some(v)) = (&self.curtain.pour, &self.vats) else { return 0 };
        {
            let mut p = pass(e, "pour", &v.poured);
            p.set_bind_group(0, &gpu.common, &[]);
            p.set_bind_group(1, &t.to_compose, &[]);
            p.set_bind_group(2, &v.mixing, &[]);
            p.set_pipeline(&self.deep_pipe);
            p.draw(0..6, 0..1);
            p.set_pipeline(&self.pour_pipe);
            p.draw(0..4, 0..t.size.0.div_ceil(pour.block) * t.size.1.div_ceil(pour.block));
        }
        self.copy(e, gpu, &v.back, &t.picture);
        3
    }
}

/// Broken open, a thing is paler than it was outside.
/// The flame, or as near to it as leaves everything in sight: the lantern hangs below the picture until it is raised.
fn wick((fx, fy): (f32, f32), x: f32, y: f32) -> [f32; 2] { [fx.clamp(x * 0.18, x * 0.82), fy.clamp(y * 0.3, y * 0.72)] }

fn pass<'a>(e: &'a mut CommandEncoder, label: &str, view: &TextureView) -> RenderPass<'a> {
    let ops = Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store };
    e.begin_render_pass(&RenderPassDescriptor { label: Some(label), color_attachments: &[Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops })], ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whichever way a floor comes: in the first picture that shows anything of it all is laid that one can look at, however slow the pictures are.
    #[test]
    fn no_floor_is_seen_before_it_is_laid() {
        use Screen::*;
        use gem_core::map::{Biome, Floor, Options};
        let (none, one, two) = (None, Some((7, PlaceId(1))), Some((7, PlaceId(2))));
        // What is on the screen in one picture after the other, the last of them for as long as it takes, and in which the size changes.
        let ways: [(&str, &[(Screen, Option<(u32, PlaceId)>)], Option<usize>); 13] = [
            ("begun by hand", &[(Choose, none), (Choose, one), (Play, one)], None), ("gone on with", &[(Title, none), (Title, one), (Play, one)], None),
            ("gone on with at once", &[(Title, none), (Play, one)], None), ("the page loaded into it", &[(Play, one)], None), ("a card first", &[(Title, none), (Floor, one), (Floor, one), (Play, one)], None),
            ("a stair", &[(Play, one), (Floor, two), (Floor, two), (Play, two)], None), ("a stair with no card", &[(Play, one), (Play, two)], None),
            ("the same floor again", &[(Play, one), (Lost, one), (Play, one)], None), ("a party joined from a menu", &[(Pause, one), (Pause, two), (Play, two)], None), ("a menu opened at once", &[(Title, none), (Title, one), (Play, one), (Pause, one)], None),
            ("another size as it comes", &[(Title, none), (Title, one), (Play, one)], Some(1)), ("another size after it", &[(Title, none), (Title, one), (Play, one)], Some(2)), ("another size while it waits", &[(Title, none), (Title, one), (Play, one)], Some(3)),
        ];
        let (mut wood, mut stone, mut waited) = (0, 0, 0);
        for (k, (seed, depth)) in [(5, 1), (5, 2), (26, 3), (518, 3), (40, 3), (7, 1), (11, 2), (3, 2), (106, 1), (151, 1)].into_iter().enumerate() {
            let f = Floor::generate(seed, depth, Options::default());
            let r = f.rooms.iter().filter(|r| r.biome == [Biome::Timber, Biome::Stone][k % 2]).chain(&f.rooms).find(|r| f.tiles[f.idx(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.)].open()).unwrap();
            if r.biome == Biome::Timber { wood += 1; } else if r.biome == Biome::Stone { stone += 1; }
            // From the middle of a room of that sort, and from where a run begins.
            for eye in [[r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.], [f.start.0, f.start.1]] { for (name, way, sized) in ways { for calm in [false, true].into_iter().take(1 + (k == 0) as usize) {
                let mut pages = crate::pages::Pages::default();
                (pages.most, pages.walks) = (crate::pages::TALL, true);
                let mut c = Curtain { was: Shown { screen: Boot, floor: None }, pour: None, left: 0., saw: 0 };
                // The level is built where its floor first is there, but for one that is begun again.
                let again = if name == "the same floor again" { 2 } else { way.iter().position(|w| w.1 == way[way.len() - 1].1).unwrap() };
                let mut n = 0;
                for i in 0..100 {
                    let (screen, floor) = way[i.min(way.len() - 1)];
                    if i == again { pages.follow(&f, true); pages.built += 1; }
                    let bare = i >= again && { pages.fill(&f, eye, crate::paves(c.hides(), false)); n += 1; pages.bare };
                    c.on(Shown { screen, floor }, (pages.built, bare), if sized == Some(i) { Size::Other } else { Size::Same }, calm, 0.4);
                    if i < again || screen == Floor || c.pour.as_ref().is_some_and(|p| !p.shows()) { continue; }
                    for y in 0..f.h { for x in 0..f.w { if gem_core::nav::clear(&f, eye[0], eye[1], x as f32 + 0.5, y as f32 + 0.5, false) { for roof in [false, true] { assert!(pages.laid(roof, x, y), "{name}, {seed}/{depth}: {roof} {x} {y} from {eye:?} after {n} pictures"); } } } }
                    if i >= way.len() { break; }
                }
                waited = waited.max(n);
            } } }
        }
        println!("{wood} of wood and {stone} of stone, {waited} pictures at the most");
        assert!(wood > 1 && stone > 1);
    }
    /// The pixels of a power that works at the origin, with the hand two steps back from it.
    fn worked(v: Verb, calm: bool) -> Vec<Fleck> {
        let (mut out, mut dice) = (vec![], 7u32);
        let mut roll = || { dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (dice >> 8) as f32 / 16_777_216. };
        signs(v, &Mark { at: [0.; 3], side: (1., 0.), on: (0., 1.), hand: [0., -2., 1.4] }, calm, &mut roll, &mut out);
        out
    }
    /// Where one is so many seconds after it was born, as the shader has it but for the bounce.
    fn gone(f: &Fleck, t: f32) -> V3 {
        match &f.goes {
            Goes::Sent(to) => { let u = (t / f.s.life).min(1.); std::array::from_fn(|i| f.at[i] + (to[i] - f.at[i]) * u) }
            Goes::Thrown(v, w) => {
                let slow = if w.drag > 0. { (1. - (-w.drag * t).exp()) / w.drag } else { t };
                let up = if w.fall > 0. { (v[2] * t - 0.5 * w.fall * t * t).max(w.floor - f.at[2]) } else { v[2] * slow };
                [f.at[0] + v[0] * slow, f.at[1] + v[1] * slow, f.at[2] + up]
            }
        }
    }
    /// How far on and how high they are on the whole, and how far apart to the sides, along the way and in height. Never their colour.
    fn shape(of: &[Fleck], t: f32) -> [f32; 5] {
        let at: Vec<V3> = of.iter().map(|f| gone(f, t)).collect();
        let mean = |k: &dyn Fn(&V3) -> f32| at.iter().map(k).sum::<f32>() / at.len() as f32;
        let mid: V3 = std::array::from_fn(|i| mean(&|p| p[i]));
        let wide: V3 = std::array::from_fn(|i| mean(&|p| (p[i] - mid[i]).abs()));
        [mid[1], mid[2], wide[0], wide[1], wide[2]]
    }
    fn all_apart(shapes: &[[f32; 5]]) {
        for (i, a) in shapes.iter().enumerate() { for b in &shapes[i + 1..] {
            assert!(a.iter().zip(b).any(|(a, b)| (a - b).abs() > 0.15), "two powers look alike: {a:?} and {b:?}");
        } }
    }
    #[test]
    fn six_powers_leave_six_pictures() {
        let all = Verb::ALL.map(|v| worked(v, false));
        for (v, of) in Verb::ALL.into_iter().zip(&all) {
            assert!(!of.is_empty() && COST + of.len() <= 70, "{v:?}: {}", of.len());
            assert!(of.iter().any(|f| f.s.rgb == gem_core::make::inlaid(v)), "{v:?} has the colour of its inlay");
            let (a, b) = (shape(of, 0.), shape(of, 0.5));
            let seen = match v {
                Verb::Set => b[2] < a[2] * 0.6 && b[3] < a[3] * 0.6 && (b[1] - a[1]).abs() < 0.01,
                Verb::Draw => of.iter().all(|f| (gone(f, 0.5)[1] + 2.).abs() < 0.01),
                Verb::Mend => of.iter().all(|f| (gone(f, 0.)[2] - 0.55) * (gone(f, 0.5)[2] - 0.55) < 0.),
                Verb::Stoke => b[1] > a[1] + 0.5,
                Verb::Thrust => b[0] > a[0] + 0.8,
                Verb::Loose => b[1] < a[1] - 0.3 && b[2] > a[2] + 0.3,
            };
            assert!(seen, "{v:?} goes from {a:?} to {b:?}");
        }
        all_apart(&all.map(|of| shape(&of, 0.5)));
    }
    #[test]
    fn calm_still_shows_where_a_power_worked() {
        assert!(told(Ev::Worked, true) && !told(Ev::Boom, true) && !told(Ev::Hurt, true) && told(Ev::Boom, false));
        let all = Verb::ALL.map(|v| worked(v, true));
        for (v, of) in Verb::ALL.into_iter().zip(&all) {
            assert!(!of.is_empty(), "{v:?} is not seen");
            for f in of {
                assert!(gone(f, 0.) == gone(f, 0.5) && f.s.wait == 0. && f.s.life < 1., "{v:?} moves, or stays");
                assert!(f.at[0].hypot(f.at[1]) < 1.2, "{v:?} is somewhere else: {:?}", f.at);
            }
        }
        all_apart(&all.map(|of| shape(&of, 0.)));
    }
    /// What never comes is not waited for, whatever way it was to come; and where nothing is missing nothing is held back.
    #[test]
    fn no_curtain_stays_down() {
        use Screen::*;
        let one = Some((7, PlaceId(1)));
        for from in [Boot, Title, Choose, Floor, Pause, Lost] { for calm in [false, true] {
            let mut c = Curtain { was: Shown { screen: from, floor: None }, pour: None, left: 0., saw: 0 };
            let n = (0..100).take_while(|_| { c.on(Shown { screen: Play, floor: one }, (1, true), Size::Same, calm, 0.1); c.pour.is_some() }).count();
            assert!(n as f32 * 0.1 >= PATIENCE - 0.1 && n as f32 * 0.1 < PATIENCE + 1.5, "{from:?} {n}");
            // Whatever is missing later, when somebody has gone on, is no reason to take the picture away from them.
            c.on(Shown { screen: Play, floor: one }, (1, true), Size::Same, calm, 0.1);
            assert!(c.pour.is_none() && !c.hides());
        } }
        let mut c = Curtain { was: Shown { screen: Play, floor: one }, pour: None, left: 0., saw: 1 };
        c.on(Shown { screen: Pause, floor: one }, (1, false), Size::Same, false, 0.1);
        assert!(!c.hides() && c.pour.is_some_and(|p| p.shows()));
    }
    #[test]
    fn every_change_has_its_manner() {
        use Screen::*;
        let (none, one, two) = (None, Some((7, PlaceId(1))), Some((7, PlaceId(2))));
        let m = |a, fa, b, fb| manner(Shown { screen: a, floor: fa }, Shown { screen: b, floor: fb }, false);
        assert_eq!(m(Boot, none, Boot, none), None);
        assert_eq!(m(Play, one, Play, one), None);
        for (a, fa, b, fb, want) in [
            (Boot, none, Title, none, Manner::Boot), (Title, none, Options, none, Manner::Condense), (Choose, none, Play, one, Manner::Descend), (Title, none, Floor, two, Manner::Descend),
            (Play, one, Floor, two, Manner::Drain), (Floor, two, Play, two, Manner::Drain), (Play, one, Play, two, Manner::Drain), (Play, one, Pause, one, Manner::Sag), (Satchel, one, Play, one, Manner::Unsag),
            (Pause, one, Options, one, Manner::Condense), (Play, one, Lost, one, Manner::Bleed), (Crossroads, one, Won, one, Manner::Rise), (Lost, one, Title, none, Manner::Condense), (Lost, two, Play, one, Manner::Descend), (Won, two, Floor, one, Manner::Descend),
        ] { assert_eq!(m(a, fa, b, fb), Some(want), "{a:?} to {b:?}"); }
        assert_eq!(manner(Shown { screen: Play, floor: one }, Shown { screen: Lost, floor: one }, true), Some(Manner::Fade));
    }
}
