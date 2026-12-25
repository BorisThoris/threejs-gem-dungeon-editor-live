//! Records of two machines, put together.

use gem_core::home::{Fate, Gone, Home, Last};
use gem_core::{Records, merge};

/// Something in every place there is. Whoever adds a place to the records has to say here and in `merge` what becomes of it.
fn full() -> Records {
    let mut r = Records::from_text("rec1 runs=9 escapes=3 haul=17 deepest=4 fastest=321.5 gems=80 as=0,2 deeds=0,1,5 last=2 open=5 stuffs=oil,ember met=lamp_oil+ember told=a,b said=1f.2");
    use gem_core::appetite::Food;
    use gem_core::codex::{Done, Place, Trait};
    use gem_core::map::MobKind;
    use gem_matter::{Can, Stuff, bank::MEETINGS};
    r.odd.met = gem_core::odd::Odd::ALL[..1].to_vec();
    r.learnt.stuffs = vec![Stuff::Oil, Stuff::Ember];
    r.learnt.met = vec![(MEETINGS[0].0, MEETINGS[0].1)];
    r.learnt.still = vec![(Stuff::Oil, Stuff::Iron)];
    r.learnt.did = Stuff::ALL.into_iter().flat_map(|s| Trait::ALL.into_iter().map(move |t| (s, t))).filter(|(s, t)| t.of(*s)).take(1).collect();
    r.learnt.found = Place::all().take(1).map(|p| (Stuff::Oil, p)).collect();
    r.learnt.gods = gem_core::gods::God::ALL[..1].to_vec();
    r.learnt.beasts = vec![(MobKind::Warden, Done::ALL[0])];
    r.learnt.lost = vec![(MobKind::Warden, Can::ALL[0])];
    r.learnt.ate = vec![(MobKind::Rat, Food::Beast(MobKind::Rat))];
    r
}

#[test]
fn nothing_of_either_is_lost() {
    let (none, all) = (Records::default(), full());
    // `counted` is said of the run that lies on a machine, and stays with it.
    let words = |r: &Records| r.to_text().split(' ').filter_map(|w| w.split_once('=').map(|(a, b)| (a.to_string(), b.to_string()))).filter(|w| w.0 != "counted").collect::<Vec<_>>();
    for ((k, a), (_, b)) in words(&all).iter().zip(&words(&none)) { assert_ne!(a, b, "`full` has nothing for {k}"); }
    assert_eq!(words(&merge::records(&none, &none, &all)), words(&all), "theirs");
    assert_eq!(words(&merge::records(&none, &all, &none)), words(&all), "ours");
    assert_eq!(words(&merge::records(&all, &all, &all)), words(&all), "what both had already");
}

#[test]
fn whom_one_has_met_on_either_machine_one_has_met() {
    let (mut a, mut b) = (Home::default(), Home::default());
    (a.folk[0].met, a.folk[1].sore, b.folk[1].met, b.folk[1].sore) = (true, 1, true, 2);
    let h = merge::home(&a, &b);
    assert!(h.folk[0].met && h.folk[1].met && h.folk[1].sore == 2);
    assert_eq!((merge::home(&a, &a), merge::home(&Home::default(), &b)), (a, b));
}

#[test]
fn the_lost_of_both_machines_have_their_hooks() {
    let lost = |depth, who| Gone { end: Last { fate: Fate::Lost, depth, who }, by: None };
    let (mut a, mut b) = (Home::default(), Home::default());
    a.gone = (0..9).map(|n| lost(1 + n % 4, gem_core::Delver::ALL[n as usize / 4])).collect();
    b.gone = vec![lost(1, gem_core::Delver::ALL[4])];
    assert_eq!(merge::home(&Home::default(), &a).gone, a.gone);
    let h = merge::home(&b, &a).gone;
    assert!(h.len() == 9 && h[..8] == a.gone[1..] && h[8] == b.gone[0], "there are nine hooks, and the oldest gives way: {h:?}");
}
