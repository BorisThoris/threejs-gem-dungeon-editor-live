//! What time takes off a wall: edges that stick out are knocked about, a course has shifted, and a piece of the cornice lies
//! under where it was. More of it where the place is old. Nothing here is drawn or rolled for on the floor itself: a piece
//! is only missing where there is rubble at the foot of the wall already.

use super::*;

/// One more bend in the way of a corner. `tag` says which bends at the two ends of a face belong together.
#[derive(Clone, Copy, Debug)]
pub struct Bend { pub z: f32, pub off: [i8; 2], pub tag: u32 }

/// A stretch of one face that lies deeper than the rest of it, or stands out: from the bend `tag` to the bend `tag` + 1.
#[derive(Clone, Copy, Debug)]
pub struct Bite { pub back: f32, pub tag: u32, /// The wall is through there, and what is behind it shows.
    pub torn: bool }

/// Bends tagged from here up belong to a bite. Below are the three every corner has, and the nicks.
const BITES: u32 = 1 << 16;

impl Form {
    /// What bends there are in a corner's way besides its three.
    pub fn more(&self, x: i32, y: i32) -> &[Bend] { self.more.get(&(y * (self.w + 1) + x)).map_or(&[], |v| v) }
    /// What is wrong with the face on side `k` of an open tile: west, north, east, south.
    pub fn bite(&self, x: i32, y: i32, k: usize) -> Option<Bite> { self.bites.get(&((y * self.w + x) * 4 + k as i32)).copied() }

    /// Whether earth shows at a height of the world on the face on side `k` of an open tile.
    pub fn earth(&self, x: i32, y: i32, k: usize, z: f32) -> bool {
        let Some(b) = self.bite(x, y, k).filter(|b| b.torn) else { return false };
        let (a, c) = [((x, y), (x, y + 1)), ((x, y), (x + 1, y)), ((x + 1, y), (x + 1, y + 1)), ((x, y + 1), (x + 1, y + 1))][k];
        [a, c].iter().any(|e| { let at = |tag: u32| self.more(e.0, e.1).iter().find(|b| b.tag == tag).map(|b| b.z); at(b.tag).is_some_and(|from| z >= from) && at(b.tag + 1).is_none_or(|to| z <= to) })
    }

    pub(super) fn wear(&mut self, f: &Floor, shut: &impl Fn(i32, i32) -> bool, fixed: &[bool], ages: &[f32], torn: &[i32]) {
        let roll = |i: i32, k: u32| { let mut r = Rng::new((i as u32).wrapping_mul(0x9e37_79b1) ^ f.seed.wrapping_mul(31) ^ k.wrapping_mul(0xc2b2_ae35)); r.next(); r.unit() };
        let age = |x: i32, y: i32| if x < 0 || y < 0 || x >= f.w || y >= f.h { 0. } else { usize::try_from(f.room_at[(y * f.w + x) as usize]).map_or(0., |r| ages[r]) };
        // Edges that stick out into a room are where everybody and everything has knocked against.
        for y in 1..self.h { for x in 1..self.w {
            let i = y * (self.w + 1) + x;
            let round = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)];
            if fixed[i as usize] || self.at[i as usize].why == Cause::Dug || round.iter().filter(|t| shut(t.0, t.1)).count() != 1 { continue; }
            let old = round.iter().map(|t| age(t.0, t.1)).fold(0., f32::max);
            if roll(i, 1) >= old * NICKED { continue; }
            let [low, _, high] = self.knots[i as usize];
            let out = [0, 1].map(|k| { let rock = round.map(|t| shut(t.0, t.1) as i32); if k == 0 { rock[1] + rock[3] - rock[0] - rock[2] } else { rock[2] + rock[3] - rock[0] - rock[1] } });
            let z = low + 0.35 + (high - low - 0.8).max(0.) * roll(i, 2);
            let deep = NICK[0] + (NICK[1] - NICK[0]) * roll(i, 3);
            let (from, to) = (snap(z - 0.06 - 0.12 * roll(i, 4)), snap(z + 0.08 + 0.2 * roll(i, 5)));
            let most = |z: f32| if z < low + CHEST { LOW } else { BACK[1] };
            let way = |z: f32, deep: f32, tag: u32| {
                let was = self.offset(x, y, z);
                Bend { z, off: [0, 1].map(|k| (was[k] as i32 + out[k] * deep as i32).clamp(-most(z), most(z)) as i8), tag }
            };
            let nick = vec![way(from, 0., 10), way(snap(z), deep, 11), way(to, 0., 12)];
            self.more.insert(i, nick);
        } }
        let mut rubble = vec![false; f.tiles.len()];
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Rubble) { rubble[f.idx(t.x, t.y)] = true; }
        for y in 0..f.h { for x in 0..f.w {
            let i = y * f.w + x;
            if shut(x, y) || f.door_at[i as usize] >= 0 || self.at[(y * (self.w + 1) + x) as usize].why == Cause::Dug { continue; }
            let old = age(x, y);
            if old == 0. { continue; }
            let fallen = rubble[i as usize];
            for (k, (a, b)) in [(x - 1, y), (x, y - 1), (x + 1, y), (x, y + 1)].into_iter().enumerate() {
                let torn = torn.contains(&(i * 4 + k as i32));
                if !shut(a, b) || !fallen && !torn && roll(i * 4 + k as i32, 6) >= old * SHIFTED { continue; }
                let ends = [[(0, 0), (0, 1)], [(0, 0), (1, 0)], [(1, 0), (1, 1)], [(0, 1), (1, 1)]][k].map(|(p, q)| (x + p, y + q));
                let at = ends.map(|(p, q)| (q * (self.w + 1) + p) as usize);
                // Whatever hangs there hangs on a whole wall.
                if at.iter().any(|i| fixed[*i]) { continue; }
                let (low, high) = (self.knots[at[0]][0].max(self.knots[at[1]][0]), self.knots[at[0]][2].min(self.knots[at[1]][2]));
                let n = roll(i * 4 + k as i32, 7);
                let (from, to, back) = if torn { (low + TORN[0], low + TORN[1], TORN_DEEP) } else if fallen { (high - CORNICE, high + 9., CORNICE_DEEP) }
                    else { let z = low + COURSE * (2. + (n * ((high - low) / COURSE - 5.).max(0.)).floor()); (z, z + COURSE, if n < 0.4 { -COURSE_OUT } else { COURSE_IN * (0.5 + 0.5 * n) }) };
                // Where a chest is, a hole may be no deeper than the wall may stand back.
                let mut back = back;
                if from < low + CHEST {
                    let gone = ends.iter().flat_map(|e| [from, (from + to) / 2., to].map(|z| self.offset(e.0, e.1, z)[k % 2] as i32 * if k < 2 { -1 } else { 1 })).max().unwrap_or(0);
                    back = back.min((LOW - gone) as f32 / UNIT);
                }
                if back.abs() < 0.02 { continue; }
                let tag = BITES + (i as u32 * 4 + k as u32) * 2;
                let cuts: Vec<(usize, Bend)> = [(from, tag), (to, tag + 1)].into_iter().filter(|(z, _)| *z < high).flat_map(|(z, tag)| [0, 1].map(|n| (at[n], Bend { z: snap(z), off: self.offset(ends[n].0, ends[n].1, snap(z)), tag }))).collect();
                // Two bends at a corner never lie on one another.
                if cuts.iter().any(|(i, c)| self.knots[*i].iter().copied().chain(self.more.get(&(*i as i32)).into_iter().flatten().map(|b| b.z)).any(|z| (z - c.z).abs() < 0.02)) { continue; }
                for (i, c) in cuts { let v = self.more.entry(i as i32).or_default(); v.push(c); v.sort_by(|a, b| a.z.total_cmp(&b.z)); }
                self.bites.insert(i * 4 + k as i32, Bite { back, tag, torn });
            }
        } }
    }
}
