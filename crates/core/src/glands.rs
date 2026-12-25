//! What a body carries of the stuff that runs in it. Cut off where it joins it comes away full, and is a body by itself: it
//! lies there, goes into the hand like whatever else is taken up (`takes`), and is laid down as gently as anything. Nobody can
//! swing it, so a blow with it in hand throws it. What cuts through it, or stops it when it is fast, lets out what it holds,
//! and from there on it is that stuff on the floor like any other of it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Blow, Body, Cut};
use crate::lost::Lost;
use crate::nav::clear;
use crate::state::*;
use crate::tuning::{DT, EYE_H, glands::*};
use gem_matter::{Figure, Meet, Part, R, Stuff, V, bank::meet, plan};

/// What is in it, if there is nothing to it but what runs, and enough of that to be held.
pub(crate) fn full_of(b: &Body) -> Option<Stuff> {
    let mut held = b.skin.iter().filter(|s| s.held);
    let of = held.next()?.stuff;
    (b.left as usize >= LEAST && of.row().flow.is_some() && held.all(|s| s.stuff == of)).then_some(of)
}

/// Whether a blow goes through what is at these spots, and not past it.
fn goes_through(cut: Cut, spots: impl Iterator<Item = V>) -> bool {
    match cut {
        Cut::None => false,
        Cut::Blade { eye, normal } => { let (lo, hi) = spots.map(|p| (p - eye).dot(normal)).fold((f32::MAX, f32::MIN), |a, d| (a.0.smaller(d), a.1.larger(d))); lo < 0. && hi > 0. }
        Cut::Ball { eye, dir } => spots.map(|p| p - eye).any(|d| { let k = d.dot(dir); d.dot(d) - k * k < BALL * BALL }),
    }
}

impl World {
    /// A blow has been at a body, and `off` is what leaves it. A gland that goes as a whole goes by itself; out of one that
    /// was cut through runs what was in the part that is off.
    pub(crate) fn gland_goes(&mut self, f: Figure, b: &mut Body, owner: u32, off: &mut Vec<(usize, bool)>, spots: &[V], blow: &Blow) {
        let of = gem_matter::gland(f);
        // What is swallowed, or falls over dead, has been opened by nobody.
        if of.is_empty() || matches!(blow.cut, Cut::None) { return; }
        let mine = |i: usize| of.binary_search(&(i as u16)).is_ok();
        let (hit, all) = off.iter().filter(|o| mine(o.0)).fold((0, 0), |n, o| (n.0 + o.1 as usize, n.1 + 1));
        if all == 0 { return; }
        let stuff = b.skin[of[0] as usize].stuff;
        let (sum, n) = off.iter().filter(|o| mine(o.0)).fold((V::default(), 0.), |a, o| (a.0 + spots[o.0], a.1 + 1.));
        let mid = sum * (1. / n);
        let to = self.within(mid.0, mid.1);
        let at = self.home(mid.0, mid.1, mid.2, to);
        // All of it is off, and on one side of whatever struck.
        let clean = (hit == 0 || hit == all) && of.iter().all(|i| !b.skin[*i as usize].held) && !goes_through(blow.cut, off.iter().filter(|o| mine(o.0)).map(|o| spots[o.0]));
        if !clean || all < LEAST { return self.gland_runs(stuff, all as f32 * EACH, (at.0, at.1)); }
        let mut body = Body::of(f, false, 0);
        off.retain(|(i, _)| { if mine(*i) { body.put(plan(f), *i, b.skin[*i]); body.inherits(b, *i); } !mine(*i) });
        let shift = V(at.0 - mid.0, at.1 - mid.1, 0.);
        let parts = self.sim.pose.iter().map(|p| Part { at: p.at + shift, turn: p.turn }).collect();
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        // It drops: nothing threw it.
        let v = V(blow.push.0 * SHAKEN, blow.push.1 * SHAKEN, 0.);
        self.lost.push(Lost { id, figure: f, body, parts, at: mid + shift, v, spin: V::default(), rests: false, t: 0., owner, suit: None, shard: None, wear: None, limp: None });
    }
    fn gland_runs(&mut self, stuff: Stuff, much: f32, (x, y): (f32, f32)) {
        self.events.push(Event { kind: Ev::Pour, x, y, h: 0.2, n: stuff as usize as f32, cells: much as u64, mob: None });
        self.pour(stuff, x, y, much);
    }
    /// It is out of whatever it was in, there, and hard enough to be all over whoever is near.
    pub(crate) fn gland_bursts(&mut self, l: &Lost, hard: bool) {
        let Some(stuff) = full_of(&l.body) else { return };
        if l.figure == Figure::Snowball { return self.ball_bursts(l, hard); }
        let (x, y) = self.within(l.at.0, l.at.1);
        self.gland_runs(stuff, l.body.left as f32 * EACH, (x, y));
        if !hard { return; }
        if crate::poison::sickens(stuff) { self.sim.bursts.push((x, y)); }
        if meet(stuff, Stuff::Iron) == Some((Meet::Eat, true)) { self.sac_bursts(x, y); }
        self.noise(x, y, crate::tuning::noise::HIT, true);
    }
    /// Whether something stops it in the next step that it does not stand: a wall, the ground, or somebody.
    pub(crate) fn gland_met(&self, l: &Lost) -> bool {
        if l.v.len() < BREAKS || full_of(&l.body).is_none() { return false; }
        let to = l.at + l.v * DT;
        let ground = self.floor.ground_at(to.0, to.1);
        // A ball goes over the rim of a tub, into it or against its side.
        if l.figure == Figure::Snowball && self.over_tub(to.0, to.1) { return to.2 < crate::tuning::drift::RIM; }
        self.shut(to.0, to.1, to.2) || to.2 <= SIZE + (ground - self.floor.ground_at(l.at.0, l.at.1)).larger(0.)
            || self.mobs.iter().any(|m| m.fightable() && (m.x - to.0).hypotenuse(m.y - to.1) < m.girth() + REACHES && (m.h..m.h + TALL).contains(&to.2))
    }
    /// The blow of somebody with one of these in hand. Says whether there was one.
    pub(crate) fn gland_hurled(&mut self) -> bool {
        if self.player.found().is_none_or(|p| p.holds.is_none()) { return false; }
        let Some((p, _)) = self.unhands() else { return false };
        let (x, y, (s, c)) = (self.player.x, self.player.y, self.player.face.sine_cosine());
        let out = [ARM, ARM / 2., 0.].into_iter().find(|r| clear(&self.floor, x, y, x + c * r, y + s * r, false)).unwrap_or(0.);
        let (up, on) = (self.sim.pitch + LIFT).sine_cosine();
        let parts = crate::takes::in_grip(p.figure, p.grip, V::default(), R(V(c, s, 0.), V(0., 0., 1.), V(-s, c, 0.)), 1.);
        self.throws_piece(p.figure, p.body, parts, V(x + c * out, y + s * out, EYE_H - 0.15), (0., 0.), None);
        if let Some(l) = self.lost.last_mut() { (l.v, l.spin) = (V(c * on, s * on, up) * HURLS, V(s, -c, 0.) * TURNS); }
        self.player.ready_at = self.time + AGAIN;
        self.emit(Ev::Thrown, x, y, 0.);
        true
    }
    /// For the lab and for tests: one lies there, as it would come out of somebody.
    pub fn lab_gland(&mut self, f: Figure, x: f32, y: f32) -> u32 {
        let mut body = Body::of(f, false, 0);
        for i in gem_matter::gland(f) { let i = *i as usize; let s = body.skin[i]; body.put(plan(f), i, s); }
        let Some(p) = crate::takes::Piece::of(f, body) else { return 0 };
        let parts = crate::takes::in_grip(f, p.grip, V::default(), R::ID, 1.);
        self.throws_piece(f, p.body, parts, V(x, y, 0.3), (0., 0.), None);
        self.lost.last_mut().map_or(0, |l| { (l.v, l.spin) = (V::default(), V::default()); l.id })
    }
}
