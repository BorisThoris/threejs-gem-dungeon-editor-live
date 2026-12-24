//! What is always there under the open sky, from where it comes: the wind as strong as it blows on whoever listens, leaves and
//! grass on either hand as each gust gets to them, and crickets in the grass, who stop round anybody that moves.

use crate::held::{Level, OFF};
use gem_core::map::Floor;
use gem_core::{World, props::stance};
use gem_matter::green;

/// This many tiles a second is as hard as it is heard to blow.
const HARD: f32 = 7.;
/// Tiles at which a tree, and a tile of grass, is half as loud.
const TREE: f32 = 5.;
const GRASS: f32 = 2.5;
/// How much of a tree's rustle a tile of high grass makes.
const BLADES: f32 = 0.22;
/// How many tiles behind a wall is still out of the wind, and how much of it a wall right there takes.
const LEE: i32 = 5;
const SHELTER: f32 = 0.6;
/// How loud all that rustles is, and all that chirps.
const RUSTLE: f32 = 0.2;
const CHIRPS: f32 = 0.045;
/// A cricket is silent this near to somebody who goes about; round whoever stands still they begin again, nearer and nearer.
const STOPS: f32 = 3.;
const ROUND: (f32, f32, f32) = (5.5, 1.5, 12.);

#[derive(Clone, Copy, Debug, Default)]
pub struct Outside { /// How hard it blows on whoever listens, 0 to about 1.
    pub wind: f32, /// Leaves on the left and on the right. x: how high they sound, 0 needles .. 1 grass.
    pub leaves: [Level; 2], /// x: chirps a second.
    pub crickets: Level, /// Seconds that whoever listens has stood still.
    still: f32, asks: f32 }

fn over(a: f32, b: f32, x: f32) -> f32 { ((x - a) / (b - a)).clamp(0., 1.) }
/// Which ear a thing is at, -1 to 1.
fn side(w: &World, yaw: f32, x: f32, y: f32) -> (f32, f32) {
    let (dx, dy) = (x - w.player.x, y - w.player.y);
    let d = dx.hypot(dy);
    ((dy * yaw.cos() - dx * yaw.sin()) / (d + 0.5), d)
}
/// What is left of the wind behind whatever stands up against it.
fn lee(f: &Floor, x: f32, y: f32, from: (f32, f32)) -> f32 {
    let n = (1..=LEE).find(|n| { let i = f.idx(x - from.0 * *n as f32, y - from.1 * *n as f32); !f.tiles[i].open() });
    n.map_or(1., |n| 1. - SHELTER * (1. - (n - 1) as f32 / LEE as f32))
}

/// Several of a kind as one: their power together, and the middle of where they are.
#[derive(Clone, Copy, Default)]
struct Sum { power: f32, pan: f32, x: f32 }
impl Sum {
    fn add(&mut self, gain: f32, pan: f32, x: f32) { let p = gain * gain; self.power += p; self.pan += p * pan; self.x += p * x; }
    fn level(self, gain: f32) -> Level { if self.power < 1e-7 { return OFF; } Level { gain: gain * self.power.sqrt(), pan: self.pan / self.power, cut: 20000., x: self.x / self.power } }
}

impl Outside {
    /// Ten times a second is often enough: a gust takes longer to go by.
    pub fn attend(&mut self, w: &World, yaw: f32, dt: f32) {
        let (p, sky) = (&w.player, &w.sky);
        self.still = if (p.x - p.px).hypot(p.y - p.py) > 1e-3 { 0. } else { self.still + dt };
        self.asks -= dt;
        if self.asks > 0. { return; }
        self.asks = 0.1;
        let hard = (sky.wind / HARD).clamp(0., 1.);
        self.wind = hard * sky.gust(p.x, p.y).max(0.) * lee(&w.floor, p.x, p.y, sky.blows);
        let mut sums = [Sum::default(); 2];
        // As hard again is more than twice as loud: still leaves say nothing.
        let mut rustle = |x: f32, y: f32, much: f32, half: f32, high: f32| {
            let (pan, d) = side(w, yaw, x, y);
            let blows = (hard * sky.gust(x, y).max(0.)).powf(1.4);
            // Straight ahead is on both hands.
            for (s, share) in sums.iter_mut().zip([0.5 - 0.5 * pan, 0.5 + 0.5 * pan]) { s.add(much * blows * share.sqrt() / (1. + (d / half).powi(2)), pan, high); }
        };
        for t in w.floor.things.iter().filter(|t| !t.gone && gem_core::green::is_wood(t.kind) && (t.x - p.x).abs().max((t.y - p.y).abs()) < 4. * TREE) {
            // What bends easily has small leaves, and those are the high ones.
            let bends = stance(t).map_or(0., |(f, _)| green::sways(f));
            if bends > 0. { rustle(t.x, t.y, if gem_core::green::is_tree(t.kind) { 1. } else { 0.4 }, TREE, ((bends - 0.003) / 0.006).clamp(0., 1.)); }
        }
        let mut chirps = Sum::default();
        // Out at night, and late in a warm evening.
        let up = (over(19.5, 21.5, sky.hour) + 1. - over(4.2, 5.6, sky.hour)).min(1.) * over(4., 9., sky.warm) * (1. - 2. * sky.rain).max(0.) * (1. - over(4., 7., sky.wind));
        let round = ROUND.0 + (ROUND.1 - ROUND.0) * (self.still / ROUND.2).min(1.);
        for (far, k) in [(1.5f32, 6), (3.5, 8), (6., 8), (9., 8)].into_iter().flat_map(|(far, n)| (0..n).map(move |k| (far, k as f32 * std::f32::consts::TAU / n as f32 + far))) {
            let (x, y) = (p.x + far * k.cos(), p.y + far * k.sin());
            let high = w.tuft(x, y).high;
            if high <= 0.05 || !w.floor.under_sky(x, y) { continue; }
            rustle(x, y, BLADES * high, GRASS, 1.);
            if up <= 0. || far < round || w.mobs.iter().any(|m| !m.gone && m.moving && (m.x - x).hypot(m.y - y) < STOPS) { continue; }
            chirps.add(high.sqrt() / (1. + far / 6.), side(w, yaw, x, y).0, 0.);
        }
        self.leaves = sums.map(|s| s.level(RUSTLE));
        // Sixty-eight a minute at 14 degrees, and seven more for each.
        self.crickets = Level { x: ((7. * sky.warm - 30.) / 60.).clamp(0.4, 3.), ..chirps.level(up * CHIRPS) };
    }
}
