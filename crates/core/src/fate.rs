//! What became of the player, and what they might have done about it. Every blow that takes a life is written down: by what,
//! where, when, and what about it mattered. At the last one the world is looked at as it stands, and what was within reach and
//! would have helped is kept, the best of it only. All of that is asked of the bank, the anatomy and the rules themselves, so
//! whatever comes to kill people later is judged like the rest, and where nothing can be said nothing is. The words are the
//! interface's. Here as well: which ways of two stuffs meeting the player has brought about, and what that pays.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::{Charge, Deed, Item};
use crate::learn::{stuff, word};
use crate::map::*;
use crate::nav::clear;
use crate::powers::Power;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::ether::ETHER_SHOT;
use crate::tuning::fate::*;
use crate::tuning::gear::BLOW_CHIPS;
use crate::tuning::power;
use gem_matter::bank::{Pair, Pairs, carries, slick};
use gem_matter::{Meet, Stuff};
use std::borrow::Cow;

/// A blow that took lives.
#[derive(Clone, Debug, PartialEq)]
pub struct Loss {
    /// As the end of "Ended by". Any words at all: whoever deals the blow says.
    pub by: Cow<'static, str>,
    pub depth: u32, pub cycle: u32, /// Seconds into the run, and lives gone.
    pub at: f32, pub lives: i32,
    /// Whoever dealt it wore iron; it came from behind; the player had plates on and it went past them.
    pub iron: bool, pub behind: bool, pub past: bool,
    /// What the player stood in, where that had to do with it: it burnt, or carried a charge, or was slippery.
    pub stood: Option<Stuff>,
}
crate::pack::pack!(Loss { by, depth, cycle, at, lives, iron, behind, past, stood });

/// Something that was within reach at the last blow, and would have helped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Help {
    /// A potion on the belt, known for what it is.
    Drink,
    /// A dead man's plates, lying near: they stop such a blow.
    Wear,
    /// It stood in this, and there was a gun and the ether for a charge.
    Charge(Stuff),
    /// It stood in something that burns, with fire to hand.
    Burn(Stuff),
    /// It came through a door that there was time to bar, and planks for it.
    Bar,
    /// Set, on whoever it was; or on the fire.
    Still, Douse,
}
crate::pack::pack_enum!(Help { Drink, Wear, Charge(s), Burn(s), Bar, Still, Douse });

/// Kept through the whole run, and in its save.
#[derive(Clone, Debug, Default)]
pub struct Fate {
    /// The latest, oldest first, `LOSSES` at most.
    pub losses: Vec<Loss>,
    /// Which two stuffs have met by the player's own doing.
    pub tried: Pairs,
    /// At the end of a run that was lost, the best first.
    pub help: Vec<Help>,
    // --- of this floor and this moment: a `checkpoint` leaves these out ---
    /// What the player does is being done now; and events up to here were there before.
    acts: bool, from: usize,
    /// Where the player lately let something loose, and until when what comes of it there is theirs.
    wake: Vec<(f32, f32, f32)>,
    /// Which two the player has brought together in this step, and where.
    here: Vec<(Pair, f32, f32)>,
    /// Where everybody who was fighting stood as this step began: some of them may not have lived to its end.
    fights: Vec<(f32, f32)>,
    /// Those that were of a fight, and when last.
    lately: Vec<(Pair, f32)>, /// Those not paid for yet.
    owed: Pairs,
    /// Whom a blade or a ball has struck.
    cut: Vec<u32>,
    /// The next blow is one that iron does not stop. A blow that has not been looked into.
    pub(crate) seared: bool, blow: Option<Blow>,
    /// A door the player could have barred behind them, when, and from which side; and who came through it after that.
    door: Option<(usize, f32, (f32, f32))>, through: Vec<(u32, f32)>,
}
crate::pack::pack!(Fate { losses, tried, help, acts, from, wake, here, fights, lately, owed, cut, seared, blow, door, through });
impl Fate { pub(crate) fn sane(&self, doors: usize) -> bool { self.door.is_none_or(|d| d.0 < doors) } }
#[derive(Clone, Copy, Debug)]
struct Blow { x: f32, y: f32, seared: bool, /// Lives there were.
    had: i32 }
crate::pack::pack!(Blow { x, y, seared, had });

/// One word that a save can hold, and back.
fn pack(s: &str) -> String { s.chars().map(|c| match c { ' ' => '_', ',' => ';', '=' => '-', c if c.is_whitespace() => '_', c => c }).collect() }
fn unpack(s: &str) -> String { s.replace('_', " ").replace(';', ",") }

impl Fate {
    pub(crate) fn to_text(&self) -> String {
        let losses: Vec<String> = self.losses.iter().map(|l| format!("{}:{}:{}:{}:{}:{}:{}", l.depth, l.cycle, l.at, l.lives, l.iron as u8 | (l.behind as u8) << 1 | (l.past as u8) << 2, l.stood.map_or("-".into(), word), pack(&l.by))).collect();
        let tried: Vec<String> = Pair::all().filter(|p| self.tried.has(*p)).map(|m| format!("{}+{}", word(m.0), word(m.1))).collect();
        format!("fate={} tried={}", losses.join(","), tried.join(","))
    }
    /// What cannot be read, or is no row any more, is left out.
    pub(crate) fn from_text(losses: Option<&str>, tried: Option<&str>) -> Fate {
        let loss = |t: &str| {
            let v: Vec<&str> = t.splitn(7, ':').collect();
            let [depth, cycle, at, lives, how, stood, by] = v[..] else { return None };
            let how: u8 = how.parse().ok()?;
            Some(Loss { by: unpack(by).into(), depth: depth.parse().ok()?, cycle: cycle.parse().ok()?, at: at.parse().ok().filter(|t: &f32| t.is_finite())?, lives: lives.parse().ok()?, iron: how & 1 != 0, behind: how & 2 != 0, past: how & 4 != 0, stood: stuff(stood) })
        };
        let mut f = Fate { losses: losses.unwrap_or("").split(',').filter_map(loss).collect(), ..Default::default() };
        f.losses.drain(..f.losses.len().saturating_sub(LOSSES));
        for m in tried.unwrap_or("").split(',').filter_map(|m| { let (a, b) = m.split_once('+')?; Some((stuff(a)?, stuff(b)?)) }) { if let Some(p) = Pair::met(m.0, m.1) { f.tried.add(p); } }
        f
    }
    /// How many of them.
    pub fn tries(&self) -> u32 { self.tried.len() as u32 }
    /// Another floor: nothing on it has been done yet.
    pub(crate) fn lands(&mut self) { *self = Fate { losses: std::mem::take(&mut self.losses), tried: std::mem::take(&mut self.tried), owed: std::mem::take(&mut self.owed), from: usize::MAX, ..Default::default() }; }
}

/// Somebody is at it, or reeling from it.
fn fights(m: &Mob) -> bool { m.fightable() && matches!(m.mode, Mode::Chase | Mode::Seek | Mode::Windup | Mode::Attack | Mode::Stagger) }

impl World {
    // ------------------------------------------------------------ lives lost
    /// A blow has got through, and is about to be counted. Whoever dealt it may be out of the list just now, so that waits.
    pub(crate) fn fate_lost(&mut self, n: i32, by: &'static str, x: f32, y: f32) {
        let seared = std::mem::take(&mut self.fate.seared);
        if n <= 0 { return; }
        let had = self.player.lives;
        self.fate.blow = Some(Blow { x, y, seared, had });
        if self.fate.losses.len() >= LOSSES { self.fate.losses.remove(0); }
        self.fate.losses.push(Loss { by: by.into(), depth: self.depth, cycle: self.cycle, at: self.stats.seconds, lives: n, iron: false, behind: false, past: seared && self.player.gear.armour() > 0., stood: None });
    }
    /// The end of a step, whatever came of it.
    pub(crate) fn fate_step(&mut self) {
        self.fate_pays();
        if let Some(b) = self.fate.blow.take() { self.fate_settles(b); }
        if self.phase == Phase::Play { self.fate_doors(); }
    }
    fn fate_settles(&mut self, b: Blow) {
        // Creatures strike from where they are, to a hair.
        let foe = if b.seared { None } else { self.mobs.iter().filter(|m| !m.gone).map(|m| ((m.x - b.x).hypotenuse(m.y - b.y), m)).filter(|m| m.0 < SAME_SPOT).min_by(|a, b| a.0.against(&b.0)).map(|m| m.1) };
        let p = &self.player;
        let under = self.pools.at(p.x, p.y).map(|c| c.0).or_else(|| (self.wades(p.x, p.y)).then_some(Stuff::Water));
        let fire = self.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == (p.x.floor() as i32, p.y.floor() as i32));
        let stood = under.filter(|s| if foe.is_some() { slick(*s) } else { b.seared && if fire { s.row().tinder > 0. } else { carries(*s) } });
        let (iron, behind) = (foe.is_some_and(|m| m.armour() > 0.2), foe.is_some_and(|m| angle_gap((m.y - p.y).arctangent2(m.x - p.x), p.face) > BEHIND));
        let help = if self.phase == Phase::Lost { self.fate_help(b, foe) } else { vec![] };
        self.fate.help = help;
        if let Some(l) = self.fate.losses.last_mut() { (l.iron, l.behind, l.stood) = (iron, behind, stood); }
    }

    /// What was there to be done, best first.
    fn fate_help(&self, b: Blow, foe: Option<&Mob>) -> Vec<Help> {
        let mut all = vec![];
        let p = &self.player;
        let strikes = power(self.cycle);
        let near = |x: f32, y: f32, r: f32| (x - p.x).hypotenuse(y - p.y) < r && clear(&self.floor, p.x, p.y, x, y, false);
        // One more life than the blow takes.
        let more = if self.lore.charge[Item::Healing as usize] == Charge::Blessed { 2 } else { 1 };
        if p.items.contains(&Item::Healing) && self.knows(Item::Healing) && (b.had + more).smaller(p.max_lives) > strikes { all.push(Help::Drink); }
        let turns = |share: f32| (share.smaller(1.) / BLOW_CHIPS).ceil() as i32;
        let worn = p.gear.armour();
        if !b.seared && self.lost.iter().any(|l| l.t > LAIN && near(l.at.0, l.at.1, WALKS) && self.offers_suit(l).is_some() && { let share = l.body.worn as f32 / l.body.clad.max(1) as f32; b.had + turns(worn + share) > strikes }) { all.push(Help::Wear); }
        if let Some(m) = foe {
            if let Some(s) = self.fate_shot(b, m) { all.push(Help::Charge(s)); }
            if let Some(on) = self.fate_burns(m) { all.push(Help::Burn(on)); }
            // Everybody who was there had come that way.
            let came = |id: u32| self.fate.through.iter().any(|t| t.0 == id && self.time - t.1 < LET_IN);
            if came(m.id) && !self.fate_pressed(|o| came(o.id)) { all.push(Help::Bar); }
        }
        if p.ether >= Power::Set.cost() {
            if let Some(m) = foe && self.fate_stills(b, m) { all.push(Help::Still); }
            if b.seared && self.hot(p.x, p.y) && self.fate_cools(b) { all.push(Help::Douse); }
        }
        all.truncate(HELPS);
        all
    }
    /// A copy of the world in which the last blow has not come, for trying something in. Nothing is worked out twice that way:
    /// what would have helped is what does, under the rules there are.
    fn fate_before(&self, b: Blow) -> World {
        let mut w = self.clone();
        (w.phase, w.player.lives, w.player.safe_until) = (Phase::Play, b.had, 0.);
        w
    }
    /// Somebody is close enough to strike and about to, other than those who are accounted for.
    fn fate_pressed(&self, but: impl Fn(&Mob) -> bool) -> bool {
        self.mobs.iter().any(|o| o.fightable() && matches!(o.mode, Mode::Chase | Mode::Seek | Mode::Windup | Mode::Attack) && (o.x - self.player.x).hypotenuse(o.y - self.player.y) < THROAT && !but(o))
    }
    /// Set, worked in such a copy.
    fn fate_sets(&self, b: Blow, face: f32, pitch: f32) -> World {
        let mut w = self.fate_before(b);
        (w.player.face, w.sim.pitch, w.player.craft.power, w.player.craft.held, w.player.craft.turned) = (face, pitch, Power::Set, 0., false);
        w.power_button(true);
        w.power_button(false);
        w
    }
    /// It would have been dazed by the cold, and nobody else there was about to strike.
    fn fate_stills(&self, b: Blow, m: &Mob) -> bool {
        let w = self.fate_sets(b, (m.y - self.player.y).arctangent2(m.x - self.player.x), 0.);
        w.mobs.iter().any(|o| o.id == m.id && o.mode == Mode::Stagger) && !w.fate_pressed(|_| false)
    }
    /// The fire under the player would have been out, and none left near enough to light it again.
    fn fate_cools(&self, b: Blow) -> bool {
        let w = self.fate_sets(b, self.player.face, -1.3);
        let (x, y) = (w.player.x, w.player.y);
        !w.hot(x, y) && !w.fires.iter().any(|f| f.fuel > 0. && (f.x as f32 + 0.5 - x).hypotenuse(f.y as f32 + 0.5 - y) < THROAT)
    }
    /// What it stood in that would have carried a charge, if one would have settled it.
    fn fate_shot(&self, b: Blow, m: &Mob) -> Option<Stuff> {
        let p = &self.player;
        if p.charges > 0 || p.ether < ETHER_SHOT || !p.weapons.iter().any(|w| w.info().balls > 0) || m.h >= 0.4 { return None; }
        let s = self.pools.at(m.x, m.y).map(|c| c.0).or_else(|| (self.wades(m.x, m.y)).then_some(Stuff::Water)).filter(|s| carries(*s))?;
        let mut w = self.fate_before(b);
        w.arc(m.x, m.y);
        let after = w.mobs.iter().find(|o| o.id == m.id);
        let settled = after.is_none_or(|o| o.mode == Mode::Dead || o.gone || o.wits.still_until > w.time);
        (settled && w.player.lives == b.had && !w.fate_pressed(|o| o.id == m.id)).then_some(s)
    }
    /// Whether it could have been set alight where it stood by what lay under it.
    fn fate_burns(&self, m: &Mob) -> Option<Stuff> {
        let p = &self.player;
        let tile = |x: f32, y: f32| (x.floor() as i32, y.floor() as i32);
        let (me, it) = (tile(p.x, p.y), tile(m.x, m.y));
        if !m.fears_fire() || m.burning() || m.h >= 0.8 || self.doused_at(m.x, m.y) || me == it || self.fate_pressed(|o| o.id == m.id) { return None; }
        let near = |x: f32, y: f32, r: f32| (x - p.x).hypotenuse(y - p.y) < r && clear(&self.floor, p.x, p.y, x, y, false);
        let flames = || self.floor.things.iter().filter(|t| !t.gone && is_alight(t));
        let fire = self.blade_sears() || flames().any(|t| near(t.x, t.y, WALKS)) || self.fires.iter().any(|f| f.heat > 0.35 && near(f.x as f32 + 0.5, f.y as f32 + 0.5, WALKS));
        // Not where it would have come back along the floor.
        if !fire || self.fuel_on(it.0, it.1) <= 0.8 || self.fuel_on(me.0, me.1) > 0.8 { return None; }
        Stuff::ALL.into_iter().find(|s| s.row().tinder > 0. && self.pools.on(it.0, it.1, |o| o == *s) > 0.)
    }
    /// Doors the player has gone through with somebody after them.
    fn fate_doors(&mut self) {
        let (x, y, time) = (self.player.x, self.player.y, self.time);
        if self.player.kits > 0 {
            // The same as `bar` asks.
            let near = self.floor.doors.iter().enumerate().filter(|(_, d)| d.kind == DoorKind::Door && !d.locked && !d.barred && !d.broken).map(|(i, d)| (i, d.center())).find(|(_, c)| (0.75..1.9).contains(&(c.0 - x).hypotenuse(c.1 - y)));
            if let Some((i, c)) = near && self.mobs.iter().all(|m| !m.walks() || m.gone || (m.x - c.0).hypotenuse(m.y - c.1) >= 0.9) { self.fate.door = Some((i, time, (x - c.0, y - c.1))); }
        }
        let Some((i, since, side)) = self.fate.door else { return };
        if time - since > LET_IN { self.fate.door = None; return; }
        let d = &self.floor.doors[i];
        let c = d.center();
        // Whoever is in the doorway now, and was not on the player's side of it.
        let over = |m: &Mob| { let was = if d.across { (m.px - c.0) * side.0 } else { (m.py - c.1) * side.1 }; was <= 0. };
        if let Some(m) = self.mobs.iter().find(|m| m.walks() && !m.gone && matches!(m.mode, Mode::Chase | Mode::Seek) && (m.x - c.0).hypotenuse(m.y - c.1) < 0.6 && over(m)) { let id = m.id; self.fate.through.retain(|t| t.0 != id && time - t.1 < LET_IN); self.fate.through.push((id, time)); }
    }

    // ------------------------------------------------------------ things tried
    /// What the player does begins, or is over. Whatever was let loose meanwhile is theirs for a while, where it was.
    pub(crate) fn fate_acts(&mut self, on: bool) {
        self.fate.acts = on;
        if on {
            self.fate.from = self.events.len();
            let mut at = std::mem::take(&mut self.fate.fights);
            at.clear();
            at.extend(self.mobs.iter().filter(|m| fights(m)).map(|m| (m.x, m.y)));
            self.fate.fights = at;
            return;
        }
        let until = self.time + WAKE_S;
        let new = &self.events[self.fate.from.smaller(self.events.len())..];
        let at: Vec<(f32, f32)> = new.iter().filter(|e| matches!(e.kind, Ev::Smash | Ev::Pour | Ev::Chip | Ev::Ignite | Ev::Worked | Ev::Shed | Ev::BombLit) || e.kind == Ev::Hit && e.n > 0.).map(|e| (e.x, e.y)).collect();
        // Two of them by one charge, and the player none the worse.
        let two = new.iter().skip_while(|e| e.kind != Ev::Arc).filter(|e| e.kind == Ev::Hit).count() > 1 && !new.iter().any(|e| e.kind == Ev::Hurt);
        for (x, y) in at {
            match self.fate.wake.iter_mut().find(|w| (w.0 - x).hypotenuse(w.1 - y) < 0.5) { Some(w) => w.2 = until, None => self.fate.wake.push((x, y, until)) }
        }
        let time = self.time;
        self.fate.wake.retain(|w| w.2 > time);
        let over = self.fate.wake.len().saturating_sub(WAKES);
        self.fate.wake.drain(..over);
        if two { self.deed(Deed::Conductor); }
    }
    /// What the player lights is the player's, whoever is acting. Gives back what it was.
    pub(crate) fn fate_lights(&mut self, on: bool) -> bool { std::mem::replace(&mut self.fate.acts, on) }
    /// Whether what happens here now is the player's own doing: it is part of what they do in this step, or it is where they
    /// let something loose a moment ago, or in a fire they lit.
    fn fate_mine(&self, x: f32, y: f32) -> bool {
        self.fate.acts || self.fate.wake.iter().any(|w| w.2 > self.time && (w.0 - x).hypotenuse(w.1 - y) < WAKE_R) || self.lit_by(x.floor() as i32, y.floor() as i32) == crate::blame::Spark::You
    }
    /// A row of the bank has come about.
    /// The same for whoever let it loose.
    pub(crate) fn fate_met(&mut self, row: Pair, x: f32, y: f32) { let k = self.party_first(|w| w.fate_mine(x, y)); self.by(k, |w| w.fate_meets(row, x, y)); }
    fn fate_meets(&mut self, row: Pair, x: f32, y: f32) {
        if !self.fate_mine(x, y) { return; }
        if !self.fate.here.iter().any(|h| h.0 == row && (h.1 - x).hypotenuse(h.2 - y) < 0.5) { self.fate.here.push((row, x, y)); }
        if self.fate.tried.add(row) { self.fate.owed.add(row); }
    }
    /// Pays for what was new, when everybody is back in their places.
    fn fate_pays(&mut self) {
        if self.phase != Phase::Play { return; }
        let owed = std::mem::take(&mut self.fate.owed);
        for p in owed.list() {
            let (x, y) = (self.player.x, self.player.y);
            self.emit(Ev::Tried, x, y, p.number() as f32);
            self.add_ether(PAYS);
            if p.how() == Some(Meet::Quench) { self.deed(Deed::Doused); }
        }
        if self.fate.tries() >= MANY { self.deed(Deed::Assayer); }
        // Only what came about beside somebody who was at it is of the fight.
        let time = self.time;
        for (row, x, y) in std::mem::take(&mut self.fate.here) {
            let near = |a: f32, b: f32| (a - x).hypotenuse(b - y) < AMID;
            if !self.fate.fights.iter().any(|f| near(f.0, f.1)) && !self.mobs.iter().any(|m| fights(m) && near(m.x, m.y)) { continue; }
            match self.fate.lately.iter_mut().find(|l| l.0 == row) { Some(l) => l.1 = time, None => self.fate.lately.push((row, time)) }
        }
        self.fate.lately.retain(|l| time - l.1 < ONE_FIGHT);
        if self.fate.lately.len() >= 3 && !self.deeds.contains(&Deed::ThreeWays) { self.deed(Deed::ThreeWays); }
    }

    // ------------------------------------------------------------ put down whole
    /// A blow lands on somebody.
    pub(crate) fn fate_cut(&mut self, m: &Mob, by: crate::ether::Cut) { if !matches!(by, crate::ether::Cut::None) && m.armour() > 0. && !self.fate.cut.contains(&m.id) { self.fate.cut.push(m.id); } }
    /// Somebody in armour is dead, and still has it on as far as any blade knows.
    pub(crate) fn fate_down(&mut self, m: &Mob) { if m.armour().larger(m.wits.wore) > 0.5 && !self.sim.wild && !self.fate.cut.contains(&m.id) && (self.fate_mine(m.x, m.y) || m.burning()) { self.deed(Deed::Unscathed); } }
}

/// What has met as it was written when each was a bit at its place in the table, for whoever makes a save of that time.
#[cfg(test)]
pub(crate) fn bits(of: &Pairs) -> u128 { of.list().iter().fold(0u128, |b, p| b | 1 << p.place().expect("a row of that time")) }
#[cfg(test)]
impl Fate {
    /// Its fields of then: each by the name of its mark, and as bytes.
    pub(crate) fn placed(&self) -> [(&'static str, Vec<u8>); 4] {
        fn bytes(v: impl crate::pack::Pack) -> Vec<u8> { let mut o = crate::pack::Out::default(); v.put(&mut o); o.0 }
        let at = |p: Pair| p.place().expect("a row of that time");
        [("Fate.tried", bytes(bits(&self.tried))), ("Fate.here", bytes(self.here.iter().map(|h| (at(h.0), h.1, h.2)).collect::<Vec<_>>())),
            ("Fate.lately", bytes(self.lately.iter().map(|l| (at(l.0), l.1)).collect::<Vec<_>>())), ("Fate.owed", bytes(bits(&self.owed)))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whichever two of the table somebody brings together, they are paid for it once, and it is said which two they were.
    #[test]
    fn every_row_of_the_table_is_paid_and_told_by_its_name() {
        let mut w = World::lab(5);
        w.mobs.clear();
        for p in Pair::all() { for pays in [PAYS, 0.] {
            w.events.clear();
            w.player.ether = 0.;
            w.fate_acts(true);
            w.fate_met(p, 9.5, 6.);
            w.fate_acts(false);
            w.fate_step();
            let told: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Tried).map(|e| Pair::of(e.n as u16)).collect();
            assert_eq!((w.player.ether, told), (pays, if pays > 0. { vec![Some(p)] } else { vec![] }), "{p:?}");
        } }
    }

    /// What kills somebody in the step it comes about in was of the fight with them. Beside the body, later, it is of none.
    #[test]
    fn a_meeting_that_kills_is_of_the_fight() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let id = w.lab_guard(9.5, 5.5, false);
        let row = |w: &mut World, k: usize, dies: bool| {
            w.fate_acts(true);
            w.fate_met(Pair::placed(k).unwrap(), 9.5, 6.);
            if dies {
                let mut mobs = std::mem::take(&mut w.mobs);
                for m in mobs.iter_mut().filter(|m| m.id == id) { w.die(m); }
                mobs.append(&mut w.mobs);
                w.mobs = mobs;
            }
            w.fate_acts(false);
            w.fate_step();
        };
        for m in &mut w.mobs { m.set(Mode::Chase); }
        row(&mut w, 0, false);
        row(&mut w, 1, false);
        let mut late = w.clone();
        assert!(!w.deeds.contains(&Deed::ThreeWays));
        row(&mut w, 2, true);
        assert!(!w.mobs.iter().any(fights) && w.deeds.contains(&Deed::ThreeWays), "{:?}", w.deeds);
        for m in &mut late.mobs { m.set(Mode::Dead); }
        row(&mut late, 2, false);
        assert!(!late.deeds.contains(&Deed::ThreeWays) && late.fate.tries() == 3, "{:?}", late.deeds);
    }

    /// Something that comes to kill people later: it is told in whatever words it has, judged like the rest, and saved.
    #[test]
    fn a_cause_nobody_has_heard_of_reads_as_well() {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.lives, w.player.safe_until) = (2, 0.);
        w.hurt("a wound that would not close, and the cold", 9., 9.);
        w.fate_step();
        w.player.safe_until = 0.;
        w.sear("bad air", 9., 9.);
        w.fate_step();
        assert_eq!((w.phase, w.ended_by, w.fate.help.len()), (Phase::Lost, "bad air", 0));
        let text = w.fate.to_text();
        assert_eq!(text.split(' ').count(), 2, "two words in a save: {text}");
        let get = |k: &str| text.split(' ').find_map(|p| p.strip_prefix(k));
        assert_eq!(Fate::from_text(get("fate="), get("tried=")).losses, w.fate.losses);
    }
    /// A blow that plates have stopped is no loss.
    #[test]
    fn what_is_stopped_is_not_written_down() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_gear(0., true, false);
        w.player.safe_until = 0.;
        w.hurt("a Bonehand", 9., 9.);
        w.fate_step();
        assert!(w.fate.losses.is_empty() && w.player.gear.armour() < 1.);
    }
}
