//! Doors are made of something too. An ordinary one that is struck, shot or set alight is a body full of grains from then
//! on, like furniture; when too little of it is left it falls in, in planks, and the doorway stands open for good. A lock is
//! another matter: a vault's door, a cracked wall, planks across a doorway and a dropped grate are not touched by any of it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Blow, Body, Cut};
use crate::map::*;
use crate::nav;
use crate::state::*;
use crate::tuning::building::*;
use gem_matter::{Act, Figure, Part, V, pose, yaw};

/// A door that something has happened to: its place in `floor.doors`.
#[derive(Clone)]
pub struct Leaf { pub door: usize, pub body: Body, lit: bool }
crate::pack::pack_on!(Leaf on floor { door, lit } body { body: hung(floor, door) });
fn hung(f: &Floor, door: &usize) -> Option<Figure> { f.doors.get(*door).filter(|d| d.room < f.rooms.len()).map(|d| figure(f, d)) }

/// What fills this doorway.
pub fn figure(f: &Floor, d: &Door) -> Figure { if crate::gullet::living(f, d) { return Figure::DoorFlesh; } if d.kind == DoorKind::Vault { Figure::DoorVault } else { Figure::DoorTimber.look(f.rooms[d.room].biome as usize) } }
/// Poses it where it hangs, as far up as it is.
pub fn hang(f: &Floor, d: &Door, parts: &mut Vec<Part>) -> Figure {
    let (of, turn, (x, y)) = (figure(f, d), yaw(if d.across { 0. } else { std::f32::consts::FRAC_PI_2 }), d.center());
    // Flesh does not go up: it draws aside.
    let (aside, lifts) = if of == Figure::DoorFlesh { (d.open, 0.) } else { (0., d.open * DOOR_LIFTS) };
    pose(of, if aside > 0. { Act::Open } else { Act::Idle }, aside, parts);
    for q in parts { *q = Part { at: turn.go(q.at) + V(x, y, lifts), turn: turn.then(q.turn) }; }
    of
}
/// Can be broken: nothing but wood, iron or bone between here and there.
fn plain(d: &Door) -> bool { d.kind == DoorKind::Door && !d.locked && !d.broken }
fn burns(f: Figure) -> bool { let s = &gem_matter::plan(f).slots; s.iter().step_by(16).filter(|s| s.stuff.row().tinder > 0.).count() * 32 > s.len() }

impl World {
    /// The shut door that something going this way meets.
    pub(crate) fn meets_door(&self, x: f32, y: f32, angle: f32, reach: f32) -> Option<usize> {
        let far = nav::ray(&self.floor, x, y, angle, reach);
        if far >= reach { return None; }
        self.door_at_hit(x, y, angle, far)
    }
    pub(crate) fn door_at_hit(&self, x: f32, y: f32, angle: f32, far: f32) -> Option<usize> {
        let k = self.floor.door_at[self.floor.idx(x + angle.cosine() * (far + 0.01), y + angle.sine() * (far + 0.01))];
        (k >= 0 && plain(&self.floor.doors[k as usize])).then_some(k as usize)
    }
    pub(crate) fn leaf(&mut self, i: usize) -> Leaf {
        match self.building.leaves.iter().position(|l| l.door == i) { Some(k) => self.building.leaves.swap_remove(k), None => Leaf { door: i, body: Body::of(figure(&self.floor, &self.floor.doors[i]), true, self.building.leaf_rev), lit: false } }
    }

    /// A blow on a door. How far it goes in is for what the door is made of to say.
    pub(crate) fn batter(&mut self, i: usize, damage: i32, angle: f32, cut: Cut) {
        self.thaw_door(i);
        let mut l = self.leaf(i);
        let f = hang(&self.floor, &self.floor.doors[i], &mut self.sim.pose);
        let (x, y) = self.floor.doors[i].center();
        let all = l.body.skin.len() as f32;
        let share = (damage as f32 * DOOR_BITE * all / l.body.left.max(1) as f32).smaller(1.);
        self.carve(f, &mut l.body, &Blow { share, cut, push: (angle.cosine(), angle.sine()), at: V(x, y, 0.8), iron: false, built: true, apart: false, weight: 0, who: None }, |_| false);
        self.noise(x, y, DOOR_HEARD, true);
        if (l.body.left as f32) < all * DOOR_STANDS { self.fall_in(l, angle); } else { self.building.leaves.push(l); }
    }
    /// How hard a push throws it in: by its stuff, whatever that is by now, by how much of it is left, and by the planks across it.
    pub(crate) fn door_bears(&self, i: usize) -> f32 {
        let f = figure(&self.floor, &self.floor.doors[i]);
        let (of, left) = self.building.leaves.iter().find(|l| l.door == i).map_or_else(|| (crate::groan::mostly(f), 1.), |l| (l.body.mostly(f), l.body.left as f32 / l.body.skin.len() as f32));
        of.holds(0, 0).1 * crate::tuning::bowled::DOOR_BEARS * left * if self.floor.doors[i].barred { crate::tuning::bowled::PLANKS_BEAR } else { 1. }
    }
    /// All of it goes at once.
    pub(crate) fn burst(&mut self, i: usize, angle: f32) { if plain(&self.floor.doors[i]) { let l = self.leaf(i); self.fall_in(l, angle); } }

    /// What is left of it goes the way it was pushed, a plank at a time, and there is no door here any more.
    fn fall_in(&mut self, mut l: Leaf, angle: f32) {
        let i = l.door;
        let f = hang(&self.floor, &self.floor.doors[i], &mut self.sim.pose);
        let d = &mut self.floor.doors[i];
        d.broken = true;
        d.open = 1.;
        let ((x, y), across) = (d.center(), d.across);
        for (x, y) in self.floor.doors[i].tiles() { let k = (y * self.floor.w + x) as usize; self.floor.flags[k] &= !OPAQUE; }
        // No ice holds a door that is not there.
        self.sim.iced.retain(|d| d.0 != i);
        self.sim.dirty = true;
        let side = if across { V(0., 1., 0.) } else { V(1., 0., 0.) };
        for k in 0..DOOR_PLANKS {
            if l.body.left == 0 { break; }
            let at = V(x, y, 1.3) + side * ((k as f32 + 0.5) / DOOR_PLANKS as f32 * 2. - 1.);
            let share = 1. / (DOOR_PLANKS - k) as f32;
            self.carve(f, &mut l.body, &Blow { share, cut: Cut::Blade { eye: at, normal: side }, push: (angle.cosine(), angle.sine()), at: V(x, y, 0.8), iron: false, built: true, apart: false, weight: 0, who: None }, |_| false);
        }
        self.building.leaf_rev = self.building.leaf_rev.larger(l.body.rev);
        self.emit(Ev::DoorFall, x, y, burns(f) as u8 as f32);
        self.noise(x, y, DOOR_FALLS_HEARD, true);
    }

    /// Something here would burn if it were lit: the door that fills this tile. One that is up is out of its reach.
    pub(crate) fn door_fuel(&self, x: f32, y: f32) -> f32 {
        let k = self.floor.door_at[self.floor.idx(x, y)];
        if k >= 0 && { let d = &self.floor.doors[k as usize]; plain(d) && d.open < 0.5 && burns(figure(&self.floor, d)) } { DOOR_BURNS } else { 0. }
    }

    /// Fire goes up a door from the sill, and when it has had enough of it the rest falls in.
    pub(crate) fn doors_burn(&mut self) {
        for k in 0..self.fires.len() {
            let f = self.fires[k];
            let d = self.floor.door_at[(f.y * self.floor.w + f.x) as usize];
            if f.heat <= 0.35 || d < 0 || self.door_fuel(f.x as f32, f.y as f32) == 0. { continue; }
            let mut l = self.leaf(d as usize);
            l.lit = true;
            self.building.leaves.push(l);
        }
        if self.sim.beat % DOOR_BURN_EVERY != 0 || !self.building.leaves.iter().any(|l| l.lit) { return; }
        let turn = self.sim.beat / DOOR_BURN_EVERY;
        for mut l in std::mem::take(&mut self.building.leaves) {
            if !l.lit { self.building.leaves.push(l); continue; }
            let (tiles, (x, y)) = { let d = &self.floor.doors[l.door]; (d.tiles(), d.center()) };
            if !tiles.clone().any(|t| self.hot(t.0 as f32 + 0.5, t.1 as f32 + 0.5)) { l.body.douse(); l.lit = false; self.building.leaves.push(l); continue; }
            let mut parts = std::mem::take(&mut self.sim.pose);
            let f = hang(&self.floor, &self.floor.doors[l.door], &mut parts);
            let plan = gem_matter::plan(f);
            if l.body.hot < 60 {
                let high = |i: usize| { let s = &plan.slots[i]; parts[s.part as usize].put(s.at).2 };
                let will = |i: &usize| { let s = &l.body.skin[*i]; s.held && s.heat <= 200 && s.stuff.row().tinder > 0. };
                let low = (0..plan.slots.len()).filter(will).map(high).fold(f32::MAX, Alike::smaller);
                let lit: Vec<usize> = (0..plan.slots.len()).filter(will).filter(|i| high(*i) < low + 0.12).step_by(3).take(80).collect();
                for i in lit { l.body.light(i); }
            }
            self.catch(plan, &mut l.body);
            if turn % 3 == 0 { let to = self.within(x, y); self.come_down(f, &mut l.body, &parts, to); }
            self.sim.pose = parts;
            if (l.body.left as f32) < l.body.skin.len() as f32 * DOOR_STANDS { let a = (y - self.player.y).arctangent2(x - self.player.x); self.fall_in(l, a); } else { self.building.leaves.push(l); }
        }
    }
}
