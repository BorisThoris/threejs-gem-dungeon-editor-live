//! The shelf: what everything built or lying about is put together from. A brick, a board, a stump or a boulder is on it once, as a shape
//! with measures, a stuff and whatever holds it; and whoever sets one down gets one of its own (`Sort::one`), told by a seed and a place:
//! its own measures, lean, corners and rings, and none of them exact. It holds no picture and no floor. Where a block lies is for the
//! rule to say that lays it.
//!
//! Whole numbers only, in quarters of a grain, for the rules ask here too and have to hear the same on every machine. What it says of a
//! grain it says of those inside as well: whoever cuts one finds the same rings and beds go on.

use crate::same::Alike;
use crate::Stuff;

/// Quarters to a grain, in which all measures are.
pub const PART: i32 = 4;
/// Whoever lays one in a bed has cut it to fit: it is no more than so much short of what is there for it, however far one lying loose may be off.
pub const SNUG: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort { Brick, Tile, Flag, Board, Beam, Step, Drum, Stump, Boulder, Cobble }
/// How it is cut: with six sides, turned about an upright line, or not at all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form { Square, Round, Lump }
/// What keeps it where it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held { Mortar, Nails, Weight }

/// One prototype. The first of its measures is its length, the last its height.
pub struct Block { pub form: Form, pub of: Stuff, pub held: Held, pub size: [i32; 3], /// How far each of them may be off, either way. In a bed it is only ever less.
    pub strays: [i32; 3], /// How far one end of its top may be over the other, how much may be off a corner, and how far round its edges are.
    pub leans: i32, pub corner: i32, pub edge: i32, /// What a bed has to have over at the least, for the joint.
    pub joint: i32 }

impl Sort {
    pub const ALL: [Sort; 10] = [Sort::Brick, Sort::Tile, Sort::Flag, Sort::Board, Sort::Beam, Sort::Step, Sort::Drum, Sort::Stump, Sort::Boulder, Sort::Cobble];
    pub const fn row(self) -> Block {
        use Held::*;
        const fn cut(of: Stuff, held: Held, size: [i32; 3], strays: [i32; 3], (leans, corner, edge, joint): (i32, i32, i32, i32)) -> Block { Block { form: Form::Square, of, held, size, strays, leans, corner, edge, joint } }
        match self {
            Sort::Brick => cut(Stuff::Brick, Mortar, [36, 24, 16], [3, 2, 2], (1, 5, 2, 1)),
            Sort::Tile => cut(Stuff::Brick, Mortar, [48, 48, 8], [2, 2, 1], (1, 4, 1, 1)),
            Sort::Flag => cut(Stuff::Stone, Weight, [96, 72, 18], [24, 16, 5], (2, 12, 3, 2)),
            Sort::Board => cut(Stuff::Wood, Nails, [288, 34, 8], [40, 6, 1], (1, 2, 1, 1)),
            Sort::Beam => cut(Stuff::Wood, Weight, [480, 32, 20], [60, 3, 3], (2, 4, 2, 1)),
            Sort::Step => cut(Stuff::Stone, Weight, [136, 48, 24], [24, 4, 3], (1, 9, 4, 1)),
            Sort::Drum => Block { form: Form::Round, ..cut(Stuff::Stone, Weight, [52, 52, 40], [2, 2, 5], (1, 0, 2, 1)) },
            Sort::Stump => Block { form: Form::Round, ..cut(Stuff::Wood, Weight, [64, 64, 44], [14, 14, 12], (6, 0, 2, 0)) },
            Sort::Boulder => Block { form: Form::Lump, ..cut(Stuff::Stone, Weight, [150, 120, 96], [50, 40, 32], (0, 0, 0, 0)) },
            Sort::Cobble => Block { form: Form::Lump, ..cut(Stuff::Stone, Weight, [44, 38, 24], [10, 9, 5], (0, 0, 0, 1)) },
        }
    }
    /// The one that is at a place, of which the number is the seed's. In `room`, the bed that somebody laid out for it, it is as large as that leaves it.
    pub fn one(self, seed: u32, at: [i32; 3], room: Option<[i32; 3]>) -> One {
        let own = hash(at[0], at[1], at[2], seed ^ (self as u32) << 27);
        let (row, die) = (self.row(), |k: i32, n: i32| die(own, k, n));
        // Never as it is written: a little more or a little less.
        let off = |k: usize| 1 + die(k as i32, if room.is_some() { row.strays[k].smaller(SNUG) } else { row.strays[k] });
        let size = [0, 1, 2].map(|k| match room { Some(r) => (r[k] - row.joint - off(k) + 1).larger(PART.smaller(r[k])), None => if die(3 + k as i32, 2) == 0 { row.size[k] + off(k) } else { row.size[k] - off(k) } });
        // As much off a small one as looks right on it.
        let most = row.corner.smaller(size[0].smaller(size[1]) / 3);
        One { sort: self, own, size, lean: [6, 7].map(|k| die(k, 2 * row.leans + 1) - row.leans), corners: [0, 1, 2, 3].map(|c| die(8 + c, most + 1)), edge: die(12, row.edge + 1) }
    }
}

/// One of them. Places in it are counted in grains, from its first corner; the first of its corners is there, the next further along, and the last two beyond them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct One { pub sort: Sort, /// A number for whatever else is its own.
    pub own: u32, pub size: [i32; 3], pub lean: [i32; 2], pub corners: [i32; 4], pub edge: i32 }
impl One {
    /// From how low to how high it goes there, in quarters. None: it is not there at all.
    pub fn column(&self, u: i32, v: i32) -> Option<(i32, i32)> {
        let [w, d, h] = self.size;
        let (x, y) = (u * PART + PART / 2, v * PART + PART / 2);
        let tilt = (self.lean[0] * (2 * x - w)).div_euclid(2 * w.max(1)) + (self.lean[1] * (2 * y - d)).div_euclid(2 * d.max(1));
        let (lo, hi) = match self.sort.row().form {
            Form::Square => {
                let (l, r, n, s) = (x, w - x, y, d - y);
                let near = l.smaller(r).smaller(n).smaller(s);
                if near <= 0 { return None; }
                // A corner goes slanting down, and an edge is a little round.
                let off = self.corners[(l > r) as usize + 2 * (n > s) as usize] - l.smaller(r) - n.smaller(s) + PART;
                (0, h + tilt - off.max(0) * 2 - (self.edge - near + 1).max(0))
            }
            Form::Round => {
                // Not quite a circle: long one way, and which way that is, is its own.
                let (a, b) = (2 * x - w, 2 * y - d);
                let (long, half) = (a * a + b * b, w.smaller(d));
                let bent = ((self.die(20, 5) - 2) * (a * a - b * b) + (self.die(21, 5) - 2) * 2 * a * b) / long.max(1);
                let rim = half - bent.abs() - long.isqrt();
                if rim <= 0 { return None; }
                (0, h + tilt - (2 * self.edge - rim + 1).max(0) / 2)
            }
            Form::Lump => {
                // Round, and then something broke off it here and there.
                let (a, b) = ((2 * x - w) * 256 / w.max(1), (2 * y - d) * 256 / d.max(1));
                let left = 256 * 256 - a * a - b * b;
                if left <= 0 { return None; }
                let mut up = left.isqrt();
                for k in 0..FACETS {
                    let (p, q) = (self.die(30 + 3 * k, 257) - 128, self.die(31 + 3 * k, 257) - 128);
                    up = up.smaller(200 + self.die(32 + 3 * k, 90) - (p * a + q * b) / 256);
                }
                if up <= 0 { return None; }
                (h / 3 - up * h / 3 / 256, h / 3 + up * (h - h / 3) / 256)
            }
        };
        (hi > lo).then_some((lo, hi))
    }
    /// Whether a grain of it is there.
    pub fn holds(&self, p: [i32; 3]) -> bool { let z = p[2] * PART + PART / 2; self.column(p[0], p[1]).is_some_and(|c| (c.0..c.1).contains(&z)) }
    /// How light its stuff is at a place in it, in quarters of a step, by how it grew, was laid down or was fired. It goes on inside as it is on the face.
    pub fn tone(&self, p: [i32; 3]) -> i32 {
        match self.sort.row().of {
            Stuff::Wood => self.rings(p).0,
            Stuff::Brick => {
                // Pale where the fire got at it, dark within, and full of grit.
                let deep = (0..3).map(|k| (p[k] * PART).smaller(self.size[k] - p[k] * PART)).min().unwrap_or(0) / PART;
                self.die(40, 7) - 3 - deep.min(2) + (die(hash(p[0], p[1], p[2], self.own), 0, 12) == 0) as i32 * -3
            }
            _ => bedded(self.die(41, 4096) + p[2] + ((self.die(42, 9) - 4) * p[0] + (self.die(43, 9) - 4) * p[1]) / 16, BEDS.0, BEDS.1, BEDS.2),
        }
    }
    /// Whether its wood is hard there, and stands up where feet have rubbed what is soft beside it: what grew late in a year, and knots.
    pub fn hard(&self, p: [i32; 3]) -> bool { self.rings(p).1 }
    /// The years of the tree it was cut from: how far from its pith a grain grew. A trunk gets thinner upwards, so along a board one goes from year to year;
    /// and round a branch they give way.
    fn rings(&self, [u, v, z]: [i32; 3]) -> (i32, bool) {
        let round = self.sort.row().form == Form::Round;
        let (x, y, z) = (u * PART, v * PART + PART / 2, z * PART);
        let [_, d, h] = self.size;
        // A stump stands about it; whatever was sawn lies somewhere beside it, and mostly under or over it.
        let (a, b, up) = if round { (x + PART / 2 - self.size[0] / 2 - self.die(50, 9) + 4, y - d / 2 - self.die(51, 9) + 4, z) } else { (y - d / 2 - self.die(50, 2 * d) + d, z - h - 8 - self.die(51, 72), x) };
        let mut far = (a * a + b * b).isqrt() + up * (2 + self.die(52, 5)) / 32 + bent(up, 96, self.own ^ 0x61) + if round { bent(a, 24, self.own ^ 0x62) } else { 0 };
        if !round { for k in 0..self.die(53, KNOTS + 1) {
            let (kx, ky, r) = (self.die(60 + 3 * k, self.size[0].max(1)), self.die(61 + 3 * k, d.max(1)), 5 + self.die(62 + 3 * k, 5));
            let off = ((x - kx) * (x - kx) / 3 + (y - ky) * (y - ky)).isqrt();
            if off < r { return (-5 + (off % 5 == 4) as i32 * 2, true); }
            far += (3 * r - off).max(0) / 2;
        } }
        let year = far.div_euclid(YEAR);
        // What grew late in it is dark and hard, in some more than in others.
        let own = hash(year, 0, 0, self.own);
        let late = far.rem_euclid(YEAR) >= YEAR - 2 - die(own, 1, 3);
        (self.die(54, 6) - 2 + if late { -1 - die(own, 3, 2) } else { die(own, 2, 2) }, late)
    }
    fn die(&self, k: i32, n: i32) -> i32 { die(self.own, k, n) }
}

/// How often a boulder was broken, how many branches a board has at the most, how much a tree grows in a year, and how thick beds of rock are, and how unlike.
const FACETS: i32 = 6;
const KNOTS: i32 = 2;
const YEAR: i32 = 11;
const BEDS: (i32, i32, i32) = (5, 17, 4);

fn hash(a: i32, b: i32, c: i32, salt: u32) -> u32 {
    let mut x = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77).rotate_left(9) ^ (c as u32).wrapping_mul(0xc2b2_ae3d).rotate_left(17) ^ salt.wrapping_mul(0x27d4_eb2f);
    x = (x ^ x >> 15).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ x >> 12).wrapping_mul(0x297a_2d39);
    x ^ x >> 15
}
/// A number for something of its own, from 0 to under `n`.
fn die(own: u32, k: i32, n: i32) -> i32 { (((hash(own as i32, k, 0, 88) >> 8) as u64 * n.max(0) as u64) >> 24) as i32 }
/// A line that wanders, by up to six quarters either way, from one place to the next so far off.
fn bent(at: i32, far: i32, salt: u32) -> i32 {
    let (k, r) = (at.div_euclid(far), at.rem_euclid(far));
    let end = |k: i32| die(hash(k, 0, 0, salt), 0, 13) - 6;
    (end(k) * (far - r) + end(k + 1) * r).div_euclid(far)
}
/// Rock lies in the quarry in beds, dark ones and light ones, thin and thick: how light it is so many grains down, as many quarters of a step to either side as `unlike`.
pub fn bedded(deep: i32, thin: i32, thick: i32, unlike: i32) -> i32 {
    let bed = |tall: i32, salt: u32| {
        let (k, r) = (deep.div_euclid(tall), deep.rem_euclid(tall));
        let end = |k: i32| (((hash(k, 0, 0, salt) >> 8) as u64 * (2 * unlike + 1) as u64) >> 24) as i32 - unlike;
        (end(k) * (tall - r) + end(k + 1) * r) / tall
    };
    (bed(thin, 0x71) + bed(thick, 0x72)).div_euclid(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn many(s: Sort) -> Vec<One> { (0..40).flat_map(|y| (0..40).map(move |x| s.one(7, [x * 9, y * 4, 0], None))).collect() }
    #[test]
    fn no_two_of_a_sort_are_alike_and_none_is_exact() {
        for s in Sort::ALL {
            let (all, row) = (many(s), s.row());
            for o in &all { for k in 0..3 { let off = (o.size[k] - row.size[k]).abs(); assert!(off >= 1 && off <= row.strays[k], "{s:?} {o:?}"); } }
            // As they are seen, and not by their numbers alone.
            let seen: HashSet<Vec<Option<(i32, i32, i32)>>> = all.iter().take(400).map(|o| (0..o.size[1] / PART + 1).flat_map(|v| (0..o.size[0] / PART + 1).map(move |u| (u, v))).map(|(u, v)| o.column(u, v).map(|c| (c.0, c.1, o.tone([u, v, c.1 / PART])))).collect()).collect();
            assert_eq!(seen.len(), 400, "{s:?}");
        }
    }
    #[test]
    fn the_same_seed_and_place_give_the_same_one() {
        for s in Sort::ALL {
            assert_eq!(s.one(3, [5, 6, 7], None), s.one(3, [5, 6, 7], None));
            assert!(s.one(3, [5, 6, 7], None) != s.one(4, [5, 6, 7], None) && s.one(3, [5, 6, 7], None) != s.one(3, [5, 7, 7], None));
        }
    }
    #[test]
    fn one_in_a_bed_fits_it() {
        for s in Sort::ALL { for n in 0..500 {
            let (row, own) = (s.row(), hash(n, 1, 0, 9));
            let room = row.size.map(|k| k + (own % 9) as i32);
            let one = s.one(7, [n, 0, 0], Some(room));
            for k in 0..3 { let less = room[k] - one.size[k]; assert!(less >= row.joint && less < row.joint + SNUG, "{one:?} in {room:?}"); }
        } }
    }
    #[test]
    fn each_is_one_whole_thing_of_grains() {
        for s in Sort::ALL { for o in many(s).into_iter().step_by(97) {
            let n = o.size.map(|k| k / PART + 2);
            let grains: HashSet<[i32; 3]> = (0..n[2]).flat_map(|z| (0..n[1]).flat_map(move |v| (0..n[0]).map(move |u| [u, v, z]))).filter(|p| o.holds(*p)).collect();
            let mut next = vec![*grains.iter().min().unwrap()];
            let mut had: HashSet<[i32; 3]> = next.iter().copied().collect();
            while let Some(p) = next.pop() { for (k, d) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] { let mut q = p; q[k] += d; if grains.contains(&q) && had.insert(q) { next.push(q); } } }
            // Nothing of it hangs in the air beside it, and it fills a good part of its measures.
            assert_eq!(had.len(), grains.len(), "{o:?}");
            assert!(grains.len() as i32 * PART.pow(3) * 10 > o.size.iter().product::<i32>() * 3, "{o:?}: {}", grains.len());
        } }
    }
    #[test]
    fn a_board_has_rings_that_run_along_it_and_a_stump_has_them_round() {
        let boards = many(Sort::Board);
        // From one grain to the next it changes more often across than along.
        let (mut along, mut across) = (0, 0);
        for o in boards.iter().step_by(31) { for v in 1..6 { for u in 1..50 { along += (o.tone([u, v, 1]) != o.tone([u + 1, v, 1])) as i32; across += (o.tone([u, v, 1]) != o.tone([u, v + 1, 1])) as i32; } } }
        assert!(across * 2 > along * 3, "{across} across, {along} along");
        let s = many(Sort::Stump)[0];
        let line: HashSet<i32> = (0..s.size[0] / PART).map(|u| s.tone([u, s.size[1] / PART / 2, 3])).collect();
        assert!(line.len() > 2);
    }
}
