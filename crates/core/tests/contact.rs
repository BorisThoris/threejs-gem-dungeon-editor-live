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
#[test]
fn iron_throws_a_blade_back_and_flesh_does_not() {
    let back = |clad: bool| { let mut w = before(1.3, 0., guard(clad)); strikes(&mut w, -0.15, |w| w.events.iter().any(|e| e.kind == Ev::Hit)); w.player.swing.back };
    let (iron, bone) = (back(true), back(false));
    assert!(iron > bone + 0.2, "{iron} and {bone}");
}
