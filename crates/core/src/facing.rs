//! The face of a wall nobody has touched, grain by grain, for whoever looks at it: the same stones that `bond` lays and `pieces` tells of, each
//! standing out as far as it does there, with its own corners off and its own edges worn, looked at as `paving` looks at a flag.

use gem_matter::same::Alike;
use crate::bond::{DEEP, Is, TILE, Yard, axis, dice, hash, within};
use crate::layers::Layers;
use crate::map::{Biome, Floor};
use crate::paving::{GAP, Grain, rock};
use crate::tuning::bond::{WAYS, Way};
use crate::tuning::facing::*;
use crate::tuning::paving::QUARRY;
use gem_matter::{GRAIN, Stuff};

/// Whoever looks at the walls of a floor. What it has worked out it keeps, so ask one about all of a wall.
pub struct Facing<'a> { f: &'a Floor, yard: Yard<'a>, hung: Vec<(i32, i32)>, ground: Layers, /// Walls that are cracked through: which, and how far gone, 0 to `GAPES`.
    gives: Vec<((i32, i32), i32)> }
impl Floor {
    /// Whether what looks into an open tile on one side of it (`k`: the wall is west, north, east or south of it) was laid stone by stone,
    /// and in stone.
    pub fn walled(&self, x: i32, y: i32, k: usize) -> bool {
        let (a, b) = beyond(x, y, k);
        if a < 0 || b < 0 || a >= self.w || b >= self.h { return false; }
        let (i, j) = ((y * self.w + x) as usize, (b * self.w + a) as usize);
        if self.is_land() {
            return self.tiles[i].open() && self.walls.plots.get(j).is_some_and(|p| p.is == Is::Wall && p.way == crate::tuning::bond::MEGALITHIC);
        }
        self.tiles[i].open() && self.walls.plots.get(j).is_some_and(|p| matches!(p.is, Is::Wall | Is::Under)) && !self.bare(j) && self.faced(j) == Stuff::Stone && self.near_at(i) == Biome::Stone
    }
    pub fn facing(&self) -> Facing<'_> { Facing { f: self, yard: Yard::new(self), hung: self.hung(), ground: Layers::new(self.seed), gives: vec![] } }
}
fn beyond(x: i32, y: i32, k: usize) -> (i32, i32) { let d = [(-1, 0), (0, -1), (1, 0), (0, 1)][k]; (x + d.0, y + d.1) }

/// The side of a stone that looks into a room, along it and down, in grains; what is in quarters is `out`, how far it stands out, `edge` and `chips`.
struct Face { from: [i32; 2], to: [i32; 2], out: i32, edge: i32, chips: [i32; 4], way: &'static Way, of: Stuff, own: u32, /// How far it has come loose.
    parts: i32 }
impl Face {
    /// Whoever split it struck along its edges, and the middle was left. The rock lies in it as it
    /// lay in the quarry, level; and what is soft of it has gone back.
    fn seen(&self, u: i32, v: i32) -> Grain {
        let die = |what: i32, n: i32| dice(self.own, 40 + what, n);
        // The joint is as wide as it was made, and half of it is the next one's.
        let (one, two) = ((self.way.joint + 1) / 2, self.way.joint / 2);
        let (mut l, mut r, mut a, mut b) = (u - self.from[0] - one, self.to[0] - 1 - u - two, v - self.from[1] - one, self.to[1] - 1 - v - two);
        if self.way.seed == WAYS[crate::tuning::bond::MEGALITHIC as usize].seed {
            let taper = |at: i32, span: i32, k: i32| {
                let t = (2 * at - span) as f32 / span.max(1) as f32;
                (t * t * (2 + die(35 + k, 5)) as f32).round() as i32
            };
            let (wide, high) = (l + r, a + b);
            let (u, v) = (l, a);
            l -= taper(v, high, 0).smaller(wide / 3);
            r -= taper(v, high, 1).smaller(wide / 3);
            a -= taper(u, wide, 2).smaller(high / 3);
            b -= taper(u, wide, 3).smaller(high / 3);
        }
        let chip = [(l, a), (r, a), (l, b), (r, b)].iter().zip(self.chips).map(|((p, q), c)| p + q - c / 4).min().unwrap_or(0);
        // Where it has come loose the mortar is out of its joints, and its own edge has gone after it, on one side more than on another.
        // Every other one is broken through from joint to joint, a step to the side here and there.
        let split = self.parts > 0 && die(33, 2) == 0 && r + l > 8 && (l - (l + r) / 3 - die(34, (l + r) / 3 + 1) - within(hash(v / 3, 5, self.own as i32, 95), 3)).abs() * 2 < self.parts / 2;
        let gap = |side: i32| (self.parts + die(26 + side, 4)) / 4;
        if self.parts > 0 && (split || l < gap(0) || r < gap(1) || a < gap(2) || b < gap(3) || chip < self.parts / 3) { return Grain { high: -(MORTAR + self.parts * EMPTY) as i8, tone: 0, of: None }; }
        if l.smaller(r).smaller(a).smaller(b).smaller(chip) < 0 { return Grain { high: -MORTAR as i8, tone: 0, of: None }; }
        // Along an edge pieces broke off one by one, some further in than others.
        let rough = self.way.corner - 1;
        let bit = |far: i32, on: i32, side: i32| {
            let h = hash((on + die(12 + side, 9)) / (3 + die(16 + side, 3)), side, self.own as i32, 93);
            let (deep, wide) = (within(h, self.edge + rough * BROKE + die(side, 3)), 1 + within(h.rotate_left(13), 2 + rough));
            if far < wide { -deep * (wide - far) / wide } else { 0 }
        };
        let edge = [(l, v, 0), (r, v, 1), (a, u, 2), (b, u, 3)].map(|(far, on, side)| bit(far, on, side)).into_iter().min().unwrap_or(0);
        // What is left between them was hacked level, in two or three flat places that do not quite meet.
        let (cut, lean) = (die(20, 7) - 3, die(21, 5) - 2);
        let other = (u - (self.from[0] + self.to[0]) / 2) * 2 + (v - (self.from[1] + self.to[1]) / 2) * lean > cut * 2;
        let tilt = if other { (die(22, 3) - 1) * rough.max(1) } else { 0 } + ((die(23, 5) - 2) * (l - r) / (l + r + 1).max(1) + (die(24, 5) - 2) * (a - b) / (a + b + 1).max(1)) / 2;
        let worn = if l.smaller(r).smaller(a).smaller(b).smaller(chip) == 0 { -1 } else { 0 };
        let deep = die(8, QUARRY) + self.to[1] - v;
        let tone = (rock(deep) / 2 + die(9, 2 * UNLIKE + 1) - UNLIKE).clamp(-5, 5);
        let soft = rock(deep) < SOFT && within(hash(u / 3, v, self.own as i32, 97), 3) > 0;
        // And it has slipped: out or in, and leans.
        let slid = if self.parts > 0 { (die(30, 2 * self.parts + 1) - self.parts) * SLIPS / 2 + (die(31, 3) - 1) * self.parts * (l - r) / (l + r + 1).max(1) } else { 0 };
        Grain { high: (self.out + slid + edge + tilt + worn - soft as i32).clamp(-MORTAR - 4, OUTEST) as i8, tone: tone as i8, of: Some((self.own, self.of)) }
    }
}

/// How far gone a wall is that is cracked through, from `SEEN`, for it is that from the start, to `GAPES`, when the next blow has it down.
pub fn gapes(w: &crate::building::Weak) -> i32 { SEEN + ((1. - w.left / crate::tuning::building::WALL_STANDS).clamp(0., 1.) * (GAPES - SEEN) as f32) as i32 }
impl Facing<'_> {
    /// The same walls, some of them cracked through.
    pub fn cracked(mut self, gives: impl IntoIterator<Item = ((i32, i32), i32)>) -> Self { self.gives.extend(gives); self }
    /// How far a stone has parted from its neighbours: as far as the wall is gone, and less towards the ends of what gives.
    fn parts(&self, mid: [i32; 2], n: usize) -> i32 {
        self.gives.iter().map(|&((x, y), much)| {
            let off = [mid[0] - x * TILE - TILE / 2, mid[1] - y * TILE - TILE / 2];
            if off[n].abs() > TILE / 2 { 0 } else { much * (TILE - off[1 - n].abs()).larger(0) / TILE + (off[1 - n].abs() < TILE / 2) as i32 }
        }).max().unwrap_or(0)
    }
    /// How far the wall has sunk by now at a place along it, in grains: it went down with what it stands on, and that gives where it is earth or
    /// broken rock.
    fn sunk(&self, x: i32, y: i32) -> i32 {
        let i = |x: i32, y: i32| (y.clamp(0, self.f.h - 1) * self.f.w + x.clamp(0, self.f.w - 1)) as usize;
        let low = self.f.walls.plots[i(x.div_euclid(TILE), y.div_euclid(TILE))].lo as i32;
        // Not by the tile, but as smoothly as a wall gives.
        let gives = |x: i32, y: i32| { let l = self.ground.ground_of(x * 64 / TILE, y * 64 / TILE, low * 64 / TILE - DOWN * self.f.depth as i32); 255 - l.sound as i32 };
        let all: i32 = [-1, 0, 1].iter().flat_map(|a| [(a * WIDE, 0), (0, a * WIDE)]).map(|d| gives(x + d.0, y + d.1)).sum();
        ((all / 6 - HOLDS).max(0) * SINKS / (255 - HOLDS)).smaller(SINKS)
    }
    /// A tile of wall as somebody sees it from the open tile beside it: its grains along the plan, and row by row down from `high` for so many rows of
    /// tiles, which are counted in tiles of the world.
    pub fn seen(&mut self, x: i32, y: i32, k: usize, high: i32, rows: usize) -> Vec<Grain> {
        let mut out = vec![GAP; TILE as usize * TILE as usize * rows];
        if !self.f.walled(x, y, k) { return out; }
        let ((a, b), (n, on)) = (beyond(x, y, k), axis(k));
        let edge = [a, b][n] * TILE + if on { TILE } else { 0 };
        let start = [x, y][1 - n] * TILE;
        let top = high * TILE;
        // Where one is gone, one sees the stones that stand behind it.
        let far = edge + if on { -DEEP } else { DEEP };
        let mut bare = vec![true; out.len()];
        for (from, back) in [(edge, 0), (far, DEEP * 4)] {
            if !bare.contains(&true) { break; }
            let left = bare.clone();
            for s in self.yard.reach(a, b).to_vec() {
                if (if on { s.to[n] } else { s.from[n] }) != from { continue; }
                let Some(p) = self.f.cut(&s, &self.hung) else { continue };
                let mid = [0, 1].map(|i| (s.from[i] + s.to[i]) / 2);
                let (down, parts) = (self.sunk(mid[0], mid[1]), if self.gives.is_empty() { 0 } else { self.parts(mid, n) });
                let q = |v: f32| (v * 4. / GRAIN).round() as i32;
                // Seen from the room: the corners at its left above, right above, left below, right below; a corner's number has 1 for east, 2 for south, 4 for up.
                let chips = [(0, 4), (1, 4), (0, 0), (1, 0)].map(|(far, up)| q(p.chips[(if on { 1 } else { 0 } << n | far << (1 - n) | up) as usize]));
                let face = Face { from: [s.from[1 - n], top - s.to[2] + down], to: [s.to[1 - n], top - s.from[2] + down], out: q(p.out[k]), edge: q(p.edge), chips, way: &WAYS[self.f.walls.plots[(s.y * self.f.w + s.x) as usize].style() as usize], of: p.of, own: s.own, parts };
                for v in face.from[1].max(0)..face.to[1].smaller(rows as i32 * TILE) { for u in face.from[0].larger(start)..face.to[0].smaller(start + TILE) {
                    let i = (v * TILE + u - start) as usize;
                    if !left[i] { continue; }
                    let g = face.seen(u, v);
                    (out[i], bare[i]) = (Grain { high: g.high - back as i8, ..g }, false);
                } }
            }
        }
        out
    }
}
