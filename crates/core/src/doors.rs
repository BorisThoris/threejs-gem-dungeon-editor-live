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
use gem_matter::doors::DOOR_W;

/// A door that something has happened to: its place in `floor.doors`.
#[derive(Clone)]
pub struct Leaf { pub door: usize, pub body: Body, lit: bool }
crate::pack::pack_on!(Leaf on floor { door, lit } body { body: hung(floor, door) });
fn hung(f: &Floor, door: &usize) -> Option<Figure> { f.doors.get(*door).filter(|d| d.room < f.rooms.len()).map(|d| figure(f, d)) }

/// The position of a doorway's moving parts in a picture.
#[derive(Clone, Copy)]
pub struct DoorPose { pub open: f32, pub ground: f32, pub grate: f32 }

/// The accepted leaf travel in the last completed simulation step. Used only for drawing.
#[derive(Clone, Default)]
pub(crate) struct DoorMotion {
    step: Option<(crate::places::Which, f32)>,
    moved: Vec<(usize, f32, Door)>,
}

impl DoorMotion {
    pub(crate) fn clear(&mut self) { self.step = None; self.moved.clear(); }

    pub(crate) fn records(&mut self, i: usize, before: f32, door: &Door) {
        if before != door.open { self.moved.push((i, before, door.clone())); }
    }

    pub(crate) fn ends(&mut self, which: crate::places::Which, time: f32) { self.step = Some((which, time)); }

    pub(crate) fn moving<'a>(&'a self, floor: &'a Floor) -> impl Iterator<Item = (usize, (f32, f32))> + 'a {
        self.moved.iter().filter_map(|(i, _, after)| {
            let now = floor.doors.get(*i)?;
            same_leaf(now, after).then(|| (*i, now.center()))
        })
    }
}

fn same_leaf(now: &Door, after: &Door) -> bool {
    now.open == after.open && now.center() == after.center() && now.across == after.across
        && now.room == after.room && now.kind == after.kind && now.broken == after.broken
}

impl World {
    /// Where this leaf actually began its last accepted movement. A newly placed, repaired
    /// or detached leaf without such a movement belongs at its current opening.
    pub fn door_open_before_step(&self, i: usize) -> Option<f32> {
        let motion = &self.sim.door_motion;
        if self.phase != Phase::Play || motion.step != Some((self.floor.which(), self.time)) { return None; }
        let (_, before, after) = &motion.moved[motion.moved.binary_search_by_key(&i, |entry| entry.0).ok()?];
        let now = self.floor.doors.get(i)?;
        same_leaf(now, after).then_some(*before)
    }

    /// The last accepted hinge travel, timed with any nearby delver paths.
    pub fn drawn_door_open(&self, i: usize, alpha: f32) -> f32 {
        let now = self.floor.doors[i].open;
        if alpha >= 1. { return now; }
        let Some(before) = self.door_open_before_step(i) else { return now; };
        let alpha = self.door_phase_for_delvers(i, self.before_mob_motion_alpha(alpha));
        if alpha <= 0. { return before; }
        now - (now - before) * (1. - alpha)
    }
}

/// What fills this doorway.
pub fn figure(f: &Floor, d: &Door) -> Figure { if crate::gullet::living(f, d) { return Figure::DoorFlesh; } if d.kind == DoorKind::Vault { Figure::DoorVault } else { Figure::DoorTimber.look(f.rooms[d.room].biome as usize) } }
#[derive(Clone, Copy, PartialEq, Eq)]
enum Motion { Swing, Slide, Lift, DrawAside }

fn motion(f: Figure) -> Motion {
    match f {
        Figure::DoorTimber | Figure::DoorMoss | Figure::DoorStone => Motion::Swing,
        Figure::DoorFlesh => Motion::DrawAside,
        Figure::DoorCistern => Motion::Lift,
        _ => Motion::Slide,
    }
}

fn pin(d: &Door) -> V { if d.across { V(0., DOOR_W / 2., 0.) } else { V(-DOOR_W / 2., 0., 0.) } }

pub(crate) fn swing_hinge(f: &Floor, d: &Door) -> Option<V> {
    let (x, y) = d.center();
    (motion(figure(f, d)) == Motion::Swing).then(|| V(x, y, f.ground_at(x, y)) + pin(d))
}

/// The leaf's origin and facing at this point in its travel.
pub fn placement(f: &Floor, d: &Door, open: f32) -> (V, f32) {
    use std::f32::consts::FRAC_PI_2;
    let (x, y) = d.center();
    let at = V(x, y, 0.);
    let face = if d.across { 0. } else { FRAC_PI_2 };
    if open == 0. { return (at, face); }
    let side = if d.across { V(0., 1., 0.) } else { V(-1., 0., 0.) };
    match motion(figure(f, d)) {
        Motion::Swing => {
            let swung = face + FRAC_PI_2 * open * if d.away { 1. } else { -1. };
            let local_pin = V(0., DOOR_W / 2., 0.);
            (at + pin(d) - yaw(swung).go(local_pin), swung)
        }
        Motion::Slide => (at + side * (open * DOOR_SLIDES), face),
        Motion::Lift => (at + V(0., 0., open * DOOR_LIFTS), face),
        Motion::DrawAside => (at, face),
    }
}

/// Whether its leaf swings out into the way.
fn swings(f: &Floor, d: &Door) -> bool { d.kind == DoorKind::Door && d.room < f.rooms.len() && motion(figure(f, d)) == Motion::Swing }

/// For every tile, across which of its sides a leaf stands once it is open, to whichever hand it opens: a bit for each of
/// `heights::WAYS`. One that folds back into the wall stands across none, unless it stands open and nothing moves it any more. Empty
/// where no door swings.
pub(crate) fn leaves_across(f: &Floor) -> Vec<u8> {
    let mut sides = vec![];
    for d in f.doors.iter().filter(|d| swings(f, d)) { for away in [false, true] {
        let stands = d.open == 1. && (d.locked || d.broken);
        if !stands && shuts_off(f, d, away) { continue; }
        let (middle, face) = placement(f, &Door { away, ..d.clone() }, 1.);
        let half = yaw(face).0 * 0.5;
        let tile = |p: V| (p.0.floor() as i32, p.1.floor() as i32);
        let (a, b) = (tile(middle - half), tile(middle + half));
        if !f.inside(a.0, a.1) || !f.inside(b.0, b.1) { continue; }
        if sides.is_empty() { sides.resize(f.tiles.len(), 0); }
        for (k, way) in crate::heights::WAYS.iter().enumerate() {
            if (b.0 - a.0, b.1 - a.1) == *way { sides[(a.1 * f.w + a.0) as usize] |= 1 << k; }
            if (a.0 - b.0, a.1 - b.1) == *way { sides[(b.1 * f.w + b.0) as usize] |= 1 << k; }
        }
    } }
    sides
}

/// Whether a straight line for somebody so wide goes through a leaf that stands open, or past its end too near to get by.
pub(crate) fn leaf_between(f: &Floor, a: (f32, f32), b: (f32, f32), wide: f32) -> bool {
    f.doors.iter().filter(|d| d.open > 0. && d.open < DOOR_FOLDS && swings(f, d)).any(|d| {
        let (middle, face) = placement(f, d, d.open);
        let turn = yaw(face);
        let on = |p: (f32, f32)| turn.back(V(p.0 - middle.0, p.1 - middle.1, 0.));
        let (a, b) = (on(a), on(b));
        a.0 * b.0 < 0. && (a.1 + (b.1 - a.1) * (a.0 / (a.0 - b.0))).abs() < DOOR_W / 2. + wide
    })
}

/// Whether feet can go so many tiles out from the doorway to the hand its leaf swings out to. The rows are -1 and 0 straight before the
/// doorway, and 1 behind the open leaf, which ends in the middle of the second tile.
fn free_before(f: &Floor, d: &Door, away: bool) -> impl Fn(i32, i32) -> bool {
    let ((x, y), middle) = (d.center(), placement(f, &Door { away, ..d.clone() }, 1.).0);
    let out = if (if d.across { middle.0 - x } else { middle.1 - y }) < 0. { -1 } else { 1 };
    move |n: i32, row: i32| {
        let (x, y) = if d.across { (d.x + out * n, d.y + 1 + row) } else { (d.x - row, d.y + out * n) };
        f.inside(x, y) && { let i = (y * f.w + x) as usize; f.tiles[i].open() && f.flags[i] & SOLID == 0 }
    }
}

/// Whether its leaf, swung out to that hand, shuts off the way behind it: feet get neither through it nor round it, and more lies there
/// than a corner it could stand in. A passage that turns right behind its door leaves them no more than that. In a room there is nearly
/// always a way round.
pub(crate) fn shuts_off(f: &Floor, d: &Door, away: bool) -> bool {
    if !swings(f, d) { return false; }
    let free = free_before(f, d, away);
    if free(3, 0) && free(3, 1) { return false; }
    let Some(from) = [(1, 1), (2, 1)].into_iter().find(|t| free(t.0, t.1)) else { return false };
    const ROWS: i32 = 2 * DOOR_ROUND + 1;
    let place = |(n, row): (i32, i32)| ((n - 1) * ROWS + row + DOOR_ROUND) as usize;
    let (mut been, mut next, mut leads_on) = ([false; (DOOR_ROUND * ROWS) as usize], vec![from], false);
    been[place(from)] = true;
    while let Some((n, row)) = next.pop() {
        // This is right before the doorway.
        if n == 1 && (row == -1 || row == 0) { return false; }
        leads_on |= n > 2 || row > 2;
        for to in [(n + 1, row), (n - 1, row), (n, row + 1), (n, row - 1)] {
            let through_leaf = to.0 == n && n <= 2 && row + to.1 == 1;
            if through_leaf || !(1..=DOOR_ROUND).contains(&to.0) || to.1.abs() > DOOR_ROUND || been[place(to)] || !free(to.0, to.1) { continue; }
            been[place(to)] = true;
            next.push(to);
        }
    }
    leads_on
}

/// Whether it opens to the east or south: away from whoever pushes it, or it would come to rest against them and shut them in. For
/// anybody else it opens into its room, and the doorway is on the edge of that.
pub(crate) fn opens_to(f: &Floor, d: &Door, pushed: Option<(f32, f32)>) -> bool {
    let (r, (cx, cy)) = (&f.rooms[d.room], d.center());
    match pushed {
        Some((x, y)) => if d.across { x < cx } else { y < cy },
        None => if d.across { d.x <= r.x } else { d.y <= r.y },
    }
}

/// How far its leaf goes, in quarters of a turn: out into the way, or where it would shut that off there, on round until it lies in the
/// wall. One that is past the first quarter goes all the way, whatever has changed behind it.
pub(crate) fn goes_to(f: &Floor, d: &Door) -> f32 { if d.open > 1. || shuts_off(f, d, d.away) { DOOR_FOLDS } else { 1. } }

/// A delver approaching the swing side needs room for the leaf to open ahead of their step.
pub(crate) fn opens_ahead(f: &Floor, d: &Door, p: &Player) -> bool {
    if d.broken || d.open >= 1. { return false; }
    let speed = if p.sprinting { crate::tuning::DASH } else { crate::tuning::WALK };
    let reach = DOOR_W + crate::tuning::PLAYER_R + speed * ((1. - d.open) / DOOR_OPEN_SPEED + crate::tuning::DT);
    let (x, y) = d.center();
    if (p.x - x).abs() > reach || (p.y - y).abs() > reach || motion(figure(f, d)) != Motion::Swing { return false; }
    let (at, face) = placement(f, d, 0.);
    let ground = f.ground_at(x, y);
    if p.z >= ground + DOOR_H || p.z + p.headroom() <= ground { return false; }
    let turn = yaw(face);
    let offset = turn.back(V(p.x, p.y, 0.) - at);
    let swing = turn.back(placement(f, d, 1.).0 - at);
    if offset.0 * swing.0 <= 0. { return false; }
    let move_by = turn.back(V(p.vx, p.vy, 0.));
    if offset.0 * move_by.0 >= 0. { return false; }
    let across = offset.1 - offset.0 / move_by.0 * move_by.1;
    if offset.0.abs() > reach || across.abs() >= DOOR_W / 2. { return false; }
    let near = at + turn.go(V(offset.0.signum() * 0.65, across, 0.));
    nav::clear(f, p.x, p.y, near.0, near.1, false)
}

/// Poses the leaf at the same place for grain damage and for drawing.
pub fn hang(f: &Floor, d: &Door, parts: &mut Vec<Part>) -> Figure { hang_at(f, d, d.open, parts) }

pub fn hang_at(f: &Floor, d: &Door, open: f32, parts: &mut Vec<Part>) -> Figure {
    let of = figure(f, d);
    let (at, face) = placement(f, d, open);
    let turn = yaw(face);
    let aside = if of == Figure::DoorFlesh { open } else { 0. };
    pose(of, if aside > 0. { Act::Open } else { Act::Idle }, aside, parts);
    for q in parts { *q = Part { at: turn.go(q.at) + at, turn: turn.then(q.turn) }; }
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
    pub(crate) fn batter(&mut self, i: usize, damage: i32, angle: f32, cut: Cut) { self.batter_with(i, damage, angle, cut, 1.); }
    /// The same of what the player has in hand, which suits that stuff well or badly.
    pub(crate) fn batter_by_hand(&mut self, i: usize, damage: i32, angle: f32, cut: Cut) {
        let f = figure(&self.floor, &self.floor.doors[i]);
        let of = self.building.leaves.iter().find(|l| l.door == i).map_or_else(|| crate::groan::mostly(f), |l| l.body.mostly(f));
        let bite_scale = self.suited(of);
        self.batter_with(i, damage, angle, cut, bite_scale);
    }
    fn batter_with(&mut self, i: usize, damage: i32, angle: f32, cut: Cut, bite_scale: f32) {
        self.thaw_door(i);
        let mut l = self.leaf(i);
        let f = hang(&self.floor, &self.floor.doors[i], &mut self.sim.pose);
        let (x, y) = self.floor.doors[i].center();
        let all = l.body.skin.len() as f32;
        let share = (damage as f32 * DOOR_BITE * bite_scale * all / l.body.left.max(1) as f32).smaller(1.);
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
    /// The latch tears out and the leaf swings open on its hinge.
    pub(crate) fn kick_open(&mut self, i: usize, angle: f32, height: f32) -> bool {
        let d = &self.floor.doors[i];
        if motion(figure(&self.floor, d)) != Motion::Swing { return false; }
        let (at, face) = placement(&self.floor, d, d.open);
        let hit = at + yaw(face).go(V(0., -DOOR_W / 2., height));
        let dir = V(angle.cosine(), angle.sine(), 0.);
        // It goes the way it is kicked, from however far off that is.
        let (x, y) = d.center();
        let away = if d.open == 0. { opens_to(&self.floor, d, Some((x - dir.0, y - dir.1))) } else { d.away };
        let mut l = self.leaf(i);
        let f = hang(&self.floor, &self.floor.doors[i], &mut self.sim.pose);
        self.carve(f, &mut l.body, &Blow { share: DOOR_LATCH_BITE, cut: Cut::Ball { eye: hit, dir }, push: (dir.0, dir.1), at: hit, iron: false, built: true, apart: false, weight: 0, who: None }, |_| false);
        self.building.leaves.push(l);
        let d = &mut self.floor.doors[i];
        (d.broken, d.away) = (true, away);
        d.barred = false;
        self.sim.dirty = true;
        self.noise(x, y, DOOR_FALLS_HEARD, true);
        true
    }

    /// A blast can take the whole leaf, even where the latch has already given way.
    pub(crate) fn burst(&mut self, i: usize, angle: f32) {
        if plain(&self.floor.doors[i]) || self.building.leaves.iter().any(|l| l.door == i) {
            let l = self.leaf(i);
            self.fall_in(l, angle);
        }
    }

    /// What is left of it goes the way it was pushed, a plank at a time, and there is no door here any more.
    fn fall_in(&mut self, mut l: Leaf, angle: f32) {
        let i = l.door;
        let f = hang(&self.floor, &self.floor.doors[i], &mut self.sim.pose);
        let d = &self.floor.doors[i];
        let (at, face) = placement(&self.floor, d, d.open);
        let side = if d.open == 0. {
            if d.across { V(0., 1., 0.) } else { V(1., 0., 0.) }
        } else {
            yaw(face).1 * if d.across { 1. } else { -1. }
        };
        let d = &mut self.floor.doors[i];
        d.broken = true;
        d.open = 1.;
        let (x, y) = d.center();
        for (x, y) in self.floor.doors[i].tiles() { let k = (y * self.floor.w + x) as usize; self.floor.flags[k] &= !OPAQUE; }
        // No ice holds a door that is not there.
        self.sim.iced.retain(|d| d.0 != i);
        self.sim.dirty = true;
        for k in 0..DOOR_PLANKS {
            if l.body.left == 0 { break; }
            let eye = at + V(0., 0., DOOR_H / 2.) + side * ((k as f32 + 0.5) / DOOR_PLANKS as f32 * 2. - 1.);
            let share = 1. / (DOOR_PLANKS - k) as f32;
            self.carve(f, &mut l.body, &Blow { share, cut: Cut::Blade { eye, normal: side }, push: (angle.cosine(), angle.sine()), at: V(x, y, 0.8), iron: false, built: true, apart: false, weight: 0, who: None }, |_| false);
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
