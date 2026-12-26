//! Where roots go. One begins in the earth, at the foot of a wall or in a crack under the roof, and feels its way over the stone a
//! length at a time: along joints where there are any, round corners, over the edge of the roof and along that. It has dice
//! of its own, so a floor is drawn the same with it or without, and it keeps off doors and whatever hangs on a wall. Only
//! + - * / and roots of numbers are used here, so that it finds the same way on every machine.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::{Roots, Run};
use crate::map::*;
use crate::rng::Rng;
use crate::nature::Bent;
use crate::tuning::roots::*;
use gem_matter::roots::{Bead, LENGTHS, LONG, girth, run_of};
use gem_matter::{Figure, V, hash2};

/// Where something that creeps over stone is: a point, the way out of the stone there, and the way it goes.
#[derive(Clone, Copy, Debug)]
struct Tip { at: V, out: V, to: V }

fn long(x: f32, y: f32) -> f32 { (x * x + y * y).sqrt() }
/// A turn about an axis, by nearly `a`.
fn about(v: V, n: V, a: f32) -> V { let t = a * 0.5; let (s, c) = (2. * t / (1. + t * t), (1. - t * t) / (1. + t * t)); v * c + n.cross(v) * s + n * (n.dot(v) * (1. - c)) }

/// How far a point on a wall or a roof is from the nearest joint between blocks, and the way to that along the stone. To be
/// asked of the stone itself as soon as that says where its joints are.
pub(crate) fn seam_at(at: V, out: V) -> (f32, V) {
    const COURSE: f32 = 0.25;
    let along = V(-out.1, out.0, 0.);
    let (u, w, up, side) = if out.2.abs() > 0.5 { (at.0, at.1, V(0., 1., 0.), V(1., 0., 0.)) } else { (at.dot(along), at.2, V(0., 0., 1.), along) };
    let row = (w / COURSE).floor();
    let level = (w / COURSE).round() * COURSE - w;
    let shift = hash2(row as i32, 3, 11) * COURSE * 2.;
    let post = ((u - shift) / (COURSE * 2.)).round() * COURSE * 2. + shift - u;
    if level.abs() < post.abs() { (level.abs(), up * level.signum()) } else { (post.abs(), side * post.signum()) }
}

impl Floor {
    /// The stone behind a point of a wall is there, and open floor of the same room before it.
    fn root_wall(&self, at: V, out: V, room: i16) -> bool {
        let (bx, by, fx, fy) = (at.0 - out.0 * 0.3, at.1 - out.1 * 0.3, at.0 + out.0 * 0.2, at.1 + out.1 * 0.2);
        let (b, f) = (self.idx(bx, by), self.idx(fx, fy));
        self.tiles[b] == Tile::Wall && self.door_at[b] < 0 && self.root_open(f, room)
    }
    fn root_open(&self, i: usize, room: i16) -> bool { self.tiles[i].open() && self.room_at[i] == room && self.door_at[i] < 0 }
    /// Nothing is there that somebody has to get through, or that hangs there already.
    fn root_clear(&self, at: V, out: V) -> bool {
        let wall = out.2.abs() < 0.5;
        self.doors.iter().all(|d| { let (x, y) = d.center(); at.2 > DOOR_H + 0.12 || (x - at.0).abs().larger((y - at.1).abs()) > 1.35 })
            && (!wall || self.things.iter().filter(|t| !t.gone && is_hung(t.kind)).all(|t| long(t.x - at.0, t.y - at.1) > if t.kind == ThingKind::Stairs { 1.6 } else { 0.55 }))
    }
}

/// One length further, or the end of it.
fn creep(f: &Floor, room: i16, g: f32, r: f32, t: Tip, turn: f32) -> Option<Tip> {
    let lies = r * SITS;
    let to = about(t.to, t.out, turn).norm();
    let q = t.at + to * LONG;
    let i = f.idx(q.0, q.1);
    if t.out.2.abs() < 0.5 {
        let top = f.ceil[f.idx(t.at.0 + t.out.0 * 0.2, t.at.1 + t.out.1 * 0.2)] - g;
        // Over the edge, and out along the roof.
        if q.2 > top - lies { let at = V(t.at.0 + t.out.0 * LONG * 0.6, t.at.1 + t.out.1 * LONG * 0.6, top - lies); let side = V(to.0, to.1, 0.); return Some(Tip { at, out: V(0., 0., -1.), to: (t.out + side * 0.6).norm() }); }
        if q.2 < -r { return None; }
        // Into the next wall, where two meet.
        let ahead = V(to.0, to.1, 0.);
        if ahead.len() > 0.05 {
            let w = V(if ahead.0.abs() > ahead.1.abs() { ahead.0.signum() } else { 0. }, if ahead.0.abs() > ahead.1.abs() { 0. } else { ahead.1.signum() }, 0.);
            let j = f.idx(q.0 + w.0 * lies + t.out.0 * 0.2, q.1 + w.1 * lies + t.out.1 * 0.2);
            if !f.tiles[j].open() {
                let out = w * -1.;
                let face = |a: f32, w: f32| if w > 0. { (a + w * 0.5).floor() } else { (a + w * 0.5).ceil() };
                let mut at = t.at + t.out * (LONG * 0.6) + V(0., 0., to.2 * LONG * 0.5);
                if w.0 != 0. { at.0 = face(q.0 + w.0 * lies, w.0) - w.0 * lies; } else { at.1 = face(q.1 + w.1 * lies, w.1) - w.1 * lies; }
                let n = Tip { at, out, to: (t.out * ahead.len() + V(0., 0., to.2)).norm() };
                return (f.root_wall(at, out, room) && f.root_clear(at, out)).then_some(n);
            }
        }
        return (f.root_wall(q, t.out, room) && f.root_clear(q, t.out)).then_some(Tip { at: q, out: t.out, to });
    }
    if !f.tiles[i].open() {
        // Down the wall it has come to.
        let w = if to.0.abs() > to.1.abs() { V(to.0.signum(), 0., 0.) } else { V(0., to.1.signum(), 0.) };
        let out = w * -1.;
        let mut at = V(t.at.0, t.at.1, t.at.2 - LONG * 0.6);
        if w.0 != 0. { at.0 = if w.0 > 0. { t.at.0.ceil() } else { t.at.0.floor() } - w.0 * lies; } else { at.1 = if w.1 > 0. { t.at.1.ceil() } else { t.at.1.floor() } - w.1 * lies; }
        return (f.root_wall(at, out, room) && f.root_clear(at, out)).then_some(Tip { at, out, to: V(0., 0., -1.) });
    }
    (f.root_open(i, room) && (f.ceil[i] - g - t.at.2 - lies).abs() < 0.03 && f.root_clear(q, t.out)).then_some(Tip { at: q, out: t.out, to })
}

impl Roots {
    /// One root and all that branches off it: `r` thick at its foot, so many runs long.
    fn sprout(&mut self, f: &Floor, d: &mut Rng, room: i16, g: f32, from: Tip, r: f32, runs: usize, up: Option<(u32, u8)>, limit: usize) {
        // Where it is bound for: it strays from that, and comes back to it.
        let whole = runs * LENGTHS;
        let (mut tip, mut up, mut wander, mut bound) = (from, up, 0f32, from.to);
        for n in 0..runs {
            if self.runs.len() >= limit { return; }
            let thick = |k: usize| { let u = (n * LENGTHS + k) as f32 / whole as f32; r * (1. - 0.9 * u * (0.7 + 0.3 * u)) };
            let fig = run_of(thick(0));
            let bead = |t: &Tip, k: usize| Bead { at: t.at, out: t.out, thick: (thick(k) / girth(fig)).larger(0.14) };
            let mut way = [bead(&tip, 0); LENGTHS + 1];
            let mut k = 1;
            while k <= LENGTHS {
                wander = (wander * 0.6 + d.between(-WANDERS, WANDERS)).clamp(-0.5, 0.5);
                let home = tip.out.cross(tip.to).dot(bound).clamp(-1., 1.) * HOMES;
                // A joint draws it on, along itself and not across.
                // The coursed masonry of the lab has no counterpart in the natural beds.
                let (far, to) = if limit == RUNS_MAX { seam_at(tip.at, tip.out) } else { (0., V::default()) };
                let across = tip.out.cross(tip.to).dot(to);
                let pull = if far > 0.02 { across * SEAMS * (1. - far * 4.).larger(0.) } else { 0. };
                // Up the wall it goes, or down it; not round and round.
                let next = [0., 0.45, -0.45, 0.9, -0.9].into_iter().find_map(|by| creep(f, room, g, thick(k), tip, wander + home + pull + by));
                let Some(t) = next else { break };
                // Over an edge or round a corner it is bound for wherever that took it.
                if t.out.dot(tip.out) < 0.9 { bound = t.to; }
                tip = t;
                way[k] = bead(&tip, k);
                k += 1;
            }
            // Too short to be anything.
            if k < 3 { break; }
            // Where it can go no further it goes into the stone.
            let ends = k <= LENGTHS;
            if ends { let (a, b) = (way[k - 1], way[k - 2]); let to = ((a.at - b.at).norm() - a.out * 0.7).norm(); for (j, w) in way.iter_mut().enumerate().skip(k) { let i = (j - k + 1) as f32; *w = Bead { at: a.at + to * (LONG * 0.35 * i), out: a.out, thick: a.thick * (1. - 0.09 * i) }; } }
            // And where it ends in the open it thins out into the stone: no grain is as thin as the end of a root.
            else if n + 1 == runs { for (w, by) in way[LENGTHS - 2..].iter_mut().zip([0.012, 0.03, 0.055]) { w.at = w.at - w.out * by; } }
            let id = self.add(Run::new(fig, way, up, room, g, 0xff));
            // Side roots, thinner, and off to one side.
            if thick(4) > THINNEST && runs > 1 {
                for _ in 0..1 + d.chance(0.55) as usize {
                    let at = d.int(1, LENGTHS as i32 - 2) as usize;
                    let w = way[at];
                    let to = (way[at + 1].at - w.at).norm();
                    let side = about(to, w.out, d.between(0.75, 1.4) * if d.chance(0.5) { 1. } else { -1. });
                    let q = thick(at) * d.between(0.42, 0.68);
                    if !ends || at + 1 < k { self.sprout(f, d, room, g, Tip { at: w.at - w.out * (thick(at) - q).larger(0.) * 0.6, out: w.out, to: side }, q, (runs - n).div_ceil(2), Some((id, at as u8)), limit); }
                }
            }
            // What hangs from it, where there is room to hang.
            if self.runs.len() < limit && way[LENGTHS / 2].out.2 < -0.5 && d.chance(VINES) { self.hang(f, d, room, g, way[LENGTHS / 2].at, (id, (LENGTHS / 2) as u8)); }
            if ends { break; }
            up = Some((id, LENGTHS as u8 - 1));
        }
    }
    /// A vine, from a point under the roof straight down, and over nobody's head.
    fn hang(&mut self, f: &Floor, d: &mut Rng, room: i16, g: f32, at: V, up: (u32, u8)) {
        if self.runs.len() >= RUNS_MAX { return; }
        let down = (at.2 + g - f.ground_at(at.0, at.1) - CLEARS).smaller(LENGTHS as f32 * LONG) * d.between(0.65, 1.);
        if down < 0.5 || !f.root_open(f.idx(at.0, at.1), room) { return; }
        let (a, b) = (d.between(-1., 1.), if d.chance(0.5) { 1. } else { -1. });
        let out = V(a, b, 0.).norm();
        let way = std::array::from_fn(|k| { let u = k as f32 / LENGTHS as f32; let w = 0.05 * u * (1. - u) * a; Bead { at: at + V(-out.1 * w, out.0 * w, -down * u), out, thick: 1. - 0.35 * u } });
        self.add(Run::new(Figure::Vine, way, Some(up), room, g, 0));
    }

    /// Roots over one room: `much` of them for each length of wall, 0 to 1.
    pub(crate) fn overrun(&mut self, f: &Floor, d: &mut Rng, room: i16, much: f32) {
        // Every stretch of wall that looks into the room, by the tile before it.
        let mut feet: Vec<(i32, i32, i32, i32)> = vec![];
        for y in 1..f.h - 1 { for x in 1..f.w - 1 {
            if !f.root_open((y * f.w + x) as usize, room) { continue; }
            for (a, b) in [(1, 0), (0, 1), (-1, 0), (0, -1)] { let j = ((y - b) * f.w + x - a) as usize; if f.tiles[j] == Tile::Wall && f.door_at[j] < 0 { feet.push((x, y, a, b)); } }
        } }
        self.spread(f, d, room, much, &feet, None);
    }
    pub(super) fn spread(&mut self, f: &Floor, d: &mut Rng, room: i16, much: f32, feet: &[(i32, i32, i32, i32)], cap: Option<usize>) {
        let natural = cap.is_some();
        let limit = cap.unwrap_or(RUNS_MAX);
        let n = ((feet.len() as f32 * much * EVERY_WALL).round() as usize).clamp(1, limit);
        let mut taken: Vec<(f32, f32)> = vec![];
        // They are where water is: thick and many beside it, and few and thin where there is none.
        let water: Vec<(f32, f32)> = if natural { vec![] } else { (0..f.tiles.len()).filter(|i| f.tiles[*i] == Tile::Water).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).collect() };
        for k in 0..n.smaller(if natural { ROOM_MAX } else { RUNS_MAX }) * 6 {
            if self.runs.len() >= limit || taken.len() >= n || feet.is_empty() { break; }
            let (x, y, a, b) = feet[d.int(0, feet.len() as i32 - 1) as usize];
            let near = water.iter().map(|w| (long(w.0 - x as f32 - 0.5, w.1 - y as f32 - 0.5), w)).min_by(|a, b| a.0.against(&b.0)).filter(|w| w.0 < SMELLS);
            let damp = if natural { f.nature.at(x as f32 + 0.5, y as f32 + 0.5, Bent::Wet) } else { near.map_or(0., |w| 1. - (w.0 - 1.).larger(0.) / SMELLS) };
            if !d.chance(PARCHED + (1. - PARCHED) * damp) { continue; }
            let along = d.between(0.2, 0.8);
            let out = V(a as f32, b as f32, 0.);
            let r = d.between(0.05, 0.09) + 0.035 * damp;
            let foot = V(x as f32 + 0.5 - out.0 * (0.5 - r * SITS) + b.abs() as f32 * (along - 0.5), y as f32 + 0.5 - out.1 * (0.5 - r * SITS) + a.abs() as f32 * (along - 0.5), 0.);
            if taken.iter().any(|t| long(t.0 - foot.0, t.1 - foot.1) < APART) { continue; }
            let i = (y * f.w + x) as usize;
            let g = if natural { f.bare_at(foot.0, foot.1) } else { f.ground[i] };
            let top = f.ceil[i] - g;
            // Most come down through the joint under the roof, from what grows above; the rest up out of the earth at the foot of the wall.
            // A loose bed at the foot offers a way in from below. Intact stone admits roots only from above.
            let hard = natural && gem_matter::bank::crumbles(f.rock_at(foot.0 - out.0 * 0.12, foot.1 - out.1 * 0.12, g)).is_none();
            let down = hard || k % 5 >= 2 || f.tiles[i] == Tile::Water;
            let at = V(foot.0, foot.1, if down { top + 0.03 } else { 0. });
            // And they make for it.
            let to = near.map_or(0., |w| { let to = (w.1.0 - foot.0) * -out.1 + (w.1.1 - foot.1) * out.0; to.clamp(-1., 1.) * 0.6 });
            let lean = d.between(-0.4, 0.4) + to;
            let to = V(-out.1 * lean, out.0 * lean, if down { -1. } else { 1. }).norm();
            if !f.root_wall(at, out, room) || !f.root_clear(V(at.0, at.1, 1.), out) { continue; }
            taken.push((foot.0, foot.1));
            let runs = d.int(2, 3) as usize + (damp > 0.5) as usize;
            self.sprout(f, d, room, g, Tip { at, out, to }, r, runs, None, limit);
        }
    }
}
