//! Feet: where they come down, on what, and what they carry away on their soles. Whoever walks on legs is heard and leaves
//! marks by the same rule, the player too: a stride goes by how tall somebody is, and a step onto a foot that is not there
//! any more is short and comes down hard, which is how a limp sounds.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::Soil;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, senses::*, snow::{KICKS, PRESSES, WADED}};
use gem_matter::{Act, Can, Figure, Stuff, V, Zone, anatomy, bank::stands_up, plan, pose};
use std::collections::VecDeque;
use std::sync::OnceLock;

/// The mark of one foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print { pub x: f32, pub y: f32, pub face: f32, /// Length of the print.
    pub long: f32, pub stuff: Stuff, /// How much of it there was on the sole, 0 to 1.
    pub much: f32, /// World time when it was made.
    pub at: f32, /// Sole cells from heel to toe, three rows per word, matching case 10 of fx.wgsl.
    pub sole: [u32; 2] }
crate::pack::pack!(Print { x, y, face, long, stuff, much, at, sole });
/// Three rows of eight cells fit exactly into each of the two flat f32 shader inputs.
const SOLE: (i32, i32) = (8, 6);
const HALF: u32 = 24;
const _: () = assert!(SOLE.0 * SOLE.1 == 2 * HALF as i32);
impl Print {
    pub(crate) fn sane(&self) -> bool {
        self.sole != [0; 2] && self.sole.iter().all(|n| *n < 1 << HALF)
            && self.long.is_finite() && self.long > 0. && self.face.is_finite() && self.at.is_finite() && (0. ..=1.).contains(&self.much)
    }
    /// How plainly it can still be seen, 0 to 1.
    pub fn shows(&self, time: f32) -> f32 { let lasts = self.stuff.row().flow.map_or(PRINT_LASTS, |f| f.lasts.smaller(PRINT_LASTS)); self.much * (1. - (time - self.at) / lasts).clamp(0., 1.) }
}

/// Somebody with feet: a creature's id and one, or 0 for the player.
#[derive(Clone, Copy)]
struct Walker { who: u32, gone: f32, left: bool, sole: Option<(Stuff, f32)>, wet: f32, drip: f32 }
crate::pack::pack!(Walker { who, gone, left, sole, wet, drip });
#[derive(Clone, Default)]
pub struct Treads { pub prints: VecDeque<Print>, walkers: Vec<Walker> }
crate::pack::pack!(Treads { prints, walkers });
impl Treads {
    fn walker(&mut self, who: u32) -> &mut Walker {
        let i = self.walkers.iter().position(|w| w.who == who).unwrap_or_else(|| { self.walkers.push(Walker { who, gone: 0., left: false, sole: None, wet: 0., drip: 0. }); self.walkers.len() - 1 });
        &mut self.walkers[i]
    }
    /// Which foot a creature last put down.
    pub fn left(&self, id: u32) -> bool { self.walkers.iter().any(|w| w.who == id + 1 && w.left) }
    /// How wet a creature still is from what it stood in, 0 to 1.
    pub fn wet(&self, id: u32) -> f32 { self.walkers.iter().find(|w| w.who == id + 1).map_or(0., |w| w.wet) }
    /// The same of whoever has that number here, and as wet as that from now on.
    pub(crate) fn wet_of(&self, who: u32) -> f32 { self.walkers.iter().find(|w| w.who == who).map_or(0., |w| w.wet) }
    pub(crate) fn wets(&mut self, who: u32, to: f32) { self.walker(who).wet = to; }
}

/// What a foot comes down on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground { pub stuff: Stuff, /// There is nothing under it: boards.
    pub hollow: bool, /// It will not carry anybody much longer.
    pub cracked: bool, /// What stands on it and gives way to a foot.
    pub wet: Option<Stuff> }

/// Keep the same frame even when the toes or heel are gone. Several grains may land in one cell.
struct Foot { cells: Vec<(u32, u8)>, whole: [u32; 2], /// Tiles from heel to toe, and across.
    size: (f32, f32) }
impl Foot {
    fn new(grains: &[(u32, V)]) -> Self {
        let span = |by: fn(&V) -> f32| grains.iter().map(|g| by(&g.1)).fold((f32::MAX, f32::MIN), |m, v| (m.0.smaller(v), m.1.larger(v)));
        let (long, wide) = (span(|v| v.0), span(|v| v.1));
        let cell = ((long.1 - long.0) / SOLE.0 as f32).larger((wide.1 - wide.0) / SOLE.1 as f32).larger(1e-4);
        let index = |at: f32, (a, b): (f32, f32), n: i32| (((at - (a + b) * 0.5) / cell + n as f32 * 0.5) as i32).clamp(0, n - 1);
        let mut whole = [0; 2];
        let cells = grains.iter().map(|&(i, at)| {
            let bit = (index(at.1, wide, SOLE.1) * SOLE.0 + index(at.0, long, SOLE.0)) as u8;
            Self::press(&mut whole, bit);
            (i, bit)
        }).collect();
        let across = |s: (f32, f32)| if grains.is_empty() { 0. } else { s.1 - s.0 + gem_matter::GRAIN };
        Self { cells, whole, size: (across(long), across(wide)) }
    }
    fn press(on: &mut [u32; 2], bit: u8) { on[(bit as u32 / HALF) as usize] |= 1 << (bit as u32 % HALF); }
    fn sole(&self, body: &crate::ether::Body) -> [u32; 2] {
        // A body with no skin allocated yet is still whole.
        if body.skin.is_empty() { return self.whole; }
        let mut on = [0; 2];
        for &(i, bit) in &self.cells {
            if body.skin[i as usize].held { Self::press(&mut on, bit); }
        }
        on
    }
    /// What most of what is left of it is made of.
    fn mostly(&self, f: Figure, body: &crate::ether::Body) -> Stuff {
        let mut n = [0u16; Stuff::ALL.len()];
        for &(i, _) in &self.cells {
            let i = i as usize;
            match body.skin.get(i) { Some(s) if s.held => n[s.stuff as usize] += 1, Some(_) => {} None => n[plan(f).slots[i].stuff as usize] += 1 }
        }
        Stuff::ALL.into_iter().rev().max_by_key(|s| n[*s as usize]).filter(|s| n[*s as usize] > 0).unwrap_or(Stuff::Bone)
    }
}
/// Project each leg's lowest grains once per blueprint, in the same pose for material and imprint.
fn feet(f: Figure) -> &'static [Foot; 2] {
    static ALL: [OnceLock<[Foot; 2]>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let (p, mut parts) = (plan(f), vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        [Zone::LegL, Zone::LegR].map(|z| {
            let mut grains: Vec<_> = p.slots.iter().enumerate().filter(|(_, s)| s.zone == z).map(|(i, s)| (i as u32, parts[s.part as usize].put(s.at))).collect();
            let low = grains.iter().map(|g| g.1.2).fold(f32::MAX, Alike::smaller);
            grains.retain(|g| g.1.2 < low + 0.12);
            Foot::new(&grains)
        })
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(6, make), None => ALL[f as usize].get_or_init(make) }
}
/// The forefoot on each side of whoever goes on legs that are no limbs of their own to be lost: the lowest grains there.
fn paws(f: Figure) -> [Foot; 2] {
    let (p, mut parts) = (plan(f), vec![]);
    pose(f, Act::Idle, 0., &mut parts);
    let all: Vec<_> = p.slots.iter().enumerate().map(|(i, s)| (i as u32, parts[s.part as usize].put(s.at))).collect();
    let low = all.iter().map(|g| g.1.2).fold(f32::MAX, Alike::smaller);
    let down: Vec<_> = all.into_iter().filter(|g| g.1.2 < low + gem_matter::GRAIN * 1.5).collect();
    let mid = down.iter().map(|g| g.1.0).sum::<f32>() / down.len().larger(1) as f32;
    [1., -1.].map(|side| Foot::new(&down.iter().copied().filter(|g| g.1.0 >= mid && g.1.1 * side >= 0.).collect::<Vec<_>>()))
}
/// What of somebody comes down with a foot, for whoever hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sole { pub of: Stuff, /// Tiles from heel to toe, and across.
    pub long: f32, pub wide: f32, /// How much of that stands on the ground, 0 to 1, and how many points of it side by side at the most: toes, or claws.
    pub covers: f32, pub points: u8, /// All that comes down on it, in grains of stone.
    pub weighs: f32 }
impl Sole {
    fn new(foot: &Foot, on: [u32; 2], of: Stuff, weighs: f32) -> Sole {
        let there = |x: i32, y: i32| { let bit = (y * SOLE.0 + x) as u32; on[(bit / HALF) as usize] >> (bit % HALF) & 1 == 1 };
        let begins = |x: i32| (0..SOLE.1).filter(|y| there(x, *y) && (*y == 0 || !there(x, *y - 1))).count() as u8;
        let left = (on[0].count_ones() + on[1].count_ones()) as f32 / (foot.whole[0].count_ones() + foot.whole[1].count_ones()).larger(1) as f32;
        // The frame is square to its longer side, so what a cell is of the box goes by the box.
        let cell = (foot.size.0 / SOLE.0 as f32).larger(foot.size.1 / SOLE.1 as f32);
        let box_of = (foot.size.0 * foot.size.1).larger(1e-6);
        let whole = ((foot.whole[0].count_ones() + foot.whole[1].count_ones()) as f32 * cell * cell / box_of).smaller(1.);
        Sole { of, long: foot.size.0, wide: foot.size.1, covers: whole * left, points: (0..SOLE.0).map(begins).max().unwrap_or(0), weighs }
    }
}
impl Mob {
    /// The foot on that side as it is now.
    pub fn sole(&self, left: bool) -> Sole {
        static PAWS: [OnceLock<[Foot; 2]>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
        let (f, side) = (self.figure(), !left as usize);
        let legs = &feet(f)[side];
        if !legs.cells.is_empty() { return Sole::new(legs, legs.sole(&self.body), self.foot(left), self.heft()); }
        let of = |paw: &Foot| Sole::new(paw, paw.sole(&self.body), paw.mostly(f, &self.body), self.heft());
        match PAWS.get(f as usize).filter(|_| gem_matter::sheet::of(f).is_none()) { Some(kept) => of(&kept.get_or_init(|| paws(f))[side]), None => of(&paws(f)[side]) }
    }
    /// Whether it goes on legs at all.
    pub fn legged(&self) -> bool { anatomy(self.figure()).organs.iter().any(|o| o.can == Can::Walk) }
    /// What it puts on the ground on that side: whatever most of what is left of its foot is made of.
    pub fn foot(&self, left: bool) -> Stuff { let f = self.figure(); feet(f)[!left as usize].mostly(f, &self.body) }
}

/// What the floors of a biome are laid with, and whether that is over nothing.
pub fn laid(b: Biome) -> (Stuff, bool) {
    match b { Biome::Timber => (Stuff::Wood, true), Biome::Moss => (Stuff::Cloth, false), Biome::Ember => (Stuff::Ash, false), Biome::Bone => (Stuff::Bone, false), Biome::Stone | Biome::Cistern => (Stuff::Stone, false) }
}

/// How high over the ground a wall of rock is asked what it is of.
const HAND: f32 = 1.;
/// What the walls of a biome are faced with.
pub(crate) fn faced(b: Biome) -> Stuff { match b { Biome::Timber => Stuff::Wood, Biome::Cistern | Biome::Ember => Stuff::Brick, Biome::Stone | Biome::Moss | Biome::Bone => Stuff::Stone } }
impl Floor {
    /// Rock that nobody laid or faced with anything: open ground of a cave, or what stands with nothing but that round it.
    pub(crate) fn bare(&self, i: usize) -> bool {
        let rock = |i: usize| self.soil.get(i) == Some(&Soil::Rock);
        if self.soil.is_empty() || self.is_land() || self.tiles[i].open() { return !self.is_land() && rock(i); }
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        let mut round = [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().map(|d| (x + d.0, y + d.1)).filter(|p| p.0 >= 0 && p.1 >= 0 && p.0 < self.w && p.1 < self.h)
            .map(|p| (p.1 * self.w + p.0) as usize).filter(|i| self.tiles[*i].open()).peekable();
        round.peek().is_some() && round.all(rock)
    }
    /// What the walls and the roof at a tile show.
    pub fn faced(&self, i: usize) -> Stuff { if let Some(of) = self.lining_at(i) { of } else if self.bare(i) { self.rocks(i) } else { faced(self.built_at(i)) } }
    /// The rock of a tile, as high up as a hand reaches: of a wall over whatever ground it stands by.
    fn rocks(&self, i: usize) -> Stuff {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        let by = |i: usize| self.tiles[i].open().then(|| self.ground[i]);
        let g = by(i).or_else(|| [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().map(|d| (x + d.0, y + d.1)).filter(|p| p.0 >= 0 && p.1 >= 0 && p.0 < self.w && p.1 < self.h).find_map(|p| by((p.1 * self.w + p.0) as usize)));
        self.rock_at(x as f32 + 0.5, y as f32 + 0.5, g.unwrap_or(0.) + HAND)
    }
}

impl World {
    /// What is underfoot at a point.
    pub fn underfoot(&self, x: f32, y: f32) -> Ground {
        let tile = self.floor.idx(x, y);
        let (stuff, hollow) = if let Some(of) = self.floor.lining_at(tile).or_else(|| self.floor.yard_cut_material(x, y, tile)) { (of, false) }
            else if let Some(l) = self.sod_at(x, y) { (l.is.stuff(), false) }
            else if self.floor.bare(tile) { (self.floor.rock_at(x, y, self.floor.bare_at(x, y) - 0.05), false) }
            else { laid(self.floor.laid_at(x, y)) };
        let on = |t: &&Thing| !t.gone && t.kind == ThingKind::Flag && t.state == 1 && (t.x - x).abs() < 0.5 && (t.y - y).abs() < 0.5;
        let cracked = self.floor.things.iter().find(on).is_some();
        let dry = Ground { stuff, hollow, cracked, wet: None };
        match self.pool_touch(x, y) {
            // Hard enough to stand on is ground of its own.
            Some((s, _)) if s.row().warmth.melts.is_some() || stands_up(s) => Ground { stuff: s, hollow: self.watery(x, y), ..dry },
            Some((s, deep)) if deep > 0.03 => Ground { wet: Some(s), ..dry },
            _ if self.frozen_over(x, y) => Ground { stuff: Stuff::Ice, hollow: true, ..dry },
            _ if self.watery(x, y) => Ground { wet: Some(Stuff::Water), ..dry },
            // What grows thick is what the foot comes down on.
            _ if self.overgrown(x, y) => Ground { stuff: self.growth.at(x, y).map_or(stuff, |g| g.0), hollow: false, ..dry },
            _ => dry,
        }
    }

    /// The player's own foot. How far that is from the last one, `move_player` knows.
    pub(crate) fn tread_mine(&mut self) {
        let (x, y, dx, dy) = (self.player.x, self.player.y, self.player.x - self.player.px, self.player.y - self.player.py);
        let who = self.party.feet();
        let delver = self.delver;
        self.press(who, x, y, dy.arctangent2(dx), 0.26, |left| feet(crate::seen::figure(delver))[!left as usize].whole);
    }
    /// The foot the player last put down, with whatever has grown on that leg in place of flesh, and whether it was the left one.
    pub fn my_sole(&self) -> (Sole, bool) {
        let (who, f) = (self.party.feet(), crate::seen::figure(self.delver));
        let left = self.tread.walkers.iter().any(|w| w.who == who && w.left);
        let foot = &feet(f)[!left as usize];
        let boot = foot.cells.first().map_or(Stuff::Cloth, |c| plan(f).slots[c.0 as usize].stuff);
        let of = self.player.limbs.of(crate::limbs::Place::Legs).filter(|l| l.share() > 0.35).map_or(boot, |l| l.stuff);
        (Sole::new(foot, foot.whole, of, self.player_heft()), left)
    }
    /// Whoever goes through something has it on their soles, wherever between two steps it lay. Whether there is any.
    fn soaks_sole(&mut self, who: u32, x: f32, y: f32) -> bool {
        let on = match self.pool_touch(x, y) { Some((s, deep)) => (deep > 0.03 && s.row().flow.is_some() && s.row().warmth.melts.is_none() && !gem_matter::bank::sears(s)).then_some(s), None => self.wades(x, y).then_some(Stuff::Water) };
        if let Some(s) = on { self.tread.walker(who).sole = Some((s, 1.)); }
        on.is_some()
    }
    /// A sole meets the floor and leaves some of what it has, unless it is standing in it.
    fn press(&mut self, who: u32, x: f32, y: f32, face: f32, long: f32, sole: impl FnOnce(bool) -> [u32; 2]) {
        let (wet, time) = (self.soaks_sole(who, x, y), self.time);
        let w = self.tread.walker(who);
        w.left = !w.left;
        let f = self.snow.at(x, y);
        if f.deep > WADED && f.packed < PRESSES as u8 { self.snow_flung(x, y, KICKS.0, KICKS.1, KICKS.2); }
        self.snow.trodden(x, y);
        self.litter_trod(who, x, y, face);
        self.blades_pressed(x, y);
        if wet { return; }
        let black = self.traces.trod(x, y);
        let w = self.tread.walker(who);
        // Soot sticks to a sole that has nothing else on it, and comes off again further on.
        if black && w.sole.is_none_or(|s| s.0 == Stuff::Ash) { w.sole = Some((Stuff::Ash, SOOTY)); return; }
        let Some((stuff, much)) = w.sole else { return };
        w.sole = Some((stuff, much - 1. / SOLE_LASTS)).filter(|s| s.1 > 0.05);
        // Where there is no foot any more nothing is pressed on the floor.
        let sole = sole(w.left);
        if sole == [0; 2] { return; }
        let side = if w.left { -0.09 } else { 0.09 } * long / 0.26;
        if self.tread.prints.len() >= PRINTS_MAX { self.tread.prints.pop_front(); }
        self.tread.prints.push_back(Print { x: x - face.sine() * side, y: y + face.cosine() * side, face, long, stuff, much, at: time, sole });
    }

    pub(crate) fn tread_step(&mut self) {
        self.each(|w| { let who = w.party.feet(); w.soaks_sole(who, w.player.x, w.player.y); w.soaks_me(); });
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.legged() && !m.gone && m.mode != Mode::Dead) {
            let was = self.tread.wet(m.id);
            self.drips(m);
            m.dries(was, self.tread.wet(m.id));
            let far = (m.x - m.px).hypotenuse(m.y - m.py);
            // One that was put somewhere else did not walk there.
            if m.h > 0.2 || !(1e-4..0.5).contains(&far) { continue; }
            self.soaks_sole(m.id + 1, m.x, m.y);
            let [l, r] = m.leg_support();
            let size = plan(m.figure()).size.1;
            let w = self.tread.walker(m.id + 1);
            w.gone += far;
            let drags = m.crawl_low() > 0. || !m.has_control();
            let next = if w.left { r } else { l };
            let stride = if drags { DRAGS } else { size * STRIDE * (1. - (1. - next) * HOBBLES) };
            if w.gone < stride { continue; }
            w.gone = 0.;
            let (x, y) = (m.x, m.y);
            if !drags {
                // The sound of a limp still alternates, but only the foot that is there leaves a mark.
                let other = if w.left { l } else { r };
                if next < crate::tuning::footing::PURCHASE && other >= crate::tuning::footing::PURCHASE {
                    let was = w.left;
                    w.left = !was;
                    self.press(m.id + 1, x, y, (y - m.py).arctangent2(x - m.px), size * 0.19, |left| feet(m.figure())[!left as usize].sole(&m.body));
                    self.tread.walker(m.id + 1).left = !was;
                } else if next >= crate::tuning::footing::PURCHASE { self.press(m.id + 1, x, y, (y - m.py).arctangent2(x - m.px), size * 0.19, |left| feet(m.figure())[!left as usize].sole(&m.body)); }
            }
            let (kind, n) = if size >= HEAVY { (Ev::WardenStep, if drags { -1. } else { (m.mode == Mode::Chase) as u8 as f32 }) } else { (Ev::Tread, if drags { -1. } else { next }) };
            self.events.push(Event { kind, x, y, n, h: 0., cells: m.id as u64, mob: Some(m.kind) });
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        // Whoever is not there any more has no feet.
        if self.tread.walkers.len() > self.mobs.len() + 1 { let mobs = &self.mobs; self.tread.walkers.retain(|w| crate::party::walks(w.who) || mobs.iter().any(|m| m.id + 1 == w.who)); }
        let time = self.time;
        while self.tread.prints.front().is_some_and(|p| p.shows(time) <= 0.) { self.tread.prints.pop_front(); }
    }
    /// What has stood in water is wet, and drips until it is not; fire dries it at once, and so does what glows inside it.
    fn drips(&mut self, m: &Mob) {
        let soaks = m.h < 0.4 && self.soaked_at(m.x, m.y);
        if !soaks && !self.tread.walkers.iter().any(|w| w.who == m.id + 1 && w.wet > 0.) { return; }
        let w = self.tread.walker(m.id + 1);
        if soaks { (w.wet, w.drip) = (1., 0.); return; }
        w.wet = if m.burning() || m.sap().is_some_and(gem_matter::bank::sears) { 0. } else { (w.wet - DT / SOAKED).larger(0.) };
        w.drip += DT * w.wet;
        if w.drip < DRIPS_EVERY { return; }
        w.drip = 0.;
        // There may be room to fly through a gap without room to drip onto the ground.
        if self.shut(m.x, m.y, 0.5) { return; }
        let a = (self.sim.beat.wrapping_mul(0x9e37_79b1) >> 20) as f32;
        let (x, y) = self.home(m.x + a.cosine() * 0.15, m.y + a.sine() * 0.15, 0.5, (m.x, m.y));
        let rgb = Stuff::Water.row().flow.map_or([60; 3], |f| f.rgb);
        self.free(crate::ether::Grain::dust(x, y, 0.5, (0., 0., 0.), Stuff::Water, rgb));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;

    /// Walks a creature `far` east, a little a step, and says how far apart its feet came down.
    fn walk(w: &mut World, id: u32, far: f32) -> Vec<(f32, f32)> {
        let (mut out, mut last) = (vec![], None);
        for _ in 0..(far / 0.02) as usize {
            let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
            (m.px, m.py) = (m.x, m.y);
            m.x += 0.02;
            w.events.clear();
            w.tread_step();
            for e in w.events.iter().filter(|e| e.kind == Ev::Tread) { if let Some(l) = last { out.push((e.x - l, e.n)); } last = Some(e.x); }
        }
        out
    }
    fn alone() -> (World, u32) { let mut w = World::lab(5); w.mobs.clear(); let id = w.lab_beast(MobKind::Bonehand, 3.5, 7.); (w, id) }

    #[test]
    fn a_limp_is_uneven_and_a_whole_walk_is_not() {
        let (mut w, id) = alone();
        let even = walk(&mut w, id, 9.);
        assert!(even.len() > 6 && even.iter().all(|s| (s.0 - even[0].0).abs() < 0.03 && s.1 == 1.), "{even:?}");
        let (mut w, id) = alone();
        w.mobs[0].strip(&[Zone::LegL]);
        let limp = walk(&mut w, id, 9.);
        assert!(limp.windows(2).all(|p| (p[0].0 - p[1].0).abs() > 0.2 && (p[0].1 < 0.1) != (p[1].1 < 0.1)), "{limp:?}");
        let (mut w, id) = alone();
        w.mobs[0].strip(&[Zone::LegL, Zone::LegR]);
        assert!(walk(&mut w, id, 9.).iter().all(|s| s.1 == -1.), "it drags itself");
    }

    #[test]
    fn soles_carry_what_they_stood_in_and_it_wears_off() {
        let (mut w, id) = alone();
        walk(&mut w, id, 2.);
        assert!(w.tread.prints.is_empty(), "a dry sole leaves nothing");
        w.lab_pour(Stuff::Blood, 6.5, 7.);
        walk(&mut w, id, 10.);
        let p: Vec<Print> = w.tread.prints.iter().copied().collect();
        assert!(p.len() >= 4 && p.iter().all(|p| p.stuff == Stuff::Blood) && p.windows(2).all(|q| q[0].much > q[1].much && q[0].y != q[1].y), "{p:?}");
        assert!(p.len() <= SOLE_LASTS as usize && p[0].shows(w.time) > 0.5 && p[0].shows(w.time + PRINT_LASTS) == 0.);
        w.time += PRINT_LASTS * 2.;
        w.tread_step();
        assert!(w.tread.prints.is_empty(), "they fade");
    }

    #[test]
    fn a_sole_says_how_big_it_is_and_what_stands_on_it() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let ids = [MobKind::Rat, MobKind::Bonehand, MobKind::Warden].map(|k| w.lab_beast(k, 3.5, 7.));
        let of = |w: &World, id: u32| w.mobs.iter().find(|m| m.id == id).unwrap().sole(true);
        let [rat, bones, warden] = ids.map(|id| of(&w, id));
        for s in [rat, bones, warden, w.my_sole().0] { assert!(s.long > 0. && s.wide > 0. && (0.01..=1.).contains(&s.covers) && (1..=3).contains(&s.points) && s.weighs > 0., "{s:?}"); }
        assert!(rat.long < bones.long && bones.long < warden.long && rat.weighs < bones.weighs && bones.weighs < warden.weighs, "{rat:?} {bones:?} {warden:?}");
        assert!(bones.of == Stuff::Bone && w.my_sole().0.of != Stuff::Bone);
        let m = w.mobs.iter_mut().find(|m| m.id == ids[1]).unwrap();
        m.strip(&[Zone::LegL]);
        assert!(of(&w, ids[1]).covers < bones.covers * 0.5 && of(&w, ids[1]).weighs < bones.weighs);
    }

    #[test]
    fn a_print_is_of_what_is_left_of_the_foot() {
        let (mut w, id) = alone();
        let f = w.mobs[0].figure();
        let foot = &feet(f)[0];
        let whole = foot.whole;
        assert_eq!(foot.sole(&w.mobs[0].body), whole);
        assert!(whole[0].count_ones() + whole[1].count_ones() >= 8);
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let p = plan(f);
        let ahead = |i: u32| { let s = &p.slots[i as usize]; parts[s.part as usize].put(s.at).0 };
        let mid = foot.cells.iter().map(|&(i, _)| ahead(i)).sum::<f32>() / foot.cells.len() as f32;
        let mut body = crate::ether::Body::of(f, true, 0);
        for &(i, _) in &foot.cells { if ahead(i) > mid { body.drop(&p.slots[i as usize], i as usize); } }
        let half = foot.sole(&body);
        assert!(half != [0; 2] && half != whole && half[0] & !whole[0] == 0 && half[1] & !whole[1] == 0, "{whole:?} {half:?}");
        w.mobs[0].body = body;
        w.lab_pour(Stuff::Blood, 4.5, 7.);
        walk(&mut w, id, 6.);
        assert!(w.tread.prints.iter().any(|p| p.sole == half));
        let saved = World::save_unpack(&w.save_pack()).0.expect("a wet print can be saved");
        assert_eq!(saved.tread.prints, w.tread.prints);
        w.mobs[0].strip(&[Zone::LegL, Zone::LegR]);
        assert_eq!(foot.sole(&w.mobs[0].body), [0; 2]);
        w.tread.prints.clear();
        w.lab_pour(Stuff::Blood, 10.5, 7.);
        walk(&mut w, id, 5.);
        assert!(w.tread.prints.is_empty());
    }

    #[test]
    fn each_half_of_a_print_survives_as_a_shader_number() {
        let (mut w, id) = alone();
        w.lab_pour(Stuff::Blood, 5., 7.);
        walk(&mut w, id, 5.);
        let full = [(1 << 24) - 1; 2];
        w.tread.prints[0].sole = full;
        let saved = World::save_unpack(&w.save_pack()).0.unwrap();
        assert_eq!(saved.tread.prints[0].sole.map(|n| n as f32 as u32), full);
        for invalid in [[0; 2], [1 << 24, 1], [1, 1 << 24]] {
            w.tread.prints[0].sole = invalid;
            assert!(World::save_unpack(&w.save_pack()).0.is_none());
        }
    }

    #[test]
    fn the_ground_is_what_lies_on_it() {
        let mut w = World::lab(5);
        assert_eq!(w.underfoot(9.5, 7.), Ground { stuff: Stuff::Stone, hollow: false, cracked: false, wet: None });
        w.lab_pour(Stuff::Oil, 9.5, 7.);
        assert_eq!(w.underfoot(9.5, 7.).wet, Some(Stuff::Oil));
        w.lab_pour(Stuff::Ice, 5.5, 7.);
        assert_eq!((w.underfoot(5.5, 7.).stuff, w.underfoot(5.5, 7.).wet), (Stuff::Ice, None));
        w.growth_sow(Stuff::Creeper, 13.5, 7., 60.);
        assert_eq!(w.underfoot(13.5, 7.).stuff, Stuff::Creeper);
        assert_eq!(w.mobs[0].foot(true), w.mobs[0].foot(false));
    }

    #[test]
    fn whoever_has_stood_in_water_drips_until_dry() {
        let (mut w, id) = alone();
        w.lab_pour(Stuff::Water, 3.5, 7.);
        w.tread_step();
        assert_eq!(w.tread.wet(id), 1.);
        w.mobs[0].x += 4.;
        let n = w.grains.len();
        for _ in 0..60 * 4 { w.tread_step(); }
        assert!((0.5..0.9).contains(&w.tread.wet(id)) && w.grains.len() > n);
        for _ in 0..60 * 14 { w.tread_step(); }
        assert_eq!(w.tread.wet(id), 0.);
    }
}
