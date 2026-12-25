//! Fireflies. They are little lives and not sparks: a swarm belongs to a place it likes, comes out of the grass there when the
//! hour and the air are right, and goes back into it when they are not. What is kept here is only that: where they are, how many
//! are out and how frightened they are. Which one is where, and when it blinks, matters to nobody and is the renderer's.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::elder::is_elder;
use crate::green::Sort;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, flies::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Swarm {
    /// The middle of where it lives, how far it goes from there, and how high.
    pub x: f32, pub y: f32, pub r: f32, pub high: f32,
    /// How many it is, all told.
    pub many: u16,
    /// The share of them that is out, 0 to 1; and how frightened they are.
    pub out: f32, pub shy: f32,
}
crate::pack::pack!(Swarm { x, y, r, high, many, out, shy });
#[derive(Clone, Debug, Default)]
pub struct Flies { pub swarms: Vec<Swarm>, next: usize }
crate::pack::pack!(Flies { swarms, next });
impl Flies { pub(crate) fn sane(&self, on: impl Fn(f32, f32) -> bool) -> bool { self.next < self.swarms.len().max(1) && self.swarms.iter().all(|s| on(s.x, s.y)) } }

fn over(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
fn dice(seed: u32, a: u32) -> f32 { let h = (seed ^ a.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0x9e37_79b1); let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); ((h ^ h >> 13) >> 8) as f32 / 16777216. }

/// The share of the night they like at an hour: they come out as the sun goes, and most have gone to bed long before it is back.
pub fn hour(h: f32) -> f32 { let h = if h < 12. { h + 24. } else { h }; over(17.9, 18.7, h) * (1. - 0.8 * over(23., 27., h)) * (1. - over(28., 29.5, h)) }

impl World {
    /// A floor has been opened: who lives where on it. By dice of their own.
    pub(crate) fn flies_lay(&mut self) {
        self.flies = Flies::default();
        if !self.sky.on { return; }
        let f = &self.floor;
        let mut all: Vec<Swarm> = f.things.iter().filter(|t| is_elder(t.kind) && !t.gone).map(|t| Swarm { x: t.x, y: t.y, r: ELDER_R, high: ELDER_HIGH, many: ELDER_MANY, out: 0., shy: 0. }).collect();
        // Then the places that are wet and overgrown, the best of them first, and no two close together.
        let mut good: Vec<(f32, usize)> = (0..f.tiles.len()).filter(|i| self.sky.over(*i) && f.tiles[*i] == Tile::Floor).filter_map(|i| {
            let t = self.green.tufts.get(i)?;
            let wants = match t.sort { Sort::Reed => 1., Sort::Fern => 0.8, Sort::Flowers => 0.5, Sort::Grass => 0.3, Sort::Bare => return None } * (0.4 + 0.6 * t.full);
            Some((wants + 0.7 * dice(self.floor.seed ^ 0xf11e5, i as u32), i))
        }).collect();
        good.sort_by(|a, b| b.0.against(&a.0).then(a.1.cmp(&b.1)));
        for (g, i) in good {
            if all.len() >= SWARMS || g < 0.7 { break; }
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            if all.iter().any(|s| (s.x - x).hypotenuse(s.y - y) < APART + s.r * 0.5) { continue; }
            all.push(Swarm { x, y, r: 3.2 + 2. * dice(f.seed, i as u32 ^ 7), high: 1.5, many: 14 + (22. * dice(f.seed, i as u32 ^ 9)) as u16, out: 0., shy: 0. });
        }
        self.flies.swarms = all;
        self.flies_settle();
    }
    /// The share of a swarm that would be out now, if it had all the time it wants.
    fn flies_want(&self, s: &Swarm) -> f32 {
        let k = &self.sky;
        let air = over(7., 13., k.warm) * (1. - over(0.02, 0.2, k.rain)) * (1. - over(0., 0.1, k.snow)) * (1. - over(2.2, 5., k.wind));
        // Best after rain, when all is wet and still.
        let near = self.fires.iter().any(|f| f.heat > 0.3 && (f.x as f32 + 0.5 - s.x).hypotenuse(f.y as f32 + 0.5 - s.y) < s.r + 3.);
        let burns = self.props.iter().any(|p| p.body.hot > 60 && { let t = &self.floor.things[p.thing]; (t.x - s.x).hypotenuse(t.y - s.y) < s.r + 3. });
        if near || burns { 0. } else { hour(k.hour) * air * (0.7 + 0.3 * k.soaked) }
    }
    /// As many as there would be had the evening always been like this.
    pub(crate) fn flies_settle(&mut self) { for i in 0..self.flies.swarms.len() { let s = self.flies.swarms[i]; (self.flies.swarms[i].out, self.flies.swarms[i].shy) = (self.flies_want(&s), 0.); } }
    /// One swarm a step.
    pub(crate) fn flies_step(&mut self) {
        let n = self.flies.swarms.len();
        if n == 0 { return; }
        self.flies.next = (self.flies.next + 1) % n;
        let (i, secs) = (self.flies.next, n as f32 * DT);
        let mut s = self.flies.swarms[i];
        let want = self.flies_want(&s);
        s.out = if want > s.out { (s.out + secs / COMES).smaller(want) } else { (s.out - secs / GOES).larger(want) };
        s.shy = (s.shy - secs / CALMS).larger(0.);
        // What runs or fights among them puts them out; whoever walks is let through.
        self.turns_to(s.x, s.y);
        let p = &self.player;
        let d = (p.x - s.x).hypotenuse(p.y - s.y);
        if d < s.r + 1. && (p.sprinting || p.act == Act::Attack) { s.shy = (s.shy + secs * STARTLES).smaller(1.); }
        self.flies.swarms[i] = s;
    }
    /// How many small things are at the flowers of a tile: as many as there are open flowers for, on a warm, dry day without much wind. Cut, burnt or
    /// trodden flowers have none.
    pub fn guests(&self, x: i32, y: i32) -> u32 {
        let (at, k) = ((x as f32 + 0.5, y as f32 + 0.5), &self.sky);
        let t = self.tuft(at.0, at.1);
        if t.sort != Sort::Flowers || t.burnt > 0. || !k.on || self.green_fresh(at.0, at.1) <= 0.5 { return 0; }
        let air = over(7.5, 10., k.hour) * (1. - over(17., 19., k.hour)) * over(9., 15., k.warm) * (1. - over(0.02, 0.15, k.rain)) * (1. - over(2., 5., k.wind));
        (GUESTS * air * t.high * (1. - t.worn) + dice(self.floor.seed ^ 0xbee5, (y * self.floor.w + x) as u32) * 0.9) as u32
    }
    /// How many are shining about a point, for whoever listens, looks or is lit by them.
    pub fn flies_about(&self, x: f32, y: f32) -> f32 { self.flies.swarms.iter().map(|s| s.shines() * (1. - ((s.x - x).hypotenuse(s.y - y) / (s.r + 2.))).larger(0.)).sum() }
}
impl Swarm { /// How many of them can be seen.
    pub fn shines(&self) -> f32 { self.many as f32 * self.out * (1. - self.shy) } }
