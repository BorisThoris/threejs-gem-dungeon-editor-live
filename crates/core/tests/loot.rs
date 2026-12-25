//! Offers are stable. Only fitting changes the hand and only paid work takes stock.
use gem_core::{World, Input, Weapon, Delver, make::Make, map::ThingKind, tuning::{loot::*, make::*}};
use gem_matter::Stuff;
fn bay() -> World {
    let mut w = World::lab(7);
    w.mobs.clear();
    if !w.player.weapons.contains(&Weapon::Bow) { w.player.weapons.push(Weapon::Bow); }
    let p = &mut w.player;
    (p.x,p.y,p.px,p.py,p.face,p.ether,p.lamp_up,p.weapon) = (9.5,8.5,9.5,8.5,-std::f32::consts::FRAC_PI_2,90.,false,Weapon::Bow);
    w.floor.add_thing(ThingKind::Shopkeeper, 9.5, 7.5, 0);
    w
}
fn action(w: &mut World, bench: u8) {
    w.step(&Input { bench, aim: Some(w.player.face), ..Default::default() });
    w.audit().unwrap();
}
fn copy(w: &World) -> World {
    let r = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
    assert_eq!(r.player.loot, w.player.loot);
    assert_eq!(w.save_differs(&r), None);
    r
}
#[test]
fn the_smith_charges_once_and_the_wheel_stops() {
    let mut w = bay();
    w.lab_store(Stuff::Wood, IRON - 1);
    action(&mut w, 114);
    action(&mut w, 114);
    action(&mut w, 110);
    assert_eq!((w.player.ether,w.player.loot.count()), (90.,0));
    w.lab_store(Stuff::Wood, 1 + FINING * PASSES as u16);
    let mut other = copy(&w);
    action(&mut other, 114);
    other.lab_store(Stuff::Stone, IRON);
    action(&mut other, 110);
    action(&mut w, 110);
    let (a,m) = w.player.loot.offer.unwrap();
    let stone = other.player.loot.offer.unwrap().1;
    assert_eq!(m.seed(),stone.seed());
    assert_eq!((m.material(),stone.material()),(Stuff::Wood,Stuff::Stone));
    assert_ne!(m.stats(a).mass,stone.stats(a).mass);
    assert_eq!(w.player.ether,90. - PRICE);
    action(&mut w, 108);
    let mut n = 0;
    for _ in 0..=PASSES {
        if w.player.loot.get(a).unwrap().finer().is_some() { n += 1; }
        action(&mut w, 115);
    }
    assert!(n > 0 && n <= PASSES);
    assert_eq!(w.player.loot.get(a).unwrap().quality(),(m.quality() + n * POLISH).min(100));
    assert_eq!(w.player.ether,90. - PRICE - HEAT * n as f32);
    assert_eq!(w.player.craft.store.of(Stuff::Wood), FINING * (PASSES - n) as u16);
    copy(&w);
}
#[test]
fn fitting_does_not_make_ammunition_or_duplicate_parts() {
    let mut w = bay();
    w.lab_store(Stuff::Iron, IRON * 2);
    action(&mut w,110);
    let first = w.player.loot.offer.unwrap();
    action(&mut w,110);
    let second = w.player.loot.offer.unwrap();
    assert_ne!(first, second);
    action(&mut w,111);
    assert_eq!(w.player.loot.offer,Some(first));
    w.player.arms.arrows = 1;
    action(&mut w,108);
    action(&mut w,108);
    assert_eq!(w.player.arms.arrows,1);
    assert_eq!(w.player.loot.get(second.0),Some(second.1));
    assert_eq!(w.player.loot.offer,Some(first));
    let of = first.1.material();
    let before = w.player.craft.store.of(of);
    action(&mut w,109);
    action(&mut w,109);
    assert_eq!(w.player.loot.count(),0);
    assert_eq!(w.player.craft.store.of(of),before + SALVAGE + PER_TIER * first.1.tier() as u16);
    copy(&w);
}
#[test]
fn a_new_string_changes_both_the_draw_and_the_flight() {
    let shoot = |seed| {
        let mut w = bay();
        let mut m = Make::roll(seed, 3, Weapon::Bow);
        m.set_enchant(0);
        w.player.loot.put(Weapon::Bow,m);
        w.player.arms.arrows = 2;
        for _ in 0..18 { w.step(&Input { attack:true, ..Default::default() }); }
        let draw = w.player.arms.draw;
        for _ in 0..30 { action(&mut w,0); if !w.shafts().is_empty() { break; } }
        (draw,w.shafts()[0].v)
    };
    let (d,v) = shoot(10);
    let (e,u) = shoot(98);
    assert_ne!(d,e);
    assert_ne!(v,u);
    assert_eq!((d,v),shoot(10));
}
#[test]
fn the_outfit_keeps_its_mark_at_the_stair() {
    let mut w = World::new(91,Delver::Vagrant);
    action(&mut w,21);
    assert!(w.player.loot.get(Weapon::Bow).is_some());
    let r = World::resume(&w.checkpoint_now()).unwrap();
    assert_eq!(w.player.loot,r.player.loot);
}
#[test]
fn closing_the_satchel_or_reloading_does_not_reroll_a_chest() {
    let mut w = bay();
    w.floor.things.last_mut().unwrap().kind = ThingKind::Chest;
    w.player.weapons = Weapon::ALL.iter().copied().filter(|a| *a != Weapon::Found).collect();
    for _ in 0..6 { action(&mut w,0); }
    assert_eq!(w.prompt.as_ref().unwrap().text,"Open the chest");
    let mut other = copy(&w);
    for _ in 0..12 { let _ = other.bench_choices(); }
    for world in [&mut w,&mut other] {
        let open = Input { use_:true, aim:Some(world.player.face), ..Default::default() };
        world.step(&open);
        world.audit().unwrap();
        assert_eq!(world.player.loot.count(),1);
        action(world,0);
        world.step(&open);
        assert_eq!(world.player.loot.count(),1);
    }
    assert_eq!(w.player.loot,other.player.loot);
    copy(&w);
}
