//! There is always a way on. What a run needs to leave a floor can be reached, or comes back: `World::way_on` says so for the
//! world as it stands, whatever has been done to it, and the rules here see to it that it is true.
//!
//! Two things a floor asks for can be used up: gems for the door, and a bomb for the Keeper. When a floor truly has not enough
//! left, both go on the slate (`Player::owed`): the next door asks for it on top of its own, the alarm goes down ahead of
//! whoever owes, and at the end it comes off the haul. Whoever can still pay is told so, and how much there is left.

use gem_matter::same::Alike;
use crate::data::Item;
use crate::map::*;
use crate::state::*;
use crate::tuning::{BOMB_PRICE, FLOORS, passage::OWED_ROUSES};
use std::collections::VecDeque;

/// What the door at the stair will settle for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Terms { Pays, /// So many short, and at least that many are still to be had.
    Short { by: i32, left: i32 }, /// So many short, and the floor has not got them.
    Owes(i32) }
/// What the shopkeeper says to whoever has a Keeper in the way and no bomb.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Powder { Sells, /// Nothing on the slate while there is one lying on this floor for the taking.
    Lies, /// So many short, and there is more to be had.
    Waits(i32), /// So many go on the slate.
    Trusts(i32) }
crate::pack::pack_enum!(Powder { Sells, Lies, Waits(n), Trusts(n) });

impl World {
    /// Everywhere feet can go from where the player is, through whatever opens by hand or gives to a blow: doors, planks, ice,
    /// furniture; and grates, which lift by themselves. A lock opens for whoever has what opens it on them; a wall is a wall.
    pub(crate) fn passage_reach(&self) -> Vec<bool> {
        let f = &self.floor;
        let mut shut: Vec<bool> = f.flags.iter().zip(&f.tiles).map(|(g, t)| g & SOLID != 0 || !t.open()).collect();
        for t in f.things.iter().filter(|t| !t.gone && t.solid && takes_blows(t.kind)) { shut[f.idx(t.x, t.y)] = false; }
        let opens = self.player.keys > 0 || self.player.items.contains(&Item::Snare) && self.knows(Item::Snare);
        for d in f.doors.iter().filter(|d| d.locked && !opens) { for (x, y) in d.tiles() { shut[(y * f.w + x) as usize] = true; } }
        crate::ground::holes(f, &mut shut, &mut vec![false; f.tiles.len()]);
        let mut been = vec![false; shut.len()];
        let from = f.idx(self.player.x, self.player.y);
        been[from] = true;
        let mut q = VecDeque::from([from]);
        while let Some(i) = q.pop_front() { for d in [1, -1, f.w, -f.w] {
            let n = i as i32 + d;
            if n < 0 || n as usize >= shut.len() || been[n as usize] || shut[n as usize] { continue; }
            been[n as usize] = true;
            q.push_back(n as usize);
        } }
        been
    }
    /// A hand can be laid on it from somewhere in there.
    pub(crate) fn passage_near(&self, reach: &[bool], t: &Thing) -> bool { [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| reach[self.floor.idx(t.x + d.0, t.y + d.1)]) }

    /// Gems that can still be had on this floor without a bomb or a key that is not there: lying about, in walls, in a nest or
    /// a thief's fist, on a plinth, for a puzzle. What furniture and chests may hold is luck, and not counted.
    pub fn gems_about(&self) -> i32 { self.gems_within(&self.passage_reach()) }
    fn gems_within(&self, reach: &[bool]) -> i32 {
        let of = |t: &Thing| match t.kind {
            ThingKind::Gem | ThingKind::Vein => 1,
            ThingKind::Nest => t.n,
            ThingKind::Plinth if !t.on => t.n,
            ThingKind::Lectern if !t.on && t.puzzle != Puzzle::None => 2,
            _ => 0,
        };
        let lie: i32 = self.floor.things.iter().filter(|t| !t.gone && of(t) > 0 && self.passage_near(reach, t)).map(of).sum();
        lie + self.mobs.iter().filter(|m| m.kind == MobKind::Cutpurse && m.flag).count() as i32
    }

    pub fn door_terms(&self) -> Terms { self.door_after(self.player.gems) }
    /// What the door would ask after a purchase or a gem eaten.
    pub(crate) fn door_after(&self, gems: i32) -> Terms {
        let by = self.toll - gems;
        if by <= 0 { return Terms::Pays; }
        let left = self.gems_about();
        if left >= by { Terms::Short { by, left } } else { Terms::Owes(by) }
    }
    /// Somebody stands on the stair, and is not on one knee.
    pub fn stair_kept(&self) -> bool { self.mobs.iter().any(|m| m.kind == MobKind::Keeper && m.mode != Mode::Kneel) }

    /// In the satchel, or lit.
    pub(crate) fn bomb_held(&self) -> bool { self.player.items.contains(&Item::Bomb) || self.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Bomb && t.on) }
    fn bomb_lies(&self, reach: &[bool]) -> bool { self.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Drop && t.n == Item::Bomb as i32 && self.passage_near(reach, t)) }
    /// The bomb on the counter, while there is one.
    fn bomb_stand(&self) -> Option<usize> { self.floor.things.iter().position(|t| !t.gone && t.kind == ThingKind::Stand && t.goods == Goods::Bomb && !t.on) }
    /// He keeps one back for whoever needs it and has none: at its price, and on the slate if there is no other way.
    pub fn powder(&self) -> Option<Powder> { self.powder_after(self.player.gems) }
    pub(crate) fn powder_after(&self, gems: i32) -> Option<Powder> {
        if !self.stair_kept() || self.bomb_held() { return None; }
        let (by, stocked) = (BOMB_PRICE - gems, self.bomb_stand().is_some());
        // What is on the counter is bought there.
        if by <= 0 { return (!stocked).then_some(Powder::Sells); }
        let reach = self.passage_reach();
        if self.bomb_lies(&reach) { return Some(Powder::Lies); }
        if self.gems_within(&reach) < by { Some(Powder::Trusts(by)) } else { (!stocked).then_some(Powder::Waits(by)) }
    }

    /// Whether the player could still leave this floor, as things stand; and if not, what is missing, in words. It looks over
    /// the whole floor, so it is for asking now and then. Where nothing is asked of anybody there is nothing in the way.
    pub fn way_on(&self) -> Result<(), String> {
        if self.phase != Phase::Play || self.depth == 0 || self.depth > FLOORS || self.sim.lab { return Ok(()); }
        let reach = self.passage_reach();
        // So is a hole that somebody can get to the edge of.
        if self.ways_down().any(|(x, y)| [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| reach[self.floor.idx(x + d.0, y + d.1)])) { return Ok(()); }
        let near = |k: ThingKind| self.floor.things.iter().any(|t| !t.gone && t.kind == k && self.passage_near(&reach, t));
        let at = format!("seed {} cycle {} floor {}, from {:.1},{:.1}", self.seed, self.cycle, self.depth, self.player.x, self.player.y);
        // A stair that goes up is not the way on.
        if !self.floor.things.iter().any(|t| t.kind == ThingKind::Stairs && t.n < crate::ways::UP && self.passage_near(&reach, t)) { return Err(format!("the stair cannot be walked to ({at})")); }
        if self.stair_kept() && !self.bomb_held() && !self.bomb_lies(&reach) && !near(ThingKind::Shopkeeper) { return Err(format!("the Keeper stands, and there is no bomb to be had ({at})")); }
        // The door itself is never in the way: it asks for what there is, and writes down the rest.
        Ok(())
    }

    // ------------------------------------------------------------ what the rules call
    pub(crate) fn door_says(&self) -> (String, bool) {
        if self.stair_kept() { return ("The Keeper stands on the stair".into(), false); }
        let (toll, owed, gems) = (self.toll, self.player.owed, self.player.gems);
        let of = if owed > 0 { format!(" ({owed} of it owed)") } else { String::new() };
        match self.door_terms() {
            Terms::Pays if toll == 0 => ("Go down".into(), true),
            Terms::Pays => (format!("Pay {toll}{of} and go down"), true),
            Terms::Short { by, left } => (format!("The door asks {toll} gems{of}. You are {by} short, with {left} left on this floor"), false),
            Terms::Owes(by) => {
                let gives = if gems > 0 { format!("Give the {gems} you have, go down and owe {by}") } else { format!("Go down and owe {by}") };
                (format!("{gives}. {}", if self.depth < FLOORS { "The next door will ask for it, and the floor there will know" } else { "It comes off what you carry out" }), true)
            }
        }
    }
    /// The toll, or as much of it as there is.
    pub(crate) fn door_takes(&mut self) {
        let p = &mut self.player;
        let pays = self.toll.smaller(p.gems);
        p.gems -= pays;
        p.owed = self.toll - pays;
    }
    /// On a new floor: its door asks for what is owed as well, and somebody has been told.
    pub(crate) fn slate_follows(&mut self) {
        self.ground_forgives();
        self.slate_hears(self.player.owed);
    }
    /// The new door hears what was owed by whoever opened the stair.
    pub(crate) fn slate_hears(&mut self, owed: i32) {
        if owed == 0 || self.floor.toll == 0 { return; }
        self.toll += owed;
        self.alarm = (self.alarm + owed as f32 * OWED_ROUSES).smaller(crate::tuning::ALARM_MAX);
        self.say(format!("What you owe came down ahead of you. The door here asks {} gems.", self.toll));
    }
    /// Out in the light, it is paid.
    pub(crate) fn slate_settles(&mut self) {
        let p = &mut self.player;
        let pays = p.owed.smaller(p.gems);
        (p.gems, p.owed) = (p.gems - pays, p.owed - pays);
    }

    pub(crate) fn powder_says(&self, p: Powder) -> (String, bool) {
        let gems = self.player.gems;
        (match p {
            Powder::Sells => format!("Another bomb, from under the counter ({BOMB_PRICE} gems)"),
            Powder::Lies => "He lets nobody owe him while there is a bomb lying loose on this floor".into(),
            Powder::Waits(by) => format!("He has another bomb, for {BOMB_PRICE} gems. You are {by} short, and there are more on this floor"),
            Powder::Trusts(by) if gems > 0 => format!("A bomb for the Keeper: the {gems} you have, and you owe {by}. The floor will hear of it"),
            Powder::Trusts(by) => format!("A bomb for the Keeper, and you owe {by}. The floor will hear of it"),
        }, p.ready())
    }
    pub(crate) fn powder_sold(&mut self) {
        if self.satchel_full() { return; }
        let pays = BOMB_PRICE.smaller(self.player.gems);
        let owes = BOMB_PRICE - pays;
        if let Some(i) = self.bomb_stand() { self.floor.things[i].on = true; }
        self.spend(pays);
        self.player.owed += owes;
        self.toll += owes;
        if owes > 0 { self.rouse(owes as f32 * OWED_ROUSES); }
        self.give(Item::Bomb);
        self.say(if owes > 0 { "\u{201c}The door will want it back.\u{201d}" } else { "\u{201c}The last one was for practice, then.\u{201d}" });
    }
}
impl Mob {
    /// A thief's hand opens. Says whether there was a gem in it: whoever is running off with one has it, and so has whoever was
    /// stopped on the way.
    pub(crate) fn lets_go(&mut self) -> bool { std::mem::take(&mut self.flag) || self.mode == Mode::Carry }
}
impl Powder {
    pub fn ready(self) -> bool { matches!(self, Powder::Sells | Powder::Trusts(_)) }
}
