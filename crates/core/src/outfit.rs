//! The same counter above and below. Once somebody takes an outfit the other offers are gone.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::make::Make;
use crate::{data::Item, map::ThingKind};
use crate::ether::Body;
use crate::powers::Verb;
pub(super) const HEADS: [&str; 9] = ["Broadhead", "Bodkin", "Blunt", "Water", "Tow", "Rattle", "Line", "Bile", "Balm"];
const DEVICES: [&str; 8] = ["Door wedge", "Ratchet clamp", "Pocket winch", "Drop weight", "Shutter lamp", "Pouring bladder", "Listening cup", "Folding prop"];
const KITS: [(&str, Weapon, &str); 11] = [
    ("Ferryman", Staff, "Draw then Set. 30 ether. Four fewer places."),
    ("Lamplighter", Bow, "Six shafts, water and a knife. Cracked lamp."),
    ("Bellbreaker", Greatsword, "Long blade and quilted shoulders. Two fewer places."),
    ("Seamstress", Knife, "A knife and a bill. One fewer life."),
    ("Lockwright", Pick, "Pick, clamp, iron and snare. One fewer life."),
    ("Bearer", Spear, "Shield and plates. Four fewer places."),
    ("Kiln tender", Staff, "Fork, one coal, 10 ether and Stoke. Less oil."),
    ("Graftwright", Pick, "Iron for a hand at the forge. Less oil."),
    ("Quarry hand", Maul, "The maul and four fewer places."),
    ("Powder clerk", Pistol, "Knife and two charges. Less oil."),
    ("Turnkey", Bailiff, "Shield, rattle and two charges. One already in."),
];
fn extra_arm(n: u8) -> Option<Weapon> {
    match n { 21 | 29 => Some(Knife), 23 => Some(Bill), _ => None }
}
pub(crate) const QUILT: u8 = 1;
pub(crate) const WATCH: u8 = 2;
pub(crate) const WATCH_NAME: &str = "Watch coat";
pub(crate) const REED: u8 = 3;
pub(crate) const REED_NAME: &str = "Reed mantle";
pub(crate) const KILN: u8 = 4;
pub(crate) const MIRROR: u8 = 5;
pub(crate) const QUIET_WATCH: u8 = SUITS.len() as u8 + 1;
pub(crate) const QUIET_NAME: &str = "Quiet Watch coat";
/// Nobody sells it, so it is in no list of the counter's.
pub(crate) const ROOT: u8 = QUIET_WATCH + 1;
pub(crate) const ROOT_NAME: &str = "Root Coat";
pub(crate) const ROOT_STUFF: Stuff = Stuff::Bark;
/// The name and the stuff of a cut that is all of one stuff.
pub(crate) fn uniform(cut: u8) -> Option<(&'static str, Stuff)> { if cut == ROOT { Some((ROOT_NAME, ROOT_STUFF)) } else { SUITS.get(cut.wrapping_sub(1) as usize).copied() } }
pub(crate) const SUITS: [(&str, Stuff); 5] = [("Quilted jack", Stuff::Cloth), (WATCH_NAME, Stuff::Iron), (REED_NAME, Stuff::Leaf), ("Kiln apron", Stuff::Stone), ("Mirror harness", Stuff::Lightstone)];
impl Player {
    fn supplies_for(&mut self, w: Weapon) {
        let a = &mut self.arms;
        if w.uses_shafts() { a.arrows = a.arrows.saturating_add(ARROWS); }
        if w == Ram { a.stone = true; }
        if w == Caster { a.bulbs[0] = a.bulbs[0].saturating_add(1); a.head = 3; }
    }
    pub(crate) fn outfit(&mut self, n: u8) {
        let Some(&(_, w, _)) = KITS.get(n.wrapping_sub(20) as usize) else { return };
        self.arms.clear_grip(); self.arms.kit = n;
        self.draw_weapon(w);
        self.weapons.retain(|v| *v != Pistol);
        self.forget_loadout(Pistol);
        if !self.weapons.contains(&w) { self.weapons.push(w); }
        if let Some(extra) = extra_arm(n) {
            self.weapons.push(extra);
            if extra.sling().is_none() || extra.sling() == Some(0) && w != Sword {
                self.hold_kit_extra(extra);
            }
        }
        match n {
            20 => { self.craft.start_staff(0); self.craft.spell.first = Verb::Draw; self.craft.spell.then = Some(Verb::Set); self.ether = self.ether.larger(30.); }
            21 => { self.arms.arrows = ARROWS; self.arms.bulbs[0] = 1; self.gear.cracked = true; }
            22 => { self.slots -= 2; self.suit(QUILT); }
            24 => {
                self.craft.store.add(Stuff::Iron, crate::tuning::craft::MEND_TAKES);
                self.arms.device = 1;
                if let Some(place) = self.find(Item::Wardstone) { self.take_from(place); }
                if self.find(Item::Snare).is_none() { self.put_in(Item::Snare); }
            }
            27 => self.craft.store.add(Stuff::Iron, crate::tuning::limbs::TAKES),
            25 => self.suit(WATCH),
            26 => { self.ether = self.ether.larger(crate::tuning::runes::STOKE); self.craft.bring_fork(); self.craft.spell.first = Verb::Stoke; self.craft.spell.then = None; }
            29 => { self.charges = 2; self.arms.conserve = true; }
            30 => { self.put_in(Item::Rattle); self.arms.loaded = 1; self.charges = 1; }
            _ => {}
        }
        if matches!(n, 20 | 25 | 28) { self.slots -= 4; }
        if matches!(n, 23 | 24) { self.max_lives = (self.max_lives - 1).max(1); self.lives = self.lives.smaller(self.max_lives); }
        if matches!(n, 25 | 30) { self.gear.shield = Some(Body::of(Figure::Shield, true, 0)); }
        if matches!(n, 26 | 27 | 29) { self.oil *= 0.5; }
    }
    fn suit(&mut self, n: u8) {
        self.arms.lining = n;
        self.gear.plates = crate::gear::Gear::from_text(None, Some("Ironhand:4294967295"), None).plates;
        self.clothe();
    }
    pub(crate) fn clothe(&mut self) {
        if self.arms.lining == QUIET_WATCH {
            if let Some((f, body)) = &mut self.gear.plates { crate::gear::quiet_cut(*f, body); }
            return;
        }
        let Some((_, s)) = uniform(self.arms.lining) else { return };
        if let Some((_, b)) = &mut self.gear.plates {
            crate::gear::clothe(b, s);
        }
    }
}
impl World {
    pub(crate) fn receive_arm(&mut self, weapon: Weapon, made: Make) -> Result<(), String> {
        let wear = crate::takes::Wear { made: Some(made), ..Default::default() };
        self.claim_arm(weapon, wear, Default::default(), crate::wield::DrawFrom::Carried)?;
        self.player.supplies_for(weapon);
        Ok(())
    }

    pub fn outfitter(&self) -> bool {
        self.depth <= 1 && self.cycle == 0 && self.player.arms.kit == 0 && self.stats.taken == 0 && self.player.weapons == [Sword, Pistol] && self.player.loot.get(Pistol).is_none() && self.player.loot.get(Sword).is_none() && self.player.items.len() <= self.player.slots.saturating_sub(4) && self.player.gear.shield.is_none() && self.player.gear.plates.is_none() && if self.depth == 0 { self.fitting_near() } else { (self.player.x - self.floor.start.0).hypotenuse(self.player.y - self.floor.start.1) <= 3. }
    }
    /// The outfitter must be there, within reach, with neither a wall nor a height between you.
    pub fn fitting_near(&self) -> bool {
        self.depth == 0 && self.phase == Phase::Play && self.mobs.iter().any(|m| m.kind == crate::map::MobKind::Outfitter && !m.gone && m.mode == crate::Mode::Idle
            && (m.x - self.player.x).hypotenuse(m.y - self.player.y) < crate::tuning::folk::TALKS
            && self.level_with(m.x, m.y) && crate::nav::clear(&self.floor, self.player.x, self.player.y, m.x, m.y, false))
    }

    pub fn looking_at_outfitter(&self) -> bool {
        self.fitting_near() && matches!(self.target(), Some((crate::sim::Target::Folk(id), p)) if p.ok && self.mobs.iter().any(|m| m.id == id && m.kind == crate::map::MobKind::Outfitter))
    }

    pub(crate) fn trades_arms(&self) -> bool {
        self.at_bench().is_some() || self.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Shopkeeper && (t.x - self.player.x).hypotenuse(t.y - self.player.y) < crate::tuning::USE_REACH && crate::nav::clear(&self.floor, self.player.x, self.player.y, t.x, t.y, false))
    }
    pub fn outfit_arm(&self, n: u8) -> Option<Weapon> { KITS.get(n.checked_sub(20)? as usize).map(|k| k.1) }

    pub fn outfit_weapons(&self, n: u8) -> impl Iterator<Item = Weapon> {
        [self.outfit_arm(n), extra_arm(n)].into_iter().flatten()
    }

    pub fn bench_choices(&self) -> Vec<(u8, &'static str, String, String, bool)> {
        let (p, a) = (&self.player, &self.player.arms);
        let mut rows = vec![];
        let (spell, bite) = (self.spell_line(), self.bite_line());
        for n in 1..=11 { rows.push((n, if (6..=8).contains(&n) { "Gems" } else { "Runes" }, self.rune_label(n), if (6..=8).contains(&n) { bite.clone() } else { spell.clone() }, n != 7 || self.bite_pending())); }
        let device = DEVICES[a.device as usize];
        for (n, name, how) in [
            (12, format!("Head  {}", HEADS[a.head as usize]), format!("{} shafts. Water {}, bile {}, balm {}.", a.arrows, a.bulbs[0], a.bulbs[1], a.bulbs[2])),
            (13, if a.conserve { "Keep ether" } else { "Use ether" }.into(), "After the last charge a flintlock or blunderbuss can take 8 ether.".into()),
            (14, format!("Tool  {device}"), "Choose the next device.".into()),
            (15, format!("Use {device}"), ["Bar a door with a plank.", "Hold or free the nearest chain.", "Haul loose matter or pull a chain.", "Lay a stone or a found weapon.", "Raise or lower the shutter.", "Aim at a pool to fill. Select a filled head and aim at dry ground to pour.", "Listen to the direction of a sound.", "Steady a failing load with a plank."][a.device as usize].into()),
            (16, format!("Load Bailiff  {}/2", a.loaded), "One powder. Kick to stop loading.".into()),
            (17, "Cut shafts".into(), format!("{} wood for three shafts.", SHAFT_COST)),
            (18, "Recover".into(), "Take up a loose shaft or a stone for the Ram.".into()),
            (19, "Make a stone".into(), format!("{} stone for one load.", WEIGHT_COST)),
            (31, "Stand or take a shield".into(), "One plank to stand it in a dart lane. Anyone can take it.".into()),
        ] { rows.push((n, "Gear", name, how, true)); }
        if self.outfitter() { for (k, (name, _, desc)) in KITS.iter().enumerate() { rows.push((20 + k as u8, "Outfits", name.to_string(), format!("{desc} Replaces the pistol. Choose once."), true)); } }
        let shop = self.trades_arms();
        for &w in Weapon::ALL.iter().filter(|w| **w != Found) {
            let (own, t) = (p.weapons.contains(&w), w.info());
            let made = if own { p.loot.get(w) } else { Some(self.stock_make(w)) };
            let title = made.map_or_else(|| t.name.to_string(), |m| m.name(w));
            let name = if own { title } else { format!("{title}  {}g", t.price) };
            rows.push((40 + w as u8, "Arms", name, made.map_or_else(|| t.blurb.into(), |m| format!("{} · {} Q{}\n{}", t.name, m.grade().short(), m.quality(), m.details(w))), own || shop && p.gems >= t.price));
        }
        for (k, (name, _)) in SUITS.iter().enumerate() { rows.push((60 + k as u8, "Armour", name.to_string(), "Two gems at the counter. Lay down any plates first.".into(), shop && p.gems >= 2 && p.gear.plates.is_none())); }
        self.fitting_choices(&mut rows, shop);
        self.village_job_choices(&mut rows);
        rows.extend(self.rune_choices());
        rows.extend(self.loot_choices());
        rows.extend(self.enchant_choices());
        rows
    }
    pub fn arms_hint(&self) -> String {
        let (p, a) = (&self.player, &self.player.arms);
        if p.unarmed() {
            return match p.fist_charge() {
                Some(1.) => "Release for a power punch",
                Some(_) => "Drawing back",
                None if crate::wield::Hand::ALL.into_iter().all(|hand| p.free_fist(hand)) => "Either hand punches · Hold for power · Guard shoves",
                None if p.fist_hand().is_some() && p.can_guard_with_shield() => "Free hand punches · Hold for power · Guard raises shield",
                None if p.fist_hand().is_some() => "Free hand punches · Hold for power · Guard shoves",
                None => "Free a hand to punch",
            }.into();
        }
        if a.wedged { return "Attack lifts. Kick drives.".into(); }
        if a.beat > 0 && !a.rang && self.time <= p.ready_at + LINK {
            if let Some((name, ..)) = follow(p.weapon, a.beat + 1) {
                return if a.taps > 0 { format!("{name} queued") } else { format!("Attack again for {name}") };
            }
            if let Some((name, ..)) = follow(p.weapon, a.beat) { return format!("3 / 3  {name}"); }
        }
        if a.counter > self.time { return "Attack to follow through".into(); }
        match p.weapon {
            Bailiff => format!("{} / 2   {} powder", a.loaded, p.charges),
            Surveyor => if self.surveyor_rest() { "Steady on the rest" } else { "Wide shot. Stand by a rest." }.into(),
            Caster => format!("{}  {} filled", HEADS[a.head as usize], a.bulb().map_or(0, |i| a.bulbs[i])),
            Crossbow if p.crossbow_loaded() => format!("Bolt seated. {} shafts.", a.arrows),
            Crossbow if a.load > 0. => "Loading. Kick to cancel.".into(),
            Crossbow => format!("Press attack to load. {} shafts.", a.arrows),
            Bow => format!("{}  {} shafts", HEADS[a.head as usize], a.arrows),
            Ram => if a.stone { "Stone seated" } else { "Needs a stone" }.into(),
            Staff => format!("{} ETH  Heavy to jab", p.craft.spell.cost()),
            Maul => "3 taps to spin. Heavy to wedge.".into(),
            Greatsword => "3 taps to spin. Heavy to cut.".into(),
            _ if p.ether_round() => "Next shot takes 8 ETH".into(),
            _ => String::new(),
        }
    }
    pub(super) fn work_arms(&mut self, n: u8) {
        if matches!(self.player.act, Act::Attack | Act::Kick) { return; }
        match n {
            100..=107 => self.enchant_work(n),
            108..=115 => self.work_loot(n),
            crate::village_jobs::RESERVE..=crate::village_jobs::FIT_MIRROR => self.work_village_job(n),
            31 => self.stand_guard(),
            65..=71 => self.work_fitting(n, self.trades_arms()),
            1..=11 | 72..=78 | 80..=95 => self.spell_command(n),
            12 => { let a = &mut self.player.arms; a.head = (a.head + 1) % HEADS.len() as u8; }
            13 => self.player.arms.conserve ^= true,
            14 => { let a = &mut self.player.arms; a.device = (a.device + 1) % DEVICES.len() as u8; }
            15 => self.device_use(),
            16 => self.reload_pair(),
            17 if self.player.arms.arrows <= u8::MAX - 3 && self.stock_used(Stuff::Wood, SHAFT_COST) => self.player.arms.arrows += 3,
            18 => self.gather_load(),
            19 if !self.player.arms.stone && self.stock_used(Stuff::Stone, WEIGHT_COST) => self.player.arms.stone = true,
            20..=30 if self.outfitter() => {
                let first = !self.anybody(|p| p.arms.kit != 0);
                self.player.wield = Default::default();
                self.player.outfit(n);
                self.kit_make();
                if first { self.furnish_works(); }
                self.write_checkpoint();
                let name = KITS[(n - 20) as usize].0;
                if self.depth == 0 {
                    let (x, y) = self.floor.fitting_counter();
                    if let Some(m) = self.mobs.iter_mut().find(|m| m.kind == crate::map::MobKind::Outfitter) {
                        m.set(crate::Mode::Kneel);
                        m.timer = crate::tuning::folk::FITS_FOR;
                        m.face = (y - m.y).arctangent2(x - m.x);
                    }
                    let cells = self.seated() as u64;
                    self.events.push(crate::Event { kind: crate::Ev::Outfit, x, y, h: 0.85, n: n as f32, cells, mob: None });
                    self.say(format!("Marek: The {name} is yours. May it see you home."));
                } else { self.say(name); }
            }
            40..=58 => {
                let Some(w) = Weapon::from_index((n - 40) as usize).filter(|w| *w != Found) else { return };
                if !self.player.weapons.contains(&w) {
                    if !self.trades_arms() || self.player.gems < w.info().price { return self.say("Take the price to the counter."); }
                    if let Err(why) = self.receive_arm(w, self.stock_make(w)) { return self.say(why); }
                    self.spend(w.info().price);
                } else {
                    let why = self.equip(w);
                    if !why.is_empty() { self.say(why); }
                }
            }
            60..=64 if self.trades_arms() && self.player.gems >= 2 && self.player.gear.plates.is_none() => {
                self.spend(2);
                self.player.suit(n - 59);
            }
            _ => self.say("There is not enough here for that."),
        }
    }
    pub(crate) fn stock_used(&mut self, s: Stuff, n: u16) -> bool {
        if !self.player.craft.store.spend(s, n) { return false; }
        self.sim.owing[s as usize] = self.sim.owing[s as usize].saturating_sub(n as u32);
        true
    }
}
