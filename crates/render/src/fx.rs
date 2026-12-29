//! What moves for a moment: particles, rings, flashes, shaking. Fixed pools, no allocation once warm.

mod ground;
mod fitting;


use bytemuck::{Pod, Zeroable};
use crate::camera::Camera;
use crate::ether::flung;
use gem_core::flakes::Flakes;
use gem_core::map::Floor;
use gem_core::{Ev, Event, Weapon, tuning::growth::{CAP_SWELLS, SPORES}};
use gem_matter::{Stuff as Stuffs, Zone, arms, breaks::Breaks, plan};
use std::f32::consts::{PI, TAU};

/// One shape for `fx.wgsl`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Mark { pub pos: [f32; 3], pub ext: [f32; 2], pub p: [f32; 4], pub color: [u8; 4], pub meta: [u8; 4] }
pub const LIT: u8 = 1;
/// Painted onto whatever ground is there, steps and all, instead of lying on one plane.
pub const DECAL: u8 = 2;

pub fn mark(kind: u8, pos: [f32; 3], ext: [f32; 2], p: [f32; 4], rgb: [u8; 3], gain: f32, alpha: f32, flags: u8) -> Mark {
    Mark { pos, ext, p, color: [rgb[0], rgb[1], rgb[2], 255], meta: [kind, flags, (gain * 16.).clamp(0., 255.) as u8, (alpha * 255.).clamp(0., 255.) as u8] }
}
/// A shape lying level at height `h`, `r` tiles about its centre.
pub fn ground(kind: u8, x: f32, y: f32, h: f32, r: f32, p: [f32; 4], rgb: [u8; 3], gain: f32, alpha: f32) -> Mark {
    mark(kind, [x, y, h], [r + 0.06, r + 0.06], p, rgb, gain, alpha, if r > 2. { DECAL } else { 0 })
}

#[derive(Clone, Copy, Default)]
struct Bit { x: f32, y: f32, h: f32, vx: f32, vy: f32, vh: f32, age: f32, life: f32, size: f32, grow: f32, fall: f32, drag: f32, gain: f32, alpha: f32, rgb: [u8; 3], glow: bool, smoke: bool, seed: f32, wander: f32, floor: f32 }
#[derive(Clone, Copy)]
struct Ring { x: f32, y: f32, h: f32, from: f32, to: f32, age: f32, life: f32, rgb: [u8; 3], gain: f32 }
#[derive(Clone, Copy)]
pub struct Flash { pub x: f32, pub y: f32, pub h: f32, pub r: f32, pub rgb: [f32; 3], pub age: f32, pub life: f32 }

const POOL: usize = 3000;

/// How much of a swing the view goes along with at most, and the weight in kilograms at which it goes along with half of that.
const FOLLOWS: (f32, f32) = (1.55, 2.);
/// By the weight of the weapon: a knife hardly moves the eyes and a maul takes them with it.
fn follows(kg: f32) -> f32 { FOLLOWS.0 * kg * kg / (kg * kg + FOLLOWS.1 * FOLLOWS.1) }

/// The blunt weight of a blow, in swords, from which it plants whoever deals it, and the weight that does so entirely.
const PLANTS: (f32, f32) = (2., 7.);
/// Then the view stands still for so many seconds, gives up this share of its kick, and shakes for so many times as long.
const STILL: f32 = 0.1;
const STAYS: f32 = 0.5;
const LINGERS: f32 = 2.;
/// Seconds after a swing in which what is struck was struck by that.
const SWUNG: f32 = 0.6;
/// How far a weapon plants whoever lands it, 0 for an edge or a point to 1.
fn plants(w: Weapon) -> f32 {
    if w.info().balls > 0 { return 0.; }
    let p = plan(w.arm());
    let Some(f) = arms::force(p, |i| (p.slots[i].zone == Zone::Held).then(|| p.slots[i].stuff), false) else { return 0. };
    if f.blunt > f.edge + f.point { ((f.heft() - PLANTS.0) / (PLANTS.1 - PLANTS.0)).clamp(0., 1.) } else { 0. }
}
/// A heavy blow that has landed and is not felt yet, and how slowly the shaking dies while it is.
#[derive(Clone, Copy)]
struct Planted { still: f32, shake: f32, slow: f32 }
const FREE: Planted = Planted { still: 0., shake: 0., slow: 1. };

pub struct Fx {
    bits: Vec<Bit>, rings: Vec<Ring>, fittings: Vec<fitting::Fitting>, pub flashes: Vec<Flash>, seed: u32, /// Height of the ground where the event being drawn happened.
    base: f32,
    pub trauma: f32, pub glare: f32, pub hurt: f32, /// A thing picked up: a breath of gold.
    pub gain: f32, /// Until the next breath that shows.
    breathes: f32, /// What the player swung last, and for how many seconds that still counts.
    swung: Option<(Weapon, f32)>, planted: Planted,
}
impl Default for Fx {
    fn default() -> Self { Fx { bits: Vec::with_capacity(POOL), rings: Vec::with_capacity(64), fittings: Vec::with_capacity(4), flashes: Vec::with_capacity(16), seed: 0x9e3779b9, base: 0., gain: 0., trauma: 0., glare: 0., hurt: 0., breathes: 0., swung: None, planted: FREE } }
}

/// What a burst is made of.
#[derive(Clone, Copy)]
struct Stuff { rgb: [u8; 3], glow: bool, gain: f32, size: f32, life: f32, fall: f32, drag: f32 }
/// `size` is in art pixels.
const EMBER: Stuff = Stuff { rgb: [255, 132, 40], glow: true, gain: 3., size: 1., life: 1.3, fall: -0.7, drag: 0.8 };
const PARRY_SPARK: Stuff = Stuff { rgb: [255, 215, 136], glow: true, gain: 1.8, size: 0.85, life: 0.17, fall: 6., drag: 2. };
const MAGIC: Stuff = Stuff { rgb: [170, 150, 255], glow: true, gain: 2.5, size: 1., life: 1.2, fall: -1., drag: 1.6 };
const HEAL: Stuff = Stuff { rgb: [130, 255, 170], glow: true, gain: 2., size: 1., life: 1.2, fall: -1.2, drag: 1.6 };

impl Fx {
    pub fn unit(&mut self) -> f32 {
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.
    }
    fn span(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
    /// What the eyes themselves still feel stays with them when they go from one place to another; the sparks stay where they are.
    pub fn feels_as(&mut self, o: &mut Fx) {
        for (a, b) in [(&mut self.trauma, &mut o.trauma), (&mut self.glare, &mut o.glare), (&mut self.hurt, &mut o.hurt), (&mut self.gain, &mut o.gain), (&mut self.breathes, &mut o.breathes)] { std::mem::swap(a, b); }
        std::mem::swap(&mut self.swung, &mut o.swung);
        std::mem::swap(&mut self.planted, &mut o.planted);
    }
    pub fn clear(&mut self) { self.bits.clear(); self.rings.clear(); self.flashes.clear(); self.fittings.clear(); }

    fn put(&mut self, mut b: Bit) { if self.bits.len() < POOL { b.h += self.base; b.floor += self.base; self.bits.push(b); } }
    /// `n` bits thrown out from a point: `out` sideways speed, `up` upward speed.
    fn burst(&mut self, s: Stuff, n: usize, x: f32, y: f32, h: f32, out: f32, up: f32) { self.spray(s, n, x, y, h, 0., PI, out, up); }
    fn spray(&mut self, s: Stuff, n: usize, x: f32, y: f32, h: f32, dir: f32, arc: f32, out: f32, up: f32) {
        for _ in 0..n {
            let a = dir + self.span(-arc, arc);
            let v = out * self.span(0.25, 1.);
            let b = Bit {
                x, y, h, vx: a.cos() * v, vy: a.sin() * v, vh: up * self.span(0.3, 1.), age: 0., life: s.life * self.span(0.6, 1.3), size: s.size, grow: 0.,
                fall: s.fall, drag: s.drag, gain: s.gain * self.span(0.7, 1.2), alpha: 1., rgb: s.rgb, glow: s.glow, smoke: false, seed: 0., wander: 0., floor: 0.,
            };
            self.put(b);
        }
    }
    fn puff(&mut self, x: f32, y: f32, h: f32, size: f32, grow: f32, life: f32, alpha: f32, rgb: [u8; 3], rise: f32) {
        let (vx, vy, seed) = (self.span(-0.4, 0.4), self.span(-0.4, 0.4), self.unit());
        self.put(Bit { x, y, h, vx, vy, vh: rise, age: 0., life, size, grow, fall: 0., drag: 1.2, gain: 1., alpha, rgb, glow: false, smoke: true, seed, wander: 0., floor: 0. });
    }
    /// Whoever is cold can see it, every couple of seconds.
    pub fn breath(&mut self, w: &gem_core::World, eye: [f32; 3], fwd: [f32; 3], dt: f32) {
        let cold = w.player.wounds.of(gem_core::wounds::Ail::Chill);
        if !w.player.wounds.shows(gem_core::wounds::Ail::Chill) { self.breathes = 0.6; return; }
        self.breathes -= dt;
        if self.breathes > 0. { return; }
        self.breathes = 2.6;
        for k in 0..3 { let d = 0.6 + 0.12 * k as f32; self.puff(eye[0] + fwd[0] * d, eye[1] + fwd[1] * d, eye[2] - 0.17 - self.base, 1.5, 3.5, 1.6, 0.2 + 0.25 * cold, [196, 214, 226], 0.12); }
    }
    fn ring(&mut self, x: f32, y: f32, from: f32, to: f32, life: f32, rgb: [u8; 3], gain: f32) { if self.rings.len() < 64 { self.rings.push(Ring { x, y, h: self.base + 0.03, from, to, age: 0., life, rgb, gain }); } }
    fn flash(&mut self, x: f32, y: f32, h: f32, r: f32, rgb: [f32; 3], life: f32) { if self.flashes.len() < 16 { self.flashes.push(Flash { x, y, h: h + self.base, r, rgb, age: 0., life }); } }
    fn shake(&mut self, t: f32) { self.trauma = (self.trauma + t).min(1.); }
    /// The shake of a blow of the player's own. An edge goes through and is felt at once; what is heavy and blunt stops first.
    fn lands(&mut self, t: f32, plant: f32) {
        if plant <= 0. { return self.shake(t); }
        let p = &mut self.planted;
        *p = Planted { still: p.still.max(STILL * plant), shake: (p.shake + t).min(1.), slow: p.slow.max(1. + (LINGERS - 1.) * plant) };
    }

    /// `cam` as it stood last frame: what the player does to themselves happens in front of their eyes.
    pub fn event(&mut self, e: &Event, f: &Floor, seat: Option<usize>, cam: &mut Camera) {
        let (mut x, mut y, n) = (e.x, e.y, e.n);
        self.base = f.ground_at(x, y);
        let owner = e.shooter().or_else(|| e.parry().map(|(who, ..)| who))
            .or_else(|| e.weapon_draw().map(|d| d.seat)).or_else(|| e.shield_block().map(|(who, _)| who))
            .or_else(|| e.floor_pickup().map(|p| p.seat)).or_else(|| e.swinging_seat()).or_else(|| e.impact_seat());
        let own = owner.map_or_else(|| !matches!(e.kind, Ev::Swing | Ev::Hit | Ev::Kick | Ev::Kill)
            && (x - cam.eye[0]).hypot(y - cam.eye[1]) < 0.6, |who| Some(who) == seat);
        if own && !matches!(e.kind, Ev::Parried | Ev::Hit | Ev::Kick | Ev::Kill) { (x, y) = (x + cam.fwd[0] * 0.9, y + cam.fwd[1] * 0.9); }
        self.happen(e, x, y, n, own, cam);
        self.base = 0.;
    }

    pub(crate) fn parry_sparks(&mut self, at: gem_matter::V, ground: f32, calm: bool) {
        let base = std::mem::replace(&mut self.base, ground);
        self.burst(PARRY_SPARK, if calm { 3 } else { 8 }, at.0, at.1, at.2 - ground, 2.2, 1.25);
        self.base = base;
    }

    fn happen(&mut self, e: &Event, x: f32, y: f32, n: f32, own: bool, cam: &mut Camera) {
        let tau = |k: usize, of: usize| k as f32 / of as f32 * TAU;
        match e.kind {
            Ev::Outfit => {
                self.fittings.retain(|f| f.seat != e.cells as usize);
                self.fittings.push(fitting::Fitting { seat: e.cells as usize, kit: e.n as u8, x: e.x, y: e.y, age: 0. });
            }
            Ev::Crossed => {
                let to = if cam.calm { 0.31 } else { 0.62 };
                self.ring(e.x, e.y, 0.31, to, 0.7, [238, 188, 108], 0.7);
            }
            Ev::Swing if own => {
                // Let the view follow the weight of the weapon only for the player moving it.
                let weapon = Weapon::from_index(n as usize).unwrap_or(Weapon::Found);
                self.swung = Some((weapon, SWUNG));
                let k = follows(weapon.carry_kg());
                let k = if cam.calm { k.min(0.5) } else if e.charged_swing() { 1.3 * k } else { k };
                cam.recoil(-0.5 * k); cam.knock -= 0.12 * k;
            }
            Ev::Shoot if own => {
                let k = match Weapon::from_index(n as usize) {
                    Some(Weapon::Blunderbuss | Weapon::Ram) => 1.7,
                    Some(Weapon::Surveyor) => 1.3,
                    Some(Weapon::Caster) => 0.7,
                    _ => 1.,
                };
                cam.recoil(2.1 * k); cam.knock += 0.35 * k; self.shake(0.3 * k); self.glare = self.glare.max(0.12 * k);
            }
            Ev::DryFire => cam.recoil(0.25),
            Ev::Draw if own && e.weapon_stow().is_none() && e.weapon_draw().is_none_or(|d| d.from != gem_core::wield::DrawFrom::OtherHand) => cam.knock += 0.05,
            // The boot stops at contact. Only the return that gets through the braced leg throws the view back.
            Ev::Kick if own && !cam.calm => {
                if let Some(m) = gem_core::blow::Met::of(e.cells) {
                    let back = n.clamp(0., 1.);
                    cam.recoil(0.24 + 0.5 * m.force + 0.75 * back);
                    self.shake(0.06 + 0.12 * m.force + 0.12 * back);
                } else { cam.recoil(0.16); }
            }
            Ev::Hit if own && e.cells & gem_core::blow::Met::HEARD_AS_KICK == 0 => {
                let met = gem_core::blow::Met::of(e.cells);
                let force = met.map_or(0.5, |m| m.force);
                let calm = if cam.calm { 0.4 } else { 1. };
                // A fist gives when it lands, whatever was swung before it.
                let firm = met.is_some_and(|m| m.by.breaks() != Breaks::Gives);
                let plant = self.swung.filter(|_| firm).map_or(0., |(w, _)| plants(w));
                if e.shielded_impact() {
                    self.shake(calm * (0.03 + 0.09 * force));
                    cam.recoil(calm * (0.08 + 0.17 * force));
                } else {
                    self.lands(calm * (0.06 + 0.26 * force), plant);
                    cam.recoil(calm * (0.12 + 0.5 * force) * (1. - STAYS * plant));
                }
            }
            Ev::BarHit => { self.shake(0.22); cam.recoil(0.35); }
            Ev::Kill if own && !cam.calm => { self.shake(0.08); }
            Ev::Hurt => { self.hurt = 1.; self.shake(0.55); cam.recoil(-1.2); cam.knock += if self.unit() < 0.5 { 1. } else { -1. }; }
            Ev::Die => { self.hurt = 1.; self.shake(0.8); }
            // Nothing was struck. It passes close before the eyes, and its own light with it.
            Ev::Gem => { self.gain = 1.; self.flash(x, y, 0.6, 2.2, [0.25, 1., 1.15], 0.3); }
            Ev::Vein | Ev::PuzzleWon => { self.gain = 1.; self.ring(x, y, 0.1, 1.3, 0.4, [110, 230, 255], 1.2); self.flash(x, y, 0.6, 3.4, [0.3, 1.3, 1.5], 0.35); if e.kind == Ev::Vein { self.shake(0.15); } }
            Ev::Buy | Ev::Unlock => { self.gain = 1.; }
            Ev::WeaponGet if own || e.floor_pickup().is_none() => { self.gain = 1.; }
            Ev::RelicGet | Ev::Read | Ev::DeedDone => { for k in 0..20 { let a = tau(k, 20); self.spray(MAGIC, 1, x + a.cos() * 0.6, y + a.sin() * 0.6, 0.1, a + 1.6, 0.1, 1.4, 1.8); } self.ring(x, y, 0.2, 1.6, 0.6, [170, 140, 255], 1.); self.flash(x, y, 0.8, 3.6, [0.7, 0.6, 1.5], 0.5); }
            Ev::Drink => self.burst(MAGIC, 12, x, y, 1.2, 0.9, 1.2),
            Ev::Heal => { self.burst(HEAL, 26, x, y, 0.2, 1.2, 1.6); self.ring(x, y, 0.2, 1.2, 0.6, [120, 255, 170], 0.9); self.flash(x, y, 0.8, 3.2, [0.4, 1.4, 0.7], 0.5); }
            Ev::DoorShut | Ev::Bar | Ev::Unbar => self.shake(0.07),
            Ev::GrateDrop | Ev::GrateBreak | Ev::DoorFall => self.shake(0.35),
            Ev::SpikesUp => self.shake(0.1),
            Ev::FlagFall => self.shake(0.2),
            Ev::Boom => {
                self.ring(x, y, 0.4, n, 0.28, [255, 190, 110], 3.);
                self.glare = 1.; self.shake(1.);
            }
            Ev::Smash => self.shake(0.14),
            // What flies off alight lights the place, as much of it as there is.
            Ev::Off => if let Some((r, c, life)) = Flakes::of(e.cells).and_then(|f| flung::light(&f)) { self.flash(e.x, e.y, e.h, r, c, life); }
            Ev::Parried => {
                if !own && e.parry_sparks() { self.burst(PARRY_SPARK, if cam.calm { 3 } else { 8 }, x, y, e.h, 2.2, 1.25); }
                if own && !cam.calm { self.shake(0.17); cam.recoil(-0.35); cam.knock += n * 0.14; }
            }
            Ev::Clang => if n > 0.35 { self.shake(0.1 * n.min(1.)); }
            Ev::Disarm => { self.shake(0.2); }
            Ev::Plated => { self.shake(0.35); cam.recoil(-0.8); }
            // What comes off a shield or a blade comes off by itself. The player's own is felt.
            Ev::Blocked if own && e.shield_block().is_some() => {
                self.shake(0.25);
                cam.recoil(-0.6);
            }
            Ev::Splits => if e.mob.is_none() { self.shake(0.3); },
            Ev::Snaps => if e.mob.is_none() { self.shake(0.3); }
            Ev::Crack => self.shake(0.12),
            Ev::Pour if n as usize != Stuffs::Slag as usize && n as usize != Stuffs::Water as usize => if e.cells > 4 { self.ring(x, y, 0.1, 1., 0.5, [120, 150, 160], 0.3); }
            Ev::IceBreaks => self.shake(0.06),
            Ev::Arc => { self.flash(x, y, 0.4, (3. + n * 0.03).min(8.), [0.5, 3., 2.5], 0.3); self.shake(0.12); }
            Ev::PillarGives => self.shake(0.35),
            Ev::Flood => self.shake(0.5),
            Ev::WallOpen | Ev::WallFall | Ev::RoofFall => self.shake(0.7),
            Ev::SnareSprung => self.shake(0.25),
            Ev::WardSet => { for k in 0..24 { let a = tau(k, 24); self.spray(MAGIC, 1, x + a.cos() * 1.2, y + a.sin() * 1.2, 0.05, a, 0.1, 0.4, 1.6); } self.ring(x, y, 0.2, 5., 0.8, [120, 170, 255], 1.4); self.flash(x, y, 0.5, 6., [0.6, 0.9, 1.8], 0.7); }
            Ev::PlateGood => { self.ring(x, y, 0.3, 0.9, 0.4, [110, 230, 255], 1.); }
            Ev::PlateBad => { self.ring(x, y, 0.3, 1.4, 0.5, [255, 60, 40], 1.6); self.shake(0.25); }
            Ev::ArenaStart | Ev::BossBeat => { self.ring(x, y, 0.5, 5., 0.6, [255, 110, 50], 1.2); self.shake(0.4); }
            Ev::BossStrike => { self.ring(x, y, 0.5, 8., 0.4, [255, 150, 70], 2.4); self.flash(x, y, 1.5, 9., [2.6, 1., 0.35], 0.35); self.shake(0.7); }
            Ev::BossDead => { self.flash(x, y, 2., 12., [5., 2.4, 1.], 1.2); self.glare = 0.7; self.shake(1.); }
            Ev::CrownLoses => { self.flash(x, y, 2., 8., [2.6, 1.2, 0.4], 0.4); self.shake(0.6); }
            Ev::CrownReels => self.shake(if n > 0.5 { 0.9 } else { 0.4 }),
            Ev::WardenStep => { self.shake(if n > 0.5 { 0.10 } else { 0.05 }); }
            Ev::WardenSpots => { self.ring(x, y, 0.3, 2.6, 0.5, [255, 70, 30], 1.6); self.shake(0.3); }
            Ev::Toll if n > 0.5 => self.shake(0.2),
            Ev::WardenSwing | Ev::KeeperSwing | Ev::BoneSwing => self.shake(0.2),
            Ev::WardenStagger | Ev::KeeperKneels => self.shake(0.35),
            Ev::WardenRout => { self.flash(x, y, 1.6, 6., [2.6, 0.9, 0.3], 0.5); self.shake(0.5); }
            Ev::Grind if e.n != gem_core::beings::TREADS => { self.shake(0.45); }
            Ev::Grind => self.shake(0.08),
            Ev::GroundCracks => self.shake(0.05 + 0.15 * n),
            Ev::GroundGives => self.shake(0.4),
            Ev::PieceDown => { let (much, d) = (gem_core::flakes::weighs_down(e), (e.x - cam.eye[0]).hypot(e.y - cam.eye[1])); if much > 1. && d < 8. { self.shake((0.2 * much).min(0.7) * (1. - d / 8.)); } }
            Ev::Lands => self.shake(0.8),
            Ev::TrapBreaks | Ev::TrapJams | Ev::BarsGive => self.shake(0.12),
            // A plate goes to pieces: white, wide, and over the whole of it.
            Ev::Shiver if e.n == gem_core::beings::OWN => { self.ring(x, y, 0.2, 1.8, 0.35, [190, 250, 255], 1.6); self.flash(x, y, 1.1, 3.4, [1.6, 3.4, 3.6], 0.2); }
            Ev::Shiver if e.n == gem_core::tuning::changes::prism::GROWN => { self.ring(x, y, 1.2, 0.2, 0.5, [120, 240, 255], 1.2); self.flash(x, y, 1., 3., [0.5, 2., 2.2], 0.5); }
            Ev::Shiver if e.n == gem_core::tuning::changes::prism::RINGS => self.ring(x, y, 0.2, 1.1, 0.3, [190, 250, 255], 1.),
            // The floor heaves where a root is about to come up, as far round as it will strike and for as long as there is. The ring lies
            // where it says, though that be underfoot. What is torn up is grains, and in the world.
            Ev::Rustle if e.h == 0. => {
                use gem_core::tuning::changes::briar::{ROOT_REACH, ROOT_TELL};
                if n == gem_core::beings::OWN {
                    self.ring(e.x, e.y, 0.1, ROOT_REACH, ROOT_TELL, [255, 196, 84], 2.);
                    self.ring(e.x, e.y, ROOT_REACH * 0.9, ROOT_REACH, ROOT_TELL, [255, 170, 70], 1.6);
                    if own { self.shake(0.35); }
                } else { self.shake(if own { 0.3 } else { 0.1 }); }
            }
            Ev::Seethe if e.n == gem_core::beings::OWN => self.shake(0.12),
            Ev::Swell if e.n == 0. => self.ring(x, y, 0.2, SPORES, CAP_SWELLS, [240, 130, 90], 0.7),
            Ev::Burst => self.shake(0.08),
            Ev::HarrierDive => self.ring(x, y, 1.1, 0.3, 0.5, [255, 90, 60], 1.2),
            Ev::SentrySees => self.ring(x, y, 0.3, 1.4, 0.35, [255, 190, 80], 1.4),
            Ev::SentryAlarm => { self.ring(x, y, 0.3, 7.5, 0.7, [255, 90, 40], 2.); self.flash(x, y, 1.7, 7., [2.4, 0.8, 0.25], 0.5); }
            Ev::WispCalls | Ev::Echo => self.ring(x, y, 0.2, 2.4, 0.8, [110, 220, 230], 0.8),
            Ev::ReaperComes | Ev::ReaperStrikes => { self.burst(MAGIC, 40, x, y, 0.8, 3., 2.); self.shake(0.4); }
            // The pixels themselves are ether.rs's; here is only the light they give off.
            Ev::Shed => { self.flash(x, y, e.h, 2., [0.3, 0.9, 0.8], 0.14); }
            Ev::Knit => { self.flash(x, y, e.h, 2.2, [0.25, 0.8, 0.7], 0.3); }
            Ev::HuskRise => { self.ring(x, y, 1.6, 0.2, 0.6, [120, 240, 220], 1.2); self.flash(x, y, 0.8, 4.5, [0.5, 1.6, 1.4], 0.6); self.shake(0.2); }
            // The air goes off: a light over all of it, and what was in its way is thrown out.
            Ev::Flash => { let r = n.max(1.).sqrt(); self.ring(x, y, 0.4, 1. + r * 0.7, 0.5, [255, 190, 90], 1.6); self.shake((0.1 + n * 0.012).min(0.6)); }
            // It comes up through what lies there and bursts, higher the thicker that is.
            Ev::Bubble => { self.ring(x, y, 0.04, 0.3, 0.5, [206, 214, 120], 0.5); }
            _ => {}
        }
    }

    /// Fire breathes; so do the things carrying it.
    pub fn embers(&mut self, x: f32, y: f32, h: f32, rate: f32, dt: f32) {
        if self.unit() < rate * dt { let (a, b) = (self.span(-0.12, 0.12), self.span(-0.08, 0.08)); let mut s = EMBER; s.life = 1.6; self.spray(s, 1, x + a, y + b, h, 0., PI, 0.25, 1.1); if let Some(b) = self.bits.last_mut() { b.wander = 1.4; } }
        if self.unit() < rate * dt * 0.25 { self.puff(x, y, h + 0.3, 1.5, 3., 1.6, 0.16, [70, 62, 60], 0.8); }
    }
    /// Something is about to burn: a thread of smoke.
    pub fn smoulders(&mut self, x: f32, y: f32, h: f32, k: f32, dt: f32) { if self.unit() < (9. + 14. * k) * dt { self.puff(x, y, h, 0.4, 1.2, 1.8, 0.14 + 0.16 * k, [92, 88, 90], 0.8); } }

    pub fn step(&mut self, dt: f32, f: &Floor, time: f32) {
        self.fittings.retain_mut(|f| { f.age += dt; f.age < fitting::SHOW_FOR });
        self.swung = self.swung.map(|(w, left)| (w, left - dt)).filter(|s| s.1 > 0.);
        self.trauma = (self.trauma - dt * 1.7 / self.planted.slow).max(0.);
        if self.planted.shake > 0. {
            self.planted.still -= dt;
            if self.planted.still <= 0. { let t = std::mem::take(&mut self.planted.shake); self.shake(t); }
        } else if self.trauma == 0. { self.planted = FREE; }
        self.glare = (self.glare - dt * 5.).max(0.);
        self.hurt = (self.hurt - dt * 1.6).max(0.);
        self.gain = (self.gain - dt * 3.).max(0.);
        let mut i = 0;
        while i < self.bits.len() {
            let b = &mut self.bits[i];
            b.age += dt;
            if b.age >= b.life { self.bits.swap_remove(i); continue; }
            let k = 1. - (b.drag * dt).min(1.);
            (b.vx, b.vy) = (b.vx * k, b.vy * k);
            b.vh -= b.fall * dt;
            if b.wander > 0. {
                let a = (b.x * 2.1 + time * 0.7 + b.seed * 9.).sin() + (b.y * 1.7 - time * 0.5).cos();
                b.vx += a * b.wander * dt * 0.5; b.vy += (a * 2.3 + b.seed * 6.).cos() * b.wander * dt * 0.4;
            }
            b.x += b.vx * dt; b.y += b.vy * dt; b.h += b.vh * dt;
            if b.fall > 2. {
                if b.h < b.floor + 0.02 { b.h = b.floor + 0.02; b.vh *= -0.35; b.vx *= 0.55; b.vy *= 0.55; }
                if !f.tile(b.x, b.y).open() { b.x -= b.vx * dt; b.y -= b.vy * dt; b.vx *= -0.3; b.vy *= -0.3; }
            }
            i += 1;
        }
        for r in &mut self.rings { r.age += dt; }
        self.rings.retain(|r| r.age < r.life);
        for l in &mut self.flashes { l.age += dt; }
        self.flashes.retain(|l| l.age < l.life);
    }

    pub fn draw(&self, out: &mut Vec<Mark>, cam: &Camera) {
        const PX: f32 = 1. / 32.;
        for r in &self.rings {
            let u = r.age / r.life;
            let radius = r.from + (r.to - r.from) * (1. - (1. - u) * (1. - u));
            out.push(ground(9, r.x, r.y, r.h, radius + 0.1, [radius, 0.03 + 0.05 * (1. - u), 1., 0.], r.rgb, r.gain, 1. - u));
        }
        for b in &self.bits {
            let far = cam.local([b.x, b.y, b.h])[2];
            // Nothing right in the eye, and nothing behind it.
            if !(if b.wander > 0. { 1.1 } else { 0.35 }..26.).contains(&far) { continue; }
            let u = b.age / b.life;
            if b.smoke {
                let r = (b.size + b.grow * u) * PX;
                out.push(crate::billows::wisp([b.x, b.y, b.h], r, b.alpha * (1. - u) * (u * 12.).min(1.), far, b.seed, b.rgb));
                continue;
            }
            let fade = if b.wander > 0. { (u * 4.).min((1. - u) * 3.).min(1.) } else { ((1. - u) * 2.).min(1.) };
            let px = b.size * 0.5 * PX;
            out.push(mark(0, [b.x, b.y, b.h], [px, px], [if b.glow { 1. } else { 0. }, 0., 0., 0.], b.rgb, b.gain, b.alpha * fade, if b.glow { 0 } else { LIT }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_player_who_lands_a_blow_feels_the_impact() {
        let w = gem_core::World::lab(5);
        let met = gem_core::blow::Met { on: Stuffs::Flesh, by: Stuffs::Iron, force: 0.75 }.pack();
        for kind in [Ev::Hit, Ev::Kick, Ev::Kill] {
            let event = Event { kind, cells: (3 << 32) | met, ..Default::default() };
            for seat in [None, Some(0), Some(2)] {
                let mut fx = Fx::default();
                fx.event(&event, &w.floor, seat, &mut Camera::default());
                assert_eq!(fx.trauma > 0., seat == Some(2), "{kind:?} for {seat:?}");
            }
        }
    }

    #[test]
    fn a_shield_catch_feels_different_from_a_body_hit_and_calm_limits_both() {
        let w = gem_core::World::lab(5);
        let met = gem_core::blow::Met { on: Stuffs::Flesh, by: Stuffs::Iron, force: 0.8 }.pack();
        let reacts = |shielded, calm| {
            let mut cam = Camera::default();
            cam.calm = calm;
            let mut fx = Fx::default();
            let flags = if shielded { 1 << 25 } else { 0 };
            let event = Event { kind: Ev::Hit, cells: (1 << 32) | met | flags, ..Default::default() };
            fx.event(&event, &w.floor, Some(0), &mut cam);
            fx.trauma
        };
        let shield = reacts(true, false);
        assert!(shield > 0. && shield < reacts(false, false));
        assert!(reacts(true, true) < shield && reacts(false, true) < reacts(false, false));
    }

    #[test]
    fn only_a_local_parry_waits_for_the_drawn_blade_before_sparking() {
        let w = gem_core::World::lab(5);
        let event = Event { kind: Ev::Parried, cells: (2 << 9) | gem_core::Weapon::Sword as u64, ..Default::default() };
        let mut own = Fx::default();
        own.event(&event, &w.floor, Some(2), &mut Camera::default());
        assert!(own.bits.is_empty());
        own.parry_sparks(gem_matter::V(2., 3., 1.6), 0.6, false);
        assert_eq!(own.bits.len(), 8);
        assert!(own.bits.iter().all(|b| b.x == 2. && b.y == 3. && b.h == 1.6 && b.floor == 0.6));

        let mut observer = Fx::default();
        observer.event(&event, &w.floor, Some(0), &mut Camera::default());
        assert_eq!(observer.bits.len(), 8);
        assert!(observer.bits.iter().all(|b| b.x == event.x && b.y == event.y));
    }

    #[test]
    fn only_the_shield_receiver_gets_camera_shake() {
        let w = gem_core::World::lab(5);
        let event = Event { kind: Ev::Blocked, cells: 2 << 2 | 1, ..Default::default() };
        for seat in [None, Some(0), Some(2)] {
            let mut fx = Fx::default();
            fx.event(&event, &w.floor, seat, &mut Camera::default());
            assert_eq!(fx.trauma > 0., seat == Some(2));
        }
    }

    #[test]
    fn only_the_swinger_feels_their_own_weapon_move() {
        let w = gem_core::World::lab(5);
        let (x, y) = (w.player.x, w.player.y);
        let event = Event { kind: Ev::Swing, x, y, n: Weapon::Maul as usize as f32, cells: 3 << 2, ..Event::default() };
        for seat in [None, Some(0), Some(2)] {
            let mut cam = Camera::default();
            cam.eye = [x, y, 1.5];
            let mut fx = Fx::default();
            fx.event(&event, &w.floor, seat, &mut cam);
            assert_eq!(cam.knock < 0., seat == Some(2), "seat {seat:?} felt someone else's swing");
        }
    }

    #[test]
    fn heavy_swings_have_more_weight_and_calm_view_limits_it() {
        let w = gem_core::World::lab(5);
        let turn = |weapon: Weapon, charged, calm| {
            let mut cam = Camera::default();
            cam.calm = calm;
            let event = Event { kind: Ev::Swing, n: weapon as usize as f32, cells: (1 << 2) | u64::from(charged), ..Event::default() };
            Fx::default().event(&event, &w.floor, Some(0), &mut cam);
            -cam.knock
        };
        let light = turn(Weapon::Knife, false, false);
        let heavy = turn(Weapon::Maul, false, false);
        assert!(light > 0. && heavy > light);
        assert!(turn(Weapon::Maul, true, false) > heavy);
        assert!(turn(Weapon::Maul, true, true) < heavy);
    }

    #[test]
    fn a_heavier_weapon_moves_the_view_more_and_calm_limits_it() {
        let w = gem_core::World::lab(5);
        let turn = |weapon: Weapon, calm| {
            let mut cam = Camera::default();
            cam.calm = calm;
            let event = Event { kind: Ev::Swing, n: weapon as usize as f32, cells: 1 << 2, ..Event::default() };
            Fx::default().event(&event, &w.floor, Some(0), &mut cam);
            -cam.knock / 0.12
        };
        let all = [Weapon::Knife, Weapon::Sword, Weapon::Axe, Weapon::Pick, Weapon::Greatsword, Weapon::Maul];
        for two in all.windows(2) {
            assert!(turn(two[0], false) < turn(two[1], false), "{:?} moves the view by {}, {:?} by {}", two[0], turn(two[0], false), two[1], turn(two[1], false));
        }
        for (weapon, was) in [(Weapon::Knife, 0.3), (Weapon::Sword, 0.5), (Weapon::Axe, 1.)] {
            assert!((turn(weapon, false) - was).abs() < 0.15, "{weapon:?} {}", turn(weapon, false));
        }
        for weapon in all { assert!(turn(weapon, true) <= 0.5 + 1e-4 && turn(weapon, true) <= turn(weapon, false), "{weapon:?} in a calm view"); }
    }

    #[test]
    fn a_maul_stops_the_view_before_it_shakes_and_a_sword_goes_through() {
        let w = gem_core::World::lab(5);
        let met = gem_core::blow::Met { on: Stuffs::Flesh, by: Stuffs::Iron, force: 0.8 }.pack();
        // The shake at once, at its most, and how many frames there is any.
        let lands = |weapon: Weapon, calm| {
            let (mut fx, mut cam) = (Fx::default(), Camera::default());
            cam.calm = calm;
            fx.event(&Event { kind: Ev::Swing, n: weapon as usize as f32, cells: 1 << 2, ..Event::default() }, &w.floor, Some(0), &mut cam);
            fx.event(&Event { kind: Ev::Hit, cells: (1 << 32) | met, ..Event::default() }, &w.floor, Some(0), &mut cam);
            let (at_once, mut most, mut frames) = (fx.trauma, fx.trauma, 0);
            for _ in 0..120 { fx.step(1. / 60., &w.floor, 0.); most = most.max(fx.trauma); frames += (fx.trauma > 0.) as i32; }
            (at_once, most, frames)
        };
        let (maul, sword) = (lands(Weapon::Maul, false), lands(Weapon::Sword, false));
        assert!(maul.0 == 0. && maul.1 > 0., "the view stands still first: {maul:?}");
        assert!(sword.0 > 0. && sword.0 == sword.1, "an edge is felt at once: {sword:?}");
        assert!(maul.2 > sword.2, "a maul is felt for longer: {maul:?} {sword:?}");
        assert!(lands(Weapon::Maul, true).1 < maul.1 && lands(Weapon::Sword, true).1 < sword.1);
    }

    #[test]
    fn only_the_shooter_feels_their_own_recoil() {
        let w = gem_core::World::lab(5);
        let (x, y) = (w.player.x, w.player.y);
        let event = Event { kind: Ev::Shoot, x, y, n: Weapon::Pistol as usize as f32, cells: 3, ..Event::default() };
        for seat in [0, 1] {
            let mut cam = Camera::default();
            cam.eye = [x, y, 1.5];
            let mut fx = Fx::default();
            fx.event(&event, &w.floor, Some(seat), &mut cam);
            assert_eq!(cam.knock > 0., seat == 1);
            assert_eq!(fx.trauma > 0., seat == 1);
            assert_eq!(fx.glare > 0., seat == 1);
        }
    }
}
