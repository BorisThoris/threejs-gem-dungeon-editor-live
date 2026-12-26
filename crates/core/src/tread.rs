//! Feet: where they come down, on what, and what they carry away on their soles. Whoever walks on legs is heard and leaves
//! marks by the same rule, the player too: a stride goes by how tall somebody is, and a step onto a foot that is not there
//! any more is short and comes down hard, which is how a limp sounds.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::Soil;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, senses::*, snow::{KICKS, PRESSES, WADED}};
use gem_matter::{Act, Can, Figure, Stuff, Zone, anatomy, bank::stands_up, plan, pose};
use std::collections::VecDeque;
use std::sync::OnceLock;

/// The mark of one foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print { pub x: f32, pub y: f32, pub face: f32, /// Half as wide as it is long.
    pub long: f32, pub stuff: Stuff, /// How much of it there was on the sole, 0 to 1.
    pub much: f32, /// World time when it was made.
    pub at: f32 }
crate::pack::pack!(Print { x, y, face, long, stuff, much, at });
impl Print {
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
}

/// What a foot comes down on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground { pub stuff: Stuff, /// There is nothing under it: boards.
    pub hollow: bool, /// It will not carry anybody much longer.
    pub cracked: bool, /// What stands on it and gives way to a foot.
    pub wet: Option<Stuff> }

/// The slots at the very bottom of each leg.
fn feet(f: Figure) -> &'static [Vec<u16>; 2] {
    static ALL: [OnceLock<[Vec<u16>; 2]>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let (p, mut parts) = (plan(f), vec![]);
        pose(f, Act::Idle, 0., &mut parts);
        let high = |i: &u16| { let s = &p.slots[*i as usize]; parts[s.part as usize].put(s.at).2 };
        [Zone::LegL, Zone::LegR].map(|z| {
            let all: Vec<u16> = (0..p.slots.len() as u16).filter(|i| p.slots[*i as usize].zone == z).collect();
            let low = all.iter().map(high).fold(f32::MAX, Alike::smaller);
            all.into_iter().filter(|i| high(i) < low + 0.12).collect()
        })
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(6, make), None => ALL[f as usize].get_or_init(make) }
}
impl Mob {
    /// Whether it goes on legs at all.
    pub fn legged(&self) -> bool { anatomy(self.figure()).organs.iter().any(|o| o.can == Can::Walk) }
    /// What it puts on the ground on that side: whatever most of what is left of its foot is made of.
    pub fn foot(&self, left: bool) -> Stuff {
        let f = self.figure();
        let mut n = [0u16; Stuff::ALL.len()];
        for i in &feet(f)[!left as usize] {
            let i = *i as usize;
            match self.body.skin.get(i) { Some(s) if s.held => n[s.stuff as usize] += 1, Some(_) => {} None => n[plan(f).slots[i].stuff as usize] += 1 }
        }
        Stuff::ALL.into_iter().rev().max_by_key(|s| n[*s as usize]).filter(|s| n[*s as usize] > 0).unwrap_or(Stuff::Bone)
    }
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
    pub fn faced(&self, i: usize) -> Stuff { if self.bare(i) { self.rocks(i) } else { faced(self.built_at(i)) } }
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
        let (stuff, hollow) = if let Some(l) = self.sod_at(x, y) { (l.is.stuff(), false) } else if self.floor.bare(self.floor.idx(x, y)) { (self.floor.rock_at(x, y, self.floor.bare_at(x, y) - 0.05), false) } else { laid(self.floor.laid_at(x, y)) };
        let on = |t: &&Thing| !t.gone && t.kind == ThingKind::Flag && t.state == 1 && (t.x - x).abs() < 0.5 && (t.y - y).abs() < 0.5;
        let cracked = self.floor.things.iter().find(on).is_some();
        let dry = Ground { stuff, hollow, cracked, wet: None };
        match self.pools.at(x, y) {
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
        self.press(who, x, y, dy.arctangent2(dx), 0.26);
    }
    /// Whoever goes through something has it on their soles, wherever between two steps it lay. Whether there is any.
    fn soaks_sole(&mut self, who: u32, x: f32, y: f32) -> bool {
        let on = match self.pools.at(x, y) { Some((s, deep)) => (deep > 0.03 && s.row().flow.is_some() && s.row().warmth.melts.is_none() && !gem_matter::bank::sears(s)).then_some(s), None => self.wades(x, y).then_some(Stuff::Water) };
        if let Some(s) = on { self.tread.walker(who).sole = Some((s, 1.)); }
        on.is_some()
    }
    /// A sole meets the floor and leaves some of what it has, unless it is standing in it.
    fn press(&mut self, who: u32, x: f32, y: f32, face: f32, long: f32) {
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
        let side = if w.left { -0.09 } else { 0.09 } * long / 0.26;
        if self.tread.prints.len() >= PRINTS_MAX { self.tread.prints.pop_front(); }
        self.tread.prints.push_back(Print { x: x - face.sine() * side, y: y + face.cosine() * side, face, long, stuff, much, at: time });
    }

    pub(crate) fn tread_step(&mut self) {
        self.each(|w| { let who = w.party.feet(); w.soaks_sole(who, w.player.x, w.player.y); });
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.legged() && !m.gone && m.mode != Mode::Dead) {
            let was = self.tread.wet(m.id);
            self.drips(m);
            m.dries(was, self.tread.wet(m.id));
            let far = (m.x - m.px).hypotenuse(m.y - m.py);
            // One that was put somewhere else did not walk there.
            if m.h > 0.2 || !(1e-4..0.5).contains(&far) { continue; }
            self.soaks_sole(m.id + 1, m.x, m.y);
            let whole = |z: Zone| (m.body.share(z) / 0.8).smaller(1.);
            let (l, r) = if m.body.skin.is_empty() { (1., 1.) } else { (whole(Zone::LegL), whole(Zone::LegR)) };
            let size = plan(m.figure()).size.1;
            let w = self.tread.walker(m.id + 1);
            w.gone += far;
            let (next, drags) = (if w.left { r } else { l }, l + r < 0.4);
            let stride = if drags { DRAGS } else { size * STRIDE * (1. - (1. - next) * HOBBLES) };
            if w.gone < stride { continue; }
            w.gone = 0.;
            let (x, y) = (m.x, m.y);
            self.press(m.id + 1, x, y, (y - m.py).arctangent2(x - m.px), size * 0.19);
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
        let soaks = m.h < 0.4 && self.doused_at(m.x, m.y);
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
