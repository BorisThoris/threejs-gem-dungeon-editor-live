//! Heat in the blade in hand, and what a bath makes of it. Held in live coals it takes heat until it glows, and glowing it is as
//! good as fire. It cools by itself, slowly. Dipped in something that takes the heat faster, it keeps a mark of how fast that
//! was (`gem_matter::temper`) until it glows again. What would burn does, for as long as the iron glows: whoever wants to
//! dip it in oil waits until it is dark.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blame::Spark;
use crate::data::Weapon;
use crate::arms_slots::WeaponSlots;
use crate::gear::Gear;
use crate::state::*;
use crate::tuning::{DT, gear::NICKS, temper::*};
use gem_matter::bank::{ALIGHT, SHINES, quenches};
use gem_matter::temper::{TAKES_FROM, Temper, quenched};
use gem_matter::{Meet, Stuff, meet};

/// The iron of each weapon in the order of `Weapon`: how hot it is, in the steps of a grain, and what the last bath made of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Irons { pub heat: WeaponSlots<f32>, pub temper: WeaponSlots<Temper>, /// The coals one of them is being held in, by thing, and which it is.
    pub(crate) held: Option<(usize, Weapon)> }
crate::pack::pack!(Irons { heat, temper, held });
impl crate::pack::Pack for Temper {
    fn put(&self, o: &mut crate::pack::Out) { o.byte(self.word()); }
    fn get(i: &mut crate::pack::In) -> Option<Temper> { let n = i.byte()?; Some(Temper::from_word(n)).filter(|t| t.word() == n) }
    fn shape(s: &mut crate::pack::Shape) { s.say("temper"); }
}
impl Irons {
    pub(crate) fn to_text(&self) -> String { format!("temper={}", self.temper.map(|t| t.word().to_string()).join(",")) }
    /// Whatever is missing or makes no sense is as it was forged. It is cold by the next floor.
    pub(crate) fn from_text(s: Option<&str>) -> Irons {
        let mut i = Irons::default();
        for (k, t) in s.unwrap_or("").split(',').enumerate().take(Weapon::ALL.len()) { if Weapon::ALL[k].info().balls == 0 { i.temper[k] = Temper::from_word(t.parse().unwrap_or(0)); } }
        i
    }
}
impl Gear {
    pub fn temper(&self, w: Weapon) -> Temper { self.irons.temper[w as usize] }
    /// How many notches it takes before a hard knock snaps it.
    pub fn bears(&self, w: Weapon) -> u32 { self.temper(w).bears(NICKS) }
    /// Whether it is so hot that it shows, and lights what it touches.
    pub fn glows(&self, w: Weapon) -> bool { self.irons.heat[w as usize] >= SHINES as f32 }
}

impl Irons {
    /// Whether that can be: no hotter than coals make it, and in coals there are.
    pub(crate) fn sane(&self, things: usize) -> bool { self.heat.iter().all(|h| (0. ..=ALIGHT as f32).contains(h)) && self.held.is_none_or(|h| h.0 < things) }
}

impl World {
    /// Whether the blade in hand would take heat, and what is wrong if not.
    pub(crate) fn heats(&self) -> Result<(), String> {
        let p = &self.player;
        if p.weapon.info().balls > 0 { return Err("Take a blade in hand: there is powder in this.".into()); }
        if !p.edged() { return Err("There is no iron in this to heat.".into()); }
        if let Some(e) = p.gear.bound.edges[p.weapon as usize] { return Err(format!("There is {} bound over the iron.", e.stuff.row().name)); }
        if p.gear.irons.heat[p.weapon as usize] >= ALIGHT as f32 * 0.9 { return Err("It is as hot as this fire gets.".into()); }
        Ok(())
    }
    pub(crate) fn holds_in(&mut self) { if let Some(i) = self.hot_bench() { self.player.gear.irons.held = Some((i, self.player.weapon)); self.sees_to_fire(); self.say("The blade lies in the fire. Stay by it."); } }

    pub(crate) fn irons_step(&mut self) {
        let (x, y, w) = (self.player.x, self.player.y, self.player.weapon as usize);
        // It is in the coals for as long as whoever holds it stays and does nothing else, and they stay lit.
        if let Some((i, of)) = self.player.gear.irons.held {
            let t = &self.floor.things[i];
            if t.gone || !t.on || (t.x - x).hypotenuse(t.y - y) > HOLDS_WITHIN || self.player.weapon != of || !matches!(self.player.act, Act::Idle | Act::Walk) { self.player.gear.irons.held = None; }
        }
        let irons = &mut self.player.gear.irons;
        let held = irons.held.is_some();
        for (k, h) in irons.heat.iter_mut().enumerate() { if *h > 0. && !(held && k == w) { *h -= (*h * COOLS + 1.) * DT; if *h < 1. { *h = 0.; } } }
        if !held { return; }
        let was = irons.heat[w];
        irons.heat[w] = (was + ALIGHT as f32 / HEATS * DT).smaller(ALIGHT as f32);
        if irons.heat[w] < ALIGHT as f32 {
            if was < SHINES as f32 && irons.heat[w] >= SHINES as f32 { irons.temper[w] = Temper::default(); self.emit(Ev::BladeLit, x, y, 0.); }
            return;
        }
        irons.held = None;
        self.say("The blade glows from end to end. It lights what it touches while it does.");
    }

    /// The blade goes into what lies there, hot. Says whether anything came of that.
    pub(crate) fn bathes(&mut self, x: f32, y: f32) -> bool {
        let there = self.pools.at(x, y).filter(|p| p.1 > 0.1).map(|p| p.0).or(self.wades(x, y).then_some(Stuff::Water));
        let Some(bath) = there.filter(|s| quenches(*s) > 0.) else { return false };
        let w = self.player.weapon as usize;
        // What would burn does first.
        if self.player.gear.glows(self.player.weapon) && meet(bath, Stuff::Ember) == Some((Meet::Light, true)) { self.ignite_by(x, y, 0., Spark::You); return true; }
        let Some(t) = quenched(Stuff::Iron, self.player.gear.irons.heat[w] as u8, bath) else { return false };
        self.pools.drain(x as i32, y as i32, BATH_TAKES * quenches(bath), |s| s == bath);
        self.tempered(t, bath, x, y);
        true
    }
    /// What a hot blade could be dipped in that stands open: a tub.
    pub(crate) fn dips_hot(&self, t: &crate::map::Thing) -> Option<Stuff> { crate::props::holds(t).filter(|s| t.kind == crate::map::ThingKind::Tub && quenches(*s) > 0. && self.player.gear.irons.heat[self.player.weapon as usize] >= TAKES_FROM as f32) }
    pub(crate) fn bathes_in(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y) = (t.x, t.y);
        let Some(bath) = self.dips_hot(t) else { return };
        if self.player.gear.glows(self.player.weapon) && meet(bath, Stuff::Ember) == Some((Meet::Light, true)) {
            // It takes fire where it stands, and the wood after it.
            let near = self.home(x + (self.player.x - x) * 0.6, y + (self.player.y - y) * 0.6, 0., (self.player.x, self.player.y));
            self.pour(bath, near.0, near.1, BATH_TAKES);
            self.ignite_by(near.0, near.1, 0., Spark::You);
            self.ignite_by(x, y, 0., Spark::You);
            return;
        }
        if let Some(t) = quenched(Stuff::Iron, self.player.gear.irons.heat[self.player.weapon as usize] as u8, bath) { self.tempered(t, bath, x, y); }
    }
    fn tempered(&mut self, t: Temper, bath: Stuff, x: f32, y: f32) {
        let w = self.player.weapon as usize;
        (self.player.gear.irons.heat[w], self.player.gear.irons.temper[w], self.player.gear.irons.held) = (0., t, None);
        self.player.blade_lit_until = self.player.blade_lit_until.smaller(self.time - crate::tuning::heat::BLADE_COOLS).larger(0.);
        self.came(Stuff::Iron, bath, x, y);
        self.events.push(Event { kind: Ev::Tempered, x, y, h: 0.3, n: t.word() as f32, cells: bath as u64, mob: None });
        if bath == Stuff::Water { self.gas_steam(x, y, BATH_TAKES); }
        self.noise(x, y, crate::tuning::noise::HIT, true);
        let bath = bath.row().name;
        if t.hard() { self.say(format!("The {bath} screams. The edge comes out pale and hard: it bites deeper, and it chips.")); } else { self.say(format!("The {bath} hardly hisses. The edge comes out blue and tough: it chips less.")); }
    }
}
