//! How far a place is from true. The rules think in tiles, and every wall of theirs is straight and upright; what is drawn is
//! not. Each corner of the grid has a small offset at the foot, the belly and the head, worked out once from what happened to
//! that place, and whoever draws a face that touches the corner asks here: walls, ceilings, caves, the raw faces of holes, the
//! yard. There is one field, so two faces that meet end on one point. **Nothing that decides anything may ask for a `Corner`.**

use crate::frame::Frame;
use crate::land::Soil;
use crate::map::{Biome, DoorKind, Floor, RoomKind, ThingKind, Tile, is_hung, holds_roof};
use crate::place::{Purpose, Shape};
use crate::rng::Rng;
use crate::support::{Load, On, Rest};
use crate::tuning::form::*;
use std::collections::{BTreeMap, BTreeSet};

mod laid;
mod worn;
pub use laid::Laid;
pub use worn::{Bend, Bite, Nick};

/// Why a place is not true. What is drawn, said and heard about it goes by this.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Cause { #[default] True, /// Whoever built it had no line to go by.
    Hand, /// The roof is heavy, and nothing stands under the middle of it.
    Load, /// The roof pushes the heads of the walls apart.
    Thrust, /// Wet at the foot: eaten away below, swollen above that.
    Water, /// The ground behind leans on it, and it leans into the room.
    Earth, /// Nobody built it: a cave.
    Dug }
/// How far a corner of the grid stands from where it should: east and south at three heights, and how much lower the roof
/// hangs. In 254ths of a tile: 127 is half a tile, as in the renderer's `Slab::nudge`.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Corner { pub foot: [i8; 2], pub belly: [i8; 2], pub head: [i8; 2], pub sag: u8, pub why: Cause }
impl Corner {
    /// Is it in one line from top to bottom?
    pub fn plumb(&self) -> bool { self.foot == self.belly && self.belly == self.head }
}

pub const UNIT: f32 = 254.;
/// The most a face may stand out into the room, which leaves whoever stands against the wall the better part of their own breadth.
/// 0.12, in 254ths. Under the roof there is nobody's breast and no blade, and at the foot only toes: 0.30 and 0.20.
pub const OUT: i32 = 30;
pub const OVER: i32 = 76;
pub const TOE: i32 = 50;
/// Out in a room, where no wall is, the joints of paving and the beams overhead run so far beside where they were laid.
pub const ASTRAY: [i32; 2] = [26, 42];
/// And back into the rock, along a wall and where a corner sticks out: 0.35 and 0.20. Feet stop where the grid has the wall, so
/// from the ground up to `CHEST` over it no more than `LOW`, 0.15: nobody stops in front of air.
pub const BACK: [i32; 2] = [88, 50];
pub const LOW: i32 = 38;
pub const CHEST: f32 = 1.3;
/// How far a ceiling may hang, and what stays over the ground.
pub const SAG: i32 = 110;
/// A little more than stays free under a deck (`decks::HEADROOM`).
pub const ROOM: f32 = 2.3;
/// Ground of a cave that differs by more breaks off, and does not slope.
const LIP: f32 = 0.4;
/// What is so near to a face is on it.
const NEAR: f32 = 0.08;
/// The belly is so far over the ground.
const BELLY: f32 = 1.;
/// So many tiles from a corner that has to stay where it is, a wall is as crooked as it gets.
const EASE: i32 = 1;
/// Earth has moved so many tiles of a wall, to either side of the worst.
const SLIP: i32 = 4;

pub struct Form { w: i32, h: i32, at: Vec<Corner>, /// Where the way of a corner bends: see `knots`.
    knots: Vec<[f32; 3]>, /// What ails each room.
    pub rooms: Vec<Cause>, more: BTreeMap<i32, Vec<Bend>>, bites: BTreeMap<i32, Bite>, nicks: BTreeMap<i32, Nick>, /// How far the wall on each side of a tile has gone down, in 64ths of a tile.
    sunk: BTreeMap<i32, u8>, /// Corners of rooms that are filled, by tile and which of its four, and how far along the walls.
    fills: BTreeMap<i32, [f32; 3]>, /// How what is overhead lies now, by tile.
    laid: BTreeMap<i32, Laid> }

/// One straight stretch of wall between corners, all of it facing the same way.
struct Run { line: i32, from: i32, to: i32, /// It runs south, and so faces east or west.
    down: bool, /// Which way the rock is.
    into: i32, room: i16 }

fn snap(z: f32) -> f32 { (z * 256.).round() / 256. }
/// How far a roof that sags is down, as it is drawn: the way of a corner bends there and not where the roof once was, or a higher
/// roof beside it would have its wall run on past the end of this one.
fn hung(sag: u8) -> f32 { snap(sag as f32 / UNIT) }
/// 0 to 256 in a soft curve, for 0 to `of`.
fn ease(k: i32, of: i32) -> i32 { let t = k.clamp(0, of) * 256 / of.max(1); t * t * (768 - 2 * t) / 65536 }

impl Form {
    /// The same for a floor whether anything on it has been broken since or not.
    pub fn of(f: &Floor) -> Form {
        let (w, h) = (f.w, f.h);
        let n = ((w + 1) * (h + 1)) as usize;
        let mut form = Form { w, h, at: vec![Corner::default(); n], knots: vec![[0., 1., 2.5]; n], rooms: vec![Cause::True; f.rooms.len()], more: BTreeMap::new(), bites: BTreeMap::new(), nicks: BTreeMap::new(), sunk: BTreeMap::new(), fills: BTreeMap::new(), laid: BTreeMap::new() };
        // The country above is the land's own.
        if f.is_land() { return form; }
        let id = |x: i32, y: i32| (y * w + x) as usize;
        let corner = |x: i32, y: i32| (y * (w + 1) + x) as usize;

        // What was wall when this was drawn is wall here. A floor that only sank was floor all along.
        let mut shut: Vec<bool> = (0..f.tiles.len()).map(|i| !f.tiles[i].open() || f.door_at[i] >= 0 && f.doors[f.door_at[i] as usize].kind == DoorKind::Crack).collect();
        for &i in &f.opened { shut[i] = true; }
        for t in f.things.iter().filter(|t| matches!(t.kind, ThingKind::Boards | ThingKind::Slab)) { shut[f.idx(t.x, t.y)] = false; }
        let shut = |x: i32, y: i32| x < 0 || y < 0 || x >= w || y >= h || shut[id(x, y)];

        // What stays: ways through, what hangs or is built in, and whatever has the roof on it.
        let mut fixed = vec![false; n];
        let mut held = vec![false; n];
        let mut pin = |x: i32, y: i32, roof: bool| for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let c = corner(x + a, y + b); fixed[c] = true; held[c] |= roof; };
        for d in f.doors.iter().filter(|d| d.kind != DoorKind::Crack) { for (x, y) in d.tiles() { pin(x, y, true); } }
        for t in &f.things {
            let roof = holds_roof(t.kind);
            if roof || is_hung(t.kind) || matches!(t.kind, ThingKind::Web | ThingKind::Bars | ThingKind::Sac) { pin(t.x.floor() as i32, t.y.floor() as i32, roof); }
        }
        // Steps are cut to the walls beside them.
        for i in 0..f.treads.len() { if f.treads[i] > 0 { pin(i as i32 % w, i as i32 / w, true); } }
        // Ground that nobody made, as `render/caves.rs` draws it. Its roof is its own.
        let wild = |x: i32, y: i32| !f.soil.is_empty() && f.soil[id(x, y)] != Soil::Built;
        form.bends(f, &shut);
        for y in 0..=h { for x in 0..=w {
            let (mut rock, mut cave, mut built) = (0, 0, 0);
            for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] { if shut(a, b) { rock += 1; } else if wild(a, b) { cave += 1; } else { built += 1; } }
            if cave == 0 { continue; }
            let i = corner(x, y);
            held[i] = true;
            if built == 0 && !fixed[i] && rock > 0 { form.dig(i, rock); } else { if built + rock == 0 && !fixed[i] { form.at[i].foot = lip([(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].map(|t| f.ground[id(t.0, t.1)]), &mut Rng::new((i as u32).wrapping_mul(0x85eb_ca6b))); } fixed[i] = true; }
        } }
        let runs = runs(f, &shut);
        // How much closed ground there is behind a stretch, in the middle of it.
        let depth = |r: &Run| { let m = (r.from + r.to) / 2; (0..6).take_while(|k| { let a = r.line + if r.into < 0 { -1 - k } else { *k }; if r.down { shut(a, m) } else { shut(m, a) } }).count() as i32 };
        let ages: Vec<f32> = (0..f.rooms.len()).map(|r| age(f, r)).collect();
        let (hangs, strain) = weighs(f);
        for r in 0..f.rooms.len() {
            let all: Vec<&Run> = runs.iter().filter(|k| k.room == r as i16).collect();
            let push = all.iter().map(|k| (depth(k).min(DEEP) * (k.to - k.from).min(LONG)) as f32 / (DEEP * LONG) as f32).fold(0., f32::max);
            form.rooms[r] = ails(f, r, push * ages[r], strain[r] * ages[r]);
        }

        // The tiles of wall that earth comes through, and whether one is in the middle of it.
        let mut torn = BTreeMap::new();
        for run in &runs {
            let room = usize::try_from(run.room).ok();
            let mut why = room.map_or(Cause::Hand, |r| form.rooms[r]);
            // Dice of its own for each stretch, so that none of them moves another's.
            let mut dice = Rng::named(f.seed, &format!("run{}:{}:{}:{}:{}", f.depth, run.line, run.from, run.down, run.into));
            if why == Cause::Load { why = Cause::Hand; }
            // Only the side with the hill behind it is pushed in.
            if why == Cause::Earth && runs.iter().filter(|o| o.room == run.room).any(|o| (depth(o) * (o.to - o.from), -o.line, o.down) > (depth(run) * (run.to - run.from), -run.line, run.down)) { why = Cause::Hand; }
            // Whatever room it is part of, rock is no wall.
            if (run.from..run.to).any(|s| { let t = run.line - (run.into > 0) as i32; if run.down { wild(t, s) } else { wild(s, t) } }) { why = Cause::Dug; }
            if matches!(why, Cause::True | Cause::Dug) { continue; }
            let long = run.to - run.from;
            let line = wander(&mut dice, long, 4);
            // Whoever set the lowest course looked no further than the next stone.
            let toes = wander(&mut dice, long, 2);
            // Earth pushes in at one place, and the wall on either side of it stands: nobody takes a wall that slants whole for one
            // that is giving way. Water makes it belly here more and there less, and not at one height.
            let worst = run.from + long * dice.int(90, 166) / 256;
            if why == Cause::Earth {
                for s in (worst - 1..=worst + 1).filter(|s| *s >= run.from && *s < run.to) {
                    let (x, y, k) = match (run.down, run.into < 0) { (true, true) => (run.line, s, 0), (false, true) => (s, run.line, 1), (true, false) => (run.line - 1, s, 2), _ => (s, run.line - 1, 3) };
                    torn.insert((y * w + x) * 4 + k, s == worst);
                }
            }
            // It stands on ground that gave here and not there, so it has come apart into stretches, each a little lower or higher.
            let mut s = run.from;
            while s < run.to {
                let (on, by) = (s + dice.int(1, 4), dice.int(0, SUNK));
                for s in s..on.min(run.to) { sinks(&mut form.sunk, w, run, s, by as u8); }
                s = on;
            }
            let swell: Vec<i32> = (0..=long).map(|_| dice.int(150, 257)).collect();
            let place = |s: i32| if run.down { corner(run.line, s) } else { corner(s, run.line) };
            let pins: Vec<i32> = (run.from..=run.to).filter(|s| fixed[place(*s)]).collect();
            for s in run.from..=run.to {
                let near = pins.iter().map(|p| (p - s).abs()).min().unwrap_or(EASE);
                let k = ease(near, EASE) * (long + 1).min(4) / 4;
                // Most in the middle of a stretch, and still a good deal at its ends.
                let t = (s - run.from) * 256 / long.max(1);
                let hump = 90 + 166 * (4 * t * (256 - t) / 256) / 256;
                let (slip, swell) = (256 - ease((s - worst).abs(), SLIP), swell[(s - run.from) as usize]);
                // Whatever else befell it, it was laid by eye, and more truly when the house was young.
                let eye = line[(s - run.from) as usize] * room.map_or(100, |r| 80 + (ages[r] * 20.) as i32) / 100;
                let lower = |v: i32| if v > 0 { v * LOW / BACK[0] } else { v * TOE / OVER };
                let (low, toe) = (lower(eye), lower(toes[(s - run.from) as usize]));
                let [foot, belly, head] = match why {
                    Cause::Thrust => [toe - 6, low, 24 + eye * 3 / 4],
                    Cause::Earth => { let by = [38, 6, -30].map(|v| v * slip / 256 * swell.max(200) / 256); let rest = 256 - slip * 3 / 4; [by[0] + toe * rest / 256, by[1] + low * rest / 256, by[2] + eye * rest / 256] },
                    Cause::Water => { let by = [38, -30 * swell / 256, 30 * swell / 256].map(|v| v * hump / 256); [by[0] + toe * 2 / 3, by[1] + low, by[2] + eye * 2 / 3] },
                    _ => [toe, low * 3 / 5, eye],
                };
                let c = &mut form.at[place(s)];
                if c.why == Cause::Dug { continue; }
                let axis = !run.down as usize;
                for (to, v) in [(&mut c.foot, foot), (&mut c.belly, belly), (&mut c.head, head)] { to[axis] = (run.into * v * k / 256) as i8; }
                if foot != 0 || belly != 0 || head != 0 { c.why = why; }
                if why == Cause::Water {
                    let [low, _, high] = form.knots[place(s)];
                    form.knots[place(s)][1] = snap((low + BELLY * (0.75 + (swell - 150) as f32 / 150.)).min(high - 0.4));
                }
            }
        }
        form.hang(f, &shut, &held, &hangs, &[&strain[..], &ages[..]]);
        let lips: Vec<(usize, [i8; 2])> = (0..n).filter(|&i| fixed[i] && form.at[i].foot != [0; 2] && form.at[i].why == Cause::True).map(|i| (i, form.at[i].foot)).collect();
        for y in 0..=h { for x in 0..=w { form.keep(x, y, &shut, fixed[corner(x, y)]); } }
        for (i, foot) in lips { form.at[i] = Corner { foot, why: Cause::Dug, ..Default::default() }; }
        let kept: Vec<f32> = ages.iter().zip(&form.rooms).map(|(a, why)| if matches!(why, Cause::True | Cause::Dug) { 0. } else { *a }).collect();
        form.wear(f, &shut, &fixed, &kept, &torn);
        form.lay(f, &shut, &ages);
        form
    }

    /// One corner of the grid.
    pub fn corner(&self, x: i32, y: i32) -> Corner { if x < 0 || y < 0 || x > self.w || y > self.h { Corner::default() } else { self.at[(y * (self.w + 1) + x) as usize] } }
    /// Where the way of a corner bends, in the height of the world: the highest ground about it, up to where the foot's offset
    /// holds; the belly; and the lowest ceiling, from where the head's holds. A face is cut at these, so that every end of an
    /// edge is one of the three and nobody works out anything in between.
    pub fn knots(&self, x: i32, y: i32) -> [f32; 3] { if x < 0 || y < 0 || x > self.w || y > self.h { [0., 1., 2.5] } else { self.knots[(y * (self.w + 1) + x) as usize] } }
    /// How far east and south a corner is at a height.
    pub fn offset(&self, x: i32, y: i32, z: f32) -> [i8; 2] {
        let (c, [low, mid, high]) = (self.corner(x, y), self.knots(x, y));
        let between = |a: [i8; 2], b: [i8; 2], from: f32, to: f32| { let t = ((z - from) / (to - from)).clamp(0., 1.); [0, 1].map(|k| (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t).round() as i8) };
        let more = self.more(x, y);
        if more.is_empty() { return if z <= low { c.foot } else if z < mid { between(c.foot, c.belly, low, mid) } else if z < high { between(c.belly, c.head, mid, high) } else { c.head }; }
        // The nearest bend below and above.
        let (mut under, mut over) = ((f32::MIN, c.foot), (f32::MAX, c.head));
        for (at, off) in [(low, c.foot), (mid, c.belly), (high, c.head)].into_iter().chain(more.iter().map(|b| (b.z, b.off))) {
            if at <= z && at >= under.0 { under = (at, off); }
            if at >= z && at <= over.0 { over = (at, off); }
        }
        if under.0 == f32::MIN { c.foot } else if over.0 == f32::MAX { c.head } else if over.0 <= under.0 { under.1 } else { between(under.1, over.1, under.0, over.0) }
    }
    /// Where a point on the face of a wall has gone with the wall. A point that is on no line of the grid stays.
    pub fn moved(&self, [x, y, z]: [f32; 3]) -> [f32; 2] {
        let off = |v: f32| (v - v.round()).abs();
        if off(x).min(off(y)) > NEAR { return [x, y]; }
        let (down, along) = if off(x) <= off(y) { (true, y) } else { (false, x) };
        let (line, from, t) = (if down { x } else { y }.round() as i32, along.floor() as i32, along - along.floor());
        let [a, b] = [from, from + 1].map(|s| if down { self.offset(line, s, z) } else { self.offset(s, line, z) });
        [0, 1].map(|k| [x, y][k] + (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t) / UNIT)
    }
    /// These tiles stand upright and square after all, and every wall that meets them does so there.
    pub fn upright(mut self, tiles: &[(i32, i32)]) -> Form {
        let wide = self.w + 1;
        let corners: BTreeSet<i32> = tiles.iter().flat_map(|(x, y)| [0, 1, wide, wide + 1].map(|c| y * wide + x + c)).collect();
        // A bite is cut at both of its ends, so it goes when one of them does.
        let w = self.w;
        self.bites.retain(|i, _| { let (x, y) = (i / 4 % w, i / 4 / w); let c = y * wide + x; ![[c, c + wide], [c, c + 1], [c + 1, c + wide + 1], [c + wide, c + wide + 1]][(i % 4) as usize].iter().any(|c| corners.contains(c)) });
        self.fills.retain(|i, _| { let (t, c) = (i / 4, i % 4); !corners.contains(&((t / w + (c >> 1)) * wide + t % w + (c & 1))) });
        for i in corners {
            self.more.remove(&i);
            self.nicks.remove(&i);
            self.knots[i as usize][2] += hung(self.at[i as usize].sag);
            self.at[i as usize] = Corner::default();
        }
        self
    }
    /// Less of it all, for looking at how much is enough. 0 to 1.
    pub fn scaled(mut self, by: f32) -> Form {
        for (c, k) in self.at.iter_mut().zip(&mut self.knots) {
            k[2] += hung(c.sag) - hung((c.sag as f32 * by).round() as u8);
            for v in [&mut c.foot, &mut c.belly, &mut c.head].into_iter().flatten() { *v = (*v as f32 * by).round() as i8; }
            c.sag = (c.sag as f32 * by).round() as u8;
        }
        for b in self.more.values_mut().flatten() { b.off = b.off.map(|v| (v as f32 * by).round() as i8); }
        for b in self.bites.values_mut() { b.back *= by; }
        for n in self.nicks.values_mut() { n.deep = (n.deep as f32 * by).round() as i8; }
        if by == 0. { (self.more, self.bites, self.nicks) = Default::default(); }
        self
    }

    fn bends(&mut self, f: &Floor, shut: &impl Fn(i32, i32) -> bool) {
        for y in 0..=self.h { for x in 0..=self.w {
            let (mut low, mut high) = (f32::MIN, f32::MAX);
            for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
                if shut(a, b) { continue; }
                let i = (b * f.w + a) as usize;
                low = low.max(f.ground[i]);
                high = high.min(f.ceil[i]);
            }
            if low > f32::MIN { let low = snap(low); let high = snap(high).max(low + BELLY + 0.5); self.knots[(y * (self.w + 1) + x) as usize] = [low, low + BELLY, high]; }
        } }
    }

    /// Rock: at each height as far back as it happens to be. `keep` turns it the right way and holds it to its bounds.
    fn dig(&mut self, i: usize, rock: usize) {
        let roll = |k: u32| { let mut r = Rng::new((i as u32).wrapping_mul(0x9e37_79b1) ^ k.wrapping_mul(0xc2b2_ae35)); r.next(); r.int(0, 256) };
        // In 254ths: from, and by how much more.
        let far = [(0, 38), (8, 30), (0, 66)].map(|(from, more)| { let k = roll(more as u32 + from as u32 * 64); if rock == 3 { -(8 + 22 * k / 256) } else { from + more * k / 256 + if rock == 1 { 25 } else { 0 } } });
        self.at[i] = Corner { foot: [far[0] as i8; 2], belly: [far[1] as i8; 2], head: [far[2] as i8; 2], sag: 0, why: Cause::Dug };
        let [low, _, high] = self.knots[i];
        self.knots[i][1] = snap(low + ((high - low) * 0.62).min(0.8 + 0.8 * roll(7) as f32 / 256.));
    }

    /// The roof hangs as `frame` has it hang: what the lens for loads shows and what the eye sees are one. Where it meets a wall no
    /// two beams' ends have settled alike.
    fn hang(&mut self, f: &Floor, shut: &impl Fn(i32, i32) -> bool, held: &[bool], hangs: &[f32], [strain, ages]: &[&[f32]; 2]) {
        let mut most = vec![0f32; f.rooms.len()];
        for (i, h) in hangs.iter().enumerate() { if let Ok(r) = usize::try_from(f.room_at[i]) { most[r] = most[r].max(*h); } }
        for y in 1..self.h { for x in 1..self.w {
            let i = (y * (self.w + 1) + x) as usize;
            if held[i] { continue; }
            let round = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].map(|t| (shut(t.0, t.1), (t.1 * f.w + t.0) as usize));
            let open: Vec<usize> = round.iter().filter(|t| !t.0).map(|t| t.1).collect();
            let Some(first) = open.first().map(|i| f.room_at[*i]) else { continue };
            if open.iter().any(|i| f.room_at[*i] != first) { continue; }
            let mut d = Rng::new((i as u32).wrapping_mul(0x9e37_79b1) ^ f.seed);
            d.next();
            let r = usize::try_from(first).ok();
            if r.is_some_and(|r| matches!(self.rooms[r], Cause::True | Cause::Dug)) { continue; }
            if open.len() == 4 {
                let c = &mut self.at[i];
                for k in 0..2 { (c.foot[k], c.head[k]) = (((d.unit() * 2. - 1.) * ASTRAY[0] as f32) as i8, ((d.unit() * 2. - 1.) * ASTRAY[1] as f32) as i8); }
                c.belly = c.foot;
                if c.why == Cause::True { c.why = Cause::Load; }
            }
            // A passage has a beam to every tile, and each has gone its own way.
            let old = r.map_or(1., |r| ages[r]);
            let sag = if open.len() < 4 { SETTLED * old * d.unit() } else if let Some(r) = r { SAG as f32 * (strain[r] * old / GIVES).clamp(TIRED * old, 1.) * open.iter().map(|i| hangs[*i]).sum::<f32>() / 4. / most[r].max(1e-3) * (0.7 + 0.3 * d.unit()) } else { SAG as f32 * (0.3 + 0.7 * d.unit()) };
            let free = open.iter().map(|&i| f.ceil[i] - f.ground[i] - ROOM).fold(f32::MAX, f32::min);
            self.at[i].sag = sag.min(free * UNIT).max(0.) as u8;
            if self.at[i].sag > 0 && self.at[i].why == Cause::True { self.at[i].why = Cause::Load; }
            self.knots[i][2] -= hung(self.at[i].sag);
        } }
    }

    /// Within its bounds, whatever was asked for.
    fn keep(&mut self, x: i32, y: i32, shut: &impl Fn(i32, i32) -> bool, fixed: bool) {
        let i = (y * (self.w + 1) + x) as usize;
        let [low, mid, high] = self.knots[i];
        let c = &mut self.at[i];
        if fixed { *c = Corner { sag: c.sag, why: if c.sag > 0 { c.why } else { Cause::True }, ..Default::default() }; return; }
        let round = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].map(|t| shut(t.0, t.1));
        let rock = round.iter().filter(|s| **s).count();
        let axis = [round[0] as i32 + round[2] as i32 - round[1] as i32 - round[3] as i32, round[0] as i32 + round[1] as i32 - round[2] as i32 - round[3] as i32];
        for (k, side) in axis.into_iter().enumerate() {
            // Which way the rock is; nowhere, and it stays.
            let into = -side.signum();
            // Rock says only how far; which way is worked out here. In its corners it may be filled as far as nobody's feet can get.
            if c.why == Cause::Dug { for v in [&mut c.foot[k], &mut c.belly[k], &mut c.head[k]] { *v = (*v as i32 * into) as i8; } }
            if rock == 0 { continue; }
            let (back, out) = match rock { 4 => (0, [0; 3]), 1 => (BACK[1], [0; 3]), _ => (BACK[0], [TOE, OUT, OVER]) };
            let hold = |v: i8, back: i32, at: usize| if into == 0 { 0 } else { ((v as i32 * into).clamp(-out[at], back) * into) as i8 };
            (c.foot[k], c.belly[k], c.head[k]) = (hold(c.foot[k], back.min(LOW), 0), hold(c.belly[k], back.min(LOW), 1), hold(c.head[k], back, 2));
            // Between the belly and the top it goes back no further than it may where a chest is.
            let (belly, head) = (c.belly[k] as f32 * into as f32, c.head[k] as f32 * into as f32);
            let t = (low + CHEST - mid) / (high - mid);
            if t >= 1. { c.head[k] = hold(c.head[k], back.min(LOW), 2); }
            else if t > 0. && belly + (head - belly) * t > LOW as f32 { c.head[k] = ((belly + (LOW as f32 - belly) / t).floor() as i32 * into) as i8; }
        }
        if c.foot == [0; 2] && c.belly == [0; 2] && c.head == [0; 2] && c.sag == 0 { c.why = Cause::True; }
    }
}

/// A tile of wall that earth has come through: the open tile before it, on which side of that (west, north, east, south), and
/// whether it is the middle of the hole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Torn { pub x: i32, pub y: i32, pub side: usize, pub middle: bool }
/// Where earth has come through on a floor as it begins. Where, and not how anything leans, so the rules may ask it.
pub fn torn(f: &Floor) -> Vec<Torn> {
    Form::of(f).bites.iter().filter(|b| b.1.torn).map(|(i, b)| Torn { x: i / 4 % f.w, y: i / 4 / f.w, side: (i % 4) as usize, middle: b.middle }).collect()
}

/// How old a room is, 1 for the oldest. Whoever knows better one day says it here, and nowhere else. The body of a house was there before its wings; what is only dug was dug from the stairs on.
pub fn age(f: &Floor, r: usize) -> f32 {
    let (wing, wings) = (f.site(r).wing as usize, f.plan.wings.len());
    let late = if wings > 1 { wing as f32 / (wings - 1) as f32 } else { r as f32 / f.rooms.len().max(2) as f32 };
    1. - YOUNG * late.min(1.)
}

/// How far the roof hangs over each tile, as it was built, and how much that is for what each room's is made of: 1 is all it stands.
fn weighs(f: &Floor) -> (Vec<f32>, Vec<f32>) {
    let mut hangs = vec![0.; f.tiles.len()];
    // What was broken open or carried off since was there when it settled.
    let was = (!f.opened.is_empty()).then(|| { let mut g = f.clone(); for &i in &f.opened { g.tiles[i] = Tile::Wall; } g });
    let f = was.as_ref().unwrap_or(f);
    let rests: Vec<Rest> = f.things.iter().filter(|t| holds_roof(t.kind)).map(|t| Rest { load: Load::Roof, on: On::Thing(t.id) }).collect();
    let strain = (0..f.rooms.len()).map(|r| {
        if proud(f, r) { return 0.; }
        let frame = Frame::of(f, &rests, &[], r as i16);
        for b in &frame.bays { hangs[b.tile] = b.hangs; }
        let soft = match f.rooms[r].biome { Biome::Timber => 1., Biome::Moss | Biome::Bone => 0.8, Biome::Cistern => 0.7, Biome::Stone => 0.6, _ => 0.5 };
        frame.bays.iter().map(|b| b.hangs).fold(0., f32::max) / HANGS * soft
    }).collect();
    (hangs, strain)
}

/// Built by the best there were, and looked after; or not built at all.
fn proud(f: &Floor, r: usize) -> bool {
    let site = f.site(r);
    matches!(f.rooms[r].kind, RoomKind::Shrine | RoomKind::Vault | RoomKind::Arena) || matches!(site.purpose, Purpose::Chapel | Purpose::Throne) || site.shape == Shape::Cave
}

/// What ails a room. `push`: how much ground leans on it, `strain`: how much its roof has to bear, both for its age.
fn ails(f: &Floor, r: usize, push: f32, strain: f32) -> Cause {
    let m = &f.rooms[r];
    if f.site(r).shape == Shape::Cave { return Cause::Dug; }
    // What is looked after stays as it was built, until it is too old for that.
    if proud(f, r) && age(f, r) < NEW { return Cause::True; }
    let wet = (m.y..m.y + m.h).flat_map(|y| (m.x..m.x + m.w).map(move |x| (y * f.w + x) as usize)).filter(|&i| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Water).count();
    if wet > 3 { return Cause::Water; }
    if push >= PUSHED && push > strain { Cause::Earth } else if strain >= GIVES { Cause::Thrust } else if strain >= QUIET { Cause::Load } else { Cause::Hand }
}

/// How far down the wall is over the tile at `s` of a stretch.
fn sinks(to: &mut BTreeMap<i32, u8>, w: i32, run: &Run, s: i32, by: u8) {
    let (x, y, k) = match (run.down, run.into < 0) { (true, true) => (run.line, s, 0), (false, true) => (s, run.line, 1), (true, false) => (run.line - 1, s, 2), _ => (s, run.line - 1, 3) };
    to.insert((y * w + x) * 4 + k, by);
}

/// Every stretch of wall there is, in a fixed order.
fn runs(f: &Floor, shut: &impl Fn(i32, i32) -> bool) -> Vec<Run> {
    let mut all = vec![];
    for down in [true, false] {
        let (lines, long) = if down { (f.w, f.h) } else { (f.h, f.w) };
        for line in 0..=lines {
            // Between the tiles before and after the line, beside the edge from corner `s` to the next.
            let side = |s: i32| { let (a, b) = if down { ((line - 1, s), (line, s)) } else { ((s, line - 1), (s, line)) }; match (shut(a.0, a.1), shut(b.0, b.1)) { (true, false) => (-1, b), (false, true) => (1, a), _ => (0, a) } };
            let mut s = 0;
            while s < long {
                let (into, _) = side(s);
                let from = s;
                s += 1;
                if into == 0 { continue; }
                while s < long && side(s).0 == into { s += 1; }
                let (x, y) = side((from + s) / 2).1;
                all.push(Run { line, from, to: s, down, into, room: f.room_at[(y * f.w + x) as usize] });
            }
        }
    }
    all
}

/// Where the ground of a cave breaks off between four open tiles, how far its edge is from the corner: along a straight one to
/// either side, and at a turn always towards whichever side there is one tile of, so that a stair of tiles becomes a slant.
/// Feet go by the tile, so it is never far.
fn lip(g: [f32; 4], dice: &mut Rng) -> [i8; 2] {
    let (lo, hi) = g.iter().fold((f32::MAX, f32::MIN), |(a, b), g| (a.min(*g), b.max(*g)));
    if hi - lo <= LIP { return [0; 2]; }
    let up = g.map(|h| h > (lo + hi) / 2.);
    let n = up.iter().filter(|u| **u).count();
    let far = if n == 2 { dice.int(-56, 56) } else { dice.int(66, 76) };
    let to = (0..4).filter(|&k| up[k] == (n != 3)).fold([0, 0], |t, k| [t[0] + (k as i32 & 1) * 2 - 1, t[1] + (k as i32 >> 1) * 2 - 1]);
    to.map(|t| (t.signum() * far) as i8)
}

/// A line drawn by eye: it goes off slowly, is noticed, and brought back.
fn wander(dice: &mut Rng, long: i32, step: i32) -> Vec<i32> {
    let turn = dice.int(0, 2);
    let marks: Vec<i32> = (0..long / step + 3).map(|k| if (k + turn) % 2 == 0 { dice.int(-76, -40) } else { dice.int(66, 89) }).collect();
    let phase = dice.int(0, step * 2 - 1).min(step);
    (0..=long).map(|s| { let s = s + phase; let (k, t) = ((s / step) as usize, ease(s % step, step)); marks[k] + (marks[k + 1] - marks[k]) * t / 256 }).collect()
}
