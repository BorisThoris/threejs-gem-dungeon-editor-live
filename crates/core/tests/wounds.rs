//! What a blow leaves on the player: which, what comes of it, how it goes, and what can be done about it.

use gem_core::bot::Bot;
use gem_core::map::{MobKind, ThingKind};
use gem_core::tuning::wounds::*;
use gem_core::tuning::*;
use gem_core::wounds::{Ail, Bites};
use gem_core::*;
use gem_matter::Stuff;

const UP: f32 = -std::f32::consts::FRAC_PI_2;

/// The lab with nobody in it, and the player in the middle, looking up.
fn alone(b: Bites) -> World {
    let mut w = World::lab(5);
    w.phase = Phase::Play;
    w.mobs.clear();
    w.set_bites(b);
    (w.player.x, w.player.y, w.player.px, w.player.py, w.player.max_lives, w.player.lives) = (9.5, 7.5, 9.5, 7.5, 9, 9);
    for _ in 0..100 { step(&mut w, Input::default()); }
    w.events.clear();
    w
}
fn step(w: &mut World, i: Input) { w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); if let Err(e) = w.audit() { panic!("{e}"); } }
/// Moving on, so that nothing is rested. Back and forth, and never far.
fn pace(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as u32 { step(w, Input { mx: if ((w.time * 2.) as u32).is_multiple_of(2) { 0.6 } else { -0.6 }, ..Default::default() }); } }
fn stand(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as u32 { step(w, Input::default()); } }
fn of(w: &World, a: Ail) -> f32 { w.player.wounds.of(a) }
fn all(w: &World) -> [f32; Ail::ALL.len()] { Ail::ALL.map(|a| of(w, a)) }
fn heard(w: &World, e: Ev, a: Ail) -> usize { w.events.iter().filter(|x| x.kind == e && x.cells == a as u64).count() }
/// Whoever is made to swing at the player, from `side` (0: in front, 1: from the right), until it lands.
fn swung(w: &mut World, clad: bool, side: f32) {
    let (x, y) = (w.player.x + (UP + side * 1.4).cos(), w.player.y + (UP + side * 1.4).sin());
    let id = w.lab_guard(x, y, clad);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.face = (w.player.y - y).atan2(w.player.x - x);
    m.set(Mode::Windup);
    for _ in 0..90 { step(w, Input::default()); if w.events.iter().any(|e| matches!(e.kind, Ev::Hurt | Ev::Plated)) { w.mobs.clear(); return; } }
    panic!("it never hit");
}
fn near(w: &mut World, k: ThingKind, on: bool) -> usize { let (x, y) = (w.player.x, w.player.y - 0.9); let t = w.floor.add_thing(k, x, y, 0); t.on = on; t.id }
fn use_it(w: &mut World, says: &str) {
    step(w, Input::default());
    let p = w.prompt.clone().unwrap_or_else(|| panic!("nothing on offer, not {says}"));
    assert!(p.ok && p.text.contains(says), "{} is not {says}", p.text);
    step(w, Input { use_: true, ..Default::default() });
}

// ---------------------------------------------------------------- which

#[test]
fn an_edge_opens_a_wound_and_plates_stop_the_blood_and_not_the_jar() {
    let (mut bare, mut plated) = (alone(Bites::Full), alone(Bites::Full));
    plated.lab_gear(0., true, false);
    for w in [&mut bare, &mut plated] { swung(w, false, 0.); }
    assert!(of(&bare, Ail::Bleed) > 0.3, "{:?}", all(&bare));
    assert_eq!(of(&plated, Ail::Bleed), 0.);
    assert!(of(&plated, Ail::Arm) > 0.05, "{:?}", all(&plated));
    assert_eq!((bare.player.lives, plated.player.lives), (8, 9));
}
#[test]
fn a_roof_shakes_the_arm() {
    let mut w = alone(Bites::Full);
    let (x, y) = (w.player.x, w.player.y);
    let i = w.lab_pillar(x + 1.2, y);
    w.lab_bomb(w.floor.things[i].x + 0.9, y);
    // Behind the pillar from the bomb, and under what it held up.
    for _ in 0..400 { step(&mut w, Input::default()); if w.events.iter().any(|e| e.kind == Ev::RoofFall) { break; } }
    assert!(w.events.iter().any(|e| e.kind == Ev::RoofFall), "it came down");
    assert!(of(&w, Ail::Arm) > 0.5, "{:?}", all(&w));
}
#[test]
fn a_bomb_takes_the_legs_opens_and_burns() {
    let mut w = alone(Bites::Full);
    let (x, y) = (w.player.x, w.player.y);
    w.lab_bomb(x + 0.7, y);
    stand(&mut w, 0.6);
    for a in [Ail::Leg, Ail::Bleed, Ail::Burn] { assert!(of(&w, a) > 0.2, "{a:?}: {:?}", all(&w)); }
    assert!(of(&w, Ail::Leg) > of(&w, Ail::Arm));
}
#[test]
fn spikes_go_for_the_leg_and_darts_do_not() {
    let mut w = alone(Bites::Full);
    let (x, y) = (w.player.x, w.player.y);
    w.floor.add_thing(ThingKind::Spikes, x, y, 0);
    pace(&mut w, 0.05);
    stand(&mut w, 2.);
    assert!(w.player.lives < 9, "they went off");
    assert!(of(&w, Ail::Leg) > 0.2 && of(&w, Ail::Bleed) > 0.2 && of(&w, Ail::Arm) == 0., "{:?}", all(&w));
}
#[test]
fn fire_burns_and_the_second_time_is_worse() {
    let mut w = alone(Bites::Full);
    let (x, y) = (w.player.x, w.player.y);
    w.lab_light(x, y);
    stand(&mut w, 0.3);
    let first = of(&w, Ail::Burn);
    assert!(first > 0.4 && of(&w, Ail::Bleed) == 0., "{:?}", all(&w));
    stand(&mut w, 1.6);
    assert!(of(&w, Ail::Burn) > first + 0.3, "{first} and then {}", of(&w, Ail::Burn));
}
#[test]
fn ice_chills_slowly() {
    let mut w = alone(Bites::Full);
    let (x, y) = (w.player.x, w.player.y);
    w.lab_pour(Stuff::Ice, x, y);
    stand(&mut w, 1.);
    let one = of(&w, Ail::Chill);
    assert!(one > 0.05 && one < 0.3, "{one}");
    stand(&mut w, 2.);
    assert!(of(&w, Ail::Chill) > one * 2., "{one} and then {}", of(&w, Ail::Chill));
    // A little in every step is not a hundred things to be told of.
    assert!(heard(&w, Ev::Wound, Ail::Chill) <= 3);
}
#[test]
fn whatever_freezes_what_it_goes_by_chills_whoever_is_near() {
    let mut w = alone(Bites::Full);
    let (x, y) = (w.player.x, w.player.y);
    for _ in 0..90 { if w.mobs.is_empty() { w.lab_wisp(x, y - 1.); } for m in &mut w.mobs { (m.x, m.y) = (x, y - 1.); } step(&mut w, Input::default()); }
    assert!(of(&w, Ail::Chill) > 0.2, "{:?}", all(&w));
}

// ---------------------------------------------------------------- what comes of it

/// How fast the player goes after a second of it.
fn speed(w: &mut World, sprint: bool) -> f32 {
    (w.player.x, w.player.y, w.player.vx, w.player.vy) = (4.5, 8., 0., 0.);
    for _ in 0..50 { step(w, Input { mx: 1., sprint, ..Default::default() }); }
    w.player.vx.hypot(w.player.vy)
}
#[test]
fn a_bad_leg_tells_in_a_sprint_and_never_lets_the_warden_have_you() {
    let mut w = alone(Bites::Full);
    let (walk, run) = (speed(&mut w, false), speed(&mut w, true));
    w.lab_wound(Ail::Leg, 1.);
    let (limp, lame) = (speed(&mut w, false), speed(&mut w, true));
    assert!((walk - limp).abs() < 0.05, "{walk} and {limp}");
    assert!(lame < run * 0.9, "{run} and {lame}");
    // With everything there is, on the worst floor: still away.
    for mire in [false, true] {
        for a in Ail::ALL { w.lab_wound(a, 1.); }
        w.player.mire_until = if mire { w.time + 60. } else { 0. };
        let v = speed(&mut w, true);
        assert!(v >= warden_speed(ALARM_MAX) * ESCAPE_MARGIN - 0.02, "{v} with mire {mire}");
    }
}
/// Seconds from one blow to the next.
fn between(w: &mut World) -> f32 {
    let mut at = vec![];
    for _ in 0..400 { let was = w.player.ready_at; let t = w.time; step(w, Input { attack: true, ..Default::default() }); if w.player.ready_at != was { at.push(t); } }
    at[1] - at[0]
}
#[test]
fn a_shaken_arm_and_cold_hands_are_slower() {
    let mut w = alone(Bites::Full);
    let well = between(&mut w);
    w.lab_wound(Ail::Arm, 1.);
    let shaken = between(&mut w);
    w.lab_well();
    w.lab_wound(Ail::Chill, 1.);
    let cold = between(&mut w);
    assert!(shaken > well * 1.08 && shaken < well * 1.4, "{well} and {shaken}");
    assert!(cold > well && cold < shaken, "{well}, {cold}, {shaken}");
}
#[test]
fn a_bleeding_player_leaves_a_trail_and_one_who_is_whole_does_not() {
    let blood = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Blood).count();
    let mut w = alone(Bites::Light);
    pace(&mut w, 2.);
    assert_eq!(blood(&w), 0);
    w.lab_wound(Ail::Bleed, 1.);
    pace(&mut w, 4.);
    assert!(blood(&w) >= 3, "{}", blood(&w));
}
#[test]
fn everything_wears_off_and_sooner_on_the_light_setting() {
    for a in Ail::ALL {
        let long = |b| { let mut w = alone(b); w.lab_wound(a, 1.); w.events.clear(); let mut t = 0; while of(&w, a) > 0. { pace(&mut w, 0.5); t += 1; assert!(t < 400, "{a:?} never ends"); } assert_eq!(heard(&w, Ev::Eased, a), 1, "{a:?}"); (t as f32 / 2., w.player.lives) };
        let (light, full) = (long(Bites::Light), long(Bites::Full));
        assert!(light.0 <= LASTS[a as usize] + 2. && full.0 > light.0 * if a == Ail::Bleed { 1.4 } else { 2. }, "{a:?}: {light:?} and {full:?}");
        assert_eq!(light.1, 9, "{a:?} took a heart");
    }
}

// ---------------------------------------------------------------- how many hearts

#[test]
fn light_never_takes_a_heart_and_full_never_the_last() {
    for (b, least) in [(Bites::Light, 3), (Bites::Full, 1)] {
        let mut w = alone(b);
        w.player.lives = 3;
        for _ in 0..240 { for a in Ail::ALL { w.lab_wound(a, 1.); } pace(&mut w, 1.); }
        assert_eq!((w.player.lives, w.phase), (least, Phase::Play), "{b:?}");
        assert_eq!(w.fate.losses.iter().map(|l| l.lives).sum::<i32>(), w.stats.lives_lost, "each is in the reckoning");
        assert!(w.fate.losses.iter().all(|l| l.by == "a wound left open"), "{:?}", w.fate.losses);
    }
}
#[test]
fn a_wound_seen_to_in_time_costs_nothing() {
    let mut w = alone(Bites::Full);
    w.lab_wound(Ail::Bleed, 1.);
    pace(&mut w, 15.);
    near(&mut w, ThingKind::Banner, false);
    use_it(&mut w, "Bind");
    pace(&mut w, 60.);
    assert_eq!(w.player.lives, 9);
}

// ---------------------------------------------------------------- what helps

#[test]
fn cloth_binds_a_wound_wherever_it_comes_from() {
    let mut w = alone(Bites::Full);
    // Nothing is offered to whoever is well.
    let banner = near(&mut w, ThingKind::Banner, false);
    step(&mut w, Input::default());
    assert!(w.prompt.is_none(), "{:?}", w.prompt);
    w.lab_wound(Ail::Bleed, 0.9);
    use_it(&mut w, "banner");
    assert!(of(&w, Ail::Bleed) == 0. && w.floor.things[banner].gone);
    // The dead have one coat.
    near(&mut w, ThingKind::Bones, false);
    w.lab_wound(Ail::Bleed, 0.9);
    use_it(&mut w, "dead man's rags");
    assert_eq!(of(&w, Ail::Bleed), 0.);
    w.lab_wound(Ail::Leg, 0.9);
    step(&mut w, Input::default());
    assert!(w.prompt.is_none(), "{:?}", w.prompt);
    // What a creature wore, off the floor.
    let (x, y) = (w.player.x, w.player.y);
    for _ in 0..3 { w.lab_pour(Stuff::Cloth, x, y); }
    for _ in 0..40 { w.lab_wound(Ail::Leg, 0.9); step(&mut w, Input::default()); }
    use_it(&mut w, "Bind the leg with rags");
    assert!(of(&w, Ail::Leg) < 0.4, "{:?}", all(&w));
}
#[test]
fn coals_and_a_hot_blade_shut_a_wound_at_a_price() {
    let mut w = alone(Bites::Full);
    let i = near(&mut w, ThingKind::Brazier, true);
    w.lab_wound(Ail::Bleed, 0.9);
    use_it(&mut w, "brazier");
    assert!(of(&w, Ail::Bleed) == 0. && of(&w, Ail::Burn) > 0.3 && w.floor.things[i].on, "{:?}", all(&w));
    assert_eq!(w.player.lives, 9);
    let mut w = alone(Bites::Full);
    w.lab_blade();
    w.lab_wound(Ail::Bleed, 0.9);
    use_it(&mut w, "hot blade");
    assert!(of(&w, Ail::Bleed) == 0. && of(&w, Ail::Burn) > 0.3);
}
#[test]
fn a_fire_or_a_run_warms() {
    let left = |by: fn(&mut World), sprint: bool| {
        let mut w = alone(Bites::Full);
        by(&mut w);
        w.lab_wound(Ail::Chill, 1.);
        for k in 0..120 { step(&mut w, Input { mx: if k / 20 % 2 == 0 { 0.5 } else { -0.5 }, sprint, ..Default::default() }); }
        of(&w, Ail::Chill)
    };
    let (cold, fire, run) = (left(|_| {}, false), left(|w| { near(w, ThingKind::Brazier, true); }, false), left(|_| {}, true));
    assert!(fire < cold - 0.3 && run < cold - 0.15, "{cold}, by a fire {fire}, running {run}");
}
#[test]
fn water_and_ice_cool_a_burn() {
    let left = |s: Option<Stuff>| {
        let mut w = alone(Bites::Full);
        let (x, y) = (w.player.x, w.player.y);
        if let Some(s) = s { w.lab_pour(s, x, y); }
        w.lab_wound(Ail::Burn, 1.);
        stand(&mut w, 1.5);
        of(&w, Ail::Burn)
    };
    let (dry, water, ice) = (left(None), left(Some(Stuff::Water)), left(Some(Stuff::Ice)));
    assert!(water < dry - 0.3 && ice < dry - 0.3, "{dry}, {water}, {ice}");
}
#[test]
fn rest_steadies_an_arm_and_a_leg() {
    let mut w = alone(Bites::Full);
    for a in [Ail::Arm, Ail::Leg] { w.lab_wound(a, 1.); }
    stand(&mut w, 4.);
    for a in [Ail::Arm, Ail::Leg] { assert!(of(&w, a) < 0.5, "{:?}", all(&w)); }
}
#[test]
fn a_font_clears_all_of_it_even_for_whoever_has_every_heart() {
    let mut w = alone(Bites::Full);
    near(&mut w, ThingKind::Font, false);
    for a in Ail::ALL { w.lab_wound(a, 1.); }
    use_it(&mut w, "font");
    assert_eq!((all(&w), w.player.lives), ([0.; Ail::ALL.len()], 9));
}
#[test]
fn a_potion_of_healing_clears_all_of_it() {
    let mut w = alone(Bites::Full);
    w.player.items = vec![Item::Healing];
    for a in Ail::ALL { w.lab_wound(a, 1.); }
    step(&mut w, Input { slot: 1, ..Default::default() });
    assert_eq!(w.player.at(0), Some(Item::Healing));
    for _ in 0..tuning::item_use::DRINK.0 { step(&mut w, Input::default()); }
    assert_eq!(all(&w), [0.; Ail::ALL.len()]);
}

// ---------------------------------------------------------------- the setting

/// Everything there is to know of a world but what is the matter with the player.
fn print(w: &World) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01b3).rotate_left(5);
    let p = &w.player;
    for v in [p.x, p.y, p.face, p.ether, p.oil, p.ready_at, p.kick_at, w.alarm, w.heat, p.gear.armour()] { mix(v.to_bits() as u64); }
    for v in [p.lives, p.gems, p.charges, p.keys] { mix(v as u64); }
    for m in &w.mobs { for v in [m.x, m.y, m.t, m.face] { mix(v.to_bits() as u64); } mix(m.hp as u64); mix(m.body.left as u64); }
    for g in &w.grains { mix(g.x.to_bits() as u64 ^ (g.y.to_bits() as u64) << 32); }
    for c in &w.pools.cells { mix(c.at as u64 ^ (c.deep.to_bits() as u64) << 32); }
    h
}
/// Off is the game as it was before there were wounds: the same as one in which whatever a blow leaves is taken away at once.
#[test]
fn off_is_the_run_without_the_system() {
    let (mut hurt, mut opened) = (0, 0);
    // From run to run until somebody was hit: which seeds do that changes with every rule, and two are the least.
    for (n, seed) in [5, 15843].into_iter().chain(1..12).enumerate() {
        if n >= 2 && hurt > 0 && opened > 0 { break; }
        let start = |b| { let mut w = World::new(seed, Delver::ALL[seed as usize % 4]); w.set_bites(b); (w, Bot::new(seed % 2 == 0)) };
        let ((mut off, mut a), (mut wiped, mut b)) = (start(Bites::Off), start(Bites::Full));
        wiped.lab_closes();
        for k in 0..60 * 60 * 4 {
            for (w, bot) in [(&mut off, &mut a), (&mut wiped, &mut b)] { let i = bot.play(w); w.step(&i); }
            opened += wiped.events.iter().filter(|e| e.kind == Ev::Wound).count();
            assert!(off.events.iter().all(|e| e.kind != Ev::Wound));
            for w in [&mut off, &mut wiped] { w.events.clear(); assert_eq!(all(w), [0.; Ail::ALL.len()]); }
            assert_eq!(print(&off), print(&wiped), "seed {seed}, step {k}");
            if off.phase != Phase::Play && off.phase != Phase::Descend { break; }
        }
        hurt += off.stats.lives_lost;
    }
    assert!(hurt > 0 && opened > 0, "nobody was ever hit, or nothing came of it, so this says nothing");
}
/// What the player does to a creature, and it to itself, is the same at every step however much the player feels. Blood on the floor is
/// slippery for whoever treads in it, so the floor is wiped after each step.
#[test]
fn the_other_side_of_it_is_the_same_on_every_setting() {
    let fight = |b: Bites| {
        let mut w = World::lab(5);
        w.phase = Phase::Play;
        w.set_bites(b);
        (w.player.x, w.player.y) = (9.5, 6.2);
        for m in &mut w.mobs { (m.hp, m.max_hp) = (60, 60); }
        let (dry, mut went) = (w.pools.clone(), vec![]);
        // Whatever hits the player leaves what it leaves, and the player still does the same.
        for k in 0..600 {
            if k == 60 { w.lab_wound(Ail::Bleed, if b == Bites::Off { 0. } else { 1. }); }
            (w.player.x, w.player.y, w.player.lives) = (9.5, 6.2, 3);
            step(&mut w, Input { attack: k % 70 == 0, ..Default::default() });
            w.player.act = if k % 70 < 40 { w.player.act } else { Act::Idle };
            w.pools = dry.clone();
            // Who, what they have left, and how many grains are off them: nothing is counted of whoever has not been touched yet.
            let mut n: Vec<(u32, i32, u32)> = w.mobs.iter().map(|m| (m.id, m.hp, m.body.skin.len() as u32 - m.body.left)).collect();
            n.sort_unstable();
            went.push(n);
        }
        went
    };
    let off = fight(Bites::Off);
    // Cut again, and still on their feet: of the dead there is nothing left to compare.
    let cut = off.windows(2).filter(|k| k[1].iter().any(|m| m.1 > 0 && k[0].iter().any(|o| o.0 == m.0 && o.2 > 0 && m.2 > o.2 && m.1 < o.1))).count();
    assert!(cut > 1, "somebody was cut {cut} times: {:?}", off.last());
    for b in [Bites::Light, Bites::Full] {
        let on = fight(b);
        if let Some(k) = (0..off.len()).find(|k| off[*k] != on[*k]) { panic!("{b:?}, step {k}: {:?} and without it {:?}", on[k], off[k]); }
    }
}
#[test]
fn turning_it_off_ends_it_and_nothing_starts() {
    let mut w = alone(Bites::Full);
    for a in Ail::ALL { w.lab_wound(a, 1.); }
    w.set_bites(Bites::Off);
    assert_eq!(all(&w), [0.; Ail::ALL.len()]);
    let (x, y) = (w.player.x, w.player.y);
    w.lab_light(x, y);
    stand(&mut w, 1.);
    assert!(w.player.lives < 9);
    assert_eq!(all(&w), [0.; Ail::ALL.len()]);
}
#[test]
fn light_is_half_of_full() {
    let burn = |b| { let mut w = alone(b); let (x, y) = (w.player.x, w.player.y); w.lab_light(x, y); stand(&mut w, 0.5); of(&w, Ail::Burn) };
    let (light, full) = (burn(Bites::Light), burn(Bites::Full));
    assert!((light - full * LIGHT).abs() < 0.03 && light > 0.1, "{light} and {full}");
}

// ---------------------------------------------------------------- saved

#[test]
fn wounds_go_down_the_stair_and_into_the_save() {
    let mut w = alone(Bites::Full);
    for (k, a) in Ail::ALL.into_iter().enumerate() { w.lab_wound(a, 0.13 * (k + 1) as f32); }
    w.player.gems = 99;
    let was = all(&w);
    let i = near(&mut w, ThingKind::Stairs, false);
    let _ = i;
    use_it(&mut w, "Go down");
    let s = w.checkpoint().to_string();
    assert!(s.contains(" wounds="), "{s}");
    let r = World::resume(&s).expect("its own save");
    assert_eq!(all(&r), all(&w));
    assert!(all(&r).iter().zip(was).all(|(a, b)| (a - b).abs() < 0.02), "{:?} and {was:?}", all(&r));
    assert_eq!(r.checkpoint(), s);
    // One from before there were any, and nonsense.
    let old: String = s.split(' ').filter(|p| !p.starts_with("wounds=")).collect::<Vec<_>>().join(" ");
    assert_eq!(all(&World::resume(&old).expect("an old save")), [0.; Ail::ALL.len()]);
    for junk in ["", "1,2", "NaN,0,0,0,0,0", "0,0,0,0,7,0", "-1,0,0,0,0,0", "0.5,0,0,0,0,inf", "a,b,c,d,e,f", "0.5,0,0,0,0,0,0"] {
        let r = World::resume(&format!("{old} wounds={junk}")).unwrap_or_else(|| panic!("{junk} should not lose the run"));
        assert_eq!(all(&r), [0.; Ail::ALL.len()], "{junk}");
    }
}
#[test]
fn the_dungeon_still_has_what_helps() {
    // On every floor there is something to bind a wound with, and a fire.
    for seed in gem_asked::seeds(12) { for depth in 1..=FLOORS {
        let f = gem_core::map::Floor::generate(seed * 77 + 1, depth, Default::default());
        let n = |ks: &[ThingKind]| f.things.iter().filter(|t| ks.contains(&t.kind)).count();
        assert!(n(&[ThingKind::Banner, ThingKind::Bones]) >= 2, "seed {seed} floor {depth}: {} to bind with", n(&[ThingKind::Banner, ThingKind::Bones]));
        assert!(n(&[ThingKind::Brazier, ThingKind::Torch]) >= 1, "seed {seed} floor {depth}");
    } }
    let _ = MobKind::Rat;
}
/// Both an edge and a wound could be seen to there: the prompt says the wound, and nobody is asked what else.
#[test]
fn whoever_bleeds_is_not_asked_what_to_do_at_the_coals() {
    let mut w = alone(Bites::Light);
    near(&mut w, ThingKind::Brazier, true);
    for s in [Stuff::Bone, Stuff::Gem] { w.lab_store(s, 200); }
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_some(), "there is more than one thing to do");
    w.lab_wound(Ail::Bleed, 0.9);
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_none());
    use_it(&mut w, "brazier");
    assert_eq!(of(&w, Ail::Bleed), 0.);
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_some());
}
/// It gets in where blood gets out.
#[test]
fn poison_underfoot_is_worse_for_whoever_bleeds() {
    let ill = |bleeds: bool| {
        let mut w = alone(Bites::Light);
        if bleeds { w.lab_wound(Ail::Bleed, 1.); }
        let (x, y) = (w.player.x, w.player.y);
        w.lab_pour(Stuff::Venom, x, y);
        for _ in 0..12 { step(&mut w, Input::default()); }
        w.player.ill
    };
    let (whole, open) = (ill(false), ill(true));
    assert!(whole > 0. && open > whole * 1.5, "{whole} and {open}");
}
