//! What there is to know. A belief is a fact as somebody last noticed it, when that was, and by which sense: it may be old,
//! and it may by now be wrong. That is how one of them comes to send the other behind a barrel where nobody is.

use gem_core::life::senses::Sense;

/// Everybody who has words. The rest have noises.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Who { Nine, Four, Shopkeeper, Orra, Pell, Courier }
impl Who {
    pub const ALL: [Who; 6] = [Who::Nine, Who::Four, Who::Shopkeeper, Who::Orra, Who::Pell, Who::Courier];
    pub fn name(self) -> &'static str { match self { Who::Nine => "Nine", Who::Four => "Four", Who::Shopkeeper => "Shopkeeper", Who::Orra => "Orra", Who::Pell => "Pell", Who::Courier => "Courier" } }
    /// What they are like and what they want. A rule asks for these and never for a name.
    pub fn traits(self) -> &'static [&'static str] {
        match self {
            Who::Nine => &["dead", "leads", "counts"], Who::Four => &["dead", "frets", "literal"], Who::Shopkeeper => &["trades", "exact", "a_sale"],
            Who::Orra => &["above", "mends"], Who::Pell => &["shut", "flatters", "out"], Who::Courier => &["delver", "hurries"],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Val { No, Yes, N(i32), W(&'static str) }
impl Val {
    pub fn holds(self) -> bool { !matches!(self, Val::No | Val::N(0) | Val::W("")) }
    pub fn number(self) -> Option<i32> { match self { Val::N(n) => Some(n), _ => None } }
}
impl From<bool> for Val { fn from(b: bool) -> Val { if b { Val::Yes } else { Val::No } } }
impl From<i32> for Val { fn from(n: i32) -> Val { Val::N(n) } }
impl From<&'static str> for Val { fn from(w: &'static str) -> Val { Val::W(w) } }

macro_rules! facts { ($($(#[$m:meta])* $id:ident $name:literal,)*) => {
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Fact { $($(#[$m])* $id,)* }
    impl Fact {
        pub const ALL: &'static [Fact] = &[$(Fact::$id,)*];
        /// As the rows write it.
        pub fn name(self) -> &'static str { match self { $(Fact::$id => $name,)* } }
        pub fn of(name: &str) -> Option<Fact> { Fact::ALL.iter().copied().find(|f| f.name() == name) }
    }
} }
facts! {
    /// What the player is by: the nearest thing with a name. `you`: right behind the other one.
    YouAt "you.at", YouStep "you.step", YouLamp "you.lamp", YouWet "you.wet", YouBurning "you.burning", YouBleeding "you.bleeding", YouGems "you.gems", YouWeapon "you.weapon",
    YouEmpty "you.empty", YouHearts "you.hearts", YouPlates "you.plates", YouEdge "you.edge", YouIron "you.iron", YouFire "you.fire", YouLowered "you.lowered", YouSeen "you.seen", YouNoise "you.noise",
    /// Of an earlier run.
    YouDied "you.died", YouFloors "you.floors", YouRuns "you.runs", YouTook "you.took", YouSpared "you.spared",
    MeArms "me.arms", MeLegs "me.legs", MeArmOf "me.arm_of", MeBurning "me.burning", MeWet "me.wet", MeAlone "me.alone", MeDown "me.down", MeShut "me.shut",
    FriendGone "friend.gone", FriendFell "friend.fell", FriendBurning "friend.burning", FriendArms "friend.arms", FriendUnarmed "friend.unarmed", WardenNear "warden.near", WardenKnocks "warden.knocks",
    HereWall "here.wall", HereFloor "here.floor", HereSmells "here.smells", HereWater "here.water", HereGroans "here.groans", GoodsCracked "goods.cracked",
    /// The last word heard of somebody who was cut off.
    LineCut "line.cut",
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Belief { pub val: Val, pub at: f64, pub by: Sense }

/// How they are, worked out from what they believe and never set.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Mood { Easy, Uneasy, Afraid, Hurt }

/// Somebody who could speak, and what they believe.
#[derive(Clone, Debug)]
pub struct Speaker { pub who: Who, pub knows: [Option<Belief>; Fact::ALL.len()] }
impl Speaker {
    pub fn new(who: Who) -> Speaker { Speaker { who, knows: [None; Fact::ALL.len()] } }
    pub fn is(&self, what: &str) -> bool { self.who.traits().contains(&what) }
    pub fn belief(&self, f: Fact) -> Option<Belief> { self.knows[f as usize] }
    pub fn val(&self, f: Fact) -> Option<Val> { self.belief(f).map(|b| b.val) }
    pub fn holds(&self, f: Fact) -> bool { self.val(f).is_some_and(Val::holds) }
    pub fn learns(&mut self, f: Fact, val: Val, at: f64, by: Sense) { self.knows[f as usize] = Some(Belief { val, at, by }); }
    pub fn forgets(&mut self, f: Fact) { self.knows[f as usize] = None; }
    /// Hurt when it is their own body; afraid when the Warden is near, or they are alone, or the other one burns.
    pub fn mood(&self) -> Mood {
        let n = |f| self.val(f).and_then(Val::number);
        if self.holds(Fact::MeBurning) || n(Fact::MeArms).is_some_and(|a| a < 2) || n(Fact::MeLegs) == Some(0) { return Mood::Hurt; }
        if self.holds(Fact::WardenNear) || self.holds(Fact::MeAlone) || self.holds(Fact::FriendBurning) { return Mood::Afraid; }
        if self.holds(Fact::YouAt) || self.holds(Fact::YouStep) { Mood::Uneasy } else { Mood::Easy }
    }
}
