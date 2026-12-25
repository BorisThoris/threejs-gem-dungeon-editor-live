//! Flames that stand: on a torch, in a brazier, round a hearth, along a blade. What burns gives off gas from where its embers lie, in
//! puffs. Every puff is a tongue: as hot as that stuff burns with the air it gets, it rises for being hot, is drawn together by the air
//! that comes in from the sides, and is eaten up from its rim, so that its grains, which touch at the root, are small and few at the
//! tip, where the next puff tears it off. Below `light::DARK` it is smoke. How high a flame stands, how it leans, how many tongues
//! it has and how its light wavers is what comes of that, and is said nowhere. How much burns, and what, is the rules'
//! (`gem_core::burning`); this only draws it, and nothing in the rules asks for it. A light whose flame is not to be seen, behind
//! glass or on a burning floor, goes by the same.

use crate::camera::V3;
use crate::grains::{Dot, OF_FLAME, dot};
use gem_core::burning::Fuel;
use gem_matter::light::{self, DARK};
use gem_matter::{GRAIN, V};

/// How high a flame stands on a bed of radius 1 that is all alight. It goes with the 0.4th power of what burns there.
const TALL: f32 = 2.66;
/// How fast hot gas gathers way, in units a second for every second.
const LIFTS: f32 = 3.;
/// What is left of that where it is no hotter than smoke.
const COOL: f32 = 0.1;
/// How much of its way the air it mixes with takes from it while it lives.
const DRAGS: f32 = 0.4;
/// So little of the way above `DARK` that nothing of a grain is left.
const GONE: f32 = 0.1;
/// A wide flame gives its gas in puffs, a small one flutters: so many a second, by the root of how wide it is.
const PUFFS: f32 = 1.5;
/// How much less gas comes between two puffs.
const FLUTTERS: f32 = 0.35;
/// How many grains go through a tongue the size of a torch's while one of them lives, and the most there are of any flame.
const GRAINS: f32 = 104.;
const MOST: usize = 200;
/// How wide a tongue is that air comes to the middle of. What is wider burns in several.
const TONGUE: f32 = 0.1;
/// So many places a tongue of a fire that is spread out stands for, and how wide that is.
const APART: f32 = 2.2;
const SPREAD: f32 = 0.11;
/// So many grains go through a full tile of that, and so many of them never get into a tongue: they run low over what burns, and join the
/// feet of the tongues. Where the gas has just come out it has no air yet: up to `FOOT` it is a thin blue lick.
const SPREADS: f32 = 1650.;
const LICKS: f32 = 0.32;
const FOOT: f32 = 0.07;
/// How much that shines, of 255.
const DIM: f32 = 50.;
const BLUE: [f32; 3] = [0.012, 0.022, 0.095];
/// The largest of its grains, no larger than those of the floor.
const FULL: f32 = 0.82;
/// And those of its foot.
const FINE: f32 = 0.45;
/// How large its grains are beside any other: at the root, where the gas is dense and they touch, and at the tip.
const DENSE: f32 = 1.75;
const THIN: f32 = 0.2;
/// How far a puff leans to the side it broke out on, for its height, and how far a draught of 1 bends it.
const LEANS: f32 = 0.1;
const BENDS: f32 = 1.4;
/// How much hotter it is in its middle than at the rim, in degrees.
const HEART: f32 = 150.;
/// A turn that never comes back to where it has been: what breaks out next does so as far as may be from the last.
const ROUND: f32 = 2.399_963;
const SHARE: f32 = 0.618_034;

/// One flame as it is asked for in a frame.
pub struct Source<'a> {
    /// The same one frame after frame, and only that.
    pub key: u64,
    pub fuel: Fuel, /// How much of the air it could use comes to it, 0 to 1.
    pub air: f32, /// The middle of what burns; and where in it, if that is known, or else anywhere as far as the fuel is wide.
    pub at: V3, pub bed: &'a [V], /// What draws it to the side, and how restless the air is: 1 as in any room, 0 quite still.
    pub draught: (f32, f32), pub restless: f32, /// How many of its grains there are, 0 to 1.
    pub fine: f32, /// So many tongues beside each other along the bed, which is in order then; 0 where they stand as they find room.
    pub row: usize, /// How much burns at each place of the bed, 0 to 1, if it is spread out: a tongue stands on one of them, and is as high as that.
    pub gives: &'a [f32],
}
fn srgb(v: f32) -> u8 { (v.powf(1. / 2.2) * 255.).round() as u8 }
struct Gas { at: V, v: V, warm: f32, cools: f32, /// Over what its tongue stands, and the way that leans.
    over: (f32, f32), lean: (f32, f32), big: f32, /// Stays low and joins the feet of the tongues.
    lick: bool }
/// One puff after another over much the same place: how far on it is, which of all it is, where, how high beside the others, and what lies under it.
#[derive(Default)]
struct Tongue { puff: f32, n: u32, at: (f32, f32), tall: f32, gives: f32, from: Vec<u16> }
struct Flame { key: u64, asked: bool, at: V3, gas: Vec<Gas>, tongues: Vec<Tongue>, owed: f32, next: u32, wide: f32, grown: f32, spread: bool, start: f32, of: light::Flame, /// How much light it gives now, and has given for a while.
    now: f32, mean: f32, off: (f32, f32) }
#[derive(Default)]
pub struct Flames(Vec<Flame>);

impl Flames {
    pub fn forget(&mut self) { self.0.clear(); }
    /// Those nobody has asked for since the last time are out.
    pub fn begin(&mut self) { self.0.retain(|f| f.asked); for f in &mut self.0 { f.asked = false; } }
    /// Goes on with one for so many seconds, or begins it, as if it had burnt for a while.
    pub fn burn(&mut self, s: &Source, dt: f32) {
        let Some(of) = light::flame(s.fuel.of) else { return };
        let k = self.0.iter().position(|f| f.key == s.key).unwrap_or_else(|| {
            self.0.push(Flame { key: s.key, asked: true, at: s.at, gas: vec![], tongues: vec![], owed: 0., next: s.key as u32 % 997, wide: TONGUE, grown: 1., spread: false, start: 0., of, now: 0., mean: 0., off: (0., 0.) });
            let f = self.0.last_mut().unwrap();
            for _ in 0..60 { f.step(s, 1. / 40.); }
            f.mean = f.now;
            for _ in 0..80 { f.step(s, 1. / 40.); }
            self.0.len() - 1
        });
        let f = &mut self.0[k];
        // The air about whoever carries it goes along for the most part, but not all of it.
        let d = V(f.at[0] - s.at[0], f.at[1] - s.at[1], f.at[2] - s.at[2]) * 0.12;
        if d.dot(d) > 0. { for g in &mut f.gas { g.at = g.at + d; } }
        (f.asked, f.at, f.of) = (true, s.at, of);
        // A picture that came late is not one long leap.
        let mut left = dt.min(0.2);
        while left > 1e-5 { let d = left.min(1. / 30.); f.step(s, d); left -= d; }
    }
    /// How bright the light of one is beside what it mostly is, and how far its middle has gone from over the bed.
    pub fn light(&self, key: u64) -> Option<(f32, (f32, f32))> { self.0.iter().find(|f| f.key == key).map(|f| ((f.now / f.mean.max(1e-3)).clamp(0.5, 1.5), f.off)) }
    pub fn has(&self, key: u64) -> bool { self.0.iter().any(|f| f.key == key) }
    /// The same of the one that stands here.
    pub fn near(&self, x: f32, y: f32) -> Option<(f32, (f32, f32))> { self.0.iter().find(|f| f.key < 1 << 32 && (f.at[0] - x).hypot(f.at[1] - y) < 0.6).and_then(|f| self.light(f.key)) }
    /// `size`: of its grains, beside those of a flame that stands in a room.
    pub fn draw(&self, key: u64, eye: V3, size: f32, out: &mut Vec<Dot>) {
        let Some(f) = self.0.iter().find(|f| f.key == key) else { return };
        let to = (V(eye[0], eye[1], eye[2]) - V(f.at[0], f.at[1], f.at[2])).norm();
        let n = (to + V(0., 0., 0.3)).norm();
        for (i, g) in f.gas.iter().enumerate() {
            let (k, side, rgb, shines) = f.seen(g);
            // What is hotter shines through what is cooler and stands before it.
            let at = g.at + V(f.at[0], f.at[1], f.at[2]) + to * (k * f.wide * 0.8);
            out.push(dot(at, GRAIN * size * side, (i % 2) as u32, rgb.map(srgb), shines as u8, n, OF_FLAME, 0));
        }
    }
}
/// Something between 0 and 1 for a number, each time the same and never twice in a row alike.
fn some(n: u32, by: f32) -> f32 { (n as f32 * by).fract() }

impl Tongue {
    /// The next puff breaks out where there is most room between the others, if it does not keep to its place in a row.
    fn breaks_out(&mut self, k: usize, others: &[(f32, f32)], s: &Source, wide: f32) {
        self.n += 7;
        self.tall = if others.is_empty() { 1. + 0.3 * (some(self.n, SHARE) - 0.5) * s.restless.min(1.) } else { 0.72 + 0.56 * some(self.n + k as u32 * 5, SHARE) };
        self.from.clear();
        self.gives = 1.;
        let n = s.bed.len();
        if !s.gives.is_empty() {
            let spot = |j: u32| (some(self.n + j * 13 + k as u32 * 5, SHARE) * n as f32) as usize % n;
            let room = |i: usize| others.iter().map(|o| (o.0 - s.bed[i].0).hypot(o.1 - s.bed[i].1)).fold(1., f32::min);
            let i = (0..6).map(spot).max_by(|a, b| room(*a).total_cmp(&room(*b))).unwrap_or_default();
            (self.at, self.gives) = ((s.bed[i].0, s.bed[i].1), s.gives[i]);
            self.tall *= self.gives;
            return;
        }
        if s.row > 0 && n > 0 {
            self.from.extend((k * n / s.row..((k + 1) * n / s.row).max(k * n / s.row + 1).min(n)).map(|i| i as u16));
            let sum = self.from.iter().fold((0., 0.), |a, i| (a.0 + s.bed[*i as usize].0, a.1 + s.bed[*i as usize].1));
            let m = self.from.len().max(1) as f32;
            self.at = (sum.0 / m, sum.1 / m);
            return;
        }
        self.at = if others.is_empty() { (0., 0.) } else {
            let spot = |j: u32| { let q = self.n + j * 13 + k as u32; if n > 0 { let b = s.bed[(some(q, SHARE) * n as f32) as usize % n]; (b.0 * 0.6, b.1 * 0.6) } else { let (a, r) = (q as f32 * ROUND, s.fuel.wide * 0.7 * some(q, SHARE).sqrt()); (a.cos() * r, a.sin() * r) } };
            let room = |p: &(f32, f32)| others.iter().map(|o| (o.0 - p.0).hypot(o.1 - p.1)).fold(f32::MAX, f32::min);
            (0..6).map(spot).max_by(|a, b| room(a).total_cmp(&room(b))).unwrap_or_default()
        };
        self.from.extend((0..n).filter(|i| (s.bed[*i].0 - self.at.0).hypot(s.bed[*i].1 - self.at.1) < wide).map(|i| i as u16));
    }
}
impl Flame {
    /// How hot one of its grains still is, how large, of what colour, and how much it shines, of 255.
    fn seen(&self, g: &Gas) -> (f32, f32, [f32; 3], f32) {
        let k = ((g.warm - DARK) / (self.start - DARK)).clamp(0., 1.);
        let (rgb, big) = (self.of.body(self.start, k), self.grown * g.big);
        if !self.spread { return (k, big * (THIN + (DENSE - THIN) * k.powf(0.7)), rgb, 240.); }
        let up = if g.lick { 0. } else { (g.at.2 / (FOOT * g.big)).clamp(0., 1.).powi(2) };
        // Mixed the two would be lilac: it is one or the other, and what has just caught shines little yet.
        if up < 0.4 { return (k, big * FINE, BLUE, DIM); }
        (k, big * (THIN + (FULL - THIN) * k.powf(0.35) * (0.7 + 0.3 * up)), rgb, DIM + (240. - DIM) * up)
    }
    fn step(&mut self, s: &Source, dt: f32) {
        let Fuel { much, wide, .. } = s.fuel;
        let tall = TALL * (wide * wide * much * (0.15 + 0.85 * s.air)).powf(0.4);
        // As long as it takes to get up there.
        let life = (2. * tall / LIFTS).sqrt();
        self.start = self.of.root(s.air);
        // Air comes in between the tongues, and with less of it there are fewer.
        let full = (s.gives.len() as f32 / APART).ceil();
        self.spread = !s.gives.is_empty();
        let many = if !s.gives.is_empty() { (full * s.fine.sqrt()).round().max(1.) as usize } else if s.row > 0 { s.row } else { (((wide / TONGUE).powf(1.4) * (0.4 + 0.6 * s.air)).round() as usize).clamp(1, 5) };
        self.wide = if !s.gives.is_empty() { SPREAD * (full / many as f32).powf(0.35) } else if s.row > 0 { wide } else { wide / (many as f32).sqrt() };
        self.grown = if s.row > 0 || self.spread { 1. } else { (tall / 0.42).powf(0.6).clamp(0.85, 1.22) * s.fine.powf(-0.3) };
        while self.tongues.len() < many { let k = self.tongues.len(); self.tongues.push(Tongue { puff: some(k as u32 + 1, SHARE), n: self.next + k as u32 * 3, ..Default::default() }); self.renew(k, s); }
        self.tongues.truncate(many);
        for k in 0..many {
            // Gas gathers under each until there is enough of it, and then goes up together.
            let was = self.tongues[k].puff;
            self.tongues[k].puff = (was + dt * PUFFS / (2. * self.wide.max(0.03)).sqrt() * (0.85 + 0.3 * some(k as u32, 0.37))).fract();
            if self.tongues[k].puff < was { self.renew(k, s); }
        }
        self.owed += if self.spread { SPREADS * s.gives.len() as f32 / 16. } else { GRAINS * (many as f32).powf(0.75) * (tall / 0.42).sqrt().min(1.3) } * s.fine / life * dt;
        while self.owed >= 1. {
            self.owed -= 1.;
            self.next = self.next.wrapping_add(1);
            let n = self.next;
            if self.gas.len() >= if self.spread { MOST * 3 } else { MOST } { continue; }
            if self.spread && some(n, 0.7548) < LICKS {
                // From the foot of one to that of the nearest.
                let (a, r) = (self.tongues[n as usize % many].at, some(n, 0.5698) * std::f32::consts::TAU);
                let b = self.tongues.iter().map(|t| t.at).filter(|b| *b != a).min_by(|b, c| (b.0 - a.0).hypot(b.1 - a.1).total_cmp(&(c.0 - a.0).hypot(c.1 - a.1))).filter(|b| (b.0 - a.0).hypot(b.1 - a.1) < 0.6).unwrap_or(a);
                let u = some(n, SHARE).powi(2) * 0.6;
                let at = V(a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, 0.) + V(r.cos(), r.sin(), 0.) * (0.075 * some(n, 0.3247).sqrt());
                self.gas.push(Gas { at, v: V(0., 0., 0.12), warm: self.start, cools: (self.start - DARK) / (0.5 * life), over: (at.0, at.1), lean: (0., 0.), big: 1., lick: true });
                continue;
            }
            let g = &self.tongues[n as usize % many];
            // Between two puffs only a little comes, and in quite still air they are no puffs.
            if g.puff > 0.62 && some(n, 0.7548) < FLUTTERS * s.restless.min(1.) { continue; }
            let (a, u) = (n as f32 * ROUND, some(n, SHARE));
            let at = if g.from.is_empty() { V(g.at.0, g.at.1, 0.) + V(a.cos(), a.sin(), 0.) * (self.wide * g.gives.sqrt() * u.sqrt()) } else { s.bed[g.from[(u * g.from.len() as f32) as usize % g.from.len()] as usize % s.bed.len()] };
            // Air gets at the rim of it first, and what is in the middle stays hot for longest.
            let rim = ((at.0 - g.at.0).hypot(at.1 - g.at.1) / (self.wide * g.gives.sqrt())).min(1.);
            let side = g.n as f32 * ROUND;
            let lean = (side.cos() * LEANS * s.restless + s.draught.0 * BENDS, side.sin() * LEANS * s.restless + s.draught.1 * BENDS);
            let lasts = life * g.tall.sqrt() * (1.12 - 0.6 * rim) * (0.9 + 0.2 * some(n, 0.5698));
            let warm = self.start + HEART * (1. - rim);
            self.gas.push(Gas { at, v: V(0., 0., 0.42), warm, cools: (warm - DARK) / lasts, over: g.at, lean, big: 0.55 + 0.45 * g.gives, lick: false });
        }
        let down = 0.65 * s.draught.0.hypot(s.draught.1) * tall / (life * life);
        let draws = (if self.spread { 2.6 } else { 1.25 } / life * dt).min(1.);
        let (mut now, mut mid) = (0., (0., 0.));
        self.gas.retain_mut(|g| {
            g.warm -= g.cools * dt;
            let k = (g.warm - DARK) / (self.start - DARK).max(1.);
            if k <= GONE { return false; }
            if !g.lick { g.v = g.v + V(0., 0., LIFTS * (COOL + (1.15 - COOL) * k) - down - g.v.2 * DRAGS / life) * dt; }
            // The air about it carries it along the further the higher it is.
            let bends = |z: f32| tall * (z / tall).clamp(0., 1.6).powf(1.5);
            let was = bends(g.at.2);
            g.at = g.at + g.v * dt;
            let bend = bends(g.at.2);
            (g.at.0, g.at.1) = (g.at.0 + g.lean.0 * (bend - was), g.at.1 + g.lean.1 * (bend - was));
            // To the middle of its tongue, which stands over its root, bends as it goes up, and comes nearer the others.
            let near = if s.row > 0 || !s.gives.is_empty() { 1. } else { 1. - 0.35 * (g.at.2 / tall).clamp(0., 1.) };
            (g.at.0, g.at.1) = (g.at.0 + (g.over.0 * near + g.lean.0 * bend - g.at.0) * draws, g.at.1 + (g.over.1 * near + g.lean.1 * bend - g.at.1) * draws);
            now += k;
            mid = (mid.0 + g.at.0 * k, mid.1 + g.at.1 * k);
            true
        });
        self.now = now;
        if now > 0. { self.off = (mid.0 / now, mid.1 / now); }
        // What it mostly is follows what burns there within a few seconds, so one that is stirred up brightens and one that starves dims.
        self.mean += (now - self.mean) * (dt / 3.).min(1.);
    }
    fn renew(&mut self, k: usize, s: &Source) {
        let mut g = std::mem::take(&mut self.tongues[k]);
        let others: Vec<(f32, f32)> = self.tongues.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, t)| t.at).collect();
        g.breaks_out(k, &others, s, self.wide);
        self.tongues[k] = g;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Stuff;

    fn torch() -> Source<'static> { Source { key: 5, fuel: Fuel { of: Stuff::Tallow, much: 1., wide: 0.1, on: None }, air: 1., at: [3., 3., 1.5], bed: &[], draught: (0., 0.), restless: 1., fine: 1., row: 0, gives: &[] } }
    /// Height that nine in ten of its grains are below, how many there are, and how far its light goes from the lowest to the highest.
    fn see(s: &Source) -> (f32, usize, f32) {
        let mut f = Flames::default();
        let (mut lo, mut hi, mut tall, mut n) = (9f32, 0f32, 0., 0);
        for i in 0..600 {
            f.burn(s, 1. / 60.);
            let k = f.light(s.key).unwrap().0;
            (lo, hi) = (lo.min(k), hi.max(k));
            if i % 60 == 0 { let mut h: Vec<f32> = f.0[0].gas.iter().map(|g| g.at.2).collect(); h.sort_by(f32::total_cmp); n += h.len() / 10; tall += h[h.len() * 9 / 10] / 10.; }
        }
        (tall, n, hi - lo)
    }

    #[test]
    fn a_flame_is_what_burns_there() {
        let (tall, n, wavers) = see(&torch());
        println!("a torch: {tall} high, {n} grains, wavers {wavers}");
        assert!((0.25..0.6).contains(&tall) && (35..85).contains(&n) && (0.08..0.45).contains(&wavers));
        let pan = |much| Source { fuel: Fuel { of: Stuff::Wood, much, wide: 0.24, on: None }, ..torch() };
        let (low, high) = (see(&pan(0.21)), see(&pan(1.)));
        println!("a brazier: {low:?}, and seen to {high:?}");
        assert!(high.0 > low.0 * 1.4 && low.0 > tall * 0.8 && high.1 <= 200 && high.1 > low.1);
        // Less air: lower and less hot. Still air: it hardly moves.
        let choked = see(&Source { air: 0.2, ..torch() });
        let quiet = see(&Source { restless: 0., ..torch() });
        println!("choked {choked:?}, in still air {quiet:?}");
        assert!(choked.0 < tall * 0.85 && quiet.2 < wavers * 0.4);
    }
    #[test]
    fn a_draught_draws_it_and_one_nobody_asks_for_is_out() {
        let mut f = Flames::default();
        let s = Source { draught: (0.8, 0.), ..torch() };
        for _ in 0..200 { f.begin(); f.burn(&s, 1. / 60.); }
        println!("drawn {}", f.light(5).unwrap().1.0);
        assert!(f.light(5).unwrap().1.0 > 0.04);
        f.begin(); f.begin();
        assert!(f.light(5).is_none());
    }
    /// Its grains touch from the root to half its height: no gap goes right through it.
    #[test]
    fn it_has_a_body() {
        // And they are drawn as large as that however near one stands.
        assert!(include_str!("shaders/grain.wgsl").contains(&format!("v.face.w == {}u) {{ return square(i, p, n, side * 1.22, v.rgb.rgb, v.rgb.a, 0u, 0u, 0.0, 1e4", OF_FLAME << 4)));
        for s in [torch(), Source { fuel: Fuel { of: Stuff::Wood, much: 1., wide: 0.24, on: None }, ..torch() }] {
            let mut f = Flames::default();
            let (mut closed, mut all) = (0, 0);
            for i in 0..900 {
                f.burn(&s, 1. / 60.);
                if i % 30 != 0 { continue; }
                let g = &f.0[0];
                let mut h: Vec<(f32, f32)> = g.gas.iter().map(|q| { let k = ((q.warm - DARK) / (g.start - DARK)).clamp(0., 1.); (q.at.2, GRAIN * g.grown * (THIN + (DENSE - THIN) * k.powf(0.7)) * 1.22) }).collect();
                h.sort_by(|a, b| a.0.total_cmp(&b.0));
                let half = h[h.len() * 9 / 10].0 / 2.;
                let mut top = 0.;
                for (z, side) in &h { if *z - side / 2. > top || top > half { break; } top = f32::max(top, z + side / 2.); }
                (closed, all) = (closed + (top > half) as u32, all + 1);
            }
            println!("closed to half its height in {closed} of {all}");
            assert!(closed * 10 > all * 9, "{closed} of {all}");
        }
    }
    /// Spread out over a floor it stands in tongues, which are lower where less burns, and a tile of a great fire has fewer grains.
    #[test]
    fn a_floor_burns_in_tongues_that_are_low_at_the_edge() {
        let bed: Vec<V> = (0..16).map(|c| V((c % 4) as f32 * 0.25 - 0.375, (c / 4) as f32 * 0.25 - 0.375, 0.)).collect();
        let gives: Vec<f32> = bed.iter().map(|b| if b.0 > 0. { 1. } else { 0.2 }).collect();
        let fire = |fine| {
            let s = Source { fuel: Fuel { of: Stuff::Oil, much: 1., wide: 0.29, on: None }, bed: &bed, gives: &gives, fine, ..torch() };
            let (mut f, mut high, mut most) = (Flames::default(), [0f32; 2], 0);
            for _ in 0..600 {
                f.burn(&s, 1. / 60.);
                for g in &f.0[0].gas { let k = (g.over.0 > 0.) as usize; high[k] = high[k].max(g.at.2); }
                most = most.max(f.0[0].gas.len());
            }
            (high, most)
        };
        let ((high, many), (_, few)) = (fire(1.), fire(0.15));
        println!("in the middle {} high, at the edge {}; {many} grains, and {few} in a great fire", high[1], high[0]);
        assert!(high[0] > 0.05 && high[0] < high[1] * 0.6 && few * 3 < many && many < MOST * 3);
        // No grain of it is larger than one of the floor, and those of its foot are the finest but for the last of the tip.
        let (mut f, s) = (Flames::default(), Source { fuel: Fuel { of: Stuff::Oil, much: 1., wide: 0.29, on: None }, bed: &bed, gives: &gives, ..torch() });
        for _ in 0..600 {
            f.burn(&s, 1. / 60.);
            for g in &f.0[0].gas {
                let side = f.0[0].seen(g).1 * 1.22;
                assert!(side <= 1.001 && (g.at.2 > 0.02 || side < 0.6), "{side} at {}", g.at.2);
            }
        }
    }
}
