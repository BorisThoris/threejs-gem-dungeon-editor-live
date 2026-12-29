//! The satchel comes off the back and stands open on the floor. It is a loose thing like any other, and so is whatever was in it:
//! each stands there as its own body, with its own weight, to be looked at, taken out and put in, while the world goes on. Nothing
//! keeps a list of what is in it. What stands within it when it is taken up again is what it holds.
//!
//! The belt stays on. Whoever has no satchel on their back has the places of the belt and no others: `Player::slots` says so.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Item;
use crate::ground::{Fallen, What};
use crate::lying::Lies;
use crate::lost::Lost;
use crate::map::{Floor, SOLID, Thing, ThingKind, Tile};
use crate::nav::clear;
use crate::state::*;
use crate::tuning::{EYE_H, FLOORS, bags::*};
use gem_matter::{Act, Figure, GRAIN, Part, R, V, plan, pose, yaw};
use std::sync::OnceLock;

/// The grip on the outside of an open satchel, at the same height as its leather.
pub fn satchel_arm_grip(mid: V, turn: R) -> gem_matter::moves::Grip {
    let side = crate::lying::side(Figure::Satchel).mid;
    let at = mid + turn.go(V(-0.02, 0.69, 0.16) - side);
    let direction = turn.go(V(-1., 0., 0.));
    gem_matter::moves::Grip { at, turn: gem_matter::aim(direction, turn.go(V(0., 0., 1.))) }
}

/// How something stands in a satchel: the turn in which it is least wide, how high its middle is then over what it stands on, and
/// how far it reaches from there each way, back and forth and to the sides. Its middle is where `lying::posed` turns it about.
#[derive(Clone, Copy)]
struct Stood { turn: R, h: f32, deep: (f32, f32), wide: (f32, f32) }
fn on_end(f: Figure) -> Stood {
    static ALL: [OnceLock<Stood>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let mut parts: Vec<Part> = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let mid = crate::lying::side(f).mid;
        let at: Vec<V> = plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at) - mid).collect();
        let ways = [R::ID, gem_matter::pitch(std::f32::consts::FRAC_PI_2), gem_matter::roll(std::f32::consts::FRAC_PI_2)];
        let wide = |r: &R| at.iter().map(|p| { let q = r.go(*p); q.0.hypotenuse(q.1) }).fold(0., Alike::larger);
        // As it was made, unless another way it takes much less room.
        let turn = ways.iter().copied().fold(ways[0], |a, b| if wide(&b) < wide(&a) * 0.8 { b } else { a });
        let g = plan(f).grain * 0.5;
        let reach = |of: fn(V) -> f32| at.iter().map(|p| of(turn.go(*p))).fold((0f32, 0f32), |a, v| (a.0.larger(-v), a.1.larger(v)));
        let ((a, b), (c, d)) = (reach(|q| q.0), reach(|q| q.1));
        Stood { turn, h: at.iter().map(|p| -turn.go(*p).2).fold(0., Alike::larger) + g, deep: (a + g, b + g), wide: (c + g, d + g) }
    })
}

/// What the way on is said with where the satchel is not on the back.
pub(crate) const WITHOUT: &str = ", without your satchel";
/// Of what was left on the floor above: which of its places a thing stood in, over the number it has itself.
pub(crate) const LEFT: i32 = 1 << 8;
/// And of a satchel whose it is, over how many places it has.
pub(crate) const WHOSE: i32 = 1 << 5;
/// Above the satchel flag, owner, and slot count. This leaves room below the dug-out item flag.
pub(crate) const STRAP_BITS: u32 = 12;

fn stands_open(t: &Thing, lying: &[Lies], lost: &[Lost]) -> Option<(V, R)> {
    if t.kind != ThingKind::Satchel { return None; }
    let (at, turn) = crate::lying::at_rest(t, Figure::Satchel, lying, lost)?;
    if turn.go(V(0., 0., 1.)).2 < 0.95 { return None; }
    Some((at - turn.go(crate::lying::side(Figure::Satchel).mid), turn))
}

fn place_in((foot, turn): (V, R), x: f32, y: f32) -> Option<usize> {
    let q = turn.back(V(x - foot.0, y - foot.1, 0.));
    let (a, b) = (q.0 / EACH + DEEP as f32 * 0.5, q.1 / EACH + WIDE as f32 * 0.5);
    (a >= 0. && b >= 0. && a < DEEP as f32 && b < WIDE as f32).then_some(a as usize * WIDE + b as usize)
}

/// How fast what stands in a satchel flies from a blow with so much behind it.
pub(crate) fn flung(weight: f32) -> f32 { (FLINGS.0 * weight.larger(0.).sqrt()).clamp(FLINGS.0, FLINGS.1) }

fn bags_go(floor: &mut Floor, lying: &mut Vec<Lies>, lost: &mut Vec<Lost>, who: impl Fn(usize) -> bool) {
    let bags: Vec<_> = floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone)
        .map(|t| (t.id, who(t.state as usize), stands_open(t, lying, lost))).collect();
    if !bags.iter().any(|b| b.1) { return; }
    let gone: Vec<_> = floor.things.iter().filter(|t| !t.gone && match t.kind {
        ThingKind::Satchel => who(t.state as usize),
        ThingKind::Drop if !lost.iter().any(|l| l.goods() == Some(t.id)) => bags.iter()
            .find(|b| b.2.and_then(|put| place_in(put, t.x, t.y)).is_some()).is_some_and(|b| b.1),
        _ => false,
    }).map(|t| t.id).collect();
    for &i in &gone { floor.things[i].gone = true; }
    lying.retain(|l| gone.binary_search(&l.thing).is_err());
    lost.retain(|l| l.goods().is_none_or(|i| gone.binary_search(&i).is_err()));
}

/// A satchel carried down the stairs is followed by the items it held.
pub(crate) fn keep_bag_item(kind: ThingKind, n: i32, going: &mut bool, who: impl Fn(usize) -> bool) -> bool {
    if !(LEFT..crate::ground::DUG).contains(&n) { return true; }
    if kind == ThingKind::Satchel { *going = who((n % LEFT / WHOSE) as usize); }
    !*going
}

fn keep_bag_falls(who: impl Fn(usize) -> bool) -> impl FnMut(&Fallen) -> bool {
    let mut going = false;
    move |f| match &f.what {
        What::Thing(kind, n) => keep_bag_item(*kind, *n, &mut going, &who),
        _ => true,
    }
}

impl Player {
    /// Whether there is a satchel on their back.
    pub fn wears_satchel(&self) -> bool { self.slots > BELT }

    /// Bring this weapon to the front of the rack so it is the one the strap takes.
    pub fn strap(&mut self, weapon: crate::Weapon) -> bool {
        let Some(mount) = weapon.sling() else { return false };
        if self.arm_assigned(weapon) || mount == 1 && !self.wears_satchel()
            || self.slung_arms()[mount].is_some_and(|on| on != weapon) { return false; }
        let Some(at) = self.weapons.iter().position(|&w| w == weapon) else { return false };
        self.weapons.remove(at);
        self.weapons.insert(0, weapon);
        true
    }

    /// A weapon assigned to either hand cannot also ride on a strap.
    pub fn arm_assigned(&self, weapon: crate::Weapon) -> bool {
        crate::wield::Hand::ALL.into_iter().any(|h| self.weapon_in(h) == Some(weapon))
    }

    /// The shorter arm on a hip loop and a longer one cinched to the bag. Polearms and odd pieces need a hand.
    pub fn slung_arms(&self) -> [Option<crate::Weapon>; 2] {
        self.slung_without(None)
    }

    pub(crate) fn slung_without(&self, drawing: Option<crate::Weapon>) -> [Option<crate::Weapon>; 2] {
        let mut mounts = [None; 2];
        for &weapon in self.weapons.iter().filter(|&&w| Some(w) != drawing && !self.arm_assigned(w)) {
            let Some(slot) = weapon.sling() else { continue };
            if slot == 1 && !self.wears_satchel() { continue; }
            mounts[slot].get_or_insert(weapon);
        }
        mounts
    }
}

impl crate::Weapon {
    pub fn sling(self) -> Option<usize> {
        use crate::Weapon::*;
        match self {
            Sword | Axe | Pistol | Knife | Flail => Some(0),
            Blunderbuss | Pick | Bow | Bailiff | Crossbow => Some(1),
            Spear | Staff | Bill | Found | Maul | Greatsword | Surveyor | Ram | Caster => None,
        }
    }
}

impl World {
    /// The middle of a satchel's bottom and how it is turned, if it stands open there.
    fn satchel_stands(&self, i: usize) -> Option<(V, R)> {
        stands_open(&self.floor.things[i], &self.lying, &self.lost)
    }
    /// Which place of that satchel a point is over, counted from 0, row by row.
    fn satchel_place(&self, i: usize, x: f32, y: f32) -> Option<usize> {
        place_in(self.satchel_stands(i)?, x, y)
    }
    /// Where that place is.
    pub fn satchel_spot(&self, i: usize, place: usize) -> Option<(f32, f32)> {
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
        let s = on_end(crate::lying::look(item as usize, &self.lore.tint));
        self.stands_there(ThingKind::Drop, item as i32, x, y, turn.then(s.turn), s.h + BOTTOM);
    }
    /// What stands in it makes room: each in its own place, none through the leather, and as little in one another as may be.
    fn satchel_settles(&mut self, i: usize) {
        let Some((foot, turn)) = self.satchel_stands(i) else { return };
        let (deep, wide) = (DEEP as f32 * EACH * 0.5, WIDE as f32 * EACH * 0.5);
        struct One { thing: usize, at: (f32, f32), r: f32, lo: (f32, f32), hi: (f32, f32) }
        let mut all: Vec<One> = self.satchel_holds(i).into_iter().filter_map(|(thing, place)| {
            let s = on_end(crate::lying::figure(&self.floor.things[thing], &self.lore.tint)?);
            // The leather first, and then its own place: that is how it is known which it is.
            let span = |n: usize, half: f32, reach: (f32, f32)| {
                let (a, b) = (n as f32 * EACH - half + KEEPS, (n + 1) as f32 * EACH - half - KEEPS);
                let (lo, hi) = ((reach.0 - half).clamp(a, b), (half - reach.1).clamp(a, b));
                (a.larger(lo).smaller(b), b.smaller(hi).larger(a))
            };
            let (x, y) = (span(place / WIDE, deep, s.deep), span(place % WIDE, wide, s.wide));
            let ((lx, hx), (ly, hy)) = ((x.0.smaller(x.1), x.0.larger(x.1)), (y.0.smaller(y.1), y.0.larger(y.1)));
            Some(One { thing, at: ((lx + hx) * 0.5, (ly + hy) * 0.5), r: (s.deep.0 + s.deep.1 + s.wide.0 + s.wide.1) * 0.25, lo: (lx, ly), hi: (hx, hy) })
        }).collect();
        for _ in 0..ASIDE { for a in 0..all.len() { for b in a + 1..all.len() {
            let (dx, dy) = (all[b].at.0 - all[a].at.0, all[b].at.1 - all[a].at.1);
            let far = dx.hypotenuse(dy).larger(1e-3);
            let k = (all[a].r + all[b].r - far) * 0.5;
            if k <= 0. { continue; }
            // Two in a row step a little out of it, one forward and one back.
            let lean = if dx.abs() < 1e-3 { 0.3 } else { 0. };
            for (n, way) in [(a, -1.), (b, 1.)] {
                let o = &mut all[n];
                o.at = ((o.at.0 + way * (dx / far + lean) * k).clamp(o.lo.0, o.hi.0), (o.at.1 + way * dy / far * k).clamp(o.lo.1, o.hi.1));
            }
        } } }
        for o in all {
            let q = foot + turn.go(V(o.at.0, o.at.1, 0.));
            (self.floor.things[o.thing].x, self.floor.things[o.thing].y) = (q.0, q.1);
        }
    }

    /// The seat that put this satchel down. A pack from an older solo run belongs to seat zero.
    pub fn satchel_owner(&self, i: usize) -> Option<usize> {
        self.floor.things.get(i).filter(|t| t.kind == ThingKind::Satchel && !t.gone).map(|t| t.state as usize)
    }

    /// The weapon secured to the outside of a grounded bag.
    pub fn satchel_arm(&self, i: usize) -> Option<crate::Weapon> {
        self.satchel_owner(i)?;
        crate::Weapon::from_index(self.floor.things[i].v.checked_sub(1)? as usize)
    }

    pub fn arm_on_floor(&self) -> Option<crate::Weapon> {
        self.arm_on_floor_for(self.seated())
    }

    pub(crate) fn arm_on_floor_for(&self, seat: usize) -> Option<crate::Weapon> {
        if self.seat(seat).wears_satchel() { return None; }
        let owns = |t: &&Thing| t.kind == ThingKind::Satchel && !t.gone && t.state as usize == seat;
        if let Some(satchel) = self.floor.things.iter().find(owns) { return crate::Weapon::from_index(satchel.v.checked_sub(1)? as usize); }
        self.asleep.0.iter().flat_map(|l| &l.floor.things).filter(owns)
            .find_map(|t| crate::Weapon::from_index(t.v.checked_sub(1)? as usize))
    }

    pub(crate) fn foreign_satchel_at(&self, x: f32, y: f32) -> bool {
        self.satchel_at(x, y).and_then(|i| self.satchel_owner(i)).is_some_and(|k| k != self.seated())
    }

    /// The open satchel the player could put back on. Its contents still stand in the world.
    pub fn open_pack(&self) -> Option<usize> {
        if self.phase != Phase::Play || self.player.wears_satchel() || !self.player.stands() || self.player.act == crate::state::Act::Dead { return None; }
        let (x, y) = (self.player.x, self.player.y);
        self.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone && t.state as usize == self.seated() && self.level_with(t.x, t.y))
            .map(|t| (t.id, (t.x - x).hypotenuse(t.y - y))).filter(|&(i, d)| d < REACH && self.satchel_stands(i).is_some() && {
                let t = &self.floor.things[i];
                clear(&self.floor, x, y, t.x, t.y, false)
            }).min_by(|a, b| a.1.against(&b.1)).map(|a| a.0)
    }

    /// The belt is numbered first, as when worn. The world may have changed since the hand went down.
    pub fn move_in_pack(&mut self, i: usize, from: usize, to: usize, held: Item) -> bool {
        if from == to || from >= BELT + WIDE * DEEP || to >= BELT + WIDE * DEEP || self.open_pack() != Some(i) { return false; }
        let all = self.satchel_holds(i);
        let body = |slot: usize| all.iter().find(|h| BELT + h.1 == slot).map(|h| h.0);
        let item = |slot| if slot < BELT { self.player.at(slot) } else { Item::from_index(self.floor.things[body(slot)?].n as usize) };
        if item(from) != Some(held) { return false; }
        if from < BELT && to < BELT { self.player.trade(from, to); return true; }
        if from >= BELT && to >= BELT {
            // Moving it inside the leather leaves the same body standing, even if it is burning.
            for (a, b) in [(from, to), (to, from)] {
                if let Some(k) = body(a) {
                    let Some((x, y)) = self.satchel_spot(i, b - BELT) else { return false };
                    (self.floor.things[k].x, self.floor.things[k].y) = (x, y);
                }
            }
        } else {
            let (belt, pack) = if from < BELT { (from, to) } else { (to, from) };
            let (back, k) = (item(pack), body(pack));
            if k.is_some() && back.is_none() { return false; }
            if k.is_none() && BELT + all.len() >= self.floor.things[i].n as usize { return false; }
            let out = self.player.take_from(belt);
            if let Some(k) = k { self.floor.things[k].gone = true; }
            if let Some(a) = out { self.into_satchel(i, a, pack - BELT); }
            if let Some(a) = back {
                let first = (0..BELT).find(|&j| self.player.at(j).is_none()).unwrap();
                self.player.put_in(a);
                self.player.trade(first, belt);
            }
        }
        self.satchel_settles(i);
        self.emit(Ev::Satchel, self.player.x, self.player.y, 2.);
        true
    }

    /// Off the back and open before the player, or on again if it stands within reach. Says why not.
    pub(crate) fn satchel_moves(&mut self) -> String {
        if self.phase != Phase::Play { return String::new(); }
        if self.player.wears_satchel() { return self.satchel_off(); }
        let (x, y) = (self.player.x, self.player.y);
        let near = self.floor.things.iter().filter(|t| self.satchel_owner(t.id) == Some(self.seated()) && self.level_with(t.x, t.y))
            .map(|t| (t.id, (t.x - x).hypotenuse(t.y - y))).filter(|&(i, d)| d < REACH && {
                let t = &self.floor.things[i];
                clear(&self.floor, x, y, t.x, t.y, false)
            }).min_by(|a, b| a.1.against(&b.1));
        match near { Some((i, _)) => self.satchel_on(i), None => "Your satchel is not here.".into() }
    }
    /// Where its middle would be if somebody at `from` set it down before them, looking that way: if there is room for all of it on
    /// level ground, and for its flap if that is asked for.
    fn satchel_fits(&self, (x, y): (f32, f32), a: f32, flap: bool) -> Option<(f32, f32)> {
        let (s, c) = a.sine_cosine();
        let (at, z) = ((x + c * OUT, y + s * OUT), self.floor.ground_at(x, y));
        // Two never stand in each other: nobody could say what is in which.
        if self.floor.things.iter().any(|t| t.kind == ThingKind::Satchel && !t.gone && (t.x - at.0).hypotenuse(t.y - at.1) < APART) { return None; }
        // Some furniture can be stood over, but still takes up the space the bag needs.
        if self.floor.things.iter().any(|t| !t.gone && crate::locker::is_locker(t) && (t.x - at.0).hypotenuse(t.y - at.1) < 1.15) { return None; }
        let far = if flap { FLAP } else { 0. };
        [(0., 0.), (-1., -1.), (-1., 1.), (1., -1.), (1., 1.), (far, -1.), (far, 1.)].iter().all(|(p, q)| {
            let (p, q) = (if *p == far { far } else { p * DEEP as f32 * EACH * 0.5 }, q * WIDE as f32 * EACH * 0.5);
            let to = (at.0 + c * p - s * q, at.1 + s * p + c * q);
            let k = self.floor.idx(to.0, to.1);
            self.floor.tiles[k].open() && self.floor.flags[k] & SOLID == 0 && clear(&self.floor, x, y, to.0, to.1, false) && (self.floor.ground_at(to.0, to.1) - z).abs() < GRAIN * 2. && !self.floor.things.iter().any(|t| crate::ground::open(t) && self.floor.idx(t.x, t.y) == k)
        }).then_some(at)
    }
    fn satchel_off(&mut self) -> String {
        let face = self.player.face;
        let fits = |a: f32, flap: bool| self.satchel_fits((self.player.x, self.player.y), a, flap).map(|at| (at, a));
        let ways = [0., 0.4, -0.4, 0.8, -0.8, 1.2, -1.2];
        let Some(((bx, by), a)) = ways.into_iter().take(3).find_map(|k| fits(face + k, true)).or_else(|| ways.into_iter().find_map(|k| fits(face + k, false))) else { return "There is no room here to set the satchel down.".into() };
        let p = &mut self.player;
        let had: Vec<(usize, Item)> = (0..p.places()).filter_map(|k| Some((k, p.at(k)?))).collect();
        let slots = p.slots;
        let arm = p.slung_arms()[1];
        self.player.carries(had.iter().filter(|h| h.0 < BELT).copied(), BELT);
        self.satchel_set((bx, by), a, self.seated(), slots, arm, had.into_iter().filter(|h| h.0 >= BELT).map(|(k, item)| (k - BELT, item)));
        self.emit(Ev::Satchel, bx, by, 0.);
        String::new()
    }
    /// It stands there with these in these of its places, its open side to whoever looked at it that way.
    fn satchel_set(&mut self, (x, y): (f32, f32), a: f32, owner: usize, slots: usize, arm: Option<crate::Weapon>, all: impl Iterator<Item = (usize, Item)>) {
        let turn = yaw(a + std::f32::consts::PI);
        let mid = turn.go(crate::lying::side(Figure::Satchel).mid);
        let i = self.stands_there(ThingKind::Satchel, slots as i32, x + mid.0, y + mid.1, turn, mid.2);
        self.floor.things[i].face = a + std::f32::consts::PI;
        self.floor.things[i].state = owner as u8;
        self.floor.things[i].v = arm.map_or(0, |w| w as u8 + 1);
        for (place, item) in all { self.into_satchel(i, item, place.smaller(WIDE * DEEP - 1)); }
        self.satchel_settles(i);
    }
    /// The player's satchel, if it stands on this floor and not on their back.
    pub(crate) fn satchel_left(&self) -> Option<usize> { if self.player.wears_satchel() { None } else { self.floor.things.iter().find(|t| self.satchel_owner(t.id) == Some(self.seated())).map(|t| t.id) } }
    /// Before the player goes on without it to a floor so deep: somebody carries it there, with all that stands in it. It is among what
    /// has fallen, and `LEFT` in the numbers says that it was not dropped.
    pub(crate) fn satchel_goes_ahead(&mut self, to: u32) {
        // Where a place stays as it was left, so does the satchel in it.
        if self.ways.stays { return; }
        let stand: Vec<(usize, usize)> = self.floor.things.iter()
            .filter_map(|t| Some((self.satchel_owner(t.id)?, t.id)))
            .filter(|&(k, _)| k < self.seats() && !self.left(k) && !self.seat(k).wears_satchel()).collect();
        for (whose, i) in stand {
            let holds = self.satchel_holds(i);
            let strap = (self.floor.things[i].v as i32) << STRAP_BITS;
            for (k, n) in std::iter::once((i, strap + LEFT + whose as i32 * WHOSE)).chain(holds.into_iter().map(|(k, place)| (k, (place as i32 + 1) * LEFT))) {
                let t = &mut self.floor.things[k];
                t.gone = true;
                self.fallen.push(Fallen { depth: to, x: t.x, y: t.y, what: What::Thing(t.kind, t.n + n) });
            }
        }
    }
    /// What a visitor set aside goes with them, even if it is in a place that sleeps.
    pub(crate) fn bags_go_with(&mut self, who: impl Fn(usize) -> bool + Copy) {
        bags_go(&mut self.floor, &mut self.lying, &mut self.lost, who);
        self.fallen.retain(keep_bag_falls(who));
        crate::ground::keep_bag_text(&mut self.sim.fell, who);
        for place in &mut self.asleep.0 {
            let has = place.floor.things.iter().any(|t| t.kind == ThingKind::Satchel && !t.gone && who(t.state as usize));
            let mut text = place.sim.fell.clone();
            crate::ground::keep_bag_text(&mut text, who);
            if has || text != place.sim.fell {
                let l = std::sync::Arc::make_mut(place);
                bags_go(&mut l.floor, &mut l.lying, &mut l.lost, who);
                l.sim.fell = text;
                l.text = Default::default();
            }
        }
    }
    /// It stands by the next stair down, where whoever goes on comes by; or by the way in, where there is no such stair.
    pub(crate) fn satchel_waits(&mut self, all: Vec<Fallen>) {
        // Each with whose it is and how many places it has. What stood in it comes after it.
        let mut each: Vec<(usize, usize, Vec<(usize, Item)>, Option<crate::Weapon>)> = vec![];
        for f in all { if let What::Thing(kind, n) = f.what {
            if kind == ThingKind::Satchel {
                let arm = ((n >> STRAP_BITS) as usize).checked_sub(1).and_then(crate::Weapon::from_index);
                each.push(((n % LEFT / WHOSE) as usize, (n % WHOSE) as usize, vec![], arm));
            }
            else if let (Some(item), Some(e)) = (Item::from_index((n % LEFT) as usize), each.last_mut()) { e.2.push(((n / LEFT - 1).max(0) as usize, item)); }
        } }
        for (whose, slots, holds, arm) in each { self.satchel_stays(whose, slots, arm, holds); }
    }
    fn satchel_stays(&mut self, whose: usize, slots: usize, arm: Option<crate::Weapon>, holds: Vec<(usize, Item)>) {
        // Whoever begins this floor again comes to it without one, as they did.
        if whose < self.seats() { self.by(whose, |w| if w.player.wears_satchel() { let had: Vec<(usize, Item)> = (0..BELT).filter_map(|k| Some((k, w.player.at(k)?))).collect(); w.player.carries(had.into_iter(), BELT); }); }
        let f = &self.floor;
        let (x, y) = f.things.iter().find(|t| t.kind == ThingKind::Stairs && !t.gone && t.n < crate::ways::UP).map_or(f.start, |t| (t.x, t.y));
        let mut near: Vec<(f32, (f32, f32))> = f.reachable(false).iter().enumerate().filter(|(i, r)| **r && f.tiles[*i] == Tile::Floor && f.door_at[*i] < 0 && !self.sim.walk[*i]).map(|(i, _)| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).map(|p| ((p.0 - x).hypotenuse(p.1 - y), p)).filter(|p| p.0 > 1.).collect();
        near.sort_by(|a, b| a.0.against(&b.0));
        let Some((at, a)) = near.iter().find_map(|(_, p)| (0..8).map(|k| k as f32 * std::f32::consts::FRAC_PI_4).find_map(|a| Some((self.satchel_fits(*p, a, false)?, a)))) else { return };
        self.satchel_set(at, a, whose, slots, arm, holds.into_iter());
    }
    /// Whoever has come to the way on, and has not got it on their back, is told once each time.
    pub(crate) fn satchel_warns(&mut self, was: Option<&Prompt>) {
        let on = |p: Option<&Prompt>| p.is_some_and(|p| p.text.ends_with(WITHOUT));
        if !on(self.prompt.as_ref()) || on(was) { return; }
        self.emit(Ev::Satchel, self.player.x, self.player.y, 3.);
        self.say(if self.ways.stays { "Your satchel is not on your back. Go without it, and it stays where you left it." } else if self.depth < FLOORS { "Your satchel is not on your back. Go without it, and it will stand by the next stair down." } else { "Your satchel is not on your back." });
    }
    /// Taken up, with whatever stands in it.
    pub(crate) fn satchel_on(&mut self, i: usize) -> String {
        if self.satchel_owner(i) != Some(self.seated()) { return "That is somebody else's satchel.".into(); }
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
    /// What has come to rest in an open satchel stands in it like the rest, if there is a place left.
    pub(crate) fn satchel_catches(&mut self, k: usize) {
        let t = &self.floor.things[k];
        if t.kind != ThingKind::Drop { return; }
        let Some((i, near)) = self.satchel_at(t.x, t.y).and_then(|i| Some((i, self.satchel_place(i, t.x, t.y)?))) else { return };
        let (Some((x, y)), Some((_, turn)), Some(f)) = (self.satchel_empty(i, near, k).and_then(|p| self.satchel_spot(i, p)), self.satchel_stands(i), crate::lying::figure(t, &self.lore.tint)) else { return };
        let s = on_end(f);
        (self.floor.things[k].x, self.floor.things[k].y) = (x, y);
        self.lying.retain(|l| l.thing != k);
        self.lying.push(Lies { thing: k, turn: turn.then(s.turn), h: s.h + BOTTOM, perched: false });
        self.satchel_settles(i);
    }
    /// A blow or a boot has come into it at a point, going that way: what stands nearest to there flies out over the far side, or
    /// comes down in it again. The satchel stays where it is. Says whether anything went.
    pub(crate) fn satchel_jolted(&mut self, i: usize, at: (f32, f32), face: f32, speed: f32) -> bool {
        let off = |k: usize| { let t = &self.floor.things[k]; (t.x - at.0, t.y - at.1) };
        // Of two as near, the one in the earlier place goes first.
        // One that is in the air over it has gone already.
        let mut near: Vec<(usize, f32)> = self.satchel_holds(i).into_iter().filter(|(k, _)| self.lying.iter().any(|l| l.thing == *k)).map(|(k, _)| { let (dx, dy) = off(k); (k, dx.hypotenuse(dy)) }).collect();
        near.sort_by(|a, b| a.1.against(&b.1));
        near.truncate(((speed * EMPTIES).round() as usize).larger(1));
        let (s, c) = face.sine_cosine();
        let ways: Vec<(usize, f32)> = near.into_iter().map(|(k, _)| { let (dx, dy) = off(k); (k, face + (dy * c - dx * s) * FANS) }).collect();
        let mut any = false;
        for (k, way) in ways {
            if !self.goods_knocked(k, way, speed, speed * FLINGS_UP) { continue; }
            // It flew out of a bag, and nobody threw it at anybody.
            if let Some(s) = self.lost.iter_mut().find(|l| l.goods() == Some(k)).and_then(|l| l.shard.as_mut()) { s.spares(); }
            if !any { self.goods_ring(k, speed); }
            any = true;
        }
        any
    }
    /// Whoever is struck from there while their own satchel stands open within reach is knocked against it: what stands nearest to
    /// them flies on the way that the blow went.
    pub(crate) fn satchel_shaken(&mut self, weight: f32, fx: f32, fy: f32) {
        let Some(i) = self.open_pack() else { return };
        let (x, y) = (self.player.x, self.player.y);
        // What comes from right underfoot has no way of its own.
        let way = if (x - fx).hypotenuse(y - fy) > GRAIN { (y - fy).arctangent2(x - fx) } else { self.player.face };
        self.satchel_jolted(i, (x, y), way, flung(weight));
    }
    /// The empty place of an open satchel that is nearest to one of them. `but` does not count: it is about to be put there.
    fn satchel_empty(&self, i: usize, near: usize, but: usize) -> Option<usize> {
        let taken: Vec<usize> = self.satchel_holds(i).iter().filter(|h| h.0 != but).map(|h| h.1).collect();
        let most = (self.floor.things[i].n.max(0) as usize).saturating_sub(BELT).smaller(WIDE * DEEP);
        if taken.len() >= most { return None; }
        let far = |p: usize| (p / WIDE).abs_diff(near / WIDE) + (p % WIDE).abs_diff(near % WIDE);
        (0..WIDE * DEEP).filter(|p| !taken.contains(p)).min_by_key(|p| (far(*p), *p))
    }
    /// Whether what leaves the hand now goes into an open satchel.
    pub fn goes_in(&self) -> bool { self.satchel_looked_at().is_some() }
    /// Where what is in the hand would come to stand, if an open satchel is looked at. It may be full: then nowhere.
    pub(crate) fn satchel_shown(&self) -> Option<Option<(f32, f32)>> {
        let (i, near) = self.satchel_looked_at()?;
        Some(self.satchel_empty(i, near, usize::MAX).and_then(|p| self.satchel_spot(i, p)))
    }
    /// What is in that place of the hand goes into the open satchel that is looked at, if one is. `None` if none is.
    pub(crate) fn puts_in(&mut self, place: usize) -> Option<String> {
        let (i, near) = self.satchel_looked_at()?;
        self.player.at(place)?;
        let Some(to) = self.satchel_empty(i, near, usize::MAX) else { return Some("The satchel is full.".into()) };
        let item = self.player.take_from(place)?;
        self.into_satchel(i, item, to);
        self.satchel_settles(i);
        self.emit(Ev::Satchel, self.player.x, self.player.y, 2.);
        Some(String::new())
    }
    /// Which place of the belt goes into the satchel for a thing that is taken out of it, when there is no other room: the last that
    /// holds something else.
    pub(crate) fn satchel_wants(&self, t: &Thing) -> Option<(usize, Item)> {
        if self.player.wears_satchel() || self.player.items.len() < self.player.slots { return None; }
        self.satchel_at(t.x, t.y)?;
        let item = |k| Some((k, self.player.at(k)?));
        (0..BELT).rev().filter_map(item).find(|o| o.1 as i32 != t.n).or_else(|| item(BELT - 1))
    }
    /// The one is taken and the other stands where it stood.
    pub(crate) fn satchel_trades(&mut self, k: usize) -> bool {
        let t = &self.floor.things[k];
        let (x, y) = (t.x, t.y);
        let Some((from, _)) = self.satchel_wants(t) else { return false };
        let Some((i, place)) = self.satchel_at(x, y).and_then(|i| Some((i, self.satchel_place(i, x, y)?))) else { return false };
        let Some(back) = self.player.take_from(from) else { return false };
        self.floor.things[k].gone = true;
        self.into_satchel(i, back, place);
        self.satchel_settles(i);
        true
    }
    /// Whether what Use would do now is about an open satchel or something in it. That is said where it hides nothing there.
    pub fn satchel_asks(&self) -> bool { self.prompt.as_ref().is_some_and(|q| self.satchel_at(q.x, q.y).is_some()) }
    /// Whether the leather holds it: an open satchel, or something that stands in one.
    pub(crate) fn in_satchel(&self, i: usize) -> bool { let t = &self.floor.things[i]; t.kind == ThingKind::Satchel || self.satchel_at(t.x, t.y).is_some() }
    /// The open satchel under the eyes and within an arm's reach, and which of its places they are on: that of what they meet in
    /// it, which may be tall, or else of its bottom, or of its mouth.
    pub fn satchel_looked_at(&self) -> Option<(usize, usize)> {
        if let Some(t) = self.satchel_points().map(|k| &self.floor.things[k]) && let Some(i) = self.satchel_at(t.x, t.y) { return Some((i, self.satchel_place(i, t.x, t.y)?)); }
        let far = self.looked_at()?;
        let (s, c) = self.player.face.sine_cosine();
        [0., MOUTH * 0.5, MOUTH].into_iter().map(|h| far * (1. - h / EYE_H)).filter(|d| *d < REACH).find_map(|d| {
            let (x, y) = (self.player.x + c * d, self.player.y + s * d);
            let i = self.satchel_at(x, y).filter(|_| self.level_with(x, y))?;
            Some((i, self.satchel_place(i, x, y)?))
        })
    }
    /// What in an open satchel the eyes are on: the first that they meet a grain of, or else the one that they go by the nearest.
    pub(crate) fn satchel_points(&self) -> Option<usize> {
        let p = &self.player;
        let ((s, c), (up, on)) = (p.face.sine_cosine(), self.sim.pitch.sine_cosine());
        let sight = V(c * on, s * on, up);
        let near = self.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone && (t.x - p.x).hypotenuse(t.y - p.y) < REACH + 0.5 && self.level_with(t.x, t.y));
        let mut parts = vec![];
        let (mut met, mut by): (Option<(f32, usize)>, Option<(f32, usize)>) = (None, None);
        for (k, _) in near.flat_map(|t| self.satchel_holds(t.id)) {
            let Some((f, at, turn)) = self.goods_lie(k) else { continue };
            let to = |q: V| { let v = V(q.0 - p.x, q.1 - p.y, q.2 - EYE_H); let along = v.dot(sight); (along, (v - sight * along).len()) };
            if to(at).1 > 0.6 { continue; }
            crate::lying::posed(f, at, turn, &mut parts);
            for (along, off) in plan(f).slots.iter().map(|s| to(parts[s.part as usize].put(s.at))).filter(|o| o.0 > 0.) {
                if off < ON && met.is_none_or(|m| along < m.0) { met = Some((along, k)); }
                if off < NEXT_TO && by.is_none_or(|b| off < b.0) { by = Some((off, k)); }
            }
        }
        met.or(by).map(|o| o.1)
    }
    /// What stands in any open satchel of this floor: the player's still, wherever they are.
    pub(crate) fn satchels_hold(&self) -> Vec<Item> {
        self.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone).flat_map(|t| self.satchel_holds(t.id)).filter_map(|(k, _)| Item::from_index(self.floor.things[k].n as usize)).collect()
    }
}
