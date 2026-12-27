//! Three things ether does to other matter when it is paid out instead of kept. Set stills it: what is wet freezes, what
//! burns goes out, what is iron turns brittle. Draw calls what is loose. Mend makes whole again whatever is looked at, whoever
//! it belongs to. Each asks what is there and does what that stuff does; none of them has a list of creatures. One button: a
//! tap works the power that is to hand, and held down it brings the next one round. A power that finds nothing costs nothing.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::craft::Store;
use crate::doors::figure as door_figure;
use crate::ether::{Body, Skin, parts};
use crate::map::*;
use crate::nav::{self, clear};
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::building::*;
use crate::tuning::craft::*;
use crate::tuning::heat::BRITTLE;
use gem_matter::bank::sears;
use gem_matter::{Figure, Meet, Stuff, V, Zone, meet, plan};

#[path = "runes.rs"]
mod runes;
pub use runes::{Spell, Rune, Verb, Carrier, Facet};
pub(crate) use runes::Working;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Power { #[default] Set, Draw, Mend }
crate::pack::pack_all!(Power);
impl Power {
    pub const ALL: [Power; 3] = [Power::Set, Power::Draw, Power::Mend];
    pub fn name(self) -> &'static str { match self { Power::Set => "Set", Power::Draw => "Draw", Power::Mend => "Mend" } }
    /// Ether for one use of it.
    pub fn cost(self) -> f32 { match self { Power::Set => SET_COSTS, Power::Draw => DRAW_COSTS, Power::Mend => MEND_COSTS } }
    /// All anybody is told about it.
    pub fn line(self) -> &'static str {
        match self {
            Power::Set => "Set stills what runs, burns or is hot. Iron it has touched is brittle.",
            Power::Draw => "Draw calls loose matter: what lies about comes to you, and what runs gathers where you look.",
            Power::Mend => "Mend makes whole whatever you look at. It does not ask whose it is.",
        }
    }
    fn nothing(self) -> &'static str { match self { Power::Set => "Nothing there to set.", Power::Draw => "Nothing loose there to draw.", Power::Mend => "Nothing there is broken." } }
}

/// What a power is turned on: a place on the floor, and whoever stands there.
#[derive(Clone, Copy, Debug)]
struct Spot { x: f32, y: f32, mob: Option<u32> }
/// Cold that is sent somewhere: how wide it is there, and how far off it still ices a door that is in line.
#[derive(Clone, Copy, Debug)]
struct Cold { at: Spot, r: f32, arm: f32, local: bool, line: bool }
impl Cold { /// Of the power.
    fn set(at: Spot) -> Cold { Cold { at, r: SET_REACH, arm: f32::MAX, local: false, line: false } } }

/// The stuff most of a thing is made of, of those that are kept.
pub(crate) fn made_of(f: Figure) -> Option<Stuff> {
    let mut n = Store::count();
    for s in &plan(f).slots { if s.stuff.hone().is_some() { n[s.stuff as usize] += 1; } }
    (0..n.len()).max_by_key(|i| (n[*i], usize::MAX - i)).filter(|i| n[*i] > 0).map(|i| Stuff::ALL[i])
}

impl World {
    /// The button: down or not. Before it comes up nobody knows whether it was a tap.
    pub(crate) fn power_button(&mut self, down: bool) {
        let c = &mut self.player.craft;
        if down {
            c.held += DT;
            if c.held < HELD_TURNS { return; }
            c.held -= HELD_AGAIN;
            c.turned = true;
            c.power = Power::ALL[(c.power as usize + 1) % Power::ALL.len()];
            let (n, x, y) = (c.power as usize as f32, self.player.x, self.player.y);
            return self.emit(Ev::PowerTurns, x, y, n);
        }
        let tapped = c.held > 0. && !c.turned;
        (c.held, c.turned) = (0., false);
        if tapped { self.work(); }
    }

    /// One use of the power that is to hand.
    pub(crate) fn work(&mut self) {
        let (power, x, y) = (self.player.craft.power, self.player.x, self.player.y);
        if self.player.ether < power.cost() {
            // Marked, so that whoever has never paid for one is told with what.
            self.emit(Ev::Deny, x, y, 1.);
            return self.say(format!("{} takes {} ether.", power.name(), power.cost()));
        }
        match self.foresee() {
            Ok(()) => {
                let at = self.power_spot();
                match power { Power::Set => self.set_still(Cold::set(at), SET_SECS), Power::Draw => self.draw_in(at), Power::Mend => self.make_whole(at) }
                self.player.ether -= power.cost();
                self.events.push(Event { kind: Ev::Worked, x: at.x, y: at.y, h: 0.4, n: power as usize as f32, ..Default::default() });
                self.noise(x, y, WORK_HEARD, true);
            }
            Err(why) => { self.emit(Ev::Deny, x, y, 0.); self.say(why); }
        }
    }

    /// Whether the power to hand would find anything where the player looks, and if not why not. Nothing is touched, and nothing
    /// is worked without asking this first; each power goes by the same finders again when it does its work.
    pub fn foresee(&self) -> Result<(), String> {
        let (at, power) = (self.power_spot(), self.player.craft.power);
        let any = match power { Power::Set => self.would_set(Cold::set(at)), Power::Draw => self.would_draw(at), Power::Mend => return self.would_mend(at) };
        if any { Ok(()) } else { Err(power.nothing().into()) }
    }

    /// Whoever is in front, or the floor the player looks at, or as far as the way is clear.
    fn power_reach(&self) -> f32 {
        if self.player.weapon == crate::Weapon::Staff { POWER_REACH * self.player.handling().reach } else { POWER_REACH }
    }
    fn power_spot(&self) -> Spot {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let floor = self.floor_ahead(self.power_reach());
        let mob = self.mobs.iter().filter(|m| m.fightable() && m.h < 1.6).filter_map(|m| Some((self.in_line(m.x, m.y, 0.5)?, m))).min_by(|a, b| a.0.against(&b.0));
        if let Some((d, m)) = mob && floor.is_none_or(|f| (f.0 - x).hypotenuse(f.1 - y) > d - 0.8) { return Spot { x: m.x, y: m.y, mob: Some(m.id) }; }
        let (tx, ty) = floor.unwrap_or_else(|| { let far = (nav::ray(&self.floor, x, y, face, self.power_reach()) - 0.3).larger(0.1); (x + face.cosine() * far, y + face.sine() * far) });
        Spot { x: tx, y: ty, mob: None }
    }
    /// How far along the player's line of sight something is, if it is within reach of it and no more than `wide` to one side.
    fn in_line(&self, x: f32, y: f32, wide: f32) -> Option<f32> {
        let (dx, dy, (s, c)) = (x - self.player.x, y - self.player.y, self.player.face.sine_cosine());
        let k = dx * c + dy * s;
        // Up to it and not into it: a door and a wall stand in their own way.
        let near = (1. - 0.9 / dx.hypotenuse(dy).larger(0.9)).larger(0.);
        (k > 0. && k < self.power_reach() && (dx * s - dy * c).abs() < wide && clear(&self.floor, self.player.x, self.player.y, self.player.x + dx * near, self.player.y + dy * near, false)).then_some(k)
    }
    /// In sight, and within `r` of the place.
    fn about_spot(&self, at: Spot, x: f32, y: f32, r: f32) -> bool { (x - at.x).hypotenuse(y - at.y) < r && clear(&self.floor, at.x, at.y, x, y, false) }

    // ------------------------------------------------------------ Set
    /// Where cold goes: the places along the way there, and how wide it is at each.
    fn cold_way(&self, Cold { at, r, local, line, .. }: Cold) -> impl Iterator<Item = (f32, f32, f32)> + use<> {
        let (x, y) = (self.player.x, self.player.y);
        let far = if local { 0. } else { (at.x - x).hypotenuse(at.y - y) };
        let strip = if line { SET_PATH * (r / SET_REACH) } else { SET_PATH };
        // Along the way there as well: what is frozen can be walked on.
        (1..=(far / 0.6) as i32).map(move |k| { let u = k as f32 * 0.6 / far; (x + (at.x - x) * u, y + (at.y - y) * u, strip) }).chain([(at.x, at.y, r)])
    }
    fn cold_reaches(&self, c: Cold, x: f32, y: f32, extra: f32) -> bool {
        self.about_spot(c.at, x, y, c.r + extra) || c.line && self.cold_way(c).any(|(a, b, r)| self.about_spot(Spot { x: a, y: b, mob: None }, x, y, r + extra))
    }
    fn hot_cells(&self, c: Cold) -> impl Iterator<Item = (u32, f32)> + '_ { self.pools.cells.iter().filter(|c| sears(c.stuff)).map(|c| (c.at, c.deep)).filter(move |k| { let p = self.pools.spot(k.0); self.cold_reaches(c, p.0, p.1, 0.) }) }
    fn burns_there(&self, c: Cold, i: usize) -> bool { let f = &self.fires[i]; f.fuel > 0. && self.cold_reaches(c, f.x as f32 + 0.5, f.y as f32 + 0.5, 0.5) }
    fn ticks_there(&self, c: Cold, i: usize) -> bool { let t = &self.floor.things[i]; !t.gone && t.kind == ThingKind::Bomb && t.on && self.cold_reaches(c, t.x, t.y, 0.) }
    fn chills_there(&self, c: Cold, m: &Mob) -> bool { m.fightable() && m.h < 1.6 && parts(m.kind) && self.cold_reaches(c, m.x, m.y, 0.) }
    /// A shut door ahead with nobody in it. The damp in it holds it to its frame.
    fn door_to_ice(&self, c: Cold) -> Option<usize> {
        let free = |d: &Door| d.kind == DoorKind::Door && !d.locked && !d.broken && !d.barred && d.open < 0.5;
        let i = if c.local {
            self.floor.doors.iter().enumerate().find(|(i, d)| free(d) && !self.iced(*i) && self.about_spot(c.at, d.center().0, d.center().1, c.r)).map(|d| d.0)?
        } else { self.door_in_line(|d| free(d) && (d.center().0 - self.player.x).hypotenuse(d.center().1 - self.player.y) < c.arm).filter(|i| !self.iced(*i))? };
        let (cx, cy) = self.floor.doors[i].center();
        (!self.mobs.iter().any(|m| m.walks() && !m.gone && (m.x - cx).hypotenuse(m.y - cy) < 0.7)).then_some(i)
    }
    fn would_set(&self, c: Cold) -> bool {
        self.mobs.iter().any(|m| self.chills_there(c, m)) || (0..self.fires.len()).any(|i| self.burns_there(c, i)) || self.hot_cells(c).next().is_some()
            || (0..self.floor.things.len()).any(|i| self.ticks_there(c, i)) || self.door_to_ice(c).is_some() || self.cold_way(c).any(|(x, y, r)| self.would_freeze(x, y, r) || self.chilled(x, y, r).next().is_some())
    }
    /// The same cold out of something else than the power: `secs` of it at once within `r` of a place and on the way there. Says
    /// whether it found anything.
    pub(crate) fn still(&mut self, (x, y): (f32, f32), r: f32, secs: f32, arm: f32) -> bool {
        let c = Cold { at: Spot { x, y, mob: None }, r, arm, local: false, line: false };
        let any = self.would_set(c);
        if any { self.set_still(c, secs); }
        any
    }
    fn set_still(&mut self, c: Cold, secs: f32) {
        for (x, y, r) in self.cold_way(c) { self.frost(x, y, r, secs); }
        // What glows goes hard.
        let mut hot: Vec<(u32, f32)> = self.hot_cells(c).collect();
        hot.sort_by_key(|c| c.0);
        for (cell, deep) in &hot {
            let (cx, cy) = self.pools.spot(*cell);
            let s = self.pools.lift(*cell, *deep);
            if let Some((Meet::Set(into), true)) = meet(s, Stuff::Ice) { self.set_hard(*cell, into); self.came(s, Stuff::Ice, cx, cy); }
        }
        for i in 0..self.fires.len() {
            if !self.burns_there(c, i) { continue; }
            let (fx, fy) = (self.fires[i].x as f32 + 0.5, self.fires[i].y as f32 + 0.5);
            (self.fires[i].fuel, self.fires[i].heat) = (0., 0.);
            self.sim.doused.push((fx as i32, fy as i32));
            self.steam(fx, fy);
        }
        // A fuse that is out stays out; it can be lit by nobody.
        for i in 0..self.floor.things.len() { if self.ticks_there(c, i) { self.floor.things[i].on = false; } }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut() { if self.chills_there(c, m) { self.chill_body(m); } }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if let Some(i) = self.door_to_ice(c) {
            let (cx, cy) = self.floor.doors[i].center();
            self.sim.iced.push((i, self.time + DOOR_ICED));
            self.sim.dirty = true;
            self.rime_door(i, true);
            self.emit(Ev::Freeze, cx, cy, 8.);
        }
    }
    /// Cold through and through: iron on it is brittle, fire on it is out, nothing runs out of it, and it needs a moment.
    pub(crate) fn chill_body(&mut self, m: &mut Mob) {
        let f = m.figure();
        let p = plan(f);
        if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
        m.body.douse();
        m.body.leak = 0.;
        for i in 0..m.body.skin.len() { let s = m.body.skin[i]; if s.held && meet(s.stuff, Stuff::Water) == Some((Meet::Temper, true)) { m.body.warms(i, 0, BRITTLE); } }
        for i in 0..m.body.skin.len() { m.body.rime(p, i, true); }
        self.change_chilled(m);
        // The Warden and the Crown have braced themselves against worse.
        if !matches!(m.kind, MobKind::Warden | MobKind::Crown) && m.mode != Mode::Sleep { self.lets_go(m); m.reel(SET_STUNS); }
    }
    fn door_in_line(&self, is: impl Fn(&Door) -> bool) -> Option<usize> { self.floor.doors.iter().enumerate().filter(|(_, d)| is(d)).filter_map(|(i, d)| { let c = d.center(); Some((self.in_line(c.0, c.1, 1.)?, i)) }).min_by(|a, b| a.0.against(&b.0)).map(|d| d.1) }
    /// It can be seen from across the room.
    fn rime_door(&mut self, i: usize, on: bool) {
        if self.floor.doors[i].broken { return; }
        let p = plan(door_figure(&self.floor, &self.floor.doors[i]));
        let mut l = self.leaf(i);
        for k in 0..l.body.skin.len() { l.body.rime(p, k, on); }
        // Kept even when it is whole: whoever draws it goes by its `rev`, and a new one would start again from nothing.
        self.building.leaves.push(l);
        self.building.rev += 1;
    }
    /// Whether a door is frozen into its frame.
    pub fn iced(&self, door: usize) -> bool { self.sim.iced.iter().any(|d| d.0 == door) }
    /// It is only ice: a blow from either side, or a little time, and it opens.
    pub(crate) fn thaw_door(&mut self, door: usize) {
        if !self.iced(door) { return; }
        self.sim.iced.retain(|d| d.0 != door);
        self.rime_door(door, false);
        self.sim.dirty = true;
        let (x, y) = self.floor.doors[door].center();
        self.emit(Ev::IceBreaks, x, y, 8.);
    }

    // ------------------------------------------------------------ Draw
    fn weapon_comes(&self, at: Spot, l: &crate::lost::Lost) -> bool { l.suit.is_none() && l.shard.is_none() && l.limp.is_none() && (l.at.0 - self.player.x).hypotenuse(l.at.1 - self.player.y) >= 1.2 && (self.in_line(l.at.0, l.at.1, 0.9).is_some() || self.about_spot(at, l.at.0, l.at.1, DRAW_REACH)) }
    /// Somebody who went down there: they come apart, and what they wore lies on.
    fn dead_comes(&self, at: Spot, l: &crate::lost::Lost) -> bool { l.limp.is_some() && (self.in_line(l.at.0, l.at.1, 0.9).is_some() || self.about_spot(at, l.at.0, l.at.1, DRAW_REACH)) }
    /// Small things that anybody may pick up.
    fn thing_comes(&self, at: Spot, i: usize) -> bool {
        let (t, px, py) = (&self.floor.things[i], self.player.x, self.player.y);
        !t.gone && matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Drop) && !self.in_satchel(i) && (t.x - px).hypotenuse(t.y - py) >= 1.2
            && (self.in_line(t.x, t.y, 0.8).is_some() || self.about_spot(at, t.x, t.y, DRAW_REACH)) && clear(&self.floor, px, py, t.x, t.y, true)
    }
    /// What runs, about the place; and whether enough of it is not there yet.
    fn runs(&self, at: Spot) -> (Vec<(u32, Stuff, f32)>, bool) {
        let mut runs: Vec<(u32, Stuff, f32)> = self.pools.cells.iter().filter(|c| c.stuff.row().warmth.melts.is_none()).map(|c| (c.at, c.stuff, c.deep)).filter(|c| { let p = self.pools.spot(c.0); self.about_spot(at, p.0, p.1, DRAW_POOLS) }).collect();
        runs.sort_by_key(|c| c.0);
        let afar = runs.iter().filter(|c| { let p = self.pools.spot(c.0); (p.0 - at.x).hypotenuse(p.1 - at.y) > 0.6 }).count() > 3;
        (runs, afar)
    }
    /// A pillar or a piece of furniture that has been cut into loses what is hanging by little.
    fn hangs(&self) -> Option<usize> { self.props.iter().filter(|p| p.body.left < p.body.skin.len() as u32).map(|p| p.thing).filter_map(|i| { let t = &self.floor.things[i]; (!t.gone && takes_blows(t.kind)).then_some(())?; Some((self.in_line(t.x, t.y, 0.6)?, i)) }).min_by(|a, b| a.0.against(&b.0)).map(|c| c.1) }
    /// What of somebody comes loose: places of brittle iron, and whether all of it does because it is small.
    fn body_comes(&self, m: &Mob) -> (Vec<usize>, bool) {
        if !parts(m.kind) { return (vec![], false); }
        let p = plan(m.figure());
        let mut off: Vec<usize> = (0..m.body.skin.len()).filter(|i| p.slots[*i].worn && m.body.skin[*i].held && m.body.skin[*i].frail > 0).collect();
        off.sort_by_key(|i| (*i as u32).wrapping_mul(0x9e37_79b1));
        off.truncate((m.body.clad as f32 * DRAW_PLATES) as usize);
        (off, p.slots.len() < DRAW_LIGHT && (self.player.x - m.x).hypotenuse(self.player.y - m.y).larger(0.1) > 1.)
    }
    fn would_draw(&self, at: Spot) -> bool {
        self.lost.iter().any(|l| self.weapon_comes(at, l) || self.dead_comes(at, l)) || (0..self.floor.things.len()).any(|i| self.thing_comes(at, i)) || self.hangs().is_some()
            || at.mob.and_then(|id| self.mobs.iter().find(|m| m.id == id)).is_some_and(|m| { let (off, light) = self.body_comes(m); light || !off.is_empty() })
            || self.runs(at).1 || self.would_reel((at.x, at.y), DRAW_REACH)
    }
    fn draw_in(&mut self, at: Spot) {
        let (px, py) = (self.player.x, self.player.y);
        // Weapons with nobody's hand on them, wherever along the line they lie. They come end over end.
        for k in 0..self.lost.len() {
            if !self.weapon_comes(at, &self.lost[k]) { continue; }
            self.draw_weapon(k);
        }
        for i in 0..self.floor.things.len() { if self.thing_comes(at, i) { self.goods_drawn(i, DRAW_LIFTS); } }
        // What runs is too heavy to lift: it goes along the floor, to where the player looks.
        if let (runs, true) = self.runs(at) { self.gather_runs(at, runs); }
        for k in (0..self.lost.len()).rev() {
            if !self.dead_comes(at, &self.lost[k]) { continue; }
            let mut l = self.lost.swap_remove(k);
            let there = (l.at.0, l.at.1);
            if self.sheds_body(&mut l) { self.lost.push(l); }
            self.reel_in(there, DRAW_REACH);
        }
        self.reel_in((at.x, at.y), DRAW_REACH);
        if let Some(i) = self.hangs() {
            let a = { let t = &self.floor.things[i]; (py - t.y).arctangent2(px - t.x) };
            let c = self.aimed(self.player.face, true);
            self.chip(i, DRAW_PULLS, a, c);
        }
        if let Some(id) = at.mob {
            let mut mobs = std::mem::take(&mut self.mobs);
            if let Some(m) = mobs.iter_mut().find(|m| m.id == id) { self.draw_body(m); }
            mobs.append(&mut self.mobs);
            self.mobs = mobs;
        }
    }
    fn draw_weapon(&mut self, k: usize) {
        let (px, py) = (self.player.x, self.player.y);
        let l = &mut self.lost[k];
        let (dx, dy) = (px - l.at.0, py - l.at.1);
        let d = dx.hypotenuse(dy);
        // Up for so long, and as fast as gets it to the player's feet in that.
        let secs = 2. * DRAW_LIFTS / 14.;
        (l.v, l.spin, l.rests, l.t) = (V(dx / d * (d - 0.7) / secs, dy / d * (d - 0.7) / secs, DRAW_LIFTS), V(-dy / d * 9., dx / d * 9., 0.), false, 0.);
    }
    fn gather_runs(&mut self, at: Spot, runs: Vec<(u32, Stuff, f32)>) {
        let mut much: Vec<(Stuff, f32)> = vec![];
        for (cell, s, deep) in runs { self.pools.lift(cell, deep); match much.iter_mut().find(|m| m.0 == s) { Some(m) => m.1 += deep, None => much.push((s, deep)) } }
        for (s, n) in much { self.pour(s, at.x, at.y, n); self.events.push(Event { kind: Ev::Pour, x: at.x, y: at.y, h: 0.1, n: s as usize as f32, cells: n as u64, mob: None }); }
    }
    /// Brittle iron comes off whoever wears it; and whoever is small comes too.
    fn draw_body(&mut self, m: &mut Mob) {
        let (off, light) = self.body_comes(m);
        let p = plan(m.figure());
        let (dx, dy) = (self.player.x - m.x, self.player.y - m.y);
        let d = dx.hypotenuse(dy).larger(0.1);
        for &i in &off {
            let s = m.body.drop(&p.slots[i], i);
            let u = (i % 13) as f32 / 13. - 0.5;
            let (x, y) = self.home(m.x - dy / d * u * 0.5, m.y + dx / d * u * 0.5, 0.6, (m.x, m.y));
            self.free(s.loose(x, y, 0.6 + (i % 11) as f32 * 0.08, (dx / d * 2.5 - dy * u, dy / d * 2.5 + dx * u, 1.5), m.kind == MobKind::Warden));
        }
        if light {
            self.mob_slides(m, dx / d * (d - 0.9), dy / d * (d - 0.9), 0.2, false);
            m.reel(0.8);
        }
    }
    /// What was called comes, over the floor and round nothing.
    pub(crate) fn powers_step(&mut self) {
        self.runes_step();
        if !self.sim.iced.is_empty() { let time = self.time; let done: Vec<usize> = self.sim.iced.iter().filter(|d| time >= d.1).map(|d| d.0).collect(); for i in done { self.thaw_door(i); } }
    }

    // ------------------------------------------------------------ Mend
    /// The nearest thing along the line that is broken; or else what the player carries, dearest first.
    fn broken(&self, at: Spot) -> Option<Broken> {
        let mut all: Vec<(f32, Broken)> = vec![];
        for p in &self.props { let t = &self.floor.things[p.thing]; if !t.gone && (p.body.left as f32) < p.body.skin.len() as f32 * 0.99 && crate::props::stance(t).is_some() && let Some(d) = self.in_line(t.x, t.y, 0.6) { all.push((d, Broken::Prop(p.thing))); } }
        for (i, d) in self.floor.doors.iter().enumerate() {
            let hurt = d.broken || self.building.leaves.iter().any(|l| l.door == i && (l.body.left as f32) < l.body.skin.len() as f32 * 0.99);
            let c = d.center();
            if hurt && d.kind == DoorKind::Door && let Some(k) = self.in_line(c.0, c.1, 1.) { all.push((k, Broken::Door(i))); }
        }
        for (i, g) in self.sim.gaps.iter().enumerate() { if let Some(d) = self.in_line(g.x as f32 + 0.5, g.y as f32 + 0.5, 0.7) { all.push((d, Broken::Gap(i))); } }
        if let Some(m) = at.mob.and_then(|id| self.mobs.iter().find(|m| m.id == id)).filter(|m| parts(m.kind) && (m.hp < m.max_hp || !m.whole())) { all.push(((m.x - self.player.x).hypotenuse(m.y - self.player.y), Broken::Mob(m.id))); }
        if let Some((_, b)) = all.into_iter().min_by(|a, b| a.0.against(&b.0)) { return Some(b); }
        let g = &self.player.gear;
        if g.cracked { return Some(Broken::Lamp); }
        if g.plates.as_ref().is_some_and(|(_, b)| b.worn < b.clad) { return Some(Broken::Plates); }
        g.dull.iter().any(|d| *d > 0.05).then_some(Broken::Blade)
    }
    /// Nothing comes of nothing: what a thing is made of is taken out of what the player has kept.
    fn mend_takes(&self, b: Broken) -> Option<(Stuff, u16)> {
        let (s, n) = match b {
            Broken::Prop(i) => made_of(crate::props::stance(&self.floor.things[i])?.0).map(|s| (s, MEND_TAKES)),
            Broken::Door(i) => made_of(door_figure(&self.floor, &self.floor.doors[i])).map(|s| (s, MEND_TAKES)),
            Broken::Gap(i) => { let g = &self.sim.gaps[i]; Some((self.floor.faced((g.y * self.floor.w + g.x) as usize), MEND_TAKES)) }
            Broken::Plates => Some((plate_mend_stock(self.player.gear.plates.as_ref()?.0, self.player.arms.lining), MEND_TAKES)),
            Broken::Blade => Some((Stuff::Iron, MEND_TAKES / 2)),
            Broken::Mob(_) | Broken::Lamp => None,
        }?;
        Some((s, n.div_ceil(self.thrift())))
    }
    fn would_mend(&self, at: Spot) -> Result<(), String> {
        self.can_mend(self.broken(at).ok_or(Power::Mend.nothing())?)
    }
    fn can_mend(&self, b: Broken) -> Result<(), String> {
        if let Broken::Gap(i) = b { self.gap_free(i)?; }
        match self.mend_takes(b) { Some((s, n)) if self.player.craft.store.towards(s, n) < n => Err(format!("That takes a good handful of {}, and you have not enough.", s.row().name)), _ => Ok(()) }
    }
    fn make_whole(&mut self, at: Spot) {
        let Some(b) = self.broken(at) else { return };
        self.restore_part(b);
    }
    fn restore_part(&mut self, b: Broken) {
        if let Some((s, n)) = self.mend_takes(b) {
            let paid = self.player.craft.store.pays(s, n).unwrap_or([(s, 0); 2]);
            // Plates pay for what grows back on them, below.
            if b != Broken::Plates { for (s, n) in paid { self.sim.owing[s as usize] = self.sim.owing[s as usize].saturating_sub(n as u32); } }
        }
        match b {
            Broken::Prop(i) => self.mend_prop(i), Broken::Door(i) => self.mend_door(i), Broken::Gap(i) => self.mend_gap(i),
            Broken::Mob(id) => { let mut mobs = std::mem::take(&mut self.mobs); if let Some(m) = mobs.iter_mut().find(|m| m.id == id) { self.mend_body(m); } mobs.append(&mut self.mobs); self.mobs = mobs; }
            Broken::Lamp => self.player.gear.cracked = false,
            Broken::Plates => self.mend_plates(),
            Broken::Blade => self.player.gear.dull = Default::default(),
        }
    }
    /// A cask stops running out. A pillar that was about to go does not.
    fn mend_prop(&mut self, i: usize) {
        let Some((f, _)) = crate::props::stance(&self.floor.things[i]) else { return };
        let mut p = self.unprop(i);
        self.owes(f, |i| p.body.skin.get(i).is_some_and(|s| !s.held));
        p.make_whole(f);
        self.props.push(p);
        self.frame_mended(i);
        self.building.falls.retain(|f| f.thing != i);
    }
    fn mend_door(&mut self, i: usize) {
        let f = door_figure(&self.floor, &self.floor.doors[i]);
        let was = self.building.leaves.iter().position(|l| l.door == i).map(|k| self.building.leaves.swap_remove(k));
        if let Some(l) = &was { self.building.leaf_rev = self.building.leaf_rev.larger(l.body.rev); }
        self.owes(f, |i| was.as_ref().and_then(|l| l.body.skin.get(i)).is_none_or(|s| !s.held));
        let d = &mut self.floor.doors[i];
        // It stands open, and shuts by itself like any other.
        if d.broken { (d.broken, d.open, d.hits) = (false, 1., 0); }
        self.building.rev += 1;
        self.sim.dirty = true;
    }
    /// Whether there is room for a wall where one came down.
    fn gap_free(&self, i: usize) -> Result<(), String> {
        let (x, y) = (self.sim.gaps[i].x, self.sim.gaps[i].y);
        let on = |a: f32, b: f32| (a - x as f32 - 0.5).abs().larger((b - y as f32 - 0.5).abs()) < 1.;
        if on(self.player.x, self.player.y) || self.mobs.iter().any(|m| !m.gone && on(m.x, m.y)) { return Err("Not with somebody standing in it.".into()); }
        if self.floor.things.iter().any(|t| lies_on(t, x, y) && t.kind != ThingKind::Rubble) || self.lost.iter().any(|l| l.figure != gem_matter::Figure::Block && on(l.at.0, l.at.1)) { return Err("Something lies in the way of it.".into()); }
        Ok(())
    }
    /// A wall that came down goes up again as cracked as it was, so whoever is behind it can still come through.
    fn mend_gap(&mut self, i: usize) {
        let (x, y) = (self.sim.gaps[i].x, self.sim.gaps[i].y);
        let on = |a: f32, b: f32| (a - x as f32 - 0.5).abs().larger((b - y as f32 - 0.5).abs()) < 1.;
        let k = (y * self.floor.w + x) as usize;
        self.sim.owing[self.floor.faced(k) as usize] += GAP_OWES;
        // Its own stones go back into it.
        self.lost.retain(|l| l.figure != gem_matter::Figure::Block || !on(l.at.0, l.at.1));
        for t in &mut self.floor.things { if lies_on(t, x, y) { t.gone = true; } }
        let mut w = self.sim.gaps.swap_remove(i);
        w.left = WALL_STANDS * GAP_STANDS;
        self.building.weak.push(w);
        self.building.rev += 1;
        self.clear_tile(x, y);
        self.wall_forget(x, y);
        self.floor.close_up(k);
        self.sim.dirty = true;
    }
    /// Its bonds grow again, and what they are made of is the ether that was paid.
    fn mend_body(&mut self, m: &mut Mob) {
        let f = m.figure();
        let p = plan(f);
        if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
        let gaps: Vec<usize> = (0..m.body.skin.len()).filter(|i| !m.body.skin[*i].held && p.slots[*i].zone != Zone::Held).collect();
        // Its ether was paid for; the bone and iron it is about to have were not.
        self.owes(f, |i| gaps.binary_search(&i).is_ok());
        let each = Power::Mend.cost() / gaps.len().max(1) as f32;
        for &i in &gaps { m.body.put(p, i, fresh(&p.slots[i], each)); }
        (m.body.leak, m.body.spent) = (0., 0.);
        m.hp = m.max_hp;
        self.events.push(Event { kind: Ev::Knit, x: m.x, y: m.y, h: 0.8, n: m.id as f32, cells: gaps.len() as u64, mob: Some(m.kind) });
        self.say("It is as good as new. It does not thank you.");
    }
    /// As much of a suit as one handful makes.
    fn mend_plates(&mut self) {
        let takes = MEND_TAKES.div_ceil(self.thrift());
        let Some((f, b)) = &mut self.player.gear.plates else { return };
        let p = plan(*f);
        let cut = if *f == Figure::Ironhand { self.player.arms.lining } else { 0 };
        let stuff = plate_mend_stock(*f, cut);
        let gaps: Vec<usize> = (0..b.skin.len()).filter(|i| p.slots[*i].worn && !b.skin[*i].held).collect();
        let n = gaps.len().smaller((b.clad as f32 * PLATES_REGROW).ceil() as usize);
        if crate::gear::coat_material(cut, 0).is_some() {
            let mut made = Store::count();
            for &i in &gaps[..n] {
                let material = crate::gear::coat_material(cut, i).expect("fitted coat slot");
                b.put(p, i, crate::gear::coat_grain(&p.slots[i], b.skin[i], material));
                made[material as usize] += 1;
            }
            made[stuff as usize] = made[stuff as usize].saturating_sub(takes as u32);
            for (owes, count) in self.sim.owing.iter_mut().zip(made) { *owes += count; }
        } else {
            for &i in &gaps[..n] { b.put(p, i, fresh(&p.slots[i], 0.)); }
            self.sim.owing[stuff as usize] += (n as u32).saturating_sub(takes as u32);
        }
    }
}
fn plate_mend_stock(f: Figure, cut: u8) -> Stuff {
    if f == Figure::Ironhand {
        if cut == crate::arsenal::outfit::QUIET_WATCH { return Stuff::Iron; }
        if let Some(stuff) = crate::gear::coat_material(cut, 0) { return stuff; }
    }
    plan(f).slots.iter().find(|s| s.worn).map_or(Stuff::Iron, |s| s.stuff)
}
fn lies_on(t: &Thing, x: i32, y: i32) -> bool { !t.gone && t.x.floor() as i32 == x && t.y.floor() as i32 == y }
/// Something Mend can put right.
#[derive(Clone, Copy, PartialEq)]
enum Broken { Prop(usize), Door(usize), Gap(usize), Mob(u32), /// What the player carries.
    Lamp, Plates, Blade }
/// A place on a body as it was made.
pub(crate) fn fresh(s: &gem_matter::Slot, worth: f32) -> Skin { Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: 0, glow: s.glow, frail: 0, worth } }
