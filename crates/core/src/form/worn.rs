//! What time takes off a wall: edges that stick out are knocked about, a course has shifted, and a piece of the cornice lies
//! under where it was, unless somebody carried it off. More of it where the place is old. Nothing here is rolled for on the floor itself.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;

/// One more bend in the way of a corner. `tag` says which bends at the two ends of a face belong together.
#[derive(Clone, Copy, Debug)]
pub struct Bend { pub z: f32, pub off: [i8; 2], pub tag: u32 }

/// A stretch of one face that lies deeper than the rest of it, or stands out: from the bend `tag` to the bend `tag` + 1.
#[derive(Clone, Copy, Debug)]
pub struct Bite { pub back: f32, pub tag: u32, /// The wall is through there, and what is behind it shows.
    pub torn: bool, /// Earth lies deepest there.
    pub middle: bool, /// The face of it is gone, and rough stone shows.
    pub raw: bool }

/// A piece knocked off an edge that sticks out, from one height to another, and how far in on both sides, in 254ths. The faces
/// to either side end `wide` of a tile before the edge there.
#[derive(Clone, Copy, Debug)]
pub struct Nick { pub from: f32, pub to: f32, pub deep: i8 }
impl Nick { pub fn wide(&self) -> f32 { self.deep as f32 * 1.7 / UNIT } }

/// Bends tagged from here up belong to a bite, and from there up to a nick. Below are the three every corner has.
const BITES: u32 = 1 << 16;
const NICKS: u32 = 1 << 24;

impl Form {
    /// What bends there are in a corner's way besides its three.
    pub fn more(&self, x: i32, y: i32) -> &[Bend] { self.more.get(&(y * (self.w + 1) + x)).map_or(&[], |v| v) }
    /// Without what is told of a face as if by hand, for those sides of open tiles that are built of `real` stones: those stand where they lie, square and
    /// upright, and what is off them is off the stones. Where earth has come through it stays, for there it lies.
    pub fn laid(mut self, f: &Floor, real: impl Fn(i32, i32, usize) -> bool) -> Form {
        let (w, wide) = (self.w, self.w + 1);
        let mut square: BTreeSet<i32> = BTreeSet::new();
        for y in 0..self.h { for x in 0..w { for k in 0..4 {
            if !f.tiles[(y * w + x) as usize].open() || !real(x, y, k) { continue; }
            let c = y * wide + x;
            square.extend([[c, c + wide], [c, c + 1], [c + 1, c + wide + 1], [c + wide, c + wide + 1]][k]);
        } } }
        self.bites.retain(|i, b| b.torn || !real(i / 4 % w, i / 4 / w, (i % 4) as usize));
        self.nicks.retain(|i, _| !square.contains(i));
        for i in &square { self.at[*i as usize] = Corner::default(); }
        let kept: BTreeSet<u32> = self.bites.values().map(|b| b.tag).chain(self.nicks.keys().map(|i| NICKS + *i as u32 * 2)).flat_map(|t| [t, t + 1]).collect();
        for (i, v) in &mut self.more {
            v.retain(|b| kept.contains(&b.tag));
            if square.contains(i) { for b in v { b.off = [0; 2]; } }
        }
        self
    }
    /// What is wrong with the face on side `k` of an open tile: west, north, east, south.
    pub fn bite(&self, x: i32, y: i32, k: usize) -> Option<Bite> { self.bites.get(&((y * self.w + x) * 4 + k as i32)).copied() }

    /// What is knocked off the edge at a corner.
    pub fn nick(&self, x: i32, y: i32) -> Option<Nick> { self.nicks.get(&(y * (self.w + 1) + x)).copied().filter(|n| n.deep > 0) }

    /// Whether earth shows at a height of the world on the face on side `k` of an open tile.
    pub fn earth(&self, x: i32, y: i32, k: usize, z: f32) -> bool {
        let Some(b) = self.bite(x, y, k).filter(|b| b.torn) else { return false };
        let (a, c) = [((x, y), (x, y + 1)), ((x, y), (x + 1, y)), ((x + 1, y), (x + 1, y + 1)), ((x, y + 1), (x + 1, y + 1))][k];
        [a, c].iter().any(|e| { let at = |tag: u32| self.more(e.0, e.1).iter().find(|b| b.tag == tag).map(|b| b.z); at(b.tag).is_some_and(|from| z >= from) && at(b.tag + 1).is_none_or(|to| z <= to) })
    }

    pub(super) fn wear(&mut self, f: &Floor, shut: &impl Fn(i32, i32) -> bool, fixed: &[bool], ages: &[f32], torn: &BTreeMap<i32, bool>) {
        let roll = |i: i32, k: u32| { let mut r = Rng::new((i as u32).wrapping_mul(0x9e37_79b1) ^ f.seed.wrapping_mul(31) ^ k.wrapping_mul(0xc2b2_ae35)); r.next(); r.unit() };
        let age = |x: i32, y: i32| if x < 0 || y < 0 || x >= f.w || y >= f.h { 0. } else { usize::try_from(f.room_at[(y * f.w + x) as usize]).map_or(0., |r| ages[r]) };
        // Edges that stick out into a room are where everybody and everything has knocked against.
        for y in 1..self.h { for x in 1..self.w {
            let i = y * (self.w + 1) + x;
            let round = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)];
            if fixed[i as usize] || self.at[i as usize].why == Cause::Dug || round.iter().filter(|t| shut(t.0, t.1)).count() != 1 { continue; }
            let old = round.iter().map(|t| age(t.0, t.1)).fold(0., Alike::larger);
            if roll(i, 1) >= old * NICKED { continue; }
            let [low, _, high] = self.knots[i as usize];
            let out = [0, 1].map(|k| { let rock = round.map(|t| shut(t.0, t.1) as i32); if k == 0 { rock[1] + rock[3] - rock[0] - rock[2] } else { rock[2] + rock[3] - rock[0] - rock[1] } });
            let z = low + 0.35 + (high - low - 0.8).larger(0.) * roll(i, 2);
            let deep = NICK[0] + (NICK[1] - NICK[0]) * roll(i, 3);
            let (from, to) = (snap(z - 0.06 - 0.12 * roll(i, 4)), snap((z + 0.08 + 0.2 * roll(i, 5) + 1.4 * roll(i, 8).raised(2)).smaller(high - 0.1)));
            // Nowhere further back than a wall may be there, and that is least below the chest.
            let most = if from < low + CHEST { LOW } else { BACK[1] };
            let gone = [from, z, to].iter().flat_map(|z| { let o = self.offset(x, y, *z); [0, 1].map(|k| o[k] as i32 * out[k]) }).max().unwrap_or(0);
            let deep = (deep as i32).smaller(most - gone);
            if deep < NICK[0] as i32 / 2 { continue; }
            let cut = |z: f32, tag: u32| Bend { z, off: self.offset(x, y, z), tag };
            let cuts = vec![cut(from, NICKS + i as u32 * 2), cut(to, NICKS + i as u32 * 2 + 1)];
            self.more.insert(i, cuts);
            self.nicks.insert(i, Nick { from, to, deep: deep as i8 });
        } }
        let mut rubble = vec![false; f.tiles.len()];
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Rubble) { rubble[f.idx(t.x, t.y)] = true; }
        for y in 0..f.h { for x in 0..f.w {
            let i = y * f.w + x;
            if shut(x, y) || f.door_at[i as usize] >= 0 || self.at[(y * (self.w + 1) + x) as usize].why == Cause::Dug { continue; }
            let old = age(x, y);
            if old == 0. { continue; }
            let rubble = rubble[i as usize];
            for (k, (a, b)) in [(x - 1, y), (x, y - 1), (x + 1, y), (x, y + 1)].into_iter().enumerate() {
                // It comes down by the length, three tiles of it or what there is of them, and in one line.
                let (along, line) = if k % 2 == 0 { (y, x) } else { (x, y) };
                let first = along - along % LENGTH;
                let length = if k % 2 == 0 { first * f.w + line } else { line * f.w + first } * 4 + k as i32;
                let fallen = rubble || roll(length, 13) < old * FALLEN;
                let middle = torn.get(&(i * 4 + k as i32)).copied();
                let torn = middle.is_some();
                if !shut(a, b) || !fallen && !torn && roll(i * 4 + k as i32, 6) >= old * SHIFTED { continue; }
                let ends = [[(0, 0), (0, 1)], [(0, 0), (1, 0)], [(1, 0), (1, 1)], [(0, 1), (1, 1)]][k].map(|(p, q)| (x + p, y + q));
                let at = ends.map(|(p, q)| (q * (self.w + 1) + p) as usize);
                // Whatever hangs there hangs on a whole wall.
                if at.iter().any(|i| fixed[*i] && !fallen || self.nicks.contains_key(&(*i as i32))) { continue; }
                let (low, high) = (self.knots[at[0]][0].larger(self.knots[at[1]][0]), self.knots[at[0]][2].smaller(self.knots[at[1]][2]));
                // Where a lower roof begins at one of its ends there is no telling what the cornice would come off.
                if fallen && !torn && (0..2).any(|n| (f.ceil[i as usize] - self.knots[at[n]][2]).abs() > 0.01) { continue; }
                let n = roll(i * 4 + k as i32, 7);
                let (from, to, back) = if let Some(middle) = middle {
                        // Whole courses have come out, and fewer of them at either end.
                        let less = if middle { 0. } else { TORN_LESS };
                        (low + TORN[0] + less * (0.3 + 0.5 * n), (low + TORN[1] - less * (1.3 - n)).smaller(high - 0.2 - less * 0.5), TORN_DEEP)
                    } else if fallen { (high - CORNICE * (1. + roll(length, 7)), high + 9., CORNICE_DEEP) }
                    else { let z = low + COURSE * (2. + (n * ((high - low) / COURSE - 5.).larger(0.)).floor()); (z, z + COURSE, if n < 0.4 { -COURSE_OUT } else { COURSE_IN * (0.5 + 0.5 * n) }) };
                // Under a roof that hangs so low nothing came through.
                if torn && to < from + 0.45 { continue; }
                // Where a chest is, a hole may be no deeper than the wall may stand back.
                let mut back = back;
                if from < low + CHEST {
                    let gone = ends.iter().flat_map(|e| [from, (from + to) / 2., to].map(|z| self.offset(e.0, e.1, z)[k % 2] as i32 * if k < 2 { -1 } else { 1 })).max().unwrap_or(0);
                    back = back.smaller((LOW - gone) as f32 / UNIT);
                }
                if back.abs() < 0.02 { continue; }
                let down = fallen && !torn;
                let tag = BITES + if down { length as u32 } else { i as u32 * 4 + k as u32 } * 2;
                // A cornice that is gone follows the roof, so the next piece of it begins where this one ends.
                let from = |n: usize| if down { from + self.knots[at[n]][2] - high } else { from };
                let cuts: Vec<(usize, Bend)> = [([from(0), from(1)], tag), ([to; 2], tag + 1)].into_iter().filter(|(z, _)| z[0] < high).flat_map(|(z, tag)| [0, 1].map(|n| (at[n], Bend { z: snap(z[n]), off: self.offset(ends[n].0, ends[n].1, snap(z[n])), tag }))).collect();
                // Two bends at a corner never lie on one another.
                if cuts.iter().any(|(i, c)| self.knots[*i].iter().copied().chain(self.more.get(&(*i as i32)).into_iter().flatten().filter(|b| b.tag != c.tag).map(|b| b.z)).any(|z| (z - c.z).abs() < 0.02)) { continue; }
                for (i, c) in cuts { let v = self.more.entry(i as i32).or_default(); if v.iter().any(|b| b.tag == c.tag) { continue; } v.push(c); v.sort_by(|a, b| a.z.against(&b.z)); }
                self.bites.insert(i * 4 + k as i32, Bite { back, tag, torn, middle: middle == Some(true), raw: !torn && fallen });
            }
        } }
    }
}
