//! The briar: what it feels and what it does not, that it never leaves its place or bars the way, and what ends it.

use gem_core::beings::nature;
use gem_core::ether::Mind;
use gem_core::map::{Floor, MobKind, Options, RoomKind, SOLID};
use gem_core::tuning::changes::briar::*;
use gem_core::*;
use gem_matter::{Stuff, Zone};

const AT: (f32, f32) = (9.5, 7.);

fn with() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(MobKind::Briar, AT.0, AT.1);
    (w.player.x, w.player.y) = (3.5, 11.);
    wait(&mut w, 0.5);
    w
}
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&Input { aim: Some(i.aim.unwrap_or(0.)), ..i }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
/// Treads from one foot to the other where it stands.
fn tread(w: &mut World, s: f32) { for k in 0..(s * 60.) as u32 { step(w, Input { mx: if k % 2 == 0 { 0.5 } else { -0.5 }, ..Default::default() }); } }
fn briar(w: &World) -> &Mob { w.mobs.iter().find(|m| m.kind == MobKind::Briar).unwrap() }
/// Whoever is dead and has nothing left of him is soon not there at all.
fn dead(w: &World) -> bool { w.mobs.iter().find(|m| m.kind == MobKind::Briar).is_none_or(|m| m.mode == Mode::Dead) }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn hurts(w: &World) -> usize { w.events.iter().filter(|e| e.kind == Ev::Hurt).count() }
fn heaves(w: &World) -> usize { w.events.iter().filter(|e| e.kind == Ev::Rustle && e.h == 0. && e.n == beings::OWN).count() }
fn far(a: (f32, f32), b: (f32, f32)) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }
/// Somewhere in its growth, further off than its stems go.
fn spot(w: &World) -> (f32, f32) {
    let b = briar(w);
    let near = |p: (f32, f32)| w.growth.cells.iter().filter(|c| far(w.growth.spot(c.at), p) < 0.5).count();
    w.growth.cells.iter().map(|c| w.growth.spot(c.at)).filter(|p| b.feels(p.0, p.1) && (2.5..3.3).contains(&far(*p, AT))).max_by_key(|p| near(*p)).expect("it reaches that far")
}
fn put(w: &mut World, p: (f32, f32)) { let q = &mut w.player; (q.x, q.y, q.px, q.py, q.safe_until) = (p.0, p.1, p.0, p.1, 0.); }

// ------------------------------------------------------------ what it feels
#[test]
fn it_feels_who_walks_in_its_growth_and_nobody_else() {
    let felt = |place: Option<(f32, f32)>, treads: bool| {
        let mut w = with();
        let p = place.unwrap_or_else(|| spot(&w));
        put(&mut w, p);
        if treads { tread(&mut w, 3.) } else { wait(&mut w, 3.) }
        (heaves(&w), hurts(&w))
    };
    let walks = felt(None, true);
    assert!(walks.0 >= 1 && walks.1 >= 1, "{walks:?}");
    assert_eq!(felt(None, false), (0, 0), "it does not know of one who stands still");
    assert_eq!(felt(Some((3.5, 11.)), true), (0, 0), "nor of one who is out of it");
}

/// The floor shows the place for at least half a second, and whoever has gone by then has not been hit.
#[test]
fn a_root_shows_itself_first_and_strikes_where_you_were() {
    let go = |leaves: bool| {
        let mut w = with();
        let p = spot(&w);
        put(&mut w, p);
        while heaves(&w) == 0 { tread(&mut w, 1. / 30.); }
        let from = w.time;
        if leaves { let a = (p.1 - AT.1).atan2(p.0 - AT.0); for _ in 0..25 { step(&mut w, Input { mx: a.cos(), my: a.sin(), ..Default::default() }); } }
        while !w.events.iter().any(|e| e.kind == Ev::Rustle && e.h == 0. && e.n == beings::STRIKES) { step(&mut w, Input::default()); assert!(w.time < from + 3.); }
        (w.time - from, hurts(&w))
    };
    let (stood, left) = (go(false), go(true));
    assert!(stood.0 > 0.5 && stood.1 == 1, "{stood:?}");
    assert!(left.1 == 0, "{left:?}");
}

/// Whoever stands on the spot has it in view while there is time to go, and next to nothing right before the eye; and what is thrown up
/// is worth nothing to anybody.
#[test]
fn a_heaving_floor_is_seen_from_on_top_of_it_and_pays_nothing() {
    let go = |place: bool| {
        let mut w = with();
        if place { let p = spot(&w); put(&mut w, p); }
        let had = (all(&w), w.player.craft.store.all().map(|s| s.1 as u32).sum::<u32>());
        let (mut seen, mut near) = (0, 0);
        while w.time < 3. {
            tread(&mut w, 0.05);
            let p = (w.player.x, w.player.y);
            // What is no lower than this is on the screen, and clear of what is written along the foot of it.
            for g in w.grains.iter().filter(|g| g.h > 0.3 && g.stuff == Stuff::Creeper) { let (d, low) = (far((g.x, g.y), p), tuning::EYE_H - g.h); near += (low < d * 0.4 && d.hypot(low) < 0.6) as u32; if hurts(&w) == 0 && low < d * 0.4 { seen += 1; } }
        }
        for _ in 0..40 { w.player.safe_until = f32::MAX; tread(&mut w, 0.5); }
        assert!((all(&w) - had.0).abs() < 0.5);
        assert_eq!(w.player.craft.store.all().map(|s| s.1 as u32).sum::<u32>(), had.1);
        (seen, near)
    };
    let (on, off) = (go(true), go(false));
    println!("heaving: {on:?}, elsewhere {off:?}");
    assert!(on.0 > 20 && on.1 * 20 < on.0 && off == (0, 0), "{on:?} {off:?}");
}

/// Close by a wall the floor heaves on this side of it only: `step` asks the books after every one, and they allow nothing in a wall.
#[test]
fn a_root_beside_a_wall_throws_nothing_into_it() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(MobKind::Briar, 9.5, 5.);
    w.lab_pour(Stuff::Creeper, 9.5, 2.5);
    put(&mut w, (3.5, 11.));
    wait(&mut w, 1.);
    let p = w.growth.cells.iter().map(|c| w.growth.spot(c.at)).filter(|p| p.1 < 2.5 && briar(&w).feels(p.0, p.1)).min_by(|a, b| far(*a, (9.5, 2.)).total_cmp(&far(*b, (9.5, 2.)))).expect("it reaches the wall");
    put(&mut w, p);
    tread(&mut w, 4.);
    assert!(heaves(&w) >= 1 && w.player.y < 2. + ROOT_REACH, "{} at {}", heaves(&w), w.player.y);
}

#[test]
fn it_holds_a_little_and_never_fast() {
    let gone = |grown: bool| {
        let mut w = with();
        if !grown { w.mobs.clear(); }
        put(&mut w, (AT.0 - 1.2, AT.1 - 0.9));
        for _ in 0..12 { step(&mut w, Input { mx: 1., ..Default::default() }); }
        let x = w.player.x;
        for _ in 0..12 { step(&mut w, Input { mx: 1., ..Default::default() }); }
        w.player.x - x
    };
    let (held, free) = (gone(true), gone(false));
    assert!(held < free * 0.95 && held > free * 0.7, "{held} {free}");
}

#[test]
fn without_a_head_it_feels_nothing() {
    let mut w = with();
    let p = spot(&w);
    for m in &mut w.mobs { m.strip(&[Zone::Head]); }
    // Only its growth could give it another.
    put(&mut w, p);
    tread(&mut w, 1.5);
    assert_eq!(heaves(&w), 0);
}

/// Somebody else's guard is as good as you are.
#[test]
fn it_does_the_same_to_whoever_else_walks_there() {
    let go = |grown: bool| {
        let mut w = with();
        let p = spot(&w);
        if !grown { w.mobs.clear(); }
        let id = w.lab_guard(p.0, p.1, false);
        let kills = w.stats.kills;
        let hp = w.mobs.iter().find(|m| m.id == id).unwrap().hp;
        let had = all(&w);
        // It goes to and fro there.
        for k in 0..60 * 4 {
            if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id && m.mode != Mode::Dead) { (m.x, m.y) = (p.0 + if k % 2 == 0 { 0.05 } else { -0.05 }, p.1); if m.mode != Mode::Stagger { m.set(Mode::Chase); m.timer = 9.; } }
            step(&mut w, Input::default());
        }
        assert!((all(&w) - had).abs() < 0.5, "{had} {}", all(&w));
        assert_eq!(w.stats.kills, kills, "that is nobody's deed");
        hp - w.mobs.iter().find(|m| m.id == id).map_or(0, |m| m.hp)
    };
    let (there, not) = (go(true), go(false));
    assert!(there >= 2 && not == 0, "{there} {not}");
}

// ------------------------------------------------------------ it stays where it is
#[test]
fn nothing_moves_it() {
    let mut w = with();
    let still = |w: &World| assert_eq!((briar(w).x, briar(w).y), AT);
    // Shoved and cut from close by, with a guard pressed against it.
    w.lab_guard(AT.0 + 0.3, AT.1, false);
    w.equip(Weapon::Sword);
    for k in 0..60 * 5 { put(&mut w, (AT.0, AT.1 + 1.1)); for m in &mut w.mobs { m.hp = 9; } step(&mut w, Input { aim: Some(-1.57), shove: k % 90 == 0, attack: k % 90 == 45, ..Default::default() }); still(&w); }
    // Alight, and water in sight.
    let mut w = with();
    for _ in 0..3 { w.lab_pour(Stuff::Water, AT.0 + 4., AT.1); }
    w.lab_light(AT.0, AT.1);
    let mut burnt = false;
    for _ in 0..60 * 4 { step(&mut w, Input::default()); still(&w); burnt |= briar(&w).burning(); }
    assert!(burnt);
}

#[test]
fn near_it_its_stems_strike_and_can_be_seen_to() {
    let mut w = with();
    let (mut drawn, mut hurt) = (0, false);
    // On its own ground it would feel nobody who stands.
    for _ in 0..60 * 6 { put(&mut w, (AT.0, AT.1 + 1.5)); step(&mut w, Input::default()); if !hurt && briar(&w).mode == Mode::Windup { drawn += 1; } hurt |= hurts(&w) > 0; }
    assert!(hurt && drawn > 21, "{drawn}");
    let mut w = with();
    for _ in 0..60 * 6 { put(&mut w, (AT.0, AT.1 + 2.3)); step(&mut w, Input::default()); }
    assert_eq!(hurts(&w), 0, "out of their reach");
}

// ------------------------------------------------------------ what ends it
/// Cut, burnt, fouled or frozen between it and you, it neither feels you nor has anything to mend with.
#[test]
fn whatever_ends_its_growth_leaves_it_numb() {
    let had = briar(&with()).grown();
    assert!(had > 150, "{had}");
    let go = |by: &str| {
        let mut w = with();
        let p = spot(&w);
        let ring: Vec<(f32, f32)> = (0..12).map(|k| { let a = k as f32 * std::f32::consts::TAU / 12.; (AT.0 + a.cos() * 1.9, AT.1 + a.sin() * 1.9) }).collect();
        match by {
            "nothing" => wait(&mut w, 6.),
            "blade" => { w.equip(Weapon::Sword); wait(&mut w, 1.); for q in &ring { put(&mut w, *q); w.player.ready_at = 0.; for k in 0..40 { w.player.safe_until = f32::MAX; put(&mut w, *q); step(&mut w, Input { aim: Some((AT.1 - q.1).atan2(AT.0 - q.0) + 3.14), attack: k == 0, ..Default::default() }); } } }
            "fire" => { w.lab_light(p.0, p.1); wait(&mut w, 14.); }
            "bile" => { for q in &ring { for _ in 0..2 { w.lab_pour(Stuff::Bile, q.0, q.1); } } wait(&mut w, 8.); }
            "frost" => { for q in &ring { w.lab_wisp(q.0, q.1); } for _ in 0..60 * 6 { for (m, q) in w.mobs.iter_mut().filter(|m| m.kind == MobKind::Wisp).zip(&ring) { (m.x, m.y) = *q; } step(&mut w, Input::default()); } w.mobs.retain(|m| m.kind != MobKind::Wisp); }
            _ => unreachable!(),
        }
        w.events.clear();
        put(&mut w, p);
        w.player.safe_until = f32::MAX;
        tread(&mut w, 1.2);
        (heaves(&w), briar(&w).grown())
    };
    assert!(go("nothing").0 > 0);
    for by in ["blade", "fire", "bile", "frost"] { let n = go(by); println!("{by} {n:?}"); assert!(n.0 == 0 && n.1 * 2 < had, "{by}: {n:?} of {had}"); }
}

/// From the floor to the stump.
#[test]
fn fire_in_its_growth_comes_home_to_it() {
    let mut w = with();
    let p = spot(&w);
    let hp = briar(&w).hp;
    w.lab_light(p.0, p.1);
    wait(&mut w, 16.);
    assert!(dead(&w) || briar(&w).hp < hp);
    let mut w = with();
    w.lab_light(3.5, 4.5);
    wait(&mut w, 16.);
    assert_eq!(briar(&w).hp, hp, "a fire elsewhere is nothing to it");
}

#[test]
fn it_mends_out_of_its_growth_and_not_out_of_nothing() {
    let go = |grown: bool| {
        let mut w = with();
        if !grown {
            w.mobs.retain(|m| m.kind == MobKind::Briar);
            // Not with bile: that eats its stem as well, and what comes off that climbs back into an arm.
            w.growth = World::lab(5).growth;
            wait(&mut w, 1.);
            assert_eq!(briar(&w).grown(), 0);
        }
        for m in &mut w.mobs { m.strip(&[Zone::ArmL, Zone::ArmR]); }
        let (had, was) = (all(&w), briar(&w).grown());
        assert!(briar(&w).disarmed());
        wait(&mut w, 25.);
        assert!((all(&w) - had).abs() < 0.5, "{had} {}", all(&w));
        (briar(&w).body.share(Zone::ArmL).min(briar(&w).body.share(Zone::ArmR)), was, briar(&w).grown())
    };
    let (with, without) = (go(true), go(false));
    assert!(with.0 > 0.85 && with.2 + 30 < with.1, "{with:?}");
    assert!(without.0 < 0.1, "{without:?}");
}

/// Whatever was cut away, nothing of it grows in the air: what is on it hangs together with its heart.
#[test]
fn what_grows_again_grows_out_of_it() {
    // Grains that nothing joins to its heart, and all of them.
    let loose = |w: &World| {
        let (m, p) = (briar(w), gem_matter::plan(gem_matter::Figure::Briar));
        let held = |i: usize| m.body.skin[i].held;
        let mut seen: Vec<bool> = (0..p.slots.len()).map(|i| p.slots[i].zone == Zone::Heart && held(i)).collect();
        let mut todo: Vec<usize> = (0..seen.len()).filter(|i| seen[*i]).collect();
        while let Some(i) = todo.pop() { for j in p.near[i].iter().map(|j| *j as usize).filter(|j| *j < p.slots.len()) { if held(j) && !seen[j] { seen[j] = true; todo.push(j); } } }
        ((0..seen.len()).filter(|i| held(*i) && !seen[*i]).count(), m.body.left)
    };
    let mut mended = 0;
    for (blows, pitch) in [1, 2].into_iter().flat_map(|n| [0.05, -0.05, -0.12, -0.2, -0.3].map(|p| (n, p))) {
        let mut w = with();
        w.equip(Weapon::Axe);
        wait(&mut w, 1.);
        // Its own pieces climb back as everybody's do, into any gap. They are taken out of the air: here is only what it grows.
        for _ in 0..blows { w.player.ready_at = 0.; for k in 0..60 { put(&mut w, (AT.0, AT.1 + 1.5)); step(&mut w, Input { aim: Some(-std::f32::consts::FRAC_PI_2), attack: k == 0, pitch, ..Default::default() }); w.grains.retain(|g| g.mind != Mind::Fly); } }
        if dead(&w) || briar(&w).body.skin.is_empty() { continue; }
        put(&mut w, (3.5, 11.));
        let was = loose(&w);
        for _ in 0..12 { wait(&mut w, 1.); let now = loose(&w); assert!(now.0 <= was.0, "{blows} at {pitch}: {now:?}, {was:?} before"); }
        println!("{blows} at {pitch}: {was:?} and then {:?}", loose(&w));
        mended += (loose(&w).1 > was.1 + 100) as u32;
    }
    assert!(mended >= 3, "it mended after {mended} of them");
}

/// From further off than it reaches, nothing it has gets at you.
#[test]
fn a_gun_from_beyond_its_growth_is_safe() {
    let mut w = with();
    w.equip(Weapon::Pistol);
    let mut n = 0;
    for k in 0..60 * 30 { put(&mut w, (AT.0 - 5.8, AT.1)); w.player.charges = 9; if k % 90 == 60 && !dead(&w) { n += 1; } step(&mut w, Input { attack: k % 90 == 60, ..Default::default() }); }
    assert!(dead(&w) && n <= 6 && hurts(&w) == 0, "{n} shots, {} hurts", hurts(&w));
}

/// Blows until it lies down, standing in the thick of it; it may mend as it likes.
fn blows(a: Weapon, d: f32) -> u32 {
    let mut w = with();
    w.equip(a);
    wait(&mut w, 1.);
    for n in 1..=60 {
        w.player.ready_at = 0.;
        w.player.charges = 9;
        for k in 0..60 { put(&mut w, (AT.0, AT.1 + d)); step(&mut w, Input { aim: Some(-std::f32::consts::FRAC_PI_2), attack: k == 0, pitch: [-0.12, 0., -0.25][n as usize % 3], ..Default::default() }); }
        if dead(&w) { return n; }
    }
    60
}
#[test]
#[ignore = "a measurement"]
fn how_many_blows() { for a in Weapon::MADE { println!("Briar {a:?} {}", blows(*a, if a.info().balls > 0 { 3. } else { 1.2 })); } }
#[test]
fn plain_fighting_works_too() {
    let n = blows(Weapon::Sword, 1.2);
    assert!((4..=9).contains(&n), "{n}");
    for a in Weapon::MADE { let n = blows(*a, if a.info().balls > 0 { 3. } else { 1.2 }); assert!(n <= 14, "{a:?} {n}"); }
}

// ------------------------------------------------------------ how far it goes
#[test]
fn it_sends_runners_after_you_and_stops() {
    let mut w = with();
    let p = spot(&w);
    let had = briar(&w).grown();
    for _ in 0..90 { w.player.safe_until = f32::MAX; put(&mut w, p); w.player.safe_until = f32::MAX; tread(&mut w, 1.); }
    let now = briar(&w).grown();
    assert!(now > had && now <= had + SHOOTS, "{had} {now}");
    for c in &w.growth.cells { assert!(far(w.growth.spot(c.at), AT) <= SPREADS + 0.3); }
    // Nobody about, nothing grows.
    let mut w = with();
    let had = w.growth.cells.len();
    wait(&mut w, 60.);
    assert_eq!(w.growth.cells.len(), had);
}

/// Nobody pushes it off its foot: not whoever wants to stand there too, nor a blow, nor a shield.
#[test]
fn it_never_leaves_its_foot() {
    let mut w = with();
    let foot = (w.mobs[0].x, w.mobs[0].y);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (60, 60);
    w.lab_guard(foot.0 + 0.3, foot.1, false);
    w.equip(Weapon::Sword);
    for k in 0..240 {
        (w.player.x, w.player.y, w.player.lives) = (foot.0, foot.1 + 0.5, 9);
        step(&mut w, Input { attack: k % 40 == 0, aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() });
        let b = w.mobs.iter().find(|m| m.kind == MobKind::Briar).unwrap();
        assert!((b.x, b.y) == foot, "{k}: {:?} from {foot:?}", (b.x, b.y));
    }
    assert!(w.mobs.iter().find(|m| m.kind == MobKind::Briar).unwrap().hp < 60);
}

/// Wherever it is put down, and however far it has grown: there is a way from every way out of its room to every other on
/// which it neither feels nor reaches anybody.
#[test]
fn it_never_bars_the_way() {
    let mut n = 0;
    for seed in gem_asked::seeds(300) { for depth in 1..=3 {
        let mut w = World::lab_on(Floor::generate(seed * 7919, depth, Options::default()));
        // They share the floors with many others: where the dice brought none, one is put down by the same rule.
        if !w.mobs.iter().any(|m| m.kind == MobKind::Briar) && !w.lab_settles(MobKind::Briar) { continue; }
        let m = w.mobs.iter().find(|m| m.kind == MobKind::Briar).unwrap();
        n += 1;
        let (id, foot) = (m.id, (m.x, m.y));
        let room = m.room;
        // A room can be of more than one kind of place: enough of it is like where it lives.
        let like: f32 = nature(MobKind::Briar).unwrap().homes.iter().map(|b| w.floor.site(room as usize).blend.share(*b)).sum();
        assert!(w.floor.rooms[room as usize].kind == RoomKind::Normal && like > gem_core::tuning::beings::AT_HOME, "{seed} {depth}: {like}");
        for _ in 0..30 { w.player.lives = 9; w.step(&Input::default()); }
        // All of the room is grown over, and all of that is given time to be its own.
        // From its foot outwards, for in a large room no floor holds as much growth as that.
        let mut all: Vec<(f32, f32)> = (0..w.floor.w * w.floor.h).map(|i| ((i % w.floor.w) as f32 + 0.5, (i / w.floor.w) as f32 + 0.5)).filter(|p| w.floor.room_of(p.0, p.1) == room && w.floor.tile(p.0, p.1).open()).collect();
        all.sort_by(|a, b| far(*a, foot).total_cmp(&far(*b, foot)));
        for (x, y) in all { w.lab_pour(Stuff::Creeper, x, y); }
        for _ in 0..40 { w.player.lives = 9; w.step(&Input::default()); }
        let b = w.mobs.iter().find(|m| m.id == id).unwrap();
        assert!((b.x, b.y) == foot && b.grown() > 100, "{seed} {depth}: {:?} from {foot:?}, {}", (b.x, b.y), b.grown());
        let f = &w.floor;
        let here = |i: usize| f.room_at[i] as i32 == room && f.tiles[i].open();
        let safe = |i: usize| { let (x, y) = ((i as i32 % f.w) as f32, (i as i32 / f.w) as f32); here(i) && f.flags[i] & SOLID == 0 && far((x + 0.5, y + 0.5), foot) > b.reaches_to() && [0.15, 0.5, 0.85].iter().all(|a| [0.15, 0.5, 0.85].iter().all(|c| !b.feels(x + a, y + c))) };
        let near = |i: usize| [i + 1, i - 1, i + f.w as usize, i - f.w as usize];
        let outs: Vec<usize> = (0..f.tiles.len()).filter(|&i| here(i) && f.flags[i] & SOLID == 0 && near(i).iter().any(|n| f.tiles[*n].open() && !here(*n))).collect();
        let Some(&from) = outs.first() else { continue };
        let (mut seen, mut todo) = (vec![false; f.tiles.len()], vec![from]);
        seen[from] = safe(from);
        while let Some(i) = todo.pop() { for k in near(i) { if safe(k) && !seen[k] { seen[k] = true; todo.push(k); } } }
        assert!(outs.iter().all(|i| seen[*i]), "seed {seed}, floor {depth}: it stands in the way");
    } }
    println!("{n} of them on 900 floors");
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 20, "{n}"); }
}

#[test]
fn it_does_the_same_twice() {
    let go = || {
        let mut w = with();
        let p = spot(&w);
        put(&mut w, p);
        w.lab_guard(6.5, 6., false);
        for k in 0..60 * 12 { step(&mut w, Input { attack: k % 50 == 0, mx: ((k / 40) as f32).sin(), my: ((k / 30) as f32).cos(), ..Default::default() }); }
        (w.mobs.iter().map(|m| (m.x.to_bits(), m.y.to_bits(), m.hp, m.body.left, m.grown())).collect::<Vec<_>>(), w.growth.cells.len(), w.grains.len())
    };
    assert_eq!(go(), go());
}
