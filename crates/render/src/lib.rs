//! Draws the dungeon through the player's eyes: pixel art lit as if it were solid.
//!
//! A frame, at the window's own size or a whole number of times coarser (`quality.rs`):
//! 1. colour, normal and distance of everything visible (grains, then the floor),
//! 2. light, one box per flame, each pixel walking the tile grid for its shadows, at a size near 640 x 360,
//! 3. colour x light, then effects over it, then the hands,
//! 4. bloom and the grade, then the interface, in pixels of its own: the picture,
//! 5. onto the window, a whole number of its pixels to each.

mod air;
mod camera;
#[cfg(test)]
mod delver_path_tests;
mod caves;
mod bore_roof;
mod company;
mod shield;
mod shaken;
mod crowns;
mod ether;
mod faces;
mod flame;
#[cfg(feature = "look")]
pub mod fresh;
mod frame;
pub use frame::Frame;
mod fx;
mod gaze;
mod glide;
mod gpu;
mod grains;
mod weapon_mesh;
mod falling;
mod grass;
mod flies;
mod hands;
mod stow;
mod heaps;
mod beds;
mod lens;
mod loads;
mod lime;
mod level;
mod look;
mod marks;
mod masonry;
mod beyond;
mod billows;
mod broke;
mod clouds;
mod heavens;
pub mod palette;
mod haze;
pub mod laid;
mod fields;
mod pages;
mod pane;
mod joists;
mod pools;
mod places;
mod cast;
mod beside;
mod lit;
mod quality;
mod roofs;
mod roots;
mod scene;
mod stairs;
mod cracks;
mod sky;
mod state;
mod streams;
mod wakes;
mod thrown;

use camera::{Camera, FAR, NEAR};
use fx::Fx;
use gem_art::Atlas;
use gem_core::inspect::Lens;
use gem_core::map::{Biome, Floor, Options};
use gem_core::{Event, View, World};
use gem_ui::{Screen, Settings, Tex, UiFrame};
use gpu::{Globals, Gpu, Late, Targets, UiQuad};
use grains::Grains;
use hands::Hands;
mod pack_hand;
mod pack_motion;
mod plane;
use level::Level;
use look::Grade;
use pools::Pools;
use quality::{Pace, STEPS, Way};
use scene::{Scene, Shot};
use wgpu::*;

/// How many tiles' stones are coloured in one picture, about.
const PAVES: usize = 64;
/// The same for one picture. Where nobody sees what is laid it may take its time, for then it is the sooner over.
fn paves(hidden: bool, title: bool) -> usize { if hidden || title { PAVES * pages::FAR } else { PAVES } }

/// What a shader is made from: its text as it was built in, but for the viewer (see `fresh`).
#[cfg(not(feature = "look"))]
fn source(_: &str, baked: &'static str) -> &'static str { baked }
#[cfg(feature = "look")]
use fresh::source;

pub struct Renderer {
    faults: std::sync::Arc<frame::Faults>,
    gpu: Gpu, targets: Targets, surface: Option<(Surface<'static>, SurfaceConfiguration)>, /// Stands in for the window when there is none.
    offscreen: Option<Texture>, format: TextureFormat,
    w: u32, h: u32, scale: u32, large: bool,
    /// Grains to be seen and nothing else: see `Scene::shown`.
    pub shown: Vec<gem_core::ether::Grain>,
    /// How many grains the trees in sight may come to; 0 is what is right for this card.
    pub wood: u32,
    level: Level, marks: marks::Marks, broke: broke::Broke, beds: beds::Beds, haze: haze::Haze, clouds: clouds::Sheet, heavens: heavens::Card, crowns: crowns::Crowns, scene: Scene, grains: Grains, fx: Fx, wakes: wakes::Wakes, pools: Pools, faces: faces::Faces, roofs: roofs::Roofs, ether: ether::Ether, hands: Hands, struck: shaken::Struck, pack_motion: pack_motion::PackMotion, cam: Camera, bow_focus: bool, grade: Grade, time: f32, drift: (f32, f32),
    title: Option<(Floor, Vec<(f32, f32)>)>, behind: Behind, rested: f32, on_title: bool, bytes: Vec<u8>, /// How far the eyes have got used to lamplight.
    used: f32, map_version: Option<u32>, draws: u32, count: u32, cpu_ms: f32, /// Milliseconds a picture stood waiting for the window to take it: of the last one, and as it goes along. No work of ours.
    stood: f32, stood_ms: f32, /// What the inspector has bodies and pools coloured by.
    pub lens: Lens, /// What is asked of everything, for the load lens and only while it is up.
    loads: Option<Box<loads::Loads>>, /// What the rules move by steps, between two of them.
    glide: glide::Glide, /// Which of `STEPS` the scene is drawn at, and who chooses while the player does not.
    step: usize, /// Pixels of the window to one of the scene's, all that may be chosen from (`quality::ways`) and what they were made for, and
    /// what was found the last time, until it is known among which it is.
    dot: u32, ways: Vec<Way>, made_for: (u32, u32, u32), kept: Option<(u32, usize, f32)>, /// Milliseconds the card took for a picture, where only the shell can ask it.
    pub card: Option<f32>, pace: Pace, /// Seconds the program itself worked on the last frame, where the shell can tell.
    pub work: f32, /// And how long it is since the one before it, uncut; 0 where that is what `frame` is told.
    pub gap: f32, /// Seconds between two pictures of the screen, and between two at the player's limit; 0 where there is none, or nobody knows.
    pub screen: f32, pub cap: f32, /// Whether figures or programs are still being made, for which no frame is blamed.
    pub loading: bool, /// Whether the title may keep the page a while: the yard comes next, and nobody touches anything.
    pub idle: bool, /// Whether the title has still to reach the eye. What is made meanwhile keeps the picture back in a browser, so nothing is.
    pub unseen: bool, /// Whether a menu is drawn without the room behind it, which no menu lets through: that takes figures, and a floor.
    pub plain: bool, /// Whether that place is made a piece at a time, with the menu drawn between them, for each keeps the page a while.
    pub gently: bool, /// Whether the yard comes first for whoever begins or goes on.
    pub yard: bool, world: bool,
    grass: grass::Grass, /// Whether this frame has a sky: then the picture is put together by the longer of the two.
    under_sky: bool, /// 0 to 1: how much of the day falls on what the player holds.
    outside: f32, /// Eyes used to the dark, in the first moment under the sky: 1 and then less.
    streams: streams::Streams, dazzled: f32, /// Whether it shows nothing of the floor, for that cannot be drawn yet (see `ahead`), and how long nothing was made.
    bare: bool, /// What draws the place behind a hole, the hole this frame has, where in `bytes` that is, and on the other side for whom it is drawn (`beyond`).
    beyond: Option<Box<Renderer>>, hole: Option<gem_core::links::Sight>, hole_at: u64, /// Which of the walls and floors the card has: `Guest::region`.
    region: [i32; 4], guest: Option<beyond::Guest>, breath: f32, /// What of the light in the air is drawn, how much of its specks (`air::Wants`), and how much of all of it, which comes a
    /// little after the first picture.
    air: air::Wants, motes: f32, aired: f32,
    gaze: gaze::Gaze, /// No blink is drawn, for whoever takes a picture: they go on all the same.
    pub stares: bool, plane: plane::Plane, /// Where on the page of pictures those of the Crown go that are not there yet.
    crown: Vec<gem_art::Rect>,
}

/// Window pixels to one of the game's. `large` is what somebody asked for who wants bigger words: up to twice the size, and as
/// far as the menus still fit.
fn scale_for(w: u32, h: u32, large: bool) -> u32 {
    let (w, h) = (w as f32, h as f32);
    let plain = (w / 640.).min(h / 360.).round().max(1.);
    if large { (plain * 2.).min((w / 426.).min(h / 240.).floor()).max(plain) as u32 } else { plain as u32 }
}

impl Renderer {
    /// `surface: None` renders to a texture for `read_pixels`.
    pub async fn new(instance: &Instance, surface: Option<Surface<'static>>, w: u32, h: u32, sheet: (u32, u32, &[u8])) -> Result<Renderer, String> {
        Renderer::with_atlas(instance, surface, w, h, sheet, Atlas::load()).await
    }

    /// The same with pictures of your own.
    pub async fn with_atlas(instance: &Instance, surface: Option<Surface<'static>>, w: u32, h: u32, sheet: (u32, u32, &[u8]), atlas: Atlas) -> Result<Renderer, String> {
        let adapter = instance.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: surface.as_ref(), ..Default::default() })
            .await.map_err(|e| format!("no graphics adapter: {e}"))?;
        let info = adapter.get_info();
        if info.device_type == DeviceType::Cpu { return Err(format!("{} draws on the processor; a graphics card is needed", info.name)); }
        #[cfg_attr(not(feature = "look"), allow(unused_mut))]
        let mut limits = Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        // To see what a small card shows.
        #[cfg(feature = "look")]
        if let Some(n) = std::env::var("GEM_CARD").ok().and_then(|n| n.parse().ok()) { limits.max_texture_dimension_2d = limits.max_texture_dimension_2d.min(n); }
        let features = adapter.features() & Features::TIMESTAMP_QUERY;
        let (device, queue) = adapter.request_device(&DeviceDescriptor { label: Some("gem dungeon"), required_features: features, required_limits: limits, memory_hints: MemoryHints::Performance, ..Default::default() })
            .await.map_err(|e| format!("no graphics device: {e}"))?;
        let (w, h) = (w.max(1), h.max(1));
        let surface = match surface {
            None => None,
            Some(s) => {
                let mut c = s.get_default_config(&adapter, w, h).ok_or("the window cannot be drawn to")?;
                // Colours are encoded in the shader, so the interface blends the way its author sees it.
                if let Some(f) = s.get_capabilities(&adapter).formats.iter().find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm)) { c.format = *f; }
                c.present_mode = PresentMode::AutoVsync;
                c.desired_maximum_frame_latency = 1;
                s.configure(&device, &c);
                Some((s, c))
            }
        };
        let format = surface.as_ref().map_or(TextureFormat::Rgba8Unorm, |s| s.1.format);
        Ok(Renderer { crown: if atlas.whole { vec![] } else { atlas.crown.to_vec() }, ..Renderer::over(Gpu::new(&adapter, device, queue, format, sheet, &atlas), surface, format, w, h) })
    }

    /// Does not wait for the screen any more, where one can do without: a window that nobody sees is hardly ever shown anything.
    pub fn unwaiting(&mut self) { if let Some((s, c)) = &mut self.surface { c.present_mode = PresentMode::AutoNoVsync; s.configure(&self.gpu.device, c); } }

    /// One that has drawn nothing yet, at a size of its own, on the same card: for many pictures, none of which may show what was
    /// drawn before it. Without a window only.
    pub fn afresh(mut self, w: u32, h: u32) -> Renderer { self.gpu.wipe(); Renderer::over(self.gpu, None, self.format, w.max(1), h.max(1)) }

    fn over(gpu: Gpu, surface: Option<(Surface<'static>, SurfaceConfiguration)>, format: TextureFormat, w: u32, h: u32) -> Renderer {
        let scale = scale_for(w, h, false);
        let targets = gpu.targets(Way { dot: scale, step: 0 }.sizes((w, h), scale), None);
        let ether = ether::Ether::new(&gpu);
        let mut r = Renderer {
            faults: frame::Faults::watch(&gpu.device),
            gpu, targets, surface, offscreen: None, format, w, h, scale, large: false, level: Level::default(), marks: Default::default(), broke: Default::default(), beds: Default::default(), haze: Default::default(), clouds: Default::default(), heavens: Default::default(), crowns: Default::default(), scene: Scene::default(), grains: Grains::default(), fx: Fx::default(), wakes: Default::default(), pools: Pools::default(), faces: Default::default(), roofs: Default::default(),
            ether, hands: Hands::default(), struck: Default::default(), pack_motion: Default::default(), cam: Camera::default(), bow_focus: false, grade: look::under([look::DIM; 3]), time: 0., drift: (0., 0.), title: None, behind: Behind::Nothing, rested: 0., on_title: false,
            bytes: Vec::with_capacity(1 << 18), used: 1., map_version: None, draws: 0, count: 0, cpu_ms: 0., stood: 0., stood_ms: 0., lens: Default::default(), loads: None, glide: Default::default(), shown: vec![], grass: Default::default(), streams: Default::default(),
            step: 0, dot: scale, ways: vec![], made_for: (9, 9, 9), kept: None, card: None, pace: Pace::new(0), work: 0., gap: 0., screen: 0., cap: 0., wood: 0, loading: false, idle: false, unseen: false, plain: false, gently: false, yard: false, world: false, under_sky: false, outside: 0., dazzled: 0., bare: false, beyond: None, hole: None, hole_at: 0, region: beyond::ALL, guest: None, breath: 0., air: Default::default(), motes: 1., aired: 0.,
            gaze: Default::default(), stares: false, plane: Default::default(), crown: vec![],
        };
        r.level.pages.most = if r.gpu.device.limits().max_texture_dimension_2d >= 4096 { pages::TALL } else { pages::MOST };
        r.offscreen();
        // In a browser what the title does not show is made while it is shown.
        #[cfg(not(target_arch = "wasm32"))]
        while r.prepare() {}
        #[cfg(not(target_arch = "wasm32"))]
        { r.aired = 1.; }
        r
    }

    /// Makes one more of the pipelines that were left for later, which may take as long as a frame. Says whether there was one.
    pub fn prepare(&mut self) -> bool {
        if self.unseen { return false; }
        if self.ether.prepare() { return true; }
        let next = spare(self.world.then(|| self.air.any()), self.yard, |k| self.gpu.to_make(|l| l == k).is_some());
        // Whoever has pressed already waits for the floor, and not for the air in it.
        match next { Some(Spare::One(k)) => { self.gpu.late(k); true } Some(Spare::Air) => self.bare || self.gpu.prepare_air(), None => self.bare }
    }

    /// Before the title, where the yard comes next: what puts the picture together there. Whoever presses at once would wait for it, and
    /// the title is there soon enough without its room.
    pub fn meanwhile(&mut self) { if self.yard { self.gpu.late(Late::ComposeAbove); } }
    /// Whether one of the long ones that are made at the title is still to come.
    pub fn owes(&self) -> bool { self.gpu.to_make(Late::on_title).is_some() }

    /// How sharp a scene suits this device, which step, and how long to be content with that, once it is settled and while the player leaves
    /// all of it to us.
    pub fn found(&self) -> Option<(u32, usize, f32)> {
        let (at, patience) = self.pace.found().filter(|_| (self.made_for.1, self.made_for.2) == (0, 0))?;
        let (sharp, step) = quality::mark(&self.ways, at, self.scale);
        Some((sharp, step, patience))
    }
    /// Begins with what was found the last time. Before the first frame.
    pub fn recall(&mut self, found: (u32, usize, f32)) { self.kept = Some(found); }
    /// How many pixels the scene has.
    pub fn bow_focus(&mut self, held: bool) { self.bow_focus = held; }
    /// Whether the arms before the eye are worked out from their bones and joints, for the weapons that can be held so. Otherwise all are posed.
    pub fn simulate_arms(&mut self, on: bool) { self.hands.simulated = on; }
    /// Before a picture: who was struck of late, and how far between two beats of their clock it is.
    pub fn shakes(&mut self, of: Option<(&gem_matter::struck::Shaken, f32)>) { self.struck.takes(of); }

    /// Puts so much of something in the player's eyes, for pictures: see `Gaze::put`.
    pub fn in_eyes(&mut self, what: &str, much: f32) -> bool { self.gaze.put(what, much) }
    pub fn eyes(&self) -> String { self.gaze.told() }

    pub fn drawn(&self) -> (u32, u32) { self.targets.grid }
    /// Pixels of the picture to one of the game's, and to one of the interface's.
    fn fine(&self) -> (u32, f32) { let k = self.scale / self.targets.sizes.pixel; (k, k as f32) }

    fn offscreen(&mut self) {
        if self.surface.is_some() { return; }
        self.offscreen = Some(self.gpu.device.create_texture(&TextureDescriptor {
            label: Some("picture"), size: Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2,
            format: self.format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None,
        }));
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.h) { return; }
        (self.w, self.h) = (w, h);
        if let Some((s, c)) = &mut self.surface { (c.width, c.height) = (w, h); s.configure(&self.gpu.device, c); }
        self.offscreen();
        self.measure();
    }
    /// Whether a picture waits for the screen, and how many may stand in line for it. On a fast screen two: with one the processor and the card
    /// would have to be done one after the other within a single beat, and two beats there are shorter than one at sixty.
    pub fn waits(&mut self, screen: bool, line: u32) {
        let Some((s, c)) = &mut self.surface else { return };
        let mode = if screen { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
        if (c.present_mode, c.desired_maximum_frame_latency) != (mode, line) { (c.present_mode, c.desired_maximum_frame_latency) = (mode, line); s.configure(&self.gpu.device, c); }
    }
    fn measure(&mut self) {
        let was = std::mem::replace(&mut self.scale, scale_for(self.w, self.h, self.large));
        self.pace.rest();
        // As coarse as the art stays so, whatever comes to one of its pixels now.
        if self.dot >= was { self.dot = self.dot / was * self.scale; }
        self.fit();
    }
    /// Sees to it that what is drawn into has the size it should have.
    fn fit(&mut self) {
        let sizes = Way { dot: self.dot, step: self.step }.sizes((self.w, self.h), self.scale);
        if sizes == self.targets.sizes { return; }
        let same = sizes.picture == self.targets.sizes.picture && sizes.pixel == self.targets.sizes.pixel;
        self.targets = self.gpu.targets(sizes, same.then(|| self.targets.picture.clone()));
    }

    /// The size the interface should lay itself out for, in its own pixels.
    /// A pixel that is cut by the edge of the window counts, so that everything stands on whole ones.
    pub fn ui_size(&mut self, settings: &Settings) -> (f32, f32) {
        let large = settings.ui_scale > 1;
        if self.large != large { self.large = large; self.measure(); }
        (self.w.div_ceil(self.scale) as f32, self.h.div_ceil(self.scale) as f32)
    }
    /// Where a point `h` above the ground is, in interface pixels; far off the screen when it is behind the eye.
    pub fn to_ui(&self, x: f32, y: f32, h: f32) -> (f32, f32) {
        let (k, t) = (self.scale as f32 / self.dot as f32, &self.targets.grid);
        match self.cam.project([x, y, h + self.level.ground_at(x, y)]) {
            Some((u, v)) => ((u * 0.5 + 0.5) * t.0 as f32 / k, (0.5 - v * 0.5) * t.1 as f32 / k),
            None => (-9999., -9999.),
        }
    }

    /// How crooked the building is drawn, 0 to 1 of what it is. For looking at.
    pub fn crooked(&mut self, by: f32) { self.level.less = 1. - by; }

    pub fn info(&self) -> String {
        let i = &self.gpu.info;
        let gpu = self.gpu.clock.as_ref().map_or(String::new(), |c| format!(", gpu {:.3} ms", c.ms));
        let stood = if self.surface.is_some() && cfg!(not(target_arch = "wasm32")) { format!(", waiting for the window {:.3} ms", self.stood_ms) } else { String::new() };
        format!("{} ({}), {:?}, light {:?}, quality {}, scene {}x{} x{}, {} draws, {} instances, cpu {:.3} ms{gpu}{stood}", i.name, i.backend, self.format, self.gpu.hdr, self.step, self.targets.grid.0, self.targets.grid.1, self.dot, self.draws, self.count, self.cpu_ms)
    }

    /// Goes to the way of drawing the player has chosen, or else to the one the last frames call for. `gap`: seconds since the last of them.
    fn choose(&mut self, (sharp, quality, prefer): (u32, u32, u32), gap: f32) {
        // While one picture turns into another nothing is as usual, and what is being poured must stay the size it is.
        let pouring = self.ether.pouring();
        // GEM_QUALITY=1 and GEM_SHARP=1 and up draw as if the player had chosen it, for pictures and for timing.
        #[cfg(not(target_arch = "wasm32"))]
        let [sharp, quality] = [("GEM_SHARP", sharp), ("GEM_QUALITY", quality)].map(|(k, v)| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(v));
        let now = (self.scale, sharp, quality);
        if now != self.made_for && !(pouring && self.kept.is_none()) {
            let ways = quality::ways(self.scale, sharp, quality);
            // A window of another size leaves it as sharp as it was. Whoever has left more of it to us than before sees the best first.
            let at = if let Some((s, step, patience)) = self.kept.take() { let at = quality::place(&ways, self.scale, (s, step)); self.pace.recall((at, patience)); at }
                else if (sharp, quality) == (self.made_for.1, self.made_for.2) { quality::place(&ways, self.scale, quality::mark(&self.ways, self.pace.step(), self.made_for.0)) } else { 0 };
            self.pace.among(ways.len() - 1, at);
            (self.ways, self.made_for) = (ways, now);
        }
        if pouring || self.ways.len() < 2 { self.pace.rest(); }
        self.pace.aim(prefer, self.screen, self.cap);
        self.pace.loading(self.loading);
        if let Some(ms) = self.gpu.clock.as_mut().and_then(|c| c.new.take()).or(self.card.take()) { self.pace.told(ms / 1000.); }
        let at = self.pace.frame(gap, self.work);
        if pouring { return; }
        Way { dot: self.dot, step: self.step } = self.ways[at];
        self.fit();
    }

    /// Draws one frame and shows it. `view` is where the player looks, which is fresher than the world's last step.
    #[allow(clippy::too_many_arguments)]
    pub fn adapter(&self) -> &AdapterInfo { &self.gpu.info }
    pub fn preparing(&self) -> bool { self.bare || self.ether.hides() || self.ether.pouring() }
    pub fn frame(&mut self, world: Option<&World>, view: View, alpha: f32, dt: f32, events: &[Event], ui: &UiFrame, settings: &Settings) -> Result<Frame, String> {
        let _limbs = world.map(|w| gem_matter::moves::near_view(gem_core::seen::figure(w.delver)));
        #[cfg(not(target_arch = "wasm32"))]
        let started = std::time::Instant::now();
        if self.guest.is_none() { self.choose((settings.sharp, settings.quality, settings.prefer), if self.gap > 0. { self.gap } else { dt }); }
        let dt = dt.clamp(0., 0.1);
        self.time += dt;
        // One in a frame, so that no frame is late for them.
        if gem_matter::is_made(gem_matter::Figure::Crown) && let Some(r) = self.crown.pop() { self.gpu.picture(r.x as u32, r.y as u32, &gem_art::crown(self.crown.len())); }

        let departure = ui.plane.as_ref().and_then(|p| p.departure);
        if let (Some(w), Some(picture)) = (world, ui.plane.as_ref().filter(|p| p.departure.is_none())) {
            let outcome = self.ether_plane(w, view, alpha, dt, ui, picture, settings);
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.cpu_ms += (started.elapsed().as_secs_f32() * 1000. - self.stood - self.cpu_ms) * 0.05;
                self.stood_ms += (self.stood - self.stood_ms) * 0.05;
            }
            return outcome;
        }
        if std::mem::take(&mut self.plane.active) { self.cam.forget(); self.hands.forget(); }
        if self.plain && world.is_none() { return self.menu(dt, ui, settings); }

        // --- what there is to see
        self.comes_to(world.is_some());
        let mut laid = None;
        if world.is_some() { self.behind.left(); }
        else if self.title.is_none() {
            if self.gently {
                self.rested += dt;
                if self.rested < RESTED || !self.piece() { return self.menu(dt, ui, settings); }
            } else { while !self.piece() {} }
            laid = self.behind.done(&mut self.title);
        }
        let title = self.title.take();
        let floor = world.map_or_else(|| &title.as_ref().expect("made above").0, |w| &w.floor);
        if let Some(w) = world { self.level.at(w.time); }
        self.loads = world.filter(|_| self.lens == Lens::Load).map(|_| self.loads.take().unwrap_or_else(|| Box::new(loads::Loads::new(&self.gpu))));
        let (new, changed) = laid.unwrap_or_else(|| lay(&mut self.level, floor, world, self.gpu.low()));
        if let Some(g) = self.guest.as_ref().filter(|_| changed) { g.cuts(&mut self.level.slabs); }
        // Behind a hole only what can be seen through it. The country is too wide for that, and stands higher than anybody knows.
        let region = self.guest.as_ref().filter(|_| !floor.is_land()).map_or(beyond::ALL, |g| {
            let open = || (0..floor.tiles.len()).filter(|i| floor.tiles[*i].open());
            g.region(if g.sight.down { open().map(|i| floor.ground[i]).fold(f32::INFINITY, f32::min) } else { open().map(|i| floor.ceil[i]).fold(f32::NEG_INFINITY, f32::max) })
        });
        if changed || region != self.region {
            self.region = region;
            if region == beyond::ALL { self.gpu.send_slabs(&self.level.slabs); } else {
                let some: Vec<level::Slab> = self.level.slabs.iter().filter(|s| s.within(region)).copied().collect();
                self.gpu.send_slabs(&some);
            }
        }
        // A few rows of tiles at a time, those nearest first, so that no picture waits for the stones of a whole room. Before a run nobody stands anywhere.
        let eye = world.map_or([0.; 2], |w| [w.player.x, w.player.y]);
        self.level.pages.fields.grows(world.map_or(&[], |w| &w.green.tufts), world.map_or(0, |w| w.green.rev), dt);
        self.level.pages.walks = world.is_some();
        {
            #[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
            let _pages = gem_matter::startup::span("terrain-pages");
            {
                #[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
                let _fill = gem_matter::startup::span("terrain-page-fill");
                self.level.pages.fill(floor, eye, paves(self.ether.hides(), world.is_none()));
            }
            self.gpu.send_pages(&mut self.level.pages);
        }
        let loose = self.level.loose(world, floor, dt).map(|s| s.to_vec());
        let moved = self.beds.follow(floor, &self.level.biomes);
        if let Some(slabs) = self.beds.with(loose, moved) { self.gpu.send_heaps(slabs); }
        if new { self.pace.rest(); self.scene.forget(); self.grains.forget(); self.fx.clear(); if !world.is_some_and(|w| self.cam.comes_along(w)) { self.cam.forget(); self.gaze = Default::default(); } self.grass.forget(); if floor.is_land() != self.under_sky { self.under_sky = floor.is_land(); self.dazzled = (self.under_sky && world.is_some_and(|w| w.ways.dives > 0)) as u8 as f32; self.grade = if self.under_sky { look::above(Biome::Stone) } else { look::grade(Biome::Stone) }; } }
        let fresh = self.level.update(floor);
        if fresh { self.gpu.send_highs(&self.level.highs); self.grass.ground(); }
        let hazy = self.haze.follow(world, &mut self.level, fresh);
        self.broke.follow(world.map(|w| &w.building), floor, fresh || new);
        self.marks.frame(&self.gpu, world.map(|w| &w.building), &mut self.level, fresh, hazy);
        if let Some((card, rows)) = self.haze.gas() { self.gpu.send_gas(card, rows); }

        // What a shot throws up comes off the wall where it is drawn.
        let moved: Vec<Event>;
        let events = if events.iter().any(|e| e.kind == gem_core::Ev::Puff) {
            let l = &self.level;
            moved = events.iter().map(|e| if e.kind != gem_core::Ev::Puff { *e } else {
                let g = l.ground_at(e.x, e.y);
                let [x, y] = l.moved([e.x, e.y, g + e.h]);
                Event { x, y, h: e.h + g - l.ground_at(x, y), ..*e }
            }).collect();
            &moved
        } else { events };
        self.grains.wood = if self.wood == 0 { STEPS[self.step].wood } else { self.wood };
        self.scene.small = STEPS[self.step].small;
        self.grains.begin(dt, self.lens);
        for e in events {
            if !world.is_some_and(|w| wakes::contact(e, w)) { self.fx.event(e, floor, world.map(World::seated), &mut self.cam); }
            let ground = self.level.ground_at(e.x, e.y);
            self.grains.blow(e, ground);
            if let (gem_core::Ev::Arc, Some(w)) = (e.kind, world) { self.pools.strike(w, e.x, e.y); }
        }
        self.cam.calm = settings.calm;
        match (world, &title) {
            _ if self.guest.is_some() => if let Some(g) = &self.guest { self.cam = g.cam.clone(); },
            (Some(w), _) => {
                let (x, y, height) = w.drawn_delver_at(w.seated(), alpha);
                let heap = self.level.drifted(&w.floor, x, y);
                self.cam.follow_at(w, (x, y, heap), height, view, alpha, dt, settings.bob);
            }
            (None, Some((f, path))) => self.cam.stroll(f, path, self.time, dt),
            _ => {}
        }
        let (sw, sh) = self.targets.size;
        let (gw, gh) = self.targets.grid;
        let bow_focus = self.bow_focus && world.is_some_and(|w| w.player.weapon == gem_core::Weapon::Bow && w.player.arms.draw > 0.);
        self.cam.bow_focus(bow_focus, dt);
        self.cam.lens(settings.fov, gw, gh);
        self.pack_motion.follow(world, ui.pack, new || settings.calm, dt);
        self.pack_motion.reaches(world, ui.pack, ui.reach, new, settings.calm, dt);
        if let (Some(w), Some((i, k))) = (world, ui.pack) { self.cam.pack(w, i, k); }
        else { self.pack_motion.look(&mut self.cam, world); }
        self.cam.far = if floor.is_land() { sky::FAR_ABOVE } else { FAR };
        let departing = world.zip(departure).map(|(w, t)| (w, self.level.ground_at(w.player.x, w.player.y), t));
        if let Some((w, ground, t)) = departing.filter(|_| !settings.calm) {
            self.cam.crossing(w, ground, t);
        } else if settings.shake && self.guest.is_none() && departure.is_none() { self.cam.shake(self.fx.trauma * self.fx.trauma, self.time); }

        self.glide.follow(world, alpha);
        let time = world.map_or(self.time, |w| w.time + alpha * gem_core::tuning::DT);
        let eye = self.cam.eye;
        let at = floor.idx(eye[0], eye[1]);
        let mix = floor.mix_at(at);
        self.grade.toward(&if floor.is_land() { look::above(mix.main()) } else { look::under(world.map_or([look::DIM; 3], |w| thrown::light(floor, &w.lights, eye, |l| w.light_color(l)))) }, if dt > 0. { 1. - (-dt * 2.).exp() } else { 1. });
        let outside = floor.under_sky(eye[0], eye[1]) as u8 as f32;
        self.outside += (outside - self.outside) * if new { 1. } else { 1. - (-dt * 6.).exp() };
        if self.grass.frame(world, &self.level, eye, dt) { self.gpu.send_blades(&self.grass.blades, &self.grass.anew); }
        else { self.fx.motes(world, floor, [eye[0], eye[1]], dt); }
        if let Some(w) = world { self.fx.glints(w, [eye[0], eye[1]], dt); self.fx.breath(w, eye, self.cam.fwd, dt); }
        self.fx.step(dt, floor, time);
        self.streams.frame(&self.gpu, world, eye);
        self.pools.frame(&self.gpu, floor, world, self.lens, dt);
        if let (Some(l), Some(w)) = (&mut self.loads, world) { l.frame(&self.gpu, w, self.cam.eye); }
        self.faces.frame(&self.gpu, world, dt);
        std::mem::swap(&mut self.scene.shown, &mut self.shown);
        if let Some(card) = self.roofs.follow(world, dt) { self.gpu.send_roofs(card); }
        let up = floor.is_land().then(|| sky::day(world.map_or(10., |w| w.hour()), world.map_or(0.25, |w| w.sky.cloud), world.map_or(0.5, |w| w.sky.moon_age())));
        self.under_sky = up.is_some();
        let mut day = up.unwrap_or_default();
        let omens = world.filter(|_| up.is_some()).map_or([0.; 4], |w| sky::omens(&w.sky));
        day.redden(omens[0]);
        let ready_shaft = self.hands.ready_shaft.take().filter(|_| ui.pack.is_none() && !self.pack_motion.carrying());
        let clear_hands = departure.is_none() && ui.pack.is_none() && !self.pack_motion.carrying() && ui.casting.is_none()
            && world.is_some_and(|w| !self.fx.fitting_hands(w.seated()) && w.hand_out(w.seated()).is_none());
        let placing = self.hands.prepare_placement(world.filter(|_| clear_hands && !new), events, dt);
        let pack = ui.pack.map(|p| p.0).or_else(|| self.pack_motion.drawing_from());
        self.scene.build(&Shot { struck: &self.struck, ready_shaft, placing, events, pack, pack_motion: &self.pack_motion, floor, world, level: &self.level, cam: &self.cam, pools: &self.pools, glide: &self.glide, day: up.is_some().then_some(&day), time, dt, alpha, even: !settings.flashes, still: settings.calm, lamp: self.guest.as_ref().and_then(|g| g.lamp), socket_lit: ui.socket_lit, departing: departure.is_some() && !settings.calm }, &self.gpu, &mut self.fx, &mut self.grains);
        if let Some((at, r, c)) = world.and_then(|w| self.daylight(w)) { if let Some(cover) = self.cam.cover(at, r) { self.scene.glows.push(scene::Glow { at: [at[0], at[1], at[2], r], color: [c[0], c[1], c[2], 0.], cover, ends: r * 2., gain: 1. }); } }
        self.wakes.frame(&self.gpu, world, events, new, settings.calm);
        if let Some(w) = world {
            self.grains.wear_arms(w);
            self.hands.draw_placement(w, &self.level, &self.cam, alpha, &mut self.grains);
            self.fx.show_fittings(w, &self.level, &mut self.grains, settings.calm);
        }
        if let Some(w) = world.filter(|_| departure.is_none()) {
            self.pack_motion.draw(&self.cam, &self.level, w, &mut self.hands, &mut self.grains);
            if let Some((bag, _)) = ui.pack { self.pack_motion.draw_hand(bag, &self.cam, &self.level, w, &mut self.hands, &mut self.grains); }
        }
        self.hands.muzzle = None;
        self.hands.parry_contact = None;
        self.hands.note_weapon_draws(world, events);
        if departure.is_some() {
            self.hands.grips.clear();
            self.hands.flame = None;
            if let Some((w, ground, t)) = departing.filter(|_| !settings.calm) { plane::departs(w, &self.cam, ground, t, settings.flashes, &mut self.grains); }
        } else if world.is_some_and(|w| !settings.calm && self.fx.fitting_hands(w.seated())) {
            self.hands.lower_for_fitting();
        } else if let Some(w) = world.filter(|_| self.guest.is_none() && ui.pack.is_none() && !self.pack_motion.carrying()) { self.hands.hold(w, events, &self.cam, &mut self.grains, (sw as f32, sh as f32), time, dt, settings.bob, settings.flashes, ui.casting); } else { self.hands.grips.clear(); self.hands.flame = None; }
        if let Some(w) = world {
            let mut contact = self.hands.parry_contact.take();
            for e in events.iter().rev().filter(|e| e.parry().is_some_and(|(seat, ..)| seat == w.seated())) {
                let at = contact.take().unwrap_or_else(|| gem_matter::V(e.x, e.y, e.h + floor.ground_at(e.x, e.y)));
                if e.parry_sparks() { self.fx.parry_sparks(at, self.level.ground_at(at.0, at.1), settings.calm); }
            }
        }
        self.grains.end(&self.gpu, &self.cam, |x, y| world.map_or(0., |w| w.snow_over(x, y)));
        self.fx.draw(&mut self.scene.marks, &self.cam);
        if let Some(w) = world { let s = &mut self.scene; billows::draw(w, &s.glows, &self.cam, alpha, &mut s.marks); }

        let now = ether::Now { world, cam: &self.cam, level: &self.level, flame: self.hands.flame, muzzle: self.hands.muzzle, ui, ui_scale: self.fine().1, fine: self.fine().0, calm: settings.calm, struck: &self.pools.sparks, broke: &self.broke.bits, dt, alpha };
        self.ether.frame(&self.gpu, &self.targets, &now, events);

        // --- one buffer for every instance
        self.bytes.clear();
        self.bytes.extend_from_slice(bytemuck::cast_slice(&self.scene.glows));
        let marks_at = self.bytes.len() as u64;
        self.bytes.extend_from_slice(bytemuck::cast_slice(&self.scene.marks));
        let grips_at = self.bytes.len() as u64;
        self.bytes.extend_from_slice(bytemuck::cast_slice(&self.hands.grips));
        let ui_at = self.bytes.len() as u64;
        self.lay_out(ui);
        let grains_at = self.bytes.len() as u64;
        self.bytes.extend_from_slice(bytemuck::cast_slice(&self.grains.live));
        self.hole_at = self.bytes.len() as u64;
        if let Some(g) = &self.guest { for o in g.opens() { self.bytes.extend_from_slice(bytemuck::cast_slice(&o)); } }
        else if let Some(h) = &self.hole { for (o, high) in &h.open { self.bytes.extend_from_slice(bytemuck::cast_slice(&[o[0], o[1], o[2], o[3], *high])); } }
        self.gpu.send_instances(&self.bytes);
        self.grains.cuts.send(&self.gpu, &self.grains.flesh, &self.grains.weapon_mesh);

        if self.gpu.air().is_some() { self.aired = (self.aired + dt / air::COMES).min(1.); }
        self.bare = self.ahead(ui.screen, Some(floor), dt);
        let g = &self.grade;
        let [wind, fall, soak, warmth] = grass::weather(world, self.lens, settings.calm, settings.flashes);
        // It is over in a second and a half; without flashes, and by less motion, there is none of it.
        if !self.bare { self.dazzled = sky::blink(self.dazzled, dt, self.ether.pouring()); }
        let dazzle = if up.is_some() && settings.flashes && !settings.calm { self.dazzled * self.dazzled * 1.8 * world.map_or(0., |w| w.sky.light()) } else { 0. };
        self.clouds.frame(&self.gpu, world.map(|w| &w.clouds), day.to);
        self.heavens.frame(&self.gpu, world.map(|w| &w.sky), settings.calm);
        for a in self.crowns.frame(world, &self.level, eye, day.to) { self.gpu.send_shade(self.crowns.texels(a)); }
        // Whoever wants nothing to stir sees them hang where they were when that began.
        let drift = world.map_or((0., 0.), |w| w.clouds.drift);
        if !settings.calm || up.is_none() { self.drift = drift; }
        let gaze = self.gaze.frame(&gaze::Seen { world, events, eye, fwd: self.cam.fwd, dt, on: settings.eyes && self.guest.is_none() && self.lens == Lens::Off && !self.bare, rests: ui.screen != Screen::Play, still: settings.calm, steady: !settings.flashes, plain: settings.high_contrast, stares: self.stares }, self.targets.size);
        if gaze[0][2] > 0. { self.gpu.see(self.gaze.pane()); }
        let gloom = world.map_or(0., |w| ((w.player.gloom_until - w.time) * 0.5).clamp(0., 1.));
        let last = world.map_or(0., |w| if w.player.lives == 1 { 0.32 + 0.16 * (time * 4.2).sin() } else { 0. });
        let hurt = self.fx.hurt.max(last);
        let glare = if settings.flashes { self.fx.glare * 0.16 } else { 0. };
        // Eyes used to a lamp see the shape of a whole room by it. Without one, or under a gloom, they do not.
        let lit = world.map_or(1., |w| if w.player.lamp_up { w.player.raise.clamp(0., 1.) } else { 0. }) * (1. - gloom);
        self.used += (lit - self.used) * (1. - (-dt * 2.5).exp());
        let lift = (0.3 + 0.7 * self.used) * if settings.high_contrast { 2.4 } else { 1. };
        let (c3, cam) = (|v: [f32; 3], w: f32| [v[0], v[1], v[2], w], &self.cam);
        // The coarsest step has none of the specks. They go and come one by one.
        self.motes = (self.motes + if self.step + 1 < STEPS.len() { dt } else { -dt }).clamp(0., 1.);
        self.air = air::Wants::of(self.haze.any || self.lens == Lens::Off && fall[2] > 0., if up.is_some() { air::glimmers(day.fill, day.light) } else { 1. }, self.motes);
        let globals = Globals {
            eye: c3(eye, time), right: c3(cam.right, cam.tan.0), up: c3(cam.up, cam.tan.1), fwd: c3(cam.fwd, cam.far),
            size: [gw as f32, gh as f32, NEAR, STEPS[self.step].rays],
            scr: [self.w as f32, self.h as f32, self.targets.sizes.pixel as f32, self.fine().1],
            out: [matches!(self.format, TextureFormat::Bgra8UnormSrgb | TextureFormat::Rgba8UnormSrgb) as u8 as f32, self.gpu.range, floor.w as f32, floor.h as f32],
            fine: [sw as f32, sh as f32, self.targets.div.0 as f32, self.targets.div.1 as f32],
            amb: [g.amb[0] * lift, g.amb[1] * lift, g.amb[2] * lift, 0.055 + 0.1 * (1. - self.used)], low: c3(g.low, g.sat), high: c3(g.high, 1.25 * (1. + dazzle)),
            post: [hurt, gloom, glare, if settings.flashes { self.fx.gain } else { 0. }],
            hand_dir: { let [a, b] = self.scene.hand_dir; [a, [b[0], b[1], b[2], world.map_or(0., |w| w.under_water(eye[0], eye[1], eye[2]))]] }, hand_color: self.scene.hand_color, movers: self.scene.movers,
            wet: [(self.lens != Lens::Off) as u8 as f32, self.pools.since, settings.calm as u8 as f32, !settings.flashes as u8 as f32 + 2. * settings.high_contrast as u8 as f32],
            // Whoever wants things to stand out from each other gets less of what hides them.
            air: [if self.haze.any && self.lens == Lens::Off { if settings.high_contrast { 0.45 } else { 1. } } else { 0. }, if settings.calm { 0. } else { time }, self.outside, world.map_or(0., |w| w.hour()) / 24. * std::f32::consts::TAU],
            sun: c3(day.to, up.is_some() as u8 as f32), sunlight: c3(day.light, day.cloud), fill: c3(day.fill, day.stars), zenith: c3(day.top, gem_core::land::SEA), horizon: c3(day.low, if settings.calm { 0. } else { time }), disc: c3(day.sun, !self.level.highs.is_empty() as u8 as f32), moon: c3(day.moon, self.level.top),
            under: self.scene.under,
            wind, fall, soak, warmth, gas: [self.haze.others as u8 as f32, (self.pools.lies || fall[3] > 0. || soak[0] > 0.) as u8 as f32, self.targets.sizes.air as f32, (self.step + 1 == STEPS.len()) as u8 as f32],
            clouds: [self.drift.0, self.drift.1, world.map_or(0., |w| w.clouds.shed), self.scale as f32 / self.dot as f32],
            fair: day.tints, ill: day.tints, omens, falls: world.map_or([[0.; 4]; 8], |w| sky::falls(w, self.glide.star(w), eye, |x, y| self.level.ground_at(x, y))),
            gate: match (&self.guest, &self.hole) { (Some(g), _) => g.gate(), (None, Some(h)) => h.open.first().map_or([0.; 4], |o| [0., 0., o.1, 1.]), _ => [0.; 4] },
            gaze,
        };
        self.gpu.queue.write_buffer(&self.gpu.globals, 0, bytemuck::bytes_of(&globals));
        self.title = title;

        let counts = [self.scene.glows.len(), self.scene.marks.len(), self.hands.grips.len(), ui.quads.len()].map(|n| n as u32);
        let outcome = self.show([marks_at, grips_at, ui_at, grains_at, self.hole_at], counts)?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.cpu_ms += (started.elapsed().as_secs_f32() * 1000. - self.stood - self.cpu_ms) * 0.05;
            self.stood_ms += (self.stood - self.stood_ms) * 0.05;
        }
        Ok(outcome)
    }

    /// Makes the next piece of the place behind the title, and says whether that was the last.
    fn piece(&mut self) -> bool {
        self.rested = 0.;
        self.behind = match std::mem::take(&mut self.behind) {
            Behind::Nothing => {
                let mut f = Floor::generate(7, 3, Options::default());
                for d in &mut f.doors { if d.kind != gem_core::map::DoorKind::Crack { d.open = 1.; } }
                Behind::Dug(f)
            }
            Behind::Dug(mut f) => {
                f.walls.plots = gem_core::bond::plots(&f);
                f.crumbs = gem_core::crumbs::Crumbs::of(&f);
                let path = camera::wander(&f);
                Behind::Strewn(f, path)
            }
            Behind::Strewn(f, path) => {
                let laid = lay(&mut self.level, &f, None, self.gpu.low());
                Behind::Laid(f, path, laid)
            }
            // What draws its walls, one at a time.
            whole => { let more = self.gpu.one_for(&self.level.slabs); self.behind = whole; return !more; }
        };
        false
    }

    /// Whether it is a world that is drawn now, or the title.
    fn comes_to(&mut self, world: bool) {
        self.world = world;
        if self.on_title != world { return; }
        // The title's floor is one of the dungeon's, but nobody has cut an alcove into it.
        self.level.at(f32::NEG_INFINITY);
        self.on_title = !world;
        self.fx.clear();
        self.cam.forget();
        self.hands.forget();
        self.level.at(f32::MIN);
    }

    /// The interface as the card takes it, behind what is in `bytes` already.
    fn lay_out(&mut self, ui: &UiFrame) {
        for q in &ui.quads { self.bytes.extend_from_slice(bytemuck::bytes_of(&UiQuad { at: [q.x, q.y, q.w, q.h], src: q.src, color: q.color, tex: [match q.tex { Tex::Sheet => 0, Tex::Atlas => 1, Tex::Map => 2 }, 0, 0, 0] })); }
        if self.map_version != Some(ui.map.version) { self.map_version = Some(ui.map.version); self.gpu.send_map(ui.map.w, ui.map.h, &ui.map.rgba); }
    }

    /// A menu and nothing behind it (`plain`). Says nothing about how finely this device can draw.
    fn menu(&mut self, dt: f32, ui: &UiFrame, settings: &Settings) -> Result<Frame, String> {
        self.comes_to(false);
        self.pace.rest();
        let now = ether::Now { world: None, cam: &self.cam, level: &self.level, flame: None, muzzle: None, ui, ui_scale: self.fine().1, fine: self.fine().0, calm: settings.calm, struck: &[], broke: &[], dt, alpha: 1. };
        self.ether.frame(&self.gpu, &self.targets, &now, &[]);
        self.bytes.clear();
        self.lay_out(ui);
        self.gpu.send_instances(&self.bytes);
        let ((sw, sh), (gw, gh), grade) = (self.targets.size, self.targets.grid, &self.grade);
        let globals = Globals {
            size: [gw as f32, gh as f32, NEAR, STEPS[self.step].rays], scr: [self.w as f32, self.h as f32, self.targets.sizes.pixel as f32, self.fine().1],
            out: [matches!(self.format, TextureFormat::Bgra8UnormSrgb | TextureFormat::Rgba8UnormSrgb) as u8 as f32, self.gpu.range, 1., 1.],
            fine: [sw as f32, sh as f32, self.targets.div.0 as f32, self.targets.div.1 as f32],
            low: [grade.low[0], grade.low[1], grade.low[2], grade.sat], high: [grade.high[0], grade.high[1], grade.high[2], 1.25],
            wet: [0., 0., settings.calm as u8 as f32, !settings.flashes as u8 as f32 + 2. * settings.high_contrast as u8 as f32],
            gas: [0., 0., self.targets.sizes.air as f32, 0.], clouds: [0., 0., 0., self.scale as f32 / self.dot as f32],
            ..bytemuck::Zeroable::zeroed()
        };
        self.gpu.queue.write_buffer(&self.gpu.globals, 0, bytemuck::bytes_of(&globals));
        self.bare = self.ahead(ui.screen, None, dt);
        self.show([0, 0, 0, self.bytes.len() as u64, self.bytes.len() as u64], [0, 0, 0, ui.quads.len() as u32])
    }

    /// Onto the window.
    fn show(&mut self, at: [u64; 5], counts: [u32; 4]) -> Result<Frame, String> {
        #[cfg(not(target_arch = "wasm32"))]
        let asked = std::time::Instant::now();
        if self.faults.lost()? { return Ok(Frame::DeviceLost); }
        let mut suboptimal = false;
        let shown = match (&self.surface, &self.offscreen) {
            (Some((s, c)), _) => {
                let got = s.get_current_texture();
                #[cfg(not(target_arch = "wasm32"))]
                { self.stood = asked.elapsed().as_secs_f32() * 1000.; }
                match got {
                    CurrentSurfaceTexture::Success(t) => Ok(t),
                    CurrentSurfaceTexture::Suboptimal(t) => { suboptimal = true; Ok(t) },
                    CurrentSurfaceTexture::Outdated => { s.configure(&self.gpu.device, c); return Ok(Frame::Outdated); }
                    CurrentSurfaceTexture::Lost => return Ok(Frame::Lost),
                    CurrentSurfaceTexture::Timeout => return Ok(Frame::Timeout),
                    CurrentSurfaceTexture::Occluded => return Ok(Frame::Occluded),
                    CurrentSurfaceTexture::Validation => return Err("the window's surface was refused".into()),
                }
            }
            (None, Some(t)) => Err(t.create_view(&TextureViewDescriptor::default())),
            _ => return Err("nothing to draw to".into()),
        };
        let window = match &shown { Ok(t) => t.texture.create_view(&TextureViewDescriptor::default()), Err(v) => v.clone() };
        self.record(&window, at, counts);
        #[cfg(not(target_arch = "wasm32"))]
        let given = std::time::Instant::now();
        let Ok(t) = shown else { return Ok(Frame::Offscreen); };
        self.gpu.queue.present(t);
        #[cfg(not(target_arch = "wasm32"))]
        { self.stood += given.elapsed().as_secs_f32() * 1000.; }
        if suboptimal && let Some((s, c)) = &self.surface {
            s.configure(&self.gpu.device, c);
            return Ok(Frame::Suboptimal);
        }
        Ok(Frame::Window)
    }

    /// Makes the programs that not every floor is drawn with (`gpu::Late`) while nothing moves that could stumble: behind the dark card
    /// that names a floor, and the longest at the title while it is `idle`. One at a time, with a breath between them and never in a
    /// pour. Whoever puts the card away before the last is made waits for the rest behind it. Returns whether the card stands alone
    /// until then.
    fn ahead(&mut self, screen: Screen, f: Option<&Floor>, dt: f32) -> bool {
        // At the title a press must have time to be heard between two of them.
        const BREATH: (f32, f32) = (0.1, 0.5);
        self.breath += dt;
        let title = screen == Screen::Title && self.idle;
        if screen != Screen::Floor && !title { return false; }
        let (high, dug, ribs) = (self.level.deep, self.level.has_cave(), self.level.has_boxes());
        let these = |k: Late| match f { Some(f) if !title => k.wanted(f.is_land(), high, dug, !f.springs.is_empty(), ribs) || k == Late::Dug && !f.beds.none(), _ => title && k.on_title() };
        let Some(next) = self.gpu.to_make(these) else { return false };
        if !self.ether.pouring() && self.breath > if title { BREATH.1 } else { BREATH.0 } {
            self.gpu.late(next);
            self.breath = 0.;
            // A long frame that says nothing about the card. The title goes on being judged, or its step would come in the yard.
            if !title { self.pace.rest(); }
        }
        !title && self.gpu.to_make(|k| these(k) && !k.low()).is_some()
    }

    fn record(&mut self, window: &TextureView, at: [u64; 5], counts: [u32; 4]) {
        let [marks_at, grips_at, ui_at, grains_at, grains_to] = at;
        let [mut glows, mut marks, grips, quads] = counts;
        if self.bare { (glows, marks) = (0, 0); }
        let high = !self.level.highs.is_empty();
        let timed = self.gpu.clock.as_mut().is_some_and(|c| c.due());
        let (g, t) = (&self.gpu, &self.targets);
        let mut e = g.device.create_command_encoder(&CommandEncoderDescriptor::default());
        let clear = |view, load| Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } });
        let black = LoadOp::Clear(Color { r: 0., g: 0., b: 0., a: 0. });
        let stamp = |first: bool| if timed { g.clock.as_ref().map(|c| RenderPassTimestampWrites { query_set: &c.set, beginning_of_pass_write_index: first.then_some(0), end_of_pass_write_index: (!first).then_some(1) }) } else { None };
        // For a hole only what it covers is drawn, and nothing after the scene.
        let covers = self.guest.as_ref().map(|g| g.covers);
        let only = |p: &mut RenderPass, by: u32| if let Some([x, y, w, h]) = covers { p.set_scissor_rect(x / by, y / by, (x + w).div_ceil(by) - x / by, (y + h).div_ceil(by) - y / by); };
        if covers.is_none() { self.ether.keep(&mut e, g, t); }
        let mut draws = 0;
        {
            let mut p = e.begin_render_pass(&RenderPassDescriptor {
                label: Some("shapes"), color_attachments: &[clear(&t.color, black), clear(&t.shape, black)], timestamp_writes: stamp(true),
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(Operations { load: LoadOp::Clear(if covers.is_some() { 0. } else { 1. }), store: StoreOp::Store }), stencil_ops: None }), ..Default::default()
            });
            p.set_bind_group(0, &g.common, &[]);
            p.set_bind_group(1, &g.to_draw, &[]);
            only(&mut p, 1);
            // Of a place behind a hole only what the hole shows: no light falls where nothing was drawn.
            if let Some(o) = &self.guest { let n = o.sight.open.len(); p.set_pipeline(g.opening()); p.set_vertex_buffer(0, g.instances.slice(self.hole_at..self.hole_at + 20 * n as u64)); p.draw(0..6, 0..n as u32); draws += 1; }
            // Bodies first: what stands in front of the floor saves shading the floor behind it.
            let live = self.grains.live.len() as u32;
            if live > 0 { p.set_pipeline(&g.pipes.grain); p.set_vertex_buffer(0, g.instances.slice(grains_at..grains_to)); p.draw(0..6, 0..live); draws += 1; }
            if let (Some(card), true) = (self.grains.card(), self.grains.posed > 0) {
                p.set_pipeline(&g.pipes.body);
                p.set_bind_group(2, card, &[]);
                p.draw(0..6, 0..self.grains.posed);
                draws += 1;
            }
            draws += self.grains.cuts.draw(&mut p, g, &self.grains.flesh, self.grains.weapon_mesh.len() as u32);
            if !self.plane.active {
                if g.blades.1 > 0 { p.set_pipeline(&g.pipes.grass); p.set_vertex_buffer(0, g.blades.0.slice(..)); p.draw(0..12, 0..g.blades.1); draws += 1; }
                let [built, dug] = g.heaps.1;
                for (k, own) in [(level::Program::Built, 0..built), (level::Program::Dug, built..built + dug)] { if !own.is_empty() && !self.bare { p.set_pipeline(g.slabs_by(k)); p.set_vertex_buffer(0, g.heaps.0.slice(..)); p.draw(0..6, own); draws += 1; } }
                for k in level::Program::ALL.into_iter().filter(|_| !self.bare) { let own = &g.slabs.1[k as usize]; if !own.is_empty() { p.set_pipeline(g.slabs_by(k)); p.set_vertex_buffer(0, g.slabs.0.slice(..)); p.draw(0..6, own.clone()); draws += 1; } }
                if !self.bare { draws += self.streams.draw(&mut p, g); }
            }
        }
        {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("light"), color_attachments: &[clear(&t.light, black)], ..Default::default() });
            p.set_bind_group(0, &g.common, &[]);
            p.set_bind_group(1, &t.to_light, &[]);
            only(&mut p, t.div.1);
            if glows > 0 { p.set_pipeline(if high { &g.pipes.light } else { g.late(Late::LightLow) }); p.set_vertex_buffer(0, g.instances.slice(..marks_at)); p.draw(0..6, 0..glows); draws += 1; }
        }
        // Under a lens there is no air to see.
        let air = g.air().filter(|_| !self.plane.active && self.lens == Lens::Off && !self.bare && self.air.any());
        if let Some([veil, lamp, ..]) = air { draws += air::gather(&mut e, g, t, [veil, if high { lamp } else { g.late(Late::AirLow) }], self.aired, g.instances.slice(..), glows, self.air, |p| only(p, t.sizes.air)); }
        {
            let mut p = e.begin_render_pass(&RenderPassDescriptor {
                label: Some("scene"), color_attachments: &[clear(&t.scene, black)],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: None, stencil_ops: None }), ..Default::default()
            });
            p.set_bind_group(0, &g.common, &[]);
            p.set_bind_group(1, &t.to_compose, &[]);
            only(&mut p, 1);
            // The menus hide the room behind them, so the title does not wait for what would show it.
            if self.plane.active {
                p.set_pipeline(g.late(Late::Plane));
                p.draw(0..6, 0..1);
                draws += 1;
            } else if let Some(l) = &self.loads {
                p.set_pipeline(g.late(Late::Loads));
                p.set_bind_group(1, &g.to_loads(t, &l.view()), &[]);
                p.draw(0..6, 0..1);
                p.set_bind_group(1, &t.to_compose, &[]);
                draws += 1;
            } else if !self.bare && (self.world || g.to_make(|k| k == Late::Compose).is_none()) {
                p.set_pipeline(g.late(if self.under_sky { Late::ComposeAbove } else { Late::Compose }));
                p.draw(0..3 * 2, 0..1);
                draws += 1;
            }
            if let (Some(b), Some(s)) = (&self.beyond, &self.hole) {
                p.set_pipeline(g.hole());
                p.set_bind_group(1, &b.targets.to_bloom[0], &[]);
                p.set_vertex_buffer(0, g.instances.slice(self.hole_at..self.hole_at + 20 * s.open.len() as u64));
                p.draw(0..6, 0..s.open.len() as u32);
                p.set_bind_group(1, &t.to_compose, &[]);
                draws += 1;
            }
            if let Some([.., lay, speck]) = air { draws += air::lay(&mut p, t, [lay, speck], self.air); }
            if marks > 0 { p.set_pipeline(if high { &g.pipes.fx } else { g.late(Late::FxLow) }); p.set_vertex_buffer(0, g.instances.slice(marks_at..grips_at)); p.draw(0..6, 0..marks); draws += 1; }
            if !self.plane.active { draws += self.ether.in_world(&mut p); }
            if grips > 0 { p.set_pipeline(g.late(Late::Hand)); p.set_vertex_buffer(0, g.instances.slice(grips_at..ui_at)); p.draw(0..6, 0..grips); draws += 1; }
        }
        if covers.is_some() { g.queue.submit([e.finish()]); self.draws = draws; return; }
        let steps = [(&g.pipes.pick, 0, 0), (&g.pipes.down, 1, 1)];
        for (pipe, from, to) in steps {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("bloom"), color_attachments: &[clear(&t.bloom[to], black)], ..Default::default() });
            p.set_bind_group(0, &g.common, &[]);
            p.set_bind_group(1, &t.to_bloom[from], &[]);
            p.set_pipeline(pipe);
            p.draw(0..6, 0..1);
            draws += 1;
        }
        {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("picture"), color_attachments: &[clear(&t.picture, black)], ..Default::default() });
            p.set_bind_group(0, &g.common, &[]);
            p.set_bind_group(1, &t.to_final, &[]);
            p.set_bind_group(2, &g.to_eyes, &[]);
            p.set_pipeline(&g.pipes.finish);
            p.draw(0..6, 0..1);
            draws += 1;
            if quads > 0 { p.set_pipeline(&g.pipes.ui); p.set_vertex_buffer(0, g.instances.slice(ui_at..grains_at)); p.draw(0..6, 0..quads); draws += 1; }
            draws += self.ether.in_glass(&mut p, t);
        }
        draws += self.ether.bend(&mut e, g, t);
        {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("window"), color_attachments: &[clear(window, black)], timestamp_writes: stamp(false), ..Default::default() });
            p.set_bind_group(0, &g.common, &[]);
            p.set_bind_group(1, &t.to_window, &[]);
            p.set_pipeline(&g.pipes.window);
            p.draw(0..6, 0..1);
            draws += 1;
        }
        if timed { if let Some(c) = &g.clock { c.resolve(&mut e); } }
        g.queue.submit([e.finish()]);
        if timed { if let Some(c) = &g.clock { c.fetch(); } }
        if self.offscreen.is_some() { let _ = g.device.poll(PollType::Poll); }
        self.draws = draws;
        let slabs = if self.plane.active { 0 } else { g.slabs.1.iter().map(|r| r.len() as u32).sum::<u32>() };
        self.count = slabs + glows + marks + grips + quads + self.grains.live.len() as u32 + self.grains.posed;
    }

    /// A pour that has begun since this was last asked, once: what kind (0 boot, 1 menu bend, 2 descend, 3 new floor, 4 sag and
    /// its return, 5 death, 6 victory) and how many seconds it takes.
    pub fn pour(&mut self) -> Option<(u8, f32)> { self.ether.begun.take() }

    /// Stops every pour at this share of its way, for pictures and for timing; None lets them run.
    pub fn hold(&mut self, share: Option<f32>) { self.ether.hold = share; }

    /// Stays until the graphics card has finished all it was given.
    pub fn card_done(&self) { let _ = self.gpu.device.poll(PollType::wait_indefinitely()); }

    /// The last frame as RGBA, when there is no window. Waits for the graphics card.
    pub fn read_pixels(&mut self) -> (u32, u32, Vec<u8>) {
        let Some(t) = &self.offscreen else { return (0, 0, vec![]) };
        let row = (self.w * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let d = &self.gpu.device;
        let buf = d.create_buffer(&BufferDescriptor { label: None, size: (row * self.h) as u64, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut e = d.create_command_encoder(&CommandEncoderDescriptor::default());
        e.copy_texture_to_buffer(t.as_image_copy(), TexelCopyBufferInfo { buffer: &buf, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, t.size());
        self.gpu.queue.submit([e.finish()]);
        buf.slice(..).map_async(MapMode::Read, |_| {});
        let _ = d.poll(PollType::wait_indefinitely());
        let mut out = Vec::with_capacity((self.w * self.h * 4) as usize);
        if let Ok(v) = buf.slice(..).get_mapped_range() { for y in 0..self.h { let i = (y * row) as usize; out.extend_from_slice(&v[i..i + (self.w * 4) as usize]); } }
        (self.w, self.h, out)
    }
}

/// The walls of a floor as they stand now: whether it is another floor than before, and whether anything of it is.
fn lay(level: &mut Level, floor: &Floor, world: Option<&World>, low: bool) -> (bool, bool) {
    level.roof_state(world);
    level.reveal(world);
    level.pages.cracks_are(world.map_or(&[], |w| &w.building.weak));
    level.pages.beams_are(world.map_or(&[], |w| &w.building.beams));
    level.tall(!low);
    #[cfg(all(feature = "startup-diagnostics", target_arch = "wasm32"))]
    let _land = gem_matter::startup::span("terrain-build");
    level.build_view(floor, world)
}

/// Seconds between two pieces of the place behind the title, in which a press is heard.
const RESTED: f32 = 0.25;
/// That place, as far as it is made: dug out, then with its crumbs and the way through it, then with its walls laid in `Level`.
#[derive(Default)]
enum Behind { #[default] Nothing, Dug(Floor), Strewn(Floor, Vec<(f32, f32)>), Laid(Floor, Vec<(f32, f32)>, (bool, bool)) }
impl Behind {
    /// A world is drawn, and `Level` holds that. What was laid there has to be laid again.
    fn left(&mut self) { if let Behind::Laid(..) = self && let Behind::Laid(f, path, _) = std::mem::take(self) { *self = Behind::Strewn(f, path); } }
    /// Hands the whole of it over.
    fn done(&mut self, to: &mut Option<(Floor, Vec<(f32, f32)>)>) -> Option<(bool, bool)> {
        let Behind::Laid(f, path, laid) = std::mem::take(self) else { return None };
        *to = Some((f, path));
        Some(laid)
    }
}

/// What is made between two frames, once the title has been seen: a program of the list, or one more of the air's.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spare { One(Late), Air }
/// `world`: in one, whether its air shows anything. `lacks`: whether a program is still to be made. At the title what the yard shows goes
/// first (`Renderer::ahead`); in the yard nothing is made that only somebody below will see.
fn spare(world: Option<bool>, yard: bool, lacks: impl Fn(Late) -> bool) -> Option<Spare> {
    if let Some(k) = [Late::Hand, Late::Struck].into_iter().find(|k| lacks(*k)) { return Some(Spare::One(k)); }
    // The yard's stream, short enough for any menu.
    if yard && world.is_none() && let Some(k) = [Late::Stream, Late::Fall, Late::Soak, Late::Pour, Late::Heave].into_iter().find(|k| lacks(*k)) { return Some(Spare::One(k)); }
    match world {
        Some(shows) => shows.then_some(Spare::Air),
        None if yard && Late::ALL.into_iter().any(|k| k.on_title() && lacks(k)) => None,
        None => Some([Late::Compose, Late::Box].into_iter().find(|k| lacks(*k)).map_or(Spare::Air, Spare::One)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Behind, Spare, gpu, gpu::Late, spare};
    use std::collections::HashMap;

    /// What the program writes and what the shaders read is one list: another order still compiles, and draws nonsense.
    #[test]
    fn the_globals_are_where_the_shaders_look_for_them() {
        use crate::gpu::Globals;
        use std::mem::offset_of;
        macro_rules! at { ($($f:ident),+) => { vec![$((stringify!($f).trim_end_matches('_'), offset_of!(Globals, $f))),+] } }
        let ours = at!(eye, right, up, fwd, size, scr, out, fine, amb, low, high, post, hand_dir, hand_color, movers, wet, air, sun, sunlight, fill, zenith, horizon, disc, moon, under, wind, fall, soak, warmth, gas, clouds, fair, ill, omens, falls, gate, gaze);
        let module = naga::front::wgsl::parse_str(include_str!("shaders/common.wgsl")).unwrap();
        let (members, span) = module.types.iter().find_map(|(_, t)| match &t.inner { naga::TypeInner::Struct { members, span } if t.name.as_deref() == Some("Globals") => Some((members, *span)), _ => None }).unwrap();
        let theirs: Vec<(&str, usize)> = members.iter().map(|m| (m.name.as_deref().unwrap().trim_end_matches('_'), m.offset as usize)).collect();
        assert_eq!(ours, theirs);
        assert_eq!(span as usize, size_of::<Globals>());
    }
    /// Whoever begins a run while the title is still making its place has put another into `Level`: what was laid there is laid again,
    /// and what was dug and strewn is kept.
    #[test]
    fn a_run_begun_too_soon_costs_the_title_only_its_walls() {
        let floor = || gem_core::map::Floor::lab(5);
        let mut b = Behind::Laid(floor(), vec![(1., 2.)], (true, true));
        b.left();
        assert!(matches!(&b, Behind::Strewn(_, path) if path[..] == [(1., 2.)]));
        let mut title = None;
        assert!(b.done(&mut title).is_none() && title.is_none(), "it is not whole");
        let mut b = Behind::Laid(floor(), vec![], (true, false));
        assert_eq!(b.done(&mut title), Some((true, false)));
        assert!(title.is_some() && matches!(b, Behind::Nothing));
        let mut b = Behind::Dug(floor());
        b.left();
        assert!(matches!(b, Behind::Dug(_)));
    }
    /// The interface has 360 rows or a little more or less, whatever the window.
    #[test]
    fn a_window_of_the_usual_sizes_keeps_its_scale() {
        use super::scale_for;
        assert_eq!([(1280, 720), (1920, 1080), (2560, 1440), (800, 600)].map(|s| scale_for(s.0, s.1, false)), [2, 3, 4, 1]);
        // Large is larger wherever a menu still fits, and never smaller.
        for (w, h, of) in [(1280, 720, 3), (1366, 768, 3), (1920, 1080, 4), (2560, 1440, 6), (3840, 2160, 9), (1024, 768, 2)] {
            let k = scale_for(w, h, true);
            assert_eq!(k, of, "{w}x{h}");
            assert!(k >= scale_for(w, h, false) && w.div_ceil(k) >= 427 && h.div_ceil(k) >= 240, "{w}x{h}");
        }
    }
    /// Every entry point as WebGL2 gets it, in GLSL ES 3.00: `(shader, entry point, text)`. Whatever does not survive that ends the test.
    fn translated() -> Vec<(&'static str, String, String)> {
        use naga::back::glsl;
        let mut all = vec![];
        for (name, source) in crate::gpu::SHADERS.into_iter().chain(crate::ether::SHADERS) {
            let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
            let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            for entry in &module.entry_points {
                let options = glsl::Options { version: glsl::Version::Embedded { version: 300, is_webgl: true }, ..Default::default() };
                let pipeline = glsl::PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
                let mut out = String::new();
                let mut w = glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, naga::proc::BoundsCheckPolicies::default()).unwrap_or_else(|e| panic!("{name}/{}: {e}", entry.name));
                w.write().unwrap_or_else(|e| panic!("{name}/{}: {e}", entry.name));
                // GEM_GLSL=folder keeps them, for whoever wants to time a compiler on one.
                if let Ok(dir) = std::env::var("GEM_GLSL") { std::fs::write(format!("{dir}/{name}.{}.glsl", entry.name), &out).unwrap(); }
                all.push((name, entry.name.clone(), out));
            }
        }
        all
    }

    /// How many words and signs a program has once each function is written out wherever it is called, which is what Direct3D's compiler does.
    fn written_out(glsl: &str) -> usize {
        let mut functions: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut open = None;
        for line in glsl.lines() {
            match open {
                None if line.ends_with(") {") => open = line.split('(').next().and_then(|l| l.split_whitespace().last()),
                Some(_) if line == "}" => open = None,
                Some(f) => words(line, functions.entry(f).or_default()),
                None => {}
            }
        }
        fn size<'a>(f: &'a str, all: &HashMap<&'a str, Vec<&'a str>>, known: &mut HashMap<&'a str, usize>) -> usize {
            if let Some(n) = known.get(f) { return *n; }
            let own = &all[f];
            let n = own.len() + own.windows(2).filter(|w| w[1] == "(" && all.contains_key(w[0])).map(|w| size(w[0], all, known)).sum::<usize>();
            known.insert(f, n);
            n
        }
        size("main", &functions, &mut HashMap::new())
    }
    fn words<'a>(line: &'a str, to: &mut Vec<&'a str>) {
        let mut rest = line.trim_start();
        while let Some(c) = rest.chars().next() {
            let n = if c.is_alphanumeric() || c == '_' { rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len()) } else { c.len_utf8() };
            to.push(&rest[..n]);
            rest = rest[n..].trim_start();
        }
    }

    /// WebGL2 gets these shaders as GLSL ES 3.00, so every one of them has to survive the translation.
    #[test]
    fn shaders_translate_to_webgl2() { for (_, _, text) in translated() { assert!(text.starts_with("#version 300 es")); } }

    #[test]
    fn a_function_counts_wherever_it_is_called() {
        let once = "float f(float x) {\n    return x * 2.0;\n}\nvoid main() {\n    a = f(1.0);\n}\n";
        let twice = "float f(float x) {\n    return x * 2.0;\n}\nvoid main() {\n    a = f(1.0);\n    a = f(1.0);\n}\n";
        assert_eq!((written_out(once), written_out(twice)), (16, 32));
    }

    /// What is made late is found by its place at the end of the list.
    #[test]
    fn what_is_made_late_is_last_in_the_list() {
        assert_eq!(Late::ALL.map(|k| gpu::SHADERS[k.place()].0), ["compose above", "light low", "fx low", "air low", "level", "hand", "level", "stream", "stream", "stream", "stream", "stream", "compose", "level", "level", "ether plane", "loads", "weapon_mesh"]);
        assert_eq!(Late::ALL.map(|k| k as usize), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]);
        assert_eq!(Late::ALL.map(|k| k.wanted(true, true, false, false, false)), [true, false, false, false, true, true, false, false, false, false, false, false, false, false, false, false, false, true]);
        assert_eq!(Late::ALL.map(Late::on_title), [true, false, false, false, true, false, false, false, false, false, false, false, false, false, false, false, false, false]);
        assert_eq!(Late::ALL.map(Late::low), Late::ALL.map(|k| k.wanted(false, false, false, false, false) && !matches!(k, Late::Hand | Late::Struck | Late::Compose)));
    }
    /// What the title leaves out is there before a floor needs it, and nobody waits in the yard for what only a floor below shows.
    #[test]
    fn what_can_wait_comes_when_it_is_wanted() {
        let all = |_| true;
        let but = |made: &'static [Late]| move |k: Late| !made.contains(&k);
        for (world, yard) in [(None, true), (None, false), (Some(false), true)] { assert_eq!(spare(world, yard, all), Some(Spare::One(Late::Hand))); }
        assert_eq!(spare(None, true, but(&[Late::Hand])), Some(Spare::One(Late::Struck)));
        // The yard comes next: first what it shows, then the rest. In the yard by day, nothing.
        let (short, long) = (&[Late::Hand, Late::Struck, Late::Stream, Late::Fall, Late::Soak, Late::Pour, Late::Heave], &[Late::Hand, Late::Struck, Late::Stream, Late::Fall, Late::Soak, Late::Pour, Late::Heave, Late::ComposeAbove, Late::Land]);
        assert_eq!(spare(None, true, but(&[Late::Hand, Late::Struck])), Some(Spare::One(Late::Stream)));
        assert_eq!((spare(None, true, but(short)), spare(None, true, but(long)), spare(None, true, |_| false)), (None, Some(Spare::One(Late::Compose)), Some(Spare::Air)));
        assert_eq!((spare(Some(false), true, but(&[Late::Hand, Late::Struck])), spare(Some(true), true, but(&[Late::Hand, Late::Struck]))), (None, Some(Spare::Air)));
        // A floor below comes next, from a run that was kept, `?dungeon` or the lab: all it shows, at once. And the card of a descent waits for it.
        assert_eq!([&[Late::Hand, Late::Struck] as &[_], &[Late::Hand, Late::Struck, Late::Compose], &[Late::Hand, Late::Struck, Late::Compose, Late::Box]].map(|m| spare(None, false, but(m))), [Some(Spare::One(Late::Compose)), Some(Spare::One(Late::Box)), Some(Spare::Air)]);
        assert!(Late::Compose.wanted(false, false, false, false, false) && !Late::Compose.low() && !Late::Compose.wanted(true, false, false, false, false));
    }

    /// A card in a tablet draws all of what is hidden as soon as the program may leave a pixel out: 44 ms for a room that takes 35.
    #[test]
    fn what_draws_walls_and_floors_leaves_no_pixel_out() {
        let text = include_str!("shaders/level.wgsl");
        let from = text.find("@fragment fn fs(").unwrap();
        let own = &text[from..from + text[from..].find("\n}\n").unwrap()];
        assert!(!own.contains("discard"));
        // It stands in the entry of the boxes and nowhere else, so nothing that `fs` calls has it either.
        let from = text.find("@fragment fn fs_box(").unwrap();
        let boxes = &text[from..from + text[from..].find("\n}\n").unwrap()];
        assert_eq!((text.matches("discard;").count(), boxes.matches("discard;").count()), (1, 1));
    }
    /// In the browser on Windows a program takes Direct3D the longer to make the more there is of it written out; how long its text is
    /// says little. Measured on 23 December 2026 on a 9950X3D with WebGL2: under 8 000 no more than 0.4 s, 30 000 about 2.5 s, 48 000 some 4 to 10 s
    /// and 61 000 up to 18 s, and nobody sees a picture before that. Whoever comes over the limit calls what is long from one
    /// place instead of two, or gives it a shader of its own that is made when it is first wanted (`Gpu::late`).
    #[test]
    fn no_shader_takes_direct3d_long() {
        const LIMIT: usize = 10_000;
        // Those that were over it already, as big as they were. They may shrink, as they all did when noise asked for its four corners at once.
        // The land has 31 580 since it has a sky with stars, northern lights, lanterns and a rainbow in it, and had 23 862 before.
        let known = |name: &str, entry: &str| match (name, entry) { ("level", "fs" | "fs_land" | "fs_cave") => 40_000, ("level", "fs_dug") => 22_000, ("ether pour", "vs") => 24_000, ("compose above", "fs") => 33_000, _ => LIMIT };
        let sizes: Vec<_> = translated().into_iter().map(|(name, entry, text)| (name, entry, written_out(&text))).collect();
        // Seen with `-- --nocapture`.
        for (name, entry, n) in &sizes { println!("{n:6} {name}/{entry}"); }
        let over: Vec<String> = sizes.iter().filter(|(name, entry, n)| *n > known(name, entry)).map(|(name, entry, n)| format!("{name}/{entry}: {n}, no more than {} allowed", known(name, entry))).collect();
        assert!(over.is_empty(), "Too much for Direct3D, see above this test:\n{}", over.join("\n"));
    }
}
