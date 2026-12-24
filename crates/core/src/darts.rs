//! A dart is a body from the wall it leaves to the floor it ends on. It flies along its plate's row, stops in the first thing that is in
//! its way when it gets there, takes along the fire it went through, and then lies where it fell, and can be picked up for what it is made of.
//! There are only so many behind a wall.

use crate::blame::Spark;
use crate::ether::{Body, Cut};
use crate::lost::Lost;
use crate::map::*;
use crate::shards::Shard;
use crate::state::*;
use crate::tuning::{DT, noise, traps::*};
use gem_matter::{Act, Figure, Part, Stuff, V, plan, pose, yaw};

/// One in the air: the wall it came out of, which way along the row, how far it is, whether somebody other than the player let it go, and
/// what lit it.
#[derive(Clone, Copy, Debug)]
pub struct Dart { from: f32, y: f32, way: f32, far: f32, theirs: bool, lit: Option<Spark> }
crate::pack::pack!(Dart { from, y, way, far, theirs, lit });
impl Dart {
    fn at(&self, far: f32) -> f32 { self.from + self.way * far }
    /// Where it is, `ahead` of the last step, 0 to 1, and the way it points.
    pub fn stands(&self, ahead: f32) -> (f32, f32, f32) { (self.at(self.far + DART_FLIES * DT * ahead), self.y, yaw_of(self.way)) }
    pub fn burns(&self) -> bool { self.lit.is_some() }
    /// For whoever reads it back: whether it can be where it says.
    pub(crate) fn sane(&self, w: f32, h: f32) -> bool { [self.from, self.far].iter().all(|v| (0. ..=w).contains(v)) && (0. ..h).contains(&self.y) && self.way.abs() == 1. && (0. ..w).contains(&self.at(self.far)) }
    pub(crate) fn sums(&self) -> [f32; 5] { [self.from, self.y, self.way, self.far, self.theirs as u8 as f32 + 2. * self.lit.map_or(0., |s| s as u8 as f32 + 1.)] }
}
fn yaw_of(way: f32) -> f32 { if way < 0. { std::f32::consts::PI } else { 0. } }

/// What it comes to.
enum Ends { Me, Mob(usize), Piece(usize), Thing(f32), Wall }

impl World {
    /// Those in the air now.
    pub fn darts(&self) -> &[Dart] { &self.sim.darts }
    /// How many have come out for a plate.
    fn darts_shot(&self, i: usize) -> u8 { self.sim.quivers.iter().find(|q| q.0 == i).map_or(0, |q| q.1) }
    /// The plate has let one go, if there is one.
    pub(crate) fn dart_goes(&mut self, i: usize, (from, face): (f32, f32)) {
        let shot = self.darts_shot(i);
        let (x, y) = { let t = &self.floor.things[i]; (t.x, t.y) };
        self.noise(x, y, noise::DART, false);
        if shot >= QUIVER { return self.emit(Ev::TrapJams, x, y, Figure::DartPlate as usize as f32); }
        if shot == 0 { self.sim.quivers.push((i, 1)); } else if let Some(q) = self.sim.quivers.iter_mut().find(|q| q.0 == i) { q.1 += 1; }
        self.events.push(Event { kind: Ev::Dart, x: from, y, n: face, h: DART_H, cells: 0, mob: None });
        let theirs = self.sim.sprung.contains(&i);
        self.sim.darts.push(Dart { from, y, way: face.cos().signum(), far: 0., theirs, lit: None });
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
        let (was, y) = (q.far, q.y);
        let mut to = was + DART_FLIES * DT;
        let mut ends = None;
        // The tile it comes into, and before anything else the one it starts in.
        for far in [was, to] {
            let i = self.floor.idx(q.at(far), y);
            let wall = !self.floor.tile(q.at(far), y).open();
            if !wall && self.floor.flags[i] & (SOLID | OPAQUE) == 0 { continue; }
            let x = q.at(far).floor() + if q.way < 0. { 1. } else { 0. };
            to = ((x - q.from) * q.way).clamp(was, to);
            ends = Some(if wall { Ends::Wall } else { Ends::Thing(q.at(to) + q.way * 0.3) });
            break;
        }
        if to > ROW * 2. { ends = ends.or(Some(Ends::Wall)); }
        let near = |x: f32| (x - q.from) * q.way;
        // Whoever steps in behind it is not hit by it.
        let meets = |x: f32, to: f32| near(x) > was - if was == 0. { 0.5 } else { DART_FLIES * DT } && near(x) < to;
        for (k, m) in self.mobs.iter().enumerate().filter(|(_, m)| m.grounded() && (m.y - y).abs() < 0.55) { if meets(m.x, to) { (to, ends) = (near(m.x).max(was), Some(Ends::Mob(k))); } }
        if (self.player.y - y).abs() < 0.5 && meets(self.player.x, to) { (to, ends) = (near(self.player.x).max(was), Some(Ends::Me)); }
        // A piece of something that lies in the row takes it for whoever is behind.
        let high = |x: f32| V(x, y, self.floor.ground_at(x, y) + DART_H);
        if let Some((k, part)) = self.piece_between(high(q.at(was)), high(q.at(to)), 0.) { (to, ends) = (was + (to - was) * part, Some(Ends::Piece(k))); }
        // Through a fire, it takes that along; and one that burns where it ends counts.
        let reach = if ends.is_some() { to + 0.5 } else { to };
        if let Some(f) = self.fires.iter().find(|f| f.heat > 0.35 && f.y == y.floor() as i32 && near(f.x as f32 + 0.5) > was - 0.5 && near(f.x as f32 + 0.5) <= reach) { q.lit = Some(self.lit_by(f.x, f.y)); }
        q.far = to;
        let Some(ends) = ends else { return true };
        self.dart_ends(q, ends);
        false
    }
    fn dart_ends(&mut self, q: &Dart, ends: Ends) {
        let (x, y, face) = (q.at(q.far), q.y, yaw_of(q.way));
        let cut = Cut::Ball { eye: V(q.from, y, DART_H), dir: V(q.way, 0., 0.) };
        let mut lights = x;
        match ends {
            Ends::Me => { self.struck(if q.theirs { "a dart that something else set off" } else { "a dart out of the wall" }, q.from, y, crate::wounds::Strike::of(gem_matter::arms::Force::POINT, Stuff::Iron, 1.)); }
            Ends::Mob(k) => {
                let mut mobs = std::mem::take(&mut self.mobs);
                if q.lit.is_some() { self.kindle(&mut mobs[k], DART_H); }
                self.trap(&mut mobs[k], false);
                mobs.append(&mut self.mobs);
                self.mobs = mobs;
            }
            Ends::Piece(k) => { self.shard_cut(k, DART_CHIPS, face, cut); }
            Ends::Thing(at) => {
                lights = at;
                let there = self.floor.things.iter().position(|t| !t.gone && takes_blows(t.kind) && self.floor.idx(t.x, t.y) == self.floor.idx(at, y));
                if let Some(k) = there { self.chip(k, DART_CHIPS, face, cut); }
            }
            Ends::Wall => { let (of, k) = (self.floor.faced(self.floor.idx(x + q.way * 0.3, y)), 0.3); self.strikes_fire(of, (x, y, DART_H), Some(yaw_of(-q.way)), k); }
        }
        if let Some(by) = q.lit { self.ignite_by(lights, y, 0., by); }
        // Its point is where it stopped, and it springs back from there.
        self.dart_falls(V(x - q.way * 0.3, y, DART_H), face, V(-q.way * 1.4, 0., 0.5));
    }
    /// It lies about from here on like any piece of anything.
    fn dart_falls(&mut self, at: V, face: f32, v: V) {
        let (f, turn) = (Figure::DartBolt, yaw(face));
        let (body, mut parts) = (Body::of(f, true, 0), vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        for q in &mut parts { *q = Part { at: at + turn.go(q.at), turn: turn.then(q.turn) }; }
        let all: Vec<usize> = (0..plan(f).slots.len()).filter(|i| body.skin[*i].held).collect();
        let Some((s, mid)) = Shard::of(f, &body, &all, &parts, turn) else { return };
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure: f, body, parts, at: mid, v, spin: V(0., v.0 * 2., 0.), rests: false, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(s)), wear: None, limp: None });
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

    /// A plate in the middle of the lab, and the player well off its row.
    fn plate() -> (World, usize) {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.floor.things.retain(|t| t.kind == ThingKind::Brazier);
        for t in &mut w.floor.things { t.gone = true; }
        let i = w.floor.add_thing(ThingKind::Dart, 9.5, 7.5, 0).id;
        (w.player.x, w.player.y) = (9.5, 10.5);
        (w, i)
    }
    fn goes(w: &mut World, i: usize) { let from = w.dart_from(9.5, 7.5); w.dart_goes(i, from); }

    /// It is hit who is there when the dart is, and not who was there when it was let go.
    #[test]
    fn a_step_aside_in_time_is_enough() {
        for late in [false, true] {
            let (mut w, i) = plate();
            let g = w.lab_guard(9.5, 7.5, false);
            let k = w.mobs.iter().position(|m| m.id == g).expect("he is there");
            w.mobs[k].set(Mode::Stagger);
            goes(&mut w, i);
            if !late { w.mobs[k].y = 5.5; }
            for _ in 0..90 { w.darts_step(); }
            assert_eq!(w.mobs[k].mode == Mode::Dead, late);
            assert!(w.sim.darts.is_empty());
        }
    }
    #[test]
    fn it_lies_there_and_can_be_kept() {
        let (mut w, i) = plate();
        goes(&mut w, i);
        for _ in 0..240 { w.step(&crate::Input::default()); }
        let l = w.lost.iter().find(|l| l.figure == Figure::DartBolt).expect("it is somewhere");
        assert!(l.rests && l.at.2 < 0.3, "{:?}", l.at);
        assert!(w.offers_dart(l).is_some());
        let (id, had) = (l.id, w.player.craft.store.of(Stuff::Iron));
        w.take_dart(id);
        assert!(w.player.craft.store.of(Stuff::Iron) > had && w.lost.iter().all(|l| l.id != id));
    }
    #[test]
    fn there_are_only_so_many() {
        let (mut w, i) = plate();
        for _ in 0..QUIVER + 3 { goes(&mut w, i); for _ in 0..90 { w.darts_step(); } }
        assert_eq!(w.lost.iter().filter(|l| l.figure == Figure::DartBolt).count(), QUIVER as usize);
    }
}
