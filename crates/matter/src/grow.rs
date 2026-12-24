//! How what is rooted grows: a skeleton of nodes, each with the one it came from. Two ways, written from the papers, no code taken:
//! boughs that grow towards free room and use it up (`colonize`: Runions, Lane and Prusinkiewicz 2007), and trees whose habit goes by
//! number (`habit`: Weber and Penn 1995). Buds that compete for light (Palubicki and others 2009) were tried beside them: no better a
//! crown, and twice the grains.
//! Thickness is by the pipe rule: a bough's cross-section is that of all it carries.
//!
//! The same everywhere: what is chosen is chosen with whole numbers and with + - * / and square roots, which every machine
//! rounds alike. No sines out of a library.

use crate::space::*;

pub const NONE: u32 = u32::MAX;
#[derive(Clone, Copy, Debug)]
pub struct Node { pub at: V, /// The one it grew out of, always before it in the list.
    pub from: u32, /// How many twigs end beyond it, itself counted if it is one; and how thick that makes it.
    pub tips: u32, pub r: f32, /// How far it is to the ground along the wood.
    pub run: f32, /// Which bough it is on, 0 the trunk.
    pub bough: u16, /// How often the wood forked to get here.
    pub order: u8 }
#[derive(Clone, Default)]
pub struct Skeleton { pub nodes: Vec<Node> }

/// Dice of its own for everything that grows.
#[derive(Clone, Copy)]
pub struct Dice(u32);
impl Dice {
    pub fn new(seed: u32) -> Dice { let mut d = Dice(seed.wrapping_mul(0x9e37_79b1) ^ 0x5bd1_e995); d.next(); d.next(); d }
    fn next(&mut self) -> u32 { self.0 = self.0.wrapping_add(0x9e37_79b9); let mut z = self.0; z = (z ^ z >> 16).wrapping_mul(0x85eb_ca6b); z = (z ^ z >> 13).wrapping_mul(0xc2b2_ae35); z ^ z >> 16 }
    /// 0 to 1.
    pub fn roll(&mut self) -> f32 { (self.next() >> 8) as f32 / 16777216. }
    pub fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.roll() }
    /// About 0, as far as `k` either way.
    pub fn off(&mut self, k: f32) -> f32 { (self.roll() * 2. - 1.) * k }
    /// Somewhere in a ball of radius 1.
    pub fn ball(&mut self) -> V { loop { let p = v(self.off(1.), self.off(1.), self.off(1.)); if p.dot(p) <= 1. { return p; } } }
}
/// Cosine and sine of so many whole turns, out of nothing but products.
pub fn turns(u: f32) -> (f32, f32) {
    let u = (u - u.floor()) * 4.;
    let q = u as u32;
    let x = (u - q as f32 - 0.5) * std::f32::consts::FRAC_PI_2;
    let xx = x * x;
    let s = x * (1. - xx / 6. * (1. - xx / 20. * (1. - xx / 42.)));
    let c = 1. - xx / 2. * (1. - xx / 12. * (1. - xx / 30.));
    const H: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let (a, b) = ((c - s) * H, (c + s) * H);
    match q & 3 { 0 => (a, b), 1 => (-b, a), 2 => (-a, -b), _ => (b, -a) }
}
pub fn polar(u: f32, r: f32, z: f32) -> V { let (c, s) = turns(u); v(c * r, s * r, z) }
/// Two ways square to `d` and to each other.
pub fn beside(d: V) -> (V, V) { let x = d.cross(if d.2 * d.2 < 0.8 { v(0., 0., 1.) } else { v(1., 0., 0.) }).norm(); (x, d.cross(x)) }

impl Skeleton {
    pub fn add(&mut self, at: V, from: u32) -> u32 { self.nodes.push(Node { at, from, tips: 0, r: 0., run: 0., bough: 0, order: 0 }); self.nodes.len() as u32 - 1 }
    /// Which of its children goes on where a node was going: the one that carries most.
    fn heirs(&self) -> Vec<u32> {
        let mut heir = vec![NONE; self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() { if n.from != NONE { let h = &mut heir[n.from as usize]; if *h == NONE || self.nodes[*h as usize].tips < n.tips { *h = i as u32; } } }
        heir
    }
    /// Counts what each carries and makes it as thick; `r0`: a twig. A bough is whatever leaves the trunk.
    pub fn thicken(&mut self, r0: f32) -> &mut Skeleton {
        for n in &mut self.nodes { n.tips = 0; }
        for i in (0..self.nodes.len()).rev() { if self.nodes[i].tips == 0 { self.nodes[i].tips = 1; } let (t, f) = (self.nodes[i].tips, self.nodes[i].from); if f != NONE { self.nodes[f as usize].tips += t; } }
        let heir = self.heirs();
        let mut boughs = 0;
        for i in 0..self.nodes.len() {
            let n = self.nodes[i];
            let r = r0 * (n.tips as f32).sqrt();
            let (mut run, mut bough, mut order) = (0., 0, 0);
            if n.from != NONE {
                let f = self.nodes[n.from as usize];
                let on = heir[n.from as usize] == i as u32;
                (run, order) = (f.run + (n.at - f.at).len(), f.order + !on as u8);
                bough = if f.bough == 0 && !on { boughs += 1; boughs } else { f.bough };
            }
            let n = &mut self.nodes[i];
            (n.r, n.run, n.bough, n.order) = (r, run, bough, order);
        }
        self
    }
    /// Takes the corners out: every node some of the way to the middle of its neighbours. The foot and the tips stay.
    pub fn smooth(&mut self, times: usize) -> &mut Skeleton {
        let heir = self.heirs();
        for _ in 0..times {
            let was: Vec<V> = self.nodes.iter().map(|n| n.at).collect();
            for (i, n) in self.nodes.iter_mut().enumerate() { if n.from != NONE && heir[i] != NONE { n.at = was[i] * 0.5 + (was[n.from as usize] + was[heir[i] as usize]) * 0.25; } }
        }
        self
    }
    /// Boughs come off at a sharper angle: every node half way back to the one before it (Runions, figure 1e).
    pub fn relocate(&mut self) -> &mut Skeleton { let was: Vec<V> = self.nodes.iter().map(|n| n.at).collect(); for n in self.nodes.iter_mut().filter(|n| n.from != NONE) { n.at = (n.at + was[n.from as usize]) * 0.5; } self }
    /// Weight bends it: the further out from what it hangs on, the lower.
    pub fn sag(&mut self, k: f32) -> &mut Skeleton { let foot = self.nodes[0].at; for n in &mut self.nodes { let (x, y) = (n.at.0 - foot.0, n.at.1 - foot.1); n.at.2 -= k * (x * x + y * y); } self }
}

/// Runions, Lane and Prusinkiewicz: grows `s` towards `room` until it is used up. `step` is the length of one node, a point is
/// used up within `kills` and felt within `feels`; `up` is what draws all of it, and `keeps` how much of its way a shoot keeps.
#[derive(Clone, Copy)]
pub struct Colonize { pub step: f32, pub kills: f32, pub feels: f32, pub up: V, pub keeps: f32, /// Nodes before this one never fork.
    pub from: usize, pub most: usize }
pub fn colonize(s: &mut Skeleton, room: &[V], c: Colonize) {
    // Each point knows the nearest node: a new one only has to be compared with that.
    struct Point { at: V, near: u32, d: f32 }
    let mut points: Vec<Point> = room.iter().map(|p| Point { at: *p, near: NONE, d: f32::MAX }).collect();
    let mut new = c.from;
    let mut stuck = vec![false; s.nodes.len()];
    while s.nodes.len() < c.most {
        let n = s.nodes.len();
        for p in &mut points { for i in new..n { let o = s.nodes[i].at - p.at; let d = o.dot(o); if d < p.d { (p.d, p.near) = (d, i as u32); } } }
        points.retain(|p| p.d > c.kills * c.kills);
        new = n;
        let mut pull: Vec<(V, u32)> = vec![(V::default(), 0); n];
        for p in points.iter().filter(|p| p.d < c.feels * c.feels) { let e = &mut pull[p.near as usize]; e.0 = e.0 + (p.at - s.nodes[p.near as usize].at).norm(); e.1 += 1; }
        for (i, (to, many)) in pull.into_iter().enumerate() {
            if many == 0 || stuck[i] { continue; }
            let from = s.nodes[i];
            let was = if from.from == NONE { v(0., 0., 1.) } else { (from.at - s.nodes[from.from as usize].at).norm() };
            let to = (to.norm() + c.up + was * c.keeps).norm();
            let at = from.at + to * c.step;
            // Pulled two ways at once it would come back to where a shoot of it already is.
            if s.nodes[i + 1..].iter().any(|o| o.from == i as u32 && { let d = o.at - at; d.dot(d) < 0.09 * c.step * c.step }) { stuck[i] = true; continue; }
            s.add(at, i as u32);
            stuck.push(false);
        }
        if s.nodes.len() == n { break; }
    }
}

/// Weber and Penn: one order of boughs by number. Angles in turns.
#[derive(Clone, Copy)]
pub struct Order { pub many: usize, /// How long against what it grows on, and how much that varies.
    pub long: (f32, f32), /// The angle it leaves at, low down and at the top, and how much that varies.
    pub down: (f32, f32, f32), /// How far round from the one before it, and how much that varies.
    pub round: (f32, f32), /// How far it bends from end to end: up is more than 0; then how much it wanders.
    pub bends: (f32, f32), /// Where on what it grows on it begins.
    pub from: f32, /// Boughs in rings of so many.
    pub ring: usize, /// Kept flat, like a pine's.
    pub flat: f32 }
pub fn habit(seed: u32, tall: f32, step: f32, lean: V, shape: impl Fn(f32) -> f32, orders: &[Order]) -> Skeleton {
    let mut dice = Dice::new(seed);
    let mut s = Skeleton::default();
    let mut on = s.add(V::default(), NONE);
    let mut stem = vec![on];
    let mut to = v(0., 0., 1.);
    for _ in 0..(tall / step) as usize { to = (to + v(dice.off(0.07), dice.off(0.07), 0.12) + lean * 0.05).norm(); on = s.add(s.nodes[on as usize].at + to * step, on); stem.push(on); }
    #[allow(clippy::too_many_arguments)]
    fn more(s: &mut Skeleton, dice: &mut Dice, stem: &[u32], long: f32, step: f32, shape: &dyn Fn(f32) -> f32, orders: &[Order], first: bool) {
        let Some((o, rest)) = orders.split_first() else { return };
        let mut round = dice.roll();
        let last = stem.len() as f32 - 1.;
        for i in 0..o.many {
            // Boughs in rings start together.
            let u = if o.ring > 1 { (i / o.ring) as f32 / (o.many.div_ceil(o.ring)) as f32 } else { i as f32 / o.many as f32 };
            let u = o.from + (1. - o.from) * (u + dice.roll() * 0.6 / o.many as f32);
            let k = stem[(u * last) as usize] as usize;
            let along = { let a = s.nodes[stem[((u * last) as usize).max(1) - 1] as usize].at; let b = s.nodes[stem[((u * last) as usize).max(1)] as usize].at; (b - a).norm() };
            round += if o.ring > 1 { 1. / o.ring as f32 } else { o.round.0 } + dice.off(o.round.1);
            let (x, y) = beside(along);
            let (c, z) = turns(round);
            let mut out = x * c + y * z;
            // A flat bough's twigs leave it to the left and the right.
            if o.flat > 0. { let side = if i % 2 == 0 { x } else { -x }; out = (side * o.flat + out * (1. - o.flat)).norm(); }
            let up = (u - o.from) / (1. - o.from);
            let (c, z) = turns(lerp(o.down.0, o.down.1, up) + dice.off(o.down.2));
            let mut to = along * c + out * z;
            let l = long * (o.long.0 + dice.off(o.long.1)) * if first { shape(up) } else { 1. - 0.55 * u };
            let steps = ((l / step) + 0.5) as usize;
            if steps == 0 { continue; }
            let mut mine = vec![k as u32];
            for j in 0..steps {
                let bend = o.bends.0 * (j as f32 / steps as f32 - 0.25) / steps as f32 * 8.;
                to = (to + v(0., 0., bend) + dice.ball() * o.bends.1).norm();
                let from = mine[j];
                mine.push(s.add(s.nodes[from as usize].at + to * step, from));
            }
            more(s, dice, &mine, l, step, shape, rest, false);
        }
    }
    let long = tall;
    more(&mut s, &mut dice, &stem, long, step, &shape, orders, true);
    s
}
