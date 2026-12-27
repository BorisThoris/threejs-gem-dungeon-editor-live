//! A dart is a body from the wall it leaves to the floor it ends on. It flies along its row, stops in the first thing that is in
//! its way when it gets there, takes along the fire it went through, and then lies where it fell, and can be picked up for what it is made of.
//! What lets it go is in `machines`.

use gem_matter::same::Alike;
use crate::blame::Spark;
use crate::building::SIDES;
use crate::ether::{Body, Cut};
use crate::lost::Lost;
use crate::casts::{BILE, POWDER};
use crate::map::*;
use crate::shards::Shard;
use crate::state::*;
use crate::tuning::{DT, noise, traps::*};
use gem_matter::{Act, Figure, Part, Stuff, V, plan, pose, yaw};

/// One in the air: the place it came out of, which of the `SIDES` it flies towards, how far it is, whether somebody other than the player
/// let it go, and what lit it.
#[derive(Clone, Copy, Debug)]
pub struct Dart { from: (f32, f32), side: u8, far: f32, theirs: bool, lit: Option<Spark> }
crate::pack::pack!(Dart { from, side, far, theirs, lit });
impl Dart {
    // The low two bits are the direction. The next two keep the load in flight across a save.
    fn load(&self) -> u8 { match self.side >> 2 { 1 => POWDER, 2 => BILE, _ => 0 } }
    pub fn figure(&self) -> Figure { match self.load() { POWDER => Figure::Bomb, BILE => Figure::Sac, _ => Figure::DartBolt } }
    fn way(&self) -> (f32, f32) { let s = SIDES[(self.side & 3) as usize]; (s.0 as f32, s.1 as f32) }
    fn face(&self) -> f32 { (self.side & 3) as f32 * std::f32::consts::FRAC_PI_2 }
    fn at(&self, far: f32) -> (f32, f32) { let w = self.way(); (self.from.0 + w.0 * far, self.from.1 + w.1 * far) }
    /// Where a point is from its way: how far along it, and how far to the side.
    fn near(&self, x: f32, y: f32) -> (f32, f32) { let (w, dx, dy) = (self.way(), x - self.from.0, y - self.from.1); (dx * w.0 + dy * w.1, dx * w.1 - dy * w.0) }
    /// Where it is, `ahead` of the last step, 0 to 1, and the way it points.
    pub fn stands(&self, ahead: f32) -> (f32, f32, f32) { let at = self.at(self.far + DART_FLIES * DT * ahead); (at.0, at.1, self.face()) }
    pub fn burns(&self) -> bool { self.lit.is_some() }
    /// For whoever reads it back: whether it can be where it says.
    pub(crate) fn sane(&self, w: f32, h: f32) -> bool {
        let on = |p: (f32, f32)| (0. ..w).contains(&p.0) && (0. ..h).contains(&p.1);
        self.side < 12 && self.far >= 0. && on(self.from) && on(self.at(self.far))
    }
    pub(crate) fn sums(&self) -> [f32; 5] { [self.from.0, self.from.1, self.side as f32, self.far, self.theirs as u8 as f32 + 2. * self.lit.map_or(0., |s| s as u8 as f32 + 1.)] }
}

/// What it comes to.
enum Ends { Me, Mob(usize), Piece(usize, Option<(usize, V)>), Thing((f32, f32)), Roof(crate::pieces::RoofHit, V), Wall }

impl World {
    /// Those in the air now.
    pub fn darts(&self) -> &[Dart] { &self.sim.darts }
    /// A bow has let one go, out of the tile before it.
    pub(crate) fn dart_goes(&mut self, from: (f32, f32), face: f32, theirs: bool) {
        self.bow_shoots(from, face, theirs, 0);
    }
    pub(crate) fn bow_shoots(&mut self, from: (f32, f32), face: f32, theirs: bool, load: u8) {
        self.noise(from.0, from.1, noise::DART, false);
        self.events.push(Event { kind: Ev::Dart, x: from.0, y: from.1, n: face, h: DART_H, cells: 0, mob: None });
        let side = (face / std::f32::consts::FRAC_PI_2).round() as i32 & 3;
        self.sim.darts.push(Dart { from, side: side as u8 | match load { POWDER => 4, BILE => 8, _ => 0 }, far: 0., theirs, lit: None });
    }
    pub(crate) fn darts_step(&mut self) {
        if self.sim.darts.is_empty() { return; }
        let mut all = std::mem::take(&mut self.sim.darts);
        all.retain_mut(|q| self.dart_flies(q));
        all.append(&mut self.sim.darts);
        self.sim.darts = all;
    }
    /// One step of its way. Says whether it is still in the air.
    fn dart_flies(&mut self, q: &mut Dart) -> bool {
        let (was, way) = (q.far, q.way());
        let mut to = was + DART_FLIES * DT;
        let mut ends = None;
        // The tile it comes into, and before anything else the one it starts in.
        for far in [was, to] {
            let (x, y) = q.at(far);
            let i = self.floor.idx(x, y);
            let wall = !self.floor.tile(x, y).open();
            if !wall && self.floor.flags[i] & (SOLID | OPAQUE) == 0 { continue; }
            // Up to the side of that tile that faces it.
            let edge = q.near(x.floor() + 0.5, y.floor() + 0.5).0 - 0.5;
            to = edge.clamp(was, to);
            ends = Some(if wall { Ends::Wall } else { Ends::Thing(q.at(to + 0.3)) });
            break;
        }
        if to > ROW * 2. { ends = ends.or(Some(Ends::Wall)); }
        // Whoever steps in behind it is not hit by it.
        let behind = was - if was == 0. { 0.5 } else { DART_FLIES * DT };
        for (k, m) in self.mobs.iter().enumerate().filter(|(_, m)| m.grounded()) { let (on, off) = q.near(m.x, m.y); if off.abs() < 0.55 && on > behind && on < to { (to, ends) = (on.larger(was), Some(Ends::Mob(k))); } }
        let first = self.party_least(|p| { let (on, off) = q.near(p.x, p.y); (off.abs() < 0.5 && on > behind && on < to).then_some(on) });
        self.sit(first);
        let (on, off) = q.near(self.player.x, self.player.y);
        if off.abs() < 0.5 && on > behind && on < to { (to, ends) = (on.larger(was), Some(Ends::Me)); }
        // A piece of something that lies in the row takes it for whoever is behind.
        let high = |far: f32| { let (x, y) = q.at(far); V(x, y, self.floor.ground_at(x, y) + DART_H) };
        let from = high(was);
        let mut tip = high(to);
        let ray = tip - from;
        if let Some(hit) = crate::nav::shot(&self.floor, (from.0, from.1, from.2), (ray.0, ray.1, ray.2), 1.).roof {
            (tip, to, ends) = (from + ray * hit.along, was + (to - was) * hit.along, Some(Ends::Roof(hit, ray.norm())));
        }
        if let Some(hit) = self.piece_between(from, tip, 0.) {
            (to, ends) = (was + (to - was) * hit.along, Some(Ends::Piece(hit.piece, hit.grain.map(|i| (i, (tip - from).norm())))));
        }
        // Through a fire, it takes that along; and one that burns where it ends counts.
        let reach = if ends.is_some() { to + 0.5 } else { to };
        if let Some(f) = self.fires.iter().find(|f| { let (on, off) = q.near(f.x as f32 + 0.5, f.y as f32 + 0.5); f.heat > 0.35 && off.abs() < 0.5 && on > was - 0.5 && on <= reach }) { q.lit = Some(self.lit_by(f.x, f.y)); }
        q.far = to;
        let Some(ends) = ends else { return true };
        self.dart_ends(q, ends, way);
        false
    }
    fn dart_ends(&mut self, q: &Dart, ends: Ends, way: (f32, f32)) {
        let ((x, y), face) = (q.at(q.far), q.face());
        if q.load() != 0 {
            // On the near side of a wall or door, whichever way the shot was going.
            let (x, y) = q.at((q.far - 0.02).larger(0.));
            // The one the full sac struck takes the blow as well as the splash.
            if q.load() == BILE && let Ends::Mob(k) = ends {
                let mut mobs = std::mem::take(&mut self.mobs);
                self.sim.force = Some(gem_matter::arms::Force::BLUNT);
                self.wound(&mut mobs[k], SAC_HIT, face, 0.4, Cut::Ball { eye: V(q.from.0, q.from.1, DART_H), dir: V(way.0, way.1, 0.) });
                self.sim.force = None;
                mobs.append(&mut self.mobs);
                self.mobs = mobs;
            }
            return self.load_lands(q.load(), x, y, q.burns());
        }
        let cut = Cut::Ball { eye: V(q.from.0, q.from.1, DART_H), dir: V(way.0, way.1, 0.) };
        let mut lights = (x, y);
        match ends {
            Ends::Me => { self.struck(if q.theirs { "a dart that something else set off" } else { "a dart out of the wall" }, q.from.0, q.from.1, crate::wounds::Strike::of(gem_matter::arms::Force::POINT, Stuff::Iron, 1.)); }
            Ends::Mob(k) => {
                let mut mobs = std::mem::take(&mut self.mobs);
                if q.lit.is_some() { self.kindle(&mut mobs[k], DART_H); }
                self.trap(&mut mobs[k], false);
                mobs.append(&mut self.mobs);
                self.mobs = mobs;
            }
            Ends::Piece(k, Some((grain, dir))) => self.shard_cut(k, DART_CHIPS, face, Cut::Ball { eye: V(x, y, DART_H), dir }, Some(grain)),
            Ends::Piece(k, None) => self.shard_cut(k, DART_CHIPS, face, cut, None),
            Ends::Roof(hit, dir) => self.roof_shot(hit, dir, DART_CHIPS),
            Ends::Thing(at) => {
                lights = at;
                let there = self.floor.things.iter().position(|t| !t.gone && takes_blows(t.kind) && self.floor.idx(t.x, t.y) == self.floor.idx(at.0, at.1));
                if let Some(k) = there { self.chip(k, DART_CHIPS, face, cut); }
            }
            Ends::Wall => { let of = self.floor.faced(self.floor.idx(x + way.0 * 0.3, y + way.1 * 0.3)); self.strikes_fire(of, (x, y, DART_H), Some(face + std::f32::consts::PI), 0.3); }
        }
        if let Some(by) = q.lit { self.ignite_by(lights.0, lights.1, 0., by); }
        // Its point is where it stopped, and it springs back from there.
        self.dart_falls(V(x - way.0 * 0.3, y - way.1 * 0.3, DART_H), face, V(-way.0 * 1.4, -way.1 * 1.4, 0.5));
    }
    /// It lies about from here on like any piece of anything.
    pub(crate) fn dart_falls(&mut self, at: V, face: f32, v: V) {
        self.fall_bolt(Figure::DartBolt, at, face, v);
    }
    pub(crate) fn fall_bolt(&mut self, f: Figure, at: V, face: f32, v: V) {
        let turn = yaw(face);
        let (body, mut parts) = (Body::of(f, true, 0), vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        for q in &mut parts { *q = Part { at: at + turn.go(q.at), turn: turn.then(q.turn) }; }
        let all: Vec<usize> = (0..plan(f).slots.len()).filter(|i| body.skin[*i].held).collect();
        let Some((s, mid)) = Shard::of(f, &body, &all, &parts, turn) else { return };
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure: f, body, parts, at: mid, v, spin: V(-v.1 * 2., v.0 * 2., 0.), rests: false, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(s)), wear: None, limp: None });
    }

    /// What Use says over one that lies there.
    pub(crate) fn offers_dart(&self, l: &Lost) -> Option<&'static str> { (l.figure == Figure::DartBolt && l.rests && [Stuff::Iron, Stuff::Wood].iter().any(|s| self.salvages(*s))).then_some("Keep the dart, for its iron and wood") }
    /// It goes into the store, what of it there is room for.
    pub(crate) fn take_dart(&mut self, id: u32) {
        let Some(k) = self.lost.iter().position(|l| l.id == id) else { return };
        let l = self.lost.swap_remove(k);
        for s in l.body.skin.iter().filter(|s| s.held) { self.player.craft.store.add(s.stuff, 1); }
        self.events.push(Event { kind: Ev::Rearm, x: self.player.x, y: self.player.y, h: 0.6, n: 0., cells: l.body.left as u64, mob: None });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lab with nothing in it, and the player well off the row a dart comes down.
    fn row() -> World {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.floor.things.retain(|t| t.kind == ThingKind::Brazier);
        for t in &mut w.floor.things { t.gone = true; }
        (w.player.x, w.player.y) = (9.5, 10.5);
        w
    }
    fn goes(w: &mut World) { w.dart_goes((16.5, 7.5), std::f32::consts::PI, false); }

    /// It is hit who is there when the dart is, and not who was there when it was let go.
    #[test]
    fn a_step_aside_in_time_is_enough() {
        for late in [false, true] {
            let mut w = row();
            let g = w.lab_guard(9.5, 7.5, false);
            let k = w.mobs.iter().position(|m| m.id == g).expect("he is there");
            w.mobs[k].set(Mode::Stagger);
            goes(&mut w);
            if !late { w.mobs[k].y = 5.5; }
            for _ in 0..90 { w.darts_step(); }
            assert_eq!(w.mobs[k].mode == Mode::Dead, late);
            assert!(w.sim.darts.is_empty());
        }
    }
    #[test]
    fn it_lies_there_and_can_be_kept() {
        let mut w = row();
        goes(&mut w);
        for _ in 0..240 { w.step(&crate::Input::default()); }
        let l = w.lost.iter().find(|l| l.figure == Figure::DartBolt).expect("it is somewhere");
        assert!(l.rests && l.at.2 < 0.3, "{:?}", l.at);
        assert!(w.offers_dart(l).is_some());
        let (id, had) = (l.id, w.player.craft.store.of(Stuff::Iron));
        w.take_dart(id);
        assert!(w.player.craft.store.of(Stuff::Iron) > had && w.lost.iter().all(|l| l.id != id));
    }
}
