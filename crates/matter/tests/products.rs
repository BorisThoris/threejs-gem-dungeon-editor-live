//! What comes of a stuff when something else has been at it: baked, wetted, chilled, eaten or worn small. None of it may be a well.

use gem_matter::bank::{MEETINGS, crumbles, eats, rests};
use gem_matter::{Meet, Stuff};

/// Everything one stuff can turn into, in one step.
fn turns(s: Stuff) -> Vec<Stuff> {
    let w = s.row().warmth;
    let met = MEETINGS.iter().filter(|m| m.0 == s).filter_map(|m| match m.2 { Meet::Set(into) | Meet::Slake(into) => Some(into), _ => None });
    [w.bakes.map(|b| b.2), w.melts.map(|m| m.1), w.freezes.map(|f| f.1), crumbles(s), s.kin().eaten.map(|e| e.0)].into_iter().flatten().chain(met).collect()
}
/// And in any number of them.
fn ends(s: Stuff) -> Vec<Stuff> {
    let (mut all, mut k) = (turns(s), 0);
    while k < all.len() { for o in turns(all[k]) { if !all.contains(&o) { all.push(o); } } k += 1; }
    all
}

#[test]
fn what_is_left_is_never_more_than_what_went() {
    let mut n = 0;
    for s in Stuff::ALL { if let Some((into, share)) = s.kin().eaten {
        n += 1;
        assert!(share > 0. && share < 1. && into != s, "{s:?} leaves {share} of {into:?}");
        // It lies in the heap that it was, and whatever ate the one leaves the other.
        assert!(rests(into).is_some(), "{into:?} does not heap");
        let eaters: Vec<Stuff> = Stuff::ALL.into_iter().filter(|o| eats(*o, s)).collect();
        assert!(!eaters.is_empty() && eaters.iter().all(|o| !eats(*o, into)), "{s:?} by {eaters:?}");
    } }
    assert!(n > 0);
}

#[test]
fn no_ring_of_products_comes_back_to_where_it_began() {
    for s in Stuff::ALL { if let Some((into, _)) = s.kin().eaten { assert!(!ends(into).contains(&s), "{s:?} would be had back from {into:?}: {:?}", ends(into)); } }
    // The search finds a ring where there is one: lime is burnt, and slaked again.
    assert!(ends(Stuff::Lime).contains(&Stuff::Lime));
}
