//! The elder trees, as things that stand on the land. One covers many tiles, and which of them stop a foot follows from where
//! its grains are: a root as high as a knee does, one that goes overhead does not.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::sky::Weather;
use crate::state::*;
use crate::ether::Cut;
use crate::props::Prop;
use crate::tuning::elder::*;
use gem_matter::{Act, Figure, Stuff, V, plan, pose, yaw};
use gem_matter::bank::ALIGHT;

pub fn is_elder(k: ThingKind) -> bool { k == ThingKind::Elder }
pub fn figure(_t: &Thing) -> Figure { Figure::ElderBroad }

/// Between these heights something is in the way of whoever walks, and so many grains of it in the middle of a tile are enough.
const SHIN: f32 = 0.3;
const HEAD: f32 = 1.5;
const ENOUGH: u32 = 14;

/// Where every grain of one is as it was made, from the ground it stands on.
fn elder_spots(t: &Thing, mut each: impl FnMut(usize, V)) {
    let (f, turn) = (figure(t), yaw(t.face));
    let mut parts = vec![];
    pose(f, Act::Idle, 0., &mut parts);
    for (k, s) in plan(f).slots.iter().enumerate() { each(k, turn.go(parts[s.part as usize].put(s.at)) + V(t.x, t.y, 0.)); }
}

impl Floor {
    /// The tiles nobody walks on because an elder stands there.
    pub fn elder_covers(&self, t: &Thing) -> Vec<usize> { self.elder_blocks(t, |_| true) }
    /// The same of what is left of one; `held`: whether a grain of it still is.
    fn elder_blocks(&self, t: &Thing, held: impl Fn(usize) -> bool) -> Vec<usize> {
        let mut n = std::collections::BTreeMap::new();
        elder_spots(t, |k, q| {
            if !(SHIN..HEAD).contains(&q.2) || !held(k) || (q.0 - q.0.floor() - 0.5).hypotenuse(q.1 - q.1.floor() - 0.5) > 0.42 { return; }
            *n.entry(self.idx(q.0, q.1)).or_insert(0u32) += 1;
        });
        // Inside the trunk there are no grains, and no room either.
        let mid = self.idx(t.x, t.y);
        n.into_iter().filter(|(_, k)| *k >= ENOUGH).map(|(i, _)| i).chain([mid]).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    }
    /// Sets one down, on ground that is as good as level.
    pub fn add_elder(&mut self, x: f32, y: f32, face: f32, room: usize) -> usize {
        let t = self.add_thing(ThingKind::Elder, x, y, room);
        t.face = face;
        let id = t.id;
        for i in self.elder_covers(&self.things[id]) { if self.tiles[i].open() { self.flags[i] |= SOLID | ROUND; } }
        id
    }

    /// One of them on a meadow, with a pool beside it and a wood behind, to look at.
    pub fn elder_dell(seed: u32) -> Floor {
        let mut f = Floor::glade(seed);
        let (n, w) = (crate::glade::SIDE, f.w);
        for y in 2..n - 2 { for x in 2..n - 2 {
            let i = (y * w + x) as usize;
            let to = |p: (f32, f32)| (x as f32 + 0.5 - p.0).hypotenuse(y as f32 + 0.5 - p.1);
            let pool = to(POOL) + (x as f32 * 1.7).sine() * 0.5 + (y as f32 * 1.1).cosine() * 0.5 < 3.6;
            (f.tiles[i], f.flags[i], f.room_at[i], f.ceil[i], f.over[i], f.soil[i]) = (if pool { Tile::Water } else { Tile::Floor }, 0, 0, crate::land::SKY, 0., crate::land::Soil::Meadow);
            // It lies in a bowl whose edges are the wood's.
            let h = 0.9 * ((to(TREE) - 9.) / 12.).clamp(0., 1.).raised(2);
            f.ground[i] = if pool { -0.25 } else { (h * 8.).round() / 8. };
        } }
        (f.start, f.exit) = (STAND, (STAND.0, STAND.1 + 1.));
        f.add_elder(TREE.0, TREE.1, 0.6, 0);
        f.plant(seed, 0.45, |x, y| { let d = (x - TREE.0).hypotenuse(y - TREE.1); if d < 13. || (x - POOL.0).hypotenuse(y - POOL.1) < 6. { 0. } else { 1. } });
        f
    }
}
/// In the dell: the tree, the middle of the pool, and where one comes to it from.
pub const TREE: (f32, f32) = (17.5, 20.5);
pub const POOL: (f32, f32) = (24.5, 25.);
pub const STAND: (f32, f32) = (31.5, 26.5);
/// When the sun has just gone.
pub const DUSK: Weather = Weather { hour: 18.7, cloud: 0.15, rain: 0., snow: 0., mist: 0.1, wind: 0.7, warm: 16. };

impl World {
    /// The dell at dusk, with nobody in it.
    pub fn lab_elder(seed: u32) -> World {
        let mut w = World::lab_glade(seed, DUSK);
        w.open(Floor::elder_dell(seed));
        w.mobs.clear();
        w.player.lamp_up = false;
        w.player.face = (TREE.1 - w.player.y).arctangent2(TREE.0 - w.player.x);
        w.flies_settle();
        w.sim.checkpoint.clear();
        w
    }
}

/// So hot that no water is left in it, in the bank's steps.
const DRY: u8 = gem_matter::bank::SHINES - 1;
/// How much of a flame gets through to a grain: what is alive is wet, and what has been made hot has lost its water. Whoever keeps
/// the damp of every grain answers this instead.
fn dry(s: Stuff, heat: u8) -> f32 {
    let wet = match s { Stuff::Wood | Stuff::Glimmer => WOOD_WET, Stuff::Leaf => LEAF_WET, _ => 1. };
    wet + (1. - wet) * heat.smaller(DRY) as f32 / DRY as f32
}
/// The way through what is joined, from one grain to the ground.
fn way_down(near: &[[u16; 6]], at: &[V], held: impl Fn(usize) -> bool, from: usize) -> Vec<usize> {
    let mut came = vec![usize::MAX; at.len()];
    let mut todo = std::collections::VecDeque::from([from]);
    came[from] = from;
    while let Some(k) = todo.pop_front() {
        if at[k].2 < 0.1 { let (mut way, mut k) = (vec![k], k); while came[k] != k { k = came[k]; way.push(k); } return way; }
        for j in near[k].iter().map(|j| *j as usize).filter(|j| *j < at.len()) { if came[j] == usize::MAX && held(j) { came[j] = k; todo.push_back(j); } }
    }
    vec![from]
}

/// What is done to one. A blow meets the wood where it is, and not the middle of the tree; fire takes what is over the ground that
/// burns. Its wood is alive and wet: it chars where the fire is and no further. Dry moss and leaves do not, and carry it up.
impl World {
    fn elder_holds(&self, i: usize, k: usize) -> bool { self.prop(i).is_none_or(|p| p.body.skin[k].held) }
    /// The first of an elder that a line from the eye meets, and how far off that is.
    pub(crate) fn elder_met(&self, i: usize, angle: f32, reach: f32, wide: f32) -> Option<(usize, f32)> {
        self.elder_along(i, V(self.player.x, self.player.y, crate::tuning::EYE_H - 0.1), angle, reach, wide)
    }
    pub(crate) fn elder_along(&self, i: usize, eye: V, angle: f32, reach: f32, wide: f32) -> Option<(usize, f32)> {
        let t = &self.floor.things[i];
        let ((s, c), (up, flat)) = (angle.sine_cosine(), self.sim.pitch.sine_cosine());
        if (t.x - eye.0).hypotenuse(t.y - eye.1) > plan(figure(t)).size.0 * 0.5 + reach { return None; }
        let dir = V(c * flat, s * flat, up);
        let mut best: Option<(usize, f32)> = None;
        elder_spots(t, |k, q| {
            let d = q - eye;
            let along = d.dot(dir);
            if along <= 0. || along > reach || best.is_some_and(|b| b.1 <= along) || d.dot(d) - along * along > wide * wide || !self.elder_holds(i, k) { return; }
            best = Some((k, along));
        });
        best
    }
    /// A blow at whatever of it is in front. Says whether there was any.
    pub(crate) fn elder_struck(&mut self, i: usize, face: f32, reach: f32, damage: i32, thrust: bool, lit: bool) -> bool {
        let Some((k, _)) = self.elder_met(i, face, reach + DOWN, WIDE) else { return false };
        if lit { self.elder_lit(i, k); }
        let cut = self.aimed(face, thrust);
        self.chip(i, damage, face, cut);
        true
    }
    /// Fire is put to it in one place.
    fn elder_lit(&mut self, i: usize, k: usize) {
        let mut p = self.unprop(i);
        let near = plan(figure(&self.floor.things[i])).near[k];
        for j in near.into_iter().map(|j| j as usize).chain([k]) { if p.body.skin.get(j).is_some_and(|s| s.held && s.heat <= ALIGHT && s.stuff.row().tinder > 0.) { p.body.light(j); } }
        self.props.push(p);
    }
    /// What has been cut or burnt out of it is no longer in anybody's way.
    pub(crate) fn elder_opens(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let Some(p) = self.prop(i) else { return };
        let now = self.floor.elder_blocks(t, |k| p.body.skin[k].held);
        let gone: Vec<usize> = self.floor.elder_covers(t).into_iter().filter(|j| !now.contains(j) && self.floor.flags[*j] & SOLID != 0).collect();
        for j in gone { let (x, y) = ((j as i32 % self.floor.w) as f32 + 0.5, (j as i32 / self.floor.w) as f32 + 0.5); self.unblock(x, y); }
    }
    /// Whether the wood of one stands on a tile, for a fire that looks for some.
    pub(crate) fn elder_on(&self, tx: i32, ty: i32) -> bool {
        let j = (ty * self.floor.w + tx) as usize;
        self.floor.flags[j] & ROUND != 0 && self.floor.things.iter().any(|t| is_elder(t.kind) && !t.gone && (t.x - tx as f32).hypotenuse(t.y - ty as f32) < 9. && self.floor.elder_covers(t).contains(&j))
    }
    /// Lightning goes into its crown.
    pub(crate) fn elder_bolt(&mut self, x: f32, y: f32) {
        let Some(i) = self.floor.things.iter().position(|t| is_elder(t.kind) && !t.gone && (t.x - x).hypotenuse(t.y - y) < 1.) else { return };
        let mut top = (0, 0.);
        elder_spots(&self.floor.things[i], |k, q| if q.2 > top.1 && self.elder_holds(i, k) { top = (k, q.2); });
        let mut at = vec![];
        elder_spots(&self.floor.things[i], |_, q| at.push(q));
        let mut p = self.unprop(i);
        let pl = plan(figure(&self.floor.things[i]));
        let way = way_down(&pl.near, &at, |k| p.body.skin[k].held, top.0);
        for (k, q) in at.iter().enumerate() {
            let s = &p.body.skin[k];
            if !s.held || s.heat > ALIGHT || s.stuff.row().tinder <= 0. { continue; }
            let d = way.iter().map(|j| (*q - at[*j]).len()).fold(f32::MAX, Alike::smaller);
            // There is little water in a leaf, or in the twig that bears it, and much in a trunk, which takes more to dry.
            let little = pl.slots[k].thin || pl.near[k].iter().any(|j| pl.slots.get(*j as usize).is_some_and(|o| o.stuff == Stuff::Leaf));
            let by = if little { (1. - d / PARCHES).larger(0.).sqrt() } else { (1. - d / DRIES).larger(0.).raised(2) };
            if d < SEARS || little && by > KINDLES { p.body.light(k); continue; }
            // Hot enough to boil it off, and not to shine.
            let hot = (DRY as f32 * by) as u8;
            if hot > s.heat { let frail = s.frail; p.body.warms(k, hot, frail); }
        }
        self.props.push(p);
    }
    /// Fire on it, for one elder after the other.
    pub(crate) fn elders_burn(&mut self) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if !is_elder(t.kind) || t.gone { continue; }
            let turn = self.sim.beat.wrapping_add(t.id as u32 * 5);
            if turn % BURNS_EVERY != 0 { continue; }
            let under: Vec<(i32, i32)> = self.fires.iter().filter(|f| f.heat > 0.35 && (f.x as f32 + 0.5 - t.x).hypotenuse(f.y as f32 + 0.5 - t.y) < 8.).map(|f| (f.x, f.y)).collect();
            if under.is_empty() && self.prop(i).is_none_or(|p| p.body.hot == 0 && p.body.warm == 0) { continue; }
            let mut p = self.unprop(i);
            let was = p.body.hot;
            self.elder_burns(i, &mut p, &under);
            World::elder_cools(&mut p);
            // When the last of it goes out it is asked once more, or something might be left in the air.
            let out = was > 0 && p.body.hot == 0;
            let falls = out || turn % (BURNS_EVERY * 5) == 0 && p.body.hot > 0;
            if falls { self.elder_drops(i, &mut p, 0.2, out || turn % (BURNS_EVERY * 20) == 0); }
            self.props.push(p);
            if falls { self.elder_opens(i); }
        }
    }
    fn elder_burns(&mut self, i: usize, p: &mut Prop, under: &[(i32, i32)]) {
        let t = &self.floor.things[i];
        let pl = plan(figure(t));
        let mut lit = vec![];
        if !under.is_empty() { elder_spots(t, |k, q| if q.2 < LICKS && under.contains(&(q.0.floor() as i32, q.1.floor() as i32)) { lit.push(k); }); }
        for k in lit { let s = p.body.skin[k]; if s.held && s.heat <= ALIGHT && s.stuff.row().tinder > 0. && !burnt(&p.body, k) && self.rng().chance(TAKES * s.stuff.row().tinder) { p.body.light(k); } }
        let rain = if self.sky.on { self.sky.rain } else { 0. };
        let burning: Vec<usize> = (0..p.body.skin.len()).filter(|k| p.body.skin[*k].held && p.body.skin[*k].heat > ALIGHT).collect();
        for k in burning {
            for j in pl.near[k] {
                let Some(o) = p.body.skin.get(j as usize).filter(|o| o.held && o.heat <= ALIGHT && !burnt(&p.body, j as usize)) else { continue };
                if self.rng().chance(o.stuff.row().tinder * dry(o.stuff, o.heat) * CATCHES) { p.body.light(j as usize); }
            }
            if self.rng().chance(rain) { p.body.chars(k, false); }
            else if self.rng().chance(ENDS) { if p.body.skin[k].stuff == Stuff::Wood && !self.rng().chance(EATEN) { p.body.chars(k, true); } else { p.body.drop(&pl.slots[k], k); } }
        }
    }
    /// What a strike heated and did not light grows cold, and is as wet as it was.
    fn elder_cools(p: &mut Prop) {
        if p.body.warm == 0 { return; }
        let mut warm = 0;
        for k in 0..p.body.skin.len() {
            let s = &p.body.skin[k];
            if !s.held || s.heat == 0 || s.heat > ALIGHT { continue; }
            let (heat, frail) = (s.heat.saturating_sub(COOLS), s.frail);
            p.body.warms(k, heat, frail);
            warm += (heat > 0) as u32;
        }
        p.body.warm = warm;
    }
    /// What is joined to the ground by nothing any more comes down. `bears`: ask as well whether the rest still carries what is on it,
    /// which takes as long again and is slow to change in wood as wide as this.
    fn elder_drops(&mut self, i: usize, p: &mut Prop, push: f32, bears: bool) {
        let mut parts = vec![];
        let Some(f) = crate::props::stand(&self.floor.things[i], p.sunk, &mut parts) else { return };
        let a = i as f32 * 2.4;
        std::mem::swap(&mut self.sim.pose, &mut parts);
        let (frame, push) = (yaw(self.floor.things[i].face), V(a.cosine() * push, a.sine() * push, 0.));
        if bears { self.comes_apart(f, &mut p.body, frame, push, 0., 0.); } else { self.loose_off(f, &mut p.body, frame, push); }
        std::mem::swap(&mut self.sim.pose, &mut parts);
    }
    /// A bomb that goes off among its roots takes a bite, and no more than that.
    pub(crate) fn elder_blown(&mut self, i: usize, x: f32, y: f32, r: f32) {
        let mut near: Option<(f32, V)> = None;
        elder_spots(&self.floor.things[i], |k, q| { let d = (q - V(x, y, 0.4)).len(); if d < r && near.is_none_or(|n| d < n.0) && self.elder_holds(i, k) { near = Some((d, q)); } });
        let Some((_, q)) = near else { return };
        let eye = V(x, y, 0.4);
        let dir = (q - eye).norm();
        self.chip(i, BOMB_BITES, dir.1.arctangent2(dir.0), Cut::Ball { eye, dir });
    }
}
/// Burnt wood, which does not burn twice.
fn burnt(b: &crate::ether::Body, k: usize) -> bool { b.stain(k).char > 200 }
