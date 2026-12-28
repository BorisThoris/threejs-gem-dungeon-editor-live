//! The laws beside the rows that were written by hand. Every pair is asked both ways round.

use gem_matter::{Meet, Stuff, trial};
use gem_matter::bank::meet;
use gem_matter::laws::{self, LATE, Law, law, now, why};

fn pairs() -> impl Iterator<Item = (Stuff, Stuff)> { Stuff::ALL.into_iter().flat_map(|a| Stuff::ALL.into_iter().map(move |b| (a, b))) }

#[test]
fn the_laws_give_every_meeting_the_bank_has_and_no_other() {
    let wrong: Vec<String> = pairs().filter(|&(a, b)| now(a, b) != meet(a, b)).map(|(a, b)| format!("{a:?} and {b:?}: the bank has {:?}, and the laws {:?} by {:?}", meet(a, b), now(a, b), why(a, b))).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn what_the_laws_would_add_is_on_the_list_and_nothing_on_it_is_there_already() {
    // Told once each, from the side of whoever does it.
    let adds: Vec<_> = pairs().filter(|&(a, b)| law(a, b).is_some_and(|l| l.1) && meet(a, b).is_none()).collect();
    let unlisted: Vec<_> = adds.iter().filter(|p| !LATE.contains(p)).collect();
    assert!(unlisted.is_empty(), "the laws have these as well: write a row for each in the bank, or put it in LATE: {unlisted:?}");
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
