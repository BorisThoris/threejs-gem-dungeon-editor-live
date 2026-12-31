//! The whole world is physical: this is the measure of it. It takes every kind of thing, creature, ground, wall and liquid that the
//! generator makes, out of real floors, and asks four questions of each by doing something to it: has it weight, does it carry what is
//! put on it, does it move when it is pushed, does it break. `physical.txt` is the open list of what fails. Something that fails and is not
//! on it is a step back; something that is on it and does not fail any more has to be taken off.

use crate::map::*;
use crate::pack::{In, Pack};
use crate::shards::Push;
use crate::state::*;
use crate::tuning::FLOORS;
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, GRAIN, Stuff, V, plan};
use std::collections::BTreeMap;

const FAILS: &str = include_str!("physical.txt");
const ASKS: [&str; 4] = ["weight", "carries", "moves", "breaks"];
/// Which of them it answers with yes.
type Told = [bool; 4];

/// Every name of an enum there is.
fn all<T: Pack>() -> Vec<T> { (0..=u8::MAX).map_while(|n| T::get(&mut In::new(&[n]))).collect() }
fn runs(w: &mut World, steps: u32) { for _ in 0..steps { w.player.lives = 9; w.step(&Input::default()); w.events.clear(); } }
fn middle(w: &World, i: usize) -> (f32, f32) { ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5) }
fn quiet(mut w: World) -> World { w.mobs.clear(); w }
/// The most that is asked of anything in a small box.
fn asked(w: &World, (x, y): (f32, f32), wide: f32, low: f32, high: f32) -> Option<f32> {
    let steps = |from: f32, to: f32| { let n = ((to - from) / (2. * GRAIN)).ceil().larger(1.) as i32; (0..n).map(move |k| from + (k as f32 + 0.5) / n as f32 * (to - from)) };
    steps(low, high).flat_map(|z| steps(y - wide, y + wide).flat_map(move |v| steps(x - wide, x + wide).map(move |u| V(u, v, z)))).filter_map(|p| w.share_at(p)).max_by(|a, b| a.against(b))
}
/// Two stones of a wall laid on it: whether more is asked of it then.
fn bears(w: &World, at: (f32, f32), wide: f32, low: f32, high: f32) -> bool {
    let Some(was) = asked(w, at, wide, low, high) else { return false };
    let mut w = quiet(w.clone());
    w.lab_piece(Figure::Block, at.0, at.1, high - w.floor.ground_at(at.0, at.1) + 0.05);
    // While it lies there: it may roll off again, or go through.
    (0..9).any(|_| { runs(&mut w, 10); asked(&w, at, wide, low, high).is_some_and(|now| now > was + 0.002) })
}
/// What lies next to it is gone: whether it is told of that, for what those bore somebody else has to bear now.
fn feels(w: &World, at: (f32, f32), wide: f32, low: f32, high: f32) -> bool {
    let (mut calm, mut w) = (quiet(w.clone()), quiet(w.clone()));
    let (x, y) = (at.0.floor() as i32, at.1.floor() as i32);
    w.lab_unroof(x + 1, y - 1, x + 3, y + 2);
    (0..9).any(|_| {
        runs(&mut w, 10);
        runs(&mut calm, 10);
        asked(&calm, at, wide, low, high).is_some_and(|was| asked(&w, at, wide, low, high) != Some(was))
    })
}
/// The nearest place to put a bomb by something, and what the world is like a while after it went off there.
fn blown(w: &World, (x, y): (f32, f32)) -> World {
    let mut w = w.clone();
    let near = (0..16).map(|k| { let a = k as f32 * 0.3927; (x + a.cosine() * 0.9, y + a.sine() * 0.9) }).find(|p| w.floor.tile(p.0, p.1).open()).unwrap_or((x, y));
    w.lab_bomb(near.0, near.1);
    runs(&mut w, 45);
    w
}
/// How much of what is loose there is and moves.
fn loose(w: &World, (x, y): (f32, f32)) -> usize {
    let near = |u: f32, v: f32| (u - x).hypotenuse(v - y) < 4.;
    w.grains.iter().filter(|g| near(g.x, g.y)).count() + w.lost.iter().filter(|l| near(l.at.0, l.at.1)).count()
}

fn thing(w: &World, i: usize) -> Told {
    let t = &w.floor.things[i];
    // Thin ground is the floor itself and not something that stands on it.
    if t.kind == ThingKind::Slab { let g = w.floor.ground_at(t.x, t.y); return place(w, (t.x, t.y), g - 0.3, g - 0.02); }
    let high = crate::props::stance(t).map_or(0.3, |(f, _)| plan(f).size.1).smaller(3.);
    let foot = w.floor.ground_at(t.x, t.y);
    let carries = w.roof_on(i) > 0. || bears(w, (t.x, t.y), 0.2, foot, foot + high);
    let moves = !matches!(quiet(w.clone()).push_thing(i, 0.7, 1e7, high * 0.6), Push::Stands | Push::Goes(0.));
    let left = |w: &World| w.prop(i).map_or(u32::MAX, |p| p.body.left);
    let after = blown(&quiet(w.clone()), (t.x, t.y));
    let is = &after.floor.things[i];
    [w.thing_weighs(i).is_finite(), carries, moves, is.gone && !t.gone || left(&after) < left(w) || after.building.falls.iter().any(|f| f.thing == i)]
}
fn creature(kind: MobKind) -> Told {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.player.x = 2.5;
    let id = w.lab_beast(kind, 9.5, 5.5);
    // Where its body is, wherever the rest of it thinks it is, and how much of it there is.
    let is = |w: &World| {
        let lies = |limp: &Option<Box<crate::tumble::Limp>>| limp.as_ref().map(|l| l.middle().0);
        w.lost.iter().find(|l| l.owner == id).map(|l| (lies(&l.limp).unwrap_or(l.at.0), 0))
            .or_else(|| w.mobs.iter().find(|m| m.id == id).map(|m| (lies(&m.limp).unwrap_or(m.x), if m.body.skin.is_empty() { plan(m.figure()).slots.len() as u32 } else { m.body.left })))
    };
    let m = w.mobs.iter().find(|m| m.id == id).unwrap();
    let (weight, high) = (m.heft() > 1., plan(m.figure()).size.1);
    let carries = bears(&w, (9.5, 5.5), 0.2, 0., high);
    // The bomb goes off between it and the delver, so that whatever takes it further off is the blast and not its own legs.
    let mut calm = w.clone();
    let (mut far, mut hurt) = (0f32, false);
    w.lab_bomb(8.6, 5.5);
    for _ in 0..60 {
        let was = is(&w);
        runs(&mut w, 1);
        runs(&mut calm, 1);
        match (was, is(&w), is(&calm)) {
            (Some(a), Some(b), c) => { far += (b.0 - a.0).larger(0.); hurt |= c.is_some_and(|c| b.1 < c.1); }
            (Some(_), None, _) => hurt = true,
            _ => {}
        }
    }
    [weight, carries, far > 0.1, hurt]
}
/// What was built or lies there, round a place: `low` to `high`, and beside what a bomb goes off.
fn place(w: &World, at: (f32, f32), low: f32, high: f32) -> Told { built(w, at, low, high, false) }
/// `over`: it is over one's head, where nothing can be laid on it.
fn built(w: &World, at: (f32, f32), low: f32, high: f32, over: bool) -> Told {
    // What bends finds its rest first: some of it is worked out only once time goes by.
    let mut w = quiet(w.clone());
    runs(&mut w, 30);
    let w = &w;
    let whole = |w: &World| (w.floor.walls.rev, w.floor.walls.has_paving_cuts(), w.floor.opened.len(), w.building.fallen.len(), w.floor.decks.len(), w.floor.ground_at(at.0, at.1).to_bits(), w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).map(|t| t.state as u32).sum::<u32>());
    let (mut calm, after) = (w.clone(), blown(w, at));
    runs(&mut calm, 45);
    let breaks = whole(&calm) != whole(&after);
    [asked(w, at, 0.2, low, high).is_some_and(|k| k > 0.), if over { feels(w, at, 0.2, low, high) } else { bears(w, at, 0.2, low, high) }, breaks && loose(&after, at) > loose(&calm, at) + 10, breaks]
}
fn liquid(s: Stuff) -> Told {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.player.x = 2.5;
    let (tx, ty) = (9, 5);
    let was = w.weight_on(tx, ty);
    w.lab_pour(s, 9.5, 5.5);
    runs(&mut w, 2);
    let now = w.weight_on(tx, ty);
    let mut calm = w.clone();
    runs(&mut calm, 45);
    let after = blown(&w, (9.5, 5.5));
    // It floats what is lighter than it is: nothing asks for that yet, and there is no way to see it, so it counts as no.
    let moved = (after.weight_on(tx, ty) - calm.weight_on(tx, ty)).abs() > now * 0.1;
    [now > was, false, moved, moved]
}

type Job<'a> = (String, Box<dyn Fn() -> Told + Send + Sync + 'a>);
/// Each in its own copy of the world, so it does not matter which comes first. No more at once than leaves room for others.
fn done(jobs: Vec<Job>) -> BTreeMap<String, Told> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || std::iter::from_fn(|| jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))).map(|(name, ask)| (name.clone(), ask())).collect::<Vec<_>>();
    std::thread::scope(|s| (0..4).map(|_| s.spawn(work)).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect())
}
/// As one finds it who goes down there, with thin ground and all.
fn floor(seed: u32, depth: u32) -> World {
    let mut w = World::new(seed, crate::data::Delver::ALL[0]);
    w.depth = depth;
    w.open(Floor::generate(seed, depth, Options::default()));
    w
}

fn door(w: &World, d: &Door) -> Told {
    let (x, y) = d.center();
    let g = w.floor.ground_at(x, y);
    let is = |w: &World| w.floor.doors.iter().find(|o| (o.x, o.y) == (d.x, d.y)).is_none_or(|o| o.broken || o.open != d.open);
    let after = blown(&quiet(w.clone()), (x, y));
    let broke = is(&after);
    [asked(w, (x, y), 0.3, g, g + 2.).is_some_and(|k| k > 0.), bears(w, (x, y), 0.3, g, g + 2.2), broke && loose(&after, (x, y)) > 10, broke]
}

#[test]
fn everything_the_generator_makes_is_physical_but_for_what_the_list_says() {
    let mut worlds: Vec<World> = (0..36u32).map(|s| floor(s.wrapping_mul(0x9e37_79b1), s % FLOORS + 1)).collect();
    worlds.insert(0, World::above(7, crate::data::Delver::ALL[0]));
    let land = &worlds[0];
    let mut jobs: BTreeMap<String, Box<dyn Fn() -> Told + Send + Sync>> = BTreeMap::new();
    macro_rules! ask { ($name:expr, $of:expr) => { jobs.entry($name).or_insert_with(|| Box::new($of)) }; }
    // Not in the yard, if it stands anywhere else: there nothing may be harmed, which is told by itself below.
    for yard in [false, true] { for w in &worlds { for (i, t) in w.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && w.floor.courtyard_ward(t.x, t.y) == yard) { ask!(format!("thing {:?}", t.kind), move || thing(w, i)); } } }
    // What none of these places has is put down by hand.
    for k in all::<ThingKind>() { ask!(format!("thing {k:?}"), move || { let mut w = quiet(World::lab(5)); w.player.x = 2.5; let i = w.floor.add_thing(k, 9.5, 5.5, 0).id; thing(&w, i) }); }
    for k in all::<MobKind>() { ask!(format!("creature {k:?}"), move || creature(k)); }
    for b in Biome::ALL { ask!(format!("wall {b:?}"), move || place(&World::lab_walls(5, b, 2), (7.3, 8.5), 0., 2.)); }
    for w in &worlds[1..] { for r in &w.floor.rooms {
        let f = &w.floor;
        let mid = (r.x as f32 + r.w as f32 * 0.5, r.y as f32 + r.h as f32 * 0.5);
        let i = f.idx(mid.0, mid.1);
        if !f.tiles[i].open() || f.deck_over(i).is_some() || f.ceil[i] > 8. { continue; }
        let (g, c) = (f.ground[i], f.ceil[i]);
        ask!(format!("floor {:?}", r.biome), move || place(w, mid, g - 0.3, g - 0.02));
        ask!(format!("roof {:?}", r.biome), move || built(w, mid, c, c + 0.2, true));
    } }
    for w in &worlds { for (k, d) in w.floor.decks.iter().enumerate().filter(|(_, d)| d.raft == 0) {
        let (low, high) = w.floor.deck_faces(k);
        ask!(format!("deck {:?}", d.stuff), move || place(w, middle(w, d.tile as usize), low, high));
    } }
    for w in &worlds { for d in &w.floor.doors { ask!(format!("door {:?}", d.kind), move || door(w, d)); } }
    for (i, s) in land.floor.soil.iter().enumerate() {
        let f = &land.floor;
        if f.tiles[i] == Tile::Void || f.beside(i).all(|j| !f.tiles[j].open()) { continue; }
        let at = middle(land, i);
        let g = f.ground_at(at.0, at.1);
        ask!(if f.courtyard_ward(at.0, at.1) { "ground of the yard".into() } else if f.tiles[i] == Tile::Wall { format!("ground {s:?} at the side") } else { format!("ground {s:?}") }, move || place(land, at, g - 0.5, g - 0.02));
    }
    for s in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some()) { ask!(format!("runs {s:?}"), move || liquid(s)); }
    let told = done(jobs.into_iter().collect());

    let now: Vec<String> = told.iter().filter(|(_, t)| t.contains(&false)).map(|(name, t)| format!("{name}: {}", ASKS.into_iter().zip(t).filter(|a| !a.1).map(|a| a.0).collect::<Vec<_>>().join(" "))).collect();
    let yes = |k: usize| told.values().filter(|t| t[k]).count();
    println!("of {} kinds: weight {} carries {} moves {} breaks {}; all four {}", told.len(), yes(0), yes(1), yes(2), yes(3), told.len() - now.len());
    for l in &now { println!("| {l}"); }
    let listed: Vec<&str> = FAILS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let worse: Vec<_> = now.iter().filter(|l| !listed.contains(&l.as_str())).collect();
    let better: Vec<_> = listed.iter().filter(|l| !now.iter().any(|n| n == *l)).collect();
    assert!(worse.is_empty() && better.is_empty(), "core/src/physical.txt says otherwise.\nIs so and is not on it: {worse:#?}\nIs on it and is not so: {better:#?}");
}
