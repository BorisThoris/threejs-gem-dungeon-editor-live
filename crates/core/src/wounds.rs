//! What a blow, the cold, a fire or a poison leaves on the player besides the heart it took. Everything that would hurt the
//! player goes through `struck` or `ails`, so there is one place that says how much of it bites, and one setting for it: the
//! dungeon does the same thing to everybody, and only the player's side of it is ever softened.

use crate::state::*;
use crate::tuning::DT;
use crate::tuning::wounds::*;
use gem_matter::Stuff;
use gem_matter::arms::Force;

/// What can be wrong with the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Ail { Bleed, Chill, Burn, /// The arm that holds the weapon is shaken.
    Arm, Leg, /// Given and taken away by whatever carries it: see `World::ails`.
    Poison }
impl Ail { pub const ALL: [Ail; 6] = [Ail::Bleed, Ail::Chill, Ail::Burn, Ail::Arm, Ail::Leg, Ail::Poison]; }

/// How much of it the player is to feel. It changes nothing for anybody else.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Bites { Off, #[default] Light, Full }

/// What hits the player: what kind of blow, of what stuff, and how high up.
#[derive(Clone, Copy, Debug)]
pub struct Strike { pub force: Force, pub stuff: Stuff, pub h: f32 }
impl Default for Strike { fn default() -> Strike { Strike { force: Force::BLUNT, stuff: Stuff::Stone, h: 1. } } }
impl Strike { pub fn of(force: Force, stuff: Stuff, h: f32) -> Strike { Strike { force, stuff, h } } }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wounds { much: [f32; Ail::ALL.len()], pub bites: Bites }
impl Wounds {
    /// How bad it is, 0 to 1.
    pub fn of(&self, a: Ail) -> f32 { self.much[a as usize] }
    pub(crate) fn audit(&self) -> Result<(), String> { if self.much.iter().all(|n| (0. ..=1.).contains(n)) { Ok(()) } else { Err(format!("wounds of {:?}", self.much)) } }
}

impl World {
    /// Something is the matter with the player from now on, or more so: `much` is a share of as bad as it gets. This is the way
    /// in for whatever poisons, chills or burns; what comes of it is decided here.
    pub(crate) fn ails(&mut self, a: Ail, much: f32) {
        let k = match self.player.wounds.bites { Bites::Off => return, Bites::Light => LIGHT, Bites::Full => 1. };
        if self.phase != Phase::Play || !(much > 0.) { return; }
        let had = self.player.wounds.of(a);
        let now = (had + much * k).min(1.);
        self.player.wounds.much[a as usize] = now;
        // Said when it begins and each time it is a good deal worse, not all the while something lasts.
        if (now * 4.).ceil() > (had * 4.).ceil() { self.events.push(Event { kind: Ev::Wound, x: self.player.x, y: self.player.y, h: 1., n: now, cells: a as u64, mob: None }); }
    }
    /// And less so. Says whether there was anything to ease.
    pub(crate) fn eases(&mut self, a: Ail, much: f32) -> bool {
        let had = self.player.wounds.of(a);
        if had <= 0. { return false; }
        let now = (had - much).max(0.);
        self.player.wounds.much[a as usize] = now;
        if now == 0. { self.events.push(Event { kind: Ev::Eased, x: self.player.x, y: self.player.y, h: 1., n: 0., cells: a as u64, mob: None }); }
        true
    }
    /// How open the player is to what is on a blade, in the water or underfoot, 0 to 1: it gets in where blood gets out.
    pub fn open_wound(&self) -> f32 { self.player.wounds.of(Ail::Bleed) }
    /// The setting. The shell says it before it steps.
    pub fn set_bites(&mut self, b: Bites) { if self.player.wounds.bites != b { self.player.wounds = Wounds { bites: b, ..if b == Bites::Off { Wounds::default() } else { self.player.wounds } }; } }

    /// A blow that got through to the player, having taken `n` hearts: what it leaves behind.
    pub(crate) fn wounded(&mut self, s: &Strike, n: i32, _fx: f32, _fy: f32) {
        // Iron that stopped the blow stopped what is sharp about it, and not the weight.
        if n > 0 { self.ails(Ail::Bleed, s.force.edge + s.force.point); }
        self.ails(if s.h < 0.5 { Ail::Leg } else { Ail::Arm }, s.force.blunt);
    }
    /// All of it wears off by itself, in time.
    pub(crate) fn wounds_step(&mut self) { for a in Ail::ALL { if self.player.wounds.of(a) > 0. { self.eases(a, DT / LASTS[a as usize]); } } }
}
