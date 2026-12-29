//! Coffers: that they stand where somebody would have put them and in nobody's way, that every way in works and costs what it
//! should, and that what is lost in one could be heard beforehand.

use gem_core::data::{Family, Weapon};
use gem_core::hoard::{Case, Kind, Whose, kind};
use gem_core::map::*;
use gem_core::secrets::What;
use gem_core::*;
use gem_matter::Stuff;

const SEEDS: u32 = 120;
fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn worlds(n: u32) -> impl Iterator<Item = World> { gem_asked::seeds(n).flat_map(|s| (1..=tuning::FLOORS).map(move |d| World::lab_on(Floor::generate(seed(s), d, Default::default())))) }
fn count(w: &World, k: ThingKind) -> usize { w.floor.things.iter().filter(|t| !t.gone && t.kind == k).count() }
fn is(i: Item) -> What { What::Item(i as i32) }

const AT: (f32, f32) = (9.5, 7.5);
/// The lab with one coffer in it and somebody in front of it, who carries nothing.
fn before(whose: Whose, holds: Vec<What>) -> (World, usize) {
    let mut w = World::lab(1);
    w.mobs.clear();
    w.floor.things.iter_mut().filter(|t| (t.x - AT.0).hypot(t.y - AT.1) < 2.5).for_each(|t| t.gone = true);
    let i = w.lab_coffer(whose, holds, AT.0, AT.1);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (AT.0, AT.1 + 1.1, AT.0, AT.1 + 1.1, -std::f32::consts::FRAC_PI_2);
    p.items.clear();
    (w, i)
}
/// Looking at the lock, or level over it.
fn low(w: &World) -> f32 { ((0.29 - tuning::EYE_H) / (w.player.y - AT.1 - 0.27)).atan() }
fn go(w: &mut World, i: Input, s: f32) {
    let aim = Some(w.player.face);
    for k in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&if k == 0 { Input { aim, ..i } } else { Input { aim, pitch: i.pitch, ..Default::default() } }); w.audit().unwrap(); }
}
fn hit(w: &mut World, pitch: f32) { go(w, Input { attack: true, pitch, ..Default::default() }, 1.6); }
fn use_it(w: &mut World) { go(w, Input { use_: true, ..Default::default() }, 0.3); }
/// How far down whoever stands there looks to strike the lid, over the lock.
fn lid(w: &World) -> f32 { ((0.43 - tuning::EYE_H) / (w.player.y - AT.1)).atan() }
fn open(w: &World, i: usize) -> bool { w.floor.things[i].on }

#[test]
fn they_stand_where_somebody_put_them_and_there_are_few() {
    let (mut n, mut all, mut gems, mut by) = (0, 0, 0, [0; 5]);
    for w in worlds(SEEDS) {
        let (d, at) = (w.depth as usize - 1, format!("seed {} depth {}", w.seed, w.depth));
        n += 1;
        all += w.hoard.len();
        assert!(w.hoard.len() <= tuning::hoard::MOST[d], "{at}");
        let g = w.hoard.iter().flat_map(|c| &c.holds).filter(|h| **h == What::Gem).count();
        assert!(g <= tuning::hoard::GEMS, "{at}");
        gems += g;
        let reach = w.floor.reachable(false);
        for c in &w.hoard {
            by[c.whose as usize] += 1;
            let t = &w.floor.things[c.thing];
            assert!(t.kind == ThingKind::Coffer && !t.on && t.solid && Case::of(t) == c.whose.case(), "{at}");
            // It can be stood in front of, and has its back to a wall.
            let o = t.out();
            assert!(reach[w.floor.idx(t.x + o.0, t.y + o.1)] && !w.floor.tile(t.x - o.0, t.y - o.1).open(), "{at}");
            assert!(c.holds.len() >= 2 && c.holds.iter().all(|h| !matches!(h, What::Item(k) if Item::from_index(*k as usize).unwrap().info().cruel)), "{at}");
            assert!(!w.secrets.hollows.iter().any(|h| (h.crack().0 - t.x).hypot(h.crack().1 - t.y) < 1.), "{at}: in front of a crack");
            assert!(!w.secrets.mouth.is_some_and(|m| (m.lip().0 - t.x).hypot(m.lip().1 - t.y) < 1.5), "{at}: in front of a mouth");
            if c.whose == Whose::Thief { assert!(w.grains.iter().any(|g| g.stuff == Stuff::Gold), "{at}: nothing was dropped"); }
        }
    }
    println!("of {n} floors: {all} coffers, {by:?}; gems {gems}");
    if gem_asked::all("how many there are of all the seeds") { assert!(by.iter().all(|k| *k > n / 40), "{by:?}"); }
    if gem_asked::all("how many there are of all the seeds") { assert!(all > n / 2 && gems < n * 6 / 10, "{all} {gems} of {n}"); }
}

#[test]
fn the_same_floor_has_the_same_ones() {
    let of = |s| { let w = World::lab_on(Floor::generate(seed(s), 2, Default::default())); w.hoard.iter().map(|c| (c.thing, c.whose, c.holds.clone())).collect::<Vec<_>>() };
    for s in 0..12 { assert_eq!(of(s), of(s)); }
}

#[test]
fn a_key_opens_one_and_the_vault_is_spoken_for() {
    let (mut w, i) = before(Whose::Pedlar, vec![is(Item::Healing), What::Gem]);
    go(&mut w, Input::default(), 0.1);
    let p = w.prompt.clone().expect("it says something");
    assert!(!p.ok && p.text.starts_with("Locked"), "{}", p.text);
    use_it(&mut w);
    assert!(!open(&w, i));
    w.player.keys = 1;
    w.floor.doors.push(Door { locked: true, ..World::new(3, Delver::ALL[0]).floor.doors[0].clone() });
    go(&mut w, Input::default(), 0.1);
    assert!(w.prompt.as_ref().unwrap().text.contains("vault"), "{}", w.prompt.as_ref().unwrap().text);
    w.floor.doors.clear();
    use_it(&mut w);
    assert!(open(&w, i) && w.player.keys == 0);
    // One at a time, and each of them once.
    let gems = w.player.gems;
    for _ in 0..4 { use_it(&mut w); }
    assert_eq!((w.player.items.clone(), w.player.gems), (vec![Item::Healing], gems + 1));
    assert!(w.prompt.is_none());
    // Broken afterwards there is nothing in it.
    let had = w.floor.things.len();
    w.lab_break(i);
    go(&mut w, Input::default(), 0.2);
    assert_eq!(w.floor.things.len(), had);
}

#[test]
fn a_full_satchel_leaves_things_where_they_are() {
    let (mut w, i) = before(Whose::Dead, vec![is(Item::Mapping), What::Gem]);
    w.player.items = vec![Item::Rattle; w.player.slots];
    let gems = w.player.gems;
    for _ in 0..4 { use_it(&mut w); }
    assert!(open(&w, i) && w.player.gems == gems + 1);
    assert_eq!(w.hoard[0].holds, vec![is(Item::Mapping)]);
    assert!(!w.prompt.as_ref().unwrap().ok);
}

#[test]
fn a_wire_turns_a_lock_and_is_used_up() {
    let (mut w, i) = before(Whose::Watch, vec![What::Gem]);
    w.player.items = vec![Item::Snare];
    if !w.knows(Item::Snare) { w.player.known.push(Item::Snare); }
    use_it(&mut w);
    assert!(open(&w, i) && w.player.items.is_empty());
}

/// Every weapon, on oak and on iron: the lock alone, and nothing in it is the worse for it.
#[test]
fn the_lock_comes_off_and_all_is_whole() {
    for whose in [Whose::Pedlar, Whose::Watch] { for weapon in Weapon::MADE.iter().copied() {
        let (mut w, i) = before(whose, vec![is(Item::Healing), is(Item::Mapping)]);
        w.player.weapon = weapon;
        let pitch = low(&w);
        let mut n = 0;
        while !open(&w, i) && !w.floor.things[i].gone && n < 30 { w.player.charges = 9; hit(&mut w, pitch); n += 1; }
        println!("{whose:?} {weapon:?}: {n} blows at the lock, {}", if open(&w, i) { "open" } else if w.floor.things[i].gone { "broken" } else { "shut" });
        // Seven balls are not aimed at anything; what is for felling trees breaks oak.
        if weapon == Weapon::Sword || weapon == Weapon::Pistol { assert!(open(&w, i), "{whose:?} {weapon:?}"); assert_eq!(w.hoard[0].holds.len(), 2); }
    } }
}

#[test]
fn a_broken_box_breaks_glass_and_was_heard_to_hold_it() {
    let (mut w, i) = before(Whose::Pedlar, vec![is(Item::Healing), is(Item::Mapping), What::Gem]);
    let (drops, gems) = (count(&w, ThingKind::Drop), count(&w, ThingKind::Gem));
    let down = lid(&w);
    hit(&mut w, down);
    assert!(!w.floor.things[i].gone, "no time to hear anything");
    assert!(w.hoard[0].known && w.notice.contains("glass"), "{}", w.notice);
    let mut n = 1;
    while !w.floor.things[i].gone && n < 20 { let down = lid(&w); hit(&mut w, down); n += 1; }
    println!("{n} blows on the lid");
    assert!(w.floor.things[i].gone && w.hoard.is_empty());
    // Paper and stones come through it.
    assert_eq!((count(&w, ThingKind::Drop), count(&w, ThingKind::Gem)), (drops + 1, gems + 1));
}

#[test]
fn a_kick_tells_as_much_and_harms_nothing() {
    let (mut w, i) = before(Whose::Smith, vec![What::Charges(3)]);
    go(&mut w, Input { kick: true, ..Default::default() }, 0.6);
    assert!(w.hoard[0].known && w.notice.contains("powder"), "{}", w.notice);
    assert!(w.prop(i).is_none());
}

#[test]
fn fire_takes_oak_and_paper_and_not_iron() {
    for (whose, gone) in [(Whose::Thief, true), (Whose::Watch, false)] {
        let (mut w, i) = before(whose, vec![is(Item::Mapping), What::Gem]);
        let (drops, gems) = (count(&w, ThingKind::Drop), count(&w, ThingKind::Gem));
        w.player.y += 2.5;
        for _ in 0..12 { w.lab_light(AT.0, AT.1); go(&mut w, Input::default(), 4.); if w.floor.things[i].gone { break; } }
        assert_eq!(w.floor.things[i].gone, gone, "{whose:?}");
        assert_eq!((count(&w, ThingKind::Drop), count(&w, ThingKind::Gem)), (drops, gems + gone as usize), "{whose:?}");
    }
}

#[test]
fn hot_iron_that_is_drenched_is_brittle() {
    let blows = |drench: bool| {
        let (mut w, i) = before(Whose::Watch, vec![What::Gem]);
        if drench {
            let y = w.player.y;
            w.player.y += 2.5;
            for _ in 0..3 { w.lab_light(AT.0, AT.1); go(&mut w, Input::default(), 3.); }
            assert!(w.prop(i).is_some_and(|p| p.body.warm > 0), "it is not hot");
            for _ in 0..3 { w.lab_pour(Stuff::Water, AT.0, AT.1); go(&mut w, Input::default(), 0.3); }
            assert!(w.prop(i).unwrap().body.skin.iter().any(|s| s.frail > 0), "it is not brittle");
            w.player.y = y;
        }
        let pitch = low(&w);
        let mut n = 0;
        while !open(&w, i) && !w.floor.things[i].gone && n < 40 { hit(&mut w, pitch); n += 1; }
        n
    };
    let (cold, brittle) = (blows(false), blows(true));
    println!("{cold} blows cold, {brittle} brittle");
    assert!(brittle < cold);
}

#[test]
fn bile_eats_the_lock_and_no_bile_does_not() {
    for bile in [true, false] {
        let (mut w, i) = before(Whose::Smith, vec![is(Item::Healing)]);
        w.player.y += 2.;
        for _ in 0..8 { w.lab_pour(if bile { Stuff::Bile } else { Stuff::Water }, AT.0, AT.1 + 0.8); go(&mut w, Input::default(), 2.); }
        assert_eq!(open(&w, i), bile);
        if bile { assert_eq!(w.hoard[0].holds.len(), 1); }
    }
}

#[test]
fn a_bomb_breaks_any_of_them_and_powder_answers() {
    for whose in Whose::ALL {
        let (mut w, i) = before(whose, vec![is(Item::Bomb), is(Item::Healing), What::Gem]);
        let gems = count(&w, ThingKind::Gem);
        w.player.y += 3.;
        w.lab_bomb(AT.0 + 1., AT.1 + 1.);
        go(&mut w, Input::default(), 0.8);
        assert!(w.floor.things[i].gone, "{whose:?}");
        assert_eq!(count(&w, ThingKind::Gem), gems + 1);
        assert_eq!(count(&w, ThingKind::Bomb), 1, "it burns down where it can be seen");
    }
}

#[test]
fn what_can_be_lost_is_what_breaks_or_burns() {
    for i in Item::ALL.iter().copied() { assert_eq!(kind(is(i)), match i.info().family { Family::Potion => Kind::Glass, Family::Scroll => Kind::Paper, Family::Bomb => Kind::Powder, Family::Device | Family::Throw => Kind::Hard }); }
}
