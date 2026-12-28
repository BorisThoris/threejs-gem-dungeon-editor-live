//! Another place, seen through a hole in this one (`gem_core::links`). It is drawn by itself, from where the same eyes would be in it and by the
//! same programs, into a picture as large as this one's, and of that the hole shows what it covers: whatever stands before the hole hides
//! it, as it hides anything behind it. Only what the hole covers on the screen is drawn at all.

use crate::camera::Camera;
use crate::gpu::DEPTH;
use crate::level::{CEILING, FLOOR, GROUND, Slab, WALL, WATER};
use crate::{Renderer, sky};
use gem_core::links::Sight;
use gem_core::{Event, View, World};
use gem_ui::{Settings, UiFrame};
use wgpu::*;

/// What a renderer has to know that draws for another one's hole: the eyes, in its own measure; the hole as the other one has it; and what of the
/// picture that covers: left, top, wide and high.
pub struct Guest { pub cam: Camera, pub sight: Sight, pub covers: [u32; 4], pub from_land: bool, /// Where the lamp in the hand hangs, in that place's own measure, and how far it lets one see.
    pub lamp: Option<([f32; 3], f32)> }

/// How far the day gets that falls through a hole, and how much of it there is.
const DAY: (f32, f32) = (18., 1.6);

impl Guest {
    /// For the shaders: how high the hole is there, and from which side it is seen.
    pub fn gate(&self) -> [f32; 4] { self.sight.open.first().map_or([0.; 4], |o| [o.1 + self.sight.by[2], if self.sight.down { 1. } else { -1. }, 0., 0.]) }
    /// What of that place lies on this side of the hole is taken out of it: the lid it had there, and the walls of the opening as far as they
    /// stand over the hole, or under it.
    pub fn cuts(&self, slabs: &mut Vec<Slab>) {
        let Sight { by, down, .. } = self.sight;
        slabs.retain_mut(|s| self.sight.open.iter().all(|([x, y, w, h], high)| {
            let (x, y, high) = (x + by[0], y + by[1], high + by[2]);
            let [a, b, z, _] = s.pos;
            let kind = s.meta[0] & 7;
            let flat = kind == FLOOR || kind == CEILING || kind == WATER;
            let partial = *w < 1. || *h < 1.;
            if partial {
                // Both mouths already have the exact cut in their meshes. Only the
                // rock faces along this opening must stop at the transfer plane.
                let on_wall = match kind {
                    WALL => a == x && y <= b && b + s.size[0] <= y + h,
                    3 => b == y && x <= a && a + s.size[0] <= x + w,
                    4 => a == x + w && y <= b && b + s.size[0] <= y + h,
                    5 => b == y + h && x <= a && a + s.size[0] <= x + w,
                    _ => false,
                };
                if !on_wall || s.meta[3] != GROUND { return true; }
            } else {
                // A wall stands on the edge of its tile, a floor begins in the corner of it.
                let rim = if flat { -0.9 } else { 0.1 };
                if a < x - 0.1 || b < y - 0.1 || a > x + w + rim || b > y + h + rim { return true; }
                if flat { return (z < high) == down; }
            }
            let (from, to) = if down { (z, (z + s.size[1]).min(high)) } else { (z.max(high), z + s.size[1]) };
            (s.pos[2], s.size[1]) = (from, to - from);
            to > from + if partial { 0. } else { 0.005 }
        }));
    }
}

/// What of a picture so large the holes to one place cover between them. None: none is in sight, or the eyes are not on the side they are seen from.
fn covers(cam: &Camera, s: &Sight, on: (u32, u32)) -> Option<[u32; 4]> {
    s.open.iter().filter_map(|o| covered(cam, o, s.down, on)).reduce(|a, b| {
        let (l, t) = (a[0].min(b[0]), a[1].min(b[1]));
        [l, t, (a[0] + a[2]).max(b[0] + b[2]) - l, (a[1] + a[3]).max(b[1] + b[3]) - t]
    })
}
fn covered(cam: &Camera, &([x, y, a, b], high): &([f32; 4], f32), down: bool, (w, h): (u32, u32)) -> Option<[u32; 4]> {
    if (cam.eye[2] > high) != down { return None; }
    let all = [(x, y), (x + a, y), (x, y + b), (x + a, y + b)].map(|(x, y)| [x, y, high]);
    if all.iter().all(|p| cam.local(*p)[2] <= 0.) { return None; }
    // A corner beside or behind the eyes is nowhere on the picture: then all of it is drawn.
    let mut to = [0., 0., w as f32, h as f32];
    let on = all.map(|p| cam.project(p));
    if on.iter().all(Option::is_some) {
        let on = on.map(|p| { let (x, y) = p.unwrap_or_default(); ((x * 0.5 + 0.5) * w as f32, (0.5 - y * 0.5) * h as f32) });
        let of = |f: fn(f32, f32) -> f32, k: fn(&(f32, f32)) -> f32| on.iter().map(k).reduce(f).unwrap_or(0.);
        to = [of(f32::min, |p| p.0), of(f32::min, |p| p.1), of(f32::max, |p| p.0), of(f32::max, |p| p.1)];
    }
    // With the pixels round it that light and air look at.
    let [l, t, r, u] = [(to[0].floor() - 8.).max(0.), (to[1].floor() - 8.).max(0.), (to[2].ceil() + 8.).min(w as f32), (to[3].ceil() + 8.).min(h as f32)];
    (r > l && u > t).then(|| [l as u32, t as u32, (r - l) as u32, (u - t) as u32])
}

/// The programs that lay such a picture over its hole. `boxes`: one hole's corner, sides and height.
pub fn laying(d: &Device, layout: &PipelineLayout, m: &ShaderModule, hdr: TextureFormat) -> RenderPipeline {
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("hole"), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout { array_stride: 20, step_mode: VertexStepMode::Instance, attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32] })] },
        fragment: Some(FragmentState { module: m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: hdr, blend: None, write_mask: ColorWrites::ALL })] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::LessEqual), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}

/// How far past the edge of a hole the place behind it is drawn, in tiles: light and air look at the pixels beside their own.
const PAST: f32 = 0.15;
/// What opens the picture of another place where the holes are, and nowhere else: all of it is as near as can be to begin with, so that nothing
/// is drawn there, and each hole is as far away as can be.
pub fn opening(d: &Device, layout: &PipelineLayout, m: &ShaderModule) -> RenderPipeline {
    let none = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::empty() });
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("opening"), layout: Some(layout),
        vertex: VertexState { module: m, entry_point: Some("vs_opens"), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout { array_stride: 20, step_mode: VertexStepMode::Instance, attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32] })] },
        fragment: Some(FragmentState { module: m, entry_point: Some("opens"), compilation_options: Default::default(), targets: &[none(TextureFormat::Rgba8UnormSrgb), none(TextureFormat::Rgba8Unorm)] }),
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(CompareFunction::Always), stencil: StencilState::default(), bias: DepthBiasState::default() }),
        multisample: MultisampleState::default(), multiview_mask: None, cache: None,
    })
}

/// All of a floor.
pub const ALL: [i32; 4] = [i32::MIN, i32::MIN, i32::MAX, i32::MAX];
/// In steps of so many tiles, or the walls would be sent anew with every step one takes.
const STEP: f32 = 2.;
impl Guest {
    /// The tiles anything can lie on that is seen from here through the holes: x0, y0, x1, y1. What is seen lies in the cone from the eyes through
    /// a hole, and that is widest at `end`, the lowest ground there is, or looking up the highest roof.
    pub fn region(&self, end: f32) -> [i32; 4] {
        let e = self.cam.eye;
        self.opens().map(|[x, y, w, h, high]| {
            let (near, far) = ((e[2] - high).abs(), (e[2] - end).abs());
            if near < 0.05 || (e[2] > high) != self.sight.down { return ALL; }
            let k = (far / near).max(1.);
            let span = |e: f32, a: f32, b: f32| {
                let (lo, hi) = (a.min(e + (a - e) * k), b.max(e + (b - e) * k));
                (((lo - 1.) / STEP).floor().max(-1e6) as i32 * STEP as i32, ((hi + 1.) / STEP).ceil().min(1e6) as i32 * STEP as i32)
            };
            let ((x0, x1), (y0, y1)) = (span(e[0], x, x + w), span(e[1], y, y + h));
            [x0, y0, x1, y1]
        }).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap_or(ALL)
    }
    /// The holes in this place's own measure, a little larger than they are: corner, sides and height.
    pub fn opens(&self) -> impl Iterator<Item = [f32; 5]> + '_ {
        let by = self.sight.by;
        self.sight.open.iter().map(move |([x, y, w, h], high)| [x + by[0] - PAST, y + by[1] - PAST, w + 2. * PAST, h + 2. * PAST, high + by[2]])
    }
}

impl Renderer {
    /// `frame`, with whatever is to be seen through a hole of the place the player is in.
    #[allow(clippy::too_many_arguments)]
    pub fn frame_all(&mut self, mut world: Option<&mut World>, view: View, alpha: f32, dt: f32, events: &[Event], ui: &UiFrame, settings: &Settings) -> Result<crate::Frame, String> {
        self.hole = None;
        if let Some(w) = world.as_deref() { self.goes_through(w); }
        // Somebody setting off is seen from outside, which is not where a hole would be looked through from.
        if let Some(w) = world.as_deref_mut().filter(|w| w.links().on() && ui.plane.is_none()) { self.looks_through(w, view, alpha, dt, settings)?; }
        self.frame(world.as_deref(), view, alpha, dt, events, ui, settings)
    }
    /// Whoever has gone through the hole looks at what was drawn behind it, and what they came from is behind it now. Each half keeps what it knows
    /// of its place: to find all of that out again took a picture that everybody would see hang.
    fn goes_through(&mut self, w: &World) {
        let Some(mut other) = self.beyond.take_if(|b| b.level.is(&w.floor) && !self.level.is(&w.floor)) else { return };
        let o = &mut *other;
        macro_rules! change { ($($f:ident),*) => { $(std::mem::swap(&mut self.$f, &mut o.$f);)* } }
        change!(gpu, level, marks, broke, beds, haze, clouds, scene, grains, fx, pools, roofs, grass, streams, grade, under_sky, outside, dazzled, drift);
        // The clock and the map belong to the picture, not to the place.
        std::mem::swap(&mut self.gpu.clock, &mut o.gpu.clock);
        self.fx.feels_as(&mut o.fx);
        self.map_version = None;
        // What this side of the hole hides is another part of each now.
        self.level.again();
        o.level.again();
        // The lantern came along and does not have to be lit again.
        self.scene.forget();
        self.pace.rest();
        self.beyond = Some(other);
    }
    fn looks_through(&mut self, w: &mut World, view: View, alpha: f32, dt: f32, settings: &Settings) -> Result<(), String> {
        // Before the first picture nobody knows how the ground here is drawn.
        if self.level.w == 0 { return Ok(()); }
        // Where the eyes will be in this picture, but for what shakes them.
        let mut cam = self.cam.clone();
        cam.calm = settings.calm;
        let (x, y, height) = w.drawn_delver_at(w.seated(), alpha);
        cam.follow_at(w, (x, y, self.level.drifted(&w.floor, x, y)), height, view, alpha, dt, settings.bob);
        cam.lens(settings.fov, self.targets.grid.0, self.targets.grid.1);
        // The nearest of those in sight. Two at once would take two pictures more.
        let far = |s: &Sight| s.open.iter().map(|([x, y, w, h], _)| (x + w * 0.5 - cam.eye[0]).hypot(y + h * 0.5 - cam.eye[1])).fold(f32::INFINITY, f32::min);
        let seen = w.sights().into_iter().filter_map(|s| covers(&cam, &s, self.targets.grid).map(|c| (s, c))).min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)));
        let Some((sight, covers)) = seen else { return Ok(()) };
        let (x, y) = crate::scene::hangs(&w.floor, cam.eye, cam.yaw);
        let lamp = (w.player.sees > 2.2).then(|| ([x + sight.by[0], y + sight.by[1], cam.eye[2] - 0.3 + sight.by[2]], w.player.sees));
        for k in 0..3 { cam.eye[k] += sight.by[k]; }
        let to = sight.to;
        let (w0, h0) = (self.targets.grid.0 as f32, self.targets.grid.1 as f32);
        let [l, t, wide, high] = covers.map(|v| v as f32);
        cam.through = Some([l / w0 * 2. - 1., 1. - (t + high) / h0 * 2., (l + wide) / w0 * 2. - 1., 1. - t / h0 * 2.]);
        self.hole = Some(sight.clone());
        let mut other = self.beyond.take().unwrap_or_else(|| Box::new(Renderer::over(self.gpu.twin(), None, self.format, self.w, self.h)));
        (other.w, other.h, other.scale, other.dot, other.step, other.lens, other.wood) = (self.w, self.h, self.scale, self.dot, self.step, self.lens, self.wood);
        other.fit();
        other.guest = Some(Guest { cam, sight, covers, from_land: w.floor.is_land(), lamp });
        let said: Vec<Event> = w.links().beyond.iter().filter(|e| e.0 == to).map(|e| e.1).collect();
        let p = &w.player;
        let (lamp, raise, sees, gloom, lives) = (p.lamp_up, p.raise, p.sees, p.gloom_until, p.lives);
        let done = w.place_within(to, |w| {
            // It is the same lamp that shines through.
            (w.player.lamp_up, w.player.raise, w.player.sees, w.player.gloom_until, w.player.lives) = (lamp, raise, sees, gloom, lives);
            other.frame(Some(w), view, alpha, dt, &said, &UiFrame::default(), settings).map(|_| ())
        });
        self.beyond = Some(other);
        done.unwrap_or(Ok(()))
    }
    /// The day that falls through a hole into a place that has none of its own.
    pub(crate) fn daylight(&self, w: &World) -> Option<([f32; 3], f32, [f32; 3])> {
        if w.floor.is_land() { return None; }
        let (s, by) = match (&self.guest, &self.hole) { (Some(g), _) if g.sight.down => (&g.sight, g.sight.by), (None, Some(s)) if !s.down => (s, [0.; 3]), _ => return None };
        // Only the country has a day to give.
        if s.down && self.guest.as_ref().is_some_and(|g| !g.from_land) || !s.down && s.to != gem_core::places::PlaceId::of(0, 0) { return None; }
        let ([x, y, a, b], high) = s.open.first().map(|(o, h)| ([o[0] + by[0], o[1] + by[1], o[2], o[3]], h + by[2]))?;
        let day = sky::day(w.hour(), w.sky.cloud, w.sky.moon_age());
        Some(([x + a * 0.5, y + b * 0.5, high - 0.2], DAY.0, std::array::from_fn(|k| (day.fill[k] + day.light[k] * 0.25) * DAY.1)))
    }
}
