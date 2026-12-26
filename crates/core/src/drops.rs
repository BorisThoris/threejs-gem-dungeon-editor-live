//! What comes down out of the clouds, drop by drop and flake by flake. Each of them has a spot it lands on, and is on its way there
//! from its cloud, slanted by the wind: so what is seen to fall falls where the rules have it rain (`Clouds::falls_at`), and nowhere
//! else, and lands on what lies uppermost there, a roof as well as the ground.
//!
//! None of them is kept. Where they are follows from the spot, the weather and the clock, so whoever asks twice is told the same,
//! and asking changes nothing.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::sky::dice;
use crate::state::*;
use crate::tuning::drops::*;
use gem_matter::GRAIN;

/// One of them: where it is, and how it goes, in tiles a second; and if it has landed, how long ago, in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Falling { pub at: (f32, f32, f32), pub goes: (f32, f32, f32), pub down: Option<f32> }

// A drop samples its landing site and its current position. Nearby samples
// share the four terrain corners. Collisions in this small cache only cost
// another lookup. Nothing survives a query, including roof or deck changes.
struct Surface([(usize, [f32; 4]); 128]);

impl Surface {
    fn new() -> Self { Self([(usize::MAX, [0.; 4]); 128]) }
    fn top(&mut self, w: &World, x: f32, y: f32) -> f32 {
        let f = &w.floor;
        let i = f.idx(x, y);
        let mut top = if let Some(z) = f.outside(i).or_else(|| f.water_at(i)) { z }
            else if f.slopes(i) {
                let entry = &mut self.0[i % 128];
                if entry.0 != i { *entry = (i, f.corners(x as i32, y as i32)); }
                let (u, v) = (x.fract(), y.fract());
                crate::land::rise(entry.1, u, v) + f.heaps.over(i, u, v)
            } else { f.ground_at(x, y) };
        if let Some(k) = f.deck_over(i) { top = top.larger(f.deck_faces(k).1); }
        if let Some(r) = w.streams.at(f, x, y) { top = top.larger(r.z); }
        top
    }
}

impl World {
    /// Whatever is in the air round a point, `ahead` seconds from now.
    pub fn drops(&self, x: f32, y: f32, ahead: f32, mut each: impl FnMut(Falling)) {
        if !self.sky.on || self.clouds.shed <= 0. { return; }
        let snows = self.sky.snows();
        let k = if snows { &FLAKES } else { &RAIN };
        let round = (HIGH / k.speed + k.lies) as f64;
        let clock = self.sky.clock + self.sky.ahead + ahead as f64;
        let n = REACH;
        let mut surface = Surface::new();
        for ty in y as i32 - n..=y as i32 + n { for tx in x as i32 - n..=x as i32 + n {
            let (mx, my) = (tx as f32 + 0.5, ty as f32 + 0.5);
            if tx < 0 || ty < 0 || tx >= self.floor.w || ty >= self.floor.h || (mx - x) * (mx - x) + (my - y) * (my - y) > (n * n) as f32 { continue; }
            let (tile, blows) = ((ty * self.floor.w + tx) as u32, self.sky.wind * self.sky.gust(mx, my) * k.blown);
            for i in 0..k.many {
                let own = tile.wrapping_mul(k.many).wrapping_add(i);
                let t = clock / round + dice(self.sky.seed, own, 81) as f64;
                let turn = t.floor() as u32;
                let (lx, ly) = (tx as f32 + dice(self.sky.seed ^ turn, own, 83), ty as f32 + dice(self.sky.seed ^ turn, own, 84));
                if dice(self.sky.seed ^ turn, own, 82) >= self.clouds.falls_at(lx, ly) { continue; }
                let (top, left) = (surface.top(self, lx, ly), HIGH / k.speed - (t.fract() * round) as f32);
                if left <= 0. { each(Falling { at: (lx, ly, top), goes: (0., 0., 0.), down: Some(-left) }); continue; }
                let goes = (self.sky.blows.0 * blows, self.sky.blows.1 * blows, -k.speed);
                // What is light does not come straight, but it comes to where it was going.
                let sways = if snows { k.sways * (left * 2.2 + own as f32).sine() * left.smaller(1.) } else { 0. };
                let at = (lx - goes.0 * left - self.sky.blows.1 * sways, ly - goes.1 * left + self.sky.blows.0 * sways, top + k.speed * left);
                // On its way it goes through nothing: another was in its place.
                // Past the edge of the land there is nothing to go through.
                let past = at.0 < 0. || at.1 < 0. || at.0 >= self.floor.w as f32 || at.1 >= self.floor.h as f32;
                if past || at.2 > surface.top(self, at.0, at.1) + GRAIN { each(Falling { at, goes, down: None }); }
            }
        } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::Weather;
    fn under(rain: f32, snow: f32, warm: f32) -> World {
        let mut w = World::lab_glade(3, Weather { hour: 12., cloud: 1., rain, snow, mist: 0., wind: 3., warm });
        for _ in 0..600 { w.step(&Input::default()); }
        w
    }
    #[test]
    fn it_is_seen_to_fall_only_where_it_does_and_never_inside_a_roof() {
        for (rain, snow, warm) in [(0.8, 0., 12.), (0., 0.8, -5.)] {
            let w = under(rain, snow, warm);
            let (mut falling, mut landed) = (0, 0);
            let mut surface = Surface::new();
            w.drops(18., 16., 0., |d| {
                let (x, y, z) = d.at;
                if x >= 0. && y >= 0. && x < w.floor.w as f32 && y < w.floor.h as f32 {
                    assert!(z >= surface.top(&w, x, y) - 1e-3, "{d:?} is in something");
                }
                if d.down.is_some() { landed += 1; assert!(w.clouds.falls_at(x, y) > 0., "{d:?} fell from no cloud"); } else { falling += 1; }
            });
            println!("{warm}: {falling} in the air, {landed} landed");
            assert!(falling > 100 && landed > 0);
        }
    }
    #[test]
    fn the_same_drop_finds_the_roof_and_then_the_newly_exposed_ground() {
        for (rain, snow, warm) in [(1., 0., 12.), (0., 1., -5.)] {
            let mut w = under(rain, snow, warm);
            let mut contact = None;
            let mut count = 0;
            w.drops(18., 16., 0., |d| {
                count += 1;
                let (x, y, z) = d.at;
                if d.down.is_some() && w.floor.under_sky(x, y) && w.floor.tile(x, y) == crate::map::Tile::Floor {
                    assert_eq!(z, w.floor.ground_at(x, y));
                    contact = Some((x, y, z));
                }
            });
            assert!(count <= TILES * if snow > 0. { FLAKES.many } else { RAIN.many } as usize);
            let (x, y, ground) = contact.unwrap();
            let at = |w: &World| {
                let mut hit = None;
                w.drops(18., 16., 0., |d| if (d.at.0, d.at.1) == (x, y) { hit = Some(d.at.2); });
                hit.unwrap()
            };
            let i = w.floor.idx(x, y);
            w.floor.ceil[i] = ground + 3.;
            w.floor.over[i] = ground + 3.5;
            assert_eq!(at(&w), w.floor.over[i]);
            w.floor.ceil[i] = crate::land::SKY;
            assert_eq!(at(&w), ground);
            w.floor.lay_boards(x as i32, y as i32, ground + 2., 1);
            assert_eq!(at(&w), ground + 2.);
        }
    }
    /// It comes from as far as the wind blows it, and that may be from past the edge.
    #[test]
    fn at_the_edge_of_the_land_it_falls_as_anywhere() {
        let mut w = under(0., 0.8, -5.);
        for blows in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
            w.sky.blows = blows;
            for (x, y) in [(0.5, 0.5), (w.floor.w as f32 - 0.5, 0.5), (0.5, w.floor.h as f32 - 0.5), (w.floor.w as f32 - 0.5, w.floor.h as f32 - 0.5)] {
                let mut all = 0;
                w.drops(x, y, 0., |d| { all += 1; assert!([d.at.0, d.at.1, d.at.2].iter().all(|v| v.is_finite())); });
                assert!(all > 100, "{all} about {x} {y} with the wind to {blows:?}");
            }
        }
    }
    #[test]
    fn a_dry_sky_lets_nothing_fall() { under(0., 0., 12.).drops(18., 16., 0., |d| panic!("{d:?} out of nothing")); }
}
