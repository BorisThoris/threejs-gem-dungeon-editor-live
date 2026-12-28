//! An inscription lives on the weapon. It offers one ordinary impact working, after any rune the player armed by hand.
//! A cut pays only when the matter yields. Shots take the price and the spark away with them.
use super::*;

impl Verb {
    fn impact(self) -> Spell { Spell { carrier: Carrier::Impact, first: self, then: None, facet: Facet::Narrow } }
    fn use_of(self) -> &'static str {
        match self {
            Self::Set => "Chill iron, quench fire or freeze a spill.",
            Self::Draw => "Gather spills and pull loose matter.",
            Self::Mend => "Repair damage. Takes stock and can mend a foe.",
            Self::Stoke => "Needs fuel to burn and a flame to draw from.",
            Self::Thrust => "Shove loose weight in the direction of the blow.",
            Self::Loose => "Strain a fastening or a weak joint.",
        }
    }
}

impl World {
    fn inscription(&self) -> Option<Verb> {
        let p = &self.player;
        let n = p.loot.get(p.weapon)?.enchant();
        Verb::ALL.get(n.checked_sub(1)? as usize).copied()
    }
    fn holds_whole(&self) -> bool {
        let p = &self.player;
        p.weapon != Weapon::Found && p.weapons.contains(&p.weapon) && p.gear.blades[p.weapon as usize].broke == crate::snaps::Broke::No
            && (p.weapon != Weapon::Staff || self.planted_staff().is_none())
    }
    /// The weapon with the mark is in hand, whole or not.
    fn holds_marked(&self) -> bool {
        let p = &self.player;
        p.weapon != Weapon::Found && p.weapons.contains(&p.weapon) && (p.weapon != Weapon::Staff || self.planted_staff().is_none())
    }
    /// What a working out of the mark costs beyond its price, where part of the way to the edge does not lead, in whole ether.
    pub(super) fn rune_strain(&self, s: Spell) -> f32 { (s.cost() * STRAINS * (1. - self.rune_way())).round() }
    /// Why the mark is dead, or what it costs more, for whoever holds it.
    fn way_line(&self, s: Spell) -> Option<String> {
        let (way, more) = (self.rune_way(), self.rune_strain(s));
        let of = self.rune_stops().map_or("break", |s| s.row().name);
        if way <= 0. { Some(format!("The {of} does not carry it")) } else { (more > 0.).then(|| format!("The {of} in it takes {more} more")) }
    }
    /// A dormant enchantment cannot turn an ordinary sword swing into a special action.
    pub fn enchant_ready(&self) -> bool { self.auto_impact().is_some() }
    fn auto_impact(&self) -> Option<Spell> {
        let p = &self.player;
        if !p.loot.auto || p.arms.conserve || self.rune_armed() { return None; }
        let s = self.inscription()?.impact();
        (self.holds_marked() && self.rune_way() > 0. && p.ether >= s.cost() + self.rune_strain(s)).then_some(s)
    }
    pub(super) fn impact_spell(&self, shot: bool) -> Option<Spell> {
        if self.rune_armed() { return Some(self.player.craft.spell); }
        if shot && (self.player.ether_round() || self.player.weapon == Weapon::Ram) { return None; }
        self.auto_impact()
    }
    fn when_paid(&self) -> &'static str {
        match self.player.weapon {
            Weapon::Ram | Weapon::Staff => "Heavy hit only",
            Weapon::Bow | Weapon::Crossbow => "On release, even on a miss",
            Weapon::Blunderbuss => "Once per powder blast, even on a miss",
            w if w.info().balls > 0 => "On a powder shot, even on a miss",
            _ => "On a hit that takes effect",
        }
    }
    pub fn enchant_line(&self) -> String {
        let Some(v) = self.inscription() else { return String::new() };
        let p = &self.player;
        let price = v.impact().cost() + self.rune_strain(v.impact());
        let status = if self.rune_armed() { "Armed rune first" }
            else if !p.loot.auto { "Off" } else if p.arms.conserve { "Saving ether" }
            else if !self.holds_marked() { "Needs the weapon in hand" }
            else if self.rune_way() <= 0. { return format!("{v:?} · {}", self.way_line(v.impact()).unwrap_or_default()); }
            else if p.ether < price { "Short of ether" }
            else if p.ether_round() { "Needs powder to carry it" } else { self.when_paid() };
        format!("{v:?} · {price} ether · {status}")
    }
    /// Availability and settlement use the same test. No loose stock changes hands until every term is met.
    fn may_inscribe(&self, next: Option<Verb>, shop: bool) -> Result<(), &'static str> {
        let p = &self.player;
        if self.phase != Phase::Play || p.lives <= 0 { return Err("Stand up to have a weapon engraved."); }
        if p.arms.load > 0. || p.arms.draw > 0. || p.arms.wedged || matches!(p.act, Act::Attack | Act::Kick | Act::Hurt | Act::Dead) { return Err("Free your hands before engraving."); }
        if p.loot.get(p.weapon).is_none() { return Err("Take a crafted weapon in hand."); }
        if !self.holds_whole() { return Err("Take a whole weapon in hand."); }
        if !shop { return Err("Take it to a smith or a shop."); }
        if self.inscription() == next { return Err("The mark would be the same."); }
        if next.is_some() && (p.ether < INLAY_ETHER || p.craft.store.of(Stuff::Gem) < INLAY_GRAINS) { return Err("Bring enough gem grains and ether."); }
        Ok(())
    }
    pub fn enchant_choices(&self) -> Vec<(u8, &'static str, String, String, bool)> {
        let p = &self.player;
        let mut rows = vec![];
        let shop = self.trades_arms();
        if p.loot.get(p.weapon).is_some() {
            for (i, v) in Verb::ALL.into_iter().enumerate() {
                let can = self.may_inscribe(Some(v), shop);
                let label = if self.inscription() == Some(v) { format!("{v:?} · inscribed") } else { format!("Inscribe {v:?}") };
                let way = self.way_line(v.impact()).map_or(String::new(), |l| format!(" {l}."));
                let how = format!("{INLAY_GRAINS} gem grains + {INLAY_ETHER} ether. {} · {} ether.{way} {} {}", self.when_paid(), v.impact().cost(), v.use_of(), can.err().unwrap_or("Replaces the old mark."));
                rows.push((100 + i as u8, "Enchantments", label, how, can.is_ok()));
            }
            if self.inscription().is_some() {
                rows.push((106, "Enchantments", "Erase the mark".into(), "Free at a smith or shop. The grains and ether are spent.".into(), self.may_inscribe(None, shop).is_ok()));
            }
        }
        let status = if p.loot.auto { "On" } else { "Off" };
        let mut line = self.enchant_line();
        if line.is_empty() { line = "Choose a marked weapon or have one engraved.".into(); } else { line.push('.'); }
        rows.push((107, "Enchantments", format!("Auto enchant · {status}"), format!("{line} Manual runes go first. Keep ether pauses automatic use on every weapon."), true));
        rows
    }
    pub fn enchant_work(&mut self, n: u8) {
        let next = match n {
            100..=105 => Some(Verb::ALL[(n - 100) as usize]),
            106 => None,
            107 => {
                self.player.loot.auto ^= true;
                return self.say(if self.player.loot.auto { "Automatic enchantments on. Keep ether still takes priority." } else { "Automatic enchantments off." });
            }
            _ => return,
        };
        if let Err(why) = self.may_inscribe(next, self.trades_arms()) { return self.say(why); }
        if next.is_some() {
            if !self.stock_used(Stuff::Gem, INLAY_GRAINS) { return; }
            self.player.ether -= INLAY_ETHER;
        }
        let p = &mut self.player;
        p.loot.get_mut(p.weapon).expect("held throughout the engraving").set_enchant(next.map_or(0, |v| v as u8 + 1));
        if next.is_some() { self.say(format!("{}.", self.enchant_line())); } else { self.say("The mark is gone."); }
    }
}
