//! Things that stand about come apart where they are cut, and what comes off falls as what it is.

use gem_core::map::*;
use gem_core::tuning::shards::*;
use gem_core::*;
use gem_core::lost::Lost;

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.step(&Input::default()); w.events.clear(); w }
fn shards(w: &World) -> impl Iterator<Item = &Lost> { w.lost.iter().filter(|l| l.shard.is_some()) }
/// Grains of a thing that are still in one piece with others, wherever they are.
fn held(w: &World) -> u32 { shards(w).map(|l| l.body.left).sum::<u32>() + w.props.iter().map(|p| p.body.left).sum::<u32>() }
/// Strikes at what is ahead, `n` times at most, until `done`.
fn strikes(w: &mut World, a: f32, pitch: f32, n: usize, done: impl Fn(&World) -> bool) -> usize {
    for k in 1..=n { for t in 0..60 {
        w.player.lives = 9;
        w.step(&Input { aim: Some(a), pitch, attack: t == 0, ..Default::default() });
        if done(w) { return k; }
    } }
    n + 1
}
fn settles(w: &mut World, s: f32) -> f32 {
    let from = w.time;
    while w.time - from < s { w.step(&Input::default()); w.player.lives = 9; if shards(w).all(|l| l.rests) && w.building.falls.is_empty() { break; } }
    w.time - from
}
/// Every place of every piece is above the floor and out of the walls, give or take a hand.
fn sound(w: &World) {
    for l in shards(w) {
        assert!(w.floor.tile(l.at.0, l.at.1).open(), "in a wall at {:?}", l.at);
        for (s, slot) in l.body.skin.iter().zip(&gem_matter::plan(l.figure).slots).filter(|(s, _)| s.held) {
            let _ = s;
            let p = l.parts[slot.part as usize].put(slot.at);
            assert!(p.2 > -0.2 && p.2 < 6. && p.0.is_finite(), "{:?} is at {p:?}", l.figure);
        }
    }
}

#[test]
fn a_pillar_comes_apart_where_it_is_cut() {
    let mut w = lab();
    let i = w.lab_pillar(8.5, 7.5);
    (w.player.x, w.player.y) = (7.3, 7.5);
    let n = strikes(&mut w, 0., -0.5, 30, |w| shards(w).any(|l| { let s = l.shard.as_ref().unwrap(); !s.rooted && s.mass > WHOLE * 0.2 }));
    println!("{n} blows");
    assert!((5..=16).contains(&n), "{n}");
    let had = held(&w);
    let top = shards(&w).filter(|l| !l.shard.as_ref().unwrap().rooted && l.at.2 < 2.).max_by_key(|l| l.body.left).unwrap().clone();
    let stump = |w: &World| w.prop(i).map(|p| p.body.left).or(shards(w).find(|l| l.shard.as_ref().unwrap().rooted).map(|l| l.body.left));
    assert!(stump(&w).is_some_and(|n| n > 200), "what is under the cut stands");
    // Over it goes: slowly, and then not.
    for _ in 0..12 { w.step(&Input::default()); }
    let l = shards(&w).find(|l| l.id == top.id).expect("in one piece yet");
    assert!(l.at.2 > top.at.2 - 0.05 && !l.rests, "it leans first");
    w.player.x = 4.5;
    let took = settles(&mut w, 12.);
    println!("down in {took:.1} s, {} pieces: {:?}", shards(&w).count(), shards(&w).map(|l| (l.body.left, (l.at.2 * 100.) as i32)).collect::<Vec<_>>());
    assert!(took < 9.);
    assert!(shards(&w).count() >= 3 && shards(&w).all(|l| l.id != top.id), "it broke where it landed");
    assert!(held(&w) * 10 > had * 7, "and most of it is still there: {had} to {}", held(&w));
    sound(&w);
    w.audit().unwrap();
}

#[test]
fn it_is_the_same_every_time() {
    let play = || { let mut w = lab(); for (x, y) in [(7.5, 6.5), (9.5, 8.5)] { w.lab_pillar(x, y); } w.lab_bomb(8.5, 7.5); for _ in 0..400 { w.step(&Input::default()); } shards(&w).map(|l| (l.id, l.body.left, l.at.0.to_bits(), l.at.2.to_bits())).collect::<Vec<_>>() };
    let a = play();
    assert!(a.len() > 5 && a == play());
}

/// What is left of a thing that filled a gap one tile wide shuts nobody in, wherever it was cut, and whether they go on hitting
/// it or only lean on it.
#[test]
fn a_stump_never_shuts_a_way() {
    let mut longest = 0;
    for kind in [ThingKind::Pillar, ThingKind::Statue, ThingKind::Post] { for pitch in [0.1f32, -0.2, -0.4, -0.6] { for side in [-0.2f32, 0., 0.2] { for hits in [false, true] {
        let mut w = lab();
        for y in 1..w.floor.h - 1 { if y != 7 { let i = w.floor.idx(8.5, y as f32 + 0.5); w.floor.tiles[i] = Tile::Wall; } }
        for t in &mut w.floor.things { t.gone |= is_breakable(t.kind); }
        w.floor.add_thing(kind, 8.5, 7.5, 0);
        let i = w.floor.things.len() - 1;
        (w.player.x, w.player.y) = (7.3, 7.5);
        for n in 0..30 * 50 { if w.floor.things[i].gone { break; } w.player.lives = 9; w.step(&Input { aim: Some(0.), pitch, attack: n % 50 == 0, ..Default::default() }); }
        assert!(w.floor.things[i].gone);
        for _ in 0..240 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); }
        let mut n = 0;
        while w.player.x < 9.5 && n < 1200 { w.player.lives = 9; w.step(&Input { mx: 1., my: (7.5 + side - w.player.y).clamp(-1., 1.) * 0.5, aim: Some(0.), pitch: -0.6, attack: hits && n % 50 == 49, ..Default::default() }); n += 1; }
        assert!(w.player.x >= 9.5, "{kind:?} cut at {pitch}, {side} to the side, hits {hits}");
        longest = longest.max(n);
    } } } }
    println!("{longest} steps at most");
    assert!(longest < 900);
}

/// A bomb between four pillars is as much as there can be at once. What broke off them never comes to more than there is room for. Laid
/// roof keeps its grains until they have somewhere to settle, so for as long as it is coming down there may be a few pieces more, and no
/// more of those than `sizes` allows on any floor.
#[test]
fn there_are_never_too_many() {
    let mut w = lab();
    for (x, y) in [(7.5, 6.5), (9.5, 6.5), (7.5, 8.5), (9.5, 8.5)] { w.lab_pillar(x, y); }
    w.lab_bomb(8.5, 7.5);
    let roof = w.floor.ceil_at(8.5, 7.5);
    // The roof itself comes down too, as thick as it was laid, and each piece of it starts out where it lay. Nothing is thrown over
    // where it started, or over the underside of the roof if it started lower.
    let (mut most, mut broken, mut from) = (0, 0, std::collections::BTreeMap::new());
    for _ in 0..900 {
        w.player.lives = 9;
        // Whoever comes up elsewhere in the lab breaks things of their own.
        w.mobs.clear();
        w.step(&Input::default());
        most = most.max(shards(&w).count());
        broken = broken.max(shards(&w).filter(|l| l.figure != gem_matter::Figure::RoofTile).count());
        for l in shards(&w) {
            let start = *from.entry(l.id).or_insert(l.at.2);
            assert!(l.at.2 < start.max(roof) + 0.05, "one that started {start} up flew {} up", l.at.2);
            assert!(start < roof + gem_matter::ROOF_TILE_LAYERS as f32 * gem_matter::GRAIN, "one started {start} up, over a roof at {roof}");
        }
    }
    println!("{most} at most, {broken} of them not of the roof, {} after, {} moving", shards(&w).count(), shards(&w).filter(|l| !l.rests).count());
    assert!(broken <= MOST && most <= MOST + 8);
    assert!(shards(&w).count() <= MOST && shards(&w).all(|l| l.rests));
    sound(&w);
}

#[test]
fn furniture_goes_to_pieces_and_gives_up_what_is_in_it() {
    // At the middle of what is low, 0.9 under the eye and 1.1 away: higher blows go over what is left of a crate.
    let pitch = -0.9f32.atan2(1.1);
    for kind in [ThingKind::Table, ThingKind::Crate, ThingKind::Barrel, ThingKind::Statue, ThingKind::Urn] {
        let mut w = lab();
        let t = w.floor.add_thing(kind, 8.5, 7.5, 0);
        t.n = 3;
        let i = w.floor.things.len() - 1;
        (w.player.x, w.player.y) = (7.4, 7.5);
        let n = strikes(&mut w, 0., pitch, 30, |w| w.floor.things[i].gone);
        settles(&mut w, 10.);
        println!("{kind:?}: {n} blows, {:?}", shards(&w).map(|l| l.body.left).collect::<Vec<_>>());
        assert!(n <= 30, "{kind:?}");
        assert!(shards(&w).count() >= 1, "{kind:?} left nothing");
        assert!(w.floor.flags[w.floor.idx(8.5, 7.5)] & SOLID == 0);
        sound(&w);
        w.audit().unwrap();
    }
}

/// Whatever lies there, whoever walks on gets by: over it, round it, or by pushing.
#[test]
fn nobody_is_shut_in_by_what_fell() {
    for n in 0..6 {
        let mut w = lab();
        // With nothing but rock under it: elsewhere so many bombs side by side go through the floor, and nobody walks into a hole.
        w.depth = tuning::FLOORS;
        for k in 0..5 { w.lab_pillar(8.5, 5.5 + k as f32); }
        for k in 0..5 { w.lab_bomb(7.6 + n as f32 * 0.35, 5.5 + k as f32); }
        for _ in 0..500 { w.player.lives = 9; (w.player.x, w.player.y) = (4.5, 7.5); w.step(&Input::default()); }
        let from = w.time;
        while w.player.x < 12. && w.time - from < 25. { w.player.lives = 9; w.step(&Input { mx: 1., aim: Some(0.), ..Default::default() }); }
        println!("{n}: {:.1} s", w.time - from);
        assert!(w.player.x >= 12., "stuck at {},{}", w.player.x, w.player.y);
    }
}

#[test]
fn what_falls_on_somebody_hurts() {
    let mut w = lab();
    w.lab_pillar(8.5, 7.5);
    w.lab_guard(10., 7.5, false);
    let hp = w.mobs[0].hp;
    w.lab_bomb(7., 7.5);
    let mut hit = false;
    for _ in 0..180 { w.player.lives = 9; (w.player.x, w.player.y) = (3.5, 10.5); w.mobs[0].set(Mode::Sleep); (w.mobs[0].x, w.mobs[0].y) = (10., 7.5); w.events.clear(); w.step(&Input::default()); if w.events.iter().any(|e| e.kind == Ev::RoofFall) { break; } hit |= w.mobs[0].hp < hp; }
    assert!(hit, "it fell on him before the roof did");
}

#[test]
fn a_piece_can_be_cut_and_kept() {
    let mut w = lab();
    w.lab_pillar(8.5, 7.5);
    w.lab_bomb(7.5, 7.5);
    for _ in 0..700 { w.player.lives = 9; (w.player.x, w.player.y) = (3.5, 10.5); w.step(&Input::default()); }
    let text = w.lab_text(5, scene::Place::Own);
    let (r, ..) = World::lab_read(&text).expect("what it wrote");
    let all = |w: &World| { let mut v: Vec<_> = shards(w).map(|l| (l.body.left, l.shard.as_ref().unwrap().rooted, l.at)).collect(); v.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.0.total_cmp(&b.2.0))); v };
    let (a, b) = (all(&w), all(&r));
    assert!(a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a.0, a.1) == (b.0, b.1) && (a.2 - b.2).len() < 0.01), "{a:?}\n{b:?}");
    // Stand over the biggest and cut down into it.
    let big = shards(&w).filter(|l| !l.shard.as_ref().unwrap().rooted).max_by_key(|l| l.body.left).unwrap();
    let (at, left) = (big.at, held(&w));
    (w.player.x, w.player.y) = (at.0 - 0.9, at.1);
    let pitch = -((tuning::EYE_H - 0.1 - at.2) / 0.9).atan();
    strikes(&mut w, 0., pitch, 3, |_| false);
    assert!(held(&w) < left, "{left} before, {} after", held(&w));
}

/// What lies across over one's head is known for what it is, and is in nobody's way; lower down it is.
#[test]
fn one_walks_under_what_lies_high() {
    let mut w = lab();
    let i = w.lab_pillar(8.5, 7.5);
    w.lab_give(i);
    for _ in 0..600 { w.player.lives = 9; w.step(&Input::default()); }
    let k = (0..w.lost.len()).filter(|k| w.lost[*k].shard.is_some()).max_by_key(|k| w.lost[*k].body.left).expect("a piece of it");
    let one = w.lost[k].clone();
    // On a dais and in a hollow as on the flat: it is the height over the ground that counts.
    let mut was_on = 0.;
    for (ground, high, passes) in [0f32, 0.9, -0.9].into_iter().flat_map(|g| [(g, 2.6f32, true), (g, 0.7, false)]) {
        for (g, c) in w.floor.ground.iter_mut().zip(&mut w.floor.ceil) { (*g, *c) = (*g + ground - was_on, *c + ground - was_on); }
        was_on = ground;
        w.lost.clear();
        w.building.falls.clear();
        let (mut l, was) = (one.clone(), one.at);
        l.at = gem_matter::V(8.5, 7.5, high);
        for p in &mut l.parts { p.at = p.at + (l.at - was); }
        l.rests = true;
        w.lost.push(l);
        let over = w.lies_over(8.5, 7.5);
        println!("{high}: {over:?}");
        if passes { let o = over.expect("something lies there"); assert!(o.0 > 1.5 && o.0 < high && o.1 > high && o.1 < high + 1., "{o:?}"); }
        assert!(w.lies_over(4.5, 4.5).is_none());
        (w.player.x, w.player.y) = (6.5, 7.5);
        let mut n = 0;
        // Four tiles are 51 steps of walking; whoever has to push it before them needs twice that.
        while w.player.x < 10.5 && n < 600 { w.player.lives = 9; w.step(&Input { mx: 1., aim: Some(0.), ..Default::default() }); n += 1; }
        println!("{n} steps");
        assert_eq!(n < 70, passes, "at {high} over ground at {ground}: {n}");
    }
}
