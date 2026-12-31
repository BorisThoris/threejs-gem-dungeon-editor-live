//! An edge meets what it goes over, there and then, and nothing else.

use gem_core::map::MobKind;
use gem_core::*;
use gem_matter::{Part, V, Zone, plan};

/// Before somebody who stands still, `far` off and turned so far away from them, looking so far up.
fn before(far: f32, turned: f32, who: impl Fn(&mut World)) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    who(&mut w);
    let p = &mut w.player;
    (p.x, p.y, p.face, p.weapon) = (9.5 + far, 6., std::f32::consts::PI + turned, Weapon::Sword);
    (p.px, p.py) = (p.x, p.y);
    w
}
fn guard(clad: bool) -> impl Fn(&mut World) { move |w| { w.lab_guard(9.5, 6., clad); let m = w.mobs.last_mut().unwrap(); m.set(Mode::Stagger); (m.timer, m.face) = (9., 0.); } }
/// Let the assigned hand finish its pass before testing the blow.
fn wait_for_grip(w: &mut World) {
    let still = Input { aim: Some(w.player.face), ..Input::default() };
    while w.time < w.player.ready_at { w.step(&still); }
}
/// One blow at the height `pitch`, until `done` or for a second.
fn strikes(w: &mut World, pitch: f32, mut done: impl FnMut(&World) -> bool) {
    let aim = Some(w.player.face);
    for n in 0..60 { w.step(&Input { attack: n == 0, aim, pitch, ..Input::default() }); if done(w) { return; } }
}
/// Where the places are that it lost, as it stands.
fn gone(m: &Mob) -> Vec<V> {
    let (f, mut at, mut spare): (_, Vec<Part>, _) = (m.figure(), vec![], [vec![], vec![]]);
    m.stand(1., &mut at, &mut spare);
    plan(f).slots.iter().zip(&m.body.skin).filter(|(s, k)| !k.held && s.zone != Zone::Held).map(|(s, _)| at[s.part as usize].put(s.at)).collect()
}

#[test]
fn a_blow_goes_in_where_it_is_aimed() {
    // Low and high: what goes is near there, and not the far end of whoever is struck.
    let height = |pitch: f32| {
        let mut w = before(1.3, 0., guard(false));
        strikes(&mut w, pitch, |w| w.events.iter().any(|e| e.kind == Ev::Hit));
        let g = gone(&w.mobs[0]);
        assert!(!g.is_empty(), "nothing went at {pitch}");
        g.iter().map(|v| v.2).sum::<f32>() / g.len() as f32
    };
    let (high, low) = (height(0.), height(-0.55));
    assert!(high > low + 0.3, "{high} and {low}");
}
/// Whether the weapon comes down already: from there on the arm has chosen its line.
fn comes_down(p: &Player) -> bool { let (from, lands) = (gem_matter::hands::LIVE_SPAN.0, gem_matter::hands::BLOW_LANDS); p.act == Act::Attack && p.act_t / p.swing_times().0 * lands >= from }
/// Whoever is on their feet and leaves the line after the arm has chosen it is missed, to whichever side, and the line stays where it was. Whoever
/// stays is struck.
#[test]
fn whoever_steps_aside_of_their_own_accord_is_not_followed() {
    for (arm, clad, far, goes) in [(Weapon::Axe, false, 1.2, 4.5), (Weapon::Axe, true, 1.8, 6.), (Weapon::Maul, false, 1.2, 4.5), (Weapon::Maul, true, 1.8, -6.)] {
        for speed in [0., goes] {
            let mut w = before(far, 0., |w| { w.lab_guard(9.5, 6., clad); w.mobs[0].face = 0.; });
            w.player.weapons.push(arm);
            w.player.weapon = arm;
            let (aim, mut line, mut hit) = (Some(w.player.face), None, false);
            for n in 0..50 {
                let m = &mut w.mobs[0];
                m.set(Mode::Idle);
                if line.is_some() { m.y += speed * tuning::DT; m.py = m.y; }
                w.step(&Input { attack: n == 0, aim, ..Input::default() });
                hit |= w.events.iter().any(|e| e.kind == Ev::Hit);
                w.events.clear();
                if hit || line.is_some() && w.player.act != Act::Attack { break; }
                if comes_down(&w.player) { let lean = w.player.swing.lean; assert_eq!(*line.get_or_insert(lean), lean, "{arm:?}: the line goes after them"); }
            }
            assert!(line.is_some(), "{arm:?} never comes down");
            assert_eq!(hit, speed == 0., "{arm:?} from {far}, clad {clad}, who goes {speed} tiles a second");
        }
    }
}
/// The edge as it is drawn when it sticks lies over the wound, and not beside it.
#[test]
fn the_edge_is_where_the_wound_is() {
    for clad in [false, true] { for (far, pitch) in [(1., -0.12), (1.3, -0.15), (1.3, -0.5)] {
        let mut w = before(far, 0., guard(clad));
        strikes(&mut w, pitch, |w| w.events.iter().any(|e| e.kind == Ev::Hit));
        let (p, info) = (&w.player, w.player.holds());
        let u = if p.act_t < info.windup { p.act_t / info.windup * 3. / 7. } else { 3. / 7. + (p.act_t - info.windup) / info.recovery * 4. / 7. };
        let (at, turn) = gem_matter::hands::grip(gem_matter::Figure::ArmSword, gem_matter::Act::Attack, u);
        let on = |v: V| (v.1 / v.0 * tuning::contact::SEEN, v.2 / v.0 * tuning::contact::SEEN);
        let edge: Vec<(f32, f32)> = (2..=9).map(|k| on(at + turn.go(V(0., 0., k as f32 * 0.1)))).collect();
        let ((s, c), (up, flat)) = ((p.face + p.swing.lean.0).sin_cos(), (pitch + p.swing.lean.1).sin_cos());
        let eye = V(p.x, p.y, p.eyes());
        let seen = |v: V| { let d = v - eye; let x = d.dot(V(c * flat, s * flat, up)); (d.dot(V(-s, c, 0.)) / x, d.dot(V(-c * up, -s * up, flat)) / x) };
        let near = gone(&w.mobs[0]).iter().map(|v| { let q = seen(*v); edge.iter().map(|e| (e.0 - q.0).hypot(e.1 - q.1)).fold(f32::MAX, f32::min) }).fold(f32::MAX, f32::min);
        println!("clad {clad}, {far} off at {pitch}: {near:.3} from the edge, at {u:.3}");
        assert!(near < 0.08, "clad {clad}, {far} off at {pitch}: the nearest place that went is {near} from the edge");
    } }
}
/// The point goes in on the line one looks along, from where the camera stands, whether one stands up or bends low.
#[test]
fn the_eye_that_aims_is_the_eye_that_sees() {
    for low in [false, true] {
        let mut w = before(1.2, 0., guard(false));
        (w.mobs[0].hp, w.mobs[0].max_hp) = (90, 90);
        w.player.weapons.push(Weapon::Spear);
        assert!(w.equip_in(gem_core::wield::Hand::Right, Weapon::Spear).is_empty());
        wait_for_grip(&mut w);
        if low { (w.player.motion.low, w.player.motion.bend) = (true, 1.); }
        let eyes = w.player.eyes();
        assert_eq!(eyes < tuning::EYE_H, low);
        // At the same chest from either height.
        let pitch = ((1. - eyes) / 1.2).atan();
        strikes(&mut w, pitch, |w| w.events.iter().any(|e| e.kind == Ev::Hit));
        let g = gone(&w.mobs[0]);
        assert!(!g.is_empty(), "nothing went, low {low}");
        let over = g.iter().map(|v| v.2 - (eyes + pitch.tan() * (w.player.x - v.0))).sum::<f32>() / g.len() as f32;
        assert!(over.abs() < 0.05, "low {low}: the hole is {over} over the line of sight");
    }
}
#[test]
fn whoever_is_struck_stops_with_the_blade_and_nothing_else_does() {
    let mut w = before(1.3, 0., guard(false));
    strikes(&mut w, -0.15, |w| w.events.iter().any(|e| e.kind == Ev::Hit));
    let (t, act, m) = (w.time, w.player.act_t, w.mobs[0].t);
    assert!(w.mobs[0].stuck > 0. && w.player.swing.hold > 0.);
    w.step(&Input::default());
    assert!(w.time > t && w.player.act_t == act && w.mobs[0].t == m);
    for _ in 0..12 { w.step(&Input::default()); }
    assert!(w.player.act_t > act && w.mobs[0].t > m);
}
#[test]
fn an_arm_goes_down_to_a_rat() {
    let mut w = before(1., 0., |w| { w.lab_beast(MobKind::Rat, 9.5, 6.); });
    let mut hit = false;
    strikes(&mut w, 0., |w| { hit |= w.events.iter().any(|e| e.kind == Ev::Hit); hit });
    assert!(hit && w.player.swing.lean.1 < -0.2, "{hit} {:?}", w.player.swing);
}
/// Whoever draws the body and the arm has the place and the push from the blow itself, and not from a guess of their own.
#[test]
fn a_blow_says_whom_it_pushed_and_where_and_how_hard() {
    let mut w = before(0.9, 0., guard(false));
    let mut told = vec![];
    strikes(&mut w, 0., |w| { told.extend_from_slice(w.felt()); !told.is_empty() });
    let f = *told.first().expect("the blow lands");
    let m = &w.mobs[0];
    assert_eq!(f.who, m.id);
    assert!((f.at.0 - m.x).hypot(f.at.1 - m.y) < 0.6 && f.at.2 > 0.1, "{f:?} at a body that stands at {}, {}", m.x, m.y);
    let kilos = w.player.gear.like(w.player.weapon).carry_kg();
    assert!(f.kilos() > kilos && f.newton_seconds() > 3. * kilos, "{} kg, {} Ns", f.kilos(), f.newton_seconds());
    w.step(&Input::default());
    assert!(w.felt().is_empty(), "a push is told of once");
}

#[test]
fn iron_throws_a_blade_back_and_flesh_does_not() {
    let back = |clad: bool| { let mut w = before(1.3, 0., guard(clad)); strikes(&mut w, -0.15, |w| w.events.iter().any(|e| e.kind == Ev::Hit)); w.player.swing.back };
    let (iron, bone) = (back(true), back(false));
    assert!(iron > bone + 0.2, "{iron} and {bone}");
}

#[test]
fn a_heavy_and_a_forged_contact_share_the_pause_of_a_light_blade() {
    for heavy in [false, true] {
        let mut w = before(1.3, 0., guard(false));
        if !heavy { w.player.loot.put(Weapon::Sword, gem_core::make::Make::roll(3, 1, Weapon::Sword)); }
        let aim = Some(w.player.face);
        for n in 0..60 {
            w.step(&Input { heavy: heavy && n == 0, attack: !heavy && n == 0, aim, ..Input::default() });
            if w.events.iter().any(|e| e.kind == Ev::Hit) { break; }
        }
        let (t, act, target) = (w.time, w.player.act_t, w.mobs[0].t);
        assert!(w.mobs[0].stuck > 0. && w.player.swing.hold > 0., "heavy {heavy}");
        w.step(&Input::default());
        assert!(w.time > t && w.player.act_t == act && w.mobs[0].t == target);
    }
}


#[test]
fn the_forged_edge_and_the_heavy_edge_follow_a_low_target() {
    use gem_core::wield::Hand;
    for (hand, heavy) in Hand::ALL.into_iter().flat_map(|hand| [false, true].map(|heavy| (hand, heavy))) {
        let mut w = before(1.3, 0., |w| {
            w.lab_beast(MobKind::Rat, 9.5, 6.);
            w.mobs[0].set(Mode::Stagger);
            w.mobs[0].timer = 9.;
        });
        let weapon = if heavy {
            w.player.weapons.push(Weapon::Axe);
            w.player.weapon = Weapon::Axe;
            Weapon::Axe
        } else {
            w.player.loot.put(Weapon::Sword, gem_core::make::Make::roll(3, 1, Weapon::Sword));
            Weapon::Sword
        };
        assert!(w.equip_in(hand, weapon).is_empty());
        wait_for_grip(&mut w);
        let aim = Some(w.player.face);
        let mut hit = false;
        for n in 0..90 {
            w.events.clear();
            w.step(&Input { heavy: heavy && n == 0, attack: hand == Hand::Right && !heavy && n == 0,
                offhand: hand == Hand::Left && n == 0, aim, ..Input::default() });
            hit = w.events.iter().any(|e| e.kind == Ev::Hit);
            if hit { break; }
        }
        assert!(hit && w.player.swing.lean.1 < -0.2 && w.player.weapon_hand() == hand, "{hand:?}, heavy {heavy}, hit {hit}, {:?}", w.player.swing);
    }
}

#[test]
fn a_crate_stops_a_blow_aimed_at_a_rat_behind_it() {
    use gem_core::map::ThingKind;
    let mut w = before(1.7, 0., |w| {
        w.lab_beast(MobKind::Rat, 9.5, 6.);
        let m = &mut w.mobs[0];
        m.set(Mode::Stagger);
        m.timer = 9.;
    });
    let crate_id = w.floor.add_thing(ThingKind::Crate, 10., 6., 0).id;
    let hp = w.mobs[0].hp;
    strikes(&mut w, -0.72, |w| w.events.iter().any(|e| e.kind == Ev::Swing));
    assert_eq!(w.mobs[0].hp, hp, "the crate is still between the hand and the rat");
    assert!(w.prop(crate_id).is_some() || w.floor.things[crate_id].gone, "the crate took the blow");
}

#[test]
fn the_blade_can_reach_over_low_cover() {
    use gem_core::map::ThingKind;
    let mut w = before(1.7, 0., guard(false));
    w.floor.add_thing(ThingKind::Crate, 10., 6., 0);
    strikes(&mut w, 0., |w| w.events.iter().any(|e| e.kind == Ev::Swing));
    assert!(w.events.iter().any(|e| e.kind == Ev::Hit), "the blow can reach a guard's upper body above a crate");
}

#[test]
fn a_sword_meets_a_wall_and_rebounds_without_a_body_there() {
    let mut w = before(1.3, 0., |_| {});
    w.lab_stand(9.5, 2.65);
    w.player.face = -std::f32::consts::FRAC_PI_2;
    strikes(&mut w, 0., |w| w.events.iter().any(|e| e.kind == Ev::Swing));
    assert!(w.player.swing.bounces(), "stone stops the blade: {:?}", w.player.swing);
}

#[test]
fn a_point_must_be_lowered_to_strike_a_rat() {
    for (weapon, lowered) in [(Weapon::Spear, -0.39), (Weapon::Greatsword, -0.54)] {
        let hit = |pitch| {
            let mut w = before(1.7, 0., |w| {
                w.lab_beast(MobKind::Rat, 9.5, 6.);
                w.mobs[0].set(Mode::Stagger);
                w.mobs[0].timer = 9.;
            });
            w.player.weapons.push(weapon);
            assert!(w.equip_in(gem_core::wield::Hand::Right, weapon).is_empty());
            for _ in 0..50 { w.step(&Input::default()); }
            w.events.clear();
            strikes(&mut w, pitch, |w| w.events.iter().any(|e| e.kind == Ev::Hit));
            w.events.iter().any(|e| e.kind == Ev::Hit)
        };
        assert!(!hit(0.), "{weapon:?} passes above the rat");
        assert!(hit(lowered), "{weapon:?} reaches the rat when lowered");
    }
}

/// One light thrust at a guard who stands so far off and so many degrees to the right of the sight: whether it struck.
fn thrust_strikes(weapon: Weapon, far: f32, right: f32) -> bool {
    let mut w = before(far, -right.to_radians(), guard(false));
    w.player.weapons.push(weapon);
    assert!(w.equip_in(gem_core::wield::Hand::Right, weapon).is_empty());
    wait_for_grip(&mut w);
    w.events.clear();
    let mut hit = false;
    strikes(&mut w, -0.1, |w| { hit |= w.events.iter().any(|e| e.kind == Ev::Hit); hit });
    hit
}

/// The greatsword lands to the left of the sight. Until then it is drawn across whoever stands to the right of it.
#[test]
fn a_point_strikes_whoever_it_passes_through_on_its_way_out() {
    assert!(thrust_strikes(Weapon::Greatsword, 1.7, 0.), "where it lands");
    assert!(thrust_strikes(Weapon::Greatsword, 1.7, 20.), "and where it went through");
    assert!(!thrust_strikes(Weapon::Greatsword, 1.7, 60.), "but nobody it was never near");
}

#[test]
fn a_point_strikes_nobody_beyond_its_length() {
    for weapon in [Weapon::Spear, Weapon::Greatsword, Weapon::Knife] {
        for right in [-20., -10., 0., 10., 20.] {
            assert!(!thrust_strikes(weapon, weapon.info().reach + 0.8, right), "{weapon:?} at {right} degrees");
        }
    }
}

#[test]
fn the_point_can_clear_the_crate_and_stops_at_the_first_guard() {
    use gem_core::map::ThingKind;
    use gem_core::wield::Hand;
    for hand in Hand::ALL {
        let mut w = before(2.5, 0., guard(false));
        w.lab_guard(10.15, 6., false);
        for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; }
        let crate_id = w.floor.add_thing(ThingKind::Crate, 10.9, 6., 0).id;
        w.player.weapon = Weapon::Spear;
        w.player.weapons.push(Weapon::Spear);
        assert!(w.equip_in(hand, Weapon::Spear).is_empty());
        wait_for_grip(&mut w);
        let hp = w.mobs[0].hp;
        let aim = Some(w.player.face);
        for n in 0..60 {
            w.step(&Input { attack: hand == Hand::Right && n == 0, offhand: hand == Hand::Left && n == 0,
                aim, pitch: 0.25, ..Input::default() });
            if w.events.iter().any(|e| e.kind == Ev::Swing) { break; }
        }
        assert!(w.prop(crate_id).is_none() && !w.floor.things[crate_id].gone, "{hand:?}: the point cleared the crate");
        assert_eq!(w.mobs[0].hp, hp, "{hand:?}: the farther guard is protected");
        assert!(w.mobs[1].hp < hp, "{hand:?}: the nearer guard takes the hit");
    }
}

#[test]
fn the_button_releases_a_light_or_charged_blow() {
    for heavy in [false, true] {
        let mut w = before(1.3, 0., guard(false));
        let aim = Some(w.player.face);
        let held = if heavy { (w.player.charge_time() * 60.) as usize + 3 } else { 3 };
        for _ in 0..held { w.step(&Input { combat: true, attack: true, aim, ..Input::default() }); }
        assert_eq!(w.player.act, Act::Charge);
        assert!(w.events.iter().all(|e| e.kind != Ev::Swing));
        let who = w.player.weapon;
        w.step(&Input { aim, ..Input::default() });
        assert_eq!((w.player.act, w.player.arms.heavy()), (Act::Attack, heavy), "{who:?}");
        for _ in 0..34 { w.step(&Input { aim, ..Input::default() }); }
        assert!(w.events.iter().any(|e| e.kind == Ev::Hit));
    }
}

#[test]
fn the_guard_deflects_only_a_timed_attack_in_front() {
    use gem_core::wield::Hand;
    for hand in Hand::ALL {
        for (early, away) in [(false, false), (true, false), (false, true)] {
            let mut w = before(1.3, if away { std::f32::consts::PI } else { 0. }, guard(false));
            assert!(w.equip_in(hand, Weapon::Sword).is_empty());
            wait_for_grip(&mut w);
            w.player.safe_until = 0.;
            let aim = Some(w.player.face);
            let hearts = w.player.lives;
            w.step(&Input { combat: true, aim, ..Input::default() });
            assert_eq!(w.player.act, Act::Parry);
            if !early { for _ in 0..5 { w.step(&Input { aim, ..Input::default() }); } }
            let guard = &mut w.mobs[0];
            guard.set(Mode::Windup);
            (guard.t, guard.since) = (9., 9.);
            w.step(&Input { aim, ..Input::default() });
            let caught = !early && !away;
            assert_eq!(w.player.lives == hearts, caught, "{hand:?}: early {early}, away {away}");
            let clashes: Vec<_> = w.events.iter().filter_map(|e| e.parry()).collect();
            assert_eq!(clashes, if caught { vec![(0, hand, Weapon::Sword)] } else { vec![] });
            if caught {
                assert_eq!(w.mobs[0].mode, Mode::Stagger);
                let tap = if hand == Hand::Right { Input { combat: true, attack: true, aim, ..Input::default() } }
                    else { Input { offhand: true, offhand_draw: true, aim, ..Input::default() } };
                w.step(&tap);
                assert!(w.player.arms.quick && w.player.act == Act::Attack);
            }
        }
    }
}

#[test]
fn holding_the_other_button_commits_once_unless_a_shield_is_ready() {
    use gem_core::wield::{Hand, Support};
    for shield in [false, true] {
        let mut w = before(1.3, 0., |_| {});
        if shield { w.lab_shield(None); assert!(w.ready_support(Hand::Left, Support::Shield).is_empty()); }
        let aim = Some(w.player.face);
        let mut swings = 0;
        for _ in 0..130 {
            w.events.clear();
            w.step(&Input { combat: true, aim, ..Input::default() });
            swings += w.events.iter().filter(|e| e.kind == Ev::Swing).count();
        }
        assert_eq!(swings, usize::from(!shield));
        if shield { assert!(w.player.guards()); }
    }
}

#[test]
fn the_drawn_blow_survives_an_exact_save() {
    let mut w = before(1.3, 0., guard(false));
    let aim = Some(w.player.face);
    // The last of the hold steps to the right, and so the cut comes from there.
    for n in 0..24 { w.step(&Input { combat: true, attack: true, aim, my: if n == 23 { -1. } else { 0. }, ..Input::default() }); }
    assert_eq!(w.player.act, Act::Charge);
    w.events.clear();
    let mut copy = World::save_unpack(&w.save_pack()).0.expect("the charge is in the save");
    for n in 0..48 {
        let input = Input { aim, ..Input::default() };
        w.step(&input);
        copy.step(&input);
        if n == 0 {
            assert!(w.player.arms.charged() && copy.player.arms.charged());
            for w in [&w, &copy] { assert_eq!(w.player.blow_motion(Weapon::Sword), gem_matter::Act::Reap); }
        }
        w.events.clear();
        copy.events.clear();
    }
    assert_eq!(w.save_differs(&copy), None);
}

#[test]
fn the_primary_button_can_still_lower_a_right_hand_shield() {
    use gem_core::wield::{Hand, Support};
    let mut w = before(1.3, 0., |_| {});
    w.lab_shield(None);
    assert!(w.ready_support(Hand::Right, Support::Shield).is_empty());
    let aim = Some(w.player.face);
    w.step(&Input { combat: true, attack: true, aim, ..Input::default() });
    assert!(w.player.shield_lowered(Hand::Right));
    w.step(&Input { aim, ..Input::default() });
    w.step(&Input { combat: true, aim, ..Input::default() });
    assert!(!w.player.shield_lowered(Hand::Right));
}

/// Holds the primary to full weight and releases it into the pose the renderer reads.
fn charges(w: &mut World, pitch: f32) {
    let aim = Some(w.player.face);
    let ticks = (w.player.charge_time() / tuning::DT).ceil() as usize + 2;
    for _ in 0..ticks { w.step(&Input { combat: true, attack: true, aim, pitch, ..Input::default() }); }
    assert_eq!(w.player.act, Act::Charge);
    w.step(&Input { aim, pitch, ..Input::default() });
    assert!(w.player.arms.charged());
}

/// Holds the blow of that hand to its full weight and lets it go. At the end of the hold one steps so far ahead and to the right, and looks so
/// far round and up from where it was drawn.
fn draws(w: &mut World, hand: gem_core::wield::Hand, aims: bool, (ahead, right): (f32, f32), (round, up): (f32, f32)) -> gem_matter::Act {
    let main = hand == gem_core::wield::Hand::Right;
    let face = w.player.face;
    let (s, c) = face.sin_cos();
    let hold = Input { combat: main, attack: main, offhand: !main, offhand_draw: !main, aim: aims.then_some(face), ..Input::default() };
    w.step(&hold);
    assert_eq!(w.player.act, Act::Charge, "{hand:?}");
    while w.player.act_t < w.player.charge_time() { w.step(&hold); }
    let aim = aims.then_some(face + round);
    w.step(&Input { mx: ahead * c - right * s, my: ahead * s + right * c, aim, pitch: up, ..hold });
    w.step(&Input { aim, pitch: up, ..Input::default() });
    assert!(w.player.arms.charged() && w.player.weapon_hand() == hand);
    w.player.blow_motion(w.player.weapon)
}
/// Somebody with that weapon in that hand and nobody before them.
fn armed(weapon: Weapon, hand: gem_core::wield::Hand) -> World {
    let mut w = before(1.3, 0., |_| {});
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    assert!(w.equip_in(hand, weapon).is_empty());
    for _ in 0..45 { w.step(&Input::default()); }
    w
}

#[test]
fn a_step_to_the_side_chooses_the_side_of_a_charged_cut() {
    use gem_core::wield::Hand::{Left, Right};
    use gem_matter::Act::{Charge, Fell, Reap, Stir};
    // From the left, from the right and from above, as the player sees it. The left hand is the right one mirrored.
    for (weapon, hand, from) in [(Weapon::Sword, Right, [Charge, Reap, Fell]), (Weapon::Sword, Left, [Reap, Charge, Fell]), (Weapon::Maul, Right, [Stir, Reap, Fell])] {
        for (step, motion) in [((0., -1.), from[0]), ((0., 1.), from[1]), ((0.7, 0.7), from[1]), ((1., 0.), from[2]), ((0., 0.), Charge), ((-1., 0.), Charge)] {
            let mut w = armed(weapon, hand);
            assert_eq!(draws(&mut w, hand, true, step, (0., 0.)), motion, "{weapon:?} {hand:?} {step:?}");
        }
    }
    // Whoever stands on the side it comes from is met first.
    for (right, side) in [(-1., 6.4), (1., 5.6)] {
        let mut w = before(1.4, 0., |w| {
            w.lab_guard(9.5, 6.4, false);
            w.lab_guard(9.8, 5.6, false);
            for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; m.face = 0.; }
        });
        let aim = Some(w.player.face);
        for _ in 0..45 { w.step(&Input { aim, ..Input::default() }); }
        w.events.clear();
        draws(&mut w, Right, true, (0., right), (0., -0.25));
        for _ in 0..60 {
            if w.events.iter().any(|e| e.kind == Ev::Swing) { break; }
            w.step(&Input { aim, pitch: -0.25, ..Input::default() });
        }
        let first = w.events.iter().find(|e| e.kind == Ev::Hit).expect("somebody is struck");
        assert!((first.y - 6.) * (side - 6.) > 0., "stepping {right} meets {} first", first.y);
    }
}

#[test]
fn a_step_chooses_the_side_with_no_aim_given_too() {
    use gem_core::wield::Hand::Right;
    use gem_matter::Act::{Charge, Fell, Reap};
    for (step, motion) in [((0., -1.), Charge), ((0., 1.), Reap), ((1., 0.), Fell)] {
        let mut w = armed(Weapon::Sword, Right);
        assert_eq!(draws(&mut w, Right, false, step, (0., 0.)), motion, "{step:?}");
    }
}

#[test]
fn a_turn_of_the_mouse_wins_over_the_step() {
    use gem_core::wield::Hand::Right;
    use gem_matter::Act::{Charge, Fell, Reap};
    let ahead = (1., 0.);
    for (step, turn, motion) in [(ahead, (-0.3, 0.), Charge), (ahead, (0.3, 0.), Reap), ((0., 1.), (-0.3, 0.), Charge), ((0., 1.), (0., 0.4), Fell),
        // Too little of a turn to say anything, and a look down, which says nothing.
        (ahead, (0.05, 0.), Fell), ((0., 1.), (0., -0.4), Reap)] {
        let mut w = armed(Weapon::Sword, Right);
        assert_eq!(draws(&mut w, Right, true, step, turn), motion, "{step:?} {turn:?}");
    }
}

#[test]
fn a_click_is_the_same_blow_wherever_one_steps() {
    use gem_core::arsenal::Side;
    for (mx, my) in [(0., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
        let mut w = armed(Weapon::Sword, gem_core::wield::Hand::Right);
        let aim = Some(w.player.face);
        for n in 0..4 { w.step(&Input { combat: n < 3, attack: n < 3, mx, my, aim, ..Input::default() }); }
        assert_eq!(w.player.act, Act::Attack);
        assert_eq!((w.player.blow_motion(Weapon::Sword), w.player.arms.drawn.side), (gem_matter::Act::Attack, Side::Own), "{mx} {my}");
    }
}

#[test]
fn the_charged_pose_lands_for_each_stock_melee_weapon() {
    use gem_matter::Act::Charge;
    for (weapon, far, pitch) in [(Weapon::Sword, 1.4, -0.15), (Weapon::Axe, 1.4, -0.15), (Weapon::Maul, 1.35, -0.15),
        (Weapon::Greatsword, 1.7, 0.), (Weapon::Spear, 2.4, 0.), (Weapon::Bill, 1.6, -0.15), (Weapon::Knife, 1.0, -0.2),
        (Weapon::Pick, 1.25, -0.15), (Weapon::Staff, 1.5, -0.15), (Weapon::Flail, 1.5, -0.15)] {
        let mut w = before(far, 0., guard(false));
        w.player.weapon = weapon;
        if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
        let hp = w.mobs[0].hp;
        let aim = Some(w.player.face);
        charges(&mut w, pitch);
        assert_eq!(w.player.blow_motion(weapon), Charge);
        for _ in 0..60 {
            if w.mobs[0].hp < hp { break; }
            w.step(&Input { aim, pitch, ..Input::default() });
        }
        assert!(w.mobs[0].hp < hp, "{weapon:?} misses at {far} with pitch {pitch}");
    }
}

#[test]
fn the_swords_charge_cuts_across_what_its_special_cannot_reach() {
    let mut cut = before(1.35, 0., |w| {
        guard(false)(w);
        let m = &mut w.mobs[0];
        (m.y, m.py) = (6.70, 6.70);
    });
    let mut thrust = cut.clone();
    let pitch = -0.15;
    for (w, charged) in [(&mut cut, true), (&mut thrust, false)] {
        let aim = Some(w.player.face);
        let hp = w.mobs[0].hp;
        if charged { charges(w, pitch); }
        else { for _ in 0..23 { w.step(&Input { combat: true, aim, pitch, ..Input::default() }); } }
        assert_eq!(w.player.blow_motion(Weapon::Sword), if charged { gem_matter::Act::Charge } else { gem_matter::Act::Open });
        for _ in 0..55 {
            if w.mobs[0].hp < hp { break; }
            w.step(&Input { aim, pitch, ..Input::default() });
        }
        assert_eq!(w.mobs[0].hp < hp, charged);
    }
}

#[test]
fn the_maul_charge_passes_under_a_roof_that_stops_its_special() {
    for charged in [false, true] {
        let mut w = before(1.35, 0., guard(false));
        w.player.weapon = Weapon::Maul;
        if !w.player.weapons.contains(&Weapon::Maul) { w.player.weapons.push(Weapon::Maul); }
        let under = w.floor.idx(w.player.x, w.player.y);
        w.floor.ceil[under] = 1.9;
        let (aim, pitch) = (Some(w.player.face), -0.15);
        let hp = w.mobs[0].hp;
        if charged { charges(&mut w, pitch); }
        else { for _ in 0..23 { w.step(&Input { combat: true, aim, pitch, ..Input::default() }); } }
        for _ in 0..64 { w.step(&Input { aim, pitch, ..Input::default() }); }
        assert_eq!(w.mobs[0].hp < hp, charged);
        assert_eq!(w.notice.contains("ceiling"), !charged);
    }
}

#[test]
fn the_light_blade_stops_at_its_first_body() {
    use gem_core::wield::Hand;
    for weapon in [Weapon::Sword, Weapon::Axe] {
        for hand in Hand::ALL {
            for reverse in [false, true] {
                let mut w = before(1.3, 0., |w| {
                    let side = if hand == Hand::Right { -1. } else { 1. };
                    let ys = [6. + side * 0.4, 6. - side * 0.4];
                    for j in 0..2 {
                        w.lab_guard(9.5, ys[if reverse { 1 - j } else { j }], false);
                        let m = w.mobs.last_mut().unwrap();
                        m.set(Mode::Stagger);
                        m.timer = 9.;
                        m.face = 0.;
                    }
                });
                if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
                assert!(w.equip_in(hand, weapon).is_empty());
                for _ in 0..45 { w.step(&Input::default()); }
                let hp = [w.mobs[0].hp, w.mobs[1].hp];
                let aim = Some(w.player.face);
                w.events.clear();
                for n in 0..85 {
                    w.step(&Input { combat: hand == Hand::Right && n < 3, attack: hand == Hand::Right && n < 3, offhand: hand == Hand::Left && n < 3,
                        offhand_draw: hand == Hand::Left && n < 3, aim, pitch: -0.15, ..Input::default() });
                    if w.events.iter().any(|e| e.kind == Ev::Swing) { break; }
                }
                assert_eq!(w.player.weapon, weapon);
                assert!(!w.player.arms.heavy() && w.player.weapon_hand() == hand, "{weapon:?} {hand:?}: {:?}", w.player.arms);
                let hit = [w.mobs[0].hp < hp[0], w.mobs[1].hp < hp[1]];
                assert_eq!(hit, [!reverse, reverse], "{weapon:?} {hand:?} reverse {reverse}, held {:?}, forge {}, impact {:?}", w.player.holds().name, w.player.loot.get(weapon).is_some(), w.events.iter().filter(|e| matches!(e.kind, Ev::Swing | Ev::Hit)).map(|e| (e.kind, e.y, e.n)).collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn the_light_blade_only_chips_a_crate_it_reaches() {
    use gem_core::map::ThingKind;
    for lowered in [false, true] {
        let mut w = before(1.5, 0., |_| {});
        let id = w.floor.add_thing(ThingKind::Crate, 9.5, 6., 0).id;
        strikes(&mut w, if lowered { -0.7 } else { 0.18 }, |_| false);
        assert_eq!(w.prop(id).is_some() || w.floor.things[id].gone, lowered, "lowered {lowered}");
    }
}

#[test]
fn a_forged_or_committed_edge_only_chips_a_crate_it_reaches() {
    use gem_core::map::ThingKind;
    for (weapon, motion) in [(Weapon::Sword, gem_matter::Act::Attack), (Weapon::Sword, gem_matter::Act::Charge), (Weapon::Axe, gem_matter::Act::Open)] {
        for lowered in [false, true] {
            let mut w = before(1.4, 0., |_| {});
            assert!(w.equip_in(gem_core::wield::Hand::Right, weapon).is_empty());
            if motion == gem_matter::Act::Attack {
                w.player.loot.put(weapon, gem_core::make::Make::roll(3, 1, weapon));
            }
            let id = w.floor.add_thing(ThingKind::Crate, 9.5, 6., 0).id;
            let (aim, pitch) = (Some(w.player.face), if lowered { -0.5 } else { 0.4 });
            for _ in 0..45 { w.step(&Input { aim, pitch, ..Input::default() }); }
            w.events.clear();
            if motion == gem_matter::Act::Charge { charges(&mut w, pitch); }
            for n in 0..120 {
                w.step(&Input { attack: motion == gem_matter::Act::Attack && n == 0,
                    heavy: motion == gem_matter::Act::Open && n == 0, aim, pitch, ..Input::default() });
                if w.events.iter().any(|e| e.kind == Ev::Swing) { break; }
            }
            assert!(w.events.iter().any(|e| e.kind == Ev::Swing), "{weapon:?} {motion:?}: no swing");
            assert_eq!(w.player.blow_motion(weapon), motion);
            assert_eq!(w.prop(id).is_some() || w.floor.things[id].gone, lowered, "{weapon:?} {motion:?}, lowered {lowered}");
            if lowered { assert!(w.player.swing.met > 0. || w.floor.things[id].gone, "the edge pauses against the crate"); }
        }
    }
}

#[test]
fn the_charged_edge_can_reach_a_farther_guard_first() {
    let mut w = before(1.4, 0., |w| {
        w.lab_guard(9.5, 6.4, false);
        w.lab_guard(9.8, 5.6, false);
        for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; m.face = 0.; }
    });
    let (aim, pitch) = (Some(w.player.face), -0.25);
    for _ in 0..45 { w.step(&Input { aim, pitch, ..Input::default() }); }
    // The guards have made room for one another before the swing.
    let [farther, nearer] = [0, 1].map(|i| (w.mobs[i].x, w.mobs[i].y));
    let reach = |(x, y): (f32, f32)| (x - w.player.x).hypot(y - w.player.y);
    assert!(reach(farther) > reach(nearer));
    w.events.clear();
    charges(&mut w, pitch);
    for _ in 0..60 {
        w.step(&Input { aim, pitch, ..Input::default() });
        if w.events.iter().any(|e| e.kind == Ev::Swing) { break; }
    }
    let order: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Hit).map(|e| (e.x, e.y)).collect();
    assert_eq!(order, [farther, nearer], "the right hand's charged cut goes across the farther guard first");
}

/// Ready the last cut of a chain in empty air, so the first cuts never touch its target.
fn before_link(weapon: Weapon, strike: u8, hand: gem_core::wield::Hand) -> World {
    let mut w = before(1.4, 0., |_| {});
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    assert!(w.equip_in(w.player.weapon_hand(), weapon).is_empty());
    assert!(w.equip_in(hand, weapon).is_empty());
    let aim = Some(w.player.face);
    let hold = Input { aim, ..Input::default() };
    for _ in 0..60 { w.step(&hold); w.events.clear(); }
    for beat in 1..strike {
        w.step(&Input { attack: hand == gem_core::wield::Hand::Right, offhand: hand == gem_core::wield::Hand::Left, ..hold });
        assert_eq!(w.player.arms.beat, beat, "{weapon:?} {hand:?}");
        for _ in 0..150 {
            w.step(&hold);
            w.events.clear();
            if w.time >= w.player.ready_at && w.player.act != Act::Attack { break; }
        }
    }
    w
}

fn linked_cut(w: &mut World, hand: gem_core::wield::Hand, pitch: f32, beat: u8) {
    use gem_core::wield::Hand;
    let aim = Some(w.player.face);
    w.step(&Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, aim, pitch, ..Input::default() });
    assert_eq!(w.player.arms.beat, beat);
    for _ in 0..150 {
        if w.events.iter().any(|e| e.kind == Ev::Swing) { return; }
        w.step(&Input { aim, pitch, ..Input::default() });
    }
    panic!("{:?} {hand:?} never made its {beat} cut", w.player.weapon);
}

#[test]
fn the_linked_edge_can_go_over_a_crate() {
    use gem_core::{map::ThingKind, wield::Hand};
    for (weapon, beat) in [(Weapon::Sword, 2), (Weapon::Axe, 3), (Weapon::Greatsword, 2),
        (Weapon::Maul, 2), (Weapon::Bill, 3), (Weapon::Flail, 3), (Weapon::Spear, 2), (Weapon::Knife, 2), (Weapon::Pick, 2)] {
        for hand in Hand::ALL {
            let mut w = before_link(weapon, beat, hand);
            let d = if weapon == Weapon::Knife { 0.9 } else { 1.4 };
            let id = w.floor.add_thing(ThingKind::Crate, w.player.x - d, 6., 0).id;
            linked_cut(&mut w, hand, 0.4, beat);
            assert!(w.prop(id).is_none() && !w.floor.things[id].gone, "{weapon:?} {hand:?} cut {beat} went over the crate");
        }
    }
}

#[test]
fn the_linked_return_and_finishing_points_still_meet_low_cover() {
    use gem_core::{map::ThingKind, wield::Hand};
    for (weapon, beat, d) in [(Weapon::Sword, 2, 1.4), (Weapon::Spear, 3, 1.4),
        (Weapon::Knife, 3, 0.9), (Weapon::Pick, 3, 1.4)] {
        for hand in Hand::ALL {
            for low in [false, true] {
                let mut w = before_link(weapon, beat, hand);
                let id = w.floor.add_thing(ThingKind::Crate, w.player.x - d, 6., 0).id;
                linked_cut(&mut w, hand, if low { -0.5 } else { 0.4 }, beat);
                assert_eq!(w.prop(id).is_some() || w.floor.things[id].gone, low, "{weapon:?} {hand:?} cut {beat}, low {low}");
                if low { assert!(w.floor.things[id].gone || w.player.swing.met > 0.); }
            }
        }
    }
}

#[test]
fn the_full_turn_can_meet_a_crate_behind_the_player() {
    use gem_core::{map::ThingKind, wield::Hand};
    for weapon in [Weapon::Greatsword, Weapon::Maul] {
        let mut w = before_link(weapon, 3, Hand::Right);
        let id = w.floor.add_thing(ThingKind::Crate, w.player.x + 1.4, 6., 0).id;
        linked_cut(&mut w, Hand::Right, 0., 3);
        // The weight of a maul goes on into the crate and sends it off, and then nothing is left there to stop it.
        if weapon == Weapon::Maul { assert!(w.floor.things[id].gone, "the turn sends the rear crate off"); continue; }
        assert!(w.prop(id).is_some() && w.player.swing.met > 0., "{weapon:?}: the turn meets the rear crate and recoils ({:?})", w.player.swing);
    }
}

#[test]
fn the_shoulders_recover_when_the_wall_catches_a_heavy_return_cut() {
    use gem_core::wield::Hand;
    for weapon in [Weapon::Greatsword, Weapon::Maul] {
        for hand in Hand::ALL {
            let mut w = before_link(weapon, 2, hand);
            w.lab_stand(2.85, 6.);
            linked_cut(&mut w, hand, 0., 2);
            let p = &w.player;
            assert!(p.swing.bounces(), "{weapon:?} {hand:?}: stone catches the edge: {:?}", p.swing);
            let (wind, recover) = p.swing_times();
            let at = p.swing_heading(p.swing.met);
            assert!(at.abs() > 0.025, "{weapon:?} {hand:?}: the shoulders had started turning: {at}");
            let part = p.swing.met + (wind + recover - p.swing.met) * 0.5;
            let pulled = p.swing_heading(part);
            assert!(pulled.abs() < at.abs() * 0.45 && pulled.signum() == at.signum(),
                "{weapon:?} {hand:?}: turn at contact {at}, halfway home {pulled}");
        }
    }
}

#[test]
fn the_spin_pivots_and_steps_through_a_mirrored_arc() {
    use gem_core::wield::Hand;
    use std::f32::consts::TAU;

    for weapon in [Weapon::Greatsword, Weapon::Maul] {
        let mut arcs = vec![];
        for hand in Hand::ALL {
            let mut w = before_link(weapon, 3, hand);
            let (x, y) = (w.player.x, w.player.y);
            let facing = w.player.face;
            w.step(&Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, aim: Some(facing), ..Input::default() });
            assert_eq!(w.player.blow_motion(weapon), gem_matter::Act::Dive);
            let mut turn: f32 = 0.;
            let mut side: f32 = 0.;
            let mut resumed: Option<World> = None;
            let input = Input { aim: Some(facing), ..Input::default() };
            w.events.clear();
            for _ in 0..140 {
                if w.player.act != Act::Attack { break; }
                w.step(&input);
                w.events.clear();
                let heading = w.player.swing_heading(w.player.act_t);
                if let Some(copy) = &mut resumed {
                    copy.step(&input);
                    copy.events.clear();
                    assert_eq!(copy.player.swing_heading(copy.player.act_t), heading);
                    assert_eq!((copy.player.x, copy.player.y), (w.player.x, w.player.y));
                } else if heading.abs() > 1. {
                    resumed = Some(World::save_unpack(&w.save_pack()).0.expect("the pivot survives an exact save"));
                }
                if heading.abs() > turn.abs() { turn = heading; }
                let across = w.player.y - y;
                if across.abs() > side.abs() { side = across; }
            }
            assert!(turn.abs() > TAU - 0.05, "{weapon:?} {hand:?} turns {turn}");
            assert!(x - w.player.x > 0.1 && side.abs() > 0.07, "{weapon:?} {hand:?} did not step");
            assert_eq!(w.player.swing_heading(w.player.act_t), 0.);
            let mut copy = resumed.expect("the delver turned far enough to take a save");
            w.events.clear();
            copy.events.clear();
            assert_eq!(w.save_differs(&copy), None);
            arcs.push((turn, side));
        }
        assert!((arcs[0].0 + arcs[1].0).abs() < 0.05 && (arcs[0].1 + arcs[1].1).abs() < 0.02, "{weapon:?} {arcs:?}");
    }
}

/// The arm goes along with an edge, so it lands a little past the length of the weapon. Whoever it goes over there is struck.
#[test]
fn an_edge_lands_on_whoever_the_arm_brings_it_to() {
    for (weapon, charged) in [(Weapon::Sword, false), (Weapon::Sword, true), (Weapon::Flail, false)] {
        let struck = |far: f32| {
            let mut w = before(far, 0., guard(false));
            w.player.weapon = weapon;
            if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
            wait_for_grip(&mut w);
            let hp = w.mobs[0].hp;
            if charged { charges(&mut w, -0.1); }
            strikes_on(&mut w, !charged, -0.1);
            w.mobs[0].hp < hp
        };
        let reach = weapon.info().reach;
        // Further off than the old measure to the middle of a body, and within what its grains allow.
        assert!(struck(reach + 0.4), "{weapon:?}, charged {charged}, goes over somebody and leaves them whole");
        assert!(!struck(reach + 1.2), "{weapon:?}, charged {charged}, strikes somebody it is too short for");
    }
}
/// From above, a maul meets the tall one behind before the small one in front. Whoever it strikes alone, it strikes with somebody behind them.
#[test]
fn whoever_only_the_arm_reaches_is_no_shield_for_whoever_is_nearer() {
    for weapon in [Weapon::Maul, Weapon::Sword, Weapon::Greatsword] {
        let struck = |far: f32, behind: bool| {
            let mut w = before(far, 0., |w| { w.lab_beast(MobKind::Gob, 9.5, 6.); if behind { w.lab_guard(8.7, 6., false); } });
            w.player.weapon = weapon;
            if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
            wait_for_grip(&mut w);
            let (id, hp) = (w.mobs[0].id, w.mobs[0].hp);
            for n in 0..60 {
                for m in &mut w.mobs { if m.mode != Mode::Dead { (m.mode, m.timer, m.face) = (Mode::Idle, 1., 0.); } }
                w.step(&Input { attack: n == 0, aim: Some(w.player.face), pitch: -0.35, ..Input::default() });
            }
            w.mobs.iter().find(|m| m.id == id).is_none_or(|m| m.hp < hp)
        };
        let mut alone = 0;
        // From where the one behind is further off than the weapon is long.
        let least = weapon.info().reach - 0.4;
        for far in (0..=10).map(|n| least + n as f32 * 0.05) {
            if !struck(far, false) { continue; }
            alone += 1;
            assert!(struck(far, true), "{weapon:?} at {far:.2} passes over the one in front for the one behind");
        }
        assert!(alone > 3, "{weapon:?} strikes a small one at only {alone} distances");
    }
}
fn strikes_on(w: &mut World, press: bool, pitch: f32) {
    let aim = Some(w.player.face);
    for n in 0..60 { w.step(&Input { attack: press && n == 0, aim, pitch, ..Input::default() }); }
}
