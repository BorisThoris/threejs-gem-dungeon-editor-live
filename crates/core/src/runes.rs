//! A staff carries at most two strokes. The second asks the place again, after the first has done its work.
//! A foot waits where it was set. What it hears, and what a shot hits, need not still be in sight of the caster.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
#[path = "enchant.rs"]
mod enchant;
#[path = "staff_heads.rs"]
mod fittings;
use crate::data::Weapon;
use crate::passage::{Powder, Terms};
use crate::tuning::{ether::ETHER_MAX, runes::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verb { Set, Draw, Mend, Stoke, Thrust, Loose }
impl Verb {
    pub const ALL: [Self; 6] = [Self::Set, Self::Draw, Self::Mend, Self::Stoke, Self::Thrust, Self::Loose];
    fn cost(self) -> f32 { match self { Self::Set => SET_COSTS, Self::Draw => DRAW_COSTS, Self::Mend => MEND_COSTS, Self::Stoke => STOKE, Self::Thrust => THRUST, Self::Loose => LOOSE } }
    fn next(self) -> Self { Self::ALL[(self as usize + 1) % Self::ALL.len()] }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Carrier { Point, Line, Foot, Impact }
impl Carrier { pub const ALL: [Self; 4] = [Self::Point, Self::Line, Self::Foot, Self::Impact]; }
crate::pack::pack_all!(Verb Carrier);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Facet { Narrow, Broad, Sieve(Stuff) }
crate::pack::pack_enum!(Facet { Narrow, Broad, Sieve(s) });
impl Facet {
    fn cost(self) -> f32 { match self { Self::Narrow => 0., Self::Broad => WIDE, Self::Sieve(_) => FIT } }
    fn width(self) -> f32 { if self == Self::Broad { WIDENS } else { 1. } }
    fn name(self) -> String { match self { Self::Sieve(s) => format!("{} only", s.row().name), _ => format!("{self:?}") } }
}
/// What a projectile takes with it when it leaves the hand. Paid once, even on a miss.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rune { pub verb: Verb, pub facet: Facet, pub face: f32 }
crate::pack::pack!(Rune { verb, facet, face });
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spell { pub carrier: Carrier, pub first: Verb, pub then: Option<Verb>, pub facet: Facet }
crate::pack::pack!(Spell { carrier, first, then, facet });
impl Default for Spell { fn default() -> Self { Spell { carrier: Carrier::Point, first: Verb::Set, then: Some(Verb::Draw), facet: Facet::Narrow } } }
impl Spell {
    pub fn cost(self) -> f32 {
        self.first.cost() + self.facet.cost() + if self.carrier == Carrier::Point { 0. } else { FIT } + self.then.map_or(0., |v| FIT + v.cost())
    }
    pub(crate) fn check(self) -> Result<(), String> {
        if self.carrier == Carrier::Impact && self.then.is_some() { return Err("One stroke fits a weapon.".into()); }
        if let Facet::Sieve(s) = self.facet && (s.row().flow.is_none() || s.row().warmth.melts.is_some()) { return Err("Choose a loose substance.".into()); }
        if matches!(self.facet, Facet::Sieve(_)) && self.first != Verb::Draw { return Err("A sieve goes on Draw.".into()); }
        Ok(())
    }
    fn fit(&mut self) {
        if self.carrier == Carrier::Impact { self.then = None; }
        if matches!(self.facet, Facet::Sieve(_)) && self.first != Verb::Draw { self.facet = Facet::Narrow; }
    }
    pub(crate) fn suffix(self) -> String {
        if self == Self::default() { return String::new(); }
        let cut = match self.facet { Facet::Narrow => 0, Facet::Broad => 1, Facet::Sieve(s) => 2 + s as usize };
        format!(":{}:{}:{}:{cut}", self.carrier as usize, self.first as usize, self.then.map_or(0, |v| v as usize + 1))
    }
    pub(crate) fn read(s: &str) -> Option<Spell> {
        let mut fields = s.split(':');
        let mut next = || fields.next()?.parse::<usize>().ok();
        let carrier = *Carrier::ALL.get(next()?)?;
        let first = *Verb::ALL.get(next()?)?;
        let then = match next()? { 0 => None, n => Some(*Verb::ALL.get(n - 1)?) };
        let facet = match next()? { 0 => Facet::Narrow, 1 => Facet::Broad, n => Facet::Sieve(*Stuff::ALL.get(n - 2)?) };
        let spell = Spell { carrier, first, then, facet };
        spell.check().ok()?;
        fields.next().is_none().then_some(spell)
    }
}

/// A change of terms during the bite means a fresh choice, even for one already agreed to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bite { depth: u32, gems: i32, ether: f32, toll: i32, lives: i32, full: i32, lost: i32, gain: bool, waste: i32, short: i32, bomb: Option<Powder>, held: bool }
crate::pack::pack!(Bite { depth, gems, ether, toll, lives, full, lost, gain, waste, short, bomb, held });
#[derive(Clone, Copy, Debug)]
struct Foot { spell: Spell, depth: u32, x: f32, y: f32, face: f32, clear: bool, fired: bool }
crate::pack::pack!(Foot { spell, depth, x, y, face, clear, fired });
/// What a staff gathers for: the words and the mark as they were at the press, the floor under the feet then, how many steps it has
/// gathered, and whether the first stroke has let go.
#[derive(Clone, Copy, Debug)]
struct Gather { spell: Spell, depth: u32, x: f32, y: f32, face: f32, from: (f32, f32), low: f32, steps: u8, done: bool, pattern: Option<u8> }
crate::pack::pack!(Gather { spell, depth, x, y, face, from, low, steps, done, pattern });
#[derive(Clone, Debug, Default)]
pub(crate) struct Working {
    pub(crate) learnt: u16, rig: fittings::Rig, armed: bool, undo: Option<Spell>, foot: Option<Foot>, offer: Option<Bite>, chewing: u8, gather: Option<Gather>,
}
crate::pack::pack!(Working { learnt, rig, armed, undo, foot, offer, chewing } gathers { gather });

impl Working {
    pub(crate) fn active(&self) -> bool {
        self.learnt != 0 || self.rig != fittings::Rig::default() || self.armed || self.undo.is_some() || self.foot.is_some() || self.offer.is_some() || self.chewing > 0 || self.gathers()
    }
    pub(crate) fn gathers(&self) -> bool { self.gather.is_some() }
    pub(crate) fn sane(&self, spell: Spell) -> bool {
        self.rig.sane() && (!self.armed || spell.carrier == Carrier::Impact)
            && self.undo.is_none_or(|s| s.check().is_ok())
            && self.chewing <= CHEW && (self.chewing == 0 || self.offer.is_some())
            && self.offer.is_none_or(|b| b.gems > 0 && (0. ..=ETHER_MAX).contains(&b.ether) && b.toll >= 0
                && b.lives > 0 && b.lives <= b.full && b.lost >= 0 && b.waste >= 0 && b.waste <= BITE as i32
                && b.short.unsigned_abs() <= b.toll as u32 && (!b.gain || b.waste == 0)
                && match b.bomb { Some(Powder::Trusts(n) | Powder::Waits(n)) => n > 0 && n <= crate::tuning::BOMB_PRICE, _ => true })
            && self.foot.is_none_or(|f| f.spell.carrier == Carrier::Foot && f.spell.check().is_ok()
                && (0. ..512.).contains(&f.x) && (0. ..512.).contains(&f.y) && f.face.is_finite() && (!f.fired || f.clear))
            && self.gather.is_none_or(|g| matches!(g.spell.carrier, Carrier::Point | Carrier::Line) && g.spell.check().is_ok()
                && g.steps < if g.done { FOLLOWS } else { GATHERS } && g.pattern.is_none_or(|i| (i as usize) < PATTERNS.len())
                && [g.x, g.y, g.from.0, g.from.1].iter().all(|v| (0. ..512.).contains(v)) && g.face.is_finite())
    }
}

impl World {
    fn bite_terms(&self) -> Result<(Bite, f32), &'static str> {
        let p = &self.player;
        if self.phase != Phase::Play || p.lives <= 0 { return Err("You must be on your feet."); }
        if p.gems <= 0 { return Err("You have no whole gem."); }
        if p.ether >= ETHER_MAX && p.lives >= p.max_lives { return Err("Your purse is full."); }
        if self.sim.coming > 0. { return Err("Wait for the loose ether to come in."); }
        let sum = p.ether + BITE;
        let gain = p.lives < p.max_lives && sum >= ETHER_MAX - BITE_EPS;
        let after = if gain { (sum - ETHER_MAX).larger(0.) } else { sum.smaller(ETHER_MAX) };
        let waste = if gain { 0 } else { (sum - ETHER_MAX).larger(0.).ceil() as i32 };
        let short = match self.door_after(p.gems - 1) { Terms::Pays => 0, Terms::Short { by, .. } => by, Terms::Owes(by) => -by };
        let bomb = self.powder_after(p.gems - 1);
        let held = self.stair_kept() && self.bomb_held();
        Ok((Bite { depth: self.depth, gems: p.gems, ether: p.ether, toll: self.toll, lives: p.lives, full: p.max_lives, lost: self.stats.lives_lost, gain, waste, short, bomb, held }, after))
    }
    /// For a decision in the bag. The search for loose gems need never run on an ordinary frame.
    pub fn bite_line(&self) -> String {
        let (b, after) = match self.bite_terms() { Ok(v) => v, Err(why) => return why.into() };
        let mut line = format!("{} to {} gems, {:.1} ether left", b.gems, b.gems - 1, after);
        if b.gain { line.push_str(", one life back"); }
        if b.waste > 0 { line.push_str(&format!(", up to {} wasted", b.waste)); }
        if b.short != 0 { line.push_str(&format!(". Stair wants {}, {} {}", b.toll, if b.short > 0 { "find" } else { "owe" }, b.short.abs())); }
        match b.bomb {
            Some(Powder::Trusts(n)) => line.push_str(&format!(". Bomb, owe {n}")),
            Some(Powder::Waits(n)) => line.push_str(&format!(". Bomb, find {n}")),
            Some(Powder::Lies) => line.push_str(". Bomb on floor"),
            Some(Powder::Sells) => line.push_str(". Bomb for sale"),
            None if b.held => line.push_str(". Bomb ready"),
            None if self.stair_kept() => line.push_str(". Bomb at counter"),
            None => (),
        }
        line
    }
    pub fn bite_pending(&self) -> bool { let w = &self.player.craft.working; w.offer.is_some() && w.chewing == 0 }
    pub fn biting(&self) -> bool { self.player.craft.working.chewing != 0 }
    fn stop_bite(&mut self) { let w = &mut self.player.craft.working; (w.offer, w.chewing) = (None, 0); }
    fn keep_the_gem(&mut self) { self.stop_bite(); self.say("You keep the gem."); }
    fn bite_gem(&mut self, agree: bool) {
        if self.biting() { return self.keep_the_gem(); }
        let Ok((offer, _)) = self.bite_terms() else { self.stop_bite(); return self.say(self.bite_line()); };
        let yes = agree && self.player.craft.working.offer == Some(offer);
        self.player.craft.working.offer = Some(offer);
        if !yes && (offer.waste > 0 || offer.short != 0 || matches!(offer.bomb, Some(Powder::Trusts(_) | Powder::Waits(_))) || agree) { return self.say(format!("{}. Confirm to eat.", self.bite_line())); }
        self.player.craft.working.chewing = CHEW;
        self.say(format!("{}. Press again to stop.", self.bite_line()));
    }
    fn chew(&mut self) {
        let Some(b) = self.player.craft.working.offer else { return };
        if b.depth != self.depth || b.gems != self.player.gems || b.lost != self.stats.lives_lost || self.phase != Phase::Play || matches!(self.player.act, Act::Kick | Act::Hurt | Act::Dead) {
            self.stop_bite();
            return;
        }
        let left = &mut self.player.craft.working.chewing;
        if *left == 0 { return; }
        *left -= 1;
        if *left != 0 { return; }
        self.stop_bite();
        if !self.bite_terms().is_ok_and(|(offer, _)| offer == b) { return self.say("Things have changed. The gem is still yours."); }
        self.player.gems -= 1;
        self.stats.spent += 1;
        self.noise(self.player.x, self.player.y, CRUNCH, true);
        self.emit(Ev::Clang, self.player.x, self.player.y, 1.);
        self.add_ether(BITE);
        if !b.gain { self.say(format!("One gem eaten. {:.1} ether.", self.player.ether)); }
    }
}

impl Spell {
    fn only_first(self, why: &str) -> String { format!("{:?} worked. {}.", self.first, why.trim_end_matches('.')) }
    fn title(self) -> String {
        let then = self.then.map_or(String::new(), |v| format!(" then {v:?}"));
        format!("{:?} {:?}{then}, {}. {} ether", self.carrier, self.first, self.facet.name(), self.cost())
    }
    fn preset(self) -> Self {
        let start = PATTERNS.iter().position(|v| v.1 == self).map_or(0, |i| i + 1);
        PATTERNS[start..].iter().chain(&PATTERNS).find(|v| v.1 != self && !matches!(v.0, "Orchard" | "White Kettle")).unwrap().1
    }
    const fn laid(carrier: Carrier, first: Verb, then: Option<Verb>, facet: Facet) -> Spell { Spell { carrier, first, then, facet } }
}

/// The order belongs to the records. The same fitting does three jobs wherever there is water to draw.
const PATTERNS: [(&str, Spell, &str); 16] = {
    use Carrier::*;
    use Facet::*;
    use Verb::*;
    let water = Spell::laid(Point, Draw, None, Sieve(Stuff::Water));
    [
        ("Unbutton", Spell::laid(Point, Set, Some(Draw), Narrow), "Chill worn iron and pull it free."),
        ("Millpond", Spell::laid(Point, Draw, Some(Set), Narrow), "Gather a spill before it freezes."),
        ("Shut the House", Spell::laid(Point, Mend, Some(Set), Narrow), "Mend a damaged door and ice it shut."),
        ("The Red Carpet", Spell::laid(Line, Draw, Some(Stoke), Narrow), "Gather fuel and light it from a flame."),
        ("Rain on the Crown", water, "Draw water onto slag to set a crossing."),
        ("The Hanging Stair", Spell::laid(Impact, Loose, None, Narrow), "Strain a remote support at the first hit."),
        ("Bellows", Spell::laid(Point, Loose, Some(Thrust), Narrow), "Free a piece and send it away."),
        ("Last Watch", Spell::laid(Foot, Thrust, None, Narrow), "Leave the staff facing a drop. Clear the plate."),
        ("Orchard", water, "Bring water to a living creeper."),
        ("Wake Supper", Spell::laid(Point, Draw, None, Sieve(Stuff::Blood)), "Gather blood to feed a fungus."),
        ("White Kettle", water, "Water slakes hot lime. Stand well back."),
        ("Undertaker", Spell::laid(Line, Set, None, Narrow), "Send cold along a burning passage."),
        ("False Dawn", Spell::laid(Impact, Stoke, None, Narrow), "Carry a spark to distant fuel."),
        ("The Wrong Mercy", Spell::laid(Point, Mend, None, Narrow), "Mend the nearest break, even in a foe."),
        ("Breakwater", Spell::laid(Point, Loose, None, Broad), "Strain several nearby fastenings."),
        ("Ash Wednesday", Spell::laid(Line, Thrust, None, Broad), "Sweep dry heaps over a fire."),
    ]
};
impl Records {
    pub fn patterns(&self) -> Vec<(&'static str, String)> {
        PATTERNS.iter().enumerate().filter(|(i, _)| self.learnt.patterns & (1 << i) != 0)
            .map(|(_, (name, spell, use_))| (*name, format!("{}. {use_}", spell.title()))).collect()
    }
}
impl World {
    /// For water, look at the place before the pour. After it there may be neither lime nor slag.
    fn known_pattern(&self, s: Spell, a: Aim) -> Option<usize> {
        let i = PATTERNS.iter().position(|v| v.1 == s)?;
        if i == 2 && !matches!(self.broken_here(a), Some(Broken::Door(_))) { return None; }
        if i == 9 && self.growth.on(a.at.x.floor() as i32, a.at.y.floor() as i32, |s| s == Stuff::Fungus) == 0. { return None; }
        if s.facet != Facet::Sieve(Stuff::Water) { return Some(i); }
        let (x, y) = (a.at.x.floor() as i32, a.at.y.floor() as i32);
        if self.pools.on(x, y, |s| s == Stuff::Slag) > 0. { Some(i) }
        else if self.growth.on(x, y, |s| s == Stuff::Creeper) > 0. { Some(8) }
        else if self.pools.on(x, y, |s| s == Stuff::Quicklime) > 0. { Some(10) }
        else { None }
    }
}

impl World {
    /// A bench line says what will be paid before any work is done.
    pub fn spell_line(&self) -> String {
        let spell = self.player.craft.spell;
        let mut line = spell.title();
        if let Some((name, _, _)) = PATTERNS.iter().find(|p| p.1 == spell) {
            let name = if spell.facet == Facet::Sieve(Stuff::Water) { "Rain on the Crown / Orchard / White Kettle" } else { name };
            line = format!("{name} · {line}");
        }
        if spell.carrier == Carrier::Impact {
            line.push_str(if self.rune_armed() { ". Shot pays on release" } else { ". Arm before use" });
        } else if self.planted_staff().is_some() { line.push_str(". Staff planted"); }
        else if spell.carrier == Carrier::Foot { line.push_str(". Paid when planted"); }
        else if spell.first == Verb::Mend || spell.then == Some(Verb::Mend) {
            let from = (spell.carrier == Carrier::Line).then_some((self.player.x, self.player.y));
            let aim = Aim { at: self.staff_spot(spell), from, face: self.player.face, wide: spell.facet.width() };
            if let Some(b) = self.broken_here(aim) {
                if let Some((s, n)) = self.mend_takes(b) { line.push_str(&format!(". Takes {n} {}", s.row().name)); }
                else if matches!(b, Broken::Mob(_)) { line.push_str(". Mends a creature"); }
            }
        }
        line
    }
    /// One throwaway copy, only on request. Test the actual floor without touching its dice, stock or occupants.
    fn rehearse(&self) -> String {
        let s = self.player.craft.spell;
        let p = &self.player;
        let (x, y) = if s.carrier == Carrier::Foot { (p.x, p.y) } else { let at = self.staff_spot(s); (at.x, at.y) };
        let mut trial = self.clone();
        trial.events.clear();
        trial.notice.clear();
        let before = p.ether.larger(s.cost());
        trial.player.ether = before;
        let delayed = matches!(s.carrier, Carrier::Foot | Carrier::Impact);
        let price = if delayed { format!("{} ether on launch or planting", s.cost()) } else { "no charge".into() };
        if delayed && let Err(why) = trial.pack_embers(s) { return format!("Trial. {why}"); }
        if let Err(why) = trial.strokes(s, x, y, p.face, delayed) { return format!("Trial here, {price}. {why}"); }
        let cost = if delayed { s.cost() } else { before - trial.player.ether };
        let mut report = vec![];
        for e in &trial.events {
            let change = match e.kind {
                Ev::Freeze => "Freezes", Ev::Pour => "Gathers a spill", Ev::Ignite => "Starts a fire",
                Ev::Chip | Ev::Smash => "Breaks material", Ev::Knit => "Mends a body", Ev::DoorShut => "Shuts the door",
                Ev::Quench => "Makes steam", _ => continue,
            };
            if !report.contains(&change) { report.push(change); }
        }
        let worn = |w: &World| w.mobs.iter().map(|m| m.body.worn as i64).sum::<i64>();
        if worn(&trial) < worn(self) { report.push("Strips armour"); }
        if !trial.notice.is_empty() { report.push(&trial.notice); }
        if report.is_empty() { report.push("Takes effect"); }
        let warning = if p.ether < s.cost() { " Short of ether." } else { "" };
        format!("Trial here, {cost} ether. {}.{warning}", report.join(". ").trim_end_matches('.'))
    }
    pub fn rune_label(&self, n: u8) -> String {
        let s = self.player.craft.spell;
        match n {
            1 => format!("First: {:?}", s.first),
            2 => format!("Then: {}", s.then.map_or("none".into(), |v| format!("{v:?}"))),
            3 => format!("Where: {:?}", s.carrier),
            4 => format!("Cut: {}", s.facet.name()),
            5 if s.carrier == Carrier::Impact => if self.rune_armed() { "Disarm".into() } else { "Arm one hit".into() },
            5 if s.carrier == Carrier::Foot => "Plant staff".into(),
            5 => "Work the staff".into(),
            6 if self.biting() => "Stop eating".into(),
            6 => format!("Eat a gem (+{BITE})"),
            7 => "Eat it anyway".into(),
            8 if self.planted_staff().is_some() && self.player.craft.working.offer.is_none() => "Lift staff".into(),
            8 => "Cancel".into(),
            9 => "Reverse strokes".into(),
            10 => format!("Try {}", PATTERNS.iter().find(|p| p.1 == s.preset()).unwrap().0),
            11 => "Undo fitting".into(),
            _ => String::new(),
        }
    }
    /// One deliberate press. No held input is repeated by the workbench.
    pub fn spell_command(&mut self, n: u8) {
        if self.phase != Phase::Play || self.player.lives <= 0 { return; }
        let mut s = self.player.craft.spell;
        match n {
            1 => s.first = s.first.next(),
            2 if s.carrier == Carrier::Impact => return self.say("One stroke fits a weapon."),
            2 => s.then = match s.then { None => Some(Verb::Set), Some(Verb::Loose) => None, Some(v) => Some(v.next()) },
            3 => s.carrier = Carrier::ALL[(s.carrier as usize + 1) % Carrier::ALL.len()],
            4 => s.facet = match s.facet {
                Facet::Narrow => Facet::Broad,
                f if s.first == Verb::Draw => {
                    let start = if let Facet::Sieve(t) = f { t as usize + 1 } else { 0 };
                    Stuff::ALL.iter().copied().skip(start).find(|t| t.row().flow.is_some() && t.row().warmth.melts.is_none() && (self.pools.cells.iter().any(|c| c.stuff == *t && clear(&self.floor, self.player.x, self.player.y, self.pools.spot(c.at).0, self.pools.spot(c.at).1, false)) || matches!(t, Stuff::Water | Stuff::Blood))).map_or(Facet::Narrow, Facet::Sieve)
                }
                _ => Facet::Narrow,
            },
            5 => { self.cast_spell(); return; }
            6 | 7 => return self.bite_gem(n == 7),
            8 if self.player.craft.working.offer.is_some() => { return self.keep_the_gem(); }
            8 => return self.lift_foot(),
            9 => if let Some(v) = s.then { (s.first, s.then) = (v, Some(s.first)); } else { return self.say("Choose a second stroke first."); },
            10 => s = s.preset(),
            72..=77 => return self.fit_staff(n - 72),
            78 => return self.say(self.rehearse()),
            80..=95 => s = PATTERNS[(n - 80) as usize].1,
            11 => if let Some(was) = self.player.craft.working.undo { s = was; } else { return self.say("The fitting has not changed."); },
            _ => return,
        }
        s.fit();
        let c = &mut self.player.craft;
        c.working.undo = Some(c.spell);
        c.working.armed = false;
        c.spell = s;
        self.say(self.spell_line());
    }

    pub fn rune_armed(&self) -> bool { self.player.craft.spell.carrier == Carrier::Impact && self.player.craft.working.armed }
    fn may_work(&self, s: Spell) -> Result<(), String> {
        s.check()?;
        if self.phase != Phase::Play || self.player.lives <= 0 { return Err("You must be on your feet.".into()); }
        if self.player.ether < s.cost() { return Err(format!("That takes {} ether.", s.cost())); }
        Ok(())
    }
    /// A shot has left the hand. What it carries is decided now and paid out even if it misses.
    pub fn arm_shot(&mut self) -> Result<Option<Rune>, String> {
        let Some(s) = self.impact_spell(true) else { return Ok(None) };
        if let Err(why) = self.may_work(s).and_then(|_| self.pack_embers(s)) {
            // A missing ember never jams an ordinary shot. A hand-armed shot waits for its source.
            return if self.rune_armed() { Err(why) } else { Ok(None) };
        }
        self.player.craft.working.armed = false;
        self.player.ether -= s.cost();
        Ok(Some(Rune { verb: s.first, facet: s.facet, face: self.player.face }))
    }
    pub fn shot_rune(&mut self, r: Rune, x: f32, y: f32) {
        let s = Spell { carrier: Carrier::Impact, first: r.verb, then: None, facet: r.facet };
        if let Err(why) = self.strokes(s, x, y, r.face, true) { self.say(why); }
    }
    /// The weapon has to meet something the stroke can work on.
    pub fn rune_hit(&mut self, x: f32, y: f32) -> bool {
        let Some(s) = self.impact_spell(false) else { return false };
        let strain = if self.rune_armed() { 0. } else { self.rune_strain(s) };
        if let Err(why) = self.may_work(s).and_then(|_| self.strokes(s, x, y, self.player.face, false)) {
            if self.rune_armed() { self.say(why); }
            return false;
        }
        self.player.ether = (self.player.ether - strain).larger(0.);
        self.player.craft.working.armed = false;
        true
    }
    /// Look level at a damaged object to mend it. Looking down still picks a particular patch of floor.
    fn staff_spot(&self, s: Spell) -> Spot {
        let at = self.power_spot();
        if s.first != Verb::Mend || self.floor_ahead(self.power_reach()).is_some() { return at; }
        let (x, y) = match self.broken(at) {
            Some(Broken::Door(i)) => self.floor.doors[i].center(),
            Some(Broken::Prop(i)) => { let t = &self.floor.things[i]; (t.x, t.y) }
            Some(Broken::Gap(i)) => { let g = &self.sim.gaps[i]; (g.x as f32 + 0.5, g.y as f32 + 0.5) }
            _ => return at,
        };
        Spot { x, y, mob: None }
    }
    /// The staff does nothing, and is heard to. Marked with 0, since it is not the power button that was refused.
    fn staff_refuses(&mut self, why: impl Into<String>) -> bool {
        self.emit(Ev::Deny, self.player.x, self.player.y, 0.);
        self.say(why);
        false
    }
    pub fn cast_spell(&mut self) -> bool {
        let s = self.player.craft.spell;
        if s.carrier == Carrier::Impact && self.rune_armed() {
            self.player.craft.working.armed = false;
            self.say("The rune is still.");
            return true;
        }
        if let Err(why) = self.may_work(s) { return self.staff_refuses(why); }
        if s.carrier == Carrier::Impact {
            self.player.craft.working.armed = true;
            self.say("Armed for one hit. A shot pays on release.");
            return true;
        }
        if self.player.weapon != Weapon::Staff { return self.staff_refuses("Take the staff in hand."); }
        if self.planted_staff().is_some() { return self.staff_refuses("Lift the staff first."); }
        if self.player.craft.working.gathers() { return self.staff_refuses("The staff is gathering already."); }
        if s.carrier == Carrier::Foot {
            let (x, y, face) = (self.player.x, self.player.y, self.player.face);
            if self.player.vz != 0. || !self.floor.tile(x, y).open() { return self.staff_refuses("Stand on firm ground first."); }
            if let Err(why) = self.pack_embers(s) { return self.staff_refuses(why); }
            self.player.craft.working.foot = Some(Foot { spell: s, depth: self.depth, x, y, face, clear: false, fired: false });
            self.player.ether -= s.cost();
            self.noise(x, y, WORK_HEARD, true);
            self.say("Step clear. The next weight sets it off.");
            return true;
        }
        let at = self.staff_spot(s);
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        if let Err(why) = self.aims(s, (at.x, at.y), face, (x, y)).and_then(|aim| self.foresees_stroke(s, aim)) { return self.staff_refuses(why); }
        let low = self.floor.bears(x, y, self.player.z);
        self.player.craft.working.gather = Some(Gather { spell: s, depth: self.depth, x: at.x, y: at.y, face, from: (x, y), low, steps: 0, done: false, pattern: None });
        true
    }
    /// One step nearer to letting go. A wound, a fall or the staff out of hand breaks it off, and what has not let go costs nothing.
    fn gather_step(&mut self) {
        let Some(mut g) = self.player.craft.working.gather.take() else { return };
        let p = &self.player;
        if g.depth != self.depth || p.weapon != Weapon::Staff || self.planted_staff().is_some() || matches!(p.act, Act::Hurt | Act::Dead)
            || p.climbing() || p.motion.swim || p.vz < 0. && p.z < g.low - crate::heights::CLIMB {
            self.staff_refuses(if g.done { "The second stroke is broken off." } else { "Broken off. It costs nothing." });
            return;
        }
        g.steps += 1;
        if g.steps < if g.done { FOLLOWS } else { GATHERS } { self.player.craft.working.gather = Some(g); }
        else if g.done { self.second_lets_go(g); }
        else { self.first_lets_go(g); }
    }
    fn first_lets_go(&mut self, g: Gather) {
        let s = g.spell;
        let done = self.may_work(s).and_then(|_| self.aims(s, (g.x, g.y), g.face, g.from)).and_then(|aim| self.first_stroke(s, aim, false));
        let pattern = match done { Ok(pattern) => pattern, Err(why) => { self.staff_refuses(why); return; } };
        self.staff_pays(s.first, s.cost() - s.then.map_or(0., Verb::cost), (g.x, g.y));
        if s.then.is_some() { self.player.craft.working.gather = Some(Gather { steps: 0, done: true, pattern: pattern.map(|i| i as u8), ..g }); }
        else if let Some(i) = pattern { self.player.craft.working.learnt |= 1 << i; }
    }
    /// It asks the same mark again, and is paid for only if it finds something.
    fn second_lets_go(&mut self, g: Gather) {
        let s = g.spell;
        let Some(next) = s.then else { return };
        let done = if self.player.ether < next.cost() { Err(format!("{next:?} takes {} ether", next.cost())) }
            else { self.aims(s, (g.x, g.y), g.face, g.from).and_then(|aim| self.stroke(next, Facet::Narrow, aim, false)) };
        if let Err(why) = done { return self.say(s.only_first(&why)); }
        self.staff_pays(next, next.cost(), (g.x, g.y));
        if let Some(i) = g.pattern { self.player.craft.working.learnt |= 1 << i; }
    }
    fn staff_pays(&mut self, v: Verb, takes: f32, (x, y): (f32, f32)) {
        self.player.ether -= takes;
        self.noise(self.player.x, self.player.y, WORK_HEARD * self.player.handling().noise, true);
        self.events.push(Event::worked(self.seated(), true, v as usize, x, y));
    }
    pub fn planted_staff(&self) -> Option<(f32, f32, f32)> { self.planted_by(&self.player) }
    pub fn planted_by(&self, p: &Player) -> Option<(f32, f32, f32)> {
        let f = p.craft.working.foot?;
        (self.depth == f.depth && f.x >= 0. && f.y >= 0. && f.x < self.floor.w as f32 && f.y < self.floor.h as f32 && f.face.is_finite()).then_some((f.x, f.y, f.face))
    }
    fn lift_foot(&mut self) {
        let Some((x, y, _)) = self.planted_staff() else { return };
        let p = &self.player;
        if (p.x - x).hypotenuse(p.y - y) > UPROOT || !clear(&self.floor, p.x, p.y, x, y, false) { return self.say("Come closer to the staff."); }
        self.player.craft.working.foot = None;
        self.say("Staff lifted.");
    }
    pub(super) fn runes_step(&mut self) {
        self.chew();
        self.gather_step();
        let Some(mut f) = self.player.craft.working.foot else { return };
        if self.planted_staff().is_none() || !self.floor.tile(f.x, f.y).open() {
            self.player.craft.working.foot = None;
            return;
        }
        if f.fired { return; }
        let r = if self.staff_fit() == 2 { BELL } else { PRESS };
        let near = |x: f32, y: f32| (f.x - x).hypotenuse(f.y - y) < r;
        let pressed = self.anybody(|p| near(p.x, p.y)) || self.mobs.iter().any(|m| m.walks() && !m.gone && m.h < PRESS && near(m.x, m.y))
            || crate::traps::trodden_by(|from| self.lying(f.x as i32, f.y as i32, from, true));
        if !pressed { f.clear = true; self.player.craft.working.foot = Some(f); return; }
        if !f.clear { return; }
        f.fired = true;
        self.player.craft.working.foot = Some(f);
        self.emit(Ev::Clang, f.x, f.y, 1.);
        self.noise(f.x, f.y, WORK_HEARD, true);
        if let Err(why) = self.strokes(f.spell, f.x, f.y, f.face, true) { self.say(why); }
    }
}

/// Where a blow can reach. The narrow end of a line is clipped to the same face as a hand power.
#[derive(Clone, Copy)]
struct Aim { at: Spot, face: f32, from: Option<(f32, f32)>, wide: f32 }
impl Aim {
    fn near(self, w: &World, x: f32, y: f32, r: f32) -> bool {
        if w.about_spot(self.at, x, y, r * self.wide) { return true; }
        let Some((a, b)) = self.from else { return false };
        let (dx, dy) = (self.at.x - a, self.at.y - b);
        let t = (((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy).larger(f32::EPSILON)).clamp(0., 1.);
        (x - a - t * dx).hypotenuse(y - b - t * dy) < PATH * self.wide && clear(&w.floor, a, b, x, y, false)
    }
    fn order(self, x: f32, y: f32) -> f32 { let (a, b) = self.from.unwrap_or((self.at.x, self.at.y)); (x - a).hypotenuse(y - b) }
    fn many(self) -> usize { if self.wide > 1. || self.from.is_some() { MANY } else { 1 } }
}
impl Player {
    /// The stroke their staff gathers for, how near it is to letting go (0 to 1), and whether it is the second.
    pub fn gathering(&self) -> Option<(Verb, f32, bool)> {
        let g = self.craft.working.gather?;
        let (verb, steps) = if g.done { (g.spell.then?, FOLLOWS) } else { (g.spell.first, GATHERS) };
        Some((verb, g.steps as f32 / steps as f32, g.done))
    }
}
impl World {
    /// Both strokes at once, as a planted staff, a shot and a rehearsal have them.
    /// A pair never changes its aim. Recheck matter and stock at that aim after the first work.
    fn strokes(&mut self, s: Spell, x: f32, y: f32, face: f32, paid: bool) -> Result<(), String> {
        let aim = self.aims(s, (x, y), face, (self.player.x, self.player.y))?;
        let pattern = self.first_stroke(s, aim, paid)?;
        let mut takes = s.cost();
        let mut then = s.then;
        if let Some(next) = s.then && let Err(why) = self.stroke(next, Facet::Narrow, aim, paid) {
            then = None;
            if !paid { takes -= next.cost(); }
            self.say(s.only_first(&why));
        } else if let Some(i) = pattern {
            self.player.craft.working.learnt |= 1 << i;
        }
        if !paid {
            self.player.ether -= takes;
            self.noise(self.player.x, self.player.y, WORK_HEARD, true);
        }
        // One for each stroke that worked, marked as a staff's and not the bare hand's.
        for v in [Some(s.first), then].into_iter().flatten() {
            self.events.push(Event::worked(self.seated(), true, v as usize, x, y));
        }
        Ok(())
    }
    /// Where the strokes go, from whoever stood at `from`.
    fn aims(&self, s: Spell, (x, y): (f32, f32), face: f32, from: (f32, f32)) -> Result<Aim, String> {
        s.check()?;
        let on = |x: f32, y: f32| x >= 0. && y >= 0. && x < self.floor.w as f32 && y < self.floor.h as f32;
        if !(on(x, y) && on(from.0, from.1) && face.is_finite()) { return Err("Out of reach.".into()); }
        let width = if self.player.weapon == Weapon::Staff && matches!(s.carrier, Carrier::Point | Carrier::Line) { self.player.handling().arc } else { 1. };
        Ok(Aim { at: Spot { x, y, mob: None }, from: (s.carrier == Carrier::Line).then_some(from), wide: s.facet.width() * width, face })
    }
    /// The door that a mend and a chill would shut, if it can be shut now.
    fn door_to_shut(&self, s: Spell, aim: Aim) -> Result<Option<usize>, String> {
        if s.first != Verb::Mend || s.then != Some(Verb::Set) { return Ok(None); }
        let Some(Broken::Door(i)) = self.broken_here(aim) else { return Ok(None) };
        let d = &self.floor.doors[i];
        let (cx, cy) = d.center();
        let clear = |x: f32, y: f32| (x - cx).hypotenuse(y - cy) > d.wide as f32 * 0.5 + PATH;
        if d.locked || d.jammed || d.barred { return Err("The door is fastened.".into()); }
        if self.anybody(|p| !clear(p.x, p.y)) || self.mobs.iter().any(|m| !m.gone && m.walks() && !clear(m.x, m.y)) {
            return Err("Somebody is in the doorway.".into());
        }
        Ok(Some(i))
    }
    /// What can be known at the press without touching anything. The rest is found out when the stroke lets go.
    fn foresees_stroke(&self, s: Spell, aim: Aim) -> Result<(), String> {
        self.door_to_shut(s, aim)?;
        match s.first {
            Verb::Set if !self.would_set(self.cold_at(aim)) => Err(Power::Set.nothing().into()),
            Verb::Mend => self.can_mend(self.broken_here(aim).ok_or("Nothing broken at the mark.")?),
            _ => Ok(()),
        }
    }
    /// Says which pattern this is, if it is one. It is learnt once every stroke of it has worked.
    fn first_stroke(&mut self, s: Spell, aim: Aim, paid: bool) -> Result<Option<usize>, String> {
        let pattern = self.known_pattern(s, aim);
        let shut = self.door_to_shut(s, aim)?;
        self.stroke(s.first, s.facet, aim, paid)?;
        if let Some(i) = shut {
            let d = &mut self.floor.doors[i];
            let (cx, cy) = d.center();
            d.open = 0.;
            for (x, y) in d.tiles() { self.floor.flags[(y * self.floor.w + x) as usize] |= OPAQUE; }
            self.sim.door_shut_at[i] = 0.;
            self.sim.dirty = true;
            self.emit(Ev::DoorShut, cx, cy, 0.);
        }
        Ok(pattern)
    }
    fn cold_at(&self, aim: Aim) -> Cold {
        let sight = if aim.from.is_some() && self.staff_fit() == 1 { SIGHT } else { 1. };
        Cold { at: aim.at, r: SET_REACH * aim.wide * sight, arm: aim.order(aim.at.x, aim.at.y) + NEAR, local: aim.from.is_none(), line: aim.from.is_some() }
    }
    fn stroke(&mut self, v: Verb, cut: Facet, aim: Aim, paid: bool) -> Result<(), String> {
        let done = match v {
            Verb::Set => {
                let cold = self.cold_at(aim);
                if !self.would_set(cold) { return Err(Power::Set.nothing().into()); }
                self.set_still(cold, SET_SECS / aim.wide);
                true
            }
            Verb::Draw => self.pull_here(aim, cut),
            Verb::Mend => {
                let b = self.broken_here(aim).ok_or("Nothing broken at the mark.")?;
                self.can_mend(b)?;
                self.restore_part(b);
                true
            }
            Verb::Stoke => self.stoke_here(aim, paid)?,
            Verb::Thrust => self.thrust_here(aim),
            Verb::Loose => self.loose_here(aim),
        };
        if done { Ok(()) } else { Err(match v {
            Verb::Draw => "Nothing loose at the mark.", Verb::Thrust => "Nothing gave way.", Verb::Loose => "No fastening gives here.",
            Verb::Stoke => "There is nothing here to light.", _ => "Nothing there.",
        }.into()) }
    }
    /// Remote work has no sight of the caster's lamp or armour.
    fn broken_here(&self, a: Aim) -> Option<Broken> {
        let mut nearest = None;
        let mut offer = |x: f32, y: f32, b: Broken| {
            let d = a.order(x, y);
            if a.near(self, x, y, NEAR) && nearest.is_none_or(|(was, _)| d < was) { nearest = Some((d, b)); }
        };
        for p in &self.props {
            let t = &self.floor.things[p.thing];
            if !t.gone && p.body.left < p.body.skin.len() as u32 && crate::props::stance(t).is_some() { offer(t.x, t.y, Broken::Prop(p.thing)); }
        }
        for (i, d) in self.floor.doors.iter().enumerate() {
            if d.kind == DoorKind::Door && (d.broken || self.building.leaves.iter().any(|l| l.door == i && l.body.left < l.body.skin.len() as u32)) {
                let (x, y) = d.center();
                offer(x, y, Broken::Door(i));
            }
        }
        for (i, g) in self.sim.gaps.iter().enumerate() { offer(g.x as f32 + 0.5, g.y as f32 + 0.5, Broken::Gap(i)); }
        for m in &self.mobs { if m.fightable() && parts(m.kind) && (m.hp < m.max_hp || !m.whole()) { offer(m.x, m.y, Broken::Mob(m.id)); } }
        nearest.map(|(_, b)| b)
    }
    fn pull_here(&mut self, a: Aim, cut: Facet) -> bool {
        let reach = self.staff_draws();
        let sieve = if let Facet::Sieve(s) = cut { Some(s) } else { None };
        let mut runs: Vec<_> = self.pools.cells.iter().filter(|c| c.wet == 0. && c.stuff.row().warmth.melts.is_none() && sieve.is_none_or(|s| s == c.stuff))
            .filter(|c| { let (x, y) = self.pools.spot(c.at); a.near(self, x, y, DRAW_POOLS * reach) && (x - a.at.x).hypotenuse(y - a.at.y) > PATH && clear(&self.floor, x, y, a.at.x, a.at.y, false) })
            .map(|c| (c.at, c.stuff, c.deep)).collect();
        runs.sort_by_key(|r| r.0);
        let mut done = !runs.is_empty();
        if done { self.gather_runs(a.at, runs); }
        if sieve.is_some() { return done; }
        let (px, py) = (self.player.x, self.player.y);
        let returns = |w: &World, x: f32, y: f32| a.near(w, x, y, DRAW_REACH * reach) && clear(&w.floor, px, py, x, y, true);
        let mut ids = vec![];
        for m in &self.mobs {
            if !m.fightable() || !returns(self, m.x, m.y) { continue; }
            let (off, light) = self.body_comes(m);
            if !off.is_empty() || light && !m.rooted() { ids.push((a.order(m.x, m.y), m.id)); }
        }
        ids.sort_by(|l, r| l.0.against(&r.0).then(l.1.cmp(&r.1)));
        ids.truncate(a.many());
        if !ids.is_empty() {
            let mut mobs = std::mem::take(&mut self.mobs);
            for m in mobs.iter_mut().filter(|m| ids.iter().any(|t| t.1 == m.id)) { self.draw_body(m); }
            mobs.append(&mut self.mobs);
            self.mobs = mobs;
            done = true;
        }
        for k in 0..self.lost.len() {
            let l = &self.lost[k];
            if l.suit.is_some() || l.shard.is_some() || !returns(self, l.at.0, l.at.1) { continue; }
            if (px - l.at.0).hypotenuse(py - l.at.1) <= NEAR { continue; }
            self.draw_weapon(k);
            done = true;
        }
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if self.thing_comes(a.at, i) && returns(self, t.x, t.y) { self.goods_drawn(i, DRAW_LIFTS); done = true; }
        }
        if clear(&self.floor, px, py, a.at.x, a.at.y, false) { done |= self.reel_in((a.at.x, a.at.y), DRAW_REACH * a.wide * reach) > 0; }
        done
    }
    /// The coal comes out when a delayed working leaves the hand. It cannot reach back to a lamp on impact.
    fn ember_source(&self, n: f32) -> Result<Option<usize>, String> {
        let p = &self.player;
        if let Some(k) = self.fires.iter().position(|f| f.fuel >= n && f.heat > 0. && {
            let (x, y) = (f.x as f32 + 0.5, f.y as f32 + 0.5);
            (p.x - x).hypotenuse(p.y - y) <= self.power_reach() && clear(&self.floor, p.x, p.y, x, y, false)
        }) { return Ok(Some(k)); }
        if p.lamp_up && p.oil >= n { Ok(None) } else { Err("Raise a fuelled lamp or find a fire.".into()) }
    }
    fn take_embers(&mut self, source: Option<usize>, n: f32) {
        if let Some(k) = source { self.fires[k].fuel -= n; } else { self.player.oil -= n; }
    }
    fn pack_embers(&mut self, s: Spell) -> Result<(), String> {
        let n = EMBER * (u8::from(s.first == Verb::Stoke) + u8::from(s.then == Some(Verb::Stoke))) as f32;
        if n > 0. && self.carried_coals() as f32 * EMBER >= n { self.use_coals((n / EMBER) as u8); }
        else if n > 0. {
            let from = self.ember_source(n)?;
            // A tow head already claims its oil. The same flame cannot pay both bills.
            if from.is_none() && s.carrier == Carrier::Impact && self.player.weapon.uses_shafts()
                && self.player.arms.head == 4 && self.player.oil < n + crate::tuning::arms::TOW {
                return Err("The tow and the rune each need oil.".into());
            }
            self.take_embers(from, n);
        }
        Ok(())
    }
    fn stoke_here(&mut self, a: Aim, paid: bool) -> Result<bool, String> {
        let coal = !paid && self.carried_coals() > 0;
        let source = if paid || coal { None } else { Some(self.ember_source(EMBER)?) };
        let (x, y) = a.from.unwrap_or((a.at.x, a.at.y));
        let (tx, ty) = (a.at.x, a.at.y);
        let radius = (NEAR * a.wide).ceil() as i32;
        let mut places = vec![];
        for j in (y.smaller(ty) as i32 - radius)..=(y.larger(ty) as i32 + radius) { for i in (x.smaller(tx) as i32 - radius)..=(x.larger(tx) as i32 + radius) {
            let (cx, cy) = (i as f32 + 0.5, j as f32 + 0.5);
            if i >= 0 && j >= 0 && i < self.floor.w && j < self.floor.h && a.near(self, cx, cy, NEAR) { places.push((cx, cy)); }
        } }
        places.sort_by(|p, q| a.order(p.0, p.1).against(&a.order(q.0, q.1)));
        for (cx, cy) in places {
            if !self.ignite_by(cx, cy, 0., crate::blame::Spark::You) { continue; }
            if let Some(from) = source { self.take_embers(from, EMBER); }
            if coal { self.use_coals(1); }
            return Ok(true);
        }
        Ok(false)
    }
}

impl World {
    /// Share the shove over moving bodies and free things. A planted foot keeps its original direction.
    fn thrust_here(&mut self, a: Aim) -> bool {
        let (sy, sx) = a.face.sine_cosine();
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        enum Push { Body(u32), Piece(usize), Goods(usize), Heap(u32) }
        let mut targets = vec![];
        for m in &self.mobs {
            if m.fightable() && !m.rooted() && m.h < UPROOT && a.near(self, m.x, m.y, NEAR) { targets.push((a.order(m.x, m.y), Push::Body(m.id))); }
        }
        for (i, l) in self.lost.iter().enumerate() {
            if l.rests && l.shard.as_ref().is_none_or(|s| !s.rooted && s.hinge_free() && s.moored == 0 && s.tie.is_none()) && a.near(self, l.at.0, l.at.1, NEAR) {
                targets.push((a.order(l.at.0, l.at.1), Push::Piece(i)));
            }
        }
        for t in &self.floor.things {
            if !t.gone && a.near(self, t.x, t.y, NEAR) && self.goods_lie(t.id).is_some() { targets.push((a.order(t.x, t.y), Push::Goods(t.id))); }
        }
        // Leave wet heaps in place. Lifting a dry heap must never separate out water.
        for c in self.pools.cells.iter().filter(|c| c.wet == 0. && self.pools.of_heap(c.at)) {
            let (x, y) = self.pools.spot(c.at);
            if a.near(self, x, y, NEAR) { targets.push((a.order(x, y), Push::Heap(c.at))); }
        }
        // A single budget for everything, even a mixed group. Move the grains before any new pour can bury them.
        targets.sort_by(|l, r| l.0.against(&r.0).then(l.1.cmp(&r.1)));
        targets.truncate(a.many());
        if targets.is_empty() { return false; }
        let share = 1. / targets.len() as f32;
        let mut done = false;
        let mut heaps = vec![];
        let mut mobs = std::mem::take(&mut self.mobs);
        for (_, target) in targets {
            match target {
                Push::Body(id) => {
                    let Some(k) = mobs.iter().position(|m| m.id == id) else { continue };
                    let m = &mobs[k];
                    let mass = if m.body.skin.is_empty() { crate::shards::whole(m.figure()) } else { crate::shards::weight(m.figure(), &m.body) };
                    let grip = self.grips(m.x, m.y);
                    let d = SWEEP * (crate::tuning::shards::WHOLE / mass.larger(1.)).sqrt().smaller(1.) * share / grip.larger(MIN_GRIP);
                    let radius = m.girth();
                    done |= self.push_creature(&mut mobs, k, V(sx * d, sy * d, 0.), radius);
                }
                Push::Piece(i) => {
                    let l = &mut self.lost[i];
                    let k = (crate::tuning::shards::LIGHT / crate::shards::weight(l.figure, &l.body).larger(1.)).sqrt().smaller(1.) * share;
                    (l.v, l.spin, l.rests, l.t) = (V(sx * TOSS, sy * TOSS, LIFT) * k, V(-sy, sx, 0.) * (TOSS * k), false, 0.);
                    if let Some(s) = &mut l.shard { s.woken(); }
                    self.shard_theirs(i);
                    done = true;
                }
                Push::Goods(i) => {
                    let k = self.goods_heft(i) * share;
                    done |= self.goods_go(i, V(sx * TOSS, sy * TOSS, LIFT) * k, V(-sy, sx, 0.) * (TOSS * k));
                }
                Push::Heap(at) => {
                    let Some(i) = self.pools.place(at) else { continue };
                    let (x, y) = self.pools.spot(at);
                    let (u, v) = (x + sx * SWEEP, y + sy * SWEEP);
                    if !self.floor.tile(u, v).open() || !clear(&self.floor, x, y, u, v, true) { continue; }
                    let deep = self.pools.cells[i].deep;
                    heaps.push((self.pools.lift(at, deep), deep, u, v));
                }
            }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        for (s, n, x, y) in heaps { self.pour(s, x, y, n); done = true; }
        done
    }
    fn loose_here(&mut self, a: Aim) -> bool {
        let mut ties: Vec<_> = self.floor.things.iter().filter(|t| !t.gone && (takes_blows(t.kind) || crate::traps::live(t)) && crate::props::stance(t).is_some()
            && !self.building.falls.iter().any(|f| f.thing == t.id) && a.near(self, t.x, t.y, NEAR)).map(|t| (a.order(t.x, t.y), t.id)).collect();
        ties.sort_by(|l, r| l.0.against(&r.0).then(l.1.cmp(&r.1)));
        ties.truncate(a.many());
        let mut done = false;
        for &(_, i) in &ties {
            let before = self.prop(i).map(|p| p.body.left);
            let cut = self.aimed(a.face, true);
            self.chip(i, (HIT / ties.len() as i32).max(1), a.face, cut);
            done |= self.floor.things[i].gone || self.prop(i).is_some_and(|p| p.body.left < before.unwrap_or(p.body.skin.len() as u32));
        }
        if done { return true; }
        let (sy, sx) = a.face.sine_cosine();
        let h = self.floor.ground_at(a.at.x, a.at.y) + NEAR;
        let p = [a.at.x + sx * PATH, a.at.y + sy * PATH, h];
        let Some((piece, mut joints)) = self.floor.stands_at(p) else { return false };
        let Some((x, y, _)) = piece.id.stone() else { return false };
        if piece.firm || !self.wall_gives(x, y) { return false; }
        joints.retain(|j| j.to.is_some() && j.open < 1.);
        joints.sort_by(|l, r| r.open.against(&l.open).then(l.area().against(&r.area())));
        let share = JOINT / joints.len().smaller(a.many()).max(1) as f32;
        for j in joints.iter().take(a.many()) { done |= self.joint_opens(j, share) > 0.; }
        done
    }
}
