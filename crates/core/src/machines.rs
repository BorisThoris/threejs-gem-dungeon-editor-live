//! Machines, put together from parts that each keep one law. A plate goes down under what stands or lies on it, and comes up when
//! that is gone. A chain hands on a pull for as long as every link of it is whole. A bow is drawn by a weight that goes down, and only
//! so far as there is any way left for it; its latch catches when nothing pulls at it, and lets go when something does. A dart lies in
//! the bow or does not. So a machine goes off once for each time it is set off, by whoever or whatever does it; it is jammed by
//! holding its plate down, or by cutting its chain; it runs out; and it can be emptied, filled, wound up and set off by hand.
//!
//! What pulls knows what it pulls: `n` of a plate and of a tile of chain is two more than the next part, so that chains can meet and more
//! than one plate let the same bow go. 0 is nothing, and 1 a plate with its wire taken out. The weight of a bow comes right after it in
//! `floor.things`.
//!
//! Of a bow: `n` is one more than the plate that pulled it last, or 0 if a hand did; `state` as below; `t` how far it is drawn, and past 1
//! how long its latch has been slipping; `v` its darts; `on` when it strains at a latch that is held down. Of a weight: `t` is how far down
//! it is. Of a tile of chain: `state` is `DEAD` when it is broken.

use crate::building::SIDES;
use crate::crumbs::Off;
use crate::ether::Body;
use crate::map::*;
use crate::shards::{weight, whole};
use crate::state::*;
use crate::traps::{DEAD, trodden_by};
use crate::tuning::{DT, machines::*, noise, traps::{DART_ARMS, HEAVY, QUIVER, ROW}};
use gem_matter::{Figure, Stuff, V, Zone, machines::{BOLT_H, LINKS}, plan};
use std::f32::consts::FRAC_PI_2;

/// What a bow is doing. `traps::DEAD` is 3.
pub const SLACK: u8 = 0;
pub const DRAWS: u8 = 1;
pub const READY: u8 = 2;
pub const SLIPS: u8 = 4;

/// What Use says of each part.
const TAKE_OUT: &str = "Take the darts out of it";
pub(crate) const LAY_IN: &str = "Lay a dart in it";
const WIND: &str = "Wind the weight up";
const PULL: &str = "Pull the chain";

/// What a tile of chain looks like: it goes straight on, or round a corner.
pub fn made(t: &Thing) -> Figure { if t.v == 0 { Figure::Line } else { Figure::LineBend } }
/// Which of the links a place in a tile of chain belongs to. None for the groove it lies in, and for the pin.
fn links(f: Figure) -> &'static [Option<u8>] {
    static ALL: [std::sync::OnceLock<Vec<Option<u8>>>; 2] = [const { std::sync::OnceLock::new() }; 2];
    ALL[(f == Figure::LineBend) as usize].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        plan(f).slots.iter().map(|s| {
            let q = parts[s.part as usize].put(s.at);
            // As it is built: along y, and at a corner from there to x. Everything built facing y is turned to face x.
            let (x, y) = (-q.1, q.0);
            let along = if f == Figure::Line || y < -0.06 { y } else { x };
            (q.2 > GROOVE && s.stuff == Stuff::Iron).then(|| (((along + 0.5) * LINKS as f32).max(0.) as usize).min(LINKS - 1) as u8)
        }).collect()
    })
}
/// Whether a tile of chain still hands on a pull: every link of it is there, or enough of it.
pub fn holds(f: Figure, b: &Body) -> bool {
    if b.skin.is_empty() { return true; }
    let (mut left, mut all) = ([0; LINKS], [0; LINKS]);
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
fn chain_over(f: &Floor, bare: &[bool], from: usize, to: &[usize], first: (i32, i32)) -> Option<Vec<(f32, f32)>> {
    let mut came: std::collections::HashMap<usize, usize> = [(from, from)].into();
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
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            let was = (t.x, t.y);
            if t.kind != ThingKind::Dart || t.gone || self.machine_for(i) { continue; }
            self.floor.things[i].gone = true;
            let Some(to) = self.plate_moves(was) else { continue };
            let t = &mut self.floor.things[i];
            (t.x, t.y, t.gone) = (to.0, to.1, false);
            self.machine_for(i);
        }
        self.load_bows();
        // What came off the walls lies beside a chain, and not over it.
        if self.floor.things.iter().any(|t| t.kind == ThingKind::Line) { self.crumbs_part(&mut off); }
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
            on(p.0, p.1) && (-1..=1).all(|b| (-1..=1).all(|a| bare[f.idx(p.0 + a as f32, p.1 + b as f32)])) && (p.0 - f.start.0).hypot(p.1 - f.start.1) > FROM_START
                && !self.mobs.iter().any(|m| (m.x - p.0).hypot(m.y - p.1) < 0.8) && self.bow_stands(p.0, p.1).is_some()
        })
    }
    /// Builds the machine a plate is part of, in the wall at one end of its row, or joins it to the one that hangs there. Says whether there
    /// is a wall for it.
    pub fn machine_for(&mut self, plate: usize) -> bool {
        let (x, y, room) = { let t = &self.floor.things[plate]; (t.x, t.y, t.room) };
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
        // The last tile is one before the wall, or one that has a chain to the same bow already: it goes on as that does.
        let last = *chain.last().expect("a plate is never where its bow hangs");
        let met = self.floor.things.iter().find(|t| t.kind == ThingKind::Line && (t.x, t.y) == last && self.pull_ends(t.id) == Some(bow)).map(|t| (t.n, self.pulls(t).map(|n| (n.x, n.y))));
        let (next, on) = match met { Some((n, Some(p))) => (n, p), _ => (bow as i32 + 2, (last.0 - ox, last.1 - oy)) };
        let first = self.floor.things.len() as i32;
        for (k, p) in chain.iter().enumerate() {
            let from = if k == 0 { (x, y) } else { chain[k - 1] };
            let to = chain.get(k + 1).copied().unwrap_or(on);
            let (a, b) = (way(from, *p), way(*p, to));
            let cross = a.0 * b.1 - a.1 * b.0;
            let t = self.floor.add_thing(ThingKind::Line, p.0, p.1, room);
            t.n = if k + 1 < chain.len() { first + k as i32 + 1 + 2 } else { next };
            // A corner is built one way about. Gone through from its other end it is the other.
            (t.v, t.face) = if cross.abs() < 0.5 { (0, a.1.atan2(a.0)) } else if cross < 0. { (1, a.1.atan2(a.0)) } else { (1, (-b.1).atan2(-b.0)) };
        }
        self.floor.things[plate].n = first + 2;
        self.sim.dirty = true;
        true
    }
    /// Where the bow for a plate at (x, y) hangs: the furthest wall of those that have nothing between, so that there is a moment to step
    /// aside in.
    fn bow_stands(&self, x: f32, y: f32) -> Option<Stand> {
        let f = &self.floor;
        let home = f.idx(x, y);
        let on = |x: f32, y: f32| x > 1. && y > 1. && x < f.w as f32 - 1. && y < f.h as f32 - 1.;
        let open = |x: f32, y: f32| { let i = f.idx(x, y); f.tiles[i].open() && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && (f.ground[i] - f.ground[home]).abs() < UNEVEN };
        // Where a chain can lie: bare floor, all on one level.
        let bare: Vec<bool> = {
            let mut v: Vec<bool> = (0..f.tiles.len()).map(|i| f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0 && f.door_at[i] < 0 && f.ground[i] == f.ground[home]).collect();
            for t in f.things.iter().filter(|t| !t.gone && (in_floor(t.kind) || matches!(t.kind, ThingKind::Slab | ThingKind::Scale | ThingKind::Plate | ThingKind::Boards | ThingKind::Stairs))) { v[f.idx(t.x, t.y)] = false; }
            v
        };
        let look = |side: usize| -> Option<(i32, Stand)> {
            let (dx, dy) = (-SIDES[side].0 as f32, -SIDES[side].1 as f32);
            let far = (1..=ROW as i32).take_while(|k| { let (x, y) = (x + dx * *k as f32, y + dy * *k as f32); on(x, y) && open(x, y) }).last()?;
            let (ex, ey) = (x + dx * far as f32, y + dy * far as f32);
            let (wx, wy) = (ex + dx, ey + dy);
            let i = f.idx(wx, wy);
            let (tx, ty) = (wx.floor() as i32, wy.floor() as i32);
            let bow = f.things.iter().find(|t| t.kind == ThingKind::Wallbow && !t.gone && f.idx(t.x, t.y) == f.idx(ex, ey) && t.face == side as f32 * FRAC_PI_2).map(|t| t.id);
            let there = bow.is_some() || f.tiles[i] == Tile::Wall && f.door_at[i] < 0 && f.ground_at(ex, ey) == f.ground[home] && f.ceil_at(ex, ey) - f.ground_at(ex, ey) >= HEADROOM
                && self.building.weak_at(tx, ty).is_none() && self.secrets.hollows.iter().all(|h| (h.seam.0 - tx).abs().max((h.seam.1 - ty).abs()) > 1)
                && f.things.iter().all(|t| t.gone || !is_hung(t.kind) || { let (a, b) = (t.x - ex, t.y - ey); (a * dx + b * dy).abs() > 0.7 || (a * dy - b * dx).abs() > APART });
            if !there { return None; }
            // To the foot of the wall, or to any tile that has a chain to the bow already.
            let mut ends = vec![f.idx(ex, ey)];
            if let Some(b) = bow { ends = f.things.iter().filter(|t| t.kind == ThingKind::Line && self.pull_ends(t.id) == Some(b)).map(|t| f.idx(t.x, t.y)).collect(); }
            Some((far, Stand { side, end: (ex, ey), bow, chain: chain_over(f, &bare, home, &ends, (dx as i32, dy as i32))? }))
        };
        (0..4).filter_map(look).max_by_key(|l| (l.0, -(l.1.chain.len() as i32), l.1.side)).map(|l| l.1)
    }
    /// What a part pulls at when it is pulled.
    fn pulls(&self, t: &Thing) -> Option<&Thing> { self.floor.things.get(t.n.checked_sub(2).filter(|n| *n >= 0)? as usize) }
    /// The bow that lets go when this is pulled, if every link on the way there holds.
    pub fn pull_ends(&self, i: usize) -> Option<usize> {
        let mut t = self.floor.things.get(i)?;
        for _ in 0..HOPS {
            match t.kind {
                ThingKind::Wallbow => return (!t.gone).then_some(t.id),
                ThingKind::Dart | ThingKind::Line if !t.gone && t.state != DEAD && self.player.arms.clamp != Some(t.id) => t = self.pulls(t)?,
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
        if me && let Some(b) = self.pull_ends(i) && self.floor.things[b].state == READY {
            match self.floor.things[b].v {
                crate::loads::POWDER => self.say("Bomb! Get clear of the blast."),
                crate::loads::BILE => self.say("Bile! Step out of the line of fire."),
                crate::loads::STONE => self.say("Boulder! Step to the side."),
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------ the bow
    fn sinker_of(&self, bow: usize) -> Option<usize> { self.floor.things.get(bow + 1).filter(|t| t.kind == ThingKind::Sinker && t.n == bow as i32 + 2 && !t.gone).map(|t| t.id) }
    /// The plate that is down and pulls at it.
    fn latch_pulled(&self, bow: usize) -> Option<usize> { self.floor.things.iter().find(|p| p.kind == ThingKind::Dart && p.state == 1 && !p.gone && self.pull_ends(p.id) == Some(bow)).map(|p| p.id) }
    /// Whether the dart of a plate is about to come: its bow's latch is slipping.
    pub(crate) fn plate_slips(&self, plate: usize) -> bool { self.pull_ends(plate).is_some_and(|b| self.floor.things[b].state == SLIPS) }
    /// Whether there is any way left for the weight to go, and enough of it to draw a bow.
    fn weight_draws(&self, bow: usize) -> Option<usize> {
        let s = self.sinker_of(bow)?;
        let heavy = self.prop(s).is_none_or(|p| p.body.skin.is_empty() || weight(Figure::Sinker, &p.body) >= whole(Figure::Sinker) * DRAWS_WITH && p.body.share(Zone::Heart) >= DRAWS_WITH);
        (heavy && self.floor.things[s].t + 1. / WINDS < 1.01).then_some(s)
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
                let by = (DT / DRAW_SECS).min(1. - was);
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
        if crate::loads::load(t).is_some() { return self.unload(i, true); }
        t.v -= 1;
        let theirs = n > 0 && self.sim.sprung.contains(&(n as usize - 1));
        self.dart_goes((x.floor() + 0.5, y.floor() + 0.5), face, theirs);
    }
    /// It has come off its wall, and what was in it lies below.
    pub(crate) fn bow_spills(&mut self, i: usize) {
        let t = &mut self.floor.things[i];
        if crate::loads::load(t).is_some() { return self.unload(i, false); }
        let (x, y, face, n) = (t.x, t.y, t.face, std::mem::take(&mut t.v));
        for k in 0..n { let (a, off) = (face + (k as f32 - 1.5) * 0.5, (k as f32 - 1.5) * 0.1); self.dart_falls(V(x + face.cos() * 0.35 - face.sin() * off, y + face.sin() * 0.35 + face.cos() * off, BOLT_H - 0.1 * k as f32), a, V(a.cos() * 0.5, a.sin() * 0.5, 0.)); }
    }

    // ------------------------------------------------------------ by hand
    /// A dart to lay in: the one in the hand, or one that lies in front of the bow.
    fn dart_at_hand(&self, t: &Thing) -> Option<Option<u32>> {
        if self.player.gear.piece.as_ref().is_some_and(|p| p.figure == Figure::DartBolt) { return Some(None); }
        self.lost.iter().find(|l| l.figure == Figure::DartBolt && l.rests && (l.at.0 - t.x).hypot(l.at.1 - t.y) < PICKS_UP).map(|l| Some(l.id))
    }
    pub(crate) fn machine_line(&self, t: &Thing) -> Option<&'static str> {
        match t.kind {
            ThingKind::Wallbow if crate::loads::load(t).is_some() => crate::loads::offer(t),
            // Whoever has only just emptied it does not mean to fill it: that takes a dart in the hand.
            ThingKind::Wallbow if t.v < QUIVER && self.dart_at_hand(t).is_some_and(|d| d.is_none() || t.v == 0) => Some(LAY_IN),
            ThingKind::Wallbow if t.v > 0 => Some(TAKE_OUT),
            ThingKind::Sinker if t.t > 0. => Some(WIND),
            // Somebody walks along it all the time: it is told of to who looks at it.
            ThingKind::Line if self.floor_ahead(crate::tuning::USE_REACH).is_some_and(|(x, y)| (x - t.x).abs() < 0.5 && (y - t.y).abs() < 0.3) => {
                (self.floor.things[self.pull_ends(t.id)?].state == READY).then_some(PULL)
            }
            _ => None,
        }
    }
    pub(crate) fn tug_chain(&mut self, i: usize) -> bool {
        let Some(bow) = self.pull_ends(i) else { return false };
        if self.floor.things[bow].state != READY { return false; }
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        (self.floor.things[bow].state, self.floor.things[bow].n) = (SLIPS, 0);
        self.emit(Ev::SpikesArm, x, y, 1.);
        true
    }
    pub(crate) fn machine_used(&mut self, i: usize) {
        let t = self.floor.things[i].clone();
        match self.machine_line(&t) {
            Some(_) if crate::loads::load(&t).is_some() => self.unload(i, false),
            Some(LAY_IN) => {
                // Whatever is in the hand, and then as many of those that lie there as go in.
                while self.floor.things[i].v < QUIVER {
                    match self.dart_at_hand(&t) { Some(Some(id)) => self.lost.retain(|l| l.id != id), Some(None) => { self.unhands(); } None => break }
                    self.floor.things[i].v += 1;
                }
                self.emit(Ev::BowDraws, t.x, t.y, 1.);
            }
            Some(TAKE_OUT) => { self.bow_spills(i); self.emit(Ev::BowDraws, t.x, t.y, 1.); }
            Some(WIND) => {
                self.floor.things[i].t = (t.t - 1. / WINDS).max(0.);
                self.emit(Ev::BowDraws, t.x, t.y, 3.);
                self.noise(t.x, t.y, noise::HIT, true);
            }
            Some(PULL) => { self.tug_chain(i); }
            _ => {}
        }
    }
    /// How much ice there is over a tile, by weight.
    fn ice_lies(&self, tx: i32, ty: i32) -> f32 { self.pooled(tx, ty, |s: Stuff| s.row().warmth.melts.is_some()) }
}
