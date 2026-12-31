//! What survives closing the window: the start of the floor you were on, and the machine's records. Both are one line of
//! `key=value` pairs, so a save can be read by eye and an unknown key from a newer version is simply ignored.

use gem_matter::same::Alike;
use crate::data::*;
use crate::state::*;
use crate::tuning::*;
use gem_matter::Stuff;
use std::fmt::Write;

fn list<T: Copy>(v: &[T], id: impl Fn(T) -> usize) -> String { v.iter().map(|t| id(*t).to_string()).collect::<Vec<_>>().join(",") }
pub(crate) fn get<'a>(s: &'a str, key: &str) -> Option<&'a str> { s.trim().split(' ').find_map(|p| p.split_once('=').filter(|p| p.0 == key).map(|p| p.1)) }
fn num<T: std::str::FromStr>(s: &str, key: &str) -> Option<T> { get(s, key)?.parse().ok() }
fn ids<T>(s: &str, key: &str, of: impl Fn(usize) -> Option<T>) -> Vec<T> { get(s, key).unwrap_or("").split(',').filter_map(|n| of(n.parse().ok()?)).collect() }
/// Nobody has the same of these twice.
fn once<T: PartialEq + Copy>(v: &mut Vec<T>) { let mut had = vec![]; v.retain(|t| { let new = !had.contains(t); had.push(*t); new }); }

impl World {
    pub(crate) fn write_checkpoint(&mut self) { self.party_writes(World::write_one); }
    fn write_one(&mut self) {
        self.fate.lands();
        let (p, s) = (&self.player, &self.stats);
        let mut o = String::from("gem1");
        let _ = write!(o, " seed={} cycle={} depth={} delver={} lives={} max={} gems={} oil={} lamp={} slots={} weapon={}", self.seed, self.cycle, self.depth, self.delver as usize, p.lives, p.max_lives, p.gems, p.oil, p.lamp_up as u8, p.slots, p.weapon as usize);
        let _ = write!(o, " weapons={} items={} known={} relics={} charge={} deeds={}", list(&p.weapons, |w| w as usize), list(&p.items, |w| w as usize), list(&p.known, |w| w as usize), list(&p.relics, |w| w as usize), list(self.lore.written_charge(), |w| w as usize), list(&self.deeds, |w| w as usize));
        let _ = write!(o, " taken={} spent={} lost={} kills={} rooms={} seconds={} lore={} books={} charges={} ether={} stolen={}", s.taken, s.spent, s.lives_lost, s.kills, s.rooms, s.seconds, self.sim.lore_seed, self.sim.books_used as u8, self.player.charges, self.player.ether, self.sim.stolen);
        if p.gaps != 0 { let _ = write!(o, " gaps={}", p.gaps); }
        let _ = write!(o, " {}", self.player.gear.to_text());
        if p.gear.fuel != Stuff::Oil { let _ = write!(o, " fuel={:?}", p.gear.fuel); }
        let _ = write!(o, " {} {}", self.player.gear.bound.to_text(), self.player.craft.to_text());
        if self.player.gear.irons.temper.iter().any(|t| t.any()) { let _ = write!(o, " {}", self.player.gear.irons.to_text()); }
        let _ = write!(o, " paid={}", self.sim.commission.is_some_and(|c| c.paid) as u8);
        let _ = write!(o, " {}", self.fate.to_text());
        let _ = write!(o, " owed={}", self.player.owed);
        if !self.sim.fell.is_empty() { let _ = write!(o, " fell={}", self.sim.fell); }
        let _ = write!(o, " {}", self.sky.to_text());
        o += &self.snow.to_text();
        o += &self.clouds.to_text();
        if self.stars.had > 0 { let _ = write!(o, " star={}", self.stars.had); }
        o += &self.ways.to_text();
        o += &self.odds.to_text();
        let _ = write!(o, " {}", self.player.wounds.to_text());
        let _ = write!(o, " shield={} blades={}", crate::shields::to_text(self.player.gear.shield.as_ref()), self.player.gear.blades_text());
        if let Some(b) = &p.gear.shield_right { let _ = write!(o, " shield_right={}", crate::shields::to_text(Some(b))); }
        for h in crate::wield::Hand::ALL { if let Some(t) = p.gear.torch_in(h) { let _ = write!(o, " torch{}={}", h as u8, t.to_text()); } }
        o += &self.player.gear.piece_text();
        let _ = write!(o, " {}", self.player.limbs.to_text());
        if let Some((p, s)) = self.slab.took { let _ = write!(o, " took={p:?}:{s:?}"); }
        if self.landing.on { o += " landing=1"; }
        let _ = write!(o, " arms={} loot={}", p.arms.carried(), p.loot.carried());
        if let Some(clocks) = self.home.courtyard_text(self.time) { let _ = write!(o, " courtyard={clocks}"); }
        if self.home.lockers.written() { let _ = write!(o, " locker={}", self.home.lockers.text()); }
        if let Some(hands) = p.wield_checkpoint() { let _ = write!(o, " wield={hands}"); }
        if self.home.road && self.seated() == 0 { o += " road=1"; }
        if self.ways.above && self.seated() == 0 { o += &self.home.hoist.words(); }
        if self.keeps_village_jobs() { o += &self.jobs.words("jobs"); }
        self.sim.checkpoint = o;
    }
    /// After the wood has been paid, keep the signs even on a restart of this floor. Only the payer's wood
    /// is capped. The rest of the start, including anything found since, must not be written anew.
    pub fn set_road(&mut self, paid: bool) {
        self.home.road = paid && self.ways.above;
        // The account that the company keeps says the same as the signs do, or nobody could open what is saved.
        if let Some(work) = &mut self.party.road_work {
            let all = crate::tuning::road::WOOD;
            if self.home.road { work.wood = all; } else if work.wood == all { (work.wood, work.finished_at) = (0, None); }
        }
        let (payer, wood) = (self.seated(), self.player.craft.store.of(Stuff::Wood));
        if self.sim.checkpoint.is_empty() || self.home.road == (get(&self.sim.checkpoint, "road") == Some("1")) { return; }
        let mut text = std::mem::take(&mut self.sim.checkpoint);
        if self.home.road {
            text += " road=1";
            if payer == 0 { let _ = write!(text, " road_wood={wood}"); }
            else if let Some(seat) = get(&text, &format!("seat{payer}")) {
                let key = format!(" seat{payer}={seat}");
                text = text.replacen(&key, &format!("{key}~road_wood={wood}"), 1);
            }
        } else {
            text = text.split(' ').filter(|w| *w != "road=1" && !w.starts_with("road_wood="))
                .map(|w| w.split_once("~road_wood=").map_or(w, |(seat, _)| seat)).collect::<Vec<_>>().join(" ");
        }
        self.party_checkpoint(text);
    }
    /// The run as it stood when this floor began. Empty once the run is over: a finished run cannot be resumed.
    pub fn checkpoint(&self) -> &str { if matches!(self.phase, Phase::Won | Phase::Lost) { "" } else { &self.sim.checkpoint } }

    /// The same line, and after it what there is left of what was brought to this floor and has been used on it. Whoever has to
    /// begin the floor again gets none of that back; what he found there, or paid for, is where it was.
    pub fn checkpoint_now(&self) -> String {
        if self.checkpoint().is_empty() || self.player.lives < 1 { return String::new(); }
        let (p, start) = (&self.player, self.checkpoint());
        let mut o = start.to_string();
        // What stands in a satchel on this floor has not been used either.
        let mut items = p.items.clone();
        if self.party.alone() || !p.wears_satchel() { items.extend(self.satchels_hold()); }
        let had = ids(start, "items", Item::from_index).into_iter().filter(|i| items.iter().position(|o| o == i).map(|k| items.swap_remove(k)).is_some()).collect::<Vec<_>>();
        // Of what was brought, whatever is gone leaves its place empty.
        let mut then = Player { items: ids(start, "items", Item::from_index), gaps: num(start, "gaps").unwrap_or(0), ..Default::default() };
        let mut held = had.clone();
        let gone = (0..then.items.len()).filter(|k| held.iter().position(|i| *i == then.items[*k]).map(|h| held.remove(h)).is_none()).map(|k| then.place(k)).filter(|p| *p < 32).fold(0, |g, p| g | 1 << p);
        then.gaps |= gone;
        let _ = write!(o, " left_lives={} left_charges={} left_oil={} left_ether={} left_items={}", p.lives, p.charges, p.oil, p.ether, list(&had, |w| w as usize));
        let _ = write!(o, " left_arms={} left_blades={} left_gems={} left_coals={}", p.arms.carried(), p.gear.blades_text(), p.gems, p.craft.coals());
        if then.gaps != 0 { let _ = write!(o, " left_gaps={}", then.gaps); }
        for w in [p.gear.to_text(), p.craft.to_text()].iter().flat_map(|t| t.split(' ')).filter(|w| ["dull=", "cracked=", "store="].iter().any(|k| w.starts_with(k))) { let _ = write!(o, " left_{w}"); }
        o
    }

    pub(crate) fn checkpoint_exact(&self) -> String {
        let mut start = self.checkpoint_now();
        if !start.is_empty() && self.keeps_village_jobs() && self.jobs != Default::default()
            && crate::village_jobs::Jobs::read(self.checkpoint(), "jobs") != Some(self.jobs) {
            start += &self.jobs.words("jobs_now");
        }
        start
    }
    /// What `checkpoint_now` says is left. A line that does not say gives back what there was.
    fn uses_up(p: &mut Player, s: &str) {
        fn least<T: PartialOrd + Default + std::str::FromStr>(s: &str, key: &str, n: &mut T) { if let Some(l) = num::<T>(s, key).filter(|l| *l < *n) { *n = if l < T::default() { T::default() } else { l }; } }
        least(s, "left_lives", &mut p.lives);
        least(s, "left_gems", &mut p.gems);
        if let Some(n) = num(s, "left_coals") { p.craft.limit_coals(n); }
        least(s, "left_charges", &mut p.charges);
        least(s, "left_oil", &mut p.oil);
        least(s, "left_ether", &mut p.ether);
        if get(s, "left_items").is_some() { (p.items, p.gaps) = (ids(s, "left_items", Item::from_index), num(s, "left_gaps").unwrap_or(0)); }
        let now = crate::gear::Gear::from_text(get(s, "left_dull"), None, get(s, "left_cracked"));
        for (d, n) in p.gear.dull.iter_mut().zip(now.dull) { *d = d.larger(n); }
        p.gear.cracked |= now.cracked;
        if let Some(n) = num(s, "road_wood") {
            p.craft.store.spend(Stuff::Wood, p.craft.store.of(Stuff::Wood).saturating_sub(n));
        }
        crate::hoist::restore_stock(&mut p.craft.store, s);
        if get(s, "left_store").is_some() {
            let now = crate::craft::Craft::from_text(get(s, "left_store"), None).store;
            for (stuff, n) in p.craft.store.clone().all() { p.craft.store.spend(stuff, n.saturating_sub(now.of(stuff))); }
        }
    }

    /// The run as `save` left it; or, of a `checkpoint`, the same floor from its first step. None when the text is not a save
    /// this version understands.
    pub fn resume(text: &str) -> Option<World> { crate::party::resumes(text, Default::default(), Default::default(), |text, _, _| World::resume_with(text, None)) }
    /// The same, in a place above that has seen something already. That is kept beside the run, and what is kept there is newer.
    pub fn resume_as(text: &str, home: crate::home::Home, shown: crate::house::Shown) -> Option<World> { crate::party::resumes(text, home, shown, World::resume_one) }
    fn resume_one(text: &str, home: crate::home::Home, shown: crate::house::Shown) -> Option<World> { World::resume_with(text, Some((home, shown))) }
    fn resume_with(text: &str, above: Option<(crate::home::Home, crate::house::Shown)>) -> Option<World> { if text.starts_with("gem2 ") || text.starts_with("gem3 ") { World::save_read(text, above) } else { World::resume_floor(text, above) } }
    pub(crate) fn resume_floor(text: &str, above: Option<(crate::home::Home, crate::house::Shown)>) -> Option<World> {
        let s = text.trim();
        if !s.starts_with("gem1 ") { return None; }
        let depth: u32 = num(s, "depth").filter(|d| (0..=FLOORS + 1).contains(d))?;
        let mut w = World::new(num(s, "lore")?, Delver::from_index(num(s, "delver")?)?);
        (w.seed, w.cycle) = (num(s, "seed")?, num(s, "cycle")?);
        let p = &mut w.player;
        (p.lives, p.max_lives, p.gems, p.slots) = (num(s, "lives")?, num(s, "max")?, num(s, "gems")?, num(s, "slots")?);
        p.owed = num::<i32>(s, "owed").unwrap_or(0).clamp(0, 9999);
        p.charges = num::<i32>(s, "charges")?.clamp(0, CHARGES_MAX);
        p.ether = num::<f32>(s, "ether").filter(|n| n.is_finite())?.clamp(0., 100.);
        p.oil = num::<f32>(s, "oil").filter(|n| n.is_finite())?.clamp(0., OIL_MAX);
        p.lamp_up = num::<u8>(s, "lamp")? == 1;
        p.raise = p.lamp_up as u8 as f32;
        p.weapon = Weapon::from_index(num(s, "weapon")?)?;
        p.weapons = ids(s, "weapons", Weapon::from_index);
        if let Some(t) = get(s, "loot") { p.loot = crate::loot::Loot::read(t, &p.weapons)?; }
        if let Some(hands) = get(s, "wield") { p.read_wield_checkpoint(hands)?; }
        // A run that left its sword in the yard went down with it in hand all the same, and is written so.
        p.holds_only_own();
        if !p.weapon_selection_sane() { return None; }
        p.gear = crate::gear::Gear::from_text(get(s, "dull"), get(s, "plates"), get(s, "cracked"));
        // Saves from before had nothing but oil in it.
        p.gear.fuel = get(s, "fuel").and_then(crate::craft::named).filter(|s| gem_matter::light::wick(*s).is_some()).unwrap_or(Stuff::Oil);
        p.gear.bound = crate::craft::Bound::from_text(get(s, "edges"), get(s, "coats"));
        p.gear.irons = crate::temper::Irons::from_text(get(s, "temper"));
        p.craft = crate::craft::Craft::from_text(get(s, "store"), get(s, "power"));
        p.wounds = crate::wounds::Wounds::from_text(get(s, "wounds"));
        p.limbs = crate::limbs::Limbs::from_text(get(s, "limbs"));
        p.items = ids(s, "items", Item::from_index);
        p.gaps = num(s, "gaps").unwrap_or(0);
        if let Some(t) = get(s, "arms") { p.arms = crate::arsenal::Arms::read(t)?; p.clothe(); }
        if let Some(t) = get(s, "left_arms") { p.arms.left(crate::arsenal::Arms::read(t)?); }
        p.charges = p.charges.smaller(CHARGES_MAX - p.arms.loaded as i32);
        World::uses_up(p, s);
        if !(1..=p.max_lives).contains(&p.lives) || p.gems < 0 || p.slots > 16 || w.cycle > 9999 || !num::<f32>(s, "seconds")?.is_finite() { return None; }
        p.items.truncate(p.slots);
        p.tidy_gaps();
        if p.places() > p.slots { p.gaps = 0; }
        p.known = ids(s, "known", Item::from_index);
        p.relics = ids(s, "relics", Relic::from_index);
        p.gear.shield = get(s, "shield").and_then(crate::shields::from_text);
        p.gear.shield_right = get(s, "shield_right").and_then(crate::shields::from_text);
        for h in crate::wield::Hand::ALL { p.gear.torches[h.index()] = get(s, if h == crate::wield::Hand::Right { "torch0" } else { "torch1" }).and_then(crate::torches::Torch::from_text); }
        p.gear.blades_from(get(s, "blades").unwrap_or(""));
        if let Some(t) = get(s, "left_blades") { p.gear.fittings_left(t); }
        p.weapons_with(get(s, "piece"))?;
        if !p.loadout_sane() { return None; }
        let charge = ids(s, "charge", |n| [Charge::Blessed, Charge::Plain, Charge::Cursed].into_iter().find(|c| *c as usize == n));
        if [Item::Bomb as usize + 1, Item::ALL.len()].contains(&charge.len()) {
            w.lore.charge[..charge.len()].copy_from_slice(&charge);
        }
        w.deeds = ids(s, "deeds", Deed::from_index);
        once(&mut p.weapons); once(&mut p.known); once(&mut p.relics); once(&mut w.deeds);
        w.stats = Stats { taken: num(s, "taken")?, spent: num(s, "spent")?, lives_lost: num(s, "lost")?, kills: num(s, "kills")?, rooms: num(s, "rooms")?, seconds: num(s, "seconds")?, floor_lamp: false };
        w.sim.books_used = num::<u8>(s, "books")? == 1;
        w.sim.stolen = num::<f32>(s, "stolen").filter(|n| n.is_finite()).unwrap_or(0.).clamp(0., 100.);
        w.fate = crate::fate::Fate::from_text(get(s, "fate"), get(s, "tried"));
        w.sky = crate::sky::Sky::from_text(get(s, "sky"), w.seed);
        w.snow = crate::snow::Snow::from_text(get(s, "snow"));
        w.clouds.blown(get(s, "clouds"));
        w.stars.had = get(s, "star").and_then(|v| v.parse().ok()).unwrap_or(0);
        w.ways = crate::ways::Ways::from_text(get(s, "ways"), get(s, "stays") == Some("1"));
        w.ways.above |= depth == 0;
        (w.home, w.shown) = above.unwrap_or_default();
        w.home.road = w.ways.above && (w.home.road || get(s, "road") == Some("1"));
        w.jobs = crate::village_jobs::Jobs::read(s, "jobs")?;
        if w.jobs != Default::default() && !w.home.road { return None; }
        w.home.hoist = if w.ways.above { w.home.hoist.newer(get(s, "hoist").and_then(crate::hoist::Hoist::read).unwrap_or_default()) }
            else { Default::default() };
        if let Some(clocks) = get(s, "courtyard") { w.home.read_courtyard(clocks, Some(w.time)); }
        if let Some(locker) = get(s, "locker") { w.home.lockers = crate::locker::Lockers::read(locker)?; }
        w.odds = crate::odd::Odds::from_text(get(s, "odd"), get(s, "knew"));
        w.odds.gift = crate::uniques::Gift::from_text(get(s, "gift"));
        w.events.clear();
        w.fallen = get(s, "fell").map_or(vec![], |t| crate::ground::from_text(t, depth));
        w.slab.took = get(s, "took").and_then(|v| v.split_once(':')).and_then(|(p, s)| Some((crate::limbs::Place::ALL.into_iter().find(|k| format!("{k:?}") == p)?, crate::craft::named(s)?)));
        w.landing.due = num::<u8>(s, "landing") == Some(1);
        w.arrives(depth, depth);
        if num::<u8>(s, "paid") == Some(1) { if let Some(c) = &mut w.sim.commission { c.paid = true; } w.write_checkpoint(); }
        Some(w)
    }
}

impl Records {
    pub fn to_text(&self) -> String {
        let returns = if self.road_returns == 0 { String::new() } else { format!(" returns={}", self.road_returns) };
        let lake = if self.lake_practice { " lake_practice=1" } else { "" };
        format!("rec1 runs={} escapes={} haul={} deepest={} fastest={} gems={} as={} deeds={} last={} counted={} open={} odds={} said={}{}{} {}", self.runs, self.escapes, self.best_haul, self.deepest, self.fastest, self.gems_ever, list(&self.escaped_as, |d| d as usize), list(&self.deeds, |d| d as usize), self.last_delver.map_or(-1, |d| d as i32), self.counted, self.open, self.odd.to_text(), self.said, returns, lake, self.learnt.to_text())
    }
    pub fn from_text(s: &str) -> Records {
        if !s.trim().starts_with("rec1") { return Records::default(); }
        Records {
            runs: num(s, "runs").unwrap_or(0), escapes: num(s, "escapes").unwrap_or(0), best_haul: num(s, "haul").unwrap_or(0), deepest: num(s, "deepest").unwrap_or(0), fastest: num(s, "fastest").unwrap_or(0.),
            gems_ever: num(s, "gems").unwrap_or(0), escaped_as: ids(s, "as", Delver::from_index), deeds: ids(s, "deeds", Deed::from_index), last_delver: num::<usize>(s, "last").and_then(Delver::from_index), counted: num(s, "counted").unwrap_or(0), learnt: crate::learn::Learnt::from_text(|k| get(s, k)), open: num::<u8>(s, "open").unwrap_or(0) & 7, said: get(s, "said").unwrap_or_default().to_string(),
            odd: get(s, "odds").and_then(crate::odd::Known::from_text).unwrap_or_default(),
            road_returns: num::<u8>(s, "returns").unwrap_or(0) & 7,
            lake_practice: get(s, "lake_practice") == Some("1"),
        }
    }
    /// Counts a finished run (all but the gems of it that are in the tally already), and returns the deeds nobody had done before.
    pub fn finish(&mut self, w: &World) -> Vec<Deed> {
        let won = w.phase == Phase::Won;
        self.gems_ever += (w.stats.taken - std::mem::replace(&mut self.counted, w.stats.taken)).max(0) as u32;
        self.deepest = self.deepest.larger(w.depth + w.cycle * FLOORS);
        let mut new: Vec<Deed> = w.deeds.iter().copied().filter(|d| !self.deeds.contains(d)).collect();
        if won {
            self.escapes += 1;
            self.best_haul = self.best_haul.larger(w.player.gems);
            if self.fastest == 0. || w.stats.seconds < self.fastest { self.fastest = w.stats.seconds; }
            if !self.escaped_as.contains(&w.delver) { self.escaped_as.push(w.delver); }
            if self.escaped_as.len() == Delver::ALL.len() && !self.deeds.contains(&Deed::EveryDelver) { new.push(Deed::EveryDelver); }
        }
        self.deeds.extend(&new);
        new
    }
}
