//! The mark stays with one weapon. Ether and fuel leave only when their carrier does.
use gem_core::{World, Weapon, Input, make::Make, map::ThingKind, powers::{Carrier, Facet, Spell, Verb}};
use gem_core::tuning::runes::{INLAY_ETHER, INLAY_GRAINS};
use gem_matter::Stuff;

fn armed(w: &mut World, weapon: Weapon, n: u8) {
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    w.player.weapon = weapon;
    // What is struck with is of iron, which carries a mark; what shoots does not ask.
    let shoots = weapon.uses_shafts() || weapon.info().balls > 0;
    of(w, weapon, n, |m| shoots || m.material() == Stuff::Iron);
}
/// The first such weapon that a smith makes, with this mark.
fn of(w: &mut World, weapon: Weapon, n: u8, is: impl Fn(&Make) -> bool) {
    let mut m = (123..400).map(|k| Make::roll(k, 1, weapon)).find(|m| is(m)).expect("no smith makes one");
    m.set_enchant(n);
    w.player.loot.put(weapon, m);
}
/// The ether that one touch of water with the mark takes. None: the mark does nothing.
fn takes(w: &mut World) -> Option<f32> {
    w.lab_pour(Stuff::Water, 9.5, 6.5);
    let had = w.player.ether;
    w.rune_hit(9.5, 6.5).then_some(had - w.player.ether)
}
fn bay(weapon: Weapon, n: u8) -> World {
    let mut w = World::lab(7);
    w.mobs.clear();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face, p.ether, p.lamp_up) = (9.5, 8.5, 9.5, 8.5, -std::f32::consts::FRAC_PI_2, 60., false);
    p.loot.auto = true;
    armed(&mut w, weapon, n);
    w
}
fn balance(w: &World) -> (f32, u16, u8) {
    (w.player.ether, w.player.craft.store.of(Stuff::Gem), w.player.loot.get(w.player.weapon).unwrap().enchant())
}

#[test]
fn the_counter_checks_the_entire_price_before_cutting_anything() {
    let mut w = bay(Weapon::Sword, 0);
    let gems = w.player.gems;
    let mut away = w.clone();
    away.lab_store(Stuff::Gem, INLAY_GRAINS);
    let rich = balance(&away);
    away.enchant_work(100);
    assert_eq!(balance(&away), rich);
    w.lab_store(Stuff::Gem, INLAY_GRAINS - 1);
    let was = balance(&w);
    w.enchant_work(100);
    assert_eq!(balance(&w), was);
    w.floor.add_thing(ThingKind::Shopkeeper, 9.5, 7.5, 0);
    w.enchant_work(100);
    assert_eq!(balance(&w), was);
    w.lab_store(Stuff::Gem, 1);
    w.player.ether = INLAY_ETHER - 1.;
    w.enchant_work(100);
    assert_eq!(balance(&w), (INLAY_ETHER - 1., INLAY_GRAINS, 0));
    w.player.ether = INLAY_ETHER;
    w.enchant_work(100);
    assert_eq!(balance(&w), (0., 0, 1));
    assert_eq!(w.player.gems, gems);
    w.enchant_work(106);
    assert_eq!(balance(&w), (0., 0, 0));
}

#[test]
fn six_marks_quote_both_prices_and_a_repeat_costs_nothing() {
    let mut w = bay(Weapon::Spear, 0);
    w.floor.add_thing(ThingKind::Shopkeeper, 9.5, 7.5, 0);
    w.lab_store(Stuff::Gem, 6 * INLAY_GRAINS);
    for (i, verb) in Verb::ALL.into_iter().enumerate() {
        let n = 100 + i as u8;
        w.player.ether = 60.;
        let (_, _, title, detail, live) = w.enchant_choices().into_iter().find(|r| r.0 == n).unwrap();
        let impact = Spell { carrier: Carrier::Impact, first: verb, then: None, facet: Facet::Narrow };
        assert!(live && title.contains(&format!("{verb:?}")));
        assert!(detail.contains(&format!("{INLAY_GRAINS} gem grains")) && detail.contains(&format!("{} ether", impact.cost())));
        w.enchant_work(n);
        let paid = balance(&w);
        assert_eq!(paid, (60. - INLAY_ETHER, (5 - i as u16) * INLAY_GRAINS, i as u8 + 1));
        w.enchant_work(n);
        assert_eq!(balance(&w), paid);
    }
}

#[test]
fn a_sword_works_without_a_staff_only_on_material_contact() {
    let mut w = bay(Weapon::Sword, 1);
    assert!(!w.player.weapons.contains(&Weapon::Staff));
    assert!(!w.rune_hit(9.5, 6.5));
    assert_eq!(w.player.ether, 60.);
    w.lab_pour(Stuff::Water, 9.5, 6.5);
    w.enchant_work(107);
    assert!(!w.rune_hit(9.5, 6.5));
    w.enchant_work(107);
    w.player.arms.conserve = true;
    assert!(!w.rune_hit(9.5, 6.5));
    w.player.arms.conserve = false;
    armed(&mut w, Weapon::Pistol, 0);
    assert!(!w.rune_hit(9.5, 6.5));
    w.player.weapon = Weapon::Sword;
    assert!(w.rune_hit(9.5, 6.5));
    assert_eq!(balance(&w).0, 42.);
    assert!(w.pools.all_of(Stuff::Ice) > 0.);
}

#[test]
fn a_manual_rune_has_priority_for_one_shot_and_the_mark_survives() {
    let mut w = bay(Weapon::Bow, 1);
    w.player.craft.spell = Spell { carrier: Carrier::Impact, first: Verb::Thrust, then: None, facet: Facet::Narrow };
    assert!(w.cast_spell());
    let first = w.arm_shot().unwrap().unwrap();
    assert_eq!(first.verb, Verb::Thrust);
    assert_eq!(w.player.ether, 46.);
    assert!(!w.rune_armed());
    let second = w.arm_shot().unwrap().unwrap();
    assert_eq!(second.verb, Verb::Set);
    assert_eq!(w.player.ether, 28.);
    w.shot_rune(second, 9.5, 6.5);
    assert_eq!(w.player.ether, 28.);
    w.player.ether = 17.;
    assert!(w.arm_shot().unwrap().is_none());
    assert_eq!(w.player.ether, 17.);
}

#[test]
fn a_missing_spark_never_jams_the_bow_or_mints_a_flame() {
    let mut w = bay(Weapon::Bow, 4);
    w.fires.clear();
    assert!(w.arm_shot().unwrap().is_none());
    assert_eq!(w.player.ether, 60.);
    (w.player.lamp_up, w.player.oil) = (true, 20.);
    let shot = w.arm_shot().unwrap().unwrap();
    assert_eq!((w.player.ether, w.player.oil), (46., 19.));
    w.player.lamp_up = false;
    w.lab_pour(Stuff::Oil, 9.5, 6.5);
    w.shot_rune(shot, 9.5, 6.5);
    assert!(!w.fires.is_empty());
    assert_eq!((w.player.ether, w.player.oil), (46., 19.));
}

#[test]
fn powder_and_ether_do_not_both_pay_for_the_same_automatic_shot() {
    let mut w = bay(Weapon::Pistol, 1);
    w.player.charges = 0;
    assert!(w.player.ether_round());
    assert!(w.arm_shot().unwrap().is_none());
    assert_eq!(w.player.ether, 60.);
    w.player.charges = 1;
    assert!(w.arm_shot().unwrap().is_some());
    assert_eq!(w.player.ether, 42.);
}

#[test]
fn a_real_swing_lands_the_inscription_once() {
    let mut w = bay(Weapon::Sword, 1);
    w.lab_guard(9.5, 7.2, true);
    let m = &mut w.mobs[0];
    m.hp = 80;
    m.max_hp = 80;
    m.set(gem_core::Mode::Stagger);
    m.timer = 40.;
    for k in 0..28 {
        w.step(&Input { attack: k == 0, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
        if w.player.ether < 60. { break; }
    }
    assert_eq!(w.player.ether, 42.);
    assert!(w.mobs[0].body.skin.iter().any(|s| s.frail > 0));
}

#[test]
fn a_new_mark_changes_neither_the_make_nor_the_one_in_flight() {
    let mut w = bay(Weapon::Bow, 1);
    let old = w.player.loot.get(Weapon::Bow).unwrap();
    let shot = w.arm_shot().unwrap().unwrap();
    w.floor.add_thing(ThingKind::Shopkeeper, 9.5, 7.5, 0);
    w.lab_store(Stuff::Gem, INLAY_GRAINS);
    w.enchant_work(104);
    let now = w.player.loot.get(Weapon::Bow).unwrap();
    let mut expected = old;
    expected.set_enchant(5);
    assert_eq!(now, expected);
    assert_eq!(Make::read(&now.carried()), Some(now));
    assert_ne!(now.inlay(), old.inlay());
    w.lab_pour(Stuff::Water, 9.5, 6.5);
    w.shot_rune(shot, 9.5, 6.5);
    assert!(w.pools.all_of(Stuff::Ice) > 0.);
    assert_eq!(w.player.ether, 60. - 18. - INLAY_ETHER);
}

#[test]
fn a_hand_armed_mend_cannot_fall_back_to_the_mark_when_it_finds_no_break() {
    let mut w = bay(Weapon::Greatsword, 1);
    w.lab_pour(Stuff::Water, 9.5, 6.5);
    w.player.craft.spell = Spell { carrier: Carrier::Impact, first: Verb::Mend, then: None, facet: Facet::Narrow };
    assert!(w.cast_spell());
    assert!(!w.rune_hit(9.5, 6.5));
    assert!(w.rune_armed());
    assert_eq!(w.player.ether, 60.);
    assert_eq!(w.pools.all_of(Stuff::Ice), 0.);
}

#[test]
fn the_bow_does_not_spend_while_drawing_and_a_paid_shaft_survives_a_save() {
    let mut w = bay(Weapon::Bow, 1);
    w.player.arms.arrows = 2;
    let aim = Some(-std::f32::consts::FRAC_PI_2);
    for _ in 0..48 { w.step(&Input { attack: true, aim, ..Default::default() }); }
    assert_eq!(w.player.ether, 60.);
    let mut cancel = w.clone();
    cancel.step(&Input { kick: true, aim, ..Default::default() });
    assert_eq!((cancel.player.ether, cancel.player.arms.arrows), (60., 2));
    for _ in 0..40 { w.step(&Input { aim, ..Default::default() }); if !w.shafts().is_empty() { break; } }
    assert_eq!((w.player.ether, w.player.arms.arrows, w.shafts().len()), (42., 1, 1));
    let mut copy = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(copy.shafts(), w.shafts());
    assert_eq!(balance(&copy), balance(&w));
    for _ in 0..120 { copy.step(&Input { aim, ..Default::default() }); }
    assert!(copy.shafts().is_empty());
    assert_eq!(copy.player.ether, 42.);
}

#[test]
fn the_tow_and_the_mark_cannot_both_spend_the_last_drop() {
    let mut w = bay(Weapon::Bow, 4);
    w.fires.clear();
    w.player.arms.head = 4;
    w.player.lamp_up = true;
    w.player.oil = gem_core::tuning::arms::TOW;
    assert!(w.arm_shot().unwrap().is_none());
    assert_eq!(w.player.oil, gem_core::tuning::arms::TOW);
    assert_eq!(w.player.ether, 60.);
}

#[test]
fn an_inscription_needs_a_way_to_the_edge() {
    let iron = takes(&mut bay(Weapon::Sword, 1));
    assert_eq!(iron, Some(18.), "iron from the hand to the point");
    // On a haft only the head leads, and the mark works harder for it.
    let mut spear = bay(Weapon::Spear, 1);
    let line = spear.enchant_line();
    let wood = takes(&mut spear).expect("the head of it is iron");
    assert!(wood > 18. && line.contains(&format!("{wood} ether")), "{wood}, and it says {line}");
    // Of stone from the hand to the point: the mark is there, and dead, and says why.
    let mut stone = bay(Weapon::Sword, 1);
    of(&mut stone, Weapon::Sword, 1, |m| m.material() == Stuff::Stone);
    assert!(!stone.enchant_ready() && stone.enchant_line().contains("stone does not carry it"), "{}", stone.enchant_line());
    assert_eq!(takes(&mut stone), None);
    // One who has too little for the longer way pays nothing.
    let mut short = bay(Weapon::Spear, 1);
    short.player.ether = wood - 1.;
    assert_eq!((takes(&mut short), short.player.ether), (None, wood - 1.));
}

#[test]
fn a_snapped_iron_blade_still_carries_its_mark() {
    use gem_core::snaps::Broke;
    let mut sword = bay(Weapon::Sword, 1);
    sword.player.gear.blades[Weapon::Sword as usize].broke = Broke::Snapped;
    assert!(takes(&mut sword).is_some(), "{}", sword.enchant_line());
    // The head was all there was of iron on a haft.
    let mut spear = bay(Weapon::Spear, 1);
    spear.player.gear.blades[Weapon::Spear as usize].broke = Broke::Headless;
    assert_eq!(takes(&mut spear), None, "{}", spear.enchant_line());
}

#[test]
fn a_staff_carries_its_mark_as_it_did() {
    for weapon in [Weapon::Staff, Weapon::Bow] {
        for s in [Stuff::Wood, Stuff::Bone, Stuff::Iron] {
            let mut w = bay(weapon, 1);
            of(&mut w, weapon, 1, |m| m.material() == s);
            assert_eq!(takes(&mut w), Some(18.), "{weapon:?} of {s:?}");
        }
    }
}
