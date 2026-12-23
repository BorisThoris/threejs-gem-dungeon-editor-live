//! What the ground gives off, told by the one map of it (`gem_core::nature`): drips from the roof where it is wet, sparks off the floor
//! where it is hot, steam where the two are at each other, a glint in the walls where there is ore, and slow lights where ether comes
//! up. There is more of it the more there is there, so that a passage says what it leads to before a room does.

use super::{Bit, Fx, Ring, POOL};
use gem_core::map::Floor;

/// Places looked at in a second, about the eye, and how much of a thing there has to be before it shows at all.
const LOOKS: f32 = 1200.;
const SHOWS: f32 = 0.35;

impl Fx {
    pub fn ground(&mut self, f: &Floor, eye: [f32; 2], dt: f32) {
        if f.nature.cells.is_empty() { return; }
        // So many a second however long a frame is, and no more than a few in one.
        let looks = (LOOKS * dt.min(0.05) + self.unit()) as usize;
        for _ in 0..looks { if self.bits.len() < POOL / 2 { self.sign(f, eye); } }
    }
    fn sign(&mut self, f: &Floor, eye: [f32; 2]) {
        // More of them near by, where they can be made out.
        let (a, d) = (self.unit() * std::f32::consts::TAU, 1. + 7. * self.unit());
        let (x, y) = (eye[0] + a.cos() * d, eye[1] + a.sin() * d);
        if x < 1. || y < 1. || x >= f.w as f32 - 1. || y >= f.h as f32 - 1. || !f.tile(x, y).open() { return; }
        let k = (self.unit() * 4.) as usize;
        let much = f.nature.has(x, y)[k];
        if much < SHOWS || self.unit() > much * much { return; }
        let (low, high, seed) = (f.ground_at(x, y), f.ceil_at(x, y), self.unit());
        let bit = Bit { x, y, h: low, life: 1., size: 3., gain: 1., alpha: 1., seed, floor: low, ..Default::default() };
        if k < 2 && f.nature.steams(x, y) && seed < 0.6 { return self.puff(x, y, low + 0.1, 3., 14., 2.6, 0.3, [150, 156, 160], 0.45); }
        match k {
            0 => {
                self.put(Bit { h: high - 0.05, life: 1.1, fall: 9., drag: 0.1, gain: 1.6, rgb: [170, 215, 235], ..bit });
                // And where the one before it came down.
                if self.rings.len() < 24 { self.rings.push(Ring { x, y, h: self.base + low + 0.03, from: 0.03, to: 0.3, age: 0., life: 0.6, rgb: [150, 190, 205], gain: 0.5 }); }
            }
            1 => self.put(Bit { vh: 0.5, life: 3., size: 4., fall: -0.15, drag: 0.5, gain: 3.5, rgb: [255, 120, 40], glow: true, wander: 1.4, ..bit }),
            2 => {
                // On the nearest face of the rock there is, that way.
                let (dx, dy) = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)][(seed * 4.) as usize % 4];
                let Some(n) = (1..4).find(|n| !f.tile(x + dx * *n as f32, y + dy * *n as f32).open()) else { return };
                let (tx, ty) = (x + dx * n as f32, y + dy * n as f32);
                let face = |v: f32, way: f32, other: f32| if way > 0. { v.floor() - 0.03 } else if way < 0. { v.floor() + 1.03 } else { other };
                let h = low + self.span(0.3, 2.2);
                self.put(Bit { x: face(tx, dx, x), y: face(ty, dy, y), h, life: 1., size: 4., gain: 4., rgb: [255, 224, 150], glow: true, ..bit });
            }
            _ => self.put(Bit { vh: 0.14, life: 5., drag: 0.4, gain: 1.6, rgb: [110, 230, 220], glow: true, wander: 0.5, ..bit }),
        }
    }
}
