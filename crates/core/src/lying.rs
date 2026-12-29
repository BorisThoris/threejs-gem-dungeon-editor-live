//! What lies about loose and is somebody's to take: gems, keys, flasks, paper, powder. It has the weight of what it is made
//! of and rests on the side it would come to rest on. The thing in `floor.things` stays the one record of what it is and
//! where. Only while something has set it going does it have a body, a `Shard` like any other piece, and the thing goes
//! where that goes; once it lies still the body is gone again and nothing is asked of it.
//!
//! But for glass, which breaks (`carried`), none of it is ever lost: `Shard::keeps` holds it together, no foot-wide place that
//! feet cannot stand on lets it in, and when the ground it lies on is shut over it, it is out beside that.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Item;
use crate::ether::Body;
use crate::lost::Lost;
use crate::lumps::{furthest, lumps};
use crate::map::*;
use crate::nav::clear;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{EYE_H, bags::FLINGS, carried::{BLASTS, SHERDS}, lying::*, shards::MOVING};
use gem_matter::{Act, Figure, GRAIN, Part, R, V, plan, pose, yaw};
use std::sync::OnceLock;

/// How one lies that has been moved, by its place in `floor.things`: how it is turned, and how high its middle is over the
/// ground. `perched`: on something that may go from under it.
#[derive(Clone, Copy, Debug)]
pub struct Lies { pub thing: usize, pub turn: R, pub h: f32, pub perched: bool }
crate::pack::pack!(Lies { thing, turn, h, perched });
impl Lies {
    /// Whether a save may say this where there are so many things.
    pub(crate) fn sane(&self, things: usize) -> bool { let R(a, b, c) = self.turn; self.thing < things && self.h.abs() < 1e4 && [a, b, c].iter().all(|v| (v.len() - 1.).abs() < 0.1) }
}

/// What an item looks like. `tint` is the colour of each kind of flask on this run.
pub fn look(n: usize, tint: &[u8]) -> Figure {
    match Item::from_index(n) {
        Some(Item::Healing | Item::Swiftness | Item::Dread | Item::Mire) => Figure::Potion0.look((tint.get(n).copied().unwrap_or(0) as usize).min(3)),
        Some(Item::Snare) => Figure::Snare, Some(Item::Rattle) => Figure::Rattle, Some(Item::Wardstone) => Figure::Ward, Some(Item::Bomb) => Figure::Bomb,
        Some(Item::ThrowingStar) => Figure::ThrowingStar,
        _ => Figure::Scroll,
    }
}
/// What a thing is made to, if it lies about loose for anybody to take.
pub fn figure(t: &Thing, tint: &[u8]) -> Option<Figure> {
    Some(match t.kind { ThingKind::Gem => Figure::Gem, ThingKind::Key => Figure::Key, ThingKind::Drop => look(t.n as usize, tint), ThingKind::Charges => Figure::Charges, ThingKind::Slip => Figure::Scroll, ThingKind::Satchel => Figure::Satchel, ThingKind::Bomb if crate::tossing::thrown_bomb(t) => Figure::Bomb, _ => return None })
}

/// The side a figure comes to rest on: its middle as it was made, the turn that has that side down, and how high its middle
/// is then.
#[derive(Clone, Copy, Debug)]
pub struct Side { pub mid: V, pub turn: R, pub h: f32 }
/// Where every place of a figure is as it stands, and how heavy.
fn weighed(f: Figure) -> impl Iterator<Item = (V, f32)> {
    let mut parts = vec![];
    pose(f, Act::Idle, 0., &mut parts);
    plan(f).slots.iter().map(move |s| (parts[s.part as usize].put(s.at), s.stuff.weighs()))
}
/// The middle of its weight. To know that, nobody need try what it can lie on.
pub fn middle(f: Figure) -> V {
    static ALL: [OnceLock<V>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let (sum, all) = weighed(f).fold((V::default(), 0.), |a, q| (a.0 + q.0 * q.1, a.1 + q.1));
        sum * (1. / Alike::larger(all, 1e-6))
    })
}
/// All it can lie on, the one with its middle lowest first: from each it would have to rise to roll on to another.
pub fn sides(f: Figure) -> &'static [Side] {
    static ALL: [OnceLock<Vec<Side>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let mid = middle(f);
        let at: Vec<V> = weighed(f).map(|q| q.0 - mid).collect();
        // Only what is furthest out ever matters. With boxes half as wide or twice as wide it takes half as long again and more.
        let wide = at.iter().fold(GRAIN, |a, q| a.larger(q.len())) / 8.;
        let at = lumps(at.into_iter().zip(0..), wide);
        let far = |d: V| furthest(&at, d);
        let mut ways: Vec<(V, f32)> = (0..WAYS).map(|k| { let z = 1. - (2. * k as f32 + 1.) / WAYS as f32; let (s, c) = (k as f32 * 2.399_963).sine_cosine(); let r = (1. - z * z).sqrt(); V(r * c, r * s, z) }).map(|d| (d, far(d))).collect();
        ways.sort_by(|a, b| a.1.against(&b.1));
        // Lower than all the ways round about it, and not so much higher than the lowest that it would only stand there on end.
        let high = ways[0].1 * STANDS_UP + GRAIN;
        let mut found: Vec<(V, f32)> = vec![];
        for (d, h) in ways.iter().take_while(|w| w.1 <= high) {
            if found.iter().all(|o| o.0.dot(*d) < SIDES_APART) && ways.iter().all(|o| o.1 >= *h || o.0.dot(*d) < SIDES_ROUND) { found.push((*d, *h)); }
        }
        found.into_iter().map(|(down, h)| {
            let up = -down;
            let x = if up.0.abs() < 0.8 { V(1., 0., 0.) } else { V(0., 1., 0.) };
            let x = (x - up * x.dot(up)).norm();
            let y = up.cross(x);
            Side { mid, turn: R(V(x.0, y.0, up.0), V(x.1, y.1, up.1), V(x.2, y.2, up.2)), h: h + GRAIN * 0.5 }
        }).collect()
    })
}
/// The one on which its middle is lowest.
pub fn side(f: Figure) -> Side { sides(f)[0] }
/// The parts of a figure turned like that about its middle, which is at `at`.
pub fn posed(f: Figure, at: V, turn: R, parts: &mut Vec<Part>) {
    pose(f, Act::Idle, 0., parts);
    let mid = middle(f);
    for q in parts { *q = Part { at: at + turn.go(q.at - mid), turn: turn.then(q.turn) }; }
}
/// How the `i`th lies that nobody has touched since it was put there: on any of its sides, any way round.
fn laid(i: usize, f: Figure) -> (f32, R) { let all = sides(f); let s = all[(i * 7 + 3) % all.len()]; (s.h, yaw(i as f32 * 2.399_963).then(s.turn)) }
/// How high the top of a figure is in the middle, where things are set down on it.
fn top(f: Figure) -> f32 {
    static ALL: [OnceLock<f32>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at)).filter(|p| p.0.hypotenuse(p.1) < SET_WITHIN).fold(0., |a, p| p.2.larger(a)) + GRAIN * 0.5
    })
}
/// How the `k`th of so many lies on what it was set down on: where its middle is from the middle of that, and its turn. What
/// is alone there was put there to be looked at, as near to upright as it stays.
pub fn set_on(under: Figure, f: Figure, k: usize, many: usize, face: f32) -> (V, R) {
    let all = sides(f);
    let s = if many > 1 { all[(k * 3 + 1) % all.len()] } else { *all.iter().max_by(|a, b| a.turn.go(V(0., 0., 1.)).2.against(&b.turn.go(V(0., 0., 1.)).2)).unwrap() };
    let turn = yaw(face + k as f32 * 2.399_963).then(s.turn);
    let (y, x) = (face + k as f32 * std::f32::consts::TAU / many.max(1) as f32).sine_cosine();
    // As far out as it reaches in, so that they touch and are not in one another.
    let mut parts = vec![];
    if many > 1 { posed(f, V::default(), turn, &mut parts); }
    let out = if many > 1 { plan(f).slots.iter().map(|s| -parts[s.part as usize].put(s.at).dot(V(x, y, 0.))).fold(0., Alike::larger) + GRAIN * 0.5 } else { 0. };
    (V(x * out, y * out, top(under) + s.h), turn)
}
/// How much of a push something made to that takes up: 1 for what is light, and less for what is heavy.
pub(crate) fn heft_of(f: Figure) -> f32 {
    (LIGHT / crate::shards::whole(f).larger(1.)).sqrt().clamp(HEFTS.0, HEFTS.1)
}

impl World {
    /// What a loose thing is made to, where its middle is, over the ground there, and how it is turned. None while it is on
    /// the move: then it is in `lost` like whatever else falls.
    pub fn goods_lie(&self, i: usize) -> Option<(Figure, V, R)> {
        let t = &self.floor.things[i];
        let f = figure(t, &self.lore.tint)?;
        let (at, turn) = at_rest(t, f, &self.lying, &self.lost)?;
        Some((f, at, turn))
    }
    /// Whether it is on the move.
    pub fn goes(&self, i: usize) -> bool { self.lost.iter().any(|l| l.goods() == Some(i)) }

    /// Sets a loose thing going. No more of them than there may be pieces on the move: the rest stay as they are.
    pub(crate) fn goods_go(&mut self, i: usize, v: V, spin: V) -> bool {
        if let Some(l) = self.lost.iter_mut().find(|l| l.goods() == Some(i)) { (l.v, l.spin, l.rests, l.t) = (l.v + v, l.spin + spin, false, 0.); return true; }
        if self.lost.iter().filter(|l| l.shard.is_some() && !l.rests).count() >= MOVING { return false; }
        let Some((f, at, turn)) = self.goods_lie(i) else { return false };
        self.lying.retain(|l| l.thing != i);
        let mut parts = vec![];
        posed(f, at, turn, &mut parts);
        // What it is worth is in the thing, and not in its grains as well.
        let mut body = Body::of(f, true, 0);
        for s in &mut body.skin { s.worth = 0.; }
        self.goods_cast(i, f, body, parts, turn, v, spin)
    }
    /// One that has just come out of something, or out of a hand, `h` over the ground: it falls from there.
    pub(crate) fn goods_fall(&mut self, i: usize, h: f32, v: V) {
        let mut d = Rng::named(self.floor.seed ^ (i as u32).wrapping_mul(0x9e37_79b1), "goods");
        let a = d.between(0., std::f32::consts::TAU);
        let out = d.between(OUT.0, OUT.1);
        self.goods_sent(i, h, v + V(a.cosine() * out, a.sine() * out, 0.), V(d.between(-SPINS, SPINS), d.between(-SPINS, SPINS), d.between(-SPINS, SPINS)));
    }
    /// The same of one that is sent just there, turning just so.
    pub(crate) fn goods_sent(&mut self, i: usize, h: f32, v: V, spin: V) {
        let Some((f, _, turn)) = self.goods_lie(i) else { return };
        self.lying.retain(|l| l.thing != i);
        self.lying.push(Lies { thing: i, turn, h: h.larger(side(f).h), perched: true });
        self.goods_go(i, v, spin);
    }
    /// The loose ones that lie still within `r`, and how far off each is. An open satchel gives way to nothing: it is flat, soft and full.
    fn goods_near(&self, x: f32, y: f32, r: f32) -> Vec<(usize, f32)> {
        self.floor.things.iter().filter(|t| !t.gone && t.kind != ThingKind::Satchel && (t.x - x).abs() < r && (t.y - y).abs() < r && figure(t, &[]).is_some()).map(|t| (t.id, (t.x - x).hypotenuse(t.y - y))).filter(|(i, d)| *d < r && !self.goes(*i)).collect()
    }
    /// So much the less far for what is heavy.
    pub(crate) fn goods_heft(&self, i: usize) -> f32 {
        figure(&self.floor.things[i], &self.lore.tint).map_or(1., heft_of)
    }
    /// It is knocked that way at that speed, and hops.
    pub(crate) fn goods_knocked(&mut self, i: usize, a: f32, speed: f32, up: f32) -> bool {
        let k = self.goods_heft(i);
        let (s, c) = a.sine_cosine();
        self.goods_go(i, V(c * speed * k, s * speed * k, up * k), V(-s, c, 0.) * (speed * ROLLS))
    }
    /// A blow or a kick of the player's that met nobody, at what lies where they look. Says whether there was anything.
    pub(crate) fn goods_struck(&mut self, reach: f32, kick: bool) -> bool {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        // A blade goes where the eye does. A push finds whatever is in front of the feet.
        let hit = if kick {
            self.goods_near(x, y, reach).into_iter().filter(|(i, _)| { let t = &self.floor.things[*i]; crate::sim::angle_gap((t.y - y).arctangent2(t.x - x), face) < KICKS_WIDE }).min_by(|a, b| a.1.against(&b.1))
        } else {
            // Looked at from further off than the blade is long, it comes down that much nearer.
            let down = -self.sim.pitch.tangent();
            if down < LOOKS_DOWN { return false; }
            let far = ((EYE_H - 0.1) / down).smaller(reach * 0.8);
            // It comes over whatever lies between the feet and there, and the nearest to where it ends is what it was meant for.
            let (s, c) = face.sine_cosine();
            let off = |i: usize| { let t = &self.floor.things[i]; let (dx, dy) = (t.x - x, t.y - y); (dx * c + dy * s, (dy * c - dx * s).abs()) };
            self.goods_near(x, y, far + STRUCK_WITHIN).into_iter().filter(|(i, _)| { let (along, aside) = off(*i); along > 0. && aside < STRUCK_WITHIN }).max_by(|a, b| a.1.against(&b.1))
        };
        let Some((i, _)) = hit else { return false };
        let at = (self.floor.things[i].x, self.floor.things[i].y);
        if !clear(&self.floor, x, y, at.0, at.1, false) { return false; }
        // What stands in an open satchel goes with what is about it. A heavy head shakes out more than a light one.
        if let Some(bag) = self.satchel_at(at.0, at.1) {
            let speed = if kick { FLINGS.1 } else if self.sim.fist { FLINGS.0 } else { crate::bags::flung(self.sim.force.unwrap_or_else(|| self.wields()).weight) };
            return self.satchel_jolted(bag, at, face, speed);
        }
        if !self.goods_knocked(i, face, KNOCKED.0, KNOCKED.1) { return false; }
        self.goods_ring(i, KNOCKED.0);
        true
    }
    /// A ball that met nobody comes down there, going that way. What lies there jumps.
    pub(crate) fn goods_shot(&mut self, x: f32, y: f32, a: f32) {
        let Some((i, _)) = self.goods_near(x, y, STRUCK_WITHIN).into_iter().min_by(|a, b| a.1.against(&b.1)) else { return };
        if self.goods_knocked(i, a, SHOT.0, SHOT.1) { self.goods_ring(i, SHOT.0); }
    }
    /// It says what it is made of.
    pub(crate) fn goods_ring(&mut self, i: usize, speed: f32) {
        let t = &self.floor.things[i];
        let Some(f) = figure(t, &self.lore.tint) else { return };
        let mass = crate::shards::whole(f);
        let of = Body::of(f, true, 0).mostly(f);
        self.events.push(Event { kind: Ev::PieceDown, x: t.x, y: t.y, h: 0.1, n: of as usize as f32 + (speed * 0.1).smaller(0.99), cells: mass as u64, mob: None });
    }
    /// It comes flying to the player's feet, as fast as gets it there while it is up.
    pub(crate) fn goods_drawn(&mut self, i: usize, lifts: f32) {
        let t = &self.floor.things[i];
        let (dx, dy) = (self.player.x - t.x, self.player.y - t.y);
        let d = dx.hypotenuse(dy).larger(0.1);
        let v = (d - ARRIVES).larger(0.) / (2. * lifts / crate::shards::G);
        let (v, spin) = (V(dx / d * v, dy / d * v, lifts), V(-dy / d, dx / d, 0.) * DRAWN_SPINS);
        if !self.goods_go(i, v, spin) { return; }
        if let Some(l) = self.lost.iter_mut().find(|l| l.goods() == Some(i)) { (l.v, l.spin) = (v, spin); }
    }
    /// A blast throws all that lies where it gets to, and breaks the glass that is near.
    pub(crate) fn goods_blown(&mut self, push: &crate::shove::Shove) {
        for (i, _) in self.goods_near(push.at.0, push.at.1, push.reach()) {
            let (tx, ty) = (self.floor.things[i].x, self.floor.things[i].y);
            let Some(p) = push.on(tx, ty) else { continue };
            if p.hard > BLASTS && self.flask_breaks(i, V(p.way.0, p.way.1, SHERDS.1) * SHERDS.0) { continue; }
            let k = 0.3 + 0.7 * p.hard; self.goods_knocked(i, p.way.1.arctangent2(p.way.0), BLOWN.0 * k, BLOWN.1 * k);
        }
    }

    /// Keep each thing where its body is, and lay it down once that body comes to rest.
    pub(crate) fn goods_follow(&mut self) {
        let mut k = 0;
        while k < self.lost.len() {
            let Some(i) = self.lost[k].goods() else { k += 1; continue };
            let l = &self.lost[k];
            let (at, rests, t) = (l.at, l.rests, l.t);
            let (turn, landed) = l.shard.as_ref().map_or((R::ID, 0.), |s| (s.turn, s.landed()));
            let gone = self.floor.things.get(i).is_none_or(|t| t.gone);
            if !gone { (self.floor.things[i].x, self.floor.things[i].y) = (at.0, at.1); }
            // Its sherds are at the end of the list, and another is in its place.
            if !gone && self.flask_lands(i, landed) { continue; }
            // It has been drawn where it stopped before it is taken for a thing that lies.
            if !gone && !(rests && t > 0.) { k += 1; continue; }
            let f = self.lost.swap_remove(k).figure;
            if !gone { self.lying.push(Lies { thing: i, turn, h: at.2, perched: at.2 > lowest(f, turn) + GRAIN * 2.5 }); self.satchel_catches(i); }
        }
    }
    /// What sets goods going, and whether each can be got at.
    pub(crate) fn goods_step(&mut self) {
        self.goods_follow();
        // Something heavy has come down beside them.
        for (x, y, loud) in std::mem::take(&mut self.sim.jolts) {
            for (i, d) in self.goods_near(x, y, JOLT_FAR) { if self.in_satchel(i) { continue; } let a = { let t = &self.floor.things[i]; (t.y - y).arctangent2(t.x - x) }; let v = loud * JOLTS * (1. - d / JOLT_FAR); if v > JOLT_LEAST { self.goods_knocked(i, a, v * 0.4, v); } }
        }
        // Feet.
        let mut feet = vec![];
        for (_, p) in self.everybody() { if p.vx.hypotenuse(p.vy) > KICKS_AT { feet.push((p.x, p.y, p.vx, p.vy)); } }
        for m in self.mobs.iter().filter(|m| m.grounded() && m.moving && m.h < 0.1) { let (dx, dy) = (m.x - m.px, m.y - m.py); let v = 1. / crate::tuning::DT; if (dx * v).hypotenuse(dy * v) > KICKS_AT { feet.push((m.x, m.y, dx * v, dy * v)); } }
        for (x, y, vx, vy) in feet {
            for (i, _) in self.goods_near(x, y, KICKS_WITHIN) {
                let t = &self.floor.things[i];
                // Nobody kicks what stands in a satchel, nor one that is full of things.
                if self.in_satchel(i) { continue; }
                if (t.x - x) * vx + (t.y - y) * vy <= 0. { continue; }
                let v = vx.hypotenuse(vy).smaller(KICKS_MOST) * KICKS;
                // Not quite the way the foot went, but off the side of it.
                let a = (vy + (t.y - y) * KICKS_ASIDE).arctangent2(vx + (t.x - x) * KICKS_ASIDE);
                if !self.goods_knocked(i, a, v, KICKS_UP) { continue; }
                self.goods_ring(i, v);
                // A foot nudges it, and that hurts nobody: not whoever it was, nor when it comes back off a wall.
                if let Some(s) = self.lost.iter_mut().find(|l| l.goods() == Some(i)).and_then(|l| l.shard.as_mut()) { s.spares(); }
            }
        }
        self.lying.retain(|l| self.floor.things.get(l.thing).is_some_and(|t| !t.gone));
        if !self.sim.beat.is_multiple_of(LOOKS_EVERY) { return; }
        // What it leant on may be gone.
        for i in self.lying.iter().filter(|l| l.perched).map(|l| l.thing).collect::<Vec<_>>() { self.goods_go(i, V::default(), V::default()); }
        // And nothing stays under what has been set down on it.
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.gone || figure(t, &[]).is_none() || self.goods_may(t.x, t.y) || self.goes(i) { continue; }
            if let Some((x, y)) = self.goods_beside(t.x, t.y) { (self.floor.things[i].x, self.floor.things[i].y) = (x, y); self.lying.retain(|l| l.thing != i); }
        }
    }
    /// Whether feet can stand there, and so whoever wants it can have it.
    fn goods_may(&self, x: f32, y: f32) -> bool { let i = self.floor.idx(x, y); self.floor.tiles[i].open() && self.floor.flags[i] & (SOLID | OPAQUE) == 0 }
    /// The nearest place beside it that is open, on the player's side of whatever that is if there are two.
    fn goods_beside(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (cx, cy) = (x.floor() + 0.5, y.floor() + 0.5);
        let far = |p: (f32, f32)| (p.0 - x).hypotenuse(p.1 - y) + (p.0 - self.player.x).hypotenuse(p.1 - self.player.y) * 0.01;
        (1..BESIDE).find_map(|r| (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|(dx, dy)| dx.abs().larger(dy.abs()) == r).map(|(dx, dy)| (cx + dx as f32, cy + dy as f32)).filter(|p| self.goods_may(p.0, p.1)).min_by(|a, b| far(*a).against(&far(*b))))
    }

    /// Lets one go in the lab, `h` over the floor and at that speed; says which thing it is.
    pub fn lab_goods(&mut self, kind: ThingKind, x: f32, y: f32, h: f32, v: V) -> usize {
        let room = self.floor.room_of(x, y).max(0) as usize;
        let i = self.floor.add_thing(kind, x, y, room).id;
        if h > 0. { self.goods_fall(i, h, v); }
        i
    }
}

/// How a loose thing rests in a place, which may be asleep.
pub(crate) fn at_rest(t: &Thing, f: Figure, lying: &[Lies], lost: &[Lost]) -> Option<(V, R)> {
    if t.gone || lost.iter().any(|l| l.goods() == Some(t.id)) { return None; }
    // An open satchel stands even if nobody has set it there.
    let (h, turn) = lying.iter().find(|l| l.thing == t.id).map_or_else(|| if t.kind == ThingKind::Satchel { (side(f).mid.2, yaw(t.face)) } else { laid(t.id, f) }, |l| (l.h, l.turn));
    Some((V(t.x, t.y, h), turn))
}
/// How high the middle of it is when it is turned like that and touches the ground.
fn lowest(f: Figure, turn: R) -> f32 {
    let mut parts = vec![];
    posed(f, V::default(), turn, &mut parts);
    -plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at).2).fold(f32::MAX, Alike::smaller)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is said here of any of them: whatever can lie about does so with all of it over the floor and some of it on it.
    #[test]
    fn whatever_can_lie_about_lies_on_the_floor() {
        for f in [Figure::Gem, Figure::Key, Figure::Potion0, Figure::Scroll, Figure::Bomb, Figure::Charges, Figure::Snare, Figure::Rattle, Figure::Ward] {
            println!("{f:?} lies on {} sides, its middle at {:?}", sides(f).len(), sides(f).iter().map(|s| (s.h * 100.) as i32).collect::<Vec<_>>());
            for s in sides(f) {
                let up = s.turn.go(V(0., 0., 1.));
                assert!((up.len() - 1.).abs() < 1e-3 && (s.turn.0.cross(s.turn.1) - s.turn.2).len() < 1e-3, "{f:?}: {:?}", s.turn);
                assert!((lowest(f, s.turn) + GRAIN * 0.5 - s.h).abs() < 1e-3, "{f:?}: {} and {}", lowest(f, s.turn), s.h);
            }
        }
    }
    /// Goods on a stand and gems on the plinth: none floats over what bears it, none is in it, and no two are in one another.
    #[test]
    fn what_is_set_down_lies_on_what_bears_it() {
        let gems = (0..2).map(|k| (Figure::Plinth, Figure::Gem, k, 2));
        let goods = [Figure::Bomb, Figure::Oil, Figure::WSword, Figure::RChit].map(|f| (Figure::Stand, f, 0, 1));
        for (under, f, k, many) in gems.chain(goods) {
            let (at, turn) = set_on(under, f, k, many, 0.7);
            let foot = at.2 - lowest(f, turn) - GRAIN * 0.5;
            assert!((foot - top(under)).abs() < 1e-3, "{f:?} has its foot at {foot}, and {under:?} ends at {}", top(under));
            assert!((0.6..1.).contains(&foot), "{under:?} is {foot} high");
        }
        let reach = |k: usize, d: V| { let (at, turn) = set_on(Figure::Plinth, Figure::Gem, k, 2, 0.7); let mut parts = vec![]; posed(Figure::Gem, at, turn, &mut parts); plan(Figure::Gem).slots.iter().map(|s| parts[s.part as usize].put(s.at).dot(d)).fold(f32::MIN, Alike::larger) };
        let d = V(0.7f32.cosine(), 0.7f32.sine(), 0.);
        let gap = -reach(0, d * -1.) - reach(1, d);
        assert!((GRAIN * 0.9..GRAIN * 1.1).contains(&gap), "a grain's width from the one to the other, and not {gap}");
    }
}
