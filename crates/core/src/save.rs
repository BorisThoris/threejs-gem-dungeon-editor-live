//! What survives closing the window: the start of the floor you were on, and the machine's records. Both are one line of
//! `key=value` pairs, so a save can be read by eye and an unknown key from a newer version is simply ignored.

use crate::data::*;
use crate::state::*;
use crate::tuning::*;
use std::fmt::Write;

fn list<T: Copy>(v: &[T], id: impl Fn(T) -> usize) -> String { v.iter().map(|t| id(*t).to_string()).collect::<Vec<_>>().join(",") }
fn get<'a>(s: &'a str, key: &str) -> Option<&'a str> { s.trim().split(' ').find_map(|p| p.split_once('=').filter(|p| p.0 == key).map(|p| p.1)) }
fn num<T: std::str::FromStr>(s: &str, key: &str) -> Option<T> { get(s, key)?.parse().ok() }
fn ids<T>(s: &str, key: &str, of: impl Fn(usize) -> Option<T>) -> Vec<T> { get(s, key).unwrap_or("").split(',').filter_map(|n| of(n.parse().ok()?)).collect() }
/// Nobody has the same of these twice.
fn once<T: PartialEq + Copy>(v: &mut Vec<T>) { let mut had = vec![]; v.retain(|t| { let new = !had.contains(t); had.push(*t); new }); }

impl World {
    pub(crate) fn write_checkpoint(&mut self) {
        self.fate.lands();
        let (p, s) = (&self.player, &self.stats);
        let mut o = String::from("gem1");
        let _ = write!(o, " seed={} cycle={} depth={} delver={} lives={} max={} gems={} oil={} lamp={} slots={} weapon={}", self.seed, self.cycle, self.depth, self.delver as usize, p.lives, p.max_lives, p.gems, p.oil, p.lamp_up as u8, p.slots, p.weapon as usize);
        let _ = write!(o, " weapons={} items={} known={} relics={} charge={} deeds={}", list(&p.weapons, |w| w as usize), list(&p.items, |w| w as usize), list(&p.known, |w| w as usize), list(&p.relics, |w| w as usize), list(&self.lore.charge, |w| w as usize), list(&self.deeds, |w| w as usize));
        let _ = write!(o, " taken={} spent={} lost={} kills={} rooms={} seconds={} lore={} books={} charges={} ether={} stolen={}", s.taken, s.spent, s.lives_lost, s.kills, s.rooms, s.seconds, self.sim.lore_seed, self.sim.books_used as u8, self.player.charges, self.player.ether, self.sim.stolen);
        if p.gaps != 0 { let _ = write!(o, " gaps={}", p.gaps); }
        let _ = write!(o, " {}", self.player.gear.to_text());
        let _ = write!(o, " {} {}", self.player.gear.bound.to_text(), self.player.craft.to_text());
        if self.player.gear.irons.temper.iter().any(|t| t.any()) { let _ = write!(o, " {}", self.player.gear.irons.to_text()); }
        let _ = write!(o, " paid={}", self.sim.commission.is_some_and(|c| c.paid) as u8);
        let _ = write!(o, " {}", self.fate.to_text());
        let _ = write!(o, " owed={}", self.player.owed);
        if !self.sim.fell.is_empty() { let _ = write!(o, " fell={}", self.sim.fell); }
        let _ = write!(o, " {}", self.sky.to_text());
        o += &self.snow.to_text();
        o += &self.ways.to_text();
        o += &self.odds.to_text();
        let _ = write!(o, " {}", self.player.wounds.to_text());
        let _ = write!(o, " shield={} blades={}", crate::shields::to_text(self.player.gear.shield.as_ref()), self.player.gear.blades_text());
        let _ = write!(o, " {}", self.player.limbs.to_text());
        self.sim.checkpoint = o;
    }
    /// The run as it stood when this floor began. Empty once the run is over: a finished run cannot be resumed.
    pub fn checkpoint(&self) -> &str { if matches!(self.phase, Phase::Won | Phase::Lost) { "" } else { &self.sim.checkpoint } }

    /// The same floor, from its first step. None when the text is not a save this version understands.
    pub fn resume(text: &str) -> Option<World> { World::resume_as(text, Default::default(), Default::default()) }
    /// The same, in a place above that has seen something already.
    pub fn resume_as(text: &str, home: crate::home::Home, shown: crate::house::Shown) -> Option<World> {
        let s = text.trim();
        if !s.starts_with("gem1 ") { return None; }
        let depth: u32 = num(s, "depth").filter(|d| (0..=FLOORS + 1).contains(d))?;
        let mut w = World::new(num(s, "lore")?, Delver::from_index(num(s, "delver")?)?);
        (w.seed, w.cycle) = (num(s, "seed")?, num(s, "cycle")?);
        let p = &mut w.player;
        (p.lives, p.max_lives, p.gems, p.slots) = (num(s, "lives")?, num(s, "max")?, num(s, "gems")?, num(s, "slots")?);
        if !(1..=p.max_lives).contains(&p.lives) || p.gems < 0 || p.slots > 16 || w.cycle > 9999 || !num::<f32>(s, "seconds")?.is_finite() { return None; }
        p.owed = num::<i32>(s, "owed").unwrap_or(0).clamp(0, 9999);
        p.charges = num::<i32>(s, "charges")?.clamp(0, CHARGES_MAX);
        p.ether = num::<f32>(s, "ether").filter(|n| n.is_finite())?.clamp(0., 100.);
        p.oil = num::<f32>(s, "oil").filter(|n| n.is_finite())?.clamp(0., OIL_MAX);
        p.lamp_up = num::<u8>(s, "lamp")? == 1;
        p.raise = p.lamp_up as u8 as f32;
        p.weapon = Weapon::from_index(num(s, "weapon")?)?;
        p.weapons = ids(s, "weapons", Weapon::from_index);
        if !p.weapons.contains(&p.weapon) { return None; }
        p.gear = crate::gear::Gear::from_text(get(s, "dull"), get(s, "plates"), get(s, "cracked"));
        p.gear.bound = crate::craft::Bound::from_text(get(s, "edges"), get(s, "coats"));
        p.gear.irons = crate::temper::Irons::from_text(get(s, "temper"));
        p.craft = crate::craft::Craft::from_text(get(s, "store"), get(s, "power"));
        p.wounds = crate::wounds::Wounds::from_text(get(s, "wounds"));
        p.limbs = crate::limbs::Limbs::from_text(get(s, "limbs"));
        p.items = ids(s, "items", Item::from_index);
        p.items.truncate(p.slots);
        p.gaps = num(s, "gaps").unwrap_or(0);
        p.tidy_gaps();
        if p.places() > p.slots { p.gaps = 0; }
        p.known = ids(s, "known", Item::from_index);
        p.relics = ids(s, "relics", Relic::from_index);
        p.gear.shield = get(s, "shield").and_then(crate::shields::from_text);
        p.gear.blades_from(get(s, "blades").unwrap_or(""));
        let charge = ids(s, "charge", |n| [Charge::Blessed, Charge::Plain, Charge::Cursed].into_iter().find(|c| *c as usize == n));
        if charge.len() == w.lore.charge.len() { w.lore.charge = charge; }
        w.deeds = ids(s, "deeds", Deed::from_index);
        once(&mut p.weapons); once(&mut p.known); once(&mut p.relics); once(&mut w.deeds);
        w.stats = Stats { taken: num(s, "taken")?, spent: num(s, "spent")?, lives_lost: num(s, "lost")?, kills: num(s, "kills")?, rooms: num(s, "rooms")?, seconds: num(s, "seconds")?, floor_lamp: false };
        w.sim.books_used = num::<u8>(s, "books")? == 1;
        w.sim.stolen = num::<f32>(s, "stolen").filter(|n| n.is_finite()).unwrap_or(0.).clamp(0., 100.);
        w.fate = crate::fate::Fate::from_text(get(s, "fate"), get(s, "tried"));
        w.sky = crate::sky::Sky::from_text(get(s, "sky"), w.seed);
        w.snow = crate::snow::Snow::from_text(get(s, "snow"));
        w.ways = crate::ways::Ways::from_text(get(s, "ways"));
        w.ways.above |= depth == 0;
        (w.home, w.shown) = (home, shown);
        w.odds = crate::odd::Odds::from_text(get(s, "odd"), get(s, "knew"));
        w.events.clear();
        w.fallen = get(s, "fell").map_or(vec![], |t| crate::ground::from_text(t, depth));
        w.enter(depth);
        if num::<u8>(s, "paid") == Some(1) { if let Some(c) = &mut w.sim.commission { c.paid = true; } w.write_checkpoint(); }
        Some(w)
    }
}

impl Records {
    pub fn to_text(&self) -> String {
        format!("rec1 runs={} escapes={} haul={} deepest={} fastest={} gems={} as={} deeds={} last={} open={} odds={} {}", self.runs, self.escapes, self.best_haul, self.deepest, self.fastest, self.gems_ever, list(&self.escaped_as, |d| d as usize), list(&self.deeds, |d| d as usize), self.last_delver.map_or(-1, |d| d as i32), self.open, self.odd.to_text(), self.learnt.to_text())
    }
    pub fn from_text(s: &str) -> Records {
        if !s.trim().starts_with("rec1") { return Records::default(); }
        Records {
            runs: num(s, "runs").unwrap_or(0), escapes: num(s, "escapes").unwrap_or(0), best_haul: num(s, "haul").unwrap_or(0), deepest: num(s, "deepest").unwrap_or(0), fastest: num(s, "fastest").unwrap_or(0.),
            gems_ever: num(s, "gems").unwrap_or(0), escaped_as: ids(s, "as", Delver::from_index), deeds: ids(s, "deeds", Deed::from_index), last_delver: num::<usize>(s, "last").and_then(Delver::from_index), learnt: crate::learn::Learnt::from_text(|k| get(s, k)), open: num::<u8>(s, "open").unwrap_or(0) & 7,
            odd: get(s, "odds").and_then(crate::odd::Known::from_text).unwrap_or_default(),
        }
    }
    /// Counts a finished run (`counted`: gems of it already in the tally), and returns the deeds nobody had done before.
    pub fn finish(&mut self, w: &World, counted: i32) -> Vec<Deed> {
        let won = w.phase == Phase::Won;
        self.gems_ever += (w.stats.taken - counted).max(0) as u32;
        self.deepest = self.deepest.max(w.depth + w.cycle * FLOORS);
        let mut new: Vec<Deed> = w.deeds.iter().copied().filter(|d| !self.deeds.contains(d)).collect();
        if won {
            self.escapes += 1;
            self.best_haul = self.best_haul.max(w.player.gems);
            if self.fastest == 0. || w.stats.seconds < self.fastest { self.fastest = w.stats.seconds; }
            if !self.escaped_as.contains(&w.delver) { self.escaped_as.push(w.delver); }
            if self.escaped_as.len() == Delver::ALL.len() && !self.deeds.contains(&Deed::EveryDelver) { new.push(Deed::EveryDelver); }
        }
        self.deeds.extend(&new);
        new
    }
}
