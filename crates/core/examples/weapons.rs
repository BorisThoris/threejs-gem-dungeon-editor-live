//! What every weapon does to everything it can strike, by the rules and without a picture: one line for each blow.
//!     cargo run -p gem_core --release --example weapons -- [--weapon Maul,Knife] [--on door,wall] [--blow charged] [--pitch 0.05] [--out new.tsv] [--against old.tsv]
//! `--against` prints only what is no longer the same. A wall is laid stone on a real floor and takes ten times as long as all the rest, so it is struck
//! only when it is asked for: `--on wall`.

use gem_core::map::*;
use gem_core::tuning::{DT, EYE_H};
use gem_core::*;
use gem_matter::GRAIN;
use std::collections::BTreeMap;

/// A kick is the same whatever is held, so it is told once, beside the sword.
const BLOWS: [&str; 5] = ["light", "charged", "special", "throw", "kick"];
const ON: [&str; 13] = ["guard", "clad", "shield", "gob", "golem", "pair", "crate", "barrel", "web", "pillar", "door", "wall", "air"];
/// When it meets and how long the hand holds, in steps of the rules; the force it is told with; harm; grains gone; how far it was
/// shoved; harm to whoever stood behind; loose grains; how far the player was carried; when the next blow could begin; how fast and how far whoever died of it went, less than nothing being towards the player.
const COLS: [&str; 12] = ["meets", "holds", "force", "harm", "grains", "shoved", "second", "spoil", "steps", "ready", "leaves", "travels"];
/// How long after the button the world is watched.
const WATCHED: usize = 150;

/// What stands in front of the player, and what of it can be counted.
enum Mark { Mob(u32), Thing(usize), Door(usize), Wall([f32; 3]), None }

fn stage(on: &str) -> (World, Mark) {
    if on == "door" {
        let w = World::lab_door(3, Biome::Timber);
        let d = |d: &Door| { let c = d.center(); (c.0 - w.player.x).hypot(c.1 - w.player.y) };
        let i = (0..w.floor.doors.len()).min_by(|a, b| d(&w.floor.doors[*a]).total_cmp(&d(&w.floor.doors[*b]))).unwrap();
        return (w, Mark::Door(i));
    }
    if on == "wall" {
        // Laid stone off a real floor: the one `tests/building.rs` strikes.
        let mut w = World::new(0, Delver::ALL[0]);
        w.mobs.clear();
        w.lab_stand(42.5, 13.5);
        w.player.face = -std::f32::consts::FRAC_PI_2;
        let at = [42.5, 13., w.floor.ground_at(42.5, 13.5) + EYE_H];
        return (w, Mark::Wall(at));
    }
    let mut w = World::lab(7);
    w.mobs.clear();
    for t in &mut w.floor.things { if t.kind != ThingKind::Brazier { t.gone = true; } }
    w.lab_relaid();
    let (x, y) = (9.5, 5.5);
    let mark = match on {
        "guard" => Mark::Mob(w.lab_guard(x, y, false)),
        "clad" => Mark::Mob(w.lab_guard(x, y, true)),
        "shield" => { let id = w.lab_guard(x, y, false); w.lab_shield(Some(id)); Mark::Mob(id) }
        "gob" => Mark::Mob(w.lab_beast(MobKind::Gob, x, y)),
        "golem" => Mark::Mob(w.lab_beast(MobKind::Golem, x, y)),
        // Something light, and a guard right behind it.
        "pair" => { let id = w.lab_beast(MobKind::Gob, x, y); w.lab_guard(x, y - 0.75, false); Mark::Mob(id) }
        "crate" => Mark::Thing(w.lab_rest(ThingKind::Crate, x, y)),
        "barrel" => Mark::Thing(w.lab_rest(ThingKind::Barrel, x, y)),
        "web" => Mark::Thing(w.lab_rest(ThingKind::Web, x, y)),
        "pillar" => Mark::Thing(w.lab_pillar(x, y)),
        "air" => Mark::None,
        _ => panic!("nothing called {on}: {ON:?}"),
    };
    w.player.face = -std::f32::consts::FRAC_PI_2;
    (w, mark)
}

/// Grains the thing has lost, how far it is from where it was, and the harm.
fn told(w: &World, m: &Mark, first: Option<(f32, f32, i32)>) -> (f32, f32, f32) {
    let lost = |b: &gem_core::ether::Body| if b.skin.is_empty() { 0. } else { (b.skin.len() as u32 - b.left) as f32 };
    match m {
        Mark::Mob(id) => match (w.mobs.iter().find(|m| m.id == *id), first) {
            (Some(m), Some((x, y, hp))) => (lost(&m.body), (m.x - x).hypot(m.y - y), (hp - m.hp.max(0)) as f32),
            (None, Some((.., hp))) => (f32::NAN, f32::NAN, hp as f32),
            _ => (0., 0., 0.),
        },
        Mark::Thing(i) => {
            let t = &w.floor.things[*i];
            let moved = first.map_or(0., |(x, y, _)| (t.x - x).hypot(t.y - y));
            (w.prop(*i).map_or(0., |p| lost(&p.body)), moved, if t.gone { 1. } else { 0. })
        }
        Mark::Door(i) => (w.building.leaves.iter().map(|l| lost(&l.body)).sum(), 0., if w.floor.doors[*i].broken { 1. } else { 0. }),
        Mark::Wall(at) => (wall(w, *at), 0., 0.),
        Mark::None => (0., 0., 0.),
    }
}
/// Air where there may have been stone, in a box as wide as a tile and a half and half a tile deep.
fn wall(w: &World, at: [f32; 3]) -> f32 {
    let n = |s: f32| (s / GRAIN) as i32;
    let mut air = 0;
    for i in -n(0.75)..n(0.75) { for j in 0..n(0.5) { for k in -n(0.6)..n(0.6) {
        air += w.floor.stands_at([at[0] + (i as f32 + 0.5) * GRAIN, at[1] - (j as f32 + 0.5) * GRAIN, at[2] + (k as f32 + 0.5) * GRAIN]).is_none() as i32;
    } } }
    air as f32
}

fn strike((w, mark): &(World, Mark), weapon: Weapon, blow: &str, on: &str, off: f32, pitch: Option<f32>) -> Option<[f32; 12]> {
    let mut w = w.clone();
    let reach = weapon.info().reach;
    let far = if blow == "throw" { 2.5 } else { (reach * 0.8).clamp(0.85, 1.45) };
    let face = w.player.face;
    let (tx, ty) = match mark {
        Mark::Mob(id) => { let m = w.mobs.iter().find(|m| m.id == *id).unwrap(); (m.x, m.y) }
        Mark::Thing(i) => (w.floor.things[*i].x, w.floor.things[*i].y),
        Mark::Door(i) => w.floor.doors[*i].center(),
        Mark::Wall(at) => (at[0] + off, at[1] + 0.05),
        Mark::None => (9.5, 5.5),
    };
    let far = if matches!(mark, Mark::Wall(..) | Mark::Door(_)) && blow != "throw" { far.min(1.1) } else if matches!(mark, Mark::Wall(..)) { 0.9 } else { far };
    // A door is two leaves wide: one stands before one of them, as the lab has it.
    if let Mark::Door(_) = mark { let on = 1.55 - far; w.lab_stand(w.player.x + face.cos() * on, w.player.y + face.sin() * on); }
    else { w.lab_stand(tx - face.cos() * far, ty - face.sin() * far); }
    w.player.face = face;
    if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
    // Something else to fall back on, or the last weapon is not let go of.
    if !w.player.weapons.contains(&Weapon::Sword) { w.player.weapons.push(Weapon::Sword); }
    w.player.charges = 12;
    if w.player.weapon != weapon && !w.equip(weapon).is_empty() { return None; }
    let low = match on { "crate" | "barrel" | "web" => -0.45, "gob" | "pair" => -0.35, "wall" | "door" | "pillar" => -0.1, _ => -0.15 };
    let aim = Input { aim: Some(face), pitch: pitch.unwrap_or(low), ..Input::default() };
    // Everybody stands still, awake, until the blow is on its way.
    let still = |w: &mut World| for m in &mut w.mobs { if m.mode != Mode::Dead { m.mode = Mode::Idle; m.timer = 1.; m.face = face + std::f32::consts::PI; } };
    for _ in 0..45 { still(&mut w); w.player.lives = 9; w.step(&aim); }
    let first = match mark {
        Mark::Mob(id) => w.mobs.iter().find(|m| m.id == *id).map(|m| (m.x, m.y, m.hp)),
        Mark::Thing(i) => Some((w.floor.things[*i].x, w.floor.things[*i].y, 0)),
        _ => None,
    };
    let other = |w: &World| w.mobs.iter().filter(|m| !matches!(mark, Mark::Mob(id) if *id == m.id)).map(|m| m.hp.max(0)).sum::<i32>();
    let (hp, from, loose, before) = (other(&w), (w.player.x, w.player.y), w.grains.len(), told(&w, mark, first).0);
    let (mut meets, mut holds, mut force, mut last, mut ready) = (f32::NAN, 0f32, 0f32, (0., 0., 0.), f32::NAN);
    let charge = (w.player.charge_time() / DT).ceil() as usize + 2;
    let press = |k: usize| match blow {
        "light" => Input { attack: k == 0, ..aim.clone() },
        "charged" => Input { combat: k < charge, attack: k < charge, ..aim.clone() },
        "special" => Input { heavy: k == 0, ..aim.clone() },
        "kick" => Input { kick: k == 0, ..aim.clone() },
        "throw" => Input { throw_arm: k == 0, ..aim.clone() },
        _ => panic!("no blow called {blow}: {BLOWS:?}"),
    };
    // Where the middle of the dead is, along the blow.
    let along = |w: &World| match mark { Mark::Mob(id) => w.lost.iter().find(|l| l.owner == *id && l.limp.is_some()).map(|l| { let at = l.limp.as_ref().unwrap().middle(); at.0 * face.cos() + at.1 * face.sin() }), _ => None };
    let (mut lay, mut began, mut leaves): (Option<f32>, Option<f32>, f32) = (None, None, 0.);
    for k in 0..WATCHED {
        if meets.is_nan() { still(&mut w); }
        w.player.lives = 9;
        w.step(&press(k));
        let lies = along(&w);
        if let (Some(a), Some(b)) = (lay, lies) && ((b - a) / DT).abs() > leaves.abs() { leaves = (b - a) / DT; }
        began = began.or(lies);
        lay = lies.or(lay);
        if holds == 0. { holds = w.player.swing.hold; }
        for e in &w.events { if e.kind == Ev::Hit && let Some(m) = gem_core::blow::Met::of(e.cells) { force = force.max(m.force); } }
        // Every stone of a wall is counted only before and after, which takes longer than a step; the hand says when it met.
        if matches!(mark, Mark::Wall(..)) && k + 1 < WATCHED {
            if meets.is_nan() && w.player.swing.met > 0. { meets = (k + 1) as f32; }
            if ready.is_nan() && k > 3 && w.player.act == Act::Idle && w.time >= w.player.ready_at { ready = (k + 1) as f32; }
            continue;
        }
        let now = told(&w, mark, first);
        if !now.0.is_nan() { last = (now.0, now.1.max(last.1), now.2.max(last.2)); } else { last.2 = now.2; }
        if meets.is_nan() && !matches!(mark, Mark::Wall(..)) && (now.0 != before || now.2 > 0.) { meets = (k + 1) as f32; }
        if ready.is_nan() && k > 3 && w.player.act == Act::Idle && w.time >= w.player.ready_at { ready = (k + 1) as f32; }
    }
    let moved = (w.player.x - from.0) * face.cos() + (w.player.y - from.1) * face.sin();
    Some([meets, holds * 60., force, last.2, last.0 - before, last.1, (hp - other(&w)) as f32, w.grains.len() as f32 - loose as f32, moved, ready, leaves, lay.zip(began).map_or(0., |(a, b)| a - b)])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let of = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let some = |k: &str| of(k).map(|v| v.split(',').map(str::to_lowercase).collect::<Vec<_>>());
    let wants = |v: &Option<Vec<String>>, name: &str| v.as_ref().is_none_or(|v| v.iter().any(|x| *x == name.to_lowercase()));
    let (arms, ons, blows) = (some("--weapon"), some("--on"), some("--blow"));
    // How far up or down it is aimed, for a head and not a chest.
    let pitch = of("--pitch").map(|v| v.parse::<f32>().expect("--pitch 0.05"));
    let mut jobs = vec![];
    for &w in Weapon::ALL { for b in BLOWS { for on in ON { if w != Weapon::Found && (b != "kick" || w == Weapon::Sword) && wants(&arms, &format!("{w:?}")) && wants(&blows, b) && wants(&ons, on) && (on != "wall" || ons.is_some()) { jobs.push((w, b, on)); } } } }
    assert!(!jobs.is_empty(), "no weapon, blow or target of that name: {BLOWS:?} on {ON:?}");
    let began = std::time::Instant::now();
    // Each set-up is laid once, and every blow gets a copy of it.
    let sets: BTreeMap<&str, (World, Mark)> = ON.into_iter().filter(|on| jobs.iter().any(|j| j.2 == *on)).map(|on| { let mut s = stage(on); for _ in 0..55 { for m in &mut s.0.mobs { if m.mode != Mode::Dead { m.mode = Mode::Idle; m.timer = 1.; } } s.0.player.lives = 9; s.0.step(&Input { aim: Some(s.0.player.face), ..Input::default() }); } (on, s) }).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some(&(w, b, on)) = jobs.get(k) else { break };
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // One lucky joint does not speak for a weapon: a wall is struck in three places, and the middle one told.
            if on != "wall" { return strike(&sets[on], w, b, on, 0., pitch); }
            let mut three: Vec<_> = [-0.23, 0., 0.21].into_iter().filter_map(|off| strike(&sets[on], w, b, on, off, pitch)).collect();
            three.sort_by(|a, b| a[4].total_cmp(&b[4]));
            (three.len() == 3).then(|| three[1])
        })).ok().flatten();
        done.lock().unwrap().insert(k, got);
    }); });
    eprintln!("{} blows in {:.1} s", jobs.len(), began.elapsed().as_secs_f32());
    let mut text = format!("weapon\tblow\ton\t{}\n", COLS.join("\t"));
    for (k, got) in done.into_inner().unwrap() {
        let (w, b, on) = jobs[k];
        let cells = got.map_or_else(|| vec!["refused".to_string()], |g| g.iter().map(|v| if v.is_nan() { "-".into() } else { let v = format!("{v:.2}"); if v == "-0.00" { "0.00".into() } else { v } }).collect());
        text += &format!("{w:?}\t{b}\t{on}\t{}\n", cells.join("\t"));
    }
    if args.iter().any(|a| a == "--where") { for (on, (w, m)) in &sets { let d = if let Mark::Door(i) = m { w.floor.doors[*i].center() } else { (0., 0.) }; eprintln!("{on}: from {:.2} {:.2} facing {:.2}, door {d:?}", w.player.x, w.player.y, w.player.face); } }
    if let Some(p) = of("--out") { std::fs::write(p, &text).unwrap(); }
    let Some(old) = of("--against") else { return print!("{text}") };
    let old = std::fs::read_to_string(old).unwrap();
    let key = |l: &str| l.splitn(4, '\t').take(3).collect::<Vec<_>>().join(" ");
    let was: BTreeMap<String, &str> = old.lines().map(|l| (key(l), l)).collect();
    let mut n = 0;
    for l in text.lines().skip(1) {
        let Some(o) = was.get(&key(l)) else { println!("{}: not in the old one", key(l)); n += 1; continue };
        if *o == l { continue; }
        n += 1;
        let d: Vec<String> = COLS.iter().zip(o.split('\t').skip(3).zip(l.split('\t').skip(3))).filter(|(_, (a, b))| a != b).map(|(c, (a, b))| format!("{c} {a} -> {b}")).collect();
        println!("{}: {}", key(l), d.join(", "));
    }
    println!("{n} of {} blows differ", text.lines().count() - 1);
}
