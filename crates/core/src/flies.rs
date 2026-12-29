//! Fireflies. They are little lives and not sparks: a swarm belongs to a place it likes, comes out of the grass there when the
//! hour and the air are right, and goes back into it when they are not. How many are out and how frightened they are is kept for
//! every swarm, and goes with a save.
//!
//! Near somebody each of them is there by itself (`Fly`): it goes about over its own patch, makes room for whoever walks there, and
//! shines when its own time has come, or a little after one that it has before its eyes. That is all that makes the light go through a
//! swarm in waves. By day there are those that go to the flowers (`Guest`), and they sit on heads that really stand there.
//!
//! Single ones are only to be looked at. They are not in a save, nor in what is handed to a machine that comes to a party late, which
//! begins with others: so no rule may ever ask where one is. Rules ask for `shines`, `flies_about` and `guests`. Where all have
//! played from the start they are the same to the last bit for everybody, since they go by the steps and by dice of their own.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::elder::is_elder;
use crate::green::Sort;
use crate::blades::{BLADES, dice as blade, petal, stands};
use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, flies::*};

/// Tiles from somebody within which each is there by itself: further than one can be seen.
const NEAR: f32 = 36.;
/// Seconds from one time a firefly shines to the next if nobody asks it to, by how much they differ in that, and for how long it does.
const EVERY: f32 = 4.6;
const DIFFER: f32 = 0.06;
const SHINES: f32 = 1.5;
/// It answers one it sees within so many tiles, so many seconds later, once it has rested for this share of its time.
const SEES: f32 = 1.3;
const ANSWERS: (f32, f32) = (0.24, 0.46);
const RESTED: f32 = 0.7;
/// Tiles a second that one goes about, how quickly it turns, and how far from the middle of its patch.
const GOES_ABOUT: f32 = 0.3;
const TURNS: f32 = 3.;
const PATCH: f32 = 1.1;
/// Tiles a second that it rises while it shines, that it makes for its own height, and that it drops into the grass; and how high it sits there.
const RISES: f32 = 0.16;
const CLIMBS: f32 = 0.15;
const DROPS: f32 = 0.5;
const GRASS: f32 = 0.06;
/// How near somebody may come before they make room, and how quickly they do right before them.
const ROOM: f32 = 1.5;
const DODGES: f32 = 3.5;
/// Tiles from somebody within which those at the flowers are there by themselves, and how near one lets anybody come to where it sits.
const VISITS: i32 = 16;
const SHOOED: f32 = 0.8;
/// Seconds one stays at a flower; tiles a second that it flies, how quickly it turns, how high over the flowers, and how unsteadily.
const STAYS: (f32, f32) = (1.2, 4.);
const FLIES: f32 = 1.1;
const VEERS: f32 = 8.;
const HOPS: f32 = 0.35;
const REELS: f32 = 2.4;
/// How often its wings open and shut in a second as it flies, and as it sits.
const BEATS: (f32, f32) = (3., 0.35);
/// Seconds until one that comes is seen whole, or one that leaves is gone; and how high up it comes from.
const FADES: f32 = 0.7;
const FROM: f32 = 1.5;
/// Grass lower than this has no flowers.
const MOWN: f32 = 0.15;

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
/// One firefly. Heights are over the ground.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fly {
    /// Where it is, and where it was a step ago.
    pub at: [f32; 3], pub was: [f32; 3],
    /// Which way it goes, the middle of its patch, and where in it it wants to be next.
    go: [f32; 3], home: (f32, f32), to: [f32; 3],
    /// How long it waits for others to come out first, 0 to 1; how high it likes to be; its own time between two flashes, and how long it takes to answer.
    shy: f32, high: f32, every: f32, late: f32,
    /// Seconds since it last began to shine, and how much of it is out of the grass, 0 to 1.
    since: f32, pub shows: f32,
    /// Which of a few greens it shines in.
    pub tint: u8,
}
/// One that goes to the flowers by day: a bee, or a moth of one of two sorts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Guest {
    /// Where it is, and where it was a step ago. Heights are over the ground.
    pub at: [f32; 3], pub was: [f32; 3],
    go: [f32; 3], to: [f32; 3],
    /// The tile whose flowers it came for, and the flower it is at or makes for: its tile and its bit there, see `blades`.
    tile: u32, on: (u32, u32),
    /// Seconds that it still stays; whether it sits, and whether it has had enough.
    stays: f32, pub sits: bool, leaves: bool,
    /// How much of it is to be seen, 0 to 1; the way it looks; and how far its wings are through a beat.
    pub there: f32, pub way: (f32, f32), beat: f32,
    /// 0 is a bee.
    pub kind: u8,
}
#[derive(Clone, Debug, Default)]
pub struct Flies {
    pub swarms: Vec<Swarm>, next: usize,
    /// Those of each swarm one by one, where somebody is near; and whoever is at the flowers there.
    pub each: Vec<Vec<Fly>>, pub guests: Vec<Guest>,
    /// Which row of tiles about somebody is looked over next for flowers nobody is at, plus one: 0 before the first look, which takes them all.
    row: i32, own: Option<Rng>,
}
// Single ones are only to be looked at, and come out anew: see the top of this file.
crate::pack::pack!(Flies { swarms, next } anew { each: vec![], guests: vec![], row: 0, own: None });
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
    /// All that are there by themselves, and then one swarm.
    pub(crate) fn flies_step(&mut self) {
        self.flies_live();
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
    /// Every single one that somebody may see. Nothing but themselves is changed by it.
    fn flies_live(&mut self) {
        if !self.sky.on || self.flies.swarms.is_empty() && self.green.tufts.is_empty() { return; }
        let mut rng = self.flies.own.take().unwrap_or_else(|| Rng::named(self.floor.seed, "single flies"));
        let mut eyes = self.party_spots().to_vec();
        eyes.dedup();
        let mut walkers = eyes.clone();
        walkers.extend(self.mobs.iter().filter(|m| !m.gone && m.h < 1.5 && eyes.iter().any(|e| (e.0 - m.x).hypotenuse(e.1 - m.y) < NEAR)).map(|m| (m.x, m.y)));
        let mut each = std::mem::take(&mut self.flies.each);
        each.resize_with(self.flies.swarms.len(), Vec::new);
        for (s, all) in self.flies.swarms.iter().zip(&mut each) {
            let away = eyes.iter().map(|e| (e.0 - s.x).hypotenuse(e.1 - s.y) - s.r).fold(f32::MAX, Alike::smaller);
            // Those that are there stay a little longer than others come.
            if s.out <= 0. || away > NEAR + 4. { all.clear(); continue; }
            if all.is_empty() && away < NEAR { *all = self.flies_come(s, &mut rng); }
            if !all.is_empty() { self.flies_go(s, all, &walkers, &mut rng); }
        }
        self.flies.each = each;
        self.guests_live(&eyes, &walkers, &mut rng);
        self.flies.own = Some(rng);
    }
    fn flies_over(&self, x: f32, y: f32) -> bool { x >= 0. && y >= 0. && x < self.floor.w as f32 && y < self.floor.h as f32 && self.floor.tile(x, y).open() }
    /// A swarm one by one, as it is when somebody comes near. Whoever has no room for a patch is not seen.
    fn flies_come(&self, s: &Swarm, rng: &mut Rng) -> Vec<Fly> {
        let share = s.out * (1. - s.shy);
        let mut all = Vec::with_capacity(s.many as usize);
        for _ in 0..s.many {
            // More of them the nearer to the middle.
            let Some(home) = (0..4).find_map(|_| {
                let (sin, cos) = (rng.unit() * std::f32::consts::TAU).sine_cosine();
                let u = rng.unit().sqrt();
                let r = s.r * (0.12 + 0.88 * u * u.sqrt());
                let at = (s.x + cos * r, s.y + sin * r);
                self.flies_over(at.0, at.1).then_some(at)
            }) else { continue };
            // Most keep low, some go up among the boughs.
            let u = rng.unit();
            let high = 0.25 + (s.high - 0.25) * u * u;
            // The boldest come out first, and are the last to hide.
            let shy = rng.unit() * 0.92;
            let every = EVERY * rng.between(1. - DIFFER, 1. + DIFFER);
            let at = [home.0, home.1, if shy < share { high } else { GRASS }];
            all.push(Fly { at, was: at, go: [0.; 3], home, to: at, shy, high, every, late: rng.between(ANSWERS.0, ANSWERS.1), since: rng.unit() * every, shows: 0., tint: (rng.unit() * 4.3) as u8 % 4 });
        }
        all
    }
    /// A step of a swarm.
    fn flies_go(&self, s: &Swarm, all: &mut [Fly], walkers: &[(f32, f32)], rng: &mut Rng) {
        let share = s.out * (1. - s.shy);
        let near: Vec<(f32, f32)> = walkers.iter().copied().filter(|q| (q.0 - s.x).hypotenuse(q.1 - s.y) < s.r + PATCH + 2. * ROOM).collect();
        let mut shine = vec![];
        for (i, f) in all.iter_mut().enumerate() {
            f.was = f.at;
            f.shows = ((share - f.shy) * 12.).clamp(0., 1.);
            let hides = f.shows <= 0.;
            if hides && f.at[2] <= GRASS { continue; }
            let mut want = if hides { [0., 0., -DROPS] } else {
                f.since += DT;
                if f.since >= f.every { f.since = 0.; shine.push(i); }
                let (dx, dy) = (f.to[0] - f.at[0], f.to[1] - f.at[1]);
                let d = dx.hypotenuse(dy);
                if d < 0.1 {
                    let (sin, cos) = (rng.unit() * std::f32::consts::TAU).sine_cosine();
                    let r = PATCH * rng.unit().sqrt();
                    let to = (f.home.0 + cos * r, f.home.1 + sin * r);
                    if self.flies_over(to.0, to.1) { f.to = [to.0, to.1, f.high + rng.between(-0.12, 0.12)]; }
                }
                let k = GOES_ABOUT / d.larger(0.1);
                [dx * k, dy * k, (f.to[2] - f.at[2]).clamp(-CLIMBS, CLIMBS) + if f.since < SHINES { RISES } else { 0. }]
            };
            // They make room for whoever walks there.
            for q in &near {
                let (dx, dy) = (f.at[0] - q.0, f.at[1] - q.1);
                let d = dx.hypotenuse(dy).larger(0.05);
                if d < ROOM { let k = DODGES * (1. - d / ROOM) / d; (want[0], want[1]) = (want[0] + dx * k, want[1] + dy * k); }
            }
            for k in 0..3 { f.go[k] += (want[k] - f.go[k]) * TURNS * DT; }
            let to = (f.at[0] + f.go[0] * DT, f.at[1] + f.go[1] * DT);
            if self.flies_over(to.0, to.1) { (f.at[0], f.at[1]) = to; } else { (f.go[0], f.go[1]) = (0., 0.); f.to = [f.home.0, f.home.1, f.high]; }
            f.at[2] = (f.at[2] + f.go[2] * DT).larger(GRASS);
        }
        // Whoever has one before its eyes and has rested shines soon after it, and then those who see that one.
        for i in shine {
            let a = all[i].at;
            for f in all.iter_mut().filter(|f| f.shows > 0. && f.since > f.every * RESTED && f.since < f.every - f.late) {
                let (dx, dy, dz) = (a[0] - f.at[0], a[1] - f.at[1], a[2] - f.at[2]);
                if dx * dx + dy * dy + dz * dz < SEES * SEES && dx * f.go[0] + dy * f.go[1] > 0. { f.since = f.every - f.late; }
            }
        }
    }
    /// The flowers of a tile that are open and stand, by their bits: see `blades`.
    fn blooms(&self, x: i32, y: i32) -> u64 {
        if x < 0 || y < 0 || x >= self.floor.w || y >= self.floor.h { return 0; }
        let i = (y * self.floor.w + x) as usize;
        let Some(t) = self.green.tufts.get(i).filter(|t| t.sort == Sort::Flowers && t.high > MOWN) else { return 0 };
        if self.green_fresh(x as f32 + 0.5, y as f32 + 0.5) <= 0.5 { return 0; }
        let drift = self.floor.drift(x, y);
        let (all, is) = (crate::blades::all(t, drift), self.touched(i));
        let up = all & !(is.cut | is.flat | is.gone | is.black);
        (0..64u32).filter(|b| up >> *b & 1 == 1 && if drift.is_some() { *b >= BLADES } else { petal(x, y, *b).is_some() }).fold(0u64, |a, b| a | 1u64 << b)
    }
    /// Whether a flower somebody was at still stands.
    fn blooms_yet(&self, on: (u32, u32)) -> bool {
        let is = self.touched(on.0 as usize);
        self.green.tufts.get(on.0 as usize).is_some_and(|t| t.sort == Sort::Flowers && t.high > MOWN) && (is.cut | is.flat | is.gone | is.black) >> on.1 & 1 == 0
    }
    /// Where the head of a flower is in still air. `grass.rs` and `grass.wgsl` set it there.
    fn bloom_at(&self, on: (u32, u32)) -> [f32; 3] {
        let (x, y, high) = (on.0 as i32 % self.floor.w, on.0 as i32 / self.floor.w, self.green.tufts[on.0 as usize].high * 0.72);
        let h = blade(x, y, on.1);
        let part = |s: u32| (h >> s & 255) as f32 / 255.;
        let high = if on.1 >= BLADES { (high * (0.75 + 0.4 * part(20)) + 0.05) * 1.03 } else { (high * (0.6 + 0.5 * part(16)) + 0.03) * 1.04 };
        let (lx, ly, at) = ((part(4) * 2. - 1.) * 0.35, (part(13) * 2. - 1.) * 0.35, stands(h));
        [x as f32 + at.0 + lx * high * 0.6, y as f32 + at.1 + ly * high * 0.6, high / (1. + 0.6 * (lx * lx + ly * ly)).sqrt() + 0.02]
    }
    /// Another flower on a tile or right beside it, if there is one nobody stands at.
    fn bloom_near(&self, tile: u32, walkers: &[(f32, f32)], rng: &mut Rng) -> Option<((u32, u32), [f32; 3])> {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        for _ in 0..6 {
            let (x, y) = (x + rng.int(-1, 1), y + rng.int(-1, 1));
            let mut left = self.blooms(x, y);
            if left == 0 { continue; }
            for _ in 0..rng.int(0, left.count_ones() as i32 - 1) { left &= left - 1; }
            let on = ((y * self.floor.w + x) as u32, left.trailing_zeros());
            let at = self.bloom_at(on);
            if !walkers.iter().any(|q| (q.0 - at[0]).hypotenuse(q.1 - at[1]) < SHOOED * 1.5) { return Some((on, at)); }
        }
        None
    }
    /// A step of those at the flowers: as many as `guests` says there are.
    fn guests_live(&mut self, eyes: &[(f32, f32)], walkers: &[(f32, f32)], rng: &mut Rng) {
        let mut all = std::mem::take(&mut self.flies.guests);
        all.retain(|g| !(g.leaves && g.there <= 0.) && eyes.iter().any(|e| (e.0 - g.at[0]).hypotenuse(e.1 - g.at[1]) < VISITS as f32 * 1.5 + 4.));
        for i in 0..all.len() {
            let mut g = all[i];
            g.was = g.at;
            g.there = if g.leaves { g.there - DT / FADES } else { g.there + DT / FADES }.clamp(0., 1.);
            if g.sits { g.stays -= DT; }
            let shooed = g.sits && walkers.iter().any(|q| (q.0 - g.at[0]).hypotenuse(q.1 - g.at[1]) < SHOOED);
            if !g.leaves && (shooed || g.sits && g.stays <= 0. || !self.blooms_yet(g.on)) {
                g.sits = false;
                let before = all[..i].iter().filter(|o| o.tile == g.tile && !o.leaves).count();
                let (x, y) = (g.tile as i32 % self.floor.w, g.tile as i32 / self.floor.w);
                match self.bloom_near(g.tile, walkers, rng).filter(|_| before < self.guests(x, y) as usize) { Some((on, to)) => (g.on, g.to) = (on, to), None => g.leaves = true }
            }
            if !g.sits {
                let (dx, dy) = (g.to[0] - g.at[0], g.to[1] - g.at[1]);
                let d = dx.hypotenuse(dy);
                let mut want = if g.leaves { [g.way.0 * FLIES, g.way.1 * FLIES, FLIES] } else {
                    // Over the flowers there, and down onto the one it wants.
                    let (k, up) = (FLIES.smaller(d * 5.) / d.larger(0.001), g.to[2] + HOPS * (d * 1.5).smaller(1.));
                    [dx * k, dy * k, ((up - g.at[2]) * 4.).clamp(-FLIES, FLIES)]
                };
                for w in &mut want { *w += (rng.unit() - 0.5) * REELS * d.smaller(1.); }
                for q in walkers {
                    let (dx, dy) = (g.at[0] - q.0, g.at[1] - q.1);
                    let d = dx.hypotenuse(dy).larger(0.05);
                    if d < SHOOED { let k = DODGES * (1. - d / SHOOED) / d; (want[0], want[1]) = (want[0] + dx * k, want[1] + dy * k); }
                }
                for k in 0..3 { g.go[k] += (want[k] - g.go[k]) * VEERS * DT; g.at[k] += g.go[k] * DT; }
                let fast = g.go[0].hypotenuse(g.go[1]);
                if fast > 0.1 { g.way = (g.go[0] / fast, g.go[1] / fast); }
                if !g.leaves && d < 0.04 && (g.at[2] - g.to[2]).abs() < 0.06 { (g.at, g.go, g.sits, g.stays) = (g.to, [0.; 3], true, rng.between(STAYS.0, STAYS.1)); }
            }
            g.beat += DT * if g.sits { BEATS.1 } else { BEATS.0 };
            g.beat -= g.beat.floor();
            all[i] = g;
        }
        // Flowers that have fewer than they might get another: a row of tiles a step, and all of them at the first look.
        let first = self.flies.row == 0;
        let rows = if first { 0..2 * VISITS + 1 } else { self.flies.row - 1..self.flies.row };
        self.flies.row = self.flies.row % (2 * VISITS + 1) + 1;
        for e in eyes { for row in rows.clone() { for x in e.0 as i32 - VISITS..=e.0 as i32 + VISITS {
            let y = e.1 as i32 - VISITS + row;
            if x < 0 || y < 0 || x >= self.floor.w || y >= self.floor.h { continue; }
            let (tile, many) = ((y * self.floor.w + x) as u32, self.guests(x, y) as usize);
            if many == 0 { continue; }
            for _ in all.iter().filter(|g| g.tile == tile && !g.leaves).count()..many {
                let Some((on, to)) = self.bloom_near(tile, walkers, rng) else { break };
                let at = if first { to } else { [to[0], to[1], to[2] + FROM] };
                let (sin, cos) = (rng.unit() * std::f32::consts::TAU).sine_cosine();
                all.push(Guest { at, was: at, go: [0.; 3], to, tile, on, stays: rng.unit() * STAYS.1, sits: first, leaves: false, there: first as u8 as f32, way: (cos, sin), beat: rng.unit(), kind: rng.int(0, 2) as u8 });
            }
        } } }
        self.flies.guests = all;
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
impl Fly { /// How brightly it shines now, 0 to 1.
    pub fn lit(&self) -> f32 { blink(self.since) * self.shows } }
impl Guest { /// How far its wings are open, 0 to 1.
    pub fn open(&self) -> f32 { let k = (2. * self.beat - 1.).abs(); k * k * (3. - 2. * k) } }
/// How brightly one shines so long after it began: quickly up, and slowly down.
pub fn blink(t: f32) -> f32 { if !(0. ..SHINES).contains(&t) { 0. } else { over(0., 0.22, t) * (1. - over(0.45, SHINES, t)) } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::Weather;
    fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); } }
    /// Noon on the meadow, before its flowers, with nobody else about.
    fn meadow() -> World {
        let mut w = World::lab_land(7);
        w.sky.fix(Some(Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 0.5, warm: 18. }));
        w.mobs.clear();
        w.phase = Phase::Play;
        (w.player.x, w.player.y) = (38.5, 51.);
        (w.player.px, w.player.py) = (38.5, 51.);
        w
    }
    #[test]
    fn one_shines_and_goes_out_and_never_jumps() {
        assert!(blink(0.) == 0. && blink(0.3) > 0.9 && blink(SHINES) == 0. && blink(3.) == 0.);
        for k in 0..460 { assert!((blink(k as f32 * 0.01) - blink(k as f32 * 0.01 + 0.01)).abs() < 0.08); }
    }
    /// It answers one that it sees and has rested for: not one behind it, not one far off, and not right after it has shone.
    #[test]
    fn a_firefly_answers_the_one_before_its_eyes() {
        let w = World::lab_elder(3);
        let s = w.flies.swarms[0];
        let rng = Rng::new(1);
        let one = Fly { at: [s.x, s.y, 1.], was: [s.x, s.y, 1.], go: [GOES_ABOUT, 0., 0.], home: (s.x, s.y), to: [s.x + 1., s.y, 1.], shy: 0., high: 1., every: EVERY, late: 0.3, since: EVERY * 0.8, shows: 1., tint: 0 };
        let soon = |x: f32, since: f32| {
            let mut all = [one, Fly { at: [s.x + x, s.y, 1.], since: EVERY, ..one }];
            all[0].since = since;
            w.flies_go(&s, &mut all, &[], &mut rng.clone());
            assert!(all[1].since == 0., "the other one shines");
            all[0].every - all[0].since
        };
        assert!((soon(1., EVERY * 0.8) - 0.3).abs() < 1e-3);
        for (x, since) in [(-1., 0.8), (SEES + 0.5, 0.8), (1., 0.4)] { let left = soon(x, EVERY * since); assert!(left > 0.5, "{x} off and {since} rested, and shines in {left}"); }
    }
    #[test]
    fn fireflies_make_room_and_go_into_the_grass_from_a_fright() {
        let mut w = World::lab_elder(3);
        let s = w.flies.swarms[0];
        (w.player.x, w.player.y) = (s.x, s.y + 4.);
        (w.player.px, w.player.py) = (w.player.x, w.player.y);
        run(&mut w, 6.);
        let p = (w.player.x, w.player.y);
        let near = w.flies.each[0].iter().map(|f| (f.at[0] - p.0).hypotenuse(f.at[1] - p.1)).fold(f32::MAX, Alike::smaller);
        let lit = |w: &World| w.flies.each[0].iter().filter(|f| f.lit() > 0.1).count();
        println!("{} there, {} lit, the nearest {near} off", w.flies.each[0].len(), lit(&w));
        assert!(near > 0.8 && lit(&w) > 10);
        for _ in 0..600 { w.flies.swarms[0].shy = 1.; w.step(&Input::default()); }
        assert!(lit(&w) == 0 && w.flies.each[0].iter().filter(|f| f.at[2] > GRASS).count() < 4);
    }
    /// Whoever sits, sits on a flower that stands; and when none do any more nobody stays.
    #[test]
    fn who_goes_to_the_flowers_sits_on_one_that_is_there() {
        let mut w = meadow();
        run(&mut w, 1.);
        let first: Vec<_> = w.flies.guests.iter().map(|g| g.on).collect();
        run(&mut w, 11.);
        let sit = w.flies.guests.iter().filter(|g| g.sits).count();
        println!("{} there, {sit} sit", w.flies.guests.len());
        assert!(sit > 2 && w.flies.guests.iter().any(|g| !first.contains(&g.on)), "they sit, and go on to others");
        for g in w.flies.guests.iter().filter(|g| g.sits) {
            let (x, y) = (g.on.0 as i32 % w.floor.w, g.on.0 as i32 / w.floor.w);
            assert!(w.blooms(x, y) >> g.on.1 & 1 == 1 && (0..3).all(|k| (g.at[k] - w.bloom_at(g.on)[k]).abs() < 0.03), "{g:?}");
        }
        for t in &mut w.green.tufts { if t.sort == Sort::Flowers { t.high = 0.; } }
        run(&mut w, 2.);
        assert!(w.flies.guests.is_empty(), "{} are still there", w.flies.guests.len());
    }
    /// The same steps give the same ones, and what is saved does not know of them.
    #[test]
    fn single_flies_are_the_same_every_time_and_decide_nothing() {
        for make in [(|| World::lab_elder(5)) as fn() -> World, meadow] {
            let (mut a, mut b, mut c) = (make(), make(), make());
            for _ in 0..240 {
                a.step(&Input::default());
                b.step(&Input::default());
                (c.flies.each, c.flies.guests, c.flies.own, c.flies.row) = (vec![], vec![], None, 0);
                c.step(&Input::default());
            }
            assert!(a.flies.each == b.flies.each && a.flies.guests == b.flies.guests);
            assert!(!a.flies.guests.is_empty() || !a.flies.each[0].is_empty());
            assert_eq!(crate::tape::sums(&a), crate::tape::sums(&c));
        }
    }
}
