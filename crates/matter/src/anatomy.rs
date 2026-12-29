//! What a creature needs its parts for. Each thing it can do hangs on some zones of its body; the rules ask what it can
//! still do, never which piece is missing.

use crate::{Figure, Stuff, Zone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Can { See, /// How well it gets about: 1 whole, half on one leg, nothing without any.
    Walk, /// To hold a thing, and to pick it up again.
    Grip, /// To hit with what it was made to hit with.
    Strike, Fly, /// To hit with a bare hand, either one.
    Claw, /// To say anything at all: it takes a jaw.
    Talk }
impl Can { pub const ALL: [Can; 7] = [Can::See, Can::Walk, Can::Grip, Can::Strike, Can::Fly, Can::Claw, Can::Talk];
    pub fn name(self) -> &'static str { match self { Can::See => "see", Can::Walk => "walk", Can::Grip => "grip", Can::Strike => "strike", Can::Fly => "fly", Can::Claw => "claw", Can::Talk => "talk" } } }

/// It can do `can` as well as the mean of these zones is there: not at all at `none` of them or less, fully from `full`.
#[derive(Clone, Copy, Debug)]
pub struct Organ { pub can: Can, pub of: &'static [Zone], pub none: f32, pub full: f32 }

pub struct Anatomy { pub organs: &'static [Organ], /// What runs out of it where it is cut.
    pub bleeds: Option<Stuff>, /// Its plates hang on straps: one that has lost more than this much of itself comes off whole. 0 if they do not.
    pub straps: f32,
    /// All of it is as hard as what it is made of, and not only what it wears.
    pub hard: bool,
    /// It fits loose grains of this into where a limb was.
    pub mends: Option<Stuff>,
    /// It goes by what runs in it: so many drops when full. The fewer are left the slower it is, and the cold makes them thick.
    pub runs_on: f32,
    /// Seconds a charge stops its works for.
    pub shorts: f32,
    /// It is made of whatever it has last crossed: what runs in it is what it is.
    pub drinks: bool,
    /// What runs in it is what it is made of, and goes hard wherever `MEETINGS` says so: it is stiff there until it is hot again.
    pub sets: bool,
    /// It grows plates, of what its plates are made of, out of loose ether.
    pub plates: bool,
    /// It stands where it stands. This grows out from it, and it feels and holds whoever is in that.
    pub roots: Option<Stuff>,
    /// Asleep, it is one of these to look at.
    pub shams: Option<Figure>,
    /// Its grains are its body: a blow takes them off where it lands, and it is less by them. What has this not is all one piece.
    pub apart: bool,
    /// What it loses it has lost: no loose grain climbs onto it.
    pub sheds: bool,
    /// What fire there is in it is its own, and it takes no other.
    pub fired: bool,
    /// Zones a creature must keep to live, besides the heart that holds its grains together.
    pub vitals: &'static [Zone] }
/// Nothing out of the ordinary.
const PLAIN: Anatomy = Anatomy { organs: &[], bleeds: None, straps: 0., hard: false, mends: None, runs_on: 0., shorts: 0., drinks: false, sets: false, plates: false, roots: None, shams: None, apart: false, sheds: false, fired: false, vitals: &[] };
/// The same of one that comes apart.
const BODY: Anatomy = Anatomy { apart: true, ..PLAIN };

const fn organ(can: Can, of: &'static [Zone], none: f32, full: f32) -> Organ { Organ { can, of, none, full } }
const LIVING: &[Zone] = &[Zone::Head, Zone::Torso];
const EYES: Organ = organ(Can::See, &[Zone::Head], 0.25, 0.7);
const JAW: Organ = organ(Can::Talk, &[Zone::Head], 0.4, 0.7);
const LEGS: Organ = organ(Can::Walk, &[Zone::LegL, Zone::LegR], 0., 0.8);
const HAND: Organ = organ(Can::Grip, &[Zone::ArmR], 0.3, 0.8);
const LEFT_HAND: Organ = organ(Can::Grip, &[Zone::ArmL], HAND.none, HAND.full);
const ARMS: Organ = organ(Can::Claw, &[Zone::ArmL, Zone::ArmR], 0.3, 0.8);
const TOOL: Organ = organ(Can::Strike, &[Zone::Held], 0.25, 0.7);
const FISTS: Organ = organ(Can::Strike, &[Zone::ArmL, Zone::ArmR], 0.3, 0.8);
/// It bites with all of its head, and has nothing else to hit with.
const JAWS: Organ = organ(Can::Strike, &[Zone::Head], 0.3, 0.8);
const SNAPS: Organ = organ(Can::Claw, &[Zone::Head], 0.3, 0.8);

pub fn anatomy(f: Figure) -> &'static Anatomy {
    use Figure::*;
    if let Some(s) = crate::sheet::of(f) { return &s.anatomy; }
    match f {
        Bonehand | Ironhand => const { &Anatomy { organs: &[EYES, LEGS, HAND, TOOL, ARMS, JAW], bleeds: Some(Stuff::Tallow), straps: 0., ..BODY } },
        Warden => const { &Anatomy { organs: &[EYES, LEGS, HAND, TOOL], bleeds: Some(Stuff::Slag), straps: 0.25, fired: true, ..BODY } },
        Husk => const { &Anatomy { organs: &[EYES, LEGS, HAND, TOOL, ARMS], bleeds: None, straps: 0., ..BODY } },
        Cutpurse => const { &Anatomy { organs: &[EYES, LEGS, HAND], bleeds: Some(Stuff::Blood), vitals: LIVING, ..BODY } },
        Harrier => const { &Anatomy { organs: &[EYES, organ(Can::Fly, &[Zone::ArmL, Zone::ArmR], 0.2, 0.7)], bleeds: Some(Stuff::Bile), straps: 0., ..BODY } },
        Rat | Stoat => const { &Anatomy { organs: &[], bleeds: Some(Stuff::Blood), straps: 0., ..BODY } },
        Louse => const { &Anatomy { bleeds: Some(Stuff::Venom), ..BODY } },
        // Its sight is in the crown and its reach in the shoulders: see `bulky`.
        Crown => const { &Anatomy { organs: &[EYES, organ(Can::Claw, &[Zone::ArmL, Zone::ArmR], 0., 0.6)], bleeds: Some(Stuff::Slag), straps: 0.3, sheds: true, fired: true, ..BODY } },
        Golem => const { &Anatomy { organs: &[EYES, LEGS, FISTS], hard: true, mends: Some(Stuff::Stone), ..BODY } },
        Clockwork => const { &Anatomy { organs: &[EYES, LEGS, HAND, TOOL, ARMS], bleeds: Some(Stuff::Oil), runs_on: 220., shorts: 3.5, ..BODY } },
        Slime => const { &Anatomy { organs: &[EYES], bleeds: Some(Stuff::Water), drinks: true, ..BODY } },
        Gob => const { &Anatomy { organs: &[], bleeds: Some(Stuff::Water), drinks: true, ..BODY } },
        Lamplighter => const { &Anatomy { organs: &[EYES, LEGS, LEFT_HAND, JAW], bleeds: Some(Stuff::Blood), sheds: true, vitals: LIVING, ..BODY } },
        Smith | Watcher | Outfitter => const { &Anatomy { organs: &[EYES, LEGS, HAND, JAW], bleeds: Some(Stuff::Blood), sheds: true, vitals: LIVING, ..BODY } },
        Cinder => const { &Anatomy { organs: &[EYES, LEGS, FISTS], bleeds: Some(Stuff::Slag), sets: true, ..BODY } },
        Prism => const { &Anatomy { organs: &[EYES, LEGS, FISTS], plates: true, ..BODY } },
        Briar => const { &Anatomy { organs: &[EYES, FISTS], roots: Some(Stuff::Creeper), ..BODY } },
        Mimic => const { &Anatomy { organs: &[EYES, LEGS, JAWS, SNAPS], bleeds: Some(Stuff::Blood), mends: Some(Stuff::Wood), shams: Some(Figure::Crate), ..BODY } },
        Olm | Chiton => const { &BODY },
        // All of it is one lump round the heart, head and legs and all.
        Toad => const { &Anatomy { bleeds: Some(Stuff::Blood), vitals: &[Zone::Torso], ..BODY } },
        _ => const { &PLAIN },
    }
}

/// The places of a figure that are its gland, in order: grains of what runs in it, in a body that is not made of that
/// and does not go by it: what a clockwork runs on is in every joint it has.
pub fn gland(f: Figure) -> &'static [u16] {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Vec<u16>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    if crate::sheet::of(f).is_some() { return &[]; }
    let a = anatomy(f);
    let Some(of) = a.bleeds.filter(|_| !a.sets && !a.drinks && a.runs_on == 0. && !bulky(f)) else { return &[] };
    ALL[f as usize].get_or_init(|| crate::plan(f).slots.iter().enumerate().filter(|(_, s)| s.stuff == of && !s.worn).map(|(i, _)| i as u16).collect())
}

/// Whether it has anything at all to do it with. One that has not is not for that reason unable: ask `able`.
pub fn has(f: Figure, can: Can) -> bool { anatomy(f).organs.iter().any(|o| o.can == can) }
/// Whether what it strikes with is in its hand, and not the hand itself.
pub fn wields(f: Figure) -> bool { anatomy(f).organs.iter().any(|o| o.can == Can::Strike && o.of.contains(&Zone::Held)) }

/// How far round it whatever can freeze does; 0 for nearly all of them.
pub fn chills(f: Figure) -> f32 { if let Some(c) = crate::sheet::of(f).and_then(|s| s.chills) { return c; } match crate::sheet::like(f) { Figure::Wisp => 1.4, Figure::Reaper => 1.1, _ => 0. } }

/// So big that a blow bites where it lands and goes no further, and all of it costs a blow what its stuff costs. What such a
/// one wears is part of how it works: a plate comes away whole, the arm that hung from it comes with it, and what was under
/// any other can do nothing without it.
pub fn bulky(f: Figure) -> bool { f == Figure::Crown }

/// How well something can be done, from the share of each zone that is still there.
pub fn able(f: Figure, can: Can, share: impl Fn(Zone) -> f32) -> f32 {
    let Some(o) = anatomy(f).organs.iter().find(|o| o.can == can) else { return 1. };
    // Each by itself: a whole left leg does not make up for a right one.
    o.of.iter().map(|z| ((share(*z) - o.none) / (o.full - o.none)).clamp(0., 1.)).sum::<f32>() / o.of.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan;

    #[test]
    fn what_an_ability_hangs_on_is_there() {
        for &f in Figure::ALL {
            for o in anatomy(f).organs {
                for z in o.of { assert!(plan(f).slots.iter().any(|s| s.zone == *z), "{f:?} is to {:?} with a {z:?} it has not got", o.can); }
                assert!(o.none < o.full);
                assert_eq!(able(f, o.can, |_| 1.), 1.);
                assert_eq!(able(f, o.can, |_| 0.), 0.);
            }
            for z in anatomy(f).vitals {
                assert!(plan(f).slots.iter().any(|s| s.zone == *z && !s.worn), "{f:?} has no body under its {z:?}");
            }
            if let Some(s) = anatomy(f).bleeds { assert!(s.row().flow.is_some(), "{f:?} bleeds {s:?}, which does not run"); }
        }
        assert_eq!(able(Figure::Bonehand, Can::Walk, |z| if z == Zone::LegL { 0. } else { 1. }), 0.5);
    }
}
