//! What whoever builds the game may do to a run by hand: a blast of any size, a way dug through whatever is there, no harm to
//! the player, and a few errands. The blast is the bomb's own, and the digging goes by the pick's own cuts, with what those
//! leave alone. `bench::might` is the page for it. Nothing in a run calls any of it.

use gem_matter::same::{Alike, Same};
use crate::building::{SIDES, meets};
use crate::map::*;
use crate::nav::ray;
use crate::state::*;
use crate::tries::Aim;
use crate::tuning::{BOMB_RADIUS, CHARGES_MAX, FLOORS, ether::ETHER_MAX, lab::*};
use gem_matter::V;

type Did = Result<(), &'static str>;

/// How far a bomb reaches, in tiles. Its `n` says who laid it, 0 or 1, and above that it is the reach itself.
pub(crate) fn blast_reach(t: &Thing) -> f32 { if t.n > 1 { t.n as f32 } else { BOMB_RADIUS } }

/// The tiles of a square so many across about one of them, the nearest first.
fn square((x, y): (i32, i32), across: i32) -> Vec<(i32, i32)> {
    let from = -(across - 1) / 2;
    let mut all: Vec<(i32, i32)> = (from..from + across).flat_map(|b| (from..from + across).map(move |a| (a, b))).collect();
    all.sort_by_key(|(a, b)| (a * a + b * b, *b, *a));
    all.into_iter().map(|(a, b)| (x + a, y + b)).collect()
}

impl World {
    /// Whether nothing can harm the player here and now: the ward over the yard, or somebody who tries things out.
    pub(crate) fn spared(&self) -> bool { self.sim.unharmed || self.under_courtyard_ward() }
    /// From here on nothing takes a life or leaves a wound; or things do again.
    pub fn lab_unharmed(&mut self, on: bool) {
        if on && !self.sim.unharmed { self.wounds_mend(); }
        self.sim.unharmed = on;
    }

    /// Lays a bomb that is about to go off and reaches so many tiles.
    pub fn lab_blast(&mut self, reach: i32, aim: &Aim) -> Did {
        let (x, y) = aim.spot;
        if self.floor.courtyard_ward(x, y) { return Err("The ward would swallow it"); }
        if !self.floor.tile(x, y).open() { return Err("No room for it there"); }
        let room = self.floor.room_of(x, y).max(0) as usize;
        let t = self.floor.add_thing(ThingKind::Bomb, x, y, room);
        (t.n, t.on, t.t) = (reach, true, BLAST_FUSE);
        self.emit(Ev::BombLit, x, y, 0.);
        Ok(())
    }

    /// Digs so many tiles across where somebody looks: a way into the wall there, or a pit in the ground, which is a way down if
    /// there is anything under it.
    pub fn lab_dig(&mut self, across: i32, aim: &Aim) -> Did {
        let (eye, dir) = (aim.eye, aim.dir);
        let angle = dir.1.arctangent2(dir.0);
        let far = ray(&self.floor, eye.0, eye.1, angle, DIG_FAR);
        let down = if dir.2 < -0.01 { eye.2 / -dir.2 * dir.0.hypotenuse(dir.1) } else { f32::MAX };
        if down < far { return self.pit_dug(across, (eye.0 + angle.cosine() * down, eye.1 + angle.sine() * down)); }
        if let Some(i) = self.meets_door(eye.0, eye.1, angle, DIG_FAR) {
            self.floor.doors[i].barred = false;
            self.burst(i, angle);
            return Ok(());
        }
        let Some(m) = meets(&self.floor, eye.0, eye.1, angle, DIG_FAR) else { return Err("Nothing in reach to dig") };
        let (into, side) = (SIDES[m.side as usize], across / 2);
        self.digs_in(across, (m.x - into.0 * side, m.y - into.1 * side))
    }
    /// What is next to something open goes first, and what was behind that after it.
    fn digs_in(&mut self, across: i32, at: (i32, i32)) -> Did {
        let mut left = square(at, across);
        let mut dug = vec![];
        loop {
            let had = left.len();
            left.retain(|p| { let went = self.digs_wall(*p); if went { dug.push(*p); } !went });
            if left.len() == had || left.is_empty() { break; }
        }
        let Some(&(x, y)) = dug.first() else { return Err("This was laid to stay") };
        self.sim.dirty = true;
        self.emit(Ev::WallFall, x as f32 + 0.5, y as f32 + 0.5, 0.);
        Ok(())
    }
    /// One tile of wall is gone, with what hung on it. Says whether it is.
    fn digs_wall(&mut self, (x, y): (i32, i32)) -> bool {
        if !self.floor.inside(x, y) { return false; }
        let i = (y * self.floor.w + x) as usize;
        if self.floor.door_at[i] >= 0 { return self.crack_opens(self.floor.door_at[i] as usize); }
        if self.floor.tiles[i] != Tile::Wall || self.floor.courtyard_ward_tile(i) { return false; }
        if let Some(left) = self.building.weak_at(x, y).map(|w| w.left) {
            self.strain(x, y, (0, 0), V(x as f32 + 0.5, y as f32 + 0.5, 1.), left);
            return true;
        }
        if !self.wall_gives(x, y) { return false; }
        self.wall_let_go(x, y);
        self.wall_was_open(x, y)
    }
    fn pit_dug(&mut self, across: i32, (x, y): (f32, f32)) -> Did {
        let (mut dug, mut why) = (false, "Nothing there to dig");
        for (a, b) in square((x.floor() as i32, y.floor() as i32), across) {
            if !self.floor.inside(a, b) { continue; }
            let i = (b * self.floor.w + a) as usize;
            if self.floor.tiles[i] != Tile::Floor || self.floor.floor_hole(i) { continue; }
            match self.floor_bitten(i, DIG_DEEP, Default::default()) { None => dug = true, Some(w) => why = w }
        }
        if !dug { return Err(why); }
        self.sim.dirty = true;
        Ok(())
    }

    /// The player stands where they looked.
    pub fn lab_go(&mut self, aim: &Aim) -> Did {
        let Some((x, y)) = aim.room else { return Err("No room to stand there") };
        self.sets_down(x, y);
        Ok(())
    }
    /// All the lives there may be, no wound, and as many charges and as much ether as one can hold.
    pub fn lab_fill(&mut self) {
        self.wounds_mend();
        let p = &mut self.player;
        (p.lives, p.ill, p.gloom_until, p.mire_until) = (p.max_lives, 0., 0., 0.);
        (p.charges, p.ether) = (p.charges.larger(CHARGES_MAX - p.arms.loaded as i32), p.ether.larger(ETHER_MAX));
        let (x, y) = (p.x, p.y);
        self.emit(Ev::Heal, x, y, 1.);
    }
    /// Every room of this floor is on the map but a secret one.
    pub(crate) fn charts(&mut self) {
        self.mapped = true;
        for r in &mut self.floor.rooms { if r.kind != RoomKind::Secret { r.charted = true; } }
    }
    pub fn lab_chart(&mut self) { self.charts(); }
    /// Whoever would fight the player on this floor is dead. The Warden cannot be, and runs.
    pub fn lab_clear(&mut self) -> Did {
        let mut mobs = std::mem::take(&mut self.mobs);
        let mut any = false;
        for m in &mut mobs {
            if m.gone || m.mode == Mode::Dead || crate::folk::is(m.kind) { continue; }
            if m.kind == MobKind::Warden { self.rout(m); any = true; }
            else if m.fightable() || m.kind == MobKind::Rat { self.die(m); any = true; }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if any { Ok(()) } else { Err("Nobody is left here") }
    }
    /// One floor down, without looking for the stair.
    pub fn lab_down(&mut self) -> Did {
        if self.phase != Phase::Play || self.depth > FLOORS { return Err("There is nothing under this"); }
        if self.depth == 0 { self.go_under(0); } else { self.descend(None); }
        Ok(())
    }
}
