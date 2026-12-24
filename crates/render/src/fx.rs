//! What moves for a moment: particles, rings, flashes, shaking. Fixed pools, no allocation once warm.

mod ground;

mod open;

use bytemuck::{Pod, Zeroable};
use crate::camera::{Camera, V3};
use gem_core::map::Floor;
use gem_core::{Ev, Event, Weapon, tuning::growth::{CAP_SWELLS, SPORES}};
use gem_matter::Stuff as Stuffs;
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
#[derive(Clone, Copy)]
pub struct Bolt { pub x: f32, pub y: f32, pub h: f32, pub dir: f32, left: f32 }

const POOL: usize = 3000;

pub struct Fx {
    bits: Vec<Bit>, rings: Vec<Ring>, pub flashes: Vec<Flash>, pub bolts: Vec<Bolt>, seed: u32, /// Height of the ground where the event being drawn happened.
    base: f32,
    pub trauma: f32, pub glare: f32, pub hurt: f32, /// A thing picked up: a breath of gold.
    pub gain: f32, /// Until the next breath that shows.
    breathes: f32,
}
impl Default for Fx {
    fn default() -> Self { Fx { bits: Vec::with_capacity(POOL), rings: Vec::with_capacity(64), flashes: Vec::with_capacity(16), bolts: Vec::with_capacity(16), seed: 0x9e3779b9, base: 0., gain: 0., trauma: 0., glare: 0., hurt: 0., breathes: 0. } }
}

/// What a burst is made of.
#[derive(Clone, Copy)]
struct Stuff { rgb: [u8; 3], glow: bool, gain: f32, size: f32, life: f32, fall: f32, drag: f32 }
/// `size` is in art pixels.
const DUST: Stuff = Stuff { rgb: [150, 132, 112], glow: false, gain: 0.5, size: 1., life: 0.6, fall: 0.6, drag: 3. };
const CHIP: Stuff = Stuff { rgb: [190, 176, 150], glow: false, gain: 1., size: 1., life: 0.9, fall: 12., drag: 0.6 };
const SPLINTER: Stuff = Stuff { rgb: [150, 104, 60], glow: false, gain: 1., size: 1.5, life: 1.2, fall: 13., drag: 0.5 };
const BLOOD: Stuff = Stuff { rgb: [150, 22, 26], glow: false, gain: 1., size: 1., life: 0.8, fall: 11., drag: 0.8 };
const EMBER: Stuff = Stuff { rgb: [255, 132, 40], glow: true, gain: 3., size: 1., life: 1.3, fall: -0.7, drag: 0.8 };
const SPARK: Stuff = Stuff { rgb: [255, 214, 130], glow: true, gain: 4., size: 1., life: 0.32, fall: 9., drag: 1.2 };
const GEMLIT: Stuff = Stuff { rgb: [120, 240, 255], glow: true, gain: 3., size: 1., life: 0.8, fall: -0.4, drag: 2.2 };
const GOLD: Stuff = Stuff { rgb: [255, 210, 110], glow: true, gain: 2.5, size: 1., life: 0.8, fall: -0.3, drag: 2. };
const ICE: Stuff = Stuff { rgb: [196, 226, 238], glow: false, gain: 1.2, size: 1., life: 0.6, fall: 12., drag: 0.5 };
const LEAF: Stuff = Stuff { rgb: [84, 120, 50], glow: false, gain: 1., size: 1.5, life: 0.9, fall: 5., drag: 2.4 };
const SPORE: Stuff = Stuff { rgb: [235, 180, 130], glow: false, gain: 1.2, size: 1., life: 1.6, fall: 0.3, drag: 2.6 };
const WATER: Stuff = Stuff { rgb: [150, 200, 220], glow: false, gain: 1.2, size: 1., life: 0.5, fall: 12., drag: 0.4 };
const FROTH: Stuff = Stuff { rgb: [206, 226, 230], glow: false, gain: 1.2, size: 1., life: 0.45, fall: 11., drag: 0.5 };
const PANE: Stuff = Stuff { rgb: [255, 226, 170], glow: false, gain: 1.6, size: 1., life: 0.8, fall: 12., drag: 0.4 };
const MAGIC: Stuff = Stuff { rgb: [170, 150, 255], glow: true, gain: 2.5, size: 1., life: 1.2, fall: -1., drag: 1.6 };
const HEAL: Stuff = Stuff { rgb: [130, 255, 170], glow: true, gain: 2., size: 1., life: 1.2, fall: -1.2, drag: 1.6 };

impl Fx {
    pub fn unit(&mut self) -> f32 {
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16_777_216.
    }
    fn span(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
    pub fn clear(&mut self) { self.bits.clear(); self.rings.clear(); self.flashes.clear(); self.bolts.clear(); }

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

    /// `cam` as it stood last frame: what the player does to themselves happens in front of their eyes.
    pub fn event(&mut self, e: &Event, f: &Floor, cam: &mut Camera) {
        let (mut x, mut y, n) = (e.x, e.y, e.n);
        self.base = f.ground_at(x, y);
        let own = (x - cam.eye[0]).hypot(y - cam.eye[1]) < 0.6;
        if own { (x, y) = (x + cam.fwd[0] * 0.9, y + cam.fwd[1] * 0.9); }
        self.happen(e, x, y, n, own, cam);
        self.base = 0.;
    }

    fn happen(&mut self, e: &Event, x: f32, y: f32, n: f32, own: bool, cam: &mut Camera) {
        let tau = |k: usize, of: usize| k as f32 / of as f32 * TAU;
        match e.kind {
            Ev::Step if own => {}
            Ev::Step => { let run = n > 0.5; if run { self.burst(DUST, 4, x, y, 0.05, 1.4, 0.9); self.puff(x, y, 0.08, 2.5, 4., 0.45, 0.35, [120, 108, 96], 0.25); } else { self.burst(DUST, 1, x, y, 0.05, 0.7, 0.5); } }
            Ev::Splash => { self.burst(WATER, 9, x, y, 0.05, 1.8, 3.); self.ring(x, y, 0.1, 0.9, 0.7, [130, 190, 210], 0.35); }
            Ev::Swing => {
                // The head goes with the arm.
                let k = if n as usize == Weapon::Axe as usize { 1. } else { 0.5 };
                cam.recoil(-0.5 * k); cam.knock -= 0.12 * k;
            }
            Ev::Shoot => {
                let big = n as usize == Weapon::Blunderbuss as usize;
                let k = if big { 1.7 } else { 1. };
                let (d, base) = (cam.fwd, self.base);
                let at = |far: f32| -> V3 { std::array::from_fn(|i| cam.eye[i] + d[i] * far + cam.right[i] * 0.14 - cam.up[i] * 0.16) };
                self.base = 0.;
                let m = at(0.95);
                let dir = d[1].atan2(d[0]);
                self.spray(SPARK, if big { 6 } else { 4 }, m[0], m[1], m[2], dir, 0.35 * k, 8., 1.4);
                
                for i in 0..if big { 9 } else { 5 } { let q = at(0.9 + i as f32 * 0.22); let s = self.span(0.7, 1.3); self.puff(q[0], q[1], q[2], 3. * s, 11. * k * s, 1.1 * s, 0.42, [150, 146, 140], 0.35); }
                self.flash(m[0], m[1], m[2], 9. * k, [3.2 * k, 2.1 * k, 1. * k], 0.12);
                self.base = base;
                cam.recoil(2.1 * k); cam.knock += 0.35 * k; self.shake(0.3 * k); self.glare = self.glare.max(0.12 * k);
            }
            Ev::Puff => {
                let base = std::mem::take(&mut self.base);
                let h = base + e.h;
                self.puff(x, y, h, 2.5, 9., 0.8, 0.55, [148, 140, 130], 0.3);
                self.flash(x, y, h, 1.6, [1.4, 1., 0.5], 0.08);
            }
            Ev::DryFire => { self.spray(SPARK, 3, x, y, 1.2, 0., PI, 1.2, 1.); cam.recoil(0.25); }
            Ev::Draw => cam.knock += 0.05,
            Ev::Shove => { cam.recoil(-0.6); self.burst(DUST, 8, x, y, 0.3, 3., 0.8); }
            // What comes off a body are its own grains. Only iron strikes sparks.
            Ev::Hit | Ev::BarHit => { if e.kind == Ev::BarHit || e.mob == Some(gem_core::map::MobKind::Warden) { self.burst(SPARK, 4, x, y, 0.9, 5., 3.); } self.shake(0.22); cam.recoil(0.35); }
            Ev::Kill | Ev::BoneDown | Ev::HarrierDown => { self.burst(DUST, 10, x, y, 0.3, 1.6, 1.); self.shake(0.25); }
            Ev::Hurt => { self.burst(BLOOD, 18, x, y, 0.9, 2.8, 3.2); self.hurt = 1.; self.shake(0.55); cam.recoil(-1.2); cam.knock += if self.unit() < 0.5 { 1. } else { -1. }; }
            Ev::Die => { self.burst(BLOOD, 30, x, y, 0.8, 2.4, 3.); self.hurt = 1.; self.shake(0.8); }
            // Nothing was struck. It passes close before the eyes, and its own light with it.
            Ev::Gem => { self.gain = 1.; self.flash(x, y, 0.6, 2.2, [0.25, 1., 1.15], 0.3); }
            Ev::Vein | Ev::PuzzleWon => { self.gain = 1.; self.burst(GEMLIT, 20, x, y, 0.5, 2.4, 2.4); self.ring(x, y, 0.1, 1.3, 0.4, [110, 230, 255], 1.2); self.flash(x, y, 0.6, 3.4, [0.3, 1.3, 1.5], 0.35); if e.kind == Ev::Vein { self.burst(CHIP, 14, x, y, 1.1, 2.4, 2.); self.shake(0.15); } }
            Ev::Buy | Ev::Unlock | Ev::WeaponGet => { self.gain = 1.; self.burst(GOLD, 12, x, y, 0.7, 1.8, 2.2); self.flash(x, y, 0.7, 2.4, [1.2, 0.9, 0.4], 0.25); }
            Ev::Chest => { self.burst(GOLD, 24, x, y, 0.5, 1.6, 3.4); self.burst(DUST, 8, x, y, 0.5, 1.4, 1.); self.flash(x, y, 0.8, 3.6, [1.5, 1.1, 0.45], 0.5); }
            Ev::RelicGet | Ev::Read | Ev::DeedDone => { for k in 0..20 { let a = tau(k, 20); self.spray(MAGIC, 1, x + a.cos() * 0.6, y + a.sin() * 0.6, 0.1, a + 1.6, 0.1, 1.4, 1.8); } self.ring(x, y, 0.2, 1.6, 0.6, [170, 140, 255], 1.); self.flash(x, y, 0.8, 3.6, [0.7, 0.6, 1.5], 0.5); }
            Ev::Drink => self.burst(MAGIC, 12, x, y, 1.2, 0.9, 1.2),
            Ev::Heal => { self.burst(HEAL, 26, x, y, 0.2, 1.2, 1.6); self.ring(x, y, 0.2, 1.2, 0.6, [120, 255, 170], 0.9); self.flash(x, y, 0.8, 3.2, [0.4, 1.4, 0.7], 0.5); }
            Ev::LampUp => { self.burst(EMBER, 6, x, y, 0.9, 0.7, 0.8); self.flash(x, y, 0.9, 3.5, [1.2, 0.8, 0.4], 0.3); }
            Ev::LampDown => self.puff(x, y, 0.9, 2., 3., 0.8, 0.4, [90, 88, 92], 0.6),
            Ev::DoorOpen | Ev::DoorShut | Ev::Bar | Ev::Unbar => { self.burst(DUST, 8, x, y, 0.2, 1.4, 0.8); if e.kind != Ev::DoorOpen { self.shake(0.07); } }
            Ev::GrateDrop | Ev::GrateBreak | Ev::DoorFall => { self.burst(SPARK, 14, x, y, 0.15, 4., 2.4); self.burst(DUST, 14, x, y, 0.1, 2.2, 1.); self.shake(0.35); }
            Ev::GrateLift => self.burst(DUST, 8, x, y, 1.8, 0.8, 0.),
            Ev::SpikesUp => { self.burst(SPARK, 7, x, y, 0.3, 2.4, 3.); self.burst(DUST, 6, x, y, 0.1, 1.6, 0.8); self.shake(0.1); }
            Ev::SpikesArm | Ev::Plate => self.burst(DUST, 4, x, y, 0.05, 0.9, 0.5),
            Ev::Dart => if self.bolts.len() < 16 { self.bolts.push(Bolt { x, y, h: self.base + 1., dir: n, left: if e.cells > 0 { e.cells as f32 / 100. } else { 14. } }); self.burst(DUST, 6, x, y, 1., 1., 0.5); },
            Ev::FlagCrack => self.burst(DUST, 8, x, y, 0.05, 1., 0.8),
            Ev::FlagFall => { self.burst(CHIP, 12, x, y, 0., 1.6, 2.); for _ in 0..4 { self.puff(x, y, 0.1, 5., 8., 0.8, 0.5, [110, 100, 92], 0.5); } self.shake(0.2); }
            Ev::BombLit | Ev::BombTick => self.burst(SPARK, 8, x, y, 0.4, 1.6, 2.),
            Ev::Boom => {
                self.burst(SPARK, 90, x, y, 0.5, 13., 8.);
                self.burst(EMBER, 110, x, y, 0.5, 6., 4.);
                self.burst(CHIP, 50, x, y, 0.3, 6., 8.);
                for k in 0..26 { let (a, r) = (tau(k, 26), self.span(0.3, n * 0.75)); self.puff(x + a.cos() * r, y + a.sin() * r, 0.3, 9., 16., 1.9, 0.75, if k % 3 == 0 { [96, 70, 54] } else { [66, 60, 62] }, 0.9); }
                self.ring(x, y, 0.4, n, 0.28, [255, 190, 110], 3.);
                self.flash(x, y, 1.2, n * 2.8, [7., 3.6, 1.4], 0.55);
                self.glare = 1.; self.shake(1.);
            }
            Ev::Smash => { self.burst(SPLINTER, 26, x, y, 0.5, 3.4, 4.6); self.burst(DUST, 14, x, y, 0.3, 1.8, 1.2); self.shake(0.14); }
            // Iron rings: a shower of sparks and the light of them, as much as was stopped.
            Ev::Clang => { let k = n.clamp(0.2, 1.); self.burst(SPARK, (6. + 16. * k) as usize, x, y, e.h, 2.5 + 3.5 * k, 1.5 + 2. * k); self.flash(x, y, e.h, 1.2 + 1.6 * k, [5. * k, 3.2 * k, 1.3 * k], 0.12); if n > 0.35 { self.shake(0.1 * k); } }
            Ev::Disarm => { self.burst(SPARK, 28, x, y, e.h, 5., 4.); self.flash(x, y, e.h, 3., [6., 3.8, 1.6], 0.15); self.shake(0.2); }
            Ev::Nick => self.burst(SPARK, 5, x, y, e.h, 2.2, 1.4),
            // Hot iron again, and what comes off the stone.
            Ev::Whet => { self.burst(EMBER, 10, x, y, 0.9, 0.9, 1.2); self.burst(SPARK, 14, x, y, 1., 3., 2.); self.flash(x, y, 0.9, 3., [2., 1.2, 0.5], 0.3); }
            // Sparks where there would have been blood.
            Ev::Plated => { self.burst(SPARK, 22, x, y, e.h, 4., 3.); self.flash(x, y, e.h, 2., [4., 2.6, 1.1], 0.12); self.shake(0.35); cam.recoil(-0.8); }
            // Splinters and a few sparks off the rim. The player's own is felt.
            Ev::Blocked => { self.burst(SPARK, 8, x, y, e.h, 3., 2.); self.puff(x, y, e.h, 2., 5., 0.5, 0.4, [150, 128, 100], 0.25); if e.mob.is_none() { self.shake(0.25); cam.recoil(-0.6); } }
            Ev::Splits => { self.burst(SPARK, 10, x, y, e.h, 3.5, 3.); for _ in 0..5 { self.puff(x, y, e.h, 2., 5., 0.7, 0.5, [150, 128, 100], 0.3); } if e.mob.is_none() { self.shake(0.3); } }
            Ev::Snaps => { self.burst(SPARK, 26, x, y, e.h, 5., 4.); self.flash(x, y, e.h, 2.2, [5., 3.4, 1.5], 0.12); if e.mob.is_none() { self.shake(0.3); } }
            Ev::Crack => { self.burst(PANE, 14, x, y, 1.1, 2., 1.6); self.shake(0.12); }
            Ev::Rearm => self.burst(DUST, 6, x, y, e.h, 0.8, 0.5),
            Ev::Chip => for _ in 0..(e.cells / 40).clamp(2, 5) { self.puff(x, y, e.h, 2., 5., 0.55, 0.4, [150, 128, 100], 0.2); },
            // Its own dust goes up from under it, the more the heavier it is.
            Ev::PieceDown => { let k = (e.cells as f32 / 400.).sqrt().clamp(0.5, 2.5); let rgb = gem_matter::Stuff::ALL.get(n as usize).map_or([150, 128, 100], |s| gem_core::groan::crumb(*s)); for _ in 0..(2. * k) as usize { self.puff(x, y, e.h, 2. * k, 5. * k, 0.55, 0.4, rgb, 0.2); } }
            Ev::Pour if n as usize != Stuffs::Slag as usize => { self.burst(WATER, 8, x, y, e.h, 1.4, 1.6); if e.cells > 4 { self.ring(x, y, 0.1, 1., 0.5, [120, 150, 160], 0.3); } }
            // Steam: it leaps up white, spreads under nothing and is gone.
            Ev::Quench => for k in 0..9 {
                let (a, s) = (self.span(-PI, PI), self.span(0.7, 1.3));
                let r = 0.22 * s;
                self.puff(x + a.cos() * r, y + a.sin() * r, 0.08 + 0.05 * k as f32, 4.5 * s, 17. * s, 1.2 + 0.5 * s, 0.85, [206, 214, 222], 0.7 + 0.8 * s);
            },
            Ev::Tempered => { let k = n / 100.; for i in 0..3 { self.puff(x, y, 0.1 + 0.15 * i as f32, 3. + 6. * k, 10. + 10. * k, 1.1 + 0.5 * k, 0.4 + 0.4 * k, [206, 214, 222], 0.8); } if k > 0.5 { self.burst(WATER, 10, x, y, 0.2, 1.8, 1.6); } }
            // A wisp, if it was warm at all, and a drop or two.
            Ev::Nearly => { if n > 0.05 && n < 1.5 { self.puff(x, y, 0.08, 2., 7. + 5. * n, 0.7 + 0.4 * n, 0.25 + 0.3 * n, [206, 214, 222], 0.6); } if n <= 0.05 || n > 1.5 { self.burst(WATER, 3, x, y, 0.1, 0.8, 1.); } }
            // The air over it falls and lies there.
            Ev::Freeze => for _ in 0..4 { let (a, r) = (self.span(-PI, PI), self.span(0.2, 0.9)); self.puff(x + a.cos() * r, y + a.sin() * r, 0.06, 3., 11., 1.3, 0.35, [186, 214, 228], 0.05); },
            Ev::IceBreaks => { self.burst(ICE, (8. + n * 0.5).min(40.) as usize, x, y, 0.08, 2.6, 2.8); self.shake(0.06); }
            Ev::Arc => { self.flash(x, y, 0.4, (3. + n * 0.03).min(8.), [0.5, 3., 2.5], 0.3); self.shake(0.12); }
            Ev::PillarGives => self.shake(0.35),
            Ev::Flood => self.shake(0.5),
            Ev::WallOpen | Ev::WallFall | Ev::RoofFall => { for _ in 0..12 { let (a, b) = (self.span(-0.9, 0.9), self.span(-0.6, 0.6)); self.puff(x + a, y + b, 0.4, 8., 12., 1.8, 0.7, [120, 112, 104], 0.4); } self.burst(CHIP, 70, x, y, 0.9, 4., 5.); self.shake(0.7); }
            Ev::Draft => for _ in 0..6 { let a = self.span(-0.8, 0.8); self.burst(DUST, 1, x + a, y, 0.8, 1.6, 0.2); },
            Ev::SnareSprung => { self.burst(SPARK, 16, x, y, 0.2, 4., 3.); self.shake(0.25); }
            Ev::SnareSet | Ev::Rattle => self.burst(DUST, 5, x, y, 0.1, 1., 0.8),
            Ev::WardSet => { for k in 0..24 { let a = tau(k, 24); self.spray(MAGIC, 1, x + a.cos() * 1.2, y + a.sin() * 1.2, 0.05, a, 0.1, 0.4, 1.6); } self.ring(x, y, 0.2, 5., 0.8, [120, 170, 255], 1.4); self.flash(x, y, 0.5, 6., [0.6, 0.9, 1.8], 0.7); }
            Ev::PlateGood => { self.burst(GEMLIT, 10, x, y, 0.1, 1., 1.6); self.ring(x, y, 0.3, 0.9, 0.4, [110, 230, 255], 1.); }
            Ev::PlateBad => { self.burst(EMBER, 14, x, y, 0.1, 1.4, 1.8); self.ring(x, y, 0.3, 1.4, 0.5, [255, 60, 40], 1.6); self.shake(0.25); }
            Ev::ArenaStart | Ev::BossBeat => { self.ring(x, y, 0.5, 5., 0.6, [255, 110, 50], 1.2); self.shake(0.4); }
            Ev::BossStrike => { self.burst(EMBER, 60, x, y, 0.1, 8., 3.); self.burst(DUST, 40, x, y, 0.1, 7., 1.6); self.ring(x, y, 0.5, 8., 0.4, [255, 150, 70], 2.4); self.flash(x, y, 1.5, 9., [2.6, 1., 0.35], 0.35); self.shake(0.7); }
            Ev::BossDead => { self.burst(EMBER, 200, x, y, 1.8, 7., 6.); self.burst(CHIP, 80, x, y, 2., 5., 7.); self.flash(x, y, 2., 12., [5., 2.4, 1.], 1.2); self.glare = 0.7; self.shake(1.); }
            Ev::CrownLoses => { self.burst(SPARK, 50, x, y, 2., 5., 4.); self.burst(EMBER, 40, x, y, 1.8, 3., 4.); self.flash(x, y, 2., 8., [2.6, 1.2, 0.4], 0.4); self.shake(0.6); }
            Ev::CrownReels => { self.burst(DUST, if n > 0.5 { 50 } else { 24 }, x, y, 0.2, 5., 1.8); self.burst(CHIP, if n > 0.5 { 40 } else { 10 }, x, y, 0.8, 4., 4.); self.shake(if n > 0.5 { 0.9 } else { 0.4 }); }
            Ev::Knock => self.burst(SPARK, 3, x, y, e.h, 1.4, 0.8),
            Ev::WardenStep => { self.burst(DUST, 6, x, y, 0.05, 1.6, 0.8); self.shake(if n > 0.5 { 0.10 } else { 0.05 }); }
            Ev::WardenSpots => { self.ring(x, y, 0.3, 2.6, 0.5, [255, 70, 30], 1.6); self.shake(0.3); }
            // Dust from under it, before it comes.
            Ev::Toll if n > 0.5 => { self.shake(0.2); for _ in 0..10 { self.puff(x, y, 3., 2., 7., 1.6, 0.3, [132, 124, 114], 0.2); } }
            Ev::Hollow => for _ in 0..(3. * n) as u32 { self.puff(x, y, e.h, 2., 6., 1.1, 0.35, [132, 124, 114], 0.25); },
            Ev::Shift => self.burst(DUST, 5, x, y, 0.1, 0.9, 0.5),
            Ev::Gather => self.burst(DUST, 10, x, y, 0.1, 1.2, 0.5),
            Ev::WardenSwing | Ev::KeeperSwing | Ev::BoneSwing => { self.burst(DUST, 8, x, y, 0.2, 2.4, 0.8); self.shake(0.2); }
            Ev::WardenStagger | Ev::KeeperKneels => { self.burst(SPARK, 22, x, y, 1.6, 4.4, 3.); self.shake(0.35); }
            Ev::WardenRout => { self.burst(EMBER, 60, x, y, 1.4, 4., 4.); self.flash(x, y, 1.6, 6., [2.6, 0.9, 0.3], 0.5); self.shake(0.5); }
            Ev::Grind if e.n != gem_core::beings::TREADS => { self.burst(DUST, 18, x, y, 0.2, 2.2, 1.); self.burst(CHIP, 8, x, y, 0.2, 1.6, 2.2); self.shake(0.45); }
            Ev::Grind => { self.burst(DUST, 4, x, y, 0.05, 1., 0.5); self.shake(0.08); }
            // A plate goes to pieces: white, wide, and over the whole of it.
            Ev::Shiver if e.n == gem_core::beings::OWN => { self.burst(PANE, 26, x, y, 1.1, 3.4, 2.4); self.burst(GEMLIT, 16, x, y, 1.1, 2.4, 1.6); self.ring(x, y, 0.2, 1.8, 0.35, [190, 250, 255], 1.6); self.flash(x, y, 1.1, 3.4, [1.6, 3.4, 3.6], 0.2); }
            Ev::Shiver if e.n == gem_core::tuning::changes::prism::GROWN => { self.burst(GEMLIT, 18, x, y, 0.8, 0.8, 1.8); self.ring(x, y, 1.2, 0.2, 0.5, [120, 240, 255], 1.2); self.flash(x, y, 1., 3., [0.5, 2., 2.2], 0.5); }
            Ev::Shiver if e.n == gem_core::tuning::changes::prism::RINGS => { self.burst(ICE, 8, x, y, e.h, 2.6, 1.4); self.ring(x, y, 0.2, 1.1, 0.3, [190, 250, 255], 1.); }
            Ev::Ratchet if e.n == gem_core::beings::OWN => self.burst(SPARK, 14, x, y, 1.2, 2.4, 1.6),
            Ev::Slosh if e.n != gem_core::beings::TREADS => self.burst(WATER, 14, x, y, 0.3, 2.2, 2.),
            // The floor heaves where a root is about to come up, as far round as it will strike and for as long as there is; and then
            // it is there. The ring lies where it says, though that be underfoot; whoever stands on it and looks ahead has dust
            // before their eyes. What is torn up is grains, and in the world.
            Ev::Rustle if e.h == 0. => {
                use gem_core::tuning::changes::briar::{ROOT_REACH, ROOT_TELL};
                if n == gem_core::beings::OWN {
                    self.ring(e.x, e.y, 0.1, ROOT_REACH, ROOT_TELL, [255, 196, 84], 2.);
                    self.ring(e.x, e.y, ROOT_REACH * 0.9, ROOT_REACH, ROOT_TELL, [255, 170, 70], 1.6);
                    if own { self.shake(0.35); }
                    for _ in 0..7 { let (a, b, h) = (self.span(-0.4, 0.4), self.span(-0.4, 0.4), self.span(0.1, 0.8)); self.puff(x + a, y + b, h, 5., 9., ROOT_TELL * 1.3, 0.9, [128, 106, 82], 0.7); }
                } else {
                    // What came up are grains; this is the dust of it.
                    for _ in 0..4 { self.puff(x, y, 0.3, 6., 10., 0.7, 0.9, [128, 106, 82], 1.); }
                    self.shake(if own { 0.3 } else { 0.1 });
                }
            }
            Ev::Rustle if n == gem_core::beings::STRIKES => self.burst(LEAF, 10, x, y, 0.8, 2.6, 1.2),
            Ev::Rustle => self.burst(LEAF, 5, x, y, 0.8, 0.9, 0.6),
            Ev::GroundCracks => { self.burst(DUST, 6 + (n * 14.) as usize, x, y, 0.35, 1.2, 0.8); self.burst(CHIP, 3 + (n * 6.) as usize, x, y, 0.3, 1.2, 1.6); self.shake(0.05 + 0.15 * n); }
            Ev::GroundGives => { for _ in 0..5 { let (a, b) = (self.span(-0.5, 0.5), self.span(-0.5, 0.5)); self.puff(x + a, y + b, 0.1, 8., 12., 1.6, 0.6, [120, 112, 104], 0.4); } self.burst(CHIP, 26, x, y, 0.45, 2.2, 2.4); self.shake(0.4); }
            Ev::Lands => { self.burst(DUST, 40, x, y, 0.5, 3., 1.6); self.burst(CHIP, 24, x, y, 0.4, 3., 3.); self.shake(0.8); }
            Ev::TrapBreaks | Ev::TrapJams | Ev::BarsGive => { self.burst(SPARK, 8, x, y, 0.3, 2.2, 2.); self.burst(DUST, 6, x, y, 0.2, 1.4, 0.8); self.shake(0.12); }
            Ev::PanMoves => self.burst(DUST, 8, x, y, 0.05, 1.1, 0.5),
            Ev::Clatter if e.n != gem_core::beings::TREADS => { self.burst(DUST, 12, x, y, 0.1, 1.4, 1.2); self.burst(CHIP, 5, x, y, 0.5, 1.4, 1.6); }
            Ev::Clatter => self.burst(DUST, 3, x, y, 0.05, 0.8, 0.4),
            Ev::Seethe if e.n == gem_core::beings::TREADS => self.burst(EMBER, 2, x, y, 0.05, 0.8, 0.6),
            Ev::Seethe if e.n == gem_core::beings::OWN => { self.burst(CHIP, 16, x, y, 0.6, 1.8, 1.8); self.burst(DUST, 12, x, y, 0.6, 1.4, 1.); self.shake(0.12); }
            Ev::Seethe => { self.burst(EMBER, 18, x, y, 0.8, 2.4, 2.4); self.burst(SPARK, 10, x, y, 0.8, 3., 2.6); }
            Ev::BoneRise => { self.burst(DUST, 14, x, y, 0.1, 1.2, 1.2); self.burst(CHIP, 6, x, y, 0.1, 1.2, 2.6); }
            Ev::Reap => self.burst(LEAF, (4. + n * 0.6).min(30.) as usize, x, y, 0.35, 2., 2.2),
            Ev::Swell => self.ring(x, y, 0.2, SPORES, CAP_SWELLS, [240, 130, 90], 0.7),
            Ev::Burst => { self.burst(SPORE, 60, x, y, 0.5, 2.6, 1.); for _ in 0..12 { let (a, r) = (self.span(-PI, PI), self.span(0.1, 1.1)); self.puff(x + a.cos() * r, y + a.sin() * r, 0.4, 6., 15., 1.6, 0.6, [196, 150, 110], 0.25); } self.shake(0.08); }
            Ev::HarrierDive => self.ring(x, y, 1.1, 0.3, 0.5, [255, 90, 60], 1.2),
            Ev::BatsBurst => self.burst(DUST, 20, x, y, 1.9, 1.8, 0.),
            // A drop out of the roof: a small ring where it went in, a few specks where it was stopped.
            Ev::Drip => if e.n as usize == gem_matter::Stuff::Water as usize { self.ring(x, y, 0.04, 0.5, 0.8, [130, 190, 210], 0.3); } else { self.burst(WATER, 3, x, y, e.h.max(0.04), 0.5, 1.2); },
            Ev::ToadPlop => { self.burst(WATER, 14, x, y, 0.05, 1.6, 3.4); self.ring(x, y, 0.1, 1.2, 0.9, [130, 190, 210], 0.4); }
            Ev::ThiefTakes => self.burst(GEMLIT, 14, x, y, 0.8, 2.6, 2.),
            Ev::SentrySees => self.ring(x, y, 0.3, 1.4, 0.35, [255, 190, 80], 1.4),
            Ev::SentryAlarm => { self.ring(x, y, 0.3, 7.5, 0.7, [255, 90, 40], 2.); self.flash(x, y, 1.7, 7., [2.4, 0.8, 0.25], 0.5); }
            Ev::WispCalls | Ev::Echo => self.ring(x, y, 0.2, 2.4, 0.8, [110, 220, 230], 0.8),
            Ev::ReaperComes | Ev::ReaperStrikes => { self.burst(MAGIC, 40, x, y, 0.8, 3., 2.); self.shake(0.4); }
            // The pixels themselves are ether.rs's; here is only the light they give off.
            Ev::Shed => { self.flash(x, y, e.h, 2., [0.3, 0.9, 0.8], 0.14); }
            Ev::Knit => { self.flash(x, y, e.h, 2.2, [0.25, 0.8, 0.7], 0.3); }
            Ev::HuskRise => { self.ring(x, y, 1.6, 0.2, 0.6, [120, 240, 220], 1.2); self.flash(x, y, 0.8, 4.5, [0.5, 1.6, 1.4], 0.6); self.shake(0.2); }
            Ev::Ignite | Ev::BladeLit => { if e.kind == Ev::Ignite { self.burst(EMBER, 18, x, y, 0.6, 1.4, 2.4); } self.flash(x, y, 0.8, 4., [2.4, 1., 0.3], 0.3); }
            // The air goes off: a light over all of it, and what was in its way is thrown out.
            Ev::Flash => { let r = n.max(1.).sqrt(); self.flash(x, y, 0.9, 4. + r, [3., 1.7, 0.5], 0.4); self.ring(x, y, 0.4, 1. + r * 0.7, 0.5, [255, 190, 90], 1.6); self.burst(EMBER, (n * 3.).clamp(20., 90.) as usize, x, y, 0.5, 5., 2.); self.shake((0.1 + n * 0.012).min(0.6)); }
            // It comes up through what lies there and bursts, higher the thicker that is.
            Ev::Bubble => { self.ring(x, y, 0.04, 0.3, 0.5, [206, 214, 120], 0.5); for k in 0..3 { self.puff(x, y, 0.1 + k as f32 * 0.12, 1.5, 4., 1.3, 0.35 + 0.3 * n, [196, 204, 112], 0.35 + 0.3 * n); } }
            Ev::Cough => if n < 0.5 { self.puff(x, y, e.h, 3., 7., 0.7, 0.3, [150, 146, 130], 0.35); },
            Ev::Consumed => { for _ in 0..5 { self.puff(x, y, 0.5, 6., 12., 1.6, 0.6, [58, 52, 52], 0.9); } }
            _ => {}
        }
    }

    /// Where falling water comes down: drops that jump and mist that stands over them.
    pub fn cascade(&mut self, (x, y, h): (f32, f32, f32), dir: (f32, f32), drop: f32, dt: f32) {
        let mut due = |rate: f32| { let n = rate * drop.min(5.) * dt; n as usize + (self.unit() < n.fract()) as usize };
        let (drops, mist) = (due(34.), due(3.));
        self.base = 0.;
        for _ in 0..drops {
            let (a, b) = (self.span(-0.5, 0.5), self.span(-0.12, 0.2));
            let (x, y) = (x + dir.1 * a + dir.0 * b, y - dir.0 * a + dir.1 * b);
            self.spray(FROTH, 1, x, y, h + 0.03, dir.1.atan2(dir.0), 1.5, 1.5, 2.6);
            if let Some(b) = self.bits.last_mut() { b.floor = h; }
        }
        for _ in 0..mist { let (a, up, s) = (self.span(-0.7, 0.7), self.span(0., 0.4), self.span(0.7, 1.3)); self.puff(x + dir.1 * a + dir.0 * 0.15, y - dir.0 * a + dir.1 * 0.15, h + up, 6. * s, 26. * s, 1.7 * s, 0.34, [186, 206, 212], 0.4); }
    }

    /// Fire breathes; so do the things carrying it.
    pub fn embers(&mut self, x: f32, y: f32, h: f32, rate: f32, dt: f32) {
        if self.unit() < rate * dt { let (a, b) = (self.span(-0.12, 0.12), self.span(-0.08, 0.08)); let mut s = EMBER; s.life = 1.6; self.spray(s, 1, x + a, y + b, h, 0., PI, 0.25, 1.1); if let Some(b) = self.bits.last_mut() { b.wander = 1.4; } }
        if self.unit() < rate * dt * 0.25 { self.puff(x, y, h + 0.3, 1.5, 3., 1.6, 0.16, [70, 62, 60], 0.8); }
    }
    /// Something is about to burn: a thread of smoke.
    pub fn smoulders(&mut self, x: f32, y: f32, h: f32, k: f32, dt: f32) { if self.unit() < (9. + 14. * k) * dt { self.puff(x, y, h, 0.4, 1.2, 1.8, 0.14 + 0.16 * k, [92, 88, 90], 0.8); } }
    pub fn fuse(&mut self, x: f32, y: f32, h: f32, dt: f32) { if self.unit() < 40. * dt { self.burst(SPARK, 1, x, y, h, 1.2, 2.2); } }

    /// What hangs in the air of a place, kept topped up around the view.
    pub fn air(&mut self, mix: &gem_core::place::Blend, x0: f32, y0: f32, w: f32, h: f32, dt: f32) {
        use gem_core::map::Biome::*;
        let mut left = self.unit();
        let biome = gem_core::map::Biome::ALL.into_iter().find(|b| { left -= mix.share(*b); left < 0. }).unwrap_or(Stone);
        let (rate, rgb, glow, gain, rise, wander) = match biome {
            Timber | Stone => (26., [200, 184, 160], false, 0.9, 0.02, 0.5),
            Moss => (24., [150, 230, 120], true, 0.35, 0.06, 0.8),
            Cistern => (20., [140, 200, 210], false, 0.8, -0.05, 0.4),
            Ember => (30., [255, 120, 40], true, 0.9, 0.35, 1.2),
            Bone => (26., [190, 186, 180], false, 0.9, -0.12, 0.6),
        };
        if self.unit() > rate * dt || self.bits.len() > POOL / 2 { return; }
        let (x, y, h, life) = (x0 + self.unit() * w, y0 + self.unit() * h, self.span(0.1, 2.8), self.span(4., 9.));
        let gain = gain * self.span(0.5, 1.2);
        let seed = self.unit();
        self.put(Bit { x, y, h, vx: 0., vy: 0., vh: rise, age: 0., life, size: 0.6, grow: 0., fall: 0., drag: 0.4, gain, alpha: 0.7, rgb, glow, smoke: false, seed, wander, floor: 0. });
    }

    pub fn step(&mut self, dt: f32, f: &Floor, time: f32) {
        self.trauma = (self.trauma - dt * 1.7).max(0.);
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
        for b in &mut self.bolts { let d = 26. * dt; b.x += b.dir.cos() * d; b.y += b.dir.sin() * d; b.left -= d; if !f.tile(b.x + b.dir.cos() * 0.3, b.y).open() { b.left = 0.; } }
        self.bolts.retain(|b| b.left > 0.);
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
                out.push(mark(8, [b.x, b.y, b.h], [r, r], [b.seed, b.alpha * (1. - u) * (u * 12.).min(1.), r, r], b.rgb, b.gain, 1., LIT));
                continue;
            }
            let fade = if b.wander > 0. { (u * 4.).min((1. - u) * 3.).min(1.) } else { ((1. - u) * 2.).min(1.) };
            let px = b.size * 0.5 * PX;
            out.push(mark(0, [b.x, b.y, b.h], [px, px], [if b.glow { 1. } else { 0. }, 0., 0., 0.], b.rgb, b.gain, b.alpha * fade, if b.glow { 0 } else { LIT }));
        }
    }
}
