//! What the ground of a floor is like, before anybody built on it: where it is wet, where it is hot, where there is ore in the
//! rock and where ether comes up through it. There is one map of this to a floor, and whoever puts anything anywhere for a
//! reason of that kind asks it. It is drawn before the floor is, from the seed and a stream of its own.

use crate::map::Floor;
use crate::rng::Rng;
use crate::tuning::nature::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Bent { Wet, Hot, Ore, Ether }
impl Bent {
    pub const ALL: [Bent; 4] = [Bent::Wet, Bent::Hot, Bent::Ore, Bent::Ether];
    pub fn name(self) -> &'static str { match self { Bent::Wet => "wet", Bent::Hot => "hot", Bent::Ore => "ore", Bent::Ether => "ether" } }
}

/// Four numbers from 0 to 255 for every square of `ACROSS` tiles, in the order of `Bent`.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Nature { pub w: i32, pub h: i32, pub cells: Vec<[u8; 4]> }
crate::pack::pack!(Nature { w, h, cells });
impl Nature {
    /// For a floor so many tiles across and down.
    pub fn draw(seed: u32, depth: u32, w: i32, h: i32) -> Nature {
        let (w, h) = ((w + ACROSS - 1) / ACROSS, (h + ACROSS - 1) / ACROSS);
        let mut rng = Rng::named(seed, &format!("nature{depth}"));
        let mut n = Nature { w, h, cells: vec![[0; 4]; (w * h) as usize] };
        // A wide net of rolls for each, and smooth between its knots.
        let (kw, kh) = (w / KNOTS + 2, h / KNOTS + 2);
        for b in Bent::ALL {
            let net: Vec<f32> = (0..kw * kh).map(|_| rng.unit()).collect();
            for (i, c) in n.cells.iter_mut().enumerate() {
                let (x, y) = (i as i32 % w, i as i32 / w);
                let soft = |v: i32| { let t = (v % KNOTS) as f32 / KNOTS as f32; t * t * (3. - 2. * t) };
                let (kx, ky, tx, ty) = (x / KNOTS, y / KNOTS, soft(x), soft(y));
                let k = |dx: i32, dy: i32| net[((ky + dy) * kw + kx + dx) as usize];
                let (top, low) = (k(0, 0) + (k(1, 0) - k(0, 0)) * tx, k(0, 1) + (k(1, 1) - k(0, 1)) * tx);
                c[b as usize] = ((top + (low - top) * ty) * 255.) as u8;
            }
        }
        n
    }
    /// How much of it there is at a point, 0 to 1.
    pub fn at(&self, x: f32, y: f32, b: Bent) -> f32 {
        let (cx, cy) = ((x as i32 / ACROSS).clamp(0, (self.w - 1).max(0)), (y as i32 / ACROSS).clamp(0, (self.h - 1).max(0)));
        self.cells.get((cy * self.w + cx) as usize).map_or(0., |c| c[b as usize] as f32 / 255.)
    }
}
impl Floor {
    /// How much of it there is in a room, 0 to 1.
    pub fn room_has(&self, room: usize, b: Bent) -> f32 { let r = &self.rooms[room]; self.nature.at(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2., b) }
    /// What a room is more than anything else, if it is much of anything.
    pub fn room_bent(&self, room: usize) -> Option<Bent> { Bent::ALL.into_iter().map(|b| (self.room_has(room, b), b)).filter(|n| n.0 > MARKED).max_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1) }
}
