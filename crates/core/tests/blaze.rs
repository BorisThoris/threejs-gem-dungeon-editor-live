//! Fire on a blade goes along it from where it was lit, and burns off what was there.

use gem_core::blaze::LONG;
use gem_core::craft::Coat;
use gem_core::*;
use gem_matter::Stuff;

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.events.clear(); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(&Input::default()); w.audit().unwrap(); } }

#[test]
fn it_burns_off_from_where_it_was_lit() {
    let mut w = lab();
    let k = w.player.weapon as usize;
    w.player.gear.bound.coats[k] = Some(Coat { stuff: Stuff::Oil, left: 1 });
    // At the tip.
    w.lab_blade();
    assert_eq!(w.player.gear.blaze.lit, 1 << (LONG - 1));
    wait(&mut w, 0.5);
    let some = w.player.gear.blaze.lit;
    assert!(some & 1 == 0 && some.count_ones() > 3, "{some:012b}");
    wait(&mut w, 1.);
    assert_eq!(w.player.gear.blaze.lit.count_ones() as usize, LONG);
    // The tip is bare first, and the guard burns last; and it lasts as long as it ever did.
    wait(&mut w, tuning::ether::BLADE_BURNS - 2.);
    let (lit, bare) = (w.player.gear.blaze.lit, w.player.gear.blaze.bare(w.player.weapon));
    assert!(lit & 1 == 1 && bare >> (LONG - 1) & 1 == 1 && lit & bare == 0, "{lit:012b} {bare:012b}");
    assert!(w.player.blade_heat(w.time) == 1. && w.player.gear.bound.coats[k].is_some());
    wait(&mut w, 0.7);
    assert!(w.player.gear.blaze.lit == 0 && w.player.gear.bound.coats[k].is_none());
    assert!(w.player.blade_heat(w.time) > 0.8, "the iron is still hot");
}
#[test]
fn water_puts_it_out_wherever_it_burns() {
    let mut w = lab();
    let k = w.player.weapon as usize;
    w.player.gear.bound.coats[k] = Some(Coat { stuff: Stuff::Oil, left: 1 });
    w.lab_blade();
    wait(&mut w, 1.);
    w.player.blade_lit_until = 0.;
    wait(&mut w, 0.1);
    assert_eq!(w.player.gear.blaze.lit, 0);
    assert!(w.player.gear.bound.coats[k].is_some(), "what has not burnt is still there");
}
#[test]
fn a_blade_drawn_in_its_place_keeps_its_own_coat() {
    let mut w = lab();
    let other = Weapon::ALL.iter().copied().find(|o| *o != w.player.weapon && o.info().balls == 0).unwrap();
    if !w.player.weapons.contains(&other) { w.player.weapons.push(other); }
    w.player.gear.bound.coats[other as usize] = Some(Coat { stuff: Stuff::Oil, left: 1 });
    w.lab_blade();
    wait(&mut w, 1.);
    w.equip(other);
    wait(&mut w, tuning::ether::BLADE_BURNS + 1.);
    assert!(w.player.gear.blaze.lit == 0 && w.player.gear.bound.coats[other as usize].is_some());
}
