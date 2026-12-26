//! Creatures and rooms made without programming: that the workbench makes them, that what it makes is what the rules and the
//! generator go by, that it can be kept, and that those the game has can be beaten with what they are made of.

use gem_core::beings::nature;
use gem_core::bench::{Bench, Done, Page};
use gem_core::made::Made;
use gem_core::map::{Floor, MobKind, Options, SOLID, ThingKind};
use gem_core::scene::Place;
use gem_core::tries::Aim;
use gem_core::tuning::EYE_H;
use gem_core::*;
use gem_matter::{Can, Figure, Stuff, V, Zone, able, plan, sheet, trial};

const AT: (f32, f32) = (9.5, 6.);
fn bare() -> World {
    // Each caller gets a private copy. Bench edits must never get back to the fixture.
    static EMPTY: std::sync::OnceLock<World> = std::sync::OnceLock::new();
    EMPTY.get_or_init(|| {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 9.5, 9.5, 9.5);
        w
    }).clone()
}
fn aim(w: &World, x: f32, y: f32, h: f32) -> Aim { let eye = V(w.player.x, w.player.y, EYE_H); Aim { eye, dir: (V(x, y, h) - eye).norm(), spot: (x, y), room: Some((x, y)) } }
/// Looking at the one that is there, about so high up and so far to one side.
fn onto(w: &World, side: f32, h: f32) -> Aim {
    let m = w.mobs.last().unwrap();
    (0..400).map(|k| { let (a, r) = (k as f32 * 2.4, 0.015 * (k as f32).sqrt()); aim(w, m.x + side + a.cos() * r, m.y, h + a.sin() * r) }).find(|a| w.look(a.eye, a.dir, 12.).is_some_and(|l| matches!(l.what, inspect::What::Mob(_)))).expect("it is in sight")
}
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&i); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn count(f: Figure, is: impl Fn(&gem_matter::Slot) -> bool) -> usize { plan(f).slots.iter().filter(|s| is(s)).count() }

// ------------------------------------------------------------ the page `creature`
#[test]
fn a_creature_is_painted_told_what_it_can_do_tried_and_kept() {
    let mut w = bare();
    let mut b = Bench::on(Page::Body);
    let set = |b: &mut Bench, w: &mut World, row: &str, to: &str| assert!(b.set(w, Page::Body, row, to), "{row} {to}: {:?}", b.sheet(w));
    set(&mut b, &mut w, "do", "the sheet");
    set(&mut b, &mut w, "deed", "set it down");
    let at = aim(&w, AT.0, AT.1, 0.);
    assert_eq!(b.act(&mut w, &at), Done::Nothing);
    assert!(w.mobs.len() == 1 && w.mobs[0].kind == MobKind::Draft);
    // Paint goes where the eyes are, and it is that grain's own stuff from then on.
    set(&mut b, &mut w, "do", "paint it");
    set(&mut b, &mut w, "with", "wear");
    set(&mut b, &mut w, "stuff", "iron");
    set(&mut b, &mut w, "where", "0.25 tile, both");
    let at = onto(&w, 0., 1.1);
    let had = plan(Figure::Draft).slots.len();
    assert_eq!(b.act(&mut w, &at), Done::Nothing);
    let layer = count(Figure::Draft, |s| s.worn && s.stuff == Stuff::Iron);
    assert!(layer > 40 && plan(Figure::Draft).slots.len() == had + layer, "{layer}: {}", w.draft_text());
    // The one that stood there is one of these now.
    assert!(w.mobs.len() == 1 && (w.mobs[0].x, w.mobs[0].y) != (0., 0.));
    // What it can do is what its body can.
    set(&mut b, &mut w, "do", "what it can do");
    set(&mut b, &mut w, "it can", "walk");
    set(&mut b, &mut w, "with", "not at all");
    assert!(!gem_matter::has(Figure::Draft, Can::Walk) && gem_matter::has(Figure::Draft, Can::See));
    set(&mut b, &mut w, "it can", "strike");
    set(&mut b, &mut w, "with", "ArmL");
    assert_eq!(able(Figure::Draft, Can::Strike, |z| if z == Zone::ArmL { 0. } else { 1. }), 0.);
    // ...what it is, and its numbers.
    set(&mut b, &mut w, "do", "what it is");
    set(&mut b, &mut w, "which", "bleeds");
    set(&mut b, &mut w, "is", "lamp oil");
    set(&mut b, &mut w, "do", "its numbers");
    set(&mut b, &mut w, "which", "hp");
    set(&mut b, &mut w, "is", "9");
    assert_eq!((w.mobs[0].sap(), w.mobs[0].hp, nature(MobKind::Draft).unwrap().hp), (Some(Stuff::Oil), 9, 9));
    // It lives by that: with the arm it strikes with gone, it strikes no more.
    let mut o = w.clone();
    assert!(o.mobs[0].can(Can::Strike) == 1.);
    o.mobs[0].strip(&[Zone::ArmL]);
    assert!(o.mobs[0].can(Can::Strike) == 0. && o.mobs[0].can(Can::See) == 1.);
    wait(&mut o, 2.);
    // Something in its hand.
    set(&mut b, &mut w, "do", "carry");
    set(&mut b, &mut w, "what", "axe");
    let at = onto(&w, 0.2, 0.9);
    assert_eq!(b.act(&mut w, &at), Done::Nothing, "{:?}", b.sheet(&w).text);
    let axe = count(Figure::Draft, |s| s.zone == Zone::Held);
    assert!(axe >= plan(Figure::WAxe).slots.len());
    // Taken back, and kept.
    set(&mut b, &mut w, "do", "the sheet");
    let text = w.draft_text().to_string();
    set(&mut b, &mut w, "deed", "undo");
    let at = aim(&w, AT.0, AT.1, 0.);
    assert_eq!(b.act(&mut w, &at), Done::Nothing);
    assert!(!w.draft_text().contains("WAxe") && text.contains("bear WAxe as Held"));
    set(&mut b, &mut w, "deed", "keep it");
    assert_eq!(b.act(&mut w, &at), Done::Write("crates/matter/sheets/draft.txt".into(), w.draft_text().into()));
    // Another world knows nothing of it.
    let mut other = bare();
    step(&mut other, Input::default());
    assert_eq!(nature(MobKind::Draft).unwrap().hp, 5);
    step(&mut w, Input::default());
    assert_eq!(nature(MobKind::Draft).unwrap().hp, 9);
}
/// What cannot be is told and changes nothing.
#[test]
fn a_wrong_sheet_changes_nothing_and_says_which_line() {
    let mut w = bare();
    w.lab_beast(MobKind::Draft, AT.0, AT.1);
    let was = w.draft_text().to_string();
    for (more, says) in [("cut at 0,0,0.45 r 0.25", "piece"), ("voice Song", "line 2: one of"), ("hp 900", "line 2: a number from 1 to 60"), ("splits Draft", "another being")] {
        let e = w.lab_draft(&format!("like Bonehand\n{more}")).unwrap_err();
        assert!(e.contains(says), "{more}: {e}");
        assert_eq!((w.draft_text(), w.mobs.len()), (&*was, 1));
    }
}
/// The set-up as a line of text has the creature and the room in it, and a body with holes in it is the same body.
#[test]
fn a_draft_goes_with_the_scene_and_with_what_is_past() {
    let mut w = bare();
    w.lab_draft("like Bonehand\nwear iron on Torso\nhp 7\n").unwrap();
    w.lab_beast(MobKind::Draft, AT.0, AT.1);
    w.mobs[0].strip(&[Zone::ArmL]);
    w.lab_plan("line A room.\nput Tub, near sleeper 2\n").unwrap();
    let text = w.lab_text(5, Place::Own);
    let (n, max) = (w.mobs[0].body.left, w.mobs[0].max_hp);
    let mut other = bare();
    step(&mut other, Input::default());
    let (back, ..) = World::lab_read(&text).expect("it reads what it wrote");
    assert_eq!((back.draft_text(), back.plan_text().trim(), back.mobs[0].body.left, back.mobs[0].max_hp), (w.draft_text(), w.plan_text().trim(), n, max));
    assert_eq!(back.lab_text(5, Place::Own), text);
    // Changed since, and gone back to before that.
    let old = w.clone();
    w.lab_draft("like Golem\n").unwrap();
    wait(&mut w, 0.5);
    let mut w = old;
    wait(&mut w, 0.5);
    assert_eq!(w.mobs[0].max_hp, 7);
}

// ------------------------------------------------------------ the wick
fn wick(kind: MobKind) -> World { let mut w = bare(); w.lab_beast(kind, AT.0, AT.1); w }
/// It stands where it is put, and can do nothing about it.
fn pin(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { for m in &mut w.mobs { if m.mode != Mode::Dead { (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; } } step(w, Input::default()); } }
#[test]
fn fire_is_done_with_a_wick_sooner_than_with_bones() {
    // Out of the fire again after so many seconds, and then they are left to themselves for ten. `k`: how long it stood there before, so
    // that the dice fall otherwise each time. One that burns by itself is done for sooner or later as they fall, by a third or more, so a
    // few say nothing: a pick that lay on this floor all at once turned the answer round.
    let burns = |kind, k: u32, fire: f32| {
        let mut w = wick(kind);
        pin(&mut w, 0.2 + k as f32 * 0.35);
        w.lab_light(AT.0, AT.1);
        pin(&mut w, fire);
        w.fires.clear();
        for t in 0..100 { if w.mobs.first().is_none_or(|m| m.mode == Mode::Dead || m.gone) { return t; } pin(&mut w, 0.1); w.fires.clear(); }
        100
    };
    let of = |kind| gem_asked::map(0..90, |i| burns(kind, i % 30, [0.3, 0.6, 1.][i as usize / 30]));
    let (it, bone) = (of(MobKind::Wick), of(MobKind::Bonehand));
    println!("tenths of a second until it is done for, 100 for never: a wick {it:?}, plain bones {bone:?}");
    assert!(it.iter().all(|t| *t < 100) && it.iter().sum::<i32>() * 4 < bone.iter().sum::<i32>() * 3, "{it:?} {bone:?}");
}
/// Cut through its wrappings, it runs out on the floor: there is less of it, and what lies there burns as well.
#[test]
fn a_cut_wick_runs_dry_and_what_it_leaves_burns() {
    let mut w = wick(MobKind::Wick);
    let oil = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Oil).map(|c| c.deep).sum::<f32>();
    pin(&mut w, 0.1);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (60, 60);
    w.equip(Weapon::Sword);
    pin(&mut w, 1.);
    assert!(w.mobs[0].filled() == 1. && oil(&w) == 0.);
    // Aim down into the oil beneath the wrappings, clear of the head.
    let blows = 5;
    for _ in 0..blows {
        (w.player.x, w.player.y, w.player.ready_at) = (AT.0, AT.1 + 1.2, 0.);
        for k in 0..50 { for m in &mut w.mobs { (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; } step(&mut w, Input { attack: k == 0, pitch: -0.3, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() }); }
    }
    let (mut left, mut most) = (1f32, 0f32);
    for _ in 0..60 { pin(&mut w, 0.1); (left, most) = (left.min(w.mobs[0].filled()), most.max(oil(&w))); }
    println!("after {blows} blows {left} of it is left in it, and {most} cells of oil lay about");
    assert!(left < 0.8 && most > 1.);
    // By itself, and with nobody to drink it up again.
    w.mobs.clear();
    for _ in 0..4 { w.lab_pour(Stuff::Oil, AT.0, AT.1); }
    let had = oil(&w);
    assert!(w.fires.is_empty());
    // Lit only if there is something there to burn.
    w.lab_light_only(AT.0, AT.1);
    wait(&mut w, 4.);
    println!("{had} of oil, and {} after four seconds", oil(&w));
    assert!(w.fires.len() > 1 && oil(&w) < had, "{} fires", w.fires.len());
}
#[test]
fn a_wick_comes_and_strikes_and_can_be_seen_to() {
    let mut w = wick(MobKind::Wick);
    w.mobs[0].set(Mode::Chase);
    w.mobs[0].timer = 9.;
    let (mut drawn, mut hurt) = (0, false);
    for _ in 0..60 * 12 { step(&mut w, Input::default()); if !hurt && w.mobs[0].mode == Mode::Windup { drawn += 1; } hurt |= w.player.lives < 9; }
    assert!(hurt && drawn > 18, "{hurt}, {drawn} steps of warning");
}
#[test]
fn wicks_live_where_their_sheet_says_and_the_draft_nowhere() {
    let mut n = 0;
    for seed in gem_asked::seeds(60) { for depth in 1..=3 {
        let w = World::lab_on(Floor::generate(seed * 7919, depth, Options::default()));
        assert!(w.mobs.iter().all(|m| m.kind != MobKind::Draft));
        for m in w.mobs.iter().filter(|m| m.kind == MobKind::Wick) {
            n += 1;
            assert!(depth > 1 && nature(MobKind::Wick).unwrap().homes.contains(&w.floor.rooms[m.room as usize].biome) && w.floor.flags[w.floor.idx(m.x, m.y)] & SOLID == 0);
        }
    } }
    println!("{n} wicks on 120 floors that may have them");
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 10); }
}

// ------------------------------------------------------------ rooms
fn rooms(what: Made) -> impl Iterator<Item = (World, usize)> { gem_asked::seeds(12).map(move |s| { let w = World::lab_room(s * 100, what); let r = w.floor.made.iter().find(|m| m.what == what).unwrap().room; (w, r) }) }
fn near(w: &World, x: f32, y: f32, d: f32) -> Option<(f32, f32)> {
    (0..32).map(|k| k as f32 * 0.19635).map(|a| (x + a.cos() * d, y + a.sin() * d)).find(|&(a, b)| { let i = w.floor.idx(a, b); w.floor.room_of(a, b) == w.floor.room_of(x, y) && w.floor.flags[i] & SOLID == 0 && nav::clear(&w.floor, a, b, x, y, false) && w.pools.at(a, b).is_none() })
}
fn act(w: &mut World, weapon: Weapon, kick: bool, at: (f32, f32)) {
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    w.equip(weapon);
    (w.player.ready_at, w.player.kick_at) = (0., 0.);
    let aim = Some((at.1 - w.player.y).atan2(at.0 - w.player.x));
    step(w, Input { attack: !kick, kick, aim, ..Default::default() });
    for _ in 0..40 { step(w, Input { aim, ..Default::default() }); }
}
fn stand(w: &mut World, (x, y): (f32, f32)) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
/// One charge from the dry, and everybody lying in that water has it.
#[test]
fn the_washhouse_carries_a_charge_to_whoever_lies_in_it() {
    let (mut n, mut hit) = (0, 0);
    for (mut w, r) in rooms(Made::Washhouse) {
        w.mobs.retain(|m| m.kind == MobKind::Bonehand && m.room == r as i32);
        let l = w.floor.made.iter().find(|m| m.what == Made::Washhouse).unwrap().lies[0];
        let Some(m) = w.mobs.iter().filter(|m| w.pools.at(m.x, m.y).is_some_and(|c| c.0 == Stuff::Water)).map(|m| (m.id, m.hp, m.x, m.y)).next() else { continue };
        let Some(p) = [3., 2.5, 2.].into_iter().find_map(|d| near(&w, l.x, l.y, d)) else { continue };
        n += 1;
        stand(&mut w, p);
        // Not at anybody: into the water, on this side of them.
        (w.player.charges, w.player.ether) = (0, 90.);
        w.player.weapons.push(Weapon::Pistol);
        w.equip(Weapon::Pistol);
        w.player.ready_at = 0.;
        let a = Some((l.y - p.1).atan2(l.x - p.0));
        let pitch = -(EYE_H / (l.x - p.0).hypot(l.y - p.1)).atan();
        for k in 0..60 { step(&mut w, Input { attack: k == 0, aim: a, pitch, ..Default::default() }); }
        hit += w.mobs.iter().find(|x| x.id == m.0).is_none_or(|x| x.hp < m.1) as i32;
    }
    println!("{hit} of {n} had it through the water");
    if gem_asked::all("a share of 12 rooms") { assert!(n >= 5 && hit * 3 >= n * 2, "{hit} of {n}"); }
}
/// The tubs are the other half of it: one tipped puts out what burns, and lays more water than there was.
#[test]
fn a_tub_in_the_washhouse_tips_and_there_is_more_water() {
    let mut more = vec![];
    for (mut w, r) in rooms(Made::Washhouse) {
        w.mobs.clear();
        let tubs: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.room == r && t.kind == ThingKind::Tub).map(|t| (t.x, t.y)).collect();
        assert!((2..=3).contains(&tubs.len()), "{tubs:?}");
        let deep = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Water).map(|c| c.deep).sum::<f32>();
        let had = deep(&w);
        let Some(p) = near(&w, tubs[0].0, tubs[0].1, 1.05) else { continue };
        stand(&mut w, p);
        for _ in 0..5 { act(&mut w, Weapon::Sword, false, tubs[0]); }
        more.push(deep(&w) - had);
    }
    if !gem_asked::all("a share of 12 rooms") { return; }
    assert!(more.len() >= 8 && more.iter().filter(|m| **m > 8.).count() * 3 >= more.len() * 2, "{more:?}");
}
/// The same nest as `stock` has in Rust, as a sheet: it lands on floors, and is as fair there.
#[test]
fn a_room_the_game_has_can_be_said_in_a_sheet() {
    let mut w = bare();
    w.lab_plan("line Green light.\nput Sac, near sleeper 2.4, within 1.9..9 sleeper, as one\nlie bile 9, from one, under one\nput Sac, near sleeper 2.4, within 1.9..9 sleeper, within 2.5..20 one, as two\nlie bile 9, from two, under two\nclad sleeper near one\n").unwrap();
    for seed in [1, 200, 3000] {
        w.shown();
        assert_eq!(w.lab_fits(seed), Ok(()));
        let n = World::lab_room(seed, Made::Draft);
        let m = n.floor.made.iter().find(|m| m.what == Made::Draft).unwrap();
        assert!(m.lies.len() == 2 && m.lies.iter().all(|l| l.stuff == Stuff::Bile && l.from.is_some_and(|i| n.floor.things[i].kind == ThingKind::Sac && (n.floor.things[i].x, n.floor.things[i].y) == (l.x, l.y))));
        assert!(m.smith.is_some() && n.mobs.iter().any(|m| m.clad));
        n.audit().unwrap();
        // The dungeon itself has none, whatever is being drawn in the lab.
        assert!(Floor::generate(seed, 2, Options::default()).made.iter().all(|m| m.what != Made::Draft));
    }
}
#[test]
fn a_room_is_furnished_line_by_line_and_gone_to() {
    let mut w = bare();
    let mut b = Bench::on(Page::Room);
    let nobody = aim(&w, AT.0, AT.1, 0.);
    for t in ["put Forge 1, by wall, lit, as forge", "lie slag 8, from forge, before forge, as slag"] { let text = format!("{}\n{t}\n", w.plan_text().trim_end()); w.lab_plan(&text).unwrap(); }
    for (row, to) in [("do", "put"), ("what", "Anvil"), ("many", "1"), ("where", "beside it"), ("near", "forge")] { assert!(b.set(&mut w, Page::Room, row, to), "{row} {to}: {:?}", b.sheet(&w)); }
    assert_eq!(b.act(&mut w, &nobody), Done::Nothing);
    assert!(w.plan_text().ends_with("put Anvil 1, beside forge, as anvil\n"), "{}", w.plan_text());
    assert!(b.set(&mut w, Page::Room, "do", "the sheet") && b.set(&mut w, Page::Room, "deed", "go there"));
    assert_eq!(b.act(&mut w, &nobody), Done::Go(Place::Made(Made::Draft)));
    let mut to = World::lab_at(7, Place::Made(Made::Draft));
    to.lab_drafts(&w);
    let of = |k| to.floor.things.iter().filter(|t| t.kind == k).map(|t| (t.x, t.y)).collect::<Vec<_>>();
    let (f, a) = (of(ThingKind::Forge)[0], of(ThingKind::Anvil)[0]);
    assert!((f.0 - a.0).hypot(f.1 - a.1) < 2.4);
    // It is there again in a line of text, and a line taken out is out.
    let text = to.lab_text(7, Place::Made(Made::Draft));
    let (back, ..) = World::lab_read(&text).unwrap();
    assert_eq!((back.plan_text().trim(), back.floor.things.len()), (w.plan_text().trim(), to.floor.things.len()));
    assert!(b.set(&mut w, Page::Room, "do", "its lines") && b.act(&mut w, &nobody) == Done::Nothing || b.sheet(&w).text[0].contains("line"), "without its line it is none");
    // What fits nowhere is told by its line.
    w.lab_plan("line So.\nput Table, by wall, as a\nput Statue, within 0..0.5 a\n").unwrap();
    assert_eq!(w.lab_fits(3), Err("line 3: on 45 floors there was no place for it".into()));
    assert!(matches!(Bench::on(Page::Room).act(&mut w, &nobody), Done::Nothing | Done::Say(_)));
}

// ------------------------------------------------------------ what two stuffs do
#[test]
fn a_reaction_tried_in_the_lab_happens_there_and_nowhere_else() {
    let wet = |w: &mut World| { w.lab_beast(MobKind::Clockwork, AT.0, AT.1); pin(w, 0.1); for _ in 0..8 { w.lab_pour(Stuff::Water, AT.0, AT.1); } let iron = |w: &World| w.mobs[0].body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count(); let had = iron(w); pin(w, 8.); had - iron(w) };
    let mut w = bare();
    let mut b = Bench::on(Page::Meets);
    for (row, to) in [("where", "water"), ("meets", "iron")] { assert!(b.set(&mut w, Page::Meets, row, to)); }
    assert_eq!(b.sheet(&w).rows[2].1, "is told the other way", "iron cracks in water");
    // Taken from the other side it can be changed.
    for (row, to) in [("where", "iron"), ("meets", "water"), ("it", "nothing")] { assert!(b.set(&mut w, Page::Meets, row, to), "{row} {to}"); }
    for (row, to) in [("where", "water"), ("meets", "iron"), ("it", "eats it")] { assert!(b.set(&mut w, Page::Meets, row, to), "{row} {to}"); }
    let nobody = aim(&w, AT.0, AT.1, 0.);
    assert_eq!(b.act(&mut w, &nobody), Done::Print("(Water, Iron, Meet::Eat),".into()));
    let text = w.lab_text(5, Place::Own);
    assert!(text.contains(" meet=water,iron,eat"), "{text}");
    assert_eq!(trial::met(World::lab_read(&text).unwrap().0.trial()), trial::met(w.trial()));
    let (it, plain) = (wet(&mut w), wet(&mut bare()));
    println!("grains of iron gone: {it} in the lab's water, {plain} in the bank's");
    assert!(it > plain + 20, "{it} {plain}");
}
/// What poisons is a row like any other, though the rules keep the answer ready.
#[test]
fn whoever_stands_in_what_sickens_in_the_lab_is_ill() {
    let stood = |sickens: bool| {
        let mut w = bare();
        let mut b = Bench::on(Page::Meets);
        if sickens { for (row, to) in [("where", "water"), ("meets", "flesh"), ("it", "sickens it")] { assert!(b.set(&mut w, Page::Meets, row, to), "{row} {to}"); } }
        w.lab_beast(MobKind::Cutpurse, AT.0, AT.1);
        // It is about, and lasts.
        let m = &mut w.mobs[0];
        (m.gone, m.hp, m.max_hp) = (false, 900, 900);
        pin(&mut w, 0.1);
        for _ in 0..8 { w.lab_pour(Stuff::Water, AT.0, AT.1); }
        let mut most = 0f32;
        for _ in 0..60 { pin(&mut w, 0.1); most = most.max(w.mobs.iter().map(|m| m.body.ill).fold(0., f32::max)); }
        most
    };
    let (it, plain) = (stood(true), stood(false));
    println!("ill: {it} in the lab's water, {plain} in the bank's");
    assert!(it > 0.1 && plain == 0., "{it} {plain}");
    // What no rule asks for is not offered.
    assert!(trial::meeting(None, Stuff::Iron, Stuff::Gold, Some(gem_matter::Meet::Draw)).is_none());
}
/// The rules keep what they have worked out about a creature. The draft is another one at every stroke, so nothing about the
/// last may be left: neither its feet, nor its light, nor what it sounds like.
#[test]
fn a_draft_that_was_made_smaller_is_worked_out_anew() {
    use gem_core::{groan, shine};
    let mut w = bare();
    let mut heard = vec![];
    for like in ["Warden", "Bonehand", "Rat", "Warden"] {
        w.lab_draft(&format!("like {like}\n")).unwrap();
        w.mobs.clear();
        w.lab_beast(MobKind::Draft, AT.0, AT.1);
        w.lab_pour(Stuff::Water, AT.0, AT.1);
        wait(&mut w, 1.);
        let _it = trial::read(w.trial());
        let (f, was) = (Figure::Draft, sheet::figure(like).unwrap());
        assert_eq!((groan::mostly(f), groan::hollow(f)), (groan::mostly(was), groan::hollow(was)), "{like}");
        assert_eq!(shine::Rest::whole(f).shines().all(), shine::Rest::whole(was).shines().all(), "{like}");
        w.mobs[0].strip(&[Zone::Head]);
        assert!((0. ..1.01).contains(&shine::share(f, &w.mobs[0].body)), "{like}");
        heard.push(groan::mostly(f));
    }
    assert!(heard[0] != heard[1] && heard[0] == heard[3], "{heard:?}");
}
/// None of the game's own is a draft of somebody's: what is kept as a draft reads, and stands on a floor.
#[test]
fn what_is_kept_as_a_draft_can_be_used() {
    assert!(sheet::Sheet::read(sheet::DRAFT).is_ok());
    let w = bare();
    w.shown();
    assert_eq!(w.lab_fits(9), Ok(()));
}
/// Nothing in it is in danger until a tub goes over, and then what lay there white is as good as a fire.
#[test]
fn a_tub_in_the_limepit_sets_it_off_and_nothing_else_does() {
    let (mut n, mut went) = (0, 0);
    for (mut w, r) in rooms(Made::Limepit) {
        w.mobs.clear();
        let hot = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Quicklime).map(|c| c.warm).fold(0., f32::max) > 100.;
        for _ in 0..300 { step(&mut w, Input::default()); assert!(!hot(&w), "it was dry"); }
        let tubs: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.room == r && t.kind == ThingKind::Tub).map(|t| (t.x, t.y)).collect();
        assert!((1..=2).contains(&tubs.len()), "{tubs:?}");
        let l = w.floor.made.iter().find(|m| m.what == Made::Limepit).unwrap().lies[0];
        // From the far side of it, so that it goes over towards the lime.
        let (dx, dy) = (tubs[0].0 - l.x, tubs[0].1 - l.y);
        let d = dx.hypot(dy);
        let p = (tubs[0].0 + dx / d * 1.05, tubs[0].1 + dy / d * 1.05);
        if !w.floor.tile(p.0, p.1).open() { continue; }
        n += 1;
        stand(&mut w, p);
        let mut did = false;
        for _ in 0..5 { act(&mut w, Weapon::Sword, false, tubs[0]); did |= hot(&w); }
        for _ in 0..240 { step(&mut w, Input::default()); did |= hot(&w); }
        went += did as i32;
    }
    println!("{went} of {n} went off");
    if gem_asked::all("a share of 12 rooms") { assert!(n >= 4 && went * 2 >= n, "{went} of {n}"); }
}
