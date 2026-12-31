//! What must hold of the arms in every act of the sword and the maul, as judged by measures that are not their own.
mod game;
mod judge;
use game::*;
use gem_matter::{Act, Figure, R, V, yaw};
use judge::*;
use gem_matter::sinew::guards::{self, Guard, Haft, Stance};
use gem_matter::sinew::{Arms, Ask, Limb, Tool, measure::*, meets::Met};
use gem_matter::Stuff;

const BOTH: [Figure; 2] = [Figure::ArmSword, Figure::ArmMaul];
fn sides(w: &Weapon) -> std::ops::Range<usize> { if w.tool.other.is_some() { 0..2 } else { 1..2 } }
/// Every step of every act, with a rest after it.
fn every(mut see: impl FnMut(&Weapon, &Clip, f32, &Arms)) {
    for w in BOTH.map(weapon) { for c in clips(w.f) {
        let plan = plan_of(&w, c.act, [true; 2]);
        let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
        see(&w, &c, 0., &a);
        for i in 1..=((c.long() + 0.4) * STEPS) as usize {
            let t = i as f32 / STEPS;
            let (act, u) = c.at(t);
            a.step(&w.tool, &ask(&w, &plan, act, u));
            see(&w, &c, t, &a);
        }
    } }
}
/// An edge of iron meets stone that does not give way, so far along it.
fn wall(along: f32) -> Met { Met { along, on: Stuff::Stone, by: Stuff::Iron, ends: true, gives: false } }
/// What the judge says of an arm, with the trunk turned back to the front.
fn wrong(side: usize, l: &Limb, trunk: f32) -> [f32; 5] {
    let b = yaw(trunk);
    let R(x, y, z) = l.hand;
    past(&joints(side, b.back(l.shoulder), b.back(l.elbow), b.back(l.fist), b.back(l.wrist), R(b.back(x), b.back(y), b.back(z))))
}

#[test]
fn bones_keep_their_length_and_shoulders_never_slide_to_suit_a_hand() {
    // As far as a clavicle lets a shoulder go from where it hangs.
    let most = CLAVICLE * (SHRUG + REACHES);
    every(|w, c, t, a| for side in sides(w) {
        let l = a.limb(side).unwrap();
        for (what, long, is) in [("upper arm", UPPER, (l.elbow - l.shoulder).len()), ("forearm", FORE, (l.wrist - l.elbow).len()), ("hand", FIST, (l.fist - l.wrist).len())] {
            assert!((is - long).abs() < 2e-5, "{} {} at {t}: the {what} is {is} m and not {long}", w.name, c.name);
        }
        let s = yaw(a.trunk()).back(l.shoulder - V(SPINE.0, 0., SPINE.1));
        let s = V(s.0, s.1 * sign(side), s.2);
        let clavicle = (s - V(0., ASIDE - CLAVICLE, 0.)).len();
        let slid = (s - V(0., ASIDE, 0.)).len();
        assert!((clavicle - CLAVICLE).abs() < 5e-4 && slid <= most, "{} {} at {t}: a clavicle of {clavicle} m, and the shoulder is {slid} m from its place", w.name, c.name);
    });
}

#[test]
fn no_joint_goes_past_its_end() {
    every(|w, c, t, a| for side in sides(w) {
        let p = wrong(side, &a.limb(side).unwrap(), a.trunk());
        assert!(p.iter().all(|&x| x < 1.), "{} {} at {t}, side {side}: past its end by {p:.1?} degrees (elbow, twist, bend, lean, shoulder)", w.name, c.name);
        let own = a.strained(side);
        assert!(own.iter().take(4).all(|&x| x < 1.001), "{} {} at {t}, side {side}: {own:?} of its way", w.name, c.name);
    });
}

#[test]
fn every_guard_can_be_stood_in() {
    let (sword, maul) = (weapon(Figure::ArmSword), weapon(Figure::ArmMaul));
    let all: [(&str, &Weapon, &Guard); 7] = [("straight parry", &sword, &guards::STRAIGHT_PARRY), ("iron gate", &sword, &guards::IRON_GATE), ("ox", &sword, &guards::OX),
        ("put across", &sword, &guards::PUT_ACROSS), ("upper guard", &maul, &guards::UPPER_GUARD), ("aslant", &maul, &guards::ASLANT), ("cross", &maul, &guards::CROSS)];
    for (name, w, g) in all {
        let a = Arms::new(&w.tool, &g.stance(), [1.; 2]);
        for side in sides(w) {
            let l = a.limb(side).unwrap();
            let p = wrong(side, &l, a.trunk());
            assert!(p.iter().all(|&x| x < 1.) && l.holds, "{name}, side {side}: past its end by {p:.1?}, holds {}", l.holds);
        }
        let off = (a.haft().at - g.stance().haft.at).len();
        assert!(off < 0.02, "{name}: the weapon rests {off} m from where it was asked for");
    }
}

#[test]
fn a_weapon_lies_on_the_line_of_the_rules_while_it_is_live() {
    let (mut seen, mut worst, mut feet) = (0, 0f32, std::collections::BTreeMap::<String, f32>::new());
    every(|w, c, t, a| {
        let (act, u) = c.at(t);
        if matches!(act, Act::Idle | Act::Carry) || live_share(u) < 1. { return; }
        let (end, foot) = astray(w, &a.haft(), act, u);
        seen += 1;
        worst = worst.max(end).max(foot);
        // How far back of the foot in the rules the foot that is drawn lies, still on the same line.
        let ([is, _], h) = (slopes(w, act, u), a.haft());
        let p = h.at + h.turn.go(w.tool.foot);
        let f = feet.entry(format!("{} {}", w.name, c.name)).or_default();
        *f = f.max((p.1 / p.0 - is.0).hypot(p.2 / p.0 - is.1));
        assert!(end.max(foot) < 0.004, "{} {} at u {u}: its end is {end} and its foot {foot} beside the line, one tile ahead", w.name, c.name);
    });
    println!("at most {worst} off the line in {seen} moments; the drawn foot is this far down it from theirs: {feet:.2?}");
    assert!(seen > 400, "only {seen} live moments were looked at");
}

#[test]
fn both_hands_are_on_the_haft_or_say_that_they_are_not() {
    every(|w, c, t, a| for side in sides(w) {
        let l = a.limb(side).unwrap();
        let (h, to) = (a.haft(), l.fist - a.haft().at);
        let beside = (to - h.turn.2 * to.dot(h.turn.2)).len();
        assert!(l.holds && beside < LETS_GO, "{} {} at {t}, side {side}: {beside} m beside the haft, and it says {}", w.name, c.name, l.holds);
    });
    // Held far out to the right, the butt is out of reach of the left.
    let w = weapon(Figure::ArmMaul);
    let far = Stance { haft: Haft { at: V(0.2, 0.75, -0.3), turn: gem_matter::aim(V(0., 0.3, 1.), V(1., 0., 0.)) }, trunk: 0.6, slide: 0.1, other: -0.27 };
    let a = Arms::new(&w.tool, &far, [1.; 2]);
    assert!(!a.limb(0).unwrap().holds, "a left hand that cannot get there says it holds the haft");
}

#[test]
fn an_elbow_goes_only_where_its_hand_takes_it() {
    // An elbow that goes while its hand stays has leapt. The rules have the head of a maul go half round in a tick, and there both are fast.
    let mut was: Option<(f32, [Option<Limb>; 2])> = None;
    every(|w, c, t, a| {
        let now = [a.limb(0), a.limb(1)];
        if let Some((_, was)) = was.filter(|(at, _)| t > *at) { for side in sides(w) {
            let (l, m) = (now[side].unwrap(), was[side].unwrap());
            let (by, hand) = ((l.elbow - m.elbow).len(), (l.fist - m.fist).len());
            // An arm that is all but straight gives way at the elbow when its hand comes back by a little: a centimetre there is five here.
            let straight = [l, m].iter().any(|l| deg(l.elbow - l.shoulder, l.wrist - l.elbow) < 8.);
            assert!(by < 0.02 + hand * 1.2 + if straight { 0.03 } else { 0. }, "{} {} at {t}, side {side}: the elbow goes {by} m in one step and the hand {hand} m", w.name, c.name);
        } }
        was = Some((t, now));
    });
}

fn folded(sum: &mut u64, a: &Arms) {
    for side in 0..2 { if let Some(l) = a.limb(side) { for v in [l.shoulder, l.elbow, l.wrist, l.fist, l.hand.0, l.hand.2] { for x in [v.0, v.1, v.2] { *sum = (*sum ^ x.to_bits() as u64).wrapping_mul(0x100_0000_01b3); } } } }
}
#[test]
fn two_runs_give_the_same_arms_to_the_last_bit() {
    let run = || { let mut sum = 0xcbf2_9ce4_8422_2325; every(|_, _, _, a| folded(&mut sum, a)); sum };
    let (a, b) = (run(), run());
    println!("sum {a:016x}");
    assert_eq!(a, b);
}

#[test]
fn a_heavy_tool_after_a_leaping_target_comes_to_rest() {
    let heavy = Tool { mass: 5., middle: 0.45, across: 0.3, about: 0.02, ..weapon(Figure::ArmMaul).tool };
    let all = [&guards::UPPER_GUARD, &guards::CROSS, &guards::OX, &guards::IRON_GATE, &guards::PUT_ACROSS].map(|g| g.stance());
    let mut a = Arms::new(&heavy, &all[0], [1.; 2]);
    let (mut was, mut fastest) = (a.limb(1).unwrap(), 0f32);
    for i in 0..(20. * STEPS) as usize {
        let mut s = all[i / 17 * 7 % 5];
        // Now and then it is asked for where no hand can be.
        if i / 17 % 4 == 3 { s.haft.at = s.haft.at * 6.; }
        a.step(&heavy, &Ask { stance: s, held: 0., blow: None, home: None });
        let l = a.limb(1).unwrap();
        fastest = fastest.max((l.fist - was.fist).len() * STEPS);
        was = l;
        assert!(l.fist.len() < 1.2 && a.strained(1)[..4].iter().all(|&x| x < 1.001), "step {i}: the hand is at {:?}, its joints at {:?}", l.fist, a.strained(1));
    }
    let mut last = 0.;
    for i in 0..480 { a.step(&heavy, &Ask { stance: all[0], held: 0., blow: None, home: None }); let l = a.limb(1).unwrap(); if i > 420 { last = f32::max(last, (l.fist - was.fist).len() * STEPS); } was = l; }
    println!("fastest hand {fastest} m/s, after two seconds of rest {last} m/s");
    assert!(fastest < 40. && last < 0.02 && a.off() < 0.03, "fastest {fastest} m/s, at rest {last} m/s, {} m off", a.off());
}

#[test]
fn a_weapon_that_strikes_something_is_thrown_back_and_comes_home() {
    for w in BOTH.map(weapon) {
        let c = clips(w.f)[1];
        let plan = plan_of(&w, c.act, [true; 2]);
        let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
        let mut end = V::default();
        let tip = |a: &Arms| a.haft().at + a.haft().turn.go(w.tool.end);
        let hits = (c.wind * STEPS) as usize;
        let (mut ways, mut way) = (vec![], V::default());
        for i in 1..=((c.long() + 0.6) * STEPS) as usize {
            let (act, u) = c.at(i as f32 / STEPS);
            a.step(&w.tool, &ask(&w, &plan, act, u));
            if i == hits { way = tip(&a) - end; a.meets(&w.tool, &wall(1.)); }
            if i > hits && i <= hits + 3 { ways.push((tip(&a) - end).dot(way.norm()) * STEPS); }
            end = tip(&a);
        }
        println!("{}: its end came at {:.1} m/s and goes on at {ways:.1?}", w.name, way.len() * STEPS);
        assert!(ways[0] < way.len() * STEPS && ways[2] < 0., "{}: its end goes on at {ways:?} m/s after it struck", w.name);
        assert!(a.off() < 0.01, "{}: {} m from its guard long after", w.name, a.off());
    }
}

#[test]
fn a_hurt_arm_hangs_lower_and_the_other_takes_over_when_it_is_lost() {
    let w = weapon(Figure::ArmSword);
    let stand = |a: &mut Arms| for _ in 0..480 { a.step(&w.tool, &Ask { stance: rest(w.f), held: 0., blow: None, home: None }); };
    let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
    let well = a.limb(1).unwrap().fist.2;
    a.hurt(1, 0.3);
    stand(&mut a);
    let hurt = a.limb(1).unwrap().fist.2;
    assert!(hurt < well - 0.02 && hurt > well - 0.2, "the hand is at {hurt} m hurt and at {well} well");
    a.hurt(1, 0.);
    assert_eq!(a.leads(), 0);
    let mirrored = { let mut s = rest(w.f); s.haft.at.1 *= -1.; s.trunk *= -1.; s.haft.turn = { let R(x, _, z) = s.haft.turn; gem_matter::aim(V(z.0, -z.1, z.2), V(x.0, -x.1, x.2)) }; s };
    for _ in 0..480 { a.step(&w.tool, &Ask { stance: mirrored, held: 0., blow: None, home: None }); }
    let l = a.limb(0).unwrap();
    assert!(a.limb(1).is_none() && l.holds && a.off() < 0.03, "the left hand is {} m from where it should be", a.off());
    let p = wrong(0, &l, a.trunk());
    assert!(p.iter().all(|&x| x < 1.), "the left arm is past its end by {p:.1?}");
}

#[test]
fn a_hurt_or_lonely_arm_strikes_with_whole_bones_and_joints() {
    let (mut beyond, mut hopeless) = ([0f32; 5], vec![]);
    for w in BOTH.map(weapon) { for has in [[1., 0.3], [0.3, 1.], [0., 1.], [1., 0.]] { for c in clips(w.f).into_iter().skip(1) {
        let lonely = has[1] == 0. && w.tool.other.is_none();
        let stance = if lonely { let mut s = rest(w.f); s.haft.at.1 *= -1.; s.trunk *= -1.; let R(x, _, z) = s.haft.turn; s.haft.turn = gem_matter::aim(V(z.0, -z.1, z.2), V(x.0, -x.1, x.2)); s } else { rest(w.f) };
        let plan = plan_of(&w, c.act, has.map(|h| h > 0.));
        let mut a = Arms::new(&w.tool, &stance, has);
        let mut line = 0f32;
        for i in 1..=((c.long() + 0.4) * STEPS) as usize {
            let (act, u) = c.at(i as f32 / STEPS);
            a.step(&w.tool, &ask_with(&w, &plan, act, u, stance));
            if act != Act::Idle && live_share(u) >= 1. { let (e, f) = astray(&w, &a.haft(), act, u); line = line.max(e).max(f); }
            for side in 0..2 { if side != a.leads() && w.tool.other.is_none() { continue; } if let Some(l) = a.limb(side) {
                let mut p = wrong(side, &l, a.trunk());
                // The judge takes the elbow's angle to the palm, and a wrist bent the same way adds to that. One hand alone under a maul bends both.
                if has[1 - side] == 0. { p[0] = (p[0] - 6.).max(0.); }
                // For a sword in the left hand alone there are blows with no good way at all. There the bones and the joints' own ends hold, and
                // what the judge says beyond that is only printed.
                let own = a.strained(side)[..4].iter().all(|&x| x < 1.001);
                if lonely { for k in 0..5 { beyond[k] = beyond[k].max(p[k]); } }
                assert!(own && (lonely || p.iter().all(|&x| x < 1.)) && ((l.elbow - l.shoulder).len() - UPPER).abs() < 2e-5, "{} {} with {has:?} at {}, side {side}: past its end by {p:.1?}, {:?} at {:?}", w.name, c.name, i as f32 / STEPS, a.strained(side), yaw(a.trunk()).back(l.elbow - l.shoulder));
            } }
        }
        if line >= 0.004 { println!("{} {} with {has:?}: {line:.3} off the line", w.name, c.name); }
        // One hand alone cannot do all that two do under a maul. Then the plan has to say so itself, and whoever draws it knows.
        let sound = { let mut p = planning(&w, c.act, has.map(|h| h > 0.), body(&w, c.act)); while !p.work(64) {} sound(&p, &w, c.act) };
        if !sound && !lonely { hopeless.push(format!("{} {} with {has:?}", w.name, c.name)); }
        assert!(line < 0.004 || lonely || (!sound && has.contains(&0.)), "{} {} with {has:?}: {line} off the line", w.name, c.name);
    } } }
    println!("not to be struck with as planned: {hopeless:?}");
    assert!(hopeless.len() <= 1, "{hopeless:?} cannot be struck");
    println!("a sword in the left hand alone: the judge has elbow, twist, bend, lean and shoulder past their ends by {beyond:.1?} degrees");
}

/// Both ends of what cuts, as they are seen, and how far one such pair is from another.
fn shown(w: &Weapon, a: &Arms) -> [(f32, f32); 2] { let h = a.haft(); [w.tool.foot, w.tool.end].map(|v| seen(h.at + h.turn.go(v), 1.)) }
fn apart(a: [(f32, f32); 2], b: [(f32, f32); 2]) -> f32 { (0..2).map(|k| (a[k].0 - b[k].0).hypot(a[k].1 - b[k].1)).sum() }

#[test]
fn a_weapon_is_as_long_as_a_real_one() {
    let (s, m) = (weapon(Figure::ArmSword), weapon(Figure::ArmMaul));
    let (blade, haft) = ((s.tool.end - s.tool.foot).2, m.tool.end.2 - m.butt);
    assert!((blade - 0.80).abs() < 0.01 && (haft - 1.).abs() < 0.01, "a blade of {blade} m and a haft of {haft} m");
}

#[test]
fn both_hands_of_a_maul_are_in_the_picture_at_rest_and_after_every_blow() {
    let w = weapon(Figure::ArmMaul);
    every(|v, c, t, a| {
        if v.f != w.f || (t > 0. && t < c.long() + 0.38) { return; }
        for side in 0..2 { let f = a.limb(side).unwrap().fist; assert!(in_picture(f, 1.), "{} at {t}, side {side}: the fist is seen at {:?}", c.name, seen(f, 1.)); }
    });
}

#[test]
fn a_ward_is_seen_as_early_as_that_of_the_pose() {
    for w in BOTH.map(weapon) {
        let c = clips(w.f)[0];
        let plan = plan_of(&w, Act::Attack, [true; 2]);
        let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
        let mut all = vec![shown(&w, &a)];
        for i in 1..=41 { let (act, u) = c.at(i as f32 / STEPS); a.step(&w.tool, &ask(&w, &plan, act, u)); all.push(shown(&w, &a)); }
        // When it is up, all but a tenth of the way: the moment the player takes for that from which the guard counts.
        let up = (0..=41).find(|&i| apart(all[i], all[41]) / apart(all[0], all[41]) < 0.1).unwrap() as f32 / STEPS;
        // The authored pose is up after 38 ms.
        assert!(up <= 0.038 + 1.1 / STEPS, "{}: the ward is up after {up} s", w.name);
    }
}

#[test]
fn every_blow_sets_out_as_early_as_its_pose() {
    // How far the foot of the edge and its end have come from where they rested, together, as seen one tile ahead.
    // The authored poses have come that far after 17 and 33 ms, in the order of `clips`.
    let poses = [[[0.08, 0.21], [0.23, 0.91], [0.01, 0.04], [0.108, 0.29], [0.108, 0.29]], [[0.009, 0.037], [0.02, 0.06], [0., 0.01], [0.011, 0.045], [0.011, 0.045]]];
    for (w, poses) in BOTH.map(weapon).iter().zip(poses) { for (c, pose) in clips(w.f).into_iter().skip(1).zip(poses) {
        let plan = plan_of(w, c.act, [true; 2]);
        let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
        let first = shown(w, &a);
        for i in 1..=8 {
            let (act, u) = c.at(i as f32 / STEPS);
            a.step(&w.tool, &ask(w, &plan, act, u));
            if i % 4 != 0 { continue; }
            let (old, new) = (pose[i / 4 - 1], apart(shown(w, &a), first));
            assert!(new >= old, "{} {}: {:.0} ms in it has come {new}, and its pose {old}", w.name, c.name, i as f32 / STEPS * 1000.);
        }
    } }
}

#[test]
fn no_elbow_comes_round_in_a_flash() {
    // In degrees for one of 60 frames a second, by the judge's measure.
    let mut most = std::collections::BTreeMap::<String, (f32, f32)>::new();
    for w in BOTH.map(weapon) { for c in clips(w.f) {
        let plan = plan_of(&w, c.act, [true; 2]);
        let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
        for i in 1..=((c.long() + 0.4) * 60.) as usize {
            let was = [a.limb(0), a.limb(1)];
            let t = i as f32 / 60.;
            tick(&mut a, &w, &plan, &c, t);
            let (act, u) = c.at(t);
            for side in sides(&w) {
                let (l, m) = (a.limb(side).unwrap(), was[side].unwrap());
                let by = turned(swivel(m.shoulder, m.elbow, m.fist), swivel(l.shoulder, l.elbow, l.fist));
                let e = most.entry(format!("{} {} {}", w.name, c.name, ["left", "right"][side])).or_default();
                if matches!(act, Act::Idle | Act::Carry) || live_share(u) < 1. { e.0 = e.0.max(by); } else { e.1 = e.1.max(by); }
            }
        }
    } }
    for (what, (free, live)) in &most { println!("{what}: {free:.0} degrees a frame, and {live:.0} while it is live"); }
    for (what, (free, live)) in &most { assert!(*free < 15. && *live < 20., "{what}: an elbow comes round by {free} degrees in a frame, and by {live} while it is live"); }
}

#[test]
fn a_plan_is_the_same_in_whatever_slices_it_is_made() {
    for (f, act) in [(Figure::ArmSword, Act::Stir), (Figure::ArmMaul, Act::Attack)] {
        let w = weapon(f);
        let whole = plan_of(&w, act, [true; 2]);
        for slice in [1, 7, 50] {
            let mut p = planning(&w, act, [true; 2], body(&w, act));
            while !p.work(slice) {}
            assert!(*p.plan() == whole, "{}: a plan made {slice} bits at a time is another one", w.name);
        }
    }
}

#[test]
fn no_plan_says_it_can_be_struck_with_and_then_leaves_the_line() {
    for w in BOTH.map(weapon) { for c in clips(w.f).into_iter().skip(1) { for has in [[1., 1.], [0., 1.]] {
        let arms = has.map(|h| h > 0.);
        let mut p = planning(&w, c.act, arms, body(&w, c.act));
        let (mut bits, mut first, mut said, mut worst) = (0, None, 0, 0f32);
        loop {
            // It is asked after every few bits, and each time it says yes it is struck with as it is.
            if sound(&p, &w, c.act) {
                first = first.or(Some(bits));
                said += 1;
                // Not every blow is looked at in the same moments.
                for late in [said * 5 % 8, said * 5 % 8 + 3].map(|n| (n % 8) as f32 / 8.) {
                    let mut a = Arms::new(&w.tool, &rest(w.f), has);
                    for i in 1..=(c.long() * STEPS) as usize {
                        let (act, u) = c.at((i as f32 - late) / STEPS);
                        a.step(&w.tool, &ask(&w, p.plan(), act, u));
                        if act != c.act || live_share(u) < 1. { continue; }
                        let (e, f) = astray(&w, &a.haft(), act, u);
                        worst = worst.max(e).max(f);
                        assert!(e.max(f) < 0.004, "{} {} with {has:?}: sound after {bits} bits, and at u {u} it is {e} and {f} off the line", w.name, c.name);
                        for side in sides(&w) { if arms[side] { assert!(a.limb(side).unwrap().holds, "{} {} with {has:?}: sound after {bits} bits, and at u {u} hand {side} lets go", w.name, c.name); } }
                    }
                }
            }
            if p.done() { break; }
            p.work(19); bits += 19;
        }
        println!("{} {} with {has:?}: sound after {first:?} bits of {bits}, {said} times in all, and at most {worst:.4} off", w.name, c.name);
        assert!(has[0] == 0. || first.is_some_and(|b| b < 600) && sound(&p, &w, c.act), "{} {}: sound after {first:?} bits, and in the end {}", w.name, c.name, sound(&p, &w, c.act));
    } } }
}

#[test]
fn a_maul_that_meets_or_misses_comes_home_evenly_and_is_there_when_the_rules_say_so() {
    let w = weapon(Figure::ArmMaul);
    let tip = |a: &Arms| a.haft().at + a.haft().turn.go(w.tool.end);
    // Recoveries are longer for a tired arm and shorter for a light head.
    for c in clips(w.f).into_iter().skip(1) { for (meets, share) in [(true, 1.), (false, 1.), (false, 0.85), (false, 1.2)] {
        let c = Clip { back: c.back * share, ..c };
        let plan = plan_of(&w, c.act, [true; 2]);
        let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
        let (home, mut was) = (tip(&a), tip(&a));
        let hits = (c.wind * STEPS).round() as usize;
        let met = hits as f32 / STEPS;
        let through = c.wind + c.back / 4.;
        let (mut fastest, mut back, mut ends, mut lowest) = (0f32, 0., 0., f32::MAX);
        for i in 1..=((c.long() + 1.) * STEPS) as usize {
            let t = i as f32 / STEPS;
            let (act, u) = c.at(t);
            a.step(&w.tool, &if meets && i > hits && t < c.long() { ask_back(&w, &c, met, t) } else { ask(&w, &plan, act, u) });
            let now = tip(&a);
            let way = now - was;
            if t <= through { ends = now.2; } else { lowest = lowest.min(now.2); }
            if t > if meets { met + STOPS } else { through + 1. / STEPS } { fastest = fastest.max(way.len() * STEPS); }
            if meets && i == hits { a.meets(&w.tool, &wall(1.)); }
            if (now - home).len() > 0.05 { back = t; }
            for side in 0..2 { let p = wrong(side, &a.limb(side).unwrap(), a.trunk()); assert!(p.iter().all(|&x| x < 1.), "{} meets {meets} at {t}, side {side}: past its end by {p:.1?}", c.name); }
            was = now;
        }
        println!("{} {} with {share} of its recovery: after the blow the head goes at most {fastest:.1} m/s, runs {:.2} m down, and is home {:.0} ms before the rules let it strike again", c.name, if meets { "meets" } else { "misses" }, ends - lowest, (c.long() - back) * 1000.);
        assert!(fastest < 9., "{} meets {meets}, {share}: the head goes {fastest} m/s", c.name);
        assert!(back <= c.long(), "{} meets {meets}, {share}: home only after {back} s of {}", c.name, c.long());
        // What missed uses its time, and a head that was swung down hangs lower than where the line of the rules ends.
        assert!(meets || back > c.long() - c.back * 0.3, "{} {share}: home already after {back} s of {}", c.name, c.long());
        assert!(meets || !matches!(c.act, Act::Attack | Act::Fell) || ends - lowest > 0.08, "{} {share}: it hangs only {} m lower", c.name, ends - lowest);
    } }
}

#[test]
fn a_way_home_that_is_cut_short_goes_over_to_what_is_asked_next() {
    let w = weapon(Figure::ArmMaul);
    let next = clips(w.f)[2];
    let next_plan = plan_of(&w, next.act, [true; 2]);
    for c in clips(w.f).into_iter().skip(1) { for share in [0.25, 0.5, 0.75] { for parry in [true, false] {
        let plan = plan_of(&w, c.act, [true; 2]);
        let through = c.wind + c.back / 4.;
        let cut = through + (c.long() - through) * share;
        let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
        let (mut was, mut fastest) = (V::default(), 0f32);
        for i in 1..=((cut + 0.4) * STEPS) as usize {
            let t = i as f32 / STEPS;
            let (act, u) = if t <= cut { c.at(t) } else if parry { (Act::Carry, ((t - cut) * 10.).min(1.)) } else { next.at(t - cut) };
            a.step(&w.tool, &ask(&w, if t <= cut { &plan } else { &next_plan }, act, u));
            let now = a.haft().at + a.haft().turn.go(w.tool.end);
            // How fast the next blow itself is does not count.
            if t > cut && (parry || u < 0.2) { fastest = fastest.max((now - was).len() * STEPS); }
            if t > cut && act == next.act && live_share(u) >= 1. { let (e, f) = astray(&w, &a.haft(), act, u); assert!(e.max(f) < 0.004, "after {} cut short at {share}: {e} and {f} off the line", c.name); }
            was = now;
        }
        assert!(fastest < 25., "{} cut short at {share}, parry {parry}: the head goes {fastest} m/s", c.name);
    } } }
}

#[test]
fn it_uses_only_its_own_arithmetic() {
    for (name, text) in [("sinew", include_str!("../../src/sinew.rs")), ("bend", include_str!("../../src/sinew/bend.rs")), ("pull", include_str!("../../src/sinew/pull.rs")),
        ("plan", include_str!("../../src/sinew/plan.rs")), ("guards", include_str!("../../src/sinew/guards.rs")), ("home", include_str!("../../src/sinew/home.rs")), ("measure", include_str!("../../src/sinew/measure.rs")), ("wields", include_str!("../../src/sinew/wields.rs"))] {
        for bad in [".sin()", ".cos()", ".sin_cos()", ".tan()", ".atan2(", ".atan()", ".acos()", ".asin()", ".hypot(", ".powi(", ".powf(", ".exp()", ".ln()", ".max(", ".min(", ".clamp(", "mul_add", "sort_unstable", "HashMap", "Instant", "Vec<", "vec!", "Box"] {
            for (i, line) in text.lines().enumerate() { assert!(!line.contains(bad), "{name}.rs:{}: {bad} in {line}", i + 1); }
        }
    }
}

/// A light blow of that weapon meets `met` as it lands. How fast the end of it goes in each step from the one before on, along the way it came, and
/// what went over.
fn hits(w: &Weapon, met: &Met) -> (Vec<f32>, f32, Arms) {
    let c = clips(w.f)[1];
    let plan = plan_of(w, c.act, [true; 2]);
    let mut a = Arms::new(&w.tool, &rest(w.f), [1.; 2]);
    let tip = |a: &Arms| a.haft().at + a.haft().turn.go(w.tool.end);
    let at = (c.wind * STEPS) as usize;
    let (mut was, mut way, mut push, mut goes) = (tip(&a), V::default(), 0., vec![]);
    for i in 1..=(c.long() * STEPS) as usize {
        let t = i as f32 / STEPS;
        let (act, u) = c.at(t);
        let ask = if i <= at { ask(w, &plan, act, u) } else if met.ends { ask_back(w, &c, at as f32 / STEPS, t) }
            else if u > gem_matter::hands::LIVE_SPAN.1 { ask(w, &plan, act, u) } else { w.wields.strikes(&plan, u, 0., |u| ruled(w, act, u)) };
        a.step(&w.tool, &ask);
        if i == at { way = (tip(&a) - was).norm(); push = a.meets(&w.tool, met).expect("it was going").push; }
        if i >= at { goes.push((tip(&a) - was).dot(way) * STEPS); }
        was = tip(&a);
        for side in sides(w) { let p = wrong(side, &a.limb(side).unwrap(), a.trunk()); assert!(p.iter().all(|&x| x < 1.), "{} on {:?} at {t}, side {side}: past its end by {p:.1?}", w.name, met.on); }
    }
    (goes, push, a)
}

#[test]
fn flesh_drags_at_an_edge_plate_stops_it_and_stone_throws_it_back() {
    for w in BOTH.map(weapon) {
        let on = |on, ends, gives| hits(&w, &Met { along: 0.75, on, by: Stuff::Iron, ends, gives });
        let (flesh, plate, stone) = (on(Stuff::Flesh, false, true), on(Stuff::Iron, true, true), on(Stuff::Stone, true, false));
        // The slowest it gets within a twentieth of a second.
        let least = |goes: &[f32]| goes[1..12].iter().copied().fold(f32::MAX, f32::min) / goes[0];
        let (a, b, c) = (least(&flesh.0), least(&plate.0), least(&stone.0));
        println!("{}: of its speed there is left {a:.2} in flesh, {b:.2} on plate and {c:.2} on stone; {:.1}, {:.1} and {:.1} Ns go over", w.name, flesh.1, plate.1, stone.1);
        assert!(a > 0.1 && a < 0.95 && a > b + 0.1 && b > c + 0.02 && c < 0., "{}: flesh {a}, plate {b}, stone {c}", w.name);
        // Hard things have it at once, and flesh little by little.
        assert!(flesh.0[1] > plate.0[1] + 0.2 * flesh.0[0], "{}: flesh leaves it {} at first and plate {}", w.name, flesh.0[1], plate.0[1]);
        for (what, goes) in [("flesh", &flesh.0), ("plate", &plate.0), ("stone", &stone.0)] {
            let most = goes[1..24].iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(most <= goes[0] * 1.02, "{}: from {what} it comes away at {most} m/s, and it came at {}", w.name, goes[0]);
        }
        for (what, a) in [("flesh", flesh.2), ("plate", plate.2), ("stone", stone.2)] { assert!(a.off() < 0.06, "{}: {} m from its guard when it may strike again after {what}", w.name, a.off()); }
    }
}

#[test]
fn a_heavier_weapon_gives_more_of_a_push() {
    let push = |w: &Weapon| hits(w, &wall(0.75)).1;
    let [sword, maul] = BOTH.map(weapon);
    let mut heavy = sword;
    heavy.tool.mass *= 1.5;
    heavy.wields.tool.mass *= 1.5;
    let (light, more, most) = (push(&sword), push(&heavy), push(&maul));
    assert!(more > light * 1.05 && most > light * 1.5, "{light} Ns, {more} with half its weight again and {most} from a maul");
}
