//! The laws, what they fill `MEETINGS` with, and the rows that people wrote by hand. Every pair is asked both ways round.

use gem_matter::{Meet, Stuff, trial};
use gem_matter::bank::{MEETINGS, PLACED, carries, draws, fumes, grip, grip_wet, meet};
use gem_matter::laws::{self, LATE, Law, OWN, law, now, why};

fn pairs() -> impl Iterator<Item = (Stuff, Stuff)> { Stuff::ALL.into_iter().flat_map(|a| Stuff::ALL.into_iter().map(move |b| (a, b))) }

#[test]
fn the_laws_give_every_meeting_the_bank_has_and_no_other() {
    let wrong: Vec<String> = pairs().filter(|&(a, b)| now(a, b) != meet(a, b)).map(|(a, b)| format!("{a:?} and {b:?}: the bank has {:?}, and the laws {:?} by {:?}", meet(a, b), now(a, b), why(a, b))).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every row that was written by hand, in its order. The game does these whatever becomes of the laws.
const HELD: [(Stuff, Stuff, Meet); 93] = { use Stuff::*; [
    (Water, Ember, Meet::Quench), (Oil, Ember, Meet::Light), (Tallow, Ember, Meet::Light), (Slag, Water, Meet::Set(Stone)),
    (Slag, Blood, Meet::Set(Stone)), (Bile, Iron, Meet::Eat), (Iron, Water, Meet::Temper), (Ice, Ember, Meet::Melt),
    (Slag, Ice, Meet::Set(Stone)), (Creeper, Water, Meet::Feed), (Fungus, Blood, Meet::Feed), (Fungus, Tallow, Meet::Feed),
    (Fungus, Flesh, Meet::Feed), (Fungus, Bone, Meet::Feed), (Creeper, Ember, Meet::Light), (Fungus, Ember, Meet::Light),
    (Bile, Creeper, Meet::Eat), (Bile, Fungus, Meet::Eat), (Venom, Ember, Meet::Light), (Venom, Flesh, Meet::Sicken), (Balm, Flesh, Meet::Mend),
    (Balm, Venom, Meet::Cure), (Stone, Water, Meet::Temper), (Oil, Water, Meet::Float), (Tallow, Water, Meet::Float), (Oil, Blood, Meet::Float),
    (Bile, Water, Meet::Foul), (Blood, Water, Meet::Foul), (Venom, Water, Meet::Foul), (Venom, Blood, Meet::Foul), (Iron, Oil, Meet::Toughen),
    (Iron, Tallow, Meet::Toughen), (Damp, Ember, Meet::Flash), (Lightstone, Water, Meet::Temper), (Fungus, Wood, Meet::Feed),
    (Sap, Ember, Meet::Light), (Sand, Ember, Meet::Smother), (Gravel, Ember, Meet::Smother), (Earth, Ember, Meet::Smother),
    (Clay, Ember, Meet::Smother), (Quicklime, Ember, Meet::Smother), (Quicklime, Water, Meet::Slake(Lime)), (Quicklime, Blood, Meet::Slake(Lime)),
    (Quicksilver, Gold, Meet::Eat), (Water, Quicksilver, Meet::Float), (Blood, Quicksilver, Meet::Float), (Oil, Quicksilver, Meet::Float),
    (Tallow, Quicksilver, Meet::Float), (Coal, Ember, Meet::Light), (Bile, Limestone, Meet::Eat),
    // The ones from here on came after saves had stopped counting.
    (Leaf, Ember, Meet::Light), (Petal, Ember, Meet::Light), (Bark, Ember, Meet::Light), (Glimmer, Ember, Meet::Light), (Oil, Slag, Meet::Light),
    (Tallow, Slag, Meet::Light), (Creeper, Slag, Meet::Light), (Fungus, Slag, Meet::Light), (Leaf, Slag, Meet::Light), (Petal, Slag, Meet::Light),
    (Bark, Slag, Meet::Light), (Sap, Slag, Meet::Light), (Coal, Slag, Meet::Light), (Venom, Slag, Meet::Light), (Glimmer, Slag, Meet::Light),
    (Damp, Slag, Meet::Flash), (Brick, Water, Meet::Temper), (Lime, Water, Meet::Temper), (Flint, Water, Meet::Temper),
    (Sandstone, Water, Meet::Temper), (Slate, Water, Meet::Temper), (Granite, Water, Meet::Temper), (Fireglass, Water, Meet::Temper),
    (Oil, Bile, Meet::Float), (Oil, Venom, Meet::Float), (Oil, Balm, Meet::Float), (Tallow, Blood, Meet::Float), (Tallow, Bile, Meet::Float),
    (Tallow, Venom, Meet::Float), (Tallow, Balm, Meet::Float), (Bile, Quicksilver, Meet::Float), (Venom, Quicksilver, Meet::Float),
    (Balm, Quicksilver, Meet::Float), (Sap, Quicksilver, Meet::Float), (Bile, Blood, Meet::Foul), (Bile, Balm, Meet::Foul),
    (Blood, Balm, Meet::Foul), (Blood, Ember, Meet::Quench), (Bile, Ember, Meet::Quench), (Slag, Bile, Meet::Set(Stone)),
    (Quicklime, Bile, Meet::Slake(Lime)), (Limestone, Ember, Meet::Smother), (Bile, Lime, Meet::Eat),
] };

#[test]
fn the_fifty_that_were_written_by_hand_still_hold() {
    // Old saves know these by their places, and by what they do.
    assert_eq!((PLACED, &MEETINGS[..PLACED]), (50, &HELD[..50]));
    assert_eq!(MEETINGS[PLACED..HELD.len()], HELD[PLACED..]);
    // Among the stuffs of that time there is nothing more. What came later has its meetings by the laws, behind these.
    let more: Vec<_> = MEETINGS[HELD.len()..].iter().filter(|m| m.0 as usize <= Stuff::Petal as usize && m.1 as usize <= Stuff::Petal as usize).collect();
    assert!(more.is_empty(), "{more:?}");
}

#[test]
fn what_is_new_goes_behind_all_that_was_there() {
    let late = |m: &(Stuff, Stuff, Meet)| (m.0 as usize).max(m.1 as usize);
    assert!(MEETINGS[HELD.len()..].iter().map(late).is_sorted());
    for (i, m) in MEETINGS.iter().enumerate() { assert!(m.0 != m.1 && meet(m.0, m.1) == Some((m.2, true)) && MEETINGS[..i].iter().all(|o| (o.0, o.1) != (m.0, m.1) && (o.0, o.1) != (m.1, m.0)), "{m:?}"); }
}

/// A line that says what the laws say already hides the day when they no longer do.
#[test]
fn what_the_game_has_of_its_own_is_not_what_the_laws_say() {
    for (i, &(a, b, how)) in OWN.iter().enumerate() {
        assert!(a != b && law(a, b) != Some((how, true)), "{a:?} and {b:?}: the laws say {how:?} too");
        assert!(OWN[..i].iter().all(|o| (o.0, o.1) != (a, b) && (o.0, o.1) != (b, a)) && !LATE.contains(&(a, b)) && !LATE.contains(&(b, a)), "{a:?} and {b:?} are there twice");
    }
}

#[test]
fn what_carries_slips_and_draws_is_as_it_was() {
    use Stuff::*;
    // Of the stuffs there were, and of no other: a new one says so itself.
    let of = |is: &dyn Fn(Stuff) -> bool| Stuff::ALL[..=Petal as usize].iter().copied().filter(|s| is(*s)).collect::<Vec<_>>();
    assert_eq!(of(&carries), [Water, Blood, Bile, Venom, Balm, Quicksilver]);
    assert_eq!(of(&draws), [Iron]);
    let slips: Vec<_> = of(&|s| grip(s) != 1.).into_iter().map(|s| (s, grip(s))).collect();
    assert_eq!(slips, [(Oil, 0.16), (Tallow, 0.16), (Ice, 0.16), (Balm, 0.6), (Quicksilver, 0.5)]);
    assert_eq!((of(&|s| grip_wet(s) != grip(s)), grip_wet(Clay)), (vec![Clay], 0.5));
    let up: Vec<_> = of(&|s| fumes(s).is_some()).into_iter().map(|s| (s, fumes(s))).collect();
    assert_eq!(up, [(Venom, Some(Venom)), (Quicksilver, Some(Venom))]);
}

#[test]
fn what_the_laws_would_add_is_on_the_list_and_nothing_on_it_is_there_already() {
    // Told once each, from the side of whoever does it.
    let adds: Vec<_> = pairs().filter(|&(a, b)| law(a, b).is_some_and(|l| l.1) && meet(a, b).is_none()).collect();
    let unlisted: Vec<_> = adds.iter().filter(|p| !LATE.contains(p)).collect();
    assert!(unlisted.is_empty(), "the laws have these as well, and the game does not: put them in LATE: {unlisted:?}");
    let idle: Vec<_> = LATE.iter().enumerate().filter(|(i, p)| !adds.contains(p) || LATE[..*i].contains(p)).map(|(_, p)| p).collect();
    assert!(idle.is_empty(), "these are in LATE for nothing: the bank has them, no law gives them so, or they are there twice: {idle:?}");
}

#[test]
fn two_stuffs_have_one_reason_whichever_is_asked_first() {
    for (a, b) in pairs() {
        assert_eq!(law(a, b), law(b, a).map(|(m, first)| (m, !first)), "{a:?} and {b:?}");
        assert_eq!(why(a, b), why(b, a), "{a:?} and {b:?}");
    }
    // A law that has nothing to say in the game as it is explains nothing.
    for l in Law::ALL { assert!(pairs().any(|(a, b)| now(a, b).is_some() && why(a, b) == Some(l)), "{l:?}: {}", l.says()); }
}

/// Each question about one stuff, what it is tried on, and what has to come of that.
const ASKED: [(&str, fn(Stuff) -> bool, Stuff, Meet); 8] = [
    ("lights", laws::lights, Stuff::Ember, Meet::Light), ("douses", laws::douses, Stuff::Ember, Meet::Quench), ("smothers", laws::smothers, Stuff::Ember, Meet::Smother),
    ("cracks_in", laws::cracks_in, Stuff::Water, Meet::Temper), ("mixes_with_water", laws::mixes_with_water, Stuff::Water, Meet::Foul), ("floats_on", laws::floats_on, Stuff::Water, Meet::Float),
    ("lives_on_water", laws::lives_on_water, Stuff::Water, Meet::Feed), ("eats_metal", laws::eats_metal, Stuff::Iron, Meet::Eat),
];

#[test]
fn every_question_says_what_the_trial_on_water_fire_and_iron_said() {
    for (name, asks, on, how) in ASKED {
        for s in Stuff::ALL { assert_eq!(asks(s), meet(s, on) == Some((how, true)), "{name}: {s:?} on {on:?}"); }
        assert!(Stuff::ALL.into_iter().any(asks), "{name} is true of nothing");
    }
    // The numbers alone would have these burn, and in the game they do not yet.
    for &(s, on) in LATE { if on == Stuff::Ember { assert!(!laws::lights(s) && !laws::douses(s) && !laws::smothers(s), "{s:?}"); } }
}

#[test]
fn a_question_hears_what_the_lab_is_trying() {
    let _it = trial::read(trial::meeting(None, Stuff::Oil, Stuff::Ember, None));
    assert!(!laws::lights(Stuff::Oil) && laws::lights(Stuff::Tallow));
    { let _run = trial::read(None); assert!(laws::lights(Stuff::Oil), "a run reads the bank"); }
}

/// Slag is hotter than a fire, so there is nothing that takes fire from the one and not from the other.
#[test]
fn whatever_fire_lights_slag_lights() {
    let lit = |how: Option<(Meet, bool)>| matches!(how, Some((Meet::Light | Meet::Flash, true)));
    for s in Stuff::ALL {
        assert_eq!(law(s, Stuff::Slag).filter(|m| lit(Some(*m))), law(s, Stuff::Ember).filter(|m| lit(Some(*m))), "{s:?} by the laws");
        assert_eq!(lit(meet(s, Stuff::Slag)), lit(meet(s, Stuff::Ember)), "{s:?} in the game");
    }
    // What creatures are made of burns by its tinder, and has no row for it.
    for s in [Stuff::Bone, Stuff::Flesh, Stuff::Cloth, Stuff::Wood] { assert!(s.row().tinder > 0. && meet(s, Stuff::Ember).is_none(), "{s:?}"); }
    assert!([Stuff::Leaf, Stuff::Petal, Stuff::Bark, Stuff::Glimmer, Stuff::Oil, Stuff::Coal, Stuff::Damp].into_iter().all(|s| lit(meet(s, Stuff::Slag))));
}

#[test]
fn the_lighter_lies_on_the_heavier_and_never_the_other_way() {
    let weighs = |s: Stuff| s.kin().density.unwrap_or(s.weighs());
    for (a, b) in pairs() { if meet(a, b) == Some((Meet::Float, true)) { assert!(weighs(a) < weighs(b), "{a:?} on {b:?}"); } }
    let over = |b: Stuff| Stuff::ALL.into_iter().filter(|a| meet(*a, b) == Some((Meet::Float, true))).collect::<Vec<_>>();
    for b in [Stuff::Water, Stuff::Blood, Stuff::Bile, Stuff::Venom, Stuff::Balm] { assert_eq!(over(b), [Stuff::Oil, Stuff::Tallow], "on {b:?}"); }
    assert_eq!(over(Stuff::Quicksilver), [Stuff::Water, Stuff::Blood, Stuff::Oil, Stuff::Tallow, Stuff::Bile, Stuff::Venom, Stuff::Balm, Stuff::Sap]);
}

/// They are what a run is for.
#[test]
fn nothing_touches_gold_or_a_gem_that_did_not_before() {
    let does = |s: Stuff| Stuff::ALL.into_iter().filter(|o| meet(*o, s).is_some()).collect::<Vec<_>>();
    assert_eq!((does(Stuff::Gold), does(Stuff::Gem), does(Stuff::Lode)), (vec![Stuff::Quicksilver], vec![], vec![]));
}
