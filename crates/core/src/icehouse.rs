//! Sleepers and things in blocks of ice, on a skin of ice over water. The blocks are what is cold: while they stand the tarn beside
//! them stays frozen, and whoever is in one is out of the world, asleep where nothing reaches. Broken or melted, a block lets go.
//! The ice over the tarn is a pool like any other; here is what it bears. Sound ice bears the player at any pace, and hardly anybody
//! who weighs more; as it warms, or goes, it bears less, creaks, and gives.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Cut, Grain};
use crate::made::Made;
use crate::map::{MobKind, ThingKind, Tile};
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::icehouse::*;
use crate::tuning::wet::CELLS;
use gem_matter::bank::sears;
use gem_matter::{Act, Part, Stuff, V, laws::cracks_in, plan, pose, yaw};

/// A block that stands. `warm`: degrees; it lets go above nothing. `hit`: it has been struck, and so did not go all at once.
#[derive(Clone, Copy)]
struct Block { thing: usize, x: f32, y: f32, room: usize, warm: f32, hit: bool }
crate::pack::pack!(Block { thing, x, y, room, warm, hit });
/// Somebody on the ice: 0 is the player, or else who. How far it has given under them, to 1, and what they weigh.
#[derive(Clone, Copy)]
struct Tread { who: u32, weight: f32, gives: f32, creaked: bool }
crate::pack::pack!(Tread { who, weight, gives, creaked });
/// Somebody the cold is still in, and until when it makes them slow, and brittle.
#[derive(Clone, Copy)]
struct Chill { who: u32, slow: f32, brittle: f32 }
crate::pack::pack!(Chill { who, slow, brittle });
#[derive(Clone, Copy, PartialEq)]
enum How { /// All of the block at once, and whoever is in it takes what is over.
    Blast, Broken, Melted }
crate::pack::pack_enum!(How { Blast, Broken, Melted });

#[derive(Clone, Default)]
pub struct Ice { /// Rooms with a tarn that has a bottom one can fall to.
    rooms: Vec<usize>, blocks: Vec<Block>, sunk: Vec<usize>, treads: Vec<Tread>, chills: Vec<Chill>, /// Things whose ice has gone, for the next `step`: whoever breaks one may have the creatures in hand.
    loose: Vec<(usize, How)>, /// How many things there were when they were last looked over.
    seen: usize, told: bool }
crate::pack::pack!(Ice { rooms, blocks, sunk, treads, chills, loose, seen, told });
impl Ice {
    pub(crate) fn sane(&self, f: &crate::map::Floor) -> bool {
        let kind = |i: usize, k| f.things.get(i).is_some_and(|t| t.kind == k);
        self.rooms.iter().all(|&r| r < f.rooms.len()) && self.seen <= f.things.len()
            && self.blocks.iter().all(|b| b.room < f.rooms.len() && kind(b.thing, ThingKind::Icefast) && b.warm.is_finite() && b.x.is_finite() && b.y.is_finite())
            && self.sunk.iter().all(|&i| kind(i, ThingKind::Sunk)) && self.loose.iter().all(|&(i, _)| kind(i, ThingKind::Icefast))
            && self.treads.iter().all(|t| (0. ..1.).contains(&t.gives) && t.weight.is_finite() && t.weight >= 0.)
            && self.chills.iter().all(|c| c.slow.is_finite() && c.brittle.is_finite())
    }
    pub(crate) fn told(&self) -> Vec<f32> {
        let blocks = self.blocks.iter().flat_map(|b| [b.thing as f32, b.warm, b.hit as u8 as f32]);
        blocks.chain(self.treads.iter().flat_map(|t| [t.who as f32, t.gives])).chain(self.chills.iter().flat_map(|c| [c.who as f32, c.slow, c.brittle])).collect()
    }
}

/// Reserve the sleepers before the roaming pair is chosen.
pub(crate) fn settle(w: &mut World) {
    w.icehouse = Ice { rooms: w.floor.made.iter().filter(|m| m.what == Made::Icehouse).map(|m| m.room).collect(), ..Default::default() };
    w.icehouse_look();
    for b in w.icehouse.blocks.clone() {
        if w.floor.things[b.thing].n == 0 { continue; }
        // The least protected freeze first. Leave the armoured guards on watch if there is room.
        let sleeper = w.mobs.iter().filter(|m| m.room == b.room as i32 && !m.gone && m.kind == MobKind::Bonehand && m.mode == Mode::Sleep).min_by_key(|m| (m.clad, m.id)).map(|m| m.id);
        w.icehouse_shut(b, |m| Some(m.id) == sleeper);
    }
}

pub(crate) fn lay(w: &mut World) {
    for r in w.icehouse.rooms.clone() {
        let Some(mid) = w.floor.things.iter().find(|t| t.room == r && t.kind == ThingKind::Sunk).map(|t| (t.x, t.y)) else { continue };
        let f = &w.floor;
        // What stands here and burns is not alight yet as far as `about` knows.
        let cold = |x: f32, y: f32| w.about(x, y) < -SOUND && !f.things.iter().any(|l| (crate::map::is_alight(l) || l.kind == ThingKind::Forge && l.on) && (l.x - x).hypotenuse(l.y - y) < crate::tuning::heat::THAWS);
        let mut tarn: Vec<(f32, f32, f32)> = (0..f.tiles.len()).filter(|&i| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Water).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).map(|(x, y)| ((x - mid.0).hypotenuse(y - mid.1), x, y)).filter(|t| t.0 < 4.7 && cold(t.1, t.2) && f.doors.iter().all(|d| { let c = d.center(); (c.0 - t.1).hypotenuse(c.1 - t.2) > TARN_DOOR })).collect();
        tarn.sort_by(|a, b| a.0.against(&b.0));
        for (_, x, y) in tarn.into_iter().take(TARN.1) { for (cx, cy) in cells(x, y) { w.pools.skin_over(cx, cy, Stuff::Ice); } }
    }
}
/// The middles of the cells of a tile.
fn cells(x: f32, y: f32) -> impl Iterator<Item = (f32, f32)> { let k = 1. / CELLS as f32; (0..CELLS * CELLS).map(move |c| (x.floor() + ((c % CELLS) as f32 + 0.5) * k, y.floor() + ((c / CELLS) as f32 + 0.5) * k)) }

pub(crate) fn broke(w: &mut World, i: usize) {
    if w.floor.things[i].kind != ThingKind::Icefast { return; }
    let ice = &mut w.icehouse;
    let hit = ice.blocks.iter().position(|b| b.thing == i).is_some_and(|k| ice.blocks.swap_remove(k).hit);
    ice.loose.push((i, if hit { How::Broken } else { How::Blast }));
}
pub(crate) fn struck(w: &mut World, i: usize) {
    if w.floor.things[i].kind != ThingKind::Icefast { return; }
    let hot = w.player.weapon.info().balls == 0 && w.blade_sears();
    if let Some(b) = w.icehouse.blocks.iter_mut().find(|b| b.thing == i) { b.hit = true; if hot { b.warm += BLADE_WARMS; } }
}
pub(crate) fn air(w: &World, x: f32, y: f32) -> f32 {
    let ice = &w.icehouse;
    if ice.blocks.is_empty() { return 0. }
    let r = w.floor.room_of(x, y);
    -COLD * ice.blocks.iter().filter(|b| b.room as i32 == r).map(|b| 1. - (b.x - x).hypotenuse(b.y - y) / COLD_FAR).fold(0., Alike::larger)
}

pub(crate) fn step(w: &mut World) {
    if w.floor.things.len() != w.icehouse.seen { w.icehouse_look(); }
    if w.icehouse.rooms.is_empty() && w.icehouse.blocks.is_empty() && w.icehouse.loose.is_empty() && w.icehouse.chills.is_empty() { return; }
    let time = w.time;
    let ice = &mut w.icehouse;
    if !ice.chills.is_empty() { ice.chills.retain(|c| c.slow.larger(c.brittle) > time); }
    if w.sim.beat.is_multiple_of(EVERY) { w.icehouse_warms(); }
    for (i, how) in std::mem::take(&mut w.icehouse.loose) { w.icehouse_lets_go(i, how); }
    if !w.icehouse.rooms.is_empty() { w.icehouse_treads(); }
}

impl World {
    /// Whether this one is in a block of ice.
    pub fn icehouse_held(&self, id: u32) -> bool { self.icehouse.blocks.iter().any(|b| { let t = &self.floor.things[b.thing]; !t.gone && t.n == id as i32 + 1 }) }
    pub(crate) fn icehouse_brittle(&self, id: u32) -> bool { self.icehouse.chills.iter().any(|c| c.who == id && c.brittle > self.time) }
    /// How much of its pace the cold leaves it.
    pub(crate) fn icehouse_pace(&self, id: u32) -> f32 { if self.icehouse.chills.iter().any(|c| c.who == id && c.slow > self.time) { PACE } else { 1. } }

    /// Finds the blocks and what lies under the ice, whoever put them there.
    pub(crate) fn icehouse_look(&mut self) {
        let was = std::mem::take(&mut self.icehouse.blocks);
        let all = |k: ThingKind| self.floor.things.iter().enumerate().filter(move |(_, t)| t.kind == k && !t.gone);
        let comes = Stuff::Ice.row().warmth.comes;
        let blocks = all(ThingKind::Icefast).map(|(i, t)| was.iter().find(|b| b.thing == i).copied().unwrap_or(Block { thing: i, x: t.x, y: t.y, room: t.room, warm: comes, hit: false })).collect();
        let sunk = all(ThingKind::Sunk).map(|t| t.0).collect();
        let ice = &mut self.icehouse;
        (ice.blocks, ice.sunk, ice.seen) = (blocks, sunk, self.floor.things.len());
    }
    /// Puts whoever `is` the one into a block, or says that nobody is in it.
    fn icehouse_shut(&mut self, b: Block, is: impl Fn(&Mob) -> bool) {
        let ground = self.floor.ground_at(b.x, b.y);
        let n = match self.mobs.iter_mut().find(|m| is(m)) {
            Some(m) => { (m.z, m.pz, m.stood) = (ground, ground, (b.x, b.y)); (m.gone, m.x, m.y, m.px, m.py, m.room) = (true, b.x, b.y, b.x, b.y, b.room as i32); m.id as i32 + 1 }
            None => 0,
        };
        self.floor.things[b.thing].n = n;
    }
    /// Whoever was taken off the floor is in no block of it any more.
    pub(crate) fn icehouse_emptied(&mut self) {
        let mobs = &self.mobs;
        for t in self.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Icefast) {
            if !mobs.iter().any(|m| m.id as i32 + 1 == t.n) { t.n = 0; }
        }
    }
    /// Scene import assigns fresh ids. Bind by position before anybody can hear a noise.
    pub(crate) fn icehouse_read(&mut self) {
        self.icehouse_look();
        for b in self.icehouse.blocks.clone() {
            if self.floor.things[b.thing].n != 0 { self.icehouse_shut(b, |m| !m.gone && m.mode == Mode::Sleep && (m.x - b.x).hypotenuse(m.y - b.y) < 0.4); }
        }
    }
    fn icehouse_near(&self, room: usize, x: f32, y: f32) -> bool { self.floor.rooms[room].visited && (self.anybody(|p| p.room == room as i32 || (p.x - x).hypotenuse(p.y - y) < NEAR)) }

    /// Blocks take the warmth that is about them, and what lay under ice that is gone can be had.
    fn icehouse_warms(&mut self) {
        let takes = Stuff::Ice.row().warmth.takes * EVERY as f32 * DT;
        for k in (0..self.icehouse.blocks.len()).rev() {
            let b = self.icehouse.blocks[k];
            if self.floor.things[b.thing].gone { self.icehouse.blocks.swap_remove(k); continue; }
            if !self.icehouse_near(b.room, b.x, b.y) { continue; }
            // Who it names may be gone, or have been set down here anew under another number.
            let n = self.floor.things[b.thing].n;
            if n != 0 && !self.mobs.iter().any(|m| m.gone && m.id as i32 + 1 == n) { self.icehouse_shut(b, |m| !m.gone && m.mode == Mode::Sleep && (m.x - b.x).hypotenuse(m.y - b.y) < 0.4); }
            let slag = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| self.pools.at(b.x + d.0 * 0.6, b.y + d.1 * 0.6).is_some_and(|p| sears(p.0)));
            let to = self.about(b.x, b.y) + if slag { crate::tuning::heat::HEARTH / 3. } else { 0. };
            let warm = b.warm + (to.larger(Stuff::Ice.row().warmth.comes) - b.warm) * takes;
            self.icehouse.blocks[k].warm = warm;
            // It runs before it goes.
            if to > 0. {
                let a = self.rng().between(0., std::f32::consts::TAU);
                let (x, y) = (b.x + a.cosine() * 0.52, b.y + a.sine() * 0.52);
                if self.floor.tile(x, y).open() && self.floor.flags[self.floor.idx(x, y)] & crate::map::OPAQUE == 0 { self.free(Grain::dust(x, y, 0.9, (0., 0., 0.), Stuff::Water, Stuff::Water.row().flow.map_or([0; 3], |f| f.rgb))); }
            }
            if warm <= 0. { continue; }
            self.icehouse.blocks.swap_remove(k);
            self.floor.things[b.thing].gone = true;
            self.unblock(b.x, b.y);
            self.came(Stuff::Ice, Stuff::Ember, b.x, b.y);
            self.icehouse.loose.push((b.thing, How::Melted));
        }
        for k in (0..self.icehouse.sunk.len()).rev() {
            let i = self.icehouse.sunk[k];
            let (x, y, room, gone) = { let t = &self.floor.things[i]; (t.x, t.y, t.room, t.gone) };
            if gone { self.icehouse.sunk.swap_remove(k); continue; }
            if !self.icehouse_near(room, x, y) { continue; }
            // It is only something lying there now, to be reached for from the edge or waded to.
            if self.pools.at(x, y).is_none() { let t = &mut self.floor.things[i]; (t.kind, t.state) = (ThingKind::Drop, 1); self.icehouse.sunk.swap_remove(k); }
            else if !self.icehouse.told && self.anybody(|p| (p.x - x).hypotenuse(p.y - y) < 2.4) { self.icehouse.told = true; self.say("There is something under the ice."); }
        }
    }

    /// The ice round a thing has gone. Somebody broken out is up at once, cold through, and brittle; somebody the warmth let go
    /// is only stiff with it, and stands in the water that held them.
    fn icehouse_lets_go(&mut self, i: usize, how: How) {
        let (x, y, room, n, full) = { let t = &mut self.floor.things[i]; (t.x, t.y, t.room, std::mem::take(&mut t.n), std::mem::take(&mut t.on)) };
        self.emit(Ev::Thawed, x, y, (how == How::Melted) as u8 as f32);
        if how == How::Melted { self.pour(Stuff::Water, x, y, MELTS_TO); }
        if full { self.floor.add_thing(ThingKind::Charges, x, y, room).n = 2; }
        let mut mobs = std::mem::take(&mut self.mobs);
        if let Some(m) = mobs.iter_mut().find(|m| m.gone && m.id as i32 + 1 == n) {
            // Other bodies can push against the block. The sleeper comes out at its foot.
            let z = self.floor.ground_at(x, y);
            (m.x, m.y, m.px, m.py, m.z, m.pz, m.stood) = (x, y, x, y, z, z, (x, y));
            m.gone = false;
            m.face = (self.player.y - y).arctangent2(self.player.x - x);
            m.set(Mode::Rise);
            self.emit(Ev::BoneRise, x, y, 0.);
            let (slow, brittle) = if how == How::Melted { (SLOW, 0.) } else { (0., BRITTLE) };
            self.icehouse_chills(m, slow, brittle);
            if how == How::Blast { let a = m.face + std::f32::consts::PI; self.wound(m, BLAST, a, 0.2, Cut::Ball { eye: V(x, y, 0.8), dir: V(a.cosine(), a.sine(), 0.) }); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    fn icehouse_chills(&mut self, m: &mut Mob, slow: f32, brittle: f32) {
        let time = self.time;
        let chills = &mut self.icehouse.chills;
        chills.retain(|c| c.who != m.id);
        chills.push(Chill { who: m.id, slow: time + slow, brittle: time + brittle });
        // What goes brittle when it is quenched does so for this too.
        if brittle <= 0. || !crate::ether::parts(m.kind) || m.armour() <= 0. { return; }
        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
        for i in 0..m.body.skin.len() { let s = m.body.skin[i]; if s.held && s.heat == 0 && cracks_in(s.stuff) { m.body.warms(i, 0, crate::tuning::heat::BRITTLE); } }
    }

    /// What the ice at a point bears: how much of the tile there is ice, and how cold that is. None where there is no ice over a tarn.
    fn icehouse_bears(&self, x: f32, y: f32) -> Option<f32> {
        let ice = |x: f32, y: f32| self.pools.place(self.pools.cell(x, y)).map(|i| self.pools.cells[i]).filter(|c| c.stuff.row().warmth.melts.is_some());
        if self.floor.tile(x, y) != Tile::Water || !self.icehouse.rooms.contains(&(self.floor.room_of(x, y).max(0) as usize)) { return None; }
        ice(x, y)?;
        Some(cells(x, y).filter_map(|(x, y)| ice(x, y)).map(|c| (-c.warm / SOUND).clamp(0., 1.)).sum::<f32>() / (CELLS * CELLS) as f32)
    }
    /// Everybody with a foot on the tarn.
    fn icehouse_treads(&mut self) {
        let near = |w: &World, r: usize| { let m = &w.floor.rooms[r]; w.icehouse_near(r, m.x as f32 + m.w as f32 / 2., m.y as f32 + m.h as f32 / 2.) };
        if !self.icehouse.rooms.iter().any(|&r| near(self, r)) { return; }
        let mut feet: Vec<(u32, f32, f32, f32)> = self.everybody().map(|(k, p)| (seat(k), p.x, p.y, p.vx.hypotenuse(p.vy))).collect();
        feet.extend(self.mobs.iter().filter(|m| m.grounded() && m.h < 0.4).map(|m| (m.id, m.x, m.y, (m.x - m.px).hypotenuse(m.y - m.py) / DT)));
        let mut treads = std::mem::take(&mut self.icehouse.treads);
        treads.retain(|t| feet.iter().any(|f| f.0 == t.who));
        for (who, x, y, speed) in feet {
            let (bears, k) = (self.icehouse_bears(x, y), treads.iter().position(|t| t.who == who));
            let Some(bears) = bears else {
                if let Some(k) = k { treads[k].gives -= MENDS * DT; if treads[k].gives <= 0. { treads.swap_remove(k); } }
                continue;
            };
            let k = k.unwrap_or_else(|| { treads.push(Tread { who, weight: self.icehouse_weighs(who), gives: 0., creaked: false }); treads.len() - 1 });
            let t = &mut treads[k];
            let over = t.weight * (STANDS + (1. - STANDS) * speed / crate::tuning::WALK) - bears;
            let most = if seated(who).is_some() { YIELDS_MOST.0 } else { YIELDS_MOST.1 };
            t.gives = (t.gives + if over > 0. { (over * YIELDS).smaller(most) } else { -MENDS } * DT).larger(0.);
            if t.gives == 0. { t.creaked = false; }
            if t.gives > CREAKS && !t.creaked { t.creaked = true; self.emit(Ev::IceGives, x, y, 0.); }
            if t.gives < 1. { continue; }
            treads.swap_remove(k);
            self.icehouse_through(who, x, y);
        }
        self.icehouse.treads = treads;
    }
    fn icehouse_weighs(&self, who: u32) -> f32 {
        if let Some(k) = seated(who) { return PLAYER * (1. + PLATES * self.seat(k).gear.armour()); }
        let Some(m) = self.mobs.iter().find(|m| m.id == who) else { return 0. };
        let grains: f32 = if m.body.skin.is_empty() { plan(m.figure()).slots.iter().map(|s| s.stuff.weighs()).sum() } else { m.body.skin.iter().filter(|s| s.held).map(|s| s.stuff.weighs()).sum() };
        grains / GRAINS
    }
    /// Through it, into water that comes to the chest: cold, and long about getting out, and no worse.
    fn icehouse_through(&mut self, who: u32, x: f32, y: f32) {
        self.shatter(x, y, HOLE);
        self.emit(Ev::IceGives, x, y, 1.);
        if let Some(k) = seated(who) {
            self.each_of(1 << k, |w| {
                let p = &mut w.player;
                (p.vx, p.vy, p.blade_lit_until) = (0., 0., 0.);
                p.mire_until = p.mire_until.larger(w.time + CHILLED);
                w.say("The ice lets you through. It is not deep, only cold.");
            });
            return;
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        if let Some(m) = mobs.iter_mut().find(|m| m.id == who) { m.reel(FLOUNDERS); self.icehouse_chills(m, FLOUNDERS + CHILLED, 0.); }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
}

/// Under what number whoever sits there treads the ice: no creature has one of them.
fn seat(k: usize) -> u32 { if k == 0 { 0 } else { u32::MAX - k as u32 } }
fn seated(who: u32) -> Option<usize> { (0..crate::party::PARTY_MAX).find(|k| seat(*k) == who) }

impl Mob {
    /// How it stands in the ice: as it was when that came.
    pub fn icehouse_stands(&self, out: &mut Vec<Part>) {
        let (act, t) = [(Act::Idle, 0.5), (Act::Idle, 0.), (Act::Stagger, 0.4)][self.id as usize % 3];
        let turn = yaw(self.face);
        pose(self.figure(), act, t, out);
        for p in out { let at = turn.go(p.at); *p = Part { at: at + V(self.x, self.y, 0.), turn: turn.then(p.turn) }; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A floor is laid the same whatever burnt on the one before it, wherever that was.
    #[test]
    fn the_last_floor_warms_nothing_on_this_one() {
        for seed in [5, 100, 300] {
            let mut w = World::lab_room(seed, Made::Icehouse);
            let frozen = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Ice).map(|c| c.at).collect::<Vec<_>>();
            // Opening installs the pipework. Start both runs from the same uninstalled floor.
            let f = crate::map::Floor::generate(w.floor.seed, w.depth, crate::map::Options::default());
            w.lights.clear();
            w.open(f.clone());
            let was = frozen(&w);
            assert!(!was.is_empty(), "seed {seed}: there is a tarn");
            w.lights = was.iter().map(|at| w.pools.spot(*at)).map(|(x, y)| Light { x, y, h: 1., radius: 5., kind: LightKind::Torch }).collect();
            w.open(f);
            assert_eq!(frozen(&w), was, "seed {seed}");
        }
    }
}
