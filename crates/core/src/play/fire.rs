//! What a player does with fire, water and what holds the roof up.
//!
//! What burns together is one heap: tiles that would take fire, each beside the next. Fire that is put to one tile of a heap may
//! come to any other, so nobody here lights a heap they stand on, and nobody walks onto one that is alight.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::{Errand, Habits, Piece};
use crate::building::Fall;
use crate::ether::{burnable, flammable};
use crate::map::*;
use crate::nav::clear;
use crate::props::holds;
use crate::state::*;
use crate::support::Load;
use crate::tuning::{building::WALL_REACH, frame::BAY_R};
use crate::tuning::ether::ETHER_SHOT;
use crate::tuning::heat::BLADE_SEARS;
use crate::tuning::*;
use crate::wet::douses;
use gem_matter::bank::{carries, sears};
use gem_matter::{Stuff, laws::lights};
use std::f32::consts::TAU;

#[derive(Clone, Default)]
pub struct Fires {
    /// Which heap each tile is of, and 0 where nothing would burn; when that was looked at, and how many fires there were.
    heap: Vec<u16>, looked: f32, had: usize,
    /// Where the floor has teeth: nobody stops there to do anything, or steps there to get away.
    teeth: Vec<bool>,
    /// The way out from between the flames and somebody, and until when to keep to it.
    slip: Option<(f32, f32)>,
    /// Where it is running to out of the flames, and until when it does not think again.
    refuge: Option<((i32, i32), f32)>,
    /// The heaps that are alight, or that somebody who is alight stands on.
    lit: Vec<u16>,
    /// A blow on its way: where it is aimed, how high, since when, and until when.
    hold: Option<(f32, f32, f32, f32)>,
    /// Until when nothing more is set alight, and the gun is kept to hand for a charge.
    done: f32, keeps: f32,
    /// The pillar it has been at, what there was of its neck when that was last looked at, and the most that one blow has taken of it.
    bitten: Option<(usize, f32, f32)>,
    /// Where it stands to have somebody under the roof, and until when it does not think again.
    lure: Option<(f32, f32, f32)>,
    /// What is on its way down. A bay that has let go is no longer among `building.falls`, and its stones are still in the air: it stays here until they land.
    falls: Vec<Fall>,
}

/// What an errand is about, over the number of whatever it is.
const SPILL: u32 = 1 << 24;
const PERCH: u32 = 2 << 24;
const FLAME: u32 = 3 << 24;
const PILLAR: u32 = 4 << 24;
const WALL: u32 = 5 << 24;
/// How far off the middle of a pillar a blade still meets it, and what it brings down does not.
const RING: f32 = 1.9;
/// How far the fire may have to run to whoever it is meant for.
const RUNS_TO: f32 = 2.6;

fn far(w: &World, x: f32, y: f32) -> f32 { (x - w.player.x).hypotenuse(y - w.player.y) }
fn way(w: &World, x: f32, y: f32) -> f32 { (y - w.player.y).arctangent2(x - w.player.x) }
fn seen(w: &World, x: f32, y: f32) -> bool { clear(&w.floor, w.player.x, w.player.y, x, y, false) }
fn tile(x: f32, y: f32) -> (i32, i32) { (x.floor() as i32, y.floor() as i32) }
fn mid(t: (i32, i32)) -> (f32, f32) { (t.0 as f32 + 0.5, t.1 as f32 + 0.5) }
fn stands(f: &Floor, x: f32, y: f32) -> bool { f.tile(x, y).open() && f.flags[f.idx(x, y)] & SOLID == 0 }
/// Somebody worth the trouble: on its feet or asleep, and not vermin.
fn foe(m: &Mob) -> bool { m.fightable() && m.walks() && m.h < 0.4 && !matches!(m.mode, Mode::Kneel | Mode::Away) && !matches!(m.kind, MobKind::Rat | MobKind::Louse | MobKind::Stoat) }
fn hunts(m: &Mob) -> bool { matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack | Mode::Rise | Mode::Stagger) }
fn sleeps(m: &Mob) -> bool { matches!(m.mode, Mode::Sleep | Mode::Idle) }
fn hot(w: &World) -> bool { w.player.blade_heat(w.time) >= BLADE_SEARS }
fn has_gun(w: &World) -> bool { w.player.weapons.iter().any(|g| g.info().balls > 0) }
/// The hands are free for a blow, or for a kick.
fn ready(w: &World, kick: bool) -> bool { !matches!(w.player.act, Act::Attack | Act::Kick | Act::Hurt) && w.time >= if kick { w.player.kick_at } else { w.player.ready_at } }
/// Whether what a thing holds can be told by looking at it, and is this. What is in a barrel cannot.
fn full_of(w: &World, t: &Thing, is: impl Fn(Stuff) -> bool) -> bool { t.kind != ThingKind::Barrel && holds(t).is_some_and(is) && whole(w, t) }
fn whole(w: &World, t: &Thing) -> bool { !t.gone && w.prop(t.id).is_none_or(|p| p.hole == (0., 0.)) }

/// Where a flame comes down if it is knocked off its perch this way.
fn lands(w: &World, t: &Thing, a: f32) -> (i32, i32) {
    let (x, y) = if t.kind == ThingKind::Torch { let o = t.out(); (t.x + o.0 * 0.6, t.y + o.1 * 0.6) } else { (t.x + a.cosine(), t.y + a.sine()) };
    if w.floor.tile(x, y).open() && w.floor.tile(x, y) != Tile::Water { tile(x, y) } else { tile(t.x, t.y) }
}
/// How far down to look to strike the thick of what stands there: a level blade goes over what is low.
fn down_on(w: &World, t: &Thing) -> f32 {
    let mut parts = vec![];
    let Some(f) = crate::props::stand(t, 0., &mut parts) else { return 0. };
    let p = gem_matter::plan(f);
    if p.size.1 >= EYE_H { return 0.; }
    let middle = p.slots.iter().map(|s| parts[s.part as usize].put(s.at).2).sum::<f32>() / p.slots.len() as f32;
    -((EYE_H - middle) / far(w, t.x, t.y).larger(PLAYER_R)).arctangent()
}
/// Whether a ball sent at a thing meets that first.
fn shot_at(w: &World, t: &Thing) -> bool {
    let (d, a) = (far(w, t.x, t.y), way(w, t.x, t.y));
    let off = |x: f32, y: f32| { let (dx, dy) = (x - w.player.x, y - w.player.y); let k = dx * a.cosine() + dy * a.sine(); (k > 0. && k < d).then_some((dx * a.sine() - dy * a.cosine()).abs()) };
    seen(w, t.x, t.y) && !w.mobs.iter().any(|m| m.fightable() && off(m.x, m.y).is_some_and(|o| o < 0.7)) && !w.floor.things.iter().any(|o| o.id != t.id && !o.gone && (takes_blows(o.kind) || is_alight(o)) && off(o.x, o.y).is_some_and(|k| k < 0.5))
}

impl Fires {
    /// Looks at what would burn, if that was not just done.
    fn look(&mut self, w: &World, now: bool) {
        let f = &w.floor;
        if !now && self.heap.len() == f.tiles.len() && w.time - self.looked < 0.25 && self.had == w.fires.len() { return; }
        (self.looked, self.had) = (w.time, w.fires.len());
        const UNTOLD: u16 = u16::MAX;
        self.heap.clear();
        self.heap.resize(f.tiles.len(), 0);
        for of in [&w.pools, &w.growth] { for c in of.cells.iter().filter(|c| lights(c.stuff)) { let (x, y) = of.spot(c.at); self.heap[f.idx(x, y)] = UNTOLD; } }
        for t in f.things.iter().filter(|t| !t.gone && flammable(t.kind)) { self.heap[f.idx(t.x, t.y)] = UNTOLD; }
        self.teeth.clear();
        self.teeth.resize(f.tiles.len(), false);
        for t in f.things.iter().filter(|t| !t.gone && (hurts_feet(t.kind) || t.kind == ThingKind::Plate && !t.on)) { self.teeth[f.idx(t.x, t.y)] = true; }
        for d in f.doors.iter().filter(|d| d.kind == DoorKind::Door && !d.locked && !d.broken && d.open < 0.5) { for t in d.tiles() { self.heap[(t.1 * f.w + t.0) as usize] = UNTOLD; } }
        let (mut n, mut edge) = (0, vec![]);
        for i in 0..self.heap.len() {
            if self.heap[i] != UNTOLD { continue; }
            n += 1;
            self.heap[i] = n;
            edge.push(i as i32);
            while let Some(i) = edge.pop() { for y in -1..=1 { for x in -1..=1 {
                let k = i + y * f.w + x;
                if k >= 0 && self.heap.get(k as usize) == Some(&UNTOLD) { self.heap[k as usize] = n; edge.push(k); }
            } } }
        }
        self.lit.clear();
        let burning = w.fires.iter().map(|f| (f.x, f.y)).chain(w.mobs.iter().filter(|m| !m.gone && m.burning() && m.h < 0.8).map(|m| tile(m.x, m.y)));
        for (x, y) in burning.collect::<Vec<_>>() { for b in -1..=1 { for a in -1..=1 { let h = self.on(w, (x + a, y + b)); if h > 0 && !self.lit.contains(&h) { self.lit.push(h); } } } }
    }
    fn bites(&self, w: &World, x: f32, y: f32) -> bool { self.teeth.get(w.floor.idx(x, y)) == Some(&true) }
    fn on(&self, w: &World, t: (i32, i32)) -> u16 { if t.0 < 0 || t.0 >= w.floor.w { return 0; } self.heap.get((t.1 * w.floor.w + t.0).max(0) as usize).copied().unwrap_or(0) }
    fn at(&self, w: &World, x: f32, y: f32) -> u16 { self.on(w, tile(x, y)) }
    /// Whether it burns there, or may at any moment.
    fn bad(&self, w: &World, x: f32, y: f32) -> bool {
        let (t, h) = (tile(x, y), self.at(w, x, y));
        h > 0 && self.lit.contains(&h) || w.fires.iter().any(|f| (f.x, f.y) == t) || w.pools.at(x, y).is_some_and(|p| sears(p.0))
    }
    /// Whether fire that is put to this tile would come to whoever it is meant for, and not to the player.
    fn catches(&self, w: &World, at: (i32, i32), m: &Mob) -> bool {
        let (p, h) = (tile(w.player.x, w.player.y), self.on(w, at));
        let (x, y) = mid(at);
        if at == p || h > 0 && h == self.on(w, p) { return false; }
        tile(m.x, m.y) == at || h > 0 && self.at(w, m.x, m.y) == h && (m.x - x).hypotenuse(m.y - y) < RUNS_TO
    }
    /// Whether whoever is nearest lies or stands in what is alight and has not caught yet. A ball would only be before the fire.
    fn has_them(&self, w: &World) -> bool {
        let near = w.mobs.iter().filter(|m| foe(m) && seen(w, m.x, m.y)).min_by(|a, b| far(w, a.x, a.y).against(&far(w, b.x, b.y)));
        near.is_some_and(|m| burnable(m.kind) && !m.burning() && far(w, m.x, m.y) > RUNS_TO && self.lit.contains(&self.at(w, m.x, m.y)))
    }
    /// What is coming down now, and what has let go since and has not landed.
    fn looks_up(&mut self, w: &World) {
        let b = &w.building;
        self.falls.retain(|f| f.at > w.time && matches!(f.load, Load::Bay(tile) if b.fallen.contains(&tile)) && !b.falls.iter().any(|o| o.load == f.load));
        for f in &mut self.falls { f.loose = true; }
        self.falls.extend_from_slice(&b.falls);
    }
    /// What the last blow has taken out of the pillar it is at.
    fn learns(&mut self, w: &World) {
        if let Some((thing, was, most)) = &mut self.bitten { let now = neck(w, *thing); (*was, *most) = (now, (*was - now).larger(*most)); }
    }
    /// Whether one more blow like the best it has had would bring a pillar down. A post cut from one side bends the more by the square
    /// of what it has lost, and `strain` says how much of what it bears is asked of it now.
    fn nearly(&self, w: &World, thing: usize) -> bool {
        let (now, asked) = (neck(w, thing), w.prop(thing).map_or(0., |p| p.strain));
        let then = now - self.bitten.filter(|b| b.0 == thing).map_or(0., |b| b.2);
        then <= 0. || asked * (now / then).raised(2) >= 1.
    }
    /// The first step of the shortest way from the player to somewhere `good` says, over ground `open` says; and whether there is one.
    fn nearest(&self, w: &World, open: impl Fn(f32, f32) -> bool, good: impl Fn(f32, f32) -> bool) -> Option<(f32, f32)> {
        let from = tile(w.player.x, w.player.y);
        let mut q = vec![(from, from)];
        let mut k = 0;
        while k < q.len() && k < 160 {
            let (t, first) = q[k];
            k += 1;
            let (x, y) = mid(t);
            if t != from && good(x, y) && !self.bites(w, x, y) { return Some(mid(first)); }
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (t.0 + a, t.1 + b);
                let (x, y) = mid(n);
                if q.iter().all(|o| o.0 != n) && stands(&w.floor, x, y) && open(x, y) { q.push((n, if t == from { n } else { first })); }
            }
        }
        None
    }
    /// Whether there is anywhere to go from here with this heap alight.
    fn way_out(&self, w: &World, at: (i32, i32)) -> bool {
        let h = self.on(w, at);
        self.nearest(w, |x, y| tile(x, y) != at && !self.bad(w, x, y) && (h == 0 || self.at(w, x, y) != h), |x, y| far(w, x, y) > 3.5).is_some()
    }
    /// Lets a blow go and sees it through.
    fn strikes(&mut self, w: &World, i: &mut Input, aim: f32, pitch: f32, kick: bool) {
        let wait = if kick { kick::WINDUP } else { w.player.weapon.info().windup };
        self.hold = Some((aim, pitch, w.time, w.time + wait + 3. * DT));
        (i.aim, i.pitch, i.attack, i.kick, i.next, i.prev, i.mx, i.my) = (Some(aim), pitch, !kick, kick, false, false, 0., 0.);
    }
    /// A shot, if the gun is to hand; otherwise it is on its way there.
    fn shoots(&mut self, w: &World, i: &mut Input, aim: f32) -> bool {
        (i.prev, i.attack, i.kick, i.use_) = (false, false, false, false);
        if w.player.weapon.info().balls == 0 { i.next = true; return false; }
        i.next = false;
        i.aim = Some(aim);
        if !ready(w, false) { return false; }
        self.strikes(w, i, aim, 0., false);
        true
    }
}

/// How much is left of a thing where least is, across: 1 is all of it. Anybody can see how deep a cut goes.
pub fn neck(w: &World, thing: usize) -> f32 {
    let (Some(p), Some((f, _))) = (w.prop(thing), crate::props::stance(&w.floor.things[thing])) else { return 1. };
    let mut rows = std::collections::BTreeMap::<(u16, i32), (u32, u32)>::new();
    for (s, slot) in p.body.skin.iter().zip(&gem_matter::plan(f).slots) { let r = rows.entry((slot.part, (slot.at.2 / 0.12).floor() as i32)).or_default(); r.0 += 1; r.1 += s.held as u32; }
    let most = rows.values().map(|r| r.0).max().unwrap_or(0);
    rows.values().filter(|r| r.0 * 8 > most).map(|r| r.1 as f32 / r.0 as f32).fold(1., Alike::smaller)
}

pub(super) fn errands(h: &mut Habits, w: &World, out: &mut Vec<Errand>) {
    let p = &w.player;
    if w.boss.is_some() || w.arena.is_some() { return; }
    let (torch, burn, flood, breaks) = (h.has(Piece::Torch), h.has(Piece::Burn) && p.lives > 1, h.has(Piece::Flood), h.has(Piece::Break) && p.lives > 1);
    if !(torch || burn || flood || breaks) { return; }
    h.fire.look(w, true);
    let near: Vec<&Mob> = w.mobs.iter().filter(|m| foe(m) && far(w, m.x, m.y) < 14.).collect();
    if (torch || burn) && p.lives > 1 { flames(h, w, &near, out); }
    if burn { spills(h, w, &near, out); perches(h, w, &near, out); }
    if flood { drowns(w, out); }
    if breaks { cracks(h, w, &near, out); pillars(h, w, &near, out); }
}

/// To a flame with the blade, before whoever is coming is here.
fn flames(h: &Habits, w: &World, near: &[&Mob], out: &mut Vec<Errand>) {
    if hot(w) || w.player.weapons.iter().all(|g| g.info().balls > 0) { return; }
        // Whoever is up and coming; or lies in what would burn, for one who would burn them.
    let at: Vec<&Mob> = near.iter().copied().filter(|m| burnable(m.kind) && !m.burning()).filter(|m| hunts(m) && far(w, m.x, m.y) < 10. && seen(w, m.x, m.y) || h.has(Piece::Burn) && h.fire.at(w, m.x, m.y) > 0 && far(w, m.x, m.y) < 9.).collect();
    if at.is_empty() { return; }
    let piece = if h.has(Piece::Torch) { Piece::Torch } else { Piece::Burn };
    for t in w.floor.things.iter().filter(|t| !t.gone && is_alight(t)) {
        let d = far(w, t.x, t.y);
        // There has to be time for it: no good to be caught with a gun half put away.
        if d > 9. || at.iter().any(|m| hunts(m) && far(w, m.x, m.y) < d + 2.5) { continue; }
        out.push(Errand { piece, id: FLAME | t.id as u32, x: t.x, y: t.y, near: 1.5, far: 10, worth: 12 });
    }
}

/// To what holds something that burns, where somebody is, or will come after whoever broke it.
fn spills(h: &Habits, w: &World, near: &[&Mob], out: &mut Vec<Errand>) {
    // A blade that is alight does not make a hole, it makes a fire.
    if hot(w) || near.iter().any(|m| hunts(m) && far(w, m.x, m.y) < 5.) { return; }
    for t in w.floor.things.iter().filter(|t| full_of(w, t, lights) || t.kind == ThingKind::Barrel && whole(w, t)) {
        if far(w, t.x, t.y) > 9. || h.fire.lit.contains(&h.fire.at(w, t.x, t.y)) { continue; }
        let to = |m: &Mob| (m.x - t.x).hypotenuse(m.y - t.y);
        if !near.iter().filter(|m| burnable(m.kind) && !m.burning() && clear(&w.floor, t.x, t.y, m.x, m.y, false)).any(|m| to(m) < if sleeps(m) { 6. } else { 9. }) { continue; }
        if !w.floor.things.iter().any(|f| !f.gone && is_alight(f) && (f.x - t.x).hypotenuse(f.y - t.y) < 9.) { continue; }
        out.push(Errand { piece: Piece::Burn, id: SPILL | t.id as u32, x: t.x, y: t.y, near: 1.6, far: 9, worth: 6 });
    }
}

/// With fire on the blade: to the edge of what would burn, with it between the player and whoever is coming, or within reach of
/// whoever lies in it.
fn perches(h: &Habits, w: &World, near: &[&Mob], out: &mut Vec<Errand>) {
    if !hot(w) { return; }
    let (f, fire) = (&w.floor, &h.fire);
    for m in near.iter().filter(|m| burnable(m.kind) && !m.burning() && far(w, m.x, m.y) < 11.) {
        let theirs = fire.at(w, m.x, m.y);
        let mut best: Option<(f32, f32, f32)> = None;
        let (px, py) = tile(w.player.x, w.player.y);
        for y in py - 7..=py + 7 { for x in px - 7..=px + 7 {
            let (cx, cy) = mid((x, y));
            if x < 1 || y < 1 || x >= f.w - 1 || y >= f.h - 1 || !stands(f, cx, cy) || fire.on(w, (x, y)) > 0 || fire.bad(w, cx, cy) || fire.bites(w, cx, cy) { continue; }
            let d = far(w, cx, cy);
            let to = (m.x - cx).hypotenuse(m.y - cy);
            if best.is_some_and(|b| d >= b.2) || to < 1.4 || hunts(m) && to < d || !clear(f, cx, cy, m.x, m.y, false) { continue; }
            // Oil beside it: what grows is not lit from here, and wood is not walked through.
            let wet = |x: i32, y: i32| w.pools.on(x, y, lights) > 0.8;
            let good = if theirs > 0 { to < 3.2 && (-1..=1).any(|b| (-1..=1).any(|a| wet(x + a, y + b) && fire.on(w, (x + a, y + b)) == theirs)) }
                else { hunts(m) && (1..=3).filter(|k| { let u = 0.4 + *k as f32 * 0.6; let t = tile(cx + (m.x - cx) / to * u, cy + (m.y - cy) / to * u); u < to && wet(t.0, t.1) }).count() > 1 };
            if good { best = Some((cx, cy, d)); }
        } }
        if let Some((x, y, _)) = best { out.push(Errand { piece: Piece::Burn, id: PERCH | m.id, x, y, near: 0.35, far: 9, worth: 14 }); }
    }
}

/// To what holds water beside something that burns, and nobody lit it on purpose a moment ago.
fn drowns(w: &World, out: &mut Vec<Errand>) {
    if hot(w) { return; }
    for t in w.floor.things.iter().filter(|t| full_of(w, t, douses) && far(w, t.x, t.y) < 7.) {
        let by = |x: f32, y: f32, d: f32| (x - t.x).hypotenuse(y - t.y) < d && clear(&w.floor, t.x, t.y, x, y, false);
        let burns = w.fires.iter().any(|f| f.fuel > 2. && by(f.x as f32 + 0.5, f.y as f32 + 0.5, 2.2)) || w.pools.cells.iter().filter(|c| sears(c.stuff)).any(|c| { let (x, y) = w.pools.spot(c.at); by(x, y, 2.2) });
        if burns { out.push(Errand { piece: Piece::Flood, id: t.id as u32, x: t.x, y: t.y, near: 1.6, far: 8, worth: 6 }); }
    }
}

/// To a wall that is cracked through, on whichever side of it can be got at, when nobody is about to come and see.
fn cracks(h: &Habits, w: &World, near: &[&Mob], out: &mut Vec<Errand>) {
    if near.iter().any(|m| !sleeps(m) && far(w, m.x, m.y) < 9.) || w.heat > 5. { return; }
    for k in &w.building.weak { for (n, s) in crate::building::SIDES.iter().enumerate() {
        let (x, y) = mid((k.x + s.0, k.y + s.1));
        if stands(&w.floor, x, y) && !h.fire.bites(w, x, y) && far(w, x, y) < 12. { out.push(Errand { piece: Piece::Break, id: WALL | ((k.y * w.floor.w + k.x) * 4 + n as i32) as u32, x, y, near: 0.4, far: 12, worth: 2 }); }
    } }
}

/// Who is worth a roof: whoever would take more than a few blows.
fn heavy(w: &World, m: &Mob) -> bool { m.kind == MobKind::Warden || m.hp > 2 * w.player.weapons.iter().filter(|g| g.info().balls == 0).map(|g| g.info().damage).max().unwrap_or(1) || m.armour() > 0.4 }
/// Far enough off a pillar to be missed by what it holds and near enough to strike it, on the side away from somebody.
fn ring(fire: &Fires, w: &World, t: &Thing, from: (f32, f32)) -> Option<(f32, f32)> {
    let a = (t.y - from.1).arctangent2(t.x - from.0);
    [0., 0.4, -0.4, 0.8, -0.8, 1.2, -1.2].into_iter().map(|k| (t.x + (a + k).cosine() * RING, t.y + (a + k).sine() * RING)).find(|q| stands(&w.floor, q.0, q.1) && !fire.bites(w, q.0, q.1) && clear(&w.floor, q.0, q.1, t.x, t.y, false))
}
/// To a pillar that somebody lies under, or that somebody could be led under: it is cut nearly through first, and then waited by.
fn pillars(h: &Habits, w: &World, near: &[&Mob], out: &mut Vec<Errand>) {
    for t in w.floor.things.iter().filter(|t| !t.gone && holds_roof(t.kind) && far(w, t.x, t.y) < 9.) {
        if w.building.falls.iter().any(|f| f.thing == t.id) { continue; }
        let nearly = h.fire.nearly(w, t.id);
        for m in near.iter().filter(|m| heavy(w, m)) {
            let (d, mine) = ((m.x - t.x).hypotenuse(m.y - t.y), far(w, m.x, m.y));
            // There is time to cut it while they are not looking, or are a good way off yet.
            if !(if hunts(m) { nearly && d < 9. || mine > 7. } else { d < 12. && !(nearly && sleeps(m) && d > 1.6) }) { continue; }
            if let Some((x, y)) = ring(&h.fire, w, t, (m.x, m.y)) { out.push(Errand { piece: Piece::Break, id: PILLAR | t.id as u32, x, y, near: 0.15, far: 9, worth: 6 }); break; }
        }
    }
}

pub(super) fn arrived(h: &mut Habits, w: &World, e: &Errand, i: &mut Input) {
    let (what, n) = (e.id & 0xff00_0000, (e.id & 0x00ff_ffff) as usize);
    if h.fire.hold.is_some() { return; }
    // Not here: a step to one side first.
    if h.fire.bites(w, w.player.x, w.player.y) { if let Some(t) = h.fire.nearest(w, |_, _| true, |x, y| !h.fire.bad(w, x, y)) { go(w, i, t); } return; }
    if what == PERCH { if let Some(m) = w.mobs.iter().find(|m| m.id == n as u32) { i.aim.get_or_insert(way(w, m.x, m.y)); } return; }
    // Somebody in reach comes first.
    if i.attack && w.player.weapon.info().balls == 0 || i.kick { return; }
    let (aim, thing) = match what {
        WALL => { let s = crate::building::SIDES[n % 4]; ((-s.1 as f32).arctangent2(-s.0 as f32), None) }
        _ => { let t = &w.floor.things[n]; (way(w, t.x, t.y), Some(t)) }
    };
    if what == PILLAR {
        let t = thing.expect("it is one");
        // The last blow is kept until somebody is under it: `topple`.
        if h.fire.bitten.is_none_or(|b| b.0 != t.id) { h.fire.bitten = Some((t.id, neck(w, t.id), 0.)); }
        if h.fire.nearly(w, t.id) && !w.mobs.iter().any(|m| foe(m) && sleeps(m) && (m.x - t.x).hypotenuse(m.y - t.y) < UNDER) { i.aim = Some(aim); return; }
    }
    // One blow at a time: what follows on in a chain cuts otherwise, and this has to be left standing by a neck.
    if what == PILLAR && w.player.arms.beat > 0 { i.aim = Some(aim); return; }
    if thing.is_some_and(|t| !seen(w, t.x, t.y)) { return h.tire(e.piece, e.id, w, 20.); }
    if w.player.weapon.info().balls > 0 { (i.next, i.attack) = (true, false); return; }
    i.next = false;
    i.aim = Some(aim);
    if ready(w, false) { h.fire.strikes(w, i, aim, thing.map_or(0., |t| down_on(w, t)), false); }
}

pub(super) fn reflex(h: &mut Habits, w: &World, i: &mut Input) {
    let (torch, burn, flood, breaks) = (h.has(Piece::Torch), h.has(Piece::Burn), h.has(Piece::Flood), h.has(Piece::Break));
    if !(torch || burn || flood || breaks) || w.boss.is_some() { return; }
    let fire = &mut h.fire;
    fire.look(w, false);
    fire.learns(w);
    fire.looks_up(w);
    if let Some((aim, pitch, from, until)) = fire.hold {
        // It has only now been let go.
        if w.time == from {} else if w.time < until && w.player.act != Act::Hurt { (i.aim, i.pitch, i.attack, i.kick, i.next, i.prev, i.mx, i.my) = (Some(aim), pitch, false, false, false, false, 0., 0.); } else { fire.hold = None; }
    }
    if fire.hold.is_none() && w.arena.is_none() && !fire.bites(w, w.player.x, w.player.y) {
        let _ = burn && light(fire, w, i) || flood && charge(fire, w, i) || breaks && topple(fire, w, i);
    }
    if burn && fire.hold.is_none() && w.player.weapon.info().balls > 0 && fire.has_them(w) { i.attack = false; }
    // Whatever it is they do: what a roof brings down strikes sparks as well.
    careful(fire, w, i);
    if breaks { from_under(&fire.falls, w, i); }
}

/// Puts fire to whatever somebody stands in, by whatever is to hand: a flame that can be kicked or shot over, or the blade.
fn light(fire: &mut Fires, w: &World, i: &mut Input) -> bool {
    let p = &w.player;
    if w.time < fire.done || p.lives < 2 { return false; }
    let near: Vec<&Mob> = w.mobs.iter().filter(|m| foe(m) && burnable(m.kind) && !m.burning() && far(w, m.x, m.y) < 10. && seen(w, m.x, m.y)).collect();
    if near.is_empty() { return false; }
    let any = |fire: &Fires, at: (i32, i32)| near.iter().any(|m| fire.catches(w, at, m)) && fire.way_out(w, at);
    let flames: Vec<&Thing> = w.floor.things.iter().filter(|t| !t.gone && is_alight(t) && far(w, t.x, t.y) < 9.).collect();
    if ready(w, true) { for t in &flames {
        let (d, a) = (far(w, t.x, t.y), way(w, t.x, t.y));
        // What is in a pot runs further than what is in a brazier.
        if d - 0.3 >= kick::REACH.smaller(2.) - 0.05 || t.kind == ThingKind::Cauldron && d < 1.3 || !seen(w, t.x, t.y) || !any(fire, lands(w, t, a)) { continue; }
        fire.look(w, true);
        if !any(fire, lands(w, t, a)) { continue; }
        fire.done = w.time + 1.;
        fire.strikes(w, i, a, 0., true);
        return true;
    } }
    let blade = p.weapon.info();
    if hot(w) && blade.balls == 0 && ready(w, false) { for m in &near {
        let (d, theirs) = (far(w, m.x, m.y), fire.at(w, m.x, m.y));
        if theirs == 0 || theirs == fire.at(w, p.x, p.y) || d > 4.5 { continue; }
        let aim = if d - 0.35 <= blade.reach { Some((way(w, m.x, m.y), 0., tile(m.x, m.y))) } else if hunts(m) && d < blade.reach + 1.2 { None } else {
            // Low, onto the floor between; whoever is a step off would be in the way of that.
            let to = |c: &crate::wet::Cell| { let (x, y) = w.pools.spot(c.at); (x, y, far(w, x, y)) };
            let cells = w.pools.cells.iter().filter(|c| lights(c.stuff)).map(to).filter(|c| c.2 > 0.7 && c.2 < blade.reach - 0.15 && seen(w, c.0, c.1) && fire.at(w, c.0, c.1) == theirs);
            cells.min_by(|a, b| (a.0 - m.x).hypotenuse(a.1 - m.y).against(&(b.0 - m.x).hypotenuse(b.1 - m.y))).map(|c| (way(w, c.0, c.1), -((EYE_H - 0.1) / c.2).arctangent(), tile(c.0, c.1)))
        };
        let Some((a, pitch, at)) = aim else { continue };
        fire.look(w, true);
        if !fire.catches(w, at, m) || !fire.way_out(w, at) { continue; }
        fire.done = w.time + 1.;
        fire.strikes(w, i, a, pitch, false);
        return true;
    } }
    // From further off, with powder to spare.
    if p.charges > 0 && has_gun(w) { for t in &flames {
        let (d, a) = (far(w, t.x, t.y), way(w, t.x, t.y));
        if d < 1.5 || !any(fire, lands(w, t, a)) || !shot_at(w, t) { continue; }
        fire.look(w, true);
        if any(fire, lands(w, t, a)) { if fire.shoots(w, i, a) { fire.done = w.time + 1.; } return true; }
    } }
    false
}

/// With nothing in the gun but ether: into whatever carries it, when somebody stands in that and the player does not.
fn charge(fire: &mut Fires, w: &World, i: &mut Input) -> bool {
    let p = &w.player;
    let wet = |x: f32, y: f32| w.pools.at(x, y).is_some_and(|c| carries(c.0)) || w.wades(x, y);
    if p.charges > 0 || p.ether < ETHER_SHOT || !has_gun(w) || wet(p.x, p.y) || wet(p.x + p.vx * 0.1, p.y + p.vy * 0.1) { return false; }
    let near = |m: &&Mob| foe(m) && far(w, m.x, m.y) < 10. && seen(w, m.x, m.y);
    // It takes a moment to draw: whoever is about to wade is reason enough.
    let will = |m: &Mob| { let a = way(w, m.x, m.y); hunts(m) && (1..=4).any(|k| { let d = k as f32 * 0.5; wet(m.x - a.cosine() * d, m.y - a.sine() * d) }) };
    if w.mobs.iter().filter(near).any(|m| far(w, m.x, m.y) > 2.6 && (wet(m.x, m.y) || will(m))) { fire.keeps = w.time + 0.6; }
    if w.time > fire.keeps || w.mobs.iter().any(|m| foe(m) && hunts(m) && far(w, m.x, m.y) < 2.) { return false; }
    if p.weapon.info().balls == 0 { i.next = true; return true; }
    i.next = false;
    for m in w.mobs.iter().filter(near).filter(|m| wet(m.x, m.y)) {
        let (d, a) = (far(w, m.x, m.y), way(w, m.x, m.y));
        // It comes down at the first who is in the way.
        let before = |o: &Mob| { let (x, y) = (o.x - p.x, o.y - p.y); let k = x * a.cosine() + y * a.sine(); o.id != m.id && k > 0. && k < d && (x * a.sine() - y * a.cosine()).abs() < 0.6 };
        if w.mobs.iter().any(|o| !o.gone && o.mode != Mode::Dead && o.h < 0.4 && before(o)) { continue; }
        fire.shoots(w, i, a);
        break;
    }
    true
}

/// The last blow to a pillar, when somebody is under what it holds and the player is not; and then keeps them there.
fn topple(fire: &mut Fires, w: &World, i: &mut Input) -> bool {
    let p = &w.player;
    let falls = fire.falls.clone();
    for f in &falls {
        let left = f.at - w.time;
        if left < 0.1 || left > 1.2 || !ready(w, true) || !falls_on(w, f) { continue; }
        // Whoever stands under it is left there.
        if let Some(m) = w.mobs.iter().find(|m| foe(m) && (m.x - f.x).hypotenuse(m.y - f.y) < BAY_R && far(w, m.x, m.y) < kick::REACH + 0.6) {
            (i.attack, i.kick) = (false, false);
            if p.lives > 1 { baits(fire, w, i, m); }
            return true;
        }
        // A push towards it, and they are off their feet until it lands.
        let sent = |m: &Mob| { let (a, k) = (way(w, m.x, m.y), w.kick_sends(m)); (m.x + a.cosine() * k, m.y + a.sine() * k) };
        let to = |m: &Mob| { let t = sent(m); (t.0 - f.x).hypotenuse(t.1 - f.y) };
        if let Some(m) = w.mobs.iter().find(|m| foe(m) && far(w, m.x, m.y) < kick::REACH && seen(w, m.x, m.y) && to(m) < PUSHED_IN && slides(w, (m.x, m.y), sent(m))) { let a = way(w, m.x, m.y); fire.strikes(w, i, a, 0., true); return true; }
    }
    // While there is more to come down beside them the blade waits: it is the roof that is to have them. They are led to
    // where a push sends them under it.
    let next = falls.iter().any(|f| f.at - w.time > 0.1 && far(w, f.x, f.y) < 5. && seen(w, f.x, f.y));
    if next && let Some(m) = w.mobs.iter().filter(|m| foe(m) && seen(w, m.x, m.y)).min_by(|a, b| far(w, a.x, a.y).against(&far(w, b.x, b.y))) && far(w, m.x, m.y) < 5. && p.lives > 1 {
        i.attack = false;
        // Whoever leaps, and the Warden, cannot be stepped back from.
        if matches!(m.mode, Mode::Windup | Mode::Attack) && (m.reaches(m.best()).dash > 0. || m.kind == MobKind::Warden) {
            if far(w, m.x, m.y) < kick::REACH && ready(w, true) { fire.strikes(w, i, way(w, m.x, m.y), 0., true); }
            return true;
        }
        baits(fire, w, i, m);
        return true;
    }
    let Some((thing, ..)) = fire.bitten else { return false };
    let t = &w.floor.things[thing];
    // Whoever is to have this roof on them is led to it, and not kicked away from it.
    if i.kick && !t.gone && fire.nearly(w, thing) && let Some(m) = w.mobs.iter().filter(|m| foe(m) && heavy(w, m) && far(w, m.x, m.y) < kick::REACH).min_by(|a, b| far(w, a.x, a.y).against(&far(w, b.x, b.y))) {
        let (a, k) = (way(w, m.x, m.y), w.kick_sends(m));
        if (m.x + a.cosine() * k - t.x).hypotenuse(m.y + a.sine() * k - t.y) > (m.x - t.x).hypotenuse(m.y - t.y) { i.kick = false; }
    }
    if !ready(w, false) { return false; }
    let d = far(w, t.x, t.y);
    if t.gone || d < UNDER || w.building.falls.iter().any(|f| f.thing == thing) || !fire.nearly(w, thing) { return false; }
    // Whoever walks is met where they are when the blow lands, and not where they were when it was let go.
    let lands = p.swing_times().0 / DT;
    let off = |m: &Mob| (m.x + (m.x - m.px) * lands - t.x).hypotenuse(m.y + (m.y - m.py) * lands - t.y);
    if !w.mobs.iter().any(|m| foe(m) && heavy(w, m) && off(m) < UNDER - 0.3 && clear(&w.floor, t.x, t.y, m.x, m.y, false)) { return false; }
    let (a, g) = (way(w, t.x, t.y), p.weapon.info());
    // Nobody in the way of it.
    if g.balls == 0 && d < g.reach.smaller(WALL_REACH) + 0.38 && !w.mobs.iter().any(|m| m.fightable() && far(w, m.x, m.y) - 0.35 <= g.reach && crate::sim::angle_gap(way(w, m.x, m.y), a) <= g.arc.to_radians()) { fire.strikes(w, i, a, 0., false); return true; }
    if p.charges > 0 && has_gun(w) && d < 8. && shot_at(w, t) { fire.shoots(w, i, a); return true; }
    false
}

/// Whoever comes halts where they can strike, and a push sends them back the way they came. So the player goes where one or
/// the other is under something at the time it comes down, steps back from the blow, and is there again for the next.
fn baits(fire: &mut Fires, w: &World, i: &mut Input, m: &Mob) {
    let (p, falls) = (&w.player, fire.falls.clone());
    let (near, sent) = (m.reaches(m.best()).near, w.kick_sends(m));
    let d = far(w, m.x, m.y);
    // A blade that is on its way down strikes as surely as one that is still to come.
    let blow = m.mode == Mode::Windup || m.mode == Mode::Attack && m.t <= crate::tuning::minds::SWING_TOUCH;
    if blow && d < near + STEPS_BACK {
        // Too late to be out of it.
        if m.mode == Mode::Windup && m.t > m.tell() - 0.15 && d < near + 0.25 && ready(w, true) { fire.strikes(w, i, way(w, m.x, m.y), 0., true); return; }
        // Straight back, or past a wall or what else is coming down.
        let a = (p.y - m.y).arctangent2(p.x - m.x);
        let at = |a: f32| (p.x + a.cosine() * 0.4, p.y + a.sine() * 0.4);
        if let Some(a) = [0., 0.5, -0.5, 1., -1.].iter().map(|k| a + k).find(|a| { let (x, y) = at(*a); fits(w, x, y) && clear_of(&falls, x, y) >= OFF.smaller(clear_of(&falls, p.x, p.y)) }) { go(w, i, at(a)); return; }
    }
    // One place, and there: whoever thinks again at every step only leads them round in a ring.
    let to = match fire.lure { Some((x, y, until)) if w.time < until && clear_of(&falls, x, y) >= OFF - 0.01 => (x, y), _ => {
        let spots = falls.iter().flat_map(|f| [OFF, OFF + 0.4, OFF + 0.8, near + sent].into_iter().flat_map(move |r| (0..16).map(move |k| { let a = k as f32 * TAU / 16.; (f.x + a.cosine() * r, f.y + a.sine() * r) })));
        let spots = spots.filter(|s| fits(w, s.0, s.1) && clear_of(&falls, s.0, s.1) >= OFF - 0.01).chain(fire.lure.map(|l| (l.0, l.1)).filter(|s| clear_of(&falls, s.0, s.1) >= OFF - 0.01));
        let Some((_, to)) = spots.map(|s| (promises(&falls, w, m, s, near) - 0.03 * far(w, s.0, s.1) + if fire.lure.is_some_and(|l| (l.0, l.1) == s) { 0.15 } else { 0. }, s)).max_by(|a, b| a.0.against(&b.0)) else { return };
        fire.lure = Some((to.0, to.1, w.time + 0.2));
        to
    } };
    (i.mx, i.my) = (0., 0.);
    if far(w, to.0, to.1) < 0.12 { return; }
    let next = round(&falls, (p.x, p.y), to);
    let a = way(w, next.0, next.1);
    // Not back into a blow that is still to come.
    if !(blow && (p.x + a.cosine() * 0.15 - m.x).hypotenuse(p.y + a.sine() * 0.15 - m.y) < d.smaller(near + STEPS_BACK)) { go(w, i, next); }
}
/// Nothing catches whoever is pushed from here to there.
fn slides(w: &World, a: (f32, f32), b: (f32, f32)) -> bool { (1..=4).all(|k| { let u = k as f32 / 4.; fits(w, a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u) }) }
/// Somebody can stand under it, and it has not found its rest since it warned.
fn falls_on(w: &World, f: &Fall) -> bool { stands(&w.floor, f.x, f.y) && match f.load { Load::Bay(tile) => f.loose || w.bay_goes(tile), _ => true } }
/// There is room for a body.
fn fits(w: &World, x: f32, y: f32) -> bool { !crate::nav::bumps(&w.floor, x, y, PLAYER_R, &w.sim.walk) }
/// The next step on the way there: round all that comes down, not under it.
fn round(falls: &[Fall], at: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    if (1..6).all(|k| { let u = k as f32 / 6.; clear_of(falls, at.0 + (to.0 - at.0) * u, at.1 + (to.1 - at.1) * u) >= OFF - 0.1 }) { return to; }
    let n = falls.len() as f32;
    let c = falls.iter().fold((0., 0.), |c, f| (c.0 + f.x / n, c.1 + f.y / n));
    let r = falls.iter().map(|f| (f.x - c.0).hypotenuse(f.y - c.1)).fold(0., Alike::larger) + OFF + 0.15;
    let (a, b) = ((at.1 - c.1).arctangent2(at.0 - c.0), (to.1 - c.1).arctangent2(to.0 - c.0));
    let a = a + ((b - a + TAU * 1.5).rem_euclid(TAU) - TAU / 2.).clamp(-0.5, 0.5);
    (c.0 + a.cosine() * r, c.1 + a.sine() * r)
}
/// How much of the roof would have them, if the player went there and stayed: thought through in tenths of a second. They come
/// straight on, round what stands in the way, halt where they can strike, and go back the way they came when they are pushed.
fn promises(falls: &[Fall], w: &World, m: &Mob, to: (f32, f32), near: f32) -> f32 {
    const BEAT: f32 = 0.1;
    let sent = w.kick_sends(m);
    let (mut me, mut them) = ((w.player.x, w.player.y), (m.x, m.y));
    let mut busy = match m.mode { Mode::Stagger => m.timer - m.t, Mode::Windup => m.tell() - m.t + m.spent(), Mode::Attack => m.spent() - m.t, _ => 0. };
    let mut push_at = w.player.kick_at - w.time;
    let lands: Vec<_> = falls.iter().filter(|f| falls_on(w, f)).map(|f| (f.x, f.y, f.at - w.time)).collect();
    let end = lands.iter().map(|f| f.2).fold(0., Alike::larger);
    let (mut t, mut worth) = (0., 0.);
    while t < end {
        let next = round(falls, me, to);
        let d = (next.0 - me.0).hypotenuse(next.1 - me.1);
        if d > 0.05 { let k = (WALK * BEAT / d).smaller(1.); let on = (me.0 + (next.0 - me.0) * k, me.1 + (next.1 - me.1) * k); if fits(w, on.0, on.1) { me = on; } }
        let (dx, dy) = (me.0 - them.0, me.1 - them.1);
        let d = dx.hypotenuse(dy).larger(0.01);
        let back = (them.0 - dx / d * sent, them.1 - dy / d * sent);
        if t >= push_at && d < kick::REACH - 0.1 && slides(w, them, back) && lands.iter().any(|f| (0.2..1.1).contains(&(f.2 - t)) && (back.0 - f.0).hypotenuse(back.1 - f.1) < PUSHED_IN) { (them, busy, push_at) = (back, 1.2, t + kick::RECOVERY); }
        else if busy > 0. { busy -= BEAT; }
        else if d < near { busy = m.tell() + m.spent(); }
        else {
            let a = dy.arctangent2(dx);
            let free = |a: f32| fits(w, them.0 + a.cosine() * BONE_SPEED * BEAT, them.1 + a.sine() * BONE_SPEED * BEAT);
            if let Some(a) = [0., 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6].iter().map(|k| a + k).find(|a| free(*a)) { them = (them.0 + a.cosine() * BONE_SPEED * BEAT, them.1 + a.sine() * BONE_SPEED * BEAT); }
        }
        for f in lands.iter().filter(|f| (t..t + BEAT).contains(&f.2)) { worth += (1. - (them.0 - f.0).hypotenuse(them.1 - f.1) / BAY_R).larger(0.); }
        t += BEAT;
    }
    worth
}

/// Off what is alight, and not onto it; and no fire on the blade where the player stands in what would burn.
fn careful(fire: &mut Fires, w: &World, i: &mut Input) {
    let p = &w.player;
    let mine = fire.at(w, p.x, p.y);
    if hot(w) && mine > 0 && i.attack && p.weapon.info().balls == 0 {
        let g = p.weapon.info();
        let near = |x: f32, y: f32, r: f32| far(w, x, y) - 0.35 <= r && fire.at(w, x, y) == mine;
        if w.mobs.iter().any(|m| m.fightable() && burnable(m.kind) && near(m.x, m.y, g.reach)) || w.floor.things.iter().any(|t| !t.gone && flammable(t.kind) && near(t.x, t.y, g.reach.smaller(2.))) {
            i.attack = false;
            fire.hold = None;
            if w.mobs.iter().any(|m| m.fightable() && far(w, m.x, m.y) < kick::REACH) { i.kick = ready(w, true); }
            if let Some(t) = fire.nearest(w, |x, y| !fire.bad(w, x, y), |x, y| fire.at(w, x, y) == 0) { go(w, i, t); }
        }
    }
    if w.fires.is_empty() && fire.lit.is_empty() && !w.pools.cells.iter().any(|c| sears(c.stuff)) { return; }
    let burns = |x: f32, y: f32| w.fires.iter().any(|f| f.heat > 0.3 && (f.x, f.y) == tile(x, y));
    if fire.bad(w, p.x, p.y) {
        // One place, and there: on the line between two tiles the nearest is now this one and now that.
        let open = |x: f32, y: f32| !burns(x, y) && !fire.bites(w, x, y);
        let kept = fire.refuge.filter(|r| w.time < r.1 && !fire.bad(w, mid(r.0).0, mid(r.0).1)).map(|r| r.0);
        let found = std::cell::Cell::new(kept);
        let good = |x: f32, y: f32| match kept { Some(k) => tile(x, y) == k, None => { let g = !fire.bad(w, x, y); if g && !fire.bites(w, x, y) { found.set(Some(tile(x, y))); } g } };
        let out = fire.nearest(w, open, good).or_else(|| fire.nearest(w, |_, _| true, good));
        if kept.is_none() || out.is_none() { fire.refuge = found.get().filter(|_| out.is_some()).map(|t| (t, w.time + 1.)); }
        if let Some(t) = out { go(w, i, t); fire.hold = None; }
        return;
    }
    let n = i.mx.hypotenuse(i.my);
    if n < 0.05 { return; }
    let a = i.my.arctangent2(i.mx);
    let ok = |a: f32| [0.35, 0.7].iter().all(|d| { let (x, y) = (p.x + a.cosine() * d, p.y + a.sine() * d); stands(&w.floor, x, y) && !fire.bad(w, x, y) && !fire.bites(w, x, y) });
    if let Some((b, until)) = fire.slip { if w.time < until && ok(b) { (i.mx, i.my) = (b.cosine() * n, b.sine() * n); return; } }
    let ahead = [0.35, 0.7].iter().any(|d| fire.bad(w, p.x + a.cosine() * d, p.y + a.sine() * d));
    if !ahead { return; }
    // Between the flames and somebody who is after the player: out from between them, not to and fro.
    if let Some(m) = w.mobs.iter().filter(|m| hunts(m) && far(w, m.x, m.y) < 2.5).min_by(|a, b| far(w, a.x, a.y).against(&far(w, b.x, b.y))) {
        let off = |a: f32| (p.x + a.cosine() * 0.7 - m.x).hypotenuse(p.y + a.sine() * 0.7 - m.y);
        if let Some(b) = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.).filter(|b| ok(*b)).max_by(|a, b| off(*a).against(&off(*b))) {
            fire.slip = Some((b, w.time + 0.5));
            (i.mx, i.my) = (b.cosine() * n, b.sine() * n);
            return;
        }
    }
    match [0.5, -0.5, 1., -1., 1.5, -1.5].into_iter().map(|k| a + k).find(|a| ok(*a)) { Some(a) => (i.mx, i.my) = (a.cosine() * n, a.sine() * n), None => (i.mx, i.my) = (0., 0.) }
}
fn go(w: &World, i: &mut Input, t: (f32, f32)) { let a = way(w, t.0, t.1); (i.mx, i.my, i.sprint) = (a.cosine(), a.sine(), true); }

/// How far round a pillar what it holds up comes down, near enough.
const UNDER: f32 = 1.8;
/// As near as the player stands to the middle of what comes down, of their own will.
const OFF: f32 = BAY_R + 0.7;
/// How near the middle of it a push has to send them.
const PUSHED_IN: f32 = BAY_R - 0.15;
/// How much further than where it halts to strike they step back from a blow. The end of a guard's blade still meets the player 0.5
/// further, and they are not to stand at the very edge of that.
const STEPS_BACK: f32 = 0.8;
/// How far a place is from the nearest thing that comes down, however late: between two of them one is caught.
fn clear_of(falls: &[Fall], x: f32, y: f32) -> f32 { falls.iter().map(|f| (x - f.x).hypotenuse(y - f.y)).fold(f32::MAX, Alike::smaller) }
/// Out from under what is coming down.
fn from_under(falls: &[Fall], w: &World, i: &mut Input) {
    let p = &w.player;
    let safe = BAY_R + 0.35;
    // Every bay of it comes down by itself, and out from under one is no use under the next.
    let clear_of = |x: f32, y: f32| clear_of(falls, x, y);
    let d = clear_of(p.x, p.y);
    if d >= safe + 0.3 { return; }
    if d >= safe { if clear_of(p.x + i.mx * 0.3, p.y + i.my * 0.3) < d { (i.mx, i.my) = (0., 0.); } return; }
    let run = |a: f32| { let mut n = 0.; let at = |n: f32| (p.x + a.cosine() * n, p.y + a.sine() * n); while n < 6. && clear_of(at(n).0, at(n).1) < safe + 0.2 && stands(&w.floor, at(n + 0.3).0, at(n + 0.3).1) { n += 0.3; } clear_of(at(n).0, at(n).1).smaller(safe + 0.2) * 4. - n };
    let a = (0..16).map(|k| k as f32 * TAU / 16.).max_by(|a, b| run(*a).against(&run(*b))).unwrap_or(0.);
    (i.mx, i.my, i.sprint) = (a.cosine(), a.sine(), true);
}
