use gem_core::{Act, Delver, Ev, Input, Phase, Weapon, World, wield::Hand};

const UP: f32 = -std::f32::consts::FRAC_PI_2;

#[test]
fn both_hands_can_be_stowed_and_redrawn_after_a_save() {
    use gem_core::wield::{DrawFrom, LoadSlot};

    let mut w = bare();
    assert!(w.assign_loadout(Hand::Left, Weapon::Knife).is_empty());
    let carried = w.player.carried_kg(None);
    let lost = w.lost.len();
    w.events.clear();
    step(&mut w, Input { loadout: 4, ..Default::default() });
    assert!(w.player.unarmed());
    assert_eq!(w.player.carried_kg(None), carried);
    assert_eq!(w.lost.len(), lost);
    let stows: Vec<_> = w.events.iter().filter_map(|e| e.weapon_stow()).map(|e| (e.weapon, e.to)).collect();
    assert_eq!(stows, [(Weapon::Sword, DrawFrom::Hip), (Weapon::Knife, DrawFrom::Carried)]);
    step(&mut w, Input { attack: true, combat: true, ..Default::default() });
    assert_eq!(w.player.arms.hand_blow(), None, "A fist struck before the last grip was put away.");

    let mut w = World::save_unpack(&w.save_pack()).0.expect("the stowed grips and their timers survive a save");
    assert_eq!(w.player.loadout_weapon(LoadSlot::Left), Some(Weapon::Knife));
    assert_eq!(w.player.loadout_weapon(LoadSlot::Right), Some(Weapon::Sword));
    for _ in 0..60 { step(&mut w, Input::default()); }
    let given = gem_core::tape::Given::from(&Input { loadout: 1, ..Default::default() });
    step(&mut w, given.input());
    step(&mut w, Input { loadout: 3, ..Default::default() });
    assert_eq!(Hand::ALL.map(|h| w.player.weapon_in(h)), [Some(Weapon::Sword), Some(Weapon::Knife)]);
    assert_eq!(w.player.carried_kg(None), carried);
}

#[test]
fn assigning_a_weapon_to_an_occupied_hand_stows_the_old_weapon() {
    use gem_core::wield::DrawFrom;

    let mut w = bare();
    assert!(w.assign_loadout(Hand::Left, Weapon::Knife).is_empty());
    w.events.clear();
    assert!(w.assign_loadout(Hand::Right, Weapon::Knife).is_empty());
    assert_eq!(Hand::ALL.map(|h| w.player.weapon_in(h)), [Some(Weapon::Knife), None]);
    assert_eq!(w.player.weapons, [Weapon::Sword, Weapon::Knife]);
    let draw = w.events.iter().find_map(|e| e.weapon_draw()).unwrap();
    assert_eq!((draw.from, draw.stowed), (DrawFrom::OtherHand, Some((Weapon::Sword, DrawFrom::Hip))));
    assert!(w.events.iter().all(|e| e.weapon_stow().is_none()));
    assert!(w.player.ready_at >= w.time + draw.ready_time());
    w.audit().unwrap();
}

#[test]
fn a_full_shoulder_refuses_another_stow_and_the_back_key_exchanges_arms() {
    use gem_core::wield::DrawFrom;

    let mut w = bare();
    let (a, b) = (Weapon::Greatsword, Weapon::Maul);
    w.player.weapons.extend([a, b]);
    assert!(w.assign_back(a).is_empty());
    assert_eq!(w.player.back_weapon(), Some(a));
    assert!(w.assign_loadout(Hand::Right, b).is_empty());
    let before = w.save_pack();
    assert_eq!(w.sheath_loadout(), "The shoulder strap is full.");
    assert_eq!(w.save_pack(), before, "A refused stow changed the kit.");

    w.events.clear();
    step(&mut w, Input { loadout: 2, ..Default::default() });
    assert_eq!(w.player.weapon_in(Hand::Right), Some(a));
    assert_eq!(w.player.back_weapon(), Some(b));
    let draw = w.events.iter().find_map(|e| e.weapon_draw()).unwrap();
    assert_eq!((draw.from, draw.stowed), (DrawFrom::Shoulder, Some((b, DrawFrom::Shoulder))));
    assert!(w.player.ready_at >= w.time + draw.ready_time());
    assert!(w.lay_arm(b));
    assert_eq!(w.player.back_weapon(), None);
    assert!(w.sheath_loadout().is_empty());
    assert_eq!(w.player.back_weapon(), Some(a));
    assert!(w.player.unarmed());
    w.audit().unwrap();
}

/// With fewer buttons the way through the weapons goes on to empty hands, but only where they can be emptied.
#[test]
fn the_row_of_weapons_ends_where_the_hands_can_be_emptied() {
    let ends = |w: &World| [false, true].map(|back| w.at_last_weapon(back));
    let mut w = bare();
    assert_eq!(ends(&w), [false, true], "the sword is the first of two");
    step(&mut w, Input { next: true, ..Default::default() });
    for _ in 0..60 { step(&mut w, Input::default()); }
    assert_eq!((w.player.weapon, ends(&w)), (Weapon::Knife, [true, false]));
    step(&mut w, Input { loadout: 4, ..Default::default() });
    for _ in 0..60 { step(&mut w, Input::default()); }
    assert!(w.player.unarmed() && ends(&w) == [false, false]);
    step(&mut w, Input { next: true, ..Default::default() });
    assert_eq!(w.player.visible_weapon_in(w.player.weapon_hand()), Some(Weapon::Sword), "the row begins again");

    let mut w = bare();
    let (a, b) = (Weapon::Greatsword, Weapon::Maul);
    w.player.weapons.extend([a, b]);
    assert!(w.assign_back(a).is_empty() && w.assign_loadout(Hand::Right, b).is_empty());
    assert_eq!(ends(&w), [false, false], "the strap is full, so the next weapon comes and not a refusal");
}

fn bare() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
    w.player.weapon = Weapon::Sword;
    w
}

fn step(w: &mut World, input: Input) {
    w.step(&Input { aim: input.aim.or(Some(UP)), ..input });
    w.audit().unwrap();
}

fn ready_knife(w: &mut World) {
    assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
    let ready = w.time + w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap().ready_time();
    while w.time < ready { step(w, Input::default()); }
}

#[test]
fn either_hand_attacks_with_the_weapon_assigned_to_it() {
    let mut w = bare();
    ready_knife(&mut w);
    step(&mut w, Input { attack: true, ..Default::default() });
    assert_eq!(w.player.weapon_hand(), Hand::Right);

    for _ in 0..50 {
        if w.player.act != Act::Attack { break; }
        step(&mut w, Input::default());
    }

    let right_ready = w.player.ready_at;
    assert!(right_ready > w.time, "there is still some right-hand recovery");
    step(&mut w, Input { offhand: true, ..Default::default() });
    assert_eq!((w.player.act, w.player.weapon_hand(), w.player.weapon), (Act::Attack, Hand::Left, Weapon::Knife));
    for _ in 0..40 { step(&mut w, Input::default()); }
    let swings: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Swing).map(|e| e.n as usize).collect();
    assert_eq!(swings, [Weapon::Sword as usize, Weapon::Knife as usize]);
    assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
    assert_eq!(w.player.weapon_in(Hand::Left), Some(Weapon::Knife));
}

#[test]
fn the_offhand_can_tap_or_draw_without_spending_the_right_hands_recovery() {
    for charged in [false, true] {
        let mut w = bare();
        ready_knife(&mut w);
        let right_ready = w.time + 2.;
        w.player.ready_at = right_ready;
        let left = Input { offhand: true, offhand_draw: true, ..Default::default() };
        step(&mut w, left);
        assert_eq!((w.player.act, w.player.weapon_hand(), w.player.weapon), (Act::Charge, Hand::Left, Weapon::Knife));
        if charged {
            let ticks = (w.player.charge_time() / gem_core::tuning::DT).ceil() as usize + 2;
            for _ in 0..ticks { step(&mut w, left); }
        }
        assert_eq!(w.player.act, Act::Charge);
        assert!(!w.events.iter().any(|e| e.kind == Ev::Swing));
        step(&mut w, Input::default());
        assert_eq!((w.player.act, w.player.arms.charged()), (Act::Attack, charged));
        for _ in 0..40 { step(&mut w, Input::default()); }
        let swings: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Swing).collect();
        assert_eq!(swings.len(), 1);
        assert_eq!(swings[0].n as usize, Weapon::Knife as usize);
        assert_eq!(swings[0].charged_swing(), charged);
        assert_eq!(swings[0].swinging_seat(), Some(0));
        assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
        step(&mut w, Input { attack: true, ..Default::default() });
        assert_eq!(w.player.weapon_hand(), Hand::Left, "the right hand is still recovering");
        while w.time < right_ready { step(&mut w, Input::default()); }
        step(&mut w, Input { attack: true, ..Default::default() });
        assert_eq!((w.player.act, w.player.weapon_hand()), (Act::Attack, Hand::Right));
    }
}

#[test]
fn a_left_draw_is_cancelled_by_a_right_attack_without_sending_the_knife() {
    let mut w = bare();
    ready_knife(&mut w);
    step(&mut w, Input { offhand: true, offhand_draw: true, ..Default::default() });
    assert_eq!(w.player.act, Act::Charge);
    step(&mut w, Input { attack: true, combat: true, ..Default::default() });
    for _ in 0..35 { step(&mut w, Input::default()); }
    assert!(w.events.iter().all(|e| e.kind != Ev::Swing || e.n as usize != Weapon::Knife as usize));
}

/// A sword and a knife, both ready, with nothing in reach that would stop a blow.
fn pair() -> World {
    let mut w = bare();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 8.5, 9.5, 8.5);
    ready_knife(&mut w);
    w
}

#[test]
fn a_cut_with_each_hand_goes_on_with_the_chain() {
    let button = |hand: Hand, drawn: bool| Input { attack: hand == Hand::Right, combat: drawn && hand == Hand::Right,
        offhand: hand == Hand::Left, offhand_draw: drawn && hand == Hand::Left, ..Default::default() };
    for drawn in [false, true] {
        let mut w = pair();
        let mut right_ready = 0.;
        for (n, hand) in [Hand::Right, Hand::Left, Hand::Right].into_iter().enumerate() {
            while w.player.act == Act::Attack || hand == Hand::Right && w.time < right_ready { step(&mut w, Input::default()); }
            step(&mut w, button(hand, drawn));
            if drawn { step(&mut w, Input::default()); }
            assert_eq!((w.player.act, w.player.weapon_hand(), w.player.arms.beat), (Act::Attack, hand, n as u8 + 1), "blow {n}, drawn {drawn}");
            if hand == Hand::Right { right_ready = w.player.ready_at; }
        }

        // Too long a pause ends it, whichever hand comes next.
        let mut w = pair();
        step(&mut w, button(Hand::Right, drawn));
        if drawn { step(&mut w, Input::default()); }
        let late = w.player.ready_at + gem_core::tuning::arms::LINK;
        while w.time <= late { step(&mut w, Input::default()); }
        step(&mut w, button(Hand::Left, drawn));
        if drawn { step(&mut w, Input::default()); }
        assert_eq!((w.player.act, w.player.weapon_hand(), w.player.arms.beat), (Act::Attack, Hand::Left, 1), "after a pause, drawn {drawn}");
    }
}

#[test]
fn both_hands_drawn_strike_one_after_the_other() {
    let right = Input { attack: true, combat: true, ..Default::default() };
    let left = Input { offhand: true, offhand_draw: true, ..Default::default() };
    let both = Input { offhand: true, offhand_draw: true, ..right };
    // Which hand begins alone, and which one is let go a little before the other.
    for (first, last, lead) in [(both, both, Hand::Right), (right, both, Hand::Right), (left, both, Hand::Left),
        (both, right, Hand::Right), (both, left, Hand::Right)] {
        for whole in [false, true] {
            let mut w = pair();
            step(&mut w, first);
            assert_eq!((w.player.act, w.player.weapon_hand()), (Act::Charge, lead));
            for _ in 0..if whole { 60 } else { 2 } { step(&mut w, both); }
            assert!(w.player.act == Act::Charge && w.events.iter().all(|e| e.kind != Ev::Swing), "a hand struck while both were held");
            let mut resumed = World::save_unpack(&w.save_pack()).0.expect("two drawn hands survive a save");
            for w in [&mut w, &mut resumed] {
                w.events.clear();
                for _ in 0..2 { step(w, last); }
                let mut blows = vec![];
                for n in 0..180 {
                    let had = w.events.len();
                    step(w, Input::default());
                    if n == 0 && whole && lead == Hand::Right { assert_eq!(w.player.blow_motion(Weapon::Sword), gem_matter::Act::Reap, "the right hand comes from the right"); }
                    blows.extend(w.events[had.min(w.events.len())..].iter().filter(|e| e.kind == Ev::Swing).map(|e| (n, e.n as usize, e.charged_swing())));
                }
                let mut order = [Weapon::Sword as usize, Weapon::Knife as usize];
                if lead == Hand::Left { order.reverse(); }
                assert_eq!(blows.iter().map(|b| (b.1, b.2)).collect::<Vec<_>>(), order.map(|weapon| (weapon, whole)), "{lead:?} leads, drawn the whole way {whole}: {blows:?}");
                assert!(blows[0].0 < blows[1].0, "both blows landed in step {}", blows[0].0);
            }
        }
    }
}

#[test]
fn a_gun_in_the_other_hand_still_calls_a_drawn_blow_off() {
    let mut w = bare();
    w.player.weapons.push(Weapon::Pistol);
    assert!(w.equip_in(Hand::Left, Weapon::Pistol).is_empty());
    for _ in 0..60 { step(&mut w, Input::default()); }
    let right = Input { attack: true, combat: true, ..Default::default() };
    for _ in 0..4 { step(&mut w, right); }
    assert_eq!(w.player.act, Act::Charge);
    w.events.clear();
    step(&mut w, Input { offhand: true, offhand_draw: true, ..right });
    for _ in 0..90 { step(&mut w, Input::default()); }
    assert!(w.events.iter().all(|e| e.kind != Ev::Swing), "the sword struck after it was called off");
}

#[test]
fn a_long_weapon_lowers_the_lantern_and_takes_back_its_support_hand_for_a_blow() {
    for hand in Hand::ALL {
        let mut w = bare();
        w.player.weapons.push(Weapon::Greatsword);
        assert!(w.ready_support(hand.other(), gem_core::wield::Support::Lantern).is_empty());
        w.player.lamp_up = true;
        if hand == Hand::Left {
            assert!(w.equip_in(hand, Weapon::Sword).is_empty());
        }
        assert!(w.equip_in(hand, Weapon::Greatsword).is_empty());
        assert!(w.player.has_two_handed_weapon() && !w.player.lamp_up, "{hand:?}");
        while w.time < w.player.ready_at { step(&mut w, Input::default()); }
        step(&mut w, Input { lamp: true, ..Default::default() });
        assert!(w.player.lamp_up && w.player.rests_two_handed_weapon(), "{hand:?}");
        step(&mut w, Input { heavy: true, ..Default::default() });
        assert_eq!(w.player.act, Act::Attack, "{hand:?}");
        assert!(!w.player.rests_two_handed_weapon(), "{hand:?}");
    }
}

#[test]
fn the_greatsword_takes_both_hands_while_charging_and_parrying() {
    use gem_core::wield::Support;
    for hand in Hand::ALL {
        let mut w = bare();
        w.player.weapons.push(Weapon::Greatsword);
        assert!(w.ready_support(hand.other(), Support::Lantern).is_empty());
        if hand == Hand::Left { assert!(w.equip_in(hand, Weapon::Sword).is_empty()); }
        assert!(w.equip_in(hand, Weapon::Greatsword).is_empty());
        while w.time < w.player.ready_at { step(&mut w, Input::default()); }
        step(&mut w, Input { lamp: true, ..Default::default() });
        assert!(w.player.rests_two_handed_weapon(), "{hand:?}");

        let charge = if hand == Hand::Left { Input { offhand: true, offhand_draw: true, ..Default::default() } }
            else { Input { attack: true, combat: true, ..Default::default() } };
        for _ in 0..6 {
            step(&mut w, charge);
            assert_eq!(w.player.act, Act::Charge, "{hand:?}");
            assert!(!w.player.rests_two_handed_weapon(), "{hand:?} lent the grip to the lantern while charging");
        }
        step(&mut w, Input::default());
        assert_eq!(w.player.act, Act::Attack);
        while w.player.act == Act::Attack || w.time < w.player.ready_at { step(&mut w, Input::default()); }
        assert!(w.player.rests_two_handed_weapon(), "the lantern returns after the swing");

        step(&mut w, Input { combat: true, ..Default::default() });
        assert_eq!(w.player.act, Act::Parry, "{hand:?}");
        assert!(!w.player.rests_two_handed_weapon(), "{hand:?} lent the grip to the lantern while parrying");
    }
}

#[test]
fn the_visible_blade_guards_when_the_last_weapon_hand_takes_a_light() {
    use gem_core::wield::Support;
    for hand in Hand::ALL {
        let mut w = bare();
        w.player.gear.shield = None;
        w.player.gear.shield_right = None;
        ready_knife(&mut w);
        if hand == Hand::Left {
            assert!(w.equip_in(hand, Weapon::Sword).is_empty());
            while w.time < w.player.ready_at { step(&mut w, Input::default()); }
        }
        let (x, y) = (w.player.x, w.player.y);
        let room = w.floor.room_of(x, y).max(0) as usize;
        let torch = w.floor.add_thing(gem_core::map::ThingKind::Torch, x, y - 0.6, room).id;
        step(&mut w, Input::default());
        step(&mut w, Input { use_: true, ..Default::default() });
        assert!(w.floor.things[torch].gone);
        assert!(w.ready_support(hand, Support::Torch).is_empty());
        for _ in 0..30 { step(&mut w, Input::default()); }
        assert_eq!(w.player.weapon_hand(), hand);
        assert_eq!(w.player.visible_weapon_in(hand), None);
        assert_eq!(w.player.visible_weapon_in(hand.other()), Some(Weapon::Knife));
        assert!(w.player.torch_held(hand).is_some_and(|t| t.lit));
        w.player.ready_at = w.time + 2.;

        let guard = Input { combat: true, ..Default::default() };
        step(&mut w, guard);
        assert_eq!((w.player.act, w.player.weapon_hand(), w.player.weapon),
            (Act::Parry, hand.other(), Weapon::Knife), "{hand:?} is holding the light");
        for _ in 0..40 {
            if w.player.act == Act::Attack { break; }
            step(&mut w, guard);
        }
        assert_eq!(w.player.act, Act::Attack);
        for _ in 0..40 { step(&mut w, Input::default()); }
        assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Swing).map(|e| e.n as usize).collect::<Vec<_>>(), [Weapon::Knife as usize]);
        assert!(w.player.torch_held(hand).is_some_and(|t| t.lit));
        assert_eq!(w.player.weapon_in(hand), Some(Weapon::Sword));
    }
}

#[test]
fn moving_a_weapon_to_an_empty_hand_does_not_make_another_copy() {
    let mut w = bare();
    assert!(w.equip_in(Hand::Left, Weapon::Sword).is_empty());
    assert_eq!(w.player.weapon_in(Hand::Right), None);
    assert_eq!(w.player.weapon_in(Hand::Left), Some(Weapon::Sword));
    step(&mut w, Input { attack: true, ..Default::default() });
    assert_ne!(w.player.act, Act::Attack);
    assert!(w.equip_in(Hand::Right, Weapon::Sword).is_empty());
    assert_eq!(w.player.weapon_in(Hand::Left), None);
    assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
}

#[test]
fn neither_weapon_can_strike_before_the_handoff_finishes() {
    for to in Hand::ALL {
        for exchange in [false, true] {
            for parry in [false, true] {
                let mut w = bare();
                w.player.gear.shield = None;
                if to == Hand::Right {
                    assert!(w.equip_in(Hand::Left, Weapon::Sword).is_empty());
                }
                if exchange {
                    assert!(w.equip_in(to, Weapon::Knife).is_empty());
                }
                for _ in 0..40 { step(&mut w, Input::default()); }
                assert!(w.equip_in(to, Weapon::Sword).is_empty());
                let draw = w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap();
                assert_eq!(draw.from, gem_core::wield::DrawFrom::OtherHand);
                let ready = w.time + draw.ready_time();
                for hand in Hand::ALL {
                    if w.player.visible_weapon_in(hand).is_none() || parry && hand != to { continue; }
                    let mut run = w.clone();
                    let input = Input { attack: !parry && hand == Hand::Right, offhand: !parry && hand == Hand::Left,
                        combat: parry, ..Input::default() };
                    let mut pressed = false;
                    while run.time + gem_core::tuning::DT < ready {
                        pressed = !pressed;
                        step(&mut run, if !parry || pressed { input } else { Input::default() });
                        assert_eq!(run.player.act, Act::Idle, "{hand:?} receiving={to:?} exchange={exchange} parry={parry} at {} before {ready}", run.time);
                    }
                    if parry && pressed { step(&mut run, Input::default()); }
                    step(&mut run, input);
                    assert_eq!((run.player.act, run.player.weapon_hand()), (if parry { Act::Parry } else { Act::Attack }, hand));
                }
            }
        }
    }
}

#[test]
fn a_greatsword_needs_both_grips_before_it_can_strike_again() {
    use gem_core::wield::DrawFrom;
    for to in Hand::ALL {
        let mut w = bare();
        w.player.weapon = Weapon::Greatsword;
        w.player.weapons.push(Weapon::Greatsword);
        if to == Hand::Right {
            assert!(w.equip_in(Hand::Left, Weapon::Greatsword).is_empty());
            while w.time < w.player.ready_at { step(&mut w, Input::default()); }
        }
        assert!(w.equip_in(to, Weapon::Greatsword).is_empty());
        let draw = w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap();
        assert_eq!(draw.from, DrawFrom::OtherHand);
        let ready = w.time + draw.ready_time();
        assert!(draw.ready_time() > DrawFrom::OtherHand.travel_time());
        assert_eq!(w.player.visible_weapon_in(to.other()), None);
        let hit = Input { attack: to == Hand::Right, offhand: to == Hand::Left, ..Input::default() };
        while w.time + gem_core::tuning::DT < ready {
            step(&mut w, hit);
            assert_eq!(w.player.act, Act::Idle, "{to:?} started a strike at {} before {ready}", w.time);
        }
        step(&mut w, hit);
        assert_eq!((w.player.act, w.player.weapon_hand()), (Act::Attack, to));
        assert!(w.player.has_two_handed_weapon());
    }
}

#[test]
fn a_weapon_keeps_its_own_recovery_when_the_hands_trade_weapons() {
    let mut w = bare();
    ready_knife(&mut w);
    let ready = w.time + 1.;
    w.player.ready_at = ready;
    assert!(w.equip_in(Hand::Left, Weapon::Sword).is_empty());
    assert_eq!(w.player.ready_at, ready);
    let pass = w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap().ready_time();
    for _ in 0..((pass / gem_core::tuning::DT).ceil() as usize + 1) { step(&mut w, Input::default()); }
    step(&mut w, Input { offhand: true, ..Input::default() });
    assert_eq!(w.player.act, Act::Idle);
    step(&mut w, Input { attack: true, ..Input::default() });
    assert_eq!((w.player.act, w.player.weapon_hand(), w.player.weapon), (Act::Attack, Hand::Right, Weapon::Knife));
}

#[test]
fn the_two_hands_are_kept_in_the_exact_save_and_checkpoint() {
    for with_torches in [false, true] {
        let mut w = World::new(7, Delver::ALL[0]);
        w.phase = Phase::Play;
        w.mobs.clear();
        let (primary, secondary) = (Weapon::Sword, Weapon::Pick);
        w.player.weapons = vec![primary, secondary];
        assert!(w.equip_in(Hand::Left, secondary).is_empty());
        if with_torches {
            let (x, y) = (w.player.x, w.player.y);
            let room = w.floor.room_of(x, y).max(0) as usize;
            for dx in [0.35, 0.6] {
                let id = w.floor.add_thing(gem_core::map::ThingKind::Torch, x + dx, y, room).id;
                step(&mut w, Input { aim: Some(0.), ..Default::default() });
                step(&mut w, Input { aim: Some(0.), use_: true, ..Default::default() });
                assert!(w.floor.things[id].gone);
            }
        }
        let depth = w.depth;
        let stairs = w.floor.things.iter().find(|t| t.kind == gem_core::map::ThingKind::Stairs).unwrap();
        let (x, y) = (stairs.x, stairs.y);
        let out = stairs.out();
        w.player.gems = 99;
        w.lab_stand(x + out.0 * 0.8, y + out.1 * 0.8);
        let aim = Some((-out.1).atan2(-out.0));
        for n in 0..6 { step(&mut w, Input { aim, use_: n == 5, ..Default::default() }); }
        assert_eq!(w.depth, depth + 1);
        for text in [w.checkpoint().into(), w.save_exact()] {
            let saved = World::resume(&text).expect("a run with two weapons can be resumed");
            let hands = Hand::ALL.map(|h| saved.player.weapon_in(h));
            if with_torches {
                assert_eq!(hands, [None, None]);
                assert_eq!(saved.player.slung_arms(), [Some(primary), Some(secondary)]);
                for h in Hand::ALL { assert!(saved.player.torch_held(h).is_some_and(|t| t.lit)); }
            } else {
                assert_eq!(hands, [Some(primary), Some(secondary)]);
                assert_eq!(saved.player.slung_arms(), [None, None]);
            }
        }
    }
}

#[test]
fn a_torch_pass_moves_one_lit_body_and_names_its_new_hand() {
    use gem_core::{map::ThingKind::Torch, wield::{Support, SupportPass}};
    let mut w = bare();
    let (x, y) = (w.player.x, w.player.y);
    let room = w.floor.room_of(x, y).max(0) as usize;
    w.floor.add_thing(Torch, x, y - 0.6, room);
    step(&mut w, Input::default());
    step(&mut w, Input { use_: true, ..Default::default() });
    let rev = w.player.torch_held(Hand::Left).unwrap().piece.body.rev;
    for hand in [Hand::Right, Hand::Left] {
        w.events.clear();
        assert!(w.ready_support(hand, Support::Torch).is_empty());
        assert_eq!(w.events.iter().filter_map(|e| e.support_pass()).collect::<Vec<_>>(),
            [SupportPass { seat: w.seated(), hand, of: Support::Torch }]);
        assert!(w.player.gear.torch_in(hand.other()).is_none());
        let held = w.player.torch_held(hand).unwrap();
        assert_eq!(held.piece.body.rev, rev);
        assert!(held.lit);
        step(&mut w, Input::default());
        assert_eq!(w.lights.iter().filter(|l| l.kind == gem_core::LightKind::Torch).count(), 1);
    }
}

#[test]
fn a_passed_shield_must_rise_again_in_its_new_hand() {
    use gem_core::wield::{Support, SupportPass};
    let mut w = bare();
    w.lab_shield(None);
    assert!(w.ready_support(Hand::Left, Support::Shield).is_empty());
    let rev = w.player.gear.shield_in(Hand::Left).unwrap().rev;
    for hand in [Hand::Right, Hand::Left] {
        for _ in 0..18 { step(&mut w, Input::default()); }
        assert!(w.player.guards_with(hand.other()));
        w.events.clear();
        assert!(w.ready_support(hand, Support::Shield).is_empty());
        assert_eq!(w.events.iter().filter_map(|e| e.support_pass()).collect::<Vec<_>>(),
            [SupportPass { seat: w.seated(), hand, of: Support::Shield }]);
        assert!(w.player.gear.shield_in(hand.other()).is_none());
        assert_eq!(w.player.gear.shield_in(hand).unwrap().rev, rev);
        assert!(!w.player.guards());
        for _ in 0..18 { step(&mut w, Input::default()); }
        assert!(w.player.guards_with(hand));
    }
}

#[test]
fn a_torch_returns_alight_after_a_two_handed_attack_or_parry() {
    use gem_core::wield::Support;
    for weapon in [Weapon::Greatsword, Weapon::Maul] {
        for hand in Hand::ALL {
            let mut w = bare();
            let torch = hand.other();
            w.player.weapons.push(weapon);
            let (x, y) = (w.player.x, w.player.y);
            let room = w.floor.room_of(x, y).max(0) as usize;
            w.floor.add_thing(gem_core::map::ThingKind::Torch, x, y - 0.6, room);
            step(&mut w, Input::default());
            step(&mut w, Input { use_: true, ..Default::default() });
            assert!(w.ready_support(torch, Support::Torch).is_empty());
            if hand == Hand::Left { assert!(w.equip_in(hand, Weapon::Sword).is_empty()); }
            assert!(w.equip_in(hand, weapon).is_empty());
            assert_eq!(w.player.weapon_hand(), hand);
            while w.time < w.player.ready_at { step(&mut w, Input::default()); }
            let rev = w.player.torch_held(torch).unwrap().piece.body.rev;
            assert!(w.player.torch_light(torch).is_some());

            let charge = if hand == Hand::Left { Input { offhand: true, offhand_draw: true, ..Default::default() } }
                else { Input { attack: true, combat: true, ..Default::default() } };
            for _ in 0..6 { step(&mut w, charge); }
            assert_eq!(w.player.act, Act::Charge, "{weapon:?} in {hand:?}");
            assert!(w.player.torch_held(torch).is_none());
            assert!(w.player.torch_light(torch).is_none());
            step(&mut w, Input::default());
            assert_eq!(w.player.act, Act::Attack);
            for _ in 0..180 {
                if w.player.act != Act::Attack && w.time >= w.player.ready_at { break; }
                step(&mut w, Input::default());
            }
            assert_eq!(w.player.torch_held(torch).unwrap().piece.body.rev, rev);
            assert!(w.player.torch_light(torch).is_some(), "{weapon:?} in {hand:?} put out the torch during the attack");

            step(&mut w, Input { combat: true, ..Default::default() });
            assert_eq!(w.player.act, Act::Parry);
            assert!(w.player.torch_light(torch).is_none());
            for _ in 0..90 {
                if w.player.act != Act::Parry { break; }
                step(&mut w, Input::default());
            }
            assert!(w.player.torch_light(torch).is_some(), "{weapon:?} in {hand:?} put out the torch during the parry");

            assert!(w.ready_support(torch, Support::Lantern).is_empty());
            step(&mut w, Input::default());
            assert!(!w.player.gear.torch_in(torch).unwrap().lit, "putting the torch away still snuffs it");
        }
    }
}

#[test]
fn two_torches_can_be_lit_and_tended_separately() {
    use gem_core::map::ThingKind::Torch;
    let mut w = bare();
    let (x, y) = (w.player.x, w.player.y);
    let room = w.floor.room_of(x, y).max(0) as usize;
    let first = w.floor.add_thing(Torch, x, y - 0.6, room).id;
    let second = w.floor.add_thing(Torch, x, y - 1., room).id;
    step(&mut w, Input::default());
    assert_eq!(w.prompt.as_ref().map(|p| p.text.as_str()), Some("Take the torch"));
    for id in [first, second] {
        step(&mut w, Input { use_: true, ..Default::default() });
        assert!(w.floor.things[id].gone);
        step(&mut w, Input::default());
    }
    for hand in Hand::ALL { assert!(w.player.torch_held(hand).unwrap().lit); }
    let lights = w.lights.iter().filter(|l| l.kind == gem_core::LightKind::Torch).count();
    assert_eq!(lights, 2);
    step(&mut w, Input { offhand: true, offhand_draw: true, ..Default::default() });
    step(&mut w, Input { offhand: true, offhand_draw: true, ..Default::default() });
    assert!(!w.player.torch_held(Hand::Left).unwrap().lit);
    assert!(w.player.torch_held(Hand::Right).unwrap().lit);
    step(&mut w, Input::default());
    step(&mut w, Input { offhand: true, ..Default::default() });
    assert!(w.player.torch_held(Hand::Left).unwrap().lit, "the other flame lights it again");
    assert_eq!(w.player.act, Act::Idle);
}

#[test]
fn an_offhand_tap_during_the_return_goes_off_when_the_hand_can_move() {
    let mut w = bare();
    ready_knife(&mut w);
    step(&mut w, Input { attack: true, ..Default::default() });
    let windup = w.player.swing_times().0;
    while w.player.act_t < windup { step(&mut w, Input::default()); }
    assert_eq!(w.player.act, Act::Attack);
    step(&mut w, Input { offhand: true, ..Default::default() });
    assert_eq!(w.player.weapon_hand(), Hand::Right);
    for _ in 0..40 { step(&mut w, Input::default()); }
    assert!(w.events.iter().any(|e| e.kind == Ev::Swing && e.n == Weapon::Knife as usize as f32));
    assert_eq!(w.player.weapon_hand(), Hand::Left);
}

#[test]
fn the_same_lantern_moves_between_hands_beside_a_sword() {
    use gem_core::wield::Support;
    let mut w = bare();
    assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
    assert!(w.ready_support(Hand::Right, Support::Lantern).is_empty());
    assert_eq!(w.player.visible_weapon_in(Hand::Right), None);
    assert_eq!(w.player.visible_weapon_in(Hand::Left), Some(Weapon::Knife));
    step(&mut w, Input { attack: true, ..Default::default() });
    assert!(w.player.lamp_up);
    assert_eq!(w.player.act, Act::Idle);
    assert!(w.ready_support(Hand::Left, Support::Lantern).is_empty());
    assert_eq!(w.player.lamp_hand(), Hand::Left);
    assert_eq!(w.player.visible_weapon_in(Hand::Right), Some(Weapon::Sword));
    step(&mut w, Input { offhand: true, ..Default::default() });
    assert!(!w.player.lamp_up);
}

#[test]
fn a_gun_reports_the_muzzle_of_either_hand() {
    for h in Hand::ALL {
        let mut w = bare();
        let other = w.joins(Delver::ALL[0]).expect("two places in the dungeon");
        w.by(other, |w| {
            w.player.weapons.push(Weapon::Pistol);
            assert!(w.equip_in(h, Weapon::Pistol).is_empty());
        });
        for _ in 0..30 { step(&mut w, Input::default()); }
        w.step_party(&[Input::default(), Input { aim: Some(UP), attack: h == Hand::Right, offhand: h == Hand::Left, offhand_draw: h == Hand::Left, ..Default::default() }]);
        for _ in 0..35 { step(&mut w, Input::default()); }
        let fired = *w.events.iter().find(|e| e.kind == Ev::Shoot).expect("one pistol shot");
        assert_eq!(fired.shooter(), Some(other));
        assert_eq!(fired.left_shot(), h == Hand::Left);
        w.hears(0);
        assert!(w.events.iter().any(|e| e.shooter() == Some(other)), "the other player hears the report");
    }
}

#[test]
fn the_draw_names_the_seat_hand_mount_and_weapon_put_away() {
    use gem_core::wield::{DrawFrom, WeaponDraw};
    let mut w = World::new(4, Delver::ALL[0]);
    let seat = w.joins(Delver::ALL[1]).unwrap();
    w.sit(seat);
    w.player.weapon = Weapon::Sword;
    w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
    assert!(w.player.strap(Weapon::Knife));
    w.events.clear();

    assert!(w.equip_in(Hand::Right, Weapon::Knife).is_empty());
    assert_eq!(w.events.iter().find_map(|e| e.weapon_draw()), Some(WeaponDraw {
        seat, hand: Hand::Right, weapon: Weapon::Knife, from: DrawFrom::Hip,
        stowed: Some((Weapon::Sword, DrawFrom::Hip)),
    }));
    assert_eq!(w.player.slung_arms()[0], Some(Weapon::Sword));

    w.events.clear();
    assert!(w.equip_in(Hand::Left, Weapon::Sword).is_empty());
    assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
    let draws: Vec<_> = w.events.iter().filter_map(|e| e.weapon_draw()).collect();
    assert_eq!(draws, [
        WeaponDraw { seat, hand: Hand::Left, weapon: Weapon::Sword, from: DrawFrom::Hip, stowed: None },
        WeaponDraw { seat, hand: Hand::Left, weapon: Weapon::Knife, from: DrawFrom::OtherHand, stowed: Some((Weapon::Sword, DrawFrom::OtherHand)) },
    ]);
    assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
    assert_eq!(w.player.weapon_in(Hand::Left), Some(Weapon::Knife));
    w.audit().unwrap();
}

#[test]
fn a_new_weapon_in_either_spare_hand_waits_for_its_grip() {
    for hand in Hand::ALL {
        let mut w = bare();
        if hand == Hand::Right {
            assert!(w.equip_in(Hand::Left, Weapon::Sword).is_empty());
        }
        assert!(w.player.strap(Weapon::Knife));
        assert!(w.equip_in(hand, Weapon::Knife).is_empty());
        let draw = w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap();
        assert_eq!(draw.from, gem_core::wield::DrawFrom::Hip);
        let hit = Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, ..Input::default() };
        let ready = w.time + draw.ready_time();
        while w.time + gem_core::tuning::DT < ready {
            step(&mut w, hit);
            assert_ne!(w.player.act, Act::Attack, "{hand:?} struck at {} before {ready}", w.time);
            assert_eq!(w.player.weapon_hand(), hand.other(), "{hand:?} left the existing grip too early");
        }
        step(&mut w, hit);
        assert_eq!((w.player.act, w.player.weapon_hand(), w.player.weapon), (Act::Attack, hand, Weapon::Knife));
    }
}

#[test]
fn a_tap_near_the_end_of_a_spare_draw_survives_an_exact_save() {
    let mut w = World::new(7, Delver::ALL[0]);
    w.phase = Phase::Play;
    w.mobs.clear();
    w.player.weapon = Weapon::Sword;
    w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
    assert!(w.player.strap(Weapon::Knife));
    assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
    let ready = w.time + w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap().ready_time();
    while w.time < ready - 0.11 { step(&mut w, Input::default()); }
    step(&mut w, Input { offhand: true, ..Default::default() });
    assert_eq!(w.player.weapon_hand(), Hand::Right);

    for mut run in [w.clone(), World::resume(&w.save_exact()).unwrap()] {
        while run.time + gem_core::tuning::DT < ready {
            step(&mut run, Input::default());
            assert_ne!(run.player.act, Act::Attack);
        }
        step(&mut run, Input::default());
        assert_eq!((run.player.act, run.player.weapon_hand(), run.player.weapon), (Act::Attack, Hand::Left, Weapon::Knife));
    }
}

#[test]
fn the_lead_hand_cannot_attack_or_parry_before_its_weapon_clears_the_mount() {
    for hand in Hand::ALL {
        for weapon in [Weapon::Knife, Weapon::Pick] {
            for parry in [false, true] {
                let mut w = bare();
                w.player.gear.shield = None;
                w.player.gear.shield_right = None;
                if hand == Hand::Left {
                    assert!(w.equip_in(hand, Weapon::Sword).is_empty());
                }
                if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
                assert!(w.player.strap(weapon));
                assert!(w.equip_in(hand, weapon).is_empty());
                let draw = w.events.iter().rev().find_map(|e| e.weapon_draw()).unwrap();
                assert_eq!(draw.hand, hand);
                assert_eq!(draw.stowed, Some((Weapon::Sword, gem_core::wield::DrawFrom::Hip)));
                let ready = w.time + draw.ready_time();
                let input = Input { attack: !parry && hand == Hand::Right,
                    offhand: !parry && hand == Hand::Left, combat: parry, ..Input::default() };
                let mut pressed = false;
                while w.time + gem_core::tuning::DT < ready {
                    pressed = !pressed;
                    step(&mut w, if !parry || pressed { input } else { Input::default() });
                    assert_eq!(w.player.act, Act::Idle, "{hand:?} {weapon:?} parry={parry} at {} before {ready}", w.time);
                }
                if parry && pressed { step(&mut w, Input::default()); }
                step(&mut w, input);
                assert_eq!(w.player.act, if parry { Act::Parry } else { Act::Attack }, "{hand:?} {weapon:?}");
            }
        }
    }
}

#[test]
fn the_hip_and_back_remember_the_hand_that_put_the_weapon_away() {
    use gem_core::wield::{DrawFrom, WeaponStow};

    let mut w = bare();
    w.player.weapons = vec![Weapon::Sword, Weapon::Bow];
    for (weapon, hand, to) in [(Weapon::Sword, Hand::Right, DrawFrom::Hip), (Weapon::Bow, Hand::Left, DrawFrom::Back)] {
        assert!(w.equip_in(hand, weapon).is_empty());
        w.events.clear();
        assert!(w.stow_arm(weapon));
        assert!(w.player.weapon_in(hand).is_none());
        let signals: Vec<_> = w.events.iter().filter_map(|e| e.weapon_stow()).collect();
        assert_eq!(signals, [WeaponStow { seat: w.seated(), hand, weapon, to }]);
        assert!(w.events.iter().all(|e| e.weapon_draw().is_none()));
        assert!(!w.stow_arm(weapon));
        assert_eq!(w.events.iter().filter_map(|e| e.weapon_stow()).count(), 1);
    }
    assert_eq!(w.player.slung_arms(), [Some(Weapon::Sword), Some(Weapon::Bow)]);
    w.audit().unwrap();
}

#[test]
fn a_floor_weapon_cannot_strike_or_parry_before_the_lift_ends() {
    use gem_core::wield::DrawFrom;
    for hand in Hand::ALL {
        let mut w = bare();
        w.player.gear.shield = None;
        w.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
        assert!(w.equip_in(hand, Weapon::Greatsword).is_empty());
        assert!(w.lay_arm(Weapon::Greatsword));
        assert!(w.equip_in(hand, Weapon::Sword).is_empty());
        let id = w.lost.last().unwrap().id;
        for _ in 0..70 { step(&mut w, Input::default()); }
        w.events.clear();
        let pickup = Input { use_: true, pitch: -0.75, ..Input::default() };
        step(&mut w, pickup);
        let draw = w.events.iter().find_map(|e| e.weapon_draw()).expect("Use lifts the greatsword");
        assert_eq!((draw.hand, draw.weapon, draw.from), (hand, Weapon::Greatsword, DrawFrom::Floor));
        assert_eq!(draw.stowed, Some((Weapon::Sword, DrawFrom::Hip)));
        let ready = w.time + draw.ready_time();
        assert!((w.player.ready_at - ready).abs() < 0.001, "combat opens at {}, lift ends at {ready}", w.player.ready_at);
        assert!(w.lost.iter().all(|l| l.id != id), "one hand owns the weapon once it is claimed");

        for parry in [false, true] {
            let mut run = World::save_unpack(&w.save_pack()).0.expect("the unfinished lift survives a save");
            let input = Input { attack: !parry && hand == Hand::Right,
                offhand: !parry && hand == Hand::Left, combat: parry, ..Input::default() };
            let mut pressed = false;
            while run.time + gem_core::tuning::DT < ready {
                pressed = !pressed;
                step(&mut run, if !parry || pressed { input } else { Input::default() });
                assert_eq!(run.player.act, Act::Idle, "{hand:?} parry={parry} at {} before {ready}", run.time);
            }
            if parry && pressed { step(&mut run, Input::default()); }
            step(&mut run, input);
            assert_eq!(run.player.act, if parry { Act::Parry } else { Act::Attack }, "{hand:?}");
        }
    }
}
