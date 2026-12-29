//! What has been struck out of a creature's hand. It stays the thing it was, whole, on the floor: its owner may come back
//! for it. Nobody does for long, and then it falls to grains like anything else.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::crown::{LIES, TOPPLES};
use crate::tuning::ether::*;
use gem_matter::{Figure, GRAIN, Part, V, plan};

pub(crate) mod hurled;

#[derive(Clone)]
pub struct Lost {
    pub id: u32, /// The creature's whole blueprint; `body` holds only the places that came off with it.
    pub figure: Figure, pub body: Body,
    /// Where the blueprint's parts are, in the world, but for the height of the ground.
    pub parts: Vec<Part>,
    /// Its middle, and how it is moving.
    pub at: V, pub v: V, pub(crate) spin: V, pub rests: bool, pub t: f32,
    /// Whose it was.
    pub owner: u32, /// Plates with nobody in them: which way he fell. See `gear`.
    pub suit: Option<f32>, /// A piece of a thing that was broken, and how it moves. See `shards`.
    pub shard: Option<Box<crate::shards::Shard>>,
    /// What use had done to it, if it has been in the player's hand or is off something that was. See `takes`.
    pub wear: Option<Box<crate::takes::Wear>>,
    /// Somebody who went down, and how what is left of them hangs together. See `tumble`.
    pub limp: Option<Box<crate::tumble::Limp>>,
}
crate::pack::pack!(Lost { id, figure, parts, at, v, spin, rests, t, owner, suit, shard, wear, limp } body { body: Some(*figure) });
/// How far its lowest grain is above the floor.
fn lowest(l: &Lost) -> f32 { let p = plan(l.figure); l.body.skin.iter().zip(&p.slots).filter(|(s, _)| s.held).map(|(_, s)| l.parts[s.part as usize].put(s.at).2).fold(f32::MAX, Alike::smaller) }
/// Whether it is mostly what somebody had in hand, and not somebody.
fn arms(l: &Lost) -> bool { if crate::takes::only_arms(l.figure) { return true; } let held = l.body.skin.iter().zip(&plan(l.figure).slots).filter(|(s, at)| s.held && at.zone == gem_matter::Zone::Held).count(); held * 2 > l.body.left as usize }
/// The box about all of it that is less than so high over the ground: from and to, along both ways.
fn stands_on(l: &Lost, high: f32) -> [f32; 4] {
    let p = plan(l.figure);
    let mut on = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
    for (_, s) in l.body.skin.iter().zip(&p.slots).filter(|(s, _)| s.held) { let at = l.parts[s.part as usize].put(s.at); if at.2 < high { on = [on[0].smaller(at.0), on[1].larger(at.0), on[2].smaller(at.1), on[3].larger(at.1)]; } }
    on
}
/// Which way something heavy goes over, if what it stands on is not under its middle.
fn topples(l: &Lost) -> Option<V> {
    let on = stands_on(l, GRAIN * 3.);
    // Higher than any of them lies, its middle has to be well in from the edge of that: on a hand it does not stand.
    let edge = GRAIN + (l.at.2 - LIES).larger(0.) * 2.;
    let off = |at: f32, lo: f32, hi: f32| if hi - lo > edge * 2. { at - at.clamp(lo + edge, hi - edge) } else { at - (lo + hi) / 2. + GRAIN };
    let (x, y) = (off(l.at.0, on[0], on[1]), off(l.at.1, on[2], on[3]));
    let d = x.hypotenuse(y);
    (d > 1e-3).then(|| V(-y / d, x / d, 0.) * 2.6)
}

impl World {
    pub(crate) fn lost_step(&mut self) {
        self.lay_trail();
        let mut lost = std::mem::take(&mut self.lost);
        self.shards_step(&mut lost);
        let mut burst = vec![];
        for i in 0..lost.len() {
            if lost[i].shard.is_some() { continue; }
            let l = &mut lost[i];
            self.arrow_follows(l);
            // What has lain there since before anybody came waits to be seen first.
            if l.t < 0. && !self.floor.rooms.get(self.floor.room_of(l.at.0, l.at.1).max(0) as usize).is_some_and(|r| r.visited) { continue; }
            l.t += DT;
            if l.rests { if l.limp.is_none() { self.adrift_slips(l); } continue; }
            if l.limp.is_some() { self.limp_step(&mut lost, i); continue; }
            if l.suit.is_some() { self.suit_falls(l); continue; }
            l.v.2 -= 14. * DT;
            self.adrift_pulls(l.at.0, l.at.1, &mut l.v.0, &mut l.v.1, &mut l.v.2);
            if self.gland_met(l) { burst.push(l.id); continue; }
            let hurled = self.hurled_from(l);
            let turn = crate::ether::turned(l.spin);
            let was = l.at;
            let (x, y) = (l.at.0 + l.v.0 * DT, l.at.1 + l.v.1 * DT);
            let ball = l.figure == Figure::Snowball;
            let open = |x: f32, y: f32| { let i = self.floor.idx(x, y); self.floor.tiles[i].open() && self.floor.flags[i] & (SOLID | OPAQUE) == 0 || ball && self.over_tub(x, y) };
            if open(x, l.at.1) { l.at.0 = x; } else { l.v.0 *= -0.3; }
            if open(l.at.0, y) { l.at.1 = y; } else { l.v.1 *= -0.3; }
            l.at.2 += l.v.2 * DT;
            let go = |l: &mut Lost, from: V, turn: gem_matter::R| { let at = l.at; for p in &mut l.parts { *p = Part { at: at + turn.go(p.at - from), turn: turn.then(p.turn) }; } };
            go(l, was, turn);
            if let Some(before) = hurled { self.hurled_meets(l, &before); }
            let low = lowest(l);
            if low > GRAIN * 0.5 { continue; }
            // Down: it bounces once or twice, each time flatter, and lies.
            let was = l.at;
            l.at.2 += GRAIN * 0.5 - low;
            go(l, was, gem_matter::R::ID);
            if l.v.2 < -1.6 {
                self.events.push(Event { kind: Ev::Clang, x: l.at.0, y: l.at.1, h: 0.05, n: 0.3, ..Default::default() });
                l.v = V(l.v.0 * 0.5, l.v.1 * 0.5, -l.v.2 * 0.28);
                l.spin = l.spin * 0.5;
            } else if gem_matter::bulky(l.figure) && l.t < TOPPLES && let Some(spin) = topples(l) { (l.v, l.spin) = (V(0., 0., 0.), spin); }
            // What was made for a hand is long, and does not stay up on its end.
            else if l.t < crate::tuning::hurled::SETTLES && (l.wear.as_ref().is_some_and(|w| w.arm.is_some()) || arms(l)) && let Some(spin) = hurled::tips(l) { (l.v, l.spin) = (V(0., 0., 0.), spin); }
            else { l.rests = true; hurled::spent(l); }
        }
        for l in lost.extract_if(.., |l| burst.contains(&l.id)) { self.gland_bursts(&l, true); if l.figure != Figure::Snowball { self.crumble(&l); } }
        // Nobody came for it.
        let mut k = 0;
        while k < lost.len() {
            if lost[k].shard.is_some() { k += 1; continue; }
            if lost[k].limp.is_some() {
                // A body goes back to grains out of its plates, and they lie on as it lay in them.
                let l = &lost[k];
                // Nobody looks for it more than eight times a second.
                let over = l.rests && (l.t * 8.).fract() < DT * 8. && (l.t > crate::tuning::tumble::BODY_LIES || l.t > crate::tuning::tumble::SEEN && self.gathers(l.at.0, l.at.1) || l.suit.is_some() && self.husk_wants(l));
                if over { if self.sheds_body(&mut lost[k]) { k += 1; } else { lost.swap_remove(k); } } else { k += 1; }
                continue;
            }
            let mine = self.mobs.iter().any(|m| m.id == lost[k].owner && m.mode != Mode::Dead && !m.gone);
            // A dead one's is the player's as its grains are, for a look; or it lies there for whoever wants a weapon.
            let l = &lost[k];
            // An intact arm laid down by a player stays where it fell.
            let keep = if l.t < crate::tuning::gear::SUIT_LASTS { self.waits(l) } else { l.placed_arm().is_some() } || crate::uniques::lasts(l);
            if keep { k += 1; continue; }
            // A shield, or the end of the player's own blade: there is nothing in it for the purse, and it is left for whoever has a use for it.
            if l.t < crate::tuning::gear::SUIT_LASTS && l.owner == u32::MAX && (l.figure == Figure::Shield || l.suit.is_none()) && crate::ether::worth(l.figure) == 0. { k += 1; continue; }
            if l.t < if l.suit.is_some() { if l.rests && self.husk_wants(l) { 0. } else { crate::tuning::gear::SUIT_LASTS } } else if mine { LOST_LASTS } else if l.t > 1.5 && self.gathers(l.at.0, l.at.1) { 0. } else { crate::tuning::minds::LOOT_LASTS } { k += 1; continue; }
            // A pick is wanted by whoever stands before a wall, and that may be much later.
            if self.is_pick(&lost[k]) { lost[k].t = 0.; k += 1; continue; }
            let l = lost.swap_remove(k);
            self.gland_bursts(&l, false);
            // It has given back what it was pressed from.
            if l.figure != Figure::Snowball { self.crumble(&l); }
        }
        lost.append(&mut self.lost);
        self.lost = lost;
        self.shards_trim();
    }
    /// One that puts itself together out of what lies about has got to a suit, and the player has not got a hand on it.
    fn husk_wants(&self, l: &Lost) -> bool {
        !self.gathers(l.at.0, l.at.1) && self.mobs.iter().any(|m| m.kind == MobKind::Husk && m.armour() < 1. && !m.gone && !matches!(m.mode, Mode::Dead | Mode::Rise) && (m.x - l.at.0).hypotenuse(m.y - l.at.1) < CREEP_SEES)
    }
    /// What was in the plates is grains again, or all of it if there are not plates enough. True if they still lie there.
    pub(crate) fn sheds_body(&mut self, l: &mut Lost) -> bool {
        l.limp = None;
        if l.suit.is_none() { self.crumble(l); return false; }
        let p = plan(l.figure);
        let mut flesh = Lost { body: Body::of(l.figure, false, 0), ..l.clone() };
        for i in 0..p.slots.len() { if l.body.skin[i].held && !p.slots[i].worn { let s = l.body.drop(&p.slots[i], i); flesh.body.put(p, i, s); flesh.body.inherits(&l.body, i); } }
        self.crumble(&flesh);
        true
    }
    /// It is grains again, where it lies.
    fn crumble(&mut self, l: &Lost) {
        let p = plan(l.figure);
        let to = self.within(l.at.0, l.at.1);
        for (i, (s, slot)) in l.body.skin.iter().zip(&p.slots).enumerate().filter(|(_, (s, _))| s.held) {
            let s = crate::ether::Skin { rgb: l.body.seen(slot, i), ..*s };
            let at = l.parts[slot.part as usize].put(slot.at);
            let (x, y) = self.home(at.0, at.1, at.2, to);
            self.free(s.loose(x, y, at.2.larger(GRAIN * 0.5), (0., 0., 0.), l.figure == Figure::Warden));
        }
    }
    /// The nearest weapon it could walk to and pick up: its own, or one whose owner is dead. A stump is not one.
    pub(crate) fn mislaid(&self, m: &Mob) -> Option<(usize, f32)> {
        let all = plan(m.figure()).slots.iter().filter(|s| s.zone == gem_matter::Zone::Held).count() as f32;
        self.lost.iter().enumerate().filter(|(_, l)| l.rests && l.suit.is_none() && l.shard.is_none() && l.limp.is_none() && arms(l) && l.body.left as f32 > all * crate::tuning::minds::STUMP && (l.owner == m.id || !self.lives(l.owner))).map(|(i, l)| (i, (l.at.0 - m.x).hypotenuse(l.at.1 - m.y))).filter(|(_, d)| *d < FETCHES).min_by(|a, b| a.1.against(&b.1))
    }
    /// It takes back what it lost, grain for grain. What has grown again meanwhile it has no room for, and that falls.
    pub(crate) fn rearm(&mut self, m: &mut Mob, i: usize) {
        let mut l = self.lost.swap_remove(i);
        // Made for another hand than this one, it goes in as well as it will.
        if l.figure != m.figure() || m.body.share(gem_matter::Zone::Held) > 0. { return self.grasp(m, l.body.all_seen(plan(l.figure))); }
        let n = m.body.regain(plan(l.figure), &mut l.body);
        self.crumble(&l);
        self.events.push(Event { kind: Ev::Rearm, x: m.x, y: m.y, h: m.h + 0.8, n: 1., cells: n as u64, mob: Some(m.kind) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All of it has grown again by the time it finds what it lost.
    #[test]
    fn what_it_has_no_room_for_falls() {
        let mut w = World::lab(5);
        let mut m = w.mobs.remove(0);
        let (figure, at) = (m.figure(), V(m.x, m.y, 0.5));
        m.body = Body::of(figure, true, 0);
        let parts = plan(figure).slots.iter().map(|s| s.part as usize + 1).max().unwrap_or(0);
        w.lost.push(Lost { id: 99, figure, body: m.body.clone(), parts: vec![Part { at, turn: gem_matter::R::ID }; parts], at, v: V(0., 0., 0.), spin: V(0., 0., 0.), rests: true, t: 0., owner: m.id, suit: None, shard: None, wear: None, limp: None });
        let worth = |b: &Body| b.skin.iter().filter(|s| s.held).map(|s| s.worth).sum::<f32>();
        let had = 2. * worth(&m.body);
        w.rearm(&mut m, 0);
        let has = worth(&m.body) + w.loose().1;
        assert!(had > 0. && (had - has).abs() < 0.01 * had, "{had} before, {has} now");
    }
}
