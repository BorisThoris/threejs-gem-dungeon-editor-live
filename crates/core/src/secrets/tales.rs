//! Rooms where something has happened. What is seen there is so: nothing in the burnt room will burn, the blood runs to
//! whoever lost it, and the guard with empty hands goes for the weapon that lies where the thief got to.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::{Chip, SIDES};
use crate::ether::Body;
use crate::lost::Lost;
use crate::made::Made;
use crate::map::*;
use crate::place::Purpose;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::secrets::*;
use gem_matter::bank::ALIGHT;
use gem_matter::temper::{Temper, quenched};
use gem_matter::{Act, Figure, GRAIN, Meet, Part, Stuff, V, Zone, anatomy, meet, plan, pose, pitch, yaw};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tale { /// A fire has been through it, and had everything.
    Charred, /// Blood on the floor, and whose it is at the end of it.
    Bled, /// A guard with nothing in its hands, and across the room what is left of whoever took it.
    Disarmed, /// Iron that has stood too near what eats it.
    Eaten, /// Somebody knew about the wall, and did not get through.
    Dug, /// Two blades out of the same fire, each beside the tub it was cooled in.
    Cooled, /// Whoever went down last and did not come up, as that left them.
    Followed }
crate::pack::pack_enum!(Tale { Charred, Bled, Disarmed, Eaten, Dug, Cooled, Followed });

#[derive(Clone, Debug)]
pub struct Scene {
    pub tale: Tale, pub room: usize, /// Where it ends, and where it comes from.
    pub at: (f32, f32), pub from: (f32, f32), /// Whom it is about, and what they lost.
    pub who: Option<u32>, pub lost: Option<u32>,
    /// Tiles that are burnt, and what stood there: a crate, or a barrel.
    pub char: Vec<(i32, i32)>,
    /// Somebody has been in. Until then it stays as it was left.
    pub seen: bool,
}
crate::pack::pack!(Scene { tale, room, at, from, who, lost, char, seen });
impl Scene { fn new(tale: Tale, room: usize, at: (f32, f32)) -> Scene { Scene { tale, room, at, from: at, who: None, lost: None, char: vec![], seen: false } } }


impl World {
    /// Bare floor of a room, away from its doors.
    pub(crate) fn bare_floor(&self, room: usize) -> Vec<(f32, f32)> {
        let f = &self.floor;
        let r = &f.rooms[room];
        let mut out = vec![];
        for y in r.y..r.y + r.h { for x in r.x..r.x + r.w {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = f.idx(cx, cy);
            if f.room_at[i] != room as i16 || f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || f.doors.iter().any(|d| { let c = d.center(); (c.0 - cx).hypotenuse(c.1 - cy) < 1.8 }) { continue; }
            if !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) { out.push((cx, cy)); }
        } }
        out
    }
    pub(super) fn tell_tales(&mut self) {
        let mut rng = Rng::named(self.floor.seed, &format!("tale{}", self.floor.depth));
        // One that comes with the room it is in.
        if let Some(m) = self.floor.made.iter().find(|m| m.what == Made::Nest) { let r = m.room; self.tell_eaten(r); }
        if let Some(m) = self.floor.made.iter().find(|m| m.what == Made::Smithy) { let r = m.room; self.tell_cooled(r, &mut rng); }
        // A mine has its ore to tell of: a room where something happened has nothing in its walls.
        let mine = |r: usize| self.floor.site(r).purpose == Purpose::Mine;
        let mut rooms: Vec<usize> = self.floor.rooms.iter().filter(|r| r.kind == RoomKind::Normal && r.dist > 0 && self.floor.made_of(r.id).is_none() && !self.wondrous(r.id) && !mine(r.id)).map(|r| r.id).collect();
        rng.shuffle(&mut rooms);
        let mut kinds = [Tale::Charred, Tale::Bled, Tale::Disarmed];
        rng.shuffle(&mut kinds);
        let most = TALES[self.floor.depth.clamp(1, 3) as usize - 1];
        let mut told = 0;
        for k in kinds {
            if told >= most { break; }
            let at = rooms.iter().position(|&r| match k { Tale::Charred => self.tell_charred(r, &mut rng), Tale::Bled => self.tell_bled(r, &mut rng), _ => self.tell_disarmed(r, &mut rng) });
            if let Some(i) = at { rooms.remove(i); told += 1; }
        }
    }

    fn tell_charred(&mut self, room: usize, rng: &mut Rng) -> bool {
        let burnt: Vec<usize> = self.floor.things.iter().filter(|t| !t.gone && t.room == room && crate::ether::flammable(t.kind)).map(|t| t.id).collect();
        if burnt.iter().filter(|i| self.floor.things[**i].solid).count() < 3 { return false; }
        let mut s = Scene::new(Tale::Charred, room, (0., 0.));
        for i in burnt {
            // More than there may be of them fell to splinters as soon as somebody was there: wood for nothing.
            let room_left = self.lost.iter().filter(|l| l.shard.is_some()).count() < crate::tuning::remains::LEAVES;
            if room_left && matches!(self.floor.things[i].kind, ThingKind::Barrel | ThingKind::Crate) { self.burnt_long_ago(i); }
            let (x, y) = { let t = &mut self.floor.things[i]; t.gone = true; (t.x, t.y) };
            if self.floor.things[i].solid { self.unblock(x, y); }
            for d in SIDES.into_iter().chain([(0, 0)]) {
                let c = (x.floor() as i32 + d.0, y.floor() as i32 + d.1);
                if self.floor.tile(c.0 as f32 + 0.5, c.1 as f32 + 0.5) == Tile::Floor && self.floor.room_of(c.0 as f32 + 0.5, c.1 as f32 + 0.5) == room as i32 && !s.char.contains(&c) { s.char.push(c); }
            }
        }
        // What grew there went with it, and no spore cap is left to burst.
        let f = &self.floor;
        self.sim.caps.retain(|c| !f.things[*c].gone);
        for c in &s.char { self.growth_burnt(c.0, c.1); self.chars(c.0 as f32 + 0.5, c.1 as f32 + 0.5, crate::tuning::senses::CHARS, 255.); }
        // The middle of it.
        let n = s.char.len().max(1) as f32;
        let mid = s.char.iter().fold((0., 0.), |a, c| (a.0 + (c.0 as f32 + 0.5) / n, a.1 + (c.1 as f32 + 0.5) / n));
        let off = |c: &(i32, i32)| (c.0 as f32 + 0.5 - mid.0).hypotenuse(c.1 as f32 + 0.5 - mid.1);
        if let Some(c) = s.char.iter().min_by(|a, b| off(a).against(&off(b))) { s.at = (c.0 as f32 + 0.5, c.1 as f32 + 0.5); }
        // Somebody was in it.
        let bare = self.bare_floor(room);
        let by: Vec<_> = bare.into_iter().filter(|b| s.char.contains(&(b.0 as i32, b.1 as i32))).collect();
        if !by.is_empty() { let b = *rng.pick(&by); self.floor.add_thing(ThingKind::Bones, b.0, b.1, room).v = rng.int(0, 3) as u8; }
        self.secrets.scenes.push(s);
        true
    }

    fn tell_bled(&mut self, room: usize, rng: &mut Rng) -> bool {
        // Whoever is in there, has blood to lose and came on foot; or nobody any more.
        let who = self.mobs.iter().position(|m| m.room == room as i32 && m.walks() && crate::ether::parts(m.kind) && anatomy(m.figure()).bleeds == Some(Stuff::Blood));
        let bare = self.bare_floor(room);
        if bare.is_empty() { return false; }
        let at = who.map_or_else(|| *rng.pick(&bare), |i| (self.mobs[i].x, self.mobs[i].y));
        let steps = self.floor.steps(at);
        let doors: Vec<(f32, f32)> = self.floor.doors.iter().filter(|d| d.kind == DoorKind::Door && (d.room == room || d.other == room)).filter_map(|d| {
            let c = d.center();
            SIDES.iter().map(|s| (c.0 + s.0 as f32 * 1.01, c.1 + s.1 as f32 * 1.01)).find(|p| self.floor.room_of(p.0, p.1) == room as i32 && self.floor.door_at[self.floor.idx(p.0, p.1)] < 0)
        }).collect();
        let far = |p: &(f32, f32)| steps[self.floor.idx(p.0, p.1)];
        let Some(from) = doors.into_iter().filter(|p| (5..24).contains(&far(p))).max_by_key(|p| far(p)) else { return false };
        // The way it came, tile by tile.
        let (mut i, mut way) = (self.floor.idx(from.0, from.1), vec![]);
        while steps[i] > 0 {
            way.push(i);
            let w = self.floor.w as usize;
            let Some(n) = [i + 1, i - 1, i + w, i - w].into_iter().find(|n| steps[*n] < steps[i]) else { break };
            i = n;
        }
        // Running water would take it along, and that goes round whatever has been put down by now.
        self.stream_look();
        if way.iter().any(|i| self.floor.room_at[*i] != room as i16 || self.floor.tiles[*i] != Tile::Floor || { let (x, y) = ((*i as i32 % self.floor.w) as f32 + 0.5, (*i as i32 / self.floor.w) as f32 + 0.5); self.streams.place(&self.floor, x, y).is_some() }) { return false; }
        let mut s = Scene::new(Tale::Bled, room, at);
        s.from = from;
        let w = self.floor.w as usize;
        for (k, i) in way.iter().enumerate().skip(1) {
            // More of it the further it had to go.
            let much = 0.8 + 1.4 * k as f32 / way.len() as f32;
            let p = ((i % w) as f32 + rng.between(0.25, 0.75), (i / w) as f32 + rng.between(0.25, 0.75));
            self.pour(Stuff::Blood, p.0, p.1, much);
        }
        self.pour(Stuff::Blood, at.0, at.1, 3.);
        match who {
            Some(i) => {
                let m = &mut self.mobs[i];
                let f = m.figure();
                let part = [Zone::ArmL, Zone::LegL, Zone::ArmR, Zone::LegR].into_iter().find(|z| plan(f).slots.iter().any(|s| s.zone == *z));
                match part {
                    Some(z) => m.strip(&[z]),
                    // No arm to lose: a piece out of its side.
                    None => {
                        m.strip(&[]);
                        let mut parts = vec![];
                        pose(f, Act::Idle, 0., &mut parts);
                        let slots = &plan(f).slots;
                        let mut side: Vec<usize> = (0..slots.len()).filter(|i| !matches!(slots[*i].zone, Zone::Heart | Zone::Head)).collect();
                        side.sort_by(|a, b| { let y = |i: usize| parts[slots[i].part as usize].put(slots[i].at).1; y(*b).against(&y(*a)).then(a.cmp(b)) });
                        for &i in &side[..slots.len() / 6] { m.body.drop(&slots[i], i); }
                    }
                }
                m.hp = (m.hp + 1) / 2;
                s.who = Some(m.id);
            }
            None => { self.floor.add_thing(ThingKind::Bones, at.0, at.1, room).v = rng.int(0, 3) as u8; }
        }
        self.secrets.scenes.push(s);
        true
    }

    fn tell_disarmed(&mut self, room: usize, rng: &mut Rng) -> bool {
        let Some(i) = self.mobs.iter().position(|m| m.room == room as i32 && m.kind == MobKind::Bonehand) else { return false };
        let from = (self.mobs[i].x, self.mobs[i].y);
        let mut bare: Vec<_> = self.bare_floor(room).into_iter().filter(|b| (4. ..8.5).contains(&(b.0 - from.0).hypotenuse(b.1 - from.1))).collect();
        if bare.is_empty() { return false; }
        rng.shuffle(&mut bare);
        let at = bare[0];
        self.mobs[i].strip(&[Zone::Held]);
        let mut s = Scene::new(Tale::Disarmed, room, at);
        (s.from, s.who) = (from, Some(self.mobs[i].id));
        self.floor.add_thing(ThingKind::Bones, at.0, at.1, room).v = rng.int(0, 3) as u8;
        s.lost = Some(self.lies(self.mobs[i].figure(), at, rng.between(0., 3.1), 1., Some(self.mobs[i].id)));
        self.secrets.scenes.push(s);
        true
    }

    /// A weapon lies flat on the floor, or the first `share` of it. What nobody alive owns is worth nothing.
    fn lies(&mut self, f: Figure, at: (f32, f32), turn: f32, share: f32, owner: Option<u32>) -> u32 {
        let slots = &plan(f).slots;
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let place = |parts: &[Part], i: usize| parts[slots[i].part as usize].put(slots[i].at);
        let held: Vec<usize> = (0..slots.len()).filter(|i| slots[*i].zone == Zone::Held).collect();
        let mid = held.iter().fold(V::default(), |a, i| a + place(&parts, *i)) * (1. / held.len().max(1) as f32);
        // Its length is the way to whatever of it is furthest from its middle.
        let tip = held.iter().map(|i| place(&parts, *i) - mid).max_by(|a, b| a.len().against(&b.len())).unwrap_or(V(1., 0., 0.));
        let down = |a: f32| yaw(turn).then(pitch(a)).then(yaw(-tip.1.arctangent2(tip.0)));
        let e = tip.2.arctangent2(tip.0.hypotenuse(tip.1));
        let lay = if down(e).go(tip).2.abs() < down(-e).go(tip).2.abs() { down(e) } else { down(-e) };
        for p in &mut parts { *p = Part { at: lay.go(p.at - mid), turn: lay.then(p.turn) }; }
        let far = |i: usize| place(&parts, i);
        let reach = tip.len();
        let along = lay.go(tip).norm();
        let mut body = Body::of(f, false, 0);
        let whole = Body::of(f, true, 0);
        for &i in &held { if (far(i).dot(along) / reach + 1.) * 0.5 <= share { let s = whole.skin[i]; body.put(plan(f), i, crate::ether::Skin { worth: if owner.is_some() { s.worth } else { 0. }, ..s }); } }
        let low = held.iter().map(|i| far(*i).2).fold(f32::MAX, Alike::smaller);
        let mid = V(at.0, at.1, GRAIN * 0.5 - low);
        for p in &mut parts { p.at = p.at + mid; }
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure: f, body, parts, at: mid, v: V::default(), spin: V::default(), rests: true, t: 0., owner: owner.unwrap_or(u32::MAX), suit: None, shard: None, wear: None, limp: None });
        id
    }

    /// Whoever stands among the sacs has done so for a while.
    fn tell_eaten(&mut self, room: usize) {
        let Some(m) = self.mobs.iter_mut().find(|m| m.room == room as i32 && m.clad) else { return };
        let f = m.figure();
        if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        for (i, s) in plan(f).slots.iter().enumerate() {
            if !s.worn || s.stuff != Stuff::Iron { continue; }
            // Holes in it, more of them lower down; and rust round the holes.
            let h = parts[s.part as usize].put(s.at).2;
            let hole = gem_matter::sdf::hash2((s.at.0 * 9.).floor() as i32 + s.part as i32 * 31, (s.at.1 * 9.).floor() as i32 * 57 + (s.at.2 * 9.).floor() as i32, 3);
            if hole < 0.62 - 0.22 * h { m.body.drop(s, i); } else { m.body.stain_with(i, gem_matter::looks::Stain { rust: crate::tuning::stain::EATEN_RUSTS, ..Default::default() }); }
        }
        let mut s = Scene::new(Tale::Eaten, room, (m.x, m.y));
        s.who = Some(m.id);
        self.secrets.scenes.push(s);
    }

    /// By the water lies a pale blade that broke, and by the oil a blue one with nothing wrong with it.
    fn tell_cooled(&mut self, room: usize, rng: &mut Rng) {
        let tubs: Vec<(f32, f32, Stuff)> = self.floor.things.iter().filter(|t| !t.gone && t.room == room && t.kind == ThingKind::Tub).filter_map(|t| Some((t.x, t.y, crate::props::holds(t)?))).collect();
        let bare = self.bare_floor(room);
        let mut lie = vec![];
        for (x, y, bath) in tubs {
            let Some(t) = quenched(Stuff::Iron, ALIGHT / 2, bath) else { continue };
            // On dry floor, a step from it.
            let by = bare.iter().copied().filter(|b| !self.floor.made.iter().any(|m| m.lies.iter().any(|l| (l.x - b.0).hypotenuse(l.y - b.1) < 1.5)) && !lie.iter().any(|l: &(f32, f32, Temper, bool)| (l.0 - b.0).hypotenuse(l.1 - b.1) < 1.));
            let Some(b) = by.min_by(|a, b| (a.0 - x).hypotenuse(a.1 - y).against(&(b.0 - x).hypotenuse(b.1 - y))).filter(|b| (b.0 - x).hypotenuse(b.1 - y) < 2.3) else { continue };
            lie.push((b.0, b.1, t, t.hard()));
        }
        // One by itself says nothing.
        if lie.iter().filter(|l| l.3).count() == 0 || lie.iter().filter(|l| !l.3).count() == 0 { return; }
        let mut s = Scene::new(Tale::Cooled, room, (lie[0].0, lie[0].1));
        for (x, y, t, hard) in lie {
            let id = self.lies(Figure::Bonehand, (x, y), rng.between(0., 3.1), if hard { 0.6 } else { 1. }, None);
            let l = self.lost.last_mut().expect("just laid down");
            // Both have lain here a while, and lie here a while yet once somebody has come in.
            l.t = -crate::tuning::first::WAITS;
            if let Some((rgb, k)) = t.tint() { for g in l.body.skin.iter_mut().filter(|g| g.held && g.stuff == Stuff::Iron) { g.rgb = std::array::from_fn(|c| (g.rgb[c] as f32 + (rgb[c] as f32 - g.rgb[c] as f32) * k * 1.2) as u8); } }
            if hard { (s.at, s.lost) = ((x, y), Some(id)); } else { s.from = (x, y); }
        }
        self.secrets.scenes.push(s);
    }

    /// Some hollow has been tried before: a few bites out of the wall, a blade that did not last, and nobody.
    pub(super) fn tell_of_digging(&mut self) {
        let mut rng = Rng::named(self.floor.seed, &format!("dug{}", self.floor.depth));
        if self.secrets.hollows.is_empty() || !rng.chance(0.45) { return; }
        let h = self.secrets.hollows[rng.int(0, self.secrets.hollows.len() as i32 - 1) as usize].clone();
        let side = SIDES.iter().position(|s| *s == h.out).unwrap_or(0) as u8;
        let c = h.crack();
        let g = self.floor.ground_at(c.0, c.1);
        for k in 0..5 { self.building.mark(h.seam.0, h.seam.1, Chip { side, along: rng.between(0.25, 0.75), h: g + 0.7 + 0.16 * k as f32, r: rng.between(0.08, 0.15) }); }
        let front = (h.seam.0 as f32 + 0.5 + h.out.0 as f32, h.seam.1 as f32 + 0.5 + h.out.1 as f32);
        self.floor.add_thing(ThingKind::Bones, front.0, front.1, h.room).v = rng.int(0, 3) as u8;
        let mut s = Scene::new(Tale::Dug, h.room, c);
        s.from = front;
        let by = (front.0 + h.out.1 as f32 * 0.3, front.1 + h.out.0 as f32 * 0.3);
        s.lost = Some(self.lies(Figure::Bonehand, by, rng.between(0., 3.1), 0.55, None));
        self.secrets.scenes.push(s);
    }

    /// The one who was lost on this floor the last time somebody went down lies on it, wherever that is now, until the next has been.
    /// What they had on them is gone: they are there to be seen, and to show what ended them.
    pub(super) fn tell_followed(&mut self) {
        use crate::home::{Fate, Gone, Last};
        let Some(&Gone { end: Last { fate: Fate::Lost, depth, who }, by }) = self.home.gone.last() else { return };
        if !self.ways.above || depth != self.floor.depth || self.cycle > 0 { return; }
        let mut rng = Rng::named(self.floor.seed, &format!("followed{depth}"));
        let mut rooms: Vec<usize> = self.floor.rooms.iter().filter(|r| !matches!(r.kind, RoomKind::Start | RoomKind::Shop | RoomKind::Vault | RoomKind::Secret | RoomKind::Arena) && self.floor.made_of(r.id).is_none() && !self.wondrous(r.id) && !self.secrets.scenes.iter().any(|s| s.room == r.id)).map(|r| r.id).collect();
        rng.shuffle(&mut rooms);
        // Rather a room with nothing else to it.
        rooms.sort_by_key(|r| self.floor.rooms[*r].kind != RoomKind::Normal);
        let f = crate::heft::figure(who);
        let slots = &plan(f).slots;
        let (mut parts, mut body) = (vec![], Body::of(f, true, 0));
        pose(f, Act::Dead, 1., &mut parts);
        let lies: Vec<V> = body.skin.iter().zip(slots).filter(|(s, _)| s.held).map(|(_, s)| parts[s.part as usize].put(s.at)).collect();
        let low = lies.iter().map(|p| p.2).fold(f32::MAX, Alike::smaller);
        let mid = lies.iter().fold(V::default(), |a, p| a + *p) * (1. / lies.len().max(1) as f32);
        // Room to lie down in, whole, with a lantern beside them.
        let found = rooms.into_iter().find_map(|room| {
            let mut fit: Vec<(f32, f32, f32)> = self.bare_floor(room).into_iter().flat_map(|(x, y)| [0., FRAC_PI_2, PI, -FRAC_PI_2].map(|a| (x, y, a))).collect();
            rng.shuffle(&mut fit);
            fit.into_iter().find(|&(x, y, a)| { let lay = yaw(a); lies.iter().all(|p| { let q = lay.go(*p - mid); !self.shut(x + q.0, y + q.1, 0.) && self.floor.room_of(x + q.0, y + q.1) == room as i32 }) }).map(|at| (room, at))
        });
        let Some((room, (x, y, turn))) = found else { return };
        // Nothing in it is worth anything, and the lantern is out.
        for s in &mut body.skin { (s.worth, s.glow) = (0., 0); }
        let ends = by.unwrap_or(Stuff::Blood);
        if ends == Stuff::Ash {
            for i in 0..slots.len() { body.singe(i, FOLLOWED_SINGED); }
            self.chars(x, y, crate::tuning::senses::CHARS, 255.);
        }
        // It ate of them what it eats of anything.
        for (i, s) in slots.iter().enumerate() {
            let hole = gem_matter::sdf::hash2((s.at.0 * 9.).floor() as i32 + s.part as i32 * 31, (s.at.1 * 9.).floor() as i32 * 57 + (s.at.2 * 9.).floor() as i32, 3);
            if hole < FOLLOWED_EATEN && meet(ends, s.stuff) == Some((Meet::Eat, true)) { body.drop(s, i); }
            // Nor does the player get any of it into the store.
            else { self.sim.owing[s.stuff as usize] += 1; }
        }
        // What runs is still there. Anything harder let their own run.
        self.pour(if ends.row().flow.is_some() && !gem_matter::bank::sears(ends) { ends } else if ends == Stuff::Ash { Stuff::Ash } else { Stuff::Blood }, x, y, FOLLOWED_RUNS);
        let lay = yaw(turn);
        let to = V(x, y, GRAIN * 0.5 - low);
        for p in &mut parts { *p = Part { at: lay.go(p.at - V(mid.0, mid.1, 0.)) + to, turn: lay.then(p.turn) }; }
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure: f, body, parts, at: V(x, y, mid.2 + to.2), v: V::default(), spin: V::default(), rests: true, t: -crate::tuning::first::WAITS, owner: u32::MAX, suit: None, shard: None, wear: None, limp: None });
        let mut s = Scene::new(Tale::Followed, room, (x, y));
        s.lost = Some(id);
        self.secrets.scenes.push(s);
    }

    /// It is all as it was left until somebody comes in.
    pub(super) fn tales_step(&mut self) {
        for k in 0..self.secrets.scenes.len() {
            let about = self.party_spots();
            let s = &self.secrets.scenes[k];
            if s.seen { continue; }
            let (tale, room, at, from, who, lost) = (s.tale, s.room, s.at, s.from, s.who, s.lost);
            let mut seen = self.floor.rooms[room].visited;
            // Words wait until what was said before them has been read, and until somebody is there to be told.
            if tale == Tale::Followed { seen = self.anybody(|p| p.room == room as i32) && self.time >= self.notice_at + FOLLOWED_WAITS; }
            self.secrets.scenes[k].seen = seen;
            if seen && tale == Tale::Followed && let Some(g) = self.home.gone.last() { let say = format!("Somebody came this far before you, and no further. A {}.", g.end.who.info().name.to_lowercase()); self.each(|w| if w.player.room == room as i32 { w.say(say.clone()); }); }
            if let Some(l) = lost.and_then(|id| self.lost.iter_mut().find(|l| l.id == id)) { l.t = l.t.smaller(0.); }
            let Some(m) = who.and_then(|id| self.mobs.iter_mut().find(|m| m.id == id)) else { continue };
            if seen { if tale == Tale::Bled { m.body.leak = 40.; } }
            else if m.mode != Mode::Dead && (matches!(m.mode, Mode::Idle | Mode::Wander) || about.iter().all(|p| (m.x - p.0).hypotenuse(m.y - p.1) > STAYS)) { let to = if tale == Tale::Disarmed { from } else { at }; (m.x, m.y, m.px, m.py) = (to.0, to.1, to.0, to.1); }
        }
    }
}
