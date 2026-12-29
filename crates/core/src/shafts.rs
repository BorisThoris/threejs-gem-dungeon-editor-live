//! A shaft takes the bulb, the fire and the paid stroke along with it. Once down it belongs to the floor.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::{contact::Point, ether::Cut, map::{takes_blows, is_alight, ThingKind}, nav};
use crate::tuning::traps::{ROLL, RELEASE, TURNS};
use crate::{ether::Body, lost::Lost, places::PlaceId, takes::Wear};
use gem_matter::{Part, Zone, aim, plan, pose};
use gem_matter::arms::Force;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lodged {
    Wall(V),
    Thing(usize, usize),
    /// The bone, the place on it and the direction along the shaft, in that bone’s frame.
    Mob(u32, usize, V, V),
}
crate::pack::pack_enum!(Lodged { Wall(back), Thing(id, grain), Mob(id, part, at, along) });

pub(crate) const BOLT: u8 = 9;
/// Said to whoever draws or looses with nothing to loose.
pub(crate) const NO_SHAFTS: &str = "No shafts. Cut more or take one up.";

/// A shaft in flight on its current floor, with its firing seat and last drawn position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyingShaft { pub shot: Shaft, pub before: V, pub(crate) seat: u8 }
crate::pack::pack!(FlyingShaft { shot, before, seat });

pub(crate) enum Flight { Aloft, Stopped, Over(PlaceId, f32) }

impl Shaft {
    pub fn figure(&self) -> Figure {
        if self.head == BOLT { Figure::CrossbowBolt } else { Figure::Arrow.look(self.head.min(8) as usize) }
    }
}

pub(crate) fn arrow_figure(f: Figure) -> bool {
    f == Figure::CrossbowBolt || (Figure::Arrow as usize..=Figure::BalmArrow as usize).contains(&(f as usize))
}
fn penetrable(s: Stuff) -> bool { matches!(s, Stuff::Flesh | Stuff::Cloth) || gem_matter::bank::fibrous(s) }

fn arrow_pose(f: Figure, tip: V, direction: V, parts: &mut Vec<Part>) {
    let turn = aim(direction, V(0., 0., 1.));
    let tail = tip - turn.2 * gem_matter::hands::shaft_length(f);
    pose(f, gem_matter::Act::Idle, 0., parts);
    for p in parts { *p = Part { at: tail + turn.go(p.at), turn: turn.then(p.turn) }; }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stop { Wall, Roof, Loose(usize, Option<usize>), Thing(usize), Body(u32), Ground, Spent }

#[derive(Clone, Copy)]
struct Surface { grain: usize, at: V, stuff: Stuff, anchor: Option<Lodged> }

#[derive(Clone, Copy)]
struct Impact { stop: Stop, along: f32, surface: Option<Surface> }

fn first_surface(figure: Figure, parts: &[Part], line: Point, base: f32, body: Option<&Body>, mob: Option<(u32, V)>) -> Option<(f32, Surface)> {
    let line = line.on(base);
    let shape = plan(figure);
    let near = shape.grain * crate::tuning::contact::COVER_GRAIN;
    shape.slots.iter().enumerate().filter_map(|(grain, slot)| {
        if mob.is_some() && (slot.zone == Zone::Held || slot.zone == Zone::Loose && !slot.worn) { return None; }
        let stuff = match body.filter(|b| !b.skin.is_empty()) {
            Some(b) => b.skin.get(grain).filter(|s| s.held)?.stuff,
            None => slot.stuff,
        };
        let part = parts.get(slot.part as usize)?;
        let at = part.put(slot.at);
        let along = line.enters(at, near * slot.big.larger(0.65))?;
        let anchor = mob.map(|(id, dir)| Lodged::Mob(id, slot.part as usize, slot.at, part.turn.back(dir)));
        Some((along, Surface { grain, at: at + V(0., 0., base), stuff, anchor }))
    }).min_by(|(a, _), (b, _)| a.against(b))
}


impl World {
    pub(crate) fn loose_shaft(&mut self, gun: bool) {
        let p = &mut self.player;
        let crossbow = p.weapon == Crossbow;
        let head = if crossbow { BOLT } else { p.arms.head };
        let draw = if crossbow { p.arms.draw } else { std::mem::take(&mut p.arms.draw) };
        if p.arms.shot.len() >= SHAFTS { return self.say("Too many shafts in the air."); }
        if !gun && p.arms.arrows == 0 { return self.say(NO_SHAFTS); }
        if head == 4 && (!p.lamp_up || p.oil < TOW) { return self.say("Raise a burning lamp to light the tow."); }
        let bulb = if crossbow { None } else { p.arms.bulb() };
        if (gun || matches!(head, 3 | 7 | 8)) && bulb.is_none() { return self.say("Fill that bulb first."); }
        let rune = match self.arm_shot() { Ok(r) => r, Err(e) => return self.say(e) };
        let p = &mut self.player;
        if head == 4 { p.oil -= TOW; }
        if gun { p.charges -= 1; } else { p.arms.arrows -= 1; }
        if crossbow { p.arms.draw = 0.; }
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
        let speed = if gun { SHOT } else if crossbow { BOLT_SPEED } else { BOW_SPEED.0 + (BOW_SPEED.1 - BOW_SPEED.0) * draw };
        let speed = speed * stats.speed * if bulb.is_some() { 0.85 } else { 1. };
        let v = V(a.cosine() * up.cosine(), a.sine() * up.cosine(), up.sine()) * speed;
        let at = V(x, y, p.z + p.eyes() - 0.1);
        let w = p.weapon;
        let damage = if crossbow { (w.info().damage + stats.damage).clamp(1, 4) } else if bulb.is_some() { 1 } else { (1 + (draw * 2.).round() as i32 + stats.damage).max(1) };
        p.arms.shot.push(Shaft { at, v, head, damage, rune, left: w.info().reach * stats.reach });
        if gun { self.gun_fired(w); }
        else {
            let payload = if crossbow { Event::BOLT_RELEASE } else { draw.to_bits() };
            let cells = ((self.seated() as u64 + 1) << 32) | u64::from(payload);
            self.events.push(Event { kind: Ev::BowDraws, x, y, h: self.player.eyes() - 0.1, n: 2., cells, mob: None });
        }
        self.noise(x, y, w.info().noise * stats.noise, true);
        if gun { self.player.kick(crate::tuning::loot::KICK); self.gas_muzzle(); }
    }
    pub(crate) fn shafts_step(&mut self) {
        if self.player.arms.shot.is_empty() { return; }
        let mut all = std::mem::take(&mut self.player.arms.shot);
        let seat = self.seated() as u8;
        all.retain_mut(|q| match self.shaft_step(q, DT, seat, false) {
            Flight::Aloft => true,
            Flight::Stopped => false,
            Flight::Over(to, left) => { self.sends_shaft(to, FlyingShaft { shot: *q, before: q.at, seat }, left); false }
        });
        self.player.arms.shot = all;
    }
    pub fn flying_shafts(&self) -> &[FlyingShaft] { &self.sim.flying_shafts }

    pub(crate) fn leave_shafts(&mut self) {
        let seat = self.seated() as u8;
        self.sim.flying_shafts.extend(self.player.arms.shot.drain(..).map(|shot| FlyingShaft { before: shot.at, shot, seat }));
    }

    pub(crate) fn flying_shafts_step(&mut self) {
        if self.sim.flying_shafts.is_empty() { return; }
        let mut all = std::mem::take(&mut self.sim.flying_shafts);
        all.retain_mut(|shaft| {
            shaft.before = shaft.shot.at;
            match self.shaft_step(&mut shaft.shot, DT, shaft.seat, true) {
                Flight::Aloft => true,
                Flight::Stopped => false,
                Flight::Over(to, left) => {
                    shaft.before = shaft.shot.at;
                    self.sends_shaft(to, *shaft, left);
                    false
                }
            }
        });
        self.sim.flying_shafts = all;
    }

    /// The remainder of the current step is spent on the receiving floor.
    pub(crate) fn continue_shaft(&mut self, mut shaft: FlyingShaft, time: f32) -> Option<(PlaceId, FlyingShaft, f32)> {
        match self.shaft_step(&mut shaft.shot, time, shaft.seat, true) {
            Flight::Aloft => self.sim.flying_shafts.push(shaft),
            Flight::Stopped => {}
            Flight::Over(to, left) => {
                shaft.before = shaft.shot.at;
                return Some((to, shaft, left));
            }
        }
        None
    }

    pub(crate) fn settle_shaft(&mut self, shaft: FlyingShaft) {
        let q = shaft.shot;
        let dir = q.v.norm();
        self.struck_by_shaft(&q, Impact { stop: Stop::Spent, along: 0., surface: None }, q.v.1.arctangent2(q.v.0), dir, None, shaft.seat, true);
    }

    fn shaft_step(&mut self, q: &mut Shaft, time: f32, seat: u8, stray: bool) -> Flight {
        if time <= 0. { return Flight::Aloft; }
        let mut a = q.v.1.arctangent2(q.v.0);
        let count = ((q.v.len() * time / STEP).ceil() as usize).clamp(1, 16);
        let dt = time / count as f32;
        let mut parts = vec![];
        let mut spare = [vec![], vec![]];
        for step in 0..count {
            let from = q.at;
            let to = from + q.v * dt;
            let gravity = crate::adrift::weight_at(self, from.0, from.1);
            q.v.2 -= FALL * gravity.down * dt;
            let way = to - from;
            let span = way.len();
            q.left -= span;
            let V(x, y, z) = to;
            let ground = self.floor.ground_at(x, y);
            // The point can pass through missing stone inside a tile that still stops feet.
            let crossing = nav::shot_in(self, (from.0, from.1, from.2), (way.0, way.1, way.2), 1.);
            let wall = crossing.line();
            let mut first: Option<Impact> = None;
            let mut consider = |stop, along, surface| {
                if first.is_none_or(|hit| along < hit.along || along == hit.along && stop < hit.stop) {
                    first = Some(Impact { stop, along, surface });
                }
            };
            let open = self.floor.tile(x, y).open();
            if wall < 1. || crossing.stone.is_some() {
                let stop = if crossing.roof.is_some_and(|r| r.along == wall) { Stop::Roof }
                    else if wall < crossing.wall { Stop::Ground } else { Stop::Wall };
                consider(stop, wall.clamp(0., 1.), None);
            }
            if open && z < ground && !crossing.bore_end {
                let rise = z - from.2;
                consider(Stop::Ground, if rise.abs() > 0.001 { ((ground - from.2) / rise).clamp(0., 1.) } else { 1. }, None);
            }
            if let Some(hit) = self.piece_between(from, to, 0.) { consider(Stop::Loose(hit.piece, hit.grain), hit.along, None); }
            if q.left <= 0. { consider(Stop::Spent, (1. + q.left / span.larger(1e-6)).clamp(0., 1.), None); }

            let mouth = if q.head != 6 && !self.links().holes.is_empty() {
                self.links().shaft_pass(self.floor.place, from, to, plan(q.figure()).grain * 0.5)
            } else { None };
            if let Some((None, along)) = mouth { consider(Stop::Wall, along, None); }

            let line = Point::segment(from, to);
            for t in &self.floor.things {
                if t.gone || !(takes_blows(t.kind) || is_alight(t) || t.kind == ThingKind::Line && q.head == 6) { continue; }
                let near = (t.x - x).hypotenuse(t.y - y);
                let base = self.floor.foot_of(t);
                if let Some((f, _)) = crate::props::stance(t) {
                    let shape = plan(f);
                    // Size is measured across its rest pose. Allow for length and turning.
                    if near > shape.size.0 + WIDE { continue; }
                    let prop = self.prop(t.id);
                    crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut parts);
                    if let Some((u, surface)) = first_surface(f, &parts, line, base, prop.map(|p| &p.body), None) {
                        consider(Stop::Thing(t.id), u, Some(surface));
                    }
                } else if near < WIDE && (z - base).abs() < LOFT {
                    consider(Stop::Thing(t.id), 1., None);
                }
            }
            let direction = way.norm();
            for m in &self.mobs {
                if !m.fightable() || (m.x - x).hypotenuse(m.y - y) > m.contact_radius() + WIDE + way.0.hypotenuse(way.1) { continue; }
                m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut parts, &mut spare);
                if let Some((u, surface)) = first_surface(m.figure(), &parts, line, m.z, Some(&m.body), Some((m.id, direction))) {
                    consider(Stop::Body(m.id), u, Some(surface));
                }
            }
            if let Some((Some(to), along)) = mouth.filter(|&(_, along)| first.is_none_or(|hit| along < hit.along)) {
                let left = dt * (1. - along);
                q.at = from + way * along;
                q.v.2 += FALL * gravity.down * left;
                q.v.0 += gravity.x * dt * along;
                q.v.1 += gravity.y * dt * along;
                q.left += span * (1. - along);
                return Flight::Over(to, left + dt * (count - step - 1) as f32);
            }
            if let Some(hit) = first {
                q.at = from + way * hit.along;
                self.struck_by_shaft(q, hit, a, direction, crossing.roof, seat, stray);
                return Flight::Stopped;
            }
            if gravity != crate::adrift::Weight::PLAIN {
                q.v.0 += gravity.x * dt;
                q.v.1 += gravity.y * dt;
                a = q.v.1.arctangent2(q.v.0);
            }
            q.at = to;
        }
        Flight::Aloft
    }
    fn struck_by_shaft(&mut self, q: &Shaft, hit: Impact, face: f32, dir: V, roof: Option<crate::pieces::RoofHit>, seat: u8, stray: bool) {
        let V(x, y, z) = q.at;
        let cut_at = |base| Cut::Ball { eye: V(x, y, z - base) - dir * WIDE, dir };
        let cut = cut_at(self.floor.ground_at(x, y));
        let mut lodged = None;
        let mut tip = q.at;
        let points = matches!(q.head, 0 | 1 | 4 | 6 | BOLT);
        let back = q.at + dir * EMBED;
        let prev = self.sim.force.replace(if q.head == 2 { Force::BLUNT } else if q.head == 0 { Force::EDGE } else { Force::POINT });
        match hit.stop {
            Stop::Roof if matches!(q.head, 0 | 1 | 2 | 4 | BOLT) => {
                if let Some(hit) = roof { self.roof_shot(hit, dir, q.damage); }
            }
            Stop::Loose(k, _) if q.head == 6 && !stray => {
                let weight = self.player_heft();
                let l = &mut self.lost[k];
                if let Some(s) = &mut l.shard && !s.rooted && s.tie.is_none() && s.hinge_free() && s.moored == 0 {
                    l.v = (V(self.player.x - x, self.player.y - y, NEAR)).norm() * SWAT * (weight / s.mass.larger(1.)).smaller(1.);
                    l.rests = false; s.wakes();
                }
            }
            Stop::Loose(k, grain) => self.shard_cut(k, q.damage, face, cut, grain),
            Stop::Thing(i) => {
                let t = &self.floor.things[i];
                if q.head == 6 && t.kind == ThingKind::Line && !stray {
                    self.tug_chain(i);
                } else if takes_blows(t.kind) {
                    let cut = cut_at(self.floor.foot_of(t));
                    if points && hit.surface.is_some_and(|s| gem_matter::bank::fibrous(s.stuff)) && !crate::map::in_floor(t.kind) {
                        self.chip_arrow(i, q.damage, face, cut);
                    } else { self.chip(i, q.damage, face, cut); }
                }
                else if q.head != 3 { self.spill(i, face); }
                if points && let Some(surface) = hit.surface.filter(|s| penetrable(s.stuff))
                    && let Some((grain, touch)) = self.arrow_in_prop(i, surface) {
                    tip = touch;
                    lodged = Some(Lodged::Thing(i, grain));
                }
            }
            Stop::Body(id) => {
                let mut mobs = std::mem::take(&mut self.mobs);
                if let Some(m) = mobs.iter_mut().find(|m| m.id == id) {
                    if points && let Some(surface) = hit.surface.filter(|s| penetrable(s.stuff) || q.damage >= 3 && s.stuff == Stuff::Bone) {
                        lodged = surface.anchor;
                        tip = surface.at;
                    }
                    let before = V(m.x, m.y, m.z + m.h);
                    let events = self.events.len();
                    self.wound_from_seat(m, q.damage, face, if q.head == 2 { BRACE } else { RECOVER }, cut_at(m.z), seat as usize);
                    let blocked = self.events[events..].iter().any(|e| matches!(e.kind, Ev::Blocked | Ev::Splits) && e.mob == Some(m.kind));
                    if blocked {
                        lodged = None;
                        tip = q.at;
                    } else if let Some(Lodged::Mob(_, part, ..)) = lodged && !holds_part(m, part) {
                        let after = V(m.x, m.y, m.z + m.h);
                        lodged = arrow_in_mob(self, m, tip + (after - before), dir, q.damage >= 3);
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
            4 if !self.doused_at(x, y) => { self.ignite_by(x, y, TOW, if stray { crate::blame::Spark::Stray } else { crate::blame::Spark::You }); }
            _ => {}
        }
        if let Some(r) = q.rune { self.shot_rune(r, x, y); }
        self.noise(x, y, if q.head == 5 { SHOT } else { crate::tuning::noise::HIT }, !stray);
        let f = q.figure();
        if !matches!(q.head, 3 | 7 | 8) {
            let v = if hit.stop == Stop::Spent { q.v * 0.35 } else { dir * -NEAR + V(0., 0., 0.25) };
            self.put_arrow(f, tip, dir, v, lodged);
        }
    }

    fn arrow_in_prop(&self, id: usize, hit: Surface) -> Option<(usize, V)> {
        let t = &self.floor.things[id];
        if t.gone { return None; }
        let prop = self.prop(id);
        let mut parts = vec![];
        let f = crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut parts)?;
        let above = V(0., 0., self.floor.foot_of(t));
        let holds = |i: usize| prop.is_none_or(|p| p.body.skin.get(i).is_some_and(|s| s.held));
        let (i, slot) = if holds(hit.grain) { (hit.grain, plan(f).slots.get(hit.grain)?) }
            else { closest_grain(f, &parts, hit.at - above, holds)? };
        let stuff = prop.map_or(slot.stuff, |p| p.body.skin[i].stuff);
        let surface = parts[slot.part as usize].put(slot.at) + above;
        (penetrable(stuff) && (surface - hit.at).len() < WIDE).then_some((i, surface))
    }

    fn put_arrow(&mut self, f: Figure, tip: V, dir: V, recoil: V, anchor: Option<Lodged>) {
        let into = if anchor.is_some() { EMBED } else { 0. };
        let middle = tip - dir * (gem_matter::hands::shaft_length(f) * 0.5 - into);
        let above = V(0., 0., self.floor.ground_at(middle.0, middle.1));
        let at = middle - above;
        let mut parts = vec![];
        arrow_pose(f, tip + dir * into - above, dir, &mut parts);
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
            Lodged::Thing(id, grain) => self.arrow_tracks_prop(arrow, id, grain),
            Lodged::Mob(id, part, at, local) => self.mobs.iter().find(|m| m.id == id && !m.gone).is_some_and(|m| {
                if !holds_part(m, part) { return false; }
                let mut parts = vec![];
                m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut parts, &mut [vec![], vec![]]);
                let Some(p) = parts.get(part) else { return false };
                let dir = p.turn.go(local);
                let tip = p.put(at) + V(0., 0., m.z);
                let middle = tip - dir * (gem_matter::hands::shaft_length(arrow.figure) * 0.5 - EMBED);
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

    fn arrow_tracks_prop(&self, arrow: &mut Lost, id: usize, grain: usize) -> bool {
        let Some(t) = self.floor.things.get(id).filter(|t| !t.gone) else { return false };
        let prop = self.prop(id);
        if prop.is_some_and(|p| !p.body.skin.get(grain).is_some_and(|s| s.held)) { return false; }
        let Some(shaft) = arrow.parts.first() else { return false };
        let mut parts = vec![];
        let Some(f) = crate::props::stand(t, prop.map_or(0., |p| p.sunk), &mut parts) else { return false };
        let Some(slot) = plan(f).slots.get(grain) else { return false };
        let Some(part) = parts.get(slot.part as usize) else { return false };
        let tip = part.put(slot.at) + V(0., 0., self.floor.foot_of(t));
        // Older saves already carry the projectile's world alignment in its parts.
        let middle = tip - shaft.turn.2 * (gem_matter::hands::shaft_length(arrow.figure) * 0.5 - EMBED);
        let at = middle - V(0., 0., self.floor.ground_at(middle.0, middle.1));
        let shift = at - arrow.at;
        if shift.len() > 0.00001 {
            arrow.at = at;
            for part in &mut arrow.parts { part.at = part.at + shift; }
        }
        true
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
fn arrow_in_mob(w: &World, m: &Mob, tip: V, dir: V, hard: bool) -> Option<Lodged> {
    let mut parts = vec![];
    m.stand_in(w, 1., &mut parts, &mut [vec![], vec![]]);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rebounding_shaft_stays_on_the_near_side_of_the_surface() {
        let mut w = World::lab(7);
        let contact = V(9.5, 2., 1.2);
        let dir = V(0., -1., 0.);
        for fig in [Figure::Arrow, Figure::CrossbowBolt] {
            w.put_arrow(fig, contact, dir, dir * -NEAR, None);
            let shaft = w.lost.pop().unwrap();
            let point = shaft.at + dir * (gem_matter::hands::shaft_length(fig) * 0.5);
            assert!(!shaft.rests && (point.1 - contact.1).abs() < 0.0001, "{fig:?} point {point:?}, contact {contact:?}");
        }
    }

    #[test]
    fn an_embedded_shaft_moves_with_its_prop_until_the_anchor_breaks() {
        let mut world = World::lab(7);
        let id = world.floor.add_thing(ThingKind::Crate, 9.5, 6.5, 0).id;
        let grain = plan(Figure::Crate).slots.iter().position(|s| penetrable(s.stuff) && !s.core).unwrap();
        let slot = &plan(Figure::Crate).slots[grain];
        let mut parts = vec![];
        let t = &world.floor.things[id];
        crate::props::stand(t, 0., &mut parts).unwrap();
        let tip = parts[slot.part as usize].put(slot.at) + V(0., 0., world.floor.foot_of(t));
        world.put_arrow(Figure::Arrow, tip, V(0., -1., 0.), V::default(), Some(Lodged::Thing(id, grain)));
        let mut arrow = world.lost.pop().unwrap();
        let initial = (arrow.at, arrow.parts[0]);

        let mut prop = world.unprop(id);
        prop.sunk = 0.24;
        world.props.push(prop);
        // Keep the drop and slide inside the same level tile, so the floor-relative offset is unchanged.
        world.floor.things[id].x += 0.25;
        world.arrow_follows(&mut arrow);
        let travel = V(0.25, 0., -0.24);
        assert!(arrow.rests && (arrow.at - initial.0 - travel).len() < 0.0001);
        assert!((arrow.parts[0].at - initial.1.at - travel).len() < 0.0001);
        assert_eq!(arrow.parts[0].turn, initial.1.turn);

        world.props.last_mut().unwrap().body.drop(slot, grain);
        world.arrow_follows(&mut arrow);
        assert!(!arrow.rests && arrow.wear.is_none());
    }
}
