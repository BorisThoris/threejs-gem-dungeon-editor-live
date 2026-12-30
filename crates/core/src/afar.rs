//! The country past the edge of the one that can be walked: the same rock going on, up into mountains north and west, and out of the sea
//! as islands east and south. It is put together from cubes of it, the coarser the further off, each of the bed that lies there. Nobody
//! gets there and nothing happens there, so only what somebody in the land can see is ever made.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::{H, SEA, W, dice, lumps, smooth};
use crate::map::{Floor, Tile};
use crate::tuning::afar::*;

/// What is seen of one cube, or of a pile of them that are alike.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crust { Rock, Turf, Snow }
/// One face: `side` as the slabs count it, 0 it looks east, 1 south, 2 west, 3 north, and 4 up. From which corner, how broad and how high, and which way
/// the slope as a whole falls, in tiles east and south for one down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Face { pub side: u8, pub at: [f32; 3], pub size: [f32; 2], pub is: Crust, /// 0 to 7, from dark to light.
    pub tone: u8, pub falls: [f32; 2] }

/// How high the ground is, in tiles over the yard's nought, anywhere outside the land.
pub fn height(seed: u32, x: i32, y: i32) -> f32 {
    let s = seed ^ 0xafa2;
    let (north, west) = ((-y) as f32, (-x) as f32);
    let ridge = |salt: u32, size: f32| 1. - (2. * lumps(s ^ salt, x, y, size) - 1.).abs();
    let crest = 0.56 * ridge(1, 88.) + 0.26 * ridge(2, 37.) + 0.12 * ridge(3, 15.) + 0.06 * ridge(4, 6.);
    // How far it is into the mountains, and there they end at the sea.
    let into = north.larger(0.).hypotenuse(west.larger(0.));
    let shore = smooth((W as f32 + 25. - x as f32) / 60.) * smooth((H as f32 + 20. - y as f32) / 60.);
    let foot = FOOT + 0.1 * into.smaller(80.) + 7. * (lumps(s ^ 5, x, y, 11.) - 0.5);
    let up = if into > 0. { (foot + PEAKS * smooth((into - 25.) / FULL) * crest * crest) * shore } else { 0. };
    // Out at sea there is only now and then something that stands out of it.
    let out = (x - W).larger(y - H).max(0) as f32;
    let isle = ISLES * smooth((out - 40.) / 60.) * (lumps(s ^ 6, x, y, 47.) - 0.66) * (0.6 + 0.8 * crest);
    up.larger(isle) + SEA - 0.5
}

struct Cell { x: i32, y: i32, size: i32, top: f32, /// The lowest of it that anybody sees.
    seen: f32 }

impl Floor {
    /// All faces of the country round this one that can be seen from somewhere in it.
    pub fn afar(&self) -> Vec<Face> {
        if self.w != W || self.h != H || !self.is_land() { return vec![]; }
        // Rings of cells, each coarser than the one within it.
        let mut cells: Vec<Cell> = vec![];
        let mut from = 0;
        for (upto, size) in RINGS {
            let ((x0, y0), (x1, y1)) = ((-upto, -upto), (W + upto, H + upto));
            for y in (y0..y1).step_by(size as usize) { for x in (x0..x1).step_by(size as usize) {
                if x >= -from && y >= -from && x < W + from && y < H + from { continue; }
                let top = height(self.seed, x + size / 2, y + size / 2);
                // As high as so many whole cubes.
                let top = SEA + ((top - SEA) / size as f32).round() * size as f32;
                if top > SEA { cells.push(Cell { x, y, size, top, seen: f32::MAX }); }
            } }
            from = upto;
        }
        for eye in self.vantages() { look(eye, &mut cells); }
        let own = |x: i32, y: i32| height(self.seed, x, y);
        let mut out = vec![];
        let tops: gem_matter::same::Found<(i32, i32), f32> = cells.iter().flat_map(|c| (0..c.size * c.size).map(move |k| ((c.x + k % c.size, c.y + k / c.size), c.top))).collect();
        for c in cells.iter().filter(|c| c.seen < c.top) {
            let s = c.size as f32;
            let mid = (c.x + c.size / 2, c.y + c.size / 2);
            let falls = [own(mid.0 - c.size, mid.1) - own(mid.0 + c.size, mid.1), own(mid.0, mid.1 - c.size) - own(mid.0, mid.1 + c.size)].map(|v| (v / (2. * s)).clamp(-1.5, 1.5));
            let steep = falls[0].hypotenuse(falls[1]);
            let line = SNOWS + 14. * (lumps(self.seed ^ 0x511, mid.0, mid.1, 17.) - 0.5);
            let of = |z: f32, down: f32| {
                let is = if z > line + 9. * steep && down < 2. * s { Crust::Snow } else if steep < 0.55 && z < TREES && down < 1.5 * s { Crust::Turf } else { Crust::Rock };
                // The beds are those of `sod`, as many of them in one as the cube is high.
                let bent = z * 0.5 + 5. * lumps(self.seed ^ 0x511 ^ 1, mid.0, mid.1, 60.);
                let tone = match is { Crust::Rock => 0.8 + 4.6 * dice(self.seed ^ 0x511 ^ 2, (bent / 1.5).floor() as i32, 0) + 1.4 * dice(self.seed ^ 0x511 ^ 3, mid.0, mid.1), _ => 2.5 + 3. * dice(self.seed ^ 0x511 ^ 4, mid.0, mid.1) };
                (is, tone as u8)
            };
            if c.top < ROOFS { let (is, tone) = of(c.top, 0.); out.push(Face { side: 4, at: [c.x as f32, c.y as f32, c.top], size: [s, s], is, tone, falls }); }
            // Its sides, over whatever is beside it, and none that look away from the land.
            for (side, there, away) in [(0u8, (c.x + c.size, mid.1), c.x >= W), (1, (mid.0, c.y + c.size), c.y >= H), (2, (c.x - 1, mid.1), c.x < 0), (3, (mid.0, c.y - 1), c.y < 0)] {
                if away { continue; }
                let foot = tops.get(&there).copied().unwrap_or(SEA).larger(c.seen);
                let foot = SEA + ((foot - SEA) / s).floor() * s;
                let mut z = foot;
                while z < c.top - 0.01 {
                    let first = of(z + s / 2., c.top - z);
                    let mut high = s;
                    while z + high < c.top - 0.01 && of(z + high + s / 2., c.top - z - high) == first { high += s; }
                    let at = match side { 0 => [c.x as f32 + s, c.y as f32, z], 1 => [c.x as f32, c.y as f32 + s, z], _ => [c.x as f32, c.y as f32, z] };
                    out.push(Face { side, at, size: [s, high], is: first.0, tone: first.1, falls });
                    z += high;
                }
            }
        }
        out
    }
    /// From where one looks: all over the land, a little higher than anybody's eyes.
    fn vantages(&self) -> Vec<[f32; 3]> {
        (0..H).step_by(LOOKS).flat_map(|y| (0..W).step_by(LOOKS).map(move |x| (x, y))).filter_map(|(x, y)| {
            // The highest place near by that one can stand on.
            (0..LOOKS as i32 * LOOKS as i32).map(|k| (x + k % LOOKS as i32, y + k / LOOKS as i32)).filter(|p| p.0 < W && p.1 < H).map(|p| (p, (p.1 * W + p.0) as usize))
                .filter(|(_, i)| self.tiles[*i].open() && self.tiles[*i] != Tile::Void).max_by(|a, b| self.ground[a.1].against(&self.ground[b.1])).map(|(p, i)| [p.0 as f32 + 0.5, p.1 as f32 + 0.5, self.ground[i] + EYES])
        }).collect()
    }
}

/// Marks what is seen of each cell from one place, going outwards: what has been met on a way hides all behind it that is no higher.
fn look(eye: [f32; 3], cells: &mut [Cell]) {
    const WAYS: usize = 720;
    let mut order: Vec<(f32, usize)> = cells.iter().enumerate().map(|(k, c)| ((c.x as f32 + c.size as f32 / 2. - eye[0]).hypotenuse(c.y as f32 + c.size as f32 / 2. - eye[1]), k)).collect();
    order.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
    let mut over = [f32::MIN; WAYS];
    for (far, k) in order {
        let c = &mut cells[k];
        let mid = (c.y as f32 + c.size as f32 / 2. - eye[1]).arctangent2(c.x as f32 + c.size as f32 / 2. - eye[0]);
        let half = (c.size as f32 * 0.5 / far).smaller(1.) * WAYS as f32 / std::f32::consts::TAU;
        let at = (mid / std::f32::consts::TAU + 1.) * WAYS as f32;
        let up = (c.top - eye[2]) / far;
        let (first, last) = ((at - half * 1.4).floor() as usize, (at + half * 1.4).ceil() as usize);
        let hid = (first..=last).map(|w| over[w % WAYS]).fold(f32::MAX, Alike::smaller);
        // One looks from between these places too, so what is only just hidden is counted as seen.
        let spare = 1.5 * c.size as f32 / far;
        if up > hid - spare { c.seen = c.seen.smaller(eye[2] + (hid - spare).larger(-9.) * far - c.size as f32); }
        // It hides only what it covers wholly.
        for w in (at - half * 0.8).ceil() as usize..=(at + half * 0.8).floor() as usize { over[w % WAYS] = over[w % WAYS].larger(up); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They stand north and west, are never so many that a slow card minds, and are the same each time.
    #[test]
    fn mountains_stand_round_the_land_and_are_not_too_many() {
        for seed in [7, 11, 40] {
            let w = crate::World::lab_land(seed);
            let from = std::time::Instant::now();
            let all = w.floor.afar();
            println!("seed {seed}: {} faces, {:.0} ms, highest {:.0}", all.len(), from.elapsed().as_secs_f32() * 1000., all.iter().map(|f| if f.side == 4 { f.at[2] } else { f.at[2] + f.size[1] }).fold(0., Alike::larger));
            assert!(all.len() < 16_000, "{}", all.len());
            let highest = |north: bool| all.iter().filter(|f| if north { f.at[1] < 0. } else { f.at[0] >= W as f32 && f.at[1] > 0. }).map(|f| f.at[2]).fold(0., Alike::larger);
            assert!(highest(true) > 40. && highest(false) < 30., "{} {}", highest(true), highest(false));
            assert!(all == w.floor.afar());
        }
    }
}
