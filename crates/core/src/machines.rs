//! Machines, put together from parts that each keep one law. A plate goes down under what stands or lies on it, and comes up when
//! that is gone. A chain hands on a pull for as long as every link of it is whole. A bow is drawn by a weight that goes down, and only
//! so far as there is any way left for it; its latch catches when nothing pulls at it, and lets go when something does. A dart lies in
//! the bow or does not. So a machine goes off once for each time it is set off, by whoever or whatever does it; it is jammed by
//! holding its plate down, or by cutting its chain; it runs out; and it can be emptied, filled, wound up and set off by hand.
//!
//! A lever pulls for as long as it is down, and a pan (`cages`) as hard as what lies on it.
//! A frame of spikes is thrown up by a weight at the other end of its chain, and sinks again by what it weighs itself. What it pulls may be a bow as well, or a gate (`store`), which is up while something holds it up.
//!
//! What pulls knows what it pulls: `n` of a plate, of a lever and of a tile of chain is two more than the next part, so that chains can meet and more
//! than one plate let the same bow go. 0 is nothing, and 1 a plate with its wire taken out. The weight of a bow comes right after it in
//! `floor.things`.
//!
//! Of a bow: `n` is one more than the plate that pulled it last, or 0 if a hand did; `state` as below; `t` how far it is drawn, and past 1
//! how long its latch has been slipping; `v` its darts; `on` when it strains at a latch that is held down. Of a weight: `t` is how far down
//! it is. Of a tile of chain: `state` is `DEAD` when it is broken. Of a lever: `state` is 1 when it is down, and `t` how far it is.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::SIDES;
use crate::crumbs::Off;
use crate::ether::Body;
use crate::map::*;
use crate::shards::{weight, whole};
use crate::state::*;
use crate::traps::{DEAD, trodden_by};
use crate::tuning::{DT, machines::*, noise, traps::{DART_ARMS, HEAVY, QUIVER, ROW}};
use gem_matter::{Figure, Stuff, V, Zone, machines::{ARM_LINKS, BOLT_H, LINKS}, plan};
use std::f32::consts::FRAC_PI_2;

/// What a bow is doing. `traps::DEAD` is 3.
pub const SLACK: u8 = 0;
pub const DRAWS: u8 = 1;
pub const READY: u8 = 2;
pub const SLIPS: u8 = 4;

/// What Use says of each part.
const TAKE_DOWN: &str = "Take it off the wall";
const TAKE_OUT: &str = "Take the darts out of it";
pub(crate) const LAY_IN: &str = "Lay a dart in it";
const WIND: &str = "Wind the weight up";
const PULL: &str = "Pull the chain";
const HAUL: &str = "Haul on the chain";
const RING: &str = "Ring the bell";
const LETS_GO: &str = "Let the rope go";
const DOWN: &str = "Pull the lever";
const UP: &str = "Push the lever back";

/// What a tile of chain looks like: it goes straight on, or round a corner, or another comes in from the side.
pub fn made(t: &Thing) -> Figure { [Figure::Line, Figure::LineBend, Figure::LineTee][(t.v as usize).min(2)] }
const TEE: u8 = 2;
/// Which ways a tile of chain goes from its middle.
fn arms(t: &Thing) -> Vec<(i32, i32)> {
    let (a, b) = (t.face.cosine().round() as i32, t.face.sine().round() as i32);
    [(-a, -b), (a, b), (b, -a)].into_iter().enumerate().filter(|(k, _)| match t.v { 0 => *k < 2, 1 => *k != 1, _ => true }).map(|a| a.1).collect()
}
/// Which of the links a place in a tile of chain belongs to. None for the groove it lies in, and for the pin.
fn links(f: Figure) -> &'static [Option<u8>] {
    static ALL: [std::sync::OnceLock<Vec<Option<u8>>>; 3] = [const { std::sync::OnceLock::new() }; 3];
    ALL[match f { Figure::Line => 0, Figure::LineBend => 1, _ => 2 }].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        plan(f).slots.iter().map(|s| {
            let q = parts[s.part as usize].put(s.at);
            // As it is built: along y, and at a corner from there to x. Everything built facing y is turned to face x.
            let (x, y) = (-q.1, q.0);
            // What comes in from the side has links of its own.
            let arm = f == Figure::LineTee && x > 0.05;
            let along = if f != Figure::LineBend || y < -0.06 { y } else { x };
            (q.2 > GROOVE && s.stuff == Stuff::Iron).then(|| if arm { LINKS + ((x * LINKS as f32) as usize).smaller(ARM_LINKS - 1) } else { (((along + 0.5) * LINKS as f32).larger(0.) as usize).smaller(LINKS - 1) } as u8)
        }).collect()
    })
}
/// Whether a tile of chain still hands on a pull: every link of it is there, or enough of it.
pub fn holds(f: Figure, b: &Body) -> bool {
    if b.skin.is_empty() { return true; }
    let (mut left, mut all) = ([0; LINKS + ARM_LINKS], [0; LINKS + ARM_LINKS]);
    for (s, l) in b.skin.iter().zip(links(f)) { if let Some(l) = l { all[*l as usize] += 1; left[*l as usize] += s.held as i32; } }
    left.iter().zip(all).all(|(n, all)| *n as f32 >= all as f32 * LINK)
}
/// How far a bow is drawn, 0 to 1.
pub fn drawn(t: &Thing) -> f32 { t.t.clamp(0., 1.) }

/// Where a bow hangs: which of the `SIDES` it shoots towards, the tile before it, which it is if there is one already, and the tiles that
/// the chain to it goes over.
struct Stand { side: usize, end: (f32, f32), bow: Option<usize>, chain: Vec<(f32, f32)> }
/// One step from a place towards another in the same row.
fn way(a: (f32, f32), b: (f32, f32)) -> (f32, f32) { let (x, y) = (b.0 - a.0, b.1 - a.1); if x.abs() > y.abs() { (x.signum(), 0.) } else { (0., y.signum()) } }
/// The shortest way over bare floor from one tile to any of others, straight on at first if there is a choice. Without the tile it starts in.
/// It may go to a tile that is not bare: that is where it comes in at another chain.
fn chain_over(f: &Floor, bare: &[bool], from: usize, to: &[usize], first: (i32, i32)) -> Option<Vec<(f32, f32)>> {
    let mut came: gem_matter::same::Found<usize, usize> = [(from, from)].into();
    let mut q = std::collections::VecDeque::from([(from, 0)]);
    let mut ways = [first, (first.1, first.0), (-first.1, -first.0), (-first.0, -first.1)];
    ways.sort_by_key(|w| *w != first);
    let mut end = None;
    while let Some((i, n)) = q.pop_front() {
        if i != from && to.contains(&i) { end = Some(i); break; }
        if n >= CHAIN { continue; }
        for w in ways { let j = (i as i32 + w.0 + w.1 * f.w) as usize; if (bare[j] || to.contains(&j)) && !came.contains_key(&j) { came.insert(j, i); q.push_back((j, n + 1)); } }
    }
    let mut out = vec![];
    let mut i = end?;
    while i != from { out.push(((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)); i = *came.get(&i)?; }
    out.reverse();
    Some(out)
}

impl World {
    // ------------------------------------------------------------ how they are put together
    /// A bow for every plate that was laid without one. A plate that no wall can shoot at is moved a step or two, to where one can; and if
    /// there is no such place it goes, for nothing on a floor only looks like a trap.
    /// `off` is what came off the walls, as it was found out for the crumbs that lie there by now.
    pub(crate) fn machines_lay(&mut self, mut off: Off) {
        let mut dice = crate::rng::Rng::named(self.floor.seed, &format!("plates{}", self.floor.depth));
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            let was = (t.x, t.y);
            if t.kind != ThingKind::Dart || t.gone || t.n > 1 { continue; }
            if dice.chance(crate::tuning::blades::SHARE) && self.blade_for(i) { continue; }
            if dice.chance(crate::tuning::pipes::SHARE) { let of = if dice.chance(crate::tuning::pipes::OILY) { Stuff::Oil } else { Stuff::Water }; if self.pipe_for(i, of) { continue; } }
            if self.machine_for(i) { continue; }
            self.floor.things[i].gone = true;
            let Some(to) = self.plate_moves(was).or_else(|| self.lamp_near(was)) else {
                // Where nothing can come of it for whoever treads on it, somebody is told.
                self.floor.things[i].gone = !self.chime_for(i);
                continue;
            };
            let room = self.floor.room_of(to.0, to.1).max(0) as usize;
            let t = &mut self.floor.things[i];
            (t.x, t.y, t.room) = (to.0, to.1, room);
            self.floor.things[i].gone = !(self.machine_for(i) || self.chime_for(i));
        }
        self.frames_lay();
        self.levers_lay();
        self.load_bows();
        self.grates_lay();
        self.hatches_lay();
        self.carts_lay();
        // What came off the walls lies beside a chain, and not over it.
        if off.forgot() || self.floor.things.iter().any(|t| t.kind == ThingKind::Line) { self.crumbs_part(&mut off); }
    }
    /// The nearest place in the same room where a plate has a wall to be shot at from. There is bare floor all round it, so whoever sees it
    /// can still go past.
    fn plate_moves(&self, (x, y): (f32, f32)) -> Option<(f32, f32)> {
        let f = &self.floor;
        let mut bare: Vec<bool> = (0..f.tiles.len()).map(|i| f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && f.room_at[i] == f.room_at[f.idx(x, y)]).collect();
        for t in f.things.iter().filter(|t| !t.gone && !is_hung(t.kind)) { bare[f.idx(t.x, t.y)] = false; }
        let mut all: Vec<(i32, i32)> = (-MOVES..=MOVES).flat_map(|b| (-MOVES..=MOVES).map(move |a| (a, b))).collect();
        all.sort_by_key(|(a, b)| a * a + b * b);
        let on = |x: f32, y: f32| x > 1. && y > 1. && x < f.w as f32 - 1. && y < f.h as f32 - 1.;
        all.into_iter().map(|(a, b)| (x + a as f32, y + b as f32)).find(|p| {
            on(p.0, p.1) && (-1..=1).all(|b| (-1..=1).all(|a| bare[f.idx(p.0 + a as f32, p.1 + b as f32)])) && (p.0 - f.start.0).hypotenuse(p.1 - f.start.1) > FROM_START
                && !self.mobs.iter().any(|m| (m.x - p.0).hypotenuse(m.y - p.1) < 0.8) && self.bow_stands(p.0, p.1).is_some()
        })
    }
    /// The place under the nearest lamp on the floor, which a plate that no wall can shoot at goes to instead. There is bare floor all round it.
    fn lamp_near(&self, (x, y): (f32, f32)) -> Option<(f32, f32)> {
        let f = &self.floor;
        let under = |p: &(f32, f32)| f.things.iter().any(|t| !t.gone && t.kind == ThingKind::Dart && (t.x, t.y) == *p);
        f.things.iter().filter(|t| t.kind == ThingKind::Cleat).filter_map(|t| Some(&f.things[self.lamp_on(t.id)?])).map(|l| (l.x, l.y)).filter(|p| !under(p) && {
            // The nearest lamp may be in another room, even a shelter.
            let room = f.room_of(p.0, p.1);
            (room < 0 || !f.haven(room as usize)) && (p.0 - f.start.0).hypotenuse(p.1 - f.start.1) > FROM_START && !self.mobs.iter().any(|m| (m.x - p.0).hypotenuse(m.y - p.1) < 0.8)
                && (-1..=1).all(|b| (-1..=1).all(|a| {
                    let i = f.idx(p.0 + a as f32, p.1 + b as f32);
                    f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && !f.things.iter().any(|t| !t.gone && !is_hung(t.kind) && !matches!(t.kind, ThingKind::Lamp | ThingKind::Rope) && f.idx(t.x, t.y) == i)
                }))
        }).min_by(|a, b| (a.0 - x).hypotenuse(a.1 - y).against(&(b.0 - x).hypotenuse(b.1 - y)))
    }
    /// Chains a plate to the cleat of the lamp that hangs over it, if one does.
    fn plate_under(&mut self, plate: usize) -> bool {
        let (x, y) = { let t = &self.floor.things[plate]; (t.x, t.y) };
        let over = |t: &Thing| self.lamp_on(t.id).is_some_and(|l| { let l = &self.floor.things[l]; (l.x - x).abs() < 0.5 && (l.y - y).abs() < 0.5 });
        let Some(cleat) = self.floor.things.iter().find(|t| t.kind == ThingKind::Cleat && over(t)).map(|t| t.id) else { return false };
        self.chain_to(plate, cleat)
    }
    /// Builds the machine a plate is part of, in the wall at one end of its row, or joins it to the one that hangs there. Says whether there
    /// is a wall for it.
    pub fn machine_for(&mut self, plate: usize) -> bool {
        let (x, y, room) = { let t = &self.floor.things[plate]; (t.x, t.y, t.room) };
        // One that lies under a lamp lets that down on whoever treads on it.
        if self.plate_under(plate) { return true; }
        let Some(Stand { side, end, bow, chain }) = self.bow_stands(x, y) else { return false };
        let (o, face) = (SIDES[side], side as f32 * FRAC_PI_2);
        let (ox, oy) = (o.0 as f32, o.1 as f32);
        let bow = bow.unwrap_or_else(|| {
            let (bx, by) = (end.0 - ox * HUNG, end.1 - oy * HUNG);
            let t = self.floor.add_thing(ThingKind::Wallbow, bx, by, room);
            (t.face, t.state, t.t, t.v) = (face, READY, 1., QUIVER);
            let id = t.id;
            // The way its builder calls right, or the wheel would turn beside the bow and not over it.
            let t = self.floor.add_thing(ThingKind::Sinker, bx + oy * BESIDE, by - ox * BESIDE, room);
            (t.face, t.n) = (face, id as i32 + 2);
            id
        });
        self.floor.things[plate].n = self.chain_lay((x, y), chain, bow, (ox, oy), room);
        self.sim.dirty = true;
        true
    }
    /// Lays a chain over these tiles to what hangs on the wall behind the last of them, `out` being the way that faces; or, if a chain to the
    /// same thing lies on the last, to that, which gets an arm more: no two ever lie on one tile. Says what pulls at it, as `n`.
    fn chain_lay(&mut self, from: (f32, f32), mut chain: Vec<(f32, f32)>, end: usize, out: (f32, f32), room: usize) -> i32 {
        let last = *chain.last().expect("nothing is chained to what it stands on");
        let met = self.floor.things.iter().find(|t| t.kind == ThingKind::Line && (t.x, t.y) == last && self.pull_ends(t.id) == Some(end)).map(|t| t.id);
        let mut on = (last.0 - out.0, last.1 - out.1);
        if let Some(k) = met {
            chain.pop();
            on = last;
            let side = way(last, chain.last().copied().unwrap_or(from));
            let t = &mut self.floor.things[k];
            let mut has = arms(t);
            has.push((side.0 as i32, side.1 as i32));
            // Straight on where two of the three are across from one another, with the third to its right.
            t.v = TEE;
            t.face = SIDES.iter().map(|s| (s.1 as f32).arctangent2(s.0 as f32)).find(|f| arms(&Thing { face: *f, ..t.clone() }).iter().all(|a| has.contains(a))).expect("three ways are always a tee");
            self.props.retain(|p| p.thing != k);
        }
        let next = met.unwrap_or(end) as i32 + 2;
        let first = self.floor.things.len() as i32;
        for (k, p) in chain.iter().enumerate() {
            let from = if k == 0 { from } else { chain[k - 1] };
            let to = chain.get(k + 1).copied().unwrap_or(on);
            let (a, b) = (way(from, *p), way(*p, to));
            let cross = a.0 * b.1 - a.1 * b.0;
            let t = self.floor.add_thing(ThingKind::Line, p.0, p.1, room);
            t.n = if k + 1 < chain.len() { first + k as i32 + 1 + 2 } else { next };
            // A corner is built one way about. Gone through from its other end it is the other.
            (t.v, t.face) = if cross.abs() < 0.5 { (0, a.1.arctangent2(a.0)) } else if cross < 0. { (1, a.1.arctangent2(a.0)) } else { (1, (-b.1).arctangent2(-b.0)) };
        }
        if chain.is_empty() { next } else { first + 2 }
    }
    /// Whether a chain can lie from one tile to another that is on its level.
    pub(crate) fn chain_goes(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (f, id) = (&self.floor, |p: (i32, i32)| (p.1 * self.floor.w + p.0) as usize);
        chain_over(f, &self.chain_bare(id(to)), id(from), &[id(to)], (1, 0)).is_some()
    }
    /// Where a chain can lie: bare floor, all on the level of this tile.
    fn chain_bare(&self, home: usize) -> Vec<bool> {
        let f = &self.floor;
        let mut v: Vec<bool> = (0..f.tiles.len()).map(|i| f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && f.ground[i] == f.ground[home]).collect();
        for t in f.things.iter().filter(|t| !t.gone && (in_floor(t.kind) || matches!(t.kind, ThingKind::Slab | ThingKind::Scale | ThingKind::Plate | ThingKind::Boards | ThingKind::Stairs | ThingKind::Lever | ThingKind::Hatch))) { v[f.idx(t.x, t.y)] = false; }
        v
    }
    /// The tiles of chain to a thing that another chain can come in at.
    fn chain_ends(&self, end: usize) -> Vec<usize> { self.floor.things.iter().filter(|t| t.kind == ThingKind::Line && !t.gone && t.v != TEE && self.pull_ends(t.id) == Some(end)).map(|t| self.floor.idx(t.x, t.y)).collect() }

    // ------------------------------------------------------------ the frame that a weight throws up
    /// A weight for every frame of spikes, where there is a wall for one: those that lie by one another hang on the same.
    fn frames_lay(&mut self) { for i in 0..self.floor.things.len() { if self.floor.things[i].kind == ThingKind::Spikes && !self.floor.things[i].gone { self.frame_for(i); } } }
    /// Chains a frame of spikes to a weight on a wall. Without one there is only the spring under it. Says whether there is a wall for it.
    pub fn frame_for(&mut self, i: usize) -> bool {
        let (x, y, room) = { let t = &self.floor.things[i]; (t.x, t.y, t.room) };
        let f = &self.floor;
        let far = |p: (f32, f32)| (p.0 - x).abs() + (p.1 - y).abs();
        // One that a frame beside it hangs on already.
        let mut has: Vec<(f32, usize)> = f.things.iter().filter(|t| t.kind == ThingKind::Sinker && !t.gone && t.n == 0 && t.room == room).map(|t| (far((t.x, t.y)), t.id)).filter(|t| t.0 < FRAMES_OFF).collect();
        has.sort_by(|a, b| a.0.against(&b.0));
        if has.into_iter().any(|(_, w)| self.chain_to(i, w)) { return true; }
        self.hangs_near(i, ThingKind::Sinker, FRAMES_OFF)
    }
    /// Hangs something on the nearest wall that will bear it, and chains this to it. Says whether there is one.
    pub(crate) fn hangs_near(&mut self, i: usize, kind: ThingKind, most: f32) -> bool {
        let (x, y, room) = { let t = &self.floor.things[i]; (t.x, t.y, t.room) };
        let far = |p: (f32, f32)| (p.0 - x).abs() + (p.1 - y).abs();
        let f = &self.floor;
        let bare = self.chain_bare(f.idx(x, y));
        let mut all: Vec<(f32, (f32, f32), usize)> = (0..f.tiles.len()).filter(|&k| bare[k] && f.room_at[k] == room as i16).map(|k| ((k as i32 % f.w) as f32 + 0.5, (k as i32 / f.w) as f32 + 0.5))
            .filter(|p| far(*p) < most).flat_map(|p| (0..4).map(move |s| (far(p), p, s))).filter(|(_, p, s)| self.wall_bears(*p, *s)).collect();
        all.sort_by(|a, b| a.0.against(&b.0));
        for (_, p, s) in all {
            let o = SIDES[s];
            let t = self.floor.add_thing(kind, p.0 - o.0 as f32 * HUNG, p.1 - o.1 as f32 * HUNG, room);
            t.face = s as f32 * FRAC_PI_2;
            let w = t.id;
            if self.chain_to(i, w) { return true; }
            self.floor.things.pop();
        }
        false
    }
    /// Whether there is anything to throw a frame up with: its weight, by whole chains, and some way for that to go.
    pub(crate) fn frame_thrown_by(&self, i: usize) -> Option<usize> { self.pull_ends(i).filter(|w| self.weight_falls(*w)) }
    pub(crate) fn frame_goes_up(&mut self, i: usize) { if let Some(w) = self.pull_ends(i) { self.floor.things[w].t = (self.floor.things[w].t + 1. / WINDS).smaller(1.); } }

    // ------------------------------------------------------------ the lever
    /// A lever for every gate, where there is a place for one: by a wall of the same room, a few steps off and in sight of it, so that
    /// whoever lets out what is behind it need not stand before it.
    fn levers_lay(&mut self) {
        for g in 0..self.floor.things.len() { if self.floor.things[g].kind == ThingKind::Sluice && !self.floor.things[g].gone { self.lever_by(g); } }
    }
    /// A lever for this, and the chain between them. Says whether there is a place for both.
    pub(crate) fn lever_by(&mut self, g: usize) -> bool {
        let t = &self.floor.things[g];
        let (gate, room, f) = ((t.x.floor() + 0.5, t.y.floor() + 0.5), t.room, &self.floor);
        let bare = self.chain_bare(f.idx(gate.0, gate.1));
        let at = |i: usize| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
        let far = |i: usize| { let p = at(i); (p.0 - gate.0).hypotenuse(p.1 - gate.1) };
        let mut all: Vec<usize> = (0..f.tiles.len()).filter(|&i| {
            let p = at(i);
            bare[i] && f.room_at[i] == room as i16 && (LEVER_OFF.0..LEVER_OFF.1).contains(&far(i)) && self.leans(p).is_some() && crate::nav::clear(f, p.0, p.1, gate.0, gate.1, false)
                && !f.things.iter().any(|t| !t.gone && (t.x - p.0).hypotenuse(t.y - p.1) < LEVER_ROOM) && !f.doors.iter().any(|d| { let c = d.center(); (c.0 - p.0).hypotenuse(c.1 - p.1) < LEVER_ROOM * 2. })
                && !self.mobs.iter().any(|m| (m.x - p.0).hypotenuse(m.y - p.1) < LEVER_ROOM) && (p.0 - f.start.0).hypotenuse(p.1 - f.start.1) > LEVER_ROOM
        }).collect();
        all.sort_by(|a, b| (far(*a) - LEVER_BEST).abs().against(&(far(*b) - LEVER_BEST).abs()));
        for p in all.into_iter().map(at).collect::<Vec<_>>() {
            let i = self.floor.add_thing(ThingKind::Lever, p.0, p.1, room).id;
            if self.lever_to(i, g) { return true; }
            self.floor.things.pop();
        }
        false
    }
    /// The way out from the wall that somebody at a place could have at his back.
    fn leans(&self, p: (f32, f32)) -> Option<usize> { (0..4).find(|s| { let o = SIDES[*s]; let i = self.floor.idx(p.0 - o.0 as f32, p.1 - o.1 as f32); self.floor.tiles[i] == Tile::Wall && self.floor.door_at[i] < 0 }) }
    /// Chains a thing to what it is to pull at. Says whether there is a way for the chain.
    pub(crate) fn chain_to(&mut self, i: usize, end: usize) -> bool {
        let (at, room) = { let t = &self.floor.things[i]; ((t.x.floor() + 0.5, t.y.floor() + 0.5), t.room) };
        // Bars stand in the wall, one tile further in than what hangs on it.
        let (front, out) = { let t = &self.floor.things[end]; let (o, k) = (t.out(), matches!(t.kind, ThingKind::Bars | ThingKind::Hatch) as i32 as f32); ((t.x.floor() + 0.5 + o.0 * k, t.y.floor() + 0.5 + o.1 * k), o) };
        let f = &self.floor;
        let mut ends = self.chain_ends(end);
        let (foot, first) = (f.idx(front.0, front.1), way(at, front));
        let bare = self.chain_bare(foot);
        // The foot of the wall, if no chain to something else lies there.
        if ends.is_empty() && bare[foot] { ends.push(foot); }
        let Some(chain) = chain_over(f, &bare, f.idx(at.0, at.1), &ends, (first.0 as i32, first.1 as i32)) else { return false };
        let n = self.chain_lay(at, chain, end, out, room);
        self.floor.things[i].n = n;
        self.sim.dirty = true;
        true
    }
    /// Puts a lever to the wall and chains it to a gate or a bow. Says whether there is a way for the chain.
    fn lever_to(&mut self, i: usize, end: usize) -> bool {
        if !self.chain_to(i, end) { return false; }
        let at = { let t = &self.floor.things[i]; (t.x.floor() + 0.5, t.y.floor() + 0.5) };
        let side = self.leans(at);
        let t = &mut self.floor.things[i];
        if let Some(s) = side { let o = SIDES[s]; (t.x, t.y, t.face) = (at.0 - o.0 as f32 * LEVER_BACK, at.1 - o.1 as f32 * LEVER_BACK, s as f32 * FRAC_PI_2); }
        self.sim.dirty = true;
        true
    }
    /// Joins a lever to the nearest thing in its room that one can pull at.
    pub fn lever_for(&mut self, i: usize) -> bool {
        let (x, y, room) = { let t = &self.floor.things[i]; (t.x, t.y, t.room) };
        let far = |t: &Thing| (t.x - x).hypotenuse(t.y - y);
        let mut all: Vec<&Thing> = self.floor.things.iter().filter(|t| matches!(t.kind, ThingKind::Sluice | ThingKind::Wallbow | ThingKind::Chime | ThingKind::Pipe) && !t.gone && t.room == room).collect();
        all.sort_by(|a, b| far(a).against(&far(b)));
        all.into_iter().map(|t| t.id).collect::<Vec<_>>().into_iter().any(|e| self.lever_to(i, e))
    }
    /// It goes where it was put. One that has lost its arm pulls no more.
    pub(crate) fn lever_step(&mut self, i: usize) {
        if self.sim.beat.wrapping_add(i as u32).is_multiple_of(LOOKS) && !self.has_arm(i) { self.floor.things[i].state = 0; }
        let t = &mut self.floor.things[i];
        let to = t.state as f32;
        if t.t == to { return; }
        t.t += (to - t.t).clamp(-DT / LEVER_SECS, DT / LEVER_SECS);
        // Only a completed downstroke drives the generator. A held handle never repeats.
        if t.t == 1. && t.v == crate::cellar::ENGINE {
            let at = (t.x.floor() + 0.5, t.y.floor() + 0.5);
            let room = t.room;
            if self.floor.made_of(room) == Some(crate::made::Made::Machine) { self.strip_pulse(at.0, at.1); }
        }
    }
    /// Whether enough is left of what a hand takes hold of there: the arm of a lever, the wheel of a gate.
    pub(crate) fn has_arm(&self, i: usize) -> bool { self.prop(i).is_none_or(|p| p.body.skin.is_empty() || p.body.share(Zone::Held) >= GRIP) }
    /// Whether a lever that is down pulls at this.
    pub(crate) fn lever_pulls(&self, end: usize) -> Option<usize> { self.floor.things.iter().find(|t| t.kind == ThingKind::Lever && t.state == 1 && !t.gone && self.pull_ends(t.id) == Some(end)).map(|t| t.id) }

    /// Whether something heavy can hang behind this tile, on the wall that it faces away from by this one of the `SIDES`.
    pub(crate) fn wall_bears(&self, (ex, ey): (f32, f32), side: usize) -> bool {
        let f = &self.floor;
        let (dx, dy) = (-SIDES[side].0 as f32, -SIDES[side].1 as f32);
        let (i, tx, ty) = (f.idx(ex + dx, ey + dy), (ex + dx).floor() as i32, (ey + dy).floor() as i32);
        f.tiles[i] == Tile::Wall && f.door_at[i] < 0 && f.ceil_at(ex, ey) - f.ground_at(ex, ey) >= HEADROOM
            && self.building.weak_at(tx, ty).is_none() && self.secrets.hollows.iter().all(|h| (h.seam.0 - tx).abs().larger((h.seam.1 - ty).abs()) > 1)
            && f.things.iter().all(|t| t.gone || !is_hung(t.kind) || { let (a, b) = (t.x - ex, t.y - ey); (a * dx + b * dy).abs() > 0.7 || (a * dy - b * dx).abs() > APART })
    }
    /// Where the bow for a plate at (x, y) hangs: the furthest wall of those that have nothing between, so that there is a moment to step
    /// aside in.
    fn bow_stands(&self, x: f32, y: f32) -> Option<Stand> {
        let f = &self.floor;
        let home = f.idx(x, y);
        let on = |x: f32, y: f32| x > 1. && y > 1. && x < f.w as f32 - 1. && y < f.h as f32 - 1.;
        let open = |x: f32, y: f32| { let i = f.idx(x, y); f.tiles[i].open() && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && (f.ground[i] - f.ground[home]).abs() < UNEVEN };
        let bare = self.chain_bare(home);
        let look = |side: usize| -> Option<(i32, Stand)> {
            let (dx, dy) = (-SIDES[side].0 as f32, -SIDES[side].1 as f32);
            let far = (1..=ROW as i32).take_while(|k| { let (x, y) = (x + dx * *k as f32, y + dy * *k as f32); on(x, y) && open(x, y) }).last()?;
            let (ex, ey) = (x + dx * far as f32, y + dy * far as f32);
            let bow = f.things.iter().find(|t| t.kind == ThingKind::Wallbow && !t.gone && f.idx(t.x, t.y) == f.idx(ex, ey) && t.face == side as f32 * FRAC_PI_2).map(|t| t.id);
            let there = bow.is_some() || f.ground_at(ex, ey) == f.ground[home] && self.wall_bears((ex, ey), side);
            if !there { return None; }
            // To the foot of the wall, or to any tile that has a chain to the bow already.
            let mut ends: Vec<usize> = Some(f.idx(ex, ey)).filter(|i| bare[*i]).into_iter().collect();
            if let Some(b) = bow { ends = self.chain_ends(b); }
            Some((far, Stand { side, end: (ex, ey), bow, chain: chain_over(f, &bare, home, &ends, (dx as i32, dy as i32))? }))
        };
        (0..4).filter_map(look).max_by_key(|l| (l.0, -(l.1.chain.len() as i32), l.1.side)).map(|l| l.1)
    }
    /// What a part pulls at when it is pulled.
    fn pulls(&self, t: &Thing) -> Option<&Thing> { self.floor.things.get(t.n.checked_sub(2).filter(|n| *n >= 0)? as usize) }
    /// The bow that lets go when this is pulled, or the gate or the bars that go up, if every link on the way there holds.
    pub fn pull_ends(&self, i: usize) -> Option<usize> {
        let mut t = self.floor.things.get(i)?;
        for _ in 0..HOPS {
            match t.kind {
                ThingKind::Wallbow | ThingKind::Sluice | ThingKind::Bars | ThingKind::Sinker | ThingKind::Cleat | ThingKind::Chime | ThingKind::Pipe | ThingKind::Hatch => return (!t.gone).then_some(t.id),
                // A pan has another count of what it is.
                ThingKind::Scale if !t.gone => t = self.pulls(t)?,
                ThingKind::Dart | ThingKind::Line | ThingKind::Lever | ThingKind::Spikes | ThingKind::Snare if !t.gone && t.state != DEAD && !self.anybody(|p| p.arms.clamp == Some(t.id)) => t = self.pulls(t)?,
                _ => return None,
            }
        }
        None
    }

    // ------------------------------------------------------------ the plate
    /// It goes down under feet, or under enough that lies on it; ice holds it where it is. `me`: the feet are the player's.
    pub(crate) fn plate_step(&mut self, i: usize, me: bool, trod: bool) {
        let t = &self.floor.things[i];
        let (x, y, up) = (t.x, t.y, t.state == 0);
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        // Counting every grain is dear, so what lies there is looked at now and then.
        let lies = (self.sim.beat.wrapping_add(i as u32 * 5)).is_multiple_of(LOOKS) && trodden_by(|from| self.lying(tx, ty, from, true));
        if !trod && !lies {
            let t = &mut self.floor.things[i];
            if up { t.on = false; } else { t.t += DT; if t.t > RISES { (t.state, t.t, t.on) = (0, 0., false); } }
            return;
        }
        if !up { self.floor.things[i].t = 0.; return; }
        if self.ice_lies(tx, ty) >= HEAVY {
            if !std::mem::replace(&mut self.floor.things[i].on, true) { self.emit(Ev::TrapJams, x, y, Figure::DartPlate as usize as f32); self.noise(x, y, noise::HIT, false); }
            return;
        }
        let t = &mut self.floor.things[i];
        (t.state, t.t, t.on) = (1, 0., false);
        self.sim.sprung.retain(|k| *k != i);
        if !me { self.sim.sprung.push(i); }
        self.emit(Ev::SpikesArm, x, y, 1.);
        if me && let Some(b) = self.pull_ends(i) && self.floor.things[b].kind == ThingKind::Wallbow && self.floor.things[b].state == READY {
            match self.floor.things[b].v {
                crate::casts::POWDER => self.say("Bomb! Get clear of the blast."),
                crate::casts::BILE => self.say("Bile! Step out of the line of fire."),
                crate::casts::STONE => self.say("Boulder! Step to the side."),
                _ => {}
            }
        }
    }

    /// The rope of a lamp goes when a plate pulls at its cleat.
    pub(crate) fn cleat_step(&mut self, i: usize) { if !self.floor.things[i].on && self.latch_pulled(i).is_some() { self.rope_goes(i); } }

    // ------------------------------------------------------------ the bell
    /// Chains a plate to a small bell on the nearest wall. Says whether there is a wall for one.
    pub fn chime_for(&mut self, plate: usize) -> bool { self.hangs_near(plate, ThingKind::Chime, CHIMES_OFF) }
    /// It rings once each time something begins to pull at it. `state` is 1 while something does, and `t` how far it swings.
    pub(crate) fn chime_step(&mut self, i: usize) {
        let by = self.latch_pulled(i);
        let t = &mut self.floor.things[i];
        t.t = (t.t - DT / SWINGS).larger(0.);
        let was = std::mem::replace(&mut t.state, by.is_some() as u8);
        if let Some(p) = by.filter(|_| was == 0) { let mine = !self.sim.sprung.contains(&p); self.chime_rings(i, mine); }
    }
    /// Whoever hears it comes to where it hangs, and not to where it was pulled. Without its clapper it only knocks.
    pub(crate) fn chime_rings(&mut self, i: usize, mine: bool) {
        let rings = self.prop(i).is_none_or(|p| p.body.skin.is_empty() || p.body.share(Zone::Held) >= GRIP);
        let t = &mut self.floor.things[i];
        t.t = 1.;
        let (x, y) = (t.x, t.y);
        self.emit(Ev::BowDraws, x, y, if rings { 5. } else { 1. });
        self.noise(x, y, if rings { noise::CHIME } else { noise::HIT }, mine);
    }

    // ------------------------------------------------------------ the bow
    pub(crate) fn sinker_of(&self, bow: usize) -> Option<usize> {
        let its = |t: &&Thing| t.kind == ThingKind::Sinker && t.n == bow as i32 + 2 && !t.gone;
        // Beside the bow in the list as well, unless somebody has hung it there.
        self.floor.things.get(bow + 1).filter(its).or_else(|| self.floor.things.iter().find(its)).map(|t| t.id)
    }
    /// The plate or the lever that is down and pulls at it.
    pub(crate) fn latch_pulled(&self, bow: usize) -> Option<usize> { self.floor.things.iter().find(|p| matches!(p.kind, ThingKind::Dart | ThingKind::Snare) && p.state == 1 && !p.gone && self.pull_ends(p.id) == Some(bow)).map(|p| p.id).or_else(|| self.lever_pulls(bow)) }
    /// Whether the dart of a plate is about to come: its bow's latch is slipping.
    pub(crate) fn plate_slips(&self, plate: usize) -> bool { self.pull_ends(plate).is_some_and(|b| self.floor.things[b].state == SLIPS) }
    /// Whether there is any way left for the weight to go, and enough of it to draw a bow.
    fn weight_draws(&self, bow: usize) -> Option<usize> {
        self.sinker_of(bow).filter(|s| self.weight_falls(*s))
    }
    fn weight_falls(&self, s: usize) -> bool {
        let heavy = self.prop(s).is_none_or(|p| p.body.skin.is_empty() || weight(Figure::Sinker, &p.body) >= whole(Figure::Sinker) * DRAWS_WITH && p.body.share(Zone::Heart) >= DRAWS_WITH);
        heavy && self.floor.things[s].t + 1. / WINDS < 1.01
    }
    pub(crate) fn bow_step(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y, state, was) = (t.x, t.y, t.state, t.t);
        // What was cut out of it, or burnt.
        if self.sim.beat.wrapping_add(i as u32).is_multiple_of(LOOKS) {
            let strung = self.prop(i).is_none_or(|p| p.body.share(Zone::Held) >= STRUNG);
            if strung == (state == DEAD) {
                (self.floor.things[i].state, self.floor.things[i].t, self.floor.things[i].on) = (if strung { SLACK } else { DEAD }, 0., false);
                if !strung { self.emit(Ev::TrapBreaks, x, y, Figure::Wallbow as usize as f32); }
                return;
            }
        }
        match state {
            SLACK => if self.weight_draws(i).is_some() { self.floor.things[i].state = DRAWS; self.emit(Ev::BowDraws, x, y, 0.); }
            DRAWS if was < 1. => {
                let Some(s) = self.sinker_of(i) else { self.floor.things[i].state = SLACK; return };
                let by = (DT / DRAW_SECS).smaller(1. - was);
                self.floor.things[i].t = was + by;
                self.floor.things[s].t += by / WINDS;
            }
            // Drawn, but the latch is held down and has nothing to catch with.
            DRAWS if let Some(p) = self.latch_pulled(i) => {
                self.floor.things[p].on = true;
                if !std::mem::replace(&mut self.floor.things[i].on, true) { self.emit(Ev::TrapJams, x, y, Figure::Wallbow as usize as f32); self.noise(x, y, noise::HIT, false); }
            }
            DRAWS => { (self.floor.things[i].state, self.floor.things[i].on) = (READY, false); self.emit(Ev::BowDraws, x, y, 1.); }
            READY if let Some(p) = self.latch_pulled(i) => (self.floor.things[i].state, self.floor.things[i].n) = (SLIPS, p as i32 + 1),
            SLIPS if was > 1. + DART_ARMS => self.bow_looses(i),
            SLIPS => self.floor.things[i].t += DT,
            _ => {}
        }
    }
    fn bow_looses(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        (t.state, t.t) = (SLACK, 0.);
        let (x, y, face, n) = (t.x, t.y, t.face, t.n);
        if t.v == 0 { self.emit(Ev::BowDraws, x, y, 2.); return self.noise(x, y, noise::HIT, false); }
        if crate::casts::load(t).is_some() { return self.unload(i, true); }
        t.v -= 1;
        let theirs = n > 0 && self.sim.sprung.contains(&(n as usize - 1));
        self.dart_goes((x.floor() + 0.5, y.floor() + 0.5), face, theirs);
    }
    /// It has come off its wall, and what was in it lies below.
    pub(crate) fn bow_spills(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        if crate::casts::load(t).is_some() { return self.unload(i, false); }
        let (x, y, face, n) = (t.x, t.y, t.face, std::mem::take(&mut t.v));
        for k in 0..n { let (a, off) = (face + (k as f32 - 1.5) * 0.5, (k as f32 - 1.5) * 0.1); self.dart_falls(V(x + face.cosine() * 0.35 - face.sine() * off, y + face.sine() * 0.35 + face.cosine() * off, BOLT_H - 0.1 * k as f32), a, V(a.cosine() * 0.5, a.sine() * 0.5, 0.)); }
    }

    // ------------------------------------------------------------ by hand
    /// A dart to lay in: the one in the hand, or one that lies in front of the bow.
    fn dart_at_hand(&self, t: &Thing) -> Option<Option<u32>> {
        if self.player.gear.piece.as_ref().is_some_and(|p| p.figure == Figure::DartBolt) { return Some(None); }
        self.lost.iter().find(|l| l.figure == Figure::DartBolt && l.rests && (l.at.0 - t.x).hypotenuse(l.at.1 - t.y) < PICKS_UP).map(|l| Some(l.id))
    }
    pub(crate) fn machine_line(&self, t: &Thing) -> Option<&'static str> {
        match t.kind {
            ThingKind::Wallbow if crate::casts::load(t).is_some() => crate::casts::offer(t),
            // Whoever has only just emptied it does not mean to fill it: that takes a dart in the hand.
            ThingKind::Wallbow if t.v < QUIVER && self.dart_at_hand(t).is_some_and(|d| d.is_none() || t.v == 0) => Some(LAY_IN),
            // What is in the pouch makes a dart as well.
            ThingKind::Wallbow if t.v == 0 && self.has_a_dart() => Some(LAY_IN),
            // With nothing to draw it, it is safe to take in the hands.
            ThingKind::Wallbow if t.state == SLACK && self.weight_draws(t.id).is_none() => Some(TAKE_DOWN),
            ThingKind::Wallbow if t.v > 0 => Some(TAKE_OUT),
            ThingKind::Sinker if t.t > 0. => Some(WIND),
            ThingKind::Sinker => Some(TAKE_DOWN),
            ThingKind::Chime => Some(RING),
            ThingKind::Pipe => self.pipe_line(t),
            ThingKind::Hatch if !self.treads(t) => Some(crate::hatches::OPEN),
            ThingKind::Cart if t.state == crate::carts::WEDGED => Some(crate::carts::KICK),
            ThingKind::Cleat if self.grate_at(t.id).is_some() => Some(crate::grates::LET_DOWN),
            ThingKind::Cleat if self.lamp_on(t.id).is_some() => Some(LETS_GO),
            ThingKind::Lever if self.has_arm(t.id) => Some(if t.state == 1 { UP } else { DOWN }),
            // Somebody walks along it all the time: it is told of to who looks at it.
            ThingKind::Line if self.floor_ahead(crate::tuning::USE_REACH).is_some_and(|(x, y)| (x - t.x).abs() < 0.5 && (y - t.y).abs() < 0.3) => {
                let end = &self.floor.things[self.pull_ends(t.id)?];
                match end.kind { ThingKind::Bars => (end.v != crate::cages::HAULED && end.t < 1.).then_some(HAUL), ThingKind::Wallbow => (end.state == READY).then_some(PULL), ThingKind::Cleat => self.lamp_on(end.id).map(|_| PULL), ThingKind::Chime => Some(PULL), _ => None }
            }
            _ => None,
        }
    }
    pub(crate) fn tug_chain(&mut self, i: usize) -> bool {
        let Some(bow) = self.pull_ends(i) else { return false };
        match self.floor.things[bow].kind {
            ThingKind::Cleat => { self.rope_goes(bow); return true; }
            ThingKind::Chime => { self.chime_rings(bow, true); return true; }
            ThingKind::Wallbow => {}
            _ => return false,
        }
        if self.floor.things[bow].state != READY { return false; }
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        (self.floor.things[bow].state, self.floor.things[bow].n) = (SLIPS, 0);
        self.emit(Ev::SpikesArm, x, y, 1.);
        true
    }
    pub(crate) fn machine_used(&mut self, i: usize) {
        let t = self.floor.things[i].clone();
        match self.machine_line(&t) {
            Some(_) if crate::casts::load(&t).is_some() => self.unload(i, false),
            Some(LAY_IN) => {
                // Whatever is in the hand, and then as many of those that lie there as go in.
                while self.floor.things[i].v < QUIVER {
                    match self.dart_at_hand(&t) { Some(Some(id)) => self.lost.retain(|l| l.id != id), Some(None) => { self.unhands(); } None if self.has_a_dart() => self.spends_a_dart(), None => break }
                    self.floor.things[i].v += 1;
                }
                self.emit(Ev::BowDraws, t.x, t.y, 1.);
            }
            Some(TAKE_DOWN) => self.takes_down(i),
            Some(TAKE_OUT) => { self.bow_spills(i); self.emit(Ev::BowDraws, t.x, t.y, 1.); }
            Some(WIND) => {
                self.floor.things[i].t = (t.t - 1. / WINDS).larger(0.);
                self.emit(Ev::BowDraws, t.x, t.y, 3.);
                self.noise(t.x, t.y, noise::HIT, true);
            }
            Some(crate::pipes::OPEN | crate::pipes::SHUT) => self.valve_turned(i),
            Some(RING) => self.chime_rings(i, true),
            Some(crate::hatches::OPEN) => self.hatch_opens(i),
            Some(crate::carts::KICK) => self.cart_goes(i),
            Some(LETS_GO | crate::grates::LET_DOWN) => self.rope_goes(i),
            Some(DOWN | UP) => {
                self.floor.things[i].state = 1 - t.state.min(1);
                self.emit(Ev::BowDraws, t.x, t.y, 4.);
                self.noise(t.x, t.y, noise::HIT, true);
            }
            Some(HAUL) => if let Some(bars) = self.pull_ends(i) { self.floor.things[bars].v = crate::cages::HAULED; self.emit(Ev::BowDraws, t.x, t.y, 4.); }
            Some(PULL) => { self.tug_chain(i); }
            _ => {}
        }
    }
    /// How much ice there is over a tile, by weight.
    fn ice_lies(&self, tx: i32, ty: i32) -> f32 { self.pooled(tx, ty, |s: Stuff| s.row().warmth.melts.is_some()) }
}
