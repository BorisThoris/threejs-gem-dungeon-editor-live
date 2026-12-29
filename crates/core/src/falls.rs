//! Off an edge and down: how a body leaves the ground, and what it costs to meet it again.
//!
//! Whoever is borne by nothing falls, for whatever reason: they stepped off, were kicked, or what they stood on went. What it
//! costs goes by how fast they land and on what, and is the same sum for everybody.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::crowd::{Bearing, Meeting};
use crate::ether::Cut;
use crate::heights::{CLIMB, HEAD};
use crate::map::*;
use crate::nav::{self, Point};
use crate::state::*;
use crate::tuning::falls::*;
use crate::tuning::*;
use crate::wall_pose::{BodyContact, Surface, delver_vertical};
use gem_matter::V;

/// What a blow at this speed does to a body, by the weight of a body: seconds of stagger, and hearts. Both grow without steps.
/// From one storey (8.4) it staggers, from two (11.8) it takes a heart, from three (14.5) three, which is all a delver starts with.
pub fn blow_of_fall(speed: f32) -> (f32, f32) {
    ((speed - FEELS_IT).larger(0.) * STAGGERS, (speed * speed - TAKES_NONE).larger(0.) / A_HEART)
}

/// How parts of a heart count: the player loses whole ones only, a creature its own hit points, to the nearest.
pub fn hearts_lost(hearts: f32) -> i32 { hearts as i32 }
pub fn harm_done(hearts: f32) -> i32 { (hearts * HEART_IS).round() as i32 }

/// One step of whatever has nothing under it. Says how fast it came down, if it did.
fn drops(z: &mut f32, vz: &mut f32, ground: f32) -> Option<f32> {
    if *vz == 0. && *z - ground <= CLIMB + 1e-3 { *z = ground; return None; }
    *vz -= FALLS * DT;
    *z += *vz * DT;
    if *z > ground { return None; }
    let v = -*vz;
    (*z, *vz) = (ground, 0.);
    Some(v)
}

/// Lower bodies must be heard first, so that somebody standing on them loses support at the same time.
fn lower_first(mobs: &[Mob]) -> Vec<usize> {
    let mut order: Vec<_> = (0..mobs.len()).collect();
    order.sort_by(|&a, &b| mobs[a].z.against(&mobs[b].z).then_with(|| mobs[a].id.cmp(&mobs[b].id)));
    order
}

/// Off the side of whatever is higher than its feet, a little at a time, so that nobody hangs on an edge.
fn off_the_edge(f: &Floor, at: Point, r: f32, blocked: &[bool]) -> (f32, f32) {
    let (x, y, z) = at;
    let mut to = (x, y);
    for ty in (y - r).floor() as i32..=(y + r).floor() as i32 { for tx in (x - r).floor() as i32..=(x + r).floor() as i32 {
        if (tx, ty) == (x.floor() as i32, y.floor() as i32) || tx < 0 || ty < 0 || tx >= f.w || ty >= f.h || blocked[(ty * f.w + tx) as usize] { continue; }
        let (qx, qy) = (x.clamp(tx as f32, tx as f32 + 0.999), y.clamp(ty as f32, ty as f32 + 0.999));
        if !f.walls_off(qx, qy, z, HEAD) { continue; }
        let d = (x - qx).hypotenuse(y - qy);
        if d < r && d > 1e-4 { let by = (r - d).smaller(0.06); (to.0, to.1) = (to.0 + (x - qx) / d * by, to.1 + (y - qy) / d * by); }
    } }
    if blocked[f.idx(to.0, to.1)] || f.walls_off(to.0, to.1, z, HEAD) { (x, y) } else { to }
}

impl Mob {
    /// Goes over an edge as if it were not there.
    pub(crate) fn flies(&self) -> bool { matches!(self.kind, MobKind::Bats | MobKind::Moth | MobKind::Wisp | MobKind::Reaper) || self.kind == MobKind::Harrier && self.mode != Mode::Down && !self.flag }
    /// Where its feet are, for `nav::slide_at`: what flies has none.
    pub(crate) fn feet_at(&self) -> Point { (self.x, self.y, if self.flies() { nav::NO_FEET } else { self.z }) }
    /// With nothing under it: it can do nothing about anything until it lands.
    pub(crate) fn falling(&self) -> bool { self.vz != 0. }
}

impl World {
    /// Moves a creature along the grid from the height it is at. `careful`: not over an edge. What stands on roots stays where it is, whoever pushes.
    pub(crate) fn mob_slides(&self, m: &mut Mob, dx: f32, dy: f32, r: f32, careful: bool) -> bool {
        if m.rooted() { return false; }
        let k = self.mire_slows(m);
        let (dx, dy) = (dx * k, dy * k);
        let hit;
        (m.x, m.y, hit) = nav::slide_at(&self.floor, m.feet_at(), dx, dy, r, HEAD, &self.sim.walk, careful && !m.flies());
        hit
    }
    /// The place a creature is at, and the player: a tile, or a deck over one.
    pub(crate) fn mob_place(&self, m: &Mob) -> usize { self.floor.place(m.x, m.y, m.z) }
    pub(crate) fn player_place(&self) -> usize { self.floor.place(self.player.x, self.player.y, self.player.z) }
    /// A tile of a deck gives way: it is gone, and whoever stood on it has nothing under them.
    pub fn deck_goes(&mut self, tile: usize) -> Option<crate::decks::Deck> { let d = self.floor.lift_deck(tile)?; self.deck_drops(&d); self.sim.dirty = true; self.sim.spans_ask = true; Some(d) }
    /// What a deck that went had held up goes too, a tile at a time from where it broke, and comes apart on the way.
    pub(crate) fn decks_step(&mut self) {
        if !self.sim.spans_ask || !self.sim.beat.is_multiple_of(DECKS_EVERY) { return; }
        let loose = self.floor.unborne();
        // Beside the gap first.
        let next = loose.iter().copied().min_by_key(|&i| crate::heights::WAYS.iter().filter(|(a, b)| self.floor.deck_over((i as i32 + a + b * self.floor.w) as usize).is_some()).count());
        let Some(tile) = next else { self.sim.spans_ask = false; return };
        let (x, y) = ((tile as i32 % self.floor.w) as f32 + 0.5, (tile as i32 / self.floor.w) as f32 + 0.5);
        self.emit(Ev::Creak, x, y, 0.);
        self.deck_breaks(tile);
    }
    /// A tile of a deck comes down in the pieces it is made of.
    pub(crate) fn deck_breaks(&mut self, tile: usize) {
        if let Some(i) = self.floor.things.iter().position(|t| !t.gone && t.kind == ThingKind::Boards && self.floor.idx(t.x, t.y) == tile) { self.building.rests.retain(|r| r.load != crate::support::Load::Boards(tile)); self.falls_apart(i, None); self.floor.things[i].gone = true; }
        self.deck_goes(tile);
    }
    /// How much higher a creature is than the player, where there are levels.
    pub(crate) fn mob_above(&self, m: &Mob) -> f32 { if self.floor.tall { m.z - self.player.z } else { 0. } }
    /// Whether something on the ground there is within the player's reach up and down.
    pub(crate) fn level_with(&self, x: f32, y: f32) -> bool { !self.floor.tall || (self.floor.ground_at(x, y) - self.player.z).abs() < REACH_UP }
    /// The same for a thing, wherever its foot is. A hole is gone down by its edge, and not from where it ends.
    pub(crate) fn level_with_thing(&self, t: &Thing) -> bool {
        let lip = if crate::ground::open(t) { crate::tuning::ground::DEEP } else { 0. };
        !self.floor.tall || (self.floor.foot_of(t) + lip - self.player.z).abs() < REACH_UP
    }

    /// Ground fixtures only feel footsteps on the floor beneath them.
    pub(crate) fn mob_treads(&self, m: &Mob, x: f32, y: f32) -> bool {
        m.grounded() && (!self.floor.tall || (m.z - self.floor.ground_at(m.x, m.y)).abs() <= SETTLES && (m.z - self.floor.ground_at(x, y)).abs() < 0.3)
    }

    /// A floor or fixed room surface underneath a creature can take its horizontal reaction.
    pub(crate) fn mob_rests_on_room(&self, m: &Mob) -> bool {
        !m.gone && !m.flies() && !m.falling() && m.h <= SETTLES
            && (!self.floor.tall || m.z <= self.floor.bears_with(m.x, m.y, m.z, m.girth()) + SETTLES || self.room_bears_body(m, SETTLES, BEARS_UP))
    }

    /// Check what is still underneath before choosing a step or starting a blow.
    pub(crate) fn mobs_unborne(&self, mobs: &[Mob]) -> Vec<bool> {
        let above = |m: &Mob| !m.gone && !m.flies() && !m.falling() && m.mode != Mode::Dead
            && (m.x - m.stood.0).hypotenuse(m.y - m.stood.1) <= SET_DOWN
            && m.z - self.floor.bears_with(m.x, m.y, m.z, m.girth()) > SETTLES;
        if !self.floor.tall || !mobs.iter().any(above) { return Vec::new(); }
        let mut unborne = vec![false; mobs.len()];
        for i in lower_first(mobs) {
            if above(&mobs[i]) {
                unborne[i] = self.crowd_support(mobs, i, SETTLES, SETTLES, &unborne).is_none()
                    && self.delver_bearing(&mobs[i], SETTLES, SETTLES).is_none()
                    && !self.mob_rests_on_room(&mobs[i]);
            }
        }
        unborne
    }

    /// By how many tiles less one seems to have fallen, for what one lands on.
    pub(crate) fn soft_at(&self, x: f32, y: f32) -> f32 {
        let wet = if self.wades(x, y) { WATER_TAKES } else { self.pools.at(x, y).map_or(0., |(_, deep)| deep.smaller(1.) * POOL_TAKES) };
        wet + self.growth.at(x, y).map_or(0., |(_, deep)| deep.smaller(1.) * GROWTH_TAKES)
    }
    fn lands_at(&self, x: f32, y: f32, speed: f32) -> f32 { (speed * speed - 2. * FALLS * self.soft_at(x, y)).larger(0.).sqrt() }

    /// A step or a leap needs a surface in reach of the delver's feet.
    pub(crate) fn player_has_footing(&self) -> bool {
        let p = &self.player;
        if p.vz != 0. || p.motion.swim || p.climbing() { return false; }
        if p.z <= self.floor.bears(p.x, p.y, p.z) + crate::tuning::traversal::STEP_EPSILON { return true; }
        delver_vertical(&self.floor, &self.building.leaves, V(p.x, p.y, p.z), p.z - SETTLES, p.headroom()).is_some()
            || self.player_bearing([V(p.x, p.y, p.z + SETTLES), V(p.x, p.y, p.z - SETTLES)]).is_some()
    }

    /// After the player has been moved, by themselves or by anything else.
    pub(crate) fn player_falls(&mut self) {
        let p = &mut self.player;
        p.pz = p.z;
        let feet = if p.vz < 0. { p.z - CLIMB } else { p.z };
        let ground = self.floor.bears(p.x, p.y, feet);
        // A step under a rising foot lifts the point of takeoff without spending the jump.
        if p.vz > 0. && p.z < ground && ground - p.z <= CLIMB + 1e-3 { p.z = ground; }
        // Set down somewhere else is not fallen there.
        if (!self.floor.tall && p.vz == 0. && p.z <= ground) || (p.x - p.stood.0).hypotenuse(p.y - p.stood.1) > SET_DOWN || p.z < ground {
            p.sent_by_friend = false;
            (p.z, p.vz, p.stood) = (ground, 0., (p.x, p.y));
            return;
        }
        if p.vz > 0. {
            let (x, y, z) = (p.x, p.y, p.z);
            let r = PLAYER_R;
            let roof = [(0., 0.), (r, 0.), (-r, 0.), (0., r), (0., -r)].into_iter()
                .map(|(dx, dy)| self.floor.roof_over(x + dx, y + dy, z)).fold(f32::INFINITY, |a, b| a.smaller(b));
            let head = p.headroom();
            let up = z + (p.vz - FALLS * DT) * DT;
            let leaf = (up > z).then(|| delver_vertical(&self.floor, &self.building.leaves, V(x, y, z), up, head)).flatten();
            let cap = leaf.map(|at| at.smaller(roof - head)).or_else(|| (z + p.vz * DT + head > roof).then_some(roof - head));
            if let Some(cap) = cap {
                p.z = cap.larger(z);
                p.vz = -FALLS * DT;
            }
        }
        let (mut z, mut vz) = (p.z, p.vz);
        let mut v = drops(&mut z, &mut vz, ground);
        let leaf = (z < p.z).then(|| delver_vertical(&self.floor, &self.building.leaves, V(p.x, p.y, p.z), z, p.headroom())).flatten();
        if let Some(held) = leaf {
            v = (p.vz < 0. || p.z - held > SETTLES).then_some((FALLS * DT - p.vz).larger(0.));
            (z, vz) = (held, 0.);
        }
        let ground = leaf.unwrap_or(ground);
        let down = p.z - z;
        let lift = if p.vz == 0. { SETTLES } else { 0. };
        let reach = (down + lift).smaller(p.z - ground);
        let (x, y) = if lift > 0. { (p.x, p.y) } else { (p.px, p.py) };
        let cap = [V(x, y, p.z + lift), V(p.x, p.y, p.z - reach)];
        if down > 0. && p.z > ground && let Some((i, met)) = self.player_bearing(cap) {
            let held = cap[0].lerp(cap[1], met.time).2;
            if held > ground {
                let p = &mut self.player;
                let speed = if p.vz < 0. { -(p.vz - FALLS * DT) } else { 0. };
                (p.z, p.vz, p.stood) = (held, 0., (p.x, p.y));
                let felt = cushioned_by_body(speed);
                if felt == 0. && self.time >= self.sim.reels_until { p.sent_by_friend = false; }
                if speed > FEELS_IT {
                    let weight = self.player_heft();
                    let mut m = self.mobs.remove(i);
                    self.mob_takes_descent(&mut m, met, speed, weight);
                    self.mobs.insert(i, m);
                }
                if felt > 0. { self.player_lands(felt); }
                return;
            }
        }
        let p = &mut self.player;
        (p.z, p.vz) = (z, vz);
        if p.vz != 0. && self.floor.tall { (p.x, p.y) = off_the_edge(&self.floor, (p.x, p.y, p.z), PLAYER_R, &self.sim.walk); }
        p.stood = (p.x, p.y);
        let Some(v) = v else {
            if p.vz == 0. && self.time >= self.sim.reels_until { p.sent_by_friend = false; }
            return;
        };
        if leaf.is_none() { self.deck_struck(self.player_place(), self.player_heft(), v); }
        self.player_lands(self.lands_at(self.player.x, self.player.y, v));
    }

    fn player_lands(&mut self, felt: f32) {
        let p = &mut self.player;
        let friend = std::mem::take(&mut p.sent_by_friend);
        let (x, y) = p.stood;
        self.emit(Ev::Land, x, y, felt);
        self.noise(x, y, (felt * LOUD).smaller(noise::SMASH), true);
        let (stagger, hearts) = blow_of_fall(felt);
        self.sim.reels_until = self.time + stagger;
        let lost = hearts_lost(hearts).smaller(self.player.lives - i32::from(friend));
        if lost > 0 { self.falls_hard(lost); }
    }

    /// From the feet up: a blow that comes from above, or the ground.
    fn mob_struck_down(&mut self, m: &mut Mob, speed: f32, from: Option<(V, V)>) {
        let (stagger, hearts) = blow_of_fall(speed);
        if stagger <= 0. && hearts <= 0. { return; }
        let harm = harm_done(hearts);
        if harm > 0 {
            let (eye, dir) = from.map_or((V(m.x, m.y, 0.05), V(0., 0., 1.)), |(at, n)| (at - V(0., 0., m.z), n));
            self.wound(m, harm, m.face, 0., Cut::Ball { eye, dir });
        }
        if m.mode != Mode::Dead && m.fightable() && m.kind != MobKind::Crown && m.mode != Mode::Sleep { m.reel(stagger.larger(if harm > 0 { 0.4 } else { 0. })); }
    }

    /// Whoever is lowest first, so somebody riding on another can fall as soon as what carries them falls.
    pub(crate) fn mob_falls_all(&mut self, mobs: &mut [Mob]) {
        if !self.floor.tall {
            for i in 0..mobs.len() { self.mob_falls(mobs, i); }
            return;
        }
        for i in lower_first(mobs) { self.mob_falls(mobs, i); }
    }

    fn mob_falls(&mut self, mobs: &mut [Mob], i: usize) {
        let m = &mut mobs[i];
        m.pz = m.z;
        // A body already in the air cannot step up through a deck.
        let feet = if m.falling() { m.z - CLIMB } else { m.z };
        let ground = self.floor.bears_with(m.x, m.y, feet, m.girth());
        // A bat already chose its altitude against the stone. A change of ground must not carry it through the roof.
        if m.kind == MobKind::Bats && m.v >= 1. && !m.gone {
            m.h += m.z - ground;
            (m.z, m.vz, m.stood) = (ground, 0., (m.x, m.y));
            return;
        }
        if !self.floor.tall || (m.x - m.stood.0).hypotenuse(m.y - m.stood.1) > SET_DOWN { (m.z, m.vz, m.stood) = (ground, 0., (m.x, m.y)); return; }
        m.stood = (m.x, m.y);
        if m.gone { (m.z, m.vz) = (ground, 0.); return; }
        if m.flies() {
            let wants = m.z + (ground - m.z) * (SOARS * DT).smaller(1.);
            let fit = self.fit_body_height(m, wants);
            self.set_body_height(m, fit.z);
            m.vz = 0.;
            return;
        }
        if m.z < ground { (m.z, m.vz) = (ground, 0.); return; }
        let (mut z, mut vz) = (m.z, m.vz);
        let v = drops(&mut z, &mut vz, ground);
        let fit = self.fit_body_height(m, z);
        let down = m.z - z;
        let lift = if m.vz == 0. { SETTLES } else { 0. };
        // A body at rest can settle as the pose beneath it rises or lowers a little.
        let reach = (down + lift).smaller(m.z - ground);
        if m.fightable() && m.z > ground && down > 0. {
            let body = self.crowd_support(mobs, i, lift, reach, &[]);
            let delver = self.delver_bearing(&mobs[i], lift, reach).map(|(seat, met)| (Bearing::Delver(seat), met));
            let first = body.into_iter().chain(delver).min_by(|(_, a), (_, b)| a.time.against(&b.time));
            if let Some((bearing, met)) = first {
                let m = &mut mobs[i];
                let held = m.z + lift - (reach + lift) * met.time;
                if held > fit.z {
                    let rests = self.fit_body_height(m, held);
                    if rests.z == held {
                        let speed = (FALLS * DT - m.vz).larger(0.);
                        self.set_body_height(m, held);
                        m.vz = 0.;
                        if speed > FEELS_IT { self.mob_lands_on(mobs, i, bearing, met, speed); }
                        return;
                    }
                }
            }
        }
        let m = &mut mobs[i];
        let speed = (FALLS * DT - m.vz).larger(0.);
        self.set_body_height(m, fit.z);
        if z != fit.z {
            // An underside cancels ascent, while only an upward face can bear a body.
            let bearing = fit.hit.filter(|h| h.normal.2 >= BEARS_UP);
            m.vz = if down < 0. || bearing.is_some() { 0. } else { -speed };
            if let Some(h) = bearing.filter(|_| down > 0. && speed > FALLS * DT) {
                let speed = speed * h.normal.2;
                if let Surface::Deck(deck) = h.surface { self.deck_struck(self.floor.tiles.len() + deck, m.heft(), speed); }
                if speed > FEELS_IT { self.mob_meets_ground(m, h.at.0, h.at.1, speed, Some(h)); }
            }
            return;
        }
        m.vz = vz;
        if m.vz != 0. && !m.rooted() {
            let (x, y) = off_the_edge(&self.floor, (m.x, m.y, m.z), 0.3, &self.sim.walk);
            if (x, y) != (m.x, m.y) {
                let before = self.records_vertical().then(|| m.clone());
                self.slide_mob_body(m, x - m.x, y - m.y, 0.3, false);
                if let Some(before) = before.filter(|b| (b.x, b.y) != (m.x, m.y)) { self.notes_vertical_move(&before, m); }
            }
            m.stood = (m.x, m.y);
        }
        let Some(v) = v else { return };
        self.deck_struck(self.mob_place(m), m.heft(), v);
        let felt = self.lands_at(m.x, m.y, v);
        self.mob_meets_ground(m, m.x, m.y, felt, None);
    }

    fn set_body_height(&mut self, m: &mut Mob, z: f32) {
        if m.z == z { return; }
        let before = self.records_vertical().then(|| m.clone());
        m.z = z;
        if let Some(before) = before { self.notes_vertical_move(&before, m); }
    }

    fn mob_meets_ground(&mut self, m: &mut Mob, x: f32, y: f32, felt: f32, hit: Option<BodyContact>) {
        self.emit(Ev::Land, x, y, felt);
        self.noise(x, y, (felt * LOUD).smaller(noise::SMASH), false);
        if m.mode != Mode::Dead { self.mob_struck_down(m, felt, hit.map(|h| (h.at, h.normal))); }
    }

    /// The body stops the fall above the stones. It takes the blow where it was met.
    fn mob_lands_on(&mut self, mobs: &mut [Mob], i: usize, bearing: Bearing, met: Meeting, speed: f32) {
        let across = speed * -met.n.2;
        let weigh = mobs[i].heft();
        match bearing {
            Bearing::Alive(j) => self.mob_takes_descent(&mut mobs[j], met, speed, weigh),
            Bearing::Delver(seat) => self.by(seat, |w| {
                let takes = crate::kick::shares(across, weigh, w.player_heft()).0;
                let (stagger, hearts) = blow_of_fall(takes);
                if stagger > 0. { w.sim.reels_until = w.sim.reels_until.larger(w.time + stagger); }
                if hearts > 0. { w.hurt("something that fell on you", met.at.0, met.at.1); }
            }),
            Bearing::Rest(j) => {
                let body = &mut self.lost[j];
                let Some(l) = &mut body.limp else { return };
                let (takes, _) = crate::kick::shares(across, weigh, l.mass());
                if takes > FEELS_IT {
                    let base = self.floor.ground_at(body.at.0, body.at.1);
                    l.struck(met.at - V(0., 0., base), met.n * (l.mass() * takes));
                    (l.still, body.rests, body.t) = (0., false, 0.);
                }
            }
        }
        let m = &mut mobs[i];
        let felt = cushioned_by_body(speed);
        if felt == 0. { return; }
        self.emit(Ev::Land, m.x, m.y, felt);
        self.noise(m.x, m.y, (felt * LOUD).smaller(noise::SMASH), false);
        self.mob_struck_down(m, felt, Some((met.at, met.n * -1.)));
    }

    fn mob_takes_descent(&mut self, m: &mut Mob, met: Meeting, speed: f32, weight: f32) {
        let takes = crate::kick::shares(speed * -met.n.2, weight, crate::kick::unmoved(m)).0;
        self.mob_struck_down(m, takes, Some((met.at, met.n)));
        if takes > FEELS_IT && let Some(l) = &mut m.limp {
            l.struck(met.at - V(0., 0., m.z), met.n * (l.mass() * takes));
        }
    }
}

/// The weight that lands on a yielding body reaches a stop over some distance.
fn cushioned_by_body(speed: f32) -> f32 { (speed * speed - 2. * FALLS * BODY_TAKES).larger(0.).sqrt() }
