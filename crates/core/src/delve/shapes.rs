//! The ground cut out of rock and what the room needs to do its work.

use gem_matter::same::Alike;
use crate::place::{Purpose, Shape};
use crate::rng::Rng;

/// Walls:  `#` wall (a doorway may go here)   `X` wall that stays whole
///         hung on a wall beside floor (drawn on the north one; the whole drawing may be turned): `i` torch  `b` banner  `s` shelf  `?` writing  `!` vein  `@` the stair
/// Ground: `.` floor   `:` floor nothing may clutter   `~` water
/// Solids: `P` pillar  `Y` pillar in water  `B` barrel  `C` crate  `U` urn  `S` statue  `T` table  `F` brazier
/// Litter: `,` rubble  `w` web  `x` bones  `m` mushroom       Traps: `^` spikes  `d` dart  `o` flagstone
/// Chances, which the floor's budget may or may not take up:
///         `$` gem  `c` chest  `Z` sleeper  `R` rat  `M` moth  `V` bats  `t` toad (in water)  `E` sentry
/// Parts:  `1` way in  `K` the Keeper  `H` font  `L` lectern  `p` plate  `O` plinth  `G` shop stand  `&` shopkeeper
#[derive(Clone, Debug)]
pub struct Grid { pub name: &'static str, pub w: i32, pub h: i32, pub c: Vec<u8>, /// Things to hang wherever a wall turns out to have room.
    pub hang: Vec<u8>, pub shape: Shape, pub purpose: Purpose }

/// Somewhere a doorway fits: its north-west tile, which side of the room (0 east, 1 south, 2 west, 3 north), and how poor a choice it is.
#[derive(Clone, Copy, Debug)]
pub struct Slot { pub x: i32, pub y: i32, pub side: usize, pub cost: f32 }

pub fn is_wall(c: u8) -> bool { matches!(c, b'#' | b'X' | b'i' | b'b' | b's' | b'?' | b'!' | b'@') }
/// A doorway may move what hangs on a wall, but the stair and its jambs have to stay.
pub(super) fn may_open(c: u8) -> bool { is_wall(c) && !matches!(c, b'X' | b'@') }
pub fn is_hung(c: u8) -> bool { is_wall(c) && !matches!(c, b'#' | b'X') }
pub fn is_wet(c: u8) -> bool { matches!(c, b'~' | b't' | b'Y') }
pub fn stands(c: u8) -> bool { matches!(c, b'P' | b'Y' | b'B' | b'C' | b'U' | b'S' | b'T' | b'F' | b'H' | b'L' | b'O' | b'G' | b'&' | b'c') }

impl Grid {
    fn new(name: &'static str, w: i32, h: i32, fill: u8) -> Grid {
        let mut g = Grid { name, w, h, c: vec![b'#'; (w * h) as usize], hang: vec![], shape: Shape::Chamber, purpose: Purpose::Any };
        for y in 1..h - 1 { for x in 1..w - 1 { g.put(x, y, fill); } }
        g
    }
    /// All rock, to be dug out.
    pub fn solid(name: &'static str, shape: Shape, w: i32, h: i32) -> Grid { Grid { name, w, h, c: vec![b'#'; (w * h) as usize], hang: vec![], shape, purpose: Purpose::Any } }
    /// Fills a rectangle: its corner, and how much each way. The outer wall stays whatever is asked.
    pub fn fill(&mut self, (x0, y0, w, h): (i32, i32, i32, i32), c: u8) { for y in y0.max(1)..(y0 + h).smaller(self.h - 1) { for x in x0.max(1)..(x0 + w).smaller(self.w - 1) { self.put(x, y, c); } } }
    pub fn dig(&mut self, r: (i32, i32, i32, i32)) { self.fill(r, b'.'); }
    /// Of ground in several pieces, only the biggest is kept.
    pub fn keep_largest(&mut self) {
        let mut piece = vec![0usize; self.c.len()];
        let mut sizes = vec![0];
        for i in 0..self.c.len() {
            if is_wall(self.c[i]) || piece[i] > 0 { continue; }
            let id = sizes.len();
            let mut q = vec![i];
            piece[i] = id;
            let mut n = 0;
            while let Some(i) = q.pop() { n += 1; for d in [1, -1, self.w, -self.w] { let j = (i as i32 + d) as usize; if !is_wall(self.c[j]) && piece[j] == 0 { piece[j] = id; q.push(j); } } }
            sizes.push(n);
        }
        let best = (1..sizes.len()).max_by_key(|&k| sizes[k]).unwrap_or(0);
        for i in 0..self.c.len() { if piece[i] != best { self.c[i] = b'#'; } }
    }
    pub fn at(&self, x: i32, y: i32) -> u8 { if x < 0 || y < 0 || x >= self.w || y >= self.h { b'#' } else { self.c[(y * self.w + x) as usize] } }
    pub fn put(&mut self, x: i32, y: i32, c: u8) { let i = (y * self.w + x) as usize; self.c[i] = c; }
    pub fn count(&self, c: u8) -> usize { self.c.iter().filter(|&&k| k == c).count() }

    pub fn mirrored(mut self) -> Grid { for row in self.c.chunks_mut(self.w as usize) { row.reverse(); } self }
    fn flipped(mut self) -> Grid { self.c = self.c.chunks(self.w as usize).rev().flatten().copied().collect(); self }
    pub fn turned(mut self) -> Grid {
        self.c = (0..self.w).flat_map(|y| (0..self.h).map(move |x| (y, x))).map(|(y, x)| self.at(y, x)).collect();
        (self.w, self.h) = (self.h, self.w);
        self
    }
    pub fn varied(self, rng: &mut Rng) -> Grid {
        let mut g = if rng.chance(0.5) { self.mirrored() } else { self };
        if rng.chance(0.5) { g = g.flipped(); }
        if g.w < 18 && rng.chance(0.5) { g = g.turned(); }
        g
    }

    /// Every place a doorway may stand: two whole tiles of wall, and clear ground inside to see and step into.
    pub fn slots(&self) -> Vec<Slot> {
        let clear = |x, y| matches!(self.at(x, y), b'.' | b':' | b',' | b'w' | b'x' | b'm' | b'R' | b'~');
        let mut out = vec![];
        for (side, len) in [(0, self.h), (1, self.w), (2, self.h), (3, self.w)] {
            for k in 1..len - 2 {
                // `d` tiles into the room from the doorway's tile `s`.
                let tile = |s: i32, d: i32| match side { 0 => (self.w - 1 - d, k + s), 1 => (k + s, self.h - 1 - d), 2 => (d, k + s), _ => (k + s, d) };
                let get = |s, d| { let (x, y) = tile(s, d); self.at(x, y) };
                let ok = |s, d| { let (x, y) = tile(s, d); clear(x, y) };
                if (0..2).any(|s| !may_open(get(s, 0))) || !ok(0, 1) || !ok(1, 1) || !(ok(0, 2) || ok(1, 2)) { continue; }
                let mut cost = ((2 * k + 2 - len) as f32).abs() * 0.15;
                if !(ok(0, 2) && ok(1, 2)) { cost += 5.; }
                for s in 0..2 {
                    if get(s, 1) == b'~' { cost += 3.; }
                    if get(s, 0) == b'i' { cost += 5.; } else if is_hung(get(s, 0)) { cost += 1.; }
                }
                // Something worth wanting, straight ahead.
                if (3..12).any(|d| (0..2).any(|s| matches!(get(s, d), b'$' | b'c' | b'@' | b'H'))) { cost -= 2.; }
                let (x, y) = tile(0, 0);
                out.push(Slot { x, y, side, cost });
            }
        }
        out
    }

    /// Can feet get from anywhere to anywhere?
    pub fn whole(&self) -> bool {
        let open = |i: usize| !is_wall(self.c[i]) && !stands(self.c[i]);
        let Some(first) = (0..self.c.len()).find(|&i| open(i)) else { return false };
        let mut seen = vec![false; self.c.len()];
        seen[first] = true;
        let mut q = vec![first];
        while let Some(i) = q.pop() { for d in [1, -1, self.w, -self.w] { let n = (i as i32 + d) as usize; if open(n) && !seen[n] { seen[n] = true; q.push(n); } } }
        (0..self.c.len()).all(|i| seen[i] || !open(i))
    }
}

impl Grid {
    /// Cut down to what is open, with one ring of wall.
    pub fn trimmed(self) -> Grid {
        let open: Vec<(i32, i32)> = (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).filter(|&(x, y)| !is_wall(self.at(x, y))).collect();
        let (x0, x1) = (open.iter().map(|p| p.0).min().unwrap_or(1), open.iter().map(|p| p.0).max().unwrap_or(1));
        let (y0, y1) = (open.iter().map(|p| p.1).min().unwrap_or(1), open.iter().map(|p| p.1).max().unwrap_or(1));
        let mut g = Grid::new(self.name, x1 - x0 + 3, y1 - y0 + 3, b'.');
        (g.shape, g.purpose) = (self.shape, self.purpose);
        for y in 1..g.h - 1 { for x in 1..g.w - 1 { g.put(x, y, self.at(x0 + x - 1, y0 + y - 1)); } }
        g
    }
}
