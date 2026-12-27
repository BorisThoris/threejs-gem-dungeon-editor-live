//! What the ground of a floor is like, before anybody built on it: where it is wet, where it is hot, where there is ore in the
//! rock and where ether comes up through it. There is one map of this to a floor, and whoever puts anything anywhere for a
//! reason of that kind asks it.
//!
//! It has reasons of its own. Water gathers in one place and runs down from there to where it goes through the floor, and
//! under that is where it gathers on the next. Heat has one source, which is further down than anybody has been, so it is
//! in the same part of every floor and reaches further on each. The two shut each other out but for where they meet. Ore runs in
//! seams from one side to the other, through rock that is neither soaked nor molten. Ether comes up at a point or two.
//!
//! `Ground` is that, in cells of the mission's grid, where there is a room to a cell: it is there before the rooms are, and
//! they are built to suit it. `Nature` is the same laid under the floor once the rooms have their places. Both come from the
//! seed by streams of their own, so nothing here moves any other roll; and it is all + - * / and roots, so it is the same everywhere.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::hill::{Hill, Lean};
use crate::made::Made;
use crate::map::{Biome, Floor, MobKind, Room, RoomKind, ThingKind, Tile};
use crate::place::Blend;
use crate::rng::{Rng, hash};
use crate::state::World;
use crate::tuning::FLOORS;
use crate::tuning::nature::*;
use gem_matter::bank::sears;
use gem_matter::{Figure, Meet, Stuff, meet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Bent { Wet, Hot, Ore, Ether }
impl Bent {
    pub const ALL: [Bent; 4] = [Bent::Wet, Bent::Hot, Bent::Ore, Bent::Ether];
    pub fn name(self) -> &'static str { match self { Bent::Wet => "wet", Bent::Hot => "hot", Bent::Ore => "ore", Bent::Ether => "ether" } }
}
/// How much something likes each of them to be there, in the order of `Bent`; less than nothing if it would rather not.
pub type Wants = [f32; 4];
fn weigh(has: [f32; 4], wants: Wants) -> f32 { has[0] * wants[0] + has[1] * wants[1] + has[2] * wants[2] + has[3] * wants[3] }

// ------------------------------------------------------------ why it is as it is
type At = (f32, f32);
fn apart(a: At, b: At) -> f32 { let (x, y) = (a.0 - b.0, a.1 - b.1); (x * x + y * y).sqrt() }
/// A line of points as its stretches: where each begins, how far it goes, and one over the square of its length.
type Line = Vec<[f32; 5]>;
fn line(p: &[At]) -> Line { p.windows(2).map(|s| { let (dx, dy) = (s[1].0 - s[0].0, s[1].1 - s[0].1); [s[0].0, s[0].1, dx, dy, 1. / (dx * dx + dy * dy).larger(1e-6)] }).collect() }
/// How far a point is from a line, and how far down that line the nearest of it is, 0 to 1.
fn beside(p: At, line: &Line) -> (f32, f32) {
    let mut best = (f32::MAX, 0.);
    for (k, s) in line.iter().enumerate() {
        let (x, y) = (p.0 - s[0], p.1 - s[1]);
        let t = ((x * s[2] + y * s[3]) * s[4]).clamp(0., 1.);
        let (x, y) = (x - s[2] * t, y - s[3] * t);
        let d = x * x + y * y;
        if d < best.0 { best = (d, k as f32 + t); }
    }
    (best.0.sqrt(), best.1 / line.len() as f32)
}
/// All of it near by, half of it at `r`, and soon nothing.
fn fades(d: f32, r: f32) -> f32 { let t = d / r; 1. / (1. + t * t * t * t) }

pub struct Ground { nth: usize, /// From where the water gathers to where it goes through the floor.
    lean: Lean, /// What kind of hill it is under.
    pub hill: Hill, run: Line, hearth: At, lodes: Vec<Line>, wells: Vec<At> }
impl Ground {
    pub fn of(seed: u32, depth: u32) -> Ground {
        // In shares of the floor, for they do not all have as many rooms across.
        let any = |r: &mut Rng| (r.between(0.12, 0.88), r.between(0.12, 0.88));
        let furthest = |r: &mut Rng, from: &[At]| {
            let least = |p: &At| from.iter().map(|q| apart(*p, *q)).fold(9., Alike::smaller);
            (0..5).map(|_| any(r)).fold(None, |b: Option<At>, p| if b.is_some_and(|b| least(&b) >= least(&p)) { b } else { Some(p) }).unwrap()
        };
        let mut all = Rng::named(seed, "nature");
        let mut spring = any(&mut all);
        let hearth = furthest(&mut all, &[spring]);
        let mut drain = furthest(&mut all, &[spring, hearth]);
        for d in 2..=depth { (spring, drain) = (drain, furthest(&mut Rng::named(seed, &format!("drain{d}")), &[drain, hearth])); }

        let (cols, rows) = crate::delve::grid(depth);
        let cell = |p: At| (p.0 * cols as f32, p.1 * rows as f32);
        let mut rng = Rng::named(seed, &format!("nature{depth}"));
        // Nothing down here goes straight.
        let bent = |r: &mut Rng, a: At, b: At, by: f32| {
            let side = (a.1 - b.1, b.0 - a.0);
            line(&(0..5).map(|k| { let (t, s) = (k as f32 / 4., if k % 4 == 0 { 0. } else { r.between(-by, by) }); cell((a.0 + (b.0 - a.0) * t + side.0 * s, a.1 + (b.1 - a.1) * t + side.1 * s)) }).collect::<Vec<At>>())
        };
        let run = bent(&mut rng, spring, drain, 0.25);
        let nth = depth.clamp(1, FLOORS) as usize - 1;
        let hill = Hill::of(seed);
        let lean = hill.lean();
        // From one side to the one over against it.
        let lodes = (0..hill.lodes(LODES[nth])).map(|k| {
            let (a, b) = (rng.between(0.05, 0.95), rng.between(0.05, 0.95));
            if k % 2 == 0 { bent(&mut rng, (0., a), (1., b), 0.18) } else { bent(&mut rng, (a, 0.), (b, 1.), 0.18) }
        }).collect();
        let mut wells: Vec<At> = vec![];
        for _ in 0..WELLS[nth] + lean.wells { let p = furthest(&mut rng, &wells); wells.push(p); }
        Ground { nth, lean, hill, run, hearth: cell(hearth), lodes, wells: wells.into_iter().map(cell).collect() }
    }
    /// What there is at a point, in cells: 0 to 1 of each, in the order of `Bent`.
    pub fn at(&self, p: At) -> [f32; 4] {
        let (d, down) = beside(p, &self.run);
        // The further it has run the less there is of it.
        let wet = fades(apart(p, (self.run[0][0], self.run[0][1])), POND[self.nth] * self.lean.pond).larger(fades(d, RUN[self.nth] * self.lean.run) * (0.95 - 0.25 * down));
        let hot = fades(apart(p, self.hearth), HEARTH[self.nth] * self.lean.hearth);
        let (wet, hot) = (wet * (1. - SHUTS * hot * hot), hot * (1. - SHUTS * wet * wet));
        let ore = self.lodes.iter().map(|l| fades(beside(p, l).0, LODE)).fold(0., Alike::larger);
        let ether = self.wells.iter().map(|w| fades(apart(p, *w), WELL[self.nth])).fold(0., Alike::larger);
        [wet, hot, ore * (1. - SHUTS * wet.larger(hot) * wet.larger(hot)), ether]
    }
    /// The same for a cell of the grid.
    pub fn cell(&self, cx: i32, cy: i32) -> [f32; 4] { self.at((cx as f32 + 0.5, cy as f32 + 0.5)) }

    /// Under a floor whose rooms have their places. No grid is left to be seen by then, so each room says where in it the ground
    /// about it is, and the nearest has the most to say.
    pub fn lay(&self, w: i32, h: i32, rooms: &[Room]) -> Nature {
        let mid = |r: &Room| (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
        // Tiles to a cell, across and down.
        let pitch = |of: &dyn Fn(&Room) -> (i32, f32)| {
            let (mut lo, mut hi) = (of(&rooms[0]), of(&rooms[0]));
            for r in rooms { let v = of(r); if v.0 < lo.0 { lo = v; }
                if v.0 > hi.0 { hi = v; } }
            if hi.0 > lo.0 { ((hi.1 - lo.1) / (hi.0 - lo.0) as f32).larger(8.) } else { 20. }
        };
        let (px, py) = (pitch(&|r| (r.cx, mid(r).0)), pitch(&|r| (r.cy, mid(r).1)));
        let marks: Vec<[f32; 4]> = rooms.iter().map(|r| { let m = mid(r); [m.0, m.1, r.cx as f32 + 0.5 - m.0 / px, r.cy as f32 + 0.5 - m.1 / py] }).collect();
        let mut row: Vec<[f32; 3]> = vec![];
        Nature::laid(w, h, |x, y, i| {
            // A whole row at once, a room at a time: that is many times quicker, and this is done for every floor there might have been.
            if i == 0 {
                row.clear();
                row.resize(((w + ACROSS - 1) / ACROSS) as usize, [0.; 3]);
                for m in &marks { for (c, r) in row.iter_mut().enumerate() {
                    let (dx, dy) = (mid_of(c as i32) - m[0], y - m[1]);
                    let k = 1. / (dx * dx + dy * dy + 1.);
                    let k = k * k;
                    r[0] += k * m[2]; r[1] += k * m[3]; r[2] += k;
                } }
            }
            let r = row[i];
            self.at((x / px + r[0] / r[2], y / py + r[1] / r[2]))
        })
    }
}

// ------------------------------------------------------------ the map of it
fn mid_of(square: i32) -> f32 { (square * ACROSS) as f32 + ACROSS as f32 / 2. }
/// Four numbers from 0 to 255 for every square of `ACROSS` tiles, in the order of `Bent`.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Nature { pub w: i32, pub h: i32, pub cells: Vec<[u8; 4]> }
crate::pack::pack!(Nature { w, h, cells });
impl Nature {
    /// For a place so many tiles across and down that has no rooms to go by. A floor that has is laid by `Ground::lay`.
    pub fn draw(seed: u32, depth: u32, w: i32, h: i32) -> Nature {
        let (g, (cols, rows)) = (Ground::of(seed, depth), crate::delve::grid(depth));
        Nature::laid(w, h, |x, y, _| g.at((x / w as f32 * cols as f32, y / h as f32 * rows as f32)))
    }
    /// `at`: what there is at a point, which is the middle of the so-manyeth square of its row. They are asked for in order.
    fn laid(w: i32, h: i32, mut at: impl FnMut(f32, f32, usize) -> [f32; 4]) -> Nature {
        let (cw, ch) = ((w + ACROSS - 1) / ACROSS, (h + ACROSS - 1) / ACROSS);
        Nature { w: cw, h: ch, cells: (0..cw * ch).map(|i| at(mid_of(i % cw), mid_of(i / cw), (i % cw) as usize).map(|v| (v * 255.) as u8)).collect() }
    }
    fn cell(&self, x: f32, y: f32) -> [u8; 4] {
        let (cx, cy) = ((x as i32 / ACROSS).clamp(0, (self.w - 1).max(0)), (y as i32 / ACROSS).clamp(0, (self.h - 1).max(0)));
        self.cells.get((cy * self.w + cx) as usize).copied().unwrap_or_default()
    }
    /// How much of it there is at a point, 0 to 1.
    pub fn at(&self, x: f32, y: f32, b: Bent) -> f32 { self.cell(x, y)[b as usize] as f32 / 255. }
    /// All four of them.
    pub fn has(&self, x: f32, y: f32) -> [f32; 4] { self.cell(x, y).map(|v| v as f32 / 255.) }
    /// Water has got to the heat here, or the heat to the water: steam, and rock that was running a moment ago.
    pub fn steams(&self, x: f32, y: f32) -> bool { let n = self.has(x, y); n[0] > MEETS && n[1] > MEETS }
    /// How far two of them overlap, 0 to 1. What is rare is where that is much.
    pub fn rare(&self, x: f32, y: f32) -> f32 { let mut n = self.has(x, y); n.sort_by(Same::against); n[2] }
    /// Whichever of some places is best for something that wants this of the ground, or nearly: `by` is what a roll weighs.
    pub fn pick(&self, rng: &mut Rng, places: impl IntoIterator<Item = At>, wants: Wants, by: f32) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (i, p) in places.into_iter().enumerate() {
            let s = weigh(self.has(p.0, p.1), wants) + rng.unit() * by;
            if best.is_none_or(|b| s > b.0) { best = Some((s, i)); }
        }
        best.map(|b| b.1)
    }
}
impl Floor {
    fn nature_mid(&self, room: usize) -> At { let r = &self.rooms[room]; (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.) }
    /// How much of it there is in a room, 0 to 1.
    pub fn room_has(&self, room: usize, b: Bent) -> f32 { let (x, y) = self.nature_mid(room); self.nature.at(x, y, b) }
    /// What a room is more than anything else, if it is much of anything. A room that is not for the map to show says nothing.
    pub fn room_bent(&self, room: usize) -> Option<Bent> {
        if !self.rooms[room].visited && matches!(self.rooms[room].kind, RoomKind::Secret | RoomKind::Vault) { return None; }
        Bent::ALL.into_iter().map(|b| (self.room_has(room, b), b)).filter(|n| n.0 > MARKED).max_by(|a, b| a.0.against(&b.0)).map(|n| n.1)
    }
    /// How well a room would do for something, beside the other rooms of the floor.
    pub(crate) fn nature_suits(&self, room: usize, wants: Wants) -> f32 {
        let of = |r: usize| { let (x, y) = self.nature_mid(r); weigh(self.nature.has(x, y), wants) };
        of(room) - (0..self.rooms.len()).map(of).sum::<f32>() / self.rooms.len() as f32
    }
    /// As many of these rooms as `n`, the wettest.
    pub(crate) fn nature_wettest(&self, mut rooms: Vec<usize>, n: usize) -> Vec<bool> {
        rooms.sort_by(|a, b| self.room_has(*b, Bent::Wet).against(&self.room_has(*a, Bent::Wet)));
        let mut out = vec![false; self.rooms.len()];
        for r in rooms.into_iter().take(n) { out[r] = true; }
        out
    }
    /// What lies about in a passage, where the ground has a say in that. Elsewhere it is whatever they left who built there.
    pub(crate) fn nature_litter(&self, x: i32, y: i32) -> Option<ThingKind> {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        if self.nature.steams(x, y) || self.nature.at(x, y, Bent::Hot) > MARKED { Some(ThingKind::Rubble) } else if self.nature.at(x, y, Bent::Wet) > MARKED { Some(ThingKind::Mushroom) } else { None }
    }
    /// What is in the barrels: as many of water, of oil and of nothing as there were, but water has got into those that stand in it, and
    /// is long gone from those by the heat.
    pub(crate) fn nature_barrels(&mut self) {
        let mut all: Vec<(f32, usize)> = vec![];
        let (mut water, mut oil) = (0, 0);
        for t in self.things.iter().filter(|t| t.kind == ThingKind::Barrel) {
            match crate::props::holds(t) { Some(Stuff::Water) => water += 1, Some(_) => oil += 1, None => {} }
            let whim = Rng::new(self.seed ^ hash("barrel").wrapping_add(t.id as u32)).unit();
            all.push((weigh(self.nature.has(t.x, t.y), [SEEPS, -SEEPS, 0., 0.]) + whim, t.id));
        }
        all.sort_by(|a, b| b.0.against(&a.0));
        let dry = all.len() - oil;
        for (k, (_, i)) in all.into_iter().enumerate() { self.things[i].n = if k < water { 1 } else if k < dry { 3 } else { 2 }; }
    }
    /// Which of the spawns by the water are a light over it instead: a third of them, where there is most ether.
    pub(crate) fn nature_wisps(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.spawns.len()).filter(|i| self.spawns[*i].kind == MobKind::Toad).collect();
        let n = all.iter().filter(|i| { let s = &self.spawns[**i]; (s.x as u32 * 5 + s.y as u32 * 11).wrapping_add(self.seed).is_multiple_of(3) }).count();
        let ether = |i: usize| self.nature.at(self.spawns[i].x, self.spawns[i].y, Bent::Ether);
        all.sort_by(|a, b| ether(*b).against(&ether(*a)));
        all.truncate(n);
        all
    }
}

// ------------------------------------------------------------ who wants what of it
/// What a stuff has to do with the ground. This is told from its row in the bank, so a new one has an answer.
pub fn stuff_wants(s: Stuff) -> Wants {
    let r = s.written();
    let water = |s: Stuff| s.written().warmth.boils.is_some();
    if sears(s) { return [-0.5, 1., 0., 0.]; }
    if water(s) || r.warmth.melts.is_some_and(|m| water(m.1)) { return [1., -0.5, 0., 0.]; }
    // Air that burns comes out of the rock where the ore is, as in any mine, and gathers in the low as water does. Where it is hot it
    // burnt long ago.
    if crate::smoke::only_air(s) && r.airs.as_ref().is_some_and(|a| a.fuel > 0.) { return [0.4, -0.5, 0.4, 0.]; }
    // What grows wants it damp, and all the more if it drinks.
    if r.grows.is_some() { return [if Stuff::ALL.iter().any(|o| water(*o) && meet(s, *o) == Some((Meet::Feed, true))) { 1. } else { 0.6 }, -0.5, 0., 0.]; }
    if r.flow.is_some() { return if r.tinder > 0. { [-0.5, 0.2, 0., 0.] } else { [0.2, 0., 0., r.glow as f32 / 100.] }; }
    if r.glow > 0 { return [0., 0., 0., 1.]; }
    // Metal, and whatever is as hard as a gem.
    if r.warmth.takes > 0.3 { return [0., 0., 0.6, 0.]; }
    if r.gloss > 10 { return [0., 0., 0.7, 0.5]; }
    [0.; 4]
}
/// What a thing has to do with the ground: what every grain of it has, taken together.
pub fn figure_wants(f: Figure) -> Wants {
    let mut n = [0f32; Stuff::ALL.len()];
    for s in &gem_matter::plan(f).slots { n[s.stuff as usize] += 1.; }
    most(Stuff::ALL.iter().map(|s| stuff_wants(*s).map(|w| w * n[*s as usize])).collect())
}
/// Taken together, and the most there is of any of them is 1, so that nobody has more of a say than another.
fn most(all: Vec<Wants>) -> Wants {
    let sum: Wants = std::array::from_fn(|k| all.iter().map(|w| w[k]).sum());
    let most = sum.iter().fold(0f32, |a, w| a.larger(w.abs()));
    if most > 0. { sum.map(|w| w / most) } else { sum }
}
/// Of what a room is made that was built like this on such ground: that above all, and as much of the others of its floor as the ground
/// is for them. This is what the plan of the floor keeps (`Site::blend`), so whoever asks that asks the ground.
pub fn blend(has: [f32; 4], b: Biome, others: &[Biome]) -> Blend {
    let mut out = Blend::of(b);
    for o in others.iter().filter(|o| **o != b) { out.0[*o as usize] = (weigh(has, biome_wants(*o)).clamp(0., 1.) * MIXED * 255.) as u8; }
    out
}
/// Who would build like this, and on what.
pub fn biome_wants(b: Biome) -> Wants {
    match b { Biome::Timber => [-0.6, -0.4, 0., 0.], Biome::Stone => [-0.3, 0., 0.8, 0.], Biome::Moss => [0.7, -0.4, 0., 0.3], Biome::Cistern => [1., -0.5, 0., 0.], Biome::Ember => [-0.5, 1., 0., 0.], Biome::Bone => [0., -0.5, -0.2, 0.7] }
}
/// What lies in each kind of room made of something, and so what it wants of the ground. There is no `_` here on purpose: whoever adds a
/// kind says what is in it, in stuffs, and the bank says the rest.
pub fn made_of(m: Made) -> Vec<Stuff> {
    let lies: &[Stuff] = match m {
        Made::Cistern | Made::Sluice => &[Stuff::Water],
        Made::Oilstore => &[Stuff::Oil],
        Made::Smithy => &[Stuff::Slag, Stuff::Iron],
        Made::Nest => &[Stuff::Bile],
        Made::Kitchen => &[Stuff::Tallow, Stuff::Ember],
        Made::Overgrown => &[Stuff::Creeper],
        Made::Rot => &[Stuff::Blood, Stuff::Fungus],
        Made::Adrift => &[Stuff::Stone],
        Made::Machine => &[Stuff::Water, Stuff::Iron],
        Made::Cellar => &[Stuff::Ice, Stuff::Iron],
        Made::Gullet => &[Stuff::Bile, Stuff::Blood],
        Made::Icehouse => &[Stuff::Ice, Stuff::Water],
        Made::Slagvault | Made::Caldera => &[Stuff::Slag],
        Made::Still => &[Stuff::Venom, Stuff::Balm],
        Made::Sump => &[Stuff::Damp],
        Made::Reliquary => &[Stuff::Lode],
        // A sheet says itself what lies there.
        Made::Draft | Made::Washhouse | Made::Limepit => return crate::plans::of(m).into_iter().flat_map(|p| &p.steps).filter_map(|s| match s.2 { crate::plans::Step::Lie { stuff, .. } => Some(stuff), _ => None }).collect(),
    };
    lies.to_vec()
}
pub fn made_wants(m: Made) -> Wants { most(made_of(m).iter().map(|s| stuff_wants(*s)).collect()) }

impl World {
    /// Whether creeper would have got in here by itself.
    pub(crate) fn nature_damp(&self, x: f32, y: f32) -> bool { self.floor.nature.at(x, y, Bent::Wet) > DAMP }
    /// It comes along the walls of the ways between rooms before it comes to where the water is, and there is more of it the nearer
    /// that is. So the way there can be read.
    pub(crate) fn nature_creeps(&mut self) {
        self.creeps(CREPT, |f, i| f.room_at[i] < 0);
        // A damp cave is overgrown the same way, for nobody ever swept one.
        self.creeps(CREPT_CAVES, |f, i| f.room_at[i] >= 0 && f.wild(i as i32 % f.w, i as i32 / f.w));
    }
    fn creeps(&mut self, most: usize, here: impl Fn(&Floor, usize) -> bool) {
        let (w, was) = (self.floor.w, self.growth.cells.len());
        for i in 0..self.floor.tiles.len() {
            if self.growth.cells.len() > was + most { break; }
            if self.floor.tiles[i] != Tile::Floor || !here(&self.floor, i) { continue; }
            let (x, y) = ((i as i32 % w) as f32 + 0.5, (i as i32 / w) as f32 + 0.5);
            let wet = self.floor.nature.at(x, y, Bent::Wet);
            let Some(d) = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().find(|d| !self.floor.tile(x + d.0, y + d.1).open()) else { continue };
            // Up to a patch to every third tile.
            if wet > DAMP && Rng::new(self.seed ^ hash("creeps").wrapping_add(i as u32)).unit() * 1.5 < wet - DAMP { self.growth_sow(Stuff::Creeper, x + d.0 * 0.35, y + d.1 * 0.35, CREEPS * wet); }
        }
    }
}
