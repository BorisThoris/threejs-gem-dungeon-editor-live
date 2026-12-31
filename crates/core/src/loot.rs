//! Each weapon has a frame. Its wear, temper, binding and fittings stay on that frame when its working parts are changed.
//! The parts have their own mark. A smith can reproduce the offer without drawing from the floor's dice.
use crate::arms_slots::WeaponSlots;
use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::{data::{Weapon, WeaponInfo}, make::{Make, Stats, STOCK}, rng::Rng, state::*, tuning::{loot::*, make::{FINING, HEAT}}};
use gem_matter::Stuff;

type Find = (Weapon, Make);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loot {
    fitted: WeaponSlots<Option<Make>>,
    pub offer: Option<Find>, waiting: Vec<Find>,
    pub auto: bool, forged: u32, stock: u8,
}
impl Default for Loot {
    fn default() -> Self { Self { fitted: Default::default(), offer: None, waiting: Vec::new(), auto: true, forged: 0, stock: 0 } }
}
crate::pack::pack!(Loot { fitted, offer, waiting, auto, forged, stock });
impl Loot {
    pub(crate) fn put_for_tape(&self, out: &mut crate::pack::Out) {
        use crate::pack::Pack;
        if self.get(Weapon::Crossbow).is_some() { return self.put(out); }
        for item in &self.fitted[..crate::arms_slots::LEGACY] { item.put(out); }
        self.offer.put(out);
        self.waiting.put(out);
        self.auto.put(out);
        self.forged.put(out);
        self.stock.put(out);
    }

    pub fn get(&self, w: Weapon) -> Option<Make> { self.fitted[w as usize] }
    pub fn get_mut(&mut self, w: Weapon) -> Option<&mut Make> { self.fitted[w as usize].as_mut() }
    pub fn put(&mut self, w: Weapon, m: Make) { self.fitted[w as usize] = Some(m); }
    pub fn count(&self) -> usize { self.waiting.len() + self.offer.is_some() as usize }
    pub fn finds(&self) -> impl Iterator<Item=Find> + '_ { self.offer.into_iter().chain(self.waiting.iter().copied()) }
    pub(crate) fn add(&mut self, f: Find) -> bool {
        if self.count() >= POCKETS || self.finds().any(|q| q.0 == f.0 && q.1.seed() == f.1.seed()) || self.get(f.0).is_some_and(|m| m.seed() == f.1.seed()) { return false; }
        if let Some(old) = self.offer.replace(f) { self.waiting.push(old); }
        true
    }
    /// Put a specific packed weapon on the comparison stand, preserving all the others.
    pub fn choose(&mut self, weapon: Weapon, mark: u32) -> bool {
        let Some(old) = self.offer else { return false };
        if old.0 == weapon && old.1.seed() == mark { return true; }
        let Some(at) = self.waiting.iter().position(|q| q.0 == weapon && q.1.seed() == mark) else { return false };
        self.offer = Some(std::mem::replace(&mut self.waiting[at], old));
        true
    }
    pub(crate) fn take(&mut self, w: Weapon) -> Option<Make> { self.fitted[w as usize].take() }
    /// Another stands in for the make of `w`, or the first is put back.
    pub(crate) fn lends(&mut self, w: Weapon, made: &mut Option<Make>) { std::mem::swap(&mut self.fitted[w as usize], made); }
    pub(crate) fn unpack_find(&mut self, w: Weapon, mark: u32) -> Option<Make> {
        if !self.choose(w, mark) { return None; }
        let q = self.offer.take()?;
        self.offer = self.waiting.pop();
        Some(q.1)
    }
    fn next(&mut self) {
        if let Some(f) = self.offer && !self.waiting.is_empty() {
            self.waiting.insert(0, f);
            self.offer = self.waiting.pop();
        }
    }
    pub(crate) fn sane(&self, arms: &[Weapon]) -> bool {
        self.stock as usize <= STOCK.len() && self.count() <= POCKETS && (self.offer.is_some() || self.waiting.is_empty())
            && Weapon::ALL.iter().all(|&w| self.get(w).is_none_or(|m| w != Weapon::Found && arms.contains(&w) && m.sane(w)))
            && self.finds().enumerate().all(|(i, (w, m))| w != Weapon::Found && m.sane(w) && self.get(w).is_none_or(|a| a.seed() != m.seed()) && !self.finds().take(i).any(|q| q.0 == w && q.1.seed() == m.seed()))
    }
    pub(crate) fn carried(&self) -> String {
        let mut v = vec![format!("{}:{}:{}", self.auto as u8, self.forged, self.stock)];
        for &w in Weapon::ALL { if let Some(m) = self.get(w) { v.push(format!("{}:{}", w as u8, m.carried())); } }
        for (w, m) in self.finds() { v.push(format!("+{}:{}", w as u8, m.carried())); }
        v.join(";")
    }
    pub(crate) fn read(s: &str, arms: &[Weapon]) -> Option<Self> {
        let mut it = s.split(';');
        let (a, n) = it.next()?.split_once(':')?;
        let (n, stock) = n.split_once(':')?;
        let mut l = Self { stock: stock.parse().ok()?, auto: match a { "0" => false, "1" => true, _ => return None }, forged: n.parse().ok()?, ..Default::default() };
        for part in it {
            let (id, tag) = part.split_once(':')?;
            let w = Weapon::from_index(id.strip_prefix('+').unwrap_or(id).parse().ok()?)?;
            let m = Make::read(tag)?;
            if id.starts_with('+') {
                if l.count() >= POCKETS { return None; }
                if l.offer.is_none() { l.offer = Some((w, m)); } else { l.waiting.push((w, m)); }
            } else if l.fitted[w as usize].replace(m).is_some() { return None; }
        }
        l.sane(arms).then_some(l)
    }
}
impl Player {
    pub fn handling(&self) -> Stats { self.shown(self.weapon).map_or_else(Stats::default, |m| m.in_hand(self.weapon, self)) }
    /// How long that blow of a row takes to land, and how long after it.
    pub fn times_in(&self, beat: u8) -> (f32, f32) {
        let (w, drawn) = (self.arm_in(beat), self.draws(beat));
        (w.windup, (w.recovery + drawn) * self.gear.recovery(self.weapon) - drawn)
    }
    /// How much of the windup of a plain blow only draws the weapon back, in that blow of a row. The later ones have times of their own.
    pub(crate) fn draws(&self, beat: u8) -> f32 {
        use crate::tuning::arms::{drawn_back, follow};
        if follow(self.weapon, beat).is_some() { 0. } else { drawn_back(self.weapon) * self.arm_in(beat).windup / self.weapon.info().windup }
    }
    pub fn working_arm(&self) -> WeaponInfo { self.arm_in(self.arms.beat) }
    /// The same in that blow of a row.
    fn arm_in(&self, beat: u8) -> WeaponInfo {
        let mut i = *self.holds();
        if let Some(k) = self.found().filter(|_| self.helping_hand()) { i.windup *= k.eased(); i.recovery *= k.eased(); }
        let swing = crate::tuning::arms::follow(self.weapon, beat);
        if let Some((_, start, end, reach, arc, damage, _)) = swing {
            (i.windup, i.recovery, i.reach, i.arc, i.damage) = (start, end, reach, arc, damage);
        }
        if self.loot.get(self.weapon).is_none() { return i; }
        let s = self.handling();
        // What the windup draws back is as much less after the blow, whatever the fittings make of either.
        let drawn = if swing.is_some() { 0. } else { crate::tuning::arms::drawn_back(self.weapon) };
        i.windup *= s.windup; i.recovery = (i.recovery + drawn) * s.recovery - drawn * s.windup; i.reach *= s.reach;
        i.arc *= if i.balls > 0 || self.weapon.uses_shafts() { s.spread } else { s.arc };
        if swing.is_some_and(|q| q.4 == 180.) { i.arc = 180.; }
        i.noise *= s.noise;
        if i.balls <= 1 { i.damage = (i.damage + s.damage).max(1); }
        i
    }
    pub(crate) fn kick(&mut self, strength: f32) {
        if self.loot.get(self.weapon).is_none() { return; }
        let push = self.handling().recoil * strength;
        self.vx -= self.face.cosine() * push;
        self.vy -= self.face.sine() * push;
    }
}
impl World {
    fn mark(&self, source: &str, id: u32) -> u32 {
        Rng::named(self.seed, &format!("arms/{}/{}/{source}/{id}", self.cycle, self.depth)).next()
    }
    pub(crate) fn stock_make(&self, w: Weapon) -> Make { Make::roll(self.mark("shop", w as u32), self.depth as usize, w) }
    pub(crate) fn kit_make(&mut self) {
        let w = self.player.weapon;
        let m = Make::roll(crate::lent::kit_mark(self.seed, self.cycle, self.depth, self.player.arms.kit), 1, w);
        self.player.loot.put(w, m);
    }
    fn roll_arm(&self, seed: u32, preferred: Option<Weapon>, boss: bool) -> Find {
        let mut dice = Rng::named(seed, "family");
        let w = preferred.unwrap_or_else(|| {
            // Add a new drop without rerolling the old order of families.
            let mut crossbow = Rng::named(seed, "crossbow family");
            if self.depth >= 2 && crossbow.int(0, 17) == 0 { return Weapon::Crossbow; }
            let mut k = dice.int(0, Weapon::Caster as i32 - 1) as usize;
            if k >= Weapon::Found as usize { k += 1; }
            Weapon::ALL[k]
        });
        let mut best = Make::roll(seed, self.depth as usize, w);
        if boss {
            for _ in 1..PRIZE_ROLLS {
                let m = Make::roll(dice.next(), self.depth as usize, w);
                if (m.tier(), m.quality()) > (best.tier(), best.quality()) { best = m; }
            }
        }
        (w, best)
    }
    pub(crate) fn chest_arm(&mut self, id: usize, preferred: Option<Weapon>) -> Option<String> {
        let (w, best) = self.roll_arm(self.mark("chest", id as u32), preferred, false);
        let name = best.name(w);
        let equipped = preferred.is_some() && self.receive_arm(w, best).is_ok();
        if !equipped && (w.sling().is_none() || !self.player.loot.add((w, best))) {
            let t = &self.floor.things[id];
            self.drop_make(best, t.x, t.y);
            return Some(format!("{name} on the floor"));
        }
        let p = &self.player;
        self.emit(Ev::WeaponGet, p.x, p.y, w as usize as f32);
        Some(name)
    }
    pub(crate) fn spoils(&mut self, m: &Mob) {
        use crate::map::MobKind::*;
        if self.depth == 0 || self.sim.lab { return; }
        let seed = self.mark("kill", m.id);
        let boss = matches!(m.kind, Crown | Warden | Keeper);
        if boss || Rng::named(seed, "left").chance(if m.clad { CLAD } else { PICKUP }) {
            let great = if boss { self.unique_off(seed, m.x, m.y) } else { None };
            let name = great.unwrap_or_else(|| {
                let (w, made) = self.roll_arm(seed, None, boss);
                self.drop_make(made, m.x, m.y);
                made.name(w)
            });
            if boss { self.say(format!("{name} fell to the floor.")); }
        }
    }
    fn stock(&self) -> Stuff { STOCK.get(self.player.loot.stock.wrapping_sub(1) as usize).copied().unwrap_or(Stuff::Iron) }
    fn smith_offer(&self) -> Make {
        let w = self.player.weapon;
        let seed = self.mark("smith", self.player.loot.forged).wrapping_add(w as u32);
        Make::roll(seed, self.depth as usize, w).from_stock(self.player.loot.stock)
    }
    pub fn compare_loot(&self) -> String {
        let Some((w, m)) = self.player.loot.offer else { return "No spare parts.".into() };
        let was = self.player.loot.get(w).map_or_else(Stats::default, |a| a.stats(w));
        let s = m.stats(w);
        let change = |a:f32,b:f32| ((a / b - 1.) * 100.).round() as i32;
        let (what, delta) = if w.info().balls > 0 || w.uses_shafts() { ("spread", change(s.spread,was.spread)) } else { ("arc",change(s.arc,was.arc)) };
        format!("{} · {} Q{}\nWind {:+}%  Rest {:+}%\nReach {:+}%  {what} {delta:+}%", m.name(w), m.grade().short(), m.quality(), change(s.windup,was.windup), change(s.recovery,was.recovery), change(s.reach,was.reach))
    }
    pub(crate) fn loot_choices(&self) -> Vec<(u8, &'static str, String, String, bool)> {
        let p = &self.player;
        let mut rows = vec![];
        if let Some((w, m)) = p.loot.offer {
            let refusal = if p.weapons.contains(&w) { None } else { self.pickup_hand(w).err() };
            let note = refusal.clone().unwrap_or_else(|| self.compare_loot());
            rows.push((108, "Finds", format!("Equip {}", m.name(w)), note, refusal.is_none()));
            rows.push((113, "Finds", "Inspect find".into(), format!("{}\n{}", m.parts(w), m.details(w)), true));
            rows.push((109, "Finds", format!("Salvage for {} grains", returns(m)), format!("Break it down for {}. The find is lost.", m.material().row().name), p.craft.store.room(m.material()) >= returns(m)));
            if p.loot.count() > 1 { rows.push((111,"Finds",format!("Next of {}",p.loot.count()),"Keep this one and compare the next.".into(),true)); }
        }
        if let Some(m) = p.loot.get(p.weapon) {
            rows.push((112,"Forge","Inspect in hand".into(),format!("{}\n{}",m.parts(p.weapon),m.details(p.weapon)),true));
        }
        if p.weapon != Weapon::Found {
            let m = self.smith_offer();
            let of = self.stock();
            let title = if p.loot.stock == 0 { "Smith's choice" } else { of.row().name };
            rows.push((114, "Forge", format!("Stock  {title}"), format!("{} {} in the bag. Change the stock without changing the roll.", p.craft.store.of(of), of.row().name), true));
            rows.push((110,"Forge",format!("Forge  {}",m.name(p.weapon)),format!("{} {} and {} ether at a smith. Adds a find.\n{}",IRON,of.row().name,PRICE,m.parts(p.weapon)),self.can_forge()));
            if let Some(own) = p.loot.get(p.weapon) && let Some(next) = own.finer() {
                rows.push((115, "Forge", format!("Hone  {} to {}", own.quality(), next.quality()), format!("{FINING} {} and {HEAT} ether. Up to three passes. Does not mend the frame.",own.material().row().name), self.trades_arms() && p.ether >= HEAT && p.craft.store.of(own.material()) >= FINING));
            }
        }
        rows
    }
    fn can_forge(&self) -> bool {
        let p = &self.player;
        p.weapon_in(p.weapon_hand()).is_some() && p.weapon != Weapon::Found && self.trades_arms() && p.loot.count() < POCKETS && p.craft.store.of(self.stock()) >= IRON && p.ether >= PRICE
    }
    pub(crate) fn work_loot(&mut self, n: u8) {
        let w = self.player.weapon;
        if self.player.arms.load > 0. || self.player.arms.draw > 0. || self.player.arms.wedged { return self.say("Free your hands first."); }
        match n {
            114 => self.player.loot.stock = (self.player.loot.stock + 1) % (STOCK.len() as u8 + 1),
            115 => {
                let Some(next) = self.player.loot.get(w).and_then(Make::finer) else { return };
                if !self.trades_arms() || self.player.ether < HEAT || !self.stock_used(next.material(), FINING) { return self.say("Bring matching grains and ether to the wheel."); }
                self.player.ether -= HEAT;
                self.player.loot.put(w, next);
                self.say(format!("Now quality {}.", next.quality()));
            }
            110 => {
                if !self.can_forge() { return self.say("Bring stock and ether to a smith with a spare space."); }
                let m = self.smith_offer();
                if !self.player.loot.add((w, m)) { return self.say("That mark is already yours."); }
                self.stock_used(self.stock(), IRON);
                self.player.ether -= PRICE;
                self.player.loot.forged = self.player.loot.forged.wrapping_add(1);
                self.say(format!("Forged {}. Compare it in Finds.", m.name(w)));
            }
            111 => self.player.loot.next(),
            112 => if let Some(m) = self.player.loot.get(w) { self.say(m.details(w)); },
            113 => if let Some((q,m)) = self.player.loot.offer { self.say(m.details(q)); },
            108 | 109 => {
                let Some((kind, m)) = self.player.loot.offer else { return };
                if n == 108 && (w == Weapon::Staff || kind == Weapon::Staff) && self.planted_staff().is_some() { return self.say("Take up the staff before changing its parts."); }
                if n == 108 && self.arm_on_floor() == Some(kind) { return self.say("Take up your satchel before swapping its strapped weapon."); }
                let old = if n == 109 {
                    let count = returns(m);
                    if self.player.craft.store.room(m.material()) < count { return self.say("No room for the grains."); }
                    self.player.craft.store.add(m.material(), count);
                    None
                } else {
                    let old = if self.player.weapons.contains(&kind) {
                        let hand = crate::wield::Hand::ALL.into_iter().find(|&h| self.player.weapon_in(h) == Some(kind));
                        let said = self.equip_in(hand.unwrap_or(self.player.weapon_hand()), kind);
                        if !said.is_empty() { return self.say(said); }
                        // What one of them was made of does not run into the other, and none of it keeps in a pocket.
                        self.empties_blade(kind);
                        if m.material().row().flow.is_some() { self.player.gear.bound.coats[kind as usize] = None; }
                        self.player.loot.fitted[kind as usize].replace(m)
                    } else {
                        if let Err(why) = self.receive_arm(kind, m) { return self.say(why); }
                        None
                    };
                    self.player.ready_at = self.player.ready_at.larger(self.time + crate::tuning::arms::RECOVER);
                    old.map(|a| (kind, a))
                };
                let l = &mut self.player.loot;
                l.offer = old.or_else(|| l.waiting.pop());
                if n == 108 { self.say(m.name(kind)); } else { self.say(format!("Recovered {} grains of {}.",returns(m),m.material().row().name)); }
            }
            _ => {}
        }
    }
}
fn returns(m: Make) -> u16 { SALVAGE + m.tier() as u16 * PER_TIER }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_whole_find_from_each_kind_of_body() {
        for &a in Weapon::ALL.iter().filter(|&&a| a != Weapon::Found) {
            let mut w = World::lab(7);
            w.mobs.clear();
            w.player.weapons = if a == Weapon::Sword { vec![Weapon::Axe] } else { vec![Weapon::Sword] };
            w.player.weapon = w.player.weapons[0];
            let m = Make::roll(230, 3, a);
            w.drop_make(m,9.5,8.5);
            let id = w.lost.last().unwrap().id;
            // What is long goes over before it lies, and has so long for that.
            let most = ((crate::tuning::hurled::SETTLES + 1.) / crate::tuning::DT) as usize;
            for n in 0..most { if n >= 100 && w.lost.iter().any(|l| l.id == id && l.rests) { break; } w.step(&Input::default()); }
            w.audit().unwrap();
            let l = w.lost.iter().find(|l| l.id == id).unwrap();
            assert!(l.rests, "{a:?}");
            assert_eq!(l.find(),Some(m),"{a:?}");
            let mut r = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{a:?} {}", w.save_why_not()));
            r.take_up(id);
            r.take_up(id);
            assert!(r.player.arm_assigned(a));
            assert_eq!(r.player.loot.get(a), Some(m));
            assert_eq!(r.player.loot.count(), 0);
            assert!(!r.lost.iter().any(|l| l.id == id));
        }
    }
    #[test]
    fn the_weapon_brought_out_of_finds_is_the_one_the_player_chose() {
        let mut w = World::lab(7);
        let old = Make::roll(230, 3, Weapon::Axe);
        let last = Make::roll(541, 2, Weapon::Pistol);
        for m in [old, last] { assert!(w.player.loot.add((m.weapon(), m))); }
        let pick = crate::tape::Between::ChooseFind(old.weapon(), old.seed());
        crate::tape::Between::from_text(&pick.text()).unwrap().on(&mut w);
        assert_eq!(w.player.loot.offer, Some((Weapon::Axe, old)));
        w.work_loot(108);
        assert_eq!(w.player.loot.get(Weapon::Axe), Some(old));
        assert_eq!(w.player.loot.offer, Some((Weapon::Pistol, last)));
        assert_eq!(w.player.weapon, Weapon::Axe);
    }
    #[test]
    fn a_full_bag_leaves_the_find_alone() {
        let mut w = World::lab(3);
        w.player.weapons = vec![Weapon::Sword, Weapon::Bow];
        for k in 0..POCKETS { assert!(w.player.loot.add((Weapon::Bow,Make::roll(k as u32,1,Weapon::Bow)))); }
        let m = Make::roll(502,2,Weapon::Bow);
        w.drop_make(m,9.5,8.5);
        let id = w.lost.last().unwrap().id;
        w.take_up(id);
        assert_eq!(w.lost.last().unwrap().find(),Some(m));
        assert_eq!(w.player.loot.count(),POCKETS);
        assert_eq!(Loot::read(&w.player.loot.carried(), &w.player.weapons),Some(w.player.loot));
    }
}
