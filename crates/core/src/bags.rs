//! The satchel comes off the back and stands open on the floor. It is a loose thing like any other, and so is whatever was in it:
//! each stands there as its own body, with its own weight, to be looked at, taken out and put in, while the world goes on. Nothing
//! keeps a list of what is in it. What stands within it when it is taken up again is what it holds.
//!
//! The belt stays on. Whoever has no satchel on their back has the places of the belt and no others: `Player::slots` says so.

use crate::data::Item;
use crate::lying::Lies;
use crate::map::{SOLID, ThingKind};
use crate::nav::clear;
use crate::state::*;
use crate::tuning::{EYE_H, bags::*};
use gem_matter::{Act, Figure, GRAIN, Part, R, V, plan, pose, yaw};
use std::sync::OnceLock;

/// The turn in which a figure is least wide, standing on end, and how high its middle is then over what it stands on. Its middle is
/// where `lying::posed` turns it about.
fn on_end(f: Figure) -> (R, f32) {
    static ALL: [OnceLock<(R, f32)>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let mut parts: Vec<Part> = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let mid = crate::lying::side(f).mid;
        let at: Vec<V> = plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at) - mid).collect();
        let upright = R::ID;
        let ways = [upright, gem_matter::pitch(std::f32::consts::FRAC_PI_2), gem_matter::roll(std::f32::consts::FRAC_PI_2)];
        let wide = |r: &R| at.iter().map(|p| { let q = r.go(*p); q.0.hypot(q.1) }).fold(0., f32::max);
        // As it was made, unless another way it takes much less room.
        let best = ways.iter().copied().fold(ways[0], |a, b| if wide(&b) < wide(&a) * 0.8 { b } else { a });
        (best, at.iter().map(|p| -best.go(*p).2).fold(0., f32::max) + GRAIN * 0.5)
    })
}

impl Player {
    /// Whether there is a satchel on their back.
    pub fn wears_satchel(&self) -> bool { self.slots > BELT }
}

impl World {
    /// The middle of a satchel's bottom and how it is turned, if it stands open there.
    fn satchel_stands(&self, i: usize) -> Option<(V, R)> {
        if self.floor.things[i].kind != ThingKind::Satchel { return None; }
        let (_, at, turn) = self.goods_lie(i)?;
        if turn.go(V(0., 0., 1.)).2 < 0.95 { return None; }
        let foot = at - turn.go(crate::lying::side(Figure::Satchel).mid);
        Some((foot, turn))
    }
    /// Which place of that satchel a point is over, counted from 0, row by row.
    fn satchel_place(&self, i: usize, x: f32, y: f32) -> Option<usize> {
        let (foot, turn) = self.satchel_stands(i)?;
        let q = turn.back(V(x - foot.0, y - foot.1, 0.));
        let (a, b) = (q.0 / EACH + DEEP as f32 * 0.5, q.1 / EACH + WIDE as f32 * 0.5);
        (a >= 0. && b >= 0. && a < DEEP as f32 && b < WIDE as f32).then_some(a as usize * WIDE + b as usize)
    }
    /// Where that place is.
    fn satchel_spot(&self, i: usize, place: usize) -> Option<(f32, f32)> {
        let (foot, turn) = self.satchel_stands(i)?;
        let at = |n: usize, of: usize| (n as f32 + 0.5 - of as f32 * 0.5) * EACH;
        let q = foot + turn.go(V(at(place / WIDE, DEEP), at(place % WIDE, WIDE), 0.));
        Some((q.0, q.1))
    }
    /// The open satchel that a point is in, if there is one.
    pub fn satchel_at(&self, x: f32, y: f32) -> Option<usize> {
        self.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone && (t.x - x).abs() < 1. && (t.y - y).abs() < 1.).map(|t| t.id).find(|i| self.satchel_place(*i, x, y).is_some())
    }
    /// What stands in it: which things, and in which of its places.
    pub fn satchel_holds(&self, i: usize) -> Vec<(usize, usize)> {
        let mut all: Vec<(usize, usize)> = self.floor.things.iter().filter(|t| t.kind == ThingKind::Drop && !t.gone && !self.goes(t.id)).filter_map(|t| Some((t.id, self.satchel_place(i, t.x, t.y)?))).collect();
        all.sort_by_key(|a| (a.1, a.0));
        all
    }
    /// A loose thing is put down standing at a place, without falling.
    fn stands_there(&mut self, kind: ThingKind, n: i32, x: f32, y: f32, turn: R, h: f32) -> usize {
        let i = self.set_down(kind, x, y, self.floor.room_of(x, y).max(0) as usize);
        self.floor.things[i].n = n;
        self.lost.retain(|l| l.goods() != Some(i));
        self.lying.retain(|l| l.thing != i);
        self.lying.push(Lies { thing: i, turn, h, perched: false });
        i
    }
    fn into_satchel(&mut self, i: usize, item: Item, place: usize) {
        let (Some((x, y)), Some((_, turn))) = (self.satchel_spot(i, place), self.satchel_stands(i)) else { return };
        let (up, h) = on_end(crate::lying::look(item as usize, &self.lore.tint));
        self.stands_there(ThingKind::Drop, item as i32, x, y, turn.then(up), h + BOTTOM);
    }

    /// Off the back and open before the player, or on again if it stands within reach. Says why not.
    pub(crate) fn satchel_moves(&mut self) -> String {
        if self.phase != Phase::Play { return String::new(); }
        if self.player.wears_satchel() { return self.satchel_off(); }
        let (x, y) = (self.player.x, self.player.y);
        let near = self.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone && self.level_with(t.x, t.y)).map(|t| (t.id, (t.x - x).hypot(t.y - y))).filter(|t| t.1 < REACH).min_by(|a, b| a.1.total_cmp(&b.1));
        match near { Some((i, _)) => self.satchel_on(i), None => "Your satchel is not here.".into() }
    }
    fn satchel_off(&mut self) -> String {
        let (x, y, face, z) = (self.player.x, self.player.y, self.player.face, self.floor.ground_at(self.player.x, self.player.y));
        // Before one, or as near to that as there is room for all of it on level ground.
        let fits = |a: f32| {
            let (s, c) = a.sin_cos();
            let at = (x + c * OUT, y + s * OUT);
            let whole = [(0., 0.), (-1., -1.), (-1., 1.), (1., -1.), (1., 1.)].iter().all(|(p, q)| {
                let (p, q) = (p * DEEP as f32 * EACH * 0.5, q * WIDE as f32 * EACH * 0.5);
                let to = (at.0 + c * p - s * q, at.1 + s * p + c * q);
                let k = self.floor.idx(to.0, to.1);
                self.floor.tiles[k].open() && self.floor.flags[k] & SOLID == 0 && clear(&self.floor, x, y, to.0, to.1, false) && (self.floor.ground_at(to.0, to.1) - z).abs() < GRAIN * 2. && !self.floor.things.iter().any(|t| crate::ground::open(t) && self.floor.idx(t.x, t.y) == k)
            });
            whole.then_some((at, a))
        };
        let Some(((bx, by), a)) = [0., 0.4, -0.4, 0.8, -0.8, 1.2, -1.2].into_iter().find_map(|k| fits(face + k)) else { return "There is no room here to set the satchel down.".into() };
        let p = &mut self.player;
        let had: Vec<(usize, Item)> = (0..p.places()).filter_map(|k| Some((k, p.at(k)?))).collect();
        let slots = p.slots;
        // Its open side is to whoever set it down.
        let turn = yaw(a + std::f32::consts::PI);
        let mid = turn.go(crate::lying::side(Figure::Satchel).mid);
        let i = self.stands_there(ThingKind::Satchel, slots as i32, bx + mid.0, by + mid.1, turn, mid.2);
        self.player.carries(had.iter().filter(|h| h.0 < BELT).copied(), BELT);
        for (k, item) in had.into_iter().filter(|h| h.0 >= BELT) { self.into_satchel(i, item, (k - BELT).min(WIDE * DEEP - 1)); }
        self.emit(Ev::Satchel, bx, by, 0.);
        String::new()
    }
    /// Taken up, with whatever stands in it.
    pub(crate) fn satchel_on(&mut self, i: usize) -> String {
        if self.player.wears_satchel() { return "You have one on your back.".into(); }
        let slots = (self.floor.things[i].n.max(0) as usize).clamp(BELT + 1, 16);
        let mut all: Vec<Option<Item>> = (0..slots).map(|k| self.player.at(k)).collect();
        for (k, place) in self.satchel_holds(i) {
            let Some(item) = Item::from_index(self.floor.things[k].n as usize) else { continue };
            // In its own place, or in the next that is empty. What there is no room for is left where it is.
            let Some(to) = (BELT + place..slots).chain(BELT..slots).find(|p| all.get(*p) == Some(&None)) else { continue };
            all[to] = Some(item);
            self.floor.things[k].gone = true;
        }
        let (x, y) = { let t = &mut self.floor.things[i]; t.gone = true; (t.x, t.y) };
        self.player.carries(all.into_iter().enumerate().filter_map(|(k, i)| Some((k, i?))), slots);
        self.emit(Ev::Satchel, x, y, 1.);
        String::new()
    }
    /// What is in that place of the hand goes into the open satchel that is looked at, if one is. `None` if none is.
    pub(crate) fn puts_in(&mut self, place: usize) -> Option<String> {
        let (i, near) = self.satchel_looked_at()?;
        self.player.at(place)?;
        let taken: Vec<usize> = self.satchel_holds(i).iter().map(|h| h.1).collect();
        let most = (self.floor.things[i].n.max(0) as usize).saturating_sub(BELT).min(WIDE * DEEP);
        if taken.len() >= most { return Some("The satchel is full.".into()); }
        let far = |p: usize| (p / WIDE).abs_diff(near / WIDE) + (p % WIDE).abs_diff(near % WIDE);
        let to = (0..WIDE * DEEP).filter(|p| !taken.contains(p)).min_by_key(|p| (far(*p), *p))?;
        let item = self.player.take_from(place)?;
        self.into_satchel(i, item, to);
        self.emit(Ev::Satchel, self.player.x, self.player.y, 2.);
        Some(String::new())
    }
    /// The open satchel under the eyes and within an arm's reach, and which of its places they are on.
    pub fn satchel_looked_at(&self) -> Option<(usize, usize)> {
        let far = self.looked_at().filter(|d| *d < REACH)?;
        let (s, c) = self.player.face.sin_cos();
        let (x, y) = (self.player.x + c * far, self.player.y + s * far);
        let i = self.satchel_at(x, y).filter(|_| self.level_with(x, y))?;
        Some((i, self.satchel_place(i, x, y)?))
    }
    /// What in an open satchel the eyes are on: the one whose middle is nearest to the line of sight.
    pub(crate) fn satchel_points(&self) -> Option<usize> {
        let p = &self.player;
        let ((s, c), (up, on)) = (p.face.sin_cos(), self.sim.pitch.sin_cos());
        let sight = V(c * on, s * on, up);
        let near = self.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone && (t.x - p.x).hypot(t.y - p.y) < REACH + 0.5 && self.level_with(t.x, t.y));
        near.flat_map(|t| self.satchel_holds(t.id)).filter_map(|(k, _)| {
            let (_, at, _) = self.goods_lie(k)?;
            let to = V(at.0 - p.x, at.1 - p.y, at.2 - EYE_H);
            let along = to.dot(sight);
            Some((k, (to - sight * along).len())).filter(|o| along > 0. && o.1 < POINTS)
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|o| o.0)
    }
    /// What stands in any open satchel of this floor: the player's still, wherever they are.
    pub(crate) fn satchels_hold(&self) -> Vec<Item> {
        self.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone).flat_map(|t| self.satchel_holds(t.id)).filter_map(|(k, _)| Item::from_index(self.floor.things[k].n as usize)).collect()
    }
}
