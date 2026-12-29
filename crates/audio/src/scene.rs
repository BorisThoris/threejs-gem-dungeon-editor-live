//! What the ears make of the world. `listen` is the only code that knows how the simulation is laid out; it reduces a
//! `World` to a `Scene`, a small plain value that crosses to the audio callback once a frame and that tests can write
//! by hand.

#[path = "around.rs"]
pub mod around;
use crate::answers;
use crate::asked::Asked;
use crate::taps::{TAPS, Tap};
use crate::outside::Outside;
use crate::held::{HUMS, Hum, Level, OFF};
use crate::score::{Cue, Piece};
use crate::voice::Place;
use gem_core::map::{Floor, MobKind, OPAQUE, ThingKind, Tile};
use gem_core::nav::{self, Field};
use gem_core::places::Which;
use gem_core::soundway::Soundway;
use gem_core::tuning::soundway::{EARSHOT, FAST, SPECKS};
use gem_core::tuning::{ALARM_MAX, ether::ETHER_MAX, BOMB_FUSE, SENTRY_PATIENCE, heat_band};
use gem_core::ether::Mind;
use gem_matter::Stuff;
use gem_matter::swallows::Bands;
use gem_core::{LightKind, Mode, Phase, View, World};

/// The room's own sound: seconds to die away, the corner its walls damp above, and how much of it there is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room { pub t60: f32, pub damp: f32, pub wet: f32, /// Seconds that what is low takes: walls of board keep it, walls of stone do not.
    pub low: f32 }
impl Default for Room { fn default() -> Room { around::OPEN } }

#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub held: [Level; HUMS], pub room: Room, /// What the nearest faces give back first.
    pub taps: [Tap; TAPS], pub cue: Cue, /// gem_core::map::Biome as a number.
    pub biome: u8, pub alarm: f32, /// How full the player is of ether, 0..1.
    pub ether: f32, /// How much is being said by the ear, 0..1: whatever lies under a voice makes room for it.
    pub speech: f32,
    /// The world is running: false when paused, or when there is none.
    pub live: bool, /// Music stands behind a door while the game waits.
    pub paused: bool, pub volume: f32, pub music: f32,
}
impl Scene {
    pub fn empty() -> Scene {
        Scene { held: [OFF; HUMS], room: Room { t60: 1., damp: 4000., wet: 0.5, low: 1. }, taps: [Tap::default(); TAPS], cue: Cue { piece: Piece::Title, tension: 0., chase: false, fight: false, rage: false }, biome: 1, alarm: 0., ether: 0., speech: 0., live: false, paused: false, volume: 1., music: 1. }
    }
}

/// The player's ears. How sound gets to them is worked out ten times a second and not per event.
#[derive(Default)]
pub struct Ears { /// How sound gets to them, from every place on the floor.
    pub way: Soundway, /// Where each tile seems to be heard from, by the last few times together: nothing leaps from ear to ear.
    seem: Vec<(f32, f32)>, /// The open ways to other rooms, whose answers come along them.
    walk: Field, deaf: Vec<bool>, floor: (Which, i32), stale: f32, chase: f32, fight: f32, at: (f32, f32), yaw: f32,
    /// Frames until the loose grains are gone through again, and the tiles round the player they are sorted into.
    sift: u32, tiles: Vec<Heap>, corner: (i32, i32), fallen: Heap, /// Where most of the creeping ones are, and where the falling ones have just come to rest.
    swarms: [Heap; 3], rain: Heap, /// What the place answers, and which faces of it first.
    around: Room, air: around::Air, faces: [answers::Echo; TAPS], /// What each room answers by itself.
    asked: Asked, /// What lies on the floors.
    lain: answers::Lain, /// Wind, leaves and crickets, where there is a sky.
    outside: Outside }

/// Some grains in one place: how many, the middle of them, and the share that the lantern holds still.
#[derive(Clone, Copy, Default, Debug)]
struct Heap { n: f32, x: f32, y: f32, pinned: f32 }
impl Heap {
    /// Sums, until `mean` is asked for.
    fn add(&mut self, o: Heap) { self.n += o.n; self.x += o.x; self.y += o.y; self.pinned += o.pinned; }
    fn mean(self) -> Heap { let k = 1. / self.n.max(1.); Heap { n: self.n, x: self.x * k, y: self.y * k, pinned: self.pinned * k } }
}

/// Frames to a round of the loose grains, and the tiles each way round the player that they are sorted into.
const SLICES: u32 = 12;
const WIDE: i32 = 23;

/// How high a thing has to be for a yard's wall not to stand between, in tiles.
const OVER: f32 = 2.4;
/// How many tiles down a passage another room still answers.
const ANSWERS: u16 = 44;

/// What gets here only by being thrown back or round a corner has lost its edge: the corner of what is left, and what is
/// left of its loudness.
const ROUND: (f32, f32) = (5200., 0.75);
/// Straight through the rock: as far as so many times the way and so many tiles more, what is left of its loudness, and the
/// corner. It is heard that way where every other is longer.
const ROCK: (f32, f32, f32, f32) = (1.1, 12., 0.5, 500.);
/// How much of where a tile seems to be heard from is the newest.
const TURNS: f32 = 0.35;

/// The corner, in Hz, of the voices' two soft poles that take as much more of each band than of the one below it as the way
/// here has. In sight, only the edge goes, and half as much of it: what comes straight does not meet floor and roof on its way
/// as what is thrown about does.
fn dulled(left: &Bands, straight: bool) -> f32 {
    let of = |low: f32, high: f32, hz: f32| {
        let r = (high / low.max(1e-6)).clamp(0., 1.).sqrt();
        // (1 + u) / (1 + 16 u) = r, where u is the square of the lower band over the corner.
        if r >= 0.999 { 20000. } else { hz / ((1. - r) / (16. * r - 1.).max(1e-3)).sqrt() }
    };
    if straight { of(left[1].sqrt(), left[2].sqrt(), 1000.) } else { of(left[1], left[2], 1000.).min(of(left[0], left[1], 250.)) }.clamp(300., 20000.)
}

impl Ears {
    fn attend(&mut self, w: &World, yaw: f32, dt: f32) {
        let (f, x, y) = (&w.floor, w.player.x, w.player.y);
        self.at = (x, y);
        self.yaw = if yaw.is_finite() { yaw } else { 0. };
        self.stale -= dt;
        let key = (f.which(), f.w);
        if self.stale > 0. && key == self.floor { return; }
        if key != self.floor { self.seem.clear(); self.walk = Field::plain(f); self.floor = key; }
        self.stale = 0.1;
        // What would get from here to there gets from there to here: one noise at the ears answers for all others.
        // With as many specks as a near one has: it is asked ten times a second, and by things close by. What is the same is kept.
        self.way.keeps(w, x, y, EARSHOT, SPECKS);
        self.seem.resize(f.tiles.len(), (0., 0.));
        for (was, now) in self.seem.iter_mut().zip(self.way.ways()) {
            let Some(now) = now else { *was = (0., 0.); continue };
            let k = if *was == (0., 0.) { 1. } else { TURNS };
            *was = (was.0 + (now.0 - was.0) * k, was.1 + (now.1 - was.1) * k);
        }
        self.deaf.clear();
        self.deaf.extend(f.flags.iter().map(|g| g & OPAQUE != 0));
        self.walk.flood(x, y, &self.deaf, ANSWERS);
        self.lain.looks(w);
        self.asked.look(f, &self.deaf, &self.lain);
        self.around = around::around(&mut self.air, f, &self.walk, usize::try_from(f.room_of(x, y)).ok(), self.asked.says());
        self.faces = answers::faces(f, x, y);
    }

    /// The same for what is `h` over the ground. Under the open sky what is high up is over every wall.
    pub fn hear_at(&self, f: &Floor, x: f32, y: f32, h: f32, reach: f32) -> Place { self.reaches(f, x, y, reach, h >= OVER && f.under_sky(x, y) && f.under_sky(self.at.0, self.at.1)) }
    /// How something at (x, y) reaches the player: straight, thrown back and round corners, or through what is shut.
    /// `reach` is the distance at which it has halved.
    pub fn hear(&self, f: &Floor, x: f32, y: f32, reach: f32) -> Place { self.reaches(f, x, y, reach, false) }
    fn reaches(&self, f: &Floor, x: f32, y: f32, reach: f32, clear: bool) -> Place {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        let d = dx.hypot(dy);
        // What is in a wall or a post is heard from beside it, and a place on an edge from both of its sides.
        const BESIDE: [(f32, f32); 5] = [(0., 0.), (0.6, 0.), (-0.6, 0.), (0., 0.6), (0., -0.6)];
        let near = BESIDE.map(|o| (self.way.heard(f, x + o.0, y + o.1), self.seem.get(f.idx(x + o.0, y + o.1)).copied().unwrap_or_default()));
        let h = near.iter().min_by(|a, b| a.0.far.total_cmp(&b.0.far)).unwrap_or(&near[0]).0;
        // And a wall is in sight if a face of it is.
        let sight = |o: &(f32, f32)| nav::clear(f, self.at.0, self.at.1, x + o.0, y + o.1, false);
        let straight = clear || d < 0.8 || if f.tile(x, y).open() { sight(&BESIDE[0]) } else { BESIDE[1..].iter().any(|o| f.tile(x + o.0, y + o.1).open() && sight(o)) };
        let rock = !straight && d * ROCK.0 + ROCK.1 < h.far;
        // Where it seems to come from is the middle of all the ways there. The less they agree, the less it has a side.
        let (mut bx, mut by, mut all) = (0., 0., 1e-6);
        for (n, to) in near.iter().filter(|n| n.0.far.is_finite()) { let k = 1. / (1. + n.far - h.far); bx += to.0 * k; by += to.1 * k; all += k; }
        // It is where it is if nothing is between; else it comes from the doorway, or from whatever threw it here.
        let (ex, ey) = if straight || rock || h.far.is_infinite() { (dx, dy) } else { (bx / all * d, by / all * d) };
        // Which ear, and how far behind. Close enough to touch, a sound is all round you.
        let (sin, cos) = self.yaw.sin_cos();
        let near = d + 0.5;
        let (ahead, side) = ((ex * cos + ey * sin) / near, (ey * cos - ex * sin) / near);
        let (pan, behind) = (0.92 * side, (-ahead).max(0.));
        let (far, cut, keep) = if clear { (d, (22000. - 650. * d).max(9000.), 1.) } else if rock { (d * ROCK.0 + ROCK.1, ROCK.3, ROCK.2) } else if h.far.is_infinite() { (d, 9000., 1.) } else {
            // Of what the stuffs on its way have taken, `far` has how much, and the corner has how much more of the high.
            let taken = dulled(&h.left, straight);
            // The specks tell a place by its tile; how near it is within that, the ears know better.
            if straight { (d + (h.far - h.late * FAST).max(0.), taken.min((22000. - 650. * d).max(9000.)), 1.) }
            else { let run = h.far.max(d); (run, taken.min(ROUND.0 / (1. + 0.09 * run)), ROUND.1) }
        };
        let q = far / reach.max(0.1);
        // The tail of the curve is brought down to nothing, so distant things leave rather than linger.
        let gain = keep / (1. + q * q) * (1. - (q / 5.).min(1.).powi(4));
        // Ears face forward: what is behind is duller and a little quieter. Through a wall there is less top to lose.
        let (gain, cut) = (gain * (1. - 0.28 * behind), cut * (1. - if keep == 1. { 0.78 } else { 0.4 } * behind));
        Place { gain, pan, cut, wet: (0.16 + 0.035 * far + if keep < 1. { 0.12 } else { 0. }).min(0.8), late: if rock { d / FAST } else { h.late.min(far / FAST) } }
    }

    /// What the faces round a place give back of a noise there. Round a corner it is the doorway that the noise comes out of, and the
    /// faces are those on this side of it. None if it only gets here through something.
    pub fn echoes(&self, f: &Floor, x: f32, y: f32) -> Option<[Tap; TAPS]> {
        let sight = |x: f32, y: f32| nav::clear(f, self.at.0, self.at.1, x, y, false);
        let open = |x: f32, y: f32| { let i = f.idx(x, y); f.tiles[i].open() && f.flags[i] & OPAQUE == 0 };
        // What strikes a wall or a post is thrown back from before it, on the side where the ears are.
        let far = |o: &(f32, f32)| (x + o.0 - self.at.0).hypot(y + o.1 - self.at.1);
        let (x, y) = if open(x, y) { (x, y) } else { let o = [(0.6, 0.), (-0.6, 0.), (0., 0.6), (0., -0.6)].into_iter().filter(|o| open(x + o.0, y + o.1)).min_by(|a, b| far(a).total_cmp(&far(b)))?; (x + o.0, y + o.1) };
        let (at, way) = if sight(x, y) { ((x, y), 0.) } else {
            let at = self.opening(f, x, y)?;
            let all = self.way.heard(f, x, y).late * FAST;
            let first = (x - at.0).hypot(y - at.1);
            (at, if all.is_finite() { (all - (at.0 - self.at.0).hypot(at.1 - self.at.1)).max(first) } else { first })
        };
        Some(answers::thrown(f, at, self.at, way).map(|e| self.tap(&e)))
    }
    /// The first place on the way here from (x, y) that is in sight: down the steps that were counted from the ears.
    fn opening(&self, f: &Floor, x: f32, y: f32) -> Option<(f32, f32)> {
        let (wide, mut i) = (f.w as usize, f.idx(x, y));
        let steps = |i: usize| self.walk.at_place(i);
        if steps(i) == nav::FAR { return None; }
        for _ in 0..=ANSWERS {
            let at = ((i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5);
            if nav::clear(f, self.at.0, self.at.1, at.0, at.1, false) { return Some(at); }
            let next = [i + 1, i.wrapping_sub(1), i + wide, i.wrapping_sub(wide)].into_iter().filter(|j| *j < f.tiles.len()).min_by_key(|j| steps(*j))?;
            if steps(next) >= steps(i) { return None; }
            i = next;
        }
        None
    }
    fn tap(&self, e: &answers::Echo) -> Tap { let [_, mid, high] = e.left; Tap { late: e.late, gain: mid, pan: if e.from.is_nan() { 0. } else { 0.8 * (e.from - self.yaw).sin() }, cut: 1500. + 9000. * (high / mid.max(1e-3)).min(1.).powi(2) } }

    /// There may be sixteen thousand loose grains, so they are sorted by the tile in twelve slices, one a frame, and heard
    /// five times a second. Every grain is looked at once a round, so one that lay down since the last round is new.
    pub fn sift(&mut self, w: &World) {
        let n = w.grains.len();
        let part = self.sift as usize;
        if part == 0 {
            if !self.tiles.is_empty() { self.hear_grains(); }
            self.tiles.clear();
            self.tiles.resize((WIDE * WIDE) as usize, Heap::default());
            self.fallen = Heap::default();
            self.corner = (self.at.0.floor() as i32 - WIDE / 2, self.at.1.floor() as i32 - WIDE / 2);
        }
        self.sift = (self.sift + 1) % SLICES;
        let (left, top) = (self.corner.0 as f32, self.corner.1 as f32);
        for g in &w.grains[n * part / SLICES as usize..n * (part + 1) / SLICES as usize] {
            let lying = g.mind == Mind::Lie && g.t < SLICES as f32 / 60.;
            if g.mind != Mind::Creep && !lying { continue; }
            // Truncating what is known to be positive: `floor` is a library call on baseline x86.
            let (x, y) = (g.x - left, g.y - top);
            if !(x >= 0. && y >= 0. && x < WIDE as f32 && y < WIDE as f32) { continue; }
            let (x, y) = (x as i32, y as i32);
            let one = Heap { n: 1., x: g.x, y: g.y, pinned: g.pinned as u8 as f32 };
            if lying { self.fallen.add(one); } else { self.tiles[(y * WIDE + x) as usize].add(one); }
        }
    }
    /// What a whole round found: the falling, and the most to be heard first, together with the tiles about it, and then
    /// again without those.
    fn hear_grains(&mut self) {
        self.rain = self.fallen.mean();
        let at = self.at;
        let loud = |h: &Heap| if h.n < 1. { -1. } else { let k = 1. / h.n; h.n / (1. + (h.x * k - at.0).powi(2) + (h.y * k - at.1).powi(2)) };
        let mut score = [0f32; (WIDE * WIDE) as usize];
        for (s, h) in score.iter_mut().zip(&self.tiles) { *s = loud(h); }
        for i in 0..self.swarms.len() {
            let best = (0..score.len()).max_by(|a, b| score[*a].total_cmp(&score[*b])).unwrap_or(0) as i32;
            if score[best as usize] < 0. { self.swarms[i] = Heap::default(); continue; }
            let mut all = Heap::default();
            for y in (best / WIDE - 1).max(0)..=(best / WIDE + 1).min(WIDE - 1) { for x in (best % WIDE - 1).max(0)..=(best % WIDE + 1).min(WIDE - 1) {
                let k = (y * WIDE + x) as usize;
                all.add(self.tiles[k]);
                score[k] = -1.;
            } }
            self.swarms[i] = all.mean();
        }
    }
    /// The whole of a round at once, for timing it against a slice.
    pub fn sift_all(&mut self, w: &World) { for _ in 0..SLICES { self.sift(w); } }

    fn level(&self, f: &Floor, x: f32, y: f32, reach: f32, gain: f32, x1: f32) -> Level {
        let p = self.hear(f, x, y, reach);
        Level { gain: p.gain * gain, pan: p.pan, cut: p.cut, x: x1 }
    }
}

/// Adds another of the same kind: louder together, and pulled toward the louder.
fn join(a: &mut Level, b: Level) {
    let sum = a.gain + b.gain;
    if sum <= 1e-4 { return; }
    // Silence is as bright as can be, and must not lend that to the first that is heard.
    if a.gain <= 0. { *a = b; return; }
    // Squared, so the nearer of two keeps its direction.
    let w = b.gain * b.gain / (a.gain * a.gain + b.gain * b.gain);
    *a = Level { gain: a.gain.hypot(b.gain), pan: a.pan + (b.pan - a.pan) * w, cut: a.cut.max(b.cut * (b.gain / a.gain.max(1e-3)).min(1.)), x: if b.gain > a.gain { b.x } else { a.x } };
}

pub fn listen(w: &World, view: View, ears: &mut Ears, dt: f32) -> Scene {
    let (f, p) = (&w.floor, &w.player);
    let mut s = Scene::empty();
    let playing = w.phase == Phase::Play;
    ears.attend(w, view.yaw, dt);

    let mix = f.mix_at(f.idx(p.x, p.y));
    s.biome = mix.main() as u8;
    s.room = ears.around;
    s.taps = ears.faces.map(|e| ears.tap(&e));
    s.alarm = w.alarm;
    s.ether = (p.ether / ETHER_MAX).clamp(0., 1.);
    s.live = playing;
    if !playing {
        let piece = match w.phase { Phase::Won => Piece::Won, Phase::Lost => Piece::Lost, _ => Piece::Hush };
        s.cue = Cue { piece, tension: 0., chase: false, fight: false, rage: false };
        return s;
    }

    let held = &mut s.held;
    let mut put = |h: Hum, l: Level| join(&mut held[h as usize], l);
    // Out of doors it is the wind that is never quiet. Under a roof up there it is still to be heard, from outside.
    let (sky, out) = (&w.sky, w.floor.under_sky(p.x, p.y));
    let loud = if out { 0. } else { 0.42 * (1. - 0.7 * w.haven.level) };
    // As loud together as one of them alone.
    let (one, other) = mix.pair();
    for (h, b) in [(Hum::Air, one), (Hum::Air2, other)] { put(h, Level { gain: loud * mix.share(b).sqrt(), pan: 0., cut: 20000., x: b as u8 as f32 }); }
    if sky.on {
        let (all, cut) = if out { (1., 20000.) } else { (0.45, 800.) };
        ears.outside.attend(w, view.yaw, dt);
        let o = ears.outside;
        put(Hum::Wind, Level { gain: all * (0.14 + 0.5 * o.wind.min(1.2)) * (1. - 0.4 * sky.lying), pan: 0., cut, x: o.wind.min(1.) });
        for (h, l) in [Hum::Leaves, Hum::Leaves2].into_iter().zip(o.leaves).chain([(Hum::Small, o.crickets)]) { if l.gain > 1e-3 { put(h, Level { gain: all * l.gain, cut, ..l }); } }
        if sky.rain > 0.02 { put(Hum::Rain, Level { gain: all * (0.15 + 0.45 * sky.rain), pan: 0., cut, x: sky.rain }); }
    }
    for l in &w.lights {
        if (l.x - p.x).abs().max((l.y - p.y).abs()) > 12. { continue; }
        match l.kind {
            LightKind::Brazier => put(Hum::Fire, ears.level(f, l.x, l.y, 2.6, 0.5, 0.)),
            LightKind::Torch => put(Hum::Fire, ears.level(f, l.x, l.y + 0.6, 1.8, 0.28, 0.)),
            LightKind::Ward => put(Hum::Ward, ears.level(f, l.x, l.y, 3., 0.4, 0.)),
            _ => {}
        }
    }
    // Fire that has got loose, on the floor or on somebody, is one roar that grows with each flame.
    let near = |x: f32, y: f32| (x - p.x).abs().max((y - p.y).abs()) < 11.;
    let mut size = 0.;
    let burning = w.fires.iter().map(|a| (a.x as f32 + 0.5, a.y as f32 + 0.5, a.heat.clamp(0., 1.)))
        .chain(w.mobs.iter().filter(|m| !m.gone && m.burning()).map(|m| (m.x, m.y, 0.4 + 0.6 * (m.body.hot as f32 / 300.).min(1.))));
    for (x, y, heat) in burning.filter(|b| near(b.0, b.1)) { let l = ears.level(f, x, y, 3.2, 0.42 * heat, 0.); size += l.gain; put(Hum::Blaze, l); }
    if p.blade_lit_until > w.time { put(Hum::Fire, Level { gain: 0.2, pan: 0.15, cut: 20000., x: 0. }); }
    // Water is a place and not a thing: a handful of samples round about say where most of it is.
    let (tx, ty) = (p.x as i32, p.y as i32);
    for y in (ty - 6..=ty + 6).step_by(2) { for x in (tx - 6..=tx + 6).step_by(2) {
        if x >= 0 && y >= 0 && x < f.w && y < f.h && f.tiles[(y * f.w + x) as usize] == Tile::Water { put(Hum::Water, ears.level(f, x as f32 + 0.5, y as f32 + 0.5, 2.4, 0.12, 0.)); }
    } }
    // Every tile's width of a fall by itself, as loud as what comes down there is heavy and falls far: all together they are one.
    let weigh = |l: &gem_core::stream::Fall| l.weighs();
    let all: f32 = w.streams.falls.iter().map(weigh).sum();
    if all > 0.05 { for l in &w.streams.falls {
        let loud = (0.085 * weigh(l).powf(0.7)).min(0.4);
        let (x, y) = l.lands();
        // It throws its sound up as high as it falls: that is over every wall in the open.
        let to = ears.hear_at(f, x, y, l.drop(), 2.5 + 26. * loud);
        // The air keeps the hiss of it: from far off it is a rumble.
        let far = (x - p.x).hypot(y - p.y);
        put(Hum::Torrent, Level { gain: to.gain * loud, pan: to.pan, cut: to.cut.min(14000. / (1. + far * far / 90.)), x: (loud * 2.4).min(1.) });
    } }
    // And whatever is running out of a barrel, until it is empty.
    for q in w.props.iter().filter(|q| q.holds.is_some() && q.left > 0. && near(q.hole.0, q.hole.1)) { let l = ears.level(f, q.hole.0, q.hole.1, 2.6, 0.3, 0.); put(Hum::Water, Level { cut: if q.holds == Some(Stuff::Oil) { l.cut.min(700.) } else { l.cut }, ..l }); }
    for t in f.things.iter().filter(|t| t.kind == ThingKind::Bomb && t.on && !t.gone) { put(Hum::Fuse, ears.level(f, t.x, t.y, 5., 0.7, 1. - (t.t / BOMB_FUSE).clamp(0., 1.))); }

    // A pot on the boil, and what moves in a sac, are water too, heard through iron and through skin.
    for t in f.things.iter().filter(|t| !t.gone && near(t.x, t.y)) {
        match t.kind {
            ThingKind::Cauldron if t.on => { let l = ears.level(f, t.x, t.y, 2.8, 0.34, 0.); put(Hum::Water, Level { cut: l.cut.min(520.), ..l }); put(Hum::Fire, ears.level(f, t.x, t.y, 2., 0.3, 0.)); }
            ThingKind::Sac => { let l = ears.level(f, t.x, t.y, 2.4, 0.26, 0.); put(Hum::Water, Level { cut: l.cut.min(900.), ..l }); }
            ThingKind::Pipe if t.state == 1 => { let l = ears.level(f, t.x, t.y, 4., 0.5, 0.); put(Hum::Water, if gem_core::pipes::holds(t) == Stuff::Oil { Level { cut: l.cut.min(700.), ..l } } else { l }); }
            ThingKind::Sluice if t.t > 0. && w.stores.iter().any(|s| s.gate == t.id && s.left > 0. && s.from.is_some_and(|at| w.time >= at)) => put(Hum::Water, ears.level(f, t.x, t.y, 5., 0.7, 0.)),
            ThingKind::Forge if t.on => put(Hum::Blaze, ears.level(f, t.x, t.y, 3., 0.3, 0.)),
            _ => {}
        }
    }

    ears.sift(w);
    for (h, s) in [Hum::Crawl, Hum::Crawl2, Hum::Crawl3].into_iter().zip(ears.swarms) {
        if s.n >= 5. { put(h, ears.level(f, s.x, s.y, 4.5, 0.55 * (s.n / 150.).sqrt().min(1.) * (1. - 0.35 * s.pinned), s.pinned)); }
    }
    let r = ears.rain;
    if r.n >= 1. { let much = (r.n / 80.).min(1.); put(Hum::Settle, ears.level(f, r.x, r.y, 4., 0.2 + 0.4 * much, much)); }

    let (mut chased, mut fought, mut danger) = (false, false, 0f32);
    let mut bones = [(f32::MAX, OFF); 3];
    for m in w.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead) {
        let d = (m.x - p.x).hypot(m.y - p.y);
        let idle = matches!(m.mode, Mode::Away | Mode::Down | Mode::Sleep);
        match m.kind {
            MobKind::Warden if !idle => {
                let hunting = match m.mode { Mode::Chase | Mode::Windup | Mode::Attack => 1., Mode::Seek => 0.35, _ => 0. };
                put(Hum::Warden, ears.level(f, m.x, m.y, 4.2, 0.75, hunting));
                chased |= hunting == 1. && d < 15.;
                danger = danger.max((1. - d / 14.).max(0.) * (0.5 + 0.5 * hunting));
            }
            MobKind::Wisp => put(Hum::Wisp, ears.level(f, m.x, m.y, 3.2, 0.32, 0.)),
            MobKind::Sentry => { let x = (m.timer / SENTRY_PATIENCE).clamp(0., 1.); put(Hum::Sentry, ears.level(f, m.x, m.y, 2.6 + 3. * x, 0.32 + 0.4 * x, x)); }
            MobKind::Reaper if !idle => { put(Hum::Reaper, ears.level(f, m.x, m.y, 7., 0.85, 0.)); danger = danger.max(1. - d / 20.); }
            MobKind::Bats if m.v >= 1. => put(Hum::Bats, ears.level(f, m.x, m.y, 4., 0.5, 0.)),
            MobKind::Moth => put(Hum::Moth, ears.level(f, m.x, m.y, 1.3, 0.3, 0.)),
            MobKind::Bonehand if !matches!(m.mode, Mode::Sleep | Mode::Idle) => {
                fought |= d < 12.;
                danger = danger.max(0.5 - d / 20.);
                let mut one = (d, ears.level(f, m.x, m.y, 5.5, if m.mode == Mode::Stagger { 0.2 } else { 0.55 }, (m.mode == Mode::Chase) as u8 as f32));
                for b in &mut bones { if one.0 < b.0 { std::mem::swap(b, &mut one); } }
            }
            // Whatever is only a row has its footfalls; that it is after you is the music's business.
            k if gem_core::beings::made(k) => if !idle && m.mode != Mode::Idle { fought |= d < 12.; danger = danger.max(0.6 - d / 20.); },
            MobKind::Husk if !idle => {
                if m.mode != Mode::Idle { fought |= d < 12.; danger = danger.max(0.6 - d / 20.); }
                put(Hum::Husk, ears.level(f, m.x, m.y, 5., 0.6, (m.mode == Mode::Chase) as u8 as f32));
            }
            MobKind::Harrier if !idle => { fought |= d < 12.; danger = danger.max(0.5 - d / 20.); put(Hum::Wings, ears.level(f, m.x, m.y, 6., 0.65, 0.)); }
            MobKind::Cutpurse if !idle => put(Hum::Purse, ears.level(f, m.x, m.y, 5., if m.moving { 0.5 } else { 0. }, 0.)),
            MobKind::Rat | MobKind::Louse | MobKind::Stoat | MobKind::Olm | MobKind::Chiton => put(Hum::Claws, ears.level(f, m.x, m.y, 2.6, if m.moving { 0.3 } else { 0. }, 0.)),
            MobKind::Keeper => { fought |= d < 7. && m.mode != Mode::Kneel; put(Hum::Keeper, ears.level(f, m.x, m.y, 4.5, 0.6, 0.)); }
            _ => {}
        }
    }
    for (h, b) in [Hum::Bones, Hum::Bones2, Hum::Bones3].into_iter().zip(bones) { put(h, b.1); }
    if let Some(a) = &w.arena && w.time >= a.from - 0.6 {
        let (dx, dy) = (p.x - a.x, p.y - a.y);
        let every = std::f32::consts::TAU / a.arms.max(1) as f32;
        let gap = (dy.atan2(dx) - a.angle).rem_euclid(every);
        let near = 1. - (gap.min(every - gap) / (every * 0.5)).clamp(0., 1.);
        let l = ears.level(f, a.x, a.y, 5., 0.65, near);
        put(Hum::Arena, l);
        danger = danger.max(l.gain * 0.8);
    }
    if let Some(b) = &w.boss { put(Hum::Crown, ears.level(f, b.x, b.y, 9., 0.75, if b.warning { b.progress.max(0.02) } else { 0. })); danger = danger.max(0.6); }
    if p.lives == 1 { put(Hum::Heart, Level { gain: 0.42 + 0.2 * danger, pan: 0., cut: 20000., x: danger.clamp(0., 1.) }); }

    s.held[Hum::Blaze as usize].x = (size / 1.6).min(1.);
    // The music lets go of a chase a little after the Warden does, so a pillar between you is not a rest.
    ears.chase = if chased { 1.2 } else { (ears.chase - dt).max(0.) };
    ears.fight = if fought { 2.5 } else { (ears.fight - dt).max(0.) };
    let heat = heat_band(w.heat) as f32 / 4.;
    let landing = w.landing.on && p.room == w.landing.room as i32;
    let quiet = (w.haven.holds || landing && w.landing_waits()) && ears.chase <= 0. && ears.fight <= 0.;
    let rage = w.boss.as_ref().is_some_and(|b| b.hp * 2 <= b.max);
    s.cue = Cue { piece: if w.boss.is_some() { Piece::Boss } else if w.sky.on && w.is_above() { Piece::Above(if sky.front.0 > 0.25 { 3 } else if sky.night() { 2 } else if (7.5..16.5).contains(&sky.hour) { 0 } else { 1 }) } else if quiet { Piece::Haven(1 + (w.haven.level * 2.99) as u8 + (landing && w.haven.level >= 1.) as u8, w.depth.min(4) as u8) } else { Piece::Floor(w.depth.min(4) as u8) }, tension: if quiet { 0. } else { (w.alarm / ALARM_MAX * 0.85).max(heat).clamp(0., 1.) }, chase: ears.chase > 0., fight: ears.fight > 0., rage };
    // With the ears under water all that comes through the air is dull, and the water itself is near.
    let deep = w.under_water(p.x, p.y, p.z + gem_core::tuning::EYE_H);
    if deep > 0. { for (k, l) in s.held.iter_mut().enumerate() { l.cut = l.cut.min(if k == Hum::Torrent as usize { 420. } else { 260. }); l.pan *= 0.4; } }
    s
}

/// Size and stuff of a room by nothing but a number for each: for tests, and for sounds that are in no world.
pub fn room(biome: u8, area: f32) -> Room {
    let size = (area.max(4.).sqrt() / 14.).clamp(0.2, 1.4);
    let (long, damp, wet) = match biome { 0 => (0.55, 2600., 0.34), 2 => (0.8, 2000., 0.36), 3 => (3., 4600., 0.75), 4 => (1.3, 2400., 0.45), 5 => (1.7, 5200., 0.55), _ => (1.5, 4200., 0.55) };
    let t60 = long * (0.35 + 0.75 * size);
    Room { t60, damp, wet: wet * (0.75 + 0.25 * size), low: t60 }
}
