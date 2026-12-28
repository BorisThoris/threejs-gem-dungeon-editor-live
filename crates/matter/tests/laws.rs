//! The laws beside the rows that were written by hand. Every pair is asked both ways round.

use gem_matter::Stuff;
use gem_matter::bank::meet;
use gem_matter::laws::{LATE, Law, law, now, why};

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
