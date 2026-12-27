//! A specialist keeps one paid order while this yard belongs to the run.

mod forge;
mod supplies;
pub use forge::{FIT_KILN, FIT_MIRROR, FORGE_WATCH};
pub use supplies::{DELIVER_SUPPLIES, COLLECT_SUPPLIES};
use supplies::{Supply, BRAM};

use crate::folk::{Does, PEOPLE, Turn};
use crate::east::orders::Circuit;
use crate::map::ThingKind;
use crate::nav::clear;
use crate::tuning::{DT, folk::{TALKS, THERE}, village_jobs::*};
use crate::{Ev, Item, Mob, Mode, Phase, World};
use gem_matter::Stuff;
use gem_matter::same::Same;

pub const RESERVE: u8 = 116;
pub const COLLECT: u8 = 119;
pub const LAST: u8 = 121;

struct Plan { name: &'static str, stuff: Stuff, takes: u16, item: Item, station: &'static str }
const PLANS: [Plan; PEOPLE.len()] = [
    Plan { name: "Snare", stuff: Stuff::Iron, takes: SNARE_IRON, item: Item::Snare, station: "the yard anvil" },
    Plan { name: "Rattle", stuff: Stuff::Wood, takes: RATTLE_WOOD, item: Item::Rattle, station: "the lamplighter’s work station" },
    Plan { name: "Scroll of Mapping", stuff: Stuff::Stone, takes: MAP_STONE, item: Item::Mapping, station: "Ilse’s lookout" },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Order { number: u32, left: Option<u16> }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Jobs {
    orders: [Order; PEOPLE.len()],
    pub(crate) circuit: Circuit,
    supplies: Supply,
}

impl Jobs {
    pub(crate) fn words(self, key: &str) -> String {
        let mut rows: Vec<_> = self.orders.iter().zip(&PEOPLE).filter(|(o, _)| o.number > 0).map(|(o, p)| {
            let left = o.left.map_or("-".into(), |n| n.to_string());
            format!("{}:{}:{left}", p.key, o.number)
        }).collect();
        if let Some(words) = self.circuit.words() { rows.push(format!("survey:{words}")); }
        if let Some(words) = self.supplies.words() { rows.push(format!("supplies:{words}")); }
        if rows.is_empty() { String::new() } else { format!(" {key}={}", rows.join(",")) }
    }

    pub(crate) fn read(text: &str, key: &str) -> Option<Self> {
        let mut words = text.split_whitespace().filter_map(|s| s.split_once('=')).filter(|(k, _)| *k == key);
        let Some((_, words_in)) = words.next() else { return Some(Self::default()) };
        if words.next().is_some() || words_in.is_empty() { return None; }
        let mut jobs = Self::default();
        for row in words_in.split(',') {
            let (who, rest) = row.split_once(':')?;
            if who == "survey" {
                if jobs.circuit.known() { return None; }
                jobs.circuit = Circuit::read(rest)?;
                continue;
            }
            if who == "supplies" {
                if jobs.supplies != Supply::default() { return None; }
                jobs.supplies = Supply::read(rest)?;
                continue;
            }
            let (number, left) = rest.split_once(':')?;
            let at = PEOPLE.iter().position(|p| p.key == who)?;
            let number: u32 = number.parse().ok()?;
            if number == 0 || jobs.orders[at].number != 0 { return None; }
            let left = if left == "-" { None } else {
                let n: u16 = left.parse().ok()?;
                (n <= WORK_TICKS).then_some(Some(n))?
            };
            jobs.orders[at] = Order { number, left };
        }
        let bram = jobs.orders[BRAM];
        (jobs.supplies == Supply::default() || bram.number > 0 && (!jobs.supplies.active() || bram.left.is_some())).then_some(jobs)
    }

    /// Between the checkpoint and an exact save only paid work can advance.
    pub(crate) fn live(self, then: Self) -> bool {
        self.circuit == then.circuit && self.supplies == then.supplies && self.orders.iter().zip(then.orders).all(|(now, then)| now.number == then.number && match (now.left, then.left) {
            (Some(now), Some(then)) => now <= then,
            (None, None) => true,
            _ => false,
        })
    }
}

impl World {
    pub(crate) fn keeps_village_jobs(&self) -> bool { self.seats() == 1 && self.party.road_work.is_none() }

    pub fn village_jobs_here(&self) -> bool {
        self.ways.above && self.home.road && self.depth == 0 && self.floor.is_country() && self.keeps_village_jobs()
    }

    fn village_station(&self, who: usize, m: &Mob) -> Result<&'static Turn, String> {
        let p = &PEOPLE[who];
        if m.gone || matches!(m.mode, Mode::Dead | Mode::Down | Mode::Flee | Mode::Stagger)
            || m.can(gem_matter::Can::Grip) == 0. {
            return Err(format!("{} is hurt or away.", p.name));
        }
        if m.v > self.time || self.home.folk[who].sore > 0 { return Err(format!("{} wants to be left alone.", p.name)); }
        let turn = p.at(self.hour());
        if turn.does != Does::Works || m.mode == Mode::Sleep { return Err(format!("{} is off shift.", p.name)); }
        if (m.x - turn.at.0).hypotenuse(m.y - turn.at.1) > THERE * 2. {
            return Err(format!("{} is away from {}", p.name, PLANS[who].station));
        }
        if p.kind == crate::map::MobKind::Smith && !self.floor.things.iter().any(|t| t.kind == ThingKind::Anvil
            && !t.gone && (t.x, t.y) == turn.faces) {
            return Err("The yard anvil is gone.".into());
        }
        Ok(turn)
    }

    fn village_worker(&self, who: usize) -> Option<&Mob> {
        self.mobs.iter().find(|m| m.kind == PEOPLE[who].kind && !m.gone)
    }

    fn at_village_job(&self, who: usize) -> Result<(), String> {
        let p = &PEOPLE[who];
        if self.phase != Phase::Play || !self.village_jobs_here() { return Err("Work orders are taken in your funded yard.".into()); }
        let m = self.village_worker(who).ok_or_else(|| format!("{} is away.", p.name))?;
        let station = self.village_station(who, m)?;
        let you = &self.player;
        if (you.x - station.at.0).hypotenuse(you.y - station.at.1) > TALKS || !self.level_with(m.x, m.y)
            || (you.x - m.x).hypotenuse(you.y - m.y) > TALKS || !clear(&self.floor, you.x, you.y, m.x, m.y, false) {
            return Err(format!("Meet {} at {}.", p.name, PLANS[who].station));
        }
        Ok(())
    }

    fn reserve_village_job(&self, who: usize) -> Result<(), String> {
        if self.jobs.orders[who].left.is_some() { return Err("The specialist already has your order.".into()); }
        if self.jobs.orders[who].number == u32::MAX { return Err("There is no room in the order book.".into()); }
        self.at_village_job(who)?;
        let p = &PLANS[who];
        let have = self.player.craft.store.of(p.stuff);
        if have < p.takes { return Err(format!("Bring {} more {}.", p.takes - have, p.stuff.row().name)); }
        Ok(())
    }

    fn collect_village_job(&self, who: usize) -> Result<(), String> {
        if who == BRAM && self.jobs.supplies.active() { return Err("Bram is handling your building supplies order.".into()); }
        if self.jobs.orders[who].left != Some(0) { return Err("Your order is not ready to collect.".into()); }
        self.at_village_job(who)?;
        if self.player.items.len() >= self.player.slots { return Err("Make room in your satchel.".into()); }
        Ok(())
    }

    pub(crate) fn village_job_choices(&self, rows: &mut Vec<(u8, &'static str, String, String, bool)>) {
        if !self.village_jobs_here() { return; }
        for (who, (p, plan)) in PEOPLE.iter().zip(&PLANS).enumerate() {
            if who == BRAM && self.jobs.supplies.active() { continue; }
            let (n, name, note, can) = match self.jobs.orders[who].left {
                None => {
                    let can = self.reserve_village_job(who);
                    let note = format!("{}/{} {} carried. {}", self.player.craft.store.of(plan.stuff), plan.takes,
                        plan.stuff.row().name, can.as_ref().err().map_or("Leave the materials for one order.", String::as_str));
                    (RESERVE, format!("Order a {} from {}", plan.name, p.name), note, can.is_ok())
                }
                Some(0) => {
                    let can = self.collect_village_job(who);
                    (COLLECT, format!("Collect the {} from {}", plan.name, p.name),
                        can.as_ref().err().map_or("Paid and ready to carry on your next descent.", String::as_str).into(), can.is_ok())
                }
                Some(left) => {
                    let note = self.village_wait(who, left);
                    (COLLECT, format!("{} is making your {}", p.name, plan.name), note, false)
                }
            };
            rows.push((n + who as u8, "Specialist work", name, note, can));
        }
        rows.push(self.watch_forge_choice());
        rows.push(self.kiln_fit_choice());
        rows.push(self.mirror_fit_choice());
        rows.push(self.supply_choice());
    }

    fn village_wait(&self, who: usize, left: u16) -> String {
        let clock = (f32::from(left) * DT).ceil() as u16;
        let name = PEOPLE[who].name;
        let blocked = self.village_worker(who).map_or_else(|| Some(format!("{name} is away.")), |m| {
            self.village_station(who, m).err().or_else(|| (m.mode != Mode::Kneel).then(|| format!("{name} needs room to get back to work.")))
        });
        format!("Materials paid. {clock} s of work left. {}", blocked.as_deref().unwrap_or("Work is underway."))
    }

    pub(crate) fn work_village_job(&mut self, n: u8) {
        if n == FORGE_WATCH { return self.forge_watch(); }
        if n == FIT_KILN { return self.fit_kiln(); }
        if n == FIT_MIRROR { return self.fit_mirror(); }
        if matches!(n, DELIVER_SUPPLIES | COLLECT_SUPPLIES) { return self.work_supplies(n == COLLECT_SUPPLIES); }
        let (who, collect) = if n < COLLECT { ((n - RESERVE) as usize, false) } else { ((n - COLLECT) as usize, true) };
        let can = if collect { self.collect_village_job(who) } else { self.reserve_village_job(who) };
        if let Err(why) = can { return self.say(why); }
        let (p, plan) = (&PEOPLE[who], &PLANS[who]);
        let words = if collect {
            self.jobs.orders[who].left = None;
            self.give(plan.item);
            self.know(plan.item);
            format!("{} hands you the {} you paid for.", p.name, plan.name)
        } else {
            if !self.stock_used(plan.stuff, plan.takes) { return; }
            let order = &mut self.jobs.orders[who];
            order.number += 1;
            order.left = Some(WORK_TICKS);
            self.emit(Ev::Buy, self.player.x, self.player.y, 0.);
            format!("{} takes your {} for one {}.", p.name, plan.stuff.row().name, plan.name)
        };
        self.write_checkpoint();
        self.say(words);
    }

    pub(crate) fn village_job_step(&mut self, who: usize, m: &Mob) {
        let Some(left) = self.jobs.orders[who].left.filter(|&n| n > 0) else { return };
        if self.village_jobs_here() && self.village_station(who, m).is_ok() { self.jobs.orders[who].left = Some(left - 1); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_record_has_one_receipt_per_specialist_and_a_bounded_clock() {
        let empty = Jobs::read("gem1 seed=7", "jobs").unwrap();
        assert_eq!(empty, Jobs::default());
        assert!(empty.words("jobs").is_empty());
        for invalid in [
            "jobs=smith:1:0,smith:2:0", "jobs=smith:0:1", "jobs=smith:1:361",
            "jobs=smith:1:0 jobs=watcher:1:0", "jobs=outfitter:1:0", "jobs=smith:1:-:0",
        ] { assert!(Jobs::read(invalid, "jobs").is_none(), "{invalid}"); }
        let read = |rows: &str| Jobs::read(rows, "jobs").unwrap();
        let paid = read("jobs=smith:1:300,watcher:2:-");
        let ready = read("jobs=smith:1:0,watcher:2:-");
        assert_eq!(read(&paid.words("jobs")), paid);
        assert!(ready.live(paid));
        assert!(!paid.live(ready));
        assert!(!read("jobs=smith:1:0,watcher:2:0").live(paid));
        assert!(!read("jobs=smith:2:0,watcher:2:-").live(paid));
        let timber = read("jobs=lamplighter:1:240,supplies:wood-paid");
        let sorted = read("jobs=lamplighter:1:0,supplies:wood-paid");
        assert_eq!(read(&timber.words("jobs")), timber);
        assert!(sorted.live(timber));
        assert!(!read("jobs=lamplighter:1:0").live(timber));
        assert!(!read("jobs=lamplighter:1:0,supplies:leaf-paid").live(timber));
        for invalid in ["jobs=supplies:wood-paid", "jobs=supplies:leaf", "jobs=lamplighter:1:-,supplies:leaf-paid", "jobs=lamplighter:1:-,supplies:leaf,supplies:leaf"] {
            assert!(Jobs::read(invalid, "jobs").is_none(), "{invalid}");
        }
    }
}
