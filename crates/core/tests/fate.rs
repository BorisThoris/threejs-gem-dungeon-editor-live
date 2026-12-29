//! What ended a run, what might have been done about it, and what is paid for trying things.

use gem_core::bot::Bot;
use gem_core::fate::Help;
use gem_core::map::{Biome, DoorKind, MobKind, SOLID, ThingKind};
use gem_core::tuning::{DT, fate::*};
use gem_core::*;
use gem_matter::Stuff;
use gem_matter::bank::{MEETINGS, Pair, Pairs};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};

const ME: (f32, f32) = (9.5, 9.5);
const NORTH: f32 = -FRAC_PI_2;
/// The lab with nobody in it, and one life and nothing else to face it with.
fn room() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (ME.0, ME.1, ME.0, ME.1, NORTH);
    (p.lives, p.safe_until, p.ether, p.kits, p.weapon) = (1, 0., 0., 0, Weapon::Sword);
    w
}
/// Somebody awake, coming for the player.
fn comes(w: &mut World, kind: MobKind, x: f32, y: f32, clad: bool) -> u32 {
    let id = if kind == MobKind::Bonehand { w.lab_guard(x, y, clad) } else { w.lab_beast(kind, x, y) };
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.set(Mode::Chase);
    (m.timer, m.face) = (60., PI / 2.);
    id
}
fn still(_: &World) -> Input { Input { aim: Some(NORTH), ..Default::default() } }
/// The world every step on the way to a death, the latest last.
struct Death { end: World, past: VecDeque<World> }
#[track_caller]
fn dies(mut w: World, mut does: impl FnMut(&World) -> Input) -> Death {
    let mut past = VecDeque::new();
    for _ in 0..60 * 40 {
        past.push_back(w.clone());
        if past.len() > 60 * 4 { past.pop_front(); }
        let i = does(&w);
        w.step(&i);
        w.events.clear();
        if w.phase == Phase::Lost { return Death { end: w, past }; }
    }
    panic!("still here: {:?}", w.mobs.iter().map(|m| (m.kind, m.x, m.y, m.mode)).collect::<Vec<_>>());
}
impl Death {
    fn says(&self, h: Help) { assert!(self.end.fate.help.contains(&h), "{h:?} is not among {:?}; {:?}", self.end.fate.help, self.end.fate.losses); }
    /// From `back` seconds before the end, does this instead, and is alive `more` seconds after it. Doing nothing else is still
    /// the same death.
    #[track_caller]
    fn helps(&self, back: f32, more: f32, mut does: impl FnMut(&World, u32) -> Input, was: impl Fn(&World) -> Input) -> World {
        assert!(self.past.len() > (back / DT) as usize, "dead after {} steps", self.past.len());
        let from = &self.past[self.past.len() - (back / DT) as usize];
        let mut same = from.clone();
        for _ in 0..(back / DT) as u32 + 2 { let i = was(&same); same.step(&i); }
        assert_eq!(same.phase, Phase::Lost, "it was not going to happen anyway");
        let mut w = from.clone();
        for k in 0..((back + more) / DT) as u32 { let i = does(&w, k); w.step(&i); assert_eq!(w.phase, Phase::Play, "it did not help: {} after {:.2} of {back:.2} s", w.ended_by, k as f32 * DT); }
        w
    }
}
fn to(w: &World, x: f32, y: f32) -> f32 { (y - w.player.y).atan2(x - w.player.x) }

// ------------------------------------------------------------ advice, carried out

#[test]
fn a_potion_left_on_the_belt_would_have_saved_them() {
    let mut w = room();
    comes(&mut w, MobKind::Bonehand, 9.5, 6., false);
    (w.player.items, w.player.known) = (vec![Item::Gloom, Item::Healing], vec![]);
    // Nobody can be told to drink what they do not know.
    assert_eq!(dies(w.clone(), still).end.fate.help, []);
    w.player.known = vec![Item::Healing];
    let d = dies(w, still);
    assert_eq!(d.end.fate.help, [Help::Drink]);
    d.helps(1., 0.5, |_, k| Input { slot: if k == 0 { 2 } else { 0 }, ..still(&d.end) }, still);
}

#[test]
fn plates_that_lay_there_would_have_stopped_it() {
    let mut w = room();
    w.lab_gear(0., true, false);
    w.step(&Input { drop_key: true, ..Default::default() });
    assert!(w.player.gear.plates.is_none() && w.lost.len() == 1);
    for _ in 0..60 * 4 { w.step(&still(&w)); }
    let seared = w.clone();
    comes(&mut w, MobKind::Bonehand, 9.5, 3., false);
    let d = dies(w, still);
    d.says(Help::Wear);
    let on = d.helps(1.5, 0.3, |w, k| { let at = w.lost.first().map_or(ME, |l| (l.at.0, l.at.1)); Input { aim: Some(to(w, at.0, at.1)), use_: k == 20, ..Default::default() } }, still);
    assert!(on.player.lives == 1 && on.lost.is_empty() && on.player.gear.armour() < 1., "they took the blow");
    // Not from fire: they do not stop that.
    let mut w = seared;
    w.lab_light(ME.0, ME.1);
    assert_eq!(dies(w, still).end.fate.help, []);
}

#[test]
fn a_shot_into_what_it_stood_in_would_have_stopped_it() {
    // Where it will stand.
    let mut w = room();
    comes(&mut w, MobKind::Clockwork, 9.5, 6., false);
    w.player.weapons = vec![Weapon::Sword, Weapon::Pistol];
    let dry = dies(w.clone(), still).end;
    let at = (dry.mobs[0].x, dry.mobs[0].y);
    w.lab_pour(Stuff::Water, at.0, at.1 - 0.3);
    assert!(w.pools.at(ME.0, ME.1).is_none());
    // With powder in it the gun fires a ball, and with no ether it fires nothing.
    assert_eq!(dies(w.clone(), still).end.fate.help, []);
    w.player.charges = 0;
    assert_eq!(dies(w.clone(), still).end.fate.help, []);
    w.player.ether = 10.;
    let d = dies(w.clone(), still);
    assert_eq!(d.end.fate.help, [Help::Charge(Stuff::Water)]);
    // The gun is the next thing to hand.
    let shoots = |w: &World, k: u32| { let m = &w.mobs[0]; Input { aim: Some(to(w, m.x, m.y)), next: k == 0, attack: k > 25, ..Default::default() } };
    let end = d.helps(0.7, 0.5, shoots, still);
    assert!(end.player.ether < 10. && end.player.weapon == Weapon::Pistol);
    // And not when the player is in the same water.
    for y in [8.6, 9., 9.5, 9.5] { w.lab_pour(Stuff::Water, 9.5, y); }
    assert_eq!(dies(w, still).end.fate.help, []);
}

#[test]
fn fire_would_have_dealt_with_it() {
    // It comes over what was spilt, and there is a brazier at the player's back.
    let mut w = room();
    let (fx, fy) = lab::FIRE;
    (w.player.x, w.player.y) = (fx - 1.3, fy);
    let west = |_: &World| Input { aim: Some(PI), ..Default::default() };
    comes(&mut w, MobKind::Bonehand, 5.7, fy, false);
    let dry = dies(w.clone(), west);
    assert!(!dry.end.fate.help.iter().any(|h| matches!(h, Help::Burn(_))), "{:?}", dry.end.fate.help);
    let at = dry.end.mobs[0].x;
    w.lab_pour(Stuff::Oil, at - 0.35, fy);
    w.lab_pour(Stuff::Oil, at - 0.35, fy);
    let d = dies(w, west);
    d.says(Help::Burn(Stuff::Oil));
    // Through the brazier with the blade, and then at whoever is there.
    let it = |w: &World| w.mobs.first().map_or((5.7, fy), |m| (m.x, m.y));
    let end = d.helps(2.2, 1., |w, k| { let m = it(w); if k < 45 { Input { aim: Some(0.), attack: k == 0, ..Default::default() } } else { Input { aim: Some(to(w, m.0, m.1)), pitch: -0.5, attack: true, ..Default::default() } } }, west);
    assert!(end.mobs.iter().all(|m| m.burning() || m.mode == Mode::Dead));
}

/// Another real floor, the player on this side of a door, and somebody coming from beyond it.
fn chased() -> (World, usize) {
    let mut w = World::lab_door(3, Biome::Timber);
    let (x, y) = (w.player.x, w.player.y);
    let i = (0..w.floor.doors.len()).filter(|i| w.floor.doors[*i].kind == DoorKind::Door).min_by(|a, b| { let d = |i: usize| { let c = w.floor.doors[i].center(); (c.0 - x).hypot(c.1 - y) }; d(*a).total_cmp(&d(*b)) }).unwrap();
    let c = w.floor.doors[i].center();
    (w.player.x, w.player.y) = (c.0 + (x - c.0) * 0.7, c.1 + (y - c.1) * 0.7);
    (w.player.px, w.player.py) = (w.player.x, w.player.y);
    (w.player.lives, w.player.safe_until, w.player.ether, w.player.kits, w.player.items) = (1, 0., 0., 0, vec![]);
    let id = comes(&mut w, MobKind::Bonehand, c.0 - (x - c.0) * 1.2, c.1 - (y - c.1) * 1.2, false);
    let me = (w.player.x, w.player.y);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.face = (me.1 - m.y).atan2(me.0 - m.x);
    (w, i)
}
#[test]
fn a_door_would_have_kept_it_out() {
    let (mut w, i) = chased();
    let c = w.floor.doors[i].center();
    let looks = move |w: &World| Input { aim: Some(to(w, c.0, c.1)), ..Default::default() };
    // Without planks there is nothing to be said.
    assert_eq!(dies(w.clone(), looks).end.fate.help, []);
    w.player.kits = 1;
    let d = dies(w, looks);
    assert_eq!(d.end.fate.help, [Help::Bar]);
    let back = (d.past.len() - 1) as f32 * DT;
    let end = d.helps(back, 1., |w, k| Input { bar: k == 0, ..looks(w) }, looks);
    assert!(end.floor.doors[i].barred);
}

#[test]
fn the_cold_would_have_stopped_it() {
    let mut w = room();
    comes(&mut w, MobKind::Slime, 9.5, 6., false);
    w.player.ether = 13.;
    assert_eq!(dies(w.clone(), still).end.fate.help, [], "it costs more than that");
    w.player.ether = 14.;
    let d = dies(w.clone(), still);
    assert_eq!(d.end.fate.help, [Help::Still]);
    d.helps(0.4, 0.5, |w, k| Input { power: k == 0, ..still(w) }, still);
    // Of no use against whoever stands beside it.
    comes(&mut w, MobKind::Bonehand, 7., 9.5, false);
    comes(&mut w, MobKind::Bonehand, 12., 9.5, false);
    let d = dies(w, still).end;
    assert!(d.mobs.iter().filter(|m| (m.x - ME.0).hypot(m.y - ME.1) < 3.).count() > 1 && d.fate.help.is_empty(), "{:?}", d.fate.help);
}

#[test]
fn and_the_fire_under_them() {
    let mut w = room();
    w.lab_light(ME.0, ME.1);
    assert_eq!(dies(w.clone(), still).end.fate.help, []);
    w.player.ether = 14.;
    let d = dies(w, still);
    assert_eq!(d.end.fate.help, [Help::Douse]);
    let back = (d.past.len() - 2) as f32 * DT;
    d.helps(back, 2., |w, k| Input { power: k == 0, pitch: -1.2, ..still(w) }, still);
}

// ------------------------------------------------------------ nothing to be said

#[test]
fn where_nothing_would_have_helped_nothing_is_said() {
    // Everything a person can carry, and none of it any use against what this is.
    let rich = |w: &mut World| { (w.player.ether, w.player.charges, w.player.kits, w.player.items) = (90., 0, 3, vec![Item::Bomb, Item::Gloom]); };
    // The one that nothing holds.
    let mut w = room();
    rich(&mut w);
    comes(&mut w, MobKind::Reaper, 9.5, 5., false);
    let d = dies(w, still).end;
    assert_eq!((d.fate.help.clone(), d.fate.losses.len()), (vec![], 1), "{}", d.ended_by);
    // The Warden, who is braced against the cold.
    let mut w = room();
    rich(&mut w);
    comes(&mut w, MobKind::Warden, 9.5, 5., false);
    assert_eq!(dies(w, still).end.fate.help, []);
    // Their own shot, through the water they stood in.
    let mut w = room();
    rich(&mut w);
    for y in [7.5, 8.5, 9.5, 7.5, 8.5, 9.5] { w.lab_pour(Stuff::Water, 9.5, y); }
    w.equip(Weapon::Pistol);
    let d = dies(w, |w| Input { pitch: -0.6, attack: w.time > 1., ..still(w) }).end;
    assert_eq!((d.fate.help.clone(), d.fate.losses[0].stood), (vec![], Some(Stuff::Water)));
}

// ------------------------------------------------------------ the account

#[test]
fn it_is_written_down_what_mattered() {
    let mut w = room();
    comes(&mut w, MobKind::Bonehand, 9.5, 6., true);
    let l = dies(w.clone(), still).end.fate.losses[0].clone();
    assert_eq!((&*l.by, l.depth, l.lives, l.iron, l.behind, l.past, l.stood), ("a Bonehand", 1, 1, true, false, false, None));
    // With their back to it.
    assert!(dies(w, |_| Input { aim: Some(FRAC_PI_2), ..Default::default() }).end.fate.losses[0].behind);
    // In plates, on spilt oil that burns.
    let mut w = room();
    w.lab_gear(0., true, false);
    w.lab_pour(Stuff::Oil, ME.0, ME.1);
    w.lab_light(ME.0, ME.1);
    let l = dies(w, still).end.fate.losses[0].clone();
    assert_eq!((&*l.by, l.iron, l.past, l.stood), ("a fire that got loose", false, true, Some(Stuff::Oil)));
}

#[test]
fn it_has_an_end() {
    let mut w = room();
    comes(&mut w, MobKind::Bonehand, 9.5, 6., false);
    (w.player.lives, w.player.max_lives) = (10, 10);
    let d = dies(w, still).end;
    assert_eq!((d.fate.losses.len(), d.stats.lives_lost), (LOSSES, 10));
    assert!(d.fate.losses.windows(2).all(|l| l[0].at < l[1].at) && d.fate.help.len() <= HELPS);
}

const TWO: [Pair; 2] = [Pair(Stuff::Water, Stuff::Ember), Pair(Stuff::Tallow, Stuff::Ember)];
fn has_two(w: &World) -> bool { TWO.iter().all(|p| w.fate.tried.has(*p)) }
/// A life lost on the first floor to somebody's blow, two things tried, and the stair taken: the game writes the checkpoint.
fn saved() -> World {
    let mut w = World::new(77, Delver::ALL[2]);
    w.mobs.clear();
    // Nothing lies about that would turn the blow.
    w.lost.clear();
    let open = |w: &World, x: f32, y: f32| w.floor.flags[w.floor.idx(x, y)] & SOLID == 0;
    let beside = |w: &World, x: f32, y: f32| [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|d| (x + d.0, y + d.1)).find(|p| open(w, p.0, p.1)).expect("somewhere to stand");
    let (x, y) = (w.player.x, w.player.y);
    let at = beside(&w, x, y);
    comes(&mut w, MobKind::Bonehand, at.0, at.1, false);
    for _ in 0..60 * 20 { if w.fate.losses.is_empty() { w.step(&Input { aim: Some(to(&w, at.0, at.1)), ..Default::default() }); } }
    assert!(w.fate.losses.len() == 1 && w.player.lives > 0 && w.phase == Phase::Play, "one blow and not the last: {:?}", w.fate.losses);
    w.mobs.clear();
    for p in TWO { w.fate.tried.add(p); }
    w.player.gems = w.toll;
    let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < ways::UP).map(|t| (t.x, t.y)).unwrap();
    let at = beside(&w, s.0, s.1);
    (w.player.x, w.player.y, w.player.px, w.player.py) = (at.0, at.1, at.0, at.1);
    for k in 0..60 * 5 { if w.depth == 1 { w.step(&Input { aim: Some(to(&w, s.0, s.1)), use_: k % 10 == 9, ..Default::default() }); } }
    assert_eq!(w.depth, 2, "the stair was not taken: {:?}", w.prompt);
    w
}
#[test]
fn it_is_in_the_save_and_an_old_one_still_loads() {
    let w = saved();
    let r = World::resume(w.checkpoint()).unwrap();
    assert_eq!((&r.fate.losses, has_two(&r), r.checkpoint()), (&w.fate.losses, true, w.checkpoint()));
    // From before there was any of it, and from a bank with other rows and a hand that slipped.
    let old: Vec<&str> = w.checkpoint().split(' ').filter(|p| !p.starts_with("fate=") && !p.starts_with("tried=")).collect();
    let r = World::resume(&old.join(" ")).expect("an old line loads");
    assert!(r.fate.losses.is_empty() && r.fate.tries() == 0 && r.depth == 2);
    let odd = format!("{} fate=1:0:x:1:0:-:a_slime,2:0:4:1:3:cheese:a_new:thing;_and_more,, tried=cheese+water,lamp_oil+ember", old.join(" "));
    let r = World::resume(&odd).unwrap();
    assert_eq!(r.fate.losses.iter().map(|l| (&*l.by, l.stood)).collect::<Vec<_>>(), [("a new:thing, and more", None)]);
    assert_eq!(r.fate.tries(), 1);
}

// ------------------------------------------------------------ what is tried

/// A lit blade put to spilt oil.
fn lights(w: &mut World) {
    w.lab_pour(Stuff::Oil, 9.5, 8.3);
    w.lab_blade();
    for k in 0..50 { w.step(&Input { pitch: -0.75, attack: k == 0, ..still(w) }); }
}
fn only(a: Stuff, b: Stuff) -> Pairs { [Pair(a, b)].into_iter().collect() }
#[test]
fn trying_something_pays_once() {
    let mut w = room();
    w.player.lives = 9;
    let oil = only(Stuff::Oil, Stuff::Ember);
    lights(&mut w);
    assert_eq!((&w.fate.tried, w.player.ether), (&oil, PAYS));
    assert_eq!(w.events.iter().filter(|e| e.kind == Ev::Tried).count(), 1);
    for _ in 0..3 { for _ in 0..60 * 12 { w.step(&still(&w)); } lights(&mut w); }
    assert_eq!((&w.fate.tried, w.player.ether), (&oil, PAYS), "never again");
}
#[test]
fn what_happens_by_itself_pays_nothing() {
    let mut w = room();
    w.lab_pour(Stuff::Oil, 9.5, 6.5);
    w.lab_light(9.5, 6.5);
    for _ in 0..60 { w.step(&still(&w)); }
    assert_eq!((&w.met, w.fate.tries(), w.player.ether), (&only(Stuff::Oil, Stuff::Ember), 0, 0.));
}
/// A barrel is holed, and what was in it finds the fire a while later.
#[test]
fn what_is_let_loose_is_still_theirs_when_it_gets_there() {
    let mut w = room();
    w.player.lives = 9;
    let (x, y) = lab::WATER;
    (w.player.x, w.player.y) = (x, y + 1.2);
    w.lab_light(x + 1., y);
    w.lab_light(x - 1., y);
    let water = Pair(Stuff::Water, Stuff::Ember);
    for k in 0..60 * 8 { w.step(&Input { attack: k < 200, pitch: -0.4, ..still(&w) }); if w.fate.tried.has(water) { break; } }
    assert!(w.fate.tried.has(water) && w.player.ether >= PAYS && w.deeds.contains(&Deed::Doused), "{:?} {:?}", w.fate.tried, w.deeds);
}
/// Going back to the save gives the ether back with the mark, and keeping the mark keeps it paid.
#[test]
fn a_save_is_no_way_to_be_paid_twice() {
    let w = saved();
    let had = |w: &World| (w.player.ether, w.fate.tried.clone());
    let start = had(&World::resume(w.checkpoint()).unwrap());
    for _ in 0..3 {
        let mut r = World::resume(w.checkpoint()).unwrap();
        assert_eq!(had(&r), start);
        r.mobs.clear();
        let (x, y) = (r.player.x, r.player.y);
        r.lab_pour(Stuff::Oil, x, y);
        r.lab_blade();
        for k in 0..40 { r.step(&Input { pitch: -1.2, attack: k == 0, ..still(&r) }); }
        // The row was in the save already.
        assert!(has_two(&r));
    }
    // All there ever is to be had.
    assert!(MEETINGS.len() as f32 * PAYS <= 100., "less than one life in a run");
}

/// However long the table gets, the first time of each is worth something, and all of it is one purse.
#[test]
fn every_way_two_stuffs_meet_pays_something() {
    for ways in 1..1000 { assert!(pays(ways) > 0. && (pays(ways) * ways as f32 - PURSE as f32).abs() < 0.01, "{ways}: {}", pays(ways)); }
    assert_eq!(PAYS, pays(MEETINGS.len()));
}

// ------------------------------------------------------------ deeds

#[test]
fn deeds_that_ask_for_understanding() {
    // Two in armour in one pool, nearly done for, and a charge into it.
    let mut w = room();
    for y in [6., 6.4, 6.2, 6.2] { for x in [8.6, 9., 9.5, 10., 10.4] { w.lab_pour(Stuff::Water, x, y); } }
    for x in [8.6, 10.4] { let id = w.lab_guard(x, 6.2, true); let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); (m.hp, m.timer) = (3, 60.); m.set(Mode::Stagger); }
    (w.player.charges, w.player.ether, w.player.lives) = (0, 20., 9);
    w.equip(Weapon::Pistol);
    // Down at the water before them.
    for k in 0..90 { for m in &mut w.mobs { m.timer = 60.; } w.step(&Input { pitch: -0.42, attack: k == 40, ..still(&w) }); }
    assert!(w.mobs.iter().all(|m| m.mode == Mode::Dead), "{:?}", w.mobs.iter().map(|m| (m.hp, m.mode)).collect::<Vec<_>>());
    assert!(w.deeds.contains(&Deed::Conductor) && w.deeds.contains(&Deed::Unscathed), "{:?}", w.deeds);
    // With a sword there is nothing to it.
    let mut w = room();
    let id = w.lab_guard(9.5, 8.3, true);
    w.player.lives = 9;
    for k in 0..60 * 20 { for m in &mut w.mobs { if m.mode != Mode::Dead { m.set(Mode::Stagger); (m.timer, m.x, m.y) = (60., 9.5, 8.3); } } w.step(&Input { attack: k % 2 == 0, ..still(&w) }); }
    assert!(!w.mobs.iter().any(|m| m.id == id && m.mode != Mode::Dead), "{:?}", w.mobs[0].hp);
    assert!(!w.deeds.contains(&Deed::Unscathed), "{:?}", w.deeds);
}
/// Three pairs brought together, with somebody held in the middle of a fight so far from each of them.
fn three_things(off: f32) -> World {
    let mut w = room();
    w.player.lives = 9;
    let id = w.lab_guard(9.5, 5.5, true);
    // Oil with a lit blade, and tallow, and then water on a fire of their own.
    for (k, s) in [Stuff::Oil, Stuff::Tallow, Stuff::Oil].into_iter().enumerate() {
        assert!(!w.deeds.contains(&Deed::ThreeWays), "{k}");
        let x = 7.5 + 2. * k as f32;
        let hold = |w: &mut World| for m in &mut w.mobs { if m.id == id { m.set(Mode::Stagger); (m.timer, m.hp, m.x, m.y) = (60., 4, x, 8.3 - off); } };
        (w.player.x, w.player.y) = (x, 9.5);
        w.lab_pour(s, x, 8.3);
        w.lab_blade();
        for i in 0..90 { hold(&mut w); if k == 2 && i > 60 && i % 5 == 0 { w.lab_pour(Stuff::Water, x, 8.3); } w.step(&Input { pitch: -0.75, attack: i == 0, ..still(&w) }); }
    }
    w
}
#[test]
fn three_things_in_one_fight_and_six_in_a_run() {
    let mut w = three_things(2.);
    assert!(w.deeds.contains(&Deed::ThreeWays), "{:?} {:?}", w.fate.tried, w.deeds);
    // In sight, and in no fight that this had to do with. They are tried all the same.
    let far = three_things(5.);
    assert!(!far.deeds.contains(&Deed::ThreeWays) && far.fate.tries() >= 3, "{:?} {:?}", far.fate.tried, far.deeds);
    assert!(far.mobs.iter().any(|m| far.beside(m.x, m.y)));
    assert!(!w.deeds.contains(&Deed::Assayer));
    for p in Pair::all().take(6) { w.fate.tried.add(p); }
    w.step(&still(&w));
    assert!(w.deeds.contains(&Deed::Assayer));
}

/// How often the bot does each deed about matter without meaning to, in the sixty runs of `playthrough`.
#[test]
#[ignore = "a measurement, not a check: cargo test --release --test fate -- --ignored --nocapture deeds_in"]
fn deeds_in_sixty_runs() {
    let of = |t: u32| (0..60u32).filter(|s| s % 4 == t).map(|seed| {
        let mut w = World::new(seed * 7919 + 5, Delver::ALL[seed as usize % Delver::ALL.len()]);
        let mut bot = Bot::new(seed % 2 == 0);
        for _ in 0..25 * 60 * 60 {
            let i = bot.play(&w);
            w.step(&i);
            w.events.clear();
            if w.phase == Phase::Crossroads { w.climb_out(); }
            if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        }
        (seed, w.deeds.clone(), w.fate.tries())
    }).collect::<Vec<_>>();
    let mut all: Vec<_> = gem_asked::map(0..4, of).into_iter().flatten().collect();
    all.sort_by_key(|a| a.0);
    for d in [Deed::Unscathed, Deed::ThreeWays, Deed::Conductor, Deed::Doused, Deed::Assayer] {
        let who: Vec<u32> = all.iter().filter(|a| a.1.contains(&d)).map(|a| a.0).collect();
        println!("{} in {} of {}: {who:?}", d.info().0, who.len(), all.len());
    }
}

// ------------------------------------------------------------ many deaths

/// What the world does not keep about one plate: when it last sounded and whose foot that was, when its teeth came up, and since
/// when the player has been on it. World times.
#[derive(Clone, Default)]
struct Plate { state: u8, sounded: f32, me: bool, other: bool, up: f32, on: Option<f32> }
/// Every plate of the floor the player is on, watched from step to step.
#[derive(Default)]
struct Plates { floor: (u32, u32), all: Vec<Plate>, feet: Vec<(f32, f32)> }
impl Plates {
    /// Before a step: creatures tread where they are now, for they move after the plates have had their turn.
    fn before(&mut self, w: &World) { self.feet.clear(); self.feet.extend(w.mobs.iter().filter(|m| m.grounded()).map(|m| (m.x, m.y))); }
    /// After it. If the player died of a plate, says how.
    fn after(&mut self, w: &World) -> Option<String> {
        if self.floor != (w.depth, w.floor.seed) { (self.floor, self.all) = ((w.depth, w.floor.seed), vec![]); }
        self.all.resize(w.floor.things.len().max(self.all.len()), Plate::default());
        let p = &w.player;
        let off = |x: f32, y: f32| (p.x - x).abs().max((p.y - y).abs());
        let teeth = |k: ThingKind| matches!(k, ThingKind::Spikes | ThingKind::Flag);
        // Whoever has just died of one was on it, wherever the blow has thrown them.
        let fatal = (w.phase == Phase::Lost && w.fate.losses.last().is_some_and(|l| l.by == "the floor's own spikes"))
            .then(|| w.floor.things.iter().enumerate().filter(|(_, t)| teeth(t.kind) && t.state == 2).min_by(|a, b| off(a.1.x, a.1.y).total_cmp(&off(b.1.x, b.1.y))).map(|t| t.0)).flatten();
        for (i, t) in w.floor.things.iter().enumerate().filter(|(_, t)| teeth(t.kind)) {
            let a = &mut self.all[i];
            if off(t.x, t.y) < 0.55 || fatal == Some(i) { a.on.get_or_insert(w.time); } else { a.on = None; }
            if t.state == 1 && t.t == 0. {
                a.sounded = w.time;
                if a.state != 1 { (a.me, a.other) = (a.on.is_some(), self.feet.iter().any(|f| (f.0 - t.x).abs().max((f.1 - t.y).abs()) < 0.55)); }
            }
            if t.state == 2 && a.state != 2 { a.up = w.time; }
            a.state = t.state;
        }
        let i = fatal?;
        let (t, a) = (&w.floor.things[i], &self.all[i]);
        let on = a.on.unwrap();
        let bit = if a.up == w.time { "as they rose" } else if on > a.up { "up already, walked onto" } else { "up already, on it since before" };
        let whose = match (a.me, a.other) { (true, false) => "player", (false, true) => "creature", (true, true) => "both", _ => "nobody seen" };
        Some(format!("{:?}: {bit}; set off by {whose}; {}", t.kind, if on <= a.sounded { "on it since it sounded" } else { "came onto it later" }))
    }
}
#[test]
fn the_watch_on_the_plates_sees_what_happens() {
    // Where the player is, step by step, and whether a creature is on the plate as it all begins.
    let ends = |guard: bool, on: &dyn Fn(u32) -> bool| {
        let mut w = room();
        w.player.lives = 1;
        w.lab_rest(ThingKind::Spikes, 9.5, 5.5);
        let mut all = Plates::default();
        if guard { comes(&mut w, MobKind::Bonehand, 9.5, 5.5, false); }
        for n in 0..90 {
            if n == 1 { w.mobs.clear(); }
            (w.player.x, w.player.y) = if on(n) { (9.5, 5.5) } else { ME };
            all.before(&w);
            w.step(&still(&w));
            if let Some(how) = all.after(&w) { return how; }
        }
        "nothing".into()
    };
    assert_eq!(ends(false, &|_| true), "Spikes: as they rose; set off by player; on it since it sounded");
    assert_eq!(ends(true, &|n| n > 10), "Spikes: as they rose; set off by creature; came onto it later");
    assert_eq!(ends(false, &|n| n == 0 || n > 35), "Spikes: up already, walked onto; set off by player; came onto it later");
    assert_eq!(ends(false, &|_| false), "nothing");
}

/// Two hundred of the bot's deaths: how often there is something to be said, and whether it is true. What can be done with one or two
/// presses is carried out from a little before the end, and the bot plays on.
#[test]
#[ignore = "a measurement, not a check: cargo test --release --test fate -- --ignored --nocapture"]
fn what_two_hundred_deaths_were_told() {
    let of = |t: u32| {
        let mut out = vec![];
        for seed in (0..1200).filter(|s| s % 4 == t) {
            if out.len() >= 55 { break; }
            let mut w = World::new(seed * 7919 + 5, Delver::ALL[seed as usize % Delver::ALL.len()]);
            let mut bot = Bot::new(seed % 2 == 0);
            let mut past: VecDeque<World> = VecDeque::new();
            let (mut plates, mut spiked) = (Plates::default(), None);
            for n in 0..25 * 60 * 60 {
                if n % 12 == 0 { past.push_back(w.clone()); if past.len() > 10 { past.pop_front(); } }
                let i = bot.play(&w);
                plates.before(&w);
                w.step(&i);
                spiked = plates.after(&w);
                w.events.clear();
                if w.phase == Phase::Crossroads { w.climb_out(); }
                if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
            }
            if w.phase != Phase::Lost { continue; }
            let mut tried = vec![];
            for h in &w.fate.help { if let Some(ok) = carry(&w, &past, *h) { tried.push((*h, ok, bot_alone(&w, &past))); } }
            let p = &w.player;
            let near: Vec<String> = w.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead && (m.x - p.x).hypot(m.y - p.y) < 3.).map(|m| format!("{:?}/{:?}", m.kind, m.mode)).collect();
            let gun = p.weapons.iter().any(|w| w.info().balls > 0);
            out.push((w.fate.help.clone(), tried, w.fate.tries(), format!("{seed} floor {} {:?} | ether {:.0} charges {} gun {gun} kits {} items {:?} plates {:.2} suits {} | near {near:?} | {:?}", w.depth, w.fate.losses.last().unwrap(), p.ether, p.charges, p.kits, p.items.iter().filter(|i| w.knows(**i)).collect::<Vec<_>>(), p.gear.armour(), w.lost.iter().filter(|l| l.suit.is_some()).count(), w.fate.help), spiked));
        }
        out
    };
    let all: Vec<_> = gem_asked::map(0..4, of).into_iter().flatten().collect();
    println!("{} deaths, {} with nothing to say, {} with two things", all.len(), all.iter().filter(|a| a.0.is_empty()).count(), all.iter().filter(|a| a.0.len() == 2).count());
    let mut n = std::collections::BTreeMap::new();
    for h in all.iter().flat_map(|a| &a.0) { *n.entry(format!("{h:?}")).or_insert(0) += 1; }
    println!("{n:?}");
    let mut done = std::collections::BTreeMap::new();
    for (h, ok, alone) in all.iter().flat_map(|a| &a.1) { let e = done.entry(format!("{h:?}")).or_insert((0, 0, 0)); e.1 += *alone as i32; e.2 += 1; e.0 += *ok as i32; }
    println!("carried out, and alive a second after the death (with it, the same bot without it, of): {done:?}");
    println!("pairs tried in a run, by how many runs: {:?}", (0..8).map(|k| all.iter().filter(|a| a.2 == k).count()).collect::<Vec<_>>());
    let mut how = std::collections::BTreeMap::new();
    for s in all.iter().filter_map(|a| a.4.as_ref()) { *how.entry(s).or_insert(0) += 1; }
    println!("of the floor's own spikes, {}:", how.values().sum::<i32>());
    for (s, n) in how { println!("  {n:3} {s}"); }
    for a in &all { println!("{}{}", a.3, a.4.as_ref().map_or(String::new(), |s| format!(" | {s}"))); }
    assert!(all.len() >= 200);
}
/// Does as it is told from some moment before the end, and says whether that got the player past it. None for what takes more than a press.
fn carry(end: &World, past: &VecDeque<World>, h: Help) -> Option<bool> {
    if !matches!(h, Help::Drink | Help::Still | Help::Douse) { return None; }
    Some(plays_on(end, past, Some(h)))
}
/// What becomes of it from the same moment when nobody is told anything.
fn bot_alone(end: &World, past: &VecDeque<World>) -> bool { plays_on(end, past, None) }
fn plays_on(end: &World, past: &VecDeque<World>, h: Option<Help>) -> bool {
    let foe = |w: &World| w.mobs.iter().filter(|m| m.fightable()).map(|m| ((m.x - w.player.x).hypot(m.y - w.player.y), m)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|m| to(w, m.1.x, m.1.y));
    // One moment, half a second before the end or a little less.
    past.iter().find(|w| end.time - w.time < 0.5).is_some_and(|from| {
        let (mut w, mut bot) = (from.clone(), Bot::new(true));
        w.player.craft.power = powers::Power::Set;
        let slot = w.player.items.iter().position(|i| *i == Item::Healing).map_or(0, |i| i as u8 + 1);
        for k in 0..((end.time + 1. - from.time) / DT) as u32 {
            let i = match h {
                Some(Help::Drink) if k == 0 => Input { slot, ..Default::default() },
                Some(Help::Still) if k < 3 => Input { power: k == 1, aim: foe(&w), ..Default::default() },
                Some(Help::Douse) if k < 3 => Input { power: k == 1, pitch: -1.2, ..Default::default() },
                _ => bot.play(&w),
            };
            w.step(&i);
            w.events.clear();
            if w.phase == Phase::Lost { return false; }
        }
        true
    })
}
