//! A shaft takes the bulb, the fire and the paid stroke along with it. Once down it belongs to the floor.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::{ether::Cut, map::{takes_blows, is_alight, ThingKind}, nav};
use crate::tuning::traps::{ROLL, RELEASE, TURNS};
use crate::{ether::Body, lost::Lost, takes::Wear};
use gem_matter::{Part, aim, plan, pose};
use gem_matter::arms::Force;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lodged {
    Wall(V),
    Thing(usize, usize),
    /// The bone, the place on it and the direction along the shaft, in that bone’s frame.
    Mob(u32, usize, V, V),
}
crate::pack::pack_enum!(Lodged { Wall(back), Thing(id, grain), Mob(id, part, at, along) });

pub(crate) fn arrow_figure(f: Figure) -> bool { (Figure::Arrow as usize..=Figure::BalmArrow as usize).contains(&(f as usize)) }
fn penetrable(s: Stuff) -> bool { matches!(s, Stuff::Flesh | Stuff::Cloth) || gem_matter::bank::fibrous(s) }

fn arrow_pose(f: Figure, tip: V, direction: V, parts: &mut Vec<Part>) {
    let turn = aim(direction, V(0., 0., 1.));
    let tail = tip - turn.2 * gem_matter::hands::SHAFT;
    pose(f, gem_matter::Act::Idle, 0., parts);
    for p in parts { *p = Part { at: tail + turn.go(p.at), turn: turn.then(p.turn) }; }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stop { Wall, Loose(usize), Thing(usize), Body(u32), Ground, Spent }

impl World {
    pub(crate) fn loose_shaft(&mut self, gun: bool) {
        let p = &mut self.player;
        let (draw, head) = (std::mem::take(&mut p.arms.draw), p.arms.head);
        if p.arms.shot.len() >= SHAFTS { return self.say("Too many shafts in the air."); }
        if !gun && p.arms.arrows == 0 { return self.say("No shafts. Cut more or take one up."); }
        if head == 4 && (!p.lamp_up || p.oil < TOW) { return self.say("Raise a burning lamp to light the tow."); }
        let bulb = p.arms.bulb();
        if (gun || matches!(head, 3 | 7 | 8)) && bulb.is_none() { return self.say("Fill that bulb first."); }
        let rune = match self.arm_shot() { Ok(r) => r, Err(e) => return self.say(e) };
        let p = &mut self.player;
        if head == 4 { p.oil -= TOW; }
        if gun { p.charges -= 1; } else { p.arms.arrows -= 1; }
        if let Some(i) = bulb {
            p.arms.bulbs[i] -= 1;
            if !gun && p.arms.bulbs[i] == 0 { p.arms.head = 0; }
        }
        if head == 4 && p.oil < TOW { p.arms.head = 0; }
        let (x, y, a, up) = (p.x, p.y, p.face, self.sim.pitch);
        let stats = p.handling();
        let a = if let Some(m) = p.loot.get(p.weapon) {
            let drift = crate::rng::Rng::named(m.seed() ^ self.sim.beat, "fletching").between(-1., 1.);
            a + drift * crate::tuning::loot::FLETCH * stats.spread * (1. - 0.6 * draw)
        } else { a };
        let speed = if gun { SHOT } else { BOW_SPEED.0 + (BOW_SPEED.1 - BOW_SPEED.0) * draw };
        let speed = speed * stats.speed * if bulb.is_some() { 0.85 } else { 1. };
        let v = V(a.cosine() * up.cosine(), a.sine() * up.cosine(), up.sine()) * speed;
        let at = V(x, y, p.z + p.eyes() - 0.1);
        let w = p.weapon;
        let damage = if bulb.is_some() { 1 } else { (1 + (draw * 2.).round() as i32 + stats.damage).max(1) };
        p.arms.shot.push(Shaft { at, v, head, damage, rune, left: w.info().reach * stats.reach });
        if gun { self.gun_fired(w); }
        else {
            let cells = ((self.seated() as u64 + 1) << 32) | u64::from(draw.to_bits());
            self.events.push(Event { kind: Ev::BowDraws, x, y, h: self.player.eyes() - 0.1, n: 2., cells, mob: None });
        }
        self.noise(x, y, w.info().noise * stats.noise, true);
        if gun { self.player.kick(crate::tuning::loot::KICK); self.gas_muzzle(); }
    }
    pub(crate) fn shafts_step(&mut self) {
        if self.player.arms.shot.is_empty() { return; }
        let mut all = std::mem::take(&mut self.player.arms.shot);
        all.retain_mut(|q| self.shaft_step(q));
        self.player.arms.shot = all;
    }
    fn shaft_step(&mut self, q: &mut Shaft) -> bool {
        let a = q.v.1.arctangent2(q.v.0);
        let count = ((q.v.len() * DT / STEP).ceil() as usize).clamp(1, 16);
        let dt = DT / count as f32;
        for _ in 0..count {
            let from = q.at;
            let to = from + q.v * dt;
            q.v.2 -= FALL * dt;
            q.left -= (to - from).len();
            let V(x, y, z) = to;
            let d = (x - from.0).hypotenuse(y - from.1);
            let slope = (z - from.2) / d.larger(0.001);
            let ground = self.floor.ground_at(x, y);
            let ceiling = self.floor.ceil_at(x, y);
            let wall = nav::flight(&self.floor, (from.0, from.1, from.2), a, slope, d);
            let wall = crate::masonry::stops(&self.floor, from.0, from.1, from.2, slope, a, wall).map_or(wall, |m| m.0);
            let (stop, along) = if self.floor.tile(x, y).open() && (z < ground || z > ceiling) {
                    let level = if z < ground { ground } else { ceiling };
                    let dy = z - from.2;
                    (Some(Stop::Ground), if dy.abs() > 0.001 { ((level - from.2) / dy).clamp(0., 1.) } else { 1. })
                } else if wall < d || !self.floor.tile(x, y).open() { (Some(Stop::Wall), wall / d.larger(0.001)) }
                else if let Some((k, u)) = self.piece_between(from, to, 0.) { (Some(Stop::Loose(k)), u) }
                else if q.left <= 0. { (Some(Stop::Spent), 1.) }
                else {
                    let things = self.floor.things.iter().filter(|t| !t.gone && (takes_blows(t.kind) || is_alight(t) || t.kind == ThingKind::Line && q.head == 6) && (t.x - x).hypotenuse(t.y - y) < WIDE && (z - self.floor.foot_of(t)).abs() < LOFT).map(|t| Stop::Thing(t.id));
                    let mobs = self.mobs.iter().filter(|m| m.fightable() && (m.x - x).hypotenuse(m.y - y) < m.girth() && (0. ..LOFT).contains(&(z - m.z - m.h))).map(|m| Stop::Body(m.id));
                    (things.chain(mobs).min(), 1.)
                };
            if let Some(hit) = stop {
                q.at = from + (to - from) * along;
                self.struck_by_shaft(q, hit, a);
                return false;
            }
            q.at = to;
        }
        true
    }
    fn struck_by_shaft(&mut self, q: &Shaft, hit: Stop, face: f32) {
        let V(x, y, z) = q.at;
        let h = z - self.floor.ground_at(x, y);
        let dir = q.v.norm();
        let cut = Cut::Ball { eye: V(x, y, h) - dir * WIDE, dir };
        let mut lodged = None;
        let mut tip = q.at;
        let points = matches!(q.head, 0 | 1 | 4 | 6);
        let back = q.at + dir * EMBED;
        let prev = self.sim.force.replace(if q.head == 2 { Force::BLUNT } else if q.head == 0 { Force::EDGE } else { Force::POINT });
        match hit {
            Stop::Loose(k) if q.head == 6 => {
                let l = &mut self.lost[k];
                if let Some(s) = &mut l.shard && !s.rooted && s.tie.is_none() && s.hinge_free() && s.moored == 0 {
                    l.v = (V(self.player.x - x, self.player.y - y, NEAR)).norm() * SWAT * (self.player.heft(self.delver) / s.mass.larger(1.)).smaller(1.);
                    l.rests = false; s.wakes();
                }
            }
            Stop::Loose(k) => self.shard_cut(k, q.damage, face, cut),
            Stop::Thing(i) => {
                let t = &self.floor.things[i];
                if q.head == 6 && t.kind == ThingKind::Line {
                    self.tug_chain(i);
                } else if takes_blows(t.kind) { self.chip(i, q.damage, face, cut); }
                else if q.head != 3 { self.spill(i, face); }
                if points && let Some((grain, touch)) = self.arrow_in_prop(i, q.at) {
                    tip = touch;
                    lodged = Some(Lodged::Thing(i, grain));
                }
            }
            Stop::Body(id) => {
                let mut mobs = std::mem::take(&mut self.mobs);
                if let Some(m) = mobs.iter_mut().find(|m| m.id == id) {
                    if points {
                        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
                        lodged = arrow_in_mob(m, q.at, dir, q.damage >= 3);
                    }
                    let before = V(m.x, m.y, m.z + m.h);
                    self.wound(m, q.damage, face, if q.head == 2 { BRACE } else { RECOVER }, cut);
                    // The cut can carry away an entire part. The point can hold in what remains beside it.
                    if let Some(Lodged::Mob(_, part, ..)) = lodged && !holds_part(m, part) {
                        let after = V(m.x, m.y, m.z + m.h);
                        lodged = arrow_in_mob(m, q.at + (after - before), dir, q.damage >= 3);
                    }
                }
                mobs.append(&mut self.mobs); self.mobs = mobs;
            }
            Stop::Wall => {
                let i = self.floor.idx(back.0, back.1);
                if points && penetrable(self.floor.faced(i)) && self.shut(back.0, back.1, back.2 - self.floor.ground_at(back.0, back.1)) { lodged = Some(Lodged::Wall(back)); }
            }
            _ => {}
        }
        self.sim.force = prev;
        match q.head {
            3 | 7 | 8 => {
                let s = match q.head { 3 => Stuff::Water, 7 => Stuff::Bile, _ => Stuff::Balm };
                self.pour(s, x, y, BULB);
            }
            4 if !self.doused_at(x, y) => { self.ignite_by(x, y, TOW, crate::blame::Spark::You); }
            _ => {}
        }
        if let Some(r) = q.rune { self.shot_rune(r, x, y); }
        self.noise(x, y, if q.head == 5 { SHOT } else { crate::tuning::noise::HIT }, true);
        let f = Figure::Arrow.look(q.head as usize);
        if !matches!(q.head, 3 | 7 | 8) {
            let v = if hit == Stop::Spent { q.v * 0.35 } else { dir * -NEAR + V(0., 0., 0.25) };
            self.put_arrow(f, tip, dir, v, lodged);
        }
    }

    fn arrow_in_prop(&self, id: usize, tip: V) -> Option<(usize, V)> {
        let t = &self.floor.things[id];
        if t.gone { return None; }
        let prop = self.prop(id);
        let mut parts = vec![];
        let f = crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut parts)?;
        let above = V(0., 0., self.floor.foot_of(t));
        let (i, slot) = closest_grain(f, &parts, tip - above, |i| prop.is_none_or(|p| p.body.skin.get(i).is_some_and(|s| s.held)))?;
        let stuff = prop.map_or(slot.stuff, |p| p.body.skin[i].stuff);
        let surface = parts[slot.part as usize].put(slot.at) + above;
        (penetrable(stuff) && (surface - tip).len() < WIDE).then_some((i, surface))
    }

    fn put_arrow(&mut self, f: Figure, tip: V, dir: V, recoil: V, anchor: Option<Lodged>) {
        let middle = tip - dir * (gem_matter::hands::SHAFT * 0.5 - EMBED);
        let above = V(0., 0., self.floor.ground_at(middle.0, middle.1));
        let at = middle - above;
        let mut parts = vec![];
        arrow_pose(f, tip + dir * EMBED - above, dir, &mut parts);
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        let wear = anchor.map(|arrow| Box::new(Wear { laid: true, arrow: Some(arrow), ..Default::default() }));
        let v = if anchor.is_some() { V::default() } else { recoil };
        let spin = V(-v.1, v.0, 0.) * 2.;
        self.lost.push(Lost { id, figure: f, body: Body::of(f, true, 0), parts, at, v, spin, rests: anchor.is_some(), t: 0.,
            owner: u32::MAX, suit: None, shard: None, wear, limp: None });
    }

    pub(crate) fn arrow_follows(&self, arrow: &mut Lost) {
        let Some(anchor) = arrow.wear.as_ref().and_then(|w| w.arrow) else { return };
        let still_whole = arrow.body.left as usize == plan(arrow.figure).slots.len() && arrow.t < LODGED;
        let holds = still_whole && match anchor {
            Lodged::Wall(back) => self.shut(back.0, back.1, back.2 - self.floor.ground_at(back.0, back.1)),
            Lodged::Thing(id, grain) => self.floor.things.get(id).is_some_and(|t| !t.gone)
                && self.prop(id).is_none_or(|p| p.body.skin.get(grain).is_some_and(|s| s.held)),
            Lodged::Mob(id, part, at, local) => self.mobs.iter().find(|m| m.id == id && !m.gone).is_some_and(|m| {
                if !holds_part(m, part) { return false; }
                let mut parts = vec![];
                m.stand(1., &mut parts, &mut [vec![], vec![]]);
                let Some(p) = parts.get(part) else { return false };
                let dir = p.turn.go(local);
                let tip = p.put(at) + V(0., 0., m.z);
                let middle = tip - dir * (gem_matter::hands::SHAFT * 0.5 - EMBED);
                let above = V(0., 0., self.floor.ground_at(middle.0, middle.1));
                arrow.at = middle - above;
                arrow_pose(arrow.figure, tip + dir * EMBED - above, dir, &mut arrow.parts);
                true
            }),
        };
        if !holds {
            arrow.wear = None;
            arrow.rests = false;
            arrow.t = 0.;
        }
    }

    pub(crate) fn recoverable_arrow(&self, l: &Lost) -> bool {
        arrow_figure(l.figure) && l.rests && l.body.hot == 0 && l.body.left as usize == plan(l.figure).slots.len()
            && !matches!(l.wear.as_ref().and_then(|w| w.arrow), Some(Lodged::Mob(id, ..)) if self.mobs.iter().any(|m| m.id == id && m.fightable()))
    }

    pub(crate) fn take_arrow(&mut self, id: u32) {
        if self.player.arms.arrows == u8::MAX { return; }
        let Some(k) = self.lost.iter().position(|l| l.id == id && self.recoverable_arrow(l)) else { return };
        let l = self.lost.swap_remove(k);
        self.player.arms.arrows += 1;
        self.emit(Ev::Rearm, l.at.0, l.at.1, 0.);
    }
    pub(crate) fn drop_stone(&mut self, rolling: bool) -> bool {
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        if !self.player.arms.stone || nav::ray(&self.floor, x, y, a, NEAR) < NEAR { return false; }
        let (s, c) = a.sine_cosine();
        let v = if rolling { V(c, s, 0.) * (ROLL * self.player.handling().speed) } else { V::default() };
        let at = V(x + c * NEAR, y + s * NEAR, RELEASE);
        let Some(k) = self.block_falls(Figure::Roundstone, at, a, Stuff::Stone, |_| true, v, V(-v.1, v.0, 0.) * TURNS) else { return false };
        self.shard_theirs(k); self.player.arms.stone = false; true
    }
    pub(crate) fn send_stone(&mut self) {
        if !self.drop_stone(true) { return self.say("No room to roll it."); }
        self.player.charges -= 1;
        let (x, y) = (self.player.x, self.player.y);
        self.player.kick(crate::tuning::loot::KICK); self.gas_muzzle(); self.noise(x, y, self.player.working_arm().noise, true); self.gun_fired(Ram);
    }
    pub(super) fn gather_load(&mut self) {
        let p = &self.player;
        let eligible = |l: &Lost| if l.figure == Figure::Roundstone { !p.arms.stone } else { self.recoverable_arrow(l) && p.arms.arrows < u8::MAX };
        let Some(k) = self.lost.iter().position(|l| eligible(l) && l.rests
            && l.shard.as_ref().is_none_or(|s| !s.rooted && s.tie.is_none() && s.hinge_free() && s.moored == 0)
            && l.body.left as usize == gem_matter::plan(l.figure).slots.len() && (l.at.0 - p.x).hypotenuse(l.at.1 - p.y) < POCKET && nav::clear(&self.floor, p.x, p.y, l.at.0, l.at.1, false)) else { return self.say("No whole shaft or stone in reach."); };
        let l = self.lost.swap_remove(k);
        if l.figure == Figure::Roundstone { self.player.arms.stone = true; } else { self.player.arms.arrows += 1; }
        self.emit(Ev::Rearm, l.at.0, l.at.1, 1.);
    }
}

/// Match the shaft to the surface that was actually in its path.
fn arrow_in_mob(m: &Mob, tip: V, dir: V, hard: bool) -> Option<Lodged> {
    let mut parts = vec![];
    m.stand(1., &mut parts, &mut [vec![], vec![]]);
    let tip = tip - V(0., 0., m.z);
    let (i, slot) = closest_grain(m.figure(), &parts, tip, |i| m.body.skin.get(i).is_some_and(|s| s.held))?;
    let stuff = m.body.skin[i].stuff;
    (penetrable(stuff) || hard && stuff == Stuff::Bone)
        .then(|| Lodged::Mob(m.id, slot.part as usize, slot.at, parts[slot.part as usize].turn.back(dir)))
}

fn holds_part(m: &Mob, part: usize) -> bool {
    plan(m.figure()).slots.iter().zip(&m.body.skin).any(|(slot, s)| s.held && slot.part as usize == part)
}

fn closest_grain(f: Figure, parts: &[Part], tip: V, holds: impl Fn(usize) -> bool) -> Option<(usize, &'static gem_matter::Slot)> {
    let touch = |s: &gem_matter::Slot| (parts[s.part as usize].put(s.at) - tip).len();
    plan(f).slots.iter().enumerate().filter(|(i, _)| holds(*i))
        .min_by(|(_, a), (_, b)| touch(a).against(&touch(b)))
}
